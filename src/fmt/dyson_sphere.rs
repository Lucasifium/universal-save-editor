//! Dyson Sphere Program saves (`*.dsv`): the soil pile, the inventory and the depots.
//!
//! The file is a long run of the game's own objects with no index, and most of it changes with
//! every version. The mecha ends with a fixed number and the inventory follows it, so that is
//! where the player is found. A depot is written like the inventory, with every slot's stack
//! size next to its count, so depots are recognised by their slots. All edits keep the length.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Dyson Sphere Program save";
pub const EMPTY: &str = "Empty";
/// The most the game keeps (its `Player.SetSandCount`).
const MOST_SOIL: i64 = 1_000_000_000;
/// The number the game writes after the mecha.
const MECHA_END: [u8; 4] = 2_119_973_658i32.to_le_bytes();
const STORAGE_HEAD: usize = 40;
const SLOT: usize = 20;
/// Slots a storage can have. The game's own have 30 or 60, the inventory up to 160.
const MOST_SLOTS: usize = 200;
/// Stacks listed from depots.
const MOST_STACKS: usize = 100_000;

struct Item {
    id: i32,
    stack: i32,
    /// `o` in every version, `d` since the Dark Fog update (0.10), `n` can't be added.
    since: u8,
    material: bool,
    name: &'static str,
}

fn items() -> &'static [Item] {
    static ITEMS: OnceLock<Vec<Item>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        let row = |l: &'static str| {
            let mut f = l.split('\t');
            Some(Item { id: f.next()?.parse().ok()?, stack: f.next()?.parse().ok()?, since: *f.next()?.as_bytes().first()?, material: f.next()? == "m", name: f.next()? })
        };
        crate::packed_text!("fmt/data/dyson_sphere_items.tsv").lines().filter_map(row).collect()
    })
}

fn item(id: i32) -> Option<&'static Item> {
    items().binary_search_by_key(&id, |i| i.id).ok().map(|n| &items()[n])
}

fn int(d: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// A list length.
fn len(d: &[u8], at: usize) -> Option<usize> {
    usize::try_from(int(d, at)?).ok()
}

struct Storage {
    /// Where the slots start.
    slots: usize,
    count: usize,
    end: usize,
    kind: i32,
    id: i32,
}

/// The storage at `at`, when every slot holds a sensible stack or nothing.
fn storage(d: &[u8], at: usize) -> Option<Storage> {
    let n = len(d, at.checked_add(32)?).filter(|n| (1..=MOST_SLOTS).contains(n))?;
    let (slots, blocked) = (at + STORAGE_HEAD, len(d, at + 36)?);
    let end = slots + n * SLOT;
    if int(d, at)? != 2 || blocked > n || end > d.len() {
        return None;
    }
    for s in d[slots..end].chunks_exact(SLOT) {
        let v = |k: usize| i32::from_le_bytes([s[4 * k], s[4 * k + 1], s[4 * k + 2], s[4 * k + 3]]);
        let (id, count, stack, points) = (v(0), v(2), v(3), v(4));
        let fits = if id == 0 { count == 0 && points == 0 } else { (1000..100_000).contains(&id) && (1..=100_000).contains(&stack) && (0..=1_000_000).contains(&count) && points >= 0 };
        if !fits {
            return None;
        }
    }
    Some(Storage { slots, count: n, end, kind: int(d, at + 28)?, id: int(d, at + 4)? })
}

struct Player {
    bag: Storage,
    /// Where the soil pile is, in versions whose layout is known.
    soil: Option<usize>,
}

/// Where the 64-bit soil pile sits: after the delivery slots, the navigation and, in newer
/// versions, the plants collected. The number of planets built on and the version (1) of the
/// logistics data come next, which confirms the place.
fn soil(d: &[u8], bag_end: usize) -> Option<usize> {
    let slots = len(d, bag_end + 4)?;
    let mut at = bag_end + 12;
    if int(d, bag_end)? != 0 || slots > 1000 {
        return None;
    }
    for _ in 0..slots {
        at += if int(d, at)? > 0 { 28 } else { 4 };
    }
    at += 10;
    if int(d, at)? != 2 {
        return None;
    }
    at += 80;
    let fits = |at: usize| {
        let n = i64::from_le_bytes(d.get(at..at.checked_add(8)?)?.try_into().ok()?);
        ((0..=MOST_SOIL).contains(&n) && (0..=10_000).contains(&int(d, at + 8)?) && int(d, at + 12)? == 1).then_some(at)
    };
    let past_plants = || {
        if int(d, at)? != 0 {
            return None;
        }
        let list = |at: usize| at.checked_add(4)?.checked_add(len(d, at)?.checked_mul(8)?).filter(|e| *e < d.len());
        let mut p = list(at + 4)?;
        let owners = len(d, p)?;
        p += 4;
        for _ in 0..owners {
            p = list(p + 8)?;
        }
        fits(p)
    };
    fits(at).or_else(past_plants)
}

fn player(d: &[u8]) -> Option<Player> {
    let mut found = memchr::memmem::find_iter(d, &MECHA_END).filter_map(|i| storage(d, i + 4)).filter(|s| s.id == 0);
    let bag = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let soil = soil(d, bag.end);
    Some(Player { bag, soil })
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"VFSAVE") && d.get(6..14).is_some_and(|n| n == (d.len() as u64).to_le_bytes())
}

