//! Heroes of Might and Magic III saves (`.GM1` single scenario, `.CGM` campaign, `.GM2` hotseat;
//! Shadow of Death / Armageddon's Blade and Horn of the Abyss). The game writes a gzip stream
//! whose checksum is wrong, which the container layer reads anyway and writes back correctly.
//! Inside, the save is a long dump with no index, so the player records (resources), the hero
//! records and their armies are found by their shape, as the MIT-licensed h3sed does, and
//! values are edited in place and the length never changes. Only the backpack is moved around:
//! the game keeps it without gaps, with the number of artifacts in it at byte 4 of the hero record.

use super::fields::{Builder, Checksum, Choices, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::{Rules, TreeDoc};
use serde_json::Value;

pub const KIND: &str = "Heroes of Might and Magic III save";

include!("heroes3_data.rs");

const COLOURS: [&str; 8] = ["Red", "Blue", "Tan", "Green", "Orange", "Purple", "Teal", "Pink"];
const SKILLS: [&str; 30] = [
    "Pathfinding", "Archery", "Logistics", "Scouting", "Diplomacy", "Navigation", "Leadership", "Wisdom", "Mysticism", "Luck",
    "Ballistics", "Eagle Eye", "Necromancy", "Estates", "Fire Magic", "Air Magic", "Water Magic", "Earth Magic", "Scholar",
    "Tactics", "Artillery", "Learning", "Offense", "Armorer", "Intelligence", "Sorcery", "Resistance", "First Aid",
    "Interference", "Runes",
];

/// The game's gzip streams carry a wrong checksum; read them anyway when the length field is
/// right and the content is a Heroes III save (it is written back with a correct checksum).
pub fn gunzip_lax(d: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    if d.len() < 30 || d[..3] != [0x1F, 0x8B, 8] || d[3] != 0 {
        return None;
    }
    let mut out = Vec::new();
    let mut dec = flate2::bufread::DeflateDecoder::new(&d[10..]);
    dec.read_to_end(&mut out).ok()?;
    let rest = dec.into_inner();
    (rest.len() == 8 && rest[4..] == (out.len() as u32).to_le_bytes() && out.starts_with(b"H3SV")).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 20_000 && d.starts_with(b"H3SV") && matches!(d[4], b'G' | b'C')
}

/// Horn of the Abyss writes major version 44 and up; 1.8.0 (minor 10) added the Runes skill.
fn is_hota(d: &[u8]) -> bool {
    d[8] >= 44
}

struct Layout {
    /// Bytes from the start of a hero record to its end.
    len: usize,
    skills: usize,
    /// Where a hero record keeps the order the skills are shown in.
    skill_order: usize,
    faction_len: usize,
    /// Bytes from the start of a town record to the next, without the name.
    town_len: usize,
}

const HOTA: Layout = Layout { len: 1122, skills: 30, skill_order: 1092, faction_len: 149, town_len: 567 };
const SOD: Layout = Layout { len: 1056, skills: 28, skill_order: 210, faction_len: 145, town_len: 382 };
const NONE: [u8; 4] = [255; 4];
/// Places in a hero record: number of artifacts in the backpack, number of skills, skill levels, spells in the book, spells that can be
/// cast, what is worn, and the backpack.
const BACKPACK_COUNT: usize = 4;
const SKILL_COUNT: usize = 43;
const SKILL_LEVEL: usize = 182;
const BOOK: usize = 242;
const CASTABLE: usize = 312;
const WORN: std::ops::Range<usize> = 382..534;
const BACKPACK: usize = 534;
const BACKPACK_SLOTS: usize = 64;
/// Worn artifacts that let a hero cast spells that aren't in the book: the four tomes and the
/// Spellbinder's Hat.
const SPELL_ARTIFACTS: [u32; 5] = [86, 87, 88, 89, 124];

fn layout(d: &[u8]) -> Option<Layout> {
    if is_hota(d) {
        (d[12] >= 10).then_some(HOTA)
    } else {
        (42..=43).contains(&d[8]).then_some(SOD)
    }
}

/// Does a hero record start at `s`? The checks mirror the shape of the record, so that only
/// the real ones match.
fn hero_at(d: &[u8], s: usize, lay: &Layout, hota: bool) -> bool {
    let Some(r) = d.get(s..s + lay.len) else { return false };
    if r[0] > 7 && r[0] != 255 {
        return false;
    }
    if r[43] > 0x1C || r[44] != 0 || r[45] != 0 || r[46] != 0 {
        return false;
    }
    if r[169] <= 0x20 || r[181] != 0 {
        return false;
    }
    if r[182..182 + lay.skills].iter().any(|&b| b > 3) {
        return false;
    }
    if !hota && r[210..238].iter().any(|&b| b > 0x1C) {
        return false;
    }
    if r[242..382].iter().any(|&b| b > 1) {
        return false;
    }
    let eq = &r[382..534];
    if eq.iter().all(|&b| b == 0) || eq.chunks(8).all(|c| c[..4] == [0, 0, 0, 0] && c[4..] == [255; 4]) {
        return false;
    }
    for c in eq.chunks(8) {
        let blank = c[..4] == [255; 4];
        let item = c[1..4] == [0, 0, 0];
        if !(blank || item && (c[4..] == [0; 4] || c[4..] == [255; 4] || c[6..] == [0, 0])) {
            return false;
        }
    }
    for c in r[534..1046].chunks(4) {
        if !(c == [255; 4] || c[1..] == [0, 0, 0]) {
            return false;
        }
    }
    if hota {
        r[1092..1122].iter().all(|&b| b <= 0x1C)
    } else {
        r[1047..1053].iter().all(|&b| b <= 1) && r[1053] <= 2 && r[1054] <= 1 && r[1055] <= 5
    }
}

fn is_town(d: &[u8], p: usize, lay: &Layout) -> bool {
    let Some(t) = d.get(p..p + 90) else { return false };
    if !(t[0] <= 7 || t[0] == 255) || t[3] > if is_hota(d) { 11 } else { 8 } || t[4] > 252 || t[5] > 252 || t[6] > 1 {
        return false;
    }
    let _ = lay;
    let names = &t[9..37];
    if names.chunks(4).any(|c| c[1..].iter().any(|&x| x != 0 && x != 255 && x != b',')) {
        return false;
    }
    let blank_ids = names.iter().all(|&b| b == 255);
    let blank_counts = t[37..65].iter().all(|&b| b == 0 || b == 255);
    if blank_ids != blank_counts {
        return false;
    }
    let nl = t[69] as usize;
    if t[69] == 0 || t[70] != 0 || nl > 14 {
        return false;
    }
    let Some(name) = d.get(p + 71..p + 71 + nl) else { return false };
    name[0] > 0x20 && name[0] != 255 && name.iter().all(|&b| b >= 0x20 && b != 255)
}

fn faction_ok(d: &[u8], b: usize, len: usize, heroes: usize) -> bool {
    let Some(r) = d.get(b..b + len) else { return false };
    let at = |i: usize| i < r.len();
    if !at(140) || (0..6).any(|i| r[99 + 4 * i] != 0) || r[140] > 1 {
        return false;
    }
    let mut seen = false;
    for &x in &r[1..9] {
        if x == 255 {
            seen = true;
        } else if seen || x as usize >= heroes.max(1) {
            return false;
        }
    }
    r[9..11].iter().all(|&x| x == 255 || (x as usize) < heroes.max(1))
}

fn creature_options(d: &[u8]) -> Vec<(String, u64)> {
    let extra: &[(u32, &str)] = if is_hota(d) { HOTA_CREATURES } else { &[] };
    options(CREATURES.iter().chain(extra))
}

/// "Nothing" and the given things.
fn options<'a>(things: impl Iterator<Item = &'a (u32, &'a str)>) -> Vec<(String, u64)> {
    std::iter::once(&(u32::MAX, "Nothing")).chain(things).map(|(i, n)| (n.to_string(), u64::from(*i))).collect()
}

fn artifact_options(d: &[u8]) -> Vec<(String, u64)> {
    let extra: &[(u32, &str)] = if is_hota(d) { HOTA_ARTIFACTS } else { &[] };
    // Armageddon's Blade doesn't have the combined artifacts yet.
    let early = d[8] == 42 && d[12] == 1;
    let mut list = options(ARTIFACTS.iter().chain(extra).filter(|a| !early || a.0 <= 128));
    list[1..].sort();
    list
}

/// Where a hero record keeps the ballista, ammo cart, first aid tent and spell book.
const MACHINES: [usize; 4] = [486, 494, 502, 518];

/// What stands in the places for war machines and the spell book: label, place, choices.
fn machines(hota: bool) -> [(&'static str, usize, Vec<(String, u64)>); 4] {
    let cannon: &[(u32, &str)] = if hota { &[(146, "Cannon")] } else { &[] };
    [
        ("Spell book", MACHINES[3], options([(0, "Spell book")].iter())),
        ("Ballista", MACHINES[0], options([(4, "Ballista")].iter().chain(cannon))),
        ("Ammo cart", MACHINES[1], options([(5, "Ammo cart")].iter())),
        ("First aid tent", MACHINES[2], options([(6, "First aid tent")].iter())),
    ]
}

fn put_army(bl: &mut Builder, group: &str, owner: &str, ids: usize, counts: usize, creatures: &Choices) {
    for slot in 0..7 {
        // `army` keeps these two in step, so a slot where they already disagree is left alone.
        if (bl.d[ids + 4 * slot..][..4] == NONE) != (bl.d[counts + 4 * slot..][..4] == [0; 4]) {
            continue;
        }
        let row = format!("{owner} / slot {}", slot + 1);
        if bl.pick_from(&[group, &row, "Creature"], ids + 4 * slot, Kind::U32, creatures).is_some() {
            bl.ranged(&[group, &row, "Count"], counts + 4 * slot, Kind::U32, 0, OPEN);
        }
    }
}

/// The hero records, one after another (a biography may sit in front of each).
fn find_heroes(d: &[u8], lay: &Layout) -> Vec<usize> {
    let mut heroes: Vec<usize> = Vec::new();
    let mut pos = 30_000usize;
    while pos + lay.len <= d.len() {
        if hero_at(d, pos, lay, is_hota(d)) {
            heroes.push(pos);
            pos += lay.len;
        } else {
            pos += 1;
            // Once the heroes section is reached the next record starts soon after the last.
            if !heroes.is_empty() && pos > heroes.last().unwrap() + lay.len + 5000 {
                break;
            }
        }
    }
    heroes
}

/// The player records, which sit right in front of the first town.
fn find_players(d: &[u8], lay: &Layout, first_hero: usize) -> Option<usize> {
    let b = lay.faction_len;
    let from = first_hero.saturating_sub(48 * 600 + 5000).max(30_000);
    (from..first_hero).filter(|&p| is_town(d, p, lay)).filter_map(|p| p.checked_sub(8 * b)).find(|q| (0..8).all(|k| faction_ok(d, q + k * b, b, 250)))
}

/// Every town, starting with the one behind the player records.
fn find_towns(d: &[u8], lay: &Layout, first_hero: usize) -> Vec<usize> {
    let next = |p: &usize| Some(p + lay.town_len + d[p + 69] as usize).filter(|&n| n < first_hero && is_town(d, n, lay));
    std::iter::successors(find_players(d, lay, first_hero).map(|q| q + 8 * lay.faction_len), next).collect()
}

fn id_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}

/// Brings what goes with the changed values in line.
fn follow(out: &mut Vec<u8>, before: &[u8]) {
    let Some(lay) = layout(before) else { return };
    let heroes = find_heroes(before, &lay);
    let Some(&first) = heroes.first() else { return };
    for &s in &heroes {
        if out[s..s + lay.len] == before[s..s + lay.len] {
            continue;
        }
        army(out, before, s + 113, s + 141);
        for i in 0..lay.skills {
            let (had, has) = (before[s + SKILL_LEVEL + i] > 0, out[s + SKILL_LEVEL + i] > 0);
            let order = s + lay.skill_order;
            if has && !had {
                out[s + SKILL_COUNT] += 1;
                out[order + i] = out[s + SKILL_COUNT];
            } else if had && !has {
                let gone = std::mem::take(&mut out[order + i]);
                out[s + SKILL_COUNT] = out[s + SKILL_COUNT].saturating_sub(1);
                out[order..order + lay.skills].iter_mut().filter(|o| **o > gone).for_each(|o| *o -= 1);
            }
        }
        let helped = WORN.step_by(8).any(|w| SPELL_ARTIFACTS.contains(&id_at(before, s + w)));
        for i in 0..SPELLS.len() {
            let has = out[s + BOOK + i];
            if has != before[s + BOOK + i] && (has == 1 || !helped) {
                out[s + CASTABLE + i] = has;
            }
        }
        for at in (0..BACKPACK_SLOTS).map(|i| BACKPACK + i * 8).chain(MACHINES).map(|at| s + at) {
            if out[at..at + 4] != before[at..at + 4] {
                let rest = if out[at..at + 4] == NONE { [0; 4] } else { NONE };
                out[at + 4..at + 8].copy_from_slice(&rest);
            }
        }
    }
    // Every hero, as the screen is compared with all backpacks closed up (see `whole`).
    if out.as_slice() != before {
        heroes.iter().for_each(|&s| backpack(out, s));
    }
    for p in find_towns(before, &lay, first) {
        army(out, before, p + 9, p + 37);
    }
}

/// Moves what a backpack holds to its first slots and counts it.
fn backpack(out: &mut [u8], hero: usize) {
    let all = hero + BACKPACK..hero + BACKPACK + BACKPACK_SLOTS * 8;
    let filled: Vec<u8> = out[all.clone()].chunks(8).filter(|slot| slot[..4] != NONE).flatten().copied().collect();
    let (front, rest) = out[all].split_at_mut(filled.len());
    front.copy_from_slice(&filled);
    for slot in rest.chunks_mut(8).filter(|slot| slot[..4] != NONE) {
        slot[..4].copy_from_slice(&NONE);
        slot[4..].fill(0);
    }
    out[hero + BACKPACK_COUNT] = (filled.len() / 8) as u8;
}

/// A place with a creature holds at least one of them, and one without holds none.
fn army(out: &mut [u8], before: &[u8], ids: usize, counts: usize) {
    for (id, count) in (0..7).map(|i| (ids + i * 4, counts + i * 4)) {
        if out[id..id + 4] == before[id..id + 4] && out[count..count + 4] == before[count..count + 4] {
            continue;
        }
        if out[id..id + 4] == NONE {
            out[count..count + 4].fill(0);
        } else if out[count..count + 4] == [0; 4] {
            out[count] = 1;
        }
    }
}

/// The view with `army` and `backpack` applied to it.
fn whole(view: &Value) -> Value {
    let mut view = view.clone();
    for slots in view.get_mut("Backpack").and_then(Value::as_object_mut).into_iter().flat_map(|m| m.values_mut()).filter_map(Value::as_object_mut) {
        // Slots are named by number, which is not the order the names sort in.
        let names: Vec<String> = (1..=BACKPACK_SLOTS).map(|i| i.to_string()).filter(|n| slots.contains_key(n)).collect();
        let mut filled = names.iter().filter_map(|n| slots.get(n)).filter(|v| **v != "Nothing").cloned().collect::<Vec<_>>().into_iter();
        for n in &names {
            slots.insert(n.clone(), filled.next().unwrap_or_else(|| "Nothing".into()));
        }
    }
    for group in ["Army", "Garrison"] {
        for row in view.get_mut(group).and_then(Value::as_object_mut).into_iter().flat_map(|m| m.values_mut()) {
            let empty = row["Creature"] == "Nothing";
            if let Some(count) = row.get_mut("Count") {
                if empty || *count == 0 {
                    *count = i32::from(!empty).into();
                }
            }
        }
    }
    view
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Heroes III save").into());
    }
    let lay = layout(d).ok_or(problem!(Version, "this Heroes III version isn't supported (Shadow of Death, Armageddon's Blade and Horn of the Abyss 1.8 or newer are)"))?;
    let hota = is_hota(d);
    let heroes = find_heroes(d, &lay);
    if heroes.is_empty() {
        return Err(problem!(NoPlayer, "no heroes found in this save").into());
    }
    let first_hero = heroes[0];
    let b = lay.faction_len;
    let factions_at = find_players(d, &lay, first_hero);
    let mut bl = Builder::new(d);
    // The record length differs between versions: the resources are at the same place.
    if let Some(q) = factions_at {
        let resources: [(&str, usize, i64); 7] = [
            ("Gold", 120, 4_000_000_000),
            ("Wood", 96, 16_777_215),
            ("Ore", 104, 16_777_215),
            ("Mercury", 100, 16_777_215),
            ("Sulfur", 108, 16_777_215),
            ("Crystal", 112, 16_777_215),
            ("Gems", 116, 16_777_215),
        ];
        for (k, colour) in COLOURS.iter().enumerate() {
            let at = q + k * b;
            let any = resources.iter().any(|(_, o, _)| d[at + o..at + o + 4] != [0, 0, 0, 0]) || d[at + 1] != 255;
            if !any {
                continue;
            }
            for (label, o, hi) in resources {
                bl.ranged(&["Players", colour, label], at + o, Kind::U32, 0, hi);
            }
        }
    }
    let creatures = Choices::new(&creature_options(d));
    let artifacts = Choices::new(&artifact_options(d));
    let levels = ["None", tx("Basic skill"), tx("Advanced skill"), tx("Expert skill")].iter().zip(0..).map(|(n, v)| (n.to_string(), v)).collect::<Vec<_>>();
    let machines = machines(hota);
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for &s in &heroes {
        let raw = &d[s + 169..s + 181];
        let end = raw.iter().position(|&c| c == 0).unwrap_or(12);
        let name: String = raw[..end].iter().map(|&c| if c < 128 { c as char } else { '?' }).collect();
        let owner = match d[s] {
            0..=7 => COLOURS[d[s] as usize],
            _ => "not hired",
        };
        let count = seen.entry(format!("{name} {owner}")).or_insert(0);
        *count += 1;
        let key = if *count > 1 { format!("{name} [{owner}] #{count}") } else { format!("{name} [{owner}]") };
        let key = key.as_str();
        // Horn of the Abyss stops a level earlier.
        bl.ranged(&["Heroes", key, "Level"], s + 49, Kind::U8, 1, if hota { 74 } else { 75 });
        bl.ranged(&["Heroes", key, "Experience"], s + 39, Kind::U32, 0, 4_000_000_000);
        bl.ranged(&["Heroes", key, "Attack"], s + 238, Kind::U8, 0, 99);
        bl.ranged(&["Heroes", key, "Defense"], s + 239, Kind::U8, 0, 99);
        bl.ranged(&["Heroes", key, "Spell power"], s + 240, Kind::U8, 1, 99);
        bl.ranged(&["Heroes", key, "Knowledge"], s + 241, Kind::U8, 1, 99);
        bl.ranged(&["Heroes", key, "Spell points"], s + 47, Kind::U16, 0, 65_535);
        bl.ranged(&["Heroes", key, "Movement left"], s + 35, Kind::U32, 0, OPEN);
        // The game works the full movement out again at the start of every day (slowest creature,
        // Logistics, artifacts), so it is shown and only today's points can be changed.
        if s + 35 <= d.len() {
            bl.info(&["Heroes", key, "Movement (full)"], id_at(d, s + 31));
        }
        // Only the heroes in play are worth listing in full: the unhired ones are the pool.
        if d[s] > 7 {
            continue;
        }
        put_army(&mut bl, "Army", key, s + 113, s + 141, &creatures);
        for (label, at, options) in &machines {
            bl.pick(&["Heroes", key, label], s + at, Kind::U32, options);
        }
        for (i, skill) in SKILLS.iter().enumerate().take(lay.skills) {
            bl.pick(&["Skills", key, skill], s + SKILL_LEVEL + i, Kind::U8, &levels);
        }
        for (i, spell) in SPELLS {
            bl.tick(&["Spells", key, spell], s + BOOK + i, Kind::U8, 0);
        }
        for i in 0..BACKPACK_SLOTS {
            let at = s + BACKPACK + i * 8;
            let slot = (i + 1).to_string();
            if bl.pick_from(&["Backpack", key, &slot], at, Kind::U32, &artifacts).is_none() {
                let name = [(1, "Spell Scroll"), (2, "The Grail")].iter().find(|a| a.0 == id_at(d, at)).map_or_else(|| format!("Artifact {}", id_at(d, at)), |a| a.1.to_string());
                bl.info(&["Backpack", key, &slot], name);
            }
        }
    }
    for p in find_towns(d, &lay, first_hero).into_iter().filter(|&p| d[p] <= 7) {
        let name = String::from_utf8_lossy(&d[p + 71..p + 71 + d[p + 69] as usize]);
        let key = format!("{name} [{}]", COLOURS[d[p] as usize]);
        let count = seen.entry(format!("town {key}")).or_insert(0);
        *count += 1;
        let key = if *count > 1 { format!("{key} #{count}") } else { key };
        put_army(&mut bl, "Garrison", &key, p + 9, p + 37, &creatures);
    }
    bl.becomes(whole);
    let mut doc = bl.finish(KIND, Checksum::Against(follow));
    doc.rule(std::sync::Arc::new(Whole));
    Ok(doc.with_note(tx("Close the game first. Level and experience are separate numbers in the save: change them together. Heroes 'not hired' are the unused pool.")))
}

