//! Dungeon Lords (`gameNN.sav`), the first release, the Collector's Edition and the Steam Edition.
//! A plain file with no checksum. The hero's record comes last, and starts with the name; two older
//! copies of it are left alone. The Steam Edition keeps some values a little further on.
//! Offsets from the Dungeon Lords Save Editor (MIT).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

/// (version at the start of the file, how far everything after the protections moved)
const VERSIONS: [(u32, usize); 3] = [(140, 0), (150, 0), (201, 18)];
const HERO_NAME: usize = 0xFC;
/// The record is always this close to the end.
const TAIL: usize = 60_000;
const RECORD: usize = 2000;

const ATTRIBUTES: [&str; 6] = ["Strength", "Intelligence", "Dexterity", "Agility", "Vitality", "Honor"];
const PROTECTIONS: [&str; 6] = ["Magic", "Fire", "Petrification", "Poison", "Ice", "Gas"];

#[rustfmt::skip]
const SKILLS: [(&str, &str, usize); 43] = [
    ("Weapons", "Light Weapons", 247), ("Weapons", "Medium Weapons", 255), ("Weapons", "Heavy Weapons", 263),
    ("Weapons", "Light Polearms", 271), ("Weapons", "Heavy Polearms", 279), ("Weapons", "Light Dual Wield", 287),
    ("Weapons", "Medium Dual Wield", 295), ("Weapons", "Thrown Weapons", 303), ("Weapons", "Archery", 311),
    ("Defense", "Parry", 319), ("Defense", "Light Armor", 327), ("Defense", "Medium Armor", 335),
    ("Defense", "Heavy Armor", 343), ("Defense", "Light Shields", 351), ("Defense", "Medium Shields", 359),
    ("Defense", "Heavy Shields", 367),
    ("General", "Athletics", 375), ("General", "Scout", 383), ("General", "Bargain", 391), ("General", "Repair", 399),
    ("Thief", "Pick Locks", 415), ("Thief", "Inspect", 423), ("Thief", "Disarm Traps", 431), ("Thief", "Sneak", 439),
    ("Thief", "Steal", 447),
    ("Magic", "Identify Items", 455), ("Magic", "Arcane Magic", 471), ("Magic", "Celestial Magic", 479),
    ("Magic", "Nether Magic", 487), ("Magic", "Rune Magic", 495), ("Magic", "Magic Weapons", 503),
    ("Magic", "Magic Scribe", 511), ("Magic", "Magic Channel", 519), ("Magic", "Alchemy", 527),
    ("Special", "Ninjutsu", 239), ("Special", "Iron Will", 407), ("Special", "Backstab", 463), ("Special", "Inflict Wounds", 535),
    ("Special", "Crushing Blow", 543), ("Special", "Critical Strike", 551), ("Special", "Hawkeye", 559),
    ("Special", "Spellfire", 567), ("Special", "Drain Life", 575),
];

fn u16_at(d: &[u8], at: usize) -> u16 {
    d.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

/// Where the hero's record starts, and how far the later values moved.
fn hero(d: &[u8]) -> Option<(usize, usize)> {
    let version = u32::from_le_bytes(d.get(..4)?.try_into().ok()?);
    let shift = VERSIONS.iter().find(|v| v.0 == version)?.1;
    let name: Vec<u8> = d.get(HERO_NAME..HERO_NAME + 20)?.iter().copied().take_while(|&c| c != 0).chain([0]).collect();
    if !(2..=20).contains(&name.len()) || name.iter().take(name.len() - 1).any(|&c| c < 0x20) {
        return None;
    }
    let from = d.len().checked_sub(TAIL)?;
    let at = from + d[from..].windows(name.len()).rposition(|w| w == name)?;
    // Six attributes and life, each twice.
    let real = d.len() - at > RECORD && (0..14).all(|i| (1..=9999).contains(&u16_at(d, at + 59 + 2 * i)));
    real.then_some((at, shift))
}

pub fn looks(d: &[u8]) -> bool {
    hero(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (at, shift) = hero(d).ok_or("not a Dungeon Lords save")?;
    let mut b = Builder::new(d);
    let name: Vec<u8> = d[at..at + 20].iter().copied().take_while(|&c| c != 0).collect();
    if name.is_ascii() {
        b.info(&["Hero", "Name"], String::from_utf8_lossy(&name).into_owned());
    }
    b.ranged(&["Hero", "Gold"], at + 161 + shift, Kind::U32, 0, 2_000_000_000);
    b.ranged(&["Hero", "Experience"], at + 165 + shift, Kind::U32, 0, 2_000_000_000);
    b.ranged(&["Hero", "Advancement points"], at + 169 + shift, Kind::U32, 0, 2_000_000_000);
    // Each number is kept twice: as raised, and as it is now with what is worn.
    let mut pair = |group: &str, name: &str, own: usize, hi: i64| {
        let path = [group, name];
        b.ranged(&path, own, Kind::U16, 1, hi);
        let (is, now) = (u16_at(d, own), u16_at(d, own + 2));
        if is == now {
            b.mirror(&path, own + 2);
        }
    };
    pair("Hero", "Life", at + 83, 9999);
    for (i, name) in ATTRIBUTES.iter().enumerate() {
        pair("Attributes", name, at + 59 + 4 * i, 255);
    }
    for (i, name) in PROTECTIONS.iter().enumerate() {
        b.ranged(&["Protection", name], at + 137 + shift + 4 * i, Kind::U16, 0, 255);
    }
    for (group, name, off) in SKILLS {
        b.ranged(&["Skills", group, name], at + off + shift, Kind::U16, 0, 100);
    }
    Ok(b.finish("Dungeon Lords save", Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(version: u32) -> (Vec<u8>, usize) {
        let mut d = vec![0u8; 100_000];
        d[..4].copy_from_slice(&version.to_le_bytes());
        d[HERO_NAME..HERO_NAME + 6].copy_from_slice(b"Player");
        let at = d.len() - 33_463;
        for copy in [at - 20_000, at] {
            d[copy..copy + 6].copy_from_slice(b"Player");
            for i in 0..14 {
                d[copy + 59 + 2 * i] = 15;
            }
        }
        (d, at)
    }

    #[test]
    fn the_last_copy_of_the_hero_is_edited() {
        for (version, shift) in VERSIONS {
            let (mut d, at) = made(version);
            d[at + 161 + shift] = 50;
            d[at + 415 + shift] = 3;
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Hero/Gold").unwrap(), 50);
            assert_eq!(doc.view.pointer("/Skills/Thief/Pick Locks").unwrap(), 3);
            doc.set("/Attributes/Strength", 200.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!((out[at + 59], out[at + 61], out[at - 20_000 + 59]), (200, 200, 15));
        }
        assert!(!looks(&made(7).0));
        assert!(!looks(&made(150).0[..70_000]));
    }
}
