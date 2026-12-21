//! What the Persona saves have in common: a carried Persona is a level, experience, a trait
//! (Persona 5 Royal), eight skills and five stats, and a new one starts from the game's own
//! starting form. These rules keep the values that belong together in step while editing.

use crate::tree::{esc, Rules, TreeDoc};
use serde_json::Value;
use std::collections::HashMap;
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
}

impl Links {
    fn text<'v>(view: &'v Value, ptr: &str) -> Option<&'v str> {
        view.pointer(ptr).and_then(Value::as_str)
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
        if let Some(f) = form {
            out.push((format!("/Compendium/{}", esc(f.name)), true.into()));
        }
        out
    }
}

impl Rules for Links {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let Some((base, key)) = ptr.rsplit_once('/') else { return vec![] };
        let slot = self.slots.iter().any(|s| s == base);
        match key {
            "Persona" if slot => Self::text(view, ptr).map_or(vec![], |name| self.start(base, name)),
            "Level" => {
                let curve = if slot { Some(self.curve) } else { self.levels.iter().find(|l| l.0 == base).map(|l| l.1) };
                match (curve, view.pointer(ptr).and_then(Value::as_i64)) {
                    (Some(c), Some(level)) => vec![(format!("{base}/{}", self.exp_key), c(level).into())],
                    _ => vec![],
                }
            }
            _ => vec![],
        }
    }

    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        let Some((base, key)) = ptr.rsplit_once('/') else { return Ok(()) };
        let slot = self.slots.iter().any(|s| s == base);
        let name = v.as_str().filter(|n| *n != NONE);
        if slot && key == "Persona" {
            if name.is_some() && self.slots.iter().any(|s| s != base && Self::text(view, &format!("{s}/Persona")) == name) {
                return Err("This Persona is already in another slot".into());
            }
            return Ok(());
        }
        if slot && Self::text(view, &format!("{base}/Persona")) == Some(NONE) {
            return Err("Pick a Persona for this slot first".into());
        }
        if key.starts_with("Skill ") && name.is_some() && (1..=8).any(|i| format!("Skill {i}") != key && Self::text(view, &format!("{base}/Skill {i}")) == name) {
            return Err("This Persona already knows that skill".into());
        }
        Ok(())
    }
}

/// The names of a table by id, for `Links`.
pub fn names(table: &[(u16, &str)]) -> HashMap<u16, String> {
    table.iter().map(|&(i, n)| (i, n.to_string())).collect()
}

pub fn link(doc: &mut TreeDoc, links: Links) {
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
