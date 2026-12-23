//! Need for Speed: Most Wanted (2005) profiles: a fixed-size file (63,596 bytes on PC, 62,689 on
//! PS2) whose last 16 bytes are the MD5 of everything from byte 0x34 up to them. The header also
//! holds three CRC-32s, made again when they were right before.
//!
//! Where the profile name, the money, the pursuit bounty and the offenses are kept, and the hash
//! range, are as published by nfsmw-save-editor (x07x08, Unlicense). The cars, their parts, the
//! reward markers and the CRCs follow nfsmw-studio (GPL-3.0) and are read on PC only.

use super::nfsmw_names::{CARS, MARKERS, PARTS};
use crate::tree::{Backend, TreeDoc};
use md5::{Digest, Md5};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "Need for Speed: Most Wanted save";
const PC: usize = 63596;
const PS2: usize = 62689;
const MONEY: usize = 0x4039;
const NAME: usize = 0x5A31;
/// The Blacklist rival the career has reached, from 15 down to 1.
const RANK: usize = 0x4038;
/// Reward markers: kind, parameter and state, 12 bytes each.
const MARKER: (usize, usize) = (0x5739, 63);
/// Every car of the profile, 20 bytes each.
const CAR: (usize, usize) = (0x6219, 119);
/// The parts of each car, 408 bytes each, numbered from 31.
const PART: usize = 0x9CCD;
const PART_SIZE: usize = 408;
const LEVELS: usize = 0x118;
const JUNKMAN: usize = 0x134;
/// What the police have on each car of the career, 56 bytes each.
const RECORD: (usize, usize) = (0xE2ED, 25);
const RECORD_SIZE: usize = 56;
const OFFENSES: [&str; 8] =
    ["Speeding", "Excessive speeding", "Reckless driving", "Ramming a police vehicle", "Hit and run", "Damage to property", "Resisting arrest", "Driving off roadway"];
/// The game adds the bounties of all cars up in a signed 32-bit number.
const MAX_BOUNTY: u64 = i32::MAX as u64;
const MAX_HEAT: f64 = 5.0;
/// Enough markers of one kind for every car's part.
const MAX_MARKERS: u64 = 10;

fn bounty_at(len: usize) -> usize {
    if len == PC {
        0xE865
    } else {
        0xE8A1
    }
}

fn hash(d: &[u8]) -> [u8; 16] {
    Md5::digest(&d[0x34..d.len() - 16]).into()
}

pub fn looks(d: &[u8]) -> bool {
    (d.len() == PC || d.len() == PS2) && hash(d)[..] == d[d.len() - 16..]
}

/// The header's CRC-32: highest bit first, started from the first four bytes.
fn crc(d: &[u8]) -> u32 {
    let start = !u32::from_be_bytes(d[..4].try_into().unwrap());
    !d[4..].iter().fold(start, |crc, b| {
        // The byte that comes in takes the place of the one shifted out.
        let table = (0..8).fold(crc & 0xFF00_0000, |c, _| (c << 1) ^ if c >> 31 == 1 { 0x04C1_1DB7 } else { 0 });
        (crc << 8 | u32::from(*b)) ^ table
    })
}

/// The three CRCs in the order they have to be made: place, first byte and end.
fn crcs(len: usize) -> [(usize, usize, usize); 3] {
    [(16, 28, 36), (20, 36, len), (24, 0, 24)]
}

/// What an editable value is, and where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Leaf {
    Money,
    /// The bounty of cars that are no longer owned, or of one car.
    Bounty(usize),
    Heat(usize),
    Count(usize),
    /// The level of a part and the highest one this car can have.
    Level(usize, u8),
    /// The bits of the parts from the Junkman, and which one.
    Junkman(usize, u8),
    /// How many reward markers of this kind there are.
    Marker(u32),
}

#[derive(Clone, Debug)]
struct B {
    data: Vec<u8>,
    /// The editable values and their places in the view.
    leaves: Vec<(Leaf, String)>,
}

