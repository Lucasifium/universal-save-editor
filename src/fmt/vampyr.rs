//! Vampyr saves (`GameSave_Slot<n>.sav`).
//!
//! `GEVASEND`, versions and the engine's name, then the unpacked size and one zlib stream. The
//! unpacked data starts with a class name, `_RYPMAV_` and a version, and goes on as Unreal
//! property tags. `LevelsData` holds every level that has been loaded: its package name, the
//! names of its objects (`ObjectsCache`) and their properties (`ObjectsData`, byte arrays that
//! hold `[u32 object][u32 1][u32 size][properties]`; the first mention of an object holds its
//! properties, wherever that is, and later ones are `[u32 object][u32 0]`).
//!
//! The player is in the level that never unloads ("persistent"), once for each city visited.
//! The numbers are changed in place. A copy in another city follows when it held the same value.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};

pub const KIND: &str = "Vampyr save";

const MAGIC: &[u8] = b"GEVASEND";
/// Real saves unpack to 8 MB at the end of the game.
const MAX_SIZE: usize = 256 << 20;

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// An 8-bit Unreal string at `at`, and where the next value starts. (A wide one reads as "".)
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let n = u32_at(d, at)? as u32 as i32;
    if n < 0 {
        let end = (at + 4).checked_add((n.unsigned_abs() as usize).saturating_mul(2))?;
        return (end <= d.len()).then_some(("", end));
    }
    let end = (at + 4).checked_add(n as usize)?;
    let s = d.get(at + 4..end)?;
    Some((std::str::from_utf8(s.strip_suffix(&[0]).unwrap_or(s)).unwrap_or(""), end))
}

/// Where the zlib stream starts and the size it unpacks to.
fn header(d: &[u8]) -> Option<(usize, usize)> {
    if !d.starts_with(MAGIC) {
        return None;
    }
    let (engine, at) = text(d, 26)?;
    engine.starts_with("++UE4").then_some(())?;
    Some((at + 4, u32_at(d, at)?))
}

pub fn looks(d: &[u8]) -> bool {
    header(d).is_some()
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let (at, size) = header(d)?;
    if size > MAX_SIZE {
        return None;
    }
    let mut out = vec![];
    ZlibDecoder::new(d.get(at..)?).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size).then_some(out)
}

/// The file with its data replaced: the original bytes when it is what they already hold.
fn put_back(original: &[u8], data: &[u8]) -> Vec<u8> {
    let Some((at, _)) = header(original) else { return original.to_vec() };
    if unpack(original).as_deref() == Some(data) {
        return original.to_vec();
    }
    let mut out = original[..at - 4].to_vec();
    out.extend((data.len() as u32).to_le_bytes());
    let mut z = ZlibEncoder::new(out, Compression::default());
    // Writing to memory doesn't fail.
    let _ = z.write_all(data);
    z.finish().unwrap_or_else(|_| original.to_vec())
}

// ------------------------------------------------------------------ property tags

#[derive(Clone, Copy)]
struct Tag<'a> {
    name: &'a str,
    kind: &'a str,
    /// What an array or set holds.
    inner: &'a str,
    at: usize,
    end: usize,
}

/// The tag at `at`, or `None` at the end of the list or where it can't be read.
fn tag(d: &[u8], at: usize) -> Option<Tag<'_>> {
    let (name, at) = text(d, at)?;
    if name == "None" {
        return None;
    }
    let (kind, at) = text(d, at)?;
    let size = u32_at(d, at)?;
    let mut at = at + 8;
    let mut inner = "";
    match kind {
        "StructProperty" => {
            (inner, at) = text(d, at)?;
            at += 16;
        }
        "ByteProperty" | "EnumProperty" | "ArrayProperty" | "SetProperty" => (inner, at) = text(d, at)?,
        "MapProperty" => {
            (_, at) = text(d, at)?;
            (inner, at) = text(d, at)?;
        }
        "BoolProperty" => at += 1,
        _ => {}
    }
    at += if *d.get(at)? == 0 { 1 } else { 17 };
    let end = at.checked_add(size)?;
    (end <= d.len()).then_some(Tag { name, kind, inner, at, end })
}

/// The properties that start at `at`.
fn tags(d: &[u8], mut at: usize) -> impl Iterator<Item = Tag<'_>> {
    std::iter::from_fn(move || {
        let t = tag(d, at)?;
        at = t.end;
        Some(t)
    })
}

