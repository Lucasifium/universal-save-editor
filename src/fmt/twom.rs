//! This War of Mine (`savedgames` and its `.alt` copy).
//!
//! The file is a zlib stream behind 16 bytes (what kind of file it is, a counter and the
//! unpacked size), with a CRC-32 of everything from the size on at the end. Inside are texts
//! (byte 1, the text, a zero byte) between fixed-size values, without any index, so the two
//! things this module edits are found by their shape:
//!
//! - A survivor is an object named `Dweller_<role>*<number>` with two lists of states: the ones
//!   now and the ones before. A state is its name, a float, its stage, the stage before, how
//!   often it changed, the day of the last change and a flag.
//! - The shelter's storage is the last list of items before the table of places to scavenge: the
//!   number of kinds, then for each its name, how many there are, and a float and a byte for
//!   every single one (the wear of a tool, -1 for anything that doesn't wear).

use crate::tree::{Backend, Patches, TreeDoc};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "This War of Mine save";
/// Where the size of the first part (the shelter and the places) is kept.
const SIZE_AT: usize = 5;
/// A state's name is followed by this many bytes.
const STATE: usize = 21;
const MOST: i64 = 999;
const LIMIT: u32 = 256 << 20;

/// Items that lie in the storage by the piece and don't wear, so any number can be set.
const ITEMS: &[&str] = &[
    "Ammo", "Bandages", "Book", "CannedFood", "Cigarette", "Coffee", "ElectricParts", "Filter", "GunPowder", "HeaterFuel", "HerbalMeds", "HomeGrownTobacco", "Hooch",
    "Joint", "LockPick", "Materials", "MedIngredients", "Meds", "Parts", "PistolShells", "Plants", "QualityJoint", "RawFood", "SawBlade", "Sugar", "Tobacco",
    "TradingItem", "Vegetables", "Water", "WeaponParts", "Wood",
];
const STATES: &[(&str, &str)] = &[("Hunger", "Hungry"), ("Illness", "Sick"), ("Wounds", "Wounded"), ("Tiredness", "Tired")];

fn crc(d: &[u8]) -> u32 {
    d.iter().fold(0, |c, b| (0..8).fold(c ^ (u32::from(*b) << 24), |c, _| (c << 1) ^ (0x04C1_1DB7 & (c >> 31).wrapping_neg())))
}

/// The bytes in front of the unpacked size, and the unpacked data.
pub fn open(d: &[u8]) -> Option<([u8; 12], Vec<u8>)> {
    let (rest, sum) = d.split_last_chunk::<4>()?;
    let size = u32_at(rest, 12)?;
    let packed = rest.get(16..).filter(|z| z.first() == Some(&0x78))?;
    if size > LIMIT || crc(&rest[12..]) != u32::from_le_bytes(*sum) {
        return None;
    }
    let mut out = vec![];
    ZlibDecoder::new(packed).take(u64::from(size) + 1).read_to_end(&mut out).ok()?;
    (out.len() == size as usize).then_some((d[..12].try_into().ok()?, out))
}

pub fn pack(head: &[u8; 12], d: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = head.to_vec();
    out.extend(u32::try_from(d.len()).map_err(|e| e.to_string())?.to_le_bytes());
    let mut z = ZlibEncoder::new(out, Compression::default());
    z.write_all(d).map_err(|e| e.to_string())?;
    let mut out = z.finish().map_err(|e| e.to_string())?;
    let sum = crc(&out[12..]);
    out.extend(sum.to_le_bytes());
    Ok(out)
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn f32_at(d: &[u8], at: usize) -> Option<f32> {
    u32_at(d, at).map(f32::from_bits)
}

fn find(d: &[u8], what: &[u8], from: usize) -> Option<usize> {
    super::find_bytes(d.get(from..)?, what).map(|i| from + i)
}

/// The text at `at` and where it ends.
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let d = d.get(at..)?.strip_prefix(&[1])?;
    let n = d.iter().take(100).position(|b| *b == 0)?;
    let s = std::str::from_utf8(&d[..n]).ok().filter(|s| !s.is_empty() && !s.contains(|c: char| c.is_control()))?;
    Some((s, at + n + 2))
}

