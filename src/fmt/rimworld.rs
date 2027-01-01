//! RimWorld saves (`.rws`): XML, but often well over 100 MB, so instead of loading the whole
//! document this finds the parts worth editing and changes them in place:
//!
//! - the player's faction (the `PlayerColony` / `PlayerTribe` entry of `factionManager`,
//!   whose `loadID` N makes pawns' `<faction>Faction_N</faction>`);
//! - its colonists: every `<li Class="Pawn">` of that faction with skills — name, and
//!   for each skill its `<level>` and `<passion>` (both left out of the file when they're 0
//!   or none, so editing one may add the element after the skill's `<def>`);
//! - each colonist's traits (swap for one the save already uses, or remove), health conditions
//!   (severity, or cut out whole) and needs (current level);
//! - research: points put into each project (`researchManager/progress`, a `keys` list and a
//!   `values` list in the same order; a project is finished once it has its full cost);
//! - silver: every thing lying on a map with `<def>Silver</def>`, and its `<stackCount>`.

use crate::tree::{esc, unique_key, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const PASSIONS: [&str; 3] = ["None", crate::i18n::tx("Minor"), "Major"];
/// The base game's top skill level.
const MAX_LEVEL: i128 = 20;

fn find(d: &[u8], pat: &[u8], from: usize) -> Option<usize> {
    let first = pat[0];
    let mut i = from;
    while i + pat.len() <= d.len() {
        let j = i + d[i..d.len() - pat.len() + 1].iter().position(|&b| b == first)?;
        if &d[j..j + pat.len()] == pat {
            return Some(j);
        }
        i = j + 1;
    }
    None
}

/// End (just past `</li>`) of the `<li …>` element starting at `start`.
fn li_end(d: &[u8], start: usize) -> Option<usize> {
    elem_end(d, start, "li")
}

/// End (just past its closing tag) of the `<tag …>` element starting at `start`.
fn elem_end(d: &[u8], start: usize, tag: &str) -> Option<usize> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut depth = 0usize;
    let mut i = start;
    loop {
        let j = i + d[i..].iter().position(|&b| b == b'<')?;
        if d[j..].starts_with(close.as_bytes()) {
            depth = depth.checked_sub(1)?;
            i = j + close.len();
            if depth == 0 {
                return Some(i);
            }
        } else if d[j..].starts_with(open.as_bytes()) && matches!(d.get(j + open.len()), Some(b'>' | b' ' | b'/')) {
            let close = j + d[j..].iter().position(|&b| b == b'>')?;
            if d[close - 1] != b'/' {
                depth += 1;
            } else if depth == 0 {
                return Some(close + 1);
            }
            i = close + 1;
        } else {
            i = j + 1;
        }
    }
}

/// The text of the first `<tag>…</tag>` in `d[from..to]`, with its content's span.
fn child(d: &[u8], tag: &str, from: usize, to: usize) -> Option<(String, usize, usize)> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let s = find(&d[..to], open.as_bytes(), from)? + open.len();
    let e = find(&d[..to], close.as_bytes(), s)?;
    Some((String::from_utf8_lossy(&d[s..e]).into_owned(), s, e))
}

#[derive(Clone, Debug)]
enum Leaf {
    /// Text between `start` and `end` replaced by the new number.
    Number { start: usize, end: usize },
    /// A whole `<level>` element at `start..end` (empty span: not in the file yet).
    Level { start: usize, end: usize },
    /// A whole `<passion>` element at `start..end` (empty: not in the file).
    Passion { start: usize, end: usize },
    /// A decimal between `min` and `max` at `start..end`.
    Float { start: usize, end: usize, min: f64, max: f64 },
    /// A trait entry: its `<def>` (and `<degree>`) at `def`, or the whole `<li>` (`rem`).
    Trait { def: (usize, usize), rem: (usize, usize) },
    /// A list entry that can be cut out whole (with the whitespace before it).
    Remove { rem: (usize, usize) },
}

/// Research projects cost thousands of points; this leaves room for modded ones.
const MAX_RESEARCH: f64 = 1_000_000.0;

const KEEP: &str = "Keep";
const REMOVE: &str = "Remove";
const REMOVE_TRAIT: &str = "Remove trait";

/// The `<li …>` entries directly inside the list element at `list` (a `<tag>` start).
fn top_items(d: &[u8], list: usize, tag: &str) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let Some(end) = elem_end(d, list, tag) else { return out };
    let mut i = list + tag.len() + 2;
    while let Some(s) = find(&d[..end], b"<li", i) {
        if !matches!(d.get(s + 3), Some(b'>' | b' ' | b'/')) {
            i = s + 1;
            continue;
        }
        let Some(e) = li_end(d, s).filter(|&e| e <= end) else { break };
        out.push((s, e));
        i = e;
    }
    out
}

/// The elements directly inside the `<tag>` element starting at `start`: name and span.
fn inner(d: &[u8], start: usize, tag: &str) -> Vec<(String, usize, usize)> {
    let mut out = vec![];
    let (Some(end), Some(open)) = (elem_end(d, start, tag), find(d, b">", start)) else { return out };
    let end = end.saturating_sub(tag.len() + 3);
    let mut i = open + 1;
    while let Some(s) = d.get(..end).and_then(|d| find(d, b"<", i)) {
        let name: Vec<u8> = d[s + 1..].iter().copied().take_while(|c| !matches!(c, b'>' | b' ' | b'/' | b'\t' | b'\r' | b'\n')).collect();
        let name = String::from_utf8_lossy(&name).into_owned();
        let Some(e) = elem_end(d, s, &name).filter(|&e| !name.is_empty() && e <= end) else { break };
        out.push((name, s, e));
        i = e;
    }
    out
}

