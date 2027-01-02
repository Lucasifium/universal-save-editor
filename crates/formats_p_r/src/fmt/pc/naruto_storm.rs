//! Naruto Shippuden: Ultimate Ninja Storm 3 Full Burst (`storm3.s`, `storm3trilogy.S`) and Ultimate
//! Ninja Storm Revolution (`stormr.s`). Every byte is XORed with the same xorshift128 stream, which
//! starts with its own four seed words. There's no checksum.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND_3: &str = "Naruto Shippuden: Ultimate Ninja Storm 3 save";
const KIND_R: &str = "Naruto Shippuden: Ultimate Ninja Storm Revolution save";
const LEN_3: usize = 120_860;
const LEN_R: usize = 316_128;
const SEED: [u32; 4] = [0x0C78_9DCC, 0x90D9_1837, 0xCDB0_24CF, 0x58EB_75FD];
/// The "Max Ryo" and "Max Medals" value of the published cheat lists.
const MOST: i64 = 9_999_999;

/// Two of the ids of Storm Revolution's table, and where they are in it.
const TICKETS: [(&str, u32, usize); 2] = [(tx("Lucky tickets"), 1_619_172_244, 0x18728), (tx("Tickets"), 1_672_505_526, 0x18740)];

fn stream(n: usize) -> Vec<u8> {
    let [mut x, mut y, mut z, mut w] = SEED;
    let mut out: Vec<u8> = SEED.iter().flat_map(|v| v.to_le_bytes()).collect();
    while out.len() < n {
        let t = x ^ (x << 11);
        (x, y, z) = (y, z, w);
        w = w ^ (w >> 19) ^ t ^ (t >> 8);
        out.extend(w.to_le_bytes());
    }
    out.truncate(n);
    out
}

fn xor(d: &[u8]) -> Vec<u8> {
    d.iter().zip(stream(d.len())).map(|(b, k)| b ^ k).collect()
}

/// A table of `count` (id, amount) pairs whose ids go up.
fn table(d: &[u8], at: usize, count: u32) -> bool {
    le32(d, at) == count && (1..count as usize).all(|i| le32(d, at + 4 + 8 * (i - 1)) < le32(d, at + 4 + 8 * i))
}

/// Where Ryo is, and the kind, for a decoded save.
fn which(d: &[u8]) -> Option<&'static str> {
    match d.len() {
        LEN_3 if table(d, 0x5CA0, 326) => Some(KIND_3),
        LEN_R if table(d, 0x185D4, 141) => Some(KIND_R),
        _ => None,
    }
}

fn money(b: &mut Builder, path: &[&str], at: usize) {
    let now = le32(b.d, at).into();
    b.ranged(path, at, Kind::U32, 0, MOST.max(now));
}

pub fn looks(d: &[u8]) -> bool {
    matches!(d.len(), LEN_3 | LEN_R) && which(&xor(d)).is_some()
}

pub fn parse(outer: &[u8]) -> Result<TreeDoc, String> {
    if !matches!(outer.len(), LEN_3 | LEN_R) {
        return Err(ODD.into());
    }
    let d = xor(outer);
    let kind = which(&d).ok_or(ODD)?;
    let mut b = Builder::new(&d);
    if kind == KIND_3 {
        money(&mut b, &["Ninja", tx("Ryo")], 0x130);
    } else {
        money(&mut b, &["Ninja", tx("Ryo")], 0x1F8);
        money(&mut b, &["Ninja", tx("Medals")], 0x1FC);
        for (name, id, at) in TICKETS {
            if le32(&d, at) == id {
                money(&mut b, &["Ninja", name], at + 4);
            }
        }
    }
    b.inside(outer, |_, d| xor(d));
    Ok(b.finish(kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(len: usize, at: usize, count: u32) -> Vec<u8> {
        let mut d = vec![0; len];
        d[at..at + 4].copy_from_slice(&count.to_le_bytes());
        for i in 0..count as usize {
            d[at + 4 + 8 * i..at + 8 + 8 * i].copy_from_slice(&(0x100 + i as u32 * 7).to_le_bytes());
        }
        d
    }

    fn storm3() -> Vec<u8> {
        let mut d = plain(LEN_3, 0x5CA0, 326);
        d[0x130..0x134].copy_from_slice(&206_561u32.to_le_bytes());
        xor(&d)
    }

    fn revolution() -> Vec<u8> {
        let mut d = plain(LEN_R, 0x185D4, 141);
        d[0x1F8..0x1FC].copy_from_slice(&82_525u32.to_le_bytes());
        d[0x1FC..0x200].copy_from_slice(&9_177_005u32.to_le_bytes());
        xor(&d)
    }

    #[test]
    fn stream_starts_with_its_seed() {
        let s = stream(24);
        assert_eq!(le32(&s, 0), 0x0C78_9DCC);
        assert_eq!(le32(&s, 12), 0x58EB_75FD);
        assert_eq!(le32(&s, 16), {
            let t = SEED[0] ^ (SEED[0] << 11);
            SEED[3] ^ (SEED[3] >> 19) ^ t ^ (t >> 8)
        });
    }

    #[test]
    fn ryo_and_medals() {
        let d = storm3();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Ninja"]["Ryo"], 206_561);
        doc.set("/Ninja/Ryo", MOST.into()).unwrap();
        assert!(doc.set("/Ninja/Ryo", (MOST + 1).into()).is_err());
        let out = xor(&doc.to_bytes().unwrap());
        assert_eq!(le32(&out, 0x130), 9_999_999);
        assert_eq!(out.iter().zip(xor(&d)).filter(|(a, b)| **a != *b).count(), 3);

        let d = revolution();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Ninja"]["Medals"], 9_177_005);
        doc.set("/Ninja/Ryo", 5.into()).unwrap();
        assert_eq!(le32(&xor(&doc.to_bytes().unwrap()), 0x1F8), 5);
    }

    #[test]
    fn other_files_stay_out() {
        assert!(!looks(&vec![0; LEN_3]));
        assert!(!looks(&xor(&vec![0; LEN_R])));
        let mut d = xor(&storm3());
        d[0x5CA4..0x5CA8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(!looks(&xor(&d)));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("storm3.s", &storm3(), 20);
        crate::edit_fuzz::edits_hold("stormr.s", &revolution(), 20);
    }
}
