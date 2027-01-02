//! Spelunky (2013) `spelunky_save.sav`: a plain list of 32-bit numbers. The journal, the
//! characters and the shortcuts are found by their place in it.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Spelunky save";
/// The two lengths the file comes in.
const SIZES: [usize; 2] = [3208, 3224];

const CAVE: usize = 134;
const DELIVERIES: usize = 135;
const MOST_DELIVERIES: i64 = 6;
/// The cave is open once the tutorial is done.
const CAVE_OPEN: i64 = 2;
const FIRST_CHARACTER: usize = 649;
const CHARACTERS: [&str; 16] = [
    "Yang", "Meat Boy", "Yellow", "The Jungle Warrior", "Purple", "Van Helsing", "Cyan", "Lime", "The Eskimo", "The Round Girl", "The Ninja",
    "The Viking", "The Round Boy", "The Cyclops", "The Robot", "The Golden Monk",
];
const PLACES: [&str; 10] = [
    "Mines", "Jungle", "Ice Caves", "Temple", "Hell", "Haunted Castle", "Black Market", "Worm", "Mothership", "City of Gold",
];
const CREATURES: [&str; 56] = [
    "Snake", "Cobra", "Bat", "Spider", "Spinner Spider", "Giant Spider", "Skeleton", "Scorpion", "Caveman", "Damsel", "Shopkeeper", "Tunnel Man",
    "Scarab", "Tiki Man", "Frog", "Fire Frog", "Giant Frog", "Mantrap", "Piranha", "Old Bitey", "Killer Bee", "Queen Bee", "Snail", "Monkey",
    "Golden Monkey", "Jiang Shi", "Green Knight", "Black Knight", "Vampire", "Ghost", "Bacterium", "Worm Egg", "Worm Baby", "Yeti", "Yeti King",
    "Mammoth", "Alien", "UFO", "Alien Tank", "Alien Lord", "Alien Queen", "Hawk Man", "Croc Man", "Magma Man", "Scorpion Fly", "Mummy", "Anubis",
    "Anubis II", "Olmec", "Vlad", "Imp", "Devil", "Succubus", "Horse Head", "Ox Face", "King Yama",
];
const ITEMS: [&str; 34] = [
    "Rope Pile", "Bomb Bag", "Bomb Box", "Spectacles", "Climbing Gloves", "Pitcher's Mitt", "Spring Shoes", "Spike Shoes", "Paste", "Compass",
    "Mattock", "Boomerang", "Machete", "Crysknife", "Web Gun", "Shotgun", "Freeze Ray", "Plasma Cannon", "Camera", "Teleporter", "Parachute", "Cape",
    "Jetpack", "Shield", "Royal Jelly", "Idol", "Kapala", "Udjat Eye", "Ankh", "Hedjet", "Sceptre", "Necronomicon", "Vlad's Cape", "Vlad's Amulet",
];
const TRAPS: [&str; 14] = [
    "Spikes", "Arrow Trap", "Powder Box", "Boulder", "Tiki Trap", "Acid", "Spring", "Mine", "Turret", "Forcefield", "Crush Trap", "Ceiling Trap",
    "Spike Ball", "Lava",
];

/// The journal's chapters and the number each one starts at.
const CHAPTERS: [(&str, usize, &[&str]); 4] = [("Places", 265, &PLACES), ("Creatures", 329, &CREATURES), ("Items", 393, &ITEMS), ("Traps", 457, &TRAPS)];
const TOTALS: [(&str, usize); 5] = [("Plays", 0), ("Deaths", 1), ("Normal wins", 2), ("Hell wins", 3), ("Best score", 7)];

fn number(d: &[u8], n: usize) -> i64 {
    d.get(4 * n..4 * n + 4).map_or(-1, |b| i64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]])))
}

pub fn looks(d: &[u8]) -> bool {
    let ticks = |start: usize, len: usize| (start..start + len).all(|n| (0..=1).contains(&number(d, n)));
    SIZES.contains(&d.len())
        && (0..=CAVE_OPEN).contains(&number(d, CAVE))
        && (0..=MOST_DELIVERIES).contains(&number(d, DELIVERIES))
        && CHAPTERS.iter().all(|c| ticks(c.1, c.2.len()) && number(d, c.1 + c.2.len()) == 0)
        && ticks(FIRST_CHARACTER, CHARACTERS.len())
        && TOTALS.iter().all(|t| number(d, t.1) >= 0)
        && d.iter().any(|b| *b != 0)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Spelunky save").into());
    }
    let mut b = Builder::new(d);
    for (n, name) in CHARACTERS.iter().enumerate() {
        b.tick(&["Characters", name, "Unlocked"], 4 * (FIRST_CHARACTER + n), Kind::I32, 0);
    }
    if number(d, CAVE) == CAVE_OPEN {
        b.ranged(&["Camp", "Tunnel Man deliveries"], 4 * DELIVERIES, Kind::I32, 0, MOST_DELIVERIES);
    } else {
        b.info(&["Camp", "Tunnel Man deliveries"], number(d, DELIVERIES));
    }
    for (name, n) in TOTALS {
        b.info(&["Totals", name], number(d, n));
    }
    for (chapter, start, names) in CHAPTERS {
        for (n, name) in names.iter().enumerate() {
            b.tick(&["Journal", chapter, name, "Found"], 4 * (start + n), Kind::I32, 0);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; SIZES[0]];
        for (n, v) in [(0, 561i32), (1, 555), (7, 495_100), (CAVE, 2), (DELIVERIES, 3), (265, 1), (FIRST_CHARACTER + 1, 1)] {
            d[4 * n..4 * n + 4].copy_from_slice(&v.to_le_bytes());
        }
        d
    }

    #[test]
    fn journal_characters_and_shortcuts_read_and_write() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Characters"]["Meat Boy"]["Unlocked"], true);
        assert_eq!(doc.view["Journal"]["Places"]["Mines"]["Found"], true);
        assert_eq!(doc.view["Camp"]["Tunnel Man deliveries"], 3);
        assert_eq!(doc.view["Totals"]["Best score"], 495_100);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Characters/The Golden Monk/Unlocked", json!(true)).unwrap();
        doc.set("/Camp/Tunnel Man deliveries", json!(6)).unwrap();
        doc.set("/Journal/Traps/Lava/Found", json!(true)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((number(&out, 664), number(&out, DELIVERIES), number(&out, 470)), (1, 6, 1));
        assert!(doc.set("/Camp/Tunnel Man deliveries", json!(7)).is_err());
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample();
        assert!(!looks(&vec![0; SIZES[0]]));
        assert!(!looks(&d[4..]));
        d[4 * 265] = 2;
        assert!(parse(&d).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
