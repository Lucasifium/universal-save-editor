//! Megadimension Neptunia VII and VIIR (`savelistNNNN_game.bin`, each game's always of one size).
//! The saves are plain data with no checksum. The credits are at a fixed place. One table lists the
//! characters who have joined, in the order they did, with their level. A second table has a place
//! for every character number, with the experience and the HP and SP they have left.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

struct Layout {
    kind: &'static str,
    len: usize,
    credits: usize,
    /// The characters who joined: number at 4, and again just before the level.
    joined: (usize, usize),
    level: usize,
    /// One place per character number: HP, experience at 8, SP at 0x10.
    stats: (usize, usize),
    top_level: i64,
}

const LAYOUTS: [Layout; 2] = [
    Layout { kind: "Megadimension Neptunia VII save", len: 686_904, credits: 0x10FA8, joined: (0x388, 0xD0), level: 0x1A, stats: (0x3788, 0x2C0), top_level: 99 },
    Layout { kind: "Megadimension Neptunia VIIR save", len: 1_138_680, credits: 0xEEE0, joined: (0x5B8, 0xA8), level: 0x1C, stats: (0x1AB8, 0x358), top_level: 999 },
];

/// The most characters either game has shown is 24.
const PLACES: usize = 24;

const NAMES: [&str; 12] =
    ["Neptune", "Noire", "Blanc", "Vert", "Nepgear", "Uni", "Rom", "Ram", "IF", "Compa", "Uzume", "Older Neptune"];

fn u16_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?).into())
}

/// The character numbers in the order they joined, and where each record is.
fn joined(d: &[u8], l: &Layout) -> Option<Vec<(usize, usize)>> {
    let mut out: Vec<(usize, usize)> = vec![];
    for i in 0..PLACES {
        let at = l.joined.0 + i * l.joined.1;
        let id = u16_at(d, at + 4)?;
        if id == 0 {
            break;
        }
        let level = u16_at(d, at + l.level)?;
        if id > PLACES || u16_at(d, at + l.level - 2)? != id || !(1..=999).contains(&level) || out.iter().any(|o| o.0 == id) {
            return None;
        }
        out.push((id, at));
    }
    (!out.is_empty()).then_some(out)
}

fn layout(d: &[u8]) -> Option<&'static Layout> {
    LAYOUTS.iter().find(|l| l.len == d.len()).filter(|l| joined(d, l).is_some())
}

pub fn looks(d: &[u8]) -> bool {
    layout(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "not a Megadimension Neptunia save";
    let l = layout(d).ok_or(bad)?;
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Credits"], l.credits, Kind::U32, 0, 99_999_999);
    for (id, at) in joined(d, l).ok_or(bad)? {
        let name = NAMES.get(id - 1).map_or_else(|| format!("Character {id}"), |n| (*n).to_string());
        let stats = l.stats.0 + (id - 1) * l.stats.1;
        b.ranged(&["Characters", &name, "Level"], at + l.level, Kind::U16, 1, l.top_level);
        b.ranged(&["Characters", &name, "Experience"], stats + 8, Kind::U32, 0, 2_000_000_000);
        b.ranged(&["Characters", &name, "HP"], stats, Kind::U32, 0, 999_999);
        b.ranged(&["Characters", &name, "SP"], stats + 0x10, Kind::U32, 0, 99_999);
    }
    Ok(b.finish(l.kind, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(l: &Layout) -> Vec<u8> {
        let mut d = vec![0u8; l.len];
        d[l.credits..l.credits + 2].copy_from_slice(&5000u16.to_le_bytes());
        for (i, id) in [1u8, 5, 14].into_iter().enumerate() {
            let at = l.joined.0 + i * l.joined.1;
            d[at + 4] = id;
            d[at + l.level - 2] = id;
            d[at + l.level] = 20 + id;
            let stats = l.stats.0 + usize::from(id - 1) * l.stats.1;
            d[stats] = 100 + id;
            d[stats + 8] = 50 + id;
        }
        d
    }

    #[test]
    fn characters_keep_their_numbers() {
        for l in &LAYOUTS {
            let d = made(l);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, l.kind);
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Party/Credits").unwrap(), 5000);
            assert_eq!(doc.view.pointer("/Characters/Nepgear/Level").unwrap(), 25);
            assert_eq!(doc.view.pointer("/Characters/Character 14/Experience").unwrap(), 64);
            doc.set("/Characters/Nepgear/HP", 1500.into()).unwrap();
            assert!(doc.set("/Characters/Nepgear/Level", (l.top_level + 1).into()).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!(u16_at(&out, l.stats.0 + 4 * l.stats.1), Some(1500));
            assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        }
    }

    #[test]
    fn other_files_are_not_taken() {
        for l in &LAYOUTS {
            assert!(!looks(&vec![0u8; l.len]));
            let mut d = made(l);
            // The same character twice.
            d[l.joined.0 + l.joined.1 + 4] = 1;
            d[l.joined.0 + l.joined.1 + l.level - 2] = 1;
            assert!(!looks(&d));
            assert!(!looks(&made(l)[..5000]));
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(&LAYOUTS[0]), 30);
    }
}
