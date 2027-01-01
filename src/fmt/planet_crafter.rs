//! The Planet Crafter (`Survival-<n>.json`, `Backup.json`): not one JSON document but
//! sections of JSON records. Sections are separated by a line holding only `@`; records
//! inside a section end with `|` and a line break (the last one has no `|`).
//!
//! Sections in order: the progress record (Terra tokens, `unlockedGroups`), one record per
//! planet (the six terraformation units), the players, every world object (`id` and `gId`,
//! plus position or container for placed ones), the item groups (`woIds` lists the item ids in
//! one and `size` is its slot count; the player record names its backpack in `inventoryId` and
//! its worn equipment in `equipmentId`), the stats, messages, story events, the game settings
//! and more.
//!
//! The record layout is described by the community (savegame notes by Diego Martín and the game
//! wiki). Every item takes one slot, so a material "count" is how many objects with that `gId`
//! sit in the backpack: raising it writes new objects and lists their ids in the backpack,
//! lowering it removes the last ones. Everything else is rewritten in place and the rest of the
//! file stays byte for byte.

use crate::i18n::tx;
use crate::tree::{child, text_to_value, value_to_text, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

pub const KIND: &str = "The Planet Crafter save";

/// Raw materials the Backpack list shows (the `gId` each is stored under) and what they are
/// called in the game. Seeds, food, fuses, tokens, key cards and chips are left out.
pub const MATERIALS: [(&str, &str); 19] = [
    ("Iron", "Iron"),
    ("Cobalt", "Cobalt"),
    ("Silicon", "Silicon"),
    ("Titanium", "Titanium"),
    ("Magnesium", "Magnesium"),
    ("Aluminium", "Aluminium"),
    ("Iridium", "Iridium"),
    ("Alloy", "Super alloy"),
    ("Zeolite", "Zeolite"),
    ("Sulfur", "Sulfur"),
    ("Osmium", "Osmium"),
    ("Uranim", "Uranium"),
    ("Obsidian", "Obsidian"),
    ("Selenium", "Selenium"),
    ("Phosphorus", "Phosphorus"),
    ("Dolomite", "Dolomite"),
    ("Bauxite", "Bauxite"),
    ("Uraninite", "Uraninite"),
    ("ice", "Ice"),
];

/// The groups of [`Item`]s, in the order the item table numbers them.
pub const GROUPS: [&str; 8] = [tx("Materials"), tx("Components"), tx("Consumables"), tx("Food"), tx("Seeds and plants"), tx("Larvae and eggs"), tx("Equipment"), tx("Vehicle parts")];

pub struct Item {
    pub gid: &'static str,
    pub name: &'static str,
    /// Its group when it fits in the backpack.
    pub group: Option<usize>,
    /// Whether it is unlocked as a blueprint.
    pub blueprint: bool,
}

pub fn items() -> &'static [Item] {
    static ALL: std::sync::OnceLock<Vec<Item>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        crate::packed_text!("fmt/planet_crafter.tsv")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut f = l.split('\t');
                let (gid, name, group) = (f.next()?, f.next()?, f.next()?);
                Some(Item { gid, name, group: group.parse().ok(), blueprint: f.next() == Some("b") })
            })
            .collect()
    })
}

