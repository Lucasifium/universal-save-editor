//! What each member of a Kenshi squad carries: how many of each item, the grade of weapons and
//! armour, and items put into or taken out of a worn backpack.

use super::{platoon, put_i32, put_str, by_id, splice, Ids, Rec, LAST_ID, RECORDS};
use crate::fmt::fields::{Builder, Kind};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

const INVENTORY: i32 = 41;
const ITEM: i32 = 42;

/// Shown in a free row until an item is picked for it.
pub const NOTHING: &str = "Empty";
/// Rows for new items in each backpack.
const NEW_ROWS: usize = 8;
/// More than any bag has squares for; a damaged file could list far more.
const MOST_ITEMS: usize = 1000;
const MOVED: &str = "The save changed while saving.";

/// One item of the game's data (`data/kenshi_items.tsv`).
struct Known {
    /// `i` item, `w` weapon, `a` armour and clothes, `c` backpack, `x` crossbow, `l` robotic limb.
    sort: u8,
    sid: &'static str,
    name: &'static str,
    /// Squares it takes in a bag.
    size: (i32, i32),
    stack: i32,
    /// Uses, nutrition or bolts when full (1 for everything else).
    charges: f32,
    quality: f32,
    function: i32,
    material: &'static str,
    color: &'static str,
    /// `m` crafting material, `o` anything else that can be added, `-` neither.
    add: u8,
    /// A backpack's own squares, and how it stretches stacks: at least this many, times this.
    holds: Option<(i32, i32, i32, i32)>,
}

fn known() -> &'static [Known] {
    static ALL: OnceLock<Vec<Known>> = OnceLock::new();
    ALL.get_or_init(|| {
        let line = |l: &'static str| {
            let f: Vec<&str> = l.split('\t').collect();
            let holds: Vec<i32> = f.get(12)?.split('x').filter_map(|n| n.parse().ok()).collect();
            Some(Known {
                sort: *f[0].as_bytes().first()?,
                sid: f[1],
                name: f[2],
                size: (f[3].parse().ok()?, f[4].parse().ok()?),
                stack: f[5].parse().ok()?,
                charges: f[6].parse().ok()?,
                quality: f[7].parse().ok()?,
                function: f[8].parse().ok()?,
                material: f[9],
                color: f[10],
                add: *f[11].as_bytes().first()?,
                holds: <[i32; 4]>::try_from(holds).ok().map(|h| (h[0], h[1], h[2], h[3])),
            })
        };
        crate::packed_text!("fmt/data/kenshi_items.tsv").lines().filter_map(line).collect()
    })
}

fn find(sid: &str) -> Option<&'static Known> {
    static BY_ID: OnceLock<HashMap<&'static str, &'static Known>> = OnceLock::new();
    BY_ID.get_or_init(|| known().iter().map(|k| (k.sid, k)).collect()).get(sid).copied()
}

fn addable(name: &str) -> Option<&'static Known> {
    known().iter().find(|k| k.add != b'-' && k.name == name)
}

/// Everything that can be put into a backpack, by name.
fn new_names() -> Arc<Vec<String>> {
    static NAMES: OnceLock<Arc<Vec<String>>> = OnceLock::new();
    NAMES
        .get_or_init(|| {
            let mut all: Vec<&str> = known().iter().filter(|k| k.add != b'-').map(|k| k.name).collect();
            all.sort_unstable_by_key(|n| n.to_lowercase());
            Arc::new(std::iter::once(NOTHING).chain(all).map(String::from).collect())
        })
        .clone()
}

