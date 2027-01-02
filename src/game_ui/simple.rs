//! Table-driven screens for games whose save is a plain tree (JSON and the like): each game is
//! a `Spec` (how to recognise its save, which values go in which panel, which item lists to
//! show with names, and which stacks a "Max crafting materials" button may raise).
//!
//! Values are found by pointer and simply left out when a save doesn't have them.

use crate::i18n::{tr, tr_any};
use super::long_rows::{self, LongRows};
use super::{columns, hero, panel, GameCtx};
use crate::play_time;
use eframe::egui::{self, Color32, Ui};
use serde_json::Value;
use std::collections::HashSet;

pub mod choices;
mod classic_specs;
pub mod cuphead_ids;
pub mod gungeon_flags;
pub mod crosscode_ids;
pub mod hyper_light_ids;
pub mod messenger_ids;
pub mod monster_train_ids;
pub mod hellpoint_ids;
pub mod evil_west_ids;
pub mod nuclear_throne_ids;
pub mod into_the_breach_ids;
pub mod wasteland2_ids;
pub mod minecraft_dungeons_2_ids;
pub mod minecraft_dungeons_ids;
pub mod momodora_ids;
pub mod wizard_ids;
pub mod dave_ids;
pub mod mortal_shell_2_ids;
pub mod schedule1_ids;
pub mod team_cherry_ids;
pub mod families;
mod defs;
#[cfg(test)]
mod new_game_tests;
pub mod new_specs;
mod owned;
pub mod picks;
mod plain;
pub(crate) mod sts2_ids;
mod hardpc_specs;
mod ps_specs;
mod ps2_specs;
mod retro_specs;
mod layout_specs;
mod n64_specs;
mod spec_texts;
mod specs;
mod specs_more;
mod specs_np3;
mod words;
pub use specs::SPECS;

/// Every spec: the main list, then the games added in `specs_more.rs`, then the data files.
pub fn all() -> &'static [&'static Spec] {
    static ALL: std::sync::OnceLock<Vec<&'static Spec>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<&'static Spec> = SPECS.iter().chain(specs_more::MORE.iter()).chain(specs_np3::NP3.iter()).chain(classic_specs::CLASSIC.iter()).collect();
        // The games described in data/games come last.
        all.extend(defs::load().into_iter().map(|s| &*Box::leak(Box::new(s))));
        all
    })
}

/// A panel of labelled values: `(label, pointer)`.
pub struct Section {
    pub title: &'static str,
    pub rows: &'static [(&'static str, &'static str)],
}

/// How the items of a list are stored.
pub enum Shape {
    /// An array of objects: `id_key` names the item, `qty_keys[0]` is the count the screen
    /// edits and the others (a reserved or unreserved copy) are kept equal to it.
    /// `empty` lists ids that mark an unused slot (a fixed-size item box); those entries are
    /// left off the screen.
    Array { id_key: &'static str, qty_keys: &'static [&'static str], empty: &'static [&'static str] },
    /// An object of `name: count` (the name is the id).
    Map,
    /// An object of records keyed by id, each holding its count under `qty_key`; or an array with
    /// a fixed place for every item, where the ids in `names` are the places.
    Records { qty_key: &'static str },
    /// An object of numbered slots, each naming its item under `id_key` with the count under `qty_key`.
    Slots { id_key: &'static str, qty_key: &'static str },
    /// An array of text ids, one per thing owned (`["RB01", "RB04"]`), shown as ticks by name
    /// (see `owned.rs`). `free` are the ids the screen may add or take out; any other owned id
    /// (a story or quest item) is shown only. `keep` are pointers of arrays or slots (what is worn) whose
    /// ids can't be taken out.
    Ids { free: &'static [&'static str], keep: &'static [&'static str] },
}

/// The "Max crafting materials" button of a list.
pub struct Max {
    /// Ids (or names, for a map) of the plain crafting materials the button may raise;
    /// "*" when the reader puts nothing else in the list.
    pub ids: &'static [&'static str],
    pub cap: i64,
    /// Caps of single ids that differ from `cap`.
    pub caps: &'static [(&'static str, i64)],
    /// True when no public source states the cap and it is an estimate.
    pub estimate: bool,
    /// The button's own text ("Max all" for gifts and the like); empty reads "Max crafting materials".
    pub label: &'static str,
    /// What the button does, for its hover text.
    pub about: &'static str,
}

impl Max {
    fn takes(&self, id: &str) -> bool {
        self.ids.contains(&"*") || self.ids.contains(&id)
    }
}

pub struct List {
    pub title: &'static str,
    pub path: &'static str,
    pub shape: Shape,
    /// `(id, name)`; ids without a name are shown as "Item <id>". In a map, ids that start
    /// with an entry whose name is empty are left out.
    pub names: &'static [(&'static str, &'static str)],
    pub max: Option<Max>,
}

/// Max buttons of tables: `(game screen, table title, the table's rows read as a list)`.
const TABLE_MAX: &[(&str, &str, List)] = &[("Moonlighter", "Backpack", specs::MOONLIGHTER_BACKPACK), ("Final Fantasy VIII", "Items in the bag", ps_specs::FF8_BAG)];

/// An array of objects shown as a table, one row each (dwellers, party members…).
pub struct Table {
    pub title: &'static str,
    pub path: &'static str,
    /// Pointers inside an entry whose text makes up the row's name. `/^keys` takes the text at
    /// the same place in the list `keys` beside the table instead (a dictionary saved as two lists).
    pub name: &'static [&'static str],
    /// Editable columns: `(heading, pointer inside the entry)`.
    pub cols: &'static [(&'static str, &'static str)],
    /// Only rows whose name is one of these (empty: every row); a name starting with `!` leaves that row out.
    pub only: &'static [&'static str],
    /// `(text, name)`: names for rows whose name text is an id.
    pub names: &'static [(&'static str, &'static str)],
}

pub struct Spec {
    pub name: &'static str,
    pub tab: &'static str,
    /// One of `theme::GAME_COLORS` (empty: picked by the name).
    pub color: &'static str,
    /// The kind name the reader gives the save (`None`: a plain JSON save).
    pub kind: Option<&'static str>,
    /// Pointers that must all exist for the save to be this game's.
    pub markers: &'static [&'static str],
    /// One line on what can be edited here, under the game's name.
    pub subtitle: &'static str,
    /// Where the save is, behind "Where is this file?".
    pub place: &'static str,
    /// Something the player must know about this game's save, above the values.
    pub note: &'static str,
    /// Big editable figures at the top: `(caption, pointer)`.
    pub tiles: &'static [(&'static str, &'static str)],
    pub sections: &'static [Section],
    pub lists: &'static [List],
    pub tables: &'static [Table],
}

/// Its packed saves (1.5 and later) read as the same tree as its JSON ones, so one spec has both.
const COTL: &str = "Cult of the Lamb";
/// Kept as JSON by some versions and packed by others, with the same names in both.
const OUTER_WILDS: &str = "Outer Wilds";

/// Saves that look like a game's but aren't for its screen: the screen's name, and a place only the
/// others have (a newer game with the same layout; Overcooked! 2 on the Switch, whose files hold a
/// checksum of their own).
const OTHER_SAVES: [(&str, &str); 2] = [("Journey to the Savage Planet", "/SaveGameData/HomeSaveData"), ("Overcooked! 2", "/^m_Keys=CRC32/m_Entries")];

impl Spec {
    pub(crate) fn matches(&self, kind: &str, root: &Value) -> bool {
        let kind_ok = match self.kind {
            Some(k) => kind == k,
            None => kind == "JSON" || (kind == crate::fmt::cotl::KIND && self.name == COTL) || (kind == ".NET BinaryFormatter (GameSave)" && self.name == OUTER_WILDS) || (kind == "JSON (relaxed)" && self.name == "MiChangSheng"),
        };
        kind_ok
            && self.markers.iter().all(|m| root.pointer(&resolve(root, m)).is_some())
            && !OTHER_SAVES.iter().any(|(name, place)| self.name == *name && root.pointer(&resolve(root, place)).is_some())
    }
}

/// Touhou Luna Nights: 1,000 lines of numbers and text, with the time of the save on line 107.
/// Any other long list has those places too.
fn is_luna_nights(root: &Value) -> bool {
    let time = |v: &Value| v.as_str().is_some_and(|t| t.contains(':'));
    root.as_array().is_some_and(|a| a.len() == 1000 && time(&a[107]) && a.iter().all(|v| v.is_number() || v.is_string()))
}

/// Is the value at `ptr` one that tells this game's saves from another game's (`=?Name=Gold` in a
/// marker)? Changing it would make the save open without its screen the next time.
pub fn names_the_game(i: u16, root: &Value, ptr: &str) -> bool {
    let Some(spec) = all().get(usize::from(i)) else { return false };
    let Some(last) = ptr.rsplit_once('/').map(|(_, l)| l.replace("~1", "/").replace("~0", "~")) else { return false };
    let text = match root.pointer(ptr) {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => return false,
    };
    spec.markers.iter().flat_map(|m| m.split('/')).filter_map(|seg| seg.strip_prefix("=?")?.split_once('=')).any(|(field, want)| field.replace("~1", "/") == last && want.replace("~1", "/") == text)
}

/// Index of the spec that recognises this save.
pub fn detect(kind: &str, root: &Value) -> Option<u16> {
    // Places in a list ("/118") say less than names do, so a game known only by those comes last.
    let numbered = |s: &Spec| s.markers.iter().all(|m| m.bytes().all(|b| b == b'/' || b.is_ascii_digit()));
    let find = |last: bool| all().iter().position(|s| numbered(s) == last && s.matches(kind, root) && (!last || s.markers.is_empty() || is_luna_nights(root)));
    find(false).or_else(|| find(true)).map(|i| i as u16)
}

/// The other games whose screen fits this save as well as `picked` does (one entry a game: some
/// have a screen for each of their files).
pub fn others(kind: &str, root: &Value, picked: u16) -> Vec<u16> {
    let numbered = |s: &Spec| s.markers.iter().all(|m| m.bytes().all(|b| b == b'/' || b.is_ascii_digit()));
    let specs = all();
    let mut names = vec![specs[picked as usize].name];
    let mut out = vec![];
    for (i, s) in specs.iter().enumerate() {
        if !names.contains(&s.name) && !numbered(s) && s.matches(kind, root) {
            names.push(s.name);
            out.push(i as u16);
        }
    }
    out
}

pub fn game_name(i: u16) -> &'static str {
    all()[i as usize].name
}

pub fn tab_label(i: u16) -> &'static str {
    all()[i as usize].tab
}

/// The places of the save's years and seeds, which are shown without digit groups.
pub fn plain_numbers(i: u16, root: &Value) -> Vec<String> {
    plain::of(all()[i as usize].name, root)
}

/// The keys an RE Engine manager keeps its hash under (newer games `_Hash`, older ones `Hash`).
static HASH_KEYS: [&str; 2] = ["_Hash", "Hash"];

/// Resolves the extra steps in a spec pointer.
///
/// - `@<hash>`: inside an array of managers that each carry a `_Hash` or `Hash` (RE Engine
///   saves, whose lists change order between saves), the entry whose hash is that number.
/// - `=name`: the entry whose `key` (or XML `key` / `identifier` attribute, or RE Engine
///   `SaveGuid`) is that name or number; `=?name=value` looks at the field `name` instead.
///   On an object `=?name=value` stays where it is, and leads nowhere when the field differs.
/// - `$`: the last entry (a save that keeps every finished day). An XML list of one reads as
///   the entry itself, so on an object the step is skipped. `$?name` is the last entry that
///   holds `name` (`$?a~1b`: `b` inside its `a`), for a save that notes only what changed.
/// - `+1`: the entry after the one just found (`/=?key=gold/+1` in a list that puts a name and
///   its number in two entries).
/// - `**`: the first object at any depth below (depth first, in file order) that holds the
///   next step; `**/?name` stops at that object, so `/**/?_RankPoint/_Rank` is the `_Rank`
///   next to a `_RankPoint`. RE Engine saves keep their managers in lists whose order and
///   nesting differ between games, versions and saves; a field with a distinctive name is
///   found wherever it is.
/// - `*.name`: on an object, the first key that ends in `.name`, for games that put the save
///   slot's number in front of every key.
pub fn resolve(root: &Value, p: &str) -> String {
    if !p.contains("/@") && !p.contains("/=") && !p.contains("/**/") && !p.contains("/^") && !p.contains("/$/") && !p.contains("/$?") && !p.ends_with("/$") && !p.contains("/*.") {
        return p.to_string();
    }
    if p.contains("/**/") {
        return deep::resolve_cached(root, p);
    }
    resolve_steps(root, p)
}

fn resolve_steps(root: &Value, p: &str) -> String {
    let mut out = String::new();
    let mut cur = Some(root);
    let segs: Vec<&str> = p.split('/').skip(1).collect();
    let mut i = 0;
    while i < segs.len() {
        let seg = segs[i];
        if seg == "**" {
            let Some(next) = segs.get(i + 1) else { return "/\u{0}no such entry".to_string() };
            // `**/?name`: stop at the object holding `name` instead of stepping into it, so a
            // sibling can be named next (two objects with a field of the same name).
            let (key, stop) = match next.strip_prefix('?') {
                Some(k) => (k, true),
                None => (*next, false),
            };
            let key = key.replace("~1", "/").replace("~0", "~");
            let Some((path, found)) = cur.and_then(|c| deep::find(c, &key, 0)) else {
                return "/\u{0}no such entry".to_string();
            };
            for k in path {
                out.push('/');
                out.push_str(&k);
            }
            cur = Some(found);
            i += if stop { 2 } else { 1 };
            continue;
        }
        // `^names=wanted/values`: two arrays side by side. The entry of `values` at the place
        // where `names` holds `wanted`.
        if let Some((names, wanted)) = seg.strip_prefix('^').and_then(|s| s.split_once('=')) {
            let at = cur.and_then(|c| c.get(names)).and_then(Value::as_array).and_then(|a| a.iter().position(|v| v.as_str() == Some(wanted)));
            let (Some(at), Some(values)) = (at, segs.get(i + 1)) else { return "/\u{0}no such entry".to_string() };
            out.push_str(&format!("/{values}/{at}"));
            cur = cur.and_then(|c| c.get(*values)).and_then(|a| a.get(at));
            i += 2;
            continue;
        }
        // `=?name=value` on a record rather than a list: go on only if the record holds that value.
        if let (Some(rest), Some(v)) = (seg.strip_prefix("=?"), cur.filter(|c| c.is_object() && c.get(seg.replace("~1", "/")).is_none())) {
            let (k, want) = rest.split_once('=').unwrap_or((rest, ""));
            if !holds(v, k, want) {
                return "/\u{0}no such entry".to_string();
            }
            i += 1;
            continue;
        }
        if let Some(suffix) = seg.strip_prefix('*').filter(|s| s.starts_with('.')) {
            let found = cur.and_then(Value::as_object).and_then(|o| o.iter().find(|(k, _)| k.ends_with(suffix)));
            let Some((key, value)) = found else { return "/\u{0}no such entry".to_string() };
            out.push('/');
            out.push_str(&key.replace('~', "~0").replace('/', "~1"));
            cur = Some(value);
            i += 1;
            continue;
        }
        // `+1`: the entry after the one just found, for a list of a name and then its number.
        if seg == "+1" {
            let next = out.rsplit_once('/').and_then(|(list, at)| Some(format!("{list}/{}", at.parse::<usize>().ok()? + 1)));
            let Some(next) = next else { return "/\u{0}no such entry".to_string() };
            cur = root.pointer(&next);
            out = next;
            i += 1;
            continue;
        }
        if seg == "$" && cur.is_some_and(Value::is_object) {
            i += 1;
            continue;
        }
        let seg = match (seg.strip_prefix('@').and_then(|h| h.parse::<u64>().ok()), cur) {
            (None, Some(Value::Array(a))) if seg == "$" => match a.len() {
                0 => return "/\u{0}no such entry".to_string(),
                n => (n - 1).to_string(),
            },
            (None, Some(Value::Array(a))) if seg.starts_with("$?") => {
                let holds = format!("/{}", seg[2..].replace("~1", "/"));
                match a.iter().rposition(|e| e.pointer(&holds).is_some()) {
                    Some(i) => i.to_string(),
                    None => return "/\u{0}no such entry".to_string(),
                }
            }
            (Some(h), Some(Value::Array(a))) => match a.iter().position(|e| HASH_KEYS.iter().any(|k| e.get(*k).and_then(Value::as_u64) == Some(h))) {
                Some(i) => i.to_string(),
                None => return "/\u{0}no such entry".to_string(),
            },
            // `=?name=value`: the entry whose `name` holds that text or number.
            (None, Some(Value::Array(a))) if seg.starts_with("=?") => {
                let (k, want) = seg[2..].split_once('=').unwrap_or((&seg[2..], ""));
                let want = want.replace("~1", "/").replace("~0", "~");
                match a.iter().position(|e| holds(e, k, &want)) {
                    Some(i) => i.to_string(),
                    None => return "/\u{0}no such entry".to_string(),
                }
            }
            // `=name`: the entry whose `key` (or XML `key` / `identifier` attribute, or RE Engine
            // `SaveGuid`) is that name or number (database tables of key/data rows).
            (None, Some(Value::Array(a))) if seg.starts_with('=') => match a.iter().position(|e| {
                ["key", "Key", "@key", "@identifier", "@xsi:type", "SaveGuid"].iter().any(|k| match e.get(*k) {
                    Some(Value::String(t)) => t == &seg[1..],
                    Some(n @ Value::Number(_)) => n.to_string() == seg[1..],
                    _ => false,
                })
            }) {
                Some(i) => i.to_string(),
                None => return "/\u{0}no such entry".to_string(),
            },
            _ => seg.to_string(),
        };
        cur = match cur {
            Some(Value::Array(a)) => seg.parse::<usize>().ok().and_then(|i| a.get(i)),
            Some(v) => v.get(seg.replace("~1", "/").replace("~0", "~")),
            None => None,
        };
        out.push('/');
        out.push_str(&seg);
        i += 1;
    }
    out
}

/// The `**` step: a depth-first search, cached per save because screens resolve their
/// pointers on every frame and an RE Engine save holds tens of thousands of values.
mod deep {
    use serde_json::Value;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// Deeper than any save seen; keeps a malformed tree from running away.
    const MAX_DEPTH: usize = 64;

    /// The escaped steps from `v` to the first object (`v` itself included) holding `key`,
    /// and that object.
    pub(super) fn find<'a>(v: &'a Value, key: &str, depth: usize) -> Option<(Vec<String>, &'a Value)> {
        if depth > MAX_DEPTH {
            return None;
        }
        match v {
            Value::Object(m) => {
                if m.contains_key(key) {
                    return Some((vec![], v));
                }
                m.iter().find_map(|(k, c)| {
                    find(c, key, depth + 1).map(|(mut p, f)| {
                        p.insert(0, crate::json_view::pointer_escape(k));
                        (p, f)
                    })
                })
            }
            Value::Array(a) => a.iter().enumerate().find_map(|(i, c)| {
                find(c, key, depth + 1).map(|(mut p, f)| {
                    p.insert(0, i.to_string());
                    (p, f)
                })
            }),
            _ => None,
        }
    }

    /// What tells one save from another at the same address, and a save before and after an
    /// entry is added: the names and sizes of everything in its first few levels (a few
    /// hundred values even in the largest save, against the whole tree a search walks).
    fn fingerprint(root: &Value) -> (usize, u64) {
        use std::hash::{Hash, Hasher};
        fn walk(v: &Value, depth: usize, h: &mut std::collections::hash_map::DefaultHasher, n: &mut usize) {
            *n += 1;
            match v {
                Value::Object(o) => {
                    o.len().hash(h);
                    if depth < 3 {
                        for (k, c) in o {
                            k.hash(h);
                            walk(c, depth + 1, h, n);
                        }
                    }
                }
                Value::Array(a) => {
                    a.len().hash(h);
                    if depth < 3 {
                        a.iter().for_each(|c| walk(c, depth + 1, h, n));
                    }
                }
                _ => {}
            }
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let mut n = 0;
        walk(root, 0, &mut h, &mut n);
        (n, h.finish())
    }

    thread_local! {
        static CACHE: RefCell<HashMap<(usize, (usize, u64), String), String>> = RefCell::new(HashMap::new());
    }

    pub(super) fn resolve_cached(root: &Value, p: &str) -> String {
        let key = (root as *const Value as usize, fingerprint(root), p.to_string());
        if let Some(hit) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
            // A found pointer must still lead somewhere (values change, structure rarely).
            if hit.starts_with("/\u{0}") || root.pointer(&hit).is_some() {
                return hit;
            }
        }
        let out = super::resolve_steps(root, p);
        CACHE.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() > 4096 {
                c.clear();
            }
            c.insert(key, out.clone());
        });
        out
    }
}

/// Whether the field `key` of `v` is the text or number `want`.
fn holds(v: &Value, key: &str, want: &str) -> bool {
    // `value~1#text` looks at the text inside `value`.
    // In a list, `key` is a place (`=?0=gold` finds a pair that starts with "gold").
    let field = if key.contains("~1") || v.is_array() { v.pointer(&format!("/{}", key.replace("~1", "/"))) } else { v.get(key) };
    field.is_some_and(|x| x.as_str().map_or_else(|| x.to_string() == want, |s| s == want))
}

