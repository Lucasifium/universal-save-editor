//! Hades and Hades II unlocks: weapons and their aspects, familiars, tools, incantations,
//! keepsakes, Arcana cards and the House Contractor's work.
//!
//! The games write an unlock as an entry that isn't there until it is earned, so the screen gets
//! them as values of their own under `/Unlocks`, and a change adds or takes out entries. What is
//! owned stays owned; only ranks can go down again, to the first.

use super::hades_data::{ARCANA, KEEPSAKES2};
use super::hades_unlock_ids::{CONTRACTOR1, CONTRACTOR_STEPS1, FAMILIARS2, INCANTATIONS2, KEEPSAKE_GIFTS2, RESOURCES2, TOOLS2, WEAPONS1, WEAPONS2};
use crate::tree::child;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const VIEW: &str = "Unlocks";

/// The entry of a table, table by table from the top.
type Place = Vec<String>;

/// Something to unlock.
#[derive(Clone, Debug)]
pub struct Unlock {
    /// Where the screen finds it.
    pub ptr: String,
    path: Vec<String>,
    kind: Kind,
    /// Entries that go with it once it is owned.
    also: Vec<(Place, Value)>,
}

#[derive(Clone, Debug)]
enum Kind {
    /// Owned when its entry is there.
    Flag(Place, Value),
    /// Rank n is owned when the n-th entry is there; the first rank may need none.
    Ranks(Vec<Option<Place>>),
    /// The rank or count is the entry's number, up to a limit.
    Number(Place, i64),
}

fn place(parts: &[&str]) -> Place {
    parts.iter().map(|p| p.to_string()).collect()
}

fn state(table: &str, key: &str) -> Place {
    place(&["GameState", table, key])
}

fn at<'a>(view: &'a Value, p: &[String]) -> Option<&'a Value> {
    p.iter().try_fold(view, |v, k| v.get(k))
}

impl Unlock {
    pub fn value(&self, view: &Value) -> Value {
        match &self.kind {
            Kind::Flag(p, _) => Value::Bool(at(view, p).is_some_and(|v| *v != Value::Bool(false))),
            Kind::Ranks(r) => {
                let owned = |p: &Option<Place>| p.as_ref().is_none_or(|p| at(view, p) == Some(&Value::Bool(true)));
                Value::from(r.iter().rposition(owned).map_or(0, |i| i + 1))
            }
            Kind::Number(p, _) => at(view, p).filter(|v| v.is_number()).cloned().unwrap_or(Value::from(0)),
        }
    }

    /// The lowest and highest number it can be set to, or `None` for something to tick.
    pub fn limits(&self, now: &Value) -> Option<(i64, i64)> {
        let max = match &self.kind {
            Kind::Flag(..) => return None,
            Kind::Ranks(r) => r.len() as i64,
            Kind::Number(_, max) => *max,
        };
        Some((now.as_i64().unwrap_or(0).clamp(0, 1), max))
    }

    /// The entries its value is read from.
    pub fn places(&self) -> Vec<String> {
        let ptr = |p: &Place| p.iter().fold(String::new(), |at, k| child(&at, k));
        match &self.kind {
            Kind::Flag(p, _) | Kind::Number(p, _) => vec![ptr(p)],
            Kind::Ranks(r) => r.iter().flatten().map(ptr).collect(),
        }
    }

    /// The entries the save has already that take a new value with `v`.
    pub fn kept_in_step(&self, view: &Value, v: &Value) -> Vec<(String, Value)> {
        let there = |p: &Place| at(view, p).is_some_and(|now| now.is_number() || *now == Value::Bool(false));
        self.entries(view, v).into_iter().filter(|(p, _)| there(p)).filter_map(|(p, v)| Some((p.iter().fold(String::new(), |at, k| child(&at, k)), v?))).collect()
    }

