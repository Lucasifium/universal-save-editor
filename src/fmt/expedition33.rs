//! Clair Obscur: Expedition 33 (`EXPEDITION_*.sav`, an Unreal Engine 5.4 save read by `gvas.rs`):
//! what the save can take and doesn't hold yet. A picto or weapon is an entry of the
//! `InventoryItems` map and one of `WeaponProgressions` (its level). A picto worn in battle also
//! gets an entry in `PassiveEffectsProgressions`: after four wins its Lumina is learned.
//! Checked against public saves; ids and names in `expedition33_tables.rs`.

use super::expedition33_tables::{HAIR, NAMES, OUTFITS, PICTOS, WEAPONS};
use crate::tree::{child, Additions, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::sync::Arc;

/// The top level of a weapon or picto.
pub const TOP_LEVEL: i64 = 33;
/// The most of one item offered to a save that has none.
const STACK: i64 = 99;
/// Wins it takes to learn a picto's Lumina.
const STEPS: i32 = 4;
/// What the inventory can be given by the count.
const ITEMS: [&str; 10] = [
    "UpgradeMaterial_Level1",
    "UpgradeMaterial_Level2",
    "UpgradeMaterial_Level3",
    "UpgradeMaterial_Level4",
    "UpgradeMaterial_Level5",
    "ConsumableUpgradeMaterial_Health",
    "ConsumableUpgradeMaterial_AP",
    "ConsumableUpgradeMaterial_Revive",
    "Consumable_LuminaPoint",
    "Consumable_Respec",
];
/// The lists this module adds to.
const INVENTORY: &str = "InventoryItems";
const LEVELS: &str = "WeaponProgressions";
const LEARNED: &str = "PassiveEffectsProgressions";
/// The groups of things to add, at the top of the tree.
pub const GROUPS: [&str; 6] = ["Add pictos", "Learn pictos", "Add weapons", "Add outfits", "Add hairstyles", "Add items"];

/// The name of an id, whatever its letters' case (the save doesn't always write it as the game's tables do).
pub fn name_of(id: &str) -> Option<&'static str> {
    let same = |e: &str| e.eq_ignore_ascii_case(id);
    let of = |t: &'static [(&str, &str, &str)]| t.iter().find(|e| same(e.1)).map(|e| e.2);
    PICTOS.iter().chain(&NAMES).find(|e| same(e.0)).map(|e| e.1).or_else(|| of(&WEAPONS)).or_else(|| of(&OUTFITS)).or_else(|| of(&HAIR))
}

/// A property's name without the number and id Unreal adds to it: `CurrentLevel_6_227A…`.
pub fn is(key: &str, name: &str) -> bool {
    key.strip_prefix(name).is_some_and(|r| r.starts_with('_') && r[1..].starts_with(|c: char| c.is_ascii_digit()))
}

/// The entries of the list `list`: (place, id, second value's key).
pub fn entries(root: &Value, list: &str, value: &str) -> Vec<(usize, String, String)> {
    let Some(Value::Array(a)) = root.get(list) else { return vec![] };
    a.iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let m = e.as_object()?;
            let id = m.iter().find(|(k, v)| (is(k, "DefinitionID") || is(k, "PassiveEffectName")) && v.is_string())?.1;
            let key = m.keys().find(|k| is(k, value))?;
            Some((i, id.as_str()?.to_string(), key.clone()))
        })
        .collect()
}

pub fn levels(root: &Value) -> Vec<(usize, String, String)> {
    entries(root, LEVELS, "CurrentLevel")
}

