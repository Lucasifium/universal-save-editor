//! Lost Planet 3 checkpoints (`SPCheckpoint0.sav`): the state of the game's objects, one after the
//! other, first as they are now and then as they were at an earlier point. Only the player's
//! belongings are read: the weapons carried with their ammo, then the T-Energy, which is followed
//! by the list of ammo types owned. Texts have their length with a closing zero first. No checksum.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Lost Planet 3 save";
const VERSION: u32 = 14;
const PLAYER: &[u8] = b"LostPlanetGameContent.LPPlayerPawnContent\0";
const WEAPON: &[u8] = b"LostPlanetGameContent.LPWeapon";
const AMMO: &[u8] = b"LPTuneDataAmmo";
/// The T-Energy, the scrap and nineteen bytes that are 0.
const BEFORE_LIST: usize = 27;
/// The most the game lets you hold; it is written next to the T-Energy in the player's pockets.
const MOST_ENERGY: i64 = 1_000_000;
/// What the cheat codes of the PlayStation 3 version set.
const MOST_SCRAP: i64 = 9_999_999;
const MOST_AMMO: i64 = OPEN;

const NAMES: &[(&[u8], &str)] = &[
    (b"Halberd", tx("Halberd rifle")),
    (b"SMG", tx("Submachine gun")),
    (b"GrenadeDisc", tx("Disc grenades")),
    (b"FragGrenade", tx("Frag grenades")),
    (b"Crossbow", tx("Crossbow")),
    (b"PulseRifle", tx("Pulse rifle")),
    (b"Shotgun", tx("Shotgun")),
    (b"AssaultRifle", tx("Assault rifle")),
    (b"HuntingRifle", tx("Hunting rifle")),
    (b"GrenadeLauncher", tx("Grenade launcher")),
];

fn find(d: &[u8], from: usize, what: &[u8]) -> Option<usize> {
    memchr::memmem::find(d.get(from..)?, what).map(|n| from + n)
}

/// A text without its closing zero, and where it ends.
fn text(d: &[u8], at: usize) -> Option<(&[u8], usize)> {
    let end = (at + 4).checked_add(u32_at(d, at)? as usize)?;
    let (0, letters) = d.get(at + 4..end)?.split_last()? else { return None };
    Some((letters, end))
}

/// The type of ammo named at `at` without what all of them begin with.
fn ammo(d: &[u8], at: usize) -> Option<(&[u8], usize)> {
    let (name, end) = text(d, at)?;
    Some((name.strip_prefix(AMMO)?, end))
}

/// Where the number of rounds in reserve is for the weapon whose class ends at `at`.
fn reserve(d: &[u8], at: usize) -> Option<(&[u8], usize)> {
    if d.get(at + 1..at + 9)? != b"\xff\xff\xff\xff\0\0\0\0" {
        return None;
    }
    let (_, p) = ammo(d, at + 9)?;
    let (_, p) = ammo(d, p + 4)?;
    let (kind, p) = ammo(d, p + 8)?;
    Some((kind, p + 4))
}

/// Whether the list of ammo types starts at `at`: how many, then a name, a count and a mark each.
fn is_list(d: &[u8], at: usize) -> bool {
    let entry = |p: usize| ammo(d, p).map(|(_, p)| p + 4).filter(|&p| matches!(d.get(p), Some(0 | 1))).map(|p| p + 1);
    let full = u32_at(d, at).filter(|n| (1..=64).contains(n)).and_then(|n| (0..n).try_fold(at + 4, |p, _| entry(p)));
    full.is_some() && at >= BEFORE_LIST && d[at - 19..at].iter().all(|&b| b == 0)
}

struct Save<'a> {
    energy: usize,
    /// The type of ammo and where its number is, for each weapon carried.
    weapons: Vec<(&'a [u8], usize)>,
}