/// A weapon's grades: name, level, and the records of its material and maker.
const WEAPON_GRADES: &[(&str, i32, &str, &str)] = &[
    ("Rusted Junk", 5, "913-gamedata.base", UNKNOWN),
    ("Rusting Blade", 10, "914-gamedata.base", UNKNOWN),
    ("Mid-Grade Salvage", 15, "918-gamedata.base", ANCIENT),
    ("Old Refitted Blade", 20, "925-gamedata.base", ANCIENT),
    ("Refitted Blade", 25, "926-gamedata.base", ANCIENT),
    ("Catun No.1", 30, "1058-gamedata.base", CATUN),
    ("Catun No.2", 35, "1061-gamedata.base", CATUN),
    ("Catun No.3", 40, "1060-gamedata.base", CATUN),
    ("Mk I", 50, "1059-gamedata.base", SKELETON),
    ("Mk II", 55, "1067-gamedata.base", SKELETON),
    ("Mk III", 60, "930-gamedata.base", SKELETON),
    ("Edge Type 1", 70, "1068-gamedata.base", EDGE),
    ("Edge Type 2", 75, "1071-gamedata.base", EDGE),
    ("Edge Type 3", 80, "1069-gamedata.base", EDGE),
];
const UNKNOWN: &str = "912-gamedata.base";
const ANCIENT: &str = "917-gamedata.base";
const CATUN: &str = "1057-gamedata.base";
const SKELETON: &str = "927-gamedata.base";
const EDGE: &str = "1070-gamedata.base";
/// The maker of weapons forged in the player's own smithy; their grades are the same.
const HOMEMADE: &str = "PLAYER_WEAPONS";
/// Weapons the Edgewalkers don't make, so they stop at Mk III.
const NO_EDGE: &[&str] = &["98802-rebirth.mod", "56728-Dialogue.mod", "56729-Dialogue.mod"];

/// The grades of armour, clothes, crossbows and robotic limbs, by level.
const GRADES: &[(&str, i32)] = &[("Prototype", 5), ("Shoddy", 20), ("Standard", 40), ("High", 60), ("Specialist", 80), ("Masterwork", 95)];

fn weapon_grades(sid: &str) -> &'static [(&'static str, i32, &'static str, &'static str)] {
    let edge = if NO_EDGE.contains(&sid) { 3 } else { 0 };
    &WEAPON_GRADES[..WEAPON_GRADES.len() - edge]
}

/// The most of one item a stack holds in the pockets, or in a backpack that stretches stacks.
fn stack_in(k: &Known, bag: Option<&Known>) -> i32 {
    match bag.and_then(|b| b.holds) {
        Some((_, _, least, times)) if k.sort == b'i' => (k.stack * times).max(least),
        _ => k.stack,
    }
}

type Spot = (i32, i32, i32, i32);

/// Finds a free place for each of `new` (width, height) in a bag of `w` by `h` squares where
/// `taken` (column, row, width, height) is in use. `None` for what doesn't fit.
fn place((w, h): (i32, i32), taken: &[Spot], new: &[(i32, i32)]) -> Vec<Option<(i32, i32)>> {
    let mut taken = taken.to_vec();
    new.iter()
        .map(|&(nw, nh)| {
            let free = |x: i32, y: i32| taken.iter().all(|t| x + nw <= t.0 || t.0.saturating_add(t.2) <= x || y + nh <= t.1 || t.1.saturating_add(t.3) <= y);
            let at = (0..=h - nh).flat_map(|y| (0..=w - nw).map(move |x| (x, y))).find(|&(x, y)| free(x, y))?;
            taken.push((at.0, at.1, nw, nh));
            Some(at)
        })
        .collect()
}

/// The new items picked for a member (`/Members/<name>` of the view) that don't fit in the backpack.
pub fn left_over(member: &Value) -> Vec<&'static str> {
    let n = |v: &Value| v.as_i64().unwrap_or(0) as i32;
    let pack = &member["Backpack"];
    let stay = member["Bag"].as_object().into_iter().flat_map(Map::values).filter(|i| i["Place"] == "Backpack" && i["Take out"] != true);
    let taken: Vec<Spot> = stay.map(|i| (n(&i["Column"]), n(&i["Row"]), n(&i["Width"]), n(&i["Height"]))).collect();
    let new: Vec<&Known> = member["New items"].as_object().into_iter().flat_map(Map::values).filter_map(|v| addable(v.as_str()?)).collect();
    let sizes: Vec<_> = new.iter().map(|k| k.size).collect();
    let spots = place((n(&pack["Width"]), n(&pack["Height"])), &taken, &sizes);
    new.iter().zip(spots).filter(|(_, s)| s.is_none()).map(|(k, _)| k.name).collect()
}

