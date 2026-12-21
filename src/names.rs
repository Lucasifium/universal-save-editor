//! Human-friendly labels for save data.
//!
//! * `humanize` turns raw keys like `store.max_hp` or `_partyGold` into "Max HP" / "Party Gold".
//! * For RPG Maker saves we look for the game's data files and pull real names for
//!   variables, switches, items, weapons, armors and actors.

use crate::rpgmaker::{self, Db, Engine, Field, Kind};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Default, Clone)]
pub struct Names {
    /// Exact labels for specific JSON pointers.
    pub by_ptr: HashMap<String, String>,
    /// Hide RPG Maker JsonEx bookkeeping keys (`@c`, `@`) and unwrap `@a` arrays.
    pub hide_meta: bool,
    /// An RPG Maker game's database, for its screen.
    pub db: Option<Arc<Db>>,
    /// Where names were loaded from, for the status bar.
    pub source: Option<PathBuf>,
    /// Top-level sections hidden unless "Show advanced" is on.
    pub advanced: Vec<String>,
    /// Top-level sections shown first, in this order.
    pub priority: Vec<String>,
}

impl Names {
    /// Section layout for RPG Maker saves: player-facing data first, engine state as advanced.
    pub fn rpgmaker_layout(mut self) -> Self {
        self.hide_meta = true;
        self.priority = ["party", "actors", "variables", "switches"].map(String::from).to_vec();
        self.advanced = ["system", "screen", "timer", "map", "player", "selfSwitches"].map(String::from).to_vec();
        self
    }
}

/// Humanize identifier-like keys; leave already-friendly text ("Ren'Py internals") alone.
pub fn friendly_key(key: &str) -> String {
    if key.contains(' ') || key.contains('\'') {
        key.to_string()
    } else {
        humanize(key)
    }
}

/// Is the raw key different enough from its label to be worth showing?
pub fn raw_differs(key: &str, label: &str) -> bool {
    let norm = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let k = norm(key.strip_prefix("store.").unwrap_or(key));
    !norm(label).starts_with(&k) || k.is_empty()
}

/// Display label for the node at `ptr` whose key is `key`.
pub fn node_label(names: &Names, key: &str, ptr: &str, v: &Value) -> String {
    if let Some(n) = names.by_ptr.get(ptr) {
        return n.clone();
    }
    let numeric = !key.is_empty() && key.chars().all(|c| c.is_ascii_digit());
    let base = if numeric { format!("#{key}") } else { friendly_key(key) };
    match object_summary(v) {
        Some(s) if numeric => format!("{base} {s}"),
        Some(s) => format!("{base} \u{2014} {s}"),
        None => base,
    }
}

const ACRONYMS: &[&str] = &["hp", "mp", "sp", "tp", "xp", "ap", "id", "ui", "npc", "atk", "def", "agi", "luk", "mat", "mdf", "exp", "lv", "dlc", "pc"];

