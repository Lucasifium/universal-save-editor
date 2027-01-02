//! The company of a truck simulator save: garages can be bought, made bigger or sold, and
//! cities marked as visited. Works on both the text (`fmt::sii`) and the binary form
//! (`fmt::bsii`), which name everything the same.
//!
//! A garage's `status` is 0 not owned, 2 small (3 places), 3 large (5 places) or 6 tiny (1
//! place), and its `vehicles` and `drivers` lists have one entry per place, `null` when free.

use crate::i18n::tx;
use crate::tree::{child, esc, Backend, Patches};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

/// One field of a unit, as it lies in the file.
#[derive(Debug, Clone)]
pub struct Place {
    pub unit: String,
    pub field: &'static str,
    /// The value itself, or a list's count.
    pub value: (usize, usize),
    /// Where a list's first entry is or would be.
    pub first: usize,
    pub items: Vec<(usize, usize)>,
}

/// The fields this needs, by unit type.
pub const FIELDS: [(&str, &str); 5] = [("garage", "vehicles"), ("garage", "drivers"), ("garage", "status"), ("economy", "visited_cities"), ("economy", "visited_cities_count")];

/// How a form of the file finds and writes these fields.
#[derive(Debug, Clone, Copy)]
pub struct Form {
    pub places: fn(&[u8]) -> Option<Vec<Place>>,
    /// A count or status.
    pub number: fn(u32) -> Vec<u8>,
    /// Entry `i` of a list, after the last one (its bytes are given, or the count's line).
    pub entry: fn(&Place, usize, Entry, &[u8]) -> Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy)]
pub enum Entry<'a> {
    Free,
    City(&'a str),
    Visits(u32),
}

pub const GARAGES: &str = "Garages";
pub const CITIES: &str = "Cities visited";

/// (name, `status`, places)
pub const SIZES: [(&str, u32, usize); 4] = [("Not owned", 0, 0), (tx("Tiny"), 6, 1), (tx("Small"), 2, 3), (tx("Large"), 3, 5)];

fn size(name: &str) -> Option<&'static (&'static str, u32, usize)> {
    SIZES.iter().find(|s| s.0 == name)
}

#[derive(Debug, Clone)]
enum Edit {
    /// The garage's unit name.
    Garage(String),
    City(String),
}

#[derive(Debug)]
struct Company {
    inner: Arc<dyn Backend>,
    base: usize,
    edits: Vec<Edit>,
    form: Form,
}

/// The entries of a list; an empty one is only its count, 0, in the text form.
fn list(v: Option<&Value>) -> Option<&[Value]> {
    match v? {
        Value::Array(a) => Some(a),
        Value::Number(n) if n.as_u64() == Some(0) => Some(&[]),
        _ => None,
    }
}

fn unit_path(ty: &str, name: &str) -> String {
    format!("/{}", esc(&format!("{ty} : {name}")))
}

fn is_free(v: &Value) -> bool {
    v.is_null() || v == "null"
}