/// The rows of a table whose path has a `*` step: `/chests/*/items` is every item of every chest.
/// `*!name` leaves out the entries whose key starts with `name`, and `*?key=value` keeps only
/// those holding that value. `*?team=@teams?own=1#id` keeps those whose `team` is the `id` of an
/// entry of the top-level list `teams` whose `own` is 1. A `/` at the end lists what each entry
/// holds itself (`/journal/*/`). More `*` steps go further down (`/wagons/*/chests/*/items`).
/// Returns the path before the `*` and each row's pointer from there.
fn nested_rows(root: &Value, path: &str) -> Option<(String, Vec<String>)> {
    let (base, step) = path.split_once("/*").filter(|(_, step)| !step.starts_with('*'))?;
    let (step, rest) = step.split_at(step.find('/').unwrap_or(step.len()));
    let own = rest == "/";
    let rest = rest.trim_end_matches('/');
    // `=@list?key=value#id`: the ids of the entries of another list that hold the value.
    let picked: Option<Vec<&Value>> = step.split_once("=@").and_then(|(_, from)| {
        let (list, rule) = from.split_once('?')?;
        let (k, rule) = rule.split_once('=')?;
        let (want, id) = rule.split_once('#')?;
        Some(root.get(list)?.as_array()?.iter().filter(|e| holds(e, k, want)).filter_map(|e| e.get(id)).collect())
    });
    let keep = |key: &str, v: &Value| match (step.strip_prefix('!'), step.strip_prefix('?').and_then(|s| s.split_once('='))) {
        (Some(prefix), _) => !key.starts_with(prefix),
        (_, Some((k, _))) if picked.is_some() => v.get(k).is_some_and(|x| picked.as_ref().is_some_and(|ids| ids.contains(&x))),
        (_, Some((k, want))) => holds(v, k, want),
        _ => true,
    };
    let mut rows = vec![];
    for (key, v) in children(root.pointer(base)?) {
        if !keep(&key, v) {
            continue;
        }
        if rest.is_empty() && !own {
            rows.push(key);
        } else if let Some((base, inner)) = nested_rows(v, rest) {
            rows.extend(inner.into_iter().map(|k| format!("{key}{base}/{k}")));
        } else if let Some(inner) = v.pointer(rest) {
            rows.extend(children(inner).into_iter().map(|(k, _)| format!("{key}{rest}/{k}")));
        }
    }
    Some((base.to_string(), rows))
}

#[cfg(test)]
pub(crate) fn table_rows(root: &Value, path: &str) -> usize {
    nested_rows(root, path).map_or(0, |(_, rows)| rows.len())
}

/// The objects in an array or an object, each with its pointer step.
fn children(v: &Value) -> Vec<(String, &Value)> {
    match v {
        Value::Array(a) => a.iter().enumerate().filter(|(_, x)| x.is_object()).map(|(i, x)| (i.to_string(), x)).collect(),
        Value::Object(o) => o.iter().filter(|(_, x)| x.is_object()).map(|(k, x)| (crate::json_view::pointer_escape(k), x)).collect(),
        _ => vec![],
    }
}

/// A table row's pointer; an empty key is the table's own element (a single row).
/// A column whose pointer holds `{row}` starts at the top of the save, for saves that keep one
/// list per value (everyone's money, everyone's level) rather than one record per person.
fn cell_path(t_path: &str, key: &str, k: &str) -> String {
    if k.contains("{row}") {
        k.replace("{row}", key)
    } else if key.is_empty() {
        format!("{t_path}{k}")
    } else {
        format!("{t_path}/{key}{k}")
    }
}

fn qty_path(base: &str, i: usize, key: &str) -> String {
    // A key that starts with "/" is a pointer inside the entry (an item record nested in the entry).
    if key.starts_with('/') {
        return format!("{base}/{i}{key}");
    }
    format!("{base}/{i}/{}", crate::json_view::pointer_escape(key))
}

/// A field of an array entry: plain key, or a pointer inside the entry when it starts with "/".
fn field<'a>(e: &'a Value, key: &str) -> Option<&'a Value> {
    if key.starts_with('/') {
        e.pointer(key)
    } else {
        e.get(key)
    }
}

/// Puts a field into a new array entry, nesting objects for a pointer key.
#[cfg(test)]
fn put_field(o: &mut serde_json::Map<String, Value>, key: &str, v: Value) {
    match key.strip_prefix('/').and_then(|k| k.split_once('/')) {
        Some((head, rest)) => {
            let inner = o.entry(head.to_string()).or_insert_with(|| serde_json::json!({}));
            put_field(inner.as_object_mut().unwrap(), &format!("/{rest}"), v);
        }
        None => {
            o.insert(key.trim_start_matches('/').to_string(), v);
        }
    }
}

/// What one list entry is: (id as text, pointer of its count).
fn entries(cx: &GameCtx, l: &List) -> Vec<(String, String)> {
    let path = resolve(cx.root, l.path);
    let l_path = path.as_str();
    let Some(v) = cx.get(l_path) else { return vec![] };
    match (&l.shape, v) {
        (Shape::Array { id_key, qty_keys, empty }, Value::Array(a)) => a
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let id = match field(e, id_key)? {
                    Value::String(s) => s.clone(),
                    n => n.as_i64().map(|n| n.to_string()).or_else(|| n.as_f64().map(|f| f.to_string()))?,
                };
                if empty.contains(&id.as_str()) {
                    return None;
                }
                field(e, qty_keys[0])?.as_f64()?;
                Some((id, qty_path(l_path, i, qty_keys[0])))
            })
            .collect(),
        (Shape::Map, Value::Object(m)) => m
            .iter()
            // "@c" and "@r" are RPG Maker MV's object-reference markers, not items. The attributes
            // of an XML entry start with "@" too, so those show when the list names them.
            .filter(|(k, v)| v.is_number() && (!k.starts_with('@') || l.names.iter().any(|(id, _)| id == k)))
            // A start of an id with no name at all leaves those rows out.
            .filter(|(k, _)| !l.names.iter().any(|(id, name)| name.is_empty() && class_name(k).starts_with(id)))
            .map(|(k, _)| (k.clone(), format!("{}/{}", l_path, crate::json_view::pointer_escape(k))))
            .collect(),
        // A list with a fixed place for every item: the id is the place.
        (Shape::Records { qty_key }, Value::Array(a)) => l
            .names
            .iter()
            .filter(|(i, _)| i.parse::<usize>().ok().and_then(|i| a.get(i)?.get(*qty_key)).is_some_and(Value::is_number))
            .map(|(i, _)| (i.to_string(), format!("{l_path}/{i}/{}", crate::json_view::pointer_escape(qty_key))))
            .collect(),
        (Shape::Records { qty_key }, Value::Object(m)) => m
            .iter()
            .filter(|(_, v)| v.get(*qty_key).is_some_and(|n| n.is_number()))
            .map(|(k, _)| (k.clone(), format!("{}/{}/{}", l_path, crate::json_view::pointer_escape(k), crate::json_view::pointer_escape(qty_key))))
            .collect(),
        (Shape::Slots { id_key, qty_key }, Value::Object(m)) => m
            .iter()
            .filter(|(_, v)| v.get(*qty_key).is_some_and(|n| n.is_number()))
            .filter_map(|(k, v)| Some((v.get(*id_key)?.as_str()?.to_string(), format!("{}/{}/{}", l_path, crate::json_view::pointer_escape(k), crate::json_view::pointer_escape(qty_key)))))
            .collect(),
        _ => vec![],
    }
}

fn name_of(l: &List, id: &str) -> String {
    // A list holds the game's own item codes; a map holds names the reader made.
    let code = !matches!(l.shape, Shape::Map) && id.bytes().all(|b| b.is_ascii_alphanumeric());
    // Several of one item are told apart by the number after it: "ammo_9x18_fmj (box 12)".
    if let Some((of, n)) = id.strip_suffix(')').and_then(|s| s.rsplit_once(" (")).filter(|(of, _)| of.contains('_') && !of.contains(' ')) {
        return format!("{} ({})", name_of(l, of), n.trim_start_matches("box "));
    }
    // A map keyed by names (a binary save read by name) needs no table of names.
    if l.names.is_empty() && (matches!(l.shape, Shape::Map) || id.parse::<f64>().is_err()) {
        return if let Some(name) = readable_id(id) {
            name
        } else if id.starts_with('/') {
            short_item_name(id)
        } else if code || id.contains('_') && !id.contains(' ') && id.starts_with(|c: char| c.is_ascii_alphabetic()) {
            // "Item_0215" too.
            in_words(id)
        } else {
            capital(id)
        };
    }
    if let Some(name) = named_in_words(l.names, id) {
        return name;
    }
    // Text ids (a game's own item names) read well in words; numeric ids get "Item <id>".
    l.names.iter().find(|(i, _)| *i == id).map_or_else(
        || if id.parse::<f64>().is_ok() { format!("Item {id}") } else { readable_id(id).unwrap_or_else(|| capital(&if code { in_words(id) } else { short_item_name(id) })) },
        |(_, n)| n.to_string(),
    )
}

/// A plain word in small letters with its first one large, so a list of ids reads like the others.
pub(super) fn capital(id: &str) -> String {
    if !id.bytes().all(|b| b.is_ascii_lowercase() || b == b' ') {
        return id.to_string();
    }
    let mut c = id.chars();
    c.next().map_or_else(String::new, |f| f.to_ascii_uppercase().to_string() + c.as_str())
}

/// The class an Unreal path ends with: `/Game/Ammo/Pistol.Pistol_C` is `Pistol`.
fn class_name(id: &str) -> &str {
    let Some(path) = id.strip_prefix("/Game/") else { return id };
    let file = path.rsplit('/').next().unwrap_or(path);
    file.split('.').next().unwrap_or(file)
}

/// Names that end with `["*", "words"]` have every other id written out in words
/// (`HERB_GODSBEARD_01` is "Herb godsbeard 01"). In a row named by two fields the second
/// can be such an id: "Ann ScoundrelID" is "Ann (Scoundrel)".
fn named_in_words(names: &[(&str, &str)], id: &str) -> Option<String> {
    let known = |id: &str| names.iter().find(|(i, _)| *i == id).map(|(_, n)| n.to_string());
    known("*")?;
    if let Some(name) = known(id) {
        return Some(name);
    }
    let id = class_name(id);
    known(id).or_else(|| id.rsplit_once(' ').and_then(|(who, id)| Some(format!("{who} ({})", known(id)?)))).or_else(|| {
        let coded = !id.contains(' ') && id.chars().any(char::is_alphabetic);
        coded.then(|| super::words(id))
    })
}

/// A name without the colour and weight tags some games keep around it:
/// `<color=#008000ff>Shotgun</color>` is "Shotgun".
fn without_markup(name: String) -> String {
    let name = if name.contains("&quot;") { name.replace("&quot;", "\"") } else { name };
    if !name.contains("</") {
        return name;
    }
    let mut out = String::new();
    let mut rest = name.as_str();
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let tag = rest[1..].strip_prefix('/').unwrap_or(&rest[1..]);
        let tagged = ["color=", "color>", "size=", "size>", "b>", "i>"].iter().any(|t| tag.starts_with(t));
        match rest.find('>').filter(|_| tagged) {
            Some(end) => rest = &rest[end + 1..],
            None => {
                out.push('<');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// Compares names the way a person sorts them: letters without regard to case, and runs of
/// digits by their value ("Slot 2" before "Slot 10").
pub(crate) fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        n.push(c);
                        it.next();
                    }
                    n
                };
                let (m, n) = (take(&mut x), take(&mut y));
                let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                let o = m.len().cmp(&n.len()).then_with(|| m.cmp(n));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// Sets a list entry's count, and its mirrored copies.
fn set_count(cx: &mut GameCtx, l: &List, count_path: &str, v: Value) {
    if let Shape::Array { qty_keys, .. } = &l.shape {
        if qty_keys[0].starts_with('/') {
            // Pointer keys: a copy follows the count only while it equals it (a grenade's
            // charges are not its count).
            let old = cx.get(count_path).cloned();
            if let Some(base) = count_path.strip_suffix(qty_keys[0]) {
                for k in qty_keys.iter().skip(1) {
                    let p = format!("{base}{k}");
                    if cx.get(&p).is_some() && cx.get(&p).cloned() == old {
                        cx.set(&p, v.clone());
                    }
                }
            }
        } else if let Some((base, _)) = count_path.rsplit_once('/') {
            for k in qty_keys.iter().skip(1) {
                let p = format!("{base}/{}", crate::json_view::pointer_escape(k));
                if cx.get(&p).is_some() {
                    cx.set(&p, v.clone());
                }
            }
        }
    }
    cx.set(count_path, v);
}

/// The name a table row is shown with. A table with a names table shows an id it has no name
/// for as "Item <id>": its name text is the id, once empty fields (`0`, `-1`) are left out, so
/// Resident Evil 2's "15 -1" (an item) and "0 21" (a weapon) give "Item 15" and "Item 21".
/// Where the text naming a table's row is: inside its entry, or in the list beside the table.
fn name_path(root: &Value, table: &str, key: &str, name: &str) -> String {
    match name.strip_prefix("/^").zip(table.rsplit_once('/')) {
        Some((names, (beside, _))) => format!("{beside}/{names}/{key}"),
        None => resolve(root, &cell_path(table, key, name)),
    }
}

fn table_row_name(t: &Table, name: String) -> String {
    // A whole number some engines store as a decimal: id 31.0 is id 31.
    let name = match name.strip_suffix(".0").filter(|n| n.parse::<i64>().is_ok()) {
        Some(n) => n.to_string(),
        None => name,
    };
    // An Unreal class path is found by its last part too.
    let short = short_item_name(&name);
    let class = name.rsplit('/').next().and_then(|last| last.split('.').next()).unwrap_or(&name);
    if let Some((_, n)) = t.names.iter().find(|(id, _)| *id == name || *id == short || (name.starts_with("/Game/") && *id == class)) {
        return n.to_string();
    }
    // One without a name reads by that part: `/Game/Items/IronOre.IronOre_C` is "Iron ore".
    if name.starts_with("/Game/") {
        return crate::game_ui::words(short.strip_suffix("_C").unwrap_or(&short));
    }
    if let Some(name) = named_in_words(t.names, &name) {
        return name;
    }
    if t.names.is_empty() {
        return wasteland2_ids::ranger_name(&name);
    }
    let parts: Vec<&str> = name.split(' ').filter(|p| !matches!(*p, "0" | "-1")).collect();
    match parts.as_slice() {
        [id] if id.parse::<i64>().is_ok() => format!("Item {id}"),
        _ => name,
    }
}

/// The name of the row numbered `r` (from 0) once it has none of its own, or only a number:
/// a names entry `#3` names the third row, and `#` is a pattern for all others ("Level {0}").
/// An entry whose name is a number fills the pattern with that number.
fn numbered_row(t: &Table, r: usize, name: String) -> String {
    let entry = |id: &str| t.names.iter().find(|(k, _)| *k == id).map(|(_, n)| tr_any(n));
    if name.is_empty() {
        let own = entry(&format!("#{}", r + 1)).map(str::to_string);
        return own.or_else(|| entry("#").map(|n| n.replace("{0}", &(r + 1).to_string()))).unwrap_or_default();
    }
    match name.strip_prefix("Item ").unwrap_or(&name).parse::<i64>() {
        Ok(n) => entry("#").map_or(name, |p| p.replace("{0}", &n.to_string())),
        Err(_) => name,
    }
}

/// Table columns that only ever say yes or no; one holding nothing but 0 and 1 gets switches.
const YES_NO: &[&str] = &["Unlocked", "Locked", "Owned", "Found", "Finished", "Completed", "Dominated", "Active", "Hired", "Bought", "Discovered", "Learned", "Equipped", "Collected", "Repaired", "Fallen"];

/// Those of them that also head columns of counts.
const MAY_COUNT: &[&str] = &["Owned", "Found", "Completed", "Collected"];

/// Whether a table row is shown under `only`, given its names (its id and the name it is shown
/// with): names starting with `!` are left out (empty slots, say), and any other names, when
/// there are some, are the only rows shown.
fn only_keeps(only: &[&str], names: &[&str]) -> bool {
    let mut keep = only.iter().filter(|o| !o.starts_with('!')).peekable();
    // `!` plus a name leaves that row out; a name ending in `*` leaves out every row starting with it.
    let left_out = |o: &&str| {
        o.strip_prefix('!').is_some_and(|x| match x.strip_suffix('*') {
            Some(prefix) => names.iter().any(|n| n.starts_with(prefix)),
            None => names.contains(&x),
        })
    };
    !only.iter().any(left_out) && (keep.peek().is_none() || keep.any(|o| names.contains(o)))
}

/// Attack on Titan 2's "Equip all skills" button: ticks every skill's Equipped flag in the save
/// being edited (one save file is one slot). It stays greyed out once every skill is equipped.
fn equip_all_skills(ui: &Ui, cx: &mut GameCtx, t_path: &str, rows: &[(String, String)]) {
    let off: Vec<String> = rows
        .iter()
        .map(|(key, _)| format!("{t_path}/{key}/Equipped"))
        .filter(|p| cx.get(p).and_then(Value::as_str) == Some("No"))
        .collect();
    let tip = tr("Equips every skill in this save, including the ones you haven't learned. The game normally limits what you equip by your SP; it doesn't check that when it loads the save.");
    if super::quick_action(ui, tr("Equip all skills"), tip, !off.is_empty(), tr("Every skill is already equipped.")) {
        for p in off {
            cx.set(&p, Value::from("Yes"));
        }
    }
}

/// Sonic Mania's button for a gold medallion in every Blue Spheres stage.
fn gold_medallions(ui: &Ui, cx: &mut GameCtx, t_path: &str, keys: &[String]) {
    let gold = crate::fmt::sonic_mania::MEDALLIONS[2];
    let missing: Vec<String> =
        keys.iter().map(|key| format!("{t_path}/{key}/Medallion")).filter(|p| cx.get(p).and_then(Value::as_str) != Some(gold)).collect();
    let tip = tr("Gives every Blue Spheres stage a gold medallion.");
    if super::quick_action(ui, tr("Gold in every stage"), tip, !missing.is_empty(), tr("Every stage already has gold.")) {
        for p in missing {
            cx.set(&p, Value::from(gold));
        }
    }
}

/// Attack on Titan 2's "Unlock all soldiers" button: opens camaraderie for every soldier still
/// locked (the "?" cards in the game's list). It greys out once all are unlocked.
fn unlock_all_soldiers(ui: &Ui, cx: &mut GameCtx, t_path: &str, keys: &[String]) {
    let locked: Vec<String> = keys
        .iter()
        .map(|key| format!("{t_path}/{key}/Status"))
        .filter(|p| cx.get(p).and_then(Value::as_str).is_some_and(|s| s != "Unlocked"))
        .collect();
    let tip = tr("Opens camaraderie for every soldier shown as \"?\" in the game's Camaraderie list. Back up the save first and close the game.");
    if super::quick_action(ui, tr("Unlock all soldiers"), tip, !locked.is_empty(), tr("Every soldier is already unlocked.")) {
        for p in locked {
            cx.set(&p, Value::from("Unlocked"));
        }
    }
}

/// Attack on Titan 2's "Max gear upgrades" button: every Blade, Scabbard and ODM gear piece you
/// own gets the highest upgrade the game shows ("+99" with a star). Free rows are left alone.
fn max_gear_upgrades(ui: &Ui, cx: &mut GameCtx) {
    let top = "+99 with star";
    let mut low = Vec::new();
    for list in ["/Blades", "/ODM gear", "/Scabbards"] {
        let Some(Value::Object(rows)) = cx.get(list) else { continue };
        for (key, row) in rows {
            let owned = row.get("Piece").and_then(Value::as_str).is_some_and(|s| s != "(free slot)");
            if owned && row.get("Upgrade").and_then(Value::as_str) != Some(top) {
                low.push(format!("{list}/{}/Upgrade", key.replace('~', "~0").replace('/', "~1")));
            }
        }
    }
    let tip = tr("Gives every Blade, Scabbard and ODM gear piece you own the highest upgrade the game shows, +99 with a star.");
    if super::quick_action(ui, tr("Max gear upgrades"), tip, !low.is_empty(), tr("Every piece is already fully upgraded.")) {
        for p in low {
            cx.set(&p, Value::from(top));
        }
    }
}

/// The Max button of one list, with the list's title in its label where the screen has several.
fn max_button(ui: &Ui, cx: &mut GameCtx, l: &List, many: bool) {
    let Some(m) = &l.max else { return };
    if !entries(cx, l).iter().any(|(id, p)| m.takes(item_part(id)) && cx.can_edit(p)) {
        return;
    }
    let tip = format!("{}{}", crate::i18n::tr_any(m.about), if m.estimate { format!(" {}", crate::i18n::tr("The cap is an estimate from community guides.")) } else { String::new() });
    let mut label = if m.label.is_empty() { tr("Max crafting materials") } else { crate::i18n::tr_any(m.label) }.to_string();
    if many {
        label = crate::i18n::labelled(&label, crate::i18n::tr_any(l.title));
    }
    // The number only where every material goes to it, and not for things that are found or not.
    if m.cap > 1 && m.caps.is_empty() {
        label = format!("{label} ({})", m.cap);
    }
    if super::quick_button(ui, label, tip) {
        apply_max(cx, l);
    }
}

/// The item of an entry keyed by its place too ("bag 2 slot 1: ingot-copper", Vintage Story).
fn item_part(id: &str) -> &str {
    match id.split_once(": ") {
        Some((place, item)) if place.starts_with("slot ") || place.starts_with("bag ") => item,
        _ => id,
    }
}

/// What "Max crafting materials" does on one list; returns the stacks raised.
pub fn apply_max(cx: &mut GameCtx, l: &List) -> usize {
    let Some(m) = &l.max else { return 0 };
    let mut n = 0;
    for (id, p) in entries(cx, l) {
        let id = item_part(&id);
        if !m.takes(id) || !cx.can_edit(&p) {
            continue;
        }
        let mut cap = m.caps.iter().find(|(c, _)| *c == id).map_or(m.cap, |(_, c)| *c);
        // Cap 0: each stack's own limit, stored beside its count (No Man's Sky's MaxAmount).
        if cap == 0 {
            let Some((base, _)) = p.rsplit_once('/') else { continue };
            let Some(own) = cx.num(&format!("{base}/MaxAmount")) else { continue };
            cap = own as i64;
        }
        if cx.num(&p).is_some_and(|have| have < cap as f64) {
            set_count(cx, l, &p, Value::from(cap));
            n += 1;
        }
    }
    n
}

/// Lists this short are read at a glance; a filter box above them is clutter.
pub(super) const FILTER_FROM: usize = 15;

pub(super) fn filter(ui: &mut Ui, id: &str, rows: usize) -> String {
    let sid = egui::Id::new(("simple_filter", id));
    let mut q = ui.data(|d| d.get_temp::<String>(sid)).unwrap_or_default();
    if rows < FILTER_FROM && q.is_empty() {
        return q;
    }
    ui.horizontal(|ui| {
        ui.label(tr("Filter:"));
        // As wide as the other screens' filter boxes, with the hint the drop-downs' filters use.
        ui.add(crate::widgets::line_edit(&mut q).hint_text(tr("Type to filter…")).desired_width(220.0));
    });
    ui.data_mut(|d| d.insert_temp(sid, q.clone()));
    q.to_lowercase()
}

/// Whether [`tr_text`] knows `s`: as it is written, or as a word and a number ("Jump 3").
fn has_words(s: &str) -> bool {
    use crate::i18n::known;
    let numbered = |(word, n): (&str, &str)| n.bytes().all(|b| b.is_ascii_digit()) && known(&format!("{word} {{0}}"));
    known(s) || s.rsplit_once(' ').is_some_and(numbered)
}

/// Whether at least half of `names` are plain words the editor translates.
fn mostly_words(names: impl Iterator<Item = String>) -> bool {
    let (all, known) = names.fold((0, 0), |(all, known), n| (all + 1, known + usize::from(has_words(&n))));
    known * 2 >= all
}

/// A title, heading or label of a table-driven screen in the language in use. Titles such as
/// "Slot 2: options" or "Spiral Mountain jiggies" are put together from translated parts; names
/// of games, items and moves stay as they are.
fn tr_text(s: &str) -> String {
    let t = tr_any(s);
    if t != s {
        return t.to_string();
    }
    // Several of one item: "Item 106 (2)".
    if let Some((head, n)) = s.strip_suffix(')').and_then(|s| s.rsplit_once(" (")) {
        if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) {
            return format!("{} ({n})", tr_text(head));
        }
    }
    if let Some((head, rest)) = s.split_once(": ") {
        return crate::i18n::labelled(&tr_text(head), &tr_text(rest));
    }
    // "Slot 2", "Item slot 12": a name and a number.
    if let Some((word, n)) = s.rsplit_once(' ') {
        if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) && word.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') {
            let pat = format!("{word} {{0}}");
            let t = tr_any(&pat);
            if t != pat {
                return t.replace("{0}", n);
            }
        }
    }
    // "Ammo slot 2, kind": one of the things kept for a numbered place.
    if let Some((head, what @ ("kind" | "rounds"))) = s.rsplit_once(", ") {
        return format!("{}, {}", tr_text(head), tr_any(what));
    }
    if let Some(name) = s.strip_suffix(" jiggies") {
        return format!("{name} {}", tr_any("jiggies"));
    }
    s.to_string()
}

