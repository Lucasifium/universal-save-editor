//! JSON inside JSON strings (Unity's `JsonUtility` saves keep each part of the game as a
//! string holding more JSON, sometimes several levels deep). The strings are opened into
//! real values so their numbers can be edited, and written back as strings.

use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// The pointers (parents before their children) of the strings opened, and the document.
pub struct Opened {
    pub paths: Vec<String>,
    pub bytes: Vec<u8>,
}

/// A string that holds a JSON object or array.
fn inner_json(s: &str) -> Option<Value> {
    let t = s.trim();
    let ok = (t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']'));
    if !ok || t.len() < 3 {
        return None;
    }
    match serde_json::from_str::<Value>(t).ok()? {
        v @ (Value::Object(_) | Value::Array(_)) => Some(v),
        _ => None,
    }
}

/// Opens the strings under `v`, handing each one's pointer and text to `found`.
fn walk(v: &mut Value, ptr: &str, found: &mut impl FnMut(&str, String), depth: usize) {
    if depth > 8 {
        return;
    }
    match v {
        Value::String(s) => {
            if let Some(mut inner) = inner_json(s) {
                found(ptr, std::mem::take(s));
                walk(&mut inner, ptr, found, depth + 1);
                *v = inner;
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter_mut().enumerate() {
                walk(x, &format!("{ptr}/{i}"), found, depth);
            }
        }
        Value::Object(m) => {
            for (k, x) in m.iter_mut() {
                walk(x, &format!("{ptr}/{}", crate::json_view::pointer_escape(k)), found, depth);
            }
        }
        _ => {}
    }
}

/// Whether a string in `data` seems to hold JSON: a brace or bracket with an escaped quote
/// after it, line breaks and spaces aside.
fn has_quoted_json(data: &[u8]) -> bool {
    let mut from = 1;
    while let Some(p) = data.get(from..).and_then(|d| super::find_bytes(d, b"\\\"")) {
        let mut before = &data[..from + p];
        loop {
            before = match before {
                [rest @ .., b' '] | [rest @ .., b'\\', b'n' | b'r' | b't'] => rest,
                _ => break,
            };
        }
        if matches!(before.last(), Some(b'{' | b'[')) {
            return true;
        }
        from += p + 1;
    }
    false
}

/// Opens the nested strings of a JSON document; `None` when it has none (or isn't JSON).
pub fn open(data: &[u8]) -> Option<Opened> {
    // Cheap test first: a string holding JSON has an escaped quote right after its brace or bracket.
    if data.len() > 64 << 20 || crate::formats::not_json_start(data) || !has_quoted_json(data) {
        return None;
    }
    let text = std::str::from_utf8(data).ok()?;
    let t = text.trim_start();
    if !(t.starts_with('{') || t.starts_with('[')) {
        return None;
    }
    let mut v: Value = serde_json::from_str(t).ok()?;
    let mut paths = vec![];
    walk(&mut v, "", &mut |p, _| paths.push(p.to_string()), 0);
    if paths.is_empty() {
        return None;
    }
    let bytes = if indented(t) { serde_json::to_vec_pretty(&v).ok()? } else { serde_json::to_vec(&v).ok()? };
    Some(Opened { paths, bytes })
}

fn indented(text: &str) -> bool {
    text.lines().nth(1).is_some_and(|l| l.starts_with([' ', '\t']))
}

/// `v` as text laid out like `was`, the text it was read from.
pub(super) fn text_like(was: Option<&str>, v: &Value) -> Result<String, String> {
    if let Some(s) = was.and_then(|t| crate::json_text::rewrite(t, v)) {
        return Ok(s);
    }
    if was.is_some_and(|t| indented(t.trim_start())) { serde_json::to_string_pretty(v) } else { serde_json::to_string(v) }.map_err(|e| e.to_string())
}

/// Notes for each place in `v` (a list's entries count as one place) whether every object or
/// array there came out of a string.
fn learn(v: &Value, ptr: &str, place: &str, opened: &HashSet<&str>, text: &mut HashMap<String, bool>) {
    if !matches!(v, Value::Array(_) | Value::Object(_)) {
        return;
    }
    let was_text = opened.contains(ptr);
    text.entry(place.to_string()).and_modify(|t| *t &= was_text).or_insert(was_text);
    match v {
        Value::Array(a) => a.iter().enumerate().for_each(|(i, x)| learn(x, &format!("{ptr}/{i}"), &format!("{place}/*"), opened, text)),
        Value::Object(m) => m.iter().for_each(|(k, x)| {
            let k = crate::json_view::pointer_escape(k);
            learn(x, &format!("{ptr}/{k}"), &format!("{place}/{k}"), opened, text);
        }),
        _ => {}
    }
}

/// What `close` knows of the file as it was opened.
struct Was {
    /// Pointer to the text of the string there.
    texts: HashMap<String, String>,
    /// Place to whether it always held strings.
    text: HashMap<String, bool>,
}

impl Was {
    /// Turns the opened values under `v` back into strings, the deepest first. Entries added to
    /// a list or moved in it are strings too where the list held only strings.
    fn close(&self, v: &mut Value, ptr: &str, place: &str) -> Result<(), String> {
        match v {
            Value::Array(a) => {
                for (i, x) in a.iter_mut().enumerate() {
                    self.close(x, &format!("{ptr}/{i}"), &format!("{place}/*"))?;
                }
            }
            Value::Object(m) => {
                for (k, x) in m.iter_mut() {
                    let k = crate::json_view::pointer_escape(k);
                    self.close(x, &format!("{ptr}/{k}"), &format!("{place}/{k}"))?;
                }
            }
            _ => return Ok(()),
        }
        let old = self.texts.get(ptr);
        if old.is_some() || self.text.get(place) == Some(&true) {
            *v = Value::String(text_like(old.map(String::as_str), v)?);
        }
        Ok(())
    }
}

/// Turns the opened values back into strings. Whatever wasn't edited keeps the bytes it has in
/// `was`, the file as it was opened.
pub fn close(data: &[u8], paths: &[String], was: &[u8]) -> Result<Vec<u8>, String> {
    let mut v: Value = serde_json::from_slice(data).map_err(|e| problem!(OtherFile, fmt "not JSON: {e}"))?;
    let file = std::str::from_utf8(was).map_err(|e| e.to_string())?;
    let mut old: Value = serde_json::from_str(file.trim_start()).map_err(|e| e.to_string())?;
    let mut was = Was { texts: HashMap::new(), text: HashMap::new() };
    walk(&mut old, "", &mut |p, t| drop(was.texts.insert(p.to_string(), t)), 0);
    learn(&old, "", "", &paths.iter().map(String::as_str).collect(), &mut was.text);
    was.close(&mut v, "", "")?;
    text_like(Some(file), &v).map(String::into_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_and_closes_nested_strings() {
        let inner = r#"{"Hp":12,"Items":[1,2],"Deep":"{\"A\":1.50}"}"#;
        let outer = serde_json::json!({"Version": 1, "State": inner, "Note": "{not json}", "List": ["[\"x\",\"y\"]"]});
        let bytes = serde_json::to_vec(&outer).unwrap();
        let o = open(&bytes).unwrap();
        let v: Value = serde_json::from_slice(&o.bytes).unwrap();
        assert_eq!(v["State"]["Hp"], 12);
        assert_eq!(v["State"]["Deep"]["A"].to_string(), "1.50");
        assert_eq!(v["Note"], "{not json}");
        assert_eq!(v["List"][0][1], "y");
        let mut edited = v.clone();
        edited["State"]["Hp"] = Value::from(99);
        let back = close(&serde_json::to_vec(&edited).unwrap(), &o.paths, &bytes).unwrap();
        let back: Value = serde_json::from_slice(&back).unwrap();
        let state: Value = serde_json::from_str(back["State"].as_str().unwrap()).unwrap();
        assert_eq!(state["Hp"], 99);
        assert_eq!(state["Deep"].as_str().map(|s| serde_json::from_str::<Value>(s).unwrap()["A"].to_string()), Some("1.50".into()));
        // Unedited, the bytes come back the same.
        assert_eq!(close(&o.bytes, &o.paths, &bytes).unwrap(), bytes);
    }

    /// The game's own layout, inside the strings as well, is kept around an edit.
    #[test]
    fn an_edit_keeps_the_layout_of_every_level() {
        let deep = "{\n    \"Relation\": 2.0,\n    \"Met\": true\n}";
        let part = format!("{{\n  \"Id\":\"ann\", \"Data\": {}\n}}", Value::from(deep));
        let file = format!("{{\n    \"Version\": 1,\n    \"People\": [\n        {},\n        \"plain\"\n    ]\n}}\r\n", Value::from(part));
        let o = open(file.as_bytes()).unwrap();
        assert_eq!(o.paths, ["/People/0", "/People/0/Data"]);
        assert_eq!(String::from_utf8(close(&o.bytes, &o.paths, file.as_bytes()).unwrap()).unwrap(), file);
        let mut v: Value = serde_json::from_slice(&o.bytes).unwrap();
        v["People"][0]["Data"]["Relation"] = serde_json::json!(4.5);
        let back = close(&serde_json::to_vec(&v).unwrap(), &o.paths, file.as_bytes()).unwrap();
        assert_eq!(String::from_utf8(back).unwrap(), file.replace("2.0", "4.5"));
    }

    /// Entries added to a list of strings or moved in it are written as strings as well.
    #[test]
    fn a_changed_list_stays_a_list_of_strings() {
        let part = |id: &str, data: usize| serde_json::json!({"Id": id, "Data": vec![r#"{"A":1}"#; data]}).to_string();
        let bytes = serde_json::to_vec(&serde_json::json!({"People": [part("ann", 1), part("bob", 3)], "Real": [{"Id": 1}]})).unwrap();
        let o = open(&bytes).unwrap();
        let mut v: Value = serde_json::from_slice(&o.bytes).unwrap();
        let bob = v["People"][1].clone();
        v["People"] = Value::from(vec![bob.clone(), bob.clone(), bob]);
        let real = v["Real"][0].clone();
        v["Real"] = Value::from(vec![real.clone(), real]);
        let back: Value = serde_json::from_slice(&close(&serde_json::to_vec(&v).unwrap(), &o.paths, &bytes).unwrap()).unwrap();
        assert_eq!(back["People"], serde_json::json!([part("bob", 3), part("bob", 3), part("bob", 3)]));
        assert_eq!(back["Real"], serde_json::json!([{"Id": 1}, {"Id": 1}]));
    }
}