/// Adds the sections and wraps the backend, when the save has a company to edit.
pub fn wrap(view: &mut Map<String, Value>, editable: &mut HashMap<String, usize>, inner: Box<dyn Backend>, base: usize, raw: &[u8], form: Form) -> Box<dyn Backend> {
    let Some(places) = (form.places)(raw) else { return inner };
    let mut have: HashMap<(&str, &str), (&Place, usize)> = HashMap::new();
    for p in &places {
        have.entry((&p.unit, p.field)).or_insert((p, 0)).1 += 1;
    }
    // Only units that are in the file once, with every field.
    let one = |unit: &str, field: &str| have.get(&(unit, field)).filter(|p| p.1 == 1).map(|p| p.0);
    let mut edits = vec![];
    let mut garages = Map::new();
    let mut cities: Vec<String> = vec![];
    for (key, unit) in view.iter() {
        let Some((ty, name)) = key.split_once(" : ") else { continue };
        let city = name.rsplit('.').next().unwrap_or(name);
        if ty == "company" || ty == "garage" {
            cities.push(city.into());
        }
        if ty != "garage" || ["vehicles", "drivers", "status"].iter().any(|&f| one(name, f).is_none()) {
            continue;
        }
        let Some(s) = unit.get("status").and_then(Value::as_u64).and_then(|s| SIZES.iter().find(|x| u64::from(x.1) == s)) else { continue };
        let full = |f: &str| list(unit.get(f)).is_some_and(|l| l.len() == s.2);
        if !full("vehicles") || !full("drivers") || garages.contains_key(city) {
            continue;
        }
        garages.insert(city.into(), s.0.into());
        editable.remove(&format!("{}/status", unit_path(ty, name)));
        editable.insert(child(&format!("/{GARAGES}"), city), base + edits.len());
        edits.push(Edit::Garage(name.into()));
    }
    let economy = view.get("economy").cloned().unwrap_or_default();
    let (seen, counts) = (list(economy.get("visited_cities")), list(economy.get("visited_cities_count")));
    let mut visited = Map::new();
    if let (Some(seen), Some(counts), 1) = (seen, counts, places.iter().filter(|p| p.field == "visited_cities").count()) {
        cities.sort();
        cities.dedup();
        if seen.len() == counts.len() && !cities.is_empty() {
            for c in cities {
                let been = seen.iter().any(|v| v == c.as_str());
                if !been {
                    editable.insert(child(&format!("/{CITIES}"), &c), base + edits.len());
                    edits.push(Edit::City(c.clone()));
                }
                visited.insert(c, been.into());
            }
            editable.retain(|p, _| !p.starts_with("/economy/visited_cities"));
        }
    }
    if edits.is_empty() || view.contains_key(GARAGES) || view.contains_key(CITIES) {
        return inner;
    }
    if !garages.is_empty() {
        view.insert(GARAGES.into(), garages.into());
    }
    if !visited.is_empty() {
        view.insert(CITIES.into(), visited.into());
    }
    Box::new(Company { inner: Arc::from(inner), base, edits, form })
}

/// The list `now` with room for `places`, or `None` when someone or something is in the way.
fn resized(now: &[Value], places: usize) -> Option<Vec<Value>> {
    if !now.iter().skip(places).all(is_free) {
        return None;
    }
    let mut out: Vec<Value> = now.iter().take(places).cloned().collect();
    out.resize(places, "null".into());
    Some(out)
}

impl Company {
    fn edit(&self, leaf: usize) -> Option<&Edit> {
        self.edits.get(leaf.checked_sub(self.base)?)
    }

    fn rewrite(&self, raw: &[u8], changes: &[(&Edit, &Value)]) -> Result<Vec<u8>, String> {
        let places = (self.form.places)(raw).ok_or(problem!(Reread, "the save can't be read back"))?;
        let find = |unit: &str, field: &str| places.iter().find(|p| p.unit == unit && p.field == field).ok_or(problem!(Missing, "a field is missing"));
        let mut patches = Patches::default();
        let mut extend = |p: &Place, new: usize, what: &mut dyn FnMut(usize) -> Option<Vec<u8>>| -> Result<(), String> {
            let had = p.items.len();
            let total = u32::try_from(new).map_err(|_| "too many entries")?;
            patches.add(p.value.0, p.value.1, (self.form.number)(total));
            if new < had {
                patches.add(p.items[new].0, p.items[had - 1].1, vec![]);
            } else {
                let mut out = vec![];
                for i in had..new {
                    out.extend(what(i).ok_or(problem!(CantAdd, "this list can't take another entry"))?);
                }
                let at = p.items.last().map_or(p.first, |i| i.1);
                patches.add(at, at, out);
            }
            Ok(())
        };
        let mut status = vec![];
        let mut cities = vec![];
        for (edit, v) in changes {
            match edit {
                Edit::Garage(unit) => {
                    let s = v.as_str().and_then(size).ok_or(problem!(Layout, "unknown garage size"))?;
                    for field in ["vehicles", "drivers"] {
                        let p = find(unit, field)?;
                        extend(p, s.2, &mut |i| (self.form.entry)(p, i, Entry::Free, raw))?;
                    }
                    status.push((find(unit, "status")?.value, s.1));
                }
                Edit::City(c) if **v == true => cities.push(c.as_str()),
                Edit::City(_) => {}
            }
        }
        if !cities.is_empty() {
            for field in ["visited_cities", "visited_cities_count"] {
                let p = places.iter().find(|p| p.field == field).ok_or(problem!(Missing, "a field is missing"))?;
                let had = p.items.len();
                extend(p, had + cities.len(), &mut |i| {
                    let e = if field == "visited_cities" { Entry::City(cities[i - had]) } else { Entry::Visits(1) };
                    (self.form.entry)(p, i, e, raw)
                })?;
            }
        }
        for (at, s) in status {
            patches.add(at.0, at.1, (self.form.number)(s));
        }
        patches.apply(raw)
    }
}