/// Where a list of properties ends (past its "None").
fn past(d: &[u8], at: usize) -> Option<usize> {
    let at = tags(d, at).last().map_or(at, |t| t.end);
    text(d, at).filter(|(s, _)| *s == "None").map(|(_, e)| e)
}

fn find<'a>(d: &'a [u8], at: usize, name: &str) -> Option<Tag<'a>> {
    tags(d, at).find(|t| t.name == name)
}

/// The start of each structure in an array of them.
fn structs(d: &[u8], t: Tag) -> Vec<usize> {
    let mut out = vec![];
    if t.kind != "ArrayProperty" || t.inner != "StructProperty" {
        return out;
    }
    // The array has one tag of its own for all its structures.
    let Some(all) = tag(d, t.at + 4) else { return out };
    let mut at = all.at;
    for _ in 0..u32_at(d, t.at).unwrap_or(0) {
        let Some(next) = past(d, at).filter(|&n| n <= t.end) else { break };
        out.push(at);
        at = next;
    }
    out
}

/// An object kept inside a value: its number in the level's list, where its properties start
/// when they are there, and where it ends.
fn object(d: &[u8], at: usize) -> Option<(usize, Option<usize>, usize)> {
    let id = u32_at(d, at)?;
    match u32_at(d, at + 4)? {
        0 => Some((id, None, at + 8)),
        // The size after it isn't always this object's own, so the end is read.
        1 => Some((id, Some(at + 12), past(d, at + 12)?)),
        _ => None,
    }
}

// ------------------------------------------------------------------ the player

/// A number of the player in one level.
struct Found {
    path: Vec<String>,
    /// What it belongs to: the property's label, or the item's blueprint.
    id: String,
    at: usize,
    kind: Kind,
}

struct Level<'a> {
    package: &'a str,
    names: Vec<&'a str>,
    data: Vec<usize>,
}

/// The levels that never unload.
fn levels(d: &[u8]) -> Option<(&str, Vec<Level<'_>>)> {
    let (class, at) = text(d, 0)?;
    if class != "AVGameSaveData" || !d.get(at..)?.starts_with(b"_RYPMAV_") {
        return None;
    }
    let top = at + 12;
    let map = find(d, top, "MapName").and_then(|t| text(d, t.at)).map_or("", |t| t.0);
    let set = find(d, top, "LevelsData").filter(|t| t.kind == "SetProperty")?;
    let mut at = set.at + 8;
    let mut out = vec![];
    for _ in 0..u32_at(d, set.at + 4)? {
        if at >= set.end {
            break;
        }
        let package = find(d, at, "LevelPackageName").and_then(|t| text(d, t.at)).map_or("", |t| t.0);
        if package.ends_with("_Persistent") {
            let names = find(d, at, "ObjectsCache").map(|t| structs(d, t)).unwrap_or_default();
            let names = names.into_iter().map(|s| find(d, s, "PathName").and_then(|t| text(d, t.at)).map_or("", |t| t.0)).collect();
            let data = find(d, at, "ObjectsData").map(|t| structs(d, t)).unwrap_or_default();
            let data = data.into_iter().filter_map(|s| find(d, s, "Data")).map(|t| t.at + 4).collect();
            out.push(Level { package, names, data });
        }
        at = past(d, at)?;
    }
    Some((map, out))
}

/// Numbers of the player's own record: label, property, kind.
const STATE: [(&str, &str, Kind); 5] = [
    ("Shillings", "money", Kind::I32),
    ("XP to spend", "EvolutionXPToSpend", Kind::I32),
    ("Deaths", "iNbDeaths", Kind::I32),
    ("Skill resets", "SkillsResetNumber", Kind::I32),
    ("Level", "CurrentLevel", Kind::I32),
];

/// The kinds of item that come in numbers, by the start of the blueprint's name.
const GROUPS: [(&str, &str); 6] = [
    ("GP_BP_AmmoType_", "Ammunition"),
    ("GP_BP_ItemCraft_", "Materials"),
    ("GP_BP_Item_Recycle", "Scrap"),
    ("GP_BP_Item_CitizenGeneric", "Scrap"),
    // Things that belong to one citizen's story.
    ("GP_BP_Item_Citizen", ""),
    ("GP_BP_Item_", "Consumables"),
];