#[derive(Clone, Debug)]
struct Stack {
    id: String,
    /// Where the count is.
    count: usize,
    /// The float and the byte of every piece.
    pieces: Range<usize>,
    start: usize,
}

/// The item list at `at`: its stacks and where it ends.
fn stacks(d: &[u8], at: usize) -> Option<(Vec<Stack>, usize)> {
    let n = u32_at(d, at).filter(|n| (1..=500).contains(n))?;
    let mut p = at + 4;
    let mut all = vec![];
    for _ in 0..n {
        let (id, count) = text(d, p)?;
        let pieces = u32_at(d, count).filter(|n| (1..=100_000).contains(n))? as usize;
        let (from, end) = (count + 4, count + 4 + pieces * 5);
        if d.get(from..end)?.chunks_exact(5).any(|c| !matches!(f32_at(c, 0), Some(f) if f == -1.0 || (0.0..=1000.0).contains(&f))) {
            return None;
        }
        all.push(Stack { id: id.into(), count, pieces: from..end, start: p });
        p = end;
    }
    Some((all, p))
}

/// The shelter's storage: where its number of kinds is, the stacks and the end.
fn storage(d: &[u8]) -> Option<(usize, Vec<Stack>, usize)> {
    // The list, no more objects, two empty links, the number of places, a flag, a byte.
    let places = find(d, b"\x01!CURRENT/", 0)?;
    let end = places.checked_sub(21)?;
    if d[end..end + 12] != [0, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255] {
        return None;
    }
    let from = d[..end].windows(9).rposition(|w| w == b"\x01Default\0")?;
    (from + 9..end).find_map(|at| stacks(d, at).filter(|(_, e)| *e == end).map(|(s, _)| (at, s, end)))
}