pub fn learned(root: &Value) -> Vec<(usize, String, String)> {
    entries(root, LEARNED, "IsLearnt")
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum What {
    /// A picto or weapon, by its level.
    Gear,
    /// A picto's Lumina.
    Learn,
    /// An outfit or hairstyle.
    Style,
    /// So many of an item.
    Item,
}

#[derive(Debug)]
struct Adds(Vec<(What, &'static str)>);

/// Adds the pictos, weapons, outfits and items the save doesn't hold to its tree.
pub fn offer(doc: &mut TreeDoc, d: &[u8]) {
    let Some(Value::Object(inventory)) = doc.view.get(INVENTORY) else { return };
    if doc.view.get("CharactersCollection").is_none() || Props::open(d).is_none() {
        return;
    }
    let (levels, learned) = (levels(&doc.view), learned(&doc.view));
    if levels.is_empty() {
        return;
    }
    let low = |s: &str| s.to_ascii_lowercase();
    let held: HashSet<String> = inventory.keys().map(|k| low(k)).chain(levels.iter().map(|e| low(&e.1))).collect();
    let known: HashSet<String> = learned.iter().map(|e| low(&e.1)).collect();
    let missing = |id: &str| !held.contains(&low(id));

    let (mut groups, mut pointers, mut adds) = (Map::new(), vec![], vec![]);
    let mut put = |path: &[&str], v: Value, what: What, id: &'static str| {
        let (last, up) = path.split_last().unwrap();
        let mut m = &mut groups;
        for k in up {
            m = m.entry(k.to_string()).or_insert_with(|| Value::Object(Map::new())).as_object_mut().unwrap();
        }
        m.insert(last.to_string(), v);
        pointers.push(path.iter().fold(String::new(), |p, k| child(&p, k)));
        adds.push((what, id));
    };
    for (id, name) in PICTOS {
        if missing(id) {
            put(&["Add pictos", name], 0.into(), What::Gear, id);
        }
        if !learned.is_empty() && !known.contains(&low(id)) {
            put(&["Learn pictos", name], false.into(), What::Learn, id);
        }
    }
    for (who, id, name) in WEAPONS {
        if missing(id) {
            put(&["Add weapons", who, name], 0.into(), What::Gear, id);
        }
    }
    for (group, table) in [("Add outfits", &OUTFITS[..]), ("Add hairstyles", &HAIR[..])] {
        for (who, id, name) in table {
            if missing(id) {
                put(&[group, who, name], false.into(), What::Style, id);
            }
        }
    }
    for id in ITEMS {
        if missing(id) {
            put(&["Add items", name_of(id).unwrap_or(id)], 0.into(), What::Item, id);
        }
    }
    let capped: Vec<String> = levels
        .iter()
        .map(|(i, _, key)| format!("/{LEVELS}/{i}/{}", crate::tree::esc(key)))
        .filter(|p| doc.view.pointer(p).and_then(Value::as_i64).is_some_and(|v| (1..=TOP_LEVEL).contains(&v)))
        .collect();
    doc.limit(&capped, 1, TOP_LEVEL);
    doc.offer(groups, pointers, Arc::new(Adds(adds)));
}

impl Additions for Adds {
    fn check(&self, n: usize, v: &Value) -> Result<(), String> {
        let top = match self.0[n].0 {
            What::Learn | What::Style if v.is_boolean() => return Ok(()),
            What::Learn | What::Style => return Err("must be on or off".into()),
            What::Gear => TOP_LEVEL,
            What::Item => STACK,
        };
        if v.as_i64().is_some_and(|n| (0..=top).contains(&n)) { Ok(()) } else { Err(format!("Must be between 0 and {top}")) }
    }

    fn write(&self, mut d: Vec<u8>, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        for (n, v) in changes {
            let (what, id) = self.0[*n];
            let count = i32::try_from(v.as_i64().unwrap_or(i64::from(v == true))).map_err(|_| "number too large")?;
            if count == 0 {
                continue;
            }
            if what != What::Learn {
                let one = if matches!(what, What::Item) { count } else { 1 };
                append(&mut d, INVENTORY, |_| Some([text(id), one.to_le_bytes().to_vec()].concat()))?;
            }
            match what {
                What::Gear => append(&mut d, LEVELS, |first| copy(first, id, count))?,
                What::Learn => append(&mut d, LEARNED, |first| copy(first, id, STEPS))?,
                _ => {}
            }
        }
        Ok(d)
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> bool {
        let strip = |v: &Value| {
            let mut m = v.as_object().cloned().unwrap_or_default();
            for g in GROUPS {
                m.remove(g);
            }
            m
        };
        let (mut want, other) = (strip(view), strip(other));
        for (n, v) in changes {
            let (what, id) = self.0[*n];
            let count = v.as_i64().unwrap_or(i64::from(v == true));
            if count == 0 {
                continue;
            }
            if what != What::Learn {
                if let Some(Value::Object(m)) = want.get_mut(INVENTORY) {
                    m.insert(id.into(), if what == What::Item { count } else { 1 }.into());
                }
            }
            let (list, value) = match what {
                What::Gear => (LEVELS, count),
                What::Learn => (LEARNED, i64::from(STEPS)),
                _ => continue,
            };
            let Some(Value::Array(a)) = want.get_mut(list) else { return false };
            let Some(mut e) = a.first().cloned() else { return false };
            for x in e.as_object_mut().into_iter().flat_map(|m| m.values_mut()) {
                *x = match x {
                    Value::String(_) => id.into(),
                    Value::Bool(_) => true.into(),
                    _ => value.into(),
                };
            }
            a.push(e);
        }
        want == other
    }
}

/// An Unreal text: its length with the closing zero, then the letters.
fn text(s: &str) -> Vec<u8> {
    let mut v = (s.len() as i32 + 1).to_le_bytes().to_vec();
    v.extend(s.as_bytes());
    v.push(0);
    v
}

/// One property of a list as Unreal Engine 5.4 writes it: where its size, flags and value are.
struct Prop {
    name: String,
    size_at: usize,
    flags_at: usize,
    value: usize,
    end: usize,
}

struct Props<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Props<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }
    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn text(&mut self) -> Option<String> {
        let n = self.i32()?;
        let wide = if n < 0 { 2 } else { 1 };
        let s = self.take((n.unsigned_abs() as usize).checked_mul(wide)?)?;
        Some(String::from_utf8_lossy(s.strip_suffix(&[0]).unwrap_or(s)).into_owned())
    }
    fn type_name(&mut self, depth: usize) -> Option<()> {
        self.text()?;
        let inner = self.i32()?;
        if depth > 8 || !(0..=8).contains(&inner) {
            return None;
        }
        (0..inner).try_for_each(|_| self.type_name(depth + 1))
    }
    /// At the first property of an Unreal Engine 5.4 (or later) save.
    fn open(d: &'a [u8]) -> Option<Self> {
        let mut p = Props { d, at: 0 };
        if p.take(4)? != b"GVAS" || p.i32()? < 3 {
            return None;
        }
        p.take(8)?;
        let e = p.take(10)?;
        if (u16::from_le_bytes([e[0], e[1]]), u16::from_le_bytes([e[2], e[3]])) < (5, 4) {
            return None;
        }
        p.text()?;
        p.i32()?;
        let versions = usize::try_from(p.i32()?).ok()?;
        p.take(versions.checked_mul(20)?)?;
        p.text()?;
        p.take(1)?;
        Some(p)
    }
    /// The next property, or `None` at the end of the list (or of what can be read).
    fn next(&mut self) -> Option<Prop> {
        let name = self.text()?;
        if name == "None" {
            return None;
        }
        self.type_name(0)?;
        let size_at = self.at;
        let size = usize::try_from(self.i32()?).ok()?;
        let flags_at = self.at;
        let flags = self.take(1)?[0];
        // An array index, a property id or extensions: none of the lists here have them.
        if flags & 0x07 != 0 {
            return None;
        }
        let value = self.at;
        self.take(size)?;
        Some(Prop { name, size_at, flags_at, value, end: self.at })
    }
}

/// Adds an entry at the end of the list `list`; `entry` makes it from the bytes of the entries there.
fn append(d: &mut Vec<u8>, list: &str, entry: impl FnOnce(&[u8]) -> Option<Vec<u8>>) -> Result<(), String> {
    let lost = || format!("{list} not found in the save");
    let mut p = Props::open(d).ok_or_else(lost)?;
    let list_at = std::iter::from_fn(|| p.next()).find(|x| x.name == list).ok_or_else(lost)?;
    // A map starts with the number of removed keys.
    let count_at = list_at.value + if list == INVENTORY { 4 } else { 0 };
    if count_at + 4 > list_at.end {
        return Err(lost());
    }
    let new = entry(&d[count_at + 4..list_at.end]).ok_or_else(lost)?;
    for (at, more) in [(count_at, 1), (list_at.size_at, new.len() as i32)] {
        let old = i32::from_le_bytes(d[at..at + 4].try_into().unwrap());
        d[at..at + 4].copy_from_slice(&old.checked_add(more).ok_or("the save is too large")?.to_le_bytes());
    }
    d.splice(list_at.end..list_at.end, new);
    Ok(())
}

/// The first entry of `list` made over for `id`: its number becomes `n` and its flag is set.
fn copy(list: &[u8], id: &str, n: i32) -> Option<Vec<u8>> {
    let mut p = Props { d: list, at: 0 };
    let (mut out, mut done, mut seen) = (vec![], 0, [false; 2]);
    while let Some(x) = p.next() {
        let value = if is(&x.name, "DefinitionID") || is(&x.name, "PassiveEffectName") {
            seen[0] = true;
            text(id)
        } else if is(&x.name, "CurrentLevel") || is(&x.name, "LearntSteps") {
            seen[1] = true;
            n.to_le_bytes().to_vec()
        } else if is(&x.name, "IsLearnt") {
            vec![]
        } else {
            return None;
        };
        out.extend(&list[done..x.size_at]);
        out.extend((value.len() as i32).to_le_bytes());
        // A flag's value is a bit of the tag.
        out.push(list[x.flags_at] | if value.is_empty() { 0x10 } else { 0 });
        out.extend(value);
        done = x.end;
    }
    let rest = &list[done..p.at];
    (seen == [true; 2] && rest == text("None")).then(|| [out, rest.to_vec()].concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tag(name: &str, ty: &[&str], flags: u8, value: &[u8]) -> Vec<u8> {
        let mut v = text(name);
        for (i, t) in ty.iter().enumerate() {
            v.extend(text(t));
            let inner = if i == 0 { ty.len() as i32 - 1 } else { 0 };
            if *t == "StructProperty" {
                // A struct's type is followed by its name (with where that is from) and its id.
                for (name, inner) in [("", 2i32), ("S_Entry", 1), ("/Game/S_Entry", 0), ("9af55cda-4ddf-92e1-c004-d2b2ef26131f", 0)] {
                    v.extend(if name.is_empty() { vec![] } else { text(name) });
                    v.extend(inner.to_le_bytes());
                }
                continue;
            }
            v.extend(inner.to_le_bytes());
        }
        v.extend((value.len() as i32).to_le_bytes());
        v.push(flags);
        v.extend(value);
        v
    }

    fn sample() -> Vec<u8> {
        let mut v = b"GVAS".to_vec();
        for n in [3i32, 522, 1012] {
            v.extend(n.to_le_bytes());
        }
        v.extend([5, 0, 4, 0, 4, 0, 0, 0, 0, 0]);
        v.extend(text("++UE5+Release-5.4"));
        v.extend(3i32.to_le_bytes());
        v.extend(0i32.to_le_bytes());
        v.extend(text("/Game/BP_SaveGameObject.BP_SaveGameObject_C"));
        v.push(0);
        v.extend(tag("CharactersCollection", &["MapProperty", "NameProperty", "IntProperty"], 0, &[0; 8]));
        let mut inv = [0i32.to_le_bytes(), 2i32.to_le_bytes()].concat();
        inv.extend([text("Noahram"), 1i32.to_le_bytes().to_vec(), text("dodger"), 1i32.to_le_bytes().to_vec()].concat());
        v.extend(tag(INVENTORY, &["MapProperty", "NameProperty", "IntProperty"], 0, &inv));
        v.extend(tag("Gold", &["IntProperty"], 0, &7i32.to_le_bytes()));
        let guid = "60EB24664894755B19F4EBA18A21AF1A";
        let entry = |id: &str, n: i32| [tag(&format!("DefinitionID_3_{guid}"), &["NameProperty"], 0, &text(id)), tag(&format!("CurrentLevel_6_{guid}"), &["IntProperty"], 0, &n.to_le_bytes()), text("None")].concat();
        v.extend(tag(LEVELS, &["ArrayProperty", "StructProperty"], 0, &[2i32.to_le_bytes().to_vec(), entry("Noahram", 3), entry("Dodger", 1)].concat()));
        let lumina = [tag(&format!("PassiveEffectName_3_{guid}"), &["NameProperty"], 0, &text("Dodger")), tag(&format!("IsLearnt_9_{guid}"), &["BoolProperty"], 0, &[]), tag(&format!("LearntSteps_6_{guid}"), &["IntProperty"], 0, &1i32.to_le_bytes()), text("None")].concat();
        v.extend(tag(LEARNED, &["ArrayProperty", "StructProperty"], 0, &[1i32.to_le_bytes().to_vec(), lumina].concat()));
        v.extend(text("None"));
        v.extend([0; 4]);
        v
    }

    fn open(d: &[u8]) -> TreeDoc {
        let mut t = crate::fmt::gvas::parse(d).unwrap();
        offer(&mut t, d);
        t
    }

    #[test]
    fn adds_gear_and_items() {
        let d = sample();
        let mut doc = open(&d);
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = &doc.view;
        assert!(v["Add pictos"].get("Dodger").is_none() && v["Learn pictos"].get("Dodger").is_none(), "held, in another case");
        assert!(v["Add weapons"]["Gustave and Verso"].get("Noahram").is_none());
        assert_eq!(v["Add items"]["Recoat"], 0);
        for bad in [("/Add pictos/Anti-Burn", json!(34)), ("/Add items/Recoat", json!(-1)), ("/Learn pictos/Anti-Burn", json!(1))] {
            assert!(doc.set(bad.0, bad.1).is_err());
        }
        for (p, v) in [
            ("/Gold", json!(8)),
            ("/Add pictos/Anti-Burn", json!(33)),
            ("/Learn pictos/Anti-Burn", json!(true)),
            ("/Add weapons/Lune/Lunerim", json!(5)),
            ("/Add outfits/Maelle/Swimsuit", json!(true)),
            ("/Add items/Recoat", json!(12)),
        ] {
            assert!(doc.set(p, v).unwrap().is_some(), "{p}");
        }
        let out = doc.to_bytes().unwrap();
        let back = open(&out);
        assert!(doc.agrees_with(&back));
        assert_eq!(back.view[INVENTORY], json!({"Noahram": 1, "dodger": 1, "AntiBurn": 1, "Lunerim": 1, "SkinMaelle_Bikini": 1, "Consumable_Respec": 12}));
        assert_eq!(back.view["Gold"], 8);
        assert_eq!(levels(&back.view).iter().map(|e| e.1.as_str()).collect::<Vec<_>>(), ["Noahram", "Dodger", "AntiBurn", "Lunerim"]);
        assert_eq!(learned(&back.view)[1].1, "AntiBurn");
        assert!(back.view["Add pictos"].get("Anti-Burn").is_none());
        // Something else changed on the way: the check has to notice.
        let mut wrong = open(&out);
        wrong.set("/Gold", json!(9)).unwrap();
        assert!(!doc.agrees_with(&open(&wrong.to_bytes().unwrap())));
    }

    #[test]
    fn ids_are_named_once() {
        let mut seen = HashSet::new();
        for id in PICTOS.iter().map(|e| e.0).chain(WEAPONS.iter().chain(&OUTFITS).chain(&HAIR).map(|e| e.1)).chain(NAMES.iter().map(|e| e.0)) {
            assert!(seen.insert(id.to_ascii_lowercase()), "{id}");
        }
        for id in ITEMS {
            assert!(name_of(id).is_some(), "{id}");
        }
    }

    /// Research aid: SAVE_EDITOR_E33 = a folder of saves; adds everything to each. Copies go to USE_E33_OUT.
    #[test]
    #[ignore]
    fn real_files() {
        for f in std::fs::read_dir(std::env::var("SAVE_EDITOR_E33").unwrap()).unwrap() {
            let f = f.unwrap();
            let d = std::fs::read(f.path()).unwrap();
            let mut doc = open(&d);
            assert_eq!(doc.to_bytes().unwrap(), d);
            let new: Vec<String> = doc.editable.iter().map(|e| e.0).filter(|p| p.starts_with("/Add ") || p.starts_with("/Learn ")).collect();
            for p in &new {
                let v = if doc.view.pointer(p).unwrap().is_boolean() { json!(true) } else { json!(33) };
                doc.set(p, v).unwrap();
            }
            let t = std::time::Instant::now();
            let out = doc.to_bytes().unwrap();
            println!("{:?}: {} added in {:?}, {} to {} bytes", f.file_name(), new.len(), t.elapsed(), d.len(), out.len());
            let back = open(&out);
            assert!(doc.agrees_with(&back));
            assert!(GROUPS.iter().all(|g| back.view.get(g).is_none()), "{:?}", back.view.as_object().unwrap().keys());
            if let Ok(to) = std::env::var("USE_E33_OUT") {
                std::fs::write(std::path::Path::new(&to).join(f.file_name()), out).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