/// Where each thing lying on a map is: the entries of every map's own `<things>`. What a pawn, a
/// trader or a container holds is inside another entry, and isn't among them.
fn map_things(d: &[u8]) -> Vec<(usize, usize)> {
    let Some(maps) = find(d, b"<maps>", 0) else { return vec![] };
    let mut out = vec![];
    for (_, m, _) in inner(d, maps, "maps") {
        for (name, list, _) in inner(d, m, "li") {
            if name == "things" {
                out.extend(inner(d, list, "things").into_iter().map(|t| (t.1, t.2)));
            }
        }
    }
    out
}

/// Start of the pawn's own `<tag>` list in `d[from..to]`: its first `<tag` of any kind, so an
/// empty `<tag />` means no entries (a later list belongs to a pawn carried or stored inside).
fn own_list(d: &[u8], tag: &str, from: usize, to: usize) -> Option<usize> {
    let open = format!("<{tag}");
    let mut i = from;
    loop {
        let s = find(&d[..to], open.as_bytes(), i)?;
        match d.get(s + open.len()) {
            Some(b'>') => return Some(s),
            Some(b' ' | b'/') => return None,
            _ => i = s + 1,
        }
    }
}

/// `li` start widened back over the whitespace before it.
fn with_indent(d: &[u8], s: usize) -> usize {
    let mut k = s;
    while k > 0 && d[k - 1].is_ascii_whitespace() {
        k -= 1;
    }
    k
}

/// A trait's def, degree and the span of its `<def>` (with `<degree>` when it has one).
fn trait_of(d: &[u8], li: usize, le: usize) -> Option<(String, Option<String>, (usize, usize))> {
    let (def, ds, de) = child(d, "def", li, le)?;
    let start = ds - "<def>".len();
    let mut end = de + "</def>".len();
    let mut degree = None;
    let next = d[end..le].iter().position(|b| !b.is_ascii_whitespace()).map(|k| end + k);
    if let Some(r) = next.filter(|&r| d[r..].starts_with(b"<degree>")) {
        let (v, _, ce) = child(d, "degree", r, le)?;
        end = ce + "</degree>".len();
        degree = Some(v.trim().to_string());
    }
    Some((def, degree, (start, end)))
}

fn trait_label(def: &str, degree: &Option<String>) -> String {
    match degree {
        Some(g) => format!("{def} ({g})"),
        None => def.to_string(),
    }
}

#[derive(Clone, Debug)]
struct RwBackend {
    data: Arc<Vec<u8>>,
    leaves: Vec<Leaf>,
    /// None, Minor, Major and any modded passions this save uses.
    passions: Arc<Vec<String>>,
    /// Trait labels this save uses (see `trait_label`), then "Remove trait".
    traits: Arc<Vec<String>>,
}

impl RwBackend {
    /// The span a change replaces and the text that goes there.
    fn edit(&self, leaf: &Leaf, v: &Value) -> Result<((usize, usize), String), String> {
        Ok(match leaf {
            Leaf::Number { start, end } => ((*start, *end), crate::tree::int_in(v, 0, i32::MAX as i128, "This value")?.to_string()),
            Leaf::Level { start, end } => {
                let n = crate::tree::int_in(v, 0, MAX_LEVEL, "Skill level")?;
                ((*start, *end), if n == 0 { String::new() } else { format!("<level>{n}</level>") })
            }
            Leaf::Passion { start, end } => (
                (*start, *end),
                match v.as_str() {
                    Some("None") => String::new(),
                    Some(p) if self.passions.iter().any(|x| x == p) => format!("<passion>{p}</passion>"),
                    _ => return Err(problem!(PickOne).into()),
                },
            ),
            Leaf::Float { start, end, min, max } => {
                let n = v.as_f64().filter(|n| n.is_finite() && n >= min && n <= max).ok_or_else(|| format!("this must be a number from {min} to {max}"))?;
                ((*start, *end), format!("{}", n as f32))
            }
            Leaf::Remove { rem } => match v.as_str() {
                Some(KEEP) => ((rem.0, rem.0), String::new()),
                Some(REMOVE) => (*rem, String::new()),
                _ => return Err("pick Keep or Remove".into()),
            },
            Leaf::Trait { def, rem } => match v.as_str() {
                Some(REMOVE_TRAIT) => (*rem, String::new()),
                Some(l) if self.traits.iter().any(|x| x == l) => {
                    let (name, degree) = match l.rsplit_once(" (").and_then(|(n, g)| g.strip_suffix(')').map(|g| (n, g))) {
                        Some((n, g)) => (n, Some(g)),
                        None => (l, None),
                    };
                    let mut t = format!("<def>{}</def>", name);
                    if let Some(g) = degree {
                        t.push_str(&format!("<degree>{g}</degree>"));
                    }
                    (*def, t)
                }
                _ => return Err(problem!(PickOne).into()),
            },
        })
    }
}