/// The game's version, for the layouts that write it as four plain numbers.
fn version(d: &[u8]) -> Option<[i32; 4]> {
    (int(d, 14)? >= 7).then_some([int(d, 20)?, int(d, 24)?, int(d, 28)?, int(d, 32)?])
}

/// The depots built on every planet that hold something, from `from` on: Mk.I has 30 slots,
/// Mk.II 60.
fn depots(d: &[u8], from: usize) -> Vec<Storage> {
    let (mut out, mut at, mut stacks) = (vec![], from, 0);
    while let Some(i) = d.get(at..).and_then(|rest| memchr::memmem::find(rest, &[2, 0, 0, 0])) {
        at += i;
        let built = |s: &Storage| s.kind == 0 && matches!(s.count, 30 | 60) && s.id > 0 && int(d, at + 8).is_some_and(|n| n > 0);
        match storage(d, at).filter(built) {
            Some(s) => {
                let named = d[s.slots..s.end].chunks_exact(SLOT).filter(|c| item(i32::from_le_bytes([c[0], c[1], c[2], c[3]])).is_some()).count();
                at = s.end;
                if named > 0 {
                    stacks += named;
                    out.push(s);
                }
                if stacks > MOST_STACKS {
                    break;
                }
            }
            None => at += 1,
        }
    }
    out
}

/// One stack: its count can go up to the stack size kept beside it.
fn show(b: &mut Builder, base: &[&str], at: usize) {
    let v = |k: usize| int(b.d, at + 4 * k).unwrap_or(0);
    let (id, count, stack, points) = (v(0), v(2), v(3), v(4));
    let known = item(id);
    let path = |k: &'static str| -> Vec<&str> { base.iter().copied().chain([k]).collect() };
    b.info(&path("Item"), known.map_or("Unknown item", |i| i.name));
    b.info(&path("Stack"), stack);
    if known.is_some_and(|i| i.material) {
        b.info(&path("Material"), true);
    }
    // Proliferated items keep up to 4 points each, so a sprayed stack isn't cut below that.
    let lowest = (points / 4 + i32::from(points % 4 != 0)).clamp(1, count.max(1));
    b.ranged(&path("Amount"), at + 8, Kind::I32, lowest.into(), stack.max(count).into());
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Dyson Sphere Program save".into());
    }
    let version = version(d).ok_or("this save is from an early version of the game: open it in the game and save it again")?;
    let p = player(d).ok_or("the player wasn't found in this save")?;
    let mut b = Builder::new(d);
    b.info(&["Version"], version.map(|n| n.to_string()).join("."));
    if let Some(at) = p.soil {
        b.ranged(&["Player", "Soil pile"], at, Kind::U64, 0, MOST_SOIL);
    }
    let dark_fog = version[0] > 0 || version[1] >= 10;
    let names: Arc<Vec<String>> = {
        let mut all: Vec<&str> = items().iter().filter(|i| i.since == b'o' || (i.since == b'd' && dark_fog)).map(|i| i.name).collect();
        all.sort_unstable();
        Arc::new(std::iter::once(EMPTY).chain(all).map(String::from).collect())
    };
    for n in 0..p.bag.count {
        let (slot, at) = ((n + 1).to_string(), p.bag.slots + n * SLOT);
        if int(d, at) != Some(0) {
            show(&mut b, &["Inventory", &slot], at);
        } else if int(d, at + 4) == Some(0) {
            // A slot reserved for one item (its second number) is left as it is.
            b.option_list(&["New items", &slot], names.clone(), 0, at.to_string());
        }
    }
    b.info(&["Slots"], p.bag.count);
    for (n, s) in depots(d, p.bag.end).iter().enumerate() {
        let depot = (n + 1).to_string();
        for k in 0..s.count {
            let at = s.slots + k * SLOT;
            if int(d, at).and_then(item).is_some() {
                show(&mut b, &["Depots", &depot, &(k + 1).to_string()], at);
            }
        }
    }
    b.agree_by(agrees);
    Ok(b.finish_with(KIND, Checksum::None, Some(add)))
}

