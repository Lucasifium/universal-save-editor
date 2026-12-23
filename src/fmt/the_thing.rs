//! The Thing: Remastered, `Slot<n>.sav` and `Autosave.sav`: ammunition.
//!
//! The save is a stream of everything in the level, texts marked by four fixed bytes. The player's
//! primary inventory comes twice, as it was when the level began and as it is now; right behind its
//! name is a list of ammunition: what it is, how much is loaded and how much is carried besides.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "The Thing: Remastered save";
const INVENTORY: &[u8] = b"Player's primary inventory\x02\0\0\0\0\xB3\x8B\xEE\x96";
/// Weapon by the number of its ammunition, and the most of it the game lets one carry, loaded
/// rounds included. The sniper rifle's is the most seen in play.
const WEAPONS: [(u32, &str, i64); 6] = [
    (12, "Compact flamethrower", 50),
    (13, "Pistol", 200),
    (15, "Machine gun", 500),
    (16, "Shotgun", 100),
    (17, "Sniper rifle", 26),
    (19, "Flamethrower", 50),
];

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(b"ARTWORKS\0\x03\0\0\0") || !d.get(..64)?.windows(11).any(|w| w == b"Stream v3.0") {
        return None;
    }
    let mut at = 0;
    while let Some(i) = super::find_bytes(&d[at..], INVENTORY) {
        at += i + INVENTORY.len();
    }
    let u32_at = |at: usize| d.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    if at == 0 {
        return None;
    }
    let n = u32_at(at)? as usize;
    // The slots the things are in come next.
    if n > 32 || d.get(at + 4 + 12 * n..)?.get(..5)? != [1, 0xFF, 0xFF, 0xFF, 0xFF] {
        return None;
    }
    let mut b = Builder::new(d);
    for at in (0..n).map(|i| at + 4 + 12 * i) {
        let id = u32_at(at)?;
        let Some((_, name, most)) = WEAPONS.iter().find(|w| w.0 == id) else { continue };
        let loaded = u32_at(at + 4)?;
        b.info(&["Ammunition", name, "Loaded"], loaded);
        b.ranged(&["Ammunition", name, "Carried"], at + 8, Kind::U32, 0, (most - i64::from(loaded)).max(0));
    }
    (!b.is_empty()).then(|| b.finish(KIND, Checksum::None).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = b"ARTWORKS\0\x03\0\0\0\0\0\0\0\0\xA1\x93\xFD\x9B\x19\0\0\0Stream v3.0 (\"Slot0.sav\")".to_vec();
        for rows in [&[[13u32, 0, 200]][..], &[[11, 0, 0], [13, 20, 80], [15, 50, 447]]] {
            d.extend([7; 40]);
            d.extend(INVENTORY);
            d.extend((rows.len() as u32).to_le_bytes());
            d.extend(rows.iter().flatten().flat_map(|v| v.to_le_bytes()));
            d.extend([1, 0xFF, 0xFF, 0xFF, 0xFF, 3, 4]);
        }
        d
    }

    #[test]
    fn ammunition_carried_now() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Ammunition"], json!({"Pistol": {"Loaded": 20, "Carried": 80}, "Machine gun": {"Loaded": 50, "Carried": 447}}));
        assert!(doc.set("/Ammunition/Pistol/Carried", 181.into()).is_err());
        doc.set("/Ammunition/Pistol/Carried", 180.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 1);
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert!(parse(&d[..100]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Slot0.sav", &sample(), 30);
    }
}
