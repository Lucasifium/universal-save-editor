//! Xenoblade Chronicles 3 (Nintendo Switch) save files (`bf3game*.sav`, about 1.8 MB): a plain,
//! unencrypted binary with the magic `6A FA 68 B3` and save version 10, no checksum.
//!
//! Offsets after roccodev/recordkeeper (library LGPL-3.0, see THIRD_PARTY_NOTICES.md): play time
//! at 0x10, gold at 0x20, save flags at 0x664, 64 character records of 4444 bytes from 0xe3a0
//! (level, experience, bonus experience, then 64 class records of 68 bytes from 0x14: class
//! points, unlock points, rank, flags), the best gem of each of the 20 kinds at 0x53c08, the
//! newest item number at 0x53c78 and the item slots (16 bytes each) from 0x53ca0.
//!
//! An item slot is id, slot number, type (u32), a number counting up with each new item, amount
//! and flags; an empty one is all zeros. Class points count from rank 1 on, so rank 10 always
//! holds the sum of the first nine steps.
//!
//! A character's experience is the total, and the level is the one that total reaches.

use super::bytes::{le16, le32};
use super::xc3_tables::{ACCESSORIES, CHARACTERS, CLASSES, COLLECTIBLES, GEMS, LEVEL_EXPERIENCE};
use crate::i18n::tx;
use crate::tree::{esc, int_in, insert_unique, Backend, Rules, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const KIND: &str = "Xenoblade Chronicles 3 save";
const MAGIC: [u8; 4] = [0x6a, 0xfa, 0x68, 0xb3];
const VERSION: u8 = 10;
const FLAGS: usize = 0x664;
/// `FLAGS` bit of a Future Redeemed save, which has other characters and items.
const FUTURE_REDEEMED: u32 = 1 << 4;
const CHARS: usize = 0xe3a0;
const CHAR_SIZE: usize = 4444;
const CHAR_MAX: usize = 64;
const CLASS_SIZE: usize = 68;
const GEM_LEVELS: usize = 0x53c08;
const NEWEST: usize = 0x53c78;
const INV_SLOTS: usize = 0x53ca0;
const SLOT: usize = 16;
/// The most of one item the game holds.
pub const STACK: i64 = 99;
/// One accessory for each of the seven party members.
const ACCESSORY_STACK: i64 = 7;
const SILVER: u16 = 16090;
const GOLD_COIN: u16 = 16091;
const ACTIVE: u8 = 1;
const NEW: u8 = 4;

/// A run of item slots: (first slot, slots, item type).
type Pocket = (usize, usize, u32);
const CYLINDERS: Pocket = (0, 16, 1);
const GEM_POCKET: Pocket = (16, 300, 2);
const COLLECTION: Pocket = (316, 1500, 3);
const ACCESSORY: Pocket = (2616, 1500, 5);
const KEY_ITEMS: Pocket = (4116, 200, 7);

pub fn looks(d: &[u8]) -> bool {
    d.len() > INV_SLOTS + 4316 * SLOT && d[..4] == MAGIC && d[4] == VERSION
}

fn put16(d: &mut [u8], at: usize, v: i64) {
    d[at..at + 2].copy_from_slice(&(v as u16).to_le_bytes());
}

fn put32(d: &mut [u8], at: usize, v: i64) {
    d[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
}

/// The used slots of a pocket: (where, item id, amount).
fn used(d: &[u8], (first, n, kind): Pocket) -> impl Iterator<Item = (usize, u16, i64)> + '_ {
    (first..first + n).map(|i| INV_SLOTS + i * SLOT).filter(move |&at| d[at + 14] & ACTIVE != 0 && le32(d, at + 4) == kind).map(|at| (at, le16(d, at), le16(d, at + 12).into()))
}

#[derive(Clone, Copy, Debug)]
enum Leaf {
    /// A number of four bytes: (where, smallest, largest).
    Num(usize, i64, i64),
    /// The amount in an item slot: (where, smallest, largest). 0 empties the slot.
    Item(usize, i64, i64),
    /// An item that isn't in the bag yet.
    NewItem(Pocket, u16, i64),
    /// The best gem made of a kind: (kind from 0, level now).
    Gem(usize, i64),
    /// A class rank: (where, place in `CLASSES`, unlock points it takes when not unlocked yet).
    Class(usize, usize, Option<u16>),
}

#[derive(Clone, Debug)]
struct Save {
    data: Arc<Vec<u8>>,
    leaves: Arc<Vec<Leaf>>,
}

impl Save {
    fn limits(&self, leaf: Leaf) -> (i64, i64) {
        match leaf {
            Leaf::Num(_, lo, hi) | Leaf::Item(_, lo, hi) => (lo, hi),
            Leaf::NewItem(_, _, most) => (0, most),
            Leaf::Gem(_, now) => (now, 10),
            // The rank stops at 10 until the class is ascended.
            Leaf::Class(at, _, unlock) => (i64::from(unlock.is_none()), if self.data[at + 7] & 1 != 0 { 20 } else { 10 }),
        }
    }
}

/// Puts an item in the first empty slot of its pocket.
fn add_item(d: &mut [u8], pocket: Pocket, id: u16, amount: i64) -> Result<(), String> {
    let (first, n, kind) = pocket;
    let slot = (0..n).find(|i| d[INV_SLOTS + (first + i) * SLOT..][..SLOT].iter().all(|&b| b == 0)).ok_or(problem!(NoRoom, "The bag has no free slot"))?;
    let newest = i64::from(le32(d, NEWEST)) + 1;
    put32(d, NEWEST, newest);
    let at = INV_SLOTS + (first + slot) * SLOT;
    put16(d, at, id.into());
    put16(d, at + 2, slot as i64);
    put32(d, at + 4, kind.into());
    put32(d, at + 8, newest);
    put16(d, at + 12, amount);
    d[at + 14] = ACTIVE | NEW;
    Ok(())
}

impl Backend for Save {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut d = self.data.as_ref().clone();
        let mut new = vec![];
        for (leaf, v) in changes {
            self.check(*leaf, v)?;
            let n = v.as_i64().unwrap_or(0);
            match self.leaves[*leaf] {
                Leaf::Num(at, ..) => put32(&mut d, at, n),
                Leaf::Item(at, ..) if n == 0 => d[at..at + SLOT].fill(0),
                Leaf::Item(at, ..) => put16(&mut d, at + 12, n),
                Leaf::NewItem(pocket, id, _) => new.push((pocket, id, n)),
                Leaf::Gem(kind, now) => {
                    let id = gem_id(kind, n);
                    put16(&mut d, GEM_LEVELS + 2 * kind, id.into());
                    // The game also keeps one of each gem made.
                    if n > now && !used(&self.data, GEM_POCKET).any(|(_, i, _)| i == id) {
                        new.push((GEM_POCKET, id, 1));
                    }
                }
                Leaf::Class(at, class, unlock) => {
                    if let (Some(points), true) = (unlock, n > 0) {
                        put16(&mut d, at + 4, points.into());
                    }
                    let steps = &CLASSES[class].3;
                    put32(&mut d, at, steps.iter().take(n.max(1) as usize - 1).map(|&s| i64::from(s)).sum());
                    d[at + 6] = n as u8;
                }
            }
        }
        for (pocket, id, n) in new {
            if n > 0 {
                add_item(&mut d, pocket, id, n)?;
            }
        }
        Ok(d)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let (lo, hi) = self.limits(self.leaves[leaf]);
        int_in(v, lo.into(), hi.into(), "This value").map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// The level this much experience reaches.
fn level_of(xp: i64) -> i64 {
    LEVEL_EXPERIENCE.iter().filter(|&&t| i64::from(t) <= xp).count() as i64
}

/// Keeps a character's level and total experience in step. It holds the characters whose two
/// numbers agree in the file, with what they were.
#[derive(Debug)]
struct Levels(HashMap<String, (i64, i64)>);

impl Rules for Levels {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let Some((at, key)) = ptr.rsplit_once('/') else { return vec![] };
        let Some(&(had_level, had_xp)) = self.0.get(at) else { return vec![] };
        let of = |k: &str| view.pointer(&format!("{at}/{k}")).and_then(Value::as_i64);
        let (Some(level), Some(xp)) = (of("Level"), of("Experience")) else { return vec![] };
        if level_of(xp) == level {
            return vec![];
        }
        match key {
            "Level" => {
                let first = usize::try_from(level - 1).ok().and_then(|i| LEVEL_EXPERIENCE.get(i));
                let xp = if level == had_level { Some(had_xp) } else { first.map(|&t| t.into()) };
                xp.map(|xp| vec![(format!("{at}/Experience"), xp.into())]).unwrap_or_default()
            }
            "Experience" => vec![(format!("{at}/Level"), level_of(xp).into())],
            _ => vec![],
        }
    }

    fn check(&self, _ptr: &str, _v: &Value, _view: &Value) -> Result<(), String> {
        Ok(())
    }
}

fn gem_id(kind: usize, level: i64) -> u16 {
    (12000 + 10 * kind as i64 + level) as u16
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

    /// One list of items: those in the bag, and at 0 the ones that can be added.
    fn pocket(&mut self, d: &[u8], group: &str, pocket: Pocket, names: &[(u16, &str, bool)], most: i64, whole: bool) -> Value {
        let mut m = Map::new();
        let mut have = HashMap::new();
        for (_, id, _) in used(d, pocket) {
            *have.entry(id).or_insert(0) += 1;
        }
        for (at, id, amount) in used(d, pocket) {
            let row = names.iter().find(|r| r.0 == id);
            let name = row.map_or_else(|| format!("Item {id}"), |r| r.1.to_string());
            // Used up only where the item stays listed afterwards; accessories may be worn.
            let spend = whole && pocket != ACCESSORY && have[&id] == 1 && row.is_some_and(|r| r.2);
            self.add(&mut m, group, &name, amount, Leaf::Item(at, (!spend).into(), most.max(amount)));
        }
        if whole {
            for (id, name, _) in names.iter().filter(|r| r.2 && !have.contains_key(&r.0)) {
                self.add(&mut m, group, name, 0, Leaf::NewItem(pocket, *id, most));
            }
        }
        Value::Object(m)
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Xenoblade Chronicles 3 save").into());
    }
    let mut b = Build::default();
    let mut root = Map::new();
    let whole = le32(d, FLAGS) & FUTURE_REDEEMED == 0;

    let mut party = Map::new();
    b.add(&mut party, "Party", "Gold", le32(d, 0x20).into(), Leaf::Num(0x20, 0, 99_999_999));
    b.add(&mut party, "Party", "Play time (seconds)", le32(d, 0x10).into(), Leaf::Num(0x10, 0, 359_999_999));
    for (id, name) in [(SILVER, "Nopon Coins (Silver)"), (GOLD_COIN, "Nopon Coins (Gold)")] {
        if let Some((at, _, n)) = used(d, KEY_ITEMS).find(|s| s.1 == id) {
            b.add(&mut party, "Party", name, n, Leaf::Item(at, 1, STACK.max(n)));
        }
    }
    if let Some((at, _, n)) = used(d, CYLINDERS).next() {
        b.add(&mut party, "Party", "Ether cylinders", n, Leaf::Item(at, 1, STACK.max(n)));
    }
    root.insert("Party".into(), Value::Object(party));

    let mut chars = Map::new();
    let mut levels = HashMap::new();
    for c in 0..CHAR_MAX {
        let at = CHARS + c * CHAR_SIZE;
        let (level, xp) = (le32(d, at), le32(d, at + 4));
        let known = CHARACTERS.get(c).filter(|_| whole);
        // Records past the last character are filled in at level 1, so one in use can't be set back
        // to that.
        if level == 0 || level > 99 || (known.is_none() && level == 1 && xp == 0) {
            continue;
        }
        let name = known.map_or_else(|| format!("Character {}", c + 1), |n| n.to_string());
        let group = format!("Characters/{}", esc(&name));
        let mut m = Map::new();
        if whole && known.is_some() && level_of(xp.into()) == i64::from(level) {
            levels.insert(format!("/{group}"), (level.into(), xp.into()));
        }
        b.add(&mut m, &group, "Level", level.into(), Leaf::Num(at, if known.is_none() && level > 1 { 2 } else { 1 }, 99));
        b.add(&mut m, &group, "Experience", xp.into(), Leaf::Num(at + 4, (known.is_none() && level == 1).into(), 99_999_999));
        b.add(&mut m, &group, "Bonus experience", le32(d, at + 8).into(), Leaf::Num(at + 8, 0, 99_999_999));
        chars.insert(name, Value::Object(m));
    }
    root.insert("Characters".into(), Value::Object(chars));

    if whole {
        root.insert("Class ranks".into(), class_ranks(d, &mut b));
        let mut gems = Map::new();
        for (kind, name) in GEMS.iter().enumerate() {
            let id = i64::from(le16(d, GEM_LEVELS + 2 * kind));
            let level = if id == 0 { 0 } else { id - i64::from(gem_id(kind, 0)) };
            if (0..=10).contains(&level) {
                b.add(&mut gems, "Gems", name, level, Leaf::Gem(kind, level));
            }
        }
        root.insert("Gems".into(), Value::Object(gems));
    }
    let collectibles = b.pocket(d, "Collectibles", COLLECTION, &COLLECTIBLES, STACK, whole);
    root.insert("Collectibles".into(), collectibles);
    let accessories = b.pocket(d, "Accessories", ACCESSORY, &ACCESSORIES, ACCESSORY_STACK, whole);
    root.insert("Accessories".into(), accessories);

    let back = Save { data: Arc::new(d.to_vec()), leaves: Arc::new(b.leaves) };
    let mut doc = TreeDoc::new(Value::Object(root), b.editable, KIND, Box::new(back)).with_note(tx("Close the game first."));
    doc.rule(Arc::new(Levels(levels)));
    Ok(doc)
}

/// Where the record of a class is: (character from 0, class id).
fn class_at(who: usize, id: usize) -> usize {
    CHARS + who * CHAR_SIZE + 0x14 + (id - 1) * CLASS_SIZE
}

/// The class ranks of the six main characters. A class one of them can use can be unlocked for
/// the others; one nobody has yet comes with its hero, in the game.
fn class_ranks(d: &[u8], b: &mut Build) -> Value {
    let mut all = Map::new();
    for (who, name) in CHARACTERS[..6].iter().enumerate() {
        let group = format!("Class ranks/{name}");
        let mut m = Map::new();
        for (i, (id, class, need, steps)) in CLASSES.iter().enumerate() {
            let at = class_at(who, *id);
            let (rank, points) = (d[at + 6], le32(d, at));
            let from: u32 = steps.iter().take(usize::from(rank).max(1) - 1).sum();
            if rank > 20 || points < from {
                continue;
            }
            let unlock = if rank > 0 {
                None
            } else if need[who] > 0 && (0..6).any(|w| d[class_at(w, *id) + 6] > 0) {
                Some(need[who].max(le16(d, at + 4)))
            } else {
                continue;
            };
            b.add(&mut m, &group, class, rank.into(), Leaf::Class(at, i, unlock));
        }
        all.insert(name.to_string(), Value::Object(m));
    }
    Value::Object(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{verified, Content};

    fn slot(d: &mut [u8], pocket: Pocket, n: usize, id: u16, amount: i64) {
        let at = INV_SLOTS + (pocket.0 + n) * SLOT;
        put16(d, at, id.into());
        put16(d, at + 2, n as i64);
        put32(d, at + 4, pocket.2.into());
        put32(d, at + 8, 3);
        put16(d, at + 12, amount);
        d[at + 14] = ACTIVE;
    }

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; 0x68000];
        d[..4].copy_from_slice(&MAGIC);
        d[4] = VERSION;
        put32(&mut d, 0x20, 1000);
        put32(&mut d, NEWEST, 40);
        for who in 0..3 {
            put32(&mut d, CHARS + who * CHAR_SIZE, 20);
        }
        // Noah: Swordfighter 3 and Zephyr 10; Eunie: Medic Gunner, ascended.
        for (who, id, points, rank, flags) in [(0, 1, 300, 3, 0), (0, 2, 1940, 10, 0), (2, 3, 2105, 10, 1)] {
            let at = class_at(who, id);
            put32(&mut d, at, points);
            d[at + 6] = rank;
            d[at + 7] = flags;
        }
        put16(&mut d, GEM_LEVELS, 12003);
        slot(&mut d, GEM_POCKET, 0, 12003, 1);
        slot(&mut d, COLLECTION, 0, 2041, 5);
        slot(&mut d, COLLECTION, 2, 2001, 1);
        slot(&mut d, ACCESSORY, 0, 1, 2);
        slot(&mut d, KEY_ITEMS, 0, SILVER, 10);
        d
    }

    /// Saves the way the program does: the bytes have to read back as edited.
    fn saved(doc: &TreeDoc) -> Vec<u8> {
        let out = doc.to_bytes().unwrap();
        assert!(verified(&Content::Tree(Box::new(parse(&out).unwrap())), &Content::Tree(Box::new(doc.clone()))), "reads back as edited");
        out
    }

    #[test]
    fn edits_in_place() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(saved(&doc), d);
        let kelp = COLLECTIBLES.iter().find(|c| c.0 == 2041).unwrap().1;
        doc.set("/Party/Gold", 5000.into()).unwrap();
        doc.set("/Party/Nopon Coins (Silver)", 99.into()).unwrap();
        doc.set("/Characters/Noah/Level", 30.into()).unwrap();
        doc.set(&format!("/Collectibles/{kelp}"), 99.into()).unwrap();
        assert!(doc.set(&format!("/Collectibles/{kelp}"), 100.into()).is_err());
        assert!(doc.set("/Accessories/Bronze Temple Guard", 0.into()).is_err(), "it may be worn");
        let out = saved(&doc);
        assert_eq!(le32(&out, 0x20), 5000);
        assert_eq!(le32(&out, CHARS), 30);
        assert_eq!(out[INV_SLOTS + 316 * 16 + 0xc], 99);
    }

    #[test]
    fn items_are_added_and_used_up() {
        let mut doc = parse(&sample()).unwrap();
        doc.set("/Collectibles/Puzzletree Wood", 0.into()).unwrap();
        doc.set("/Collectibles/Wraithwood", 7.into()).unwrap();
        doc.set("/Accessories/Iron Temple Guard (Rare)", 3.into()).unwrap();
        let out = saved(&doc);
        let at = INV_SLOTS + (COLLECTION.0 + 1) * SLOT;
        assert_eq!((le16(&out, at), le16(&out, at + 2), le32(&out, at + 4), le16(&out, at + 12), out[at + 14]), (2002, 1, 3, 7, 5));
        assert!(out[at + SLOT..at + 2 * SLOT].iter().all(|&b| b == 0));
        assert_eq!(le32(&out, NEWEST), 42);
    }

    #[test]
    fn gems_and_classes_keep_their_books() {
        let mut doc = parse(&sample()).unwrap();
        assert!(doc.set("/Gems/Ironclad", 2.into()).is_err());
        doc.set("/Gems/Ironclad", 10.into()).unwrap();
        assert!(doc.set("/Class ranks/Noah/Zephyr", 11.into()).is_err(), "not ascended");
        doc.set("/Class ranks/Eunie/Medic Gunner", 20.into()).unwrap();
        doc.set("/Class ranks/Noah/Swordfighter", 10.into()).unwrap();
        doc.set("/Class ranks/Noah/Medic Gunner", 2.into()).unwrap();
        assert!(doc.view.pointer("/Class ranks/Noah/Yumsmith").is_none(), "nobody has it");
        let out = saved(&doc);
        assert_eq!(le16(&out, GEM_LEVELS), 12010);
        assert!(used(&out, GEM_POCKET).any(|s| s.1 == 12010 && s.2 == 1));
        assert_eq!(le32(&out, class_at(0, 1)), 1745);
        assert_eq!((le32(&out, class_at(0, 3)), le16(&out, class_at(0, 3) + 4)), (170, 2365));
        assert_eq!(le32(&out, class_at(2, 3)), 2105 + 375 * 2 + 495 * 2 + 620 * 2 + 745 * 2 + 805 + 925);
    }

    #[test]
    fn future_redeemed_saves_keep_their_characters() {
        let mut d = sample();
        put32(&mut d, FLAGS, FUTURE_REDEEMED.into());
        put32(&mut d, CHARS + 40 * CHAR_SIZE, 1);
        put32(&mut d, CHARS + 40 * CHAR_SIZE + 4, 100);
        let mut doc = parse(&d).unwrap();
        assert!(doc.view.pointer("/Gems").is_none());
        assert!(doc.set("/Characters/Character 1/Level", 1.into()).is_err());
        assert!(doc.set("/Characters/Character 41/Experience", 0.into()).is_err());
        doc.set("/Characters/Character 1/Level", 2.into()).unwrap();
        saved(&doc);
    }

    #[test]
    fn level_and_experience_stay_in_step() {
        let mut d = sample();
        put32(&mut d, CHARS + 4, 22_000);
        let mut doc = parse(&d).unwrap();
        let xp = |doc: &TreeDoc| doc.view.pointer("/Characters/Noah/Experience").unwrap().as_i64().unwrap();
        doc.set("/Characters/Noah/Level", 65.into()).unwrap();
        assert_eq!(xp(&doc), 586_580);
        doc.set("/Characters/Noah/Level", 20.into()).unwrap();
        assert_eq!(xp(&doc), 22_000);
        doc.set("/Characters/Noah/Experience", 611_414.into()).unwrap();
        assert_eq!(doc.view["Characters"]["Noah"]["Level"], 65);
        let out = saved(&doc);
        assert_eq!((le32(&out, CHARS), le32(&out, CHARS + 4)), (65, 611_414));
        assert_eq!((level_of(0), level_of(2440), level_of(2_571_920)), (1, 10, 99));
    }

    /// Research aid: SAVE_EDITOR_XC3 = a save file, XC3_OUT = where to write the edited copy.
    #[test]
    #[ignore]
    fn real_file() {
        let d = std::fs::read(std::env::var("SAVE_EDITOR_XC3").unwrap()).unwrap();
        let mut doc = parse(&d).unwrap();
        assert_eq!(saved(&doc), d);
        println!("{}", serde_json::to_string(&doc.view).unwrap());
        for (p, v) in [
            ("/Party/Nopon Coins (Gold)", 99), ("/Gems/Ironclad", 10), ("/Gems/Refined Blessing", 10), ("/Class ranks/Noah/Guardian Commander", 10),
            ("/Class ranks/Mio/Stalker", 5), ("/Class ranks/Eunie/Medic Gunner", 10), ("/Collectibles/Vvarga Razor Horn", 12), ("/Collectibles/Volffskin", 0),
        ] {
            doc.set(p, v.into()).unwrap_or_else(|e| panic!("{p}: {e}"));
        }
        let all: Vec<String> = doc.editable.keys().filter(|p| p.starts_with("/Accessories/")).map(|p| p.to_string()).collect();
        for p in all {
            doc.set(&p, 7.into()).or_else(|_| doc.set(&p, 8.into())).unwrap();
        }
        std::fs::write(std::env::var("XC3_OUT").unwrap(), saved(&doc)).unwrap();
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
