//! The Last Remnant (PC, original release): `savegame00` and up in `Documents\My Games\The Last Remnant\...\Save`,
//! a plain 1,719,936-byte file that starts with the magic `SAVE` (53 41 56 45). The SHA-1 of everything from
//! byte 0x20 is stored at 0x0C.
//!
//! The offsets follow the public documentation of the layout in the MIT-licensed TLR Save Editor (gold, lifetime
//! gold, Battle Rank and its experience, play time, kills, Mr. Diggs attempts); they were checked against a
//! public save here.
//!
//! The item table has a 12-byte record for each of the game's 1,705 items: the item's id (u32), how many are held
//! (u8, at most 100), a mark set once the item was found (u8), its place in the bag's order of finding (u16) and
//! an unused u32. An item found for the first time gets the mark and the next free place among its kind.

use super::fields::{Builder, Checksum, Kind};
use super::lastremnant_items::ITEMS;
use crate::tree::TreeDoc;
use sha1::{Digest, Sha1};
use std::sync::Arc;

pub const KIND: &str = "The Last Remnant save";
const SIZE: usize = 1_719_936;
const SUM_AT: usize = 0x0C;
const DATA_FROM: usize = 0x20;

const TABLE: usize = 0x209EC;
const RECORD: usize = 12;
/// The most of one item the bag holds.
pub const STACK: i64 = 100;
/// Where each kind of item starts in the table, with the first id of that kind.
const KINDS: [(usize, u32); 4] = [(0, 0x89_0000), (60, 0x8B_0000), (454, 0x8A_0000), (1287, 0x88_0000)];
const RECORDS: usize = 1705;
/// Items never found keep a place of 0x1000 or more (or 0xFFFF); the ones given out in play are below it.
const PLACES: u16 = 0x1000;

/// The kind (an index into `KINDS`) of the item at `row`.
fn kind_of(row: usize) -> usize {
    KINDS.iter().rposition(|k| k.0 <= row).unwrap_or(0)
}

fn u16_at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

/// Whether every record of the table holds the id it should.
fn table_fits(d: &[u8]) -> bool {
    (0..RECORDS).all(|row| {
        let (first, id) = KINDS[kind_of(row)];
        let at = TABLE + row * RECORD;
        d[at..at + 4] == (id + (row - first) as u32).to_le_bytes()
    })
}

/// Writes the chosen counts; an item found for the first time is marked and put after the others of its kind.
fn set_items(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (row, n) in chosen {
        let row: usize = row.parse().map_err(|_| "This item isn't in the save")?;
        let n: u8 = n.parse().map_err(|_| "This value is out of range")?;
        let at = TABLE + row * RECORD;
        if n > 0 && (d[at + 5] == 0 || u16_at(d, at + 6) == u16::MAX) {
            let kind = kind_of(row);
            let end = KINDS.get(kind + 1).map_or(RECORDS, |k| k.0);
            let place = (KINDS[kind].0..end).map(|r| u16_at(d, TABLE + r * RECORD + 6)).filter(|p| *p < PLACES).max().map_or(0, |p| p + 1);
            d[at + 5] |= 1;
            d[at + 6..at + 8].copy_from_slice(&place.to_le_bytes());
        }
        d[at + 4] = n;
    }
    Ok(())
}

/// The group of the screen a kind of item in `ITEMS` goes to, and whether one not held can be added.
fn group(kind: char) -> (&'static str, bool) {
    match kind {
        'C' => ("Consumables", true),
        'M' => ("Materials", true),
        'P' => ("Monster parts", true),
        'T' => ("Captured monsters", true),
        'R' => ("Recipes", true),
        _ => ("Other finds", false),
    }
}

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
    if table_fits(d) {
        for (row, &(name, kind)) in ITEMS.iter().enumerate() {
            let held = i64::from(d[TABLE + row * RECORD + 4]);
            let (group, add) = group(kind);
            if held > 0 || add {
                // One is enough of a recipe. An item once held can't be taken away.
                let most = if kind == 'R' { 1 } else { STACK };
                b.count(&[group, name], held, i64::from(held > 0), most.max(held), row.to_string());
            }
        }
    }
    Ok(b.finish_with(KIND, Checksum::Custom(fix), Some(set_items)).with_note(crate::i18n::tx("Close the game first. The save's SHA-1 check value is written again for you.")))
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

    fn with_table() -> Vec<u8> {
        let mut d = sample();
        for row in 0..RECORDS {
            let (first, id) = KINDS[kind_of(row)];
            let at = TABLE + row * RECORD;
            d[at..at + 4].copy_from_slice(&(id + (row - first) as u32).to_le_bytes());
            d[at + 6..at + 8].copy_from_slice(&0x2000u16.to_le_bytes());
        }
        // Three Cureleaf, found first.
        d[TABLE + 4..TABLE + 8].copy_from_slice(&[3, 3, 0, 0]);
        fix(&mut d);
        d
    }

    #[test]
    fn items_are_set_and_added() {
        assert!(parse(&sample()).unwrap().view.get("Consumables").is_none(), "no items without a table that fits");
        let d = with_table();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Consumables/Cureleaf"), Some(&Value::from(3)));
        assert!(doc.view.get("Other finds").is_none(), "finds not held are left out");
        for (p, n) in [("/Consumables/Cureleaf", 100), ("/Consumables/Cureroot", 5), ("/Consumables/Curebulb", 2), ("/Materials/Copper Ore", 9), ("/Captured monsters/Captured Jhana Fighter", 1)] {
            doc.set(p, Value::from(n)).unwrap();
        }
        assert!(doc.set("/Consumables/Cureleaf", Value::from(101)).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(out[TABLE + 4..TABLE + 8], [100, 3, 0, 0]);
        assert_eq!(out[TABLE + 16..TABLE + 20], [5, 1, 1, 0], "marked and placed second");
        assert_eq!(out[TABLE + 28..TABLE + 32], [2, 1, 2, 0]);
        assert_eq!(out[TABLE + 60 * RECORD + 4..][..4], [1, 1, 0, 0], "each kind counts its own places");
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Materials/Copper Ore"), Some(&Value::from(9)));
        assert!(parse(&out).unwrap().set("/Consumables/Cureleaf", Value::from(0)).is_err(), "what is held can't be taken away");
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
        let all: Vec<String> = doc.editable.iter().map(|(p, _)| p.to_string()).filter(|p| ["/Consumables/", "/Materials/", "/Monster parts/", "/Captured monsters/", "/Recipes/"].iter().any(|g| p.starts_with(g))).collect();
        assert!(all.len() > 1000);
        for p in &all {
            let most = if p.starts_with("/Recipes/") { 1 } else { STACK };
            if doc.view.pointer(p).and_then(Value::as_i64).is_some_and(|n| n < most) {
                doc.set(p, Value::from(most)).unwrap();
            }
        }
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        if let Ok(to) = std::env::var("LASTREMNANT_OUT") {
            std::fs::write(to, out).unwrap();
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
