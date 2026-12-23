//! Psychonauts 2 saves: an Unreal 4 save whose `PlayerState` is a byte array of its own. It names Raz,
//! his parts, and then each saved value as part, name, size and bytes. The inventory is one of them:
//! the game's path of every item, and how many Raz has. There is no checksum.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::{get, props4, text, u32_at};
use crate::tree::TreeDoc;
use std::collections::HashSet;

pub const KIND: &str = "Psychonauts 2 save";
const CLASS: &[u8] = b"/Script/Psychonauts2.P2SaveGame\0";

/// (item, name, most). The Astral Wallet holds 5,000 Psitanium; `None` is shown only.
const RAZ: [(&str, &str, Option<i64>); 10] = [
    ("INV_PSIMoney", "Psitanium", Some(5000)),
    ("INV_UpgradePoint", "Upgrade points", Some(100)),
    ("INV_PsiChallengeCard", "PSI Cards", Some(99)),
    ("INV_PsiChallengeCore", "PSI Challenge Cores", Some(99)),
    ("INV_SupplyChestKey_Base", "Supply Chest Keys", Some(9)),
    ("CONSUME_DreamFluff", "Dream Fluffs", Some(8)),
    ("CONSUME_DreamFluffRevive", "Reviving Dream Fluffs", Some(8)),
    ("INV_PSIMarker", "PSI Challenge Markers", None),
    ("INV_NuggetOfWisdom", "Nuggets of Wisdom", None),
    ("INV_Mind_HP", "Half-A-Minds", None),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && super::find_bytes(&d[..d.len().min(16 << 10)], CLASS).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Psychonauts 2 save".into());
    }
    read(d).ok_or_else(|| "Raz's items could not be read".into())
}

/// Every item's name without its folders, and where its count is.
fn items(d: &[u8]) -> Option<Vec<(String, String, usize)>> {
    let start = super::find_bytes(&d[..d.len().min(16 << 10)], CLASS)? + CLASS.len();
    let state = get(&props4(d, start)?.0, "PlayerState")?.clone();
    if u32_at(d, state.at)?.checked_add(4)? != state.end - state.at {
        return None;
    }
    let mut at = text(d, state.at + 4)?.1 + 4;
    let parts = u32_at(d, at)?;
    at += 4;
    for _ in 0..parts {
        at = text(d, at)?.1 + 4;
        (at <= state.end).then_some(())?;
    }
    let values = u32_at(d, at)?;
    at += 4;
    for _ in 0..values {
        let (_, next) = text(d, at)?;
        let (name, next) = text(d, next)?;
        let from = next + 4;
        let end = from.checked_add(u32_at(d, next)?).filter(|&e| e <= state.end)?;
        at = end;
        if name != "m_SerializableInventory" {
            continue;
        }
        let mut at = from + 8;
        let mut out = vec![];
        for _ in 0..u32_at(d, from + 4)? {
            let (path, count) = text(d, at)?;
            at = count + 4;
            (at <= end).then_some(())?;
            let mut folders = path.rsplit('/');
            let item = folders.next()?.split('.').next()?.to_string();
            out.push((folders.nth(1).unwrap_or_default().to_string(), item, count));
        }
        return (at == end).then_some(out);
    }
    None
}

/// "MoreMoneyDrops" as "More Money Drops".
fn spaced(id: &str) -> String {
    let mut out = String::new();
    let mut last = ' ';
    for c in id.chars() {
        if c.is_uppercase() && last.is_lowercase() {
            out.push(' ');
        }
        out.push(c);
        last = c;
    }
    out
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let items = items(d)?;
    let mut b = Builder::new(d);
    for (id, name, most) in RAZ {
        let Some(&(_, _, at)) = items.iter().find(|i| i.1 == id) else { continue };
        match most {
            Some(most) => b.ranged(&["Raz", name], at, Kind::U32, 0, most).map(|_| ())?,
            None => b.info(&["Raz", name], u32_at(d, at)? as u64),
        }
    }
    let mut seen = HashSet::new();
    for (_, id, at) in &items {
        // The empty pin slot is an item too.
        let Some(name) = id.strip_prefix("INV_PIN_").filter(|n| *n != "Default") else { continue };
        if u32_at(d, *at)? < 2 && seen.insert(name) {
            b.tick(&["Pins", &spaced(name), "Owned"], *at, Kind::U32, 0);
        }
    }
    (!b.is_empty()).then(|| b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn words(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
    }

    fn number(n: u32) -> Vec<u8> {
        n.to_le_bytes().to_vec()
    }

    fn synthetic() -> Vec<u8> {
        let item = |path: &str, n: u32| {
            let id = path.rsplit('/').next().unwrap();
            [words(&format!("/Game/Gameplay/Inventory/{path}.{id}")), number(n)].concat()
        };
        let list = [item("Pins/Misc/INV_PIN_MoreMoneyDrops", 0), item("Pins/INV_PIN_Default", 0), item("Currency/INV_PSIMoney", 511), item("INV_PSIMarker", 21)].concat();
        let list = [number(0), number(4), list].concat();
        let health = [words("CoDamageable"), words("m_fHealthForSaveGame"), number(4), 800f32.to_le_bytes().to_vec()].concat();
        let state = [words("RazCharacter_C_1"), number(0), number(1), words("PlayerInventory"), number(1), number(2), health, words("PlayerInventory"), words("m_SerializableInventory"), number(list.len() as u32), list].concat();
        let state = [number(state.len() as u32), state].concat();
        let prop = [words("PlayerState"), words("ArrayProperty"), number(state.len() as u32), number(0), words("ByteProperty"), vec![0], state].concat();
        [b"GVAS\x02\0\0\0".to_vec(), vec![0; 40], words("/Script/Psychonauts2.P2SaveGame"), prop, words("None"), vec![7; 9]].concat()
    }

    #[test]
    fn money_and_pins_change_in_place() {
        let d = synthetic();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Raz"], serde_json::json!({ "Psitanium": 511, "PSI Challenge Markers": 21 }));
        assert_eq!(t.view["Pins"], serde_json::json!({ "More Money Drops": { "Owned": false } }));
        assert!(!t.editable.contains_key("/Raz/PSI Challenge Markers"));
        assert!(t.set("/Raz/Psitanium", Value::from(5001)).is_err());
        t.set("/Raz/Psitanium", Value::from(5000)).unwrap();
        t.set("/Pins/More Money Drops/Owned", Value::from(true)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view, t.view);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = synthetic();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
            let mut x = d.clone();
            x[n] ^= 0xFF;
            let _ = parse(&x);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
