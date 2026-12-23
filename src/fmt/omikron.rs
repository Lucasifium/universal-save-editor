//! Omikron: The Nomad Soul saves (`IAM/GAMES`): the settings, then 256 places of 32,808 bytes,
//! one for each time the game was saved. A place holds the person the soul is in, the way the
//! SNEAK shows them, and then the state of the city.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Omikron: The Nomad Soul save";
const MAGIC: &[u8] = b"OMK_SAVE\x01\0\x01\0";
/// The settings, and the size of one place.
const HEADER: usize = 0xda8;
const PLACE: usize = 0x8028;
const PLACES: usize = 256;
const NAME: usize = 0x6c;
const JOB: usize = 0x8c;
const RINGS: usize = 0x112;
/// The rings from before the one that went into this save.
const RINGS_BEFORE: usize = 0x6a4;

/// Label, place and highest value.
const VALUES: [(&str, usize, i64); 9] = [
    (tx("Energy"), 0x10e, 200),
    (tx("Seteks"), 0x110, 9_999),
    (tx("Magic rings"), RINGS, 99),
    (tx("Attack"), 0x104, 200),
    (tx("Dodge"), 0x108, 200),
    (tx("Body resistance"), 0x106, 200),
    (tx("Speed"), 0x102, 200),
    (tx("Fight experience"), 0x10a, 200),
    (tx("Mana"), 0x100, 200),
];

fn text(d: &[u8], at: usize) -> String {
    let word = &d[at..at + 32];
    word[..word.iter().position(|c| *c == 0).unwrap_or(32)].iter().map(|c| char::from(*c)).collect()
}

fn short(d: &[u8], at: usize) -> i64 {
    i16::from_le_bytes([d[at], d[at + 1]]).into()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == HEADER + PLACES * PLACE && d.starts_with(MAGIC)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("This is not a save from Omikron: The Nomad Soul.".into());
    }
    let mut b = Builder::new(d);
    let used: Vec<usize> = (0..PLACES).filter(|i| d[HEADER + i * PLACE + NAME] != 0).collect();
    b.info(&["Omikron", tx("Saved games")], used.len());
    if let Some(last) = used.last() {
        b.info(&["Omikron", tx("Newest save")], text(d, HEADER + last * PLACE + NAME));
    }
    for i in used {
        let at = HEADER + i * PLACE;
        let row = format!("{}. {}", i + 1, text(d, at + NAME));
        b.info(&["Saves", &row, "Job"], text(d, at + JOB));
        for (label, place, most) in VALUES {
            let now = short(d, at + place);
            b.ranged(&["Saves", &row, label], at + place, Kind::I16, i64::from(label == "Energy").min(now), most.max(now));
        }
        if i32::from_le_bytes(d[at + RINGS_BEFORE..][..4].try_into().expect("four bytes")) as i64 == short(d, at + RINGS) + 1 {
            b.mirror_less(&["Saves", &row, "Magic rings"], at + RINGS_BEFORE, -1);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = MAGIC.to_vec();
        d.resize(HEADER + PLACES * PLACE, 0);
        let at = HEADER + PLACE;
        d[at + NAME..][..9].copy_from_slice(b"KAY'L 669");
        d[at + 0x10e] = 120;
        d[at + RINGS] = 7;
        d[at + RINGS_BEFORE] = 8;
        d
    }

    #[test]
    fn a_saved_game_changes_with_its_ring_count() {
        let (d, at) = (sample(), HEADER + PLACE);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Omikron/Saved games").unwrap(), 1);
        assert!(doc.set("/Saves/2. KAY'L 669/Energy", 201.into()).is_err());
        doc.set("/Saves/2. KAY'L 669/Energy", 200.into()).unwrap();
        doc.set("/Saves/2. KAY'L 669/Magic rings", 99.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!((new[at + 0x10e], new[at + RINGS], new[at + RINGS_BEFORE]), (200, 99, 100));
        assert_eq!(new.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
        assert!(parse(&d[1..]).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("GAMES", &sample(), 2);
    }
}
