//! OpenXcom / OpenXcom Extended saves (`.sav`): YAML text in two documents, a header
//! (`name: SaveGame`, `version`, `engine`, `time`, `mods`) and the game data after a `---` line.
//!
//! The game's data is shown with two changes to make it easy to edit, undone on saving: `funds`
//! (one entry per month, the last is the money you have now) becomes `Current` and
//! `Earlier months`, and every base's soldiers are gathered into one `Soldiers` list (each with
//! the name of its base). Saving writes the header back unchanged and rebuilds the data
//! document, so comments and spacing in it are not kept.
//!
//! The layout (funds, soldier stats, base stores) is the game's own and is documented by the
//! OpenXcom project (GPL-3.0) and by aaronjacobs-chelt/openxcom-save-editor (MIT); see
//! THIRD_PARTY_NOTICES.md.

use crate::tree::{Backend, Rules, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const KIND: &str = "OpenXcom save";

pub fn looks(text: &str) -> bool {
    let t = text.trim_start_matches('\u{feff}');
    t.starts_with("name: SaveGame") && t.contains("\n---\n") && t.contains("\nfunds:") && t.contains("\nbases:")
}

#[derive(Clone, Debug)]
struct Backing {
    header: String,
    raw: Vec<u8>,
    /// The values that say which base a soldier is in.
    bases: HashSet<usize>,
}

impl Backend for Backing {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.clone());
        }
        let data = restore(view)?;
        let body = serde_yaml::to_string(&super::yaml::to_yaml(&data)).map_err(|e| e.to_string())?;
        Ok(format!("{}---\n{}", self.header, body).into_bytes())
    }

    fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        self.bases.contains(&leaf).then(|| Arc::new(labels(view)))
    }

    fn sums_up(&self) -> bool {
        true
    }

    /// The list of soldiers goes by base, so one who moved is in another place when read back.
    fn agrees(&self, view: &Value, _changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        Some(restore(view).is_ok_and(|data| crate::formats::same_json(&present(data), other)))
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn base_name(b: &Value) -> String {
    match b.get("name") {
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
        None => String::new(),
    }
}

/// What each base is called in the list of soldiers: its name, with a number behind it when an
/// earlier base has the same one.
fn labels(data: &Value) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for name in data.get("bases").and_then(Value::as_array).into_iter().flatten().map(base_name) {
        let label = std::iter::once(name.clone()).chain((2..).map(|n| format!("{name} ({n})"))).find(|l| !out.contains(l));
        out.extend(label);
    }
    out
}

/// Soldiers follow their base when it gets another name, and are always in one that exists.
#[derive(Debug)]
struct Homes;

fn renamed(ptr: &str) -> Option<usize> {
    ptr.strip_prefix("/bases/")?.strip_suffix("/name")?.parse().ok()
}

impl Rules for Homes {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let Some(base) = renamed(ptr) else { return vec![] };
        let labels = labels(view);
        let (Some(new), Some(Value::Array(soldiers))) = (labels.get(base), view.get("Soldiers")) else { return vec![] };
        let lost = |s: &Value| s.get("base").and_then(Value::as_str).is_some_and(|b| !labels.iter().any(|l| l == b));
        soldiers.iter().enumerate().filter(|(_, s)| lost(s)).map(|(i, _)| (format!("/Soldiers/{i}/base"), new.clone().into())).collect()
    }

    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        // A name of only digits is read as a number.
        let new = v.as_str().map_or_else(|| v.to_string(), str::to_string);
        let is_base = labels(view).contains(&new);
        if ptr.starts_with("/Soldiers/") && ptr.ends_with("/base") && ptr.matches('/').count() == 3 {
            return if is_base { Ok(()) } else { Err("pick one from the list".into()) };
        }
        let Some(base) = renamed(ptr) else { return Ok(()) };
        let names: Vec<String> = view["bases"].as_array().into_iter().flatten().map(base_name).collect();
        let shared = names.iter().enumerate().any(|(i, n)| i != base && names.get(base) == Some(n));
        if shared || is_base && names.get(base) != Some(&new) {
            return Err("another base has this name".into());
        }
        Ok(())
    }
}