    /// What the save's tables have to hold for `v` (`None`: the entry is taken out).
    fn entries(&self, view: &Value, v: &Value) -> Vec<(Place, Option<Value>)> {
        let rank = v.as_i64().unwrap_or(i64::from(*v == Value::Bool(true)));
        let mut out: Vec<(Place, Option<Value>)> = match &self.kind {
            Kind::Flag(p, on) => vec![(p.clone(), (rank > 0).then(|| on.clone()))],
            Kind::Ranks(r) => (1..).zip(r).filter_map(|(n, p)| Some((p.clone()?, (n <= rank).then_some(Value::Bool(true))))).collect(),
            Kind::Number(p, _) => vec![(p.clone(), Some(Value::from(rank)))],
        };
        // The game keeps a second list of what was bought from the Silver Pool.
        let twice: Vec<_> = out.iter().filter(|(p, _)| p[1] == "WeaponsUnlocked" && at(view, &place(&["GameState", "WorldUpgradesAdded"])).is_some()).map(|(p, v)| (state("WorldUpgradesAdded", &p[2]), v.clone())).collect();
        out.extend(twice);
        if rank > 0 {
            // A table the save doesn't have isn't one its version of the game uses.
            out.extend(self.also.iter().filter(|(p, _)| at(view, &p[..p.len() - 1]).is_some()).map(|(p, v)| (p.clone(), Some(v.clone()))));
        }
        out
    }
}

/// Everything this save can be given, in the order of the screen.
pub fn list(view: &Value) -> Vec<Unlock> {
    let game = |k: &str| view.pointer(&format!("/GameState/{k}"));
    let mut out = Vec::new();
    let mut add = |path: &[&str], kind: Kind, also: Vec<(Place, Value)>| {
        let ptr = path.iter().fold(child("", VIEW), |p, k| child(&p, k));
        out.push(Unlock { ptr, path: place(path), kind, also });
    };
    let yes = || Value::Bool(true);
    if game("WeaponsUnlocked").and_then(Value::as_object).is_none() {
        return out;
    }
    if game("WorldUpgradesAdded").is_some() && game("MetaUpgradeState").is_some() {
        for (id, name, aspects) in &WEAPONS2 {
            add(&["Weapons", name, "Unlocked"], Kind::Flag(state("WeaponsUnlocked", id), yes()), vec![]);
            for (n, (key, aspect, line)) in aspects.iter().enumerate() {
                let mut ranks = vec![(n > 0).then(|| state("WeaponsUnlocked", key))];
                ranks.extend((2..=5).map(|r| Some(state("WeaponsUnlocked", &format!("{key}{r}")))));
                let also = if line.is_empty() { vec![] } else { vec![(state("TextLinesRecord", line), yes())] };
                add(&["Weapons", name, aspect], Kind::Ranks(ranks), also);
            }
        }
        for (id, name) in &TOOLS2 {
            add(&["Tools", name], Kind::Ranks(vec![Some(state("WeaponsUnlocked", id)), Some(state("WeaponsUnlocked", &format!("{id}2")))]), vec![]);
        }
        for (id, name, bonds) in &FAMILIARS2 {
            add(&["Familiars", name, "Unlocked"], Kind::Flag(state("FamiliarsUnlocked", id), yes()), vec![]);
            for (key, bond) in bonds {
                let ranks = ["", "2", "3"].iter().map(|r| Some(state("FamiliarUpgrades", &format!("{key}{r}")))).collect();
                add(&["Familiars", name, bond], Kind::Ranks(ranks), vec![]);
            }
        }
        for (id, name, group) in &INCANTATIONS2 {
            let also = ["WorldUpgrades", "WorldUpgradesViewed", "WorldUpgradesRevealed"].map(|t| (state(t, id), yes()));
            add(&["Incantations", group, name], Kind::Flag(state("WorldUpgradesAdded", id), yes()), also.to_vec());
        }
        for (id, line) in &KEEPSAKE_GIFTS2 {
            let name = KEEPSAKES2.iter().find(|k| k.0 == *id).map_or(*id, |k| k.1);
            add(&["Keepsakes", name], Kind::Flag(state("TextLinesRecord", line), yes()), vec![(state("GiftPresentation", id), yes())]);
        }
        for (id, name) in &ARCANA {
            if game(&format!("MetaUpgradeState/{id}")).is_some() {
                add(&["Arcana", name], Kind::Flag(place(&["GameState", "MetaUpgradeState", id, "Unlocked"]), yes()), vec![]);
            }
        }
        for (id, name) in &RESOURCES2 {
            if game("Resources").is_some_and(|r| r.get(id).is_none()) {
                // The game marks a save as cheated from 200 of one legendary fish.
                let max = if id.starts_with("Fish") && id.ends_with("Legendary") { 199 } else { 9999 };
                add(&["Resources", name], Kind::Number(state("Resources", id), max), vec![]);
            }
        }
    } else if game("CosmeticsAdded").is_some() {
        for (id, name, aspects) in &WEAPONS1 {
            add(&["Weapons", name, "Unlocked"], Kind::Flag(state("WeaponsUnlocked", id), yes()), vec![]);
            for (n, (_, aspect, line)) in aspects.iter().enumerate() {
                let also = if line.is_empty() { vec![] } else { vec![(place(&["TextLinesRecord", line]), yes())] };
                add(&["Weapons", name, aspect], Kind::Number(place(&["GameState", "WeaponUnlocks", id, &(n + 1).to_string()]), 5), also);
            }
        }
        let bought = |id: &str| (state("Cosmetics", id), Value::from("pending"));
        for (id, name) in &CONTRACTOR1 {
            let also = vec![(state("CosmeticsAdded", id), yes()), (state("CosmeticsViewed", id), yes())];
            let (p, on) = bought(id);
            add(&["Contractor", name], Kind::Flag(p, on), also);
        }
        for (id, name, steps) in &CONTRACTOR_STEPS1 {
            for n in 1..=*steps {
                // A step needs the ones before it.
                let also = (1..=n).flat_map(|m| {
                    let id = format!("{id}{m}");
                    [bought(&id), (state("CosmeticsAdded", &id), yes()), (state("CosmeticsViewed", &id), yes())]
                });
                let also = also.collect();
                let (p, on) = bought(&format!("{id}{n}"));
                add(&["Contractor", &format!("{name} {n}")], Kind::Flag(p, on), also);
            }
        }
    }
    out
}

