//! What the Persona saves have in common: a carried Persona is a level, experience, a trait
//! (Persona 5 Royal), eight skills and five stats, and a new one starts from the game's own
//! starting form. These rules keep the values that belong together in step while editing.

use super::fields::{Builder, Kind};
use crate::tree::{esc, Rules, TreeDoc};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const STATS: [&str; 5] = ["Strength", "Magic", "Endurance", "Agility", "Luck"];
pub const NONE: &str = "None";

/// How a Persona is when it joins.
#[derive(Debug)]
pub struct Form {
    pub id: u16,
    pub name: &'static str,
    pub level: u8,
    pub trait_id: u16,
    pub stats: [u8; 5],
    pub skills: &'static [u16],
    pub dlc: bool,
}

pub const fn form(id: u16, name: &'static str, level: u8, trait_id: u16, stats: [u8; 5], skills: &'static [u16], dlc: bool) -> Form {
    Form { id, name, level, trait_id, stats, skills, dlc }
}

pub fn by_id(forms: &'static [Form], id: u16) -> Option<&'static Form> {
    forms.binary_search_by_key(&id, |f| f.id).ok().map(|i| &forms[i])
}

/// The experience a level starts at.
pub type Curve = fn(i64) -> i64;

/// Links between the values of one save.
#[derive(Debug)]
pub struct Links {
    pub forms: &'static [Form],
    /// The key a Persona's level and experience are shown under.
    pub exp_key: &'static str,
    /// Places a Persona can be carried (pointers). One Persona fits in one of them only.
    pub slots: Vec<String>,
    pub curve: Curve,
    /// Others with a level and experience of their own (pointers) and their curve.
    pub levels: Vec<(String, Curve)>,
    pub skills: HashMap<u16, String>,
    pub traits: HashMap<u16, String>,
    /// The values the file holds for each of `slots` and `levels`, by pointer (`link` fills it).
    pub original: HashMap<String, Value>,
    /// Compendium entries that can't be changed (`link` fills it).
    pub fixed: HashSet<String>,
}

impl Links {
    fn text<'v>(view: &'v Value, ptr: &str) -> Option<&'v str> {
        view.pointer(ptr).and_then(Value::as_str)
    }

    /// Is the value at `ptr` the one the file holds?
    fn as_read(&self, ptr: &str, view: &Value) -> bool {
        self.original.get(ptr).is_some() && self.original.get(ptr) == view.pointer(ptr)
    }

    /// The values of `slot` when it holds `name` as it starts out (`None`: an empty slot).
    fn start(&self, slot: &str, name: &str) -> Vec<(String, Value)> {
        let form = self.forms.iter().find(|f| f.name == name);
        if form.is_none() && name != NONE {
            return vec![];
        }
        let mut out = vec![];
        let mut put = |k: &str, v: Value| out.push((format!("{slot}/{k}"), v));
        let level = form.map_or(0, |f| i64::from(f.level));
        put("Level", level.into());
        put(self.exp_key, form.map_or(0, |_| (self.curve)(level)).into());
        let named = |names: &HashMap<u16, String>, id: u16| Value::from(names.get(&id).map_or(NONE, String::as_str));
        put("Trait", named(&self.traits, form.map_or(0, |f| f.trait_id)));
        for (i, s) in STATS.into_iter().enumerate() {
            put(s, form.map_or(0, |f| f.stats[i]).into());
        }
        for i in 0..8 {
            put(&format!("Skill {}", i + 1), named(&self.skills, form.and_then(|f| f.skills.get(i)).copied().unwrap_or(0)));
        }
        if let Some(p) = form.map(|f| format!("/Compendium/{}", esc(f.name))).filter(|p| !self.fixed.contains(p)) {
            out.push((p, true.into()));
        }
        out
    }
}

impl Rules for Links {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let Some((base, key)) = ptr.rsplit_once('/') else { return vec![] };
        let slot = self.slots.iter().any(|s| s == base);
        match key {
            // Putting the file's own Persona back brings back the one in the file, not a new one.
            "Persona" if slot && self.as_read(ptr, view) => {
                let of_slot = format!("{base}/");
                self.original.iter().filter(|(p, _)| p.starts_with(&of_slot) && *p != ptr).map(|(p, v)| (p.clone(), v.clone())).collect()
            }
            "Persona" if slot => Self::text(view, ptr).map_or(vec![], |name| self.start(base, name)),
            "Level" if self.as_read(ptr, view) && (!slot || self.as_read(&format!("{base}/Persona"), view)) => {
                let exp = format!("{base}/{}", self.exp_key);
                self.original.get(&exp).map_or(vec![], |v| vec![(exp.clone(), v.clone())])
            }
            "Level" => {
                let curve = if slot { Some(self.curve) } else { self.levels.iter().find(|l| l.0 == base).map(|l| l.1) };
                match (curve, view.pointer(ptr).and_then(Value::as_i64)) {
                    (Some(c), Some(level)) => vec![(format!("{base}/{}", self.exp_key), c(level).into())],
                    _ => vec![],
                }
            }
            // A skill is known once: picking it here moves it.
            k if k.starts_with("Skill ") => match Self::text(view, ptr) {
                Some(name) if name != NONE => (1..=8)
                    .map(|i| format!("{base}/Skill {i}"))
                    .filter(|p| p != ptr && Self::text(view, p) == Some(name))
                    .map(|p| (p, NONE.into()))
                    .collect(),
                _ => vec![],
            },
            _ => vec![],
        }
    }

    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        let Some((base, key)) = ptr.rsplit_once('/') else { return Ok(()) };
        let slot = self.slots.iter().any(|s| s == base);
        let name = v.as_str().filter(|n| *n != NONE);
        if slot && key == "Persona" {
            // Two slots that hold the same Persona in the file can stay that way.
            let read_so = self.original.get(ptr) == Some(v);
            let held = |s: &String| {
                let other = format!("{s}/Persona");
                *s != base && Self::text(view, &other) == name && !(read_so && self.as_read(&other, view))
            };
            if name.is_some() && self.slots.iter().any(held) {
                return Err("This Persona is already in another slot".into());
            }
            return Ok(());
        }
        if slot && Self::text(view, &format!("{base}/Persona")) == Some(NONE) {
            return Err("Pick a Persona for this slot first".into());
        }
        // A Persona that wasn't in the file has no old level or stats to go back to.
        if slot && (key == "Level" || STATS.contains(&key)) && v.as_i64().is_none_or(|n| n < 1) && !self.as_read(&format!("{base}/Persona"), view) {
            return Err("this must be a number from 1 to 99".into());
        }
        Ok(())
    }
}

