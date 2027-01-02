//! Starbound "versioned JSON" files (`SBVJ01`): characters (`<uuid>.player`), their
//! metadata and other single-object stores.
//!
//! The file is `SBVJ01`, a name (`PlayerEntity`, `PlayerMetadata`…: a varint length then
//! UTF-8), a flag byte and, when it's set, a big-endian i32 version, then one value in the
//! game's binary JSON ("SBON"): a type byte, 1 null, 2 big-endian f64, 3 bool byte,
//! 4 zigzag varint, 5 string, 6 list (varint count, values), 7 map (varint count, key
//! string and value each). Varints are big-endian groups of 7 bits, high bit = more.
//!
//! Lists and maps are prefixed by their item count, never by a byte size, so a value can
//! be rewritten on its own even when its new encoding is longer or shorter: each edited
//! scalar is re-encoded in place and every other byte is kept.
//!
//! Format facts from blixt/py-starbound (MIT).

use crate::tree::{child, int_in, num, unique_key, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub mod extras;

pub const MAGIC: &[u8] = b"SBVJ01";
pub const KIND_PLAYER: &str = "Starbound character";

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ty {
    Float,
    Bool,
    Int,
    Text,
}

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    ty: Ty,
    /// The smallest and largest whole number the game keeps here, when it is known.
    range: Option<(i64, i64)>,
}

/// Where a list or map lies: the byte after its type, its first entry, its end, and how many
/// entries it has.
#[derive(Clone, Copy, Debug)]
struct Span {
    count: usize,
    first: usize,
    end: usize,
    n: u64,
}

#[derive(Clone, Debug)]
struct SbBackend {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
    /// What the screen can add: leaves numbered from `leaves.len()`.
    added: extras::Added,
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    let mut tmp = vec![(v & 0x7f) as u8];
    v >>= 7;
    while v != 0 {
        tmp.push(0x80 | (v & 0x7f) as u8);
        v >>= 7;
    }
    tmp.reverse();
    out.extend_from_slice(&tmp);
}

fn zigzag(n: i64) -> u64 {
    if n >= 0 {
        (n as u64) << 1
    } else {
        (((-(n + 1)) as u64) << 1) | 1
    }
}

/// The bytes of one scalar (type byte included).
fn encode(ty: Ty, v: &Value) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    match ty {
        Ty::Float => {
            let f = v.as_f64().ok_or(problem!(Number))?;
            if !f.is_finite() {
                return Err(problem!(Number).into());
            }
            out.push(2);
            out.extend_from_slice(&f.to_be_bytes());
        }
        Ty::Bool => {
            out.push(3);
            out.push(u8::from(v.as_bool().ok_or(problem!(OnOff))?));
        }
        Ty::Int => {
            let n = int_in(v, i64::MIN as i128, i64::MAX as i128, "this number")? as i64;
            out.push(4);
            put_varint(&mut out, zigzag(n));
        }
        Ty::Text => {
            let s = v.as_str().ok_or(problem!(Text))?;
            out.push(5);
            put_varint(&mut out, s.len() as u64);
            out.extend_from_slice(s.as_bytes());
        }
    }
    Ok(out)
}

impl Backend for SbBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.clone());
        }
        let mut p = Patches::default();
        let mut more = vec![];
        for (id, v) in changes {
            match self.leaves.get(*id) {
                Some(l) => p.add(l.start, l.end, encode(l.ty, v)?),
                None => more.push((*id - self.leaves.len(), v)),
            }
        }
        self.added.write(&more, &mut p, &self.raw)?;
        p.apply(&self.raw)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Some(l) = self.leaves.get(leaf) else { return self.added.check(leaf - self.leaves.len(), v) };
        if let Some((lo, hi)) = l.range {
            int_in(v, lo.into(), hi.into(), "this number")?;
        }
        encode(l.ty, v).map(|_| ())
    }

    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        self.check(leaf, v)?;
        leaf.checked_sub(self.leaves.len()).map_or(Ok(()), |l| self.added.check_with(l, v, view))
    }

    fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        self.added.choices(leaf.checked_sub(self.leaves.len())?, view)
    }

    fn reshapes(&self, leaf: usize) -> bool {
        leaf >= self.leaves.len()
    }

    fn agrees(&self, view: &Value, _changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        Some(extras::applied(view) == extras::without(other))
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

struct Rd<'a> {
    d: &'a [u8],
    p: usize,
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
    /// Empty bag slots, by pointer.
    empty: HashMap<String, usize>,
    /// The lists and the map that can take more entries, by pointer.
    lists: HashMap<String, Span>,
}

