//! Subnautica's `scene-objects.bin`: the player's health, food and water, the inventory, the
//! charge of the batteries carried and the blueprints learned.
//!
//! The file is protobuf-net output. Every message is written with its length in front, so an
//! edit that changes a size also changes each length around it. The class id of an item says
//! what it is; `data/subnautica_items.tsv` gives the name and how many cells it takes.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Subnautica player";
/// The inventory is 6 cells wide and 8 high.
pub const CELLS: usize = 48;
pub const EMPTY: &str = "Empty";
pub const LEARNED: &str = "Learned";
const NOT_LEARNED: &str = "Not learned";

struct Item {
    class: &'static str,
    cells: usize,
    /// A one-cell material or supply that keeps nothing in the save but what it is.
    plain: bool,
    name: &'static str,
}

fn items() -> &'static [Item] {
    static ITEMS: OnceLock<Vec<Item>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        let row = |l: &'static str| {
            let mut f = l.split('\t');
            Some(Item { class: f.next()?, cells: f.next()?.parse().ok()?, plain: f.next()? == "a", name: f.next()? })
        };
        packed_text!("fmt/data/subnautica_items.tsv").lines().filter(|l| !l.starts_with('#')).filter_map(row).collect()
    })
}

fn item(class: &str) -> Option<&'static Item> {
    items().iter().find(|i| i.class == class)
}

fn blueprints() -> impl Iterator<Item = (u64, &'static str)> {
    include_str!("data/subnautica_blueprints.tsv").lines().filter_map(|l| {
        let (id, name) = l.split_once('\t')?;
        Some((id.parse().ok()?, name))
    })
}

/// The names that can be put in a cell, `first` in front.
fn plain_names(first: &[&str]) -> Arc<Vec<String>> {
    Arc::new(first.iter().copied().chain(items().iter().filter(|i| i.plain).map(|i| i.name)).map(String::from).collect())
}

fn varint(d: &[u8], at: &mut usize) -> Option<u64> {
    let mut n = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *d.get(*at)?;
        *at += 1;
        n |= u64::from(b & 0x7F) << shift;
        if b & 0x80 == 0 {
            return Some(n);
        }
    }
    None
}

fn put_varint(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

/// A length in the file and the bytes it covers.
#[derive(Clone, Debug, Default)]
struct Block {
    len_at: usize,
    body: Range<usize>,
}

/// The length-prefixed block at `at`, which ends by `end`.
fn block(d: &[u8], at: &mut usize, end: usize) -> Option<Block> {
    let len_at = *at;
    let n = usize::try_from(varint(d, at)?).ok()?;
    let stop = at.checked_add(n).filter(|&e| e <= end)?;
    let b = Block { len_at, body: *at..stop };
    *at = stop;
    Some(b)
}

enum Data {
    Number(u64),
    /// Where a 32-bit float sits.
    Float(usize),
    Bytes(Block),
}

struct Field {
    number: u64,
    data: Data,
    end: usize,
}

fn fields(d: &[u8], body: Range<usize>) -> Option<Vec<Field>> {
    let (mut at, mut out) = (body.start, vec![]);
    while at < body.end {
        let tag = varint(d, &mut at)?;
        let data = match tag & 7 {
            0 => Data::Number(varint(d, &mut at)?),
            1 => {
                at += 8;
                Data::Number(0)
            }
            2 => Data::Bytes(block(d, &mut at, body.end)?),
            5 => {
                at += 4;
                Data::Float(at - 4)
            }
            _ => return None,
        };
        if at > body.end {
            return None;
        }
        out.push(Field { number: tag >> 3, data, end: at });
    }
    Some(out)
}

fn float(f: &[Field], number: u64) -> Option<usize> {
    f.iter().find_map(|x| match x.data {
        Data::Float(at) if x.number == number => Some(at),
        _ => None,
    })
}

fn bytes(f: &[Field], number: u64) -> Option<&Block> {
    f.iter().find_map(|x| match &x.data {
        Data::Bytes(b) if x.number == number => Some(b),
        _ => None,
    })
}

fn text<'a>(d: &'a [u8], f: &[Field], number: u64) -> Option<&'a str> {
    std::str::from_utf8(&d[bytes(f, number)?.body.clone()]).ok()
}

