//! Xenoblade Chronicles 2 (Nintendo Switch) save files (`bf2savefile.sav`): a plain, unencrypted
//! binary with the magic `5B A1 03 00` and no checksum. 0x1176a0 bytes, or 0x126d90 since the
//! 1.5 update. Torna saves (`irasavefile.sav`) are laid out differently and stay closed here.
//!
//! Offsets after damysteryman's XC2SaveNETThingy (facts only): gold at 0x10, 16 driver records of
//! 0x5a0 bytes from 0x3c, the item box at 0xe98e8 and the last serial number of each kind of item
//! at 0xfbb88.
//!
//! A driver holds points and level of the four ideas, the id at 0x22, level at 0x94, bonus
//! experience at 0xb0, SP left and earned at 0xb8, and from 0xc0 one record of 20 bytes for each
//! kind of weapon: three arts, then the WP left and earned.
//!
//! An item is 12 bytes: 13 bits id, 6 bits kind, 10 bits amount and flags (bit 30 = worn), the
//! play time it was picked up, and its serial number. An empty slot is all zeros.

use super::xc2_tables::{Item, ACCESSORIES, AUX_CORES, BOOSTERS, COLLECTIBLES, CORE_CHIPS, CRYSTALS, CYLINDERS, POUCH_ITEMS, TREASURE, UNREFINED};
use crate::i18n::tx;
use crate::tree::{esc, int_in, insert_unique, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

pub const KIND: &str = "Xenoblade Chronicles 2 save";
const MAGIC: [u8; 4] = [0x5b, 0xa1, 0x03, 0x00];
const SIZES: [usize; 2] = [0x1176a0, 0x126d90];
const GOLD: usize = 0x10;
const DRIVERS: usize = 0x3c;
const DRIVER_SIZE: usize = 0x5a0;
const WEAPON_SIZE: usize = 20;
const ITEMS: usize = 0xe98e8;
const SLOT: usize = 12;
const SERIALS: usize = 0xfbb88;
const PLAY_TIME: usize = 0x1098d4;
const ETHER_CRYSTALS: usize = 0x10ad4c;
/// The most of one collectible the game holds.
pub const STACK: i64 = 99;
/// The longest counters are six digits wide.
const POINTS: i64 = 999_999;

/// The drivers by id, from 1. The records after these belong to guests.
const NAMES: [&str; 6] = ["Rex", "Nia", "Zeke", "Tora", "Vandham", "Mòrag"];
const IDEAS: [&str; 4] = ["Bravery", "Truth", "Compassion", "Justice"];
/// Idea points each level starts at (`BLD_Idea`).
const IDEA_STEPS: [u32; 11] = [0, 500, 1500, 3000, 5500, 10000, 17000, 27000, 41000, 60000, 84000];
/// Weapon kinds in the order of a driver's records, after an unused first one.
const WEAPONS: [&str; 26] = [
    "Aegis Sword", "Catalyst Scimitar", "Twin Rings", "Drill Shield", "Mech Arms", "Variable Saber", "Whipswords", "Big Bang Edge", "Dual Scythes",
    "Greataxe", "Megalance", "Ether Cannon", "Shield Hammer", "Chroma Katana", "Bitball", "Knuckle Claws", "Broadsword", "Nodachi",
    "Sword Tonfa (Malos)", "Calamity Scythe", "Cobra Bardiche", "Infinity Fans", "Brilliant Twinblades", "Decimation Cannon",
    "Rockrending Gauntlets", "Sword Tonfa",
];

/// One kind of item: where its slots start, how many, its number in the item records, and its
/// place in the list of serial numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pocket {
    at: usize,
    slots: usize,
    kind: u32,
    serial: usize,
}

const fn pocket(first: usize, slots: usize, kind: u32, serial: usize) -> Pocket {
    Pocket { at: ITEMS + first * SLOT, slots, kind, serial }
}

