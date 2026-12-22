//! Forager (4.1 and later): `Data.cin`, one save slot's player, money and inventory.
//!
//! The file starts with `cndr`, a version, the number of parts, and for each part its tag, size
//! and place. A part that starts with 0x78 is packed with zlib. `KEY` lists the value names with
//! their types, and the other parts hold values as (key number, value) pairs. How the types are
//! numbered was learned from the MIT-licensed forager-coop.

use crate::tree::{Backend, TreeDoc};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Forager save";
/// Above any amount a long game reaches, and well inside what the game's numbers hold.
const MOST_COINS: i64 = 999_999_999;
const MOST_ITEMS: i64 = 999_999;
/// A part never unpacks to more than this (real ones are under 100 KB).
const LIMIT: u64 = 64 << 20;

#[derive(Debug)]
struct Part {
    /// Where its size and place are written in the file.
    entry: usize,
    at: Range<usize>,
    data: Vec<u8>,
    packed: bool,
}

/// One value the way it's stored: the bytes it takes up in an unpacked part.
#[derive(Clone, Debug)]
struct Spot {
    at: Range<usize>,
    kind: u8,
}

#[derive(Debug)]
struct Node {
    spot: Spot,
    value: Kept,
}

#[derive(Debug)]
enum Kept {
    Number(f64),
    Text(String),
    List(Vec<Node>),
    Other,
}

struct Reader<'a> {
    d: &'a [u8],
    p: usize,
    keys: &'a [(String, u8)],
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let b = self.d.get(self.p..self.p.checked_add(n)?)?;
        self.p += n;
        Some(b)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<usize> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?).into())
    }
    fn value(&mut self, kind: u8, depth: u8) -> Option<Node> {
        let start = self.p;
        let value = match kind {
            1 | 10 => Kept::Number(self.u8()?.into()),
            2 => Kept::Number((self.u8()? as i8).into()),
            3 => Kept::Number(self.u16()? as f64),
            4 => Kept::Number((self.u16()? as u16 as i16).into()),
            5 => Kept::Number(u32::from_le_bytes(self.take(4)?.try_into().ok()?).into()),
            6 => Kept::Number(i32::from_le_bytes(self.take(4)?.try_into().ok()?).into()),
            7 => self.take(2).map(|_| Kept::Other)?,
            8 => Kept::Number(f32::from_le_bytes(self.take(4)?.try_into().ok()?).into()),
            9 => Kept::Number(f64::from_le_bytes(self.take(8)?.try_into().ok()?)),
            12 => self.take(8).map(|_| Kept::Other)?,
            11 | 18 => {
                let len = self.d.get(self.p..)?.iter().position(|b| *b == 0)?;
                let s = String::from_utf8(self.take(len)?.to_vec()).ok()?;
                self.p += 1;
                Kept::Text(s)
            }
            16 if depth < 4 => {
                let kind = self.u8()?;
                let n = self.u16()?;
                Kept::List((0..n).map(|_| self.value(kind, depth + 1)).collect::<Option<_>>()?)
            }
            17 if depth < 4 => {
                for _ in 0..self.u16()? {
                    for _ in 0..self.u8()? {
                        self.pair(depth + 1)?;
                    }
                }
                Kept::Other
            }
            19 => {
                let bits = self.u16()?;
                self.take(bits.div_ceil(8)).map(|_| Kept::Other)?
            }
            _ => return None,
        };
        // The zero that ends a text isn't part of it.
        let end = self.p - usize::from(matches!(value, Kept::Text(_)));
        Some(Node { spot: Spot { at: start..end, kind }, value })
    }
    fn pair(&mut self, depth: u8) -> Option<(String, Node)> {
        let key = self.u16()?;
        let (name, kind) = self.keys.get(key)?.clone();
        Some((name, self.value(kind, depth)?))
    }
}

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn parts(d: &[u8]) -> Option<Vec<([u8; 4], Part)>> {
    let n = u16::from_le_bytes(d.strip_prefix(b"cndr")?.get(2..4)?.try_into().ok()?);
    let mut end = 10 + 12 * usize::from(n);
    // How much all the parts together may still unpack to.
    let mut left = LIMIT;
    (0..usize::from(n))
        .map(|i| {
            let entry = 10 + 12 * i;
            let (size, at) = (u32_at(d, entry + 4)?, u32_at(d, entry + 8)?);
            // The parts follow one another with nothing in between.
            if at != end {
                return None;
            }
            end = at.checked_add(size)?;
            let raw = d.get(at..end)?;
            let packed = raw.first() == Some(&0x78);
            let mut data = vec![];
            if packed {
                let n = ZlibDecoder::new(raw).take(left + 1).read_to_end(&mut data).ok()?;
                left = left.checked_sub(n as u64)?;
            } else {
                data = raw.to_vec();
            }
            Some((d[entry..entry + 4].try_into().ok()?, Part { entry, at: at..end, data, packed }))
        })
        .collect::<Option<Vec<_>>>()
        .filter(|_| end == d.len())
}

