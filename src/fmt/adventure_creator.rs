//! Saves of Unity games made with Adventure Creator: the main data, `||`, then the data of the
//! scenes, each as JSON, XML or a .NET BinaryFormatter stream in base64. JSON keeps the scenes
//! apart with `|ROOMDELIMITER|`. The dividers are those of its public scripting guide.
//!
//! The variables are in texts such as `10000:1|10001:Mira` (a number, then the value): those
//! show as one value for each variable.

use super::{nrbf, xml};
use crate::tree::{child, num, text_to_value, value_to_text, Backend, TreeDoc};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};

const MAIN: &str = "||";
const ROOM: &str = "|ROOMDELIMITER|";

#[derive(Clone, Debug)]
enum Part {
    Json(Value),
    Xml(TreeDoc),
    Binary(TreeDoc),
}

/// Where a value is: its part, its place there and, for a variable, which one of the text.
#[derive(Clone, Debug)]
struct Leaf {
    part: usize,
    ptr: String,
    var: Option<usize>,
}

#[derive(Clone, Debug)]
struct Doc {
    /// The parts, each with its own text and the divider before it.
    parts: Vec<(&'static str, String, Part)>,
    leaves: Vec<Leaf>,
}

/// `10000:1|10001:Mira` → its numbers and values.
fn variables(s: &str) -> Option<Vec<(&str, &str)>> {
    s.split('|').map(|p| p.split_once(':').filter(|(id, _)| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))).collect()
}

impl Part {
    fn read(text: &str) -> Option<Part> {
        let t = text.trim();
        if t.starts_with(['{', '[']) {
            return crate::formats::parse_json(t).map(Part::Json);
        }
        if t.starts_with('<') {
            return xml::parse(text).ok().map(Part::Xml);
        }
        let raw = STANDARD.decode(t).ok().filter(|raw| STANDARD.encode(raw) == text)?;
        nrbf::parse(&raw).ok().map(Part::Binary)
    }
    fn view(&self) -> &Value {
        match self {
            Part::Json(v) => v,
            Part::Xml(d) | Part::Binary(d) => &d.view,
        }
    }
    fn can_edit(&self, ptr: &str) -> bool {
        match self {
            Part::Json(_) => true,
            Part::Xml(d) | Part::Binary(d) => d.editable.contains_key(ptr),
        }
    }
    fn set(&mut self, ptr: &str, v: Value) -> Result<(), String> {
        match self {
            Part::Json(root) => {
                let at = root.pointer_mut(ptr).ok_or(problem!(Lost, "missing value"))?;
                let same = match at {
                    Value::Number(n) if n.is_f64() => v.is_number(),
                    Value::Number(_) => v.is_i64() || v.is_u64(),
                    Value::Bool(_) => v.is_boolean(),
                    Value::String(_) => v.is_string(),
                    _ => false,
                };
                if !same {
                    return Err(problem!(Kind, "this value can't become another kind of value").into());
                }
                *at = v;
                Ok(())
            }
            Part::Xml(d) | Part::Binary(d) => d.set(ptr, v).map(|_| ()),
        }
    }
    fn write(&self, text: &str) -> Result<String, String> {
        match self {
            Part::Json(v) => crate::json_text::rewrite(text, v).ok_or_else(|| problem!(Repack, "this JSON can't be written back").into()),
            Part::Xml(d) => String::from_utf8(d.to_bytes()?).map_err(|e| e.to_string()),
            Part::Binary(d) => Ok(STANDARD.encode(d.to_bytes()?)),
        }
    }
}

