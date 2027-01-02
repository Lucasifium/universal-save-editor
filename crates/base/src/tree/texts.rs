//! Values of a save that are JSON texts themselves (a cell of a database, a string of a .NET
//! object), opened so that what they hold can be edited one value at a time.

use super::{Backend, TreeDoc};
use crate::tree::esc as pointer_escape;
use crate::pointers::PtrMap;
use serde_json::Value;
use std::sync::Arc;

#[derive(Debug, Clone)]
struct Cell {
    ptr: String,
    /// The leaf that is the whole text in the format's own backend.
    leaf: usize,
    text: Arc<str>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Is {
    Text,
    Flag,
    Whole,
    Number,
}

impl Is {
    fn of(v: &Value) -> Option<Is> {
        match v {
            Value::String(_) => Some(Is::Text),
            Value::Bool(_) => Some(Is::Flag),
            Value::Number(n) => Some(if n.is_i64() || n.is_u64() { Is::Whole } else { Is::Number }),
            _ => None,
        }
    }
}

/// A format's own backend, plus the values inside its texts, numbered from `first`.
#[derive(Debug, Clone)]
struct Texts {
    inner: Arc<dyn Backend>,
    first: usize,
    cells: Vec<Cell>,
    /// For every value: the text it is in, and what it is.
    values: Vec<(u32, Is)>,
}

impl Texts {
    fn own(&self, leaf: usize) -> Option<(u32, Is)> {
        self.values.get(leaf.checked_sub(self.first)?).copied()
    }
}

impl Backend for Texts {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut cells: Vec<u32> = changes.iter().filter_map(|(l, _)| self.own(*l)).map(|(c, _)| c).collect();
        cells.sort_unstable();
        cells.dedup();
        let mut all: Vec<(usize, Value)> = changes.iter().filter(|(l, _)| self.own(*l).is_none()).cloned().collect();
        for cell in cells.into_iter().map(|c| &self.cells[c as usize]) {
            let v = view.pointer(&cell.ptr).ok_or("a text of the save is gone")?;
            let text = crate::json_text::rewrite(&cell.text, v).ok_or("a text of the save could not be written")?;
            all.push((cell.leaf, Value::String(text)));
        }
        self.inner.write(view, &all)
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        if self.own(leaf).is_some() { v } else { self.inner.normalize(leaf, v) }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Some((_, is)) = self.own(leaf) else { return self.inner.check(leaf, v) };
        match is {
            Is::Text if v.is_string() => Ok(()),
            Is::Flag if v.is_boolean() => Ok(()),
            Is::Whole if v.is_i64() || v.is_u64() => Ok(()),
            Is::Number if v.is_number() => Ok(()),
            Is::Text => Err("Must be text".into()),
            Is::Flag => Err("Must be true or false".into()),
            Is::Whole => Err("Must be a whole number".into()),
            Is::Number => Err("Must be a number".into()),
        }
    }
    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        if self.own(leaf).is_some() { self.check(leaf, v) } else { self.inner.check_with(leaf, v, view) }
    }
    fn refuses(&self, leaf: usize, v: &Value, view: &Value) -> Option<String> {
        if self.own(leaf).is_some() { None } else { self.inner.refuses(leaf, v, view) }
    }
    fn linked(&self, leaf: usize) -> usize {
        if self.own(leaf).is_some() { 0 } else { self.inner.linked(leaf) }
    }
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        if self.own(leaf).is_some() { vec![] } else { self.inner.derived(leaf, view) }
    }
    fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        if self.own(leaf).is_some() { None } else { self.inner.choices(leaf, view) }
    }
    fn reshapes(&self, leaf: usize) -> bool {
        self.own(leaf).is_none() && self.inner.reshapes(leaf)
    }
    fn offers(&self, leaf: usize) -> bool {
        self.own(leaf).is_none() && self.inner.offers(leaf)
    }
    fn no_known_limit(&self, leaf: usize) -> bool {
        self.own(leaf).is_none() && self.inner.no_known_limit(leaf)
    }
    fn follows(&self, leaf: usize) -> bool {
        self.own(leaf).is_none() && self.inner.follows(leaf)
    }
    fn sums_up(&self) -> bool {
        self.inner.sums_up()
    }
    fn attachment(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        self.inner.attachment()
    }
    fn read_only_reason(&self, view: &Value, ptr: &str) -> Option<String> {
        self.inner.read_only_reason(view, ptr)
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// Gives every value under `v` a number, in the order they stand.
fn number(v: &Value, ptr: &str, first: usize, cell: u32, values: &mut Vec<(u32, Is)>, editable: &mut PtrMap) {
    match v {
        Value::Array(a) => a.iter().enumerate().for_each(|(i, x)| number(x, &format!("{ptr}/{i}"), first, cell, values, editable)),
        Value::Object(m) => m.iter().for_each(|(k, x)| number(x, &format!("{ptr}/{}", pointer_escape(k)), first, cell, values, editable)),
        _ => {
            if let Some(is) = Is::of(v) {
                editable.insert(ptr.to_string(), first + values.len());
                values.push((cell, is));
            }
        }
    }
}

impl TreeDoc {
    /// Opens the editable texts at `places` that hold a JSON object. The others stay as they are.
    /// With a name, what a text holds is shown at the top under that name instead of in its place.
    pub fn open_texts(mut self, places: impl IntoIterator<Item = (String, Option<String>)>) -> Self {
        let first = self.editable.nodes().map(|(_, l)| l + 1).max().unwrap_or(0);
        let (mut cells, mut values) = (vec![], vec![]);
        for (ptr, name) in places {
            let (Some(&leaf), Some(Value::String(text))) = (self.editable.get(&ptr), self.view.pointer(&ptr)) else { continue };
            let text: Arc<str> = text.as_str().into();
            let Ok(v @ Value::Object(_)) = serde_json::from_str::<Value>(&text) else { continue };
            // Only a text that is written again just as it was.
            if crate::json_text::rewrite(&text, &v).as_deref() != Some(&*text) {
                continue;
            }
            let name = name.filter(|n| self.view.get(n).is_none());
            let shown = name.as_ref().map_or_else(|| ptr.clone(), |n| format!("/{}", pointer_escape(n)));
            self.editable.remove(&ptr);
            number(&v, &shown, first, cells.len() as u32, &mut values, &mut self.editable);
            if let (Some(name), Value::Object(top)) = (name, &mut *self.view) {
                top.insert(name, v);
                let (row, key) = ptr.rsplit_once('/').unwrap_or_default();
                if let Some(Value::Object(row)) = self.view.pointer_mut(row) {
                    row.shift_remove(key);
                }
            } else if let Some(at) = self.view.pointer_mut(&ptr) {
                *at = v;
            }
            cells.push(Cell { ptr: shown, leaf, text });
        }
        if !cells.is_empty() {
            self.original = self.view.clone();
            self.backend = Arc::new(Texts { inner: self.backend.clone(), first, cells, values });
            self.aliases = Default::default();
            self.ranges = Default::default();
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A save of two texts, one JSON and one not, each on its own line.
    #[derive(Debug, Clone)]
    struct Lines([String; 2]);

    impl Backend for Lines {
        fn write(&self, _: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
            let mut new = self.0.clone();
            for (leaf, v) in changes {
                new[*leaf] = v.as_str().ok_or("not text")?.to_string();
            }
            Ok(new.join("\n").into_bytes())
        }
        fn clone_box(&self) -> Box<dyn Backend> {
            Box::new(self.clone())
        }
    }

    fn doc() -> TreeDoc {
        let lines = [r#"{"money":286399.27218888444,"day":23,"tools":[true,"x"]}"#.to_string(), "plain".to_string()];
        let view = serde_json::json!({"rows": [{"id": "Economy", "text": lines[0]}, {"id": "Other", "text": lines[1]}]});
        let editable = std::collections::HashMap::from([("/rows/0/text".to_string(), 0), ("/rows/1/text".to_string(), 1)]);
        TreeDoc::new(view, editable, "test", Box::new(Lines(lines)))
    }

    #[test]
    fn a_text_is_edited_value_by_value() {
        for (name, at) in [(None, "/rows/0/text"), (Some("Economy".to_string()), "/Economy")] {
            let mut t = doc().open_texts([("/rows/0/text".into(), name), ("/rows/1/text".into(), None)]);
            assert_eq!(t.to_bytes().unwrap(), doc().to_bytes().unwrap());
            assert!(t.set(&format!("{at}/day"), Value::from(1.5)).is_err());
            t.set(&format!("{at}/money"), Value::from(500000)).unwrap();
            t.set(&format!("{at}/tools/0"), Value::from(false)).unwrap();
            t.set("/rows/1/text", Value::from("other")).unwrap();
            assert_eq!(String::from_utf8(t.to_bytes().unwrap()).unwrap(), "{\"money\":500000,\"day\":23,\"tools\":[false,\"x\"]}\nother");
        }
    }
}
