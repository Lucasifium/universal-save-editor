//! Prison Architect saves (`*.prison`): plain text, one `Key value` per line before the first
//! `BEGIN` block, and the money in either a top-level `Balance` line or in
//! `BEGIN Finance    Balance 38488.0  LastDay 15  END`.
//!
//! Where a save has both the line and a `Finance` block over several lines, the block's
//! `Balance` is the same money and is written with the line.
//!
//! The top-level settings, the finance line and the bureaucracy research
//! (`BEGIN Research` holding one `BEGIN <Name> Desired false  Progress 1.000000  END` line per
//! item, 0 not started to 1 done) are shown; a value is rewritten on its own, so the rest of the
//! (often 10 MB) file stays byte for byte.

use crate::tree::{child, plain_decimal, text_to_value, value_to_text, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "Prison Architect save";

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    orig: String,
    /// A research item's progress: a number from 0 to 1, written with six decimals.
    progress: bool,
}

#[derive(Clone, Debug)]
struct PaBackend {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
    /// The `Balance` of a `Finance` block over several lines: the leaf it repeats, where it
    /// stands and how it is written.
    copy: Option<(usize, usize, String)>,
}

impl Backend for PaBackend {
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match v.as_f64() {
            // As it is written and read again.
            Some(f) if self.leaves[leaf].progress => format!("{f:.6}").parse().map_or(v, crate::tree::num),
            _ => plain_decimal(v),
        }
    }

    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (id, v) in changes {
            let l = &self.leaves[*id];
            let text = match v.as_f64() {
                Some(f) if l.progress => format!("{f:.6}"),
                _ => value_to_text(&l.orig, v),
            };
            p.add(l.start, l.end, text.into_bytes());
            if let Some((_, at, orig)) = self.copy.as_ref().filter(|c| c.0 == *id) {
                p.add(*at, at + orig.len(), value_to_text(orig, v).into_bytes());
            }
        }
        p.apply(&self.raw)
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if self.leaves.get(leaf).is_some_and(|l| l.progress) && !v.as_f64().is_some_and(|f| (0.0..=1.0).contains(&f)) {
            return Err("this must be a number from 0 to 1".into());
        }
        if v.as_str().is_some_and(|s| s.contains(['\n', '\r', ' '])) {
            return Err("A value can't contain a space or a line break".into());
        }
        Ok(())
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// A text file whose first lines are `NumCellsX`/`Version` style settings including `ObjectId.next`.
pub fn looks(text: &str) -> bool {
    let head: Vec<&str> = text.lines().take(60).collect();
    head.iter().any(|l| l.starts_with("NumCellsX ")) && head.iter().any(|l| l.starts_with("ObjectId.next"))
}

