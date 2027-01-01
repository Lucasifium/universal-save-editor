//! Dungeon Lords (`gameNN.sav`), the first release, the Collector's Edition and the Steam Edition.
//! A plain file with no checksum. The hero's record comes last, and starts with the name; two older
//! copies of it are left alone. The Steam Edition keeps some values a little further on.
//! Offsets from the Dungeon Lords Save Editor (MIT).

use super::bytes::le16_or_0;
use super::fields::{open_to, Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

/// (version at the start of the file, how far the protections and everything after them moved)
const VERSIONS: [(u32, usize); 3] = [(140, 0), (150, 0), (201, 18)];
const HERO_NAME: usize = 0xFC;
/// The record is always this close to the end.
const TAIL: usize = 60_000;
const RECORD: usize = 2000;

const ATTRIBUTES: [&str; 6] = ["Strength", "Intelligence", "Dexterity", "Agility", "Vitality", "Honor"];
const PROTECTIONS: [&str; 6] = ["Magic", "Fire", "Petrification", "Poison", "Ice", "Gas"];

#[rustfmt::skip]
const SKILLS: [(&str, usize); 43] = [
    ("Light Weapons", 247), ("Medium Weapons", 255), ("Heavy Weapons", 263), ("Light Polearms", 271),
    ("Heavy Polearms", 279), ("Light Dual Wield", 287), ("Medium Dual Wield", 295), ("Thrown Weapons", 303),
    ("Archery", 311), ("Parry", 319), ("Light Armor", 327), ("Medium Armor", 335),
    ("Heavy Armor", 343), ("Light Shields", 351), ("Medium Shields", 359), ("Heavy Shields", 367),
    ("Athletics", 375), ("Scout", 383), ("Bargain", 391), ("Repair", 399),
    ("Pick Locks", 415), ("Inspect", 423), ("Disarm Traps", 431), ("Sneak", 439),
    ("Steal", 447), ("Identify Items", 455), ("Arcane Magic", 471), ("Celestial Magic", 479),
    ("Nether Magic", 487), ("Rune Magic", 495), ("Magic Weapons", 503), ("Magic Scribe", 511),
    ("Magic Channel", 519), ("Alchemy", 527), ("Ninjutsu", 239), ("Iron Will", 407),
    ("Backstab", 463), ("Inflict Wounds", 535), ("Crushing Blow", 543), ("Critical Strike", 551),
    ("Hawkeye", 559), ("Spellfire", 567), ("Drain Life", 575),
];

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
    let real = d.len() - at > RECORD && (0..14).all(|i| (1..=9999).contains(&le16_or_0(d, at + 59 + 2 * i)));
    real.then_some((at, shift))
}

pub fn looks(d: &[u8]) -> bool {
    hero(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (at, shift) = hero(d).ok_or(problem!(OtherFile, "not a Dungeon Lords save"))?;
    let mut b = Builder::new(d);
    let name: Vec<u8> = d[at..at + 20].iter().copied().take_while(|&c| c != 0).collect();
    if name.is_ascii() {
        b.info(&["Hero", "Name"], String::from_utf8_lossy(&name).into_owned());
    }
    b.ranged(&["Hero", "Gold"], at + 161 + shift, Kind::U32, 0, OPEN);
    b.ranged(&["Hero", "Experience"], at + 165 + shift, Kind::U32, 0, OPEN);
    b.ranged(&["Hero", "Advancement points"], at + 169 + shift, Kind::U32, 0, OPEN);
    // Each number is kept twice: as raised, and as it is now with what is worn.
    let mut pair = |group: &str, name: &str, own: usize, hi: i64| {
        let path = [group, name];
        b.ranged(&path, own, Kind::U16, 1, hi);
        let (is, now) = (le16_or_0(d, own), le16_or_0(d, own + 2));
        if is == now {
            b.mirror(&path, own + 2);
        }
    };
    pair("Hero", "Life", at + 83, open_to(9_999));
    for (i, name) in ATTRIBUTES.iter().enumerate() {
        pair("Attributes", name, at + 59 + 4 * i, 255);
    }
    // A protection is kept twice as well. The second number is the first with what the gear
    // adds, so it moves by as much.
    for (i, name) in PROTECTIONS.iter().enumerate() {
        let own = at + 137 + shift + 4 * i;
        b.ranged(&["Protection", name], own, Kind::U16, 0, 255);
        let (is, now) = (le16_or_0(d, own), le16_or_0(d, own + 2));
        if now >= is {
            b.mirror_less(&["Protection", name], own + 2, i64::from(is) - i64::from(now));
        }
    }
    for (name, off) in SKILLS {
        b.ranged(&["Skills", name], at + off + shift, Kind::U16, 0, 100);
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
            assert_eq!(doc.view.pointer("/Skills/Pick Locks").unwrap(), 3);
            doc.set("/Attributes/Strength", 200.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!((out[at + 59], out[at + 61], out[at - 20_000 + 59]), (200, 200, 15));
            // Fire protection of 10, and 25 with the gear: the gear's 15 stay on top.
            let fire = at + 137 + shift + 4;
            let mut d = d.clone();
            (d[fire], d[fire + 2]) = (10, 25);
            let mut doc = parse(&d).unwrap();
            doc.set("/Protection/Fire", 40.into()).unwrap();
            doc.set("/Protection/Magic", 30.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!((out[fire], out[fire + 2], out[fire - 4], out[fire - 2]), (40, 55, 30, 30));
        }
        assert!(!looks(&made(7).0));
        assert!(!looks(&made(150).0[..50_000]));
    }
}