/// Whether a section lists a game's own names (blessings, characters), of which only a few happen
/// to be words the editor translates. Those stay as they are, so the list keeps to one language.
fn mostly_own_names(sec: &Section) -> bool {
    let changed = sec.rows.iter().filter(|(l, _)| tr_any(l) != *l).count();
    sec.rows.len() >= 5 && changed * 3 <= sec.rows.len()
}

/// A label for a widget that translates what it is given: only one the catalogue doesn't know
/// needs help first. Translated twice, the German for "Victories" became the German for "Siege".
fn label_text(s: &str) -> String {
    if tr_any(s) != s { s.to_string() } else { tr_text(s) }
}

/// The second places where the game of screen `i` keeps the value at `ptr`.
pub fn copies(i: u16, root: &Value, ptr: &str) -> Vec<String> {
    let name = &all()[i as usize].name;
    let mut out: Vec<String> = choices::MIRRORS.iter().filter(|(spec, from, _)| spec == name && resolve(root, from) == ptr).map(|(_, _, to)| resolve(root, to)).collect();
    if *name == "X Rebirth" && ptr == "/savegame/info/player/@money" {
        out.extend(xrebirth_accounts(root));
    }
    if *name == "Ferocious" {
        out.extend(ferocious_weapon(root, ptr));
    }
    if *name == "Fishing Sim World" {
        out.extend(fishing_statistic(root, ptr));
    }
    // Each car keeps the figure on its odometer beside the kilometres.
    if *name == "Car Dealership Simulator 2" && ptr.ends_with("/CarSaveData.74e46a23aad84b018e8a25b4949e1f99/Km") {
        out.push(format!("{ptr}_Odo"));
    }
    if *name == "Pathway" {
        out.extend(pathway_members(root, ptr));
    }
    out
}

/// Pathway keeps every party member again under the same `entityId`: in the characters of
/// `/progress` and in `/explorationSnapshot`. Level, experience, maximum health and bravery are
/// the same in all three. Health and armor differ in `/progress` while an expedition is under
/// way, so only the snapshot gets those.
fn pathway_members(root: &Value, ptr: &str) -> Vec<String> {
    let Some((member, field)) = ptr.strip_prefix("/exploration/party/").and_then(|p| p.split_once('/')) else { return vec![] };
    let progress = matches!(field, "level" | "xp" | "max-hp" | "bravery");
    if !progress && !matches!(field, "hp" | "armor/currentArmor") {
        return vec![];
    }
    let Some(id) = root.pointer(&format!("/exploration/party/{member}/entityId")) else { return vec![] };
    let list = |at: &str| root.pointer(at).and_then(Value::as_array).into_iter().flatten().enumerate();
    let mut out: Vec<String> = list("/explorationSnapshot/party").filter(|(_, m)| m.get("entityId") == Some(id)).map(|(i, _)| format!("/explorationSnapshot/party/{i}/{field}")).collect();
    if progress {
        out.extend(list("/progress/characterProgress").filter(|(_, c)| c.get("key") == Some(id)).map(|(i, _)| format!("/progress/characterProgress/{i}/value/{field}")));
    }
    out
}

/// A second place for the value at `ptr` on screen `i` that is written only while the file holds
/// the same number in both.
pub fn paired(i: u16, ptr: &str) -> Option<String> {
    if all()[i as usize].name == "TerraTech" {
        return terratech_header(ptr).map(str::to_string);
    }
    // Startup Panic keeps each employee's salary again as the next one.
    let employee = ptr.strip_suffix("/_salary")?;
    (all()[i as usize].name == "Startup Panic" && employee.starts_with("/0/_companyProperties/_employees/")).then(|| format!("{employee}/_nextsalary"))
}

/// TerraTech repeats the money and the license levels on the first line of the save, which the
/// load menu reads. Its levels are listed by the corporation's number; GSO is 1.
fn terratech_header(ptr: &str) -> Option<&'static str> {
    match ptr {
        "/1/m_SaveDataJSON/ManPlayer/m_Money" => Some("/0/m_Money"),
        "/1/m_SaveDataJSON/ManLicenses/m_FactionLicenseProgress/GSO/m_CurrentLevel" => Some("/0/m_CorpLicenceLevels/1"),
        _ => None,
    }
}

/// Ferocious keeps each weapon in hand twice: in its inventory slot, and as the player's own
/// firearm object, told by the weapon's name at the end of its id.
fn ferocious_weapon(root: &Value, ptr: &str) -> Option<String> {
    let slots = resolve(root, "/objects/=?typeID=InventorySystem.Inventory/equipmentSlots");
    let (slot, value) = ptr.strip_prefix(&slots)?.strip_prefix('/')?.split_once("/equipment/0/data/")?;
    if !matches!(value, "rounds" | "integrity") {
        return None;
    }
    let weapon = root.pointer(&format!("{slots}/{slot}/equipment/0/name"))?.as_str()?;
    let end = format!("__{weapon} Socket__{weapon}");
    let at = root.pointer("/objects")?.as_array()?.iter().position(|o| {
        o.get("typeID").and_then(Value::as_str) == Some("Firearm") && o.get("persitentID").and_then(Value::as_str).is_some_and(|id| id.starts_with("Player") && id.ends_with(&end))
    })?;
    Some(format!("/objects/{at}/{value}"))
}

/// Fishing Sim World counts the fish of each kind and lake again among its statistics, where a
/// trophy fish goes by `_BOSS_`.
fn fishing_statistic(root: &Value, ptr: &str) -> Option<String> {
    let row = ptr.strip_suffix("/Quantity").filter(|r| r.starts_with("/PlayerData/fish/"))?;
    let text = |k: &str| root.pointer(&format!("{row}/{k}")).and_then(Value::as_str);
    let lake = text("lakeId")?.strip_prefix("dtg_fishing_lake_")?;
    let fish = text("Name")?;
    let fish = fish.strip_suffix("_Trophy").map_or_else(|| fish.to_string(), |f| format!("_BOSS_{f}"));
    let wanted = format!("fish_fishCaught_{lake}_species_{fish}");
    let at = root.pointer("/PlayerData/StatData")?.as_array()?.iter().position(|s| s.get("StatName").and_then(Value::as_str) == Some(&wanted))?;
    Some(format!("/PlayerData/StatData/{at}/StatValue"))
}

/// X Rebirth writes the player's account out again under each of the player's ships' computers and
/// crew, with the same id as in the faction: the amounts of those other places.
fn xrebirth_accounts(root: &Value) -> Vec<String> {
    let faction = resolve(root, "/savegame/universe/factions/faction/=?@id=player/account");
    let Some(id) = root.pointer(&faction).and_then(|a| a.get("@id")) else { return vec![] };
    // `at` is the pointer of `v`. Tags and attribute names hold no `/` or `~` to escape.
    fn walk(v: &Value, at: &mut String, id: &Value, out: &mut Vec<String>) {
        let len = at.len();
        match v {
            Value::Object(o) => {
                if o.get("@id") == Some(id) && o.contains_key("@amount") && at.ends_with("/account") {
                    out.push(format!("{at}/@amount"));
                }
                for (k, c) in o {
                    at.push('/');
                    at.push_str(k);
                    walk(c, at, id, out);
                    at.truncate(len);
                }
            }
            Value::Array(a) => {
                for (i, c) in a.iter().enumerate() {
                    at.push_str(&format!("/{i}"));
                    walk(c, at, id, out);
                    at.truncate(len);
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    walk(root, &mut String::new(), id, &mut out);
    let faction = format!("{faction}/@amount");
    out.retain(|p| *p != faction);
    out
}

/// Values the game on screen `i` keeps that follow from others: what to set after the value at
/// `ptr` went from `before` to what `root` holds now. `file` is the save as it was opened.
pub fn worked_out(i: u16, file: &Value, root: &Value, ptr: &str, before: &Value) -> Vec<(String, Value)> {
    match all()[i as usize].name {
        "Rad Rodgers" => rad_gems(root, ptr, before),
        "Schedule I: rank" => schedule1_rank(root, ptr, before),
        "The Banner Saga" => banner_saga_people(file, root, ptr),
        "Warhammer 40,000: Rogue Trader" => rogue_trader_profit(file, root, ptr),
        _ => vec![],
    }
}

/// Rogue Trader keeps the Profit Factor in force beside its base: the base and every modifier
/// added up. A figure that didn't add up in the file stays as it is.
fn rogue_trader_profit(file: &Value, root: &Value, ptr: &str) -> Vec<(String, Value)> {
    const FACTOR: &str = "/player/ProfitFactor";
    if ptr.strip_prefix(FACTOR) != Some("/InitialValue") {
        return vec![];
    }
    let to = format!("{FACTOR}/Current");
    let n = |v: &Value, p: &str| v.pointer(p).and_then(Value::as_f64);
    let modifiers = file.pointer(&format!("{FACTOR}/ModifiersTotal")).and_then(Value::as_array);
    let (Some(was), Some(now), Some(kept), Some(modifiers)) = (n(file, ptr), n(root, ptr), file.pointer(&to), modifiers) else { return vec![] };
    let added: f64 = modifiers.iter().filter_map(|m| m.get("Value").and_then(Value::as_f64)).sum();
    if kept.as_f64().is_none_or(|k| (k - was - added).abs() > 1e-3) {
        return vec![];
    }
    vec![(to, if now == was { kept.clone() } else { Value::from(now + added) })]
}

/// The Banner Saga keeps each caravan's fighters and varl added up as `num_combatants`, and those
/// two with the clansmen as `num_population`. The counts are kept as text. A total that didn't
/// match its parts in the file stays as it is.
fn banner_saga_people(file: &Value, root: &Value, ptr: &str) -> Vec<(String, Value)> {
    let Some((vars, part)) = ptr.rsplit_once('/') else { return vec![] };
    let int = |v: &Value| v.as_i64().or_else(|| v.as_str()?.parse().ok());
    let totals: [(&str, &[&str]); 2] = [("num_combatants", &["num_fighters", "num_varl"]), ("num_population", &["num_fighters", "num_varl", "num_peasants"])];
    let follow = |(total, parts): (&str, &[&str])| {
        if !parts.contains(&part) {
            return None;
        }
        let to = format!("{vars}/{total}");
        let kept = file.pointer(&to)?;
        // A caravan without clansmen has no count of them at all.
        let sum = |v: &Value| parts.iter().filter_map(|p| v.pointer(&format!("{vars}/{p}")).and_then(int)).fold(0, i64::saturating_add);
        let now = sum(root);
        (int(kept) == Some(sum(file))).then(|| (to, if kept.is_string() { Value::from(now.to_string()) } else { Value::from(now) }))
    };
    totals.into_iter().filter_map(follow).collect()
}

/// Rad Rodgers keeps the gems of all levels added up too.
fn rad_gems(root: &Value, ptr: &str, before: &Value) -> Vec<(String, Value)> {
    let level = ptr.strip_prefix("/Progress/LevelProgress/").is_some_and(|p| p.ends_with("/PickedUpGems"));
    let total = "/Progress/TotalGems";
    let int = |p: &str| root.pointer(p).and_then(Value::as_i64);
    match (level, int(ptr), before.as_i64(), int(total)) {
        (true, Some(now), Some(before), Some(sum)) => vec![(total.to_string(), sum.saturating_add(now.saturating_sub(before)).max(0).into())],
        _ => vec![],
    }
}

/// The experience one tier of each rank takes in Schedule I, from Street Rat to Baron. Each of
/// these ranks has five tiers.
const SCHEDULE1_TIERS: [i64; 10] = [200, 400, 625, 825, 1025, 1250, 1450, 1675, 1875, 2075];

/// What all the tiers before this one took.
fn schedule1_before(rank: i64, tier: i64) -> Option<i64> {
    let rank = usize::try_from(rank).ok().filter(|r| *r < SCHEDULE1_TIERS.len())?;
    (1..=5).contains(&tier).then(|| 5 * SCHEDULE1_TIERS[..rank].iter().sum::<i64>() + (tier - 1) * SCHEDULE1_TIERS[rank])
}

/// `TotalXP` is what the earlier tiers took plus the XP in this one, so a change of either side
/// is carried to the other. A save where the two don't agree is left alone.
fn schedule1_rank(root: &Value, ptr: &str, before: &Value) -> Vec<(String, Value)> {
    const KEYS: [&str; 4] = ["/Rank", "/Tier", "/XP", "/TotalXP"];
    if !KEYS.contains(&ptr) {
        return vec![];
    }
    let now = KEYS.map(|k| root.pointer(k).and_then(Value::as_i64));
    let mut was = now;
    for (k, v) in KEYS.iter().zip(&mut was) {
        if *k == ptr {
            *v = before.as_i64();
        }
    }
    let total = |v: [Option<i64>; 4]| schedule1_before(v[0]?, v[1]?)?.checked_add(v[2]?);
    if total(was).is_none() || total(was) != was[3] {
        return vec![];
    }
    if ptr != "/TotalXP" {
        return total(now).filter(|t| now[3] != Some(*t)).map(|t| ("/TotalXP".to_string(), t.into())).into_iter().collect();
    }
    let Some(mut xp) = now[3].filter(|x| *x >= 0) else { return vec![] };
    for (rank, size) in SCHEDULE1_TIERS.iter().enumerate() {
        for tier in 1..=5 {
            if xp < *size {
                let new = [rank as i64, tier, xp];
                return KEYS.iter().zip(new).zip(now).filter(|((_, new), now)| *now != Some(*new)).map(|((k, new), _)| (k.to_string(), new.into())).collect();
            }
            xp -= size;
        }
    }
    vec![]
}

/// Silksong keeps the masks twice, as earned (`maxHealthBase`) and as worn (`maxHealth`): a change
/// of one moves the other by as much, so anything on top of the base stays. Counted from `file`, the
/// save as it was opened, since the number is typed digit by digit.
pub fn silksong_masks(file: &Value, root: &Value, ptr: &str) -> Vec<(String, Value)> {
    const BOTH: [&str; 2] = ["/playerData/maxHealth", "/playerData/maxHealthBase"];
    let Some(other) = BOTH.iter().position(|p| *p == ptr).map(|i| BOTH[1 - i]) else { return vec![] };
    let int = |v: &Value, p: &str| v.pointer(p).and_then(Value::as_i64);
    match (int(root, ptr), int(file, ptr), int(file, other)) {
        (Some(now), Some(was), Some(rest)) if now == was => vec![(other.to_string(), rest.into())],
        (Some(now), Some(was), Some(rest)) => vec![(other.to_string(), rest.saturating_add(now.saturating_sub(was)).max(1).into())],
        _ => vec![],
    }
}

/// The total that moves along with the value at `ptr` on screen `i`.
pub fn total(i: u16, ptr: &str) -> Option<&'static str> {
    let name = &all()[i as usize].name;
    choices::TOTALS.iter().find(|(spec, from, _)| spec == name && *from == ptr).map(|(_, _, to)| *to)
}

/// For a value on screen `i` that the save keeps as the sum of two parts: the part that takes the
/// rest when the value at `ptr` goes from `before` to `v`, and what it becomes. A record whose
/// three numbers don't add up is left alone.
pub fn rest(i: u16, root: &Value, ptr: &str, before: &Value, v: &Value) -> Option<(String, Value)> {
    let name = &all()[i as usize].name;
    if *name == "Of Ash and Steel" && ptr == "/AC_Leveling/Current Level" {
        return level_threshold(root, before, v);
    }
    let (_, sum, stays, rest) = choices::SUMS.iter().find(|(spec, sum, _, _)| spec == name && ptr.ends_with(sum))?;
    let record = &ptr[..ptr.len() - sum.len()];
    let n = |p: &str| root.pointer(&format!("{record}{p}")).and_then(Value::as_f64);
    let (stays, had, was, now) = (n(stays)?, n(rest)?, before.as_f64()?, v.as_f64()?);
    ((was - stays - had).abs() <= 1e-3 * was.abs().max(1.0)).then(|| (format!("{record}{rest}"), Value::from(now - stays)))
}

/// Of Ash and Steel keeps the experience the current level takes beside the level, out of the
/// table the same record holds. A figure that isn't the table's is left alone.
fn level_threshold(root: &Value, before: &Value, v: &Value) -> Option<(String, Value)> {
    const NEEDS: &str = "/AC_Leveling/Level Max Experience";
    let of = |level: &Value| root.pointer(&format!("/AC_Leveling/Leveling Data/{}", level.as_i64()?));
    (root.pointer(NEEDS)?.as_f64() == of(before)?.as_f64()).then(|| Some((NEEDS.to_string(), of(v)?.clone())))?
}

/// A row of a table as it is drawn: its place in the save, the label shown and its full name.
struct TableRow {
    key: String,
    label: String,
    name: String,
    /// What the filter looks at.
    searched: [String; 3],
}

/// How a table fills the width it has.
#[derive(Clone, Copy, PartialEq)]
enum TableShape {
    /// One row under the other, in this many blocks side by side.
    Blocks(usize),
    /// On its side: a few rows with many values become columns.
    Turned,
}

/// The room between two blocks of one table.
const BLOCK_GAP: f32 = 28.0;

/// The shape for `rows` rows of `cols` values each in a table `w` wide, with `avail` to fill.
fn table_shape(w: f32, avail: f32, rows: usize, cols: usize) -> TableShape {
    if w > avail + 1.0 {
        return if rows > 0 && rows <= 6 && cols > rows { TableShape::Turned } else { TableShape::Blocks(1) };
    }
    // At least five rows to a block; a short table stays in one piece.
    let fit = ((avail + BLOCK_GAP) / (w + BLOCK_GAP)).floor() as usize;
    TableShape::Blocks(fit.min(rows / 5).clamp(1, 4))
}

struct TableGrid<'a> {
    id: egui::Id,
    /// Where the headings are noted for [`crate::widgets::sticky_headers`].
    head_key: &'a str,
    path: &'a str,
    cols: &'a [(&'a str, &'a str)],
    used: &'a [usize],
    mixed: &'a [bool],
    /// Which columns hold nothing but yes and no.
    yes_no: &'a [bool],
    widths: &'a [f32],
    /// The letters of the longest row name, also when the search leaves that row out.
    longest: usize,
    name_width: f32,
    texts: &'a [f32],
    /// What the filter says.
    q: &'a str,
}

/// A column's heading; a play time's leaves out the unit the save counts in.
fn heading_of(label: &str) -> &str {
    if play_time::unit(label).is_some() { play_time::caption(label) } else { label }
}

/// The width of the two boxes of a play time and the words beside them.
const TIME_W: f32 = 170.0;

impl TableGrid<'_> {
    fn show(&self, ui: &mut Ui, cx: &mut GameCtx, rows: &[&TableRow], all: bool) {
        let avail = ui.available_width();
        // The width of the table in one piece, known once it has been drawn that way twice (a grid
        // finds its column widths in its first frame).
        // Another save of the same game can have longer names or more columns, so they count too.
        let id = self.id.with((crate::i18n::current().code, avail.round() as i32, self.used, self.longest));
        let widths: f32 = self.used.iter().map(|&ci| self.widths[ci]).sum();
        let (w, frames) = match ui.data(|d| d.get_temp::<(f32, u8, f32)>(id)) {
            Some((w, frames, at)) if (at - widths).abs() < 0.5 => (w, frames),
            // A value typed in has made its column wider or narrower. Measuring again would draw the
            // table in one piece and take the box away from under the cursor, so that waits.
            Some((w, frames, at)) if !all || ui.memory(|m| m.focused().is_some()) => (w + widths - at, frames),
            _ => (avail, 0),
        };
        let desktop = ui.ctx().screen_rect().width() >= 640.0;
        let shape = if frames < 2 || !desktop { TableShape::Blocks(1) } else { table_shape(w, avail, rows.len(), self.used.len()) };
        // Blocks side by side need less height than the one piece first drawn.
        if all && ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or(self.id.with("shape"), shape), shape)) != shape {
            crate::widgets::list_afresh(ui);
        }
        // A table too wide for the window gives up its −/+ and limits first, which mostly brings
        // the last columns into view.
        let tight = frames >= 2 && w > avail + 1.0;
        let mut heads = vec![];
        match shape {
            TableShape::Turned => self.turned(ui, cx, rows),
            TableShape::Blocks(1) => {
                let w = self.block(ui, cx, rows, 0, tight, &mut heads);
                if all && !tight {
                    ui.data_mut(|d| d.insert_temp(id, (w, frames.saturating_add(1), widths)));
                    if frames < 2 {
                        ui.ctx().request_repaint();
                    }
                }
            }
            TableShape::Blocks(n) => {
                ui.horizontal_top(|ui| {
                    for (b, part) in rows.chunks(rows.len().div_ceil(n)).enumerate() {
                        if b > 0 {
                            ui.add_space(BLOCK_GAP - ui.spacing().item_spacing.x);
                        }
                        ui.vertical(|ui| self.block(ui, cx, part, b, false, &mut heads));
                    }
                });
            }
        }
        crate::widgets::note_headers(ui, self.head_key, heads);
    }

    /// The widths of the names and of the values that are only shown.
    fn min_widths(&self) -> Vec<f32> {
        std::iter::once(self.name_width).chain(self.used.iter().map(|&ci| self.texts[ci])).collect()
    }

    /// Rows one under the other, below the headings; returns the width taken.
    fn block(&self, ui: &mut Ui, cx: &mut GameCtx, rows: &[&TableRow], n: usize, tight: bool, heads: &mut Vec<(egui::Rect, String)>) -> f32 {
        const GAP: [f32; 2] = [8.0, 4.0];
        let grid = egui::Grid::new(self.id.with(n)).num_columns(self.used.len() + 1).spacing(GAP).striped(true);
        let widths: Vec<i32> = self.widths.iter().map(|w| w.round() as i32).collect();
        let mut long = LongRows::new(ui, self.id.with(n), (rows.len(), self.used.len() + 1), GAP, &self.min_widths(), (self.q, widths, tight, self.path, crate::i18n::current().code));
        let r = grid.show(ui, |ui| {
            let cells: Vec<(String, f32)> = self.used.iter().map(|&ci| self.heading_text(ui, ci, if tight { 84.0 } else { HEADING_W })).collect();
            heads.extend(crate::widgets::header_cells(ui, std::iter::once(("", 0.0)).chain(cells.iter().map(|(h, w)| (h.as_str(), *w)))));
            for (r, row) in rows.iter().enumerate() {
                if long.skip(ui, r) {
                    continue;
                }
                Self::name(ui, row);
                long.cell(ui);
                for &ci in self.used {
                    self.value(ui, cx, row, ci, self.widths[ci], tight);
                    long.cell(ui);
                }
                long.end_row(ui, r);
            }
            long.finish(ui);
        });
        r.response.rect.width()
    }

    /// Each row of the save as a column, each of its values as a row.
    fn turned(&self, ui: &mut Ui, cx: &mut GameCtx, rows: &[&TableRow]) {
        let width = self.used.iter().map(|&ci| self.widths[ci]).fold(64.0, f32::max);
        egui::Grid::new(self.id.with("turned")).num_columns(rows.len() + 1).spacing([8.0, 4.0]).striped(true).show(ui, |ui| {
            ui.label("");
            for row in rows {
                Self::name(ui, row);
            }
            ui.end_row();
            for &ci in self.used {
                self.heading(ui, ci);
                for row in rows {
                    self.value(ui, cx, row, ci, width, false);
                }
                ui.end_row();
            }
        });
    }

    /// A heading and the width it may take. A long (often translated) one wraps instead of widening
    /// its column, so a table that fits in English still fits in German or Russian. It breaks
    /// between words only, so the column is never narrower than one word.
    fn heading_text(&self, ui: &Ui, ci: usize, width: f32) -> (String, f32) {
        let text = tr_text(heading_of(self.cols[ci].0));
        let font = egui::TextStyle::Body.resolve(ui.style());
        let word = ui.fonts(|f| text.split_whitespace().map(|w| f.layout_no_wrap(w.into(), font.clone(), egui::Color32::WHITE).size().x.ceil()).fold(0.0, f32::max));
        (text, width.max(word))
    }

    fn heading(&self, ui: &mut Ui, ci: usize) {
        let (text, width) = self.heading_text(ui, ci, HEADING_W);
        ui.scope(|ui| {
            ui.set_max_width(width);
            ui.add(egui::Label::new(egui::RichText::new(text).strong()).wrap());
        });
    }

    fn name(ui: &mut Ui, row: &TableRow) {
        let resp = ui.label(row.label.as_str());
        if !row.name.is_empty() && row.label != row.name {
            resp.on_hover_text(row.name.as_str());
        }
    }

    fn value(&self, ui: &mut Ui, cx: &mut GameCtx, row: &TableRow, ci: usize, width: f32, tight: bool) {
        let (heading, k) = self.cols[ci];
        let p = resolve(cx.root, &cell_path(self.path, &row.key, k));
        let heading = cx.time_label(heading, &p);
        if cx.get(&p).is_none() {
            ui.label("");
            return;
        }
        if cx.get(&p).is_some_and(not_set) && !cx.modified(&p) {
            ui.label(egui::RichText::new("\u{2013}").weak());
            return;
        }
        cx.name_value(ui, &p, &format!("{}, {}", row.label, tr_text(heading)));
        // A column that mixes small and big numbers gets no −/+ at all, so its boxes line up.
        if self.yes_no[ci] {
            cx.switch(ui, &p, width);
        } else if tight {
            cx.compact(ui, &p, width);
        } else if self.mixed[ci] {
            crate::widgets::without_steps(|| cx.cell(ui, &p, width));
        } else {
            cx.cell(ui, &p, width);
        }
    }
}