fn all_bounties(view: &Value) -> u64 {
    let cars = view.pointer("/Cars").and_then(Value::as_array).into_iter().flatten();
    cars.filter_map(|c| c.get("Bounty")).chain(view.pointer("/Profile/Bounty of past cars")).filter_map(Value::as_u64).sum()
}

fn all_markers(view: &Value) -> u64 {
    view.pointer("/Reward markers").and_then(Value::as_object).into_iter().flat_map(Map::values).filter_map(Value::as_u64).sum()
}

fn markers(d: &[u8]) -> impl Iterator<Item = (usize, [u32; 3])> + '_ {
    (0..MARKER.1).map(|i| MARKER.0 + i * 12).map(|at| (at, [u32at(d, at), u32at(d, at + 4), u32at(d, at + 8)]))
}

fn marker_count(d: &[u8], kind: u32) -> usize {
    markers(d).filter(|m| m.1 == [kind, 0, 1]).count()
}

/// How many markers of the known kinds fit: the ones there are and the empty places.
fn marker_room(d: &[u8]) -> u64 {
    markers(d).filter(|(_, m)| *m == [0; 3] || m[1..] == [0, 1] && MARKERS.iter().any(|k| k.0 == m[0])).count() as u64
}

fn set_markers(d: &mut [u8], kind: u32, count: usize) -> Result<(), String> {
    let have = marker_count(d, kind);
    let (from, to) = if count < have { ([kind, 0, 1], [0; 3]) } else { ([0; 3], [kind, 0, 1]) };
    let change = have.abs_diff(count);
    let mut places: Vec<usize> = markers(d).filter(|m| m.1 == from).map(|m| m.0).collect();
    if places.len() < change {
        return Err("The profile has no room for more reward markers.".into());
    }
    if count < have {
        places.reverse();
    }
    for at in &places[..change] {
        let bytes: Vec<u8> = to.iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
        d[*at..*at + 12].copy_from_slice(&bytes);
    }
    Ok(())
}

fn whole(v: &Value, max: u64) -> Result<(), String> {
    v.as_u64().filter(|n| *n <= max).map(|_| ()).ok_or_else(|| format!("Must be a whole number between 0 and {max}"))
}

