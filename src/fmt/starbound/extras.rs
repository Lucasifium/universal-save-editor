//! What can be added to a Starbound character: items in empty bag slots, techs and recipes.
//!
//! The item list (`data/starbound_items.tsv`: id, name, bag, largest stack, whether it can be
//! added, recipe group) holds facts from the game's own item and recipe files (1.4).

use super::{encode, put_varint, Leaf, Patches, Span, Ty};
use crate::i18n::tx;
use crate::tree::child;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

pub const BAGS: &str = "/inventory/itemBags/";
const KNOWN: &str = "/blueprints/knownBlueprints";
const LEARNED: &str = "/techs/enabledTechs";
const OFFERED: &str = "/techs/availableTechs";
pub const WORN: &str = "/techs/equippedTechs";
pub const LISTS: [&str; 3] = [KNOWN, LEARNED, OFFERED];

/// The sections of the view that stand for additions; they are not in the file.
pub const NEW_ITEMS: &str = "New items";
pub const TECHS: &str = "Techs learned";
pub const WEARING: &str = "Techs equipped";
pub const RECIPES: &str = "Recipes";
const SECTIONS: [&str; 4] = [NEW_ITEMS, TECHS, WEARING, RECIPES];

const EMPTY: &str = "Empty";
const NONE: &str = "None";

/// The game's bags, with the letter `starbound_items.tsv` uses for each.
const BAG_LETTERS: [(&str, &str); 5] = [("mainBag", "m"), ("materialBag", "t"), ("objectBag", "o"), ("reagentBag", "r"), ("foodBag", "f")];

pub const RECIPE_GROUPS: [(&str, &str); 6] =
    [("A", tx("Armor and clothes")), ("W", tx("Weapons and tools")), ("F", tx("Food and drink")), ("M", tx("Materials and medicine")), ("B", tx("Blocks and platforms")), ("O", tx("Furniture and objects"))];

/// Every tech of the game: id, where it goes, name.
pub const TECH_LIST: [(&str, &str, &str); 12] = [
    ("distortionsphere", "Head", tx("Distortion Sphere")),
    ("aquasphere", "Head", tx("Aqua Sphere")),
    ("spikesphere", "Head", tx("Spike Sphere")),
    ("sonicsphere", "Head", tx("Sonic Sphere")),
    ("dash", "Body", tx("Dash")),
    ("airdash", "Body", tx("Air Dash")),
    ("sprint", "Body", tx("Sprint")),
    ("blinkdash", "Body", tx("Blink Dash")),
    ("doublejump", "Legs", tx("Pulse Jump")),
    ("multijump", "Legs", tx("Multi Jump")),
    ("rocketjump", "Legs", tx("Rocket Jump")),
    ("walljump", "Legs", tx("Wall Jump")),
];
const PLACES: [&str; 3] = ["Head", "Body", "Legs"];

/// The most of each currency the game lets a character hold.
const CURRENCY: [(&str, i64); 2] = [("money", 9_999_999), ("essence", 999_999)];

#[derive(Debug)]
pub struct Item {
    pub id: &'static str,
    pub name: &'static str,
    bag: &'static str,
    pub stack: i64,
    add: bool,
    /// An ore, bar or other plain crafting material.
    pub material: bool,
    recipe: &'static str,
}

struct Table {
    rows: Vec<Item>,
    by_id: HashMap<&'static str, usize>,
    by_name: HashMap<&'static str, usize>,
    /// "Empty" and what each bag takes.
    offers: HashMap<&'static str, Arc<Vec<String>>>,
}

