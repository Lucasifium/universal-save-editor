//! Octopath Traveler and Octopath Traveler II: plain Unreal `GVAS` saves of the class
//! `KSSaveGameBP_C`, read by `gvas.rs` (no encryption, compression or checksum; numbers are
//! changed in place). This module only names them and finds the values the game screen
//! shows. Octopath Traveler (2018, UE 4.18) gives every property a Blueprint suffix
//! (`Money_2_2E94…`), so names are matched by their start; Octopath Traveler II uses bare
//! names. The party members are an array of structs (`PlayerMember/0`, `/1`, …): the eight
//! travellers by character id, then guests and empty slots.
//!
//! Character and job ids: Octopath Traveler II from RyudoSynbios' game-tools-collection
//! template (MIT), Octopath Traveler from AppleBoiy's editor (GPL, facts only).

use crate::tree::TreeDoc;
use serde_json::{Map, Value};

pub const OT1: &str = "Octopath Traveler save";
pub const OT2: &str = "Octopath Traveler II save";

/// The eight travellers by character id 1–8.
pub const OT1_CHARACTERS: [&str; 8] = ["Olberic", "Tressa", "Cyrus", "Primrose", "H'aanit", "Therion", "Ophilia", "Alfyn"];
pub const OT2_CHARACTERS: [&str; 8] = ["Hikari", "Ochette", "Castti", "Partitio", "Temenos", "Osvald", "Thron\u{00E9}", "Agnea"];
/// The jobs 0–11: the eight base jobs (the same in both games), then each game's four advanced jobs.
pub const OT1_JOBS: [&str; 12] = ["Merchant", "Thief", "Warrior", "Hunter", "Cleric", "Dancer", "Scholar", "Apothecary", "Warmaster", "Sorcerer", "Starseer", "Runelord"];
pub const OT2_JOBS: [&str; 12] = ["Merchant", "Thief", "Warrior", "Hunter", "Cleric", "Dancer", "Scholar", "Apothecary", "Armsmaster", "Arcanist", "Conjurer", "Inventor"];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && d.windows(12).take(4096).any(|w| w == b"KSSaveGameBP")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut doc = super::gvas::parse(d)?;
    let root = doc.view.as_object().ok_or(problem!(OtherFile, "not an Octopath save"))?;
    if key(root, "PlayerMember").is_none() || key(root, "PlayerBackpack").is_none() {
        return Err(problem!(OtherFile, "not an Octopath save").into());
    }
    // Only the first game's names (inside the top-level structs) carry a suffix.
    let first = ptr(&doc.view, "", "PlayerBackpack").and_then(|p| doc.view.pointer(&p)?.as_object().map(|m| m.keys().any(|k| bare(k) != k))).unwrap_or(false);
    doc.kind_name = (if first { OT1 } else { OT2 }).into();
    // A count already above the limit (edited elsewhere) stays free, so it can be put back.
    let mut counts: Vec<String> = held(&doc.view, &doc.kind_name).into_iter().filter(|h| h.have <= STACK).map(|h| h.count).collect();
    // The empty places too, for what gets added there.
    counts.extend(bag(&doc.view).into_iter().filter(|(_, id, _, n)| *id == 0 && *n == 0).map(|(_, _, count, _)| count));
    doc.limit(&counts, 1, STACK);
    if let Some((level, copy)) = first.then(|| leader_level(&doc.view)).flatten() {
        doc.rule(std::sync::Arc::new(LeaderLevel { level, copy }));
    }
    Ok(doc)
}

/// The load menu's copy of the leader's level.
#[derive(Debug)]
struct LeaderLevel {
    level: String,
    copy: String,
}

impl crate::tree::Rules for LeaderLevel {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        view.pointer(&self.level).filter(|_| ptr == self.level).map(|n| (self.copy.clone(), n.clone())).into_iter().collect()
    }
    fn check(&self, _ptr: &str, _v: &Value, _view: &Value) -> Result<(), String> {
        Ok(())
    }
}

/// Pointers of the leader's level and of `slotData/LeaderCharaLevel` (the first game). The leader
/// is taken to be the traveller the story started with, and only while that one also stands
/// first in the load menu's party and the two levels agree.
fn leader_level(view: &Value) -> Option<(String, String)> {
    let slot = ptr(view, "", "slotData")?;
    let lead = *ints(view, &slot, "MainMemberCharacterID").first()?;
    if view.pointer(&ptr(view, "", "FirstSelectCharacterID")?)?.as_i64() != Some(lead) {
        return None;
    }
    let (member, _) = members(view).into_iter().find(|m| m.1 == lead)?;
    let (level, copy) = (ptr(view, &member, "Level")?, ptr(view, &slot, "LeaderCharaLevel")?);
    (view.pointer(&level)? == view.pointer(&copy)?).then_some((level, copy))
}

