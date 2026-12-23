//! Stranger of Paradise: Final Fantasy Origin (`SAVEDATA.BIN`, 6,216,976 bytes, decrypted by `katana`): named values
//! in the data after the 0x100-byte header.
//!
//! - Items: 0x148-byte slots from 0x1684F0: the item's number twice (u32), how many (u16), 1 (u16).
//! - Jobs: five characters with 42 jobs each from 0x597B58, experience as u32 + u32 of zeros. Jack's job points are
//!   42 u32 from 0x2F179C.
//! - Rift Labyrinth: gil at 0x5958; the bag has 50 item numbers from 0x67B4 and their 50 counts (8 bytes each) from
//!   0x687C.

use super::fields::{Builder, Checksum, Kind};
use super::sopffo_items::{CRESTS, MATERIALS, RIFT};
use crate::tree::TreeDoc;

pub const KIND: &str = "Stranger of Paradise save";
const SIZE: usize = 0x5E_DC10;

const SLOTS: usize = 0x16_84F0;
const SLOT: usize = 0x148;
const SLOT_COUNT: usize = 4801;
/// The game keeps this many of a material.
const STACK: i64 = 9999;

const HEROES: [&str; 5] = ["Jack", "Ash", "Jed", "Neon", "Sophia"];
const EXPERIENCE: usize = 0x59_7B58;
const JOB_POINTS: usize = 0x2F_179C;
const JOB_SLOTS: usize = 42;
/// Job names in the order of the save; places without a job are empty.
const JOBS: [&str; 39] = [
    "", "", "Swordfighter", "Swordsman", "Ronin", "Pugilist", "Marauder", "", "Mage", "Duelist", "Lancer", "Marksman", "Warrior", "Knight",
    "Berserker", "Thief", "Ninja", "Monk", "White Mage", "Black Mage", "Red Mage", "Dragoon", "Hunter", "Samurai", "Dark Knight", "Paladin", "",
    "Assassin", "Liberator", "Breaker", "Void Knight", "Tyrant", "Gambler", "Sage", "Cyclic Warrior", "Pilgrim", "Evoker", "Summoner", "Blue Mage",
];

const MONEY: [(&str, usize); 4] = [("Gil", 0x5958), ("Dragon Treasure", 0x5E_B0AC), ("Void Treasure", 0x5E_BAC0), ("Manikin Material", 0x5E_BE2C)];
const RIFT_IDS: usize = 0x67B4;
const RIFT_COUNTS: usize = 0x687C;

