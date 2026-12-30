//! Saints Row IV (`sr4save_N.sr4s_pc`): a small header, then a run of sections, each a `(id,
//! version, size)` triple of u32s followed by its bytes, ended by an empty id-0 section. The
//! u32 at offset 8 is a CRC-32 (zero start, no final inversion) of everything from offset 12.
//! Section 0x0C starts with the player record: cash in cents, data clusters, total respect,
//! respect inside the current level and the level, in that order (the same order Saints Row:
//! The Third uses).
//!
//! The 2013 version of the game writes `sr3save_NN.sr3s_pc` instead: like Saints Row: The Third,
//! a memory image with its CRC-32 at the start, which covers a buffer whose last bytes (zeros)
//! aren't written to the file.
//!
//! Saints Row: Gat Out of Hell (`srgsave_NN.srgs_pc`) writes the same kind of image, all of it.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Saints Row IV save";
const MAGIC: u32 = 0x050C_0914;
const PLAYER: u32 = 0x0C;
/// The memory image: its size in the file and in the game, the version at 8, and where the cash
/// and the respect are in it.
const IMAGE: usize = 0x238C0;
const IMAGE_BUFFER: usize = 0x23A00;
const IMAGE_VERSION: u32 = 0xAA;
const IMAGE_CASH: usize = 0xD570;
const IMAGE_RESPECT: usize = 0xCE6C;

pub const GAT_KIND: &str = "Saints Row: Gat Out of Hell save";
const GAT: usize = 0x26000;
const GAT_VERSION: u32 = 0xBC;
const GAT_CASH: usize = 0xFF90;
/// The most cash a public save holds.
const GAT_MOST: i64 = 12_653_340;

pub fn is_gat(d: &[u8]) -> bool {
    d.len() == GAT && u32_at(d, 4) == Some(0) && u32_at(d, 8) == Some(GAT_VERSION) && u32_at(d, 0) == Some(super::crc32_raw(0, &d[4..]))
}