/// The most experience a value can be set to (level 99 starts below 1.8 million).
pub const MAX_EXP: i64 = 9_999_999;

/// What can go in a Persona record, as (id, name) tables.
pub struct Kinds<'a> {
    /// The Personas to choose from; empty: the Persona isn't shown here.
    pub personas: &'a [(u16, &'a str)],
    /// Empty in the games without traits.
    pub traits: &'a [(u16, &'a str)],
    pub skills: &'a [(u16, &'a str)],
    /// Skills that aren't offered but have a name.
    pub more_skills: &'a [(u16, &'a str)],
}

/// The choices for a Persona, trait or skill field, sorted by name; the current value is
/// always one of them (a skill only some characters use by its name, any other id missing from
/// the table as "#id"), and "None" is id 0.
fn options(table: &[(u16, &str)], more: &[(u16, &str)], none: bool, cur: u16) -> Vec<(String, u64)> {
    let mut v: Vec<(String, u64)> = table.iter().map(|&(i, n)| (n.to_string(), u64::from(i))).collect();
    v.sort_by_key(|a| a.0.to_lowercase());
    if none {
        v.insert(0, (NONE.to_string(), 0));
    }
    if !v.iter().any(|(_, i)| *i == u64::from(cur)) {
        let name = more.iter().find(|e| e.0 == cur).map_or_else(|| format!("#{cur}"), |e| e.1.to_string());
        v.insert(0, (name, u64::from(cur)));
    }
    v
}

/// Shows the 48-byte Persona record at `at` under `path`, writing to the copy at `twin` too:
/// flags +0, Persona +2, level +4, trait +6, experience +8, eight skills from +0x0C and five
/// stats from +0x1C. The Persona comes first, as setting it sets the rest.
pub fn record(b: &mut Builder, path: &[&str], at: usize, twin: Option<usize>, kinds: &Kinds) {
    let d = b.d;
    let id = |o: usize| u16::from_le_bytes([d[at + o], d[at + o + 1]]);
    let mut pick = |k: &str, o: usize, table: &[(u16, &str)], more: &[(u16, &str)], none: bool| {
        let path = [path, &[k]].concat();
        if b.pick(&path, at + o, Kind::U16, &options(table, more, none, id(o))).is_some() {
            if let Some(t) = twin {
                b.mirror(&path, t + o);
            }
        }
    };
    if !kinds.personas.is_empty() {
        pick("Persona", 2, kinds.personas, &[], id(2) == 0);
    }
    if !kinds.traits.is_empty() {
        pick("Trait", 6, kinds.traits, &[], true);
    }
    for i in 0..8 {
        pick(&format!("Skill {}", i + 1), 0x0C + 2 * i, kinds.skills, kinds.more_skills, true);
    }
    let mut number = |k: &str, o: usize, kind: Kind, lo: i64, hi: i64| {
        let path = [path, &[k]].concat();
        b.ranged(&path, at + o, kind, lo, hi);
        if let Some(t) = twin {
            b.mirror(&path, t + o);
        }
    };
    number("Level", 4, Kind::U8, 1, 99);
    number("Experience", 8, Kind::I32, 0, MAX_EXP);
    for (i, s) in STATS.into_iter().enumerate() {
        number(s, 0x1C + i, Kind::U8, 1, 99);
    }
}

/// The names of a table by id, for `Links`.
pub fn names(table: &[(u16, &str)]) -> HashMap<u16, String> {
    table.iter().map(|&(i, n)| (i, n.to_string())).collect()
}

pub fn link(doc: &mut TreeDoc, mut links: Links) {
    for base in links.slots.iter().chain(links.levels.iter().map(|l| &l.0)) {
        if let Some(Value::Object(m)) = doc.view.pointer(base) {
            links.original.extend(m.iter().filter(|(_, v)| !v.is_object()).map(|(k, v)| (format!("{base}/{}", esc(k)), v.clone())));
        }
    }
    links.fixed = links.forms.iter().map(|f| format!("/Compendium/{}", esc(f.name))).filter(|p| !doc.editable.contains_key(p)).collect();
    doc.rule(Arc::new(links));
}

/// Puts the starting form of `f` in a 48-byte Persona record, keeping its flags.
pub fn write_form(rec: &mut [u8], f: &Form, curve: Curve) {
    rec[2..].fill(0);
    rec[2..4].copy_from_slice(&f.id.to_le_bytes());
    rec[4] = f.level;
    rec[6..8].copy_from_slice(&f.trait_id.to_le_bytes());
    rec[8..12].copy_from_slice(&(curve(i64::from(f.level)) as u32).to_le_bytes());
    for (i, s) in f.skills.iter().take(8).enumerate() {
        rec[0x0C + 2 * i..0x0E + 2 * i].copy_from_slice(&s.to_le_bytes());
    }
    rec[0x1C..0x21].copy_from_slice(&f.stats);
}
