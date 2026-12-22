//! Xenoblade Chronicles: Definitive Edition (Nintendo Switch), main story saves (`bfsgame00.sav`):
//! plain numbers with no checksum. 0x153860 bytes (format 7), or 0x153f30 (format 10), where the
//! party, characters and arts sit 0x3c0 bytes further on. Future Connected saves are laid out the
//! same way but have their own limits, and stay closed here.
//!
//! Layout and limits from jinghaihan/xbde-save-editor (MIT, see THIRD_PARTY_NOTICES),
//! checked against public saves. An item record starts with its place and kind, its id and kind
//! again, the amount, then its serial number at 0x0c and at 0x10 whether the place is used.

use super::xc1_tables::{Gear, ARMS, ARTS, ART_MANUALS, BRANCHES, COLLECTABLES, FEET, HEAD, LEGS, MATERIALS, TORSO, WEAPONS};
use crate::i18n::tx;
use crate::tree::{esc, insert_unique, int_in, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const KIND: &str = "Xenoblade Chronicles: Definitive Edition save";
/// The most of one item the game holds.
pub const STACK: i64 = 99;
/// (format, size, how much further on the party is)
const FORMATS: [(u32, usize, usize); 2] = [(7, 0x153860, 0), (10, 0x153f30, 0x3c0)];
const NOPONSTONES: usize = 0x10;
const FLAGS: usize = 0x50;
const REGIONS: usize = 0xdf4;
const AFFINITY: usize = 0xe02;
const GEAR: usize = 0x3b10;
const ITEMS: usize = 0x31970;
const SERIALS: usize = 0x46900;
const MONEY: usize = 0x151b40;
const PARTY: usize = 0x152318;
const PEOPLE: usize = 0x152368;
const PERSON: usize = 0x138;
const ART_LEVELS: usize = 0x1536e8;
/// Places in the bag for each kind of item.
const PLACES: usize = 500;
const PURSE: i64 = 999_999_999;

/// The characters by id, from 1. Fiora has two records: before and after she joins again.
const NAMES: [&str; 8] = ["Shulk", "Reyn", "Fiora", "Dunban", "Sharla", "Riki", "Melia", "Fiora"];
/// The level each of them joins at.
const JOINS_AT: [i64; 8] = [1, 1, 2, 20, 10, 22, 23, 40];
const REGION_NAMES: [&str; 5] = ["Colony 9", "Colony 6", "Central Bionis", "Upper Bionis", "Hidden Village"];
/// Melia's discharges, which have the level of the art they come from: (art, discharge).
const DISCHARGES: [(u8, u8); 6] = [(103, 97), (104, 98), (105, 99), (111, 100), (112, 101), (113, 102)];

type Item = (u16, &'static str, bool);
const STACKS: [(&str, u16, &[Item]); 3] = [("Collectables", 10, &COLLECTABLES), ("Materials", 11, &MATERIALS), ("Art manuals", 13, &ART_MANUALS)];
/// Weapons and armor, in the order of their records.
const GEARS: [(&str, u16, &[Gear]); 6] = [("Weapons", 2, &WEAPONS), ("Head", 4, &HEAD), ("Torso", 5, &TORSO), ("Arms", 6, &ARMS), ("Legs", 7, &LEGS), ("Feet", 8, &FEET)];

/// One kind of item: its number, where its records start and how big they are.
#[derive(Clone, Copy, Debug)]
struct Bag {
    kind: u16,
    at: usize,
    size: usize,
}

fn stack_bag(kind: u16) -> Bag {
    Bag { kind, at: ITEMS + (kind as usize - 10) * 0x2710, size: 0x14 }
}

fn gear_bag(slot: usize) -> Bag {
    Bag { kind: GEARS[slot].1, at: GEAR + slot * 0x5dc0, size: 0x30 }
}

fn le16(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn le32(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

fn put16(d: &mut [u8], at: usize, v: u16) {
    d[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(d: &mut [u8], at: usize, v: u32) {
    d[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

impl Bag {
    fn places(self) -> impl Iterator<Item = usize> {
        (0..PLACES).map(move |i| self.at + i * self.size)
    }
    /// The used places: (where, id, amount).
    fn used(self, d: &[u8]) -> Vec<(usize, u16, i64)> {
        self.places().filter(|at| d[at + 0x10] != 0).map(|at| (at, le16(d, at + 4), le16(d, at + 8).into())).collect()
    }
    /// Is every used place what this kind of item looks like?
    fn sound(self, d: &[u8]) -> bool {
        self.places().enumerate().all(|(i, at)| d[at + 0x10] == 0 || (d[at + 0x10] == 1 && usize::from(le16(d, at)) == i && le16(d, at + 2) == self.kind && le16(d, at + 6) == self.kind))
    }
    /// Puts `n` of an item in the first empty place that isn't in `taken`.
    fn add(self, d: &mut [u8], id: u16, n: u16, taken: &[u16]) -> Result<usize, String> {
        let (i, at) = self.places().enumerate().find(|(i, at)| d[at + 0x10] == 0 && !taken.contains(&(*i as u16))).ok_or("The bag has no free slot.")?;
        let counter = SERIALS + 4 * usize::from(self.kind);
        let last = self.places().filter(|at| d[at + 0x10] != 0).map(|at| le32(d, at + 0xc)).max().unwrap_or(0).max(le32(d, counter));
        let serial = last.checked_add(1).ok_or("The bag has no free slot.")?;
        put32(d, counter, serial);
        d[at..at + self.size].fill(0);
        for (k, v) in [i as u16, self.kind, id, self.kind, n].into_iter().enumerate() {
            put16(d, at + 2 * k, v);
        }
        put32(d, at + 0xc, serial);
        d[at + 0x10] = 1;
        Ok(at)
    }
}

/// Where the parts that moved between formats are.
#[derive(Clone, Copy, Debug)]
struct Layout {
    shift: usize,
}

impl Layout {
    fn of(d: &[u8]) -> Option<Self> {
        let format = d.get(..4).map(|v| u32::from_le_bytes(v.try_into().unwrap()))?;
        FORMATS.iter().find(|f| f.0 == format && f.1 == d.len()).map(|f| Layout { shift: f.2 })
    }
    fn party(self, d: &[u8]) -> Vec<usize> {
        let at = PARTY + self.shift;
        (0..usize::from(d[at + 24]).min(12)).map(|i| le16(d, at + 2 * i).into()).collect()
    }
    fn person(self, id: usize) -> usize {
        PEOPLE + self.shift + (id - 1) * PERSON
    }
    fn art(self, id: u8) -> usize {
        ART_LEVELS + self.shift + (usize::from(id) - 1) * 2
    }
    /// A main story save with a party that makes sense.
    fn fits(self, d: &[u8]) -> bool {
        let party = self.party(d);
        let known = |&id: &usize| match id {
            1..=8 => (1..=99).contains(&le32(d, self.person(id))),
            9..=13 => true,
            _ => false,
        };
        // Shulk and Melia are in Future Connected too; there his first art is marked otherwise.
        let story = party.iter().any(|id| ![1, 7].contains(id)) || (le16(d, self.art(1)) == 1 && le16(d, self.art(2)) == 1);
        let mut seen = party.clone();
        seen.sort_unstable();
        seen.dedup();
        !party.is_empty() && seen.len() == party.len() && party.iter().all(known) && story
    }
}

pub fn looks(d: &[u8]) -> bool {
    Layout::of(d).is_some_and(|l| l.fits(d))
}

#[derive(Clone, Copy, Debug)]
enum Leaf {
    /// A number of four bytes: (where, largest).
    Num(usize, i64),
    /// A character's level: (where their record is, the lowest).
    Level(usize, i64),
    /// The level of an art: (its id, lowest, highest).
    Art(u8, i64, i64),
    /// How many skills of a branch are learned: (record, number of the branch, lowest).
    Skills(usize, usize, i64),
    /// How two characters get on: (number of the pair, their ids).
    Affinity(usize, usize, usize),
    Region(usize),
    /// The amount in an item's place. 0 empties it.
    Item(usize, i64),
    NewItem(u16, u16),
    /// How many of a weapon or piece of armor there are: (part of the body, which, now, most).
    Gear(usize, usize, i64, i64),
}

#[derive(Clone, Debug)]
struct Save {
    data: Arc<Vec<u8>>,
    layout: Layout,
    leaves: Arc<Vec<Leaf>>,
}

impl Save {
    /// The places of a kind of gear that a character's record points at.
    fn worn(&self, slot: usize) -> Vec<u16> {
        (1..=15).map(|id| le16(&self.data, self.layout.person(id) + if slot == 0 { 0x28 } else { 0x10 + 4 * slot })).collect()
    }
}

impl Backend for Save {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut d = self.data.as_ref().clone();
        let mut new = vec![];
        for (leaf, v) in changes {
            self.check(*leaf, v)?;
            let n = v.as_i64().unwrap_or(0);
            match self.leaves[*leaf] {
                Leaf::Num(at, _) => put32(&mut d, at, n as u32),
                Leaf::Level(at, _) => {
                    if n as u32 != le32(&self.data, at) {
                        put32(&mut d, at, n as u32);
                        put32(&mut d, at + 4, 0);
                        // The highest level reached, and the experience since.
                        let top = le32(&d, at + 0xec).max(n as u32);
                        put32(&mut d, at + 0xec, top);
                        put32(&mut d, at + 0xf0, 0);
                    }
                }
                Leaf::Art(id, ..) => {
                    let at = self.layout.art(id);
                    d[at] = n as u8;
                    // The books read, which allow the higher levels. Monado arts have none.
                    if !(3..=10).contains(&id) {
                        d[at + 1] |= match n {
                            11.. => 7,
                            8.. => 3,
                            5.. => 1,
                            _ => 0,
                        };
                    }
                    for (_, discharge) in DISCHARGES.iter().filter(|x| x.0 == id) {
                        let at = self.layout.art(*discharge);
                        d[at] = n as u8;
                    }
                }
                Leaf::Skills(at, i, _) => {
                    put32(&mut d, at + 0x90 + 4 * i, n as u32);
                    // Points towards the next skill.
                    put32(&mut d, at + 0x7c + 4 * i, 0);
                }
                Leaf::Affinity(pair, a, b) => {
                    put16(&mut d, AFFINITY + 2 * pair, n as u16);
                    // Better friends can share more skills: 1 to 5 of them.
                    for (x, y) in [(a, b), (b, a)] {
                        for (x, y) in both(x).iter().flat_map(|&x| both(y).iter().map(move |&y| (x, y))) {
                            let at = self.layout.person(x) + 0xa4 + 4 * (y - 1);
                            let slots = le32(&d, at).max((n / 1000).min(4) as u32);
                            put32(&mut d, at, slots);
                        }
                    }
                }
                Leaf::Region(i) => put16(&mut d, REGIONS + 2 * i, n as u16),
                Leaf::Item(at, _) if n == 0 => d[at + 0x10] = 0,
                Leaf::Item(at, _) => put16(&mut d, at + 8, n as u16),
                Leaf::NewItem(..) | Leaf::Gear(..) => new.push((self.leaves[*leaf], n)),
            }
        }
        for (leaf, n) in new {
            match leaf {
                Leaf::NewItem(kind, id) if n > 0 => {
                    stack_bag(kind).add(&mut d, id, n as u16, &[])?;
                }
                Leaf::Gear(slot, i, now, _) => {
                    let (id, _, _, class, sockets, gems) = GEARS[slot].2[i];
                    for _ in now..n {
                        let at = gear_bag(slot).add(&mut d, id, 1, &self.worn(slot))?;
                        d[at + 0x14] = class;
                        d[at + 0x15] = sockets;
                        for (k, gem) in gems.into_iter().enumerate().filter(|g| g.1 != 0) {
                            put32(&mut d, at + 0x1c + 8 * k, u32::from(gem) | 1 << 16);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(d)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let (lo, hi) = match self.leaves[leaf] {
            Leaf::Num(_, most) | Leaf::Item(_, most) => (0, most),
            Leaf::Level(_, lo) => (lo, 99),
            Leaf::Art(_, lo, hi) => (lo, hi),
            Leaf::Skills(_, _, lo) => (lo, 5),
            Leaf::Affinity(..) => (0, 5000),
            Leaf::Region(_) => (0, 10_000),
            Leaf::NewItem(..) => (0, STACK),
            Leaf::Gear(_, _, now, most) => (now, most),
        };
        int_in(v, lo.into(), hi.into(), "This value").map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// The records of a character: two for Fiora.
fn both(id: usize) -> &'static [usize] {
    match id {
        1 => &[1],
        2 => &[2],
        3 | 8 => &[3, 8],
        4 => &[4],
        5 => &[5],
        6 => &[6],
        _ => &[7],
    }
}

/// Collects the view and where its values live.
#[derive(Default)]
struct Build {
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
}

impl Build {
    fn add(&mut self, m: &mut Map<String, Value>, group: &str, k: &str, v: i64, leaf: Leaf) {
        let k = insert_unique(m, k, Value::from(v));
        self.editable.insert(format!("/{group}/{}", esc(&k)), self.leaves.len());
        self.leaves.push(leaf);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let layout = Layout::of(d).filter(|l| l.fits(d)).ok_or("not a Xenoblade Chronicles: Definitive Edition save")?;
    let mut b = Build::default();
    let mut root = Map::new();
    let mut m = Map::new();
    for (k, at) in [("Money", MONEY), ("Noponstones", NOPONSTONES)] {
        b.add(&mut m, "Party", k, le32(d, at).into(), Leaf::Num(at, PURSE.max(le32(d, at).into())));
    }
    root.insert("Party".into(), Value::Object(m));

    // Fiora's later record stands for her once it is in the party.
    let party = layout.party(d);
    let people: Vec<usize> = (1..=8).filter(|id| party.contains(id) && !(*id == 3 && party.contains(&8))).collect();
    let (mut characters, mut arts, mut skills) = (Map::new(), Map::new(), Map::new());
    for &id in &people {
        let (name, at) = (NAMES[id - 1], layout.person(id));
        let group = format!("Characters/{name}");
        let mut m = Map::new();
        let level = i64::from(le32(d, at));
        b.add(&mut m, &group, "Level", level, Leaf::Level(at, JOINS_AT[id - 1].min(level)));
        for (k, off, most) in [("AP", 8, 99_999_999), ("Affinity coins", 0xc, 999), ("Reserve experience", 0xf4, 199_999_998)] {
            let v = i64::from(le32(d, at + off));
            b.add(&mut m, &group, k, v, Leaf::Num(at + off, v.max(most)));
        }
        characters.insert(name.into(), Value::Object(m));

        let group = format!("Arts/{name}");
        let mut m = Map::new();
        for &(art, _, title, learn, top) in ARTS.iter().filter(|a| usize::from(a.1) == id) {
            let at = layout.art(art);
            let level = i64::from(d[at]);
            // How far a Monado art goes is up to the story.
            let top = match d[at + 1] & 7 {
                3 | 7 => 10,
                1 | 5 => 7,
                _ if (3..=10).contains(&art) => 4,
                _ => i64::from(top),
            }
            .max(if (3..=10).contains(&art) { 0 } else { top.into() });
            if level > 0 || learn {
                b.add(&mut m, &group, title, level, Leaf::Art(art, level.min(1), top.max(level)));
            }
        }
        arts.insert(name.into(), Value::Object(m));

        let group = format!("Skills/{name}");
        let mut m = Map::new();
        for &(_, n, title, first) in BRANCHES.iter().filter(|s| usize::from(s.0) == id) {
            let i = usize::from(n) - 1;
            // The fourth and fifth branches open with a quest.
            let quest = 0x2cdd + (if id == 8 { 2 } else { id - 1 }) * 2 + (i + 1).saturating_sub(3);
            if i >= 3 && d[FLAGS + quest / 8] & 1 << (quest % 8) == 0 {
                continue;
            }
            let n = i64::from(le32(d, at + 0x90 + 4 * i));
            if n <= 5 {
                b.add(&mut m, &group, title, n, Leaf::Skills(at, i, n.min(first.into())));
            }
        }
        skills.insert(name.into(), Value::Object(m));
    }
    root.insert("Characters".into(), Value::Object(characters));
    root.insert("Arts".into(), Value::Object(arts));
    root.insert("Skills".into(), Value::Object(skills));

    let mut m = Map::new();
    let pairs = (1..=7).flat_map(|x| (x + 1..=7).map(move |y| (x, y)));
    for (pair, (x, y)) in pairs.enumerate() {
        let here = |id: usize| both(id).iter().any(|i| party.contains(i));
        let v = i64::from(le16(d, AFFINITY + 2 * pair));
        if here(x) && here(y) && v <= 5000 {
            b.add(&mut m, "Affinity", &format!("{} & {}", NAMES[x - 1], NAMES[y - 1]), v, Leaf::Affinity(pair, x, y));
        }
    }
    root.insert("Affinity".into(), Value::Object(m));
    let mut m = Map::new();
    for (i, name) in REGION_NAMES.iter().enumerate() {
        let v = i64::from(le16(d, REGIONS + 2 * i));
        if v <= 10_000 {
            b.add(&mut m, "Region affinity", name, v, Leaf::Region(i));
        }
    }
    root.insert("Region affinity".into(), Value::Object(m));

    for (group, kind, names) in STACKS {
        let bag = stack_bag(kind);
        let mut m = Map::new();
        if bag.sound(d) {
            let used = bag.used(d);
            for &(id, name, new) in names {
                let mut have = used.iter().filter(|u| u.1 == id);
                match (have.next(), have.next()) {
                    (Some(&(at, _, n)), None) => b.add(&mut m, group, name, n, if new { Leaf::Item(at, n.max(STACK)) } else { continue }),
                    (None, _) if new => b.add(&mut m, group, name, 0, Leaf::NewItem(kind, id)),
                    _ => {}
                }
            }
        }
        root.insert(group.into(), Value::Object(m));
    }
    for (slot, (group, _, names)) in GEARS.into_iter().enumerate() {
        let bag = gear_bag(slot);
        let mut m = Map::new();
        if bag.sound(d) {
            let used = bag.used(d);
            for (i, g) in names.iter().enumerate() {
                let n = used.iter().filter(|u| u.1 == g.0).count() as i64;
                if g.2 {
                    // One for everybody: nearly all armor can be worn by several of the seven.
                    b.add(&mut m, group, g.1, n, Leaf::Gear(slot, i, n, n.max(if slot == 0 { 1 } else { 7 })));
                }
            }
        }
        root.insert(group.into(), Value::Object(m));
    }

    let back = Save { data: Arc::new(d.to_vec()), layout, leaves: Arc::new(b.leaves) };
    Ok(TreeDoc::new(Value::Object(root), b.editable, KIND, Box::new(back)).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{verified, Content};

    fn sample(format: usize) -> Vec<u8> {
        let (version, size, shift) = FORMATS[format];
        let l = Layout { shift };
        let mut d = vec![0u8; size];
        put32(&mut d, 0, version);
        put32(&mut d, MONEY, 3000);
        for (i, id) in [3, 1, 2].into_iter().enumerate() {
            put16(&mut d, PARTY + shift + 2 * i, id);
            put32(&mut d, l.person(id.into()), 10);
            put32(&mut d, l.person(id.into()) + 0xec, 12);
        }
        d[PARTY + shift + 24] = 3;
        d[l.art(12)] = 1;
        d[l.art(5)] = 4;
        put16(&mut d, AFFINITY, 900);
        stack_bag(11).add(&mut d, MATERIALS[0].0, 5, &[]).unwrap();
        stack_bag(11).add(&mut d, MATERIALS[1].0, 7, &[]).unwrap();
        d
    }

    /// Saves the way the program does: the bytes have to read back as edited.
    fn saved(doc: &TreeDoc) -> Vec<u8> {
        let out = doc.to_bytes().unwrap();
        assert!(verified(&Content::Tree(Box::new(parse(&out).unwrap())), &Content::Tree(Box::new(doc.clone()))), "reads back as edited");
        out
    }

    #[test]
    fn characters() {
        for format in 0..2 {
            let d = sample(format);
            let l = Layout::of(&d).unwrap();
            let mut doc = parse(&d).unwrap();
            assert_eq!(saved(&doc), d);
            assert_eq!(doc.view["Characters"].as_object().unwrap().keys().collect::<Vec<_>>(), ["Shulk", "Reyn", "Fiora"]);
            for (p, v) in [("/Characters/Reyn/Level", 11), ("/Characters/Shulk/Level", 40), ("/Characters/Fiora/Affinity coins", 999), ("/Arts/Shulk/Back Slash", 12), ("/Skills/Reyn/Spirit", 5), ("/Affinity/Shulk & Fiora", 5000), ("/Region affinity/Colony 6", 10_000)] {
                doc.set(p, v.into()).unwrap_or_else(|e| panic!("{p}: {e}"));
            }
            for (p, v) in [("/Characters/Fiora/Level", 1), ("/Arts/Shulk/Monado Shield", 5), ("/Skills/Reyn/Spirit", 6), ("/Affinity/Shulk & Reyn", 5001)] {
                assert!(doc.set(p, v.into()).is_err(), "{p}");
            }
            assert!(doc.view["Skills"]["Reyn"].get("Camaraderie").is_none(), "opens with a quest");
            assert!(doc.view["Arts"]["Shulk"].get("Monado Speed").is_none(), "comes with the story");
            let out = saved(&doc);
            assert_eq!((le32(&out, l.person(2) + 0xec), le32(&out, l.person(1) + 0xec)), (12, 40));
            assert_eq!(out[l.art(12)..l.art(12) + 2], [12, 7]);
            assert_eq!([(1, 3), (1, 8), (3, 1), (8, 1)].map(|(a, b)| le32(&out, l.person(a) + 0xa4 + 4 * (b - 1))), [4; 4]);
        }
    }

    #[test]
    fn items() {
        let mut doc = parse(&sample(0)).unwrap();
        let name = |i: usize| MATERIALS[i].1;
        for (p, v) in [(format!("/Materials/{}", name(0)), 0), (format!("/Materials/{}", name(1)), 99), (format!("/Materials/{}", name(2)), 3), ("/Weapons/Junk Sword".into(), 1), ("/Feet/Leather Shoes".into(), 2)] {
            doc.set(&p, v.into()).unwrap_or_else(|e| panic!("{p}: {e}"));
        }
        assert!(doc.set("/Weapons/Junk Sword", 2.into()).is_err());
        assert!(doc.view["Materials"].get("Stone").is_none());
        let out = saved(&doc);
        assert_eq!(stack_bag(11).used(&out).iter().map(|u| (u.1, u.2)).collect::<Vec<_>>(), [(MATERIALS[2].0, 3), (MATERIALS[1].0, 99)]);
        let (at, id, n) = gear_bag(0).used(&out)[0];
        assert_eq!((id, n, out[at + 0x15], le32(&out, SERIALS + 8)), (2, 1, 2, 1));
        assert!(at > gear_bag(0).at, "place 0 is what the characters point at");
        assert!(gear_bag(5).sound(&out));
    }

    #[test]
    fn other_saves_stay_closed() {
        let mut d = sample(0);
        put16(&mut d, PARTY, 14);
        assert!(!looks(&d), "Future Connected");
        assert!(!looks(&sample(0)[1..]));
        assert!(!looks(&vec![0; FORMATS[0].1]));
    }

    /// Research aid: SAVE_EDITOR_XC1 = a save file, XC1_OUT = where to write the edited copy.
    #[test]
    #[ignore]
    fn real_file() {
        let d = std::fs::read(std::env::var("SAVE_EDITOR_XC1").unwrap()).unwrap();
        let mut doc = parse(&d).unwrap();
        assert_eq!(saved(&doc), d);
        for (k, v) in doc.view.as_object().unwrap() {
            println!("{k}: {}", v.to_string().chars().take(900).collect::<String>());
        }
        let mut all: Vec<String> = doc.editable.keys().map(|p| p.to_string()).collect();
        all.sort();
        let mut gear = 0;
        for p in all {
            if GEARS.iter().any(|g| p.starts_with(&format!("/{}/", g.0))) {
                gear += 1;
                if gear % 4 != 0 {
                    continue;
                }
            }
            let now = doc.view.pointer(&p).and_then(Value::as_i64).unwrap();
            assert!([PURSE, 199_999_998, 99_999_999, 10_000, 5000, 999, 99, 12, 10, 7, 5, 4, 1].iter().any(|m| doc.set(&p, now.max(*m).into()).is_ok()), "{p}");
        }
        std::fs::write(std::env::var("XC1_OUT").unwrap(), saved(&doc)).unwrap();
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(0), 30);
    }
}