/// The view without the added sections, with every list of the company as a list, and with
/// the changes in it.
fn settled(view: &Value, changes: &[(&Edit, &Value)]) -> Value {
    let mut out = view.clone();
    let Some(root) = out.as_object_mut() else { return out };
    root.remove(GARAGES);
    root.remove(CITIES);
    let lists = |u: &mut Map<String, Value>, fields: [&str; 2]| {
        for f in fields {
            let l = list(u.get(f)).map(<[Value]>::to_vec);
            if let (Some(l), Some(v)) = (l, u.get_mut(f)) {
                *v = l.iter().map(|x| if x.is_null() { "null".into() } else { x.clone() }).collect::<Vec<Value>>().into();
            }
        }
    };
    for (key, unit) in root.iter_mut() {
        let Some(u) = unit.as_object_mut() else { continue };
        if key.starts_with("garage : ") {
            lists(u, ["vehicles", "drivers"]);
        } else if key == "economy" {
            lists(u, ["visited_cities", "visited_cities_count"]);
        }
    }
    for (edit, v) in changes {
        match edit {
            Edit::Garage(name) => {
                let (Some(s), Some(Value::Object(u))) = (v.as_str().and_then(size), root.get_mut(&format!("garage : {name}"))) else { continue };
                for f in ["vehicles", "drivers"] {
                    if let Some(l) = u.get(f).and_then(Value::as_array).and_then(|l| resized(l, s.2)) {
                        u.insert(f.into(), l.into());
                    }
                }
                u.insert("status".into(), s.1.into());
            }
            Edit::City(c) if **v == true => {
                for (f, x) in [("visited_cities", Value::from(c.as_str())), ("visited_cities_count", 1.into())] {
                    if let Some(Value::Array(l)) = root.get_mut("economy").and_then(|e| e.get_mut(f)) {
                        l.push(x);
                    }
                }
            }
            Edit::City(_) => {}
        }
    }
    out
}