fn keys(d: &[u8]) -> Option<Vec<(String, u8)>> {
    let mut r = Reader { d, p: 4, keys: &[] };
    (0..u32_at(d, 0)?)
        .map(|_| match r.value(11, 0)?.value {
            Kept::Text(name) if name.len() <= 256 => Some((name, r.u8()?)),
            _ => None,
        })
        .collect()
}

#[derive(Clone, Debug)]
struct Leaf {
    part: usize,
    spot: Spot,
    least: i64,
    most: i64,
}

#[derive(Clone, Debug)]
struct Forager {
    data: Arc<Vec<u8>>,
    parts: Arc<Vec<Part>>,
    leaves: Vec<Leaf>,
}

impl Leaf {
    fn encode(&self, v: &Value) -> Result<Vec<u8>, String> {
        let n = v.as_i64().ok_or("expected a whole number")?;
        Ok(match self.spot.kind {
            1 | 2 | 10 => vec![n as u8],
            3 | 4 => (n as u16).to_le_bytes().to_vec(),
            5 | 6 => (n as u32).to_le_bytes().to_vec(),
            8 => (n as f32).to_le_bytes().to_vec(),
            9 => (n as f64).to_le_bytes().to_vec(),
            _ => n.to_string().into_bytes(),
        })
    }
}

