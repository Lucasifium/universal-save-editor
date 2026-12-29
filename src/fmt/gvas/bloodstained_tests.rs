use super::*;
use crate::fmt::gvas::fstring_bytes as fs;
use serde_json::json;

fn prop(name: &str, ty: &str, tag: &[u8], value: &[u8]) -> Vec<u8> {
    [&fs(name)[..], &fs(ty), &(value.len() as i32).to_le_bytes(), &[0; 4], tag, &[0], value].concat()
}

fn bytes(name: &str, body: &[u8]) -> Vec<u8> {
    prop(name, "ArrayProperty", &fs("ByteProperty"), &[&(body.len() as i32).to_le_bytes()[..], body].concat())
}

/// A made-up save: two kinds of blade, one food, a key item, and a shard kept in both places.
fn save() -> Vec<u8> {
    let entry = |id: &str, n: i32, place: i32| [&fs(id)[..], &n.to_le_bytes(), &place.to_le_bytes(), &[0; SWITCHES]].concat();
    let id = |name: &str| items().iter().find(|i| i.name == name).unwrap().id;
    let mut bag: Vec<u8> = (0..WORN).flat_map(|_| fs("None")).collect();
    let key = items().iter().find(|i| i.set == 8).unwrap().id;
    let shard = items().iter().find(|i| i.set == FIRST_SHARDS).unwrap().id;
    for set in 0..SETS.len() {
        let mine: Vec<Vec<u8>> = match set {
            0 => vec![entry(id("Encrypted Orchid"), 1, 0), entry(id("Main Gauche"), 2, 1)],
            6 => vec![entry(id("Apple Pie"), 5, 0)],
            8 => vec![entry(key, 1, 0)],
            FIRST_SHARDS => vec![entry(shard, 3, 0)],
            _ => vec![],
        };
        bag.extend((mine.len() as i32).to_le_bytes());
        bag.extend(mine.concat());
    }
    bag.push(0);
    bag.extend(0i32.to_le_bytes());
    bag.push(0);
    let empty = [&fs("None")[..], &[0; 4]].concat();
    let row = [prop("Rank", "IntProperty", &[], &2i32.to_le_bytes()), prop("Grade", "IntProperty", &[], &3i32.to_le_bytes()), fs("None")].concat();
    let map = [&0i32.to_le_bytes()[..], &1i32.to_le_bytes(), &fs(shard), &row].concat();
    let types = [fs("NameProperty"), fs("StructProperty")].concat();
    let one = [prop("m_Possession", "MapProperty", &types, &map), empty.clone()].concat();
    let shards = [empty.clone(), one, empty.repeat(4)].concat();
    let mut d = b"GVAS".to_vec();
    d.extend(2i32.to_le_bytes());
    d.extend(516i32.to_le_bytes());
    d.extend([4, 0, 18, 0, 0, 0, 0, 0, 0, 0]);
    d.extend(fs("++UE4+Release-4.18"));
    d.extend([3i32, 0].map(i32::to_le_bytes).concat());
    d.extend(fs("/Script/ProjectBlood.PBSaveGameData"));
    d.extend(bytes("Info", &[prop("TotalCoins", "IntProperty", &[], &584i32.to_le_bytes()), empty].concat()));
    d.extend(bytes("InventoryData", &bag));
    d.extend(bytes("ShardPossession", &shards));
    d.extend(fs("None"));
    d
}

fn shard_name() -> &'static str {
    items().iter().find(|i| i.set == FIRST_SHARDS).unwrap().name
}

#[test]
fn the_bag_and_the_shards_are_read_by_name() {
    let d = save();
    let mut t = crate::fmt::gvas::parse(&d).unwrap();
    assert_eq!(t.view["InventoryData"]["Weapons"], json!({"Encrypted Orchid": 1, "Main Gauche": 2}));
    assert_eq!(t.view["ShardPossession"][shard_name()], json!({"Rank": 2, "Grade": 3}));
    assert_eq!(t.to_bytes().unwrap(), d);
    assert!(t.set("/InventoryData/Weapons/Encrypted Orchid", json!(0)).is_err());
    assert!(t.set("/InventoryData/Potions and food/Apple Pie", json!(100)).is_err());
    let key = t.view["InventoryData"][KEYS].as_object().unwrap().keys().next().unwrap().clone();
    assert!(!t.editable.contains_key(&child("/InventoryData/Key items", &key)));
}

#[test]
fn a_grade_is_the_count_in_the_bag() {
    let mut t = crate::fmt::gvas::parse(&save()).unwrap();
    t.set(&format!("{SHARDS}/{}/Grade", shard_name()), json!(8)).unwrap();
    assert_eq!(t.view["InventoryData"]["Shards"][shard_name()], 8);
    t.set(&format!("{OWNED_SHARDS}/{}", shard_name()), json!(9)).unwrap();
    assert_eq!(t.view["ShardPossession"][shard_name()]["Grade"], 9);
    assert_eq!(crate::fmt::gvas::parse(&t.to_bytes().unwrap()).unwrap().view, t.view);
}

#[test]
fn new_things_join_their_sets() {
    let mut t = crate::fmt::gvas::parse(&save()).unwrap();
    assert!(t.view["Add items"].get("Key items").is_none() && t.view["Add items"].get("Books").is_none());
    assert!(t.view["Add items"]["Weapons"].get("Main Gauche").is_none());
    let armor = t.view["Add items"]["Body armor"].as_object().unwrap().keys().next().unwrap().clone();
    t.set("/Add items/Weapons/Adrasteia", json!(1)).unwrap();
    t.set(&child("/Add items/Body armor", &armor), json!(1)).unwrap();
    t.set("/Info/TotalCoins", json!(9000)).unwrap();
    let back = crate::fmt::gvas::parse(&t.to_bytes().unwrap()).unwrap();
    assert_eq!(back.view["InventoryData"]["Weapons"], json!({"Encrypted Orchid": 1, "Main Gauche": 2, "Adrasteia": 1}));
    assert_eq!(back.view["InventoryData"]["Body armor"][armor.as_str()], 1);
    assert_eq!((&back.view["Info"]["TotalCoins"], &back.view["ShardPossession"]), (&json!(9000), &t.view["ShardPossession"]));
}

#[test]
fn runs_of_edits_hold() {
    crate::edit_fuzz::edits_hold("Story_Slot0.sav", &save(), 200);
}