#[derive(Clone, Debug)]
enum Leaf {
    /// Both copies of a state, and its value now.
    State([usize; 2], i64),
    Held(Stack),
    Missing(&'static str),
}

#[derive(Clone, Debug)]
struct Twom {
    data: Arc<Vec<u8>>,
    leaves: Vec<Leaf>,
    /// Where the number of kinds in the storage is, and where the list ends.
    list: Option<(usize, usize)>,
}

fn wears(s: &Stack, d: &[u8]) -> bool {
    !ITEMS.contains(&s.id.as_str()) || f32_at(d, s.pieces.start) != Some(-1.0)
}

impl Backend for Twom {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let d = &self.data;
        let mut p = Patches::default();
        let (mut kinds, mut added, mut grown) = (0i64, vec![], 0i64);
        for (i, v) in changes {
            let n = v.as_i64().ok_or("expected a whole number")?;
            match &self.leaves[*i] {
                Leaf::State(at, now) if n != *now => at.iter().for_each(|at| p.add(*at, at + 8, vec![0; 8])),
                Leaf::State(..) => {}
                Leaf::Held(s) if n == 0 => {
                    p.add(s.start, s.pieces.end, vec![]);
                    grown -= (s.pieces.end - s.start) as i64;
                    kinds -= 1;
                }
                Leaf::Held(s) => {
                    let had = (s.pieces.len() / 5) as i64;
                    p.add(s.count, s.count + 4, (n as u32).to_le_bytes().to_vec());
                    if n < had {
                        p.add(s.pieces.start + n as usize * 5, s.pieces.end, vec![]);
                    } else {
                        p.add(s.pieces.end, s.pieces.end, d[s.pieces.end - 5..s.pieces.end].repeat((n - had) as usize));
                    }
                    grown += (n - had) * 5;
                }
                Leaf::Missing(_) if n == 0 => {}
                Leaf::Missing(id) => {
                    added.extend([&[1], id.as_bytes(), &[0], &(n as u32).to_le_bytes()].concat());
                    let piece = [&(-1f32).to_le_bytes()[..], &[0xF8]].concat();
                    added.extend(piece.repeat(n as usize));
                    kinds += 1;
                }
            }
        }
        if let Some((at, end)) = self.list.filter(|_| kinds != 0 || grown != 0 || !added.is_empty()) {
            let resized = |at: usize, by: i64| u32::try_from(i64::from(u32_at(d, at).unwrap_or(0)) + by).map(|n| n.to_le_bytes().to_vec()).map_err(|e| e.to_string());
            p.add(SIZE_AT, SIZE_AT + 4, resized(SIZE_AT, grown + added.len() as i64)?);
            p.add(at, at + 4, resized(at, kinds)?);
            p.add(end, end, added);
        }
        p.apply(d)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let n = v.as_i64().ok_or("must be a whole number")?;
        match &self.leaves[leaf] {
            Leaf::State(_, now) if n == 0 || n == *now => Ok(()),
            Leaf::State(..) => Err("can only be set to 0".into()),
            Leaf::Held(s) if n == 0 && wears(s, &self.data) => Err(format!("must be between 1 and {MOST}")),
            Leaf::Held(s) if n == (s.pieces.len() / 5) as i64 => Ok(()),
            _ if (0..=MOST).contains(&n) => Ok(()),
            _ => Err(format!("must be between 0 and {MOST}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// Every name the diary gives, by the id written after it.
fn names(d: &[u8]) -> HashMap<&[u8], &str> {
    let mut all = HashMap::new();
    let mut p = 0;
    while p < d.len() {
        match text(d, p) {
            Some((name, end)) => {
                if let Some(id) = d.get(end..end + 16).filter(|id| id.iter().filter(|b| **b == 0).count() < 4) {
                    all.entry(id).or_insert(name);
                }
                p = end;
            }
            None => p += 1,
        }
    }
    all
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let first = SIZE_AT + 4 + u32_at(d, SIZE_AT)? as usize;
    if d[..SIZE_AT] != [1, 0, 0, 0, 1] || first > d.len() {
        return None;
    }
    let names = names(&d[first..]);
    let mut leaves = vec![];
    let mut editable = HashMap::new();
    let mut survivors = Map::new();
    let mut from = 0;
    while let Some(at) = find(&d[..first], b"\x01Dweller_", from) {
        from = at + 9;
        let Some((role, end)) = text(d, at).and_then(|(s, end)| Some((s.strip_prefix("Dweller_")?.split_once('*')?.0, end))) else { continue };
        let next = find(&d[..first], b"\x01Dweller_", from).unwrap_or(first);
        let own = &d[end..next.min(end + 6000)];
        // The survivor's own id is a little in front of the object's name.
        let id = d[at.saturating_sub(300)..at].windows(16).find_map(|w| names.get(w).copied());
        let key = format!("{}", survivors.len() + 1);
        let mut row = json!({ "Name": id.unwrap_or(role) });
        for (label, state) in STATES {
            let tag = [&[1], state.as_bytes(), &[0]].concat();
            let Some(a) = find(own, &tag, 0) else { break };
            let Some(b) = find(own, &tag, a + 1) else { break };
            let both = [end + a + tag.len(), end + b + tag.len()];
            let Some(now) = f32_at(d, both[0]).filter(|n| (0.0..=100.0).contains(n) && both[1] + STATE <= next) else { break };
            let now = now.ceil() as i64;
            row[label] = json!(now);
            editable.insert(format!("/Survivors/{key}/{label}"), leaves.len());
            leaves.push(Leaf::State(both, now));
        }
        if row.as_object().is_some_and(|r| r.len() == STATES.len() + 1) {
            survivors.insert(key, row);
        }
    }
    let list = storage(&d[..first]);
    let mut items = Map::new();
    if let Some((_, held, _)) = &list {
        for s in held {
            editable.insert(format!("/Storage/{}", crate::tree::esc(&s.id)), leaves.len());
            items.insert(s.id.clone(), json!(s.pieces.len() / 5));
            leaves.push(Leaf::Held(s.clone()));
        }
        for id in ITEMS.iter().filter(|id| !held.iter().any(|s| s.id == **id)) {
            editable.insert(format!("/Storage/{id}"), leaves.len());
            items.insert(id.to_string(), json!(0));
            leaves.push(Leaf::Missing(id));
        }
        items.sort_keys();
    }
    if survivors.is_empty() && items.is_empty() {
        return None;
    }
    let view = json!({ "Survivors": survivors, "Storage": items });
    let backend = Twom { data: Arc::new(d.to_vec()), leaves, list: list.map(|(at, _, end)| (at, end)) };
    Some(TreeDoc::new(view, editable, KIND, Box::new(backend)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Vec<u8> {
        [&[1], s.as_bytes(), &[0]].concat()
    }

    fn sample() -> Vec<u8> {
        let id: Vec<u8> = (7..23).collect();
        let states = |hungry: f32| -> Vec<u8> {
            STATES.iter().flat_map(|(_, s)| [t(s), if *s == "Hungry" { hungry } else { 0.0 }.to_le_bytes().to_vec(), vec![1, 0, 0, 0, 2, 0, 0, 0], vec![0; 9]].concat()).collect()
        };
        let stack = |id: &str, wear: &[f32]| [t(id), (wear.len() as u32).to_le_bytes().to_vec(), wear.iter().flat_map(|w| [&w.to_le_bytes()[..], &[0xF7]].concat()).collect()].concat();
        let shelter = [
            vec![0; 4], id.clone(), vec![0; 40], t("Dweller_Cook*12"), vec![0; 8], states(30.0), vec![0; 6], states(45.5), t("Default"), vec![0; 6],
            3u32.to_le_bytes().to_vec(), stack("Parts", &[-1.0; 4]), stack("Knife", &[7.5]), stack("Water", &[-1.0; 2]),
            vec![0, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 1, 0, 0, 0, 255, 15, 0, 0, 0], t("!CURRENT/001_house"), vec![0; 4],
        ].concat();
        [vec![1, 0, 0, 0, 1], (shelter.len() as u32).to_le_bytes().to_vec(), shelter, t("KosovoDiaryEntryDwellerHungry"), vec![9; 20], t("Anna"), id, vec![0; 12]].concat()
    }

    #[test]
    fn packs_and_opens() {
        let head = *b"\x01\x02\x03\x04\x05\x06\x07\x08\x2A\0\0\0";
        let d = pack(&head, &sample()).unwrap();
        assert_eq!(open(&d), Some((head, sample())));
        let mut bad = d.clone();
        bad[30] ^= 1;
        assert!(open(&bad).is_none() && open(&d[..18]).is_none() && open(b"").is_none());
    }

    #[test]
    fn heals_and_fills_the_storage() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Survivors/1"), Some(&json!({ "Name": "Anna", "Hunger": 30, "Illness": 0, "Wounds": 0, "Tiredness": 0 })));
        assert_eq!((doc.view.pointer("/Storage/Parts"), doc.view.pointer("/Storage/Meds")), (Some(&json!(4)), Some(&json!(0))));
        assert!(doc.set("/Survivors/1/Hunger", json!(50)).is_err());
        assert!(doc.set("/Storage/Knife", json!(0)).is_err() && doc.set("/Storage/Wood", json!(1000)).is_err());
        for (path, n) in [("/Survivors/1/Hunger", 0), ("/Storage/Parts", 9), ("/Storage/Knife", 2), ("/Storage/Water", 0), ("/Storage/Meds", 3), ("/Storage/Wood", 200)] {
            doc.set(path, json!(n)).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(*back.view, *doc.view);
        let mut fewer = back;
        fewer.set("/Storage/Parts", json!(1)).unwrap();
        fewer.set("/Storage/Wood", json!(0)).unwrap();
        fewer.set("/Storage/Meds", json!(0)).unwrap();
        fewer.set("/Storage/Knife", json!(1)).unwrap();
        fewer.set("/Storage/Water", json!(2)).unwrap();
        assert_eq!(*parse(&fewer.to_bytes().unwrap()).unwrap().view, *fewer.view);
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