impl Doc {
    /// Puts the changes in a copy of the parts.
    fn changed(&self, changes: &[(usize, &Value)]) -> Result<BTreeMap<usize, Part>, String> {
        let mut parts: BTreeMap<usize, Part> = BTreeMap::new();
        let mut texts: BTreeMap<(usize, &str), Vec<(String, String)>> = BTreeMap::new();
        for &(id, v) in changes {
            let l = &self.leaves[id];
            // The game would take these for the end of a part.
            if v.as_str().is_some_and(|s| s.contains(MAIN) || s.contains(ROOM)) {
                return Err("this text can't hold ||".into());
            }
            let Some(n) = l.var else {
                parts.entry(l.part).or_insert_with(|| self.parts[l.part].2.clone()).set(&l.ptr, v.clone())?;
                continue;
            };
            let was = self.parts[l.part].2.view().pointer(&l.ptr).and_then(Value::as_str).unwrap_or_default();
            let vars = texts.entry((l.part, &l.ptr)).or_insert_with(|| variables(was).unwrap_or_default().into_iter().map(|(a, b)| (a.into(), b.into())).collect());
            let at = &mut vars.get_mut(n).ok_or(problem!(Lost, "missing variable"))?.1;
            let new = value_to_text(at, v);
            if new.contains('|') || new.contains(['\n', '\r']) || text_to_value(at).is_number() != text_to_value(&new).is_number() {
                return Err("this variable can't hold that".into());
            }
            *at = new;
        }
        for ((part, ptr), vars) in texts {
            let text = vars.iter().map(|(a, b)| format!("{a}:{b}")).collect::<Vec<_>>().join("|");
            parts.entry(part).or_insert_with(|| self.parts[part].2.clone()).set(ptr, text.into())?;
        }
        Ok(parts)
    }
}

impl Backend for Doc {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let changed = self.changed(&changes.iter().map(|(id, v)| (*id, v)).collect::<Vec<_>>())?;
        let mut out = String::new();
        for (i, (before, text, _)) in self.parts.iter().enumerate() {
            out.push_str(before);
            match changed.get(&i) {
                Some(p) => out.push_str(&p.write(text)?),
                None => out.push_str(text),
            }
        }
        Ok(out.into_bytes())
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        let l = &self.leaves[leaf];
        let part = &self.parts[l.part].2;
        if let Some(n) = l.var {
            let was = part.view().pointer(&l.ptr).and_then(Value::as_str).unwrap_or_default();
            return variables(was).and_then(|a| a.get(n).map(|(_, t)| text_to_value(&value_to_text(t, &v)))).unwrap_or(v);
        }
        match part {
            Part::Json(root) if root.pointer(&l.ptr).is_some_and(Value::is_f64) => v.as_f64().map_or(v, num),
            Part::Json(_) => v,
            Part::Xml(d) | Part::Binary(d) => {
                let mut d = d.clone();
                match d.set(&l.ptr, v.clone()) {
                    Ok(_) => d.view.pointer(&l.ptr).cloned().unwrap_or(v),
                    Err(_) => v,
                }
            }
        }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        self.changed(&[(leaf, v)]).map(|_| ())
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// Shows `v`, with the variables of its texts apart, and lists what can be edited.
fn show(v: &Value, part: (usize, &Part), at: &str, ptr: &str, leaves: &mut Vec<Leaf>, editable: &mut HashMap<String, usize>) -> Value {
    let mut leaf = |at: String, var| {
        editable.insert(at, leaves.len());
        leaves.push(Leaf { part: part.0, ptr: ptr.to_string(), var });
    };
    match v {
        Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), show(v, part, &child(at, k), &child(ptr, k), leaves, editable))).collect()),
        Value::Array(a) => Value::Array(a.iter().enumerate().map(|(i, v)| show(v, part, &format!("{at}/{i}"), &format!("{ptr}/{i}"), leaves, editable)).collect()),
        Value::String(s) if ptr.ends_with("ariablesData") && part.1.can_edit(ptr) => match variables(s) {
            Some(vars) => {
                let mut out = Map::new();
                for (n, (id, v)) in vars.into_iter().enumerate() {
                    let key = crate::tree::unique_key(&out, id);
                    leaf(child(at, &key), Some(n));
                    out.insert(key, text_to_value(v));
                }
                Value::Object(out)
            }
            None => {
                leaf(at.to_string(), None);
                v.clone()
            }
        },
        Value::Null => Value::Null,
        v => {
            if part.1.can_edit(ptr) {
                leaf(at.to_string(), None);
            }
            v.clone()
        }
    }
}