impl Backend for Company {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let (own, theirs): (Vec<_>, Vec<_>) = changes.iter().cloned().partition(|(l, _)| *l >= self.base);
        let raw = self.inner.write(view, &theirs)?;
        if own.is_empty() {
            return Ok(raw);
        }
        // A later edit elsewhere can put a truck, the headquarters or a trailer in the way.
        for (l, v) in &own {
            if let Err(e) = self.check_with(*l, v, view) {
                return Err(match self.edit(*l) {
                    Some(Edit::Garage(name)) => format!("the garage in {} {e}", name.rsplit('.').next().unwrap_or(name)),
                    _ => e,
                });
            }
        }
        let own: Vec<(&Edit, &Value)> = own.iter().filter_map(|(l, v)| Some((self.edit(*l)?, v))).collect();
        self.rewrite(&raw, &own)
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        if leaf < self.base { self.inner.normalize(leaf, v) } else { v }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if leaf < self.base {
            return self.inner.check(leaf, v);
        }
        let ok = match self.edit(leaf) {
            Some(Edit::Garage(_)) => v.as_str().is_some_and(|s| size(s).is_some()),
            Some(Edit::City(_)) => v.is_boolean(),
            None => false,
        };
        if ok { Ok(()) } else { Err(problem!(PickOne).into()) }
    }
    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        self.check(leaf, v)?;
        let Some(Edit::Garage(name)) = self.edit(leaf) else { return if leaf < self.base { self.inner.check_with(leaf, v, view) } else { Ok(()) } };
        let places = v.as_str().and_then(size).map_or(0, |s| s.2);
        let unit = view.pointer(&unit_path("garage", name));
        let fits = ["vehicles", "drivers"].iter().all(|f| list(unit.and_then(|u| u.get(*f))).is_some_and(|l| resized(l, places).is_some()));
        if !fits {
            return Err("has more trucks or drivers than that size has room for; move them in the game first".into());
        }
        if places == 0 {
            let home = view.pointer("/player/hq_city").and_then(Value::as_str) == name.rsplit('.').next();
            if home {
                return Err("is your headquarters and can't be sold".into());
            }
            if list(unit.and_then(|u| u.get("trailers"))).is_none_or(|l| !l.is_empty()) {
                return Err("has trailers in it; move them in the game first".into());
            }
        }
        Ok(())
    }
    fn refuses(&self, leaf: usize, v: &Value, view: &Value) -> Option<String> {
        if leaf < self.base { self.inner.refuses(leaf, v, view) } else { None }
    }
    fn linked(&self, leaf: usize) -> usize {
        if leaf < self.base { self.inner.linked(leaf) } else { 0 }
    }
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        if leaf < self.base { self.inner.derived(leaf, view) } else { vec![] }
    }
    fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        if leaf < self.base {
            return self.inner.choices(leaf, view);
        }
        let Edit::Garage(_) = self.edit(leaf)? else { return None };
        Some(Arc::new(SIZES.iter().filter(|s| self.check_with(leaf, &s.0.into(), view).is_ok()).map(|s| s.0.to_string()).collect()))
    }
    fn reshapes(&self, leaf: usize) -> bool {
        leaf >= self.base || self.inner.reshapes(leaf)
    }
    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        let own: Vec<(&Edit, &Value)> = changes.iter().filter_map(|(l, v)| Some((self.edit(*l)?, v))).collect();
        Some(settled(view, &own) == settled(other, &[]))
    }
    fn read_only_reason(&self, view: &Value, ptr: &str) -> Option<String> {
        self.inner.read_only_reason(view, ptr)
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(Company { inner: self.inner.clone(), base: self.base, edits: self.edits.clone(), form: self.form })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::sii;
    use reader::fmt::bsii;
    use crate::tree::TreeDoc;
    use serde_json::json;

    /// The company of `bsii::sample`, as text.
    fn text() -> String {
        let garage = |city: &str, truck: &str, driver: &str, status: u32| {
            let row = |f: &str, id: &str| if id.is_empty() { format!(" {f}: 0\r\n") } else { format!(" {f}: 1\r\n {f}[0]: {id}\r\n") };
            format!("garage : garage.{city} {{\r\n{}{} trailers: 0\r\n status: {status}\r\n}}\r\n\r\n", row("vehicles", truck), row("drivers", driver))
        };
        format!(
            "SiiNunit\r\n{{\r\neconomy : _nameless.1 {{\r\n visited_cities: 2\r\n visited_cities[0]: berlin\r\n visited_cities[1]: paris\r\n visited_cities_count: 2\r\n visited_cities_count[0]: 1\r\n visited_cities_count[1]: 4\r\n adr: 3\r\n}}\r\n\r\nplayer : _nameless.3 {{\r\n hq_city: berlin\r\n}}\r\n\r\n{}{}}}\r\n",
            garage("berlin", "_nameless.10.0001", "driver.5", 6),
            garage("lyon", "", "", 0)
        )
    }

    fn check(raw: &[u8], parse: fn(&[u8]) -> TreeDoc) {
        let mut doc = parse(raw);
        let at = |d: &TreeDoc, p: &str| d.view.pointer(p).cloned();
        assert_eq!(at(&doc, "/Garages"), Some(json!({"berlin": "Tiny", "lyon": "Not owned"})));
        assert_eq!(at(&doc, "/Cities visited/lyon"), Some(json!(false)));
        assert!(!doc.editable.contains_key("/Cities visited/berlin"));
        assert!(doc.set("/Garages/berlin", json!("Not owned")).is_err(), "the headquarters");
        assert!(doc.set("/Garages/lyon", json!("Huge")).is_err());
        assert_eq!(doc.choices("/Garages/berlin").unwrap().len(), 3);
        doc.set("/Garages/lyon", json!("Large")).unwrap();
        doc.set("/Garages/lyon", json!("Not owned")).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Garages/lyon", json!("Small")).unwrap();
        doc.set("/Garages/berlin", json!("Large")).unwrap();
        doc.set("/Cities visited/lyon", json!(true)).unwrap();
        doc.set("/economy/adr", json!(63)).unwrap();
        let back = parse(&doc.to_bytes().unwrap());
        assert!(doc.agrees_with(&back));
        assert!(!doc.agrees_with(&parse(raw)));
        assert_eq!(at(&back, "/economy/visited_cities"), Some(json!(["berlin", "paris", "lyon"])));
        assert_eq!(at(&back, "/economy/visited_cities_count"), Some(json!([1, 4, 1])));
        assert_eq!(at(&back, "/economy/adr"), Some(json!(63)));
        let driver = at(&back, "/garage : garage.berlin/drivers").unwrap();
        assert_eq!(driver.as_array().unwrap().len(), 5);
        assert!(!is_free(&driver[0]) && driver.as_array().unwrap()[1..].iter().all(is_free));
        assert_eq!(at(&back, "/garage : garage.lyon/status"), Some(json!(2)));
        // Back to where it was: the same bytes, but for the visited city and the skill.
        let mut again = back;
        again.set("/Garages/lyon", json!("Not owned")).unwrap();
        again.set("/Garages/berlin", json!("Tiny")).unwrap();
        let end = parse(&again.to_bytes().unwrap());
        assert_eq!(end.view.pointer("/Garages"), doc_garages(raw, parse).as_ref());
        assert_eq!(at(&end, "/garage : garage.berlin"), at(&parse(raw), "/garage : garage.berlin"));
    }

    #[test]
    fn later_edits_cannot_contradict_a_garage() {
        let open = || sii::parse(&text()).unwrap();
        let mut doc = open();
        doc.set("/Garages/lyon", json!("Tiny")).unwrap();
        let mut doc = sii::parse(std::str::from_utf8(&doc.to_bytes().unwrap()).unwrap()).unwrap();
        doc.set("/Garages/lyon", json!("Not owned")).unwrap();
        doc.set("/player/hq_city", json!("lyon")).unwrap();
        assert!(doc.to_bytes().unwrap_err().contains("headquarters"));
        // Words and numbers without quotes keep their shape.
        let mut doc = open();
        for bad in [json!("San Francisco"), json!(""), json!("a\"b")] {
            assert!(doc.set("/player/hq_city", bad).is_err());
        }
        assert!(doc.set("/economy/adr", json!(4_294_967_296_u64)).is_err());
        assert!(doc.set("/economy/adr", json!("many")).is_err());
    }

    fn doc_garages(raw: &[u8], parse: fn(&[u8]) -> TreeDoc) -> Option<Value> {
        parse(raw).view.pointer("/Garages").cloned()
    }

    #[test]
    fn garages_and_cities_in_both_forms() {
        check(text().as_bytes(), |d| sii::parse(std::str::from_utf8(d).unwrap()).unwrap());
        check(&bsii::sample(), |d| bsii::parse(d).unwrap());
    }

    /// Lists that aren't written the usual way leave the save as it is, without the sections.
    #[test]
    fn an_odd_list_turns_the_sections_off() {
        for (from, to) in [("visited_cities: 2", "visited_cities: 3"), ("drivers[0]", "drivers[1]"), ("status: 6", "status: x")] {
            let doc = sii::parse(&text().replace(from, to)).unwrap();
            assert!(doc.view.get(GARAGES).is_none(), "{to}");
        }
        // One garage with an unknown size is left out.
        let doc = sii::parse(&text().replace("status: 6", "status: 5")).unwrap();
        assert_eq!(doc.view.get(GARAGES), Some(&json!({"lyon": "Not owned"})));
    }

    #[test]
    #[ignore]
    fn real_truck_companies() {
        for path in std::env::var("TRUCK_SAVES").expect("set TRUCK_SAVES").split('|').filter(|s| !s.is_empty()) {
            let raw = std::fs::read(path).unwrap();
            let dec = crate::formats::decode(&raw);
            let crate::formats::Content::Tree(t) = &dec.content else { panic!("{path}: not a tree") };
            let mut doc = (**t).clone();
            let open: Vec<String> = doc.editable.keys().filter(|k| k.starts_with("/Garages/") || k.starts_with("/Cities visited/")).map(|k| k.to_string()).collect();
            for p in &open {
                let v = if p.starts_with("/Garages/") { json!("Large") } else { json!(true) };
                doc.set(p, v).unwrap();
            }
            let out = crate::formats::encode(&dec.layers, &crate::formats::Content::Tree(Box::new(doc.clone()))).unwrap();
            let crate::formats::Content::Tree(back) = crate::formats::decode(&out).content else { panic!("{path}: written as something else") };
            assert!(doc.agrees_with(&back), "{path}");
            println!("{path}: {} changes, {} -> {} bytes", open.len(), raw.len(), out.len());
            if let Ok(dir) = std::env::var("TRUCK_OUT") {
                std::fs::write(std::path::Path::new(&dir).join(format!("{}.sii", raw.len())), &out).unwrap();
            }
        }
    }
}