#[derive(Clone, Debug)]
enum Leaf {
    Scalar { start: usize, end: usize, orig: String },
    Material { gid: String },
    Blueprint { gid: &'static str },
}

#[derive(Clone, Debug)]
struct Line {
    start: usize,
    /// End including the `|` and line break.
    end: usize,
}

#[derive(Clone, Debug)]
struct PcBackend {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
    /// A second place that keeps the number of the leaf, written with it.
    copies: HashMap<usize, (usize, usize)>,
    /// Where new object records go (the start of the objects section).
    objects_at: usize,
    /// The backpack's `woIds` value (between the quotes).
    woids: (usize, usize),
    pack: Vec<u64>,
    /// Backpack item id → its `gId`, and where its record is.
    gid_of: HashMap<u64, String>,
    lines: HashMap<u64, Line>,
    /// Every object record: its start, where its text ends (before the `|`), and its end.
    records: Vec<(usize, usize, usize)>,
    /// Backpack items the item table doesn't have.
    unknown: usize,
    used_ids: HashSet<u64>,
    /// The `unlockedGroups` value (between the quotes).
    unlocked: Option<(usize, usize)>,
}

impl PcBackend {
    /// How many items the backpack in `view` holds.
    fn carried(&self, view: &Value) -> u64 {
        let known: u64 = items().iter().filter(|i| i.group.is_some()).filter_map(|i| view.pointer(&child("/Backpack", i.name))?.as_u64()).sum();
        known + self.unknown as u64
    }

    /// Takes records out of the list. The last one has no `|` after it, so when it goes, the
    /// `|` before it goes as well.
    fn without(&self, mut cuts: Vec<(usize, usize)>) -> Result<Vec<(usize, usize)>, String> {
        let Some(&(last, body_end, _)) = self.records.last() else { return Ok(cuts) };
        if !cuts.iter().any(|c| c.0 == last) {
            return Ok(cuts);
        }
        let gone: HashSet<usize> = cuts.iter().map(|c| c.0).collect();
        let kept = self.records.iter().rev().find(|r| !gone.contains(&r.0)).ok_or(problem!(Missing, "the save has no other objects"))?;
        cuts.retain(|c| c.0 < kept.0);
        cuts.push((kept.1, body_end));
        Ok(cuts)
    }

