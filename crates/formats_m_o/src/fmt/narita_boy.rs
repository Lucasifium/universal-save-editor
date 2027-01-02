//! Narita Boy: `SaveGame.nb`, a .NET BinaryFormatter file. Each slot is a list of names and a list
//! of texts beside it: "1" or "0", and Narita Boy's health.

use super::nrbf;
use crate::tree::{Backend, TreeDoc};
use serde_json::{Map, Value};

pub const KIND: &str = "Narita Boy save";
const HEALTH: &str = "NaritaCurrentHP";
const MOST_HEALTH: i64 = i32::MAX as i64;

#[derive(Clone, Debug)]
struct Slots {
    inner: TreeDoc,
    /// Where the inner document keeps each value.
    places: Vec<String>,
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !d.windows(18).take(400).any(|w| w == b"GlobalSaveGameData") {
        return Err(problem!(OtherFile, "not a Narita Boy save").into());
    }
    let inner = nrbf::parse(d)?;
    let (mut view, mut editable, mut places) = (Map::new(), vec![], vec![]);
    for slot in 0..3 {
        let texts = |list: &str| inner.view.pointer(&format!("/saveSlot_{slot}/{list}")).and_then(Value::as_array);
        let (Some(names), Some(values)) = (texts("Keys"), texts("Values")) else { continue };
        let mut shown = Map::new();
        for (i, (name, value)) in names.iter().zip(values).enumerate() {
            let (Some(name), Some(value)) = (name.as_str(), value.as_str()) else { continue };
            let value = match value {
                _ if name == HEALTH => value.parse::<i64>().ok().filter(|n| (0..=MOST_HEALTH).contains(n)).map(Value::from),
                "0" | "1" => Some((value == "1").into()),
                _ => None,
            };
            let Some(value) = value.filter(|_| !shown.contains_key(name)) else { continue };
            shown.insert(name.to_string(), value);
            editable.push((format!("/Slot {}/{}", slot + 1, crate::tree::esc(name)), places.len()));
            places.push(format!("/saveSlot_{slot}/Values/{i}"));
        }
        if !shown.is_empty() {
            view.insert(format!("Slot {}", slot + 1), shown.into());
        }
    }
    if view.is_empty() {
        return Err(problem!(Missing, "no started game in this save").into());
    }
    let editable: std::collections::HashMap<String, usize> = editable.into_iter().collect();
    Ok(TreeDoc::new(view.into(), editable, KIND, Box::new(Slots { inner, places })))
}

impl Backend for Slots {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut inner = self.inner.clone();
        for (leaf, value) in changes {
            let text = match value {
                Value::Bool(on) => u8::from(*on).to_string(),
                other => other.to_string(),
            };
            inner.set(&self.places[*leaf], text.into())?;
        }
        inner.to_bytes()
    }

    fn check(&self, _leaf: usize, v: &Value) -> Result<(), String> {
        match v {
            Value::Bool(_) => Ok(()),
            _ if v.as_i64().is_some_and(|n| (1..=MOST_HEALTH).contains(&n)) => Ok(()),
            _ => Err(format!("this must be a number from 1 to {MOST_HEALTH}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(out: &mut Vec<u8>, s: &str) {
        out.push(s.len() as u8);
        out.extend(s.as_bytes());
    }

    /// A save with one slot, whose two "1" are the same text.
    fn save() -> Vec<u8> {
        let mut d = vec![0];
        for n in [1i32, -1, 1, 0] {
            d.extend(n.to_le_bytes());
        }
        let class = |d: &mut Vec<u8>, id: i32, name: &str, members: &[&str], types: &[u8]| {
            d.push(4);
            d.extend(id.to_le_bytes());
            text(d, name);
            d.extend((members.len() as i32).to_le_bytes());
            members.iter().for_each(|m| text(d, m));
            d.extend(types);
        };
        class(&mut d, 1, "GlobalSaveGameData", &["saveSlot_0"], &[2]);
        class(&mut d, 2, "Slot", &["Keys", "Values"], &[6, 6]);
        let named = |d: &mut Vec<u8>, id: i32, s: &str| {
            d.push(6);
            d.extend(id.to_le_bytes());
            text(d, s);
        };
        for (id, texts) in [(3i32, ["NaritaCurrentHP", "Dodge", "Heal", "Uppercut"]), (4, ["100", "1", "", "0"])] {
            d.push(17);
            d.extend(id.to_le_bytes());
            d.extend(4i32.to_le_bytes());
            for (i, t) in texts.iter().enumerate() {
                if t.is_empty() {
                    d.push(9);
                    d.extend(41i32.to_le_bytes());
                } else {
                    named(&mut d, id * 10 + i as i32, t);
                }
            }
        }
        d.push(11);
        d
    }

    #[test]
    fn values_that_share_a_text_change_alone() {
        let d = save();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Slot 1"], serde_json::json!({"NaritaCurrentHP": 100, "Dodge": true, "Heal": true, "Uppercut": false}));
        assert_eq!(t.to_bytes().unwrap(), d);
        assert!(t.set("/Slot 1/NaritaCurrentHP", 0.into()).is_err());
        t.set("/Slot 1/Dodge", false.into()).unwrap();
        t.set("/Slot 1/NaritaCurrentHP", 7.into()).unwrap();
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view["Slot 1"], serde_json::json!({"NaritaCurrentHP": 7, "Dodge": false, "Heal": true, "Uppercut": false}));
    }

    /// What an older, longer save left behind the end stays where it is.
    #[test]
    fn leftovers_stay() {
        let mut d = save();
        d.extend(b"left over");
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Slot 1/Uppercut", true.into()).unwrap();
        assert!(t.to_bytes().unwrap().ends_with(b"\x0bleft over"));
    }
}
