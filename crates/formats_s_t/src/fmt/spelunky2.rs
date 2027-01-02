//! Spelunky 2 `savegame.sav`: a version number and one record of fixed size with the journal, the
//! camp, the characters and the totals. The last four bytes are a CRC-32, without its final
//! inversion, of everything between the version and itself.
//! Layout and names from Overlunky (MIT, see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Spelunky 2 save";
const SIZE: usize = 13_726;
const VERSION: &[u8] = &[0x19, 0];

const JOURNAL: usize = 0x02;
const CHARACTERS: usize = 0xE6;
const TUTORIAL: usize = 0xEA;
const TERRA: usize = 0xEB;
const CREATURES_KILLED: usize = 0xEE;
const CREATURES_KILLED_BY: usize = 0x226;
const PEOPLE_KILLED: usize = 0x35E;
const PEOPLE_KILLED_BY: usize = 0x3F6;
const PLAYS: usize = 0x48E;
const TOP_SCORE: usize = 0x4AA;
const TOTAL_TIME: usize = 0x288E;
const CHARACTER_DEATHS: usize = 0x289A;
const PETS: usize = 0x28EA;
const DONE: usize = 0x2901;
const SEEDED: usize = 0x2905;

/// The first twenty people of the journal are the ones you can play as.
const PLAYABLE: usize = 20;
const TUTORIAL_DONE: u8 = 4;
const TERRA_STEPS: [&str; 11] = [
    "Not started", "Met Terra", "1-4: $2,000 given", "1-4: bomb given", "Shortcut to 1-4 open", "3-1: rope given", "3-1: weapon given",
    "Shortcut to 3-1 open", "5-1: $50,000 given", "5-1: hired hand given", "Shortcut to 5-1 open",
];
const PLACES: [&str; 16] = [
    "Dwelling", "Jungle", "Volcana", "Olmec's Lair", "Tide Pool", "Abzu", "Temple of Anubis", "The City of Gold", "Duat", "Ice Caves", "Neo Babylon",
    "Tiamat's Throne", "Sunken City", "Eggplant World", "Hundun's Hideaway", "Cosmic Ocean",
];
const CREATURES: [&str; 78] = [
    "Snake", "Spider", "Bat", "Caveman", "Skeleton", "Horned Lizard", "Cave Mole", "Quillback", "Mantrap", "Tiki Man", "Witch Doctor", "Mosquito",
    "Monkey", "Hang Spider", "Giant Spider", "Magmar", "Robot", "Fire Bug", "Imp", "Lavamander", "Vampire", "Vlad", "Olmec", "Jiangshi",
    "Jiangshi Assassin", "Flying Fish", "Octopy", "Hermit Crab", "Pangxie", "Great Humphead", "Kingu", "Crocman", "Cobra", "Mummy", "Sorceress",
    "Cat Mummy", "Necromancer", "Anubis", "Ammit", "Apep", "Anubis II", "Osiris", "UFO", "Alien", "Yeti", "Yeti King", "Yeti Queen", "Lahamu",
    "Proto Shopkeeper", "Olmite", "Lamassu", "Tiamat", "Tadpole", "Frog", "Fire Frog", "Goliath Frog", "Grub", "Giant Fly", "Hundun",
    "Eggplant Minister", "Eggplup", "Celestial Jelly", "Scorpion", "Bee", "Queen Bee", "Scarab", "Golden Monkey", "Leprechaun", "Monty", "Percy",
    "Poochi", "Ghist", "Ghost", "Cave Turkey", "Rock Dog", "Axolotl", "Qilin", "Mech Rider",
];
const PEOPLE: [&str; 38] = [
    "Ana Spelunky", "Margaret Tunnel", "Colin Northward", "Roffy D. Sloth", "Alto Singh", "Liz Mutton", "Nekka the Eagle", "LISE Project",
    "Coco Von Diamonds", "Manfred Tunnel", "Little Jay", "Tina Flan", "Valerie Crump", "Au", "Demi Von Diamonds", "Pilot", "Princess Airyn",
    "Dirk Yamaoka", "Guy Spelunky", "Classic Guy", "Terra Tunnel", "Hired Hand", "Eggplant Child", "Shopkeeper", "Tun", "Yang", "Madame Tusk",
    "Tusk's Bodyguard", "Waddler", "Caveman Shopkeeper", "Ghist Shopkeeper", "Van Horsing", "Parsley", "Parsnip", "Parmesan", "Sparrow", "Beg",
    "Eggplant King",
];
const ITEMS: [&str; 54] = [
    "Rope Pile", "Bomb Bag", "Bomb Box", "Paste", "Spectacles", "Climbing Gloves", "Pitcher's Mitt", "Spring Shoes", "Spike Shoes", "Compass",
    "Alien Compass", "Parachute", "Udjat Eye", "Kapala", "Hedjet", "Crown", "Eggplant Crown", "The True Crown", "Ankh", "Tablet of Destiny",
    "Skeleton Key", "Royal Jelly", "Cape", "Vlad's Cape", "Jetpack", "Telepack", "Hoverpack", "Powerpack", "Webgun", "Shotgun", "Freeze Ray",
    "Clone Gun", "Crossbow", "Camera", "Teleporter", "Mattock", "Boomerang", "Machete", "Excalibur", "Broken Sword", "Plasma Cannon", "Scepter",
    "Hou Yi's Bow", "Arrow of Light", "Wooden Shield", "Metal Shield", "Idol", "The Tusk Idol", "Curse Pot", "Ushabti", "Eggplant", "Cooked Turkey",
    "Elixir", "Four-Leaf Clover",
];
const TRAPS: [&str; 24] = [
    "Spikes", "Arrow Trap", "Totem Trap", "Log Trap", "Spear Trap", "Thorny Vine", "Bear Trap", "Powder Box", "Falling Platform", "Spikeball",
    "Lion Trap", "Giant Clam", "Sliding Wall", "Crush Trap", "Giant Crush Trap", "Boulder", "Spring Trap", "Landmine", "Laser Trap", "Spark Trap",
    "Frog Trap", "Sticky Trap", "Bone Drop", "Egg Sac",
];

