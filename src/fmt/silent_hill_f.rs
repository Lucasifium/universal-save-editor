//! SILENT HILL f, an Unreal Engine 5.4 save. The game keeps each part of itself as a record: a
//! class, a row of bytes that holds properties again, and a name. The player's record has Faith and
//! the upgrades bought at the shrines, the inventory's has the weapons and what heals.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue5_tags::{items, one, part, Tag};
use crate::tree::TreeDoc;
use memchr::memmem;

pub const KIND: &str = "SILENT HILL f save";

const CLASS: &[u8] = b"GameNoce.NoceSaveGame\0";
const PLAYER: &[u8] = b"/Script/GameNoce.NocePlayerState\0";
const INVENTORY: &[u8] = b"/Script/GameNoce.NocePlayerInventoryComponent\0";

/// Consumables by their place in the game's table.
const CONSUMABLES: &[(i32, &str)] = &[
    (0, "Red Capsules"),
    (2, "Bandage"),
    (3, "First Aid Kit"),
    (4, "Ramune"),
    (5, "Divine Water"),
    (6, "Kudzu Tea"),
    (7, "Higashi"),
    (8, "Inari Sushi"),
    (9, "Chocolate"),
    (10, "Yokan"),
    (11, "Arare"),
    (12, "Shriveled Abura-age"),
    (13, "Dried Carcass"),
    (14, "Antique Comb"),
    (15, "Toolkit"),
];
const WEAPONS: &[(i32, &str)] = &[
    (0, "Steel Pipe"),
    (1, "Kitchen Knife"),
    (2, "Sickle"),
    (3, "Lantern"),
    (4, "Fox Arm"),
    (5, "Naginata"),
    (6, "Axe"),
    (7, "Baseball Bat"),
    (8, "Sacred Sword"),
    (9, "Purified Sacred Sword"),
    (10, "Crowbar"),
    (11, "Sledgehammer"),
    (12, "Kaiken"),
];
/// The most upgrades of each kind the shrines sell.
const MOST_UPGRADES: i64 = 6;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && memmem::find(&d[..d.len().min(0x2000)], CLASS).is_some()
}

fn called(names: &[(i32, &str)], what: &str, id: i32) -> String {
    names.iter().find(|(i, _)| *i == id).map_or_else(|| format!("{what} {id}"), |(_, name)| name.to_string())
}

/// The properties in the record of a class.
fn record<'a>(d: &'a [u8], class: &[u8]) -> Option<Vec<Tag<'a>>> {
    part(d, memmem::find(d, class)? + class.len(), "Data")
}