static TABLE: LazyLock<Table> = LazyLock::new(|| {
    let rows: Vec<Item> = crate::packed_text!("fmt/data/starbound_items.tsv")
        .lines()
        .filter_map(|l| {
            let mut c = l.split('\t');
            let (id, name, bag, stack, add, recipe) = (c.next()?, c.next()?, c.next()?, c.next()?, c.next()?, c.next()?);
            Some(Item { id, name, bag, stack: stack.parse().ok()?, add: add != "-", material: add == "*", recipe })
        })
        .collect();
    let offers = BAG_LETTERS
        .iter()
        .map(|&(bag, letter)| {
            let names = rows.iter().filter(|r| r.add && r.bag == letter).map(|r| r.name.to_string());
            (bag, Arc::new(std::iter::once(EMPTY.to_string()).chain(names).collect()))
        })
        .collect();
    let by_id = rows.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
    let by_name = rows.iter().enumerate().map(|(i, r)| (r.name, i)).collect();
    Table { rows, by_id, by_name, offers }
});

/// The game's item with this id.
pub fn item(id: &str) -> Option<&'static Item> {
    TABLE.by_id.get(id).map(|&i| &TABLE.rows[i])
}

fn named(name: &str) -> Option<&'static Item> {
    TABLE.by_name.get(name).map(|&i| &TABLE.rows[i])
}

/// Is this a character of the unmodded game? Big mods bring their own bags, stack sizes and techs.
pub fn plain(view: &Value) -> bool {
    let bags = view.pointer("/inventory/itemBags").and_then(Value::as_object);
    bags.is_some_and(|b| b.len() == BAG_LETTERS.len() && BAG_LETTERS.iter().all(|(k, _)| b.get(*k).is_some_and(Value::is_array))) && SECTIONS.iter().all(|s| view.get(s).is_none())
}

/// Holds stacks and currencies to what the game keeps. A stack that is already bigger shows
/// that a mod raised the limit, which then holds for every item that stacks.
pub(super) fn limits(view: &Value, editable: &HashMap<String, usize>, leaves: &mut [Leaf]) {
    let mut range = |ptr: &str, lo: i64, hi: i64| {
        let Some(now) = view.pointer(ptr).and_then(Value::as_i64) else { return };
        if let Some(l) = editable.get(ptr).and_then(|&i| leaves.get_mut(i)).filter(|l| l.ty == Ty::Int) {
            l.range = Some((lo.min(now), hi.max(now)));
        }
    };
    for (k, most) in CURRENCY {
        range(&child("/inventory/currencies", k), 0, most);
    }
    let mut stacks = vec![];
    for (bag, _) in BAG_LETTERS {
        for (i, slot) in view.pointer(&format!("{BAGS}{bag}")).and_then(Value::as_array).into_iter().flatten().enumerate() {
            let Some(it) = slot.pointer("/content/name").and_then(Value::as_str).and_then(item) else { continue };
            let Some(count) = slot.pointer("/content/count").and_then(Value::as_i64) else { continue };
            stacks.push((format!("{BAGS}{bag}/{i}/content/count"), it.stack, count));
        }
    }
    let raised = stacks.iter().filter(|(_, most, count)| *most > 1 && count > most).map(|&(.., count)| count).max().unwrap_or(0);
    for (ptr, most, _) in &stacks {
        range(ptr, 1, if *most > 1 { raised.max(*most) } else { *most });
    }
}