pub fn parse_gat(d: &[u8]) -> Result<TreeDoc, String> {
    if !is_gat(d) {
        return Err("not a Saints Row: Gat Out of Hell save".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Player", "Cash (in cents)"], GAT_CASH, Kind::U32, 0, GAT_MOST);
    b.ranged(&["Player", "Data clusters"], GAT_CASH + 4, Kind::U32, 0, 999_999);
    Ok(b.finish(GAT_KIND, Checksum::Custom(|d| {
        let c = super::crc32_raw(0, &d[4..]);
        d[..4].copy_from_slice(&c.to_le_bytes());
    }))
    .with_note(crate::i18n::tx("Close the game first. Cash is in cents (500000 is $5,000).")))
}

fn is_image(d: &[u8]) -> bool {
    d.len() == IMAGE && u32_at(d, 4) == Some(0) && u32_at(d, 8) == Some(IMAGE_VERSION)
}

fn image_crc(d: &[u8]) -> u32 {
    super::crc32_raw(super::crc32_raw(0, &d[4..]), &[0; IMAGE_BUFFER - IMAGE])
}

fn crc(d: &[u8]) -> u32 {
    super::crc32_raw(0, &d[12..])
}

/// Start and size of every section, if the whole file walks cleanly to its end.
fn sections(d: &[u8]) -> Option<Vec<(u32, usize, usize)>> {
    if u32_at(d, 0)? != MAGIC {
        return None;
    }
    let mut at = 24usize.checked_add(u32_at(d, 20)? as usize)?;
    let mut out = Vec::new();
    loop {
        let id = u32_at(d, at)?;
        let size = u32_at(d, at + 8)? as usize;
        let start = at + 12;
        let end = start.checked_add(size)?;
        if end > d.len() {
            return None;
        }
        if id == 0 && size == 0 && end == d.len() {
            return Some(out);
        }
        out.push((id, start, size));
        at = end;
    }
}

fn player(d: &[u8]) -> Option<usize> {
    sections(d)?.into_iter().find(|&(id, _, size)| id == PLAYER && size >= 24).map(|(_, start, _)| start)
}

pub fn looks(d: &[u8]) -> bool {
    if is_image(d) {
        return u32_at(d, 0) == Some(image_crc(d));
    }
    // The section walk (which starts with the magic number) before the checksum of the whole file.
    d.len() > 64 && player(d).is_some() && u32_at(d, 8) == Some(crc(d))
}

fn fix(d: &mut Vec<u8>) {
    if is_image(d) {
        let c = image_crc(d);
        d[..4].copy_from_slice(&c.to_le_bytes());
        return;
    }
    let c = crc(d);
    d[8..12].copy_from_slice(&c.to_le_bytes());
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Saints Row IV save".into());
    }
    let (cash, respect) = match player(d) {
        Some(p) => (p + 4, p + 12),
        None => (IMAGE_CASH, IMAGE_RESPECT),
    };
    let mut b = Builder::new(d);
    // Cash is kept in hundredths of a dollar, as in Saints Row: The Third.
    b.ranged(&["Player", "Cash (in cents)"], cash, Kind::U32, 0, 2_000_000_000);
    b.ranged(&["Player", "Data clusters"], cash + 4, Kind::U32, 0, 999_999);
    b.ranged(&["Player", "Respect level"], respect + 8, Kind::U32, 0, 49);
    b.ranged(&["Player", "Respect in this level"], respect + 4, Kind::U32, 0, 99_999_999);
    b.ranged(&["Player", "Total respect"], respect, Kind::U32, 0, 99_999_999);
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the game first. Cash is in cents (500000 is $5,000). The level is stored counting from 0, so 49 is the top level. Changing the level alone doesn't change the respect the game thinks you have earned, so set total respect with it.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn sample() -> Vec<u8> {
        let mut d = Vec::new();
        for v in [MAGIC, 1, 0, 1, 1, 4, 0] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        for (id, body) in [(0x1Du32, vec![0u8; 8]), (PLAYER, vec![0u8; 40])] {
            for v in [id, 1, body.len() as u32] {
                d.extend_from_slice(&v.to_le_bytes());
            }
            d.extend_from_slice(&body);
        }
        d.extend_from_slice(&[0u8; 12]);
        fix(&mut d);
        d
    }

    #[test]
    fn cash_is_written_and_the_checksum_fixed() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        doc.set("/Player/Cash (in cents)", Value::from(123_400_000u64)).unwrap();
        let out = doc.to_bytes().unwrap();
        let p = player(&out).unwrap();
        assert_eq!(u32_at(&out, p + 4), Some(123_400_000));
        assert!(looks(&out));
    }

    #[test]
    fn gat_out_of_hell_saves_open() {
        let mut d = vec![0u8; GAT];
        d[8..12].copy_from_slice(&GAT_VERSION.to_le_bytes());
        d[GAT_CASH..GAT_CASH + 4].copy_from_slice(&5_163_379u32.to_le_bytes());
        assert!(!is_gat(&d));
        let crc = super::super::crc32_raw(0, &d[4..]);
        d[..4].copy_from_slice(&crc.to_le_bytes());
        assert_eq!(parse_gat(&d).unwrap().to_bytes().unwrap(), d);
        crate::edit_fuzz::edits_hold("Gat Out of Hell", &d, 200);
    }

    /// A made-up save of the 2013 version.
    fn image() -> Vec<u8> {
        let mut d = vec![0u8; IMAGE];
        d[8..12].copy_from_slice(&IMAGE_VERSION.to_le_bytes());
        for (at, v) in [(IMAGE_CASH, 110_422_521), (IMAGE_CASH + 4, 190), (IMAGE_RESPECT, 281_750u32), (IMAGE_RESPECT + 8, 49)] {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        fix(&mut d);
        d
    }

    #[test]
    fn saves_of_the_2013_version_open() {
        let d = image();
        let mut doc = parse(&d).unwrap();
        let player = serde_json::json!({"Cash (in cents)": 110_422_521, "Data clusters": 190, "Respect level": 49, "Respect in this level": 0, "Total respect": 281_750});
        assert_eq!(doc.view["Player"], player);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Player/Data clusters", Value::from(500)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        let moved: Vec<usize> = (4..d.len()).filter(|&i| d[i] != out[i]).collect();
        assert_eq!(moved, [IMAGE_CASH + 4, IMAGE_CASH + 5]);
        assert!(!looks(&[&d[..], &[0]].concat()));
        let mut other = d.clone();
        other[8] = 0x5E;
        assert!(!looks(&other));
    }

    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(dir) = std::env::var("SR4_SAMPLES") else { return };
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let d = std::fs::read(e.path()).unwrap();
            assert!(looks(&d), "{:?}", e.path());
            let doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
        crate::edit_fuzz::edits_hold("2013 version", &image(), 30);
    }
}
