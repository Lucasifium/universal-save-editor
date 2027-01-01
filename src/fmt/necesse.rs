//! Necesse player files (`players/<id>.dat` of a world): plain text, one entry per line, with
//! `NAME = {` opening a block and `}` closing it, `key = value,` for the values and `ITEM = {`
//! repeated for every stack. The layout was read from a public world.
//!
//! A character on its own (`saves/characters/<name>.dat`) is the same text with `CHARACTER = {`
//! around it, where the parts of `MOB` stand in `PLAYER` itself.
//!
//! Editable are health, mana and the stack sizes; each edit replaces the text of that one value,
//! so everything else is written back as it was. New items get an `ITEM = {` block of their own
//! in the first free slots of the main inventory.

use super::necesse_items::{most, GROUPS, items};
use crate::tree::{child, int_in, Additions, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const KIND: &str = "Necesse player";

enum Node {
    Scalar(usize, usize),
    Block(Vec<(String, Node)>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Int(i64, i64),
    Float(f64, f64),
}

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    kind: Kind,
}

#[derive(Clone, Debug)]
struct NecesseBackend {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
}

impl Backend for NecesseBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (i, v) in changes {
            let l = &self.leaves[*i];
            let text = match l.kind {
                Kind::Int(lo, hi) => int_in(v, lo.into(), hi.into(), "This value")?.to_string(),
                Kind::Float(lo, hi) => {
                    let f = v.as_f64().filter(|f| f.is_finite()).ok_or(problem!(Number))?;
                    if f < lo || f > hi {
                        return Err(format!("this must be a number from {lo} to {hi}"));
                    }
                    format!("{f:?}")
                }
            };
            p.add(l.start, l.end, text.into_bytes());
        }
        p.apply(&self.raw)
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match self.leaves[leaf].kind {
            Kind::Int(lo, hi) => int_in(v, lo.into(), hi.into(), "This value").map(|_| ()),
            Kind::Float(lo, hi) => match v.as_f64() {
                Some(f) if f.is_finite() && f >= lo && f <= hi => Ok(()),
                Some(_) => Err(format!("this must be a number from {lo} to {hi}")),
                None => Err(problem!(Number).into()),
            },
        }
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn block(lines: &[(usize, &str)], i: &mut usize, depth: usize) -> Option<Vec<(String, Node)>> {
    if depth > 40 {
        return None;
    }
    let mut out = Vec::new();
    let mut unnamed = 0;
    while let Some(&(at, line)) = lines.get(*i) {
        *i += 1;
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if t == "}" || t == "}," {
            if depth == 0 {
                return None;
            }
            return Some(out);
        }
        if let Some(head) = t.strip_suffix('{') {
            let key = head.trim().trim_end_matches('=').trim();
            let key = if key.is_empty() {
                unnamed += 1;
                format!("block {unnamed}")
            } else {
                key.to_string()
            };
            out.push((key, Node::Block(block(lines, i, depth + 1)?)));
            continue;
        }
        let (key, rest) = t.split_once(" = ")?;
        let lead = line.len() - line.trim_start().len();
        let vstart = at + lead + key.len() + 3;
        let value = rest.trim_end().trim_end_matches(',');
        out.push((key.to_string(), Node::Scalar(vstart, vstart + value.len())));
    }
    // Only the whole file may end without a closing brace.
    (depth == 0).then_some(out)
}

/// What may be edited, by the names on the way down to the value, and its limits.
fn editable(chain: &[&str], key: &str) -> Option<Kind> {
    let parent = chain.last().copied().unwrap_or("");
    match (parent, key) {
        ("MOB" | "PLAYER", "health") => Some(Kind::Int(1, i32::MAX as i64)),
        ("MOB" | "PLAYER", "mana") => Some(Kind::Float(0.0, i32::MAX as f64)),
        ("ITEM", "amount") => Some(Kind::Int(1, i32::MAX as i64)),
        _ => None,
    }
}

struct Ctx<'a> {
    text: &'a str,
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
}

fn scalar(text: &str) -> Value {
    crate::tree::text_to_value(text)
}