/// The unlocks as the screen shows them.
pub fn shown(view: &Value, unlocks: &[Unlock]) -> Value {
    let mut root = Value::Object(Map::new());
    for u in unlocks {
        let mut at = &mut root;
        let (name, groups) = u.path.split_last().expect("an unlock has a name");
        for g in groups {
            at = at.as_object_mut().expect("groups are tables").entry(g.clone()).or_insert_with(|| Value::Object(Map::new()));
        }
        at.as_object_mut().expect("groups are tables").insert(name.clone(), u.value(view));
    }
    root
}

/// Changes to the save's tables, table within table.
#[derive(Default, Debug)]
pub struct Edits(BTreeMap<String, Edit>);

#[derive(Debug)]
enum Edit {
    Set(Value),
    Remove,
    In(Edits),
}

impl Edits {
    /// What `changes` (an unlock and its new value) do to the save shown in `view`.
    pub fn new<'a>(view: &Value, changes: impl Iterator<Item = (&'a Unlock, &'a Value)>) -> Self {
        let mut all = Edits::default();
        let mut entries: Vec<_> = changes.flat_map(|(u, v)| u.entries(view, v)).collect();
        // Where two changes share an entry, having it wins.
        entries.sort_by_key(|(_, v)| v.is_some());
        for (p, v) in entries {
            let (last, tables) = p.split_last().expect("a place has a key");
            let now = at(view, &p);
            // An entry that already says "owned" keeps what it holds.
            if v.is_some() && now.is_some() && now != Some(&Value::Bool(false)) && !v.as_ref().is_some_and(Value::is_number) {
                all.forget(&p);
                continue;
            }
            all.table(tables).insert(last.clone(), v.map_or(Edit::Remove, Edit::Set));
        }
        all
    }

    fn table(&mut self, path: &[String]) -> &mut BTreeMap<String, Edit> {
        let Some((first, rest)) = path.split_first() else { return &mut self.0 };
        let e = self.0.entry(first.clone()).or_insert_with(|| Edit::In(Edits::default()));
        if !matches!(e, Edit::In(_)) {
            *e = Edit::In(Edits::default());
        }
        match e {
            Edit::In(inner) => inner.table(rest),
            _ => unreachable!("made a table above"),
        }
    }

    /// Drops a removal planned for `p`.
    fn forget(&mut self, p: &[String]) {
        let (last, tables) = p.split_last().expect("a place has a key");
        self.table(tables).remove(last);
    }

    /// The same changes made to the view.
    pub fn apply(&self, view: &mut Value) {
        let Some(map) = view.as_object_mut() else { return };
        for (k, e) in &self.0 {
            match e {
                Edit::Set(v) => drop(map.insert(k.clone(), v.clone())),
                Edit::Remove => drop(map.remove(k)),
                Edit::In(inner) => inner.apply(map.entry(k.clone()).or_insert_with(|| Value::Object(Map::new()))),
            }
        }
    }

    /// The same changes as patches (start, end, bytes) to the table that starts at `pos`.
    pub fn patch(&self, raw: &[u8], pos: usize, out: &mut Vec<(usize, usize, Vec<u8>)>) -> Result<usize, String> {
        let end = skip(raw, pos)?;
        if raw[pos] != b'T' {
            return Err("this part of the save isn't a table".into());
        }
        let (list, named) = (long(raw, pos + 1)?, long(raw, pos + 5)?);
        let mut left: BTreeMap<&str, &Edit> = self.0.iter().map(|(k, e)| (k.as_str(), e)).collect();
        let mut gone = 0;
        let mut i = pos + 9;
        for _ in 0..list as usize + named as usize {
            let (start, value) = (i, skip(raw, i)?);
            i = skip(raw, value)?;
            let Some(e) = key(raw, start).and_then(|k| left.remove(k.as_str())) else { continue };
            match e {
                Edit::Set(v) => out.push((value, i, bytes(v)?)),
                Edit::Remove => {
                    gone += 1;
                    out.push((start, i, vec![]));
                }
                Edit::In(inner) => drop(inner.patch(raw, value, out)?),
            }
        }
        let mut new = Vec::new();
        let mut added = 0;
        for (k, e) in left {
            if let Some(v) = e.encoded()? {
                added += 1;
                new.extend(key_bytes(k));
                new.extend(v);
            }
        }
        // The two counts only tell the game how much room to make: their sum is what matters.
        let total = (list + named + added).checked_sub(gone).ok_or(problem!(Damaged, "bad table size"))?;
        let list = list.min(total);
        if (added, gone) != (0, 0) {
            out.push((pos + 1, pos + 9, [list.to_le_bytes(), (total - list).to_le_bytes()].concat()));
        }
        if !new.is_empty() {
            out.push((end, end, new));
        }
        Ok(end)
    }
}

