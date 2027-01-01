//! Outcast: A New Beginning. Every object of the world is a record with its own property list as a
//! byte array, and some have more behind it: a container goes on with its items (how many, then for
//! each a class path, a count, the names of its values and the values).
//!
//! What the player carries, the weapon modules and the skills are shown at the top.

use super::{Kind, P};
use crate::tree::{child, unique_key, Rules, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const CLASS: &str = "SaveSlot";
const PACKAGE: &str = "/Script/O2.";
pub const DATA: &str = "/DataSerialize";
const RECORDS: &str = "ObjectsRecord";
const ITEMS: &str = "Items";
const PLAYER: &str = "/Script/O2.MainCharacterSaveData";

/// The carried things that are shown: class and name. Quest items, gear and upgrades are left out.
const SUPPLIES: &[(&str, &str)] = &[
    ("Fillable_Zorkin", "Zorkins"),
    ("Helidium_Green", "Green helidium"),
    ("Helidium_Red", "Red helidium"),
    ("Helidium_Blue", "Blue helidium"),
    ("Helidium_Purple", "Purple helidium"),
    ("UseItem_ElueePlant", "Eluee plant"),
    ("UseItem_GandhaPlant", "Gandha plant"),
    ("UseItem_KaPlant", "Ka plant"),
    ("UseItem_FaePlant", "Fae plant"),
    ("ModulePart_BP", "Module parts"),
    ("Common_KrakitEgg_Stockable", "Krakit egg"),
    ("Common_KrakitFireEgg_Stockable", "Krakit fire egg"),
    ("Common_KrakitMembrane_Stockable", "Krakit membrane"),
    ("Sappa_KrakitGland_Stockable", "Krakit gland"),
    ("Common_ZeedogScale_Stockable", "Zeedog scale"),
    ("Common_GamorScale_Stockable", "Gamor scale"),
    ("Bidaa_GamorMeat_Stockable", "Gamor meat"),
    ("Palana_KamenaiTalon_Stockable", "Kamenai talon"),
    ("NakbeeStinger_Stockable", "Nakbee stinger"),
    ("BlueHelidiumFlower_BP", "Blue helidium flower"),
    ("ShiningStone_BP", "Shining stone"),
    ("BirdEgg_BP", "Bird egg"),
    ("FossilizedInsect_BP", "Fossilized insect"),
    ("GoldenMushroom_BP", "Golden mushroom"),
    ("AncientStatuette_BP", "Ancient statuette"),
    ("TalanStatuette_BP", "Talan statuette"),
    ("VentilopeStatuette_BP", "Ventilope statuette"),
];
/// The bag has a known limit for these two: 200, and 100 more for each of the first two upgrades.
/// Every other count is only shown.
const LIMITED: [&str; 2] = ["Green helidium", "Red helidium"];
/// A module has three levels, counted from 0.
const BEST_MODULE: i64 = 2;

/// The skills that can be bought. The jetpack, the shield and gliding come with the story.
const SKILLS: &[(&str, &str)] = &[
    ("CU_EnergyUp1", "Jetpack energy 1"),
    ("CU_EnergyUp2", "Jetpack energy 2"),
    ("CU_EnergyUp3", "Jetpack energy 3"),
    ("CU_EnergyUp4", "Jetpack energy 4"),
    ("CU_JetSprint", "Jet sprint"),
    ("CU_JetSprintBoost", "Jet sprint boost"),
    ("CU_GlideBoost1", "Glide boost 1"),
    ("CU_GlideBoost2", "Glide boost 2"),
    ("CU_GlideBoost3", "Glide boost 3"),
    ("CU_GravityHelper", "Hover"),
    ("CU_GravityHelperBoost", "Hover boost"),
    ("CU_AirDodge", "Air dodge"),
    ("CU_SlideTackle", "Slide tackle"),
    ("CU_NearMissBulletTime", "Slow motion on a near miss"),
    ("CU_ShieldHealthUp1", "Shield strength 1"),
    ("CU_ShieldHealthUp2", "Shield strength 2"),
    ("CU_ShieldHealthUp3", "Shield strength 3"),
    ("CU_ShieldDash", "Shield dash"),
    ("CU_Parry", "Parry"),
    ("CU_ChargedMelee1", "Charged punch 1"),
    ("CU_ChargedMelee2", "Charged punch 2"),
    ("CU_MeleeDamage1", "Punch damage 1"),
    ("CU_MeleeDamage2", "Punch damage 2"),
    ("CU_Smash", "Ground smash"),
    ("CU_Armor1", "Armor 1"),
    ("CU_Armor2", "Armor 2"),
    ("CU_Armor3", "Armor 3"),
];

pub fn is(class: &str) -> bool {
    class.strip_prefix(PACKAGE) == Some(CLASS)
}

/// The last part of a class path, without the "_C" of a blueprint.
fn short(path: &str) -> &str {
    let name = path.rsplit(['.', '/']).next().unwrap_or(path);
    name.strip_suffix("_C").unwrap_or(name)
}

/// "Module_ConcusiveShotBis_S" as "Concussive shot 2".
fn module(id: &str) -> Option<String> {
    let id = id.strip_prefix("Module_")?.strip_suffix("_S")?;
    let (id, second) = id.strip_suffix("Bis").map_or((id, false), |i| (i.trim_end_matches('_'), true));
    let mut name = String::new();
    for (i, c) in id.replace("Concusive", "Concussive").chars().enumerate() {
        match c {
            '_' => name.push(' '),
            c if c.is_ascii_uppercase() && i > 0 => {
                name.push(' ');
                name.push(c.to_ascii_lowercase());
            }
            c => name.push(c),
        }
    }
    Some(if second { format!("{name} 2") } else { name })
}

/// One record: its property list and four zeros, then the items if it is a container. Anything
/// else behind the list is kept as it is.
pub(super) fn record(p: &mut P, end: usize, ptr: &str, sizes: &[usize], count_at: usize) -> Option<Value> {
    let (start, leaves, limit) = (p.pos, p.leaves.len(), p.limit);
    p.limit = end;
    let read = p.props(ptr, &[sizes, &[count_at]].concat(), Some(end)).ok().filter(|_| p.i32() == Ok(0));
    let Some(mut m) = read else {
        p.limit = limit;
        p.pos = start;
        p.drop_leaves_from(leaves);
        return None;
    };
    let (at, leaves) = (p.pos, p.leaves.len());
    if at < end {
        match items(p, end, &child(ptr, ITEMS), sizes) {
            Ok(v) => {
                m.insert(ITEMS.into(), v);
            }
            Err(_) => p.drop_leaves_from(leaves),
        }
    }
    p.limit = limit;
    p.pos = end;
    Some(Value::Object(m))
}

fn items(p: &mut P, end: usize, ptr: &str, sizes: &[usize]) -> Result<Value, String> {
    let n = p.count()?;
    let mut out = vec![];
    for i in 0..n {
        let at = child(ptr, &i.to_string());
        let class = p.fstring()?;
        if !class.starts_with('/') {
            return Err(problem!(NotInGame).into());
        }
        let mut m = Map::new();
        m.insert("Class".into(), class.into());
        m.insert("Count".into(), p.scalar(Kind::I32, &child(&at, "Count"), sizes)?);
        let names = p.count()?;
        let names = (0..names).map(|_| p.fstring()).collect::<Result<Vec<_>, _>>()?;
        if p.count()? != names.len() {
            return Err("a value without its name".into());
        }
        for name in names {
            let key = unique_key(&m, &name);
            m.insert(key.clone(), p.scalar(Kind::F32, &child(&at, &key), sizes)?);
        }
        out.push(Value::Object(m));
    }
    if p.pos != end {
        return Err(problem!(Damaged, "more after the items").into());
    }
    Ok(Value::Array(out))
}

/// Lists what is carried, the modules and the skills by name.
pub(super) fn lift(p: &mut P, props: &mut Map<String, Value>) {
    let Some(records) = props.get(RECORDS).and_then(Value::as_array) else { return };
    let (mut to, mut fixed) = (HashMap::new(), HashSet::new());
    let (mut supplies, mut modules, mut skills, mut health) = (Map::new(), Map::new(), Map::new(), Map::new());
    for (i, r) in records.iter().enumerate() {
        let Some(data) = r.get(&DATA[1..]).and_then(Value::as_object) else { continue };
        let at = format!("/{RECORDS}/{i}{DATA}");
        for (k, item) in data.get(ITEMS).and_then(Value::as_array).into_iter().flatten().enumerate() {
            let at = child(&child(&at, ITEMS), &k.to_string());
            let id = short(item["Class"].as_str().unwrap_or(""));
            let mut count = child(&at, "Count");
            if let Some((_, name)) = SUPPLIES.iter().find(|s| s.0 == id) {
                // A second pile of the same thing stays where it is.
                if !supplies.contains_key(*name) {
                    let shown = child("/Supplies", name);
                    to.insert(std::mem::replace(&mut count, shown.clone()), shown);
                    supplies.insert(name.to_string(), item["Count"].clone());
                }
                if LIMITED.contains(name) {
                    continue;
                }
            } else if let (Some(name), Some(level)) = (module(id), item.get("level")) {
                let key = unique_key(&modules, &name);
                to.insert(child(&at, "level"), child(&child("/Modules", &key), "Level"));
                modules.insert(key, serde_json::json!({ "Level": level }));
            }
            fixed.insert(count);
        }
        for (path, on) in data.get("UpgradesSave").and_then(Value::as_object).into_iter().flatten() {
            if let Some((_, name)) = SKILLS.iter().find(|s| s.0 == short(path) && !skills.contains_key(s.1)) {
                to.insert(child(&child(&at, "UpgradesSave"), path), child("/Skills", name));
                skills.insert(name.to_string(), on.clone());
            }
        }
        // Cutter's own record, told by its class.
        let cutter = r.get("Class").and_then(Value::as_str) == Some(PLAYER);
        if cutter && data.contains_key("MaxLifeAmount") && health.is_empty() {
            for key in ["MaxLifeAmount", "LastLifeAmount"] {
                if let Some(v) = data.get(key) {
                    to.insert(child(&at, key), child("/Health", key));
                    health.insert(key.into(), v.clone());
                }
            }
        }
    }
    p.moved(&to);
    p.fixed(&fixed);
    // Shown once: a value that moved is taken out of its record.
    for old in to.keys() {
        if let Some((parent, key)) = old.rsplit_once('/') {
            let parent = props.get_mut(RECORDS).and_then(|r| r.pointer_mut(&parent[RECORDS.len() + 1..]));
            parent.and_then(Value::as_object_mut).map(|m| m.shift_remove(&key.replace("~1", "/").replace("~0", "~")));
        }
    }
    for (name, m) in [("Health", health), ("Supplies", supplies), ("Modules", modules), ("Skills", skills)] {
        if !m.is_empty() {
            props.insert(name.into(), Value::Object(m));
        }
    }
}

/// How much of one helidium the bag holds.
fn bag(records: Option<&Value>, name: &str) -> i64 {
    let limits = records.and_then(Value::as_array).into_iter().flatten().find_map(|r| r.pointer("/DataSerialize/CustomLimitsLevels"));
    200 + 100 * limits.and_then(|l| l.get(name)).and_then(Value::as_i64).unwrap_or(0).clamp(0, 2)
}

/// A module is upgraded a whole step at a time, and a record keeps its class.
#[derive(Debug)]
struct Steps;

impl Rules for Steps {
    fn derived(&self, _: &str, _: &Value) -> Vec<(String, Value)> {
        vec![]
    }
    fn check(&self, ptr: &str, v: &Value, _: &Value) -> Result<(), String> {
        if ptr.starts_with("/ObjectsRecord/") && ptr.ends_with("/Class") {
            return Err(problem!(Fixed).into());
        }
        match ptr.starts_with("/Modules/") && v.as_f64().is_some_and(|n| n.fract() != 0.0) {
            true => Err(problem!(Whole).into()),
            false => Ok(()),
        }
    }
}

/// The counts of a supply that were left in their records.
fn piles(records: Option<&Value>, name: &str) -> Vec<(String, i64)> {
    let mut out = vec![];
    for (i, r) in records.and_then(Value::as_array).into_iter().flatten().enumerate() {
        for (k, item) in r.pointer("/DataSerialize/Items").and_then(Value::as_array).into_iter().flatten().enumerate() {
            let id = short(item["Class"].as_str().unwrap_or(""));
            if let Some(n) = item.get("Count").and_then(Value::as_i64).filter(|_| SUPPLIES.contains(&(id, name))) {
                out.push((format!("/{RECORDS}/{i}{DATA}/{ITEMS}/{k}/Count"), n));
            }
        }
    }
    out
}

pub(super) fn finish(doc: &mut TreeDoc) {
    for name in LIMITED {
        let at = child("/Supplies", name);
        let have = doc.view.pointer(&at).and_then(Value::as_i64).unwrap_or(0);
        let most = bag(doc.view.get(RECORDS), name);
        doc.limit(&[at], 0, most.max(have));
        for (at, have) in piles(doc.view.get(RECORDS), name) {
            doc.limit(&[at], 0, most.max(have));
        }
    }
    let modules: Vec<String> = doc.view.get("Modules").and_then(Value::as_object).into_iter().flat_map(|m| m.keys()).map(|k| child(&child("/Modules", k), "Level")).collect();
    doc.limit(&modules, 0, BEST_MODULE);
    doc.rule(Arc::new(Steps));
    let most = doc.view.pointer("/Health/MaxLifeAmount").and_then(Value::as_f64).unwrap_or(100.0) as i64;
    doc.limit(&["/Health/LastLifeAmount".into()], 1, most.max(1));
}