impl Backend for Forager {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut edits: Vec<Vec<(Range<usize>, Vec<u8>)>> = vec![vec![]; self.parts.len()];
        for (i, v) in changes {
            let leaf = &self.leaves[*i];
            edits[leaf.part].push((leaf.spot.at.clone(), leaf.encode(v)?));
        }
        let mut out = self.data[..self.parts[0].at.start].to_vec();
        for (part, mut edits) in self.parts.iter().zip(edits) {
            let at = out.len();
            if edits.is_empty() {
                out.extend_from_slice(&self.data[part.at.clone()]);
            } else {
                // From the back, so the places in front stay where they are.
                edits.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
                let mut data = part.data.clone();
                for (r, bytes) in edits {
                    data.splice(r, bytes);
                }
                if part.packed {
                    let mut z = ZlibEncoder::new(&mut out, Compression::default());
                    z.write_all(&data).and_then(|()| z.finish().map(|_| ())).map_err(|e| e.to_string())?;
                } else {
                    out.extend_from_slice(&data);
                }
            }
            let size = out.len() - at;
            out[part.entry + 4..part.entry + 8].copy_from_slice(&(size as u32).to_le_bytes());
            out[part.entry + 8..part.entry + 12].copy_from_slice(&(at as u32).to_le_bytes());
        }
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Leaf { least, most, .. } = self.leaves[leaf];
        match v.as_i64() {
            Some(n) if (least..=most).contains(&n) => Ok(()),
            _ => Err(format!("must be a whole number between {least} and {most}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// Item names. An id is the name in small letters with nothing between the words.
const ITEMS: &str = "Ana's Delight|Animal Feed|Animal Lure|Arrow|Atomic Bomb|Bed|Beet|Beet Seeds|Beet Sigil|Beet Statue|\
    Bench|Berry|Berry Seeds|Blood Fury Cocktail|Bomb|Bone|Bottle|Bottled Fairy|Bottled Oil|Bottled Rainbow|Bottled Water|\
    Bread|Brick|Brick Floor|Brick Gate|Brick Wall|Builder Scroll|Cactus Fruit|Cinderbloom|Citrus|Coal|Cooked Fish|\
    Cooked Meat|Cosmic Floor|Cosmic Gate|Cosmic Wall|Cotton|Cotton Seeds|Crystal|Demon Horn|Demon Scroll|Display Case|\
    Druid Scroll|Egg|Electronic Floor|Electronic Gate|Electronic Wall|Electronics|EMP Grenade|Fairy Statue|Fence|Fiber|\
    Fiberglass|Fish|Flour|Flower|Flower Pot|Gate|Glass|Glass Floor|Glass Gate|Glass Wall|Gold Ingot|Gold Ore|Great Skull|\
    Greedy Mixture|Healing Potion|Hide|Hot Pepper|Iron Floor|Iron Gate|Iron Ingot|Iron Ore|Iron Wall|Jelly|Key|Landfill|\
    Lavender|Leather|Legendary Gem|Locomotive|Mandragora|Meat|Meat Skewer|Milk|Miner Scroll|Nightshade|Nuclear Fuel Cell|\
    Nuclear Machinery|Obsidian|Oil|Paper|Pepper Seeds|Plastic|Plastic Floor|Plastic Gate|Plastic Wall|Poop|Pumpkin|\
    Pumpkin Seeds|Railroad|Road|Royal Clothing|Royal Floor|Royal Gate|Royal Steel|Royal Wall|Sage Scroll|Sand|Signpost|\
    Skull Sigil|Slime Floor|Slime Gate|Slime Sigil|Slime Wall|Spike Trap|Spirit Orb|Spirit Crystal|Star Scroll|Steel|\
    Steel Floor|Steel Gate|Steel Wall|Stone|Stone Floor|Stone Gate|Stone Wall|Thread|Throne|Thunder Strike|Torch|\
    Toxic Sigil|Toxic Sludge|Training Dummy|Treat|Tree Sapling|Uranium|Void Floor|Void Gate|Void Portal|Void Steel|\
    Void Stone|Void Wall|Wheat|Wheat Seeds|Wizard Scroll|Wood|Wool";

fn item_name(id: &str) -> String {
    // Other makers' items start with the name of their mod instead.
    let id = id.strip_prefix("Forager.").unwrap_or(id);
    let plain = |name: &str| name.to_lowercase().replace([' ', '\''], "");
    ITEMS.split('|').find(|name| plain(name) == id).map_or_else(|| id.to_string(), String::from)
}

/// The most a kind of value can hold.
fn most_of(kind: u8) -> i64 {
    match kind {
        1 | 10 => u8::MAX.into(),
        2 => i8::MAX.into(),
        3 => u16::MAX.into(),
        4 => i16::MAX.into(),
        5 => u32::MAX.into(),
        6 => i32::MAX.into(),
        _ => i64::MAX,
    }
}

fn shown(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        json!(n as i64)
    } else {
        crate::tree::num(n)
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let parts = parts(d)?;
    let keys = keys(&parts.iter().find(|(tag, _)| tag.starts_with(b"KEY"))?.1.data)?;
    let mut all: HashMap<String, (usize, Node)> = HashMap::new();
    for (i, (tag, part)) in parts.iter().enumerate() {
        if tag.starts_with(b"GLO") || tag.starts_with(b"CHA") {
            let mut r = Reader { d: &part.data, p: 0, keys: &keys };
            while r.p < part.data.len() {
                let (name, node) = r.pair(0)?;
                all.insert(name, (i, node));
            }
        }
    }
    let number = |key: &str| match all.get(key).map(|(_, n)| &n.value) {
        Some(Kept::Number(n)) => Some(*n),
        Some(Kept::Text(s)) => s.parse().ok(),
        _ => None,
    };
    let mut leaves = vec![];
    let mut editable = HashMap::new();
    let mut add = |path: String, part: usize, node: &Node, least: i64, most: i64| -> Option<Value> {
        let n: f64 = match &node.value {
            Kept::Number(n) => *n,
            Kept::Text(s) => s.parse().ok()?,
            _ => return None,
        };
        editable.insert(path, leaves.len());
        leaves.push(Leaf { part, spot: node.spot.clone(), least, most: most.min(most_of(node.spot.kind)) });
        Some(shown(n))
    };

    // A coin can come in fractions (skills multiply the price of what is sold).
    let mut money = Map::new();
    for (label, key) in [("Coins", "Coins"), ("Coins in the bank", "BankCoins")] {
        let (part, node) = all.get(key)?;
        money.insert(label.into(), add(format!("/Money/{label}"), *part, node, 0, MOST_COINS)?);
    }
    let mut player = Map::new();
    for (label, key, most) in [("Health", "HP", number("MaxHP")?), ("Energy", "Energy", number("MaxEnergy")?), ("Skill points", "PlayerPoints", (64.0 - number("SkillsLearned")?).max(0.0))] {
        let (part, node) = all.get(key)?;
        let value = if most >= 1.0 { add(format!("/Player/{label}"), *part, node, i64::from(key == "HP"), most as i64) } else { number(key).map(shown) };
        player.insert(label.into(), value?);
    }
    for (label, key) in [("Level", "PlayerLevel"), ("Skills learned", "SkillsLearned"), ("Feats done", "FeatsCompleted"), ("Chests opened", "ChestsOpened"), ("Deaths", "DeathCount")] {
        player.insert(label.into(), shown(number(key)?));
    }

    let (_, names) = all.get("InventoryData")?;
    let (part, counts) = all.get("InventoryCounts")?;
    let (Kept::List(names), Kept::List(counts)) = (&names.value, &counts.value) else { return None };
    let mut inventory = Map::new();
    for (i, (name, count)) in names.iter().zip(counts).enumerate() {
        let Kept::Text(id) = &name.value else { return None };
        if id == "." {
            continue;
        }
        let row = format!("Slot {}", i + 1);
        let n = add(format!("/Inventory/{row}/Count"), *part, count, 1, MOST_ITEMS)?;
        inventory.insert(row, json!({ "Item": item_name(id), "Count": n }));
    }
    let view = json!({ "Player": player, "Money": money, "Inventory": inventory });
    let backend = Forager { data: Arc::new(d.to_vec()), parts: Arc::new(parts.into_iter().map(|p| p.1).collect()), leaves };
    Some(TreeDoc::new(view, editable, KIND, Box::new(backend)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let names: &[(&str, u8)] = &[
            ("Coins", 11), ("BankCoins", 11), ("PlayerPoints", 5), ("SkillsLearned", 1), ("PlayerLevel", 5), ("FeatsCompleted", 1), ("ChestsOpened", 1),
            ("DeathCount", 3), ("HP", 1), ("MaxHP", 1), ("Energy", 8), ("MaxEnergy", 8), ("InventoryData", 16), ("InventoryCounts", 16), ("LandsOwned", 19), ("Bundles", 17),
        ];
        let mut key = (names.len() as u32).to_le_bytes().to_vec();
        names.iter().for_each(|(n, t)| key.extend([n.as_bytes(), &[0, *t]].concat()));
        let pair = |i: u16, v: &[u8]| [&i.to_le_bytes()[..], v].concat();
        let glo = [
            pair(0, b"150.50\0"), pair(1, b"20\0"), pair(2, &[1, 0, 0, 0]), pair(3, &[4]), pair(4, &[6, 0, 0, 0]), pair(5, &[2]), pair(6, &[3]), pair(7, &[1, 0]),
            pair(14, &[9, 0, 0xFF, 1]), pair(15, &[1, 0, 1, 3, 0, 7]),
        ];
        let cha = [
            pair(8, &[3]), pair(9, &[4]), pair(10, &50f32.to_le_bytes()), pair(11, &60f32.to_le_bytes()),
            pair(12, b"\x0B\x03\0Forager.royalsteel\0.\0Mod.thing\0"), pair(13, b"\x12\x03\x0012\x000\x007\0"),
        ];
        let pack = |d: &[u8]| {
            let mut z = ZlibEncoder::new(vec![], Compression::default());
            z.write_all(d).unwrap();
            z.finish().unwrap()
        };
        let parts = [(b"KEY\0", pack(&key)), (b"INFO", b"\0\x004.1.8\0".to_vec()), (b"GLO\0", pack(&glo.concat())), (b"CHA\0", pack(&cha.concat())), (b"MOD\0", vec![])];
        let mut out = [&b"cndr\x03\0"[..], &[parts.len() as u8, 0, 0, 0]].concat();
        let mut at = out.len() + 12 * parts.len();
        for (tag, d) in &parts {
            out.extend([&tag[..], &(d.len() as u32).to_le_bytes(), &(at as u32).to_le_bytes()].concat());
            at += d.len();
        }
        parts.iter().for_each(|(_, d)| out.extend(d));
        out
    }

    #[test]
    fn edits_reach_every_kind_of_value() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Money/Coins"), Some(&json!(150.5)));
        assert_eq!(doc.view.pointer("/Inventory/Slot 1"), Some(&json!({ "Item": "Royal Steel", "Count": 12 })));
        assert_eq!(doc.view.pointer("/Inventory/Slot 3/Item"), Some(&json!("Mod.thing")));
        assert!(doc.view.pointer("/Inventory/Slot 2").is_none());
        for (path, n) in [("/Money/Coins", 1_000_000), ("/Player/Health", 4), ("/Player/Energy", 60), ("/Player/Skill points", 10), ("/Inventory/Slot 3/Count", 99_999)] {
            doc.set(path, json!(n)).unwrap();
        }
        assert!(doc.set("/Player/Health", json!(5)).is_err() && doc.set("/Inventory/Slot 1/Count", json!(0)).is_err());
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(*back.view, *doc.view);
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