/// The journal's chapters in the order the save keeps them.
const CHAPTERS: [(&str, &[&str]); 5] = [("Places", &PLACES), ("Creatures", &CREATURES), ("People", &PEOPLE), ("Items", &ITEMS), ("Traps", &TRAPS)];

pub fn looks(d: &[u8]) -> bool {
    let ticks: usize = CHAPTERS.iter().map(|c| c.1.len()).sum();
    d.len() == SIZE && d.starts_with(VERSION) && d[JOURNAL..JOURNAL + ticks].iter().all(|b| *b <= 1) && d[TUTORIAL] <= TUTORIAL_DONE && usize::from(d[TERRA]) < TERRA_STEPS.len()
}

fn count(d: &[u8], at: usize) -> i64 {
    d.get(at..at + 4).map_or(0, |b| i64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]])))
}

/// Writes the checksum at the end of the file again.
fn seal(d: &mut Vec<u8>) {
    let n = d.len() - 4;
    let crc = checksum(&d[VERSION.len()..n]);
    d[n..].copy_from_slice(&crc.to_le_bytes());
}

fn checksum(d: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(d);
    !c.sum()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Spelunky 2 save").into());
    }
    let mut b = Builder::new(d);
    for (n, name) in PEOPLE.iter().take(PLAYABLE).enumerate() {
        b.tick(&["Characters", name, "Unlocked"], CHARACTERS, Kind::U32, n as u32);
        b.info(&["Characters", name, "Deaths"], count(d, CHARACTER_DEATHS + 4 * n));
    }
    b.named(&["Camp", "Terra's tunnels"], TERRA, Kind::U8, &TERRA_STEPS);
    b.tick(&["Camp", "Seeded runs"], SEEDED, Kind::U8, 0);
    for (n, name) in ["Finished the game", "Finished without shortcuts", "Finished the hard ending"].iter().enumerate() {
        b.tick(&["Camp", name], DONE + n, Kind::U8, 0);
    }
    let totals = [("Plays", PLAYS), ("Deaths", PLAYS + 4), ("Normal wins", PLAYS + 8), ("Hard wins", PLAYS + 12), ("Special wins", PLAYS + 16), ("Best score", TOP_SCORE)];
    for (name, at) in totals {
        b.info(&["Totals", name], count(d, at));
    }
    // Sixty frames a second.
    b.info(&["Totals", "Hours played"], (count(d, TOTAL_TIME) as f64 / 21_600.0).round() / 10.0);
    for (n, name) in ["Dogs rescued", "Cats rescued", "Hamsters rescued"].iter().enumerate() {
        b.info(&["Totals", name], d[PETS + n]);
    }
    let mut at = JOURNAL;
    for (chapter, names) in CHAPTERS {
        for (n, name) in names.iter().enumerate() {
            b.tick(&["Journal", chapter, name, "Found"], at + n, Kind::U8, 0);
            let tally = match chapter {
                "Creatures" => Some((CREATURES_KILLED, CREATURES_KILLED_BY)),
                "People" => Some((PEOPLE_KILLED, PEOPLE_KILLED_BY)),
                _ => None,
            };
            if let Some((killed, by)) = tally {
                b.info(&["Journal", chapter, name, "Killed"], count(d, killed + 4 * n));
                b.info(&["Journal", chapter, name, "Killed you"], count(d, by + 4 * n));
            }
        }
        at += names.len();
    }
    Ok(b.finish(KIND, Checksum::Custom(seal)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        d[..2].copy_from_slice(VERSION);
        d[JOURNAL + 1] = 1;
        d[CHARACTERS] = 0b1111;
        d[TUTORIAL] = TUTORIAL_DONE;
        d[TERRA] = 1;
        d[CREATURES_KILLED..CREATURES_KILLED + 4].copy_from_slice(&454u32.to_le_bytes());
        d[PLAYS..PLAYS + 4].copy_from_slice(&523u32.to_le_bytes());
        seal(&mut d);
        d
    }

    #[test]
    fn characters_camp_and_journal_read_and_write() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Characters"]["Roffy D. Sloth"]["Unlocked"], true);
        assert_eq!(doc.view["Characters"]["Alto Singh"]["Unlocked"], false);
        assert_eq!(doc.view["Camp"]["Terra's tunnels"], "Met Terra");
        assert_eq!(doc.view["Journal"]["Places"]["Jungle"]["Found"], true);
        assert_eq!(doc.view["Journal"]["Creatures"]["Snake"]["Killed"], 454);
        assert_eq!(doc.view["Totals"]["Plays"], 523);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Characters/Classic Guy/Unlocked", json!(true)).unwrap();
        doc.set("/Camp/Terra's tunnels", json!("Shortcut to 5-1 open")).unwrap();
        doc.set("/Journal/Traps/Egg Sac/Found", json!(true)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[CHARACTERS..CHARACTERS + 4], (0b1111u32 | 1 << 19).to_le_bytes());
        assert_eq!(out[TERRA], 10);
        assert_eq!(out[JOURNAL + 209], 1);
        assert_eq!(out[..SIZE - 4].iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
        assert_eq!(out[SIZE - 4..], checksum(&out[2..SIZE - 4]).to_le_bytes());
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample();
        assert!(!looks(&d[1..]));
        d[TERRA] = 11;
        assert!(parse(&d).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