fn named(name: &str) -> Option<&'static Item> {
    items().iter().find(|i| i.name == name)
}

/// Puts a full stack of each chosen item in its slot.
fn add(out: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (at, name) in chosen.iter().filter(|(_, n)| n != EMPTY) {
        let i = named(name).ok_or("Pick an item from the list.")?;
        let at: usize = at.parse().map_err(|_| "The save changed while saving.")?;
        let slot = out.get_mut(at..at + SLOT).ok_or("The save changed while saving.")?;
        for (k, n) in [i.id, 0, i.stack, i.stack, 0].into_iter().enumerate() {
            slot[4 * k..4 * k + 4].copy_from_slice(&n.to_le_bytes());
        }
    }
    Ok(())
}

/// Does the file read back hold what was edited? Added items show up in the inventory.
fn agrees(now: &serde_json::Value, back: &serde_json::Value) -> bool {
    let bag = |v: &serde_json::Value| -> Option<Vec<(String, i64)>> {
        (1..=v["Slots"].as_u64()?)
            .map(|n| {
                let slot = n.to_string();
                if let Some(i) = v["New items"][&slot].as_str() {
                    return Some((i.to_string(), named(i).map_or(0, |i| i.stack.into())));
                }
                match &v["Inventory"][&slot] {
                    serde_json::Value::Null => Some((EMPTY.to_string(), 0)),
                    i => Some((i["Item"].as_str()?.to_string(), i["Amount"].as_i64()?)),
                }
            })
            .collect()
    };
    bag(now).is_some_and(|b| Some(b) == bag(back)) && ["Player", "Depots"].iter().all(|k| now[k] == back[k])
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn ints(list: &[i32]) -> Vec<u8> {
        list.iter().flat_map(|n| n.to_le_bytes()).collect()
    }

    /// A storage with these stacks (name, count, proliferator points), the rest empty.
    fn stored(id: i32, slots: usize, held: &[(&str, i32, i32)]) -> Vec<u8> {
        let mut out = ints(&[2, id, id * 7, 0, 0, 0, 0, 0, slots as i32, 0]);
        for n in 0..slots {
            out.extend(match held.get(n) {
                Some((name, count, points)) => {
                    let i = named(name).unwrap();
                    ints(&[i.id, 0, *count, i.stack, *points])
                }
                None => ints(&[0; 5]),
            });
        }
        out
    }

    fn sample_at(minor: i32, plants: bool) -> Vec<u8> {
        let mut d = b"VFSAVE".to_vec();
        d.extend([0; 8]);
        d.extend(ints(&[7]));
        d.extend([0, 0]);
        d.extend(ints(&[0, minor, 34, 28529]));
        d.extend([1; 300]);
        d.extend(MECHA_END);
        d.extend(stored(0, 60, &[("Iron Ingot", 40, 0), ("Conveyor Belt Mk.I", 300, 0), ("Circuit Board", 100, 200)]));
        d.extend(ints(&[0, 3, 2, 0, 1101, 1, 2, 3, 4, 5, 6, 0]));
        d.extend([1, 1]);
        d.extend(ints(&[6, 1, 2]));
        d.extend([0; 76]);
        if plants {
            d.extend(ints(&[0, 1, 5, 5, 1, 9, 9, 2, 1, 1, 1, 1]));
        }
        d.extend(64_048i64.to_le_bytes());
        d.extend(ints(&[2, 1]));
        d.extend([3; 100]);
        d.extend(stored(1, 30, &[("Copper Ore", 100, 0), ("Stone", 12, 0)]));
        d.extend(stored(2, 30, &[]));
        d.extend([3; 50]);
        d.extend(stored(3, 60, &[("Titanium Ingot", 7, 0)]));
        let n = (d.len() as u64).to_le_bytes();
        d[6..14].copy_from_slice(&n);
        d
    }

    /// A made-up save with a few stacks in the inventory and two depots in use.
    pub fn sample() -> Vec<u8> {
        sample_at(10, false)
    }

    fn edited(d: &[u8], edits: &[(&str, Value)]) -> Vec<u8> {
        let mut t = parse(d).unwrap();
        for (p, v) in edits {
            t.set(p, v.clone()).unwrap_or_else(|e| panic!("{p}: {e}"));
        }
        t.to_bytes().unwrap()
    }

    #[test]
    fn edits_and_adds_stacks() {
        for plants in [false, true] {
            let d = sample_at(10, plants);
            assert!(looks(&d));
            let t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            assert_eq!(t.view["Player"]["Soil pile"], 64_048);
            assert_eq!(t.view["Inventory"]["1"], json!({ "Item": "Iron Ingot", "Stack": 100, "Material": true, "Amount": 40 }));
            assert_eq!(t.view["New items"].as_object().unwrap().len(), 57);
            assert_eq!(t.view["Depots"].as_object().unwrap().len(), 2);
            let edits = [("/Player/Soil pile", json!(1_000_000_000)), ("/Inventory/1/Amount", json!(100)), ("/New items/60", json!("Plasma Turret")), ("/Depots/2/1/Amount", json!(100))];
            let out = edited(&d, &edits);
            assert_eq!(out.len(), d.len());
            let t = parse(&out).unwrap();
            assert_eq!(t.view["Player"]["Soil pile"], 1_000_000_000);
            assert_eq!(t.view["Inventory"]["60"], json!({ "Item": "Plasma Turret", "Stack": 50, "Amount": 50 }));
            assert_eq!(t.view["Depots"]["2"]["1"]["Amount"], 100);
        }
    }

    #[test]
    fn values_past_a_limit_are_refused() {
        let mut t = parse(&sample()).unwrap();
        for (p, v) in [("/Player/Soil pile", 1_000_000_001), ("/Inventory/1/Amount", 101), ("/Inventory/1/Amount", 0), ("/Inventory/3/Amount", 49)] {
            assert!(t.set(p, json!(v)).is_err(), "{p}");
        }
        assert!(t.set("/New items/10", json!("Ray Receiver")).is_err());
        let mut t = parse(&sample_at(9, false)).unwrap();
        assert!(t.set("/New items/10", json!("Plasma Turret")).is_err(), "not in the game before 0.10");
        t.set("/New items/10", json!("Processor")).unwrap();
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = sample_at(10, true);
        for n in 14..d.len() {
            let mut b = d.clone();
            b[n] ^= 0xFF;
            let _ = parse(&b).map(|t| t.to_bytes());
            if let Some(four) = b.get_mut(n..n + 4) {
                four.copy_from_slice(&i32::MAX.to_le_bytes());
                let _ = parse(&b).map(|t| t.to_bytes());
            }
            b.truncate(n);
            b[6..14].copy_from_slice(&(n as u64).to_le_bytes());
            let _ = parse(&b);
        }
    }

    /// Edits `DYSON_SAVE` and writes the result to `DYSON_OUT`.
    #[test]
    #[ignore = "needs a save"]
    fn real_dyson_save() {
        let d = std::fs::read(std::env::var("DYSON_SAVE").expect("DYSON_SAVE")).unwrap();
        let start = std::time::Instant::now();
        let t = parse(&d).unwrap();
        println!("read in {:?}", start.elapsed());
        assert_eq!(t.to_bytes().unwrap(), d);
        let depots = t.view["Depots"].as_object().map_or(0, |m| m.len());
        println!("{} {} depots {depots}", t.view["Version"], t.view["Player"]);
        let free = t.view["New items"].as_object().and_then(|m| m.keys().next().cloned()).unwrap();
        let mut edits = vec![(format!("/New items/{free}"), json!("Processor"))];
        if t.view["Player"].is_object() {
            edits.push(("/Player/Soil pile".into(), json!(1_234_567)));
        }
        if depots > 0 {
            let k = t.view["Depots"]["1"].as_object().unwrap().keys().next().unwrap().clone();
            edits.push((format!("/Depots/1/{k}/Amount"), t.view["Depots"]["1"][&k]["Stack"].clone()));
        }
        let edits: Vec<(&str, Value)> = edits.iter().map(|(p, v)| (p.as_str(), v.clone())).collect();
        std::fs::write(std::env::var("DYSON_OUT").expect("DYSON_OUT"), edited(&d, &edits)).unwrap();
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