#[derive(Clone, Debug)]
enum Add {
    /// An empty slot (where it lies in the file) of a bag.
    Slot { bag: &'static str, at: usize },
    Tech(usize),
    /// The tech in use at one place, and what the file had there.
    Wear { place: &'static str, was: String },
    Recipe(&'static str),
}

#[derive(Clone, Debug, Default)]
pub(super) struct Added {
    leaves: Vec<Add>,
    lists: HashMap<String, Span>,
    /// The techs in use, by place, as the file has them.
    worn: Vec<(String, String)>,
    /// Techs already on the list of those the character may learn.
    offered: Vec<String>,
}

fn names_at(view: &Value, ptr: &str) -> Vec<String> {
    view.pointer(ptr).and_then(Value::as_array).into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()
}

fn tech_name(id: &str) -> &str {
    TECH_LIST.iter().find(|t| t.0 == id).map_or(id, |t| t.2)
}

fn tech_id(name: &str) -> &str {
    TECH_LIST.iter().find(|t| t.2 == name).map_or(name, |t| t.0)
}

impl Added {
    /// Adds the sections to `view` and their leaves, numbered from `base`, to `editable`.
    pub fn new(view: &mut Value, empty: &HashMap<String, usize>, lists: &HashMap<String, Span>, editable: &mut HashMap<String, usize>, base: usize) -> Self {
        let mut a = Self { lists: lists.clone(), ..Self::default() };
        let mut sections = Map::new();
        let mut leaf = |a: &mut Self, ptr: String, add: Add| {
            editable.insert(ptr, base + a.leaves.len());
            a.leaves.push(add);
        };

        let mut bags = Map::new();
        for (bag, _) in BAG_LETTERS {
            let n = view.pointer(&format!("{BAGS}{bag}")).and_then(Value::as_array).map_or(0, Vec::len);
            let mut slots = Map::new();
            for i in 0..n {
                let Some(&at) = empty.get(&format!("{BAGS}{bag}/{i}")) else { continue };
                let key = (i + 1).to_string();
                leaf(&mut a, format!("/{NEW_ITEMS}/{bag}/{key}"), Add::Slot { bag, at });
                slots.insert(key, EMPTY.into());
            }
            bags.insert(bag.into(), slots.into());
        }
        sections.insert(NEW_ITEMS.into(), bags.into());

        // A place that is there twice (a damaged file) reads as "Body (2)": the techs stay as they are.
        let worn: Option<Vec<(String, String)>> = view.pointer(WORN).and_then(Value::as_object).and_then(|m| m.iter().map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect());
        if let (Some(worn), true) = (worn.filter(|w| w.iter().all(|(k, _)| !k.ends_with(')'))), [LEARNED, OFFERED, WORN].iter().all(|l| lists.contains_key(*l))) {
            let learned = names_at(view, LEARNED);
            let mut techs = Map::new();
            for (i, (id, _, name)) in TECH_LIST.iter().enumerate() {
                let has = learned.iter().any(|l| l == id);
                if !has {
                    leaf(&mut a, child(&format!("/{TECHS}"), name), Add::Tech(i));
                }
                techs.insert((*name).into(), has.into());
            }
            sections.insert(TECHS.into(), techs.into());
            let mut wearing = Map::new();
            for place in PLACES {
                let was = worn.iter().find(|w| w.0 == place).map_or(NONE, |w| tech_name(&w.1)).to_string();
                wearing.insert(place.into(), was.clone().into());
                leaf(&mut a, format!("/{WEARING}/{place}"), Add::Wear { place, was });
            }
            sections.insert(WEARING.into(), wearing.into());
            a.worn = worn;
            a.offered = names_at(view, OFFERED);
        }

        if lists.contains_key(KNOWN) {
            let known: std::collections::HashSet<&str> = view.pointer(KNOWN).and_then(Value::as_array).into_iter().flatten().filter_map(|b| b.get("name")?.as_str()).collect();
            let mut groups = Map::new();
            for (letter, group) in RECIPE_GROUPS {
                let mut rows = Map::new();
                for it in TABLE.rows.iter().filter(|r| r.recipe == letter) {
                    let has = known.contains(it.id);
                    if !has {
                        leaf(&mut a, child(&format!("/{RECIPES}/{group}"), it.name), Add::Recipe(it.id));
                    }
                    rows.insert(it.name.into(), has.into());
                }
                groups.insert(group.into(), rows.into());
            }
            sections.insert(RECIPES.into(), groups.into());
        }
        // These lists are changed from their own sections only.
        let techs = sections.contains_key(TECHS);
        let recipes = sections.contains_key(RECIPES);
        let under = |p: &str, list: &str| p.strip_prefix(list).is_some_and(|r| r.starts_with('/'));
        editable.retain(|p, _| !(techs && [WORN, LEARNED, OFFERED].iter().any(|l| under(p, l)) || recipes && under(p, KNOWN)));
        if let Some(m) = view.as_object_mut() {
            m.extend(sections);
        }
        a
    }

    fn get(&self, leaf: usize) -> Result<&Add, String> {
        self.leaves.get(leaf).ok_or_else(|| problem!(Layout, "unknown field").into())
    }

    pub fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let ok = match self.get(leaf)? {
            Add::Slot { bag, .. } => v.as_str().is_some_and(|s| s == EMPTY || named(s).is_some_and(|i| i.add && BAG_LETTERS.contains(&(*bag, i.bag)))),
            Add::Tech(_) | Add::Recipe(_) => v.is_boolean(),
            Add::Wear { place, was } => v.as_str().is_some_and(|s| s == NONE || s == was || TECH_LIST.iter().any(|t| t.1 == *place && t.2 == s)),
        };
        if ok { Ok(()) } else { Err(problem!(PickOne).into()) }
    }

    /// Only a tech the character has can be in use.
    pub fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        let learned = |name: &str| view.pointer(&format!("/{TECHS}/{name}")).and_then(Value::as_bool);
        match self.get(leaf)? {
            Add::Wear { was, .. } => match v.as_str() {
                Some(s) if s != NONE && s != was && learned(s) != Some(true) => Err("must be a tech the character has learned".into()),
                _ => Ok(()),
            },
            Add::Tech(i) if v == false => {
                let (_, place, name) = TECH_LIST[*i];
                let used = view.pointer(&format!("/{WEARING}/{place}")).and_then(Value::as_str) == Some(name);
                if used { Err("must stay learned while it is equipped".into()) } else { Ok(()) }
            }
            _ => Ok(()),
        }
    }

    pub fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        match self.leaves.get(leaf)? {
            Add::Slot { bag, .. } => TABLE.offers.get(bag).cloned(),
            Add::Wear { place, was } => {
                let has = |name: &str| view.pointer(&format!("/{TECHS}/{name}")).and_then(Value::as_bool) == Some(true);
                let mut out = vec![NONE.to_string()];
                out.extend(TECH_LIST.iter().filter(|t| t.1 == *place && (has(t.2) || t.2 == was)).map(|t| t.2.to_string()));
                if !out.contains(was) {
                    out.push(was.clone());
                }
                Some(Arc::new(out))
            }
            _ => None,
        }
    }