impl Edit {
    /// The bytes of a value that isn't in the save yet.
    fn encoded(&self) -> Result<Option<Vec<u8>>, String> {
        Ok(match self {
            Edit::Remove => None,
            Edit::Set(v) => Some(bytes(v)?),
            Edit::In(inner) => {
                let mut body = Vec::new();
                let mut n = 0u32;
                for (k, e) in &inner.0 {
                    if let Some(v) = e.encoded()? {
                        n += 1;
                        body.extend(key_bytes(k));
                        body.extend(v);
                    }
                }
                (n > 0).then(|| [vec![b'T', 0, 0, 0, 0], n.to_le_bytes().to_vec(), body].concat())
            }
        })
    }
}

fn long(raw: &[u8], i: usize) -> Result<u32, String> {
    raw.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().expect("four bytes"))).ok_or_else(|| problem!(CutOff).into())
}

/// Where the value that starts at `i` ends.
fn skip(raw: &[u8], i: usize) -> Result<usize, String> {
    let end = match raw.get(i).ok_or(problem!(CutOff))? {
        b'-' | b'0' | b'1' => i + 1,
        b'N' => i + 9,
        b'S' => i + 5 + long(raw, i + 1)? as usize,
        b'T' => {
            let mut at = i + 9;
            for _ in 0..2 * (long(raw, i + 1)? as usize + long(raw, i + 5)? as usize) {
                at = skip(raw, at)?;
            }
            at
        }
        t => return Err(problem!(Layout, fmt "unknown value tag {t:#x}")),
    };
    (end <= raw.len()).then_some(end).ok_or_else(|| problem!(CutOff).into())
}

/// A table key as the view shows it.
fn key(raw: &[u8], i: usize) -> Option<String> {
    match raw[i] {
        b'S' => Some(String::from_utf8_lossy(&raw[i + 5..skip(raw, i).ok()?]).into_owned()),
        b'N' => Some((f64::from_le_bytes(raw[i + 1..i + 9].try_into().ok()?) as i64).to_string()),
        _ => None,
    }
}

/// A new table key: the games number the aspects of a weapon and name everything else.
fn key_bytes(k: &str) -> Vec<u8> {
    match k.parse::<u8>() {
        Ok(n) => number(f64::from(n)),
        Err(_) => text(k),
    }
}

fn number(n: f64) -> Vec<u8> {
    [&[b'N'][..], &n.to_le_bytes()].concat()
}

fn text(t: &str) -> Vec<u8> {
    [&[b'S'][..], &(t.len() as u32).to_le_bytes(), t.as_bytes()].concat()
}

fn bytes(v: &Value) -> Result<Vec<u8>, String> {
    Ok(match v {
        Value::Bool(b) => vec![if *b { b'1' } else { b'0' }],
        Value::Number(n) => number(n.as_f64().ok_or(problem!(Damaged, "bad number"))?),
        Value::String(t) => text(t),
        _ => return Err(problem!(Repack).into()),
    })
}