/// "…PersistentLevel.GP_BP_ItemCraft_Gen_WhitePhosphorus_C_0" → ("Materials", "White Phosphorus").
fn item(path: &str) -> Option<(&'static str, String)> {
    let id = path.rsplit('.').next()?;
    let id = id.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches("_C_");
    let (group, id) = GROUPS.iter().find_map(|(start, group)| Some((*group, id.strip_prefix(start)?)))?;
    if group.is_empty() || id.ends_with("BluePrint") {
        return None;
    }
    let id = id.trim_start_matches('_');
    let id = id.strip_prefix("Gen_").unwrap_or(id);
    let id = match id.split_once('_') {
        Some((up, rest)) if up.len() == 3 && up.starts_with("Up") => rest,
        _ => id,
    };
    let id = id.replace("BloodSample_", "BloodSample").replace("_Normal", "").replace("Potion", "Serum").replace("Lvl", "Level");
    let mut out = String::new();
    let mut before = ' ';
    for c in id.replace('_', " ").chars() {
        if (c.is_uppercase() && before.is_lowercase()) || (c.is_ascii_digit() && before.is_alphabetic()) {
            out.push(' ');
        }
        out.push(c);
        before = c;
    }
    Some((group, out))
}

fn player(d: &[u8], level: &Level) -> Option<Vec<Found>> {
    let mut out = vec![];
    let mut add = |path: &[&str], id: &str, t: Option<Tag>, kind: Kind| {
        let want = if kind == Kind::F32 { "FloatProperty" } else { "IntProperty" };
        if let Some(t) = t.filter(|t| t.kind == want && t.end - t.at == 4) {
            out.push(Found { path: path.iter().map(|s| s.to_string()).collect(), id: id.into(), at: t.at, kind });
        }
    };
    // Whichever object is mentioned first holds the next one's properties, so the player's state
    // and bag are records of their own or inside the player's body.
    let held = |props: usize, name: &str| find(d, props, name).filter(|t| t.kind == "ObjectProperty").and_then(|t| object(d, t.at)).and_then(|(id, props, _)| Some((id, props?)));
    let mut objects: Vec<(usize, usize)> = level.data.iter().filter_map(|&at| object(d, at)).filter_map(|(id, props, _)| Some((id, props?))).collect();
    let mut next = 0;
    while next < objects.len() && next < 10_000 {
        let props = objects[next].1;
        objects.extend(["AVPlayerController", "AVPlayerState", "InventoryComponent"].iter().filter_map(|n| held(props, n)));
        next += 1;
    }
    let mut state = None;
    let mut bag = None;
    for (id, props) in objects {
        match level.names.get(id).and_then(|n| n.rsplit('.').next()).unwrap_or("") {
            "LifeComponent" => add(&["Player", "Health"], "Health", find(d, props, "Health"), Kind::F32),
            "BloodComponent" => add(&["Player", "Blood"], "Blood", find(d, props, "CurrentBlood"), Kind::F32),
            "InventoryComponent0" => bag = Some(props),
            n if n.starts_with("GP_AV_PlayerState") => state = Some(props),
            _ => {}
        }
    }
    let state = state?;
    for (label, property, kind) in STATE {
        add(&["Player", label], label, find(d, state, property), kind);
    }
    let categories = bag.and_then(|b| find(d, b, "PickableCategories")).map(|t| structs(d, t)).unwrap_or_default();
    for list in categories.into_iter().filter_map(|c| find(d, c, "PickableInstances")) {
        if list.inner != "ObjectProperty" {
            continue;
        }
        let mut at = list.at + 4;
        for _ in 0..u32_at(d, list.at).unwrap_or(0) {
            let Some((id, props, end)) = object(d, at) else { break };
            if end > list.end {
                break;
            }
            at = end;
            let path = level.names.get(id).copied().unwrap_or("");
            let Some((group, name)) = item(path) else { continue };
            if let Some(props) = props {
                // Without the level's own name in front, which differs between the cities.
                add(&[group, &name], path.rsplit('.').next().unwrap_or(""), find(d, props, "iCurrentItemCount"), Kind::I32);
            }
        }
    }
    Some(out)
}

