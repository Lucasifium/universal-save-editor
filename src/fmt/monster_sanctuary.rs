//! Monster Sanctuary: food, potions, materials, catalysts and eggs the save doesn't have yet.
//!
//! The inventory is a list of objects that each hold a thing (an object of the thing's own class
//! with its number), a count and a variation (0, or how an egg is shifted). Names and numbers from
//! southpawgeek/monster-sanctuary-data (CC0) and an export of the game's data (facts only).

use super::nrbf::{self, New};
use crate::i18n::tx;
use crate::tree::{child, Additions, TreeDoc};
use serde_json::{json, Map, Value};
use std::sync::Arc;

const KIND: &str = ".NET BinaryFormatter (SaveGameData)";
/// Where the tree lists what can be added.
const VIEW: &str = "Add items";

/// A group: its name, the class the game keeps its things in, and the things with their numbers.
type Group = (&'static str, &'static str, &'static [(&'static str, i32)]);

const GROUPS: &[Group] = &[
    (tx("Food"), "Food", &[
        ("Almond", 810),
        ("Apple", 21),
        ("Banana", 1350),
        ("Berry", 41),
        ("Carrot", 809),
        ("Cookie Mushroom", 1598),
        ("Corn", 310),
        ("Grapes", 309),
        ("Hazelnut", 307),
        ("Mango", 812),
        ("Orange", 1353),
        ("Peanut", 1351),
        ("Pear", 308),
        ("Potato", 72),
        ("Raspberry", 1352),
        ("Strawberry", 811),
        ("Walnut", 75),
    ]),
    (tx("Potions"), "CombatConsumable", &[
        ("Antidote", 286),
        ("Big Potion", 288),
        ("Combo Potion", 560),
        ("Mass Antidote", 290),
        ("Mass Potion", 561),
        ("Mega Potion", 1665),
        ("Phoenix Serum", 1248),
        ("Phoenix Tear", 68),
        ("Potion", 52),
        ("Small Antidote", 34),
        ("Small Potion", 30),
        ("Smoke Bomb", 292),
    ]),
    (tx("Crafting materials"), "CraftMaterial", &[
        ("Azure Gem", 803),
        ("Blue Gem", 53),
        ("Bronze", 278),
        ("Copper", 64),
        ("Cotton", 48),
        ("Crimson Gem", 802),
        ("Emerald", 1433),
        ("Gold", 1426),
        ("Green Gem", 45),
        ("Iron", 38),
        ("Leather", 806),
        ("Linen", 280),
        ("Raw Hide", 805),
        ("Red Gem", 50),
        ("Ruby", 279),
        ("Sapphire", 1435),
        ("Silk", 281),
        ("Silver", 282),
        ("Steel", 283),
        ("Verdant Gem", 804),
        ("Wool", 284),
    ]),
    (tx("Catalysts"), "Catalyst", &[
        ("Cocoon", 517),
        ("Dark Stone", 1370),
        ("Demonic Pact", 1625),
        ("Fire Stone", 1092),
        ("Giant Seed", 1347),
        ("Ice Stone", 1410),
        ("Magical Clay", 885),
        ("Majestic Crown", 1711),
        ("Shard of Winter", 807),
        ("Silver Feather", 1013),
        ("Stardust", 536),
        ("Sun Stone", 808),
        ("Volcanic Ash", 1080),
    ]),
    (tx("Eggs"), "Egg", &[
        ("Aazerach Egg", 1705),
        ("Akhlut Egg", 700),
        ("Arachlich Egg", 1314),
        ("Argiope Egg", 1322),
        ("Asura Egg", 1123),
        ("Aurumtail Egg", 645),
        ("Beetloid Egg", 544),
        ("Blade Widow Egg", 862),
        ("Blob Egg", 20),
        ("Brawlish Egg", 961),
        ("Brutus Egg", 1571),
        ("Caraglow Egg", 630),
        ("Catzerker Egg", 44),
        ("Changeling Egg", 1685),
        ("Crackle Knight Egg", 520),
        ("Darnation Egg", 1604),
        ("Diavola Egg", 1776),
        ("Dodo Egg", 965),
        ("Draconov Egg", 1079),
        ("Druid Oak Egg", 456),
        ("Elderjel Egg", 1004),
        ("Frosty Egg", 389),
        ("Fungi Egg", 59),
        ("Glowfly Egg", 507),
        ("Goblin Brute Egg", 421),
        ("Goblin Hood Egg", 433),
        ("Goblin King Egg", 555),
        ("Goblin Miner Egg", 1062),
        ("Goblin Pilot Egg", 1542),
        ("Goblin Warlock Egg", 578),
        ("Grummy Egg", 69),
        ("Gryphonix Egg", 1732),
        ("Ice Blob Egg", 612),
        ("Imori Egg", 891),
        ("Kame Egg", 884),
        ("Kanko Egg", 944),
        ("Koi Egg", 877),
        ("Kongamato Egg", 971),
        ("Mad Eye Egg", 542),
        ("Magmapillar Egg", 70),
        ("Manticorb Egg", 1035),
        ("Mimic Egg", 1540),
        ("Minitaur Egg", 12),
        ("Moccus Egg", 1326),
        ("Mogwai Egg", 665),
        ("Molebear Egg", 464),
        ("Monk Egg", 29),
        ("Nautilid Egg", 986),
        ("Nightwing Egg", 541),
        ("Ninki Egg", 895),
        ("Oculus Egg", 1532),
        ("Ornithopter Egg", 1534),
        ("Plague Egg Egg", 1657),
        ("Polterofen Egg", 1447),
        ("Promethean Egg", 1339),
        ("Qilin Egg", 876),
        ("Raduga Egg", 580),
        ("Rainbow Blob Egg", 1688),
        ("Rocky Egg", 10),
        ("Salahammer Egg", 1071),
        ("Shockhopper Egg", 1399),
        ("Skorch Egg", 1146),
        ("Specter Egg", 400),
        ("Spinner Egg", 1379),
        ("Steam Golem Egg", 35),
        ("Stolby Egg", 1444),
        ("Sutsune Egg", 1596),
        ("Sycophantom Egg", 863),
        ("Tanuki Egg", 943),
        ("Targoat Egg", 1401),
        ("Tengu Egg", 73),
        ("Thanatos Egg", 1605),
        ("Thornish Egg", 976),
        ("Toxiquus Egg", 595),
        ("Troll Egg", 1558),
        ("Ucan Egg", 993),
        ("Vaero Egg", 3),
        ("Vasuki Egg", 882),
        ("Vertraag Egg", 1691),
        ("Vodinoy Egg", 1633),
        ("Worm Egg", 1744),
        ("Yowie Egg", 376),
    ]),
    (tx("Reward boxes"), "LootBox", &[
        ("Reward Box lvl 1", 306),
        ("Reward Box lvl 2", 1016),
        ("Reward Box lvl 3", 1349),
        ("Reward Box lvl 4", 1624),
        ("Reward Box lvl 5", 1829),
    ]),
    (tx("Level badges"), "LevelBadge", &[
        ("Level Badge", 313),
        ("Level Badge 15", 314),
        ("Level Badge 20", 564),
        ("Level Badge 25", 928),
        ("Level Badge 30", 1034),
        ("Level Badge 33", 1198),
        ("Level Badge 36", 1367),
        ("Level Badge 38", 1442),
        ("Level Badge 40", 1623),
    ]),
    (tx("Stones"), "ShiftStone", &[
        ("Clear Stone", 1375),
        ("Shift Stone", 867),
        ("Switch Stone", 868),
    ]),
    (tx("Skill potions"), "SkillPotion", &[("Skill Potion", 285)]),
];

