//! You Are Empty (`Save<N>.ds2gsf`): the level as a list of objects, each a run of named values.
//! A name is a byte of length and the text, followed by a few bytes of type and the value. The
//! player is the character marked as player controlled, and each weapon carries its own reserve.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};

pub const KIND: &str = "You Are Empty save";
const MAGIC: &[u8] = b"\x09DS2EN_gsf";
const PLAYER: &[u8] = b"\x14is_player_controlled";
const LOADED: &[u8] = b"\x0bloaded_ammo\x06\x01\x04";
const RESERVE: &[u8] = b"\x08all_ammo\x06\x01\x04";
const MAXIMUM: &[u8] = b"\x08max_ammo\x04\x01\x04";
const SLOT: &[u8] = b"\x09slot_name\x04\x0b";
const MOST_HEALTH: i64 = OPEN;
const MOST_ARMOR: i64 = 100;
/// The weapons that hold rounds, by the name of their slot.
const WEAPONS: [(&str, &str); 7] = [
    ("mauzer", "Mauser"),
    ("obrez", "Sawed-off rifle"),
    ("ppsh", "PPSh"),
    ("rifle", "Rifle"),
    ("rifle_sniper", "Scoped rifle"),
    ("nailgun", "Nail gun"),
    ("thunder", "Thunder"),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC)
}

/// Where the player's health and armor stand, as four-byte fractions.
fn player(d: &[u8]) -> Option<(usize, usize)> {
    let at = memchr::memmem::find_iter(d, PLAYER).map(|at| at + PLAYER.len()).find(|&at| d.get(at + 1..at + 4) == Some(&[4, 1, 1]))?;
    let own = d.get(at..(at + 600).min(d.len()))?;
    let number = |name: &[u8]| {
        let found = at + memchr::memmem::find(own, name)? + name.len() + 3;
        (found + 4 <= d.len()).then_some(found)
    };
    Some((number(b"\x06health")?, number(b"\x05armor")?))
}

/// Each weapon's name, where its reserve stands and the most it takes.
fn weapons(d: &[u8]) -> Vec<(&'static str, usize, i64)> {
    let int = |at: usize| d.get(at..at + 4).and_then(|b| b.try_into().ok()).map(i32::from_le_bytes);
    let after = |at: usize, name: &[u8]| (d.get(at..at + name.len()) == Some(name)).then(|| at + name.len());
    let all: Vec<usize> = memchr::memmem::find_iter(d, LOADED).map(|at| at + LOADED.len()).collect();
    let mut out = vec![];
    for (i, &loaded) in all.iter().enumerate() {
        let end = all.get(i + 1).copied().unwrap_or(d.len()).min(loaded + 800);
        let found = (|| {
            let reserve = after(loaded + 4, RESERVE)?;
            let most = i64::from(int(after(reserve + 4, MAXIMUM)?)?);
            let slot = loaded + memchr::memmem::find(d.get(loaded..end)?, SLOT)? + SLOT.len() + 1;
            let name = d.get(slot + 1..slot + 1 + usize::from(*d.get(slot)?))?;
            let (_, label) = WEAPONS.iter().find(|w| w.0.as_bytes() == name)?;
            // 999 marks an entry that isn't a weapon with a reserve of its own.
            (int(reserve)? >= 0 && (1..999).contains(&most)).then_some((*label, reserve, most))
        })();
        out.extend(found);
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a You Are Empty save").into());
    }
    let (health, armor) = player(d).ok_or(problem!(NoPlayer, "the player is missing from this save"))?;
    let mut b = Builder::new(d);
    b.ranged(&["Player", "Health"], health, Kind::F32, 1, MOST_HEALTH);
    b.ranged(&["Player", "Armor"], armor, Kind::F32, 0, MOST_ARMOR);
    let mut used = Map::new();
    for (label, at, most) in weapons(d) {
        let key = unique_key(&used, label);
        used.insert(key.clone(), Value::Null);
        b.ranged(&["Ammunition", &key], at, Kind::I32, 0, most);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = MAGIC.to_vec();
        d.extend([PLAYER, &[6, 4, 1, 1], b"\x06health\x06\x00\x04", &80f32.to_le_bytes(), b"\x05armor\x06\x00\x04", &5f32.to_le_bytes()].concat());
        d.extend([LOADED, &9i32.to_le_bytes(), RESERVE, &30i32.to_le_bytes(), MAXIMUM, &45i32.to_le_bytes(), SLOT, b"\x07\x06mauzer"].concat());
        d
    }

    #[test]
    fn health_and_reserve_are_changed_in_place() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Player/Health", 100.into()).unwrap();
        doc.set("/Ammunition/Mauser", 45.into()).unwrap();
        let out = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out.view.pointer("/Ammunition/Mauser"), Some(&45.into()));
        assert_eq!(out.view.pointer("/Player/Health").and_then(Value::as_f64), Some(100.0));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