pub fn show(i: u16, ui: &mut Ui, cx: &mut GameCtx) {
    crate::widgets::set_plain(plain_numbers(i, cx.root));
    picks::with(all()[i as usize].name, || show_spec(i, ui, cx));
}

/// What a table shows, worked out from every row of it.
struct TableData {
    /// Where its rows are in the save.
    path: String,
    /// Each row's number, its key and the name the key gives it.
    rows: Vec<(usize, String, String)>,
    shown: Vec<TableRow>,
    /// The columns with a value in any row.
    used: Vec<usize>,
    mixed: Vec<bool>,
    yes_no: Vec<bool>,
    widths: Vec<f32>,
    /// The letters of the longest row name, and the width of the widest.
    longest: usize,
    name_width: f32,
    /// The widest text in each column among the values that are only shown.
    texts: Vec<f32>,
    /// Values of it that are also among the header's tiles.
    in_header: Vec<String>,
    /// A value of it was changed since the save was opened.
    edited: bool,
}

/// `None` when the save has no rows for the table.
fn table_data(ui: &Ui, cx: &GameCtx, s: &Spec, t: &Table) -> Option<TableData> {
    // Rows of an array are numbered; rows of an object (the nodes of a text save, or the
    // named records of a binary one) are its keys, which name the row when `name` is empty.
    let nested = nested_rows(cx.root, t.path);
    let path = nested.as_ref().map_or_else(|| resolve(cx.root, t.path), |(base, _)| base.clone());
    let t_path = path.as_str();
    let rows: Vec<(String, String)> = match cx.get(t_path) {
        Some(_) if nested.is_some() => {
            // A record is named by its own key; array entries are only numbered.
            let named = |key: String| {
                let own = key.rsplit('/').next().filter(|k| k.parse::<usize>().is_err()).unwrap_or_default();
                let own = own.replace("~1", "/").replace("~0", "~");
                (key, own)
            };
            nested.map(|(_, rows)| rows).unwrap_or_default().into_iter().map(named).collect()
        }
        Some(Value::Array(a)) => (0..a.len()).map(|i| (i.to_string(), String::new())).collect(),
        Some(Value::Object(o)) if !o.is_empty() && o.iter().all(|(k, v)| v.is_object() && !k.starts_with('@')) => {
            o.keys().map(|k| (k.replace('~', "~0").replace('/', "~1"), k.clone())).collect()
        }
        // Records among plain values (Nuclear Throne's per-character stats beside its play time).
        Some(Value::Object(o)) if !o.keys().any(|k| k.starts_with('@')) && o.values().any(Value::is_object) => {
            o.iter().filter(|(_, v)| v.is_object()).map(|(k, _)| (k.replace('~', "~0").replace('/', "~1"), k.clone())).collect()
        }
        // Records that are plain lists, each with a number and a known name (Dark Deity).
        Some(Value::Object(o)) if !t.names.is_empty() && !o.is_empty() && o.values().all(Value::is_array) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort_by_key(|k| k.parse::<u32>().unwrap_or(u32::MAX));
            keys.into_iter().map(|k| (k.replace('~', "~0").replace('/', "~1"), k.clone())).collect()
        }
        // Plain values by name (times each relic was taken), shown in a column of their own.
        Some(Value::Object(o)) if t.cols.iter().all(|c| c.1.is_empty()) && !o.values().any(|v| v.is_object() || v.is_array()) => {
            o.keys().map(|k| (crate::json_view::pointer_escape(k), k.clone())).collect()
        }
        // A lone XML element (one hired crew member) is a single row.
        Some(Value::Object(o)) if o.keys().any(|k| k.starts_with('@')) => vec![(String::new(), String::new())],
        _ => Vec::new(),
    };
    // The raw name text of a row (its id before any name table), which `only` is matched against.
    let row_name = |cx: &GameCtx, key: &str, key_name: &String| -> String {
        if t.name.is_empty() {
            key_name.clone()
        } else {
            t.name.iter().filter_map(|k| cx.text(&name_path(cx.root, t_path, key, k))).collect::<Vec<_>>().join(" ")
        }
    };
    let rows: Vec<(usize, String, String)> = rows.into_iter().enumerate().filter(|(r, (key, key_name))| {
            // `only` may give the row's id or the name it is shown with, or `#2` for the second row of rows without either.
            let raw = row_name(cx, key, key_name);
            let shown = choices::lookup_name(cx.root, s.name, t.path, &raw).unwrap_or_else(|| raw.clone());
            let shown = table_row_name(t, shown);
            let shown = if raw.is_empty() { format!("#{}", r + 1) } else { shown };
            only_keeps(t.only, &[&raw, &shown])
        }).map(|(r, (key, key_name))| (r, key, key_name)).collect();
    // A row none of the columns has a value for (a truck's chassis among its guns) is left out.
    let rows: Vec<(usize, String, String)> = rows.into_iter().filter(|(_, key, _)| t.cols.iter().any(|(_, k)| cx.get(&resolve(cx.root, &cell_path(t_path, key, k))).is_some())).collect();
    // A row whose every value is in the header card already is left out.
    let header = header_values(cx, s);
    let in_header = |key: &str| {
        let mut shown = t.cols.iter().map(|(_, k)| resolve(cx.root, &cell_path(t_path, key, k))).filter(|p| cx.get(p).is_some()).peekable();
        shown.peek().is_some() && shown.all(|p| header.contains(&p))
    };
    let rows: Vec<(usize, String, String)> = rows.into_iter().filter(|(_, key, _)| header.is_empty() || !in_header(key)).collect();
    // Where each column's values are, row by row.
    let cells: Vec<Vec<String>> = t.cols.iter().map(|(_, k)| rows.iter().map(|(_, key, _)| resolve(cx.root, &cell_path(t_path, key, k))).collect()).collect();
    for ((label, _), paths) in t.cols.iter().zip(&cells) {
        for p in paths {
            cx.time_label(label, p);
        }
    }
    // A column no row has a value in (a Balatro stake no deck has won at) is left out
    // rather than shown as an empty heading that widens the table.
    let used: Vec<usize> = (0..t.cols.len()).filter(|&ci| cells[ci].iter().any(|p| cx.get(p).is_some())).collect();
    if rows.is_empty() || used.is_empty() && !t.cols.is_empty() {
        return None;
    }
    // Small numbers get −/+ and big ones don't. A column with both, or with room for both, gets none, so its
    // boxes line up, and neither do its sisters with the same limit (six skills up to 20,000).
    let kinds: Vec<(bool, Option<String>)> = cells
        .iter()
        .map(|paths| {
            let nums: Vec<bool> = paths.iter().filter_map(|p| cx.get(p)).filter(|v| v.is_number() && !not_set(v)).map(crate::widgets::steps).collect();
            let cap = paths.first().and_then(|p| crate::widgets::cap_shown(cx.tree, p, cx.most(p))).map(|(_, text)| text);
            (nums.iter().any(|&b| b) && (nums.iter().any(|&b| !b) || !cx.step_together(paths.iter().map(String::as_str))), cap)
        })
        .collect();
    let mixed: Vec<bool> = kinds.iter().map(|(m, cap)| *m || (cap.is_some() && kinds.iter().any(|(m, c)| *m && c == cap))).collect();
    let yes_no: Vec<bool> = t
        .cols
        .iter()
        .zip(&cells)
        .map(|((h, _), paths)| {
            let flags = || paths.iter().filter_map(|p| cx.get(p)).all(|v| matches!(v.as_i64(), Some(0 | 1)));
            // "Found" may also head a count that is still 0, so the save has to allow no more than 1.
            let one_at_most = || paths.iter().all(|p| !cx.can_edit(p) || cx.tree.and_then(|t| t.range(p)).is_some_and(|(_, most)| most.as_i64() == Some(1)));
            YES_NO.contains(h) && flags() && (!MAY_COUNT.contains(h) || one_at_most())
        })
        .collect();
    // A column is as wide as its widest value or choice, so its boxes line up.
    let widths: Vec<f32> = cells
        .iter()
        .map(|paths| {
            let paths = || paths.iter().map(String::as_str).filter(|p| !cx.get(p).is_some_and(not_set));
            let least = if paths().any(|p| cx.can_edit(p) && play_time::noted(p).is_some()) { TIME_W } else { 64.0 };
            cx.choice_width(ui, paths()).unwrap_or_else(|| cx.box_width(ui, paths())).max(least)
        })
        .collect();
    let codes = named_by_codes(rows.iter().map(|(_, key, key_name)| row_name(cx, key, key_name)).collect::<Vec<_>>().iter().map(String::as_str));
    // A row's name as stored, in full and as shown.
    let names_of = |cx: &GameCtx, r: usize, key: &str, key_name: &String| {
        let raw = row_name(cx, key, key_name);
        let name = choices::lookup_name(cx.root, s.name, t.path, &raw).unwrap_or_else(|| raw.clone());
        let name = without_markup(numbered_row(t, r, table_row_name(t, name)));
        // A name from the table is shown whole: "S.T.A.R.S. Badge" is no class path.
        let short = if t.names.iter().any(|(_, n)| *n == name) {
            name.clone()
        } else if codes {
            code_in_words(&name)
        } else { readable_id(&name).unwrap_or_else(|| short_item_name(&name)) };
        (raw, name, short)
    };
    // Plain words such as "Handgun" and "Rifle" are translated; the game's own names of
    // items and people stay as they are, also where a few match a word of the editor.
    let translated = crate::i18n::current_index() != 0 && mostly_words(rows.iter().map(|(r, key, key_name)| names_of(cx, *r, key, key_name).2));
    // Brands of rods and reels ("Scope") stay as they are beside the bait.
    let brand = |name: &str| s.kind == Some(crate::fmt::angler::KIND) && crate::fmt::angler::is_brand(name);
    let mut longest = 0;
    let shown: Vec<TableRow> = rows
        .iter()
        .map(|(r, key, key_name)| {
            let (raw, name, short) = names_of(cx, *r, key, key_name);
            let label = if name.is_empty() { format!("#{}", r + 1) } else if translated && !brand(&short) { tr_text(&short) } else { short };
            longest = longest.max(label.chars().count());
            // The search finds a row by the name it is shown with or by its id.
            TableRow { key: key.clone(), searched: [label.clone(), name.clone(), raw], label, name: if translated { String::new() } else { name } }
        })
        .collect();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let name_width = shown.iter().map(|r| ui.fonts(|f| f.layout_no_wrap(r.label.clone(), font.clone(), Color32::WHITE).size().x)).fold(0.0, f32::max);
    let texts = cells.iter().map(|paths| cx.text_width(ui, paths.iter().map(String::as_str))).collect();
    let inside = cells.iter().flatten().all(|p| p.starts_with(t_path));
    let edited = (!inside || cx.modified(t_path)) && cells.iter().flatten().any(|p| cx.modified(p));
    let in_header = cells.into_iter().flatten().filter(|p| header.contains(p)).collect();
    Some(TableData { path, rows, shown, used, mixed, yes_no, widths, longest, name_width, texts, in_header, edited })
}

/// A row of a list of names and counts: where its value is and the name shown.
struct ListRow {
    path: String,
    label: String,
    /// What the filter looks at.
    searched: [String; 3],
}

/// What a list shows, worked out from every row of it.
struct ListData {
    shown: Vec<ListRow>,
    /// The width of the widest name.
    name_width: f32,
    /// Every count is small enough for −/+.
    steps: bool,
    /// A value of it was changed since the save was opened.
    edited: bool,
}

/// The places of the values the header card shows, which the rest of the screen leaves out.
fn header_values(cx: &GameCtx, s: &Spec) -> HashSet<String> {
    tiles_of(cx.root, s).into_iter().map(|(_, p)| p).collect()
}

/// The captions and places of the values in the header card that this save has. The play time of
/// the save belongs there too, unless the save keeps one for each of several slots.
pub(crate) fn tiles_of(root: &Value, s: &Spec) -> Vec<(&'static str, String)> {
    let found = |(label, p): &(&'static str, &'static str)| Some((*label, resolve(root, p))).filter(|(_, p)| root.pointer(p).is_some());
    let mut tiles: Vec<_> = s.tiles.iter().filter_map(found).collect();
    let is_time = |(label, p): &(&str, String)| play_time::at(root, label, p).is_some() && play_time::caption(label) == "Play time";
    let mut times: Vec<_> = s.sections.iter().flat_map(|sec| sec.rows).filter_map(found).filter(is_time).collect();
    let parts: Vec<String> = times.iter().flat_map(|(label, p)| play_time::parts(root, label, p)).collect();
    times.retain(|(_, p)| !parts.contains(p));
    times.dedup_by(|a, b| a.1 == b.1);
    if times.len() == 1 && !tiles.iter().any(is_time) {
        tiles.append(&mut times);
    }
    tiles
}

fn list_data(ui: &Ui, cx: &GameCtx, s: &Spec, l: &List) -> ListData {
    let header = header_values(cx, s);
    // Lists that divide one box of items between them each show the items they name.
    let divided = s.lists.iter().filter(|o| o.path == l.path).count() > 1;
    let list: Vec<(String, String)> = entries(cx, l).into_iter().filter(|(id, p)| !header.contains(p) && (!divided || l.names.iter().any(|(i, _)| i == id))).collect();
    // The Pixel Remasters share one screen, but an item's id means something else in each game.
    let ffpr = (s.name == "Final Fantasy Pixel Remaster (I-VI)").then(|| crate::fmt::ffpr_names::which_game(cx.root)).flatten();
    let named = |id: &str| ffpr.zip(id.parse().ok()).and_then(|(game, id)| crate::fmt::ffpr_names::item_name(game, id));
    // Names the game gives its own items are left as they are rather than translating
    // the few that match a word of the editor.
    let codes = matches!(l.shape, Shape::Map) && l.names.is_empty() && named_by_codes(list.iter().map(|(id, _)| id.as_str()));
    let name_of = |id: &str| if codes { code_in_words(id) } else { name_of(l, id) };
    let translated = ffpr.is_none() && crate::i18n::current_index() != 0 && l.names.len() <= 100 && mostly_words(list.iter().map(|(id, _)| name_of(id)));
    let label = |name: &str| -> String { if translated { tr_text(name) } else { name.to_string() } };
    let mut shown: Vec<ListRow> = list
        .iter()
        .map(|(id, p)| {
            let name = named(id).map_or_else(|| name_of(id), str::to_string);
            let label = label(&name);
            ListRow { path: p.clone(), searched: [label.clone(), name, id.clone()], label }
        })
        .collect();
    // A to Z, as the other lists of names are; entries without a name of their
    // own ("Item 302") after the named ones. Each list keeps its rows in place
    // while it is edited, as names don't change.
    let unnamed: std::collections::HashSet<&str> = list.iter().filter(|(id, _)| (ffpr.is_some() || !l.names.is_empty()) && (id.parse::<f64>().is_ok() || is_hex_id(id)) && named(id).is_none() && !l.names.iter().any(|(i, _)| i == id)).map(|(_, p)| p.as_str()).collect();
    shown.sort_by(|a, b| unnamed.contains(a.path.as_str()).cmp(&unnamed.contains(b.path.as_str())).then_with(|| natural_cmp(&a.label, &b.label)));
    let font = egui::TextStyle::Body.resolve(ui.style());
    let name_width = shown.iter().map(|r| ui.fonts(|f| f.layout_no_wrap(r.label.clone(), font.clone(), Color32::WHITE).size().x)).fold(0.0, f32::max);
    let edited = shown.iter().any(|r| cx.modified(&r.path));
    let steps = cx.step_together(shown.iter().map(|r| r.path.as_str()));
    ListData { shown, name_width, steps, edited }
}

