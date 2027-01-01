//! Saves of Beyond Good & Evil (2003) on PC, slot0.sav to slot4.sav. A record of 15,992 bytes
//! comes first, then every photo Jade has taken as a JPEG picture. The end of the record says
//! where each picture ends, so the last one gives the length of the file. There is no checksum.
//! On PlayStation 2 the record is the same and the file always has the same length.
//!
//! The GameCube game keeps its slots in one .gci, 0x23A00 bytes apart, each with the same record
//! (big-endian) and room for the photos behind it.

use super::bytes::{be32, u32_at};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Beyond Good & Evil save";

const RECORD: usize = 0x3e78;
/// Seconds played, as a decimal. The same number stands in sally.idx for the list of saves.
const PLAYED: usize = 0xd4c;
const UNITS: usize = 0x380c;
const LAST_PHOTO: usize = 0x3e70;
/// The file of a PlayStation 2 save, with room for the photos.
const PS2_LEN: usize = 0x64000;
/// How many of each thing Jade holds, a u32 each. The order is that of the PlayStation 3 edition.
const ITEMS: [(&str, usize, i64); 8] = [
    ("K-bups", 0xa88, OPEN),
    ("Starkos", 0xaa4, OPEN),
    ("PA-1", 0xa9c, OPEN),
    ("Pearls", 0xae0, 88),
    ("Hovercraft: Meca-Impulser", 0xbf4, OPEN),
    ("Hovercraft: P-O-D", 0xbf8, OPEN),
    ("Hovercraft: Set of pods", 0xbfc, OPEN),
    ("Hovercraft: Boost", 0xc50, OPEN),
];
/// Numbers that are the same in every save.
const FIXED: [(usize, u32); 6] = [(4, 12), (8, 8), (0x31c, 12), (0x350, 12), (0x390, 12), (0x3e4, 12)];

const KIND_GC: &str = "Beyond Good & Evil (GameCube) save";
const GC_LEN: usize = 0x6E040;
const GC_SLOTS: std::ops::Range<usize> = 0x2304..0x6CD04;
const GC_SLOT: usize = 0x23A00;

/// The number and start of every slot in use on a GameCube memory card.
fn gamecube_slots(d: &[u8]) -> Vec<(usize, usize)> {
    if d.len() != GC_LEN || !d.starts_with(b"GGE") {
        return vec![];
    }
    let used = |at: usize| FIXED.iter().all(|(o, v)| be32(d, at + o) == *v) && be32(d, at + LAST_PHOTO) as usize <= GC_SLOT - RECORD;
    GC_SLOTS.step_by(GC_SLOT).enumerate().filter(|(_, at)| used(*at)).map(|(i, at)| (i + 1, at)).collect()
}

fn parse_gamecube(d: &[u8], slots: &[(usize, usize)]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    b.big_endian = true;
    b.info(&["Info", "Slots in use"], slots.len());
    for (i, at) in slots {
        let slot = format!("Slot {i}");
        b.ranged(&[&slot, tx("Units")], at + UNITS, Kind::I32, 0, OPEN);
        for (name, off, most) in ITEMS {
            b.ranged(&[&slot, "Items", name], at + off, Kind::U32, 0, most);
        }
        let seconds = f32::from_bits(be32(d, at + PLAYED));
        if (0.0..36_000_000.0).contains(&seconds) {
            b.info(&[&slot, tx("Hours played")], (f64::from(seconds) / 360.0).round() / 10.0);
        }
    }
    Ok(b.finish(KIND_GC, Checksum::None).with_note(tx("Close the emulator first.")))
}

pub fn looks(d: &[u8]) -> bool {
    let photos = |n: u32| if d.len() == PS2_LEN { n as usize <= PS2_LEN - RECORD } else { n as usize == d.len() - RECORD };
    !gamecube_slots(d).is_empty() || d.len() >= RECORD && FIXED.iter().all(|(at, v)| u32_at(d, *at) == Some(*v)) && u32_at(d, LAST_PHOTO).is_some_and(photos)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Beyond Good & Evil save").into());
    }
    let slots = gamecube_slots(d);
    if !slots.is_empty() {
        return parse_gamecube(d, &slots);
    }
    let mut b = Builder::new(d);
    b.ranged(&["Player", tx("Units")], UNITS, Kind::I32, 0, OPEN);
    for (name, at, most) in ITEMS {
        b.ranged(&["Items", name], at, Kind::U32, 0, most);
    }
    let played = u32_at(d, PLAYED).map(f32::from_bits).filter(|s| (0.0..36_000_000.0).contains(s));
    if let Some(seconds) = played {
        b.info(&["Player", tx("Hours played")], (f64::from(seconds) / 360.0).round() / 10.0);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; RECORD];
        for (at, v) in FIXED.into_iter().chain([(0, 3), (PLAYED, 4500f32.to_bits()), (UNITS, 3400), (LAST_PHOTO, 6)]) {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        d.extend([0xff, 0xd8, 0xff, 0xe0, 0xff, 0xd9]);
        d
    }

    #[test]
    fn units_change_alone() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Player"], serde_json::json!({ "Units": 3400, "Hours played": 1.3 }));
        doc.set("/Player/Units", 50_000.into()).unwrap();
        doc.set("/Items/Pearls", 88.into()).unwrap();
        assert!(doc.set("/Items/Pearls", 89.into()).is_err());
        let mut want = d;
        want[0xae0] = 88;
        want[UNITS..UNITS + 4].copy_from_slice(&50_000u32.to_le_bytes());
        assert_eq!(doc.to_bytes().unwrap(), want);
    }

    #[test]
    fn a_save_with_a_photo_cut_short_is_left_alone() {
        let d = sample();
        assert!(!looks(&d[..d.len() - 1]) && !looks(&d[..RECORD]) && !looks(&[]));
    }

    #[test]
    fn a_playstation_2_save_has_a_fixed_length() {
        let mut d = sample();
        d.resize(PS2_LEN, 0);
        assert!(looks(&d));
        d[LAST_PHOTO..LAST_PHOTO + 4].copy_from_slice(&(PS2_LEN as u32).to_le_bytes());
        assert!(!looks(&d));
    }

    fn gamecube_sample() -> Vec<u8> {
        let mut d = vec![0; GC_LEN];
        d[..3].copy_from_slice(b"GGE");
        for slot in [0, 1] {
            for (at, v) in FIXED.into_iter().chain([(PLAYED, 4500f32.to_bits()), (UNITS, 3400), (LAST_PHOTO, 6)]) {
                let at = GC_SLOTS.start + slot * GC_SLOT + at;
                d[at..at + 4].copy_from_slice(&v.to_be_bytes());
            }
        }
        d
    }

    #[test]
    fn gamecube_slots_read_and_edit() {
        let d = gamecube_sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (KIND_GC, d.clone()));
        assert_eq!((&doc.view["Slot 2"]["Units"], &doc.view["Slot 2"]["Hours played"], &doc.view["Slot 2"]["Items"]["PA-1"]), (&3400.into(), &1.3.into(), &0.into()));
        assert!(doc.view.get("Slot 3").is_none());
        doc.set("/Slot 2/Units", 50_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(be32(&out, GC_SLOTS.start + GC_SLOT + UNITS), 50_000);
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        assert!(!looks(&vec![0; GC_LEN]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("gamecube.gci", &gamecube_sample(), 20);
        crate::edit_fuzz::edits_hold("slot0.sav", &sample(), 20);
    }
}
