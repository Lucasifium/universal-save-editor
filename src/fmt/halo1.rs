//! The checkpoint of Halo: Combat Evolved on PC (`savegame.bin`, 4,718,592 bytes): the game's
//! memory for the level as it was, always loaded at the same address. Everything in it sits in
//! tables with a name, the size of a row and the mark `@t@d`. The player's row has the number of
//! the Chief's own object, and the object table says where in the file that object is.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const SIZE: usize = 0x48_0000;
const KIND: &str = "Halo: Combat Evolved save";
/// Where the game loads the file.
const BASE: usize = 0x4000_0000;
const VERSION: usize = 0x104;
const DIFFICULTY: usize = 0x126;
const LEVELS: [&str; 4] = ["Easy", "Normal", tx("Heroic"), "Legendary"];
const TABLE_HEAD: usize = 0x38;
const NOTHING: u32 = u32::MAX;

/// The most of each grenade the Chief can carry.
const GRENADES: i64 = 4;
/// The counter on the screen has three digits.
const SPARE: i64 = 999;

const PLAYER: u8 = 0;
const WEAPON: u8 = 2;

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn f32_at(d: &[u8], at: usize) -> Option<f32> {
    u32_at(d, at).map(f32::from_bits).filter(|v| v.is_finite())
}

fn level(d: &[u8]) -> Option<&str> {
    let name = d.get(4..VERSION)?.split(|&b| b == 0).next()?;
    std::str::from_utf8(name).ok()?.strip_prefix("levels\\")?.rsplit('\\').next()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && level(d).is_some() && d.get(VERSION..VERSION + 6) == Some(b"01.00.")
}

/// Where the rows of a table start.
fn rows(d: &[u8], name: &str, row: u16) -> Option<usize> {
    let mut want = name.as_bytes().to_vec();
    want.resize(32, 0);
    let at = memchr::memmem::find(d, &want)?;
    (u16_at(d, at + 34) == Some(row) && d.get(at + 40..at + 44) == Some(b"@t@d")).then_some(at + TABLE_HEAD)
}