pub fn parse(text: &str) -> Option<TreeDoc> {
    let (main, rest) = text.split_once(MAIN)?;
    let mut parts = vec![("", main.to_string(), Part::read(main)?)];
    if !parts[0].2.view().to_string().contains("\"currentPlayerID\"") {
        return None;
    }
    for (i, t) in rest.split(ROOM).enumerate() {
        parts.push((if i == 0 { MAIN } else { ROOM }, t.to_string(), Part::read(t)?));
    }
    let (mut leaves, mut editable, mut root) = (vec![], HashMap::new(), Map::new());
    for (i, (_, _, p)) in parts.iter().enumerate() {
        let key = match (i, parts.len()) {
            (0, _) => "Main".to_string(),
            (_, 2) => "Scenes".to_string(),
            _ => format!("Scene {i}"),
        };
        let v = show(p.view(), (i, p), &child("", &key), "", &mut leaves, &mut editable);
        root.insert(key, v);
    }
    Some(TreeDoc::new(Value::Object(root), editable, "Adventure Creator save", Box::new(Doc { parts, leaves })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const JSON: &str = r#"{"mainData":{"currentPlayerID":0,"timeScale":1.0, "runtimeVariablesData":"10:1|11:Mira|12:0.5"},"playerData":[{"sceneName":"Village"}]}||{"sceneNumber":0,"localVariablesData":"20:1"}|ROOMDELIMITER|{"sceneNumber":1,"localVariablesData":""}"#;

    #[test]
    fn variables_edit_one_by_one() {
        let mut doc = parse(JSON).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), JSON.as_bytes());
        assert_eq!(doc.view["Main"]["mainData"]["runtimeVariablesData"], json!({"10": 1, "11": "Mira", "12": 0.5}));
        assert_eq!(doc.view["Scene 2"]["localVariablesData"], "");
        let vars = "/Main/mainData/runtimeVariablesData";
        doc.set(&format!("{vars}/10"), json!(250)).unwrap();
        doc.set(&format!("{vars}/11"), json!("Ada")).unwrap();
        doc.set("/Scene 1/localVariablesData/20", json!(9)).unwrap();
        doc.set("/Main/playerData/0/sceneName", json!("Forest")).unwrap();
        for (p, v) in [("10", json!("many")), ("11", json!("a|b")), ("11", json!("7"))] {
            assert!(doc.set(&format!("{vars}/{p}"), v).is_err(), "{p}");
        }
        assert!(doc.set("/Main/mainData/currentPlayerID", json!(1.5)).is_err());
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out, JSON.replace("10:1|11:Mira", "10:250|11:Ada").replace("20:1", "20:9").replace("Village", "Forest"));
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn xml_parts_open_and_other_text_does_not() {
        let xml = "<SaveData><mainData><currentPlayerID>0</currentPlayerID><runtimeVariablesData>10:1|11:Mira</runtimeVariablesData></mainData></SaveData>||<ArrayOfSingleLevelData><SingleLevelData><sceneNumber>0</sceneNumber></SingleLevelData></ArrayOfSingleLevelData>";
        let mut doc = parse(xml).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), xml.as_bytes());
        let var = doc.editable.keys().find(|k| k.ends_with("runtimeVariablesData/10")).unwrap().to_string();
        doc.set(&var, json!(5)).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), xml.replace("10:1|", "10:5|").as_bytes());
        for t in ["", "a || b", "{\"a\": 1}||{\"b\": 2}", "{\"currentPlayerID\": 1}", "{\"currentPlayerID\": 1}||junk"] {
            assert!(parse(t).is_none(), "{t}");
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("JSON", JSON.as_bytes(), 30);
    }
}
