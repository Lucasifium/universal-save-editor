//! Majesty 2: The Fantasy Kingdom Sim. Both files are text in nested braces, `{name value ...}`:
//! `mission.sav` holds a mission in progress, with a treasury for every kingdom, and
//! `<number>.profile` the campaign, with the heroes made lords and what they carry. Numbers are
//! edited in place and everything else is left as it is.

use crate::tree::{Backend, Patches, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "Majesty 2 save";

const CLASSES: [(&str, &str); 12] = [
    ("hero_warrior", "Warrior"),
    ("hero_hunter", "Ranger"),
    ("hero_cleric", "Cleric"),
    ("hero_rogue", "Rogue"),
    ("hero_mage", "Wizard"),
    ("hero_dwarf", "Dwarf"),
    ("hero_elf", "Elf"),
    ("hero_paladin", "Paladin"),
    ("hero_priest", "Priest"),
    ("hero_beastmaster", "Beastmaster"),
    ("hero_blademaster", "Blademaster"),
    ("hero_darkpriest", "Dark priest"),
];

#[derive(Clone, Debug)]
struct Text {
    raw: Vec<u8>,
    /// Each number: where its text starts and ends, and whether it is a whole one.
    numbers: Vec<(usize, usize, bool)>,
}

fn written(v: &Value, whole: bool) -> Result<String, String> {
    if whole {
        return v.as_i64().filter(|n| (1..=99).contains(n)).map(|n| n.to_string()).ok_or_else(|| "this must be a whole number from 1 to 99".into());
    }
    // The game keeps six digits.
    v.as_f64().filter(|n| (0.0..=1e8).contains(n)).map(|n| (n as f32).to_string()).ok_or_else(|| "this must be a number from 0 to 100000000".into())
}

impl Backend for Text {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut patches = Patches::default();
        for (leaf, v) in changes {
            let (from, to, whole) = self.numbers[*leaf];
            patches.add(from, to, written(v, whole)?.into_bytes());
        }
        patches.apply(&self.raw)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.numbers[leaf].2 {
            true => v,
            false => v.as_f64().map_or(v, |n| crate::tree::f32_value(n as f32)),
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        written(v, self.numbers[leaf].2).map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn find(d: &[u8], what: &str, from: usize) -> Option<usize> {
    memchr::memmem::find(d.get(from..)?, what.as_bytes()).map(|i| from + i)
}

/// The end of the block that opens at `from`: just past its closing brace.
fn block_end(d: &[u8], from: usize) -> Option<usize> {
    let (mut depth, mut quoted) = (0usize, false);
    for (i, &b) in d.iter().enumerate().skip(from) {
        match b {
            b'"' => quoted = !quoted,
            b'{' if !quoted => depth += 1,
            b'}' if !quoted => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

struct Reader<'a> {
    d: &'a [u8],
    numbers: Vec<(usize, usize, bool)>,
    editable: HashMap<String, usize>,
}

impl Reader<'_> {
    /// The number after `key` inside `from..to`, editable at `ptr`.
    fn number(&mut self, key: &str, (from, to): (usize, usize), ptr: String, whole: bool) -> Option<Value> {
        let start = find(&self.d[..to], key, from)? + key.len();
        let len = self.d[start..to].iter().position(|b| !matches!(b, b'0'..=b'9' | b'.' | b'-' | b'+' | b'e'))?;
        let text = std::str::from_utf8(&self.d[start..start + len]).ok()?;
        let value = if whole { text.parse::<i64>().ok()?.into() } else { crate::tree::f32_value(text.parse::<f32>().ok().filter(|f| f.is_finite())?) };
        self.editable.insert(ptr, self.numbers.len());
        self.numbers.push((start, start + len, whole));
        Some(value)
    }

    fn text(&self, key: &str, (from, to): (usize, usize)) -> Option<String> {
        let start = find(&self.d[..to], key, from)? + key.len();
        let len = self.d[start..to].iter().position(|&b| b == b'"')?;
        Some(String::from_utf8_lossy(&self.d[start..start + len]).into_owned())
    }

    /// The treasury of the kingdom that `kingdomdescriptor "player"` names.
    fn mission(&mut self) -> Option<Value> {
        let from = find(self.d, "\n{\"kingdoms\"", 0)? + 1;
        let to = block_end(self.d, from)?;
        let mut at = from;
        while let Some(start) = find(&self.d[..to], "{kingdom {", at) {
            let end = block_end(&self.d[..to], start)?;
            if self.text("{kingdomdescriptor \"", (start, end)).as_deref() == Some("player") {
                let gold = self.number("{kingdomtreasure \"money\" ", (start, end), "/Kingdom/Gold".into(), false)?;
                return Some(json!({ "File": "Mission", "Kingdom": { "Gold": gold } }));
            }
            at = end;
        }
        None
    }

    fn profile(&mut self) -> Option<Value> {
        let (mut lords, mut at) = (vec![], 0);
        while let Some(start) = find(self.d, "\t{lord\r\n", at) {
            let end = block_end(self.d, start + 1)?;
            let here = (start, end);
            let id = self.text("{unit_type \"", here)?;
            let name = CLASSES.iter().find(|(c, _)| *c == id).map_or(id, |(_, n)| n.to_string());
            let mut lord = Map::from_iter([("Hero".to_string(), Value::from(name))]);
            for (label, key, whole) in [("Level", "{unit_level ", true), ("Experience", "{exp ", false), ("Max health", "{max_health ", false), ("Gold", "{gold ", false)] {
                if let Some(v) = self.number(key, here, format!("/Lords/{}/{label}", lords.len()), whole) {
                    lord.insert(label.into(), v);
                }
            }
            lords.push(Value::Object(lord));
            at = end;
        }
        Some(json!({ "File": "Profile", "Lords": lords }))
    }
}

fn profile(d: &[u8]) -> bool {
    d.starts_with(b"{version ") && find(&d[..d.len().min(40)], "}\r\n{campaigns\r\n", 0).is_some()
}

pub fn looks(d: &[u8]) -> bool {
    profile(d) || (d.starts_with(b"{entity \"") && find(d, "\n{\"kingdoms\"", 0).is_some())
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let mut r = Reader { d, numbers: vec![], editable: HashMap::new() };
    let view = if profile(d) { r.profile()? } else { r.mission()? };
    Some(TreeDoc::new(view, r.editable, KIND, Box::new(Text { raw: d.to_vec(), numbers: r.numbers })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mission_changes_only_the_players_gold() {
        let file = |gold| {
            format!("{{entity \"place_temple\" 0xbb\r\n\t{{position -32.09 -106.02}}\r\n}}\r\n{{\"kingdoms\"\r\n\t{{kingdom {{kingdomdescriptor {{kingdomdescriptor \"enemy\"}}\r\n\t\t\t{{humanplayer 0}}\r\n\t\t}}\r\n\t\t{{kingdomtreasure \"money\" 1000 \"wood\" 0 \"id\" 2}}\r\n\t}}\r\n\t{{kingdom {{kingdomdescriptor {{kingdomdescriptor \"player\"}}\r\n\t\t\t{{humanplayer 1}}\r\n\t\t}}\r\n\t\t{{kingdomtreasure \"money\" {gold} \"wood\" 0 \"id\" 1}}\r\n\t}}\r\n}}\r\n")
        };
        let d = file("2346.34").into_bytes();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Kingdom"]["Gold"], 2346.34);
        t.set("/Kingdom/Gold", 1_000_000.into()).unwrap();
        assert!(t.set("/Kingdom/Gold", (-1).into()).is_err());
        assert_eq!(t.to_bytes().unwrap(), file("1000000").into_bytes());
        assert!(parse(&d[..d.len() - 3]).is_none(), "a cut-off save stays closed");
    }

    #[test]
    fn a_profile_lists_its_lords() {
        let file = |level, gold| {
            format!("{{version 1}}\r\n{{campaigns\r\n\t{{campaign\r\n\t\t{{lord\r\n\t\t\t{{unit_type \"hero_hunter\"}}\r\n\t\t\t{{unit_level 22}}\r\n\t\t\t{{exp 590.656}}\r\n\t\t\t{{max_health 460.8}}\r\n\t\t\t{{gold 0}}\r\n\t\t}}\r\n\t\t{{lord\r\n\t\t\t{{unit_type \"hero_new\"}}\r\n\t\t\t{{unit_level {level}}}\r\n\t\t\t{{exp 1}}\r\n\t\t\t{{max_health 280.8}}\r\n\t\t\t{{gold {gold}}}\r\n\t\t}}\r\n\t}}\r\n}}\r\n")
        };
        let d = file("11", "0").into_bytes();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!((&t.view["Lords"][0]["Hero"], &t.view["Lords"][1]["Hero"]), (&"Ranger".into(), &"hero_new".into()));
        t.set("/Lords/1/Level", 30.into()).unwrap();
        t.set("/Lords/1/Gold", 250.5.into()).unwrap();
        assert!(t.set("/Lords/1/Level", 100.into()).is_err());
        assert_eq!(t.to_bytes().unwrap(), file("30", "250.5").into_bytes());
    }
}
