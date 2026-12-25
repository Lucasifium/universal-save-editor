//! State of Decay 2 saves (`SaveGameN.sav`, one community each, and `SaveUser.sav`, the profile with
//! the Legacy Pool and prestige): Unreal 4.13 property lists behind a `GVAS` header. Early builds
//! leave them plain; later ones pack them as one LZ4 block, with its packed and plain size ahead of
//! it. No checksum is known: the forty bytes some builds put after the block are kept as they are.
//!
//! The order of the community's resources comes from SoD2-Editor's list of the game's own names.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::{get, int_at, props4, spaced, structs4, text, text_of, u32_at, Prop, Props};
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "State of Decay 2 save";

const RESOURCES: [&str; 8] = ["Ammo", "Food", "Fuel", "Influence", "Materials", "Medicine", "Parts", "Prestige"];
/// What a public save holds of each resource.
const MOST_RESOURCE: i64 = 6000;
const MOST_PRESTIGE: i64 = 9999;
/// The largest stack in that save's storage.
const MOST_STACK: i64 = 240;
const SKILLS: [&str; 4] = ["Cardio", "Wits", "Fighting", "Shooting"];
const AILMENTS: [(&str, &str); 4] = [("Fatigue", "FatigueCounter"), ("Sickness", "SicknessCounter"), ("Trauma", "TraumaCounter"), ("Injury", "InjuryRecoveryCounter")];
const NAMES: [(&str, &str); 17] = [
    ("Ammo_22_C", ".22 rounds"),
    ("Ammo_357_C", ".357 rounds"),
    ("Ammo_44_C", ".44 rounds"),
    ("Ammo_45_C", ".45 rounds"),
    ("Ammo_50_Cal_C", ".50 rounds"),
    ("Ammo_5_56_C", "5.56mm rounds"),
    ("Ammo_7_62_C", "7.62mm rounds"),
    ("Ammo_9mm_C", "9mm rounds"),
    ("Ammo_40mm_C", "40mm grenades"),
    ("Ammo_Shell_C", "Shotgun shells"),
    ("MiscItemParts_C", "Parts"),
    ("MiscItemPlagueCureRequirement_C", "Plague samples"),
    ("MiscItemRefuelVehicle_C", "Gas cans"),
    ("MiscItemRepairVehicle_C", "Vehicle repair kits"),
    ("PlagueCure_HomeMade_C", "Plague cures"),
    ("grenade_m67_throwable_C", "M67 grenades"),
    ("grenade_decoy_roadflare_throwable_C", "Road flares"),
];

/// Where the property list starts, and the packed and plain sizes when it is packed.
fn body(d: &[u8]) -> Option<(usize, Option<(usize, usize)>)> {
    if !d.starts_with(b"GVAS") {
        return None;
    }
    let versions = text(d, 22)?.1 + 4;
    let at = u32_at(d, versions)?.checked_mul(20)?.checked_add(versions + 8)?;
    let (name, at) = text(d, at)?;
    if !matches!(name.as_str(), "DaytonSaveGame" | "DaytonSaveUser") {
        return None;
    }
    if text(d, at).and_then(|(_, next)| text(d, next)).is_some_and(|(ty, _)| ty.ends_with("Property")) {
        return Some((at, None));
    }
    let (packed, plain) = (u32_at(d, at + 4)?, u32_at(d, at + 8)?);
    Some((at + 12, (packed > 0).then_some((packed, plain))))
}