    fn fresh_ids(&self, n: usize, taken: &mut HashSet<u64>) -> Vec<u64> {
        let mut seed: u64 = self.used_ids.len() as u64 ^ 0x9E37_79B9;
        let mut out = vec![];
        while out.len() < n {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let id = 100_000_000 + (seed >> 33) % 110_000_000;
            if !self.used_ids.contains(&id) && taken.insert(id) {
                out.push(id);
            }
        }
        out
    }
}

impl Backend for PcBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        let mut mats: Vec<(&str, usize)> = vec![];
        let mut plans: Vec<(&str, bool)> = vec![];
        for (id, v) in changes {
            match &self.leaves[*id] {
                Leaf::Scalar { start, end, orig } => {
                    let text = value_to_text(orig, v).into_bytes();
                    if let Some(&(s, e)) = self.copies.get(id) {
                        p.add(s, e, text.clone());
                    }
                    p.add(*start, *end, text);
                }
                Leaf::Material { gid } => mats.push((gid, v.as_u64().ok_or(problem!(Whole))? as usize)),
                Leaf::Blueprint { gid } => plans.push((gid, v.as_bool().ok_or(problem!(OnOff))?)),
            }
        }
        if let (false, Some((s, e))) = (plans.is_empty(), self.unlocked) {
            let text = String::from_utf8_lossy(&self.raw[s..e]).into_owned();
            let mut list: Vec<&str> = text.split(',').filter(|x| !x.is_empty()).collect();
            for (gid, on) in plans {
                if !on {
                    list.retain(|x| *x != gid);
                } else if !list.contains(&gid) {
                    list.push(gid);
                }
            }
            p.add(s, e, list.join(",").into_bytes());
        }
        if !mats.is_empty() {
            let mut pack = self.pack.clone();
            let mut taken = HashSet::new();
            let mut inserts = vec![];
            let mut cuts = vec![];
            for (gid, want) in mats {
                let have: Vec<u64> = pack.iter().copied().filter(|i| self.gid_of.get(i).is_some_and(|g| g == gid)).collect();
                if want > have.len() {
                    for id in self.fresh_ids(want - have.len(), &mut taken) {
                        pack.push(id);
                        inserts.push(format!("{{\"id\":{id},\"gId\":\"{gid}\"}}|\n"));
                    }
                } else {
                    // Remove from the end, leaving alone any record that can't be cut out.
                    let mut drop = have.len() - want;
                    for id in have.iter().rev() {
                        if drop == 0 {
                            break;
                        }
                        let Some(l) = self.lines.get(id) else { continue };
                        cuts.push((l.start, l.end));
                        pack.retain(|x| x != id);
                        drop -= 1;
                    }
                    if drop > 0 {
                        return Err(format!("couldn't remove {drop} of the {gid} items"));
                    }
                }
            }
            if !inserts.is_empty() {
                p.add(self.objects_at, self.objects_at, inserts.concat().into_bytes());
            }
            for (s, e) in self.without(cuts)? {
                // A cut can start exactly where the inserted text goes; insert first.
                p.add(s, e, vec![]);
            }
            let list: Vec<String> = pack.iter().map(u64::to_string).collect();
            p.add(self.woids.0, self.woids.1, list.join(",").into_bytes());
        }
        p.apply(&self.raw)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match &self.leaves[leaf] {
            Leaf::Material { .. } => match v.as_u64() {
                Some(n) if n <= 100_000 => Ok(()),
                _ => Err("A material count is a whole number from 0 to 100000".into()),
            },
            Leaf::Blueprint { .. } => v.as_bool().map(|_| ()).ok_or_else(|| problem!(OnOff).into()),
            Leaf::Scalar { orig, .. } => {
                if orig == "true" || orig == "false" {
                    return v.as_bool().map(|_| ()).ok_or_else(|| problem!(OnOff).into());
                }
                match v.as_f64() {
                    Some(n) if n.is_finite() && n >= 0.0 => Ok(()),
                    _ => Err("Enter a number that isn't negative".into()),
                }
            }
        }
    }

    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        self.check(leaf, v)?;
        let Leaf::Material { gid } = &self.leaves[leaf] else { return Ok(()) };
        let Some(i) = items().iter().find(|i| i.gid == gid) else { return Ok(()) };
        let (want, now) = (v.as_u64().unwrap_or(0), view.pointer(&child("/Backpack", i.name)).and_then(Value::as_u64).unwrap_or(0));
        let room = u64::try_from(free_slots(view)).unwrap_or(0);
        if want > now + room {
            return Err(format!("The backpack has {room} free slots"));
        }
        let fixed = self.pack.iter().filter(|p| self.gid_of.get(p) == Some(gid) && !self.lines.contains_key(p)).count() as u64;
        if want < fixed {
            return Err(problem!(CantRemove, fmt "{fixed} of these can't be removed"));
        }
        Ok(())
    }

    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        match self.leaves[leaf] {
            Leaf::Material { .. } => vec![("/Backpack/Items carried".into(), self.carried(view).into())],
            _ => vec![],
        }
    }

    fn reshapes(&self, leaf: usize) -> bool {
        matches!(self.leaves[leaf], Leaf::Material { .. } | Leaf::Blueprint { .. })
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// The text starts with the progress record and has sections.
pub fn looks(text: &str) -> bool {
    separator(text).is_some() && text.trim_start().starts_with("{\"terraTokens\":")
}

/// The line holding only `@` between sections: the game writes it with carriage returns
/// (`\r@\r`); line breaks work too.
fn separator(text: &str) -> Option<&'static str> {
    ["\r@\r{\"planetId\"", "\n@\n{\"planetId\""].into_iter().find(|s| text.contains(s)).map(|s| &s[..3])
}

/// Byte ranges of the sections (the text between the `@` lines).
fn sections(text: &str) -> Vec<(usize, usize)> {
    let sep = separator(text).unwrap_or("\n@\n");
    let mut out = vec![];
    let mut at = 0;
    while let Some(i) = text[at..].find(sep) {
        out.push((at, at + i));
        at += i + 3;
    }
    out.push((at, text.len()));
    out
}