/// `count` of a list header message.
fn count(d: &[u8], b: &Block) -> Option<usize> {
    match fields(d, b.body.clone())?.as_slice() {
        [] => Some(0),
        [Field { number: 1, data: Data::Number(n), .. }] => usize::try_from(*n).ok(),
        _ => None,
    }
}

/// A saved component: its type name and message.
struct Part<'a> {
    name: &'a str,
    block: Block,
}

struct Object<'a> {
    id: &'a str,
    class: &'a str,
    class_at: usize,
    parent: &'a str,
    parts: Vec<Part<'a>>,
}

/// One object: its header, how many components it has, then each component's name and message.
fn object<'a>(d: &'a [u8], at: &mut usize, end: usize) -> Option<Object<'a>> {
    let head = fields(d, block(d, at, end)?.body)?;
    let n = count(d, &block(d, at, end)?)?;
    let mut parts = vec![];
    for _ in 0..n {
        let name = text(d, &fields(d, block(d, at, end)?.body)?, 1)?;
        parts.push(Part { name, block: block(d, at, end)? });
    }
    let class = bytes(&head, 7).map_or(0..0, |b| b.body.clone());
    Some(Object { id: text(d, &head, 6)?, class_at: class.start, class: std::str::from_utf8(&d[class]).ok()?, parent: text(d, &head, 8).unwrap_or(""), parts })
}

/// A list of objects, as the inventory keeps its items.
fn objects<'a>(d: &'a [u8], body: &Range<usize>) -> Option<(Block, Vec<Object<'a>>)> {
    let mut at = body.start;
    let head = block(d, &mut at, body.end)?;
    let n = count(d, &head)?;
    let mut out = vec![];
    for _ in 0..n {
        out.push(object(d, &mut at, body.end)?);
    }
    (at == body.end).then_some((head, out))
}

struct Layout<'a> {
    /// The lengths around the player's components, outermost first.
    around: Vec<Block>,
    parts: Vec<Part<'a>>,
}

impl<'a> Layout<'a> {
    fn part(&self, d: &[u8], name: &str) -> Option<(&Block, Vec<Field>)> {
        let b = &self.parts.iter().find(|p| p.name == name)?.block;
        Some((b, fields(d, b.body.clone())?))
    }

    /// The bag's list of objects, and the lengths around it.
    fn bag(&self, d: &[u8]) -> Option<(Vec<Block>, Block)> {
        let (part, f) = self.part(d, "Inventory")?;
        let list = bytes(&f, 2)?.clone();
        let mut around = self.around.clone();
        around.extend([part.clone(), list.clone()]);
        Some((around, list))
    }
}

fn layout(d: &[u8]) -> Option<Layout<'_>> {
    let mut at = 0;
    let file = block(d, &mut at, d.len())?;
    if at != d.len() {
        return None;
    }
    for f in fields(d, file.body.clone())? {
        let Data::Bytes(entry) = f.data else { continue };
        let e = fields(d, entry.body.clone())?;
        if text(d, &e, 1) != Some("Player") {
            continue;
        }
        let payload = bytes(&e, 2)?.clone();
        let inner = bytes(&fields(d, payload.body.clone())?, 3)?.clone();
        let mut at = inner.body.start;
        let player = object(d, &mut at, inner.body.end)?;
        if at != inner.body.end {
            return None;
        }
        return Some(Layout { around: vec![file, entry, payload, inner], parts: player.parts });
    }
    None
}

pub fn looks(d: &[u8]) -> bool {
    let mut at = 0;
    d.len() > 200 && varint(d, &mut at).is_some_and(|n| n == (d.len() - at) as u64) && layout(d).is_some_and(|l| l.part(d, "Survival").is_some())
}

/// The items lying in the bag: those directly under its storage object.
fn in_bag<'o, 'a>(list: &'o [Object<'a>]) -> impl Iterator<Item = &'o Object<'a>> {
    let root = list.first().filter(|r| r.class.is_empty()).map(|r| r.id);
    list.iter().skip(1).filter(move |o| Some(o.parent) == root)
}

