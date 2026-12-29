//! Shadows of the Damned: Hella Remastered autosaves (`AUTOSAVE0.sav`): "EESF", the length of
//! what follows the head, a time stamp, the name of the level and the player's numbers, with a
//! list of weapons (a name and eleven numbers each).

use super::bytes::{le32, size_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Shadows of the Damned save";

const LEVEL: usize = 0x1C;
/// From the end of the level's name.
const HEALTH: usize = 0x4C + 5;
const GEMS: usize = 0x60 + 5;
const WEAPONS: usize = 0x9C + 5;
const WEAPON: usize = 44;

/// Text with its length in front and a zero at the end, and the place behind it.
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let n = size_at(d, at).filter(|n| (2..=64).contains(n))?;
    let t = d.get(at + 4..at + 4 + n)?.strip_suffix(&[0])?;
    let t = std::str::from_utf8(t).ok()?;
    t.bytes().all(|c| c.is_ascii_graphic()).then_some((t, at + 4 + n))
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() < 0x100 || !d.starts_with(b"EESF\0\0\0\0") || size_at(d, 8)?.checked_add(20)? != d.len() || le32(d, 0x18) != 8 {
        return None;
    }
    let (level, p) = text(d, LEVEL)?;
    let level = level.strip_prefix("Stage")?;
    // The numbers of gems that follow, then the gems.
    if size_at(d, p + GEMS)? != 3 {
        return None;
    }
    let mut b = Builder::new(d);
    b.info(&["Level"], level.trim_end_matches("_PL").replace('_', " "));
    b.ranged(&["Health"], p + HEALTH, Kind::I32, 1, 200)?;
    b.ranged(&["White gems"], p + GEMS + 4, Kind::I32, 0, 999)?;
    b.ranged(&["Red gems"], p + GEMS + 8, Kind::I32, 0, 999)?;
    let mut at = p + WEAPONS + 4;
    for _ in 0..size_at(d, p + WEAPONS).filter(|n| *n <= 16)? {
        let (id, next) = text(d, at)?;
        let id = id.strip_prefix("WS_Weapon_")?;
        // The weapon's three stages have names of their own.
        let name = match id.split("_Level").next()?.trim_end_matches('_') {
            "Gun" => Some("Boner"),
            "ShotGun" => Some("Monocussioner"),
            "Assault" => Some("Teether"),
            _ => None,
        };
        if let Some(name) = name {
            b.ranged(&["Ammunition", name], next + 16, Kind::I32, 0, 999)?;
        }
        at = next + WEAPON;
        if at > d.len() {
            return None;
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put32;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut d = b"EESF".to_vec();
        d.resize(0x18, 0);
        d.extend(8u32.to_le_bytes());
        let named = |d: &mut Vec<u8>, t: &str| {
            d.extend((t.len() as u32 + 1).to_le_bytes());
            d.extend(t.as_bytes());
            d.push(0);
        };
        named(&mut d, "Stage2_1_City1_PL");
        let p = d.len();
        d.resize(p + WEAPONS, 0);
        put32(&mut d, p + HEALTH, 100);
        for (i, v) in [3, 75, 5, 0].into_iter().enumerate() {
            put32(&mut d, p + GEMS + i * 4, v);
        }
        d.extend(3u32.to_le_bytes());
        for (name, ammo) in [("WS_Weapon_Torch", 0u32), ("WS_Weapon_Gun_Level2", 56), ("WS_Weapon_ShotGun_Level0", 0)] {
            named(&mut d, name);
            let at = d.len();
            d.resize(at + WEAPON, 0);
            put32(&mut d, at + 16, ammo);
        }
        d.extend([0; 32]);
        let size = d.len() as u32 - 20;
        put32(&mut d, 8, size);
        d
    }

    #[test]
    fn changes_gems_and_ammunition() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Level"], &doc.view["White gems"]), (&json!("2 1 City1"), &json!(75)));
        assert_eq!(doc.view["Ammunition"], json!({"Boner": 56, "Monocussioner": 0}));
        doc.set("/White gems", json!(999)).unwrap();
        doc.set("/Ammunition/Boner", json!(200)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
    }

    #[test]
    fn leaves_other_files_alone() {
        let mut d = save();
        d.push(0);
        assert!(parse(&d).is_none());
        assert!(parse(&save()[..0x90]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
