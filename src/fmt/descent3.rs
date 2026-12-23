//! Descent 3 saves (`savegame/saveg000`): the objects of the level, the player's ship first, and
//! then the record of the player with energy, score, weapons and ammo.
//! Layout from the game's source, DescentDevelopers/Descent3 (GPL-3.0).

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Descent 3 save";
/// The version of the save, after the 32 letters of its name.
const VERSION: &[u8] = &[2, 0, 1, 0];
/// Written before each object; the player's ship is the first one, of type 4.
const OBJECT: &[u8] = &[0x0b, 0xdb, 0xba, 0];
const SHIP_NAME: usize = 76;
const SHIELDS: usize = 92;
/// The record of the player, and its size as written before it.
const PLAYER: usize = 496;
const FACING: usize = 20;
const SHIP: usize = 60;
const SCORE: usize = 88;
const ENERGY: usize = 104;
const OWNED: usize = 168;
const AMMO: usize = 172;
/// Shields and energy go up to 200.
const MOST: i64 = 200;

const WEAPONS: [&str; 20] = [
    tx("Laser"),
    tx("Vauss Cannon"),
    tx("Microwave Cannon"),
    tx("Plasma Cannon"),
    tx("Fusion Cannon"),
    tx("Super Laser"),
    tx("Mass Driver"),
    tx("Napalm Cannon"),
    tx("EMD Gun"),
    tx("Omega Cannon"),
    tx("Concussion missiles"),
    tx("Homing missiles"),
    tx("Impact Mortars"),
    tx("Smart missiles"),
    tx("Mega missiles"),
    tx("Frag missiles"),
    tx("Guided missiles"),
    tx("Napalm rockets"),
    tx("Cyclone missiles"),
    tx("Black Shark missiles"),
];

/// The weapons with ammo, and how much of it the Pyro-GL and the other ships hold.
const CARRIED: [(usize, i64, i64); 13] = [
    (1, 10_000, 15_000),
    (6, 20, 20),
    (7, 1_000, 700),
    (10, 15, 12),
    (11, 15, 12),
    (12, 7, 7),
    (13, 3, 3),
    (14, 2, 2),
    (15, 7, 7),
    (16, 10, 10),
    (17, 5, 5),
    (18, 7, 7),
    (19, 1, 1),
];

fn f32_at(d: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes"))
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes"))
}

/// The first object, when it is the player's ship and has no name of its own.
fn ship(d: &[u8]) -> Option<usize> {
    let at = memchr::memmem::find(d, OBJECT)?;
    (d.get(at + 4..at + 7)? == [4, 1, 0] && *d.get(at + SHIP_NAME)? == 0 && at + SHIELDS + 4 <= d.len()).then_some(at)
}

/// The player's record: its size, a rotation, one of the few ships and an energy the game allows.
fn player(d: &[u8], from: usize) -> Option<usize> {
    let size = (PLAYER as u16).to_le_bytes();
    let mut found = memchr::memmem::find_iter(&d[from..], &size).map(|i| from + i + 2).filter(|&p| {
        p + PLAYER <= d.len()
            && u32_at(d, p + SHIP) < 8
            && (0.0..=1000.0).contains(&f32_at(d, p + ENERGY))
            && (0..3).all(|r| {
                let row = [0, 4, 8].map(|c| f32_at(d, p + FACING + r * 12 + c));
                (row.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 0.001
            })
    });
    let at = found.next()?;
    found.next().is_none().then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    d.get(32..36) == Some(VERSION) && memchr::memmem::find(d, b".mn3\0").is_some() && ship(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("This is not a Descent 3 save.".into());
    }
    let ship = ship(d).ok_or("The ship was not found in this save.")?;
    let at = player(d, ship).ok_or("The player was not found in this save.")?;
    let mut b = Builder::new(d);
    let name = &d[..32];
    b.info(&["Save", "Name"], String::from_utf8_lossy(&name[..name.iter().position(|c| *c == 0).unwrap_or(32)]).into_owned());
    // The level's number, then the file of the mission.
    let mission = memchr::memmem::find(d, b".mn3\0").expect("looks() saw it");
    if let Some(end) = d[..mission].iter().rposition(|c| !c.is_ascii_alphanumeric() && *c != b'_').filter(|e| *e > 0) {
        b.info(&["Save", "Level"], i64::from(i16::from_le_bytes([d[end - 1], d[end]])));
    }
    for (label, place) in [("Shields", ship + SHIELDS), ("Energy", at + ENERGY)] {
        b.ranged(&["Ship", label], place, Kind::F32, 1, MOST.max(f32_at(d, place).ceil() as i64));
    }
    b.ranged(&["Ship", "Score"], at + SCORE, Kind::I32, 0, 9_999_999.max(u32_at(d, at + SCORE).cast_signed().into()));
    for (i, name) in WEAPONS.iter().enumerate() {
        b.tick(&["Weapons", name, "Owned"], at + OWNED, Kind::U32, i as u32);
    }
    let pyro = u32_at(d, at + SHIP) == 0;
    for (i, small, large) in CARRIED {
        let place = at + AMMO + 2 * i;
        let now = i64::from(u16::from_le_bytes([d[place], d[place + 1]]));
        b.ranged(&["Ammo", WEAPONS[i]], place, Kind::U16, 0, now.max(if pyro { small } else { large }));
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (Vec<u8>, usize, usize) {
        let mut d = b"level02-1".to_vec();
        d.resize(32, 0);
        d.extend(VERSION);
        d.resize(100, 0);
        d.extend([7, 0]);
        d.extend(b"d3.mn3\0");
        d.resize(300, 0);
        let ship = d.len();
        d.extend(OBJECT);
        d.extend([4, 1, 0]);
        d.resize(ship + SHIELDS, 0);
        d.extend(168f32.to_le_bytes());
        d.resize(600, 0);
        d.extend((PLAYER as u16).to_le_bytes());
        let at = d.len();
        d.resize(at + PLAYER, 0);
        for i in 0..3 {
            d[at + FACING + i * 16..][..4].copy_from_slice(&1f32.to_le_bytes());
        }
        d[at + ENERGY..][..4].copy_from_slice(&87.5f32.to_le_bytes());
        d[at + OWNED] = 0x21;
        d[at + AMMO + 20] = 15;
        d.resize(1_400, 0);
        (d, ship, at)
    }

    #[test]
    fn the_ship_and_its_weapons_change_where_they_are_written() {
        let (d, ship, at) = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Save/Level").unwrap(), 7);
        assert_eq!(doc.view.pointer("/Ship/Energy").unwrap(), 87.5);
        assert_eq!(doc.view.pointer("/Weapons/Super Laser/Owned").unwrap(), true);
        assert!(doc.set("/Ammo/Concussion missiles", 16.into()).is_err());
        assert!(doc.set("/Ship/Shields", 201.into()).is_err());
        doc.set("/Ship/Shields", 200.into()).unwrap();
        doc.set("/Weapons/Vauss Cannon/Owned", true.into()).unwrap();
        doc.set("/Ammo/Vauss Cannon", 10_000.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!((f32_at(&new, ship + SHIELDS), new[at + OWNED]), (200.0, 0x23));
        assert_eq!(new[at + AMMO + 2..][..2], 10_000u16.to_le_bytes());
        assert!(parse(&d[1..]).is_err());
        assert!(parse(&d[..at]).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("saveg000", &sample().0, 30);
    }
}