/// The records one inventory lists.
fn contents<'a>(ids: &'a Ids, inv: &'a Rec) -> impl Iterator<Item = &'a Rec> {
    inv.instances.iter().take(MOST_ITEMS).filter_map(|(_, sid, _)| ids.get(sid.as_str()).copied().filter(|r| r.kind == ITEM))
}

/// The inventory inside a worn backpack.
fn inside<'a>(ids: &Ids<'a>, pack: &Rec) -> Option<&'a Rec> {
    let [(_, sid, _)] = pack.instances.as_slice() else { return None };
    ids.get(sid.as_str()).copied().filter(|r| r.kind == INVENTORY)
}

pub(super) fn show(b: &mut Builder, ids: &Ids, member: &str, own: &[&Rec]) {
    let Some(inv) = own.iter().find(|r| r.kind == INVENTORY) else { return };
    // Records are told apart by their ids, so a file whose ids can't be read as text is left alone.
    if ids.keys().any(|sid| sid.contains(char::REPLACEMENT_CHARACTER)) {
        return;
    }
    let mut n = 0;
    let mut row = |b: &mut Builder, r: &Rec, bag: Option<&Known>, place: &str| {
        n += 1;
        item(b, member, &n.to_string(), r, bag, place);
    };
    let worn: Vec<&Rec> = contents(ids, inv).collect();
    for r in &worn {
        row(b, r, None, if r.string("section") == Some("main") { "Inventory" } else { "Worn" });
    }
    for pack in worn.into_iter().filter(|r| r.string("section") == Some("backpack_attach")).take(1) {
        let (Some(inner), Some(k)) = (inside(ids, pack), pack.string("base data sid").and_then(find)) else { continue };
        let Some((w, h, ..)) = k.holds else { continue };
        let mut known = true;
        for r in contents(ids, inner) {
            known &= r.string("base data sid").is_some_and(|s| find(s).is_some());
            row(b, r, Some(k), "Backpack");
        }
        b.info(&["Members", member, "Backpack", "Name"], k.name);
        // Without the size of everything in it, there is no telling what room is left.
        if known {
            b.info(&["Members", member, "Backpack", "Width"], w);
            b.info(&["Members", member, "Backpack", "Height"], h);
            for i in 1..=NEW_ROWS {
                b.option_list(&["Members", member, "New items", &i.to_string()], new_names(), 0, format!("new {}", pack.sid));
            }
        }
    }
}