pub fn parse(original: &[u8]) -> Result<TreeDoc, String> {
    const NOT: &str = "not a Vampyr save";
    let d = unpack(original).ok_or(NOT)?;
    let (map, levels) = levels(&d).ok_or(NOT)?;
    let mut found: Vec<(&str, Vec<Found>)> = levels.iter().filter_map(|l| Some((l.package, player(&d, l)?))).collect();
    // The city the game loads is the one to show; without it, the one saved last.
    let now = found.iter().position(|(p, _)| !map.is_empty() && p.rsplit('/').next() == Some(map)).or(found.len().checked_sub(1)).ok_or(NOT)?;
    let (_, shown) = found.swap_remove(now);
    let mut b = Builder::new(&d);
    b.inside(original, put_back);
    let copies: Vec<HashMap<&str, usize>> = found.iter().map(|(_, all)| all.iter().map(|f| (f.id.as_str(), f.at)).collect()).collect();
    let mut seen: HashSet<Vec<&str>> = HashSet::new();
    for Found { path, id, at, kind } in &shown {
        let mut p: Vec<&str> = path.iter().map(String::as_str).collect();
        // Two blueprints that read the same: the second goes by its own name.
        if !seen.insert(p.clone()) {
            p[1] = id;
            if !seen.insert(p.clone()) {
                continue;
            }
        }
        let top = match p[1] {
            "Level" => {
                b.info(&p, u32_at(&d, *at).unwrap_or(0) as u64);
                continue;
            }
            "XP to spend" | "Shillings" => 999_999_999,
            "Health" | "Blood" => 9_999,
            _ => 999,
        };
        b.ranged(&p, *at, *kind, 0, top);
        for copy in copies.iter().filter_map(|c| c.get(id.as_str())) {
            if d[*copy..copy + 4] == d[*at..at + 4] {
                b.mirror(&p, *copy);
            }
        }
    }
    if b.is_empty() {
        return Err(NOT.into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: &str) -> Vec<u8> {
        let mut v = (t.len() as u32 + 1).to_le_bytes().to_vec();
        v.extend(t.as_bytes());
        v.push(0);
        v
    }

    /// One property; `inner` for the kinds that name what they hold.
    fn prop(name: &str, kind: &str, inner: &str, value: &[u8]) -> Vec<u8> {
        let mut v = [s(name), s(kind)].concat();
        v.extend((value.len() as u32).to_le_bytes());
        v.extend([0; 4]);
        if !inner.is_empty() {
            v.extend(s(inner));
        }
        if kind == "StructProperty" {
            v.extend([0; 16]);
        }
        v.push(0);
        v.extend(value);
        v
    }

    fn int(name: &str, n: i32) -> Vec<u8> {
        prop(name, "IntProperty", "", &n.to_le_bytes())
    }

    fn list(name: &str, items: &[Vec<u8>]) -> Vec<u8> {
        let all: Vec<u8> = items.iter().flat_map(|i| [i.clone(), s("None")].concat()).collect();
        let mut v = (items.len() as u32).to_le_bytes().to_vec();
        v.extend(prop(name, "StructProperty", "Thing", &all));
        prop(name, "ArrayProperty", "StructProperty", &v)
    }

    fn inline(id: u32, props: &[Vec<u8>]) -> Vec<u8> {
        let body = [props.concat(), s("None")].concat();
        [id.to_le_bytes().to_vec(), 1u32.to_le_bytes().to_vec(), (body.len() as u32 + 12).to_le_bytes().to_vec(), body].concat()
    }

    fn city(package: &str, money: i32, phosphorus: i32) -> Vec<u8> {
        let names = ["L.Pawn_C_0", "L.Controller", "L.GP_AV_PlayerStateDefault_C_0", "L.InventoryComponent0", "L.GP_BP_ItemCraft_Gen_WhitePhosphorus_C_0", "L.Pawn_C_0.LifeComponent", "L.GP_BP_ItemCraft_HeadMedicineBluePrint_C_0"];
        let cache: Vec<Vec<u8>> = names.iter().map(|n| prop("PathName", "StrProperty", "", &s(n))).collect();
        let things = [2u32.to_le_bytes().to_vec(), inline(4, &[int("iCurrentItemCount", phosphorus)]), inline(6, &[int("iCurrentItemCount", 1)])].concat();
        let bag = inline(3, &[list("PickableCategories", &[prop("PickableInstances", "ArrayProperty", "ObjectProperty", &things)])]);
        let state = inline(2, &[int("money", money), int("CurrentLevel", 4), int("EvolutionXPToSpend", 70)]);
        let pawn = inline(0, &[prop("AVPlayerController", "ObjectProperty", "", &inline(1, &[prop("AVPlayerState", "ObjectProperty", "", &state)])), prop("InventoryComponent", "ObjectProperty", "", &bag)]);
        let life = inline(5, &[prop("Health", "FloatProperty", "", &300f32.to_le_bytes())]);
        let bytes = |b: &Vec<u8>| prop("Data", "ArrayProperty", "ByteProperty", &[(b.len() as u32).to_le_bytes().to_vec(), b.clone()].concat());
        [prop("LevelPackageName", "NameProperty", "", &s(package)), list("ObjectsCache", &cache), list("ObjectsData", &[bytes(&pawn), bytes(&life)]), s("None")].concat()
    }

    fn made_up() -> Vec<u8> {
        let cities = [city("/Game/London_Persistent", 500, 3), city("/Game/Rain", 1, 1), city("/Game/Scotland_Persistent", 500, 8)];
        let set = [0u32.to_le_bytes().to_vec(), 3u32.to_le_bytes().to_vec(), cities.concat()].concat();
        let d = [s("AVGameSaveData"), b"_RYPMAV_\x01\0\0\0".to_vec(), prop("LevelsData", "SetProperty", "StructProperty", &set), prop("MapName", "NameProperty", "", &s("London_Persistent")), s("None")].concat();
        let mut f = MAGIC.to_vec();
        f.extend([0; 18]);
        f.extend(s("++UE4+Release-4.15"));
        f.extend([0; 4]);
        put_back(&f, &d)
    }

    #[test]
    fn numbers_change_in_every_copy_that_held_the_same() {
        let f = made_up();
        let mut doc = crate::fmt::parse_binary(&f).expect("opens");
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), f);
        assert_eq!(doc.view["Player"]["Shillings"], 500);
        assert_eq!(doc.view["Player"]["Level"], 4);
        assert_eq!(doc.view["Player"]["Health"], 300.0);
        assert_eq!(doc.view["Materials"], serde_json::json!({"White Phosphorus": 3}), "recipes are left out");
        doc.set("/Player/Shillings", 900.into()).unwrap();
        doc.set("/Materials/White Phosphorus", 50.into()).unwrap();
        assert!(doc.set("/Materials/White Phosphorus", 5000.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let d = unpack(&out).unwrap();
        let (_, all) = levels(&d).unwrap();
        let value = |l: &Level, name: &str| player(&d, l).unwrap().iter().find(|f| f.path[1] == name).map(|f| u32_at(&d, f.at).unwrap());
        assert_eq!(all.iter().map(|l| (value(l, "Shillings"), value(l, "White Phosphorus"))).collect::<Vec<_>>(), [(Some(900), Some(50)), (Some(900), Some(8))]);
    }

    #[test]
    fn names_read_like_words() {
        let n = |s: &str| item(&format!("/Game/X.X:PersistentLevel.{s}")).map(|x| x.1);
        assert_eq!(n("GP_BP_Item_HealthPotionLvl3_C_0").as_deref(), Some("Health Serum Level 3"));
        assert_eq!(n("GP_BP_ItemCraft_Up3_GoodHandlePart_C_10").as_deref(), Some("Good Handle Part"));
        assert_eq!(n("GP_BP_ItemCraft_BloodSample_Stamina1_C_0").as_deref(), Some("Blood Sample Stamina 1"));
        assert_eq!(n("GP_BP_AmmoType_Rifle_12_Normal_C_0").as_deref(), Some("Rifle 12"));
        assert_eq!(n("GP_BP_Item_Recycle_SilverFork_C_0").as_deref(), Some("Silver Fork"));
        assert_eq!(n("GP_BP_Item_CitizenDiary_C_0"), None);
        assert_eq!(n("GP_BP_Weapon_1H_Saber_Lvl5_C_0"), None);
    }

    #[test]
    fn damaged_files_are_refused() {
        let f = made_up();
        for cut in [0, 7, 20, 40, 60, f.len() / 2, f.len() - 9] {
            assert!(parse(&f[..cut]).is_err(), "{cut}");
        }
        let d = unpack(&f).unwrap();
        for i in (0..d.len()).step_by(3) {
            let mut bad = d.clone();
            bad[i] ^= 0xFF;
            let _ = parse(&put_back(&f, &bad));
        }
    }

    /// Research: every save listed in `VAMPYR_SAVES` reads back with the edits.
    #[test]
    #[ignore]
    fn real_saves_round_trip() {
        for f in std::env::var("VAMPYR_SAVES").unwrap_or_default().split('|').filter(|f| !f.is_empty()) {
            let raw = std::fs::read(f).unwrap();
            let mut doc = parse(&raw).unwrap();
            println!("{f}\n{}", serde_json::to_string(&doc.view).unwrap());
            assert_eq!(doc.to_bytes().unwrap(), raw);
            doc.set("/Player/Shillings", 4321.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, doc.view);
            let (a, b) = (unpack(&raw).unwrap(), unpack(&out).unwrap());
            assert_eq!(a.len(), b.len());
            println!("{} bytes differ", a.iter().zip(&b).filter(|(x, y)| x != y).count());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made_up", &made_up(), 30);
    }
}