/// The data document as shown: `Current` funds and one flat list of soldiers.
fn present(mut data: Value) -> Value {
    let Some(root) = data.as_object_mut() else { return data };
    if let Some(Value::Array(f)) = root.get("funds").cloned() {
        if let Some((last, rest)) = f.split_last() {
            let mut m = Map::new();
            m.insert("Current".into(), last.clone());
            m.insert("Earlier months".into(), Value::Array(rest.to_vec()));
            root.insert("funds".into(), Value::Object(m));
        }
    }
    let names = labels(&Value::Object(root.clone()));
    let mut flat = Vec::new();
    if let Some(Value::Array(bases)) = root.get_mut("bases") {
        for (b, name) in bases.iter_mut().zip(names) {
            if let Some(Value::Array(s)) = b.as_object_mut().and_then(|o| o.remove("soldiers")) {
                for mut sol in s {
                    if let Some(o) = sol.as_object_mut() {
                        o.insert("base".into(), Value::String(name.clone()));
                    }
                    flat.push(sol);
                }
            }
        }
    }
    root.insert("Soldiers".into(), Value::Array(flat));
    data
}

fn restore(view: &Value) -> Result<Value, String> {
    let mut data = view.clone();
    let root = data.as_object_mut().ok_or("not an OpenXcom save")?;
    if let Some(Value::Object(m)) = root.get("funds").cloned() {
        let mut f: Vec<Value> = match m.get("Earlier months") {
            Some(Value::Array(a)) => a.clone(),
            _ => Vec::new(),
        };
        f.push(m.get("Current").cloned().unwrap_or(Value::from(0)));
        root.insert("funds".into(), Value::Array(f));
    }
    let Some(Value::Array(flat)) = root.remove("Soldiers") else { return Ok(data) };
    // The soldiers go back to the base whose name they carry (the order inside a base is kept).
    let mut rest: Vec<Value> = flat;
    let names = labels(&Value::Object(root.clone()));
    if let Some(Value::Array(bases)) = root.get_mut("bases") {
        for (b, name) in bases.iter_mut().zip(names) {
            let (mine, other): (Vec<Value>, Vec<Value>) = rest
                .into_iter()
                .partition(|s| s.get("base").and_then(Value::as_str) == Some(name.as_str()));
            rest = other;
            let mut mine = mine;
            for s in mine.iter_mut() {
                if let Some(o) = s.as_object_mut() {
                    o.remove("base");
                }
            }
            if !mine.is_empty() {
                if let Some(o) = b.as_object_mut() {
                    o.insert("soldiers".into(), Value::Array(mine));
                }
            }
        }
    }
    if rest.is_empty() { Ok(data) } else { Err("a soldier is in a base that isn't in the save".into()) }
}

fn register(v: &Value, ptr: &str, editable: &mut HashMap<String, usize>) {
    match v {
        Value::Object(m) => {
            for (k, c) in m {
                register(c, &crate::tree::child(ptr, k), editable);
            }
        }
        Value::Array(a) => {
            for (i, c) in a.iter().enumerate() {
                register(c, &format!("{ptr}/{i}"), editable);
            }
        }
        Value::Null => {}
        _ => {
            let n = editable.len();
            editable.insert(ptr.to_string(), n);
        }
    }
}

