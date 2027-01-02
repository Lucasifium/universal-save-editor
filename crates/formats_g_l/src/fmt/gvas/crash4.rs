//! Crash Bandicoot 4: It's About Time keeps every value as a short byte array, found by group,
//! owner and key: four bytes are a switch or a whole number, eight are two numbers, and anything
//! else is a text with its length in front.
//!
//! The level values are shown together, one entry for each level.

use super::{Kind, P};
use crate::tree::{child, Rules, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const CLASS: &str = "TfbSaveGame";
const GROUPS: &str = "/SaveGroupNameToSaveGroup";
const OWNERS: &str = "OwnerToSaveCategories";
const KEYS: &str = "CategoryToValueMap";
const VALUE: &str = "CategoryValue";

/// The six gems of a level that its totals count. The colored gems aren't among them.
const GEMS: [&str; 6] = ["WumpaLowPct", "WumpaMediumPct", "WumpaHighPct", "AllCrates", "LowDeaths", "HiddenGem"];
const TOTALS: &str = "Totals";
const LEVELS: &str = "/Levels";
const LIVES: &str = "/Player/Lives";
const WUMPA: &str = "/Player/Wumpa";
/// The counters on screen stop here.
const MOST: i64 = 99;

/// Whether `ptr` is a value kept this way, and its key.
fn key(ptr: &str) -> Option<&str> {
    ptr.strip_prefix(GROUPS)?.strip_suffix(VALUE)?.strip_suffix('/')?.rsplit('/').next()
}

fn plain(b: u8) -> bool {
    (b' '..=b'~').contains(&b)
}

pub(super) fn value(p: &mut P, end: usize, ptr: &str, sizes: &[usize], count_at: usize) -> Option<Value> {
    let key = key(ptr)?;
    let d = p.d.get(p.pos..end)?;
    let word = |at: usize| Some(i32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?));
    match d.len() {
        4 => {
            let named = key.starts_with("ELavaGemType") || key.strip_prefix('b').is_some_and(|k| k.starts_with(|c: char| c.is_ascii_uppercase()));
            if named && matches!(word(0), Some(0 | 1)) {
                let v = p.scalar(Kind::Bool, ptr, sizes).ok()?;
                p.pos = end;
                return Some(v);
            }
            let kind = if key.ends_with("Time") { Kind::F32 } else { Kind::I32 };
            p.scalar(kind, ptr, sizes).ok()
        }
        8 if key == TOTALS => {
            let v = (0..2).map(|i| p.scalar(Kind::I32, &format!("{ptr}/{i}"), sizes)).collect::<Result<_, _>>().ok()?;
            Some(Value::Array(v))
        }
        n => {
            let text = d.get(4..n.checked_sub(1)?)?;
            if word(0) != i32::try_from(n - 4).ok() || d[n - 1] != 0 || !text.iter().copied().all(plain) {
                return None;
            }
            p.scalar(Kind::Str, ptr, &[sizes, &[count_at]].concat()).ok()
        }
    }
}

/// "crash-pirate" as "Crash: Pirate".
fn skin(id: &str) -> Option<String> {
    let (who, what) = id.split_once('-')?;
    let who = match who {
        "crash" => "Crash",
        "coco" => "Coco",
        _ => return None,
    };
    let (first, rest) = what.split_at_checked(1)?;
    Some(format!("{who}: {}{rest}", first.to_uppercase()))
}