/// Records of a section: (start, end incl. `|`+line break, content without the `|`).
fn records(text: &str, (s, e): (usize, usize)) -> Vec<(usize, usize, &str)> {
    let mut out = vec![];
    let mut off = s;
    for line in text[s..e].split_inclusive('\n') {
        let start = off;
        off += line.len();
        let body = line.trim_end_matches(['\n', '\r']);
        let body = body.strip_suffix('|').unwrap_or(body);
        if body.trim().starts_with('{') {
            out.push((start, off, body));
        }
    }
    out
}

/// Where the text of `"key":"<text>"` is, without the quotes.
fn text_span(base: usize, rec: &str, key: &str) -> Option<(usize, usize)> {
    let (s, e) = value_span(base, rec, key)?;
    rec[s - base..].starts_with('"').then_some((s + 1, e - 1))
}

/// Where `"key":<value>` has its value, as absolute byte positions.
fn value_span(base: usize, rec: &str, key: &str) -> Option<(usize, usize)> {
    let pat = format!("\"{key}\":");
    let i = rec.find(&pat)? + pat.len();
    let rest = &rec[i..];
    if rest.starts_with('"') {
        let j = rest[1..].find('"')?;
        return Some((base + i, base + i + j + 2));
    }
    let j = rest.find([',', '}']).unwrap_or(rest.len());
    Some((base + i, base + i + j))
}

fn num_key(
    root: &mut Map<String, Value>,
    path: &[&str],
    leaves: &mut Vec<Leaf>,
    editable: &mut HashMap<String, usize>,
    base: usize,
    rec: &str,
    key: &str,
) {
    let Some((s, e)) = value_span(base, rec, key) else { return };
    let orig = rec_slice(base, rec, s, e);
    if orig.starts_with('"') {
        return;
    }
    let v = serde_json::from_str::<Value>(&orig).unwrap_or_else(|_| text_to_value(&orig));
    let mut m = root;
    for (i, k) in path.iter().enumerate() {
        if i + 1 == path.len() {
            m.insert((*k).into(), v);
            break;
        }
        let e = m.entry(*k).or_insert_with(|| Value::Object(Map::new()));
        m = e.as_object_mut().unwrap();
    }
    let ptr = path.iter().fold(String::new(), |p, k| child(&p, k));
    editable.insert(ptr, leaves.len());
    leaves.push(Leaf::Scalar { start: s, end: e, orig });
}

fn rec_slice(base: usize, rec: &str, s: usize, e: usize) -> String {
    rec[s - base..e - base].to_string()
}

fn int_after(rec: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{key}\":");
    let i = rec.find(&pat)? + pat.len();
    let t = &rec[i..];
    t[..t.find([',', '}']).unwrap_or(t.len())].trim().parse().ok()
}

fn str_after<'a>(rec: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\":\"");
    let i = rec.find(&pat)? + pat.len();
    let t = &rec[i..];
    Some(&t[..t.find('"')?])
}