/// How many cells of the bag are free, when the size of everything in it is known.
fn free(list: &[Object]) -> Option<usize> {
    list.first().filter(|r| r.class.is_empty())?;
    CELLS.checked_sub(in_bag(list).map(|o| item(o.class).map(|i| i.cells)).sum::<Option<usize>>()?)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let l = layout(d).ok_or(problem!(OtherFile, "not a Subnautica player file"))?;
    // Only the first game's items and blueprints are listed: Below Zero has its own.
    let first_game = l.parts.iter().any(|p| p.name == "InfectedMixin");
    // The richest meal of each game, eaten at 99.
    let food = if first_game { 174 } else { 184 };
    let mut b = Builder::new(d);
    for (part, number, name, top) in [("LiveMixin", 1, "Health", 100), ("Survival", 2, "Food", food), ("Survival", 3, "Water", 100), ("Oxygen", 1, "Oxygen", 45)] {
        if let Some(at) = l.part(d, part).and_then(|(_, f)| float(&f, number)) {
            let now = super::fields::read(d, at, Kind::F32, false).and_then(|v| v.as_f64()).unwrap_or(0.0);
            b.ranged(&["Player", name], at, Kind::F32, 0, top.max(now.ceil() as i64));
        }
    }
    b.info(&["Game"], if first_game { "Subnautica" } else { "Subnautica: Below Zero" });
    let bag = l.bag(d).and_then(|(_, list)| objects(d, &list.body));
    if let Some((_, list)) = &bag {
        let owner: HashMap<&str, &Object> = list.iter().map(|o| (o.id, o)).collect();
        let mut n = 0;
        for o in list {
            let Some(p) = o.parts.iter().find(|p| p.name == "Battery") else { continue };
            let Some(f) = fields(d, p.block.body.clone()) else { continue };
            let (Some(charge), Some(full)) = (float(&f, 2), float(&f, 3)) else { continue };
            let full = super::fields::read(d, full, Kind::F32, false).and_then(|v| v.as_f64()).unwrap_or(0.0);
            if !(1.0..=1e6).contains(&full) {
                continue;
            }
            // A battery sits in the slot object of its tool.
            let tool = owner.get(o.parent).and_then(|slot| owner.get(slot.parent)).and_then(|t| item(t.class));
            n += 1;
            let row = n.to_string();
            b.info(&["Batteries", &row, "In"], tool.map_or("Inventory", |t| t.name));
            b.info(&["Batteries", &row, "Capacity"], full as i64);
            b.ranged(&["Batteries", &row, "Charge"], charge, Kind::F32, 0, full as i64);
        }
        let plain = plain_names(&[]);
        for (i, o) in in_bag(list).enumerate() {
            let row = (i + 1).to_string();
            let known = item(o.class);
            let name = known.map_or("Unknown item", |i| i.name);
            match plain.iter().position(|p| p == name).filter(|_| first_game && o.class.len() == 36 && o.parts.len() == 2) {
                Some(now) => b.option_list(&["Inventory", &row, "Item"], plain.clone(), now, format!("M{}", o.id)),
                None => b.info(&["Inventory", &row, "Item"], name),
            }
            if let Some(i) = known {
                b.info(&["Inventory", &row, "Cells"], i.cells as i64);
            }
        }
        if let Some(free) = free(list).filter(|_| first_game) {
            b.info(&["Free cells"], free as i64);
            let names = plain_names(&[EMPTY]);
            for n in 1..=free {
                b.option_list(&["New items", &n.to_string()], names.clone(), 0, format!("N{n}"));
            }
        }
    }
    if let Some((_, f)) = l.part(d, "Player").filter(|_| first_game) {
        let known = known_tech(&f);
        if !known.is_empty() {
            for (id, name) in blueprints() {
                if known.contains(&id) {
                    b.info(&["Blueprints", name], LEARNED);
                } else {
                    b.option(&["Blueprints", name], vec![NOT_LEARNED.into(), LEARNED.into()], format!("B{id}"));
                }
            }
        }
    }
    if b.is_empty() {
        return Err(problem!(NoPlayer, "no player values found").into());
    }
    b.agree_by(agrees);
    Ok(b.finish_with(KIND, Checksum::None, Some(rebuild)))
}

fn known_tech(f: &[Field]) -> Vec<u64> {
    f.iter()
        .filter_map(|x| match x.data {
            Data::Number(n) if x.number == 5 => Some(n),
            _ => None,
        })
        .collect()
}

