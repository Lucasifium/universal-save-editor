//! Saves ScummVM writes for two adventure games, read once the gzip layer is off: Beneath a Steel Sky
//! (`SKY-VM.<number>`), every script variable of the game in turn, and I Have No Mouth, and I Must
//! Scream (`ihnm.s<number>`). The layouts and the names of the variables come from the ScummVM
//! project (GPL-3.0-or-later).

use super::bytes::{size_be_at, u32_at};
use super::carried::{AWAY, CARRIED};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

const MOST: usize = 4 << 20;

pub const SKY: &str = "Beneath a Steel Sky save";
/// Version of the save and of the CD game, behind the size.
const SKY_HEAD: [u32; 2] = [6, 372];
const VARIABLES: usize = 28;
/// The number of the first of 30 variables, each for one item: its number, or 0.
const BAG: usize = 69;
const ITEMS: [(usize, &str, u32); 13] = [
    (0, "Crowbar", 63), (1, "Sandwich", 64), (2, "Spanner", 65), (3, "Joey's board", 66), (4, "City card", 8), (5, "Shades", 9), (6, "Putty", 10),
    (7, "Light bulb", 11), (10, "Secateurs", 36), (12, "Brick", 42), (13, "Anita's card", 71), (17, "Tongs", 43), (20, "Rope", 37),
];

pub const IHNM: &str = "I Have No Mouth, and I Must Scream save";
const IHNM_HEAD: &[u8] = b"SAGA\0\0\0\0\x08\0\0\0";
const THUMB: usize = 120;
const PEOPLE: [&str; 5] = ["Gorrister", "Ellen", "Benny", "Nimdok", "Ted"];

fn is_sky(o: &[u8]) -> bool {
    super::bytes::size_at(o, 0) == Some(o.len()) && [u32_at(o, 4), u32_at(o, 8)] == SKY_HEAD.map(Some)
}

pub fn looks(d: &[u8]) -> bool {
    is_sky(d) || d.starts_with(IHNM_HEAD)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    let kind = if is_sky(d) {
        for (slot, item, id) in ITEMS {
            b.pick(&["Inventory", item, "Where"], VARIABLES + 4 * (BAG + slot), Kind::U32, &[(AWAY.into(), 0), (CARRIED.into(), id.into())]);
        }
        SKY
    } else if d.starts_with(IHNM_HEAD) {
        ihnm(d, &mut b).ok_or(problem!(CutOff))?;
        IHNM
    } else {
        return Err(problem!(Layout, "this game is not known").into());
    };
    Ok(b.finish(kind, Checksum::None))
}

fn ihnm(o: &[u8], b: &mut Builder) -> Option<()> {
    // The picture, the date and time, then scene, chapter, music, scene and the story's flags.
    let start = THUMB + size_be_at(o, THUMB + 4).filter(|n| *n < MOST)? + 10;
    let flags = start + 24;
    b.info(&["Chapter"], u32_at(o, start + 4)?);
    for (i, name) in PEOPLE.iter().enumerate() {
        b.ranged(&["Barometer", name], flags + 4 + 2 * (i + 1), Kind::I16, 0, OPEN);
    }
    b.tick(&["Story", "Gorrister won"], flags, Kind::U32, 0);
    b.tick(&["Story", "Gorrister failed but lives"], flags, Kind::U32, 1);
    Some(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn words(w: &[u32]) -> Vec<u8> {
        w.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    pub fn sky() -> Vec<u8> {
        let mut o = words(&[6000, 6, 372, 0, 0, 0, 0]);
        o.resize(6000, 0);
        crate::fmt::bytes::put32(&mut o, VARIABLES + 4 * (BAG + 1), 64);
        o
    }

    pub fn ihnm_sample() -> Vec<u8> {
        let mut o = IHNM_HEAD.to_vec();
        o.resize(THUMB, 0);
        o.extend(b"THMB\0\0\0\x20");
        o.resize(THUMB + 32 + 10, 0);
        o.extend(words(&[56, 3, 0, 2, u32::MAX, 56, 69]));
        o.extend([0u16, 500, 0, 370, 0, 0, 0, 0, 1, 16384].iter().flat_map(|v| v.to_le_bytes()));
        o.extend([0; 60]);
        o
    }

    #[test]
    fn values_change() {
        for (d, path, from, to) in [
            (sky(), "/Inventory/Sandwich/Where", CARRIED.into(), AWAY.into()),
            (sky(), "/Inventory/Rope/Where", AWAY.into(), serde_json::Value::from(CARRIED)),
            (ihnm_sample(), "/Barometer/Benny", 370.into(), 500.into()),
            (ihnm_sample(), "/Story/Gorrister won", true.into(), false.into()),
        ] {
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer(path), Some(&from), "{path}");
            doc.set(path, to).unwrap();
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sky(), 30);
        crate::edit_fuzz::edits_hold("sample", &ihnm_sample(), 30);
    }
}