pub fn parse(text: &str) -> Result<TreeDoc, String> {
    if !looks(text) {
        return Err(problem!(OtherFile, "not a Planet Crafter save").into());
    }
    let secs = sections(text);
    if secs.len() < 9 {
        return Err("a Planet Crafter save has at least nine sections".into());
    }
    let mut root = Map::new();
    let mut leaves: Vec<Leaf> = vec![];
    let mut editable: HashMap<String, usize> = HashMap::new();

    // Progress.
    let head = records(text, secs[0]);
    let (hs, _, hb) = *head.first().ok_or(problem!(Missing, "no progress record"))?;
    for (key, name) in [("terraTokens", "Terra tokens"), ("allTimeTerraTokens", "Terra tokens earned in all")] {
        num_key(&mut root, &["Progress", name], &mut leaves, &mut editable, hs, hb, key);
    }
    let unlocked = str_after(hb, "unlockedGroups").map_or(0, |s| s.split(',').filter(|x| !x.is_empty()).count());
    root.entry("Progress").or_insert_with(|| Value::Object(Map::new())).as_object_mut().unwrap().insert("Blueprints unlocked".into(), Value::from(unlocked));
    let unlocked = text_span(hs, hb, "unlockedGroups");
    if unlocked.is_some() {
        let have: HashSet<&str> = str_after(hb, "unlockedGroups").unwrap_or_default().split(',').collect();
        let mut plans = Map::new();
        for i in items().iter().filter(|i| i.blueprint) {
            plans.insert(i.name.into(), Value::Bool(have.contains(i.gid)));
            editable.insert(child("/Blueprints", i.name), leaves.len());
            leaves.push(Leaf::Blueprint { gid: i.gid });
        }
        root.insert("Blueprints".into(), Value::Object(plans));
    }

    // Planets.
    for (start, _, rec) in records(text, secs[1]) {
        let Some(id) = str_after(rec, "planetId") else { continue };
        let planet = format!("Planet {id}");
        for (key, name) in [
            ("unitOxygenLevel", "Oxygen"),
            ("unitHeatLevel", "Heat"),
            ("unitPressureLevel", "Pressure"),
            ("unitPlantsLevel", "Plants"),
            ("unitInsectsLevel", "Insects"),
            ("unitAnimalsLevel", "Animals"),
        ] {
            num_key(&mut root, &[&planet, name], &mut leaves, &mut editable, start, rec, key);
        }
    }

    // The player.
    if let Some((start, _, rec)) = records(text, secs[2]).first().copied() {
        for (key, name) in [("playerGaugeOxygen", "Oxygen"), ("playerGaugeThirst", "Thirst"), ("playerGaugeHealth", "Health")] {
            num_key(&mut root, &["Player", name], &mut leaves, &mut editable, start, rec, key);
        }
        if let Some(n) = str_after(rec, "name") {
            root.entry("Player").or_insert_with(|| Value::Object(Map::new())).as_object_mut().unwrap().insert("Name".into(), Value::from(n));
        }
        if let Some(n) = str_after(rec, "planetId") {
            root.entry("Player").or_insert_with(|| Value::Object(Map::new())).as_object_mut().unwrap().insert("On planet".into(), Value::from(n));
        }
    }

    // Objects: ids, and where the records are.
    let objs = records(text, secs[3]);
    let objects_at = secs[3].0;
    let mut gid_all: HashMap<u64, String> = HashMap::new();
    let mut lines: HashMap<u64, Line> = HashMap::new();
    let mut used_ids: HashSet<u64> = HashSet::new();
    for (s, e, rec) in &objs {
        let (Some(id), Some(g)) = (int_after(rec, "id"), str_after(rec, "gId")) else { continue };
        used_ids.insert(id);
        let plain = rec.matches(',').count() == 1;
        gid_all.insert(id, g.to_string());
        if plain {
            lines.insert(id, Line { start: *s, end: *e });
        }
    }

    // Item groups: the player record says which one is the backpack (older saves don't: id 1).
    let pack_id = records(text, secs[2]).first().and_then(|(_, _, rec)| int_after(rec, "inventoryId")).unwrap_or(1);
    let mut woids = None;
    let mut pack: Vec<u64> = vec![];
    let mut size = 0usize;
    for (start, _, rec) in records(text, secs[4]) {
        if int_after(rec, "id") == Some(pack_id) {
            woids = text_span(start, rec, "woIds");
            pack = str_after(rec, "woIds").unwrap_or("").split(',').filter_map(|x| x.parse().ok()).collect();
            size = int_after(rec, "size").unwrap_or(0) as usize;
        }
    }
    let woids = woids.ok_or(problem!(Missing, "no backpack in this save"))?;
    let gid_of: HashMap<u64, String> = pack.iter().filter_map(|i| gid_all.get(i).map(|g| (*i, g.clone()))).collect();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for g in gid_of.values() {
        *counts.entry(g.as_str()).or_default() += 1;
    }
    let mut bp = Map::new();
    let known: usize = items().iter().filter(|i| i.group.is_some()).filter_map(|i| counts.get(i.gid)).sum();
    for i in items().iter().filter(|i| i.group.is_some()) {
        bp.insert(i.name.into(), Value::from(counts.get(i.gid).copied().unwrap_or(0)));
        editable.insert(child("/Backpack", i.name), leaves.len());
        leaves.push(Leaf::Material { gid: i.gid.into() });
    }
    bp.insert("Slots".into(), Value::from(size));
    bp.insert("Items carried".into(), Value::from(pack.len()));
    root.insert("Backpack".into(), Value::Object(bp));

    // Stats.
    let mut copies = HashMap::new();
    if let Some((start, _, rec)) = records(text, secs[5]).first().copied() {
        num_key(&mut root, &["Stats", "Objects crafted"], &mut leaves, &mut editable, start, rec, "craftedObjects");
        // Some versions keep the count in the player record as well.
        let player = records(text, secs[2]).first().and_then(|&(at, _, rec)| value_span(at, rec, "totalCraftedObjects"));
        if let (Some(&leaf), Some((s, e))) = (editable.get("/Stats/Objects crafted"), player) {
            if matches!(&leaves[leaf], Leaf::Scalar { orig, .. } if *orig == text[s..e]) {
                copies.insert(leaf, (s, e));
            }
        }
    }

    // Game settings.
    if let Some((start, _, rec)) = records(text, secs[8]).first().copied() {
        for (key, name) in [
            ("freeCraft", "Free crafting"),
            ("unlockedEverything", "Everything unlocked"),
            ("unlockedSpaceTrading", "Space trading unlocked"),
            ("unlockedOreExtrators", "Ore extractors unlocked"),
            ("unlockedTeleporters", "Teleporters unlocked"),
            ("unlockedDrones", "Drones unlocked"),
            ("unlockedAutocrafter", "Autocrafter unlocked"),
        ] {
            if let Some((s, e)) = value_span(start, rec, key) {
                let orig = rec_slice(start, rec, s, e);
                if orig == "true" || orig == "false" {
                    root.entry("Settings").or_insert_with(|| Value::Object(Map::new())).as_object_mut().unwrap().insert(name.into(), Value::Bool(orig == "true"));
                    editable.insert(child("/Settings", name), leaves.len());
                    leaves.push(Leaf::Scalar { start: s, end: e, orig });
                }
            }
        }
        for (key, name) in [("mode", "Mode"), ("dyingConsequencesLabel", "When you die"), ("startLocationLabel", "Start location")] {
            if let Some(v) = str_after(rec, key) {
                root.entry("Settings").or_insert_with(|| Value::Object(Map::new())).as_object_mut().unwrap().insert(name.into(), Value::from(v));
            }
        }
    }

    let backend = PcBackend { raw: text.as_bytes().to_vec(), leaves, copies, objects_at, woids, unknown: pack.len().saturating_sub(known), pack, gid_of, lines, records: objs.iter().map(|(s, e, rec)| (*s, s + rec.len(), *e)).collect(), used_ids, unlocked };
    let doc = TreeDoc::new(Value::Object(root), editable, KIND, Box::new(backend));
    Ok(doc.with_note(
        tx("Terra tokens, terraformation levels, your gauges, the game settings, your blueprints and the items in your backpack. \
         Every item takes one backpack slot, so a count can't go past the free slots. Close the game before saving."),
    ))
}