fn emit(cx: &mut Ctx, nodes: &[(String, Node)], ptr: &str, chain: &mut Vec<String>) -> Value {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for (k, _) in nodes {
        *counts.entry(k.as_str()).or_default() += 1;
    }
    let mut map = Map::new();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut lists: HashMap<&str, Vec<Value>> = HashMap::new();
    for (k, n) in nodes {
        let many = counts[k.as_str()] > 1 || k == "ITEM";
        let idx = *seen.entry(k.as_str()).and_modify(|x| *x += 1).or_insert(0);
        let here = if many { format!("{}/{idx}", child(ptr, k)) } else { child(ptr, k) };
        chain.push(k.clone());
        let v = match n {
            Node::Block(inner) => emit(cx, inner, &here, chain),
            Node::Scalar(s, e) => {
                let v = scalar(&cx.text[*s..*e]);
                let parent: Vec<&str> = chain[..chain.len() - 1].iter().map(String::as_str).collect();
                if let (Some(kind), true) = (editable(&parent, k), v.is_number()) {
                    let whole = v.as_i64().is_some();
                    if matches!(kind, Kind::Int(..)) == whole {
                        cx.editable.insert(here.clone(), cx.leaves.len());
                        cx.leaves.push(Leaf { start: *s, end: *e, kind });
                    }
                }
                v
            }
        };
        chain.pop();
        if many {
            lists.entry(k.as_str()).or_default().push(v);
        } else {
            map.insert(k.clone(), v);
        }
    }
    for (k, v) in lists {
        map.insert(k.to_string(), Value::Array(v));
    }
    Value::Object(map)
}

pub fn looks(d: &[u8]) -> bool {
    let near = |what: &[u8]| crate::fmt::find_bytes(&d[..d.len().min(4000)], what).is_some();
    d.starts_with(b"PLAYER = {") && near(b"MOB =") || d.starts_with(b"CHARACTER = {") && near(b"characterUniqueID = ") && near(b"PLAYER = {")
}

/// Where the main inventory is in the view, for each kind of file.
fn main_bag(view: &Value) -> Option<(&'static str, &Map<String, Value>)> {
    ["/PLAYER/MOB/INVENTORY/MAIN", "/CHARACTER/PLAYER/INVENTORY/MAIN"].into_iter().find_map(|p| Some((p, view.pointer(p)?.as_object()?)))
}

/// Slots of the main inventory with nothing in them, those of the hotbar last.
fn free_slots(view: &Value) -> Vec<i64> {
    let Some((_, bag)) = main_bag(view) else { return vec![] };
    let size = bag.get("size").and_then(Value::as_i64).unwrap_or(0).clamp(0, 1000);
    let used: Vec<i64> = bag.get("ITEM").and_then(Value::as_array).into_iter().flatten().filter_map(|i| i.get("slot")?.as_i64()).collect();
    (10..size).chain(0..size.min(10)).filter(|s| !used.contains(s)).collect()
}

const ADD: &str = "Add items";