fn walk(d: &[u8]) -> Option<Save<'_>> {
    if u32_at(d, 0)? != VERSION {
        return None;
    }
    let (_, p) = text(d, 4)?;
    text(d, p)?;
    let player = find(d, p, PLAYER)?;
    let mut from = player;
    let list = loop {
        let at = find(d, from, AMMO)?;
        if is_list(d, at - 8) {
            break at - 8;
        }
        from = at + AMMO.len();
    };
    let energy = list - BEFORE_LIST;
    if !(0.0..=MOST_ENERGY as f32).contains(&f32::from_bits(u32_at(d, energy)?)) {
        return None;
    }
    let mut weapons: Vec<(&[u8], usize)> = Vec::new();
    let mut from = player;
    while let Some(at) = find(d, from, WEAPON).filter(|&at| at < list) {
        from = at + WEAPON.len();
        let Some((kind, at)) = text(d, at - 4).and_then(|(_, end)| reserve(d, end)) else { continue };
        // The pistol never runs out.
        if u32_at(d, at)? != u32::MAX && !weapons.iter().any(|w| w.0 == kind) {
            weapons.push((kind, at));
        }
    }
    Some(Save { energy, weapons })
}

pub fn looks(d: &[u8]) -> bool {
    walk(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let save = walk(d).ok_or(problem!(OtherFile, "Not a complete Lost Planet 3 checkpoint"))?;
    let mut b = Builder::new(d);
    b.ranged(&["Player", "T-Energy"], save.energy, Kind::F32, 0, MOST_ENERGY);
    b.ranged(&["Player", "Scrap"], save.energy + 4, Kind::F32, 0, MOST_SCRAP);
    for (kind, at) in save.weapons {
        let kind = kind.strip_suffix(b"_Default").unwrap_or(kind);
        if let Some((_, name)) = NAMES.iter().find(|n| n.0 == kind) {
            b.ranged(&["Ammo", name], at, Kind::U32, 0, MOST_AMMO);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put(d: &mut Vec<u8>, numbers: &[u32]) {
        numbers.iter().for_each(|v| d.extend(v.to_le_bytes()));
    }

    fn put_text(d: &mut Vec<u8>, s: &str) {
        put(d, &[s.len() as u32 + 1]);
        d.extend(s.as_bytes());
        d.push(0);
    }

    fn sample() -> Vec<u8> {
        let mut d = Vec::new();
        put(&mut d, &[VERSION]);
        put_text(&mut d, "HUB_02");
        put_text(&mut d, "hub_a1_p");
        d.extend([0; 40]);
        for energy in [13_098.5f32, 12_517.0] {
            put_text(&mut d, "LostPlanetGameContent.LPPlayerPawnContent");
            d.extend([9; 21]);
            for (weapon, kind, reserve, loaded) in [("Pistol", "Pistol_Default", u32::MAX, 12), ("SMG", "SMG_Default", 600, 30), ("Grenade", "FragGrenade", 4, 0)] {
                put_text(&mut d, &format!("LostPlanetGameContent.LPWeapon{weapon}Content"));
                d.push(0);
                put(&mut d, &[u32::MAX, 0]);
                let kind = format!("LPTuneDataAmmo{kind}");
                put_text(&mut d, &kind);
                put(&mut d, &[0]);
                put_text(&mut d, &kind);
                put(&mut d, &[0, 1]);
                put_text(&mut d, &kind);
                put(&mut d, &[0, reserve, loaded]);
            }
            put_text(&mut d, "tunedata_quests.LPObjectiveBool_30");
            d.push(1);
            d.extend(energy.to_le_bytes());
            d.extend([0; 23]);
            put(&mut d, &[2]);
            for (kind, n) in [("Pistol_Default", 0), ("Shotgun_Default", 45)] {
                put_text(&mut d, &format!("LPTuneDataAmmo{kind}"));
                put(&mut d, &[n]);
                d.push(1);
            }
        }
        d.extend([3; 50]);
        d
    }

    #[test]
    fn energy_and_ammo_change_in_the_newer_state_only() {
        let d = sample();
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Player"]["T-Energy"], 13_098.5);
        assert_eq!(doc.view["Ammo"], json!({"Submachine gun": 600, "Frag grenades": 4}));
        doc.set("/Player/T-Energy", json!(90_000)).unwrap();
        doc.set("/Ammo/Frag grenades", json!(9)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 4);
        assert_eq!(reader::fmt::parse_binary(&out).unwrap().view["Player"]["T-Energy"], 90_000.0);
        assert!(!looks(&d[..400]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SPCheckpoint0.sav", &sample(), 20);
    }
}