/// The most of one item the bag holds.
pub const STACK: i64 = 99;
/// The item kind of the concocting ingredients (see `octopath_items`).
#[cfg_attr(not(test), allow(dead_code))]
pub const MATERIAL: u8 = 11;
/// Valuables and knowledge: story items, left alone.
const STORY: [u8; 2] = [12, 13];

/// A stack in the bag.
pub struct Held {
    /// Pointer of its count.
    pub count: String,
    pub have: i64,
    #[cfg_attr(not(test), allow(dead_code))]
    pub kind: u8,
    pub name: &'static str,
}

/// The stacks of known items in the bag, story items left out, in the save's order.
pub fn held(root: &Value, kind_name: &str) -> Vec<Held> {
    let table: &[(i32, u8, &str)] = if kind_name == OT1 { &super::octopath_items::OT1_ITEMS } else { &super::octopath_items::OT2_ITEMS };
    bag(root)
        .into_iter()
        .filter_map(|(_, id, count, have)| {
            let at = table.binary_search_by_key(&id, |e| i64::from(e.0)).ok()?;
            let (_, kind, name) = table[at];
            (have > 0 && !STORY.contains(&kind)).then_some(Held { count, have, kind, name })
        })
        .collect()
}

/// Consumables that are only ever used up. The rest of that kind are odds and ends which side
/// stories may ask for, so they aren't offered.
fn usable(first: bool, id: i32) -> bool {
    if first {
        (1..90).contains(&id)
    } else {
        (1904..=1980).contains(&id) || (11056..=11081).contains(&id) || (11464..=11468).contains(&id) || (11478..=11485).contains(&id)
    }
}

/// What the bag can take and doesn't hold yet: usable items, gear and ingredients, by name.
pub fn addable(root: &Value, kind_name: &str) -> Vec<(i64, &'static str)> {
    let first = kind_name == OT1;
    let table: &[(i32, u8, &str)] = if first { &super::octopath_items::OT1_ITEMS } else { &super::octopath_items::OT2_ITEMS };
    let have: std::collections::HashSet<i64> = bag(root).into_iter().map(|(_, id, _, _)| id).collect();
    let mut v: Vec<(i64, &str)> = table
        .iter()
        .filter(|(id, kind, _)| if *kind == 0 { usable(first, *id) } else { !STORY.contains(kind) })
        .map(|(id, _, name)| (i64::from(*id), *name))
        .filter(|(id, _)| !have.contains(id))
        .collect();
    v.sort_by_key(|e| e.1);
    // Two pieces that share a name: the first one stands for both.
    v.dedup_by_key(|e| e.1);
    v
}

/// The first empty place of the bag: the pointers of its item id and count.
pub fn free_place(root: &Value) -> Option<(String, String)> {
    bag(root).into_iter().find(|(_, id, _, n)| *id == 0 && *n == 0).map(|(at, _, count, _)| (at, count))
}

/// Every place of the bag: (pointer of the item id, the id, pointer of the count, the count).
fn bag(root: &Value) -> Vec<(String, i64, String, i64)> {
    let Some(list) = ptr(root, "", "PlayerBackpack").and_then(|b| ptr(root, &b, "ItemList")) else { return vec![] };
    let n = root.pointer(&list).and_then(Value::as_array).map_or(0, Vec::len);
    (0..n)
        .filter_map(|i| {
            let entry = format!("{list}/{i}");
            // `ItemID` in the first game, `ItemId` in the second.
            let at = ptr(root, &entry, "ItemID").or_else(|| ptr(root, &entry, "ItemId"))?;
            let id = root.pointer(&at)?.as_i64()?;
            let count = ptr(root, &entry, "Num")?;
            let have = root.pointer(&count)?.as_i64()?;
            Some((at, id, count, have))
        })
        .collect()
}

/// The property's bare name: `Level_7_2387E075…` → `Level`, `PlayerMember (3)` → `PlayerMember`.
pub fn bare(k: &str) -> &str {
    let k = match k.rsplit_once(" (") {
        Some((a, b)) if b.ends_with(')') && b[..b.len() - 1].bytes().all(|c| c.is_ascii_digit()) => a,
        _ => k,
    };
    // Blueprint suffix: _<number>_<32 hex digits>.
    if let Some((head, guid)) = k.rsplit_once('_') {
        if guid.len() == 32 && guid.bytes().all(|c| c.is_ascii_hexdigit()) {
            if let Some((name, n)) = head.rsplit_once('_') {
                if !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) {
                    return name;
                }
            }
        }
    }
    k
}

