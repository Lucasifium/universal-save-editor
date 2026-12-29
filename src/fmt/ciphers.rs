//! The ways some console games scramble a whole save, for `tables`. Each one keeps a checksum of
//! its own inside, so a file that opens here is that game's.

use super::bytes::{le16, le32, put32};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Cipher {
    /// Monster Hunter on PlayStation 2. The 16-bit words from 8 up to the last 8 bytes are
    /// combined (XOR) with a run of numbers: the first is kept at 2, each next one is the one
    /// before times 176, modulo 65,363. At 4 are the sum of the plain words and a fixed 0x5963.
    MonsterHunter,
    /// Tekken 4. Every byte has five times the scrambled byte before it, and one, added to it.
    /// The first byte makes the sum of the plain ones zero.
    Tekken,
    /// MotoGP 3. A plain table of block sizes, then the blocks, each byte with seven times its
    /// place in the block added to it. No checksum: the table is always the same.
    MotoGp,
    /// SaGa on the Game Boy, whose cartridge keeps four bits to a byte: each byte of the save is
    /// there twice, the second time with its halves swapped. Plain, the 0x100 bytes come first and
    /// what the unused halves hold after them. The word at 0xfe is the sum of the bytes before it.
    Saga,
    /// Star Ocean: The Last Hope. Each byte has one of eight numbers added to it and is then
    /// combined (XOR) with another of them. The plain save says at 8 how long it is.
    StarOcean,
    /// Disgaea 5. The halves of every byte are swapped and turned over in part.
    Disgaea5,
}

/// What 0x5963 looks like in the upper half of Monster Hunter's checksum.
const MH_MARK: u32 = 0x5963 << 16;
/// Where MotoGP 3's table starts naming the sizes, how far apart they are and where the blocks start.
const GP_TABLE: usize = 8;
const GP_BLOCKS: usize = 80;

const STAR_OCEAN: [u8; 8] = [0xe0, 0xba, 0x27, 0x54, 0x6c, 0x83, 0xad, 0x14];

impl Cipher {
    pub(super) fn named(name: &str) -> Option<Self> {
        match name {
            "monster hunter" => Some(Self::MonsterHunter),
            "tekken" => Some(Self::Tekken),
            "motogp" => Some(Self::MotoGp),
            "saga" => Some(Self::Saga),
            "star ocean" => Some(Self::StarOcean),
            "disgaea 5" => Some(Self::Disgaea5),
            _ => None,
        }
    }

    /// The plain save, when its checksum is right.
    pub(super) fn open(self, d: &[u8]) -> Option<Vec<u8>> {
        let mut p = d.to_vec();
        match self {
            Self::MonsterHunter => {
                if d.len() < 24 || !d.starts_with(&[0, 1]) {
                    return None;
                }
                mh_words(&mut p);
                (le32(d, 4) == MH_MARK | mh_sum(&p)).then_some(p)
            }
            Self::Tekken => {
                for i in 1..d.len() {
                    p[i] = d[i].wrapping_sub(after(d[i - 1]));
                }
                (byte_sum(&p) == 0).then_some(p)
            }
            Self::MotoGp => gp_blocks(&mut p, false).then_some(p),
            Self::Saga => {
                if d.len() != 0x200 {
                    return None;
                }
                for (i, w) in d.chunks_exact(2).enumerate() {
                    let b = w[0] & 15 | w[1] << 4;
                    p[i] = b;
                    p[0x100 + i] = (w[0] ^ b) | (w[1] ^ b.rotate_left(4)) >> 4;
                }
                (le16(&p, 0xfe) == saga_sum(&p)).then_some(p)
            }
            Self::StarOcean => {
                for (i, b) in p.iter_mut().enumerate() {
                    *b = (*b ^ STAR_OCEAN[i % 8]).wrapping_sub(STAR_OCEAN[7 - i % 8]);
                }
                (p.len() >= 12 && le32(&p, 8) as usize == p.len()).then_some(p)
            }
            Self::Disgaea5 => {
                p.iter_mut().for_each(|b| *b = b.rotate_left(4) ^ 0x0f);
                p.starts_with(b"NIS_DISGAEA5_").then_some(p)
            }
        }
    }

    /// The scrambled save again, with a new checksum.
    pub(super) fn close(self, plain: &[u8]) -> Vec<u8> {
        let mut d = plain.to_vec();
        match self {
            Self::MonsterHunter if d.len() >= 24 => {
                let sum = MH_MARK | mh_sum(&d);
                put32(&mut d, 4, sum);
                mh_words(&mut d);
            }
            Self::Tekken if !d.is_empty() => {
                d[0] = d[0].wrapping_sub(byte_sum(&d));
                for i in 1..d.len() {
                    d[i] = d[i].wrapping_add(after(d[i - 1]));
                }
            }
            Self::MotoGp => {
                gp_blocks(&mut d, true);
            }
            Self::Saga if d.len() == 0x200 => {
                let mut p = plain.to_vec();
                let sum = saga_sum(&p);
                p[0xfe..0x100].copy_from_slice(&sum.to_le_bytes());
                for (i, w) in d.chunks_exact_mut(2).enumerate() {
                    let (b, unused) = (p[i], p[0x100 + i]);
                    w[0] = b ^ unused & 0xf0;
                    w[1] = b.rotate_left(4) ^ unused << 4;
                }
            }
            Self::StarOcean => {
                for (i, b) in d.iter_mut().enumerate() {
                    *b = b.wrapping_add(STAR_OCEAN[7 - i % 8]) ^ STAR_OCEAN[i % 8];
                }
            }
            Self::Disgaea5 => d.iter_mut().for_each(|b| *b = (*b ^ 0x0f).rotate_left(4)),
            _ => {}
        }
        d
    }
}