/// Puts `new` in place of `at` and corrects every length around it (outermost first).
fn splice(out: &mut Vec<u8>, around: &[Block], at: Range<usize>, new: &[u8]) {
    let mut grown = new.len() as i64 - at.len() as i64;
    out.splice(at, new.iter().copied());
    for b in around.iter().rev() {
        let mut len = vec![];
        put_varint(&mut len, (b.body.len() as i64 + grown) as u64);
        grown += len.len() as i64 - (b.body.start - b.len_at) as i64;
        out.splice(b.len_at..b.body.start, len);
    }
}

fn message(out: &mut Vec<u8>, body: &[u8]) {
    put_varint(out, body.len() as u64);
    out.extend_from_slice(body);
}

/// A new item as the game writes one that was picked up: the object and its two components.
fn new_item(class: &str, id: &str, parent: &str) -> Vec<u8> {
    let mut head = vec![8, 0, 16, 0, 24, 0];
    for (number, s) in [(4u8, "Untagged"), (6, id), (7, class), (8, parent)] {
        head.push(number << 3 | 2);
        message(&mut head, s.as_bytes());
    }
    head.extend([72, 1, 80, 0]);
    let mut out = vec![];
    message(&mut out, &head);
    message(&mut out, &[8, 2]);
    // Standing at 0, 0, 0, not turned, at its own size.
    let one = 1f32.to_le_bytes();
    let mut place = vec![10, 15, 13, 0, 0, 0, 0, 21, 0, 0, 0, 0, 29, 0, 0, 0, 0, 18, 20, 13, 0, 0, 0, 0, 21, 0, 0, 0, 0, 29, 0, 0, 0, 0, 37];
    place.extend(one);
    place.extend([26, 15, 13]);
    place.extend(one);
    place.push(21);
    place.extend(one);
    place.push(29);
    place.extend(one);
    let picked_up = [0xC2, 0x3E, 18, 8, 0, 16, 0, 24, 0, 32, 0, 40, 0, 48, 1, 56, 0, 64, 4, 72, 0];
    for (name, body) in [("UnityEngine.Transform", &place[..]), ("Pickupable", &picked_up[..])] {
        let mut h = vec![10];
        message(&mut h, name.as_bytes());
        h.extend([16, 1]);
        message(&mut out, &h);
        message(&mut out, body);
    }
    out
}

/// An id no other object in the file has.
fn fresh_id(d: &[u8], seed: u32) -> String {
    use sha2::{Digest, Sha256};
    let mut n = seed;
    loop {
        let h = Sha256::new().chain_update(d).chain_update(n.to_le_bytes()).finalize();
        let x: String = h.iter().take(16).map(|b| format!("{b:02x}")).collect();
        let id = format!("{}-{}-4{}-a{}-{}", &x[..8], &x[8..12], &x[13..16], &x[17..20], &x[20..32]);
        if crate::fmt::find_bytes(d, id.as_bytes()).is_none() {
            return id;
        }
        n = n.wrapping_add(1000);
    }
}

fn rebuild(out: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    const GONE: &str = "The player's file changed while saving.";
    let class_of = |name: &str| items().iter().find(|i| i.plain && i.name == name).map(|i| i.class);
    let mut add = vec![];
    let mut learn = vec![];
    for (tag, name) in chosen {
        let (kind, rest) = tag.split_at(1);
        match kind {
            "M" => {
                let class = class_of(name).ok_or(problem!(PickOne))?;
                let at = {
                    let l = layout(out).ok_or(GONE)?;
                    let (_, list) = l.bag(out).ok_or(GONE)?;
                    let (_, all) = objects(out, &list.body).ok_or(GONE)?;
                    all.iter().find(|o| o.id == rest).filter(|o| o.class.len() == class.len()).map(|o| o.class_at).ok_or(GONE)?
                };
                out[at..at + class.len()].copy_from_slice(class.as_bytes());
            }
            "N" if name != EMPTY => add.push(class_of(name).ok_or(problem!(PickOne))?),
            "B" if name == LEARNED => learn.push(rest.parse::<u64>().map_err(|_| GONE)?),
            _ => {}
        }
    }
    if !add.is_empty() {
        let ids: Vec<String> = (0..add.len()).map(|i| fresh_id(out, i as u32)).collect();
        let (around, end, head, total, new) = {
            let l = layout(out).ok_or(GONE)?;
            let (around, list) = l.bag(out).ok_or(GONE)?;
            let (head, all) = objects(out, &list.body).ok_or(GONE)?;
            if free(&all).is_none_or(|n| n < add.len()) {
                return Err("The inventory doesn't have room for that many items.".into());
            }
            let root = all[0].id;
            let new: Vec<u8> = add.iter().zip(&ids).flat_map(|(class, id)| new_item(class, id, root)).collect();
            (around, list.body.end, head, all.len() + add.len(), new)
        };
        let mut n = vec![8];
        put_varint(&mut n, total as u64);
        let mut whole = vec![];
        message(&mut whole, &n);
        whole.extend_from_slice(&out[head.body.end..end]);
        whole.extend(new);
        splice(out, &around, head.len_at..end, &whole);
    }
    if !learn.is_empty() {
        let (around, end, known) = {
            let l = layout(out).ok_or(GONE)?;
            let (part, f) = l.part(out, "Player").ok_or(GONE)?;
            let mut around = l.around.clone();
            around.push(part.clone());
            let end = f.iter().rev().find(|x| x.number == 5).map(|x| x.end).ok_or(GONE)?;
            (around, end, known_tech(&f))
        };
        let mut new = vec![];
        for id in learn.into_iter().filter(|id| !known.contains(id)) {
            new.push(5 << 3);
            put_varint(&mut new, id);
        }
        splice(out, &around, end..end, &new);
    }
    Ok(())
}

