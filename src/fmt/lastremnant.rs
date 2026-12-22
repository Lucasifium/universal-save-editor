//! The Last Remnant (PC, original release): `savegame00` and up in `Documents\My Games\The Last Remnant\...\Save`,
//! a plain 1,719,936-byte file that starts with the magic `SAVE` (53 41 56 45). The SHA-1 of everything from
//! byte 0x20 is stored at 0x0C.
//!
//! The offsets follow the public documentation of the layout in the MIT-licensed TLR Save Editor (gold, lifetime
//! gold, Battle Rank and its experience, play time, kills, Mr. Diggs attempts); they were checked against a
//! public save here.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use sha1::{Digest, Sha1};

pub const KIND: &str = "The Last Remnant save";
const SIZE: usize = 1_719_936;
const SUM_AT: usize = 0x0C;
const DATA_FROM: usize = 0x20;

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(b"SAVE") && Sha1::digest(&d[DATA_FROM..]).as_slice() == &d[SUM_AT..DATA_FROM]
}

fn fix(d: &mut Vec<u8>) {
    if d.len() == SIZE {
        let sum = Sha1::digest(&d[DATA_FROM..]);
        d[SUM_AT..DATA_FROM].copy_from_slice(&sum);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Last Remnant save".into());
    }
    let mut b = Builder::new(d);
    let g = "Player";
    b.ranged(&[g, "Gold"], 0x1D978, Kind::I32, 0, 2_147_483_647);
    b.ranged(&[g, "Gold earned in total"], 0x25A5A, Kind::I32, 0, 2_147_483_647);
    b.ranged(&[g, "Battle Rank"], 0x259DD, Kind::I16, 0, 32_767);
    b.mirror(&[g, "Battle Rank"], 0x28);
    b.ranged(&[g, "Battle Rank experience"], 0x259DF, Kind::I16, 0, 499);
    b.ranged(&[g, "Play time (seconds)"], 0x4F4C, Kind::I32, 0, 2_147_483_647);
    b.ranged(&[g, "Monsters defeated"], 0x1D2DA, Kind::U16, 0, 65_535);
    b.ranged(&["Mr. Diggs", "Attempts"], 0x4F5C, Kind::I32, 0, 999_999);
    b.ranged(&["Mr. Diggs", "Most attempts allowed"], 0x4F60, Kind::I32, 0, 999_999);
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the game first. The save's SHA-1 check value is written again for you.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    pub(crate) fn sample() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        d[..4].copy_from_slice(b"SAVE");
        d[0x1D978..0x1D97C].copy_from_slice(&97_461_417i32.to_le_bytes());
        d[0x25A5A..0x25A5E].copy_from_slice(&309_256i32.to_le_bytes());
        d[0x259DD..0x259DF].copy_from_slice(&57i16.to_le_bytes());
        d[0x28..0x2A].copy_from_slice(&57i16.to_le_bytes());
        d[0x259DF..0x259E1].copy_from_slice(&333i16.to_le_bytes());
        d[0x4F4C..0x4F50].copy_from_slice(&76_037i32.to_le_bytes());
        d[0x1D2DA..0x1D2DC].copy_from_slice(&2716u16.to_le_bytes());
        d[0x4F5C..0x4F60].copy_from_slice(&5i32.to_le_bytes());
        fix(&mut d);
        d
    }

    #[test]
    fn values_are_read_and_the_check_value_follows_an_edit() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d, "an unedited save is written back as it was");
        let v = doc.view_and_editable().0.clone();
        assert_eq!(v.pointer("/Player/Gold"), Some(&Value::from(97_461_417)));
        assert_eq!(v.pointer("/Player/Battle Rank"), Some(&Value::from(57)));
        assert_eq!(v.pointer("/Player/Monsters defeated"), Some(&Value::from(2716)));
        doc.set("/Player/Gold", Value::from(1_000)).unwrap();
        doc.set("/Player/Battle Rank", Value::from(99)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out), "the check value is right after an edit");
        assert_eq!(i32::from_le_bytes(out[0x1D978..0x1D97C].try_into().unwrap()), 1_000);
        assert_eq!(i16::from_le_bytes(out[0x28..0x2A].try_into().unwrap()), 99, "the load screen's copy follows");
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample();
        assert!(!looks(&d[..SIZE - 1]));
        d[100] ^= 1;
        assert!(!looks(&d), "a wrong check value is refused");
        assert!(parse(b"SAVE").is_err());
    }

    #[test]
    fn public_sample_if_given() {
        let Ok(path) = std::env::var("LASTREMNANT_SAMPLE") else { return };
        let d = std::fs::read(path).unwrap();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Player/Gold", Value::from(123_456)).unwrap();
        assert!(looks(&doc.to_bytes().unwrap()));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
