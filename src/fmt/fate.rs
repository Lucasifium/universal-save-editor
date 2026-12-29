//! FATE saves (`.FFD`): the player's record starts with the word PLAYER, followed by numbers
//! whose places move with the length of the names and of the spells before them. The later
//! games (from The Traitor Soul on) keep eight more bytes before the name.

use super::bytes::{f32_at, size16_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "FATE save";
const MARK: &[u8] = b"\x06\0PLAYER";
/// What follows the player's level, four bytes each.
const LEVEL: usize = 0;
const HEALTH: usize = 8;
const FAME: usize = 16;
const STAMINA: usize = 24;
const MANA: usize = 32;
const POINTS: usize = 64;
const SKILLS_AT: usize = 105;
const SPELLS_AT: usize = 165;
/// Three schools with six places each, and the spell in hand.
const SPELLS: usize = 19;
const SKILLS: [&str; 15] = [
    "Sword", "Club and mace", "Hammer", "Axe", "Spear", "Staff", "Polearm", "Bow", "Critical strike", "Spellcasting", "Dual wielding", "Shield battle", "Attack magic", "Defense magic", "Charm magic",
];

/// Where a text stored after its length ends.
fn past_text(d: &[u8], at: usize) -> Option<usize> {
    let end = at + 2 + size16_at(d, at)?;
    (end <= d.len() && end - at < 200).then_some(end)
}

struct Places {
    name: (usize, usize),
    level: usize,
    attributes: usize,
}

fn places(d: &[u8]) -> Option<Places> {
    let mark = d.get(..400.min(d.len()))?.windows(MARK.len()).position(|w| w == MARK)? + MARK.len();
    [107, 115].into_iter().find_map(|skip| {
        let name = mark + skip;
        let end = past_text(d, name)?;
        let shown = |b: &u8| *b >= b' ';
        let level = past_text(d, end)? + 118;
        let mut at = level + SPELLS_AT;
        for _ in 0..SPELLS {
            at = past_text(d, at)?;
        }
        let small = |at: usize, most: u32| u32_at(d, at).is_some_and(|n| n <= most);
        let ok = end > name + 2
            && d[name + 2..end].iter().all(shown)
            && small(level, 9999)
            && u32_at(d, level) != Some(0)
            && small(level + HEALTH + 4, 10_000_000)
            && f32_at(d, level + HEALTH).is_some_and(|h| (0.0..1e7).contains(&h))
            && (0..4).all(|i| small(at + 8 * i, 1_000_000))
            && small(at + 40, i32::MAX as u32);
        ok.then_some(Places { name: (name + 2, end), level, attributes: at })
    })
}

pub fn looks(d: &[u8]) -> bool {
    places(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let p = places(d).ok_or("not a FATE save")?;
    let most = 999_999_999;
    let mut b = Builder::new(d);
    b.info(&["Hero", "Name"], d[p.name.0..p.name.1].iter().map(|b| super::bethesda::cp1252(*b)).collect::<String>());
    b.ranged(&["Hero", "Level"], p.level + LEVEL, Kind::I32, 1, 9999);
    b.ranged(&["Hero", "Experience"], p.level + LEVEL + 4, Kind::I32, 0, most);
    b.ranged(&["Hero", "Gold"], p.attributes + 40, Kind::I32, 0, most);
    b.ranged(&["Hero", "Fame"], p.level + FAME, Kind::I32, 0, most);
    for (now, max, at) in [("Health", "Max health", HEALTH), ("Stamina", "Max stamina", STAMINA), ("Mana", "Max mana", MANA)] {
        b.ranged(&["Hero", now], p.level + at, Kind::F32, 0, 9_999_999);
        b.ranged(&["Hero", max], p.level + at + 4, Kind::I32, 1, 9_999_999);
    }
    b.ranged(&["Points", "Attribute points"], p.level + POINTS, Kind::I32, 0, 99_999);
    b.ranged(&["Points", "Skill points"], p.level + POINTS + 4, Kind::I32, 0, 99_999);
    for (i, n) in ["Strength", "Dexterity", "Vitality", "Magic"].iter().enumerate() {
        b.ranged(&["Attributes", n], p.attributes + 8 * i, Kind::I32, 0, 99_999);
    }
    for (i, n) in SKILLS.iter().enumerate() {
        b.ranged(&["Skills", n], p.level + SKILLS_AT + 4 * i, Kind::I32, 0, 99_999);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample(skip: usize) -> Vec<u8> {
        let mut d = vec![0; 50];
        d.extend(MARK);
        d.resize(d.len() + skip, 0);
        for t in [&b"Finn"[..], b"Fate"] {
            d.extend((t.len() as u16).to_le_bytes());
            d.extend(t);
        }
        d.resize(d.len() + 118, 0);
        let level = d.len();
        d.resize(level + SPELLS_AT, 0);
        d[level] = 1;
        for (at, now) in [(HEALTH, 122u32), (STAMINA, 51), (MANA, 21)] {
            d[level + at..level + at + 4].copy_from_slice(&(now as f32).to_le_bytes());
            d[level + at + 4] = now as u8;
        }
        for i in 0..SPELLS {
            let t: &[u8] = if i == 3 { b"Heal" } else { b"" };
            d.extend((t.len() as u16).to_le_bytes());
            d.extend(t);
        }
        for n in [25u32, 0, 20, 0, 25, 0, 10, 0, 0x4150_0000, 0x41B0_0000, 250] {
            d.extend(n.to_le_bytes());
        }
        d
    }

    #[test]
    fn both_versions_read_and_edit() {
        for skip in [107, 115] {
            let d = sample(skip);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!((&doc.view["Hero"]["Name"], &doc.view["Hero"]["Gold"], &doc.view["Attributes"]["Vitality"]), (&json!("Finn"), &json!(250), &json!(25)));
            doc.set("/Hero/Gold", 5000.into()).unwrap();
            doc.set("/Skills/Bow", 12.into()).unwrap();
            doc.set("/Hero/Health", 99.5.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, doc.view);
        }
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample(107);
        for at in 0..d.len() {
            let _ = parse(&d[..at]);
            let mut d = d.clone();
            d[at] ^= 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(107), 30);
    }
}