fn item(b: &mut Builder, member: &str, n: &str, r: &Rec, bag: Option<&Known>, place: &str) {
    let path = |k: &'static str| ["Members", member, "Bag", n, k];
    let sid = r.string("base data sid").unwrap_or_default();
    let int = |b: &Builder, k: &str| r.int(k).and_then(|at| super::i32_at(b.d, at)).unwrap_or(0);
    let k = find(sid);
    b.info(&path("Item"), k.map_or(sid, |k| k.name));
    b.info(&path("Place"), place);
    let have = int(b, "quantity");
    let most = k.map_or(1, |k| stack_in(k, bag)).max(have);
    match r.int("quantity").filter(|_| most > 1 && have > 0 && k.is_some_and(|k| k.sort == b'i' && k.name != "Money")) {
        Some(at) => {
            b.ranged(&path("Amount"), at, Kind::I32, 1, most.into());
            b.info(&path("Stack"), most);
        }
        None => b.info(&path("Amount"), have),
    }
    let Some(k) = k else { return };
    if k.add == b'm' {
        b.info(&path("Material"), true);
    }
    if place == "Backpack" {
        for (name, v) in [("Column", int(b, "inventory x")), ("Row", int(b, "inventory y")), ("Width", k.size.0), ("Height", k.size.1)] {
            b.info(&["Members", member, "Bag", n, name], v);
        }
    }
    let level = int(b, "level");
    match k.sort {
        b'w' => {
            let grades = weapon_grades(sid);
            let now = grades.iter().position(|g| (Some(g.2), level) == (r.string("material sid"), g.1) && [Some(g.3), Some(HOMEMADE)].contains(&r.string("company sid")));
            match now {
                Some(now) => b.option_at(&path("Grade"), grades.iter().map(|g| g.0.to_string()).collect(), now, format!("grade {}", r.sid)),
                None if level == 100 => b.info(&path("Grade"), "Meitou"),
                None => {}
            }
        }
        b'a' | b'x' | b'l' if GRADES.iter().any(|g| g.1 == level) => {
            let names: Vec<(String, u64)> = GRADES.iter().map(|g| (g.0.to_string(), g.1 as u64)).collect();
            if let Some(at) = r.int("level") {
                b.pick(&path("Grade"), at, Kind::I32, &names);
            }
        }
        b'i' if k.charges > 1.0 => {
            if let Some(at) = r.float("charges") {
                b.ranged(&path("Uses"), at, Kind::F32, 0, k.charges as i64);
                b.info(&path("Most uses"), k.charges);
            }
        }
        _ => {}
    }
    if place != "Worn" && r.instances.is_empty() {
        b.choose(&path("Take out"), format!("out {}", r.sid));
    }
}

/// An item as the game writes one that was just put in a bag.
fn new_record(id: i32, sid: &str, k: &Known, count: i32, (x, y): (i32, i32)) -> Vec<u8> {
    let mut o = vec![];
    let int = |o: &mut Vec<u8>, name: &str, v: i32| {
        put_str(o, name);
        o.extend(v.to_le_bytes());
    };
    let text = |o: &mut Vec<u8>, name: &str, v: &str| {
        put_str(o, name);
        put_str(o, v);
    };
    // The best grade a smith can make.
    let (level, material, company) = match k.sort {
        b'w' => weapon_grades(k.sid).last().map_or((0, "", ""), |g| (g.1, g.2, g.3)),
        b'a' | b'x' | b'l' => (GRADES[GRADES.len() - 1].1, k.material, ""),
        _ => (0, k.material, ""),
    };
    for v in [0, ITEM, id] {
        o.extend(v.to_le_bytes());
    }
    put_str(&mut o, "0");
    put_str(&mut o, sid);
    put_i32(&mut o, 0); // flags
    put_i32(&mut o, 2);
    for (name, v) in [("death", 0), ("in inventory", 1)] {
        put_str(&mut o, name);
        o.push(v);
    }
    put_i32(&mut o, 2);
    for (name, v) in [("charges", k.charges), ("quality", k.quality)] {
        put_str(&mut o, name);
        o.extend(v.to_le_bytes());
    }
    let ints = [("item function", k.function), ("inventory x", x), ("inventory y", y), ("level", level), ("quantity", count)];
    let owners = ["insideBuildingI", "insideBuildingCS", "insideBuildingC", "insideBuildingS", "ownedbyCS", "ownedbyS", "ownedbyI", "ownedbyC"];
    put_i32(&mut o, ints.len() + owners.len() + 2);
    ints.iter().for_each(|(name, v)| int(&mut o, name, *v));
    // Belongs to nobody and stands in no building (11 is the game's "none").
    owners.iter().for_each(|name| int(&mut o, name, 0));
    ["insideBuildingTYPE", "ownedbyTYPE"].iter().for_each(|name| int(&mut o, name, 11));
    put_i32(&mut o, 0); // 3D vectors
    put_i32(&mut o, 0); // 4D vectors
    let gear = matches!(k.sort, b'w' | b'a' | b'x' | b'l');
    put_i32(&mut o, 5 + usize::from(gear));
    if gear {
        text(&mut o, "uniform", "");
    }
    for (name, v) in [("color sid", k.color), ("material sid", material), ("company sid", company), ("section", "backpack_content"), ("base data sid", k.sid)] {
        text(&mut o, name, v);
    }
    for _ in 0..3 {
        put_i32(&mut o, 0); // files, references, instances
    }
    o
}