/// Free backpack slots in an opened save.
pub fn free_slots(view: &Value) -> i64 {
    let n = |k: &str| view.pointer(&format!("/Backpack/{k}")).and_then(Value::as_i64).unwrap_or(0);
    n("Slots") - n("Items carried")
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: &str = "\n{\"terraTokens\":500,\"allTimeTerraTokens\":900,\"unlockedGroups\":\"A,B,C\"}\n@\n\
{\"planetId\":\"Prime\",\"unitOxygenLevel\":100.0,\"unitHeatLevel\":2.5,\"unitPressureLevel\":3.0,\"unitPlantsLevel\":4.0,\"unitInsectsLevel\":5.0,\"unitAnimalsLevel\":6.0}\n@\n\
{\"id\":7,\"name\":\"Me\",\"inventoryId\":1,\"equipmentId\":2,\"playerGaugeOxygen\":4300.0,\"playerGaugeThirst\":75.5,\"playerGaugeHealth\":88.6,\"planetId\":\"Prime\"}\n@\n\
{\"id\":101,\"gId\":\"Iron\"}|\n{\"id\":102,\"gId\":\"Iron\"}|\n{\"id\":103,\"gId\":\"Silicon\"}|\n{\"id\":104,\"gId\":\"Seed\"}\n@\n\
{\"id\":1,\"woIds\":\"101,102,103,104\",\"size\":20}|\n{\"id\":2,\"woIds\":\"\",\"size\":10}\n@\n\
{\"craftedObjects\":12,\"totalSaveFileLoad\":0}\n@\n{\"stringId\":\"M\",\"isRead\":true}\n@\n{\"stringId\":\"E\"}\n@\n\
{\"saveDisplayName\":\"\",\"planetId\":\"Prime\",\"unlockedSpaceTrading\":false,\"freeCraft\":false,\"mode\":\"Standard\",\"worldSeed\":5}\n@\n{\"layerId\":\"x\"}\n";

    #[test]
    fn game_style_separators() {
        let g = S.replace("\n@\n", "\r@\r");
        let mut doc = parse(&g).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), g.as_bytes());
        doc.set("/Backpack/Iron", Value::from(4)).unwrap();
        doc.set("/Backpack/Silicon", Value::from(0)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert_eq!(parse(&out).unwrap().view.pointer("/Backpack/Iron"), Some(&Value::from(4)));
        assert!(!out.contains("\"id\":103,"));
    }

    #[test]
    fn unchanged_is_byte_identical_and_values_edit_in_place() {
        let mut doc = parse(S).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), S.as_bytes());
        assert_eq!(doc.view.pointer("/Backpack/Iron"), Some(&Value::from(2)));
        assert_eq!(free_slots(&doc.view), 16);
        doc.set("/Progress/Terra tokens", Value::from(999_999)).unwrap();
        doc.set("/Planet Prime/Oxygen", Value::from(250.0)).unwrap();
        doc.set("/Settings/Free crafting", Value::Bool(true)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("\"terraTokens\":999999,"));
        assert!(out.contains("\"unitOxygenLevel\":250.0,"));
        assert!(out.contains("\"freeCraft\":true"));
    }

    #[test]
    fn materials_add_and_remove_items() {
        let mut doc = parse(S).unwrap();
        doc.set("/Backpack/Iron", Value::from(5)).unwrap();
        doc.set("/Backpack/Silicon", Value::from(0)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Backpack/Iron"), Some(&Value::from(5)));
        assert_eq!(again.view.pointer("/Backpack/Silicon"), Some(&Value::from(0)));
        assert_eq!(again.view.pointer("/Backpack/Items carried"), Some(&Value::from(6)));
        assert!(!out.contains("\"id\":103,"));
        assert!(out.contains("\"id\":104,\"gId\":\"Seed\"}\n@"));
    }

    #[test]
    fn the_player_record_names_the_backpack() {
        let t = S.replace("\"inventoryId\":1,", "\"inventoryId\":2,");
        let mut doc = parse(&t).unwrap();
        assert_eq!(doc.view.pointer("/Backpack/Slots"), Some(&Value::from(10)));
        doc.set("/Backpack/Iron", Value::from(1)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("\"woIds\":\"101,102,103,104\""));
        assert_eq!(parse(&out).unwrap().view.pointer("/Backpack/Iron"), Some(&Value::from(1)));
    }

    #[test]
    fn the_backpack_never_overflows() {
        let mut doc = parse(S).unwrap();
        doc.set("/Backpack/Iron", Value::from(18)).unwrap();
        assert_eq!(free_slots(&doc.view), 0);
        assert!(doc.set("/Backpack/Cobalt", Value::from(1)).is_err());
        doc.set("/Backpack/Iron", Value::from(17)).unwrap();
        doc.set("/Backpack/Cobalt", Value::from(1)).unwrap();
    }

    #[test]
    fn the_last_record_can_go() {
        let t = S.replace("\"gId\":\"Seed\"", "\"gId\":\"Silicon\"");
        let mut doc = parse(&t).unwrap();
        doc.set("/Backpack/Silicon", Value::from(0)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("{\"id\":101,\"gId\":\"Iron\"}|\n{\"id\":102,\"gId\":\"Iron\"}\n@"), "{out}");
        assert_eq!(parse(&out).unwrap().view.pointer("/Backpack/Items carried"), Some(&Value::from(2)));
    }

    #[test]
    fn values_that_are_not_text_are_left_alone() {
        for odd in ["5", "null"] {
            assert!(parse(&S.replace("\"A,B,C\"", odd)).unwrap().view.pointer("/Blueprints").is_none());
            assert!(parse(&S.replace("\"101,102,103,104\"", odd)).is_err());
        }
    }

    #[test]
    fn blueprints_come_and_go() {
        let t = S.replace("A,B,C", "A,Pod4x,Jetpack2,C");
        let mut doc = parse(&t).unwrap();
        let name = |gid: &str| items().iter().find(|i| i.gid == gid).unwrap().name;
        assert_eq!(doc.view.pointer(&child("/Blueprints", name("Pod4x"))), Some(&Value::Bool(true)));
        doc.set(&child("/Blueprints", name("Pod4x")), Value::Bool(false)).unwrap();
        doc.set(&child("/Blueprints", name("Fence")), Value::Bool(true)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out, t.replace("A,Pod4x,Jetpack2,C", "A,Jetpack2,C,Fence"));
    }

    #[test]
    fn crafted_objects_are_written_to_the_player_record_too() {
        let t = S.replace("\"inventoryId\":1,", "\"inventoryId\":1,\"totalCraftedObjects\":12,");
        let mut doc = parse(&t).unwrap();
        doc.set("/Stats/Objects crafted", Value::from(300)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("\"craftedObjects\":300,") && out.contains("\"totalCraftedObjects\":300,"));
    }

    #[test]
    fn the_item_table_is_whole() {
        let mut names = HashSet::new();
        for i in items() {
            assert!(names.insert(i.name), "{} twice", i.name);
            assert!(i.blueprint || i.group.is_some());
            assert!(i.group.is_none_or(|g| g < GROUPS.len()));
        }
        for (gid, name) in MATERIALS {
            assert!(items().iter().any(|i| i.gid == gid && i.name == name && i.group == Some(0)), "{gid}");
        }
    }

    /// `SAVE_EDITOR_PC=<file> cargo test --release --lib planet_crafter_real -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn planet_crafter_real() {
        let Ok(path) = std::env::var("SAVE_EDITOR_PC") else { return };
        let text = std::fs::read_to_string(path).unwrap();
        let mut doc = parse(&text).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), text.as_bytes());
        println!("{}", serde_json::to_string_pretty(&doc.view).unwrap());
        doc.set("/Progress/Terra tokens", Value::from(5)).unwrap();
        doc.set("/Backpack/Iron", Value::from(480)).unwrap();
        doc.set("/Backpack/Ice", Value::from(13)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Backpack/Iron"), Some(&Value::from(480)));
        assert_eq!(again.view.pointer("/Backpack/Ice"), Some(&Value::from(13)));
        assert_eq!(again.view.pointer("/Progress/Terra tokens"), Some(&Value::from(5)));
        let old: Vec<&str> = text.split("\r@\r").collect();
        let new: Vec<&str> = out.split("\r@\r").collect();
        assert_eq!(old.len(), new.len());
        for i in [1, 2, 5, 6, 7, 8, 9] {
            assert_eq!(old[i], new[i], "section {i} changed");
        }
        println!("objects {} -> {}", old[3].lines().count(), new[3].lines().count());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("S", S.as_bytes(), 30);
    }
}
