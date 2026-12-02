//! Nioh 2 (`SAVEDATA.BIN`, 2,715,432 bytes, decrypted by `katana`): named values in the data
//! after the 0x148-byte header. Offsets (amrita, gold, level, the eight attributes and the
//! proficiency table) follow alfizari's Nioh 2 save editor (Apache-2.0), which lists them
//! from the start of the decrypted file; here they are taken from the data after the header.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Nioh 2 save";

const HEADER: usize = 0x148;
const LEN: usize = 2_715_432 - HEADER;
const AMRITA: usize = 0x7B8D0 - HEADER;
const GOLD: usize = 0x7B8D8 - HEADER;
const LEVEL: usize = 0x1C4904 - HEADER;
const ATTRS: [(&str, usize); 8] = [
    ("Constitution", 0x1C490C),
    ("Heart", 0x1C4910),
    ("Stamina", 0x1C4914),
    ("Strength", 0x1C4918),
    ("Skill", 0x1C491C),
    ("Dexterity", 0x1C4920),
    ("Magic", 0x1C4924),
    ("Courage", 0x1C4928),
];
const PROFS: [(&str, usize); 9] = [
    ("Sword", 0x1C4A8C),
    ("Dual swords", 0x1C4A98),
    ("Axe", 0x1C4AB0),
    ("Kusarigama", 0x1C4ABC),
    ("Odachi", 0x1C4AC8),
    ("Tonfa", 0x1C4AD4),
    ("Hatchet", 0x1C4AE0),
    ("Ninjutsu", 0x1C4B58),
    ("Onmyo magic", 0x1C4B64),
];

fn u32at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && (1..=9999).contains(&u32at(d, LEVEL)) && ATTRS.iter().all(|(_, a)| (1..=9999).contains(&u32at(d, a - HEADER)))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Nioh 2 save".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Character", "Amrita"], AMRITA, Kind::U64, 0, 9_999_999_999_999);
    b.ranged(&["Character", "Gold"], GOLD, Kind::U64, 0, 9_999_999_999);
    b.ranged(&["Character", "Level"], LEVEL, Kind::U32, 1, 9999);
    for (n, a) in ATTRS {
        b.ranged(&["Attributes", n], a - HEADER, Kind::U32, 1, 9999);
    }
    for (n, a) in PROFS {
        b.ranged(&["Proficiency experience", n], a - HEADER, Kind::U32, 0, 99_999_999);
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first. Edit offline only: Nioh 2 has online play, and edited values may be flagged. The save is decrypted and encrypted again for you.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made() -> Vec<u8> {
        let mut d = vec![0u8; LEN];
        d[LEVEL..LEVEL + 4].copy_from_slice(&12u32.to_le_bytes());
        for (_, a) in ATTRS {
            d[a - HEADER..a - HEADER + 4].copy_from_slice(&7u32.to_le_bytes());
        }
        d[GOLD..GOLD + 8].copy_from_slice(&5000u64.to_le_bytes());
        d
    }

    #[test]
    fn opens_and_edits_in_place() {
        let d = made();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Character/Gold").unwrap(), 5000);
        assert_eq!(doc.view.pointer("/Attributes/Magic").unwrap(), 7);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Character/Gold", serde_json::Value::from(9_999_999_999u64)).unwrap();
        doc.set("/Attributes/Heart", serde_json::Value::from(99)).unwrap();
        assert!(doc.set("/Character/Level", serde_json::Value::from(0)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(u64::from_le_bytes(out[GOLD..GOLD + 8].try_into().unwrap()), 9_999_999_999);
        assert_eq!(u32at(&out, 0x1C4910 - HEADER), 99);
    }

    #[test]
    fn other_data_is_not_taken() {
        assert!(!looks(&vec![0u8; LEN]));
        assert!(!looks(&made()[..1000]));
    }
}