pub fn looks(d: &[u8]) -> bool {
    body(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let Some((at, sizes)) = body(d) else { return Err("not a State of Decay 2 save".into()) };
    let made = match sizes {
        None => read(d, at, None),
        Some((packed, plain)) => d.get(at..at.saturating_add(packed)).and_then(|b| super::lz4_block(b, plain)).and_then(|open| read(&open, 0, Some(d))),
    };
    made.ok_or_else(|| "this State of Decay 2 save holds no community or could not be read".into())
}

/// Puts a changed property list back into the packed file it came from.
fn pack(file: &[u8], open: &[u8]) -> Vec<u8> {
    let Some((at, Some((packed, _)))) = body(file) else { return vec![] };
    let Some(rest) = file.get(at + packed..) else { return vec![] };
    let block = lz4_flex::block::compress(open);
    let sizes = [block.len(), open.len()].map(|n| (n as u32).to_le_bytes()).concat();
    [&file[..at - 8], &sizes, &block, rest].concat()
}

/// The property list inside a struct property.
fn inner(d: &[u8], list: &[Prop], name: &str) -> Option<Props> {
    let p = get(list, name).filter(|p| p.ty == "StructProperty")?;
    let (out, end) = props4(d, p.at)?;
    (end <= p.end).then_some(out)
}

/// The property lists of an array of structs.
fn rows(d: &[u8], list: &[Prop], name: &str) -> Option<Vec<Props>> {
    let p = get(list, name)?;
    let (n, mut at) = structs4(d, p)?;
    let mut out = vec![];
    for _ in 0..n {
        let (row, next) = props4(d, at)?;
        (next <= p.end).then(|| out.push(row))?;
        at = next;
    }
    Some(out)
}

/// The texts of an array.
fn texts(d: &[u8], list: &[Prop], name: &str) -> Option<Vec<String>> {
    let p = get(list, name).filter(|p| p.ty == "ArrayProperty")?;
    let mut at = p.at + 4;
    let mut out = vec![];
    for _ in 0..u32_at(d, p.at)? {
        let (t, next) = text(d, at)?;
        (next <= p.end).then(|| out.push(t))?;
        at = next;
    }
    Some(out)
}

fn float(d: &[u8], list: &[Prop], name: &str) -> Option<(usize, f32)> {
    let p = get(list, name).filter(|p| p.ty == "FloatProperty" && p.end - p.at == 4)?;
    Some((p.at, f32::from_le_bytes(d[p.at..p.end].try_into().ok()?)))
}

/// A person's name, in the text as the game last showed it.
fn word(d: &[u8], list: &[Prop], name: &str) -> Option<String> {
    let p = get(list, name).filter(|p| p.ty == "TextProperty")?;
    let from = p.at + 5;
    let out = match d.get(p.at + 4)? {
        0xff if u32_at(d, from)? == 1 => text(d, from + 4)?.0,
        0 => text(d, text(d, text(d, from)?.1)?.1)?.0,
        _ => return None,
    };
    Some(out.trim().to_string()).filter(|t| !t.is_empty())
}

/// "/Game/Items/Consumables/FirstAidKit.FirstAidKit_C" as "First Aid Kit".
fn title(class: &str) -> String {
    let id = class.rsplit(['.', '/']).next().unwrap_or(class);
    if let Some((_, name)) = NAMES.iter().find(|(i, _)| *i == id) {
        return name.to_string();
    }
    let id = id.strip_suffix("_C").unwrap_or(id);
    let id = ["Vehicle_", "MiscItem", "grenade_"].iter().find_map(|p| id.strip_prefix(p)).unwrap_or(id);
    let id = id.strip_suffix("_throwable").unwrap_or(id).trim_end_matches(|c: char| c.is_ascii_digit() || c == '_');
    spaced(id)
}

fn add(used: &mut Map<String, Value>, name: &str) -> String {
    let key = unique_key(used, name);
    used.insert(key.clone(), Value::Null);
    key
}

fn read(d: &[u8], at: usize, file: Option<&[u8]>) -> Option<TreeDoc> {
    let (top, _) = props4(d, at)?;
    let mut b = Builder::new(d);
    if let Some(build) = text_of(d, &top, "BuildIdLastSaved") {
        b.info(&["Overview", "Game build"], build);
    }
    let people = if let Some(home) = inner(d, &top, "CommunitySave") {
        community(d, &mut b, &top, &home)?;
        rows(d, &inner(d, &home, "Enclave")?, "SurvivorSaves")?
    } else {
        let pool = inner(d, &top, "LegacySave")?;
        if let Some((at, now)) = inner(d, &top, "AccountResources").and_then(|r| float(d, &r, "Prestige")) {
            // A profile can hold more than the usual most; its own number stays in range.
            b.ranged(&["Resources", "Prestige"], at, Kind::F32Int, 0, MOST_PRESTIGE.max(now as i64));
        }
        rows(d, &pool, "LegacySurvivors")?
    };
    b.info(&["Overview", "Survivors"], people.len());
    let mut used = Map::new();
    for p in &people {
        survivor(d, &mut b, p, &mut used);
    }
    if let Some(file) = file {
        b.inside(file, pack);
    }
    Some(b.finish(KIND, Checksum::None))
}

fn community(d: &[u8], b: &mut Builder, top: &[Prop], home: &[Prop]) -> Option<()> {
    b.info(&["Overview", "Map"], inner(d, home, "HomeMap").and_then(|m| text_of(d, &m, "MapName")).unwrap_or_default());
    if let Some(n) = int_at(home, "DaysSurvived").and_then(|at| u32_at(d, at)) {
        b.info(&["Overview", "Days survived"], n);
    }
    if let Some((_, s)) = float(d, home, "PlayTime").filter(|(_, s)| (0.0..1e9).contains(s)) {
        b.info(&["Overview", "Play time"], format!("{}:{:02}", s as u64 / 3600, s as u64 / 60 % 60));
    }
    // One property for each resource, told apart by the number ahead of its value.
    for p in home.iter().filter(|p| p.name == "CommunityResources" && p.ty == "FloatProperty") {
        if let Some(name) = u32_at(d, p.at - 5).and_then(|i| RESOURCES.get(i)) {
            b.ranged(&["Resources", name], p.at, Kind::F32Int, 0, if *name == "Prestige" { MOST_PRESTIGE } else { MOST_RESOURCE });
        }
    }
    storage(d, b, home);

    let mut used = Map::new();
    for map in inner(d, top, "MapSaveCollection").and_then(|m| rows(d, &m, "MapSaves")).unwrap_or_default() {
        let Some(cars) = inner(d, &map, "VehicleCollection") else { continue };
        let kinds = texts(d, &cars, "VehicleClasses").unwrap_or_default();
        for car in rows(d, &cars, "VehicleSaves").unwrap_or_default() {
            let Some(kind) = int_at(&car, "VehicleClassIndex").and_then(|at| kinds.get(u32_at(d, at)?)) else { continue };
            let key = add(&mut used, &title(kind));
            for (name, prop) in [("Fuel", "FuelRatio"), ("Engine", "EngineHealthRatio"), ("Bodywork", "FrameHealthRatio"), ("Fuel tank", "GasTankHealthRatio")] {
                if let Some((at, _)) = float(d, &car, prop).filter(|(_, v)| (0.0..=1.0).contains(v)) {
                    b.ranged(&["Vehicles", &key, name], at, Kind::PercentF32, 0, 100);
                }
            }
        }
    }
    Some(())
}

/// The stacks in the base's storage. A slot holds a place in `ItemOrder`, which says what type the
/// item is; it is that type's next one.
fn storage(d: &[u8], b: &mut Builder, home: &[Prop]) -> Option<()> {
    let lib = inner(d, home, "ItemLibrary")?;
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut order = vec![];
    for ty in texts(d, &lib, "ItemOrder")? {
        let n = seen.entry(ty.clone()).or_default();
        order.push((ty, *n));
        *n += 1;
    }
    let mut stacks: HashMap<String, Vec<(String, usize)>> = HashMap::new();
    for ty in ["Ammo", "Consumable", "Miscellaneous"] {
        let (Some(kinds), Some(items)) = (texts(d, &lib, &format!("{ty}ItemClasses")), rows(d, &lib, &format!("{ty}ItemInstances"))) else { continue };
        let read = |item: &Props| {
            let kind = kinds.get(u32_at(d, int_at(item, "ClassIndex")?)?)?;
            Some((title(kind), int_at(&inner(d, item, "StackInfo")?, "StackCount")?))
        };
        stacks.insert(format!("EItemTypeIndex::{ty}"), items.iter().map_while(read).collect());
    }
    let mut used = Map::new();
    for slot in rows(d, &inner(d, &inner(d, home, "Enclave")?, "Inventory")?, "Slots")? {
        let Some((ty, n)) = int_at(&slot, "Index").and_then(|at| order.get(u32_at(d, at)?)) else { continue };
        let Some((name, at)) = stacks.get(ty).and_then(|s| s.get(*n)) else { continue };
        // Parts are a resource as well, and both numbers have to agree.
        let parts = home.iter().find(|p| p.name == "CommunityResources" && u32_at(d, p.at - 5) == Some(6));
        if let Some(p) = parts.filter(|_| name == "Parts") {
            if d.get(p.at..p.end).and_then(|v| Some(f32::from_le_bytes(v.try_into().ok()?))) == u32_at(d, *at).map(|n| n as f32) {
                b.mirror_as(&["Resources", "Parts"], *at, Kind::I32);
                continue;
            }
        }
        let key = add(&mut used, name);
        b.ranged(&["Storage", &key], *at, Kind::I32, 1, MOST_STACK);
    }
    Some(())
}

fn survivor(d: &[u8], b: &mut Builder, p: &[Prop], used: &mut Map<String, Value>) {
    let name = [word(d, p, "FirstName"), word(d, p, "LastName")].into_iter().flatten().collect::<Vec<_>>().join(" ");
    let who = add(used, if name.is_empty() { "Survivor" } else { &name });
    if let Some(s) = text_of(d, p, "StandingLevel") {
        b.info(&["Survivors", &who, "Standing"], s.rsplit("::").next().unwrap_or_default().to_string());
    }
    for skill in rows(d, p, "Skills").unwrap_or_default() {
        let (Some(id), Some(at)) = (text_of(d, &skill, "SkillResourceID"), int_at(&skill, "CurrentLevel")) else { continue };
        if SKILLS.contains(&id.as_str()) {
            b.ranged(&["Survivors", &who, &id], at, Kind::I32, 0, 7);
        } else if let Some((of, special)) = id.split_once('_') {
            // A skill that has been specialized: "Cardio_Marathon".
            b.ranged(&["Specializations", &format!("{who}: {} ({})", title(special), title(of))], at, Kind::I32, 0, 7);
        }
    }
    for (name, prop) in AILMENTS {
        // How far these go is not in the save, so they only go down.
        match float(d, p, prop) {
            Some((at, now)) if now > 0.0 && now < 1e6 => {
                b.ranged(&["Survivors", &who, name], at, Kind::F32, 0, now.ceil() as i64);
            }
            Some((_, now)) if now == 0.0 => b.info(&["Survivors", &who, name], 0.0),
            _ => {}
        }
    }
    if let Some(at) = int_at(p, "ZombiesKilled") {
        b.ranged(&["Survivors", &who, "Zombies killed"], at, Kind::I32, 0, 1_000_000_000);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::unreal_samples::{list, number, prop, words};

    fn real(name: &str, n: f32) -> Vec<u8> {
        prop(name, "FloatProperty", &[], &n.to_le_bytes())
    }

    fn string(name: &str, s: &str) -> Vec<u8> {
        prop(name, "StrProperty", &[], &words(s))
    }

    fn group(name: &str, parts: &[Vec<u8>]) -> Vec<u8> {
        prop(name, "StructProperty", &[words("Group"), vec![0; 16]].concat(), &list(parts))
    }

    fn groups(name: &str, items: &[Vec<Vec<u8>>]) -> Vec<u8> {
        let all: Vec<u8> = items.iter().flat_map(|i| list(i)).collect();
        let head = [words(name), words("StructProperty"), (all.len() as u32).to_le_bytes().to_vec(), vec![0; 4], words("Group"), vec![0; 17]].concat();
        prop(name, "ArrayProperty", &words("StructProperty"), &[(items.len() as u32).to_le_bytes().to_vec(), head, all].concat())
    }

    fn strings(name: &str, items: &[&str]) -> Vec<u8> {
        let all: Vec<u8> = items.iter().flat_map(|i| words(i)).collect();
        prop(name, "ArrayProperty", &words("StrProperty"), &[(items.len() as u32).to_le_bytes().to_vec(), all].concat())
    }

    fn resource(index: u32, n: f32) -> Vec<u8> {
        let mut p = real("CommunityResources", n);
        let at = p.len() - 9;
        p[at..at + 4].copy_from_slice(&index.to_le_bytes());
        p
    }

    fn name(which: &str, s: &str) -> Vec<u8> {
        prop(which, "TextProperty", &[], &[vec![0; 4], vec![0xff], 1u32.to_le_bytes().to_vec(), words(s)].concat())
    }

    fn head(class: &str) -> Vec<u8> {
        [b"GVAS".to_vec(), vec![0; 18], words("4.13"), vec![0; 4], 0u32.to_le_bytes().to_vec(), vec![0; 4], words(class)].concat()
    }

    fn community_list() -> Vec<u8> {
        let person = vec![
            name("FirstName", "Ann"),
            name("LastName", "Reed"),
            string("StandingLevel", "EStandingLevel::Hero"),
            groups("Skills", &[vec![string("SkillResourceID", "Cardio"), number("CurrentLevel", 3)], vec![string("SkillResourceID", "Wits_Scouting"), number("CurrentLevel", 1)]]),
            real("FatigueCounter", 40.5),
            real("TraumaCounter", 0.0),
        ];
        let stack = |kind, n| vec![number("ClassIndex", kind), group("StackInfo", &[number("StackCount", n)])];
        let slot = |n| vec![number("Index", n)];
        let library = group(
            "ItemLibrary",
            &[
                strings("ItemOrder", &["EItemTypeIndex::Ammo", "EItemTypeIndex::Miscellaneous", "EItemTypeIndex::Ammo"]),
                strings("AmmoItemClasses", &["/Game/Ammo_9mm.Ammo_9mm_C", "/Game/Ammo_22.Ammo_22_C"]),
                groups("AmmoItemInstances", &[stack(1, 30), stack(0, 60)]),
                strings("MiscellaneousItemClasses", &["/Game/MiscItemParts.MiscItemParts_C"]),
                groups("MiscellaneousItemInstances", &[stack(0, 55)]),
            ],
        );
        let car = vec![number("VehicleClassIndex", 0), real("FuelRatio", 0.25), real("EngineHealthRatio", 1.0)];
        list(&[
            string("BuildIdLastSaved", "1.2.3"),
            // This version of Unreal writes a map without the types of its keys and values.
            prop("Flags", "MapProperty", &[], &[0; 8]),
            group(
                "CommunitySave",
                &[
                    number("DaysSurvived", 12),
                    resource(1, 80.0),
                    resource(6, 55.0),
                    library,
                    group("Enclave", &[groups("SurvivorSaves", &[person.clone(), person]), group("Inventory", &[groups("Slots", &[slot(0), slot(2), slot(1)])])]),
                ],
            ),
            group("MapSaveCollection", &[groups("MapSaves", &[vec![group("VehicleCollection", &[strings("VehicleClasses", &["/Game/Vehicle_PickupTruck_01.Vehicle_PickupTruck_01_C"]), groups("VehicleSaves", &[car])])]])]),
        ])
    }

    fn plain() -> Vec<u8> {
        [head("DaytonSaveGame"), community_list(), vec![0; 4]].concat()
    }

    fn packed() -> Vec<u8> {
        let open = community_list();
        let block = lz4_flex::block::compress(&open);
        let sizes = [3, block.len(), open.len()].map(|n| (n as u32).to_le_bytes()).concat();
        [head("DaytonSaveGame"), sizes, block, vec![7; 40]].concat()
    }

    #[test]
    fn a_plain_and_a_packed_community_change() {
        for d in [plain(), packed()] {
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            assert_eq!(t.view["Resources"], serde_json::json!({ "Food": 80, "Parts": 55 }));
            assert_eq!(t.view["Storage"], serde_json::json!({ ".22 rounds": 30, "9mm rounds": 60 }));
            assert_eq!((&t.view["Survivors"]["Ann Reed"]["Standing"], &t.view["Vehicles"]["Pickup Truck"]["Fuel"]), (&Value::from("Hero"), &Value::from(25.0)));
            for (path, v) in [("/Resources/Food", 500), ("/Resources/Parts", 900), ("/Storage/9mm rounds", 200), ("/Survivors/Ann Reed/Cardio", 7), ("/Survivors/Ann Reed/Fatigue", 0), ("/Specializations/Ann Reed: Scouting (Wits)", 7), ("/Vehicles/Pickup Truck/Fuel", 100)] {
                t.set(path, Value::from(v)).unwrap();
            }
            for (path, v) in [("/Resources/Food", 6001), ("/Survivors/Ann Reed/Cardio", 8), ("/Survivors/Ann Reed/Fatigue", 90), ("/Vehicles/Pickup Truck/Engine", 101)] {
                assert!(t.set(path, Value::from(v)).is_err(), "{path}");
            }
            let out = t.to_bytes().unwrap();
            let back = parse(&out).unwrap();
            assert_eq!(back.view, t.view);
            // The parts in storage follow the resource.
            assert_eq!(out[out.len() - 4..], d[d.len() - 4..]);
        }
        let mut t = parse(&plain()).unwrap();
        t.set("/Resources/Parts", Value::from(900)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.windows(4).filter(|w| *w == 900i32.to_le_bytes()).count(), 1);
        assert_eq!(out.windows(4).filter(|w| *w == 900f32.to_le_bytes()).count(), 1);
    }

    #[test]
    fn the_profile_shows_prestige() {
        let pool = group("LegacySave", &[groups("LegacySurvivors", &[vec![name("FirstName", "Bo")]])]);
        let d = [head("DaytonSaveUser"), list(&[pool, group("AccountResources", &[real("Prestige", 300.0)])])].concat();
        let mut t = parse(&d).unwrap();
        t.set("/Resources/Prestige", Value::from(9999)).unwrap();
        assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view["Resources"]["Prestige"], 9999);
    }

    #[test]
    fn prestige_over_the_usual_most_stays_in_range() {
        let pool = group("LegacySave", &[groups("LegacySurvivors", &[vec![name("FirstName", "Bo")]])]);
        let d = [head("DaytonSaveUser"), list(&[pool, group("AccountResources", &[real("Prestige", 10014.0)])])].concat();
        let mut t = parse(&d).unwrap();
        t.set("/Resources/Prestige", Value::from(10010)).unwrap();
        assert!(t.set("/Resources/Prestige", Value::from(10015)).is_err());
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        for d in [plain(), packed()] {
            for n in 0..d.len() {
                let _ = parse(&d[..n]);
                let mut x = d.clone();
                x[n] ^= 0xFF;
                let _ = parse(&x);
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("plain", &plain(), 30);
        crate::edit_fuzz::edits_hold("packed", &packed(), 30);
    }
}