    pub fn write(&self, changes: &[(usize, &Value)], p: &mut Patches, raw: &[u8]) -> Result<(), String> {
        let (mut learned, mut offered, mut known) = (vec![], vec![], vec![]);
        let mut worn = self.worn.clone();
        let mut rewear = false;
        for &(leaf, v) in changes {
            match self.get(leaf)? {
                Add::Slot { at, .. } => {
                    if let Some(it) = v.as_str().and_then(named) {
                        p.add(*at, *at + 1, bytes(&stored(it))?);
                    }
                }
                Add::Tech(i) if v == true => {
                    let id = TECH_LIST[*i].0;
                    learned.push(Value::from(id));
                    if !self.offered.iter().any(|t| t == id) {
                        offered.push(Value::from(id));
                    }
                }
                Add::Recipe(id) if v == true => known.push(stack(id, 1)),
                Add::Wear { place, .. } => {
                    rewear = true;
                    wear(&mut worn, place, v.as_str().unwrap_or(NONE));
                }
                Add::Tech(_) | Add::Recipe(_) => {}
            }
        }
        for (list, more) in [(LEARNED, learned), (OFFERED, offered), (KNOWN, known)] {
            if more.is_empty() {
                continue;
            }
            let s = self.lists.get(list).ok_or(problem!(Lost, "list not found"))?;
            p.add(s.count, s.first, varint(s.n + more.len() as u64));
            let mut out = vec![];
            for v in &more {
                out.extend(bytes(v)?);
            }
            p.add(s.end, s.end, out);
        }
        if rewear {
            let s = self.lists.get(WORN).ok_or(problem!(Lost, "list not found"))?;
            let mut out = varint(worn.len() as u64);
            for (k, v) in &worn {
                put_text(&mut out, k);
                out.extend(encode(Ty::Text, &v.as_str().into())?);
            }
            if raw.get(s.count..s.end) != Some(&out[..]) {
                p.add(s.count, s.end, out);
            }
        }
        Ok(())
    }
}