pub fn parse(text: &str) -> Result<TreeDoc, String> {
    if !looks(text) {
        return Err("not an OpenXcom save".into());
    }
    let t = text.trim_start_matches('\u{feff}');
    let at = t.find("\n---\n").ok_or("no data document")? + 1;
    let header = t[..at].to_string();
    let data: Value = serde_yaml::from_str(&t[at + 4..]).map_err(|e| e.to_string())?;
    if !data.is_object() {
        return Err("not an OpenXcom save".into());
    }
    let view = present(data);
    let mut editable = HashMap::new();
    register(&view, "", &mut editable);
    let soldiers = view["Soldiers"].as_array().map_or(0, Vec::len);
    let bases = (0..soldiers).filter_map(|i| editable.get(&format!("/Soldiers/{i}/base")).copied()).collect();
    let mut doc = TreeDoc::new(view, editable, KIND, Box::new(Backing { header, raw: text.as_bytes().to_vec(), bases }));
    doc.rule(Arc::new(Homes));
    Ok(doc.with_note(
        crate::i18n::tx("Close OpenXcom first. Saving rewrites the data part of the file, so its comments and spacing are not kept. \
         The money is Funds > Current; the soldiers of every base are in one list, each with the name of its base."),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &str = "name: SaveGame\nversion: 1.0\nengine: x\n---\nfunds:\n- 10\n- 20\nbases:\n- name: A\n  soldiers:\n  - id: 1\n    name: S1\n- name: B\n  soldiers:\n  - id: 2\n    name: S2\n  - id: 3\n    name: S3\n";

    #[test]
    fn edit_round_trip() {
        assert!(looks(SAVE));
        let mut doc = parse(SAVE).unwrap();
        assert_eq!(doc.view.pointer("/funds/Current").and_then(Value::as_i64), Some(20));
        assert_eq!(doc.view.pointer("/Soldiers/2/base").and_then(Value::as_str), Some("B"));
        assert_eq!(doc.to_bytes().unwrap(), SAVE.as_bytes());
        doc.set("/funds/Current", Value::from(99)).unwrap();
        doc.set("/Soldiers/1/name", Value::from("Renamed")).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.starts_with("name: SaveGame\nversion: 1.0\nengine: x\n---\n"));
        let d: Value = serde_yaml::from_str(out.split("---\n").nth(1).unwrap()).unwrap();
        assert_eq!(d["funds"], serde_json::json!([10, 99]));
        assert_eq!(d["bases"][1]["soldiers"][0]["name"], "Renamed");
        assert_eq!(d["bases"][0]["soldiers"].as_array().unwrap().len(), 1);
        assert!(d.get("Soldiers").is_none());
    }

    #[test]
    fn soldiers_follow_their_base() {
        let mut doc = parse(SAVE).unwrap();
        doc.set("/bases/1/name", Value::from("Outpost")).unwrap();
        assert_eq!(doc.view["Soldiers"][2]["base"], "Outpost");
        assert!(doc.set("/bases/0/name", Value::from("Outpost")).is_err());
        assert!(doc.set("/Soldiers/0/base", Value::from("Nowhere")).is_err());
        let mut digits = parse(&SAVE.replace("name: A", "name: 1").replace("name: B", "name: 2")).unwrap();
        assert!(digits.set("/bases/0/name", Value::from(2)).is_err());
        digits.set("/bases/0/name", Value::from(3)).unwrap();
        assert_eq!(digits.view["Soldiers"][0]["base"], "3");
        doc.set("/Soldiers/2/base", Value::from("A")).unwrap();
        let back = parse(std::str::from_utf8(&doc.to_bytes().unwrap()).unwrap()).unwrap();
        assert_eq!(back.view["Soldiers"], serde_json::json!([{"id": 1, "name": "S1", "base": "A"}, {"id": 3, "name": "S3", "base": "A"}, {"id": 2, "name": "S2", "base": "Outpost"}]));
        assert!(doc.agrees_with(&back) && !doc.agrees_with(&parse(SAVE).unwrap()));
    }

    #[test]
    fn bases_of_the_same_name_keep_their_soldiers() {
        let save = SAVE.replace("name: B", "name: A");
        let mut doc = parse(&save).unwrap();
        assert_eq!(doc.view["Soldiers"][1]["base"], "A (2)");
        doc.set("/funds/Current", Value::from(99)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        let d: Value = serde_yaml::from_str(out.split("---\n").nth(1).unwrap()).unwrap();
        assert_eq!(d["bases"][1]["soldiers"].as_array().unwrap().len(), 2);
        assert_eq!(d["bases"][1]["name"], "A");
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE", SAVE.as_bytes(), 30);
    }
}