fn number(d: &[u8], all: &[Tag], name: &str) -> Option<(usize, i32)> {
    let at = one(all, name, "IntProperty")?.value.start;
    Some((at, u32_at(d, at)? as i32))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let player = record(d, PLAYER).ok_or(problem!(Nothing, "This save holds no game in progress"))?;
    let mut b = Builder::new(d);
    if let Some((at, _)) = number(d, &player, "FaithValue") {
        b.ranged(&["Hinako", "Faith"], at, Kind::I32, 0, i32::MAX.into());
    }
    for (shown, level, bought) in [("Health upgrades", "MaxHealthLevel", "BuyHealthLevel"), ("Stamina upgrades", "MaxStaminaLevel", "BuyStaminaLevel"), ("Sanity upgrades", "MaxSanityLevel", "BuySanityLevel")] {
        let Some((at, n)) = number(d, &player, level) else { continue };
        b.ranged(&["Hinako", shown], at, Kind::I32, 0, MOST_UPGRADES);
        if let Some((copy, _)) = number(d, &player, bought).filter(|(_, m)| *m == n) {
            b.mirror(&["Hinako", shown], copy);
        }
    }
    let inventory = record(d, INVENTORY).unwrap_or_default();
    for (list, group) in [("FogWeapons", "Weapons in the fog"), ("DarkWeapons", "Weapons in the Dark Shrine")] {
        let Some(list) = one(&inventory, list, "ArrayProperty") else { continue };
        for (i, weapon) in items(d, list).iter().enumerate() {
            let (Some((_, id)), Some(durability)) = (number(d, weapon, "IDIndex"), one(weapon, "Durability", "FloatProperty")) else { continue };
            if id >= 0 {
                let place = (i + 1).to_string();
                b.info(&[group, &place, "Weapon"], called(WEAPONS, "Weapon", id));
                b.field(&[group, &place, "Durability"], durability.value.start, Kind::F32);
            }
        }
    }
    if let Some(list) = one(&inventory, "Consumables", "ArrayProperty") {
        for item in items(d, list) {
            let (Some((_, id)), Some((at, _))) = (number(d, &item, "IDIndex"), number(d, &item, "Quantity")) else { continue };
            if id >= 0 {
                b.ranged(&["Items", &called(CONSUMABLES, "Item", id)], at, Kind::I32, 1, i32::MAX.into());
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::ue5_tags::written::{property, s};
    use serde_json::json;

    fn int(name: &str, n: i32) -> Vec<u8> {
        property(name, "IntProperty", &[], &n.to_le_bytes())
    }

    fn list(name: &str, all: &[Vec<Vec<u8>>]) -> Vec<u8> {
        let rows = all.iter().flat_map(|item| [item.concat(), s("None")].concat());
        property(name, "ArrayProperty", &["StructProperty"], &[(all.len() as u32).to_le_bytes().to_vec(), rows.collect()].concat())
    }

    fn component(class: &[u8], inner: &[Vec<u8>]) -> Vec<u8> {
        let inner = [&[0][..], &inner.concat(), &s("None"), &[0; 4]].concat();
        let data = [&(inner.len() as u32).to_le_bytes()[..], &inner].concat();
        [class.to_vec(), property("Data", "ArrayProperty", &["ByteProperty"], &data), s("None")].concat()
    }

    #[test]
    fn drinks_and_sweets_have_their_own_names() {
        let named: Vec<String> = [5, 6, 7, 9].into_iter().map(|id| called(CONSUMABLES, "Item", id)).collect();
        assert_eq!(named, ["Divine Water", "Kudzu Tea", "Higashi", "Chocolate"]);
        assert_eq!(called(WEAPONS, "Weapon", 2), "Sickle");
    }

    #[test]
    fn upgrades_weapons_and_items_are_edited_in_place() {
        let durability = |n: f32| property("Durability", "FloatProperty", &[], &n.to_le_bytes());
        let d = [
            b"GVAS\x03\0\0\0/Script/".to_vec(),
            CLASS.to_vec(),
            component(PLAYER, &[int("FaithValue", 300), int("MaxHealthLevel", 2), int("BuyHealthLevel", 2), int("MaxSanityLevel", 3), int("BuySanityLevel", 1)]),
            component(INVENTORY, &[
                list("FogWeapons", &[vec![int("IDIndex", 6), durability(80.0)], vec![int("IDIndex", -1), durability(0.0)]]),
                list("Consumables", &[vec![int("IDIndex", 2), int("Quantity", 4)], vec![int("IDIndex", 40), int("Quantity", 1)]]),
            ]),
        ]
        .concat();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Hinako"], json!({"Faith": 300, "Health upgrades": 2, "Sanity upgrades": 3}));
        assert_eq!(t.view["Weapons in the fog"], json!({"1": {"Weapon": "Axe", "Durability": 80.0}}));
        assert_eq!(t.view["Items"], json!({"Bandage": 4, "Item 40": 1}));
        assert_eq!(t.to_bytes().unwrap(), d);
        assert!(t.set("/Hinako/Health upgrades", json!(7)).is_err());
        t.set("/Hinako/Health upgrades", json!(5)).unwrap();
        t.set("/Hinako/Sanity upgrades", json!(6)).unwrap();
        t.set("/Items/Bandage", json!(9)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(*parse(&out).unwrap().view, *t.view);
        // The number bought goes along where it was the same, and stays where it was not.
        let player = record(&out, PLAYER).unwrap();
        assert_eq!(number(&out, &player, "BuyHealthLevel").unwrap().1, 5);
        assert_eq!(number(&out, &player, "BuySanityLevel").unwrap().1, 1);
    }
}