/// An inventory's list of what is in it. The game numbers it from 1 and keeps it in text order.
fn listed(items: &[&str]) -> Vec<u8> {
    let mut o = vec![];
    put_i32(&mut o, items.len());
    let mut rows: Vec<(String, &str)> = items.iter().enumerate().map(|(i, s)| ((i + 1).to_string(), *s)).collect();
    rows.sort();
    for (n, sid) in rows {
        put_str(&mut o, &n);
        put_str(&mut o, sid);
        // No position, not turned.
        for v in [0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0] {
            o.extend(v.to_le_bytes());
        }
        put_i32(&mut o, 0);
    }
    o
}

/// Writes the weapon grades, takes items out and puts new ones into the backpacks.
pub(super) fn finish(out: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let recs = platoon(out).ok_or(MOVED)?;
    let ids = by_id(&recs);
    let by_sid = |s: &str| ids.get(s).copied().ok_or(MOVED);
    let mut parts: Vec<(usize, usize, Vec<u8>)> = vec![];
    let mut gone: Vec<&str> = vec![];
    let mut graded: Vec<&str> = vec![];
    // What goes into each backpack, in the order it was picked.
    let mut add: Vec<(&str, Vec<&Known>)> = vec![];
    for (tag, pick) in chosen {
        let (what, sid) = tag.split_once(' ').ok_or(MOVED)?;
        match what {
            "out" if pick == "true" && !gone.contains(&sid) => gone.push(sid),
            "grade" if !graded.contains(&sid) => {
                graded.push(sid);
                let r = by_sid(sid)?;
                let base = r.string("base data sid").unwrap_or_default();
                let g = weapon_grades(base).iter().find(|g| g.0 == pick).ok_or("Pick a grade from the list.")?;
                let level = r.int("level").ok_or(MOVED)?;
                parts.push((level, level + 4, g.1.to_le_bytes().to_vec()));
                for (name, new) in [("material sid", g.2), ("company sid", g.3)] {
                    let (_, old, at) = r.strings.iter().find(|s| s.0 == name).ok_or(MOVED)?;
                    if old != HOMEMADE {
                        parts.push((*at, at + 4 + old.len(), super::text(new)));
                    }
                }
            }
            "new" if pick != NOTHING => {
                let k = addable(pick).ok_or("Pick an item from the list.")?;
                match add.iter_mut().find(|a| a.0 == sid) {
                    Some(a) => a.1.push(k),
                    None => add.push((sid, vec![k])),
                }
            }
            _ => {}
        }
    }
    // A graded item that is taken out goes with its record.
    let gone_at: Vec<(usize, usize)> = gone.iter().map(|s| by_sid(s).map(|r| (r.at, r.end))).collect::<Result<_, _>>()?;
    parts.retain(|p| !gone_at.iter().any(|g| g.0 <= p.0 && p.0 < g.1));
    parts.extend(gone_at.iter().map(|g| (g.0, g.1, vec![])));
    let mut last = super::i32_at(out, LAST_ID).ok_or(MOVED)?.max(recs.iter().map(|r| r.id).max().unwrap_or(0));
    let mut new = vec![];
    let mut made = 0;
    let packs: Vec<(&str, &Rec)> = recs.iter().filter(|r| r.kind == ITEM).filter_map(|r| Some((r.sid.as_str(), inside(&ids, r)?))).collect();
    for inv in recs.iter().filter(|r| r.kind == INVENTORY) {
        let mut items: Vec<&str> = inv.instances.iter().map(|i| i.1.as_str()).filter(|s| !gone.contains(s)).collect();
        let pack = packs.iter().find(|p| std::ptr::eq(p.1, inv)).map(|p| p.0);
        let picked = add.iter().find(|a| Some(a.0) == pack);
        let mut fresh: Vec<String> = vec![];
        if let Some((sid, picked)) = picked {
            let bag = find(by_sid(sid)?.string("base data sid").unwrap_or_default()).ok_or(MOVED)?;
            let (w, h, ..) = bag.holds.ok_or(MOVED)?;
            let mut taken = vec![];
            for r in contents(&ids, inv).filter(|r| !gone.contains(&r.sid.as_str())) {
                let size = r.string("base data sid").and_then(find).ok_or(MOVED)?.size;
                let at = |k: &str| r.int(k).and_then(|at| super::i32_at(out, at)).ok_or(MOVED);
                taken.push((at("inventory x")?, at("inventory y")?, size.0, size.1));
            }
            let sizes: Vec<_> = picked.iter().map(|k| k.size).collect();
            let suffix = sid.split_once('-').map_or("", |s| s.1);
            for (k, spot) in picked.iter().zip(place((w, h), &taken, &sizes)) {
                let spot = spot.ok_or_else(|| format!("There is no room left for {} in the backpack.", k.name))?;
                last = last.checked_add(1).ok_or(MOVED)?;
                let id = format!("{last}-{suffix}");
                if ids.contains_key(id.as_str()) {
                    return Err(MOVED.into());
                }
                new.extend(new_record(last, &id, k, stack_in(k, Some(bag)), spot));
                made += 1;
                fresh.push(id);
            }
        }
        if fresh.is_empty() && items.len() == inv.instances.len() {
            continue;
        }
        items.extend(fresh.iter().map(String::as_str));
        parts.push((inv.at, inv.at + 4, (items.len() as i32).to_le_bytes().to_vec()));
        parts.push((inv.instances_at, inv.end, listed(&items)));
    }
    let count = (recs.len() - gone.len() + made) as i32;
    parts.push((LAST_ID, LAST_ID + 4, last.to_le_bytes().to_vec()));
    parts.push((RECORDS, RECORDS + 4, count.to_le_bytes().to_vec()));
    out.extend(new);
    splice(out, parts);
    Ok(())
}