impl Rd<'_> {
    fn byte(&mut self) -> Result<u8, String> {
        let b = *self.d.get(self.p).ok_or(problem!(CutOff))?;
        self.p += 1;
        Ok(b)
    }

    fn varint(&mut self) -> Result<u64, String> {
        let mut v: u64 = 0;
        for _ in 0..10 {
            let b = self.byte()?;
            if v >> 57 != 0 {
                return Err(problem!(OutOfRange).into());
            }
            v = (v << 7) | u64::from(b & 0x7f);
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(problem!(OutOfRange).into())
    }

    fn text(&mut self) -> Result<String, String> {
        let n = self.varint()? as usize;
        let end = self.p.checked_add(n).filter(|&e| e <= self.d.len()).ok_or(problem!(CutOff, "text runs past the end"))?;
        let s = std::str::from_utf8(&self.d[self.p..end]).map_err(|_| problem!(Encoding, "text isn't UTF-8"))?.to_string();
        self.p = end;
        Ok(s)
    }

    fn leaf(&mut self, ptr: &str, start: usize, ty: Ty, v: Value) -> Value {
        self.editable.insert(ptr.to_string(), self.leaves.len());
        self.leaves.push(Leaf { start, end: self.p, ty, range: None });
        v
    }

    fn value(&mut self, ptr: &str, depth: usize) -> Result<Value, String> {
        if depth > 256 {
            return Err(problem!(Layout, "nested too deeply").into());
        }
        let start = self.p;
        Ok(match self.byte()? {
            1 => {
                if ptr.starts_with(extras::BAGS) {
                    self.empty.insert(ptr.to_string(), start);
                }
                Value::Null
            }
            2 => {
                let b: [u8; 8] = self.d.get(self.p..self.p + 8).ok_or(problem!(CutOff))?.try_into().unwrap();
                self.p += 8;
                let f = f64::from_be_bytes(b);
                if f.is_finite() {
                    self.leaf(ptr, start, Ty::Float, num(f))
                } else {
                    Value::String(f.to_string())
                }
            }
            3 => {
                let b = self.byte()? != 0;
                self.leaf(ptr, start, Ty::Bool, Value::Bool(b))
            }
            4 => {
                let z = self.varint()?;
                let n = if z & 1 == 1 { -((z >> 1) as i64) - 1 } else { (z >> 1) as i64 };
                self.leaf(ptr, start, Ty::Int, Value::from(n))
            }
            5 => {
                let s = self.text()?;
                self.leaf(ptr, start, Ty::Text, Value::String(s))
            }
            6 => {
                let n = self.varint()?;
                if n as usize > self.d.len() - self.p {
                    return Err(problem!(CutOff, "list longer than the file").into());
                }
                let first = self.p;
                let mut out = Vec::new();
                for i in 0..n {
                    out.push(self.value(&format!("{ptr}/{i}"), depth + 1)?);
                }
                if extras::LISTS.contains(&ptr) {
                    self.lists.insert(ptr.to_string(), Span { count: start + 1, first, end: self.p, n });
                }
                Value::Array(out)
            }
            7 => {
                let n = self.varint()?;
                if n as usize > self.d.len() - self.p {
                    return Err(problem!(CutOff, "map longer than the file").into());
                }
                let first = self.p;
                let mut out = Map::new();
                for _ in 0..n {
                    let k = self.text()?;
                    let key = unique_key(&out, &k);
                    let v = self.value(&child(ptr, &key), depth + 1)?;
                    out.insert(key, v);
                }
                if ptr == extras::WORN {
                    self.lists.insert(ptr.to_string(), Span { count: start + 1, first, end: self.p, n });
                }
                Value::Object(out)
            }
            t => return Err(problem!(Layout, fmt "unknown value type {t} at byte {start}")),
        })
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Starbound file").into());
    }
    let mut r = Rd { d, p: MAGIC.len(), leaves: vec![], editable: HashMap::new(), empty: HashMap::new(), lists: HashMap::new() };
    let name = r.text()?;
    let version = if r.byte()? != 0 {
        let b: [u8; 4] = d.get(r.p..r.p + 4).ok_or(problem!(CutOff))?.try_into().unwrap();
        r.p += 4;
        Some(i32::from_be_bytes(b))
    } else {
        None
    };
    let mut view = r.value("", 0)?;
    if r.p != d.len() {
        return Err(problem!(Damaged, "data after the end of the value").into());
    }
    let kind = match name.as_str() {
        "PlayerEntity" => KIND_PLAYER.to_string(),
        n => format!("Starbound {n}"),
    };
    let mut added = extras::Added::default();
    if name == "PlayerEntity" && version.is_some_and(|v| (30..=31).contains(&v)) && extras::plain(&view) {
        extras::limits(&view, &r.editable, &mut r.leaves);
        added = extras::Added::new(&mut view, &r.empty, &r.lists, &mut r.editable, r.leaves.len());
    }
    let mut doc = TreeDoc::new(view, r.editable, kind, Box::new(SbBackend { raw: d.to_vec(), leaves: r.leaves, added }));
    if name == "PlayerEntity" && version.is_some_and(|v| v < 20) {
        doc = doc.with_note(crate::i18n::tx("This character comes from an early-access version of Starbound (before 1.0); the game converts it when it loads, and the screen shows only what that older layout has."));
    }
    Ok(doc)
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    use super::*;

    /// A small synthetic file: SBVJ01, a name, a version and an SBON map.
    pub fn sample() -> Vec<u8> {
        fn s(out: &mut Vec<u8>, t: &str) {
            put_varint(out, t.len() as u64);
            out.extend_from_slice(t.as_bytes());
        }
        fn int(out: &mut Vec<u8>, n: i64) {
            out.push(4);
            put_varint(out, zigzag(n));
        }
        fn item(out: &mut Vec<u8>, name: &str, count: i64) {
            out.push(7);
            put_varint(out, 3);
            s(out, "id");
            out.push(5);
            s(out, "Item");
            s(out, "version");
            int(out, 8);
            s(out, "content");
            out.push(7);
            put_varint(out, 3);
            s(out, "parameters");
            out.extend_from_slice(&[7, 0]);
            s(out, "name");
            out.push(5);
            s(out, name);
            s(out, "count");
            int(out, count);
        }
        let mut d = MAGIC.to_vec();
        s(&mut d, "PlayerEntity");
        d.push(1);
        d.extend_from_slice(&31i32.to_be_bytes());
        d.push(7);
        put_varint(&mut d, 7);
        s(&mut d, "uuid");
        d.push(5);
        s(&mut d, "0123456789abcdef0123456789abcdef");
        s(&mut d, "identity");
        d.push(7);
        put_varint(&mut d, 2);
        s(&mut d, "name");
        d.push(5);
        s(&mut d, "Nova");
        s(&mut d, "species");
        d.push(5);
        s(&mut d, "human");
        s(&mut d, "inventory");
        d.push(7);
        put_varint(&mut d, 2);
        s(&mut d, "currencies");
        d.push(7);
        put_varint(&mut d, 2);
        s(&mut d, "money");
        int(&mut d, 60);
        s(&mut d, "essence");
        int(&mut d, -3);
        s(&mut d, "itemBags");
        d.push(7);
        put_varint(&mut d, 5);
        s(&mut d, "mainBag");
        d.push(6);
        put_varint(&mut d, 3);
        item(&mut d, "coalore", 12);
        d.push(1);
        item(&mut d, "torch", 40);
        for (bag, name, count) in [("materialBag", "dirtmaterial", 700), ("objectBag", "campfire", 2), ("reagentBag", "ironbar", 30), ("foodBag", "cannedfood", 1)] {
            s(&mut d, bag);
            d.push(6);
            put_varint(&mut d, 6);
            item(&mut d, name, count);
            d.extend_from_slice(&[1; 5]);
        }
        s(&mut d, "techs");
        d.push(7);
        put_varint(&mut d, 3);
        for (list, names) in [("availableTechs", vec!["dash", "distortionsphere", "airdash"]), ("enabledTechs", vec!["dash"])] {
            s(&mut d, list);
            d.push(6);
            put_varint(&mut d, names.len() as u64);
            for n in names {
                d.push(5);
                s(&mut d, n);
            }
        }
        s(&mut d, "equippedTechs");
        d.push(7);
        put_varint(&mut d, 1);
        s(&mut d, "Body");
        d.push(5);
        s(&mut d, "dash");
        s(&mut d, "blueprints");
        d.push(7);
        put_varint(&mut d, 1);
        s(&mut d, "knownBlueprints");
        d.push(6);
        put_varint(&mut d, 1);
        d.push(7);
        put_varint(&mut d, 2);
        s(&mut d, "name");
        d.push(5);
        s(&mut d, "campfire");
        s(&mut d, "count");
        int(&mut d, 1);
        s(&mut d, "statusController");
        d.push(7);
        put_varint(&mut d, 1);
        s(&mut d, "resourceValues");
        d.push(7);
        put_varint(&mut d, 2);
        s(&mut d, "health");
        d.push(2);
        d.extend_from_slice(&100.0f64.to_be_bytes());
        s(&mut d, "food");
        d.push(2);
        d.extend_from_slice(&52.5f64.to_be_bytes());
        s(&mut d, "log");
        d.push(7);
        put_varint(&mut d, 1);
        s(&mut d, "introComplete");
        d.extend_from_slice(&[3, 1]);
        d
    }

    #[test]
    fn synthetic_character() {
        let raw = sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND_PLAYER);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert_eq!(doc.view.pointer("/inventory/currencies/essence").unwrap(), -3);
        assert_eq!(doc.view.pointer("/inventory/itemBags/mainBag/2/content/name").unwrap(), "torch");
        assert_eq!(doc.view.pointer("/statusController/resourceValues/food").unwrap().as_f64(), Some(52.5));
        // 60 is one varint byte; 1,000,000 takes three: the file grows and the rest stays put.
        doc.set("/inventory/currencies/money", Value::from(1_000_000)).unwrap();
        doc.set("/inventory/itemBags/mainBag/0/content/count", Value::from(999)).unwrap();
        doc.set("/statusController/resourceValues/health", Value::from(77.25)).unwrap();
        doc.set("/identity/name", Value::from("Nova Prime")).unwrap();
        doc.set("/log/introComplete", Value::Bool(false)).unwrap();
        assert!(doc.set("/inventory/currencies/money", Value::from("lots")).is_err());
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/inventory/currencies/money").unwrap(), 1_000_000);
        assert_eq!(back.view.pointer("/inventory/itemBags/mainBag/0/content/count").unwrap(), 999);
        assert_eq!(back.view.pointer("/statusController/resourceValues/health").unwrap().as_f64(), Some(77.25));
        assert_eq!(back.view.pointer("/identity/name").unwrap(), "Nova Prime");
        assert_eq!(back.view.pointer("/log/introComplete").unwrap(), false);
        assert_eq!(back.view.pointer("/inventory/currencies/essence").unwrap(), -3);
        assert_eq!(back.view.pointer("/inventory/itemBags/mainBag/2/content/count").unwrap(), 40);
        assert!(parse(&raw[..raw.len() - 1]).is_err());
        assert!(parse(b"SBVJ01\x01x\x00\x09").is_err());
    }

    /// Every kind of addition at once, and what the file reads back as.
    fn add_everything(doc: &mut TreeDoc) {
        for (bag, name) in [("reagentBag", "Titanium Bar"), ("foodBag", "Bottled Water"), ("objectBag", "Campfire"), ("mainBag", "Grappling Hook")] {
            let section = format!("/{}/{bag}", extras::NEW_ITEMS);
            let Some(slot) = doc.view.pointer(&section).and_then(Value::as_object).and_then(|m| m.keys().next().cloned()) else { continue };
            let ptr = format!("{section}/{slot}");
            assert!(doc.set(&ptr, "No such thing".into()).is_err());
            doc.set(&ptr, name.into()).unwrap();
        }
        for (_, _, name) in extras::TECH_LIST {
            let ptr = format!("/{}/{name}", extras::TECHS);
            if doc.editable.contains_key(&ptr) {
                doc.set(&ptr, true.into()).unwrap();
            }
        }
        for (place, name) in [("Head", "Sonic Sphere"), ("Body", "None"), ("Legs", "Wall Jump")] {
            doc.set(&format!("/{}/{place}", extras::WEARING), name.into()).unwrap();
        }
        let section = format!("/{}", extras::RECIPES);
        let groups = doc.view.pointer(&section).and_then(Value::as_object).unwrap().clone();
        for (g, rows) in &groups {
            for (n, on) in rows.as_object().unwrap() {
                if on == false {
                    doc.set(&child(&child(&section, g), n), true.into()).unwrap();
                }
            }
        }
    }

    #[test]
    fn items_techs_and_recipes_can_be_added() {
        let raw = sample();
        let mut doc = parse(&raw).unwrap();
        let head = format!("/{}/Head", extras::WEARING);
        assert!(doc.set(&head, "Aqua Sphere".into()).is_err(), "not learned yet");
        assert!(doc.set("/inventory/itemBags/reagentBag/0/content/count", 1001.into()).is_err());
        assert!(doc.set("/inventory/itemBags/foodBag/0/content/count", 2.into()).is_err());
        assert!(doc.set("/inventory/currencies/money", 10_000_000.into()).is_err());
        assert!(doc.editable.iter().all(|(p, _)| !p.starts_with("/techs/") && !p.starts_with("/blueprints/knownBlueprints/")));
        let one = format!("/{}/mainBag/2", extras::NEW_ITEMS);
        doc.set(&one, "Grappling Hook".into()).unwrap();
        doc.set(&one, "Empty".into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        add_everything(&mut doc);
        assert!(doc.set(&format!("/{}/Sonic Sphere", extras::TECHS), false.into()).is_err(), "in use");
        doc.set("/inventory/itemBags/reagentBag/0/content/count", 1000.into()).unwrap();
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert!(doc.agrees_with(&back));
        assert_eq!(back.view.pointer("/inventory/itemBags/reagentBag/1/content").unwrap(), &serde_json::json!({"name": "titaniumbar", "count": 1000, "parameters": {}}));
        assert_eq!(back.view.pointer("/inventory/itemBags/mainBag/1/content/count").unwrap(), 1);
        assert_eq!(back.view.pointer("/techs/equippedTechs").unwrap(), &serde_json::json!({"Head": "sonicsphere", "Legs": "walljump"}));
        assert_eq!(back.view.pointer("/techs/enabledTechs").and_then(Value::as_array).unwrap().len(), 12);
        assert_eq!(back.view.pointer("/techs/availableTechs").and_then(Value::as_array).unwrap().len(), 12);
        assert_eq!(back.view.pointer("/blueprints/knownBlueprints").and_then(Value::as_array).unwrap().len(), 1210);
        assert!(back.editable.iter().all(|(p, _)| !p.starts_with("/Recipes/")));
        assert!(!doc.agrees_with(&parse(&raw).unwrap()));
    }

    /// Characters of modded games are left as they were: other bags, stacks and techs.
    #[test]
    fn a_bag_the_game_does_not_have_turns_the_additions_off() {
        let raw = sample();
        let at = crate::fmt::find_bytes(&raw, b"foodBag").unwrap();
        let mut modded = raw.clone();
        modded[at..at + 7].copy_from_slice(b"farmBag");
        let mut doc = parse(&modded).unwrap();
        assert!(doc.view.get(extras::NEW_ITEMS).is_none() && doc.view.get(extras::RECIPES).is_none());
        doc.set("/inventory/itemBags/reagentBag/0/content/count", 9999.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn the_item_list_is_sound() {
        let mut ids = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        for l in packed_text!("fmt/data/starbound_items.tsv").lines() {
            let c: Vec<&str> = l.split('\t').collect();
            assert!(c.len() == 6 && ids.insert(c[0]) && names.insert(c[1]) && c[3].parse::<i64>().is_ok_and(|n| n > 0), "{l}");
            assert_eq!(extras::item(c[0]).unwrap().name, c[1]);
        }
        assert!(ids.len() > 4000 && !names.contains("Empty"));
    }

    #[test]
    #[ignore]
    fn real_starbound_files() {
        let list = std::env::var("STARBOUND_SAVES").expect("set STARBOUND_SAVES");
        for path in list.split('|').filter(|s| !s.is_empty()) {
            let raw = std::fs::read(path).unwrap();
            let dec = crate::formats::decode(&raw);
            let crate::formats::Content::Tree(t) = &dec.content else { panic!("{path}: not a tree") };
            assert!(t.kind_name.starts_with("Starbound"), "{path}: {}", t.kind_name);
            assert_eq!(crate::formats::encode(&dec.layers, &dec.content).unwrap(), raw, "{path}: unchanged differs");
            if t.kind_name != KIND_PLAYER {
                continue;
            }
            let mut doc = (**t).clone();
            let money = ["/inventory/currencies/money", "/inventory/money"].into_iter().find(|p| doc.view.pointer(p).is_some()).unwrap();
            let n = doc.view.pointer(money).and_then(Value::as_i64).unwrap();
            if doc.view.get(extras::RECIPES).is_some() {
                let mut all = doc.clone();
                add_everything(&mut all);
                let out = all.to_bytes().unwrap();
                assert!(all.agrees_with(&parse(&out).unwrap()), "{path}");
                if let Ok(dir) = std::env::var("STARBOUND_OUT") {
                    let name = std::path::Path::new(path).file_name().unwrap();
                    std::fs::write(std::path::Path::new(&dir).join(name), out).unwrap();
                }
            }
            // Past 2^20 so the varint gets longer.
            doc.set(money, Value::from(n + 5_000_000)).unwrap();
            let health = "/statusController/resourceValues/health";
            let had_health = doc.view.pointer(health).is_some();
            if had_health {
                doc.set(health, Value::from(1234.5)).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            let back = parse(&out).unwrap();
            assert_eq!(back.view.pointer(money).and_then(Value::as_i64), Some(n + 5_000_000), "{path}");
            if had_health {
                assert_eq!(back.view.pointer(health).and_then(Value::as_f64), Some(1234.5), "{path}");
            }
            let mut a = t.view.clone();
            let mut b = back.view.clone();
            *a.pointer_mut(money).unwrap() = Value::Null;
            *b.pointer_mut(money).unwrap() = Value::Null;
            if had_health {
                *a.pointer_mut(health).unwrap() = Value::Null;
                *b.pointer_mut(health).unwrap() = Value::Null;
            }
            assert!(a == b, "{path}: other values changed");
            println!("{path}: ok ({} values, {} bytes -> {})", t.editable.len(), raw.len(), out.len());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
