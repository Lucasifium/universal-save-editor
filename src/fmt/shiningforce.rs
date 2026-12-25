//! Shining Force (Genesis) battery saves: three slots of 0x8FC bytes, each with a one-byte sum.
//! The cartridge's memory sits on every other byte, so an emulator's file has a filler byte before
//! each one. Offsets and names follow the MIT-licensed editor in RyudoSynbios/game-tools-collection.

use super::fields::{Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Shining Force save";

const MAGIC: &[u8] = b"YASUHIROHIROKO";
const SLOT: usize = 0x8FC;
/// Offsets in a slot's own bytes, which start here for the first one.
const START: usize = 0x118;
const GOLD: usize = 0x1A6 - START;
/// One bit per character, from the lowest bit of the last byte.
const JOINED: usize = 0x1A5 - START;
/// The characters who go into battle, in order, then FF.
const SQUAD: usize = 0x6A2 - START;
const SQUAD_SIZE: usize = 12;
const CHARACTER: usize = 0x1AA - START;
const STEP: usize = 0x28;
const SUM: usize = 0x9CE - START;

const CHARACTERS: &[&str] = &[
    "Max", "Mae", "Pelle", "Ken", "Vankar", "Earnest", "Arthur", "Gort", "Luke", "Guntz", "Anri", "Alef", "Tao", "Domingo", "Lowe", "Khris", "Torasu", "Gong", "Diane", "Hans", "Lyle", "Amon",
    "Balbaroy", "Kokichi", "Bleu", "Adam", "Zylo", "Musashi", "Hanzou", "Jogurt",
];
const CLASSES: &[&str] = &[
    "Swordsman", "Knight", "Warrior", "Steam Knight", "Mage", "Monk", "Healer", "Archer", "Assault Knight", "Birdman", "Wing Knight", "Dragon", "Robot", "Werewolf", "Samurai", "Ninja", "Hero",
    "Paladin", "Gladiator", "Steam Baron", "Wizard", "Master Monk", "Vicar", "Bow Master", "Strike Knight", "Sky Warrior", "Sky Lord", "Great Dragon", "Cyborg", "Wolf Baron", "Yogurt",
    "Magic Creature",
];
const ITEMS: &[&str] = &[
    "Medical Herb", "Healing Seed", "Antidote", "Shower of Cure", "Angel Wing", "Power Potion", "Defense Potion", "Legs of Haste", "Turbo Pepper", "Bread of Life", "Power Ring", "Shield Ring",
    "Speed Ring", "Mobility Ring", "White Ring", "Black Ring", "Evil Ring", "Bikini", "Orb of Light", "Moon Stone", "Lunar Dew", "Haute Couture", "Domingo Egg", "Kenji", "Teppou", "Kaku chan",
    "Youji", "Great Axe", "Kindan no Hako", "Short Sword", "Middle Sword", "Long Sword", "Steel Sword", "Broad Sword", "Doom Blade", "Katana", "Elven Arrow", "Sword of Darkness", "Sword of Light",
    "Chaos Breaker", "Bronze Lance", "Steel Lance", "Chrome Lance", "Devil Lance", "Halberd", "Spear", "Power Spear", "Valkyrie", "Hand Axe", "Middle Axe", "Battle Axe", "Heat Axe", "Atlas",
    "Wooden Staff", "Guardian Staff", "Holy Staff", "Power Staff", "Demon Rod", "Yogurt Ring", "Wooden Arrow", "Steel Arrow", "Assault Shell", "Buster Shot",
];
const SPELLS: &[&str] = &["Heal", "Aura", "Detox", "Quick", "Slow", "Boost", "Dispel", "Shield", "Muddle", "Blaze", "Freeze", "Bolt", "Desoul", "Egress", "", "Sleep"];
const PLACES: &[&str] = &["Not joined", "In reserve", "In the squad"];

/// The cartridge's memory out of a file: as it is, or without the filler before each byte.
fn memory(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() > 0x20000 {
        return None;
    }
    let fits = |m: &[u8]| m.len() >= START + 3 * SLOT && m[0x100..].starts_with(MAGIC);
    if fits(d) {
        return Some(d.to_vec());
    }
    let odd = || d.iter().skip(1).step_by(2).copied();
    let marked = d.len() > 0x300 && odd().skip(0x100).take(MAGIC.len()).eq(MAGIC.iter().copied());
    marked.then(|| odd().collect()).filter(|m: &Vec<u8>| fits(m))
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    if outer.len() == inner.len() {
        return inner.to_vec();
    }
    let mut out = outer.to_vec();
    for (o, i) in out.iter_mut().skip(1).step_by(2).zip(inner) {
        *o = *i;
    }
    out
}

/// Where the slots in use start.
fn slots(m: &[u8]) -> Vec<(usize, usize)> {
    (0..3).filter(|s| m[0x116] >> (s + 1) & 1 == 1).map(|s| (s, START + s * SLOT)).collect()
}

fn sum(m: &[u8], at: usize) -> u8 {
    m[at..at + SUM].iter().fold(0, |s: u8, b| s.wrapping_add(*b))
}

fn joined(m: &[u8], at: usize, who: usize) -> bool {
    m[at + JOINED - who / 8] >> (who % 8) & 1 == 1
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let m = memory(d)?;
    let slots = slots(&m);
    if slots.is_empty() {
        return None;
    }
    let mut items: Vec<(String, u64)> = vec![("-".into(), 0xFF)];
    items.extend(ITEMS.iter().zip(0..).map(|(n, i)| (n.to_string(), i)));
    // A worn item can stay worn or give way to one that isn't.
    let mut worn = items.clone();
    worn.extend(ITEMS.iter().zip(0x80..).map(|(n, i)| (format!("{n} (equipped)"), i)));
    let mut spells: Vec<(String, u64)> = vec![("-".into(), 0xFF)];
    spells.extend(SPELLS.iter().zip(0..).filter(|(n, _)| !n.is_empty()).flat_map(|(n, i)| (0..4).map(move |level| (format!("{n} {}", level + 1), level << 6 | i))));
    let (items, worn, spells) = (Choices::new(&items), Choices::new(&worn), Choices::new(&spells));

    let mut b = Builder::new(&m);
    b.inside(d, put);
    b.big_endian = true;
    for (s, at) in slots {
        let slot = &format!("Slot {}", s + 1);
        b.info(&[slot, "Status", "Chapter"], m[at]);
        b.ranged(&[slot, "Status", "Gold"], at + GOLD, Kind::U32, 0, 999_999);
        let squad = &m[at + SQUAD..at + SQUAD + SQUAD_SIZE];
        for (who, name) in CHARACTERS.iter().enumerate() {
            let c = at + CHARACTER + who * STEP;
            let place = match joined(&m, at, who) {
                false => 0,
                true => 1 + usize::from(squad.contains(&(who as u8))),
            };
            if who == 0 {
                // The hero always fights.
                b.info(&[slot, "Characters", name, "Place"], PLACES[place]);
            } else {
                b.option_at(&[slot, "Characters", name, "Place"], PLACES.iter().map(|p| p.to_string()).collect(), place, format!("{at}:{who}"));
            }
            if let Some(class) = CLASSES.get(usize::from(m[c + 0xA])) {
                b.info(&[slot, "Characters", name, "Class"], *class);
            }
            for (field, off, kind, lo, hi) in [
                ("Level", 0xB, Kind::U8, 1, 99),
                ("Experience", 0x11, Kind::U8, 0, 99),
                ("HP", 0x14, Kind::U16, 0, 99),
                ("Max HP", 0x12, Kind::U16, 1, 99),
                ("MP", 0x17, Kind::U8, 0, 99),
                ("Max MP", 0x16, Kind::U8, 0, 99),
                ("Attack", 0xC, Kind::U8, 0, 99),
                ("Defense", 0xD, Kind::U8, 0, 99),
                ("Agility", 0xE, Kind::U8, 0, 99),
                ("Move", 0xF, Kind::U8, 0, 9),
                ("Critical", 0x10, Kind::U8, 0, 99),
            ] {
                b.ranged(&[slot, "Characters", name, field], c + off, kind, lo, hi);
            }
            for i in 0..4 {
                let id = u64::from(m[c + 0x1A + i]);
                b.pick_from(&[slot, "Equipment", name, &format!("Item {}", i + 1)], c + 0x1A + i, Kind::U8, if items.has(id) { &items } else { &worn });
            }
            for i in 0..4 {
                b.pick_from(&[slot, "Equipment", name, &format!("Spell {}", i + 1)], c + 0x1E + i, Kind::U8, &spells);
            }
        }
    }
    Some(b.finish_with(KIND, Checksum::Custom(seal), Some(post)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn post(m: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let moves = changes.iter().filter_map(|(tag, place)| {
        let (at, who) = tag.split_once(':')?;
        Some((at.parse::<usize>().ok()?, who.parse::<usize>().ok()?, PLACES.iter().position(|p| p == place)?))
    });
    // Those who leave the squad make room for those who join it.
    let mut moves: Vec<_> = moves.collect();
    moves.sort_by_key(|m| m.2);
    for (at, who, place) in moves {
        let bit = 1 << (who % 8);
        let flags = &mut m[at + JOINED - who / 8];
        *flags = if place == 0 { *flags & !bit } else { *flags | bit };
        let mut squad: Vec<u8> = m[at + SQUAD..at + SQUAD + SQUAD_SIZE].iter().copied().filter(|&c| c != 0xFF && usize::from(c) != who).collect();
        if place == 2 {
            squad.push(who as u8);
        }
        if squad.len() > SQUAD_SIZE {
            return Err(crate::i18n::tr("The squad has room for twelve. Send someone to the reserve first.").into());
        }
        squad.sort_unstable();
        squad.resize(SQUAD_SIZE, 0xFF);
        m[at + SQUAD..at + SQUAD + SQUAD_SIZE].copy_from_slice(&squad);
    }
    Ok(())
}

fn seal(m: &mut Vec<u8>) {
    for (_, at) in slots(m) {
        m[at + SUM] = sum(m, at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample(filler: bool) -> Vec<u8> {
        let mut m = vec![0; 0x2000];
        m[0x100..0x100 + MAGIC.len()].copy_from_slice(MAGIC);
        // The second slot is in use, with the hero alone in the squad.
        m[0x116] = 0b100;
        let at = START + SLOT;
        m[at] = 1;
        m[at + JOINED] = 0b11;
        m[at + SQUAD + 1..at + SQUAD + SQUAD_SIZE].fill(0xFF);
        for who in 0..CHARACTERS.len() {
            m[at + CHARACTER + who * STEP + 0x1A..][..8].fill(0xFF);
        }
        m[at + CHARACTER + 0x1A] = 0x9E;
        seal(&mut m);
        if filler { m.iter().flat_map(|b| [0xFF, *b]).collect() } else { m }
    }

    #[test]
    fn edits_read_back() {
        for filler in [false, true] {
            let d = sample(filler);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Slot 2"]["Equipment"]["Max"]["Item 1"], "Middle Sword (equipped)");
            for (p, v) in [
                ("/Slot 2/Status/Gold", json!(999_999)),
                ("/Slot 2/Characters/Max/HP", json!(99)),
                ("/Slot 2/Characters/Mae/Place", json!("In the squad")),
                ("/Slot 2/Characters/Jogurt/Place", json!("In reserve")),
                ("/Slot 2/Equipment/Max/Item 1", json!("Chaos Breaker")),
                ("/Slot 2/Equipment/Tao/Spell 2", json!("Blaze 4")),
            ] {
                doc.set(p, v).unwrap();
            }
            // The game raises a critical chance to 99 at most.
            assert!(doc.set("/Slot 2/Characters/Max/Critical", json!(100)).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let m = memory(&out).unwrap();
            let at = START + SLOT;
            assert_eq!(m[at + SUM], sum(&m, at));
            assert_eq!(m[at + SQUAD..at + SQUAD + 3], [0, 1, 0xFF]);
            assert_eq!(m[at + JOINED - 3], 0x20);
            assert_eq!(m[at + CHARACTER + 12 * STEP + 0x1F], 0xC9);
            assert_eq!(parse(&out).unwrap().view, doc.view);
        }
    }

    #[test]
    fn the_squad_has_twelve() {
        let mut doc = parse(&sample(false)).unwrap();
        for who in &CHARACTERS[1..13] {
            doc.set(&format!("/Slot 2/Characters/{who}/Place"), json!("In the squad")).unwrap();
        }
        assert!(doc.to_bytes().is_err());
    }

    #[test]
    fn other_files_are_left_alone() {
        assert!(parse(&[0; 0x4000]).is_none());
        assert!(parse(&[]).is_none());
        let mut d = sample(true);
        d.truncate(0x1000);
        assert!(parse(&d).is_none());
    }

    #[test]
    #[ignore = "needs a folder of saves"]
    fn real_saves() {
        for f in std::fs::read_dir(std::env::var("SHINING_FORCE_SAVES").unwrap()).unwrap().flatten() {
            let d = std::fs::read(f.path()).unwrap();
            let doc = parse(&d);
            println!("{:?} {}", f.file_name(), doc.is_some());
            let Some(mut doc) = doc else { continue };
            assert!(doc.to_bytes().unwrap() == d);
            for slot in doc.view.as_object().unwrap().keys().cloned().collect::<Vec<_>>() {
                doc.set(&format!("/{slot}/Status/Gold"), json!(12345)).unwrap();
                doc.set(&format!("/{slot}/Characters/Ken/Place"), json!("In the squad")).unwrap();
                doc.set(&format!("/{slot}/Equipment/Ken/Item 4"), json!("Valkyrie")).unwrap();
            }
            let back = parse(&doc.to_bytes().unwrap()).unwrap();
            assert!(back.view == doc.view);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(false), 30);
        crate::edit_fuzz::edits_hold("sample", &sample(true), 30);
    }
}