/// Where an object of this kind is in the file, and how long it is.
fn object(d: &[u8], table: usize, handle: u32, kind: u8) -> Option<(usize, usize)> {
    let row = table + (handle & 0xffff) as usize * 12;
    let known = u16_at(d, row)? == (handle >> 16) as u16 && *d.get(row + 3)? == kind;
    let (size, at) = (usize::from(u16_at(d, row + 6)?), (u32_at(d, row + 8)? as usize).checked_sub(BASE)?);
    (known && at.checked_add(size)? <= d.len()).then_some((at, size))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let gone = "The Master Chief isn't in this checkpoint. Use one saved while you were alive.";
    let objects = rows(d, "object", 12).ok_or(gone)?;
    let players = rows(d, "players", 0x200).ok_or(gone)?;
    let chief = u32_at(d, players + 0x34).ok_or(gone)?;
    let (me, _) = object(d, objects, chief, PLAYER).filter(|o| o.1 >= 0x320).ok_or(gone)?;
    let sound = |at: usize| f32_at(d, me + at).is_some_and(|v| (1.0..=10_000.0).contains(&v)) && f32_at(d, me + at + 8).is_some_and(|v| (0.0..=10.0).contains(&v));
    if !sound(0xd8) || !sound(0xdc) {
        return Err(gone.into());
    }

    let mut b = Builder::new(d);
    b.info(&["Player", "Level"], level(d).unwrap_or_default());
    if let Some(name) = u16_at(d, DIFFICULTY).and_then(|n| LEVELS.get(usize::from(n))) {
        b.info(&["Player", "Difficulty"], crate::i18n::tr(name));
    }
    b.ranged(&["Player", "Health (%)"], me + 0xe0, Kind::PercentF32, 1, 100);
    b.ranged(&["Player", "Shield (%)"], me + 0xe4, Kind::PercentF32, 0, 100);
    b.ranged(&["Player", "Frag grenades"], me + 0x31e, Kind::U8, 0, GRENADES);
    b.ranged(&["Player", "Plasma grenades"], me + 0x31f, Kind::U8, 0, GRENADES);
    for (n, place) in (0..4).map(|n| (n + 1, me + 0x2f8 + n * 4)) {
        let Some(handle) = u32_at(d, place).filter(|h| *h != NOTHING) else { continue };
        let Some((gun, _)) = object(d, objects, handle, WEAPON).filter(|o| o.1 >= 0x2c0) else { continue };
        let row = format!("{} {n}", crate::i18n::tr("Weapon"));
        let (Some(spare), Some(loaded)) = (u16_at(d, gun + 0x2b6), u16_at(d, gun + 0x2b8)) else { continue };
        if spare == 0 && loaded == 0 {
            // A plasma weapon wears its battery down instead.
            if f32_at(d, gun + 0x240).is_some_and(|v| v > 0.0 && v <= 1.0) {
                b.ranged(&["Weapons", &row, "Battery used (%)"], gun + 0x240, Kind::PercentF32, 0, 100);
            }
        } else {
            b.info(&["Weapons", &row, "Loaded"], loaded);
            b.ranged(&["Weapons", &row, "Spare ammo"], gun + 0x2b6, Kind::U16, 0, SPARE);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        let mut put = |at: usize, v: &[u8]| d[at..at + v.len()].copy_from_slice(v);
        put(4, b"levels\\d40\\d40");
        put(VERSION, b"01.00.09.0620");
        put(DIFFICULTY, &[2, 0]);
        for (at, name, row) in [(0x5_0000, &b"object"[..], 12u16), (0x6_0000, b"players", 0x200)] {
            put(at, name);
            put(at + 34, &row.to_le_bytes());
            put(at + 40, b"@t@d");
        }
        put(0x6_0000 + TABLE_HEAD + 0x34, &0xe42f_0001u32.to_le_bytes());
        for (n, id, kind, size, at) in [(1usize, 0xe42fu16, PLAYER, 0xdecu16, 0x8_0000usize), (2, 0xe432, WEAPON, 0x49c, 0x9_0000), (3, 0xaed6, WEAPON, 0x584, 0xa_0000)] {
            let row = 0x5_0000 + TABLE_HEAD + n * 12;
            put(row, &id.to_le_bytes());
            put(row + 3, &[kind]);
            put(row + 6, &size.to_le_bytes());
            put(row + 8, &((at + BASE) as u32).to_le_bytes());
        }
        for (at, v) in [(0xd8, 75f32), (0xdc, 75.0), (0xe0, 0.5), (0xe4, 1.0)] {
            put(0x8_0000 + at, &v.to_le_bytes());
        }
        for (n, gun) in [0xe432_0002u32, 0xaed6_0003, NOTHING, NOTHING].into_iter().enumerate() {
            put(0x8_0000 + 0x2f8 + n * 4, &gun.to_le_bytes());
        }
        put(0x8_0000 + 0x31e, &[1, 3]);
        put(0x9_0000 + 0x2b6, &[88, 2, 32, 0]);
        put(0xa_0000 + 0x240, &0.25f32.to_le_bytes());
        d
    }

    #[test]
    fn the_chief_and_his_weapons_round_trip() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert!(doc.to_bytes().unwrap() == d);
        assert_eq!(doc.view["Player"]["Health (%)"].as_f64(), Some(50.0));
        assert_eq!(doc.view["Player"]["Plasma grenades"], 3);
        assert_eq!(doc.view["Weapons"]["Weapon 1"], serde_json::json!({ "Loaded": 32, "Spare ammo": 600 }));
        assert_eq!(doc.view["Weapons"]["Weapon 2"]["Battery used (%)"].as_f64(), Some(25.0));
        doc.set("/Player/Health (%)", 100.into()).unwrap();
        doc.set("/Player/Frag grenades", 4.into()).unwrap();
        doc.set("/Weapons/Weapon 1/Spare ammo", 700.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Player"]["Health (%)"].as_f64(), Some(100.0));
        assert_eq!((&again.view["Player"]["Frag grenades"], &again.view["Weapons"]["Weapon 1"]["Spare ammo"]), (&4.into(), &700.into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("savegame.bin", &sample(), 2);
    }

    #[test]
    fn a_checkpoint_without_the_chief_is_refused() {
        let mut d = sample();
        d[0x6_0000 + TABLE_HEAD + 0x34..][..4].fill(0xff);
        assert!(parse(&d).is_err());
        assert!(!looks(&d[..SIZE - 1]));
    }
}