fn saga_sum(plain: &[u8]) -> u16 {
    plain[..0xfe].iter().map(|b| u16::from(*b)).fold(0, u16::wrapping_add)
}

/// Puts Monster Hunter's run of numbers on, or takes it off.
fn mh_words(d: &mut [u8]) {
    let mut key = u32::from(le16(d, 2));
    let end = d.len() - 8;
    for w in d[8..end].chunks_exact_mut(2) {
        w[0] ^= key as u8;
        w[1] ^= (key >> 8) as u8;
        key = key * 176 % 65_363;
    }
}

fn mh_sum(plain: &[u8]) -> u32 {
    let words = plain[8..plain.len() - 8].chunks_exact(2);
    words.fold(0u16, |a, w| a.wrapping_add(u16::from_le_bytes([w[0], w[1]]))).into()
}

/// What Tekken 4 adds to the byte after `before`.
fn after(before: u8) -> u8 {
    before.wrapping_mul(5).wrapping_add(1)
}

fn byte_sum(d: &[u8]) -> u8 {
    d.iter().fold(0, |a, x| a.wrapping_add(*x))
}

/// Adds the places to the bytes of every block, or takes them away. False when the blocks don't
/// fill the file.
fn gp_blocks(d: &mut [u8], add: bool) -> bool {
    let mut at = GP_BLOCKS;
    for i in 0..(GP_BLOCKS - GP_TABLE) / 8 {
        if d.len() < GP_BLOCKS {
            return false;
        }
        let size = le32(d, GP_TABLE + 8 * i) as usize;
        let Some(block) = at.checked_add(size).and_then(|end| d.get_mut(at..end)) else { return false };
        for (j, b) in block.iter_mut().enumerate() {
            let k = (j as u8).wrapping_mul(7);
            *b = if add { b.wrapping_add(k) } else { b.wrapping_sub(k) };
        }
        at += size;
    }
    at == d.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saga_bytes_are_doubled() {
        let mut plain: Vec<u8> = (0..0x100u32).map(|i| (i * 7) as u8).chain([0; 0x100]).collect();
        let sum = saga_sum(&plain);
        plain[0xfe..0x100].copy_from_slice(&sum.to_le_bytes());
        let d = Cipher::Saga.close(&plain);
        assert_eq!(d[2..4], [7, 0x70]);
        assert_eq!(Cipher::Saga.open(&d).unwrap(), plain);
        // Some emulators fill the unused halves with ones.
        let filled: Vec<u8> = d.iter().map(|b| b | 0xf0).collect();
        let p = Cipher::Saga.open(&filled).unwrap();
        assert_eq!(p[..0x100], plain[..0x100]);
        assert_eq!(Cipher::Saga.close(&p), filled);
        assert_eq!(Cipher::Saga.open(&[7; 0x200]), None);
    }

    #[test]
    fn what_was_scrambled_opens_again() {
        let mut d: Vec<u8> = (0..400u32).map(|i| (i * i / 7) as u8).collect();
        d[..2].copy_from_slice(&[0, 1]);
        d[392..].fill(0);
        for c in [Cipher::MonsterHunter, Cipher::Tekken] {
            let out = c.close(&d);
            let plain = c.open(&out).unwrap();
            assert_eq!(plain[8..], d[8..], "{c:?}");
            assert_eq!(c.close(&plain), out, "{c:?}");
            let mut bad = out.clone();
            bad[100] ^= 1;
            assert_eq!(c.open(&bad), None, "{c:?}");
            assert_eq!(c.open(&[]), if c == Cipher::Tekken { Some(vec![]) } else { None });
        }
    }

    #[test]
    fn blocks_have_to_fill_the_file() {
        let mut d = vec![3; 80 + 9 * 20];
        for i in 0..9 {
            put32(&mut d, 8 + 8 * i, 20);
        }
        let out = Cipher::MotoGp.close(&d);
        assert_eq!((out[80], out[81], out[100]), (3, 10, 3));
        assert_eq!(Cipher::MotoGp.open(&out), Some(d));
        assert_eq!(Cipher::MotoGp.open(&out[1..]), None);
        assert_eq!(Cipher::MotoGp.open(&out[..40]), None);
    }

    #[test]
    fn star_ocean_and_disgaea_5_come_back() {
        let mut ocean: Vec<u8> = (0..400u32).map(|i| (i * i / 7) as u8).collect();
        put32(&mut ocean, 8, 400);
        let out = Cipher::StarOcean.close(&ocean);
        assert_eq!(out[..2], [(ocean[0] + 0x14) ^ 0xe0, ocean[1].wrapping_add(0xad) ^ 0xba]);
        assert_eq!(Cipher::StarOcean.open(&out), Some(ocean));
        assert_eq!(Cipher::StarOcean.open(&out[..399]), None);
        assert_eq!(Cipher::StarOcean.open(&[]), None);

        let plain = b"NIS_DISGAEA5_and the rest".to_vec();
        let out = Cipher::Disgaea5.close(&plain);
        assert_eq!(out[0], 0x14);
        assert_eq!(Cipher::Disgaea5.open(&out), Some(plain.clone()));
        assert_eq!(Cipher::Disgaea5.open(&plain), None);
    }
}
