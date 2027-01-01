//! Advance Wars (GBA) flash saves (`.sav`, 64 or 128 KiB): 0x1000-byte sectors. A sector holding
//! a save has the type 0x0518 at 0x50, a save count at 8 and a 16-bit check at 6: the sum of the
//! sector's bytes (with the check itself counted as zero) plus 0xff, stored as its low byte
//! and, in the high byte, the complement of the sum's low byte. The game uses the sector with
//! the highest save count; that one is read and written.
//!
//! Offsets follow the MIT-licensed save editor in RyudoSynbios/game-tools-collection (see
//! THIRD_PARTY_NOTICES.md).
//!
//! Advance Wars 2 keeps its saves the same way: the sectors start with "2ars", and those of a save
//! have the type 0x05CC. Its coins are a u32 at 0x442 and its points a u32 at 0x446.

use super::fields::{Builder, Checksum, Kind};
use super::retro::flag;
use crate::tree::TreeDoc;

pub const KIND: &str = "Advance Wars save";
pub const KIND2: &str = "Advance Wars 2 save";
const SECTOR: usize = 0x1000;
/// The maps (group, byte, bit and name) and the campaign's missions (number, whose ranks they
/// have and where, name).
static DATA: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| crate::packed_text!("fmt/data/advance_wars.tsv"));
const COS: [&str; 12] = ["Nell", "Andy", "Max", "Olaf", "Sami", "Grit", "Kanbei", "Sonja", "Eagle", "Drake", "Sturm (campaign)", "Sturm"];
const RANKS: [&str; 6] = ["E", "D", "C", "B", "A", "S"];
const WAR_ROOM: usize = 0x52;
const NO_RANK: u8 = 0xFF;

fn check(d: &[u8], at: usize) -> u16 {
    let s = d[at..at + SECTOR].iter().enumerate().fold(0xffu32, |a, (i, &b)| if i == 6 || i == 7 { a } else { a.wrapping_add(u32::from(b)) });
    (((!s) << 8) | (s & 0xff)) as u16
}

fn valid(d: &[u8], at: usize, second: bool) -> bool {
    let known = if second { d[at..].starts_with(b"2ars") && d[at + 0x50..at + 0x52] == [0xCC, 0x05] } else { d[at + 0x50..at + 0x52] == [0x18, 0x05] };
    known && u16::from_le_bytes([d[at + 6], d[at + 7]]) == check(d, at)
}

/// The sector with the newest save, if any.
fn newest(d: &[u8], second: bool) -> Option<usize> {
    (0..0x10000usize.min(d.len())).step_by(SECTOR).filter(|&at| valid(d, at, second)).max_by_key(|&at| u32::from_le_bytes([d[at + 8], d[at + 9], d[at + 10], d[at + 11]]))
}

fn has_save(d: &[u8], second: bool) -> bool {
    (d.len() == 0x10000 || d.len() == 0x20000) && newest(d, second).is_some()
}

pub fn looks(d: &[u8]) -> bool {
    has_save(d, false)
}

pub fn looks2(d: &[u8]) -> bool {
    has_save(d, true)
}