pub fn parse(text: &str) -> Result<TreeDoc, String> {
    if !looks(text) {
        return Err(problem!(OtherFile, "not a Prison Architect save").into());
    }
    let mut leaves: Vec<Leaf> = vec![];
    let mut settings = Map::new();
    let mut finance = Map::new();
    let mut editable: HashMap<String, usize> = HashMap::new();
    let mut off = 0;
    let mut seen_finance = false;
    let mut research = Map::new();
    // 0: before the research block, 1: inside it, 2: after it (only the first one is read).
    let mut in_research = 0;
    let mut in_finance = false;
    let mut block_balance: Option<(usize, &str)> = None;
    for line in text.split_inclusive('\n') {
        let start = off;
        off += line.len();
        let body = line.trim_end_matches(['\n', '\r']);
        let first = body.chars().next();
        if in_research == 0 && body.trim_end() == "BEGIN Research" {
            in_research = 1;
            continue;
        }
        if in_research == 1 {
            if body.trim_end() == "END" {
                in_research = 2;
                continue;
            }
            // "    BEGIN Security   Desired false  Progress 1.000000  END"
            let toks: Vec<&str> = body.split_whitespace().collect();
            if let ["BEGIN", name, "Desired", _, "Progress", val, "END"] = toks[..] {
                let f = val.parse::<f64>().ok().filter(|f| (0.0..=1.0).contains(f));
                let at = body.find(" Progress ").map(|i| i + " Progress ".len()).map(|i| i + body[i..].len() - body[i..].trim_start().len());
                if let (Some(f), Some(at), false) = (f, at, name == "None") {
                    if body[at..].starts_with(val) {
                        let label = research_name(name);
                        if !research.contains_key(&label) {
                            let id = leaves.len();
                            leaves.push(Leaf { start: start + at, end: start + at + val.len(), orig: val.to_string(), progress: true });
                            research.insert(label.clone(), crate::tree::num(f));
                            editable.insert(child("/Research", &label), id);
                        }
                    }
                }
            }
            continue;
        }
        if body.trim_end() == "BEGIN Finance" {
            in_finance = true;
        } else if in_finance && body.starts_with("END") {
            in_finance = false;
        } else if in_finance && block_balance.is_none() {
            if let Some(val) = body.trim().strip_prefix("Balance ").map(str::trim) {
                block_balance = body.rfind(val).map(|at| (start + at, val));
            }
        }
        if first.is_some_and(|c| c.is_ascii_alphabetic()) && !body.starts_with("BEGIN") && !body.starts_with("END") {
            let key_end = body.find(char::is_whitespace).unwrap_or(body.len());
            let rest = &body[key_end..];
            let val = rest.trim();
            if val.is_empty() || val.contains(char::is_whitespace) {
                continue;
            }
            let lead = rest.len() - rest.trim_start().len();
            let s = start + key_end + lead;
            let id = leaves.len();
            leaves.push(Leaf { start: s, end: s + val.len(), orig: val.to_string(), progress: false });
            let key = &body[..key_end];
            if key == "Balance" {
                finance.insert("Balance".into(), text_to_value(val.trim_end_matches('.')));
                editable.insert(child("/Finance", "Balance"), id);
            } else {
                settings.insert(key.to_string(), text_to_value(val));
                editable.insert(child("/Settings", key), id);
            }
        } else if !seen_finance && body.starts_with("BEGIN Finance ") && body.contains(" END") {
            seen_finance = true;
            let toks: Vec<(usize, &str)> = {
                let mut v = vec![];
                let mut i = 0;
                for t in body.split_whitespace() {
                    let at = body[i..].find(t).unwrap() + i;
                    v.push((at, t));
                    i = at + t.len();
                }
                v
            };
            for w in toks.windows(2) {
                let (_, k) = w[0];
                let (at, v) = w[1];
                if k == "Balance" || k == "LastDay" {
                    let id = leaves.len();
                    leaves.push(Leaf { start: start + at, end: start + at + v.len(), orig: v.to_string(), progress: false });
                    finance.insert(k.to_string(), text_to_value(v));
                    editable.insert(child("/Finance", k), id);
                }
            }
        }
    }
    if finance.is_empty() {
        return Err("no money (Balance) in this save".into());
    }
    let mut root = Map::new();
    root.insert("Finance".into(), Value::Object(finance));
    root.insert("Settings".into(), Value::Object(settings));
    if !research.is_empty() {
        root.insert("Research".into(), Value::Object(research));
    }
    let copy = editable.get("/Finance/Balance").zip(block_balance).filter(|&(&id, (_, val))| leaves[id].orig == val).map(|(&id, (at, val))| (id, at, val.to_string()));
    let backend = PaBackend { raw: text.as_bytes().to_vec(), leaves, copy };
    Ok(TreeDoc::new(Value::Object(root), editable, KIND, Box::new(backend)))
}