fn show_spec(i: u16, ui: &mut Ui, cx: &mut GameCtx) {
    let s = &all()[i as usize];
    let accent = crate::theme::game_color(s.color, s.name);
    let picks: Vec<&choices::Choice> = choices::CHOICES.iter().filter(|c| c.spec == s.name && cx.get(&resolve(cx.root, c.ptr)).is_some()).collect();
    let named: Vec<&choices::Pick> = choices::PICKS.iter().filter(|c| c.spec == s.name && cx.get(c.ptr).is_some()).collect();
    let tables: Vec<_> = s.tables.iter().enumerate().map(|(ti, t)| long_rows::kept(ui, egui::Id::new(("simple_table_data", i, ti)), || table_data(ui, cx, s, t))).collect();
    // Each value is shown once. The header card has it where it can; a difficulty is easier to
    // pick by name below, and a table keeps its rows whole.
    let mut once: HashSet<String> = picks.iter().map(|c| resolve(cx.root, c.ptr)).chain(named.iter().map(|c| c.ptr.to_string())).collect();
    once.extend(tables.iter().filter_map(|t| t.as_ref().as_ref()).flat_map(|t| t.in_header.iter().cloned()));
    let mut tiles = tiles_of(cx.root, s);
    // The minutes that go with a number of hours are shown beside them.
    once.extend(s.tiles.iter().chain(s.sections.iter().flat_map(|sec| sec.rows)).flat_map(|(l, p)| play_time::parts(cx.root, l, &resolve(cx.root, p))));
    tiles.retain(|(_, p)| once.insert(p.clone()));
    // A screen shared by several games shows the game the save names.
    let title = match cx.get(&resolve(cx.root, "/Game")) {
        Some(Value::String(g)) if s.name == "Older LEGO games" && !g.is_empty() => g.clone(),
        _ => s.name.to_string(),
    };
    if !s.place.is_empty() {
        super::header::set_place(ui.ctx(), tr(s.place));
    }
    hero(ui, accent, &title, &tr_text(s.subtitle), |ui| {
        for (cap, p) in &tiles {
            cx.tile(ui, &label_text(cx.time_label(cap, p)), p, accent);
        }
    });
    if !s.note.is_empty() {
        ui.label(tr(s.note));
        ui.add_space(6.0);
    }
    if !picks.is_empty() {
        panel(ui, &tr("Difficulty"), |ui| {
            for c in &picks {
                let levels: Vec<(&str, Value)> = c.levels.iter().map(|(n, v)| (*n, Value::from(*v))).collect();
                cx.difficulty(ui, &label_text(c.caption), &resolve(cx.root, c.ptr), &levels);
            }
        });
    }
    if !named.is_empty() {
        panel(ui, &tr("Character"), |ui| {
            super::row_columns(ui, 380.0, named.len(), |ui, range, col| {
                egui::Grid::new(("simple_picks", i, col)).num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
                    for c in &named[range] {
                        pick_row(cx, ui, c);
                    }
                });
            });
        });
    }
    // A list or a group (upgrades nobody bought yet) is no single value to show.
    let single = |p: &str| cx.get(p).is_some_and(|v| !v.is_object() && !v.is_array());
    let mut rows_of = |sec: &Section| -> Vec<(&'static str, String)> { sec.rows.iter().map(|(l, p)| (*l, resolve(cx.root, p))).filter(|(_, p)| single(p) && once.insert(p.clone())).map(|(l, p)| (cx.time_label(l, &p), p)).collect() };
    let visible: Vec<(&Section, Vec<(&str, String)>)> = s.sections.iter().map(|sec| (sec, rows_of(sec))).filter(|(_, rows)| !rows.is_empty()).collect();
    columns(ui, 360.0, visible.len(), |ui, k| {
        let (sec, shown) = &visible[k];
        panel(ui, &label_text(sec.title), |ui| {
            let own_names = mostly_own_names(sec);
            let steps = cx.step_together(shown.iter().map(|(_, p)| p.as_str()));
            // In columns where the window is wide, so a long panel doesn't leave most of it empty.
            super::row_columns(ui, 380.0, shown.len(), |ui, range, col| {
                // A long label ("Max health (sixteenths of a heart)", longer still translated) pushed its
                // box off the right edge on a phone, and on a desktop made the panel drop to one half-empty
                // column; the label column is held to the room left of the box (and its −/+) and wraps.
                let steppers = match ui.ctx().screen_rect().width() {
                    _ if crate::touch::on() => crate::widgets::beside_box(ui),
                    _ if crate::widgets::narrow(ui) => 24.0,
                    // With room for a limit after the −/+, as such a window has none to spare.
                    w if w < 640.0 => crate::widgets::beside_box(ui) + 32.0,
                    _ => crate::widgets::beside_box(ui),
                };
                // A drop-down of names needs more room than a number, but has no −/+.
                let is_pick = |cx: &GameCtx, p: &str| cx.get(p).is_some_and(|v| picks::at(p, v, cx.root).is_some());
                let any_pick = shown[range.clone()].iter().any(|(_, p)| is_pick(cx, p));
                // A long decimal gets a wider box, so none of it is cut off.
                let typed = cx.box_width(ui, shown[range.clone()].iter().filter(|(_, p)| !is_pick(cx, p)).map(|(_, p)| p.as_str())).max(110.0);
                let boxes = if any_pick { f32::max(170.0, typed + steppers) } else { typed + steppers };
                let boxes = shown[range.clone()].iter().map(|(_, p)| cx.time_room(ui, p)).fold(boxes, f32::max);
                let grid = egui::Grid::new(("simple_grid", i, k, col)).num_columns(2).spacing([14.0, 5.0]).max_col_width((ui.available_width() - boxes - 14.0).max(90.0));
                grid.show(ui, |ui| crate::widgets::steps_if(steps, || {
                    for (label, p) in &shown[range] {
                        let width = if is_pick(cx, p) { 170.0 } else { typed };
                        if own_names && !label.contains(' ') {
                            cx.grid_row_as_is(ui, label, p, width);
                            continue;
                        }
                        cx.grid_row(ui, &label_text(label), p, width);
                    }
                }));
            });
        });
    });
    // A screen whose lists matter more than a long table shows its lists first.
    let lists_first = s.kind == Some(crate::fmt::aot::KIND2);
    for second in [false, true] {
        if second == lists_first {
            for ((ti, t), data) in s.tables.iter().enumerate().zip(&tables) {
                let Some(data) = &**data else { continue };
                let TableData { rows, .. } = data;
                let (t_path, n) = (data.path.as_str(), rows.len());
                panel(ui, &format!("{} ({n})", tr_text(t.title)), |ui| {
                    if lists_first && t.path == "/Skills" {
                        equip_all_skills(ui, cx, t_path, &rows.iter().map(|(_, k, n)| (k.clone(), n.clone())).collect::<Vec<_>>());
                    }
                    if t.path == "/Medallions" && t.cols.iter().any(|c| c.1 == "/Medallion") {
                        gold_medallions(ui, cx, t_path, &rows.iter().map(|(_, k, _)| k.clone()).collect::<Vec<_>>());
                    }
                    if s.name == "RollerCoaster Tycoon 2" {
                        super::rct2::buttons(ui, cx, t.path, &rows.iter().map(|(_, k, _)| k.clone()).collect::<Vec<_>>());
                    }
                    if s.name == "X4: Foundations" {
                        super::x4::max_skills(ui, cx, t_path, &rows.iter().map(|(_, k, _)| k.clone()).collect::<Vec<_>>());
                    }
                    if t.title == "Car upgrades" || t.title == "My Cars upgrades" {
                        super::nfsmw::max_upgrades(ui, cx, t.title, t_path, &rows.iter().map(|(_, k, _)| k.clone()).collect::<Vec<_>>());
                    }
                    if lists_first && t.path == "/Camaraderie unlock" {
                        unlock_all_soldiers(ui, cx, t_path, &rows.iter().map(|(_, k, _)| k.clone()).collect::<Vec<_>>());
                    }
                    for l in TABLE_MAX.iter().filter(|(spec, title, _)| *spec == s.name && *title == t.title).map(|(_, _, l)| l) {
                        max_button(ui, cx, l, false);
                    }
                    if lists_first && t.path == "/Blades" {
                        max_gear_upgrades(ui, cx);
                    }
                    let q = filter(ui, &format!("t{i}/{ti}"), n);
                    // A table wider than the window scrolls sideways; a solid bar (only when it overflows) shows that more is there.
                    ui.style_mut().spacing.scroll = crate::widgets::solid_bar();
                    let shown: Vec<&TableRow> = data.shown.iter().filter(|r| q.is_empty() || r.searched.iter().any(|t| t.to_lowercase().contains(&q))).collect();
                    if data.edited {
                        super::note_edited(ui);
                    }
                    let head_key = format!("simple_table/{i}/{ti}");
                    let grid = TableGrid { id: egui::Id::new(("simple_table", i, ti)), head_key: &head_key, path: t_path, cols: t.cols, used: &data.used, mixed: &data.mixed, yes_no: &data.yes_no, widths: &data.widths, longest: data.longest, name_width: data.name_width, texts: &data.texts, q: &q };
                    let area = crate::widgets::ListBox::show_list(egui::ScrollArea::both(), ui, ("simple_table_scroll", i, ti), 520.0, |ui| grid.show(ui, cx, &shown, q.is_empty()));
                    crate::widgets::sticky_headers(ui, &head_key, area.inner_rect);
                });
            }
        } else {
            if s.name == "Raft" {
                super::raft::show(ui, cx);
            }
            if s.name == "Don't Starve" || s.name == "Don't Starve Together (player)" {
                super::dont_starve::show(ui, cx);
            }
            if s.name == "Don't Starve Together" {
                super::dont_starve::world(ui, cx);
            }
            if s.name == "Sons of the Forest: companions" {
                super::sotf::companions(ui, cx);
            }
            if s.name == "Slime Rancher" {
                super::slime::blueprints(ui, cx);
            }
            if s.name == "No Man's Sky" {
                super::nms::show(ui, cx);
            }
            if s.name == "Borderlands 4" {
                super::borderlands::gear4(ui, cx);
            }
            if s.name == "Nioh 2" {
                super::nioh2::gear(ui, cx);
            }
            if s.kind == Some(crate::fmt::nightreign::KIND) {
                super::nightreign::relics(ui, cx);
                super::nightreign::vessels(ui, cx);
            }
            if s.name == "Fort Solis" {
                super::dashboards::grouped(ui, cx, crate::i18n::tr("Add items"), "/Add items", crate::i18n::tr("Collectibles not found yet. Tick one and save to add it to the extras menu."));
            }
            for (li, l) in s.lists.iter().enumerate() {
                if matches!(l.shape, Shape::Ids { .. }) {
                    owned::show(ui, cx, i, li, l);
                    continue;
                }
                let data = long_rows::kept(ui, egui::Id::new(("simple_list_data", i, li)), || list_data(ui, cx, s, l));
                if data.shown.is_empty() {
                    continue;
                }
                panel(ui, crate::i18n::tr_any(l.title), |ui| {
                    if l.max.is_some() {
                        // With several lists, the label names which one the action is for.
                        let many = s.lists.iter().filter(|x| x.max.is_some()).count() > 1;
                        max_button(ui, cx, l, many);
                    }
                    if s.name == "Monster Hunter Rise" {
                        super::mhrise::add_item(ui, cx, l);
                    }
                    if s.name == "FANTASIAN Neo Dimension" {
                        super::fantasian::add_item(ui, cx);
                    }
                    if s.name == "Sons of the Forest: inventory" {
                        super::sotf::add_item(ui, cx, l.names);
                    }
                    if s.name == "Monster Hunter Wilds" {
                        super::mhwilds::add_item(ui, cx, l);
                    }
                    let q = filter(ui, &format!("{i}/{li}"), data.shown.len());
                    let shown: Vec<&ListRow> = data.shown.iter().filter(|r| q.is_empty() || r.searched.iter().any(|t| t.to_lowercase().contains(&q))).collect();
                    if data.edited {
                        super::note_edited(ui);
                    }
                    // In columns where the window is wide, so a long list doesn't leave most of the panel empty;
                    // a long one scrolls in a box of steady size, as the other screens' lists do.
                    crate::widgets::ListBox::show_list(egui::ScrollArea::vertical(), ui, ("simple_list_box", i, li), 420.0, |ui| super::row_columns(ui, 380.0, shown.len(), |ui, range, col| {
                        // A long item name is held to the room left of its box and wraps (on a desktop too,
                        // where it otherwise left the panel one half-empty column).
                        const GAP: [f32; 2] = [14.0, 4.0];
                        let id = egui::Id::new(("simple_list", i, li, col));
                        let room = (ui.available_width() - 110.0 - GAP[0] - crate::widgets::beside_box(ui)).max(90.0);
                        egui::Grid::new(id).num_columns(2).spacing(GAP).max_col_width(room).show(ui, |ui| {
                            let rows = &shown[range];
                            let mut long = LongRows::new(ui, id, (rows.len(), 2), GAP, &[data.name_width.min(room)], (&q, room.round() as i32, crate::i18n::current().code));
                            for (r, ListRow { label, path, .. }) in rows.iter().enumerate() {
                                if long.skip(ui, r) {
                                    continue;
                                }
                                cx.label_as_is(ui, label, path);
                                long.cell(ui);
                                let n = cx.edits.len();
                                let below = cx.limit_below(ui, path);
                                super::row_cell(ui, below, |ui| crate::widgets::steps_if(data.steps, || cx.editor(ui, path, 110.0)));
                                long.cell(ui);
                                if cx.edits.len() > n {
                                    if let Some((_, v)) = cx.edits.last().cloned() {
                                        cx.edits.pop();
                                        set_count(cx, l, path, v);
                                    }
                                }
                                long.end_row(ui, r);
                            }
                            long.finish(ui);
                        });
                    }));
                });
            }
        }
    }
    if s.name == "SnowRunner" {
        super::roads::snowrunner(ui, cx);
    }
    if s.name == "BeamNG.drive" {
        super::roads::beamng(ui, cx);
    }
    match s.name {
        "Car Mechanic Simulator 2021" => super::workshop::cars_2021(ui, cx),
        "Car Mechanic Simulator 2018 upgrades" => super::workshop::cars_2018(ui, cx),
        "House Flipper" => super::workshop::house_flipper(ui, cx),
        "PC Building Simulator" => super::workshop::pc_building(ui, cx),
        "Tavern Master" => super::workshop::tavern_master(ui, cx),
        "FTL: Faster Than Light" => super::ftl::run(ui, cx),
        "FTL: Faster Than Light profile" => super::ftl::profile(ui, cx),
        "Slay the Spire 2 run" => super::spire2::show(ui, cx),
        "Thief Simulator" => super::workshop::thief_simulator(ui, cx),
        "Space Haven" => super::space::space_haven(ui, cx),
        "WorldBox - God Simulator" => super::worldbox::show(ui, cx),
        "World War Z (and Aftermath)" | "World War Z weapons" => super::wwz::show(ui, cx),
        "Star Wars Jedi: Fallen Order / Survivor" => super::jedi::show(ui, cx),
        "theHunter: Call of the Wild" => super::cotw::show(ui, cx),
        "Rain World" => super::rain_world::show(ui, cx),
        "Necesse" => super::necesse::show(ui, cx),
        "Wreckfest garage" => super::wreckfest::show(ui, cx),
        "Medieval Dynasty" | "Medieval Dynasty (co-op versions)" => super::medieval_dynasty::show(ui, cx),
        "Single Player Tarkov (SPT)" => super::tarkov::show(ui, cx),
        "Ready or Not profile" => super::ready_or_not::show(ui, cx),
        "Kerbal Space Program" => super::space::kerbal(ui, cx),
        _ => {}
    }
    if s.name == "Fallout Shelter" {
        super::fallout_shelter::show(ui, cx);
    }
    if s.name == COTL {
        super::cult::show(ui, cx);
    }
    if s.kind.is_some_and(|k| [crate::fmt::morrowind::KIND, crate::fmt::oblivion::KIND, crate::fmt::oblivion::KIND_REMASTERED].contains(&k)) {
        super::dashboards::elder_scrolls(ui, cx, s.kind == Some(crate::fmt::morrowind::KIND));
    }
    if s.kind == Some(crate::fmt::starfield::KIND) {
        super::dashboards::starfield(ui, cx);
    }
    if s.name == "Slime Rancher" {
        full_plort_prices(ui, cx);
    }
    if s.name == "Cuphead" {
        super::cuphead::show(ui, cx);
    }
    if s.name == "Enter the Gungeon" {
        super::gungeon::show(ui, cx);
    }
    if s.name.starts_with("Schedule I: ") {
        super::schedule1::show(ui, cx, s);
    }
    if s.name == hyper_light_ids::NAME {
        super::hyper_light::show(ui, cx);
    }
    if [monster_train_ids::RUN, monster_train_ids::RUN_2].contains(&s.name) {
        super::monster_train::show(ui, cx, s.name == monster_train_ids::RUN_2);
    }
    if s.name == "The Messenger" {
        super::messenger::show(ui, cx);
    }
    if s.name == "Wizard of Legend" {
        super::wizard_of_legend::show(ui, cx);
    }
    if s.name == "Momodora: Reverie Under the Moonlight" {
        super::momodora::show(ui, cx);
    }
    if s.name == "Minecraft Dungeons" {
        super::minecraft_dungeons::show(ui, cx);
    }
    if s.name == "Minecraft Dungeons II" {
        super::minecraft_dungeons_2::show(ui, cx);
    }
    if s.name == "Wasteland 2" {
        super::wasteland2::show(ui, cx, &wasteland2_ids::DIRECTORS_CUT);
    }
    if s.name == wasteland2_ids::ORIGINAL_NAME {
        super::wasteland2::show(ui, cx, &wasteland2_ids::ORIGINAL);
    }
    if s.name == "Nuclear Throne" {
        super::nuclear_throne::show(ui, cx);
    }
    if s.name == "Evil West" {
        super::evil_west::show(ui, cx);
    }
    if s.name == into_the_breach_ids::RUN {
        super::into_the_breach::run(ui, cx);
    }
    if s.name == into_the_breach_ids::PROFILE {
        super::into_the_breach::profile(ui, cx);
    }
    if s.name == "Tokyo Xtreme Racer (2025)" {
        super::txr::show(ui, cx);
    }
    if s.name == "Death Must Die" {
        super::death_must_die::show(ui, cx);
    }
    if s.name == "Heroes of Might and Magic III" {
        super::heroes3::show(ui, cx);
    }
    if s.name == "Hellpoint" {
        super::hellpoint::show(ui, cx);
    }
    if s.name == "LEGO Star Wars: The Complete Saga" {
        super::lego_tcs::show(ui, cx);
    }
    if s.name == "Dragon Ball Xenoverse 2" {
        super::xenoverse2::show(ui, cx);
    }
    if s.name == "My Summer Car" {
        super::my_summer_car::show(ui, cx);
    }
    if s.name == "Warhammer 40,000: Rogue Trader" {
        super::rogue_trader::show(ui, cx);
    }
    if s.name.starts_with("Kingdom Rush") {
        super::kingdom_rush::show(ui, cx);
    }
    if s.name == OUTER_WILDS {
        super::outer_wilds::show(ui, cx);
    }
    if s.name == "TUNIC" {
        super::tunic::show(ui, cx);
    }
    if s.name == "CrossCode" {
        super::crosscode::show(ui, cx);
    }
    if s.name == "Dave the Diver" {
        super::dave::show(ui, cx);
    }
    if s.name == "Mortal Shell II" {
        super::mortal_shell_2::show(ui, cx);
    }
    if s.name == "Stellar Blade" {
        super::dashboards::grouped(ui, cx, tr("Add items"), "/Add items", tr("Tick an item and save; it joins Eve's inventory. Only items you don't have yet are listed. Story items and add-on content are left out."));
    }
    if s.name == "ENDER LILIES: Quietus of the Knights" {
        super::dashboards::grouped(ui, cx, tr("Add items"), "/Add items", tr("Tick a spirit, relic or ability and save; Lily has it from then on. Only ones you don't have yet are listed. A new spirit starts at level 1."));
    }
    if s.name == "Death's Door" {
        super::dashboards::grouped(ui, cx, tr("Add items"), "/Add items", tr("Tick something and save; the crow has it from then on, and it no longer lies in the world. Only what you don't have yet is listed. Story items are left out."));
    }
    if s.name == "Monster Sanctuary" {
        super::dashboards::grouped(ui, cx, tr("Add items"), "/Add items", tr("Tick an item and save; it joins your inventory. Only items you don't have yet are listed, and each starts with one. Weapons, accessories, keys and story items are left out."));
    }
    if s.name == "Ghostrunner" {
        super::dashboards::grouped(ui, cx, tr("Add items"), "/Add items", tr("Tick a sword, artifact or audio log and save; it counts as found from then on. Only ones you don't have yet are listed."));
    }
    if s.name == "Blue Fire" {
        super::dashboards::grouped(ui, cx, tr("Add items"), "/Add items", tr("Tick something and save; Umbra has it from then on. Only what you don't have yet is listed."));
    }
    if s.name == "Timespinner" {
        super::dashboards::grouped(ui, cx, tr("Add items"), "/Add items", tr("Tick something and save; Lunais has it from then on. Only what you don't have yet is listed, and a spell or ring needs its orb first. Items and gear start with one. Keycards and story items are left out."));
    }
    if s.name == "Bloodstained: Ritual of the Night" {
        super::dashboards::grouped(ui, cx, tr("Inventory"), "/InventoryData", tr("How many of each thing Miriam has. Worn gear can't go below one. Books and key items can only be looked at."));
        super::dashboards::grouped(ui, cx, tr("Add items"), "/Add items", tr("Set a count and save; the thing joins the bag. Only what you don't have yet is listed. Key items and books are left out."));
    }
    if s.name == "Vampire Crawlers" {
        super::dashboards::grouped(ui, cx, tr("Upgrades"), "/Upgrades", tr("Each one stops at its highest level in the game."));
        super::panel(ui, tr("Characters"), |ui| super::ff12::ticks(ui, cx, "/Crawlers", tr("Unlock all characters")));
    }
    if s.name == "SIGNALIS" {
        super::dashboards::grouped(ui, cx, tr("Supplies"), "/Supplies", tr("For a weapon, the number is the rounds loaded in it. Only things that are already in the bag can be changed there; the storage takes any of them."));
    }
    if s.name == "Stray" {
        super::dashboards::grouped(ui, cx, tr("Collection"), "/Collection", tr("Tick a badge or memory and save; it counts as found from then on. Memories can be ticked once you have found your first one. The five that belong to the story are left out."));
    }
    if s.name == "Kill It With Fire" {
        super::dashboards::grouped(ui, cx, tr("Add items"), "/Add items", tr("Tick something and save; it counts as found from then on. Only what you haven't found yet is listed. Batteries pay for upgrades."));
    }
    if s.name == "The Greatest Penguin Heist of All Time" {
        super::dashboards::grouped(ui, cx, tr("Items"), "/Items", tr("Tick an item or piece of clothing and save; it is yours from then on. The save only knows them by number."));
    }
    if s.name == "SuperTux" && cx.get("/Levels").is_some() {
        super::panel(ui, tr("Levels solved"), |ui| super::ff12::ticks(ui, cx, "/Levels", tr("Mark all levels as solved")));
    }
    if s.name == "Totally Accurate Battle Simulator" {
        super::dashboards::grouped(ui, cx, tr("Units"), "/Units", tr("Tick a unit and save; it is unlocked from then on. Unlocked units stay ticked."));
    }
    if s.name == "Lies of P" {
        super::dashboards::grouped(ui, cx, tr("Add items"), "/Add items", tr("Tick an item or set a count and save; it joins your bag. Only items you don't have yet are listed. Weapons, keys and story items are left out."));
    }
    if s.name.starts_with("Resident Evil 2 (") || s.name.starts_with("Resident Evil 3 (") {
        super::re_box::show(ui, cx, s);
    }
    if s.name == "Monster Hunter Rise" {
        super::mhrise::show(ui, cx, &s.lists[0]);
    }
    if s.name == "Monster Hunter Wilds" {
        super::mhwilds::show(ui, cx, s.lists);
    }
    if s.name == "Final Fantasy Pixel Remaster (I-VI)" {
        super::ffpr::show(ui, cx);
    }
    if [crate::fmt::ff12::KIND, crate::fmt::ff12::KIND_PS2].map(Some).contains(&s.kind) {
        super::ff12::show(ui, cx);
    }
    if s.kind == Some(crate::fmt::ff13::KIND) {
        super::xc3::ff13(ui, cx);
    }
    if s.kind == Some(crate::fmt::khbbs::KIND) {
        super::xc3::birth_by_sleep(ui, cx);
    }
    if [crate::fmt::kh3::KIND, crate::fmt::khbbs::KIND].map(Some).contains(&s.kind) && cx.get("/Abilities").is_some() {
        super::panel(ui, tr("Abilities"), |ui| super::ff12::ticks(ui, cx, "/Abilities", tr("Unlock all abilities")));
    }
    if s.kind == Some(crate::fmt::xc3::KIND) {
        super::xc3::class_ranks(ui, cx);
    }
    if s.kind == Some(crate::fmt::xc1::KIND) {
        super::xc3::xenoblade1(ui, cx);
    }
    if s.kind == Some(crate::fmt::lastremnant::KIND) {
        super::xc3::last_remnant(ui, cx);
    }
    if s.kind.is_some_and(super::xc3::has_trails_bag) {
        super::xc3::trails(ui, cx);
    }
    if s.kind == Some(crate::fmt::dqb2::KIND) {
        super::xc3::builders2(ui, cx);
    }
    if s.kind == Some(crate::fmt::ff3_3d::KIND) {
        super::xc3::ff3_remake(ui, cx);
    }
    if s.kind == Some(crate::fmt::ff4ay::KIND) {
        super::xc3::after_years(ui, cx);
    }
    if s.kind == Some(crate::fmt::xc2::KIND) {
        super::xc3::weapon_points(ui, cx);
    }
    if s.kind == Some(crate::fmt::nier_replicant::KIND) {
        super::xc3::replicant(ui, cx);
    }
}

