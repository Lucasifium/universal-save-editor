//! Aidyn Chronicles: The First Mage (Nintendo 64) saves on a Controller Pak (`.mpk`, `.n64`): one
//! note of 0x1C00 bytes for each saved game, with a CRC-32 in its last four. The party is one
//! long row of bits from 0x1340 on, the lowest bit of each byte first.
//!
//! Layout from the facts in blackgamma7/Aidyn, checked against public saves.

use super::bytes::be32;
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::mpk;
use super::sums::crc32_msb;
use crate::tree::TreeDoc;

pub const KIND: &str = "Aidyn Chronicles save";

const NOTE: usize = 0x1c00;
const SUM: usize = NOTE - 4;
/// Where the row of bits starts, counted in bits.
const PARTY: usize = 0x1340 * 8;
const GOLD: usize = PARTY + 32;
/// The first bit of each party member, and of the first of those who wait at camp.
const MEMBERS: [usize; 4] = [PARTY + 100, PARTY + 1736, PARTY + 3016, PARTY + 4296];
const CAMP: usize = PARTY + 5576;
const SHEET: usize = 720;
/// How many of each stacked item there are, a byte each, after 128 slots of gear.
const STACKS: usize = PARTY + 9176 + 128 * 36;

const NAMES: [(u32, &str); 13] = [
    (0x3e, "Abrecan"), (0x3f, "Alaron"), (0x40, "Arturo"), (0x41, "Baird"), (0x42, "Becan"), (0x43, "Brenna"), (0x46, "Donovan"),
    (0x47, "Dougal"), (0x48, "Godric"), (0x49, "Keelin"), (0x4a, "Niesen"), (0x4c, "Rheda"), (0x4d, "Sholeh"),
];
/// After the number of the character and two of experience: the attributes in the order they are
/// kept, with their width in bits and the most the game trains them to. The same row follows
/// again as they are now, less what the character has been hurt.
const STATS: [(&str, u32, i64); 7] =
    [("Stamina", 8, 90), ("Endurance", 6, 40), ("Level", 6, 40), ("Willpower", 5, 30), ("Intelligence", 5, 30), ("Strength", 5, 30), ("Dexterity", 5, 30)];
const STATS_AT: usize = 56;
const STATS_LEN: usize = 40;
const SKILLS: [&str; 18] = [
    "Alchemist", "Diplomat", "Healer", "Loremaster", "Mechanic", "Merchant", "Ranger", "Stealth", "Thief", "Troubadour",
    "Warrior", "Wizard", "Hafted", "Missile", "Pole", "Sword", "Thrown", "Shield",
];
const SKILLS_AT: usize = STATS_AT + 2 * STATS_LEN;
/// A skill the character can never learn.
const CLOSED: u32 = 15;

/// The stacked items in their order; the empty names are not used by the game.
const ITEMS: [(&str, &[&str]); 3] = [
    ("Materials", &["Spice", "Herb", "Gemstone", "", "Hellhound Hide", "Darkenbat Hide", "Beast Hide", "Chitin"]),
    ("Scrolls", &[
        "Sense Aura", "", "Wind", "Endurance", "Weakness", "", "Strength", "Remove Poison", "Lightning", "Immolation", "",
        "Escape", "Earth Smite", "Dragon Flames", "Debilitation", "Control Elementals", "Air Shield", "", "Acid Bolt", "Aura of Death",
        "Solar Wrath", "Banishing", "Brilliance", "Charming", "Control Marquis", "Control Zombies", "Crushing Death", "Darkness", "",
        "Dexterity", "Dispel Elemental", "Dispel Naming", "Dispel Necromancy", "Dispel Star", "Clumsiness", "Frozen Doom", "Haste",
        "Light", "Mirror", "Stupidity", "Photosynthesis", "Shield of Starlight", "Exhaustion", "Spirit Shield", "Stamina", "Stealth",
        "Stellar Gravity", "Tap Stamina", "Teleportation", "Vs. Elemental", "Vs. Naming", "Vs. Necromancy", "Vs. Star", "Wall of Bones",
        "Web of Starlight", "Whitefire",
    ]),
    ("Potions", &[
        "Fire", "Inferno", "Sleep", "Acid", "Healing", "Stamina", "Curing", "Antidote", "Restore", "Strength", "Dexterity", "",
        "Jumping", "Clarity", "Defence",
    ]),
];

fn ours(code: &[u8; 4]) -> bool {
    code.starts_with(b"NAY")
}

fn sum(note: &[u8]) -> u32 {
    crc32_msb(0, &note[..SUM]).wrapping_add(8)
}