/// Items kept as a count, by group. The slots in between hold key items, info, and Poppi's parts.
const STACKS: [(&str, Pocket, &[Item]); 8] = [
    ("Core chips", pocket(0, 200, 1, 1), &CORE_CHIPS),
    ("Salvage cylinders", pocket(1600, 200, 5, 4), &CYLINDERS),
    ("Collectibles", pocket(2600, 500, 7, 8), &COLLECTIBLES),
    ("Treasure", pocket(3100, 200, 8, 9), &TREASURE),
    ("Unrefined aux cores", pocket(3300, 500, 9, 10), &UNREFINED),
    ("Pouch items", pocket(3800, 500, 10, 11), &POUCH_ITEMS),
    ("Core crystals", pocket(4300, 200, 11, 12), &CRYSTALS),
    ("Boosters", pocket(4500, 200, 12, 13), &BOOSTERS),
];
/// Items with a slot of their own for each one.
const SINGLES: [(&str, Pocket, &[Item]); 2] = [("Accessories", pocket(200, 900, 2, 2), &ACCESSORIES), ("Aux cores", pocket(1100, 500, 3, 3), &AUX_CORES)];

pub fn looks(d: &[u8]) -> bool {
    SIZES.contains(&d.len()) && d[..4] == MAGIC && le16(d, DRIVERS + 0x22) == 1
}

