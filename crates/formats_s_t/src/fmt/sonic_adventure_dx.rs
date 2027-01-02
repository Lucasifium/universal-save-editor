//! Sonic Adventure DX saves (`SonicDX01.snc`): one fixed table of 1392 bytes with a CRC-16 of the
//! rest in front. Places from the headers of the SADX Mod Loader. The GameCube game keeps the same
//! table with its numbers the other way around, behind the banner and icon of its `.gci` file.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Sonic Adventure DX save";

const SIZE: usize = 1392;
const PLAYED: usize = 4;
/// Where the table is in a GameCube save.
const GAMECUBE: usize = 0x1480;
const EMBLEMS: usize = 576;
const LIVES: usize = 594;
const EVENTS: usize = 608;
const RINGS: usize = 1244;
const METAL: usize = 1388;
const MOST_EMBLEMS: u32 = 130;
const MOST_RINGS: i64 = OPEN;
/// The lives are kept in one signed byte.
const MOST_LIVES: i64 = 127;

/// The characters in the order of their lives, and the event that opens each story.
const HEROES: [(&str, usize); 7] = [("Sonic", 0x41), ("Tails", 0x42), ("Knuckles", 0x43), ("Amy", 0x44), ("Gamma", 0x45), ("Big", 0x46), ("Super Sonic", 0x47)];

const UPGRADES: [(&str, usize); 12] = [
    (tx("Light Speed Shoes"), 0x8D),
    (tx("Crystal Ring"), 0x8E),
    (tx("Ancient Light"), 0x9F),
    (tx("Jet Anklet"), 0xCD),
    (tx("Rhythm Badge"), 0xDB),
    (tx("Shovel Claw"), 0x119),
    (tx("Fighting Gloves"), 0x11A),
    (tx("Warrior Feather"), 0x152),
    (tx("Long Hammer"), 0x15E),
    (tx("Jet Booster"), 0x189),
    (tx("Laser Blaster"), 0x18A),
    (tx("Power Rod"), 0x1D1),
];

fn sum(d: &[u8]) -> u32 {
    let c = d[PLAYED..].iter().fold(0xFFFFu16, |c, b| (0..8).fold(c ^ u16::from(*b), |c, _| if c & 1 == 1 { c >> 1 ^ 0x8408 } else { c >> 1 }));
    u32::from(!c)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d[..PLAYED] == sum(d).to_le_bytes()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Sonic Adventure DX save").into());
    }
    Ok(read(Builder::new(d), d).finish(KIND, Checksum::Custom(|d| {
        let sum = sum(d);
        d[..PLAYED].copy_from_slice(&sum.to_le_bytes());
    })))
}

pub fn looks_gamecube(d: &[u8]) -> bool {
    d.len() == 0x2040
        && d.starts_with(b"GXS")
        && d[8..].starts_with(b"SONICADVENTURE_DX_PLAYRECORD")
        && d[GAMECUBE..GAMECUBE + PLAYED] == sum(&d[GAMECUBE..GAMECUBE + SIZE]).to_be_bytes()
}

pub fn parse_gamecube(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_gamecube(d) {
        return Err(problem!(OtherFile, "This is not a Sonic Adventure DX save").into());
    }
    let table = &d[GAMECUBE..GAMECUBE + SIZE];
    let mut b = Builder::new(table);
    b.big_endian = true;
    let mut b = read(b, table);
    b.inside(d, |file, table| [&file[..GAMECUBE], table, &file[GAMECUBE + SIZE..]].concat());
    Ok(b.finish(KIND, Checksum::Custom(|d| {
        let sum = sum(d);
        d[..PLAYED].copy_from_slice(&sum.to_be_bytes());
    })))
}

fn read<'a>(mut b: Builder<'a>, d: &[u8]) -> Builder<'a> {
    let ones = |at: usize, len: usize| d[at..at + len].iter().map(|n| n.count_ones()).sum::<u32>();
    b.ranged(&["Save", tx("Black market rings")], RINGS, Kind::I32, 0, MOST_RINGS);
    b.info(&["Save", tx("Emblems")], ones(EMBLEMS, 17).min(MOST_EMBLEMS));
    b.info(&["Save", tx("Metal Sonic emblems")], ones(METAL, 4));
    for (i, (who, open)) in HEROES.into_iter().enumerate() {
        b.ranged(&["Characters", who, "Lives"], LIVES + i, Kind::U8, 0, MOST_LIVES);
        b.tick(&["Characters", who, tx("Story open")], EVENTS + open / 8, Kind::U8, open as u32 % 8);
    }
    for (label, event) in UPGRADES {
        b.tick(&["Upgrades", label, "Found"], EVENTS + event / 8, Kind::U8, event as u32 % 8);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_lives_and_upgrades_change_with_the_sum() {
        let mut d = vec![0; SIZE];
        d[LIVES] = 4;
        d[EVENTS + 8] = 2;
        d[EMBLEMS..EMBLEMS + 17].fill(255);
        let sum = sum(&d);
        d[..4].copy_from_slice(&sum.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Save"]["Emblems"], &doc.view["Characters"]["Sonic"]["Story open"], &doc.view["Characters"]["Big"]["Story open"]), (&130.into(), &true.into(), &false.into()));
        doc.set("/Save/Black market rings", 5_000.into()).unwrap();
        doc.set("/Characters/Sonic/Lives", 99.into()).unwrap();
        doc.set("/Upgrades/Light Speed Shoes/Found", true.into()).unwrap();
        assert!(doc.set("/Characters/Sonic/Lives", 128.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!((out[RINGS..RINGS + 2].to_vec(), out[LIVES], out[EVENTS + 17]), (5_000u16.to_le_bytes().to_vec(), 99, 0x20));
        d[RINGS] ^= 1;
        assert!(!looks(&d));
    }

    #[test]
    fn a_gamecube_save_reads_the_same_table() {
        let mut d = b"GXSE8P\xFF\0SONICADVENTURE_DX_PLAYRECORD_1".to_vec();
        d.resize(0x2040, 0);
        d[GAMECUBE + RINGS..][..4].copy_from_slice(&500u32.to_be_bytes());
        d[GAMECUBE + LIVES] = 9;
        let seal = |d: &mut [u8]| {
            let sum = sum(&d[GAMECUBE..GAMECUBE + SIZE]);
            d[GAMECUBE..GAMECUBE + PLAYED].copy_from_slice(&sum.to_be_bytes());
        };
        seal(&mut d);
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap() == d), (KIND, true));
        assert_eq!((doc.view["Save"]["Black market rings"].as_i64(), doc.view["Characters"]["Sonic"]["Lives"].as_i64()), (Some(500), Some(9)));
        doc.set("/Save/Black market rings", 99_999.into()).unwrap();
        d[GAMECUBE + RINGS..][..4].copy_from_slice(&99_999u32.to_be_bytes());
        seal(&mut d);
        assert_eq!(doc.to_bytes().unwrap(), d);
    }
}