fn open(d: &[u8]) -> Option<Vec<u8>> {
    let (_, all) = mpk::take(d, ours, true)?;
    (all.len() % NOTE == 0 && all.chunks_exact(NOTE).any(|n| sum(n) == be32(n, SUM))).then_some(all)
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

fn bits(d: &[u8], at: usize, width: usize) -> u32 {
    (0..width).fold(0, |n, i| n | u32::from(d[(at + i) / 8] >> ((at + i) % 8) & 1) << i)
}

fn put_bits(d: &mut [u8], at: usize, width: usize, n: u32) {
    for i in 0..width {
        let (byte, bit) = ((at + i) / 8, (at + i) % 8);
        d[byte] = d[byte] & !(1 << bit) | ((n >> i & 1) as u8) << bit;
    }
}

fn sheets() -> impl Iterator<Item = usize> {
    MEMBERS.into_iter().chain((0..5).map(|i| CAMP + i * SHEET))
}

/// An attribute that nothing had lowered stays that way after an edit.
fn fix(d: &mut Vec<u8>, old: &[u8]) {
    for (note, was) in d.chunks_exact_mut(NOTE).zip(old.chunks_exact(NOTE)) {
        if note == was {
            continue;
        }
        for sheet in sheets() {
            let mut at = sheet + STATS_AT;
            for (_, width, _) in STATS {
                let width = width as usize;
                if bits(was, at, width) == bits(was, at + STATS_LEN, width) {
                    put_bits(note, at + STATS_LEN, width, bits(note, at, width));
                }
                at += width;
            }
        }
        let new = sum(note);
        note[SUM..].copy_from_slice(&new.to_be_bytes());
    }
}

fn member(b: &mut Builder, note: &[u8], path: [&str; 2], from: usize, sheet: usize) {
    let [slot, name] = path;
    let value = |b: &mut Builder, group: &str, label: &str, at: usize, width: u32, hi: i64| {
        let (byte, shift) = (from + (sheet + at) / 8, ((sheet + at) % 8) as u32);
        b.bits(&[slot, group, name, label], byte, if width > 8 { Kind::U32 } else { Kind::U16 }, shift, width, 0, 0, hi);
    };
    value(b, "Characters", "Experience to spend", 32, 24, 0xff_ffff);
    let mut at = STATS_AT;
    for (stat, width, hi) in STATS {
        if stat == "Level" {
            b.info(&[slot, "Characters", name, stat], bits(note, sheet + at, width as usize));
        } else {
            value(b, "Characters", stat, at, width, hi);
        }
        at += width as usize;
    }
    for (i, skill) in SKILLS.iter().enumerate() {
        let at = SKILLS_AT + i * 4;
        if bits(note, sheet + at, 4) == CLOSED {
            b.info(&[slot, "Skills", name, skill], "-");
        } else {
            value(b, "Skills", skill, at, 4, 10);
        }
    }
}

pub fn parse(save: &[u8]) -> Result<TreeDoc, String> {
    let d = open(save).ok_or(problem!(OtherFile, "not an Aidyn Chronicles save"))?;
    let mut b = Builder::new(&d);
    b.inside(save, |outer, inner| mpk::put(outer, inner, ours, true));
    b.info(&["Info", "Saved games"], d.chunks_exact(NOTE).filter(|n| sum(n) == be32(n, SUM)).count());
    for (i, note) in d.chunks_exact(NOTE).enumerate() {
        if sum(note) != be32(note, SUM) {
            continue;
        }
        let from = i * NOTE;
        let slot = format!("Save {}", i + 1);
        b.ranged(&[&slot, "General", "Gold"], from + GOLD / 8, Kind::U32, 0, OPEN);
        let mut seen = vec![0];
        for sheet in sheets() {
            let who = bits(note, sheet, 8);
            // Whoever is in the party waits at the camp as well, as they were when they joined.
            if seen.contains(&who) {
                continue;
            }
            seen.push(who);
            if let Some((_, name)) = NAMES.iter().find(|(n, _)| *n == who) {
                member(&mut b, note, [&slot, name], from, sheet);
            }
        }
        let mut at = STACKS;
        for (group, names) in ITEMS {
            for name in names {
                if !name.is_empty() {
                    b.bits(&[&slot, group, name], from + at / 8, Kind::U16, (at % 8) as u32, 8, 0, 0, 99);
                }
                at += 8;
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Against(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up pak with one saved game.
#[cfg(test)]
pub(crate) fn sample() -> Vec<u8> {
    let mut d = vec![0; NOTE];
    put_bits(&mut d, GOLD, 32, 250);
    put_bits(&mut d, MEMBERS[0], 8, 0x3f);
    for row in [STATS_AT, STATS_AT + STATS_LEN] {
        put_bits(&mut d, MEMBERS[0] + row, 8, 24);
        put_bits(&mut d, MEMBERS[0] + row + 14, 6, 3);
    }
    put_bits(&mut d, MEMBERS[0] + SKILLS_AT + 4, 4, CLOSED);
    put_bits(&mut d, STACKS + 8, 8, 7);
    let new = sum(&d);
    d[SUM..].copy_from_slice(&new.to_be_bytes());
    mpk::build(&[(*b"NAYE", d)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_raised_attribute_is_not_a_wound() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let one = &doc.view["Save 1"];
        assert_eq!(one["General"]["Gold"], 250);
        assert_eq!(one["Characters"]["Alaron"]["Level"], 3);
        assert_eq!(one["Skills"]["Alaron"]["Diplomat"], "-");
        assert_eq!(one["Materials"]["Herb"], 7);
        doc.set("/Save 1/Characters/Alaron/Stamina", 90.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        let note = open(&new).unwrap();
        assert_eq!(bits(&note, MEMBERS[0] + STATS_AT + STATS_LEN, 8), 90);
        assert_eq!(parse(&new).unwrap().view["Save 1"]["Characters"]["Alaron"]["Stamina"], 90);
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Aidyn Chronicles", &sample(), 40);
    }
}