/// The things on offer, in the tree's order: the class of each, and its number.
#[derive(Debug)]
struct Adds(Vec<(&'static str, i32)>);

/// The document, with what can be added to it.
pub fn offer(mut t: TreeDoc) -> TreeDoc {
    let Some(have) = t.view.get("Inventory").and_then(Value::as_array).filter(|a| t.kind_name == KIND && !a.is_empty()) else { return t };
    if have.iter().any(|e| e.pointer("/Item/ID").and_then(Value::as_i64).is_none()) {
        return t;
    }
    let (mut groups, mut pointers, mut adds) = (Map::new(), vec![], vec![]);
    for &(group, class, things) in GROUPS {
        let mut m = Map::new();
        for &(name, id) in things {
            if !have.iter().any(|e| e["Item"]["ID"] == id) {
                m.insert(name.to_string(), Value::Bool(false));
                pointers.push(child(&child(&child("", VIEW), group), name));
                adds.push((class, id));
            }
        }
        if !m.is_empty() {
            groups.insert(group.to_string(), Value::Object(m));
        }
    }
    if !adds.is_empty() {
        t.offer(Map::from_iter([(VIEW.to_string(), Value::Object(groups))]), pointers, Arc::new(Adds(adds)));
    }
    t
}

impl Adds {
    fn ticked<'a>(&'a self, changes: &'a [(usize, Value)]) -> impl Iterator<Item = &'a (&'static str, i32)> {
        changes.iter().filter(|c| c.1 == true).filter_map(|c| self.0.get(c.0))
    }
}

impl Additions for Adds {
    fn check(&self, _n: usize, v: &Value) -> Result<(), String> {
        v.as_bool().map(|_| ()).ok_or_else(|| "must be on/off".into())
    }

    fn write(&self, file: Vec<u8>, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let new = self.ticked(changes).map(|&(class, id)| New::Stack { class, id, count: 1 }).collect();
        nrbf::append(&file, &[("Inventory", new)])
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> bool {
        let (mut want, mut got) = (view.clone(), other.clone());
        for v in [&mut want, &mut got] {
            v.as_object_mut().map(|m| m.remove(VIEW));
        }
        let Some(have) = want["Inventory"].as_array_mut() else { return false };
        have.extend(self.ticked(changes).map(|&(_, id)| json!({ "Item": { "ID": id }, "Quantity": 1, "Variation": 0 })));
        want == got
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{verified, Content};

    fn text(s: &str) -> Vec<u8> {
        [&[s.len() as u8][..], s.as_bytes()].concat()
    }

    /// A class spelled out: its number, name and members, then the types, library and values.
    fn class(id: i32, name: &str, members: &[&str], types: &[u8], values: &[u8]) -> Vec<u8> {
        let mut d = vec![5];
        d.extend(id.to_le_bytes());
        d.extend(text(name));
        d.extend((members.len() as i32).to_le_bytes());
        members.iter().for_each(|m| d.extend(text(m)));
        d.extend(types);
        d.extend(2i32.to_le_bytes());
        d.extend(values);
        d
    }

    fn back(id: i32) -> Vec<u8> {
        [&[9][..], &id.to_le_bytes()].concat()
    }

    /// A save with two potions of one kind, a copper bar and `free` empty places.
    fn save(free: u8) -> Vec<u8> {
        let int = |n: i32| n.to_le_bytes();
        let mut d = vec![0];
        [1i32, -1, 1, 0].iter().for_each(|n| d.extend(int(*n)));
        d.push(12);
        d.extend(int(2));
        d.extend(text("Assembly-CSharp"));
        d.extend(class(1, "SaveGameData", &["Gold", "Inventory"], &[0, 2, 8], &[&int(50)[..], &back(3)].concat()));
        d.push(4);
        d.extend(int(3));
        d.extend(text("System.Collections.Generic.List`1[[InventoryItem]]"));
        d.extend(int(3));
        ["_items", "_size", "_version"].iter().for_each(|m| d.extend(text(m)));
        d.extend([2, 0, 0, 8, 8]);
        d.extend([&back(4)[..], &int(2), &int(9)].concat());
        d.push(7);
        d.extend(int(4));
        d.push(0);
        d.extend(int(1));
        d.extend(int(2 + free as i32));
        d.push(4);
        d.extend(text("InventoryItem"));
        d.extend(int(2));
        d.extend([back(5), back(6)].concat());
        match free {
            0 => {}
            1 => d.push(10),
            n => d.extend([13, n]),
        }
        let types = [&[4, 0, 0][..], &text("CombatConsumable"), &int(2), &[8, 8]].concat();
        let members = ["<Item>k__BackingField", "<Quantity>k__BackingField", "<Variation>k__BackingField"];
        d.extend(class(5, "InventoryItem", &members, &types, &[&back(7)[..], &int(2), &int(0)].concat()));
        d.extend([&[1][..], &int(6), &int(5), &back(8), &int(11), &int(0)].concat());
        d.extend(class(7, "CombatConsumable", &["ID"], &[0, 8], &int(30)));
        d.extend(class(8, "CraftMaterial", &["ID"], &[0, 8], &int(64)));
        d.push(11);
        d
    }

    #[test]
    fn new_items_join_the_inventory() {
        for free in [0, 1, 2, 3, 200] {
            let d = save(free);
            let mut t = offer(nrbf::parse(&d).unwrap());
            assert_eq!(t.to_bytes().unwrap(), d);
            assert!(t.view.pointer("/Add items/Potions/Small Potion").is_none(), "it is owned");
            let picks = ["/Add items/Eggs/Akhlut Egg", "/Add items/Crafting materials/Silk"];
            assert!(t.set(picks[0], json!(2)).is_err());
            for p in picks {
                t.set(p, json!(true)).unwrap();
            }
            t.set("/Inventory/1/Quantity", json!(12)).unwrap();
            let back = offer(nrbf::parse(&t.to_bytes().unwrap()).unwrap());
            let have: Vec<(i64, i64)> = back.view["Inventory"].as_array().unwrap().iter().map(|e| (e["Item"]["ID"].as_i64().unwrap(), e["Quantity"].as_i64().unwrap())).collect();
            assert_eq!(have, [(30, 2), (64, 12), (281, 1), (700, 1)]);
            assert!(back.view.pointer(picks[0]).is_none(), "it is owned now");
            let tree = |t: &TreeDoc| Content::Tree(Box::new(t.clone()));
            assert!(verified(&tree(&back), &tree(&t)));
            assert!(!verified(&tree(&offer(nrbf::parse(&d).unwrap())), &tree(&t)));
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(0), 30);
    }
}