/// The button that takes every plort off Slime Rancher's market, so that all sell at full price.
fn full_plort_prices(ui: &Ui, cx: &mut GameCtx) {
    let Some(Value::Object(market)) = cx.get("/Market") else { return };
    let flooded: Vec<String> = market.iter().filter(|(_, v)| v.as_f64() != Some(0.0)).map(|(k, _)| format!("/Market/{k}")).collect();
    let tip = tr("Sets how flooded the market is with each plort to 0. Prices drop again as you sell.");
    if super::quick_action(ui, &tr("Full price for all plorts"), &tip, !flooded.is_empty(), &tr("Every plort is at full price already.")) {
        for at in flooded {
            cx.set(&at, 0.0.into());
        }
    }
}

/// The widest a table's column heading gets before it wraps.
const HEADING_W: f32 = 120.0;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn no_header_says_to_close_the_game() {
        const STOCK: [&str; 5] = ["Close the game first", "Close the emulator first", "Close the browser first", "Close the game before", "Everything else in this save is in the Advanced tab"];
        for s in all() {
            for text in [s.subtitle, s.place, s.note] {
                assert!(!STOCK.iter().any(|t| text.contains(t)), "{}: {text}", s.name);
            }
        }
    }

    #[test]
    fn a_filter_box_comes_with_the_fifteenth_row() {
        crate::i18n::set(Some("en"));
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let height = |rows: usize| {
            let mut h = 0.0;
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let top = ui.cursor().top();
                    filter(ui, "test", rows);
                    h = ui.cursor().top() - top;
                });
            });
            h
        };
        assert_eq!(height(14), 0.0);
        assert!(height(15) > 10.0);
    }

    #[test]
    fn the_numbers_of_a_list_all_have_step_buttons_or_none() {
        let root = serde_json::json!({"a": 5, "b": 120, "gold": 5001, "year": 1942, "name": "x", "part": 2.5, "on": true});
        let cx = GameCtx { root: &root, baseline: &root, tree: None, edits: vec![], archive: None, open_entry: None };
        assert!(cx.step_together(["/a", "/b", "/year", "/name", "/on", "/gone"]));
        assert!(!cx.step_together(["/a", "/part"]), "a decimal is typed");
        assert!(!cx.step_together(["/a", "/b", "/gold"]));
    }

    #[test]
    fn every_play_time_has_a_unit_the_editor_knows() {
        for s in all() {
            let rows = s.tiles.iter().chain(s.sections.iter().flat_map(|sec| sec.rows)).chain(s.tables.iter().flat_map(|t| t.cols));
            for (label, _) in rows {
                let named = ["Play time ", "Playtime", "Playing time", "Time played (", "Hours played", "Minutes played", "Seconds played"].iter().any(|n| label.starts_with(n));
                assert!(!named || play_time::unit(label).is_some(), "{}: {label}", s.name);
            }
        }
    }

    #[test]
    fn the_play_time_stands_in_the_header() {
        let s = all().iter().find(|s| s.name == "Supraland").expect("there is a Supraland editor");
        let root = serde_json::json!({"PlayerCoins": 5, "PlayerGametime": 62314.75});
        let tiles = tiles_of(&root, s);
        assert_eq!(tiles.last(), Some(&("Play time (seconds)", "/PlayerGametime".to_string())));
        let time = play_time::at(&root, tiles[1].0, &tiles[1].1).expect("it is a play time");
        assert_eq!(play_time::shown(&time, &root, &root["PlayerGametime"]).as_deref(), Some("17 h 18 min"));
    }

    #[test]
    fn a_year_is_shown_without_groups() {
        crate::i18n::set(Some("en"));
        let root = serde_json::json!({"City": {"Year": 1942, "Treasury": 1942}});
        let i = all().iter().position(|s| s.name == "Caesar III").unwrap();
        crate::widgets::set_plain(plain_numbers(i as u16, &root));
        assert_eq!(crate::widgets::shown_at("/City/Year", &root["City"]["Year"]), "1942");
        assert_eq!(crate::widgets::shown_at("/City/Treasury", &root["City"]["Treasury"]), "1,942");
        crate::widgets::set_plain(vec![]);
    }

    #[test]
    fn tables_fill_the_width_they_have() {
        // Narrow and long: side by side, never more than four blocks or fewer than five rows each.
        assert!(table_shape(200.0, 1100.0, 60, 1) == TableShape::Blocks(4));
        assert!(table_shape(200.0, 1100.0, 12, 1) == TableShape::Blocks(2));
        assert!(table_shape(200.0, 1100.0, 4, 1) == TableShape::Blocks(1));
        assert!(table_shape(600.0, 1100.0, 60, 4) == TableShape::Blocks(1));
        // Too wide: a few rows with many values are turned, a long table scrolls.
        assert!(table_shape(1500.0, 1100.0, 4, 12) == TableShape::Turned);
        assert!(table_shape(1500.0, 1100.0, 30, 12) == TableShape::Blocks(1));
        assert!(table_shape(1500.0, 1100.0, 0, 12) == TableShape::Blocks(1));
    }

    fn put(root: &mut Value, ptr: &str, v: Value) {
        let mut cur = root;
        // The last entry of a list of one is the entry itself.
        let parts: Vec<String> = ptr.split('/').skip(1).filter(|s| *s != "$").map(|s| s.replace("~1", "/").replace("~0", "~")).collect();
        for (i, k) in parts.iter().enumerate() {
            // Two arrays side by side: the wanted name goes at the end of one, the value of the other.
            if let Some((names, wanted)) = k.strip_prefix('^').and_then(|s| s.split_once('=')) {
                let at = resolve(cur, &format!("/{k}/{}", parts[i + 1]));
                if cur.pointer(&at).is_none() {
                    for (key, v) in [(names, json!(wanted)), (&parts[i + 1], json!({}))] {
                        if !cur[key].is_array() {
                            cur[key] = json!([]);
                        }
                        cur[key].as_array_mut().unwrap().push(v);
                    }
                }
                let at = resolve(cur, &format!("/{k}/{}", parts[i + 1]));
                let cell = cur.pointer_mut(&at).unwrap();
                let rest: String = parts[i + 2..].iter().map(|p| format!("/{p}")).collect();
                return if rest.is_empty() { *cell = v } else { put(cell, &rest, v) };
            }
            // A list of a name and then its number: the named entry, with the counted one after it.
            let next = parts.get(i + 1).is_some_and(|p| p == "+1");
            if let Some((field, wanted)) = k.strip_prefix("=?").and_then(|s| s.split_once('=')).filter(|_| next || cur.is_array()) {
                if !cur.is_array() {
                    *cur = json!([]);
                }
                let list = cur.as_array_mut().unwrap();
                let at = list.iter().position(|e| holds(e, &field.replace('/', "~1"), wanted)).unwrap_or_else(|| {
                    let mut entry = json!({});
                    put(&mut entry, &format!("/{field}"), json!(wanted));
                    list.extend([entry, json!({})]);
                    list.len() - 2
                });
                let rest: String = parts[i + 1 + usize::from(next)..].iter().map(|p| format!("/{p}")).collect();
                return put(&mut list[at + usize::from(next)], &rest, v);
            }
            if !cur.is_object() {
                *cur = json!({});
            }
            let o = cur.as_object_mut().unwrap();
            if i + 1 == parts.len() {
                o.entry(k.clone()).or_insert(v);
                return;
            }
            cur = o.entry(k.clone()).or_insert(json!({}));
        }
    }

    #[test]
    fn ids_read_as_names() {
        let read = |id: &str| readable_id(id).unwrap_or_default();
        assert_eq!(read("Hero_Aurena"), "Aurena");
        assert_eq!(read("a2_ShangriLa_s1"), "Shangri La");
        assert_eq!(read("hummer_h2"), "Hummer H2");
        assert_eq!(read("ws_6900xd"), "WS 6900XD");
        assert_eq!(read("wpn_gauss_aes"), "Gauss Aes");
        assert_eq!(readable_id("Iron ore"), None);
        assert_eq!(readable_id("IronOre"), None);
        assert!(named_by_codes(["GoldCoin", "FirstAidKit", "Pistol", "spaceGirl"].into_iter()));
        assert!(!named_by_codes(["SolarBeam", "AncientPower", "PoisonPowder", "Ice Beam"].into_iter()), "names, one of them of two words");
        assert!(!named_by_codes(["McCoy", "DeShawn", "LeBron", "VanDyke", "Anna"].into_iter()), "names of people");
        assert!(named_by_codes(["MoonCompany", "CleverCompany", "SunCompany", "FE_LastCompany"].into_iter()));
        assert!(named_by_codes(["arkanoid", "cowsprint", "bubbleShooter2"].into_iter()));
        assert!(!named_by_codes(["anna", "tom", "eve"].into_iter()), "names a player typed");
        assert_eq!(code_in_words("spaceGirl"), "Space Girl");
        assert_eq!(code_in_words("arkanoid"), "Arkanoid");
        assert_eq!(code_in_words("MoveAndBuild"), "Move and Build");
        assert_eq!(code_in_words("MemoryCube02"), "Memory Cube 02");
        assert_eq!(code_in_words("SMGAmmo"), "SMG Ammo");
        assert_eq!(code_in_words("bLampLit"), "Lamp Lit");
        assert_eq!(code_in_words("FE_LastCompany"), "FE Last Company");
        assert_eq!(code_in_words("0401KKaraArrested"), "0401K Kara Arrested");
        let rounds = List { title: "Rounds", path: "/Rounds", shape: Shape::Map, names: &[("ammo_9x18_fmj", "9x18 mm")], max: None };
        assert_eq!(name_of(&rounds, "ammo_9x18_fmj (box 12)"), "9x18 mm (12)");
        assert_eq!(name_of(&rounds, "Medkit (large)"), "Medkit (large)");
        assert_eq!(name_of(&rounds, "coconut"), "Coconut");
        assert_eq!(short_item_name("R.O.B."), "R.O.B.");
        assert_eq!(short_item_name("Battle Scene / Final Boss"), "Battle Scene / Final Boss");
        assert_eq!(short_item_name("/Game/x/BP_Item.BP_Item_C"), "Item");
        assert_eq!(short_item_name("Quest.Main.LostKey"), "Lost Key");
    }

    #[test]
    fn no_section_shows_a_value_twice() {
        let twice: Vec<String> = all()
            .iter()
            .flat_map(|s| s.sections.iter().map(move |sec| (s.name, sec)))
            .flat_map(|(name, sec)| {
                let mut seen = std::collections::HashSet::new();
                sec.rows.iter().filter(move |(_, p)| !seen.insert(*p)).map(move |(_, p)| format!("{name}, {}: {p}", sec.title))
            })
            .collect();
        assert!(twice.is_empty(), "{twice:#?}");
    }

    #[test]
    fn a_dotnet_screen_asks_for_a_plain_class_name() {
        // The reader names a generic list `List`, without the parts and versions after its name.
        for s in all() {
            let class = s.kind.and_then(|k| k.strip_prefix(".NET BinaryFormatter ("));
            assert!(class.is_none_or(|c| !c.contains([',', '`', '['])), "{}: {:?}", s.name, s.kind);
        }
    }

    #[test]
    fn a_class_path_is_named_by_its_last_part() {
        let t = Table { title: "Bag", path: "/Bag", name: &[], only: &[], names: &[("Fuel_CoalSlug", "Coal slug")], cols: &[] };
        assert_eq!(table_row_name(&t, "/Game/Core/Fuel/Fuel_CoalSlug.Fuel_CoalSlug_C".into()), "Coal slug");
    }

    #[test]
    fn a_step_can_look_up_the_same_place_in_the_array_beside() {
        let v = serde_json::json!({"p": {"keys": ["a", "r"], "values": [1, 7]}});
        assert_eq!(super::resolve(&v, "/p/^keys=r/values"), "/p/values/1");
        assert!(super::resolve(&v, "/p/^keys=x/values").starts_with("/\u{0}"));
        assert_eq!(super::name_path(&v, "/p/values", "1", "/^keys"), "/p/keys/1");
        assert_eq!(super::name_path(&v, "/p/values", "1", "/id"), "/p/values/1/id");
    }

    #[test]
    fn a_long_list_is_not_touhou_luna_nights() {
        let mut lines = vec![json!(1); 1000];
        assert_eq!(detect("JSON", &json!(vec![5; 200])), None);
        assert_eq!(detect("JSON", &json!(lines)), None);
        lines[107] = json!("02:54 07/03/2019");
        assert_eq!(detect("JSON", &json!(lines)).map(game_name), Some("Touhou Luna Nights"));
        lines[3] = json!({"id": 1});
        assert_eq!(detect("JSON", &json!(lines)), None);
    }

    #[test]
    fn the_second_savage_planet_game_has_its_own_screen() {
        let kind = "Unreal Engine save (TowersPlayerSaveGame)";
        let mut save = json!({"SaveGameData": {"LootStashInventoryItems": [{"LootId": "Base_Carbon", "AmountInInventory": 5}]}});
        assert_eq!(detect(kind, &save).map(game_name), Some("Journey to the Savage Planet"));
        save["SaveGameData"]["HomeSaveData"] = json!({});
        let found = detect(kind, &save).unwrap();
        assert_eq!(game_name(found), "Revenge of the Savage Planet");
        assert!(others(kind, &save, found).is_empty());
        // Nothing found yet: still not the first game's.
        save["SaveGameData"].as_object_mut().unwrap().remove("LootStashInventoryItems");
        assert_eq!(detect(kind, &save), None);
    }

    #[test]
    fn farming_simulator_17_is_not_taken_by_the_later_games() {
        // A 2017 careerSavegame.xml also has a map id and play time, as the 2019+ ones do.
        let fs17 = json!({"careerSavegame": {"settings": {"mapId": "Map01"}, "statistics": {"money": 1, "loan": 2, "playTime": 3}}});
        assert_eq!(detect("XML", &fs17).map(game_name), Some("Farming Simulator 17"));
        let fs19 = json!({"careerSavegame": {"settings": {"mapId": "MapUS"}, "statistics": {"money": 1, "playTime": 3}}});
        assert_eq!(detect("XML", &fs19).map(game_name), Some("Farming Simulator 19, 22 and 25: savegame"));
    }

    #[test]
    fn tags_around_a_name_are_left_out() {
        let shown = |name: &str| without_markup(name.to_string());
        assert_eq!(shown("<color=#008000ff>Shotgun</color>"), "Shotgun");
        assert_eq!(shown("<b>A</b> <- B </x>"), "A <- B </x>");
    }

    #[test]
    fn ids_without_a_name_are_written_in_words() {
        let names = &[("XP", "Experience"), ("ScoundrelID", "Scoundrel"), ("*", "words")][..];
        let shown = |id| named_in_words(names, id);
        assert_eq!(shown("XP").as_deref(), Some("Experience"));
        assert_eq!(shown("HERB_GODSBEARD_01").as_deref(), Some("Herb godsbeard 01"));
        assert_eq!(shown("Ann ScoundrelID").as_deref(), Some("Ann (Scoundrel)"));
        assert_eq!(shown("/Game/Ammo/Buckshot_Shell.Buckshot_Shell_C").as_deref(), Some("Buckshot shell"));
        assert_eq!((shown("94"), named_in_words(&names[..2], "HERB")), (None, None));
    }

    #[test]
    fn names_sort_as_people_read_them() {
        let mut v = vec!["Slot 10", "slot 2", "Axe", "Item 3", "bow"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["Axe", "bow", "Item 3", "slot 2", "Slot 10"]);
    }

    /// A made-up save with every value of the spec in it.
    pub(crate) fn synthetic(s: &Spec) -> Value {
        if s.name == "Touhou Luna Nights" {
            let mut lines = vec![json!(1); 1000];
            lines[107] = json!("02:54 07/03/2019");
            return Value::Array(lines);
        }
        let mut root = json!({});
        for m in s.markers {
            put(&mut root, m, json!(5));
        }
        for (_, p) in s.tiles {
            put(&mut root, p, json!(5));
        }
        for sec in s.sections {
            for (_, p) in sec.rows {
                put(&mut root, p, json!(5));
            }
        }
        for l in s.lists {
            let mut ids: Vec<&str> = l.max.as_ref().map_or(vec![], |m| m.ids.to_vec());
            ids.push("999999");
            match &l.shape {
                Shape::Array { id_key, qty_keys, .. } => {
                    let arr: Vec<Value> = ids
                        .iter()
                        .map(|id| {
                            let mut o = serde_json::Map::new();
                            put_field(&mut o, id_key, id.parse::<i64>().map_or_else(|_| json!(id), |n| json!(n)));
                            let low = l.max.as_ref().is_some_and(|m| m.takes(id));
                            for k in *qty_keys {
                                put_field(&mut o, k, json!(if low { 0 } else { 3 }));
                            }
                            // Cap 0 lists read each stack's own limit from MaxAmount.
                            if l.max.as_ref().is_some_and(|m| m.cap == 0) {
                                o.insert("MaxAmount".to_string(), json!(9999));
                            }
                            Value::Object(o)
                        })
                        .collect();
                    root.pointer_mut("/").map(|_| ());
                    set_path(&mut root, l.path, Value::Array(arr));
                }
                Shape::Map => {
                    let o: serde_json::Map<String, Value> =
                        ids.iter().map(|id| (id.to_string(), json!(if l.max.as_ref().is_some_and(|m| m.takes(id)) { 0 } else { 3 }))).collect();
                    set_path(&mut root, l.path, Value::Object(o));
                }
                Shape::Slots { .. } => unreachable!("only tables have slots"),
                Shape::Records { qty_key } => {
                    let rows: serde_json::Map<String, Value> = ids
                        .iter()
                        .map(|id| (id.to_string(), json!({ *qty_key: if l.max.as_ref().is_some_and(|m| m.takes(id)) { 0 } else { 3 }, "MaxAmount": 9999 })))
                        .collect();
                    // Several lists can show parts of the same records.
                    let mut o = root.pointer(l.path).and_then(Value::as_object).cloned().unwrap_or_default();
                    o.extend(rows);
                    set_path(&mut root, l.path, Value::Object(o));
                }
                // The first free id owned, and a story id; the rest are left to tick.
                Shape::Ids { free, .. } => {
                    let own: Vec<Value> = free.iter().take(1).chain(l.names.iter().map(|(i, _)| i).find(|i| !free.contains(i))).map(|i| json!(i)).collect();
                    set_path(&mut root, l.path, Value::Array(own));
                }
            }
        }
        // A list without a Max button may sit over a marker; the marker still has to be there.
        for m in s.markers {
            let in_maxed_list = s.lists.iter().any(|l| l.max.is_some() && m.starts_with(l.path));
            if !in_maxed_list && root.pointer(&resolve(&root, m)).is_none() {
                put(&mut root, m, json!(5));
            }
        }
        root
    }

    fn set_path(root: &mut Value, ptr: &str, v: Value) {
        let parts: Vec<&str> = ptr.split('/').skip(1).collect();
        let mut cur = root;
        for (i, k) in parts.iter().enumerate() {
            if !cur.is_object() {
                *cur = json!({});
            }
            let o = cur.as_object_mut().unwrap();
            if i + 1 == parts.len() {
                o.insert(k.to_string(), v);
                return;
            }
            cur = o.entry(k.to_string()).or_insert(json!({}));
        }
    }

    #[test]
    fn the_experience_a_level_takes_follows_the_level() {
        let root = json!({"AC_Leveling": {"Current Level": 1, "Level Max Experience": 1000.0, "Leveling Data": {"1": 500.0, "2": 1000.0}}});
        let got = level_threshold(&json!({"AC_Leveling": {"Level Max Experience": 1000.0, "Leveling Data": {"1": 500.0, "2": 1000.0}}}), &json!(2), &json!(1));
        assert_eq!(got, Some(("/AC_Leveling/Level Max Experience".to_string(), json!(500.0))));
        assert_eq!(level_threshold(&root, &json!(1), &json!(2)), None);
    }

    #[test]
    fn long_class_paths_are_shortened_in_tables() {
        assert_eq!(short_item_name("/Game/Items/Consumable/BP_Potion_Heal.BP_Potion_Heal_C"), "Potion Heal");
        assert_eq!(short_item_name("ELevelId::Level_0"), "Level 0");
        assert_eq!(short_item_name("ESwordType::ForcePush"), "Force Push");
        assert_eq!(short_item_name("Potion"), "Potion");
        assert_eq!(short_item_name("tutorial_BIS"), "Tutorial BIS");
        assert_eq!(short_item_name("01_02"), "01_02");
        assert_eq!(short_item_name("7.62 x 51mm"), "7.62 x 51mm");
    }

    /// Thymesia's items hold long Unreal class paths; the table must stay inside a phone screen.
    #[test]
    fn thymesia_items_fit_at_phone_width() {
        // The language is shared by every test: another test's language would change the text widths.
        crate::i18n::set(Some("en"));
        let i = all().iter().position(|s| s.name == "Thymesia").unwrap();
        let s = &all()[i];
        let mut root = synthetic(s);
        let long = "/Game/Blueprints/Items/Consumable/Ingredients/BP_ItemIngredient_VeryLongName.BP_ItemIngredient_VeryLongName_C";
        root["Items"] = json!([
            {"ItemClass_5_E011FB07474AE88DE12C199DE8B52EAE": long, "Quantity_2_E0AE79EF4A4E386C95FE7C9479CAD4DC": 3},
            {"ItemClass_5_E011FB07474AE88DE12C199DE8B52EAE": long, "Quantity_2_E0AE79EF4A4E386C95FE7C9479CAD4DC": 5}
        ]);
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut bad = vec![];
        for frame in 0..3 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 800.0))), ..Default::default() };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let mut cx = GameCtx { root: &root, baseline: &root, tree: None, edits: vec![], archive: None, open_entry: None };
                        show(i as u16, ui, &mut cx);
                    });
                });
            });
            if frame == 2 {
                bad = crate::app::layout_tests::cut_off_text(&out);
            }
        }
        assert!(bad.is_empty(), "cut off: {bad:?}");
    }

    #[test]
    fn only_shows_named_rows_and_leaves_out_bang_rows() {
        assert!(only_keeps(&[], &["anything"]));
        assert!(only_keeps(&["a", "b"], &["a"]) && !only_keeps(&["a", "b"], &["c"]));
        assert!(!only_keeps(&["!0 -1"], &["0 -1"]) && only_keeps(&["!0 -1"], &["0 8"]));
        assert!(!only_keeps(&["!$*"], &["$item_potion"]) && only_keeps(&["!$*"], &["Rapid bolt wand"]));
        assert!(only_keeps(&["a", "!b"], &["a"]) && !only_keeps(&["a", "!b"], &["b"]) && !only_keeps(&["a", "!b"], &["c"]));
        // A row listed by the name it is shown with (an id with a name table).
        assert!(only_keeps(&["Roubles"], &["5449016a4bdc2d6f028b456f", "Roubles"]));
    }

    #[test]
    fn a_star_step_makes_rows_of_nested_entries() {
        let root = json!({"bags": {"player_0": {"items": {"0": {"id": "axe"}}}, "a/b": {"items": {"3": {"id": "log"}, "4": 1}}, "c": {"items": []}},
            "heroes": [{"side": 0, "army": [{"n": 1}, {"n": 2}]}, {"side": -1, "army": [{"n": 3}]}]});
        let rows = |p: &str| nested_rows(&root, p).map(|(_, r)| r);
        assert_eq!(rows("/bags/*!player_/items").unwrap(), ["a~1b/items/3"]);
        assert_eq!(rows("/heroes/*?side=0/army").unwrap(), ["0/army/0", "0/army/1"]);
        assert_eq!(rows("/heroes/*?side=-1").unwrap(), ["1"]);
        let league = json!({"teams": [{"id": 5, "own": 0}, {"id": 7, "own": 1}], "players": [{"team": 5}, {"team": 7}, {"team": 9}]});
        assert_eq!(nested_rows(&league, "/players/*?team=@teams?own=1#id").unwrap().1, ["1"]);
        assert_eq!(rows("/heroes/*").unwrap().len(), 2);
        assert_eq!(rows("/bags/player_0/*/").unwrap(), ["items/0"]);
        assert!(rows("/heroes").is_none());
        assert!(rows("/a/**/b").is_none());
        let train = json!({"wagons": [{"chests": [{"items": [{"n": 1}, {"n": 2}]}, {"items": []}]}, {"chests": []}, {"chests": [{"items": [{"n": 3}]}]}]});
        assert_eq!(nested_rows(&train, "/wagons/*/chests/*/items").unwrap().1, ["0/chests/0/items/0", "0/chests/0/items/1", "2/chests/0/items/0"]);
        assert_eq!(resolve(&root, "/heroes/=?side=-1/army/0/n"), "/heroes/1/army/0/n");
        assert!(root.pointer(&resolve(&root, "/heroes/=?side=5/army")).is_none());
    }

    #[test]
    fn a_plus_step_is_the_entry_after_the_one_found() {
        let root = json!({"data": [{"k": "0.name", "v": {"#text": "Gold"}}, {"k": "0.count", "v": {"#text": 7}}]});
        assert_eq!(resolve(&root, "/data/=?v~1#text=Gold/+1/v/#text"), "/data/1/v/#text");
        assert!(root.pointer(&resolve(&root, "/data/=?k=0.count/+1/v")).is_none());
        assert!(root.pointer(&resolve(&root, "/data/=?v~1#text=Iron/+1/v")).is_none());
    }

    #[test]
    fn an_entry_is_found_by_a_text_with_slashes() {
        let root = json!({"bag": [{"item": "/Game/Hat", "n": 1}, {"item": "/Game/Money", "n": 7}]});
        assert_eq!(resolve(&root, "/bag/=?item=~1Game~1Money/n"), "/bag/1/n");
        assert!(root.pointer(&resolve(&root, "/bag/=?item=~1Game~1Rope/n")).is_none());
    }

    #[test]
    fn a_dollar_step_is_the_last_entry() {
        let many = json!({"days": [{"cash": 1}, {"cash": 2}]});
        let one = json!({"days": {"cash": 1}});
        assert_eq!(resolve(&many, "/days/$/cash"), "/days/1/cash");
        assert_eq!(resolve(&many, "/days/$"), "/days/1");
        assert_eq!(resolve(&one, "/days/$/cash"), "/days/cash");
        assert!(json!({"days": []}).pointer(&resolve(&json!({"days": []}), "/days/$/cash")).is_none());
        assert_eq!(resolve(&json!({"$type": 1}), "/$type"), "/$type");
        let log = json!({"log": [{"d": {"a": 1}}, {"d": {"a": 2, "b": 5}}, {"d": {"c": 3}}]});
        assert_eq!(resolve(&log, "/log/$?d~1a/d/a"), "/log/1/d/a");
        assert!(log.pointer(&resolve(&log, "/log/$?d~1z/d/z")).is_none());
    }

    /// Resident Evil 2 names its items ("id -1") and weapons ("0 id"); an id without a name
    /// shows as "Item <id>", and a table without names keeps its text as it is.
    #[test]
    fn resident_evil_2_rows_are_named() {
        let s = all().iter().find(|s| s.name == "Resident Evil 2 (2019)").unwrap();
        for t in s.tables {
            assert_eq!(table_row_name(t, "15 -1".into()), "Handgun Ammo");
            assert_eq!(table_row_name(t, "0 21".into()), "MQ 11");
            assert_eq!(table_row_name(t, "0 1".into()), "Matilda");
            assert_eq!(table_row_name(t, "999 -1".into()), "Item 999");
            assert_eq!(table_row_name(t, "999.0".into()), "Item 999");
            assert_eq!(table_row_name(t, "0 998".into()), "Item 998");
        }
        let re3 = all().iter().find(|s| s.name == "Resident Evil 3 (2020)").unwrap();
        for t in re3.tables {
            assert_eq!(table_row_name(t, "31 -1".into()), "Handgun Ammo");
            assert_eq!(table_row_name(t, "0 7".into()), "Infinite MUP Handgun");
        }
    }

    /// Resident Evil 2 and 3 keep every inventory and item box slot, empty ones as item 0 and
    /// weapon -1; those are left out of the tables and their counts.
    #[test]
    fn resident_evil_tables_leave_out_empty_slots() {
        // Titles are translated, so no other test may have switched the language meanwhile.
        crate::i18n::set(Some("en"));
        for game in ["Resident Evil 2 (2019)", "Resident Evil 3 (2020)"] {
            let i = all().iter().position(|s| s.name == game).unwrap();
            let s = &all()[i];
            let slot = |item: i64, weapon: i64, count: i64| json!({"DefaultItem": {"ItemId": item, "WeaponId": weapon, "Count": count}});
            let mut root = synthetic(s);
            let t = s.tables.iter().find(|t| t.title == "Inventory 1").unwrap();
            // The table's path resolved against a list holding one entry per hash step.
            let mut cur = &mut root;
            for seg in t.path.split('/').skip(1) {
                if let Some(h) = seg.strip_prefix('@') {
                    *cur = json!([{"_Hash": h.parse::<u64>().unwrap()}]);
                    cur = &mut cur.as_array_mut().unwrap()[0];
                } else if let Ok(n) = seg.parse::<usize>() {
                    if !cur.is_array() {
                        *cur = json!([]);
                    }
                    let a = cur.as_array_mut().unwrap();
                    while a.len() <= n {
                        a.push(json!({}));
                    }
                    cur = &mut a[n];
                } else {
                    if !cur.is_object() {
                        *cur = json!({});
                    }
                    cur = cur.as_object_mut().unwrap().entry(seg.to_string()).or_insert(json!({}));
                }
            }
            *cur = json!([slot(0, 8, 9), slot(0, -1, 1), slot(15, -1, 3), slot(0, -1, 1)]);
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            for _ in 0..2 {
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let mut cx = GameCtx { root: &root, baseline: &root, tree: None, edits: vec![], archive: None, open_entry: None };
                        crate::game_ui::show(crate::game_ui::Game::Simple(i as u16), ui, &mut cx);
                    });
                });
            }
            let titles: Vec<String> = crate::game_ui::sections(&ctx).into_iter().map(|s| s.title).collect();
            assert!(titles.iter().any(|t| t == "Inventory 1 (2)"), "{game}: {titles:?}");
        }
    }

    #[test]
    fn hash_steps_find_the_entry_wherever_it_sits() {
        let a = json!({"m": [{"_Hash": 5, "x": 1}, {"_Hash": 9, "x": 2}]});
        let b = json!({"m": [{"_Hash": 9, "x": 2}, {"_Hash": 7}, {"_Hash": 5, "x": 1}]});
        for root in [&a, &b] {
            assert_eq!(root.pointer(&resolve(root, "/m/@9/x")).and_then(Value::as_i64), Some(2));
            assert_eq!(root.pointer(&resolve(root, "/m/@5/x")).and_then(Value::as_i64), Some(1));
        }
        assert!(a.pointer(&resolve(&a, "/m/@7/x")).is_none());
    }

    #[test]
    fn last_and_guard_steps() {
        let slot = json!({"Avatar2_0.money": 5});
        assert_eq!(resolve(&slot, "/*.money"), "/Avatar2_0.money");
        assert!(slot.pointer(&resolve(&slot, "/*.exp")).is_none());

        let root = json!({"game": "two", "history": [{"gold": 1}, {"gold": 7}], "empty": []});
        assert_eq!(resolve(&root, "/history/$/gold"), "/history/1/gold");
        assert!(root.pointer(&resolve(&root, "/empty/$/gold")).is_none());
        assert_eq!(resolve(&root, "/=?game=two/history/0"), "/history/0");
        assert!(root.pointer(&resolve(&root, "/=?game=one/history/0")).is_none());
    }

    #[test]
    fn deep_steps_find_a_field_wherever_it_sits() {
        let a = json!({"S": {"Managers": [{"_Hash": 1, "Other": 3}, {"_Hash": 2, "MoneySave": {"_Gold": 50}}]}});
        let b = json!({"S": {"MoneySave": {"_Gold": 70}, "x/y": [{"Deep": {"MoneySave": {"_Gold": 1}}}]}});
        assert_eq!(resolve(&a, "/**/MoneySave/_Gold"), "/S/Managers/1/MoneySave/_Gold");
        assert_eq!(a.pointer(&resolve(&a, "/**/MoneySave/_Gold")).and_then(Value::as_i64), Some(50));
        assert_eq!(b.pointer(&resolve(&b, "/**/MoneySave/_Gold")).and_then(Value::as_i64), Some(70));
        assert_eq!(resolve(&b, "/S/x~1y/**/MoneySave/_Gold"), "/S/x~1y/0/Deep/MoneySave/_Gold");
        assert!(a.pointer(&resolve(&a, "/**/Nowhere/x")).is_none());
        let r = json!({"Card": {"_Rank": 1}, "Progress": [{"_Rank": 7, "_RankPoint": 70}]});
        assert_eq!(resolve(&r, "/**/?_RankPoint/_Rank"), "/Progress/0/_Rank");
        assert_eq!(resolve(&r, "/**/_Rank"), "/Card/_Rank");
        // Found again from the cache, and a changed value is still read.
        let mut c = a.clone();
        *c.pointer_mut("/S/Managers/1/MoneySave/_Gold").unwrap() = json!(9);
        assert_eq!(c.pointer(&resolve(&c, "/**/MoneySave/_Gold")).and_then(Value::as_i64), Some(9));
        assert_eq!(c.pointer(&resolve(&c, "/**/MoneySave/_Gold")).and_then(Value::as_i64), Some(9));
        // Not found, then the save gains the object: found (the cache keys on the structure).
        let mut d = json!({"S": {"Managers": [{"_Hash": 1}]}});
        assert!(d.pointer(&resolve(&d, "/**/MoneySave/_Gold")).is_none());
        d["S"]["Managers"].as_array_mut().unwrap().push(json!({"MoneySave": {"_Gold": 4}}));
        assert_eq!(d.pointer(&resolve(&d, "/**/MoneySave/_Gold")).and_then(Value::as_i64), Some(4));
    }

    /// The table-driven screens in every language: translated text must not be cut off at the
    /// side of its box where the English fits (checked at a desktop and a phone width).
    /// In four parts, which run side by side.
    fn translated_screens_fit(part: usize) {
        // "<text> spans A..B but is clipped to C..D": text that starts in the last 120 px of its area.
        let scrolled_out = |t: &str| -> bool {
            let nums: Vec<f32> = t.rsplit("spans ").next().unwrap_or("").split(|c: char| !(c.is_ascii_digit() || c == '-')).filter_map(|x| x.parse().ok()).collect();
            nums.len() >= 4 && nums[0] > nums[3] - 120.0
        };
        // One window for them all, emptied before each: it keeps the letters it has drawn, which
        // take longest to make.
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let cut = |i: usize, root: &Value, w: f32| -> Vec<String> {
            ctx.memory_mut(|m| {
                let mut empty = egui::Memory::default();
                empty.options = m.options.clone();
                *m = empty;
            });
            let mut bad = vec![];
            for frame in 0..3 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 800.0))), ..Default::default() };
                let out = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            let mut cx = GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None };
                            show(i as u16, ui, &mut cx);
                        });
                    });
                });
                if frame == 2 {
                    bad = crate::app::layout_tests::cut_off_text(&out).into_iter()
                        // Not a squeezed label: a column of a table that scrolls sideways, mostly out of view.
                        .filter(|t| !t.starts_with("\"\u{1F525}") && !scrolled_out(t))
                        .collect();
                }
            }
            bad
        };
        let mut problems = vec![];
        for (i, s) in all().iter().enumerate().filter(|(i, _)| i % 4 == part) {
            let root = synthetic(s);
            for w in [1000.0, 380.0] {
                crate::i18n::set(Some("en"));
                let base = cut(i, &root, w).len();
                for lang in crate::i18n::LANGS.iter().skip(1).map(|l| l.code) {
                    crate::i18n::set(Some(lang));
                    let now = cut(i, &root, w);
                    if now.len() > base {
                        problems.push(format!("{} at {w} {lang}: {} cut off (English {base}), e.g. {}", s.name, now.len(), now[0]));
                    }
                }
            }
        }
        crate::i18n::set(Some("en"));
        problems.sort();
        problems.dedup();
        assert!(problems.is_empty(), "{} translated texts are cut off:\n{}", problems.len(), problems.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    }

    #[test]
    fn translated_screens_fit_part_1() {
        translated_screens_fit(0);
    }

    #[test]
    fn translated_screens_fit_part_2() {
        translated_screens_fit(1);
    }

    #[test]
    fn translated_screens_fit_part_3() {
        translated_screens_fit(2);
    }

    #[test]
    fn translated_screens_fit_part_4() {
        translated_screens_fit(3);
    }

    /// "Equip all skills" ticks only the skills that are off, and greys out once all are on.
    #[test]
    fn aot2_equip_all_skills_ticks_every_skill() {
        let root = json!({ "Skills": { "Willpower": { "Equipped": "No" }, "Robbery Lv. 2": { "Equipped": "No" }, "Swoop Attack": { "Equipped": "Yes" } } });
        let rows: Vec<(String, String)> = root["Skills"].as_object().unwrap().keys().map(|k| (k.clone(), k.clone())).collect();
        let ctx = egui::Context::default();
        let press = |root: &Value| {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new(super::super::QA_CLICK), tr("Equip all skills").to_string()));
            let mut edits = vec![];
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut cx = GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None };
                    equip_all_skills(ui, &mut cx, "/Skills", &rows);
                    edits = cx.edits;
                });
            });
            edits
        };
        let mut edits = press(&root);
        edits.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(edits, vec![("/Skills/Robbery Lv. 2/Equipped".to_string(), json!("Yes")), ("/Skills/Willpower/Equipped".to_string(), json!("Yes"))]);
        let mut after = root.clone();
        for (p, v) in edits {
            *after.pointer_mut(&p).unwrap() = v;
        }
        assert!(press(&after).is_empty(), "nothing left to equip, so the button does nothing");
    }

    #[test]
    fn max_reaches_table_rows_and_items_named_by_slot() {
        let run = |root: &Value, l: &List| -> Vec<(String, i64)> {
            let mut cx = GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None };
            apply_max(&mut cx, l);
            cx.edits.iter().map(|(p, v)| (p.clone(), v.as_i64().unwrap())).collect()
        };
        let slot = |name: &str, n: i64| json!({"prefabName": "ItemStack", "name": name, "quantity": n, "enchantmentLevel": 0});
        let will = json!({"gameSlot": {"willInventory": [slot("Iron Bar", 3), slot("Hardened Steel", 1), slot("HP Potion I", 2), slot("", 0), slot("Wires", 10)]}});
        assert_eq!(run(&will, &TABLE_MAX[0].2), vec![("/gameSlot/willInventory/0/quantity".to_string(), 10), ("/gameSlot/willInventory/1/quantity".to_string(), 5)]);
        let bag = json!({"Inventory": {"Slot 1": {"Item": "Screw", "Quantity": 7}, "Slot 2": {"Item": "Potion", "Quantity": 3}, "Slot 3": {"Item": "Steel Pipe", "Quantity": 100}}});
        assert_eq!(run(&bag, &TABLE_MAX[1].2), vec![("/Inventory/Slot 1/Quantity".to_string(), 100)]);
        let vs = json!({"Backpack": {"slot 1: gearbag": 1, "bag 1 slot 2: ingot-copper": 3, "bag 1 slot 3: stick": 57, "bag 2 slot 1: bread-flax-perfect": 2}});
        let l = all().iter().find(|s| s.name == "Vintage Story").unwrap().lists.iter().find(|l| l.title == "Backpack").unwrap();
        assert_eq!(run(&vs, l), vec![("/Backpack/bag 1 slot 2: ingot-copper".to_string(), 16), ("/Backpack/bag 1 slot 3: stick".to_string(), 64)]);
    }

    #[test]
    fn every_spec_detects_draws_and_maxes() {
        for (i, s) in all().iter().enumerate() {
            let root = synthetic(s);
            let kind = s.kind.unwrap_or("JSON");
            let found = super::super::detect(kind, &root);
            assert_eq!(found, Some(super::super::Game::Simple(i as u16)), "{} not detected", s.name);
            // Draw it.
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0))), ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut cx = GameCtx { root: &root, baseline: &root, tree: None, edits: vec![], archive: None, open_entry: None };
                    show(i as u16, ui, &mut cx);
                });
            });
            // The max button raises its materials, mirrors the copies and leaves others alone.
            for l in s.lists {
                let Some(m) = &l.max else { continue };
                let mut cx = GameCtx { root: &root, baseline: &root, tree: None, edits: vec![], archive: None, open_entry: None };
                let n = apply_max(&mut cx, l);
                // "*" also takes the row that stands for other items.
                let want = m.ids.len() + usize::from(m.ids.contains(&"*"));
                assert_eq!(n, want, "{}: {}", s.name, l.title);
                let mut after = root.clone();
                for (p, v) in &cx.edits {
                    *after.pointer_mut(p).unwrap() = v.clone();
                }
                let arr = after.pointer(l.path).unwrap();
                match &l.shape {
                    Shape::Array { id_key, qty_keys, .. } => {
                        for e in arr.as_array().unwrap() {
                            let id = match field(e, id_key).unwrap() { Value::String(s) => s.clone(), n => n.to_string() };
                            let cap = m.caps.iter().find(|(c, _)| *c == id).map_or(m.cap, |(_, c)| *c);
                            let cap = if cap == 0 { 9999 } else { cap };
                            let want = if m.takes(&id) { cap } else { 3 };
                            for k in *qty_keys {
                                assert_eq!(field(e, k).unwrap().as_i64(), Some(want), "{} {id} {k}", s.name);
                            }
                        }
                    }
                    Shape::Map => {
                        for (id, v) in arr.as_object().unwrap() {
                            let cap = m.caps.iter().find(|(c, _)| *c == id.as_str()).map_or(m.cap, |(_, c)| *c);
                            let want = if m.takes(id) { cap } else { 3 };
                            assert_eq!(v.as_i64(), Some(want), "{} {id}", s.name);
                        }
                    }
                    Shape::Slots { .. } => unreachable!("only tables have slots"),
                    Shape::Records { qty_key } => {
                        for (id, v) in arr.as_object().unwrap() {
                            let cap = m.caps.iter().find(|(c, _)| *c == id.as_str()).map_or(m.cap, |(_, c)| *c);
                            let cap = if cap == 0 { 9999 } else { cap };
                            let want = if m.takes(id) { cap } else { 3 };
                            assert_eq!(v[*qty_key].as_i64(), Some(want), "{} {id}", s.name);
                        }
                    }
                    Shape::Ids { .. } => panic!("{}: an owned-ids list has no Max button", s.name),
                }
            }
        }
    }

    /// Research: a real save from SAVE_EDITOR_SIMPLE (files separated by `|`) opens on a simple screen.
    #[test]
    #[ignore]
    fn real_saves_open_on_simple_screens() {
        use crate::formats::{decode_with, Content, Options};
        let list = std::env::var("SAVE_EDITOR_SIMPLE").expect("SAVE_EDITOR_SIMPLE");
        for f in list.split('|').filter(|s| !s.is_empty()) {
            let path = std::path::Path::new(f);
            let mut o = Options::for_path(path);
            o.password = std::env::var("SAVE_EDITOR_PASSWORD").ok();
            let d = decode_with(&std::fs::read(path).unwrap(), &o);
            let (kind, root) = match &d.content {
                Content::Tree(t) => (t.kind_name.clone(), t.view.clone()),
                Content::Json { value, .. } => ("JSON".to_string(), value.clone()),
                _ => panic!("{f}: not a tree"),
            };
            let g = super::super::detect(&kind, &root);
            let Some(super::super::Game::Simple(i)) = g else { panic!("{f}: kind {kind:?} detected as {g:?}") };
            let s = &all()[i as usize];
            let shown = s.sections.iter().flat_map(|sec| sec.rows).filter(|(_, p)| root.pointer(&resolve(&root, p)).is_some()).count();
            let total: usize = s.sections.iter().map(|sec| sec.rows.len()).sum();
            println!("{f}: {} ({shown} of {total} values present)", s.name);
        }
    }
}

