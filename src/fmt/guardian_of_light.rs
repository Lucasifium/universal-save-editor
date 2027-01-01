//! Lara Croft and the Guardian of Light (2010, PC): `autosave.lcgolsave`. The file is the unpacked
//! length, one zlib stream and zeros, as many as make the file four bytes longer than the unpacked
//! data. Inside are a header with the picture (`RGMH`) and, at 0x2028, the save with three
//! CRC-32s: of the data at 0x204C, of the twelve bytes before the data at 0x203C and of the
//! block's own head at 0x2040. All little-endian.
//!
//! A bit from 0x4A30 for each find: two for every artifact, one for a weapon or a relic. What is
//! equipped is kept by number, so that can't be taken away.

use std::io::{Read, Write};

use super::bytes::{le32, put32};
use super::fields::{Builder, Checksum, Kind};
use super::sums::crc32_bzip2;
use crate::tree::TreeDoc;

pub const KIND: &str = "Lara Croft and the Guardian of Light save";
const HEAD: usize = 0x2028;
const DATA: usize = 0x2050;
const PAYLOAD: usize = 0x18_0000;
const LEN: usize = DATA + PAYLOAD;
const FINDS: usize = 0x4A30;
const TOTAL: usize = 0x2398;
const LEVELS: usize = 0x23C0;
const LEVEL: usize = 0xF0;

/// Each level's name and the place of its record.
const STORY: [(&str, usize); 14] = [
    ("Temple of Light", 6),
    ("Temple Grounds", 1),
    ("Spider Tomb", 2),
    ("The Summoning", 3),
    ("Forgotten Gate", 8),
    ("Toxic Swamp", 4),
    ("Flooded Passage", 5),
    ("The Jaws of Death", 7),
    ("Twisting Bridge", 9),
    ("Fiery Depths", 13),
    ("Belly of the Beast", 10),
    ("Stronghold Passage", 14),
    ("The Mirror's Wake", 12),
    ("Xolotl's Stronghold", 11),
];
/// Two bits each from bit 8.
const ARTIFACTS: [&str; 20] = [
    "Clay Owl", "Stone Owl", "Gold Owl", "Clay Feather", "Stone Feather", "Gold Feather", "Clay Arrow", "Stone Arrow", "Gold Arrow",
    "Clay Lizard", "Stone Lizard", "Gold Lizard", "War Drum", "Wind Drum", "Serpent Drum", "White Drum", "Dark Drum", "Stone Serpent",
    "Clay Serpent", "Jade Heart",
];
/// From bit 50.
const WEAPONS: [&str; 28] = [
    "Handgun", "Assault Rifle", "Magnums", "Shotgun", "Bolt Action Rifle", "Automatic Shotgun", "Flamethrower", "Fast Action Rifle", "AR-06",
    "Lightweight Machine Pistols", "Double Barrel Shotgun", "Grenade Launcher", "Hand Cannons", "High Power Assault Rifle", "Automatic Pistols",
    "High Power Flame Thrower", "High Power Single Shot Rifle", "Submachine Gun", "Chaingun", "Spear of Fire", "Rocket Launcher",
    "Heavy Grenade Launcher", "Dual SMG", "Railgun", "High Power Shotgun", "Golden Shotgun", "Spear of Light", "Spear of Darkness",
];
/// From bit 88.
const RELICS: [&str; 20] = [
    "Knife of Itzli", "Eye of Cipactli", "Headdress of Ehecatl", "Scepter of Huitzilopochtli", "Scepter of Cihuacoatl", "Arrow of Tezcatlipoca",
    "Two Arrows of Tezcatlipoca", "Three Arrows of Tezcatlipoca", "Golden Eye of Cipactli", "Golden Knife of Itzli",
    "Golden Scepter of Huitzilopochtli", "Golden Scepter of Cihuacoatl", "Golden Arrow of Tezcatlipoca", "Mask of Tezcatlipoca",
    "Mask of Ehecatl", "Mask of Itzli", "Mask of Cipactli", "Fist of Tezcatlipoca", "Golden Shroud of Cihuacoatl", "Mask of Xolotl",
];
/// The numbers of what is equipped, and the bit that number 0 would have.
const EQUIPPED: [(usize, u32); 6] = [(0x4A48, 30), (0x4A50, 30), (0x4A58, 30), (0x4B48, 7), (0x4B50, 7), (0x4B58, 87)];

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() < 8 || le32(d, 0) as usize != LEN || d[4] != 0x78 {
        return None;
    }
    let mut z = flate2::read::ZlibDecoder::new(&d[4..]).take(LEN as u64 + 1);
    let mut head = vec![0; HEAD + 16];
    z.read_exact(&mut head).ok()?;
    if !head.starts_with(b"RGMH") || &head[HEAD..HEAD + 4] != b"PCUD" {
        return None;
    }
    z.read_to_end(&mut head).ok()?;
    let ok = head.len() == LEN && le32(&head, 0x2044) as usize == PAYLOAD && le32(&head, 0x204C) == crc32_bzip2(&head[DATA..]);
    ok.then_some(head)
}