fn le16(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn le32(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

fn put32(d: &mut [u8], at: usize, v: u32) {
    d[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// The used slots of a pocket: (where, item id, amount).
fn used(d: &[u8], p: Pocket) -> impl Iterator<Item = (usize, u16, i64)> + '_ {
    (0..p.slots).map(move |i| p.at + i * SLOT).filter_map(move |at| {
        let w = le32(d, at);
        (w & 0x1fff != 0 && w >> 13 & 0x3f == p.kind).then_some((at, (w & 0x1fff) as u16, i64::from(w >> 19 & 0x3ff)))
    })
}

#[derive(Clone, Copy, Debug)]
enum Leaf {
    /// A number of four bytes: (where, largest).
    Num(usize, i64),
    /// SP or WP left; what was earned in all, right after, goes up by as much.
    Points(usize, i64),
    /// The level of an idea: (where, level now).
    Idea(usize, i64),
    /// The amount in an item slot: (where, smallest, largest). 0 empties the slot.
    Item(usize, i64, i64),
    /// An item that isn't in the bag yet.
    NewItem(Pocket, u16, i64),
    /// How many slots hold one accessory or aux core: (pocket, id, now, largest).
    Copies(Pocket, u16, i64, i64),
}

#[derive(Clone, Debug)]
struct Save {
    data: Arc<Vec<u8>>,
    leaves: Arc<Vec<Leaf>>,
}

/// Puts an item in the first empty slot of its pocket.
fn add_item(d: &mut [u8], p: Pocket, id: u16, amount: i64) -> Result<(), String> {
    let at = (0..p.slots).map(|i| p.at + i * SLOT).find(|&at| d[at..at + SLOT].iter().all(|&b| b == 0)).ok_or("The bag has no free slot.")?;
    let serial = le32(d, SERIALS + 4 * p.serial).max(used(d, p).map(|(at, ..)| le32(d, at + 8) & 0x3ff_ffff).max().unwrap_or(0)).saturating_add(1);
    put32(d, SERIALS + 4 * p.serial, serial);
    put32(d, at, u32::from(id) | p.kind << 13 | (amount as u32) << 19);
    let now = le32(d, PLAY_TIME);
    put32(d, at + 4, now);
    put32(d, at + 8, serial);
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
                Leaf::Num(at, _) => put32(&mut d, at, n as u32),
                Leaf::Points(at, _) => {
                    let more = (n as u32).saturating_sub(le32(&self.data, at));
                    put32(&mut d, at, n as u32);
                    let all = le32(&self.data, at + 4).saturating_add(more);
                    put32(&mut d, at + 4, all);
                }
                Leaf::Idea(at, now) => {
                    if n != now {
                        put32(&mut d, at, IDEA_STEPS[n as usize]);
                        put32(&mut d, at + 4, n as u32);
                    }
                }
                Leaf::Item(at, ..) if n == 0 => d[at..at + SLOT].fill(0),
                Leaf::Item(at, ..) => {
                    let w = le32(&d, at) & !(0x3ff << 19) | (n as u32) << 19;
                    put32(&mut d, at, w);
                }
                Leaf::NewItem(p, id, _) => new.push((p, id, n)),
                Leaf::Copies(p, id, now, _) => new.extend((now..n).map(|_| (p, id, 1))),
            }
        }
        for (p, id, n) in new {
            if n > 0 {
                add_item(&mut d, p, id, n)?;
            }
        }
        Ok(d)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let (lo, hi) = match self.leaves[leaf] {
            Leaf::Num(_, most) | Leaf::Points(_, most) => (0, most),
            Leaf::Idea(..) => (0, IDEA_STEPS.len() as i64 - 1),
            Leaf::Item(_, lo, hi) => (lo, hi),
            Leaf::NewItem(_, _, most) => (0, most),
            Leaf::Copies(_, _, now, most) => (now, most),
        };
        int_in(v, lo.into(), hi.into(), "This value").map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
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

    /// Items with a count: those in the bag, and at 0 the ones that can be added.
    fn stacks(&mut self, d: &[u8], group: &str, p: Pocket, names: &[Item]) -> Value {
        let mut m = Map::new();
        let mut have: HashMap<u16, usize> = HashMap::new();
        for (_, id, _) in used(d, p) {
            *have.entry(id).or_default() += 1;
        }
        for (at, id, amount) in used(d, p) {
            let row = names.iter().find(|r| r.0 == id);
            // Used up only where the item stays listed afterwards.
            let spend = have[&id] == 1 && row.is_some_and(|r| r.2 > 0);
            let mut name = name(row, id);
            if have[&id] > 1 {
                name = format!("{name} (slot {})", (at - p.at) / SLOT + 1);
            }
            self.add(&mut m, group, &name, amount, Leaf::Item(at, if spend { 0 } else { amount.min(1) }, row.map_or(0, |r| i64::from(r.2)).max(amount)));
        }
        for (id, name, most) in names.iter().filter(|r| r.2 > 0 && !have.contains_key(&r.0)) {
            self.add(&mut m, group, name, 0, Leaf::NewItem(p, *id, i64::from(*most)));
        }
        Value::Object(m)
    }

    /// Items with a slot each, as how many there are. They may be worn, so they only go up.
    fn singles(&mut self, d: &[u8], group: &str, p: Pocket, names: &[Item]) -> Value {
        let mut m = Map::new();
        let mut have: BTreeMap<u16, i64> = names.iter().filter(|r| r.2 > 0).map(|r| (r.0, 0)).collect();
        for (_, id, _) in used(d, p) {
            *have.entry(id).or_default() += 1;
        }
        for (id, n) in have {
            let row = names.iter().find(|r| r.0 == id);
            let most = row.map_or(0, |r| i64::from(r.2)).max(n);
            self.add(&mut m, group, &name(row, id), n, Leaf::Copies(p, id, n, most));
        }
        Value::Object(m)
    }
}

fn name(row: Option<&Item>, id: u16) -> String {
    row.map_or_else(|| format!("Item {id}"), |r| r.1.to_string())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Xenoblade Chronicles 2 save".into());
    }
    let mut b = Build::default();
    let mut root = Map::new();

    let mut party = Map::new();
    b.add(&mut party, "Party", "Gold", le32(d, GOLD).into(), Leaf::Num(GOLD, 99_999_999));
    party.insert("Ether crystals".into(), le32(d, ETHER_CRYSTALS).into());
    let time = le32(d, PLAY_TIME);
    party.insert("Play time".into(), format!("{}:{:02}:{:02}", time >> 12, time >> 6 & 63, time & 63).into());
    root.insert("Party".into(), Value::Object(party));

    let (mut drivers, mut weapons) = (Map::new(), Map::new());
    for i in 0..NAMES.len() {
        let at = DRIVERS + i * DRIVER_SIZE;
        let (id, level) = (usize::from(le16(d, at + 0x22)), le16(d, at + 0x94));
        let Some(&name) = id.checked_sub(1).and_then(|i| NAMES.get(i)) else { continue };
        if level == 0 || level > 99 || drivers.contains_key(name) {
            continue;
        }
        let group = format!("Drivers/{name}");
        let mut m = Map::new();
        m.insert("Level".into(), level.into());
        b.add(&mut m, &group, "Bonus experience", le32(d, at + 0xb0).into(), Leaf::Num(at + 0xb0, 99_999_999));
        b.add(&mut m, &group, "SP", le32(d, at + 0xb8).into(), Leaf::Points(at + 0xb8, POINTS));
        for (k, idea) in IDEAS.iter().enumerate() {
            let at = at + 8 * k;
            let level = le32(d, at + 4);
            if level < IDEA_STEPS.len() as u32 {
                b.add(&mut m, &group, idea, level.into(), Leaf::Idea(at, level.into()));
            }
        }
        drivers.insert(name.into(), Value::Object(m));
        let group = format!("Weapon points/{name}");
        let mut m = Map::new();
        for (k, weapon) in WEAPONS.iter().enumerate() {
            let at = at + 0xc0 + (k + 1) * WEAPON_SIZE + 12;
            // Kinds nobody has fought with yet have no arts to spend points on.
            if le32(d, at + 4) > 0 {
                b.add(&mut m, &group, weapon, le32(d, at).into(), Leaf::Points(at, POINTS));
            }
        }
        weapons.insert(name.into(), Value::Object(m));
    }
    root.insert("Drivers".into(), Value::Object(drivers));
    root.insert("Weapon points".into(), Value::Object(weapons));

    for (group, p, names) in STACKS {
        root.insert(group.into(), b.stacks(d, group, p, names));
    }
    for (group, p, names) in SINGLES {
        root.insert(group.into(), b.singles(d, group, p, names));
    }

    let back = Save { data: Arc::new(d.to_vec()), leaves: Arc::new(b.leaves) };
    Ok(TreeDoc::new(Value::Object(root), b.editable, KIND, Box::new(back)).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{verified, Content};

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; SIZES[0]];
        d[..4].copy_from_slice(&MAGIC);
        put32(&mut d, GOLD, 1000);
        put32(&mut d, PLAY_TIME, 12 << 12 | 5 << 6 | 9);
        for i in 0..16usize {
            let at = DRIVERS + i * DRIVER_SIZE;
            d[at + 0x22] = i as u8 + 1;
            d[at + 0x94] = 20;
        }
        for (at, v) in [(0, 1600), (4, 2), (0xb0, 500), (0xb8, 100), (0xbc, 900), (0xd4 + 12, 40), (0xd4 + 16, 240)] {
            put32(&mut d, DRIVERS + at, v);
        }
        add_item(&mut d, STACKS[2].1, 1, 5).unwrap();
        add_item(&mut d, STACKS[2].1, 14, 7).unwrap();
        add_item(&mut d, SINGLES[0].1, 1, 1).unwrap();
        d
    }

    /// Saves the way the program does: the bytes have to read back as edited.
    fn saved(doc: &TreeDoc) -> Vec<u8> {
        let out = doc.to_bytes().unwrap();
        assert!(verified(&Content::Tree(Box::new(parse(&out).unwrap())), &Content::Tree(Box::new(doc.clone()))), "reads back as edited");
        out
    }

    #[test]
    fn drivers() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(saved(&doc), d);
        assert_eq!(doc.view["Party"]["Play time"], "12:05:09");
        assert_eq!(doc.view["Drivers"].as_object().unwrap().len(), 6);
        doc.set("/Party/Gold", 99_999_999.into()).unwrap();
        doc.set("/Drivers/Rex/SP", 600.into()).unwrap();
        doc.set("/Drivers/Rex/Bravery", 10.into()).unwrap();
        assert!(doc.set("/Drivers/Rex/Truth", 11.into()).is_err());
        doc.set("/Weapon points/Rex/Aegis Sword", 10.into()).unwrap();
        let out = saved(&doc);
        let at = DRIVERS;
        assert_eq!((le32(&out, at + 0xb8), le32(&out, at + 0xbc)), (600, 1400));
        assert_eq!((le32(&out, at + 0xd4 + 12), le32(&out, at + 0xd4 + 16)), (10, 240), "points spent stay earned");
        assert_eq!((le32(&out, at), le32(&out, at + 4)), (84000, 10));
    }

    #[test]
    fn two_stacks_of_one_item_stay_apart() {
        let mut d = sample();
        add_item(&mut d, STACKS[2].1, 1, 9).unwrap();
        let mut doc = parse(&d).unwrap();
        let name = COLLECTIBLES[0].1;
        doc.set(&format!("/Collectibles/{name} (slot 3)"), 20.into()).unwrap();
        assert!(doc.set(&format!("/Collectibles/{name} (slot 1)"), 0.into()).is_err());
        saved(&doc);
    }

    #[test]
    fn items() {
        let mut doc = parse(&sample()).unwrap();
        let col = |id: u16| COLLECTIBLES.iter().find(|c| c.0 == id).unwrap().1;
        doc.set(&format!("/Collectibles/{}", col(1)), 99.into()).unwrap();
        doc.set(&format!("/Collectibles/{}", col(14)), 0.into()).unwrap();
        doc.set(&format!("/Collectibles/{}", col(15)), 3.into()).unwrap();
        assert!(doc.set(&format!("/Collectibles/{}", col(15)), 100.into()).is_err());
        assert!(doc.set("/Boosters/Bravery Booster", 6.into()).is_err());
        assert!(doc.set("/Accessories/Abyss Vest", 0.into()).is_err(), "it may be worn");
        doc.set("/Accessories/Abyss Vest", 3.into()).unwrap();
        let out = saved(&doc);
        let p = STACKS[2].1;
        assert_eq!(used(&out, p).map(|(at, id, n)| (at - p.at, id, n)).collect::<Vec<_>>(), [(0, 1, 99), (SLOT, 15, 3)]);
        assert_eq!((le32(&out, p.at + SLOT + 4), le32(&out, p.at + SLOT + 8), le32(&out, SERIALS + 32)), (12 << 12 | 5 << 6 | 9, 3, 3));
        assert_eq!(used(&out, SINGLES[0].1).count(), 3);
        assert_eq!(le32(&out, SERIALS + 8), 3);
    }

    /// Research aid: SAVE_EDITOR_XC2 = a save file, XC2_OUT = where to write the edited copy.
    #[test]
    #[ignore]
    fn real_file() {
        let d = std::fs::read(std::env::var("SAVE_EDITOR_XC2").unwrap()).unwrap();
        let mut doc = parse(&d).unwrap();
        assert_eq!(saved(&doc), d);
        println!("{}", serde_json::to_string(&doc.view).unwrap());
        let mut all: Vec<String> = doc.editable.keys().map(|p| p.to_string()).collect();
        all.sort();
        for p in all {
            let most = match p.split('/').nth(1).unwrap() {
                "Party" => 99_999_999,
                "Accessories" => 1,
                "Aux cores" => i64::from(p.ends_with(" V")),
                "Drivers" if p.ends_with("SP") => 200_000,
                "Drivers" if p.ends_with("experience") => 20_000_000,
                "Drivers" => 10,
                "Weapon points" => 300_000,
                _ => 99,
            };
            let now = doc.view.pointer(&p).and_then(Value::as_i64).unwrap();
            let set = [most, 10, 5, 3].iter().any(|m| doc.set(&p, now.max(*m).into()).is_ok());
            assert!(set, "{p}");
        }
        std::fs::write(std::env::var("XC2_OUT").unwrap(), saved(&doc)).unwrap();
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