#[cfg(test)]
mod trials_of_mana_tests {
    /// TOM_SAMPLE: a real SDAT save opens on its screen, unchanged it writes back byte for byte,
    /// a count changes with its copy in the ring menu, and an item that wasn't there is added.
    #[test]
    #[ignore]
    fn item_counts_sample() {
        let Ok(f) = std::env::var("TOM_SAMPLE") else { return };
        let raw = std::fs::read(f).unwrap();
        let crate::formats::Content::Tree(mut t) = crate::formats::decode(&raw).content else { panic!("not a tree") };
        assert_eq!(super::game_name(super::detect(&t.kind_name, &t.view).expect("screen")), "Trials of Mana");
        assert_eq!(t.to_bytes().unwrap(), raw);
        let bag = |i: usize| format!("/InventoryListInfo/InventoryList/{i}/Num");
        t.set(&bag(3), 42.into()).unwrap();
        t.set(&bag(9), 5.into()).unwrap();
        t.set(&bag(23), 0.into()).unwrap();
        assert!(t.set(&bag(3), 100.into()).is_err());
        assert!(t.set(&bag(15), 11.into()).is_err());
        assert!(t.set(&bag(0), 0.into()).is_err(), "it is in the ring menu");
        let out = t.to_bytes().unwrap();
        if let Ok(o) = std::env::var("TOM_OUT") {
            std::fs::write(o, &out).unwrap();
        }
        let crate::formats::Content::Tree(back) = crate::formats::decode(&out).content else { panic!() };
        let list = &back.view["InventoryListInfo"]["InventoryList"];
        let seen = |i: usize| (list[i]["ItemType"].as_str().unwrap(), list[i]["Num"].as_i64().unwrap(), list[i]["InRingCommandNum"].as_i64().unwrap());
        assert_eq!(seen(3), ("EItemType::ITEM_ID_WALNUT", 42, 9));
        assert_eq!(seen(9), ("EItemType::ITEM_ID_EXP_BOOST_1", 5, 5));
        assert_eq!(seen(23), ("EItemType::ITEM_ID_NONE", 0, 0));
        let ring = back.view["InventoryListInfo"]["InRingCommandList"].as_array().unwrap();
        assert!(ring.iter().any(|e| e["ItemType"] == "EItemType::ITEM_ID_WALNUT" && e["Num"] == 42));
        // Back to what it was gives the file back.
        t.set(&bag(3), 11.into()).unwrap();
        t.set(&bag(9), 0.into()).unwrap();
        t.set(&bag(23), 3.into()).unwrap();
        assert_eq!(t.to_bytes().unwrap(), raw);
    }
}