/// Puts the levels, the player's counters and the skins at the top. Deaths are only shown.
pub(super) fn lift(p: &mut P, props: &mut Map<String, Value>) {
    let mut to = HashMap::new();
    let (mut levels, mut player, mut skins) = (Map::new(), Map::new(), Map::new());
    let mut walk = |group: &str, put: &mut dyn FnMut(&str, &str, &Value) -> Option<String>| {
        let at = child(&child(GROUPS, group), OWNERS);
        let Some(owners) = props.get_mut(&GROUPS[1..]).and_then(|v| v.pointer_mut(&child(&child("", group), OWNERS))).and_then(Value::as_object_mut) else { return };
        for (owner, v) in owners {
            let at = child(&child(&at, owner), KEYS);
            let Some(keys) = v.get_mut(KEYS).and_then(Value::as_object_mut) else { continue };
            keys.retain(|k, v| {
                let Some(new) = v.get(VALUE).and_then(|v| put(owner, k, v)) else { return true };
                let old = child(&child(&at, k), VALUE);
                for i in 0..v[VALUE].as_array().map_or(0, Vec::len) {
                    to.insert(format!("{old}/{i}"), format!("{new}/{i}"));
                }
                to.insert(old, new);
                false
            });
        }
    };
    let mut level = |owner: &str, k: &str, v: &Value| {
        let k = k.strip_prefix("ELavaGemType::").unwrap_or(k);
        // A level is named by its world and place, a flashback level by its number.
        let is = owner.contains('-') && (owner.starts_with(|c: char| c.is_ascii_digit()) || owner.starts_with("FB-"));
        if !is || v.is_array() != (k == TOTALS) {
            return None;
        }
        let m = levels.entry(owner).or_insert_with(|| Value::Object(Map::new())).as_object_mut()?;
        if m.contains_key(k) {
            return None;
        }
        m.insert(k.into(), v.clone());
        Some(child(&child(LEVELS, owner), k))
    };
    walk("Unlocks", &mut level);
    walk("Player", &mut |owner, k, v| {
        let name = match k {
            "Lives" => "Lives",
            "CollectedWumpa" => "Wumpa",
            _ => return level(owner, k, v),
        };
        if player.contains_key(name) {
            return None;
        }
        player.insert(name.into(), v.clone());
        Some(child("/Player", name))
    });
    walk("Settings", &mut |_, k, v| {
        let name = skin(k).filter(|name| matches!(v.as_str(), Some("Locked" | "UNLOCKED")) && !skins.contains_key(name))?;
        let to = child("/Skins", &name);
        skins.insert(name, v.clone());
        Some(to)
    });
    p.moved(&to);
    p.fixed(&to.into_values().filter(|t| t.ends_with("/DeathCount") || t.ends_with("/DeathCountBZMode")).collect());
    for (name, m) in [("Levels", levels), ("Player", player), ("Skins", skins)] {
        if !m.is_empty() {
            props.insert(name.into(), Value::Object(m));
        }
    }
}

/// A level's totals are how many of its gems are held.
#[derive(Debug)]
struct Counted;

impl Rules for Counted {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let Some((level, gem)) = ptr.strip_prefix(LEVELS).and_then(|_| ptr.rsplit_once('/')) else { return vec![] };
        let (other, mark) = if gem.ends_with("_Bizarro") { (1, "_Bizarro") } else { (0, "") };
        if !GEMS.contains(&gem.trim_end_matches("_Bizarro")) {
            return vec![];
        }
        let total = format!("{level}/{TOTALS}/{other}");
        if view.pointer(&total).is_none() {
            return vec![];
        }
        let held = GEMS.iter().filter(|g| view.pointer(&format!("{level}/{g}{mark}")) == Some(&Value::Bool(true))).count();
        vec![(total, held.into())]
    }
    fn check(&self, ptr: &str, v: &Value, _: &Value) -> Result<(), String> {
        let text = v.as_str().unwrap_or("");
        if ptr == LIVES && !text.parse::<i64>().is_ok_and(|n| (0..=MOST).contains(&n) && n.to_string() == text) {
            return Err(format!("this must be a number from 0 to {MOST}"));
        }
        if ptr.starts_with("/Skins/") && !matches!(text, "Locked" | "UNLOCKED") {
            return Err("must be Locked or UNLOCKED".into());
        }
        // Every text of the game is a plain word, and an empty one would be the number 0.
        if v.is_string() && (text.is_empty() || !text.bytes().all(plain)) {
            return Err(problem!(Letters, "must be plain letters and digits").into());
        }
        Ok(())
    }
}

pub(super) fn finish(doc: &mut TreeDoc) {
    let at = |keys: &[&str]| -> Vec<String> {
        let levels = doc.view.get("Levels").and_then(Value::as_object);
        levels.into_iter().flat_map(|m| m.keys()).flat_map(|l| keys.iter().map(move |k| child(&child(LEVELS, l), k))).collect()
    };
    let relics = at(&["TimeTrialRelic"]);
    doc.limit(&[WUMPA.into()], 0, MOST);
    doc.limit(&relics, 0, 3);
    doc.rule(Arc::new(Counted));
}