/// The items that can be added: (the game's id, the most of it).
#[derive(Debug)]
struct Adds(Vec<(&'static str, i64)>);

impl Adds {
    /// The new stacks as (slot, id, amount).
    fn plan(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<(i64, &'static str, i64)>, String> {
        let wanted: Vec<(&'static str, i64)> = changes.iter().filter_map(|(n, v)| Some((self.0[*n].0, v.as_i64().filter(|&v| v > 0)?))).collect();
        let free = free_slots(view);
        if wanted.len() > free.len() {
            return Err(crate::i18n::trf("The inventory only has {0} free slots.", &[&free.len()]));
        }
        Ok(free.into_iter().zip(wanted).map(|(slot, (id, n))| (slot, id, n)).collect())
    }
}

impl Additions for Adds {
    fn check(&self, n: usize, v: &Value) -> Result<(), String> {
        int_in(v, 0, self.0[n].1.into(), "This value").map(|_| ())
    }

    fn write(&self, file: Vec<u8>, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let doc = parse(&file)?;
        let text = std::str::from_utf8(&file).map_err(|e| e.to_string())?;
        // Past the head of the main inventory: its size line, which every one has.
        let bag = text.find("INVENTORY = {").and_then(|i| Some(i + text[i..].find("MAIN = {")?)).ok_or(problem!(Lost, "no main inventory in this file"))?;
        let size = bag + text[bag..].find("size = ").ok_or(problem!(Lost, "the inventory has no size"))?;
        let end = size + text[size..].find('\n').ok_or(problem!(CutOff, "the inventory ends early"))?;
        let line = text[size..end].trim_end();
        let nl = if text[..end].ends_with('\r') { "\r\n" } else { "\n" };
        let tabs = &text[text[..size].rfind('\n').map_or(0, |i| i + 1)..size];
        let new: Vec<String> = self
            .plan(&doc.view, changes)?
            .iter()
            .map(|(slot, id, n)| format!("{nl}{tabs}ITEM = {{{nl}{tabs}\tslot = {slot},{nl}{tabs}\tstringID = {id},{nl}{tabs}\tamount = {n}{nl}{tabs}}}"))
            .collect();
        if new.is_empty() {
            return Ok(file);
        }
        // The last line of a block has no comma.
        let (line, last) = match line.strip_suffix(',') {
            Some(l) => (l, ","),
            None => (line, ""),
        };
        let put = format!("{line},{}{last}", new.join(","));
        let tail = size + text[size..end].trim_end().len();
        Ok([&file[..size], put.as_bytes(), &file[tail..]].concat())
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> bool {
        let Ok(plan) = self.plan(view, changes) else { return false };
        let (mut want, mut got) = (view.clone(), other.clone());
        for v in [&mut want, &mut got] {
            v.as_object_mut().map(|m| m.remove(ADD));
        }
        let Some((at, _)) = main_bag(view) else { return false };
        let new = plan.iter().map(|(slot, id, n)| serde_json::json!({ "slot": slot, "stringID": id, "amount": n }));
        if let Some(bag) = want.pointer_mut(at).and_then(Value::as_object_mut) {
            let old = bag.remove("ITEM").and_then(|v| v.as_array().cloned()).unwrap_or_default();
            bag.insert("ITEM".into(), new.chain(old).collect());
        }
        want == got
    }
}

/// The items to add, in their groups.
fn offer(t: &mut TreeDoc) {
    if free_slots(&t.view).is_empty() {
        return;
    }
    let (mut groups, mut pointers, mut adds) = (Map::new(), vec![], vec![]);
    for (g, title) in GROUPS.iter().enumerate().skip(1) {
        let mut m = Map::new();
        for &(id, name, group) in items().iter().filter(|x| x.2 as usize == g) {
            m.insert(name.into(), 0.into());
            pointers.push(child(&child(&child("", ADD), title), name));
            adds.push((id, most(group)));
        }
        groups.insert(title.to_string(), Value::Object(m));
    }
    t.offer(Map::from_iter([(ADD.to_string(), Value::Object(groups))]), pointers, Arc::new(Adds(adds)));
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let text = std::str::from_utf8(d).map_err(|_| problem!(OtherFile, "not a Necesse player file").to_string())?;
    let mut lines = Vec::new();
    let mut at = 0;
    for l in text.split('\n') {
        lines.push((at, l.trim_end_matches('\r')));
        at += l.len() + 1;
    }
    let mut i = 0;
    let nodes = block(&lines, &mut i, 0).ok_or(problem!(OtherFile, "not a Necesse player file"))?;
    // The whole file is the one block; nothing but blank lines may follow.
    if lines[i..].iter().any(|(_, l)| !l.trim().is_empty()) || !matches!(nodes.as_slice(), [(k, Node::Block(_))] if k == "PLAYER" || k == "CHARACTER") {
        return Err(problem!(OtherFile, "not a Necesse player file").into());
    }
    let mut cx = Ctx { text, leaves: Vec::new(), editable: HashMap::new() };
    let view = emit(&mut cx, &nodes, "", &mut Vec::new());
    let mut doc = TreeDoc::new(view, cx.editable, KIND, Box::new(NecesseBackend { raw: d.to_vec(), leaves: cx.leaves }));
    offer(&mut doc);
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        "PLAYER = {\n\tname = Player,\n\tcharacterUniqueID = 12,\n\tMOB = {\n\t\tmaxhealth = 100,\n\t\thealth = 302,\n\t\tmana = 300.0,\n\t\tBUFFS = {\n\t\t},\n\t\tINVENTORY = {\n\t\t\tMAIN = {\n\t\t\t\tsize = 50,\n\t\t\t\tITEM = {\n\t\t\t\t\tslot = 0,\n\t\t\t\t\tstringID = torch,\n\t\t\t\t\tamount = 100\n\t\t\t\t},\n\t\t\t\tITEM = {\n\t\t\t\t\tslot = 3,\n\t\t\t\t\tstringID = carp,\n\t\t\t\t\tamount = 3,\n\t\t\t\t\tGNDData = {\n\t\t\t\t\t\tspoilModifier = {\n\t\t\t\t\t\t\tgndType = float,\n\t\t\t\t\t\t\tvalue = 1.0\n\t\t\t\t\t\t}\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t},\n\ttags = [a, b]\n}\n".as_bytes().to_vec()
    }

    #[test]
    fn reads_and_round_trips() {
        let d = sample();
        assert!(looks(&d));
        let t = parse(&d).unwrap();
        assert_eq!(t.view.pointer("/PLAYER/MOB/health").unwrap(), 302);
        assert_eq!(t.view.pointer("/PLAYER/MOB/mana").unwrap(), 300.0);
        assert_eq!(t.view.pointer("/PLAYER/MOB/INVENTORY/MAIN/ITEM/1/stringID").unwrap(), "carp");
        assert_eq!(t.to_bytes().unwrap(), d);
    }

    #[test]
    fn edits_replace_only_that_value() {
        let d = sample();
        let mut t = parse(&d).unwrap();
        t.set("/PLAYER/MOB/health", serde_json::json!(5000)).unwrap();
        t.set("/PLAYER/MOB/mana", serde_json::json!(450.5)).unwrap();
        t.set("/PLAYER/MOB/INVENTORY/MAIN/ITEM/0/amount", serde_json::json!(7)).unwrap();
        assert!(t.set("/PLAYER/MOB/INVENTORY/MAIN/ITEM/0/amount", serde_json::json!(0)).is_err());
        let out = String::from_utf8(t.to_bytes().unwrap()).unwrap();
        let want = String::from_utf8(d).unwrap().replace("health = 302", "health = 5000").replace("mana = 300.0", "mana = 450.5").replace("amount = 100", "amount = 7");
        assert_eq!(out, want);
    }

    #[test]
    fn adds_items_in_free_slots() {
        let d = sample();
        let mut t = parse(&d).unwrap();
        t.set("/Add items/Materials/Gold bar", 25.into()).unwrap();
        assert!(t.set("/Add items/Weapons/Gold sword", 2.into()).is_err());
        t.set("/Add items/Weapons/Gold sword", 1.into()).unwrap();
        let out = t.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert!(t.agrees_with(&back));
        assert_eq!(back.view.pointer("/PLAYER/MOB/INVENTORY/MAIN/ITEM").unwrap().as_array().unwrap().len(), 4);
        assert_eq!(back.view.pointer("/PLAYER/MOB/INVENTORY/MAIN/ITEM/0").unwrap(), &serde_json::json!({ "slot": 10, "stringID": "goldbar", "amount": 25 }));
        // An inventory with nothing in it: its size is the last line of the block.
        let s = String::from_utf8(d).unwrap();
        let (a, z) = (s.find(",\n\t\t\t\tITEM").unwrap(), s.find("\n\t\t\t}\n\t\t}\n\t},").unwrap());
        let empty = format!("{}{}", &s[..a], &s[z..]);
        let mut t = parse(empty.as_bytes()).unwrap();
        t.set("/Add items/Materials/Gold bar", 1.into()).unwrap();
        assert!(t.agrees_with(&parse(&t.to_bytes().unwrap()).unwrap()));
    }

    #[test]
    fn a_character_of_its_own_opens() {
        let s = String::from_utf8(sample()).unwrap();
        let bag = &s[s.find("\t\tINVENTORY").unwrap()..s.find("\t},\n\ttags").unwrap()];
        let d = format!("CHARACTER = {{\n\tcharacterUniqueID = 5,\n\tname = Player,\n\tPLAYER = {{\n\t\thealth = 100,\n\t\tmana = 100.0,\n{bag}\t}}\n}}\n").into_bytes();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        t.set("/CHARACTER/PLAYER/health", 90.into()).unwrap();
        t.set("/Add items/Food/Apple", 5.into()).unwrap();
        assert!(t.agrees_with(&parse(&t.to_bytes().unwrap()).unwrap()));
    }

    #[test]
    fn rejects_other_files() {
        assert!(!looks(b"WORLD = {\n}\n"));
        assert!(parse(b"PLAYER = {\n\tMOB = {\n").is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