/// "store.max_hp" → "Max HP", "_partyGold" → "Party Gold", "selfSwitches" → "Self Switches".
pub fn humanize(key: &str) -> String {
    let key = key.strip_prefix("store.").unwrap_or(key);
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<char> = None;
    for c in key.chars() {
        let boundary = c == '_' || c == '-' || c == ' ' || c == '.';
        let camel = c.is_uppercase() && prev.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit());
        let digit_edge = prev.is_some_and(|p| p.is_ascii_digit() != c.is_ascii_digit() && p.is_alphanumeric());
        if boundary || camel || digit_edge {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            if boundary {
                prev = None;
                continue;
            }
        }
        cur.push(c);
        prev = Some(c);
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    if words.is_empty() {
        return key.to_string();
    }
    words
        .iter()
        .map(|w| {
            let lower = w.to_lowercase();
            if ACRONYMS.contains(&lower.as_str()) {
                lower.to_uppercase()
            } else {
                let mut cs = lower.chars();
                cs.next().map(|f| f.to_uppercase().chain(cs).collect()).unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A short name for an object node: its `name`/`title`/... field, if any.
pub fn object_summary(v: &Value) -> Option<String> {
    let map = v.as_object()?;
    for k in ["name", "_name", "Name", "displayName", "display_name", "title", "_title", "label", "nickname", "_nickname", "Nickname", "Species", "Item"] {
        if let Some(Value::String(s)) = map.get(k) {
            let s = s.trim();
            if !s.is_empty() {
                return Some(s.chars().take(40).collect());
            }
        }
    }
    None
}

// ----------------------------------------------------------- RPG Maker

/// The values of an open RPG Maker save of any version; `None` for any other file.
pub fn rpgmaker_root(content: &crate::formats::Content) -> Option<&Value> {
    match content {
        crate::formats::Content::Json { value, .. } if is_rpgmaker(value) => Some(value),
        crate::formats::Content::Tree(t) if rpgmaker::locate(&t.view).is_some() => Some(&t.view),
        _ => None,
    }
}

pub fn is_rpgmaker(v: &Value) -> bool {
    v.get("party").is_some() && v.get("actors").is_some() && v.get("system").is_some()
}

pub fn find_rpgmaker_data(root: &Value, save_path: &Path) -> Option<PathBuf> {
    rpgmaker::find_data(engine(root), save_path)
}

/// The data folder in a folder the player picked.
pub fn rpgmaker_data_in(root: &Value, picked: &Path) -> Option<PathBuf> {
    rpgmaker::data_in(engine(root), picked)
}

fn engine(root: &Value) -> Engine {
    rpgmaker::locate(root).map_or(Engine::MvMz, |l| l.engine)
}

/// Names for the Values list and the game screen, from the game's data folder.
pub fn rpgmaker_names(root: &Value, data_dir: &Path) -> Names {
    let mut names = Names { source: Some(data_dir.to_path_buf()), ..Default::default() };
    let Some(l) = rpgmaker::locate(root) else { return names.rpgmaker_layout() };
    if l.engine == Engine::MvMz {
        names = names.rpgmaker_layout();
    }
    let db = rpgmaker::load(l.engine, data_dir);
    let first = l.first_id();
    for (list, labels, kind) in [(&l.variables, &db.variables, "Variable"), (&l.switches, &db.switches, "Switch")] {
        let Some(ptr) = list else { continue };
        let len = root.pointer(ptr).and_then(Value::as_array).map_or(0, |a| a.len() as i64);
        for (id, label) in labels.iter().filter(|(id, _)| (first..len + first).contains(*id)) {
            names.by_ptr.insert(format!("{ptr}/{}", id - first), format!("{kind} {id}: {label}"));
        }
    }
    for (list, kind) in [(Some(&l.items), Kind::Item), (l.weapons.as_ref(), Kind::Weapon), (l.armors.as_ref(), Kind::Armor)] {
        let Some((ptr, Value::Object(owned))) = list.and_then(|p| Some((p, root.pointer(p)?))) else { continue };
        for id in owned.keys() {
            if let Some(name) = id.parse().ok().and_then(|n| db.name(kind, n)) {
                names.by_ptr.insert(crate::tree::child(ptr, id), format!("{name}  (#{id})"));
            }
        }
    }
    for a in &l.actors {
        let own = root.pointer(&l.field(root, &a.base, Field::Name)).and_then(Value::as_str).filter(|n| !n.is_empty() && !n.starts_with('<'));
        if let Some(name) = own.or_else(|| db.actors.get(&a.id).map(|e| e.name.as_str())).filter(|n| !n.is_empty()) {
            names.by_ptr.insert(a.base.clone(), format!("Actor {}: {name}", a.id));
        }
    }
    if let Some((ptr, Value::Array(members))) = l.members.as_ref().and_then(|p| Some((p, root.pointer(p)?))) {
        for (i, m) in members.iter().enumerate() {
            if let Some(e) = m.as_i64().and_then(|id| db.actors.get(&id)) {
                names.by_ptr.insert(format!("{ptr}/{i}"), format!("Party slot {}: {}", i + 1, e.name));
            }
        }
    }
    let fixed = [(l.gold.clone(), "Gold"), (l.steps.clone(), "Steps taken")].into_iter().chain(l.counters.iter().map(|(n, p)| (p.clone(), *n)));
    for (ptr, label) in fixed.filter(|(p, _)| root.pointer(p).is_some()) {
        names.by_ptr.insert(ptr, label.to_string());
    }
    names.db = Some(Arc::new(db));
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn humanizes() {
        assert_eq!(humanize("store.max_hp"), "Max HP");
        assert_eq!(humanize("_partyGold"), "Party Gold");
        assert_eq!(humanize("selfSwitches"), "Self Switches");
        assert_eq!(humanize("chapter2_done"), "Chapter 2 Done");
        assert_eq!(humanize("gold"), "Gold");
    }
}
