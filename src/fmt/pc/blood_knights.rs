//! Blood Knights (`autosave<N>.sav`), from the makers of The Surge and packed the same way: 72 plain
//! bytes with a marker, the hash of the unpacked data and what the load menu shows (date, time
//! played, level, gold), then zlib data that is big-endian and names everything by the same hash.

use super::super::bytes::{be32_or_0, le32_or_0, put32, u32_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::super::zlib::{unzlib, zlib};
use super::the_surge::hash;
use super::ODD;
use crate::tree::TreeDoc;

const KIND: &str = "Blood Knights save";
const MARK: [u8; 4] = [0xF0, 0x36, 0xD6, 0x1D];
const HEAD: usize = 72;
const LEVEL: usize = 0x28;
const GOLD: usize = 0x2C;
const PACKED: usize = 0x40;
const SIZE: usize = 0x44;
/// The name of the gold, with eight zero bytes behind it.
const GOLD_NAME: [u8; 12] = [0x37, 0, 0x1A, 0x1C, 0, 0, 0, 0, 0, 0, 0, 0];
/// Gold is kept as a 32-bit float, which holds every whole number up to here.
const MOST_GOLD: i64 = 1 << 24;

/// No save unpacks to more than this.
const BIGGEST: usize = 1 << 26;

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if !d.starts_with(&MARK) || u32_at(d, 8) != Some(0x30) || d.len() < HEAD + 8 {
        return None;
    }
    let (packed, size) = (le32_or_0(d, PACKED) as usize, le32_or_0(d, SIZE) as usize);
    if size > BIGGEST {
        return None;
    }
    let out = unzlib(d.get(HEAD..HEAD.checked_add(packed)?)?, size)?;
    (d.len() == HEAD + packed && hash(&out) == le32_or_0(d, 4)).then_some(out)
}

/// The player comes first, then everybody else.
fn gold(d: &[u8]) -> Option<usize> {
    let at = memchr::memmem::find(d, &GOLD_NAME)? + GOLD_NAME.len();
    (at + 4 <= d.len()).then_some(at)
}

fn amount(d: &[u8], at: usize) -> f32 {
    f32::from_bits(be32_or_0(d, at))
}

fn pack(outer: &[u8], plain: &[u8]) -> Vec<u8> {
    let body = zlib(plain, 6);
    let mut out = outer[..HEAD].to_vec();
    put32(&mut out, 4, hash(plain));
    if let Some(at) = gold(plain) {
        put32(&mut out, GOLD, amount(plain, at) as u32);
    }
    put32(&mut out, PACKED, body.len() as u32);
    put32(&mut out, SIZE, plain.len() as u32);
    out.extend(body);
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&MARK) && parse(d).is_ok()
}

pub fn parse(outer: &[u8]) -> Result<TreeDoc, String> {
    let d = unpack(outer).ok_or(ODD)?;
    let at = gold(&d).ok_or(ODD)?;
    let shown = le32_or_0(outer, GOLD);
    if amount(&d, at) as u32 != shown {
        return Err(ODD.into());
    }
    let mut b = Builder::new(&d);
    b.big_endian = true;
    b.ranged(&["Player", "Gold"], at, Kind::F32Int, 0, MOST_GOLD.max(shown.into()));
    b.info(&["Player", "Level"], le32_or_0(outer, LEVEL));
    b.inside(outer, pack);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 0x100];
        for n in [43_564f32, 12.0] {
            d.extend(GOLD_NAME);
            d.extend(n.to_be_bytes());
            d.extend([0; 0x100]);
        }
        let mut head = vec![0; HEAD];
        head[..4].copy_from_slice(&MARK);
        put32(&mut head, 8, 0x30);
        put32(&mut head, LEVEL, 11);
        pack(&head, &d)
    }

    #[test]
    fn gold_changes_in_the_menu_too() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Player"]["Gold"], 43_564);
        assert_eq!(doc.view["Player"]["Level"], 11);
        doc.set("/Player/Gold", 999_999.into()).unwrap();
        assert!(doc.set("/Player/Gold", 20_000_000.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(le32_or_0(&out, GOLD), 999_999);
        let (was, now) = (unpack(&d).unwrap(), unpack(&out).unwrap());
        assert!(was.iter().zip(&now).filter(|(a, b)| a != b).count() <= 4);
        assert_eq!(parse(&out).unwrap().view["Player"]["Gold"], 999_999);
    }

    #[test]
    fn damaged_files_stay_out() {
        for at in [4, GOLD, SIZE] {
            let mut d = sample();
            d[at] ^= 1;
            assert!(!looks(&d));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("autosave0.sav", &sample(), 20);
    }
}
