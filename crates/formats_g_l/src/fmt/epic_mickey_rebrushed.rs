//! Disney Epic Mickey: Rebrushed (2024): plain Unreal `GVAS` saves of the class
//! `RecSaveGame`, read by `gvas.rs`. This module names them and holds the values the game
//! screen shows to what the game itself allows: health, paint, thinner, guardians and
//! sketches up to the maximum stored next to each, e-tickets up to a full wallet.

use crate::tree::TreeDoc;

pub const KIND: &str = "Disney Epic Mickey: Rebrushed save";
const PLAYER: &str = "/PersistentData/PlayerData";
const TICKETS: &str = "/PersistentData/InventoryData/Items/InventoryItem|DA_RedEticket";
/// The biggest wallet holds this many e-tickets.
const WALLET: i64 = 9999;
/// Each of these has its maximum in a value of the same name after `Max`.
const FILLED: [&str; 7] = ["Health", "Paint", "Thinner", "GuardianAmount", "Anvil", "Television", "Watch"];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && d.windows(11).take(4096).any(|w| w == b"RecSaveGame")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut doc = super::gvas::parse(d)?;
    if doc.view.pointer(PLAYER).is_none() {
        return Err(problem!(OtherFile, "not an Epic Mickey save").into());
    }
    doc.kind_name = KIND.into();
    let number = |doc: &TreeDoc, p: &str| doc.view.pointer(p).and_then(|v| v.as_f64());
    for name in FILLED {
        let (now, most) = (format!("{PLAYER}/{name}"), format!("{PLAYER}/Max{name}"));
        doc.editable.remove(&most);
        match (number(&doc, &now), number(&doc, &most)) {
            (Some(n), Some(m)) if (0.0..=m).contains(&n) && m <= 100.0 => doc.limit(&[now], 0, m as i64),
            _ => {
                doc.editable.remove(&now);
            }
        }
    }
    if number(&doc, TICKETS).is_some_and(|n| n <= WALLET as f64) {
        doc.limit(&[TICKETS.into()], 0, WALLET);
    } else {
        doc.editable.remove(TICKETS);
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fs(s: &str) -> Vec<u8> {
        let mut v = (s.len() as i32 + 1).to_le_bytes().to_vec();
        v.extend(s.as_bytes());
        v.push(0);
        v
    }
    fn prop(name: &str, ty: &str, tag: &[u8], body: &[u8]) -> Vec<u8> {
        [&fs(name)[..], &fs(ty), &(body.len() as i64).to_le_bytes(), tag, &[0], body].concat()
    }
    fn strukt(name: &str, ty: &str, body: &[u8]) -> Vec<u8> {
        prop(name, "StructProperty", &[fs(ty), vec![0; 16]].concat(), &[body, &fs("None")].concat())
    }
    fn item(name: &str, n: u32) -> Vec<u8> {
        let kind = strukt("PrimaryAssetType", "PrimaryAssetType", &prop("Name", "NameProperty", &[], &fs("InventoryItem")));
        [kind, prop("PrimaryAssetName", "NameProperty", &[], &fs(name)), fs("None"), n.to_le_bytes().to_vec()].concat()
    }

    fn sample() -> Vec<u8> {
        let mut d = b"GVAS".to_vec();
        for n in [2i32, 522] {
            d.extend(n.to_le_bytes());
        }
        for n in [4u16, 27, 2] {
            d.extend(n.to_le_bytes());
        }
        d.extend(0u32.to_le_bytes());
        d.extend(fs("++UE4+Release-4.27"));
        d.extend(3i32.to_le_bytes());
        d.extend(0i32.to_le_bytes());
        d.extend(fs("/Script/recolored.RecSaveGame"));
        let player: Vec<u8> = [("Health", 4.0f32), ("MaxHealth", 7.0), ("Paint", 3.6), ("MaxPaint", 6.0), ("Anvil", 2.0), ("MaxAnvil", 3.0)]
            .iter()
            .flat_map(|(n, v)| prop(n, "FloatProperty", &[], &v.to_le_bytes()))
            .collect();
        let items = [&0i32.to_le_bytes()[..], &2i32.to_le_bytes(), &item("DA_RedEticket", 1138), &item("DA_Gear", 2)].concat();
        let bag = prop("Items", "MapProperty", &[fs("StructProperty"), fs("UInt32Property")].concat(), &items);
        d.extend(strukt("PersistentData", "RecPersistentData", &[strukt("PlayerData", "RecPersistentPlayerData", &player), strukt("InventoryData", "RecPersistentInventoryData", &bag)].concat()));
        d.extend(fs("None"));
        d.extend(0i32.to_le_bytes());
        d
    }

    #[test]
    fn values_stop_at_what_mickey_can_hold() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert_eq!(doc.view.pointer(TICKETS), Some(&json!(1138)));
        doc.set(TICKETS, json!(9999)).unwrap();
        assert!(doc.set(TICKETS, json!(10000)).is_err());
        doc.set("/PersistentData/PlayerData/Health", json!(7.0)).unwrap();
        assert!(doc.set("/PersistentData/PlayerData/Health", json!(8.0)).is_err());
        assert!(doc.set("/PersistentData/PlayerData/Anvil", json!(4.0)).is_err());
        assert!(!doc.editable.contains_key("/PersistentData/PlayerData/MaxHealth"));
        let again = reader::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer(TICKETS), Some(&json!(9999)));
        assert_eq!(again.view["PersistentData"]["PlayerData"]["Health"], json!(7.0));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Slot0_AutoSave0.sav", &sample(), 20);
    }
}