#[cfg(test)]
mod mortal_shell_tests {
    /// MORTAL_SHELL_SAMPLE: a real GPData save opens on its screen, unchanged it writes back byte
    /// for byte, and an item count changes and reads back.
    #[test]
    #[ignore]
    fn item_counts_sample() {
        let Ok(f) = std::env::var("MORTAL_SHELL_SAMPLE") else { return };
        let raw = std::fs::read(f).unwrap();
        let crate::formats::Content::Tree(mut t) = crate::formats::decode(&raw).content else { panic!("not a tree") };
        assert_eq!(super::game_name(super::detect(&t.kind_name, &t.view).expect("screen")), "Mortal Shell");
        assert_eq!(t.to_bytes().unwrap(), raw);
        let list = "/SaveGameFile/InventoryItems_3_A146AD914BF14E66B6512E99EACB9BB1";
        let at = t.view.pointer(list).unwrap().as_array().unwrap().iter().position(|e| e["ID_35_21A6C172469948671FD3CB8A1BBED0DB"] == "Mushroom_Red").unwrap();
        let p = format!("{list}/{at}/Amount_104_5BD0F40343BC83E7582405A59DEF24E8");
        t.set(&p, 77.into()).unwrap();
        let out = t.to_bytes().unwrap();
        let crate::formats::Content::Tree(back) = crate::formats::decode(&out).content else { panic!() };
        assert_eq!(back.view.pointer(&p).and_then(|v| v.as_i64()), Some(77));
    }
}

#[cfg(test)]
mod uty_tests {
    #[test]
    #[ignore]
    fn undertale_yellow_sample() {
        let Ok(f) = std::env::var("UTY_SAMPLE") else { return };
        let text = std::fs::read_to_string(f).unwrap();
        let mut t = crate::fmt::ini::parse(&text, "sav").unwrap();
        assert_eq!(super::game_name(super::detect(&t.kind_name, &t.view).expect("spec matches")), "Undertale Yellow");
        t.set("/Save1/Gold", 9999.into()).unwrap();
        let out = String::from_utf8(t.to_bytes().unwrap()).unwrap();
        assert!(out.contains("Gold=\"9999\"") || out.contains("Gold=9999"), "{}", out.lines().find(|l| l.starts_with("Gold")).unwrap_or(""));
    }
}

#[cfg(test)]
mod dump_tests {
    #[test]
    #[ignore]
    fn dump_view() {
        let Ok(f) = std::env::var("DUMP_FILE") else { return };
        let d = crate::formats::decode(&std::fs::read(f).unwrap());
        if let crate::formats::Content::Tree(t) = &d.content {
            println!("KIND {}", t.kind_name);
            let s = serde_json::to_string_pretty(&t.view).unwrap();
            println!("{}", &s[..s.len().min(4000)]);
        } else {
            println!("not a tree");
        }
    }
}

#[cfg(test)]
mod delta_tests {
    #[test]
    #[ignore]
    fn deltatraveler_sample() {
        let Ok(f) = std::env::var("DELTA_SAMPLE") else { return };
        let raw = std::fs::read(f).unwrap();
        let mut d = crate::formats::decode(&raw);
        let crate::formats::Content::Tree(t) = &mut d.content else { panic!("not a tree") };
        assert_eq!(super::game_name(super::detect(&t.kind_name, &t.view).expect("spec matches")), "Deltatraveler");
        t.set("/gold", 9999.into()).unwrap();
        let out = crate::formats::encode(&d.layers, &d.content).unwrap();
        let d2 = crate::formats::decode(&out);
        let crate::formats::Content::Tree(t2) = &d2.content else { panic!("reopened as hex") };
        assert_eq!(t2.view.pointer("/gold").unwrap(), 9999);
    }
}

/// Every label, title and description the table-driven screens show (for the translation check).
pub fn texts() -> Vec<&'static str> {
    let mut out = vec![];
    for s in all().iter() {
        let from = out.len();
        out.push(s.tab);
        out.push(s.subtitle);
        out.extend(s.tiles.iter().map(|(c, _)| *c));
        for sec in s.sections {
            out.push(sec.title);
            out.extend(sec.rows.iter().map(|(l, _)| *l));
        }
        for l in s.lists {
            out.push(l.title);
            if let Some(m) = &l.max {
                out.push(m.about);
                if !m.label.is_empty() {
                    out.push(m.label);
                }
            }
        }
        for t in s.tables {
            out.push(t.title);
            out.extend(t.cols.iter().map(|(h, _)| *h));
            // Row names with a number ("Level {0}"), and those given by place that aren't people's names.
            out.extend(t.names.iter().filter(|(k, n)| *k == "#" || (k.starts_with('#') && n.contains(' '))).map(|(_, n)| *n));
        }
        // "Dawn of Sorrow: Japan: Slot 1" is translated part by part (see `tr_text`).
        if s.name.starts_with("Castlevania") && s.name != "Castlevania: Symphony of the Night" {
            let whole = out.split_off(from);
            out.extend(whole.iter().flat_map(|t| t.split(": ")).filter(|t| !t.contains(" of ") || t.contains('.')));
        }
        if s.name == "MediEvil II" || s.kind.is_some_and(|k| crate::fmt::layouts::LAYOUTS.iter().chain(crate::fmt::disc_games::LAYOUTS).chain(crate::fmt::console_layouts::LAYOUTS).chain(crate::fmt::console_saves::LAYOUTS).chain(crate::fmt::nintendo_saves::LAYOUTS).chain(crate::fmt::gdat::LAYOUTS).chain(crate::fmt::lz10_saves::LAYOUTS).chain(crate::fmt::luminous_arc::LAYOUTS).any(|l| l.kind == k)) {
            let whole = out.split_off(from);
            out.extend(whole.iter().map(|t| if t.starts_with("Slot ") { t.split_once(": ").map_or(*t, |(_, rest)| rest) } else { t }));
        }
        out.extend([s.place, s.note]);
    }
    out.extend(TABLE_MAX.iter().filter_map(|(_, _, l)| l.max.as_ref()).map(|m| m.about));
    out.retain(|t| !t.is_empty());
    out
}

/// See `game_ui::definition_words`.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn definition_words(text: &str) -> (Vec<(String, Vec<String>)>, Vec<String>) {
    let def = defs::Def::parse(text).unwrap();
    let picks = def.picks.iter().map(|g| (g.at.first().cloned().unwrap_or_default(), g.names.iter().map(|n| n[1].clone()).collect())).collect();
    let rows = def.tables.iter().flat_map(|t| t.names.iter().map(|n| n[1].clone())).collect();
    (picks, rows)
}

/// The lowest whole number there is, which a game writes for a score that was never set.
fn not_set(v: &Value) -> bool {
    v.as_i64() == Some(i64::from(i32::MIN))
}

/// The last part of a long class or asset path, in words: `/Game/x/BP_PotionHeal.BP_PotionHeal_C`
/// becomes `Potion Heal`, and the enum value `ELevelId::Level_0` becomes `Level 0`.
fn short_item_name(name: &str) -> String {
    if let Some((kind, value)) = name.rsplit_once("::") {
        if !value.is_empty() && !kind.contains(' ') {
            return in_words(value);
        }
    }
    // A written name can hold a dot too, such as `7.62 x 51mm` or `T.T.`.
    // "Battle Scene / Final Boss" is a name, not a path.
    if name.contains(" / ") || (!name.contains('/') && (!name.contains('.') || name.contains(' ') || name.ends_with('.'))) {
        // "tutorial_BIS" is a code too, only without a path in front. A numbered one ("01_02") reads best as it is.
        if !name.contains('_') || name.contains(' ') || name.starts_with(|c: char| c.is_ascii_digit()) {
            return name.to_string();
        }
        let words = in_words(name);
        let mut letters = words.chars();
        return letters.next().map_or_else(|| name.to_string(), |c| c.to_uppercase().chain(letters).collect());
    }
    let last = name.rsplit('/').next().unwrap_or(name);
    // A tag of several parts ends in what it names: "Quest.Main.LostKey". A class path repeats itself after its one dot.
    let tag = !name.contains('/') && name.matches('.').count() > 1;
    let last = if tag { last.rsplit('.').next() } else { last.split('.').next() }.unwrap_or(last);
    if last.is_empty() { name.to_string() } else { in_words(last) }
}

/// The 32 hex digits Unreal games know a thing by.
fn is_hex_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether a list is named by codes ("GoldCoin", "firstAidKit", "arkanoid") rather than by names,
/// a few of which may be written that way too ("SolarBeam").
fn named_by_codes<'a>(names: impl Iterator<Item = &'a str>) -> bool {
    let (mut all, mut joined, mut small) = (0, 0, 0);
    for n in names {
        if n.is_empty() || !n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return false;
        }
        all += 1;
        joined += usize::from(is_joined(n));
        small += usize::from(n.starts_with(|c: char| c.is_ascii_lowercase()));
    }
    // All in small letters may also be how a player typed the names of a party.
    all > 2 && joined > 0 && (joined > 2 && joined * 6 >= all || small == all)
}

/// Written as one word with a capital inside. Not "McKay", "LeBron" or "VanDyke", which people are called.
fn is_joined(name: &str) -> bool {
    let inside = |w: &[u8]| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase();
    name.as_bytes().windows(2).position(inside).is_some_and(|first| first > 2 || name.as_bytes()[first + 1..].windows(2).any(inside))
}

/// "GoldCoin" as "Gold Coin", "MoveAndBuild" as "Move and Build", "spaceGirl2" as "Space Girl 2"
/// and "0401KKaraArrested" as "0401K Kara Arrested".
fn code_in_words(name: &str) -> String {
    if name.contains('_') {
        return capital(&readable_id(name).unwrap_or_else(|| in_words(name)));
    }
    // The letter some programmers put before a yes or no: "bLampLit".
    let name = name.strip_prefix('b').filter(|n| n.starts_with(|c: char| c.is_ascii_uppercase())).unwrap_or(name);
    let c = name.as_bytes();
    let mut out = String::new();
    for (i, ch) in name.char_indices() {
        let small = |k: usize| c.get(k).is_some_and(u8::is_ascii_lowercase);
        let word_ends = i > 0
            && if ch.is_ascii_uppercase() {
                small(i - 1) || c[i - 1].is_ascii_uppercase() && small(i + 1)
            } else {
                ch.is_ascii_digit() && i > 2 && small(i - 1) && small(i - 2)
            };
        out.push_str(if word_ends { " " } else { "" });
        out.push(if i == 0 { ch.to_ascii_uppercase() } else { ch });
    }
    let last = out.split(' ').count() - 1;
    let words = out.split(' ').enumerate().map(|(i, w)| match w {
        "A" | "And" | "At" | "For" | "From" | "In" | "Of" | "On" | "Or" | "The" | "To" | "With" if i > 0 && i < last => w.to_ascii_lowercase(),
        _ => w.to_string(),
    });
    words.collect::<Vec<_>>().join(" ")
}

/// A code name in words: `BP_PotionHeal` becomes `Potion Heal`.
fn in_words(code: &str) -> String {
    let code = code.strip_prefix("BP_").or_else(|| code.strip_prefix("ID_")).unwrap_or(code);
    let mut out = String::new();
    let mut before = ' ';
    for c in code.chars() {
        let c = if c == '_' { ' ' } else { c };
        if c.is_uppercase() && before.is_lowercase() {
            out.push(' ');
        }
        out.push(c);
        before = c;
    }
    out
}

/// An id a game made of joined words, spelled as words: "Hero_Aurena" is "Aurena",
/// "a2_ShangriLa_s1" is "Shangri La". `None` for anything already written as a name.
fn readable_id(id: &str) -> Option<String> {
    if !id.contains('_') || id.contains([' ', '/', ':', '.', '#', '('])  || !id.is_ascii() || id.starts_with('_') {
        return None;
    }
    let words: Vec<&str> = id.split('_').filter(|w| !w.is_empty()).collect();
    // Letters for the kind of a thing, a lone act or scene number: `BP_`, `a2_`, `_s1`, `_C`.
    let noise = |w: &str| matches!(w, "BP" | "C" | "Hero" | "ID" | "DA" | "DT" | "SO" | "wpn" | "ammo" | "af" | "Item" | "Comp") || (w.len() == 2 && w.starts_with(['a', 's']) && w.as_bytes()[1].is_ascii_digit());
    let from = words.iter().position(|w| !noise(w))?;
    let to = words.iter().rposition(|w| !noise(w))? + 1;
    let name: Vec<String> = words[from..to].iter().flat_map(|w| spelled(w)).collect();
    name.iter().any(|w| w.chars().any(char::is_alphabetic)).then(|| name.join(" "))
}

/// One part of an id as words. Model codes keep their letters and digits together ("H2",
/// "6900XD"); anything else is split where a capital starts a word ("ShangriLa").
fn spelled(part: &str) -> Vec<String> {
    let has = |w: &str, f: fn(char) -> bool| w.chars().any(f);
    if part.len() <= 6 && has(part, |c| c.is_ascii_digit()) {
        return vec![part.to_ascii_uppercase()];
    }
    if part.len() <= 3 && !has(part, |c| "aeiouyAEIOUY".contains(c)) {
        return vec![part.to_ascii_uppercase()];
    }
    let mut out = vec![String::new()];
    let mut before = ' ';
    for c in part.chars() {
        if c.is_ascii_uppercase() && before.is_ascii_lowercase() {
            out.push(String::new());
        }
        if let Some(w) = out.last_mut() {
            w.push(if w.is_empty() { c.to_ascii_uppercase() } else { c });
        }
        before = c;
    }
    out
}

/// One `choices::Pick`: its caption and a drop-down of the game's names. A number without a name is
/// shown as it is stored, and stays until another entry is picked.
fn pick_row(cx: &mut GameCtx, ui: &mut Ui, c: &choices::Pick) {
    let Some(cur) = cx.get(c.ptr).and_then(Value::as_i64) else { return };
    let caption = tr_text(c.caption);
    let none = c.none.map(|n| (0, crate::i18n::tr_any(n)));
    let shown = none.iter().chain(c.names).find(|(v, _)| *v == cur).map_or_else(|| cur.to_string(), |(_, n)| n.to_string());
    let color = if cx.modified(c.ptr) { crate::theme::fg(ui, crate::theme::MODIFIED) } else { ui.visuals().text_color() };
    ui.label(egui::RichText::new(&caption).color(color));
    let mut to = None;
    let editable = cx.can_edit(c.ptr);
    ui.add_enabled_ui(editable, |ui| {
        let r = egui::ComboBox::from_id_salt(("simple_pick", c.ptr)).width(200.0).selected_text(shown).icon(crate::widgets::down_arrow).show_ui(ui, |ui| {
            for (v, n) in none.iter().chain(c.names) {
                if ui.selectable_label(*v == cur, *n).clicked() && *v != cur {
                    to = Some(*v);
                }
            }
        });
        crate::widgets::named(r.response, egui::WidgetType::ComboBox, &caption);
    });
    ui.end_row();
    if let Some(v) = to {
        cx.set(c.ptr, Value::from(v));
    }
}