fn wear(worn: &mut Vec<(String, String)>, place: &str, name: &str) {
    if name == NONE {
        worn.retain(|w| w.0 != place);
    } else if let Some(w) = worn.iter_mut().find(|w| w.0 == place) {
        w.1 = tech_id(name).into();
    } else {
        worn.push((place.into(), tech_id(name).into()));
    }
}

fn stack(id: &str, count: i64) -> Value {
    json!({ "name": id, "count": count, "parameters": {} })
}

/// A full stack as a bag slot holds it (version 8 of the game's stored items).
fn stored(it: &Item) -> Value {
    json!({ "id": "Item", "version": 8, "content": stack(it.id, it.stack) })
}

fn varint(n: u64) -> Vec<u8> {
    let mut out = vec![];
    put_varint(&mut out, n);
    out
}

fn put_text(out: &mut Vec<u8>, s: &str) {
    put_varint(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

/// A new value as the game writes it.
fn bytes(v: &Value) -> Result<Vec<u8>, String> {
    Ok(match v {
        Value::Object(m) => {
            let mut out = vec![7];
            put_varint(&mut out, m.len() as u64);
            for (k, v) in m {
                put_text(&mut out, k);
                out.extend(bytes(v)?);
            }
            out
        }
        Value::String(_) => encode(Ty::Text, v)?,
        _ => encode(Ty::Int, v)?,
    })
}

/// The view as the file has it: without the sections that stand for additions.
pub fn without(view: &Value) -> Value {
    let mut out = view.clone();
    if let Some(m) = out.as_object_mut() {
        m.retain(|k, _| !SECTIONS.contains(&k.as_str()));
    }
    out
}

/// What the file should read back as once the additions are in it.
pub fn applied(view: &Value) -> Value {
    let mut out = without(view);
    let section = |s: &str| view.get(s).and_then(Value::as_object).into_iter().flatten();
    for (bag, slots) in section(NEW_ITEMS) {
        for (slot, name) in slots.as_object().into_iter().flatten() {
            let Some(it) = name.as_str().and_then(named) else { continue };
            let at = slot.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
            if let Some(t) = at.and_then(|i| out.pointer_mut(&format!("{BAGS}{bag}/{i}"))) {
                *t = stored(it);
            }
        }
    }
    let mut push = |list: &str, v: Value, same: &dyn Fn(&Value) -> bool| {
        if let Some(Value::Array(a)) = out.pointer_mut(list) {
            if !a.iter().any(same) {
                a.push(v);
            }
        }
    };
    let learned = names_at(view, LEARNED);
    for (name, on) in section(TECHS) {
        if on == true && !learned.iter().any(|l| l == tech_id(name)) {
            let id = Value::from(tech_id(name));
            push(LEARNED, id.clone(), &|_| false);
            push(OFFERED, id.clone(), &|v| *v == id);
        }
    }
    let had: std::collections::HashSet<String> = view.pointer(KNOWN).and_then(Value::as_array).into_iter().flatten().filter_map(|b| b.get("name")?.as_str().map(str::to_string)).collect();
    for (_, rows) in section(RECIPES) {
        for (name, on) in rows.as_object().into_iter().flatten() {
            let Some(it) = named(name).filter(|i| on == true && !had.contains(i.id)) else { continue };
            push(KNOWN, stack(it.id, 1), &|_| false);
        }
    }
    if view.get(WEARING).is_some() {
        if let Some(Value::Object(m)) = out.pointer_mut(WORN) {
            for (place, name) in section(WEARING) {
                match name.as_str() {
                    Some(NONE) | None => {
                        m.remove(place);
                    }
                    Some(n) => {
                        m.insert(place.clone(), tech_id(n).into());
                    }
                }
            }
        }
    }
    out
}