/// Does the file read back hold what was edited? Added items show up in the inventory.
fn agrees(now: &serde_json::Value, back: &serde_json::Value) -> bool {
    let names = |v: &serde_json::Value| -> Vec<String> {
        let held = v["Inventory"].as_object().into_iter().flatten().filter_map(|(_, i)| i["Item"].as_str());
        let new = v["New items"].as_object().into_iter().flatten().filter_map(|(_, i)| i.as_str()).filter(|i| *i != EMPTY);
        let mut all: Vec<String> = held.chain(new).map(String::from).collect();
        all.sort();
        all
    };
    let close = |a: &serde_json::Value, b: &serde_json::Value| matches!((a.as_f64(), b.as_f64()), (Some(a), Some(b)) if (a - b).abs() < 0.01);
    let numbers = |part: &str| match (now[part].as_object(), back[part].as_object()) {
        (Some(a), Some(b)) => a.iter().all(|(k, v)| b.get(k).is_some_and(|w| v == w || close(v, w) || close(&v["Charge"], &w["Charge"]))),
        (a, b) => a.is_none() == b.is_none(),
    };
    names(now) == names(back) && numbers("Player") && numbers("Batteries") && now["Blueprints"] == back["Blueprints"]
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn named(name: &str, body: &[u8]) -> Vec<u8> {
        let mut h = vec![10];
        message(&mut h, name.as_bytes());
        h.extend([16, 1]);
        let mut out = vec![];
        message(&mut out, &h);
        message(&mut out, body);
        out
    }

    fn floats(list: &[(u8, f32)]) -> Vec<u8> {
        list.iter().flat_map(|(n, v)| std::iter::once(n << 3 | 5).chain(v.to_le_bytes())).collect()
    }

    fn wrapped(number: u8, body: &[u8]) -> Vec<u8> {
        let mut out = vec![number << 3 | 2];
        message(&mut out, body);
        out
    }

    /// A made-up player with a scanner (battery at half), one quartz and a few blueprints.
    pub fn sample() -> Vec<u8> {
        let id = |n: u8| format!("{n:08}-0000-4000-a000-000000000000");
        let class = |name: &str| items().iter().find(|i| i.name == name).unwrap().class;
        let object = |id: &str, class: &str, parent: &str, parts: &[Vec<u8>]| {
            let mut head = vec![];
            for (n, s) in [(4u8, "Untagged"), (6, id), (7, class), (8, parent)] {
                if !s.is_empty() {
                    head.extend(wrapped(n, s.as_bytes()));
                }
            }
            let mut out = vec![];
            message(&mut out, &head);
            message(&mut out, &[8, parts.len() as u8]);
            out.extend(parts.concat());
            out
        };
        let mut bag = vec![];
        message(&mut bag, &[8, 5]);
        bag.extend(object(&id(1), "", &id(9), &[]));
        bag.extend(object(&id(2), class("Scanner"), &id(1), &[]));
        bag.extend(object(&id(3), "cf203cc7-27ac-4f5c-b78b-3f06e965431b", &id(2), &[]));
        let mut battery = vec![8, 1];
        battery.extend(floats(&[(2, 50.0), (3, 100.0)]));
        bag.extend(object(&id(4), class("Battery"), &id(3), &[named("Battery", &battery)]));
        bag.extend(new_item(class("Quartz"), &id(5), &id(1)));
        let mut inventory = vec![8, 6];
        inventory.extend(wrapped(2, &bag));
        inventory.extend(wrapped(7, &[]));
        let mut player = vec![8, 5, 40, 43];
        player.extend([40, 0x9D, 0x23, 56, 1]);
        let parts = [
            named("Oxygen", &floats(&[(1, 30.0)])),
            named("Player", &player),
            named("LiveMixin", &floats(&[(1, 66.5), (3, 0.0)])),
            named("Survival", &[vec![8, 1], floats(&[(2, 49.0), (3, 71.0)])].concat()),
            named("Inventory", &inventory),
            named("InfectedMixin", &floats(&[(1, 0.0)])),
        ];
        let payload = [vec![8, 2], wrapped(2, b"Player"), wrapped(3, &object(&id(9), "", "", &parts)), vec![32, 0]].concat();
        let entry = [wrapped(1, b"Player"), wrapped(2, &payload)].concat();
        let other = [wrapped(1, b"World"), wrapped(2, &[8, 2])].concat();
        let mut out = vec![];
        message(&mut out, &[vec![8, 1], wrapped(2, &other), wrapped(2, &entry), wrapped(2, &other)].concat());
        out
    }

    fn edited(d: &[u8], edits: &[(&str, Value)]) -> Vec<u8> {
        let mut t = parse(d).unwrap();
        for (p, v) in edits {
            t.set(p, v.clone()).unwrap_or_else(|e| panic!("{p}: {e}"));
        }
        t.to_bytes().unwrap()
    }

    #[test]
    fn edits_and_adds_items() {
        let d = sample();
        assert!(looks(&d));
        let t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Free cells"], 46);
        assert_eq!(t.view["Batteries"]["1"], json!({ "In": "Scanner", "Capacity": 100, "Charge": 50.0 }));
        let out = edited(&d, &[("/Player/Food", json!(100.0)), ("/Batteries/1/Charge", json!(100.0)), ("/Inventory/2/Item", json!("Diamond"))]);
        assert_eq!(out.len(), d.len());
        // Fill the bag: more than 127 objects' worth of bytes makes every length around it wider.
        let all: Vec<(String, Value)> = (1..=46).map(|n| (format!("/New items/{n}"), json!("Titanium"))).chain([("/Blueprints/Cyclops".to_string(), json!(LEARNED))]).collect();
        let all: Vec<(&str, Value)> = all.iter().map(|(p, v)| (p.as_str(), v.clone())).collect();
        let out = edited(&out, &all);
        assert!(looks(&out));
        let t = parse(&out).unwrap();
        assert_eq!(t.view["Free cells"], 0);
        assert_eq!(t.view["Inventory"]["2"]["Item"], "Diamond");
        assert_eq!(t.view["Inventory"]["48"]["Item"], "Titanium");
        assert_eq!(t.view["Blueprints"]["Cyclops"], LEARNED);
        assert_eq!(t.view["Blueprints"]["Seamoth"], NOT_LEARNED);
        assert_eq!(t.view["Player"]["Food"], 100.0);
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = sample();
        for n in 0..d.len() {
            looks(&d[..n]);
            let mut b = d.clone();
            b[n] ^= 0xFF;
            if looks(&b) {
                let _ = parse(&b).map(|t| t.to_bytes());
            }
        }
    }

    /// Edits `SUBNAUTICA_SAVE` and writes the result to `SUBNAUTICA_OUT`.
    #[test]
    #[ignore = "needs a save"]
    fn real_player() {
        let d = std::fs::read(std::env::var("SUBNAUTICA_SAVE").expect("SUBNAUTICA_SAVE")).unwrap();
        let t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        println!("{}", serde_json::to_string(&t.view).unwrap());
        let out = edited(&d, &[("/Player/Health", json!(100.0)), ("/Batteries/3/Charge", json!(100.0)), ("/New items/1", json!("Titanium")), ("/New items/2", json!("Ruby")), ("/Blueprints/Cyclops Shield Generator", json!(LEARNED))]);
        std::fs::write(std::env::var("SUBNAUTICA_OUT").expect("SUBNAUTICA_OUT"), out).unwrap();
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