/// The key of the first property named `name` (either game's spelling).
pub fn key<'a>(m: &'a Map<String, Value>, name: &str) -> Option<&'a String> {
    m.keys().find(|k| bare(k) == name)
}

/// Pointer of `name` inside the object at `base` ("" for the top).
pub fn ptr(root: &Value, base: &str, name: &str) -> Option<String> {
    let m = if base.is_empty() { root.as_object()? } else { root.pointer(base)?.as_object()? };
    key(m, name).map(|k| format!("{base}/{}", crate::tree::esc(k)))
}

/// Every party member slot, in order: (pointer, character id).
pub fn members(root: &Value) -> Vec<(String, i64)> {
    let Some(m) = root.as_object() else { return vec![] };
    let mut out = vec![];
    for (k, v) in m.iter().filter(|(k, _)| bare(k) == "PlayerMember") {
        let p = format!("/{}", crate::tree::esc(k));
        match v {
            Value::Array(a) => out.extend((0..a.len()).map(|i| format!("{p}/{i}"))),
            Value::Object(_) => out.push(p),
            _ => {}
        }
    }
    out.into_iter()
        .map(|p| {
            let id = ptr(root, &p, "CharacterID").and_then(|q| root.pointer(&q)?.as_i64()).unwrap_or(-1);
            (p, id)
        })
        .collect()
}

/// The values of a list of ints (an array, or one property repeated per index).
pub fn ints(root: &Value, base: &str, name: &str) -> Vec<i64> {
    let Some(Value::Object(m)) = root.pointer(base) else { return vec![] };
    m.iter()
        .filter(|(k, _)| bare(k) == name)
        .flat_map(|(_, v)| match v {
            Value::Array(a) => a.iter().filter_map(Value::as_i64).collect::<Vec<_>>(),
            v => v.as_i64().into_iter().collect(),
        })
        .collect()
}

/// The equipment slots: (property, label, item kind the slot takes). An empty slot holds -1.
pub const SLOTS: [(&str, &str, u8); 11] = {
    use crate::i18n::tx;
    [
        ("Sword", tx("Sword"), 1),
        ("Lance", tx("Polearm"), 2),
        ("Dagger", tx("Dagger"), 3),
        ("Axe", tx("Axe"), 4),
        ("Bow", tx("Bow"), 5),
        ("Rod", tx("Staves"), 6),
        ("Shield", tx("Shield"), 7),
        ("Head", tx("Head"), 8),
        ("Body", tx("Body"), 9),
        ("Accessory_00", tx("Accessory 1"), 10),
        ("Accessory_01", tx("Accessory 2"), 10),
    ]
};

/// One equipment slot of a traveller.
pub struct Slot {
    pub label: &'static str,
    pub kind: u8,
    /// Pointer of the item id.
    pub item: String,
    /// The game holds this piece in place for the story (`<slot>Fixed`, second game only).
    pub fixed: bool,
}

/// The equipment slots of the member at `member`, in the game's order.
pub fn slots(root: &Value, member: &str) -> Vec<Slot> {
    let Some(eq) = ptr(root, member, "Equipment") else { return vec![] };
    SLOTS
        .iter()
        .filter_map(|&(name, label, kind)| {
            let item = ptr(root, &eq, name)?;
            root.pointer(&item)?.as_i64()?;
            // `SwordFixed`, but `Accessory_00_Fixed`.
            let fixed = [format!("{name}Fixed"), format!("{name}_Fixed")].iter().any(|f| ptr(root, &eq, f).and_then(|q| root.pointer(&q)?.as_bool()).unwrap_or(false));
            Some(Slot { label, kind, item, fixed })
        })
        .collect()
}

/// Every item of one kind: (id, name), in id order.
pub fn gear(kind_name: &str, kind: u8) -> Vec<(i64, &'static str)> {
    let table: &[(i32, u8, &str)] = if kind_name == OT1 { &super::octopath_items::OT1_ITEMS } else { &super::octopath_items::OT2_ITEMS };
    table.iter().filter(|e| e.1 == kind).map(|e| (i64::from(e.0), e.2)).collect()
}

/// The name of an item id, if it is in the game's table.
pub fn item_name(kind_name: &str, id: i64) -> Option<(u8, &'static str)> {
    let table: &[(i32, u8, &str)] = if kind_name == OT1 { &super::octopath_items::OT1_ITEMS } else { &super::octopath_items::OT2_ITEMS };
    let at = table.binary_search_by_key(&id, |e| i64::from(e.0)).ok()?;
    Some((table[at].1, table[at].2))
}