impl Backend for B {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut out = self.data.clone();
        let mut counts = vec![];
        for (id, v) in changes {
            let n = v.as_u64().unwrap_or_default();
            match self.leaves[*id].0 {
                Leaf::Money => put(&mut out, MONEY, &(n as u32).to_le_bytes()),
                Leaf::Bounty(at) => put(&mut out, at, &(n as u32).to_le_bytes()),
                Leaf::Heat(at) => put(&mut out, at, &(v.as_f64().ok_or("Must be a number")? as f32).to_le_bytes()),
                Leaf::Count(at) => put(&mut out, at, &(n as u16).to_le_bytes()),
                Leaf::Level(at, _) => put(&mut out, at, &(n as u32).to_le_bytes()),
                Leaf::Junkman(at, bit) => {
                    let bits = u32at(&out, at) & !(1 << bit) | u32::from(v == &Value::Bool(true)) << bit;
                    put(&mut out, at, &bits.to_le_bytes());
                }
                Leaf::Marker(kind) => counts.push((kind, n as usize)),
            }
        }
        // The kinds that go down make room for the ones that go up.
        counts.sort_by_key(|&(kind, count)| count > marker_count(&self.data, kind));
        for (kind, count) in counts {
            set_markers(&mut out, kind, count)?;
        }
        let h = hash(&out);
        let n = out.len();
        out[n - 16..].copy_from_slice(&h);
        if crcs(n).iter().all(|&(at, from, to)| u32at(&self.data, at) == crc(&self.data[from..to])) {
            for (at, from, to) in crcs(n) {
                let c = crc(&out[from..to]);
                put(&mut out, at, &c.to_le_bytes());
            }
        }
        Ok(out)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match (self.leaves[leaf].0, v.as_f64()) {
            (Leaf::Heat(_), Some(n)) => crate::tree::f32_value(n as f32),
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match self.leaves[leaf].0 {
            Leaf::Money => whole(v, u32::MAX.into()),
            Leaf::Bounty(_) => whole(v, MAX_BOUNTY),
            Leaf::Heat(_) => v.as_f64().filter(|n| (0.0..=MAX_HEAT).contains(n)).map(|_| ()).ok_or_else(|| format!("Must be between 0 and {MAX_HEAT}")),
            Leaf::Count(_) => whole(v, u16::MAX.into()),
            Leaf::Level(_, max) => whole(v, max.into()),
            Leaf::Junkman(..) => v.as_bool().map(|_| ()).ok_or_else(|| "Must be yes or no".into()),
            Leaf::Marker(_) => whole(v, MAX_MARKERS),
        }
    }

    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        self.check(leaf, v)?;
        let new = v.as_u64().unwrap_or_default();
        let old = view.pointer(&self.leaves[leaf].1).and_then(Value::as_u64).unwrap_or_default();
        match self.leaves[leaf].0 {
            Leaf::Bounty(_) if new > old && all_bounties(view) - old + new > MAX_BOUNTY => Err("The bounties of all cars together can be 2,147,483,647 at most.".into()),
            Leaf::Marker(_) if new > old && all_markers(view) - old + new > marker_room(&self.data) => Err("The profile has no room for more reward markers.".into()),
            _ => Ok(()),
        }
    }

    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        match self.leaves[leaf].0 {
            Leaf::Bounty(_) => vec![("/Profile/Total bounty".into(), all_bounties(view).into())],
            _ => vec![],
        }
    }

    fn sums_up(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn put(d: &mut [u8], at: usize, bytes: &[u8]) {
    d[at..at + bytes.len()].copy_from_slice(bytes);
}

fn u16at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(d[at..at + 2].try_into().unwrap())
}

fn u32at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}

/// Builds the view and notes what can be edited in it.
struct Reader<'a> {
    d: &'a [u8],
    leaves: Vec<(Leaf, String)>,
}

