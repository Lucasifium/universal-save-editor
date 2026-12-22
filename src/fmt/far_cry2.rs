//! Far Cry 2 saves (`<number>.sav`): a short header with the map and the character played, a picture,
//! then the engine's objects. Every value is written as the CRC-32 of its name, a size and its bytes.
//! The diamonds stand in the file twice, in the statistics and in the player's own economy record,
//! and both copies always agree.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Far Cry 2 save";
const HEAD: [u8; 8] = [0x0a, 0, 0, 0, 0xf3, 0x73, 0xaf, 0x63];
/// `DiamondCount`, four bytes long.
const DIAMONDS: [u8; 5] = [0x78, 0xbf, 0x3d, 0x33, 4];
/// One weapon's kills: `Kills`, three values, the count.
const KILLS: [u8; 10] = [0xa5, 0x10, 0xa6, 0xee, 3, 0x3d, 0xb3, 0x16, 0x0f, 4];
/// From the count to the weapon's name: the count itself, the weapon's class and the name's hash.
const TO_NAME: usize = 17;

fn le(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// The counted text at `at`, and where it ends.
fn text(d: &[u8], at: usize) -> Option<(String, usize)> {
    let end = (at + 4).checked_add(le(d, at)? as usize)?;
    let t = d.get(at + 4..end).filter(|t| t.len() <= 64 && t.iter().all(|b| (0x20..0x7f).contains(b)))?;
    Some((String::from_utf8_lossy(t).into_owned(), end))
}

/// Where both copies of the diamonds stand.
fn diamonds(d: &[u8]) -> Option<[usize; 2]> {
    let mut found = memchr::memmem::find_iter(d, &DIAMONDS).map(|at| at + DIAMONDS.len());
    let both = [found.next()?, found.next()?];
    (found.next().is_none() && le(d, both[0])? == le(d, both[1])?).then_some(both)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&HEAD) && text(d, 20).is_some_and(|(map, _)| map.starts_with("world")) && diamonds(d).is_some()
}

/// Writes the diamonds into both copies.
fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    for at in diamonds(outer).into_iter().flatten() {
        out[at..at + 4].copy_from_slice(inner);
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "This Far Cry 2 save is laid out in a way this editor does not know.";
    let [first, _] = diamonds(d).ok_or(bad)?;
    let (_, end) = text(d, 20).ok_or(bad)?;
    let mut b = Builder::new(&d[first..first + 4]);
    b.inside(d, put);
    b.ranged(&["Player", "Diamonds"], 0, Kind::U32, 0, 9_999);
    b.info(&["Player", "Character"], text(d, end).ok_or(bad)?.0.replace('_', " "));
    for at in memchr::memmem::find_iter(d, &KILLS).map(|at| at + KILLS.len()) {
        let Some(&size) = d.get(at + TO_NAME) else { break };
        let weapon = d.get(at + TO_NAME + 1..at + TO_NAME + size as usize).and_then(|n| std::str::from_utf8(n).ok());
        if let (Some(weapon), Some(n)) = (weapon.filter(|w| !w.is_empty() && !w.contains(char::is_control)), le(d, at)) {
            b.info(&["Kills", weapon], n);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = [&HEAD[..], &[0; 12], &[6, 0, 0, 0], b"world2", &[13, 0, 0, 0], b"Marty_Alencar", &[7; 300]].concat();
        d.extend([&DIAMONDS[..], &204u32.to_le_bytes(), &[1; 30]].concat());
        d.extend([&KILLS[..], &78u32.to_le_bytes(), &[0x97, 0x7b, 0x3a, 0xff, 4, 1, 2, 3, 4], &KILLS[..4], &[6], b"AR-16\0", &[0; 40]].concat());
        d.extend([&DIAMONDS[..], &204u32.to_le_bytes(), &[2; 30]].concat());
        d
    }

    #[test]
    fn both_copies_of_the_diamonds_change() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Player/Character").unwrap(), "Marty Alencar");
        assert_eq!(doc.view.pointer("/Kills/AR-16").unwrap(), 78);
        doc.set("/Player/Diamonds", 1000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(diamonds(&out).unwrap().map(|at| le(&out, at)), [Some(1000); 2]);
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 4);
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
    }

    /// Checks real saves: `FAR_CRY2_SAVES` is a folder of them.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(dir) = std::env::var("FAR_CRY2_SAVES") else { return };
        for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "sav")) {
            let d = std::fs::read(f.path()).unwrap();
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            println!("{}", doc.view);
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Player/Diamonds", 4321.into()).unwrap();
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