/// The twelve job names and, per job, its twelve skill names (eight job skills, four support).
pub fn skill_names(kind_name: &str) -> (&'static [&'static str; 12], &'static [[&'static str; 12]; 12]) {
    use super::octopath_skills as s;
    if kind_name == OT1 { (&OT1_JOBS, &s::OT1_JOB_SKILLS) } else { (&OT2_JOBS, &s::OT2_JOB_SKILLS) }
}

/// Pointers of the twelve learned flags of each of the twelve jobs of the member at `member`
/// (`None` where the save has no such flag).
pub fn learned(root: &Value, member: &str) -> Vec<Vec<Option<String>>> {
    let list = ptr(root, member, "AcquisitionAbilityList");
    (0..12)
        .map(|j| {
            let flags = list.as_ref().and_then(|l| ptr(root, &format!("{l}/{j}"), "AcquisitionFlag"));
            (0..12)
                .map(|i| {
                    let q = format!("{}/{i}", flags.as_ref()?);
                    root.pointer(&q)?.as_bool().map(|_| q)
                })
                .collect()
        })
        .collect()
}

/// The id `EquipSupportSkill` stores for support skill `i` (0–3) of job `job`.
pub fn support_id(kind_name: &str, job: usize, i: usize) -> Option<i64> {
    let name = skill_names(kind_name).1.get(job)?.get(8 + i)?;
    let table: &[(i64, &str)] = if kind_name == OT1 { &super::octopath_skills::OT1_SUPPORT } else { &super::octopath_skills::OT2_SUPPORT };
    table.iter().find(|e| e.1 == *name).map(|e| e.0)
}

/// The name of a support skill id.
pub fn support_name(kind_name: &str, id: i64) -> Option<&'static str> {
    let table: &[(i64, &str)] = if kind_name == OT1 { &super::octopath_skills::OT1_SUPPORT } else { &super::octopath_skills::OT2_SUPPORT };
    table.iter().find(|e| e.0 == id).map(|e| e.1)
}

/// Pointers of the four equipped support skill slots of the member at `member`.
pub fn support_slots(root: &Value, member: &str) -> Vec<String> {
    let Some(p) = ptr(root, member, "EquipSupportSkill") else { return vec![] };
    (0..root.pointer(&p).and_then(Value::as_array).map_or(0, Vec::len)).map(|i| format!("{p}/{i}")).filter(|q| root.pointer(q).is_some_and(Value::is_i64)).collect()
}

pub fn character(kind: &str, id: i64) -> Option<&'static str> {
    let names = if kind == OT1 { &OT1_CHARACTERS } else { &OT2_CHARACTERS };
    usize::try_from(id - 1).ok().and_then(|i| names.get(i)).copied()
}