/// Does the squad read back hold what was edited? Items move to other rows when some are added
/// or taken out.
pub(super) fn agrees(now: &Value, back: &Value) -> bool {
    fn bag(m: &Value) -> Vec<String> {
        let mut all: Vec<String> = m["Bag"]
            .as_object()
            .into_iter()
            .flat_map(Map::values)
            .filter(|i| i["Take out"] != true)
            .map(|i| json!([i["Item"], i["Place"], i["Amount"], i["Grade"], i["Uses"]]).to_string())
            .collect();
        let pack = known().iter().find(|k| k.sort == b'c' && m["Backpack"]["Name"] == k.name);
        for k in m["New items"].as_object().into_iter().flat_map(Map::values).filter_map(|v| addable(v.as_str()?)) {
            let grade = match k.sort {
                b'w' => weapon_grades(k.sid).last().map(|g| g.0),
                b'a' | b'x' | b'l' => GRADES.last().map(|g| g.0),
                _ => None,
            };
            let uses = if k.sort == b'i' && k.charges > 1.0 { crate::tree::round_f32(json!(k.charges)) } else { Value::Null };
            all.push(json!([k.name, "Backpack", stack_in(k, pack), grade, uses]).to_string());
        }
        all.sort();
        all
    }
    let (Some(a), Some(b)) = (now["Members"].as_object(), back["Members"].as_object()) else { return false };
    now["Squad"] == back["Squad"]
        && a.len() == b.len()
        && a.iter().all(|(name, m)| {
            let Some((m, n)) = m.as_object().zip(b.get(name).and_then(Value::as_object)) else { return false };
            let same = |k: &String| ["Bag", "New items"].contains(&k.as_str()) || m.get(k) == n.get(k);
            m.keys().chain(n.keys()).all(same) && bag(&a[name]) == bag(&b[name])
        })
}