/// "MentalHealth" -> "Mental Health", "LowerTaxes1" -> "Lower Taxes 1".
fn research_name(id: &str) -> String {
    match id {
        "Cctv" => return "CCTV".into(),
        "Maintainance" => return "Maintenance".into(),
        _ => {}
    }
    let mut out = String::new();
    let mut prev: Option<char> = None;
    for c in id.chars() {
        if let Some(p) = prev {
            if (c.is_ascii_uppercase() && p.is_ascii_lowercase()) || (c.is_ascii_digit() && !p.is_ascii_digit()) {
                out.push(' ');
            }
        }
        out.push(c);
        prev = Some(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "\nNumCellsX            100  \nTimeIndex            21688.0  \nObjectId.next        310861  \nBalance              1445112.  \nBEGIN Foo END\n";
    const B: &str = "\nNumCellsX            100  \nObjectId.next        310861  \nBEGIN Finance    Balance 38488.0  LastDay 15  END\n";

    #[test]
    fn money_edits_in_place() {
        for (s, from, to) in [(A, "1445112.", "9999999"), (B, "38488.0", "9999999")] {
            let mut doc = parse(s).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), s.as_bytes());
            doc.set("/Finance/Balance", Value::from(9999999)).unwrap();
            assert_eq!(String::from_utf8(doc.to_bytes().unwrap()).unwrap(), s.replace(from, to));
        }
    }

    #[test]
    fn the_finance_block_gets_the_same_money() {
        let s = format!("{A}BEGIN Finance    \r\n    Balance              1445112.  \r\n    LastDay              19  \r\nEND\r\n");
        let mut doc = parse(&s).unwrap();
        doc.set("/Finance/Balance", Value::from(9999999)).unwrap();
        assert_eq!(String::from_utf8(doc.to_bytes().unwrap()).unwrap(), s.replace("1445112.", "9999999"));
    }

    #[test]
    fn research_progress() {
        let s = "\nNumCellsX 100  \nObjectId.next 3  \nBEGIN Finance    Balance 5.0  LastDay 1  END\nBEGIN Research   \n    BEGIN None       Desired false  Progress 1.000000  END\n    BEGIN MentalHealth Desired false  Progress 0.0000000  END\n    BEGIN LowerTaxes1 Desired true  Progress 0.250000  END\nEND\n";
        let mut doc = parse(s).unwrap();
        assert_eq!(doc.view.pointer("/Research/Mental Health"), Some(&serde_json::json!(0.0)));
        assert_eq!(doc.view.pointer("/Research/Lower Taxes 1"), Some(&serde_json::json!(0.25)));
        assert!(doc.view.pointer("/Research/None").is_none());
        assert!(doc.set("/Research/Mental Health", serde_json::json!(1.5)).is_err());
        doc.set("/Research/Mental Health", serde_json::json!(1)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out, s.replace("MentalHealth Desired false  Progress 0.0000000", "MentalHealth Desired false  Progress 1.000000"));
        assert_eq!(doc.view["Research"]["Mental Health"], serde_json::json!(1.0));
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    /// PA_SAVES = a folder of .prison saves: each opens, saves unchanged, and takes a research edit.
    #[test]
    #[ignore]
    fn real_saves() {
        let dir = std::env::var("PA_SAVES").expect("PA_SAVES");
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let text = std::fs::read_to_string(&p).unwrap();
            let mut doc = parse(&text).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), text.as_bytes(), "{p:?} unchanged");
            let research = doc.view["Research"].as_object().cloned().unwrap_or_default();
            println!("{p:?}: {} research items", research.len());
            let Some((k, v)) = research.iter().find(|(_, v)| v.as_f64() == Some(0.0)).or(research.iter().next()) else { continue };
            let new = if v.as_f64() == Some(0.0) { 1.0 } else { 0.0 };
            doc.set(&child("/Research", k), serde_json::json!(new)).unwrap();
            let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
            let again = parse(&out).unwrap();
            assert_eq!(again.view["Research"][k].as_f64(), Some(new), "{p:?} {k}");
            assert_eq!(again.view["Finance"], doc.view["Finance"]);
            assert_eq!(out.lines().count(), text.lines().count());
            println!("{p:?}: {k} {v} -> {new}");
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("A", A.as_bytes(), 30);
        crate::edit_fuzz::edits_hold("B", B.as_bytes(), 30);
    }
}