pub fn job(kind: &str, id: i64) -> String {
    let jobs = if kind == OT1 { &OT1_JOBS } else { &OT2_JOBS };
    match usize::try_from(id).ok().and_then(|i| jobs.get(i)) {
        Some(j) => j.to_string(),
        None if id < 0 => "None".into(),
        None => format!("Job {id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fs(s: &str) -> Vec<u8> {
        let mut v = (s.len() as i32 + 1).to_le_bytes().to_vec();
        v.extend(s.as_bytes());
        v.push(0);
        v
    }
    fn int(name: &str, v: i32) -> Vec<u8> {
        let mut o = fs(name);
        o.extend(fs("IntProperty"));
        o.extend(4i32.to_le_bytes());
        o.extend(0i32.to_le_bytes());
        o.push(0);
        o.extend(v.to_le_bytes());
        o
    }
    fn strukt(name: &str, ty: &str, body: Vec<u8>) -> Vec<u8> {
        let mut body = body;
        body.extend(fs("None"));
        let mut o = fs(name);
        o.extend(fs("StructProperty"));
        o.extend((body.len() as i32).to_le_bytes());
        o.extend(0i32.to_le_bytes());
        o.extend(fs(ty));
        o.extend([0u8; 16]);
        o.push(0);
        o.extend(body);
        o
    }

    fn boolean(name: &str, v: bool) -> Vec<u8> {
        let mut o = fs(name);
        o.extend(fs("BoolProperty"));
        o.extend(0i32.to_le_bytes());
        o.extend(0i32.to_le_bytes());
        o.push(u8::from(v));
        o.push(0);
        o
    }

    /// An array property of plain values (`IntProperty` or `BoolProperty`).
    fn plain_array(name: &str, ty: &str, count: usize, elems: Vec<u8>) -> Vec<u8> {
        let mut arr = (count as i32).to_le_bytes().to_vec();
        arr.extend(elems);
        let mut o = fs(name);
        o.extend(fs("ArrayProperty"));
        o.extend((arr.len() as i32).to_le_bytes());
        o.extend(0i32.to_le_bytes());
        o.extend(fs(ty));
        o.push(0);
        o.extend(arr);
        o
    }

    /// An array property of structs, one per body.
    fn structs(name: &str, ty: &str, bodies: Vec<Vec<u8>>) -> Vec<u8> {
        let count = bodies.len() as i32;
        let elems: Vec<u8> = bodies.into_iter().flat_map(|mut b| {
            b.extend(fs("None"));
            b
        }).collect();
        let mut arr = count.to_le_bytes().to_vec();
        arr.extend(fs(name));
        arr.extend(fs("StructProperty"));
        arr.extend((elems.len() as i32).to_le_bytes());
        arr.extend(0i32.to_le_bytes());
        arr.extend(fs(ty));
        arr.extend([0u8; 16]);
        arr.push(0);
        arr.extend(elems);
        let mut o = fs(name);
        o.extend(fs("ArrayProperty"));
        o.extend((arr.len() as i32).to_le_bytes());
        o.extend(0i32.to_le_bytes());
        o.extend(fs("StructProperty"));
        o.push(0);
        o.extend(arr);
        o
    }

    #[test]
    fn bag_counts_stop_at_99_and_story_items_are_left_out() {
        for first in [false, true] {
            let d = sample(first);
            let mut doc = parse(&d).unwrap();
            let bag = held(&doc.view, &doc.kind_name);
            assert_eq!(bag.iter().map(|h| (h.have, h.kind == MATERIAL)).collect::<Vec<_>>(), vec![(3, false), (4, true)]);
            let count = bag[1].count.clone();
            assert!(doc.set(&count, Value::from(100)).is_err());
            assert!(doc.set(&count, Value::from(0)).is_err());
            doc.set(&count, Value::from(99)).unwrap();
            let again = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(again.view.pointer(&count), Some(&Value::from(99)));
        }
    }

    #[test]
    fn adds_an_item_to_the_first_empty_place() {
        for first in [false, true] {
            let mut doc = parse(&sample(first)).unwrap();
            let kind = doc.kind_name.clone();
            let more = addable(&doc.view, &kind);
            // Neither what is held nor story items are offered.
            let not = if first { [1, 2500, 332] } else { [1904, 10569, 302] };
            assert!(more.iter().all(|(id, _)| !not.contains(id)));
            let (id, name) = *more.iter().find(|m| m.1 == "Olive of Life").unwrap();
            let (at, count) = free_place(&doc.view).unwrap();
            assert!(at.contains("/3/"), "{at}");
            doc.set(&at, Value::from(id)).unwrap();
            doc.set(&count, Value::from(1)).unwrap();
            assert!(doc.set(&count, Value::from(100)).is_err());
            let again = parse(&doc.to_bytes().unwrap()).unwrap();
            let bag = held(&again.view, &kind);
            assert_eq!((bag.len(), bag[2].name, bag[2].have), (3, name, 1));
            assert_eq!(addable(&again.view, &kind).len() + 1, more.len());
            assert!(free_place(&again.view).is_none(), "the bag is full");
        }
    }

    /// A synthetic save shaped like either game's: money, the party members (an array of
    /// structs) and the front row. The first game suffixes the names inside the structs.
    pub fn sample(first_game: bool) -> Vec<u8> {
        let n = |s: &str, i: u32| if first_game { format!("{s}_{i}_{:032X}", u128::from(i) * 0x1234_5678_9ABC) } else { s.to_string() };
        let mut v = b"GVAS".to_vec();
        v.extend(2i32.to_le_bytes());
        v.extend(522i32.to_le_bytes());
        v.extend([4, 0, 27, 0, 2, 0, 1, 2, 3, 4]);
        v.extend(fs("++UE4+Release-4.27"));
        v.extend(3i32.to_le_bytes());
        v.extend(0i32.to_le_bytes());
        v.extend(fs("/Game/System/BP/SaveLoad/KSSaveGameBP.KSSaveGameBP_C"));
        // The bag: a healing item, a concocting ingredient, a story item and an empty entry.
        let id = if first_game { "ItemID" } else { "ItemId" };
        let held = if first_game { [(1, 3), (2500, 4), (332, 1), (0, 0)] } else { [(1904, 3), (10569, 4), (302, 1), (0, 0)] };
        let mut backpack = int(&n("Money", 2), 1500);
        backpack.extend(structs(&n("ItemList", 8), "KSItemData", held.map(|(i, count)| [int(&n(id, 8), i), int(&n("Num", 5), count)].concat()).to_vec()));
        v.extend(strukt("PlayerBackpack", "KSPlayerBackpack", backpack));
        // PlayerMember: an array of three structs.
        let members = (0..3).map(|i| {
            let mut m = int(&n("CharacterID", 6), i + 1);
            m.extend(int(&n("Level", 7), 10 + i));
            m.extend(int(&n("Exp", 63), 500 + i));
            m.extend(int(&n("FirstJobID", 90), [2, 3, 7][i as usize]));
            m.extend(int(&n("JobPoint", 119), 40));
            // Gear: a sword (an Accessory slot empty); the second game marks the sword held
            // for the story on the first traveller.
            let sword = if first_game { 1001 } else { 1984 };
            let mut eq = int(&n("Sword", 40), sword);
            if !first_game {
                eq.extend(boolean("SwordFixed", i == 0));
            }
            eq.extend(int(&n("Accessory_00", 23), -1));
            m.extend(strukt(&n("Equipment", 83), "KSEquipment", eq));
            // Support skills: the first job's first support skill in slot 1.
            let sup = if first_game { [226, 0, 0, 0] } else { [1, 0, 0, 0] };
            m.extend(plain_array(&n("EquipSupportSkill", 105), "IntProperty", 4, sup.iter().flat_map(|v: &i32| v.to_le_bytes()).collect()));
            // Learned flags of 12 jobs: the first job's first job skill and first support skill.
            let jobs = (0..12).map(|j| plain_array(&n("AcquisitionFlag", 2), "BoolProperty", 12, (0..12).map(|k| u8::from(j == 0 && (k == 0 || k == 8))).collect())).collect();
            m.extend(structs(&n("AcquisitionAbilityList", 108), "KSAcquisitionAbility", jobs));
            m
        });
        v.extend(structs("PlayerMember", "KSPlayerMember", members.collect()));
        // The front row: a list of member indexes.
        let mut row = 2i32.to_le_bytes().to_vec();
        row.extend(2i32.to_le_bytes());
        row.extend(0i32.to_le_bytes());
        let mut party = fs(&n("MainMemberID", 26));
        party.extend(fs("ArrayProperty"));
        party.extend((row.len() as i32).to_le_bytes());
        party.extend(0i32.to_le_bytes());
        party.extend(fs("IntProperty"));
        party.push(0);
        party.extend(row);
        v.extend(strukt("PlayerParty", "KSPlayerParty", party));
        v.extend(int("GamePlaySecond", 3600));
        // The load menu's data: the story started with the second traveller, who leads.
        v.extend(int("FirstSelectCharacterID", 2));
        let mut slot = int("LeaderCharaLevel", 11);
        slot.extend(plain_array("MainMemberCharacterID", "IntProperty", 4, [2i32, 1, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect()));
        v.extend(strukt("slotData", "KSSaveSlotData", slot));
        v.extend(fs("None"));
        v.extend(0i32.to_le_bytes());
        v
    }

    #[test]
    fn the_leaders_level_reaches_the_load_menus_copy_in_the_first_game() {
        for first in [false, true] {
            let mut doc = parse(&sample(first)).unwrap();
            let ms = members(&doc.view);
            let level = |i: usize| ptr(&doc.view, &ms[i].0, "Level").unwrap();
            let (other, lead) = (level(0), level(1));
            doc.set(&other, Value::from(30)).unwrap();
            assert_eq!(doc.view.pointer("/slotData/LeaderCharaLevel"), Some(&Value::from(11)));
            doc.set(&lead, Value::from(50)).unwrap();
            let again = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(again.view.pointer("/slotData/LeaderCharaLevel"), Some(&Value::from(if first { 50 } else { 11 })));
        }
    }

    #[test]
    fn finds_party_in_both_games() {
        for first in [false, true] {
            let d = sample(first);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, if first { OT1 } else { OT2 });
            assert_eq!(doc.to_bytes().unwrap(), d);
            let ms = members(&doc.view);
            assert_eq!(ms.len(), 3);
            assert_eq!(ms[2].1, 3);
            assert_eq!(ints(&doc.view, "/PlayerParty", "MainMemberID"), vec![2, 0]);
            assert_eq!(character(&doc.kind_name, ms[0].1), Some(if first { "Olberic" } else { "Hikari" }));
            let money = ptr(&doc.view, "/PlayerBackpack", "Money").unwrap();
            let level = ptr(&doc.view, &ms[1].0, "Level").unwrap();
            assert_eq!(doc.view.pointer(&level), Some(&Value::from(11)));
            doc.set(&money, Value::from(99_999)).unwrap();
            doc.set(&level, Value::from(50)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let again = parse(&out).unwrap();
            assert_eq!(again.view.pointer(&money), Some(&Value::from(99_999)));
            assert_eq!(again.view.pointer(&level), Some(&Value::from(50)));
            let other = ptr(&again.view, &ms[2].0, "Level").unwrap();
            assert_eq!(again.view.pointer(&other), Some(&Value::from(12)));
        }
        assert_eq!(bare("Level_7_2387E0754078BE22EED8E689263C5693"), "Level");
        assert_eq!(bare("PlayerMember (12)"), "PlayerMember");
        assert_eq!(bare("Main_Story"), "Main_Story");
        assert_eq!(job(OT2, 7), "Apothecary");
        assert_eq!(job(OT1, 11), "Runelord");
        assert_eq!(job(OT2, 11), "Inventor");
    }

    #[test]
    fn equipment_and_skills_in_both_games() {
        for first in [false, true] {
            let d = sample(first);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let kind = doc.kind_name.clone();
            let ms = members(&doc.view);
            let s = slots(&doc.view, &ms[0].0);
            assert_eq!(s.iter().map(|s| (s.label, s.kind)).collect::<Vec<_>>(), vec![("Sword", 1), ("Accessory 1", 10)]);
            assert_eq!(s[0].fixed, !first);
            assert!(!slots(&doc.view, &ms[1].0)[0].fixed);
            let sword = doc.view.pointer(&s[0].item).and_then(Value::as_i64).unwrap();
            assert_eq!(item_name(&kind, sword).map(|i| i.0), Some(1));
            assert!(gear(&kind, 1).iter().all(|g| item_name(&kind, g.0) == Some((1, g.1))));
            // Learned: the first job's first job skill and first support skill, which is the one equipped.
            let l = learned(&doc.view, &ms[0].0);
            assert_eq!(l.len(), 12);
            let on: Vec<(usize, usize)> = l.iter().enumerate().flat_map(|(j, f)| f.iter().enumerate().filter(|(_, q)| doc.view.pointer(q.as_ref().unwrap()) == Some(&Value::Bool(true))).map(move |(i, _)| (j, i))).collect();
            assert_eq!(on, vec![(0, 0), (0, 8)]);
            let sup = support_slots(&doc.view, &ms[0].0);
            assert_eq!(sup.len(), 4);
            assert_eq!(doc.view.pointer(&sup[0]).and_then(Value::as_i64), support_id(&kind, 0, 0));
            assert_eq!(support_name(&kind, support_id(&kind, 0, 0).unwrap()), Some(skill_names(&kind).1[0][8]));
            // Edits: a new sword, a learned skill, an equipped support skill; same size, re-read.
            let other = gear(&kind, 1)[3].0;
            let flag = l[5][3].clone().unwrap();
            let sid = support_id(&kind, 0, 0).unwrap();
            doc.set(&s[0].item, Value::from(other)).unwrap();
            doc.set(&flag, Value::Bool(true)).unwrap();
            doc.set(&sup[1], Value::from(sid)).unwrap();
            doc.set(&sup[0], Value::from(0)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let again = parse(&out).unwrap().view;
            assert_eq!(again.pointer(&s[0].item), Some(&Value::from(other)));
            assert_eq!(again.pointer(&flag), Some(&Value::Bool(true)));
            assert_eq!(again.pointer(&sup[1]), Some(&Value::from(sid)));
            assert_eq!(again.pointer(&sup[0]), Some(&Value::from(0)));
        }
    }

    #[test]
    fn skill_tables_line_up() {
        for kind in [OT1, OT2] {
            let (jobs, names) = skill_names(kind);
            assert_eq!(jobs.len(), 12);
            let mut ids = vec![];
            for j in 0..12 {
                for i in 0..4 {
                    let id = support_id(kind, j, i).unwrap_or_else(|| panic!("{kind}: {}", names[j][8 + i]));
                    assert_eq!(support_name(kind, id), Some(names[j][8 + i]));
                    ids.push(id);
                }
            }
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), 48);
            for (_, _, k) in SLOTS {
                assert!(gear(kind, k).len() > 10, "{kind} kind {k}");
            }
        }
    }

    /// Research aid: SAVE_EDITOR_OCTOPATH = saves separated by `|`; each parses, writes back
    /// unchanged, and takes money, level, gear and skill edits with nothing else changing.
    #[test]
    #[ignore]
    fn real_saves() {
        for path in std::env::var("SAVE_EDITOR_OCTOPATH").unwrap().split('|') {
            let d = std::fs::read(path).unwrap();
            let mut doc = parse(&d).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert_eq!(doc.to_bytes().unwrap(), d);
            let before = doc.view.clone();
            let money = ptr(&before, "/PlayerBackpack", "Money").unwrap();
            let ms = members(&before);
            let level = ptr(&before, &ms[0].0, "Level").unwrap();
            let (m, l) = (before.pointer(&money).unwrap().as_i64().unwrap(), before.pointer(&level).unwrap().as_i64().unwrap());
            println!("{path}: {} money {m}", doc.kind_name);
            for (p, id) in ms.iter().filter(|m| (1..=8).contains(&m.1)) {
                let g = |n: &str| ptr(&before, p, n).and_then(|q| before.pointer(&q).cloned()).unwrap_or(Value::Null);
                println!("   {:<10} lv {} exp {} jp {} job {}", character(&doc.kind_name, *id).unwrap(), g("Level"), g("Exp"), g("JobPoint"), job(&doc.kind_name, g("FirstJobID").as_i64().unwrap_or(-1)));
            }
            doc.set(&money, Value::from(m + 1)).unwrap();
            doc.set(&level, Value::from(l + 1)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let mut again = parse(&out).unwrap().view;
            assert_eq!(again.pointer(&money), Some(&Value::from(m + 1)));
            assert_eq!(again.pointer(&level), Some(&Value::from(l + 1)));
            *again.pointer_mut(&money).unwrap() = Value::from(m);
            *again.pointer_mut(&level).unwrap() = Value::from(l);
            assert_eq!(again, before);
            // Gear and skills: every equipped piece is a known item of its slot's kind, every
            // equipped support skill is one the traveller has learned; a gear swap, a learned
            // skill and a support skill change write back with nothing else changing.
            let kind = doc.kind_name.clone();
            for (p, id) in ms.iter().filter(|m| (1..=8).contains(&m.1)) {
                for s in slots(&before, p) {
                    let v = before.pointer(&s.item).unwrap().as_i64().unwrap();
                    assert!(v == -1 || item_name(&kind, v).map(|i| i.0) == Some(s.kind), "{path}: {id} {} = {v}", s.label);
                }
                let l = learned(&before, p);
                let have: Vec<i64> = (0..12).flat_map(|j| (0..4).map(move |i| (j, i))).filter(|&(j, i)| l[j][8 + i].as_ref().is_some_and(|q| before.pointer(q) == Some(&Value::Bool(true)))).filter_map(|(j, i)| support_id(&kind, j, i)).collect();
                for q in support_slots(&before, p) {
                    let v = before.pointer(&q).unwrap().as_i64().unwrap();
                    assert!(v == 0 || have.contains(&v), "{path}: {id} support {v} not learned");
                }
            }
            // Fill the bag with everything it can take; the places are used in order.
            let mut full = parse(&d).unwrap();
            let more = addable(&full.view, &kind);
            let had = held(&full.view, &kind).len();
            for (id, _) in &more {
                let (at, count) = free_place(&full.view).unwrap();
                full.set(&at, Value::from(*id)).unwrap();
                full.set(&count, Value::from(99)).unwrap();
            }
            let out = full.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert_eq!(again.view, full.view);
            assert_eq!(held(&again.view, &kind).len(), had + more.len());
            println!("   {had} items held, {} added", more.len());
            let mut doc = parse(&d).unwrap();
            let p = &ms[0].0;
            let body = slots(&before, p).into_iter().find(|s| s.kind == 9).unwrap();
            let new_body = gear(&kind, 9)[0].0;
            let flag = learned(&before, p)[11][7].clone().unwrap();
            let sup = support_slots(&before, p)[3].clone();
            doc.set(&body.item, Value::from(new_body)).unwrap();
            doc.set(&flag, Value::Bool(true)).unwrap();
            doc.set(&sup, Value::from(0)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let mut again = parse(&out).unwrap().view;
            assert_eq!(again.pointer(&body.item), Some(&Value::from(new_body)));
            assert_eq!(again.pointer(&flag), Some(&Value::Bool(true)));
            assert_eq!(again.pointer(&sup), Some(&Value::from(0)));
            for q in [&body.item, &flag, &sup] {
                *again.pointer_mut(q).unwrap() = before.pointer(q).unwrap().clone();
            }
            assert_eq!(again, before);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(true), 30);
        crate::edit_fuzz::edits_hold("sample", &sample(false), 30);
    }
}