/// A hero has room for eight skills, and a creature always has a count.
#[derive(Debug)]
struct Whole;

impl Rules for Whole {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let Some((slot, part)) = ptr.rsplit_once('/').filter(|_| ptr.starts_with("/Army/") || ptr.starts_with("/Garrison/")) else { return vec![] };
        let (creature, count) = (format!("{slot}/Creature"), format!("{slot}/Count"));
        let empty = view.pointer(&creature).is_some_and(|c| c == "Nothing");
        let none = view.pointer(&count).is_some_and(|n| *n == 0);
        match part {
            "Count" if none && !empty => vec![(creature, "Nothing".into())],
            "Creature" if empty && !none => vec![(count, 0.into())],
            "Creature" if none && !empty => vec![(count, 1.into())],
            _ => vec![],
        }
    }
    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        if let Some(slot) = ptr.strip_suffix("/Count") {
            if *v != 0 && view.pointer(&format!("{slot}/Creature")).is_some_and(|c| c == "Nothing") {
                return Err(tx("Choose a creature for this slot first").into());
            }
        }
        let hero = ptr.strip_prefix("/Skills/").and_then(|_| ptr.rsplit_once('/')).and_then(|(hero, _)| view.pointer(hero)?.as_object());
        let known = |v: &&Value| **v != "None";
        if hero.is_some_and(|h| h.values().filter(known).count() >= 8) && known(&v) && view.pointer(ptr).is_some_and(|now| !known(&now)) {
            return Err(tx("This hero already has eight skills").into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A save shaped like the game's: header, eight player records in front of a town, then hero
    /// records (the shapes are all the reader goes by).
    fn fake(hota: bool) -> Vec<u8> {
        let lay = if hota { HOTA } else { SOD };
        let mut d = vec![0u8; 40_000];
        d[..5].copy_from_slice(b"H3SVG");
        d[8] = if hota { 44 } else { 42 };
        d[12] = if hota { 11 } else { 2 };
        // Eight player records; players 0 and 1 are in play.
        let q = 40_000;
        for k in 0..8 {
            let mut r = vec![0u8; lay.faction_len];
            r[1..9].fill(255);
            r[9..11].fill(255);
            if k < 2 {
                r[1] = k as u8;
                r[96..100].copy_from_slice(&(10 + k as u32).to_le_bytes());
                r[120..124].copy_from_slice(&(10_000u32 * (k as u32 + 1)).to_le_bytes());
            }
            d.extend_from_slice(&r);
        }
        // One town.
        let mut t = vec![0u8; 400];
        t[0] = 0;
        t[3] = 1;
        t[4] = 20;
        t[5] = 21;
        t[9..37].fill(255);
        t[69] = 4;
        t[71..75].copy_from_slice(b"Town");
        d.extend_from_slice(&t);
        d.extend_from_slice(&[0u8; 30]);
        // Two heroes.
        for (i, name) in ["Orrin", "Valeska"].iter().enumerate() {
            let mut h = vec![0u8; lay.len];
            h[0] = i as u8;
            h[31..35].copy_from_slice(&1500u32.to_le_bytes());
            h[35..39].copy_from_slice(&1000u32.to_le_bytes());
            h[39..43].copy_from_slice(&5000u32.to_le_bytes());
            h[43] = 1;
            h[47..49].copy_from_slice(&30u16.to_le_bytes());
            h[49] = 5;
            h[113..117].copy_from_slice(&0u32.to_le_bytes());
            h[117..145].fill(255);
            h[141..145].copy_from_slice(&20u32.to_le_bytes());
            h[145..169].fill(0);
            h[169..169 + name.len()].copy_from_slice(name.as_bytes());
            h[182 + 7] = 2; // Wisdom, advanced
            if !hota {
                h[210] = 8;
            }
            h[238..242].copy_from_slice(&[4, 3, 2, 1]);
            for e in 0..19 {
                let at = 382 + e * 8;
                h[at..at + 4].fill(255);
            }
            for e in 0..64 {
                let at = 534 + e * 8;
                h[at..at + 8].fill(255);
            }
            if hota {
                h[1092..1122].fill(0);
            }
            d.extend_from_slice(&h);
            d.extend_from_slice(&[0u8; 8]);
        }
        let _ = q;
        d
    }

    #[test]
    fn reads_and_edits_heroes_and_players() {
        for hota in [false, true] {
            let d = fake(hota);
            let mut t = parse(&d).unwrap_or_else(|e| panic!("hota {hota}: {e}"));
            assert_eq!(t.view.pointer("/Players/Red/Gold").unwrap(), 10_000, "hota {hota}");
            assert_eq!(t.view.pointer("/Players/Blue/Gold").unwrap(), 20_000);
            assert!(t.view.pointer("/Players/Tan").is_none());
            assert_eq!(t.view.pointer("/Heroes/Orrin [Red]/Attack").unwrap(), 4);
            assert_eq!(t.view.pointer("/Heroes/Valeska [Blue]/Knowledge").unwrap(), 1);
            assert_eq!(t.view.pointer("/Heroes/Orrin [Red]/Experience").unwrap(), 5000);
            assert_eq!(t.view.pointer("/Army/Orrin [Red] ~1 slot 1/Count").unwrap(), 20);
            assert_eq!(t.view.pointer("/Army/Orrin [Red] ~1 slot 1/Creature").unwrap(), "Pikeman");
            assert_eq!(t.view.pointer("/Skills/Orrin [Red]/Wisdom").unwrap(), "Advanced skill");
            t.set("/Players/Red/Gold", 777_777.into()).unwrap();
            t.set("/Heroes/Orrin [Red]/Attack", 50.into()).unwrap();
            assert_eq!(t.set("/Heroes/Orrin [Red]/Level", 75.into()).is_err(), hota);
            t.set("/Army/Orrin [Red] ~1 slot 1/Count", 500.into()).unwrap();
            let out = t.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let t2 = parse(&out).unwrap();
            assert_eq!(t2.view.pointer("/Players/Red/Gold").unwrap(), 777_777);
            assert_eq!(t2.view.pointer("/Heroes/Orrin [Red]/Attack").unwrap(), 50);
            assert_eq!(t2.view.pointer("/Army/Orrin [Red] ~1 slot 1/Count").unwrap(), 500);
            assert_eq!(t2.view.pointer("/Players/Blue/Gold").unwrap(), 20_000);
        }
    }

    #[test]
    fn gzip_with_a_wrong_checksum_is_read_and_written_back_right() {
        use flate2::{write::DeflateEncoder, Compression};
        use std::io::Write;
        let d = fake(false);
        let mut e = DeflateEncoder::new(Vec::new(), Compression::default());
        e.write_all(&d).unwrap();
        let mut file = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0x0B];
        file.extend(e.finish().unwrap());
        file.extend_from_slice(&[1, 2, 3, 4]);
        file.extend_from_slice(&(d.len() as u32).to_le_bytes());
        let dec = crate::formats::decode(&file);
        assert_eq!(dec.layers, vec![crate::formats::Layer::Gzip]);
        let again = crate::formats::encode(&dec.layers, &dec.content).unwrap();
        assert_eq!(crate::formats::decode(&again).layers, vec![crate::formats::Layer::Gzip]);
        assert!(matches!(dec.content, crate::formats::Content::Tree(ref t) if t.kind_name == KIND));
    }

    /// `HEROES3_SAMPLES` files: open through the whole pipeline, change a value, save, reopen.
    #[test]
    #[ignore]
    fn real_samples() {
        let Ok(list) = std::env::var("HEROES3_SAMPLES") else { return };
        for f in list.split('|') {
            let raw = std::fs::read(f).unwrap();
            let mut d = crate::formats::decode(&raw);
            let crate::formats::Content::Tree(t) = &mut d.content else {
                println!("{f}: not a tree");
                continue;
            };
            let heroes = t.view.pointer("/Heroes").and_then(|h| h.as_object()).map_or(0, |o| o.len());
            let players = t.view.pointer("/Players").cloned();
            let n = |k: &str| t.view.pointer(k).and_then(|h| h.as_object()).map_or(0, |o| o.len());
            println!("{f}: {heroes} heroes, {} army rows, {} skill rows, players {players:?}", n("/Army"), n("/Skills"));
            let hired = t.view.pointer("/Heroes").and_then(|h| h.as_object()).and_then(|o| o.iter().find(|(k, _)| !k.contains("not hired")));
            println!("  hired: {hired:?}");
            if let Some(first) = t.view.pointer("/Heroes").and_then(|h| h.as_object()).and_then(|o| o.keys().next().cloned()) {
                println!("  first hero {first}: {}", t.view.pointer(&format!("/Heroes/{first}")).unwrap());
                let p = format!("/Heroes/{first}/Attack");
                t.set(&p, 77.into()).unwrap();
                let out = crate::formats::encode(&d.layers, &d.content).unwrap();
                let d2 = crate::formats::decode(&out);
                let crate::formats::Content::Tree(t2) = &d2.content else { panic!("{f}: reopened as hex") };
                assert_eq!(t2.view.pointer(&p).unwrap(), 77);
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("fake", &fake(false), 30);
    }

    #[test]
    fn the_backpack_is_counted_and_keeps_no_gaps() {
        for hota in [false, true] {
            let d = fake(hota);
            let lay = if hota { HOTA } else { SOD };
            let s = find_heroes(&d, &lay)[0];
            let slot = |n: u32| format!("/Backpack/Orrin [Red]/{n}");
            let mut t = parse(&d).unwrap();
            let names = t.choices(&slot(1)).unwrap();
            let (first, second) = (names[1].clone(), names[2].clone());
            t.set(&slot(3), first.clone().into()).unwrap();
            t.set(&slot(9), second.clone().into()).unwrap();
            let out = t.to_bytes().unwrap();
            assert_eq!(out[s + BACKPACK_COUNT], 2, "hota {hota}");
            let mut again = parse(&out).unwrap();
            assert!(t.agrees_with(&again));
            assert_eq!(again.view.pointer(&slot(1)).unwrap(), first.as_str());
            assert_eq!(again.view.pointer(&slot(2)).unwrap(), second.as_str());
            assert_eq!(again.view.pointer(&slot(3)).unwrap(), "Nothing");
            again.set(&slot(1), "Nothing".into()).unwrap();
            let out = again.to_bytes().unwrap();
            assert_eq!(out[s + BACKPACK_COUNT], 1);
            assert_eq!(parse(&out).unwrap().view.pointer(&slot(1)).unwrap(), second.as_str());
        }
    }

    #[test]
    fn a_ninth_skill_is_refused() {
        let mut skills: serde_json::Map<String, Value> = SKILLS.iter().take(8).map(|s| (s.to_string(), "Basic skill".into())).collect();
        skills.insert("Ninth".into(), "None".into());
        let view = serde_json::json!({"Skills": {"Orrin": skills}});
        assert!(Whole.check("/Skills/Orrin/Ninth", &"Basic skill".into(), &view).is_err());
        assert!(Whole.check(&format!("/Skills/Orrin/{}", SKILLS[0]), &"Expert skill".into(), &view).is_ok());
    }

    #[test]
    fn a_creature_and_its_count_go_together() {
        let view = |creature: &str, count: i64| serde_json::json!({"Army": {"Orrin": {"Creature": creature, "Count": count}}});
        let (creature, count) = ("/Army/Orrin/Creature", "/Army/Orrin/Count");
        assert_eq!(Whole.derived(count, &view("Pikeman", 0)), [(creature.to_string(), "Nothing".into())]);
        assert_eq!(Whole.derived(creature, &view("Nothing", 5)), [(count.to_string(), 0.into())]);
        assert_eq!(Whole.derived(creature, &view("Pikeman", 0)), [(count.to_string(), 1.into())]);
        assert!(Whole.check(count, &5.into(), &view("Nothing", 0)).is_err());
    }
}