pub fn parse2(d: &[u8]) -> Result<TreeDoc, String> {
    let at = newest(d, true).filter(|_| looks2(d)).ok_or(problem!(OtherFile, "not an Advance Wars 2 save"))?;
    let mut b = Builder::new(d);
    b.ranged(&["Save", "Coins"], at + 0x442, Kind::U32, 0, 50_000);
    b.ranged(&["Save", "Points"], at + 0x446, Kind::U32, 0, 9999);
    Ok(b.finish(KIND2, Checksum::Touched(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = newest(d, false).filter(|_| looks(d)).ok_or(problem!(OtherFile, "not an Advance Wars save"))?;
    let mut b = Builder::new(d);
    // Japanese saves keep the name in Shift-JIS: it is shown only when it is plain ASCII.
    let raw: Vec<u8> = d[at + 0x372..at + 0x37a].iter().copied().take_while(|&c| c != 0).collect();
    if !raw.is_empty() && raw.iter().all(|c| (0x20..0x7f).contains(c)) {
        b.info(&["Save", "Name"], String::from_utf8_lossy(&raw).into_owned());
    }
    b.ranged(&["Save", "Coins"], at + 0x382, Kind::U16, 0, 999);
    b.ranged(&["Save", "Points"], at + 0x386, Kind::U32, 0, 9999);
    for (who, off, bit) in [
        ("Nell", 0x560, 0), ("Andy", 0x560, 1), ("Max", 0x560, 2), ("Olaf", 0x560, 3), ("Sami", 0x560, 4), ("Grit", 0x560, 5),
        ("Kanbei", 0x560, 6), ("Sonja", 0x560, 7), ("Eagle", 0x561, 0), ("Drake", 0x561, 1), ("Sturm", 0x561, 3),
    ] {
        flag(&mut b, &["COs", who], at + off, bit);
    }
    for (name, bit) in [("Special maps", 2), ("Vs. maps", 3), ("Pre-deployed maps", 4), ("3-player maps", 5), ("4-player maps", 6), ("War Room maps", 7)] {
        flag(&mut b, &["Battle maps", name], at + 0x546, bit);
    }
    b.tick(&["Save", "Advance Campaign"], at + 0x567, Kind::U8, 0);
    let rows = |kind: &'static str| DATA.lines().map(|l| l.split('\t').collect::<Vec<_>>()).filter(move |c| c[0] == kind);
    let mut war_room = vec![];
    for c in rows("map") {
        let (byte, bit): (usize, u32) = (c[2].parse().unwrap_or(0), c[3].parse().unwrap_or(0));
        b.info(&["Maps", c[4], "Group"], c[1]);
        b.tick(&["Maps", c[4], "Unlocked"], at + byte, Kind::U8, bit);
        if c[1] == "War Room" {
            war_room.push(c[4]);
        }
    }
    let ranks: Vec<(String, u64)> = std::iter::once((crate::i18n::tx("None").to_string(), NO_RANK.into())).chain((0..).zip(RANKS).map(|(i, r)| (r.to_string(), i))).collect();
    for (table, first) in [("Campaign ranks", 0x422), ("Advance Campaign ranks", 0x4AA)] {
        for c in rows("mission") {
            let index: usize = c[1].parse().unwrap_or(0);
            // A mission that differs from one CO to the next has a place for each.
            for (co, place) in c[2].bytes().enumerate().filter(|(_, p)| p.is_ascii_digit()) {
                b.pick(&[table, c[3], ["Andy", "Max", "Sami"][co]], at + first + 4 * (index + usize::from(place - b'0')) + co, Kind::U8, &ranks);
            }
        }
    }
    let cos: Vec<(String, u64)> = (0..).zip(COS).map(|(i, c)| (c.to_string(), i)).collect();
    for (m, map) in war_room.into_iter().enumerate() {
        for place in 0..5 {
            let (record, row) = (at + WAR_ROOM + 40 * m + 8 * place, format!("{map}: {}", place + 1));
            if d[record + 2..record + 4] != [0, 0] {
                b.pick(&["War Room records", &row, "CO"], record, Kind::U16, &cos);
                b.ranged(&["War Room records", &row, "Days"], record + 2, Kind::U16, 1, 999);
                b.ranged(&["War Room records", &row, "Points"], record + 4, Kind::U16, 0, 999);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Touched(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>, touched: &[usize]) {
    let mut done = vec![];
    for &t in touched {
        let at = t & !(SECTOR - 1);
        if !done.contains(&at) && at + SECTOR <= d.len() {
            done.push(at);
            let c = check(d, at);
            d[at + 6..at + 8].copy_from_slice(&c.to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sector(d: &mut [u8], at: usize, count: u32, coins: u16) {
        d[at..at + 4].copy_from_slice(b"wars");
        d[at + 8..at + 12].copy_from_slice(&count.to_le_bytes());
        d[at + 0x50..at + 0x52].copy_from_slice(&[0x18, 0x05]);
        d[at + 0x382..at + 0x384].copy_from_slice(&coins.to_le_bytes());
        let c = check(d, at);
        d[at + 6..at + 8].copy_from_slice(&c.to_le_bytes());
    }

    fn sample() -> Vec<u8> {
        let mut d = vec![0xffu8; 0x10000];
        sector(&mut d, 0xe000, 1, 5);
        sector(&mut d, 0xf000, 2, 7);
        d
    }

    #[test]
    fn edits_the_newest_sector_only() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Save/Coins").unwrap(), 7);
        assert!(doc.set("/Save/Coins", 1000.into()).is_err());
        doc.set("/Save/Coins", 999.into()).unwrap();
        doc.set("/COs/Nell", "Yes".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(u16::from_le_bytes([out[0xf382], out[0xf383]]), 999);
        assert_eq!(out[0xf560] & 1, 1);
        assert!(valid(&out, 0xf000, false));
        assert_eq!(&out[..0xf000], &d[..0xf000]);
    }

    #[test]
    fn the_second_game_has_its_own_places() {
        let mut d = sample();
        for at in [0xe000, 0xf000] {
            d[at..at + 4].copy_from_slice(b"2ars");
            d[at + 0x50] = 0xCC;
            d[at + 0x442..at + 0x44a].copy_from_slice(&[0x2e, 0, 0, 0, 0x0f, 0x27, 0, 0]);
            let c = check(&d, at);
            d[at + 6..at + 8].copy_from_slice(&c.to_le_bytes());
        }
        assert!(!looks(&d) && looks2(&d));
        let mut doc = parse2(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((doc.view["Save"]["Coins"].as_u64(), doc.view["Save"]["Points"].as_u64()), (Some(46), Some(9999)));
        doc.set("/Save/Coins", 50_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(valid(&out, 0xf000, true));
        assert_eq!(&out[..0xf000], &d[..0xf000]);
        assert_eq!(parse2(&out).unwrap().view, doc.view);
        crate::edit_fuzz::edits_hold("second", &d, 20);
    }

    #[test]
    fn maps_ranks_and_records_sit_in_their_places() {
        let mut d = sample();
        let first = 0xf000 + WAR_ROOM + 40;
        d[first..first + 6].copy_from_slice(&[1, 0, 12, 0, 44, 1]);
        let c = check(&d, 0xf000);
        d[0xf006..0xf008].copy_from_slice(&c.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/War Room records/Moji Island: 1/Days").unwrap(), 12);
        doc.set("/War Room records/Moji Island: 1/Points", 300.into()).unwrap();
        doc.set("/Maps/Bean Island/Unlocked", false.into()).unwrap();
        doc.set("/Campaign ranks/Captain Drake!/Sami", "S".into()).unwrap();
        doc.set("/Advance Campaign ranks/Rivals!/Andy", "A".into()).unwrap();
        assert!(doc.view.pointer("/Campaign ranks/It's War!/Max").is_none());
        let out = doc.to_bytes().unwrap();
        assert!(valid(&out, 0xf000, false));
        assert_eq!((out[0xf549], out[0xf422 + 4 * 20 + 2], out[0xf4aa + 4 * 33]), (0xFD, 5, 4));
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    /// `ADVANCE_WARS_SAVES=<dir> cargo test --lib advancewars -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_saves() {
        for f in std::fs::read_dir(std::env::var("ADVANCE_WARS_SAVES").expect("ADVANCE_WARS_SAVES")).unwrap().flatten() {
            let d = std::fs::read(f.path()).unwrap();
            let Ok(mut doc) = parse(&d) else { println!("no: {:?}", f.file_name()); continue };
            assert_eq!(doc.to_bytes().unwrap(), d);
            let fields: Vec<String> = doc.editable.iter().map(|(p, _)| p.to_string()).collect();
            let mut n = 0;
            for p in &fields {
                let new = match doc.view.pointer(p).unwrap().clone() {
                    serde_json::Value::Bool(v) => (!v).into(),
                    serde_json::Value::String(v) => if v == "Yes" { "No".into() } else if v == "No" { "Yes".into() } else { "S".into() },
                    v => serde_json::Value::from(v.as_i64().unwrap() + 1),
                };
                n += usize::from(doc.set(p, new).is_ok());
            }
            let out = doc.to_bytes().unwrap();
            assert_eq!(doc.view, parse(&out).unwrap().view);
            println!("{:?}: {n} of {} edited, {} bytes", f.file_name(), fields.len(), out.iter().zip(&d).filter(|(a, b)| a != b).count());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