impl Backend for RwBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut edits: Vec<((usize, usize), String)> = changes.iter().map(|(l, v)| self.edit(&self.leaves[*l], v)).collect::<Result<_, String>>()?;
        edits.sort_by_key(|e| e.0);
        let mut out = Vec::with_capacity(self.data.len() + 256);
        let mut at = 0;
        for ((s, e), text) in edits {
            // Inside an entry that was cut out: nothing left to change.
            if s < at {
                continue;
            }
            out.extend_from_slice(&self.data[at..s]);
            out.extend(text.into_bytes());
            at = e;
        }
        out.extend_from_slice(&self.data[at..]);
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        self.edit(&self.leaves[leaf], v).map(|_| ())
    }

    /// Levels are written as 32-bit floats: show what will be read back.
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.leaves.get(leaf) {
            Some(Leaf::Float { .. }) => crate::tree::round_f32(v),
            _ => v,
        }
    }

    /// Removing a trait or a health condition takes its entry out of the list.
    fn reshapes(&self, leaf: usize) -> bool {
        matches!(self.leaves.get(leaf), Some(Leaf::Trait { .. } | Leaf::Remove { .. }))
    }

    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        if !matches!(self.leaves[leaf], Leaf::Number { .. }) {
            return vec![];
        }
        let total: i64 = view["Silver"].as_object().map_or(0, |m| m.values().filter_map(Value::as_i64).sum());
        vec![("/Colony/Silver (all stacks)".into(), Value::from(total))]
    }

    fn choices(&self, leaf: usize, _view: &Value) -> Option<Arc<Vec<String>>> {
        match self.leaves[leaf] {
            Leaf::Passion { .. } => Some(self.passions.clone()),
            Leaf::Trait { .. } => Some(self.traits.clone()),
            Leaf::Remove { .. } => Some(Arc::new(vec![KEEP.to_string(), REMOVE.to_string()])),
            _ => None,
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// Every passion named in the colonists' skills.
fn colonists_view(root: &Map<String, Value>) -> Vec<String> {
    let mut out = vec![];
    for c in root.get("Colonists").and_then(Value::as_object).into_iter().flat_map(|m| m.values()) {
        for sk in c["Skills"].as_object().into_iter().flat_map(|m| m.values()) {
            if let Some(p) = sk["Passion"].as_str() {
                if !out.iter().any(|x| x == p) {
                    out.push(p.to_string());
                }
            }
        }
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    let head = &d[..d.len().min(512)];
    find(head, b"<savegame>", 0).is_some() && find(head, b"<gameVersion>", 0).is_some()
}

/// `loadID` and name of the player's faction.
fn player_faction(d: &[u8]) -> Option<(String, String)> {
    let fm = find(d, b"<factionManager>", 0)?;
    for def in [&b"<def>PlayerColony</def>"[..], b"<def>PlayerTribe</def>"] {
        if let Some(at) = find(d, def, fm) {
            let end = (at + 4000).min(d.len());
            let id = child(d, "loadID", at, end)?.0;
            let name = child(d, "name", at, end).map(|n| n.0).unwrap_or_default();
            return Some((id, name));
        }
    }
    None
}

/// The project being researched (empty when there's none) and each project's name, points and
/// the span of its points. None unless the names and points pair up one to one.
#[allow(clippy::type_complexity)]
fn research(d: &[u8]) -> Option<(String, Vec<(String, f64, usize, usize)>)> {
    let start = find(d, b"<researchManager>", 0)?;
    let end = elem_end(d, start, "researchManager")?;
    let progress = find(&d[..end], b"<progress>", start)?;
    let stop = elem_end(d, progress, "progress").filter(|&e| e <= end)?;
    let keys = top_items(d, find(&d[..stop], b"<keys>", progress)?, "keys");
    let values = top_items(d, find(&d[..stop], b"<values>", progress)?, "values");
    if keys.is_empty() || keys.len() != values.len() {
        return None;
    }
    let mut out = Vec::with_capacity(keys.len());
    for (k, v) in keys.into_iter().zip(values) {
        let (name, _, _) = child(d, "li", k.0, k.1)?;
        let (text, s, e) = child(d, "li", v.0, v.1)?;
        let n = text.trim().parse::<f64>().ok().filter(|n| n.is_finite())?;
        out.push((name.trim().to_string(), n, s, e));
    }
    let current = child(d, "currentProj", start, end).map(|c| c.0.trim().to_string()).filter(|c| c != "null").unwrap_or_default();
    Some((current, out))
}

/// Stack limits of the unmodded game, from the item pages of the RimWorld wiki: `(limit, item defs)`.
pub const MATERIALS: [(i64, &[&str]); 4] = [
    (75, &["Steel", "Plasteel", "Uranium", "Jade", "WoodLog", "Cloth", "Hyperweave", "Synthread", "DevilstrandCloth", "SmokeleafLeaves", "PsychoidLeaves"]),
    (50, &["ComponentIndustrial", "ComponentSpacer"]),
    (150, &["Chemfuel", "Neutroamine"]),
    (500, &["Gold"]),
];

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut leaves = vec![];
    let mut editable = HashMap::new();
    let mut root = Map::new();
    let mut leaf = |ptr: String, l: Leaf, leaves: &mut Vec<Leaf>| {
        editable.insert(ptr, leaves.len());
        leaves.push(l);
    };

    let (fid, fname) = player_faction(d).ok_or(problem!(NoPlayer, "no player faction found"))?;
    let mut colony = Map::new();
    colony.insert("Faction".into(), Value::from(fname.clone()));
    if let Some((v, _, _)) = child(d, "gameVersion", 0, d.len().min(4096)) {
        colony.insert("Game version".into(), Value::from(v));
    }
    let tag = format!("<faction>Faction_{fid}</faction>");

    // Colonists.
    let mut colonists = Map::new();
    // Pawns are `<thing Class="Pawn">` on a map and plain `<li>` among world pawns and in
    // caravans; each starts `<def>…</def> … <id>…</id> <faction>…</faction>`. Work back
    // from every skills list to that header (other `<faction>` tags, like an injury's
    // attacker, don't follow an `<id>`).
    let mut done = 0;
    let mut trait_labels: Vec<String> = vec![];
    let mut at = 0;
    while let Some(sk) = find(d, b"<skills>", at) {
        at = sk + 1;
        let next = d[sk + 8..].iter().position(|b| !b.is_ascii_whitespace()).map(|k| sk + 8 + k);
        if next.is_none_or(|n| !d[n..].starts_with(b"<skills>")) || sk < done {
            continue;
        }
        let mut f = sk;
        let header = loop {
            let Some(p) = d[..f].windows(9).rposition(|w| w == b"<faction>") else { break None };
            if crate::fmt::find_bytes(&d[p.saturating_sub(160)..p], b"</id>").is_some() {
                break Some(p);
            }
            f = p;
            if sk - p > 400_000 {
                break None;
            }
        };
        let Some(f) = header else { continue };
        if !d[f..].starts_with(tag.as_bytes()) {
            continue;
        }
        let li = d[..f].windows(3).rposition(|w| w == b"<li");
        let th = d[..f].windows(6).rposition(|w| w == b"<thing");
        let (s, elem) = match (li, th) {
            (Some(a), Some(b)) if b > a => (b, "thing"),
            (Some(a), _) => (a, "li"),
            (None, Some(b)) => (b, "thing"),
            _ => continue,
        };
        let Some(e) = elem_end(d, s, elem).filter(|&e| e > sk) else { continue };
        let Some(list) = find(&d[..e], b"<skills>", sk + 8) else { continue };
        let Some(list_end) = find(&d[..e], b"</skills>", list) else { continue };
        let name = match (child(d, "nick", s, e), child(d, "first", s, e), child(d, "last", s, e)) {
            (Some(n), _, _) if !n.0.is_empty() => n.0,
            (_, Some(f), Some(l)) => format!("{} {}", f.0, l.0),
            _ => child(d, "id", s, e).map_or_else(|| "Colonist".into(), |i| i.0),
        };
        let key = unique_key(&colonists, &name);
        let base = format!("/Colonists/{}", esc(&key));
        let mut pawn = Map::new();
        if let Some((full, _, _)) = child(d, "first", s, e) {
            let last = child(d, "last", s, e).map(|l| l.0).unwrap_or_default();
            pawn.insert("Name".into(), Value::from(format!("{full} {last}").trim().to_string()));
        }
        let mut skills = Map::new();
        let mut i = list + 8;
        while let Some(li) = find(&d[..list_end], b"<li>", i) {
            let Some(le) = li_end(d, li) else { break };
            i = le;
            let Some((def, _, def_end)) = child(d, "def", li, le) else { continue };
            let after_def = def_end + "</def>".len();
            let sp = format!("{base}/Skills/{}", esc(&def));
            let mut sk = Map::new();
            // A tag that isn't closed inside the entry: a damaged save, the skill is left out.
            let level = find(&d[..le], b"<level>", li);
            let level_close = level.map(|ls| find(&d[..le], b"</level>", ls));
            let passion = find(&d[..le], b"<passion>", li);
            let passion_close = passion.map(|ps| find(&d[..le], b"</passion>", ps));
            if matches!(level_close, Some(None)) || matches!(passion_close, Some(None)) {
                continue;
            }
            let (lv, lspan) = match level {
                Some(ls) => {
                    let lend = level_close.flatten().unwrap_or(ls) + "</level>".len();
                    let n: i64 = String::from_utf8_lossy(&d[ls + 7..lend - 8]).trim().parse().unwrap_or(0);
                    (n, (ls, lend))
                }
                None => (0, (after_def, after_def)),
            };
            sk.insert("Level".into(), Value::from(lv));
            leaf(format!("{sp}/Level"), Leaf::Level { start: lspan.0, end: lspan.1 }, &mut leaves);
            let (pv, pspan) = match passion {
                Some(ps) => {
                    let pend = passion_close.flatten().unwrap_or(ps) + "</passion>".len();
                    (String::from_utf8_lossy(&d[ps + 9..pend - 10]).into_owned(), (ps, pend))
                }
                // A new passion goes after the level (or the def).
                None => (String::from("None"), (lspan.1.max(after_def), lspan.1.max(after_def))),
            };
            sk.insert("Passion".into(), Value::from(pv));
            leaf(format!("{sp}/Passion"), Leaf::Passion { start: pspan.0, end: pspan.1 }, &mut leaves);
            skills.insert(def, Value::Object(sk));
        }
        pawn.insert("Skills".into(), Value::Object(skills));

        // Traits: each entry's def (and degree).
        let mut traits = Map::new();
        if let Some(at) = own_list(d, "allTraits", s, e) {
            for (a, b) in top_items(d, at, "allTraits") {
                let Some((def, degree, span)) = trait_of(d, a, b) else { continue };
                let label = trait_label(&def, &degree);
                if !trait_labels.contains(&label) {
                    trait_labels.push(label.clone());
                }
                let key = format!("Trait {}", traits.len() + 1);
                leaf(format!("{base}/Traits/{key}"), Leaf::Trait { def: span, rem: (with_indent(d, a), b) }, &mut leaves);
                traits.insert(key, Value::from(label));
            }
        }
        pawn.insert("Traits".into(), Value::Object(traits));

        // Needs: each one's current level, 0 to 1.
        let mut needs = Map::new();
        if let Some(outer) = own_list(d, "needs", s, e) {
            let at = own_list(d, "needs", outer + 1, e).unwrap_or(outer);
            for (a, b) in top_items(d, at, "needs") {
                let Some((def, _, _)) = child(d, "def", a, b) else { continue };
                let Some((v, cs, ce)) = child(d, "curLevel", a, b) else { continue };
                // Only the need's own level, not one in a list inside it.
                if find(&d[..cs], b"<li", find(&d[..cs], b"<def>", a).unwrap_or(a)).is_some() {
                    continue;
                }
                let Ok(n) = v.trim().parse::<f64>() else { continue };
                let key = unique_key(&needs, &def);
                leaf(format!("{base}/Needs/{}", esc(&key)), Leaf::Float { start: cs, end: ce, min: 0.0, max: 1.0 }, &mut leaves);
                needs.insert(key, Value::from(n));
            }
        }
        pawn.insert("Needs".into(), Value::Object(needs));

        // Health conditions: severity, or cut the whole condition out (healing it).
        let mut health = Map::new();
        if let Some(hs) = own_list(d, "hediffs", s, e) {
            for (a, b) in top_items(d, hs, "hediffs") {
                let Some((def, _, _)) = child(d, "def", a, b) else { continue };
                let key = unique_key(&health, &def);
                let hp = format!("{base}/Health/{}", esc(&key));
                let mut h = Map::new();
                let class = String::from_utf8_lossy(&d[a..d[a..b].iter().position(|&c| c == b'>').map_or(b, |k| a + k)]).split("Class=\"").nth(1).and_then(|c| c.split('"').next()).unwrap_or("").to_string();
                h.insert("Type".into(), Value::from(class));
                if let Some((v, cs, ce)) = child(d, "severity", a, b) {
                    if let Ok(n) = v.trim().parse::<f64>() {
                        leaf(format!("{hp}/Severity"), Leaf::Float { start: cs, end: ce, min: 0.0, max: 1_000_000.0 }, &mut leaves);
                        h.insert("Severity".into(), Value::from(n));
                    }
                }
                leaf(format!("{hp}/Remove"), Leaf::Remove { rem: (with_indent(d, a), b) }, &mut leaves);
                h.insert("Remove".into(), Value::from(KEEP));
                health.insert(key, Value::Object(h));
            }
        }
        pawn.insert("Health".into(), Value::Object(health));
        colonists.insert(key, Value::Object(pawn));
        done = e;
    }

    if let Some((current, projects)) = research(d) {
        let mut progress = Map::new();
        for (def, n, start, end) in projects {
            let key = unique_key(&progress, &def);
            leaf(format!("/Research/Progress/{}", esc(&key)), Leaf::Float { start, end, min: 0.0, max: MAX_RESEARCH }, &mut leaves);
            progress.insert(key, Value::from(n));
        }
        let mut r = Map::new();
        r.insert("Current project".into(), Value::from(current));
        r.insert("Progress".into(), Value::Object(progress));
        root.insert("Research".into(), Value::Object(r));
    }

    // Silver stacks, and every stack of the other stockpiled resources, by map position. Only
    // what lies on a map counts.
    const RESOURCES: [&str; 22] = ["Steel", "Plasteel", "ComponentIndustrial", "ComponentSpacer", "Gold", "Uranium", "Jade", "Chemfuel", "WoodLog", "Cloth", "Hyperweave", "Synthread", "DevilstrandCloth", "MedicineHerbal", "MedicineIndustrial", "MedicineUltratech", "Neutroamine", "Penoxycyline", "Luciferium", "Beer", "SmokeleafLeaves", "PsychoidLeaves"];
    let mut silver = Map::new();
    let mut total: i64 = 0;
    let mut stacks: Vec<Map<String, Value>> = RESOURCES.iter().map(|_| Map::new()).collect();
    for (a, b) in map_things(d) {
        // A thing's own def comes first.
        let Some((def, _, after)) = child(d, "def", a, b) else { continue };
        let other = RESOURCES.iter().position(|r| *r == def);
        if def != "Silver" && other.is_none() {
            continue;
        }
        let Some((n, cs, ce)) = child(d, "stackCount", after, b) else { continue };
        let Ok(n) = n.trim().parse::<i64>() else { continue };
        let pos = child(d, "pos", after, b).map(|p| p.0).unwrap_or_default();
        let (map, at) = match other {
            Some(i) => (&mut stacks[i], format!("/Resources/{}", esc(RESOURCES[i]))),
            None => (&mut silver, "/Silver".to_string()),
        };
        let key = unique_key(map, &if pos.is_empty() { format!("Stack {}", map.len() + 1) } else { format!("Stack at {pos}") });
        leaf(format!("{at}/{}", esc(&key)), Leaf::Number { start: cs, end: ce }, &mut leaves);
        map.insert(key, Value::from(n));
        if other.is_none() {
            total += n;
        }
    }
    let resources: Map<String, Value> = RESOURCES.iter().zip(stacks).filter(|(_, s)| !s.is_empty()).map(|(def, s)| (def.to_string(), Value::Object(s))).collect();
    if !resources.is_empty() {
        root.insert("Resources".into(), Value::Object(resources));
    }
    colony.insert("Silver (all stacks)".into(), Value::from(total));
    colony.insert("Colonists".into(), Value::from(colonists.len()));
    root.insert("Colony".into(), Value::Object(colony));
    root.insert("Colonists".into(), Value::Object(colonists));
    root.insert("Silver".into(), Value::Object(silver));
    let mut passions: Vec<String> = PASSIONS.iter().map(|s| s.to_string()).collect();
    for c in colonists_view(&root) {
        if !passions.contains(&c) {
            passions.push(c);
        }
    }
    trait_labels.push(REMOVE_TRAIT.to_string());
    let backend = RwBackend { data: Arc::new(d.to_vec()), leaves, passions: Arc::new(passions), traits: Arc::new(trait_labels) };
    Ok(TreeDoc::new(Value::Object(root), editable, "RimWorld save", Box::new(backend)).with_note(
        crate::i18n::tx("Colonists' skills and passions, research and every silver stack on a map can be changed. The rest of this (very large) save is kept as it is."),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<savegame>\n<meta><gameVersion>1.6</gameVersion></meta>\n<game><world>\
        <factionManager><allFactions><li><def>Pirate</def><loadID>3</loadID></li><li><def>PlayerColony</def><name>New Hope</name><loadID>7</loadID></li></allFactions></factionManager></world>\
        <maps><li><things>\
        <li Class=\"Pawn\"><def>Human</def><id>Human1</id><faction>Faction_7</faction><name Class=\"NameTriple\"><first>Ann</first><nick>Annie</nick><last>Lee</last></name>\
        <skills><skills><li><def>Shooting</def><level>8</level><passion>Major</passion></li><li><def>Cooking</def></li></skills></skills><inventory><li><def>Gun</def></li></inventory></li>\
        <li Class=\"Pawn\"><def>Muffalo</def><id>Muffalo2</id><faction>Faction_7</faction><inventory><innerList><li><def>Silver</def><stackCount>7</stackCount></li></innerList></inventory></li>\
        <li Class=\"Pawn\"><def>Human</def><id>Human3</id><faction>Faction_3</faction><skills><skills><li><def>Shooting</def><level>3</level></li></skills></skills></li>\
        <li Class=\"Thing\"><def>Silver</def><pos>(10, 0, 4)</pos><stackCount>120</stackCount></li><li Class=\"Thing\"><def>Steel</def><pos>(3, 0, 3)</pos><stackCount>40</stackCount></li>\
        </things></li></maps></game></savegame>";

    #[test]
    fn reads_and_edits() {
        let d = SAMPLE.as_bytes();
        assert!(looks(d));
        let mut doc = parse(d).unwrap();
        assert_eq!(doc.view["Colony"]["Faction"], "New Hope");
        assert_eq!(doc.view["Colonists"]["Annie"]["Skills"]["Shooting"]["Level"], 8);
        assert_eq!(doc.view["Colonists"]["Annie"]["Skills"]["Cooking"]["Level"], 0);
        assert_eq!(doc.view["Colonists"]["Annie"]["Skills"]["Cooking"]["Passion"], "None");
        assert_eq!(doc.view["Colonists"].as_object().unwrap().len(), 1);
        assert_eq!(doc.view["Silver"]["Stack at (10, 0, 4)"], 120);
        assert_eq!(doc.view["Silver"].as_object().unwrap().len(), 1, "carried silver isn't on the map");
        assert_eq!(doc.view["Resources"]["Steel"]["Stack at (3, 0, 3)"], 40);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Colonists/Annie/Skills/Cooking/Level", Value::from(15)).unwrap();
        doc.set("/Colonists/Annie/Skills/Cooking/Passion", Value::from("Minor")).unwrap();
        doc.set("/Colonists/Annie/Skills/Shooting/Passion", Value::from("None")).unwrap();
        doc.set("/Silver/Stack at (10, 0, 4)", Value::from(500)).unwrap();
        assert!(doc.set("/Colonists/Annie/Skills/Shooting/Level", Value::from(-1)).is_err());
        assert!(doc.set("/Colonists/Annie/Skills/Shooting/Level", Value::from(21)).is_err(), "the base game stops at 20");
        assert!(doc.set("/Colonists/Annie/Skills/Shooting/Passion", Value::from("Burning")).is_err());
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("<li><def>Cooking</def><level>15</level><passion>Minor</passion></li>"));
        assert!(out.contains("<li><def>Shooting</def><level>8</level></li>"));
        assert!(out.contains("<stackCount>500</stackCount>"));
        assert_eq!(parse(out.as_bytes()).unwrap().view, doc.view);
    }

    const PAWN_EXTRAS: &str = "<?xml version=\"1.0\"?>\n<savegame>\n<meta><gameVersion>1.6</gameVersion></meta>\n<game><world><factionManager><allFactions><li><def>PlayerColony</def><name>X</name><loadID>7</loadID></li></allFactions></factionManager></world>\n\
        <maps><li><things>\n\
        <li Class=\"Pawn\"><def>Human</def><id>Human1</id><faction>Faction_7</faction><name Class=\"NameSingle\"><name>Bo</name></name>\n\
        <story><traits><allTraits>\n\t<li><def>Kind</def></li>\n\t<li><def>Beauty</def><degree>2</degree></li>\n</allTraits></traits></story>\n\
        <healthTracker><hediffSet><hediffs>\n\t<li Class=\"Hediff_Injury\"><def>Cut</def><severity>4</severity></li>\n\t<li Class=\"Hediff_Addiction\"><def>BeerAddiction</def><severity>0.8</severity></li>\n</hediffs></hediffSet></healthTracker>\n\
        <needs><needs>\n\t<li Class=\"Need_Food\"><def>Food</def><curLevel>0.25</curLevel></li>\n\t<li Class=\"Need_Mood\"><def>Mood</def><curLevel>0.5</curLevel><thoughts><memories><memories><li><def>Ate</def><age>3</age></li></memories></memories></thoughts></li>\n</needs></needs>\n\
        <skills><skills><li><def>Shooting</def><level>8</level></li></skills></skills></li>\n\
        </things></li></maps></game></savegame>";

    /// A colonist with empty lists doesn't pick up a carried pawn's entries.
    #[test]
    fn empty_lists_stay_empty() {
        let d = PAWN_EXTRAS
            .replace("<allTraits>\n\t<li><def>Kind</def></li>\n\t<li><def>Beauty</def><degree>2</degree></li>\n</allTraits>", "<allTraits /><x><allTraits><li><def>Kind</def></li></allTraits></x>")
            .replace("<hediffs>\n\t<li Class=\"Hediff_Injury\">", "<hediffs /><x><hediffs><li Class=\"Hediff_Injury\">")
            .replace("</hediffs></hediffSet>", "</hediffs></x></hediffSet>");
        let doc = parse(d.as_bytes()).unwrap();
        let p = &doc.view["Colonists"]["Human1"];
        assert!(p["Traits"].as_object().unwrap().is_empty() && p["Health"].as_object().unwrap().is_empty(), "{p}");
    }

    #[test]
    fn traits_needs_and_health() {
        let d = PAWN_EXTRAS.as_bytes();
        let mut doc = parse(d).unwrap();
        let p = &doc.view["Colonists"]["Human1"];
        assert_eq!(p["Traits"]["Trait 2"], "Beauty (2)");
        assert_eq!(p["Needs"]["Food"], 0.25);
        assert_eq!(p["Needs"]["Mood"], 0.5);
        assert_eq!(p["Health"]["BeerAddiction"]["Severity"], 0.8);
        assert_eq!(p["Health"]["Cut"]["Type"], "Hediff_Injury");
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Colonists/Human1/Traits/Trait 1", Value::from("Beauty (2)")).unwrap();
        doc.set("/Colonists/Human1/Traits/Trait 2", Value::from("Remove trait")).unwrap();
        doc.set("/Colonists/Human1/Needs/Food", Value::from(1.0)).unwrap();
        doc.set("/Colonists/Human1/Health/Cut/Remove", Value::from("Remove")).unwrap();
        doc.set("/Colonists/Human1/Health/Cut/Severity", Value::from(1.0)).unwrap(); // inside the removed entry
        doc.set("/Colonists/Human1/Health/BeerAddiction/Severity", Value::from(0.5)).unwrap();
        assert!(doc.set("/Colonists/Human1/Needs/Food", Value::from(1.5)).is_err());
        // A level with more digits than a 32-bit float holds shows what the file will hold.
        let mut other = parse(d).unwrap();
        other.set("/Colonists/Human1/Needs/Mood", Value::from(0.31199985)).unwrap();
        let mood = other.view["Colonists"]["Human1"]["Needs"]["Mood"].clone();
        let again = parse(&other.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Colonists"]["Human1"]["Needs"]["Mood"], mood);
        assert!(doc.set("/Colonists/Human1/Traits/Trait 1", Value::from("Nope")).is_err());
        assert!(doc.set("/Colonists/Human1/Health/Cut/Remove", Value::from("Maybe")).is_err());
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("<allTraits>\n\t<li><def>Beauty</def><degree>2</degree></li>\n</allTraits>"), "{out}");
        assert!(out.contains("<hediffs>\n\t<li Class=\"Hediff_Addiction\"><def>BeerAddiction</def><severity>0.5</severity></li>\n</hediffs>"), "{out}");
        assert!(out.contains("<curLevel>1</curLevel>") && out.contains("<curLevel>0.5</curLevel>"));
        let back = parse(out.as_bytes()).unwrap();
        // What the app checks before writing: the file reads back as edited.
        assert!(crate::formats::verified(&crate::formats::Content::Tree(Box::new(back.clone())), &crate::formats::Content::Tree(Box::new(doc.clone()))));
        assert_eq!(back.view["Colonists"]["Human1"]["Health"].as_object().unwrap().len(), 1);
        assert_eq!(back.view["Colonists"]["Human1"]["Traits"].as_object().unwrap().len(), 1);
    }

    #[test]
    fn research_points() {
        const R: &str = "<researchManager>\n<currentProj>Batteries</currentProj>\n<progress>\n<keys>\n<li>Electricity</li>\n<li>Batteries</li>\n</keys>\n<values>\n<li>1600</li>\n<li>10.5</li>\n</values>\n</progress>\n</researchManager>";
        let d = SAMPLE.replacen("<maps>", &format!("{R}<maps>"), 1);
        let mut doc = parse(d.as_bytes()).unwrap();
        assert_eq!(doc.view["Research"]["Current project"], "Batteries");
        assert_eq!(doc.view["Research"]["Progress"]["Electricity"], 1600.0);
        assert_eq!(doc.to_bytes().unwrap(), d.as_bytes());
        doc.set("/Research/Progress/Batteries", Value::from(400)).unwrap();
        assert!(doc.set("/Research/Progress/Batteries", Value::from(-1)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(String::from_utf8(out.clone()).unwrap(), d.replace("<li>10.5</li>", "<li>400</li>"));
        assert_eq!(parse(&out).unwrap().view["Research"]["Progress"]["Batteries"], 400.0);
        // Names and points that don't pair up are left alone.
        let odd = d.replace("<li>10.5</li>\n", "");
        assert!(parse(odd.as_bytes()).unwrap().view.get("Research").is_none());
    }

    /// A skill whose level or passion tag isn't closed is left out, not a crash.
    #[test]
    fn unclosed_skill_tags_are_skipped() {
        for (from, to) in [("<level>8</level>", "<level>8</levxl>"), ("<passion>Major</passion>", "<passion>Major</pasxion>")] {
            let d = SAMPLE.replacen(from, to, 1);
            let doc = parse(d.as_bytes()).unwrap();
            let skills = &doc.view["Colonists"]["Annie"]["Skills"];
            assert!(skills.get("Shooting").is_none() && skills.get("Cooking").is_some(), "{skills}");
            assert_eq!(doc.to_bytes().unwrap(), d.as_bytes());
        }
    }

    /// Research aid: parses RW_SAVE and lists the colonists.
    #[test]
    #[ignore]
    fn real_save() {
        let d = std::fs::read(std::env::var("RW_SAVE").expect("RW_SAVE")).unwrap();
        let t = std::time::Instant::now();
        let doc = parse(&d).unwrap();
        println!("{:?}: {}", t.elapsed(), doc.view["Colony"]);
        for (k, v) in doc.view["Colonists"].as_object().unwrap() {
            println!("{k}: {}", v["Skills"].as_object().map(|m| m.iter().map(|(s, x)| format!("{s} {} {}", x["Level"], x["Passion"])).collect::<Vec<_>>().join(", ")).unwrap_or_default());
        }
        assert_eq!(doc.to_bytes().unwrap(), d);
        for (k, v) in doc.view["Colonists"].as_object().unwrap() {
            println!("{k}: traits {} needs {} health {}", v["Traits"], v["Needs"], v["Health"]);
        }
        // Finish the first research project, and only that.
        if let Some(k) = doc.view["Research"]["Progress"].as_object().and_then(|m| m.keys().next().cloned()) {
            let mut r = doc.clone();
            r.set(&format!("/Research/Progress/{}", crate::tree::esc(&k)), Value::from(1234.5)).unwrap();
            let out = r.to_bytes().unwrap();
            let changed: Vec<_> = String::from_utf8_lossy(&d).lines().zip(String::from_utf8_lossy(&out).lines()).filter(|(a, b)| a != b).map(|(a, b)| format!("{} -> {}", a.trim(), b.trim())).collect();
            println!("research {k}: {changed:?}");
            assert_eq!(changed.len(), 1);
            assert_eq!(parse(&out).unwrap().view, r.view);
        }
        // Edit the first colonist's first trait, need and condition, then read it back.
        let mut doc = doc;
        let first = doc.view["Colonists"].as_object().unwrap().keys().next().cloned().unwrap();
        let p = format!("/Colonists/{}", crate::tree::esc(&first));
        let had = (doc.view["Colonists"][&first]["Traits"].as_object().unwrap().len(), doc.view["Colonists"][&first]["Health"].as_object().unwrap().len());
        if had.0 > 0 {
            doc.set(&format!("{p}/Traits/Trait 1"), Value::from("Remove trait")).unwrap();
        }
        doc.set(&format!("{p}/Needs/Food"), Value::from(1.0)).unwrap();
        if let Some(h) = doc.view["Colonists"][&first]["Health"].as_object().unwrap().keys().next().cloned() {
            doc.set(&format!("{p}/Health/{}/Remove", crate::tree::esc(&h)), Value::from("Remove")).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        let b = &back.view["Colonists"][&first];
        assert_eq!(b["Needs"]["Food"], 1.0);
        assert_eq!(b["Traits"].as_object().unwrap().len(), had.0.saturating_sub(1));
        assert_eq!(b["Health"].as_object().unwrap().len(), had.1.saturating_sub(1));
        println!("edit ok, {} -> {} bytes", d.len(), out.len());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAMPLE", SAMPLE.as_bytes(), 30);
        crate::edit_fuzz::edits_hold("PAWN_EXTRAS", PAWN_EXTRAS.as_bytes(), 30);
    }
}
