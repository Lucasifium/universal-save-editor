//! A game's JSON save shown as a named, checked tree: numbers with limits, picks by name and
//! values worked out from several places in the file. Everything the tree doesn't cover keeps the
//! bytes the game wrote.

use super::fields::{is_open, most_as_text};
use crate::json_text::Layout;
use crate::tree::{child, int_in, Backend, Rules, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// What a value may be changed to.
#[derive(Clone, Debug)]
pub enum Field {
    Int(i64, i64),
    /// Names with the number each stands for in the file.
    Pick(Arc<Vec<String>>, Arc<Vec<i64>>),
    Text(usize),
    Flag,
    /// Any value of the same type.
    Same,
}

#[derive(Clone, Debug)]
enum Target {
    At(String),
    /// Handed to the format's `Post` step.
    Tag(String),
}

/// Runs after the plain values are written: the file's JSON, the screen's values, and the tags of
/// the values that changed.
pub type Post = fn(&mut Value, &Value, &HashSet<&str>) -> Result<(), String>;

#[derive(Clone, Debug)]
struct JsonBackend {
    layout: Layout,
    file: Value,
    leaves: Vec<(Field, Target)>,
    post: Option<Post>,
}

impl Backend for JsonBackend {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut file = self.file.clone();
        let mut tags = HashSet::new();
        for (leaf, v) in changes {
            self.check(*leaf, v)?;
            let (field, target) = &self.leaves[*leaf];
            match target {
                Target::Tag(t) => {
                    tags.insert(t.as_str());
                }
                Target::At(p) => {
                    let v = match (field, v) {
                        (Field::Pick(names, values), Value::String(s)) => names.iter().position(|n| n == s).map(|i| Value::from(values[i])).ok_or(problem!(PickOne))?,
                        _ => v.clone(),
                    };
                    *file.pointer_mut(p).ok_or(problem!(Lost, "This value isn't in the save any more"))? = v;
                }
            }
        }
        if let (Some(post), false) = (self.post, tags.is_empty()) {
            post(&mut file, view, &tags)?;
        }
        self.layout.write(&file)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let (field, target) = &self.leaves[leaf];
        match (field, v) {
            (Field::Int(lo, hi), _) => int_in(v, (*lo).into(), most_as_text(*hi).into(), "This value").map(|_| ()),
            (Field::Pick(names, _), Value::String(s)) if names.contains(s) => Ok(()),
            (Field::Pick(..), _) => Err(problem!(PickOne).into()),
            (Field::Text(max), Value::String(s)) if !s.is_empty() && s.chars().count() <= *max => Ok(()),
            (Field::Text(max), _) => Err(format!("must be 1 to {max} letters")),
            (Field::Flag, Value::Bool(_)) => Ok(()),
            (Field::Flag, _) => Err(problem!(OnOff).into()),
            (Field::Same, _) => {
                let Target::At(p) = target else { return Ok(()) };
                let same = |a: &Value, b: &Value| match (a, b) {
                    (Value::Number(a), Value::Number(b)) => !(a.is_i64() || a.is_u64()) || b.is_i64() || b.is_u64(),
                    _ => std::mem::discriminant(a) == std::mem::discriminant(b),
                };
                self.file.pointer(p).is_some_and(|old| same(old, v)).then_some(()).ok_or_else(|| problem!(Kind, "must stay the same kind of value").into())
            }
        }
    }

    fn choices(&self, leaf: usize, _view: &Value) -> Option<Arc<Vec<String>>> {
        match &self.leaves[leaf].0 {
            Field::Pick(names, _) => Some(names.clone()),
            _ => None,
        }
    }

    fn no_known_limit(&self, leaf: usize) -> bool {
        matches!(self.leaves[leaf].0, Field::Int(_, hi) if is_open(hi))
    }

    // `rest` shows the values that have a name of their own a second time, as the file has them.
    fn sums_up(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub struct Builder {
    text: Arc<str>,
    pub file: Value,
    root: Map<String, Value>,
    editable: HashMap<String, usize>,
    leaves: Vec<(Field, Target)>,
}

impl Builder {
    pub fn new(text: &str) -> Option<Self> {
        let file: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        Some(Self { text: text.into(), file, root: Map::new(), editable: HashMap::new(), leaves: vec![] })
    }

    pub fn num(&self, at: &str) -> Option<i64> {
        self.file.pointer(at)?.as_i64()
    }

    fn put(&mut self, path: &[&str], v: Value) -> String {
        let mut cur = &mut self.root;
        let mut at = String::new();
        for k in &path[..path.len() - 1] {
            at = child(&at, k);
            cur = cur.entry(k.to_string()).or_insert_with(|| Value::Object(Map::new())).as_object_mut().expect("a group of values");
        }
        let last = path[path.len() - 1];
        cur.insert(last.to_string(), v);
        child(&at, last)
    }

    fn leaf(&mut self, path: &[&str], v: Value, field: Field, target: Target) {
        let at = self.put(path, v);
        self.editable.insert(at, self.leaves.len());
        self.leaves.push((field, target));
    }

    /// Shown, not edited.
    pub fn info(&mut self, path: &[&str], v: impl Into<Value>) {
        self.put(path, v.into());
    }

    /// The whole number at `at`, from `lo` to `hi` (or what it holds now, if that is outside).
    pub fn int(&mut self, path: &[&str], at: &str, lo: i64, hi: i64) {
        if let Some(n) = self.num(at) {
            self.leaf(path, n.into(), Field::Int(lo.min(n), hi.max(n)), Target::At(at.into()));
        }
    }

    pub fn text(&mut self, path: &[&str], at: &str, max: usize) {
        if let Some(s) = self.file.pointer(at).and_then(Value::as_str).map(str::to_string) {
            let n = s.chars().count();
            self.leaf(path, s.into(), Field::Text(max.max(n)), Target::At(at.into()));
        }
    }

    /// The number at `at` as one of `list`; a number that isn't in the list is shown as it is.
    pub fn pick(&mut self, path: &[&str], at: &str, list: &(Arc<Vec<String>>, Arc<Vec<i64>>)) {
        let Some(n) = self.num(at) else { return };
        match list.1.iter().position(|v| *v == n) {
            Some(i) => self.leaf(path, list.0[i].clone().into(), Field::Pick(list.0.clone(), list.1.clone()), Target::At(at.into())),
            None => self.info(path, n),
        }
    }

    /// A value the format works out itself; `Post` writes it back.
    pub fn made(&mut self, path: &[&str], v: impl Into<Value>, field: Field, tag: impl Into<String>) {
        self.leaf(path, v.into(), field, Target::Tag(tag.into()));
    }

    /// Every other value of the file under `group`, editable unless a named value already covers it.
    pub fn rest(&mut self, group: &str, covered: impl Fn(&str) -> bool) {
        let taken: HashSet<String> = self.leaves.iter().filter_map(|(_, t)| if let Target::At(p) = t { Some(p.clone()) } else { None }).collect();
        let top = child("", group);
        let mut todo = vec![(String::new(), &self.file)];
        while let Some((p, v)) = todo.pop() {
            match v {
                Value::Object(m) => todo.extend(m.iter().map(|(k, v)| (child(&p, k), v))),
                Value::Array(a) => todo.extend(a.iter().enumerate().map(|(i, v)| (format!("{p}/{i}"), v))),
                Value::Null => {}
                _ if taken.contains(&p) || covered(&p) => {}
                _ => {
                    self.editable.insert(format!("{top}{p}"), self.leaves.len());
                    self.leaves.push((Field::Same, Target::At(p)));
                }
            }
        }
        self.root.insert(group.to_string(), self.file.clone());
    }

    pub fn finish(self, kind: &str, post: Option<Post>, rules: Option<Arc<dyn Rules>>) -> TreeDoc {
        let backend = JsonBackend { layout: Layout::Like(self.text), file: self.file, leaves: self.leaves, post };
        let mut doc = TreeDoc::new(Value::Object(self.root), self.editable, kind, Box::new(backend));
        if let Some(r) = rules {
            doc.rule(r);
        }
        doc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_leave_the_rest_of_the_text_alone() {
        let text = "{\"a\": 1.0,  \"gold\":5,\n \"name\":\"\\u0041b\",\"kind\":2}";
        let mut b = Builder::new(text).unwrap();
        b.int(&["Money"], "/gold", 0, 99);
        b.pick(&["Kind"], "/kind", &(Arc::new(vec!["One".into(), "Two".into()]), Arc::new(vec![1, 2])));
        b.rest("File", |_| false);
        let mut t = b.finish("test", None, None);
        assert_eq!(t.to_bytes().unwrap(), text.as_bytes());
        assert!(t.set("/Money", 100.into()).is_err());
        assert!(!t.editable.contains_key("/File/gold"), "covered by the named value");
        t.set("/Money", 7.into()).unwrap();
        t.set("/Kind", "One".into()).unwrap();
        assert!(t.set("/File/name", 3.into()).is_err());
        assert_eq!(String::from_utf8(t.to_bytes().unwrap()).unwrap(), "{\"a\": 1.0,  \"gold\":7,\n \"name\":\"\\u0041b\",\"kind\":1}");
    }
}
