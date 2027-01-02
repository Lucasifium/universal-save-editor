//! Blood Omen 2 checkpoints (`game.bo2`): the region, Kain's health and the weapon in his hand.

use super::super::bytes::{f32_at, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::Arc;

const KIND: &str = "Blood Omen 2 save";
const SIZE: usize = 460;
const REGION: usize = 4;
const LORE: usize = 0x198;
const HEALTH: usize = 0x19C;
/// About what Kain has near the end of the game.
const MOST_HEALTH: i64 = 750;
const WEAPON: usize = 0x1A4;
/// How the weapon is held.
const GRIP: usize = 0x1C4;
const ONE_HAND: u32 = 0xD3;
const TWO_HANDS: u32 = 0xD2;

/// The game's own name for a weapon, the one shown and the grip.
const WEAPONS: [(&str, &str, u32); 8] = [
    ("", tx("None"), u32::MAX),
    ("lsword", tx("Long sword"), ONE_HAND),
    ("lsword2", tx("Long sword 2"), ONE_HAND),
    ("scepter", tx("Scepter"), ONE_HAND),
    ("hsword", tx("Heavy sword"), TWO_HANDS),
    ("handax", tx("Hand axe"), TWO_HANDS),
    ("hax", tx("Heavy axe"), TWO_HANDS),
    ("polearm", tx("Polearm"), TWO_HANDS),
];

fn text(d: &[u8], at: usize) -> Option<&str> {
    let end = memchr::memchr(0, &d[at..])?;
    std::str::from_utf8(&d[at..at + end]).ok()
}

/// The weapon held, if this is a save.
fn held(d: &[u8]) -> Option<usize> {
    (d.len() == SIZE && d.starts_with(&[0, 0, 9, 0])).then_some(())?;
    text(d, REGION).filter(|r| r.contains('/') && r.bytes().all(|b| b.is_ascii_graphic()))?;
    f32_at(d, HEALTH).filter(|h| (1.0..=2000.0).contains(h))?;
    let name = text(d, WEAPON)?;
    WEAPONS.iter().position(|w| w.0 == name && w.2 == le32(d, GRIP))
}

pub fn looks(d: &[u8]) -> bool {
    held(d).is_some()
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (_, shown) in changes {
        let (name, _, grip) = WEAPONS.iter().find(|w| w.1 == shown).ok_or(ODD)?;
        d[WEAPON..WEAPON + name.len()].copy_from_slice(name.as_bytes());
        d[WEAPON + name.len()] = 0;
        d[GRIP..GRIP + 4].copy_from_slice(&grip.to_le_bytes());
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let weapon = held(d).ok_or(ODD)?;
    let health = f32_at(d, HEALTH).ok_or(ODD)? as i64;
    let mut b = Builder::new(d);
    b.ranged(&["Kain", tx("Health")], HEALTH, Kind::F32Int, 1, MOST_HEALTH.max(health));
    b.option_at(&["Kain", tx("Weapon")], WEAPONS.iter().map(|w| w.1.into()).collect(), weapon, "weapon".into());
    b.info(&["Kain", tx("Chapter")], le32(d, LORE));
    b.info(&["Kain", tx("Place")], text(d, REGION).unwrap_or_default());
    Ok(b.finish_with(KIND, Checksum::None, Some(post)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[2] = 9;
        d[REGION..REGION + 11].copy_from_slice(b"canyons/cy7");
        d[LORE] = 9;
        d[HEALTH..HEALTH + 4].copy_from_slice(&419f32.to_le_bytes());
        d[WEAPON..WEAPON + 3].copy_from_slice(b"hax");
        d[GRIP] = 0xD2;
        d
    }

    #[test]
    fn health_and_weapon_change() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Kain"]["Weapon"], &doc.view["Kain"]["Health"]), (&"Heavy axe".into(), &419.into()));
        for (_, weapon, grip) in WEAPONS {
            doc.set("/Kain/Weapon", weapon.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(le32(&out, GRIP), grip);
            assert_eq!(parse(&out).unwrap().view["Kain"]["Weapon"], weapon);
        }
        doc.set("/Kain/Health", 750.into()).unwrap();
        assert!(doc.set("/Kain/Health", 751.into()).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("game.bo2", &sample(), 30);
    }
}