fn u32_at(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn u16_at(d: &[u8], at: usize) -> i64 {
    d.get(at..at + 2).map_or(0, |b| i64::from(u16::from_le_bytes([b[0], b[1]])))
}

/// A slot save of the last game version.
pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && u32_at(d, 0) == 0 && u32_at(d, 8) == 0x2301_3100 && u32_at(d, 0x14) == 11
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Stranger of Paradise save".into());
    }
    let mut b = Builder::new(d);
    // Money the player has not come across yet stays out.
    for (name, at) in MONEY {
        let held = i64::from(u32_at(d, at));
        if held > 0 {
            b.ranged(&["Money", name], at, Kind::U32, 1, held.max(999_999));
        }
    }
    let mut seen = std::collections::HashSet::new();
    for at in (0..SLOT_COUNT).map(|i| SLOTS + i * SLOT) {
        let id = u32_at(d, at);
        let held = u16_at(d, at + 8);
        if id == 0 || id != u32_at(d, at + 4) || held == 0 || u16_at(d, at + 10) != 1 {
            continue;
        }
        let find = |list: &'static [(u32, &'static str)]| list.iter().find(|x| x.0 == id).map(|x| x.1);
        let (group, name) = match (find(MATERIALS), find(CRESTS)) {
            (Some(n), _) => ("Materials", n),
            (_, Some(n)) => ("Crests", n),
            _ => continue,
        };
        if seen.insert(id) {
            b.ranged(&[group, name], at + 8, Kind::U16, 1, held.max(STACK));
        }
    }
    for (job, name) in JOBS.iter().enumerate().filter(|(_, n)| !n.is_empty()) {
        for (hero, who) in HEROES.iter().enumerate() {
            let at = EXPERIENCE + (hero * JOB_SLOTS + job) * 8;
            let held = i64::from(u32_at(d, at));
            // Only jobs that have been used.
            if held == 0 && !(hero == 0 && u32_at(d, JOB_POINTS + job * 4) > 0) {
                continue;
            }
            // Without any, the job would no longer be listed.
            b.ranged(&["Jobs", name, who], at, Kind::U32, i64::from(held > 0), held.max(99_999_999));
            if hero == 0 {
                let points = JOB_POINTS + job * 4;
                b.ranged(&["Jobs", name, "Job points"], points, Kind::U32, 0, i64::from(u32_at(d, points)).max(99));
            }
        }
    }
    let mut in_bag = std::collections::HashMap::new();
    for i in 0..50 {
        let id = u32_at(d, RIFT_IDS + i * 4);
        let at = RIFT_COUNTS + i * 8;
        let held = i64::from(u32_at(d, at));
        if let Some(&(_, name)) = RIFT.iter().find(|x| x.0 == id && held > 0) {
            let n = in_bag.entry(name).or_insert(0);
            *n += 1;
            let label = if *n > 1 { format!("{name} #{n}") } else { name.to_string() };
            b.ranged(&["Rift Labyrinth", &label], at, Kind::U32, 1, held.max(999_999));
        }
    }
    if b.is_empty() {
        return Err("a new game without anything to change yet".into());
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        let mut put = |at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(8, 0x2301_3100);
        put(0x14, 11);
        put(0x5958, 500);
        for (i, (id, n)) in [(0xfe5du32, 12u32), (0x5e7, 5), (0xa3c6, 3)].into_iter().enumerate() {
            let at = SLOTS + i * SLOT;
            put(at, id);
            put(at + 4, id);
            put(at + 8, n | 1 << 16);
        }
        put(EXPERIENCE + 2 * 8, 4000);
        put(EXPERIENCE + (3 * JOB_SLOTS + 2) * 8, 900);
        put(JOB_POINTS + 2 * 4, 7);
        put(RIFT_IDS + 4, 0x5e7);
        put(RIFT_COUNTS + 8, 6);
        d
    }

    #[test]
    fn values_are_read_and_set() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Materials"], serde_json::json!({"Dim Sphere": 12}));
        for (p, n) in [("/Money/Gil", 999_999), ("/Materials/Dim Sphere", 9999), ("/Crests/Swordfighter's Crest", 40), ("/Jobs/Swordfighter/Neon", 99_999_999), ("/Jobs/Swordfighter/Job points", 99), ("/Rift Labyrinth/Potion", 60)] {
            doc.set(p, Value::from(n)).unwrap();
        }
        assert!(doc.set("/Materials/Dim Sphere", Value::from(10_000)).is_err());
        assert!(doc.set("/Materials/Dim Sphere", Value::from(0)).is_err(), "an empty slot would keep its item");
        assert!(doc.view.pointer("/Money/Dragon Treasure").is_none());
        let out = doc.to_bytes().unwrap();
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 12);
    }

    #[test]
    fn other_files_are_refused() {
        let d = sample();
        assert!(parse(&d[..SIZE - 1]).is_err());
        assert!(parse(&vec![0; SIZE]).is_err());
    }

    /// SOP_SAMPLE = an encrypted SAVEDATA.BIN.
    #[test]
    fn public_sample_if_given() {
        use crate::fmt::katana;
        let Ok(path) = std::env::var("SOP_SAMPLE") else { return };
        let file = std::fs::read(path).unwrap();
        let (kind, plain) = katana::open(&file).unwrap();
        let d = katana::content(kind, &plain);
        let mut doc = parse(&d).unwrap();
        assert_eq!(katana::close(kind, &plain, &doc.to_bytes().unwrap()).unwrap(), file);
        for p in doc.editable.iter().map(|(p, _)| p.to_string()).collect::<Vec<_>>() {
            doc.set(&p, Value::from(7)).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        if let Ok(to) = std::env::var("SOP_OUT") {
            std::fs::write(to, katana::close(kind, &plain, &out).unwrap()).unwrap();
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