impl Reader<'_> {
    fn value(&mut self, ptr: String, leaf: Leaf) -> Value {
        let v = match leaf {
            Leaf::Money => u32at(self.d, MONEY).into(),
            Leaf::Bounty(at) => u32at(self.d, at).into(),
            Leaf::Heat(at) => crate::tree::f32_value(f32::from_bits(u32at(self.d, at))),
            Leaf::Count(at) => u16at(self.d, at).into(),
            Leaf::Level(at, _) => u32at(self.d, at).into(),
            Leaf::Junkman(at, bit) => (u32at(self.d, at) >> bit & 1 == 1).into(),
            Leaf::Marker(kind) => marker_count(self.d, kind).into(),
        };
        // A value past its limit stays as it is.
        if !matches!(leaf, Leaf::Level(_, max) if v.as_u64() > Some(max.into())) {
            self.leaves.push((leaf, ptr));
        }
        v
    }

    fn record(&mut self, ptr: &str, at: usize, car: &mut Map<String, Value>) {
        for (key, leaf) in [("Bounty", Leaf::Bounty(at + 16)), ("Heat level", Leaf::Heat(at + 12)), ("Escapes", Leaf::Count(at + 20)), ("Busts", Leaf::Count(at + 22))] {
            car.insert(key.into(), self.value(format!("{ptr}/{key}"), leaf));
        }
        car.insert("Offenses".into(), self.offenses(&format!("{ptr}/Offenses"), at + 24));
    }

    fn offenses(&mut self, ptr: &str, at: usize) -> Value {
        OFFENSES.iter().enumerate().map(|(i, key)| (key.to_string(), self.value(format!("{ptr}/{key}"), Leaf::Count(at + i * 2)))).collect::<Map<_, _>>().into()
    }

    /// The cars of the career and the ones kept for the other modes ("My Cars").
    fn cars(&mut self) -> [Vec<Value>; 2] {
        let d = self.d;
        let mut out = [vec![], vec![]];
        let used: Vec<usize> = (0..CAR.1).map(|i| CAR.0 + i * 20).take_while(|at| u16at(d, at + 18) == 0xCDCD).filter(|at| u32at(d, *at) != u32::MAX && matches!(u16at(d, at + 12), 2 | 4 | 66)).collect();
        for at in &used {
            let Some(model) = CARS.iter().find(|c| (c.0, c.1) == (u32at(d, at + 4), u32at(d, at + 8))) else { continue };
            let mine = u16at(d, at + 12) == 4;
            let list = if mine { "/My Cars" } else { "/Cars" };
            let ptr = format!("{list}/{}", out[usize::from(mine)].len());
            let mut car = Map::from_iter([("Car".to_string(), Value::from(model.2))]);
            let (part, slot) = (d[at + 16], usize::from(d[at + 17]));
            let record = RECORD.0 + slot * RECORD_SIZE;
            if !mine && slot < RECORD.1 && usize::from(d[record]) == slot && d[record + 1] == 0xCD && d[record + 7..record + 12] == [0, 0, 0, 0xCD, 0xCD] {
                self.record(&ptr, record, &mut car);
            }
            let parts = PART + usize::from(part).saturating_sub(31) * PART_SIZE;
            let own = used.iter().filter(|o| d[*o + 16] == part).count() == 1;
            if own && part >= 31 && parts + PART_SIZE <= RECORD.0 && d[parts + PART_SIZE - 4..parts + PART_SIZE] == [part, 0xCD, 0xCD, 0xCD] && model.3 != [0; 7] {
                let mut levels = Map::new();
                let mut junkman = Map::new();
                for (i, name) in PARTS.iter().enumerate() {
                    levels.insert(name.to_string(), self.value(format!("{ptr}/Upgrades/{name}"), Leaf::Level(parts + LEVELS + i * 4, model.3[i])));
                    junkman.insert(name.to_string(), self.value(format!("{ptr}/Junkman parts/{name}"), Leaf::Junkman(parts + JUNKMAN, i as u8)));
                }
                car.insert("Upgrades".into(), levels.into());
                car.insert("Junkman parts".into(), junkman.into());
            }
            out[usize::from(mine)].push(car.into());
        }
        out
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !looks(d) {
        return None;
    }
    let mut r = Reader { d, leaves: vec![] };
    let name: String = d[NAME..NAME + 8].iter().take_while(|b| **b != 0).map(|b| *b as char).collect();
    let bounty = bounty_at(d.len());
    let mut root = json!({ "Profile": {
        "Profile name": name,
        "Money": r.value("/Profile/Money".into(), Leaf::Money),
        "Bounty of past cars": r.value("/Profile/Bounty of past cars".into(), Leaf::Bounty(bounty)),
    }});
    root["Offenses of past cars"] = r.offenses("/Offenses of past cars", bounty + 8);
    if d.len() == PC {
        let [cars, mine] = r.cars();
        root["Cars"] = cars.into();
        root["My Cars"] = mine.into();
        let kinds = MARKERS.iter().map(|&(kind, name)| (name.to_string(), r.value(format!("/Reward markers/{name}"), Leaf::Marker(kind))));
        root["Reward markers"] = kinds.collect::<Map<_, _>>().into();
        root["Profile"]["Total bounty"] = all_bounties(&root).into();
        if (1..=15).contains(&d[RANK]) {
            root["Profile"]["Blacklist rival"] = d[RANK].into();
        }
    }
    let edit: HashMap<String, usize> = r.leaves.iter().enumerate().map(|(i, l)| (l.1.clone(), i)).collect();
    let backend = B { data: d.to_vec(), leaves: r.leaves };
    Some(TreeDoc::new(root, edit, KIND, Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seal(d: &mut [u8]) {
        d[..4].copy_from_slice(b"20CM");
        let h = hash(d);
        let n = d.len();
        d[n - 16..].copy_from_slice(&h);
        for (at, from, to) in crcs(n) {
            let c = crc(&d[from..to]);
            put(d, at, &c.to_le_bytes());
        }
    }

    /// One career car (a Supra in slot 2, parts 31) and three reward markers.
    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; PC];
        put(&mut d, NAME, b"Razor\0");
        put(&mut d, MONEY, &500u32.to_le_bytes());
        d[RANK] = 12;
        put(&mut d, CAR.0, &86u32.to_le_bytes());
        put(&mut d, CAR.0 + 4, &0x66F1_3434u32.to_le_bytes());
        put(&mut d, CAR.0 + 8, &0x66F1_3434u32.to_le_bytes());
        put(&mut d, CAR.0 + 12, &[2, 0, 0, 0, 31, 2, 0xCD, 0xCD]);
        put(&mut d, PART + PART_SIZE - 4, &[31, 0xCD, 0xCD, 0xCD]);
        put(&mut d, RECORD.0 + 2 * RECORD_SIZE, &[2, 0xCD, 5, 0, 0, 0, 2, 0, 0, 0, 0xCD, 0xCD]);
        put(&mut d, RECORD.0 + 2 * RECORD_SIZE + 16, &1000u32.to_le_bytes());
        for i in 0..3 {
            put(&mut d, MARKER.0 + i * 12, &[21, 0, 0, 0, 0, 0, 0, 0, 1]);
        }
        seal(&mut d);
        d
    }

    #[test]
    fn edits_land_in_their_places() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Profile/Blacklist rival").unwrap(), 12);
        assert_eq!(doc.view.pointer("/Cars/0/Car").unwrap(), "Toyota Supra");
        assert!(doc.set("/Cars/0/Upgrades/Brakes", Value::from(5)).is_err());
        for (ptr, v) in [
            ("/Profile/Money", json!(9_999_999)),
            ("/Cars/0/Bounty", json!(250_000)),
            ("/Cars/0/Heat level", json!(4.5)),
            ("/Cars/0/Upgrades/Brakes", json!(4)),
            ("/Cars/0/Junkman parts/Nitrous", json!(true)),
            ("/Reward markers/Release car from impound", json!(1)),
            ("/Reward markers/Junkman engine", json!(2)),
        ] {
            doc.set(ptr, v).unwrap();
        }
        assert_eq!(doc.view.pointer("/Profile/Total bounty").unwrap(), 250_000);
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert!(crcs(PC).iter().all(|&(at, from, to)| u32at(&out, at) == crc(&out[from..to])));
        assert_eq!(u32at(&out, MONEY), 9_999_999);
        assert_eq!(u32at(&out, PART + LEVELS + 4), 4);
        assert_eq!(u32at(&out, PART + JUNKMAN), 1 << 6);
        assert_eq!((marker_count(&out, 21), marker_count(&out, 2)), (1, 2));
        let back = parse(&out).unwrap();
        assert_eq!(back.view, doc.view);
    }

    #[test]
    fn bounties_and_markers_have_a_total_limit() {
        let mut doc = parse(&sample()).unwrap();
        assert!(doc.set("/Profile/Bounty of past cars", json!(MAX_BOUNTY)).is_err());
        doc.set("/Profile/Bounty of past cars", json!(MAX_BOUNTY - 1000)).unwrap();
        for (_, name) in &MARKERS[..6] {
            doc.set(&format!("/Reward markers/{name}"), json!(10)).unwrap();
        }
        assert!(doc.set("/Reward markers/Spoiler", json!(1)).is_err());
    }

    #[test]
    fn the_crc_is_the_games() {
        assert_eq!(crc(b"123456789"), 0x7452_7081);
    }
}
