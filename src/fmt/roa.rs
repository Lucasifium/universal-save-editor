//! Realms of Arkania 1 to 3 saves (`.GAM`, "DSA VERSION"). The three games share the character
//! record of the first: archetype, purse, attributes, life and astral points, 52 skills. The
//! first keeps its characters as whole records up to the end of the file, the other two have
//! seven places near the start. Offsets follow jsArkania (GPL-3.0; see THIRD_PARTY_NOTICES.md).

use super::bytes::{le16, u32_at};
use super::fields::{open_to, unique, Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KINDS: [&str; 3] = ["Realms of Arkania: Blade of Destiny save", "Realms of Arkania: Star Trail save", "Realms of Arkania: Shadows over Riva save"];
/// How long a character is in the first game, and in the others.
const FIRST: usize = 1754;
const LATER: usize = 1525;
const PLACES: usize = 7;
/// Everything read here lies before this.
const READ: usize = 0x140;

const GOOD: [&str; 7] = ["Courage", "Wisdom", "Charisma", "Dexterity", "Agility", "Intuition", "Strength"];
const BAD: [&str; 7] = ["Superstition", "Acrophobia", "Claustrophobia", "Avarice", "Necrophobia", "Curiosity", "Violent temper"];
const SKILLS: [(&str, &[&str]); 7] = [
    ("Combat", &["Unarmed", "Cutting weapons", "Pointed weapons", "Swords", "Axes", "Pole arms", "Two-handed weapons", "Missile weapons", "Thrown weapons"]),
    ("Body", &["Acrobatics", "Climbing", "Physical control", "Riding", "Stealth", "Swimming", "Self control", "Dancing", "Hiding", "Carousing"]),
    ("Social", &["Converting", "Seduction", "Haggling", "Streetwise", "Lying", "Human nature", "Appraising"]),
    ("Nature", &["Tracking", "Binding", "Orientation", "Herb lore", "Animal lore", "Survival"]),
    ("Lore", &["Alchemy", "Ancient tongues", "Geography", "History", "Rituals", "Tactics", "Read and write", "Arcane lore", "Tongues"]),
    ("Craft", &["Train animals", "Driving", "Cheating", "Treat poison", "Treat disease", "Treat wounds", "Instruments", "Locks", "Pick pocket"]),
    ("Senses", &["Danger sense", "Perception"]),
];
const TYPES: [&str; 13] = ["", "Jester", "Hunter", "Warrior", "Rogue", "Thorwalian", "Dwarf", "Warlock", "Druid", "Magician", "Green Elf", "Ice Elf", "Silvan Elf"];

fn name(r: &[u8]) -> String {
    r[..16].iter().take_while(|b| **b != 0).map(|b| super::bethesda::cp1252(*b)).collect()
}

/// A character: the name twice (the second as shown in lists), a known archetype, sound attributes.
fn sound(r: &[u8]) -> bool {
    r[0] != 0 && r[0x10] != 0 && (1..=12).contains(&r[0x21]) && r[0x22] <= 1 && (0..14).all(|i| r[0x34 + 3 * i] <= 99)
}

/// Which game it is and where its characters are.
fn characters(d: &[u8]) -> Option<(usize, Vec<usize>)> {
    if !d.starts_with(b"DSA VERSION\0") {
        return None;
    }
    let game = usize::from(*d.get(13)?).checked_sub(1).filter(|g| *g < 3)?;
    let at: Vec<usize> = if game == 0 {
        // The records run to the end of the file; the last ones may be free.
        let mut at: Vec<usize> = (1..=d.len() / FIRST).map(|n| d.len() - n * FIRST).take_while(|p| *p > 16 && (sound(&d[*p..]) || d[*p..*p + READ].iter().all(|b| *b == 0))).collect();
        at.reverse();
        at
    } else {
        // A list of characters to choose from starts alike, but without this word.
        d.get(16..20).filter(|w| **w == *b"DESC")?;
        let start = [0x120, 0x12C][game - 1];
        (0..PLACES).map(|i| start + i * LATER).filter(|p| p + LATER <= d.len()).collect()
    };
    let at: Vec<usize> = at.into_iter().filter(|p| sound(&d[*p..])).collect();
    (!at.is_empty()).then_some((game, at))
}

pub fn looks(d: &[u8]) -> bool {
    characters(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (game, places) = characters(d).ok_or(problem!(OtherFile, "not a Realms of Arkania save"))?;
    let mut b = Builder::new(d);
    let mut seen = vec![];
    for r in places {
        let who = unique(&mut seen, &name(&d[r..]));
        let who = who.as_str();
        b.info(&["Characters", who, "Archetype"], TYPES[usize::from(d[r + 0x21])]);
        b.info(&["Characters", who, "Level"], d[r + 0x27]);
        b.ranged(&["Characters", who, "Experience"], r + 0x28, Kind::I32, 0, OPEN);
        // Ten hellers to a silver piece, ten of those to a ducat.
        if u32_at(d, r + 0x2C).is_some_and(|n| n <= i32::MAX as u32) {
            b.ranged(&["Characters", who, "Money (hellers)"], r + 0x2C, Kind::I32, 0, OPEN);
        }
        for (label, at) in [("Life points", 0x60), ("Max life points", 0x5E), ("Astral points", 0x64), ("Max astral points", 0x62)] {
            // Without astral points a character casts no spells.
            if at < 0x62 || le16(d, r + 0x62) > 0 {
                // A caster never drops to none, or the points would be gone from the screen.
                b.ranged(&["Characters", who, label], r + at, Kind::I16, i64::from(at == 0x62), OPEN);
            }
        }
        for (group, names, start) in [("Attributes", GOOD, 0x34), ("Negative attributes", BAD, 0x49)] {
            for (i, n) in names.iter().enumerate() {
                let at = r + start + 3 * i;
                let path = ["Characters", who, group, n];
                b.ranged(&path, at, Kind::I8, 0, open_to(99));
                // The value now, unless something in the game has changed it for a while.
                if d[at + 1] == d[at] {
                    b.mirror(&path, at + 1);
                }
            }
        }
        let mut at = r + 0x108;
        for (group, names) in SKILLS {
            for n in names {
                b.ranged(&["Characters", who, group, n], at, Kind::I8, -OPEN, OPEN);
                at += 1;
            }
        }
    }
    Ok(b.finish(KINDS[game], Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hero(name: &[u8], len: usize) -> Vec<u8> {
        let mut r = vec![0; len];
        r[..name.len()].copy_from_slice(name);
        r[16..16 + name.len()].copy_from_slice(name);
        (r[0x21], r[0x27]) = (12, 1);
        r[0x2C..0x30].copy_from_slice(&13_100u32.to_le_bytes());
        for i in 0..14 {
            (r[0x34 + 3 * i], r[0x35 + 3 * i]) = (13, 13);
        }
        for at in [0x5E, 0x60, 0x62, 0x64] {
            r[at] = 25;
        }
        (r[0x108], r[0x13B]) = (3, 0xFD);
        r
    }

    fn sample(game: u8) -> Vec<u8> {
        let mut d = b"DSA VERSION\0".to_vec();
        d.extend([1, game, 1, 0]);
        d.extend(b"DESC");
        let (start, len) = [(0x400, FIRST), (0x120, LATER), (0x12C, LATER)][usize::from(game) - 1];
        d.resize(start, 0);
        for who in [&b"TALIMEE"[..], b"GUIDO"] {
            d.extend(hero(who, len));
        }
        d.resize(start + PLACES * len, 0);
        d
    }

    #[test]
    fn all_three_games_read_and_edit() {
        for (game, kind) in [1, 2, 3].into_iter().zip(KINDS) {
            let d = sample(game);
            let mut doc = parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (kind, d.clone()));
            let who = &doc.view["Characters"]["TALIMEE"];
            assert_eq!((&who["Archetype"], &who["Money (hellers)"], &who["Attributes"]["Courage"]), (&json!("Silvan Elf"), &json!(13_100), &json!(13)));
            assert_eq!((&who["Combat"]["Unarmed"], &who["Senses"]["Perception"]), (&json!(3), &json!(-3)));
            assert_eq!(doc.view["Characters"].as_object().unwrap().len(), 2);
            doc.set("/Characters/GUIDO/Attributes/Strength", 18.into()).unwrap();
            doc.set("/Characters/GUIDO/Craft/Locks", 12.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
            assert_eq!(parse(&out).unwrap().view, doc.view);
        }
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        for game in 1..=3 {
            let d = sample(game);
            for at in (0..d.len()).step_by(37) {
                let _ = parse(&d[..at]);
                let mut d = d.clone();
                d[at] ^= 0xFF;
                let _ = parse(&d);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for game in 1..=3 {
            crate::edit_fuzz::edits_hold("sample", &sample(game), 10);
        }
    }
}