fn pack(_: &[u8], raw: &[u8]) -> Vec<u8> {
    let mut raw = raw.to_vec();
    for (at, from, to) in [(0x204C, DATA, LEN), (0x203C, 0x2044, DATA), (0x2040, HEAD, 0x2040)] {
        let sum = crc32_bzip2(&raw[from..to]);
        put32(&mut raw, at, sum);
    }
    let mut out = (raw.len() as u32).to_le_bytes().to_vec();
    let mut z = flate2::write::ZlibEncoder::new(&mut out, flate2::Compression::best());
    // Writing to memory doesn't fail.
    let _ = z.write_all(&raw).and_then(|()| z.try_finish());
    drop(z);
    out.resize((raw.len() + 4).max(out.len()), 0);
    out
}

pub fn looks(d: &[u8]) -> bool {
    unpack(d).is_some()
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let raw = unpack(file).ok_or(problem!(OtherFile, "not a Guardian of Light save"))?;
    let mut b = Builder::new(&raw);
    b.inside(file, pack);
    let yes = [("No".to_string(), 0), ("Yes".to_string(), 1)];
    let open = [("Locked".to_string(), 0), ("Open".to_string(), 1)];
    b.info(&["Game", "Total score"], le32(&raw, TOTAL));
    for (level, i) in STORY {
        let at = LEVELS + LEVEL * i;
        match le32(&raw, at) {
            // The first level is always open.
            0 | 1 if level != STORY[0].0 => {
                b.pick(&["Levels", level, "State"], at, Kind::U32, &open);
            }
            state => b.info(&["Levels", level, "State"], if state == 7 { "Completed" } else { "Open" }),
        }
        b.info(&["Levels", level, "Best score"], le32(&raw, at + 0xA8));
    }
    let worn: Vec<u32> = EQUIPPED.iter().filter(|(at, _)| le32(&raw, *at) != 0).map(|(at, zero)| le32(&raw, *at).wrapping_add(*zero)).collect();
    let mut find = |path: &[&str], bit: u32| {
        let at = FINDS + bit as usize / 8;
        if worn.contains(&bit) && raw[at] >> (bit % 8) & 1 == 1 {
            b.info(path, "Yes");
        } else {
            b.pick_bits(path, at, Kind::U8, bit % 8, 1, &yes);
        }
    };
    for (name, bit) in WEAPONS.iter().zip(50..) {
        find(&["Weapons", name, "Owned"], bit);
    }
    for (name, bit) in ARTIFACTS.iter().zip((8..).step_by(2)) {
        find(&["Artifacts", name, "1st copy"], bit);
        find(&["Artifacts", name, "2nd copy"], bit + 1);
    }
    for (name, bit) in RELICS.iter().zip(88..) {
        find(&["Relics", name, "Owned"], bit);
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut raw = vec![0; LEN];
        raw[..4].copy_from_slice(b"RGMH");
        raw[HEAD..HEAD + 4].copy_from_slice(b"PCUD");
        put32(&mut raw, 0x2044, PAYLOAD as u32);
        put32(&mut raw, 0x2048, DATA as u32);
        put32(&mut raw, LEVELS + LEVEL * 6, 7);
        put32(&mut raw, LEVELS + LEVEL, 1);
        // The handgun is equipped, the magnums are not.
        put32(&mut raw, 0x4A48, 20);
        raw[FINDS + 6] = 0b10100;
        pack(&[], &raw)
    }

    #[test]
    fn finds_and_levels_are_written() {
        let d = sample();
        assert_eq!(d.len(), LEN + 4);
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (KIND, d));
        assert!(!doc.editable.contains_key("/Weapons/Handgun/Owned") && !doc.editable.contains_key("/Levels/Temple of Light/State"));
        assert_eq!(doc.view["Weapons"]["Magnums"]["Owned"], "Yes");
        doc.set("/Weapons/Railgun/Owned", "Yes".into()).unwrap();
        doc.set("/Artifacts/Jade Heart/2nd copy", "Yes".into()).unwrap();
        doc.set("/Levels/Spider Tomb/State", "Open".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let raw = unpack(&out).unwrap();
        assert_eq!((raw[FINDS + 5], raw[FINDS + 9], le32(&raw, LEVELS + 2 * LEVEL)), (0x80, 2, 1));
        assert_eq!(le32(&raw, 0x203C), crc32_bzip2(&raw[0x2044..DATA]));
        assert_eq!(le32(&raw, 0x2040), crc32_bzip2(&raw[HEAD..0x2040]));
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for end in 0..200 {
            assert!(parse(&d[..end]).is_err());
            let mut d = d.clone();
            d[end] ^= 0x55;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("autosave.lcgolsave", &sample(), 3);
    }
}
