//! Slime Rancher (the first game, 1.3 and 1.4) saves: Monomi Park's tagged records.
//!
//! ```text
//! record = tag (7-bit length + ASCII), i32 version, 00 30, body, 00 40
//! ```
//!
//! Bodies have no lengths, so only a few records are read, found by their exact header bytes:
//! the player (`SRPL` version 14: i32 health, energy, radiation, newbucks, slime keys, an i32,
//! the game version text, two i32, two `SRV3` positions, then the upgrade list (i32 count and
//! ids), two i32, the vacpack slot count and that many `SRAD` slots) and the load-screen
//! summary (`SRGSUMM` version 4: game version text, i32, i32, newbucks), whose newbucks are
//! kept equal to the player's. A slot is `SRAD` version 2: i32 item id, i32 count, then an
//! `SRSED` record (i32 n and n pairs of i32 and float: how the slime feels), the same record
//! the ranch's storage (silos) keeps. The record framing matches SavePrism's notes on Slime
//! Rancher 2 (MIT), and upgrade ids follow the game's upgrade list.
//!
//! The rest of the player record is dictionaries and lists: the slots by vacpack mode, mail,
//! the upgrades on sale and their locks, progress (two), blueprints, those on sale and their
//! locks, gadgets, refinery counts, the region, the maps found and two flags. The order of the
//! last few is the one SRML keeps them in. Refinery counts are only offered when the save has
//! some, all of things a refinery takes. The world record (`SRW` version 22) starts with the
//! plort market: how flooded it is with each plort, 0 for the full price.

use super::bytes::ReadBytes;
use super::bytes::i32_at;
use super::slime2::{count_fits, Cursor, Dict, PAIR};
use super::slime_items::ITEMS;
use crate::tree::{int_in, num, round_f32, Backend, Patches, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Slime Rancher save";
const ROOT: &[u8] = b"\x06SRGAME";
const PLAYER: &[u8] = b"\x04SRPL\x0e\x00\x00\x00\x00\x30";
/// The player and world records of game version 1.3; the values read from them sit in the same places.
const PLAYER_1_3: &[u8] = b"\x04SRPL\x0d\x00\x00\x00\x00\x30";
const WORLD_1_3: &[u8] = b"\x03SRW\x13\x00\x00\x00\x00\x30";
const SUMMARY: &[u8] = b"\x07SRGSUMM\x04\x00\x00\x00\x00\x30";
const POSITION: &[u8] = b"\x04SRV3\x02\x00\x00\x00\x00\x30";
const SLOT: &[u8] = b"\x04SRAD\x02\x00\x00\x00\x00\x30";
const EMOTIONS: &[u8] = b"\x05SRSED\x02\x00\x00\x00\x00\x30";
const RANCH: &[u8] = b"\x07SRRANCH";
/// The record after the ranch's plots (the world's actors); the ranch ends where it starts.
const ACTOR: &[u8] = b"\x04SRAD\x09\x00\x00\x00\x00\x30";
const ACTOR_1_3: &[u8] = b"\x04SRAD\x05\x00\x00\x00\x00\x30";

const WORLD: &[u8] = b"\x03SRW\x16\x00\x00\x00\x00\x30";
/// The record after the player's lists.
const DECORATIONS: &[u8] = b"\x05SRDZR\x01\x00\x00\x00\x00\x30";

/// What the refinery holds of each thing at most.
pub const MAX_REFINERY: i64 = 999;
/// The highest whole number a 32-bit float holds exactly.
const MAX_MARKET: f64 = 16_777_216.0;

const FIELDS: [(&str, usize, i64); 5] = [
    ("Newbucks", 12, i32::MAX as i64),
    ("Health", 0, i32::MAX as i64),
    ("Energy", 4, i32::MAX as i64),
    ("Radiation", 8, i32::MAX as i64),
    ("Slime keys", 16, 999),
];

/// `(upgrade id, name shown)`: the vacpack upgrades, in the game's own numbering. Ids not listed
/// (and the unused fourth treasure cracker) stay in the file untouched.
pub const UPGRADES: &[(i32, &str)] = &[
    (0, "Health 1"),
    (1, "Health 2"),
    (2, "Health 3"),
    (15, "Health 4"),
    (3, "Energy 1"),
    (4, "Energy 2"),
    (5, "Energy 3"),
    (6, "Tank 1"),
    (7, "Tank 2"),
    (8, "Tank 3"),
    (14, "Tank 4"),
    (9, "Jetpack"),
    (10, "Jetpack efficiency"),
    (11, "Air burst"),
    (12, "Run 1"),
    (16, "Run 2"),
    (13, "Water tank slot"),
    (100, "Cracker 1"),
    (101, "Cracker 2"),
    (102, "Cracker 3"),
];

/// `(gadget id, name)`: what the gadget shop builds once its blueprint is known. Ids from a
/// public list; names as in the game. Gadgets the game never gives out are left off.
pub const GADGETS: &[(i32, &str)] = &[
    (100, "Novice Drill"),
    (101, "Advanced Drill"),
    (102, "Master Drill"),
    (103, "Titan Drill"),
    (110, "Novice Pump"),
    (111, "Advanced Pump"),
    (112, "Master Pump"),
    (113, "Abyssal Pump"),
    (120, "Novice Apiary"),
    (121, "Advanced Apiary"),
    (122, "Master Apiary"),
    (123, "Royal Apiary"),
    (200, "Pink Teleporter"),
    (201, "Blue Teleporter"),
    (202, "Violet Teleporter"),
    (203, "Grey Teleporter"),
    (204, "Green Teleporter"),
    (205, "Red Teleporter"),
    (206, "Amber Teleporter"),
    (207, "Gold Teleporter"),
    (208, "Berry Teleporter"),
    (209, "Cocoa Teleporter"),
    (210, "Butterscotch Teleporter"),
    (300, "Pink Warp Depot"),
    (301, "Blue Warp Depot"),
    (302, "Violet Warp Depot"),
    (303, "Grey Warp Depot"),
    (304, "Green Warp Depot"),
    (305, "Red Warp Depot"),
    (306, "Amber Warp Depot"),
    (307, "Gold Warp Depot"),
    (308, "Berry Warp Depot"),
    (309, "Cocoa Warp Depot"),
    (310, "Butterscotch Warp Depot"),
    (390, "Market Link"),
    (400, "Med Station"),
    (410, "Hydro Turret"),
    (411, "Super Hydro Turret"),
    (430, "Taming Bell"),
    (460, "Spring Pad"),
    (461, "Potted Tactus"),
    (462, "Refinery Link"),
    (463, "Slimeball Hoop"),
    (464, "Slime Stage"),
    (465, "Echo Net"),
    (500, "Pink Slime Lamp"),
    (501, "Blue Slime Lamp"),
    (502, "Violet Slime Lamp"),
    (503, "Grey Slime Lamp"),
    (504, "Green Slime Lamp"),
    (505, "Red Slime Lamp"),
    (506, "Amber Slime Lamp"),
    (507, "Gold Slime Lamp"),
    (508, "Berry Slime Lamp"),
    (509, "Cocoa Slime Lamp"),
    (510, "Butterscotch Slime Lamp"),
    (600, "Handlebar Fashion Pod"),
    (601, "Shady Fashion Pod"),
    (602, "Clip-On Fashion Pod"),
    (603, "Googly Fashion Pod"),
    (604, "Serious Fashion Pod"),
    (605, "Smart Fashion Pod"),
    (606, "Cute Fashion Pod"),
    (607, "Royal Fashion Pod"),
    (608, "Dandy Fashion Pod"),
    (609, "Piratey Fashion Pod"),
    (610, "Heroic Fashion Pod"),
    (611, "Galactic Fashion Pod"),
    (699, "Fashion Pod Remover"),
    (700, "Novice Gordo Snare"),
    (701, "Advanced Gordo Snare"),
    (702, "Master Gordo Snare"),
    (11000, "Sponge Tree"),
    (11001, "Sponge Shrub"),
    (11002, "Pink Coral Columns"),
    (11003, "Coral Grass Patch"),
    (12000, "Mossy Tree"),
    (12001, "Mossy Tree Stump"),
    (12002, "Glow Cones"),
    (12003, "Wildflower Patch"),
    (12004, "Jumbo Shroom"),
    (13000, "Minty Grass Patch"),
    (13001, "Blue Coral Columns"),
    (13002, "Hexium Formation"),
    (13003, "Crystal Cluster"),
    (13004, "Fireflower Patch"),
    (14000, "Sunburst Tree"),
    (14001, "Verdant Grass Patch"),
    (14002, "Star Flower Patch"),
    (14003, "Ruined Pillar"),
    (14004, "Glow Sticks"),
    (14005, "Crystal Sconce"),
    (15000, "Fiery Glass Sculpture"),
    (15001, "Thundering Glass Sculpture"),
    (15002, "Towering Glass Sculpture"),
    (15003, "Palm Tree"),
    (15004, "Palm Sprout"),
    (15005, "Coil Grass"),
    (15006, "Ruined Desert Column"),
    (15007, "Ruined Desert Blocks"),
    (16000, "Cave Rocks"),
    (16001, "Glow Rocks"),
    (16002, "Carved Rocks"),
    (16003, "Peach Cloud Tree"),
    (16004, "Wild Coral Columns"),
    (16005, "Wild Grass Patch"),
    (16006, "Cotton Flower Patch"),
    (17000, "Small Magneticore Array"),
    (17001, "Tall Magneticore Array"),
    (17002, "Sturdy Magneticore Array"),
    (17003, "Ornate Magneticore Array"),
    (17004, "Nimble Grass Patch"),
    (17005, "Nimble Needle Tree"),
    (17100, "Battery Tower"),
    (17101, "Digi Panel"),
    (17102, "Digi Shrub"),
    (17103, "Digi Tree"),
    (17104, "Field Kit"),
    (17105, "Supply Drop"),
    (18000, "Drone"),
    (18001, "Advanced Drone"),
    (19000, "Chicken Cloner"),
    (19001, "Portable Water Tap"),
    (19002, "Fruit Slime Bait"),
    (19003, "Portable Scareslime"),
    (19005, "Dash Pad"),
    (19006, "Veggie Slime Bait"),
    (19007, "Meat Slime Bait"),
];

/// Gadgets that came with the updates after version 1.3.
fn since_1_4(id: i32) -> bool {
    matches!(id, 609..=611 | 17100..=17105 | 18001 | 19000..=19007)
}

/// The most a slot of the vacpack holds with every tank upgrade.
pub const MAX_COUNT: i64 = 100;
/// The most a slot of a silo or a warp depot holds.
const MAX_STORED: i64 = 300;

fn find_once(d: &[u8], pat: &[u8]) -> Option<usize> {
    let mut it = d.windows(pat.len()).enumerate().filter(|(_, w)| *w == pat).map(|(i, _)| i);
    let first = it.next()?;
    it.next().is_none().then_some(first)
}

/// One `SRAD` slot: where its id and count are and where its emotion data sits.
#[derive(Clone, Debug)]
struct Slot {
    id: usize,
    count: usize,
    /// The emotion record's body (its i32 n and the pairs); cleared when the item changes.
    emotions: (usize, usize),
}

/// Reads the slot starting at `at` (its tag); returns it and where it ends.
fn slot_at(d: &[u8], at: usize) -> Option<(Slot, usize)> {
    if !d.get(at..)?.starts_with(SLOT) {
        return None;
    }
    let id = at + SLOT.len();
    let count = id + 4;
    let sed = count + 4;
    if !d.get(sed..)?.starts_with(EMOTIONS) {
        return None;
    }
    let body = sed + EMOTIONS.len();
    let n = usize::try_from(i32_at(d, body)?).ok().filter(|n| *n <= 64)?;
    let end = body + 4 + 8 * n;
    // The emotion record, then the slot, each closed by 00 40.
    (d.get(end..end + 4)? == [0, 0x40, 0, 0x40]).then_some(())?;
    Some((Slot { id, count, emotions: (body, end) }, end + 4))
}

#[derive(Clone, Debug)]
struct Save {
    raw: Vec<u8>,
    player: usize,
    /// Where the summary's newbucks are.
    summary_money: Option<usize>,
    /// The upgrade list: where its count is, where it ends, and the ids in it.
    upgrades: Option<Ids>,
    pack: Vec<Slot>,
    storage: Vec<Slot>,
    refinery: Option<Dict>,
    /// The blueprints known, like `upgrades`.
    blueprints: Option<Ids>,
    /// `(plort, how much, where that is)`.
    market: Vec<(i32, f32, usize)>,
}

fn name_of(id: i32) -> Option<&'static str> {
    ITEMS.iter().find(|(i, _)| i.parse() == Ok(id)).map(|(_, n)| *n)
}

fn is_plort(id: i32) -> bool {
    name_of(id).is_some_and(|n| n.ends_with(" Plort"))
}

/// Plorts and science resources; the echoes are for placing, and quicksilver isn't taken.
fn refined(id: i32) -> bool {
    (is_plort(id) && id != 167) || (matches!(id, 11000..=11019) && !matches!(id, 11012..=11015))
}

/// A list of ids: where its count is, where it ends, and the ids.
type Ids = (usize, usize, Vec<i32>);

/// The blueprints and the refinery's counts, from the player's lists. `at` is where the slots
/// start.
fn science(d: &[u8], at: usize) -> Option<(Ids, Dict)> {
    let mut c = Cursor { d, at };
    for _ in 0..c.count(10)? {
        c.i32()?;
        for _ in 0..c.count(30)? {
            c.at = slot_at(d, c.at)?.1;
        }
        c.is(PAIR)?;
    }
    for _ in 0..c.count(17)? {
        c.open("SRMAIL")?;
        c.i32()?;
        c.text()?;
        c.flag()?;
        c.close()?;
    }
    let locks = |c: &mut Cursor| {
        (0..c.count(15)?).try_for_each(|_| {
            c.i32()?;
            c.flag()?;
            c.take(8)?;
            c.is(PAIR)
        })
    };
    c.ints()?;
    locks(&mut c)?;
    c.dict()?;
    for _ in 0..c.count(14)? {
        c.take(12)?;
        c.is(PAIR)?;
    }
    let from = c.at;
    let known = c.ints()?;
    let blueprints = (from, c.at, known);
    c.ints()?;
    locks(&mut c)?;
    c.dict()?;
    let counts = c.dict()?;
    c.i32()?;
    c.ints()?;
    if c.flag()? {
        c.take(8)?;
    }
    // Version 1.3 closes here; later ones have one more flag and the decorizer.
    if d.get(c.at + 1..)?.starts_with(DECORATIONS) {
        c.flag()?;
    } else {
        c.close()?;
    }
    Some((blueprints, counts))
}

/// The plort market, near the start of the world record.
fn market(d: &[u8]) -> Option<Vec<(i32, f32, usize)>> {
    let from = find_once(d, WORLD).or_else(|| find_once(d, WORLD_1_3))? + WORLD.len();
    let read = |at: usize| -> Option<Vec<(i32, f32, usize)>> {
        let mut c = Cursor { d, at };
        let n = c.count(10).filter(|n| (10..=40).contains(n))?;
        (0..n)
            .map(|_| {
                let id = c.i32().filter(|id| is_plort(*id))?;
                let v = f32::from_le_bytes(c.take(4)?.try_into().ok()?);
                let at = c.at - 4;
                c.is(PAIR)?;
                (0.0..=MAX_MARKET as f32).contains(&v).then_some((id, v, at))
            })
            .collect()
    };
    (from..from + 256).find_map(read)
}

/// The upgrade list and the vacpack slots behind the player's fixed fields.
type Lists = (Ids, Vec<Slot>, Option<Ids>, Option<Dict>);

fn player_lists(d: &[u8], player: usize) -> Option<Lists> {
    // Fixed fields (24 bytes), the game version text, two i32, two positions.
    let text = player + 24;
    let mut at = text + 1 + usize::from(*d.get(text)?) + 8;
    for _ in 0..2 {
        d.get(at..)?.starts_with(POSITION).then_some(())?;
        at += POSITION.len() + 12;
        (d.get(at..at + 2)? == [0, 0x40]).then_some(())?;
        at += 2;
    }
    let n = usize::try_from(i32_at(d, at)?).ok().filter(|n| *n <= 64)?;
    let ids: Vec<i32> = (0..n).map(|i| i32_at(d, at + 4 + 4 * i)).collect::<Option<_>>()?;
    let end = at + 4 + 4 * n;
    let (blueprints, refinery) = science(d, end).unzip();
    let refinery = refinery.filter(|r| !r.pairs.is_empty() && r.pairs.iter().all(|(id, n, _)| refined(*id) && *n >= 0));
    let slots = usize::try_from(i32_at(d, end + 8)?).ok().filter(|n| (1..=16).contains(n))?;
    let mut at = end + 12;
    let mut pack = vec![];
    for _ in 0..slots {
        let (slot, next) = slot_at(d, at)?;
        pack.push(slot);
        at = next;
    }
    Some(((at_count(end, n), end, ids), pack, blueprints, refinery))
}

fn at_count(end: usize, n: usize) -> usize {
    end - 4 - 4 * n
}

/// The ranch's own slots (silos and the like): every slot between the ranch header and the actors.
fn ranch_slots(d: &[u8]) -> Vec<Slot> {
    let Some(from) = find_once(d, RANCH) else { return vec![] };
    let to = d[from..].windows(ACTOR.len()).position(|w| w == ACTOR || w == ACTOR_1_3).map_or(d.len(), |p| from + p);
    let mut out = vec![];
    let mut at = from;
    while at < to {
        match slot_at(d, at) {
            Some((slot, next)) => {
                out.push(slot);
                at = next;
            }
            None => at += 1,
        }
    }
    out
}

fn open(d: &[u8]) -> Option<Save> {
    if !d.starts_with(ROOT) {
        return None;
    }
    let player = find_once(d, PLAYER).or_else(|| find_once(d, PLAYER_1_3))? + PLAYER.len();
    i32_at(d, player + 20)?;
    let summary_money = find_once(d, SUMMARY).and_then(|s| {
        let at = s + SUMMARY.len();
        let n = *d.get(at)? as usize;
        (n < 0x80).then_some(at + 1 + n + 8)
    });
    // The summary's copy only counts when it agrees with the player's.
    let summary_money = summary_money.filter(|&at| i32_at(d, at) == i32_at(d, player + 12));
    let (upgrades, pack, blueprints, refinery) = match player_lists(d, player) {
        Some((u, p, b, r)) => (Some(u), p, b, r),
        None => (None, vec![], None, None),
    };
    let storage = ranch_slots(d).into_iter().filter(|s| pack.iter().all(|p| p.id != s.id)).collect();
    Some(Save { raw: d.to_vec(), player, summary_money, upgrades, pack, storage, refinery, blueprints, market: market(d).unwrap_or_default() })
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(ROOT)
}

/// What a leaf of the tree is.
#[derive(Clone, Copy, Debug)]
enum Leaf {
    Field(usize),
    Upgrade(i32),
    Item(bool, usize),
    Count(bool, usize),
    /// The whole list, by name.
    Blueprints,
    Refinery(i32),
    Market(usize),
}

#[derive(Clone, Debug)]
struct B(Save, Vec<Leaf>);

/// An item's name; one that isn't listed goes by its number.
fn shown(id: i32) -> String {
    name_of(id).map_or_else(|| id.to_string(), str::to_string)
}

fn gadget(id: i32) -> String {
    GADGETS.iter().find(|g| g.0 == id).map_or_else(|| id.to_string(), |g| g.1.to_string())
}

fn id_of(name: &str) -> Option<i32> {
    ITEMS.iter().find(|(_, n)| *n == name).map_or(name, |(i, _)| *i).parse().ok()
}

/// The items a slot can hold, A to Z after the empty slot.
fn names() -> Arc<Vec<String>> {
    static NAMES: OnceLock<Arc<Vec<String>>> = OnceLock::new();
    NAMES
        .get_or_init(|| {
            let mut v: Vec<String> = ITEMS.iter().map(|(_, n)| n.to_string()).collect();
            v[1..].sort();
            v.dedup();
            Arc::new(v)
        })
        .clone()
}

fn int(v: &Value) -> Option<i32> {
    v.as_i64().and_then(|n| i32::try_from(n).ok())
}

impl B {
    fn slot(&self, storage: bool, i: usize) -> &Slot {
        if storage { &self.0.storage[i] } else { &self.0.pack[i] }
    }

    /// The gadgets this save's version of the game has.
    fn buildable(&self) -> impl Iterator<Item = &'static (i32, &'static str)> {
        let old = i32_at(&self.0.raw, self.0.player - 6) == Some(13);
        GADGETS.iter().filter(move |g| !(old && since_1_4(g.0)))
    }

    /// The ids of a list of blueprints: gadgets by name, each once, or what the file had.
    fn gadgets(&self, v: &Value) -> Result<Vec<i32>, String> {
        let own = self.0.blueprints.as_ref().map_or(&[][..], |b| &b.2);
        let mut ids: Vec<i32> = vec![];
        for name in v.as_array().ok_or(problem!(Kind, "Must be a list"))? {
            let id = own.iter().copied().chain(self.buildable().map(|g| g.0)).find(|&id| Some(gadget(id).as_str()) == name.as_str());
            let id = id.ok_or(problem!(OtherFile, "Not a gadget that has a blueprint"))?;
            if ids.contains(&id) && own.iter().filter(|x| **x == id).count() < 2 {
                return Err("A blueprint is known once".into());
            }
            ids.push(id);
        }
        Ok(ids)
    }
}

impl Backend for B {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        let (mut upgrades, mut blueprints) = (None, None);
        let mut slots: Vec<(bool, usize)> = vec![];
        let mut refinery = vec![];
        for (id, v) in changes {
            match self.1[*id] {
                Leaf::Field(f) => {
                    let n = int(v).ok_or(problem!(Whole))?;
                    let at = self.0.player + FIELDS[f].1;
                    p.add(at, at + 4, n.to_le_bytes().to_vec());
                    if f == 0 {
                        if let Some(s) = self.0.summary_money {
                            p.add(s, s + 4, n.to_le_bytes().to_vec());
                        }
                    }
                }
                Leaf::Upgrade(u) => {
                    let list = upgrades.get_or_insert_with(|| self.0.upgrades.as_ref().map(|u| u.2.clone()).unwrap_or_default());
                    let on = v.as_bool().ok_or(problem!(OnOff))?;
                    list.retain(|x| *x != u);
                    if on {
                        list.push(u);
                    }
                }
                Leaf::Blueprints => blueprints = Some(self.gadgets(v)?),
                Leaf::Refinery(item) => refinery.push((item, int(v).ok_or(problem!(Whole))?)),
                Leaf::Market(i) => {
                    let at = self.0.market[i].2;
                    p.add(at, at + 4, (v.as_f64().ok_or(problem!(Number))? as f32).to_le_bytes().to_vec());
                }
                Leaf::Item(st, i) | Leaf::Count(st, i) => {
                    if !slots.contains(&(st, i)) {
                        slots.push((st, i));
                    }
                }
            }
        }
        for (at, list) in [(&self.0.upgrades, upgrades), (&self.0.blueprints, blueprints)] {
            if let (Some((from, end, _)), Some(list)) = (at, list) {
                let mut b = (list.len() as i32).to_le_bytes().to_vec();
                list.iter().for_each(|u| b.extend(u.to_le_bytes()));
                p.add(*from, *end, b);
            }
        }
        if let (Some(dict), false) = (&self.0.refinery, refinery.is_empty()) {
            dict.patch(&mut p, &refinery);
        }
        for (st, i) in slots {
            let s = self.slot(st, i);
            let key = if st { "Storage" } else { "Pack" };
            let at = |k: &str| view.pointer(&format!("/{key}/{i}/{k}"));
            let mut id = at("Item").and_then(Value::as_str).and_then(id_of).ok_or(problem!(Lost, "Missing item"))?;
            let mut count = at("Count").and_then(int).ok_or(problem!(Lost, "Missing count"))?;
            // An empty slot has neither an item nor a count.
            if id == 0 || count == 0 {
                (id, count) = (0, 0);
            }
            let old_id = i32_at(&self.0.raw, s.id).unwrap_or(0);
            p.add(s.id, s.id + 4, id.to_le_bytes().to_vec());
            p.add(s.count, s.count + 4, count.to_le_bytes().to_vec());
            if id != old_id {
                // A different item has none of the old one's feelings.
                p.add(s.emotions.0, s.emotions.1, vec![0; 4]);
            }
        }
        p.apply(&self.0.raw)
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match self.1[leaf] {
            Leaf::Field(f) => {
                let max = FIELDS[f].2;
                match v.as_i64() {
                    Some(n) if (0..=max).contains(&n) => Ok(()),
                    _ => Err(format!("this must be a whole number from 0 to {max}")),
                }
            }
            Leaf::Blueprints => self.gadgets(v).map(|_| ()),
            Leaf::Upgrade(_) => v.as_bool().map(|_| ()).ok_or_else(|| problem!(OnOff).to_string()),
            Leaf::Item(st, i) => {
                let own = i32_at(&self.0.raw, self.slot(st, i).id).map(shown);
                match v.as_str() {
                    Some(n) if own.as_deref() == Some(n) || ITEMS.iter().any(|(_, name)| *name == n) => Ok(()),
                    _ => Err("Not an item the vacpack can hold".to_string()),
                }
            }
            Leaf::Refinery(_) => int_in(v, 0, MAX_REFINERY.into(), "this number").map(|_| ()),
            Leaf::Market(_) => match v.as_f64() {
                Some(f) if (0.0..=MAX_MARKET).contains(&f) => Ok(()),
                _ => Err(format!("this must be a number from 0 to {MAX_MARKET}")),
            },
            Leaf::Count(stored, _) => {
                let most = if stored { MAX_STORED } else { MAX_COUNT };
                match v.as_i64() {
                    Some(n) if (0..=most).contains(&n) => Ok(()),
                    _ => Err(format!("this must be a whole number from 0 to {most}")),
                }
            }
        }
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        if matches!(self.1[leaf], Leaf::Market(_)) { round_f32(v) } else { v }
    }
    /// A slot has both an item and a count or neither.
    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        self.check(leaf, v)?;
        let Leaf::Count(st, i) = self.1[leaf] else { return Ok(()) };
        let item = view.pointer(&format!("/{}/{i}/Item", if st { "Storage" } else { "Pack" })).and_then(Value::as_str);
        let own = i32_at(&self.0.raw, self.slot(st, i).count).unwrap_or(0);
        count_fits(item.and_then(id_of) == Some(0), v, own.into())
    }
    fn choices(&self, leaf: usize, _view: &Value) -> Option<Arc<Vec<String>>> {
        match self.1[leaf] {
            Leaf::Item(..) => Some(names()),
            Leaf::Blueprints => Some(Arc::new(self.buildable().map(|g| g.1.to_string()).collect())),
            _ => None,
        }
    }
    /// An item put in an empty slot starts at one; an emptied slot holds none.
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let Leaf::Item(st, i) = self.1[leaf] else { return vec![] };
        let at = format!("/{}/{i}", if st { "Storage" } else { "Pack" });
        let get = |k: &str| view.pointer(&format!("{at}/{k}"));
        let empty = get("Item").and_then(Value::as_str).and_then(id_of) == Some(0);
        match get("Count").and_then(Value::as_i64) {
            Some(0) if !empty => vec![(format!("{at}/Count"), 1.into())],
            Some(n) if n != 0 && empty => vec![(format!("{at}/Count"), 0.into())],
            _ => vec![],
        }
    }
    fn reshapes(&self, leaf: usize) -> bool {
        matches!(self.1[leaf], Leaf::Upgrade(_) | Leaf::Blueprints | Leaf::Item(..) | Leaf::Count(..) | Leaf::Refinery(_))
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let s = open(d)?;
    let mut leaves = vec![];
    let mut edit = HashMap::new();
    let mut player = Map::new();
    for (i, (label, off, _)) in FIELDS.iter().enumerate() {
        player.insert(label.to_string(), Value::from(i32_at(d, s.player + off)?));
        edit.insert(format!("/Player/{label}"), leaves.len());
        leaves.push(Leaf::Field(i));
    }
    let mut root = Map::new();
    root.insert("Player".into(), Value::Object(player));
    if let Some((_, _, have)) = &s.upgrades {
        let mut up = Map::new();
        for (u, name) in UPGRADES {
            up.insert(name.to_string(), Value::Bool(have.contains(u)));
            edit.insert(format!("/Upgrades/{name}"), leaves.len());
            leaves.push(Leaf::Upgrade(*u));
        }
        root.insert("Upgrades".into(), Value::Object(up));
    }
    if let Some((_, _, known)) = &s.blueprints {
        root.insert("Blueprints".into(), known.iter().map(|id| Value::from(gadget(*id))).collect());
        edit.insert("/Blueprints".into(), leaves.len());
        leaves.push(Leaf::Blueprints);
    }
    for (key, storage, slots) in [("Pack", false, &s.pack), ("Storage", true, &s.storage)] {
        if slots.is_empty() {
            continue;
        }
        let mut rows = vec![];
        for (i, slot) in slots.iter().enumerate() {
            rows.push(json!({ "Item": shown(i32_at(d, slot.id)?), "Count": i32_at(d, slot.count)? }));
            edit.insert(format!("/{key}/{i}/Item"), leaves.len());
            leaves.push(Leaf::Item(storage, i));
            edit.insert(format!("/{key}/{i}/Count"), leaves.len());
            leaves.push(Leaf::Count(storage, i));
        }
        root.insert(key.into(), Value::Array(rows));
    }
    if let Some(r) = &s.refinery {
        let mut m = Map::new();
        for (id, name) in ITEMS.iter().filter_map(|(i, n)| Some((i.parse().ok()?, n))).filter(|(id, _)| refined(*id)) {
            m.insert(name.to_string(), r.pairs.iter().find(|p| p.0 == id).map_or(0, |p| p.1).into());
            edit.insert(format!("/Refinery/{name}"), leaves.len());
            leaves.push(Leaf::Refinery(id));
        }
        root.insert("Refinery".into(), Value::Object(m));
    }
    if !s.market.is_empty() {
        let mut m = Map::new();
        for (i, (id, v, _)) in s.market.iter().enumerate() {
            m.insert(shown(*id), round_f32(num((*v).into())));
            edit.insert(format!("/Market/{}", shown(*id)), leaves.len());
            leaves.push(Leaf::Market(i));
        }
        root.insert("Market".into(), Value::Object(m));
    }
    Some(TreeDoc::new(Value::Object(root), edit, KIND, Box::new(B(s, leaves))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(id: i32, count: i32, emotions: &[(i32, f32)]) -> Vec<u8> {
        let mut d = SLOT.to_vec();
        d.extend(id.to_le_bytes());
        d.extend(count.to_le_bytes());
        d.extend(EMOTIONS);
        d.extend((emotions.len() as i32).to_le_bytes());
        for (k, v) in emotions {
            d.extend(k.to_le_bytes());
            d.extend(v.to_le_bytes());
        }
        d.extend(b"\x00\x40\x00\x40");
        d
    }

    /// The player's lists after the slots, with these refinery counts.
    fn rest(refinery: &[(i32, i32)]) -> Vec<u8> {
        let mut d = 1i32.to_le_bytes().to_vec();
        d.extend(b"\x06SRMAIL\x02\x00\x00\x00\x00\x30\x00\x00\x00\x00\x07welcome\x01\x00\x40");
        d.extend([1, 0, 0, 0, 3, 0, 0, 0]); // on sale
        d.extend([1, 0, 0, 0, 12, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x20]); // locks
        d.extend([1, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 0, 0x20]); // progress
        d.extend([0; 4]);
        d.extend([1, 0, 0, 0, 100, 0, 0, 0]); // blueprints
        d.extend([0; 8]);
        d.extend([1, 0, 0, 0, 100, 0, 0, 0, 2, 0, 0, 0, 0, 0x20]); // gadgets
        d.extend((refinery.len() as i32).to_le_bytes());
        for (id, n) in refinery {
            d.extend(id.to_le_bytes());
            d.extend(n.to_le_bytes());
            d.extend(PAIR);
        }
        d.extend([0; 4]);
        d.extend([1, 0, 0, 0, 0, 0, 0, 0, 0, 1]); // maps found, flags
        d.extend(DECORATIONS);
        d.extend(b"\x00\x40");
        d
    }

    fn sample() -> Vec<u8> {
        let mut d = ROOT.to_vec();
        d.extend(b"\x0b\x00\x00\x00\x00\x30\x05slot1");
        d.extend(SUMMARY);
        d.extend(b"\x061.4.0d");
        d.extend([0, 0, 0, 0, 3, 0, 0, 0]);
        d.extend(2760i32.to_le_bytes());
        d.extend(b"\x00\x40 world ");
        d.extend(WORLD);
        d.extend([9u8; 40]);
        d.extend(12i32.to_le_bytes());
        for (i, id) in [6i32, 36, 5, 25, 4, 38, 60, 73, 109, 52, 78, 7].iter().enumerate() {
            d.extend(id.to_le_bytes());
            d.extend((i as f32 + 0.5).to_le_bytes());
            d.extend(PAIR);
        }
        d.extend(PLAYER);
        for n in [100i32, 150, 0, 2760, 1, 3760] {
            d.extend(n.to_le_bytes());
        }
        d.extend(b"\x061.4.0d");
        d.extend([0, 0, 0, 0, 3, 0, 0, 0]);
        for _ in 0..2 {
            d.extend(POSITION);
            d.extend([0u8; 12]);
            d.extend(b"\x00\x40");
        }
        d.extend(2i32.to_le_bytes());
        d.extend(9i32.to_le_bytes());
        d.extend(6i32.to_le_bytes());
        d.extend([1, 0, 0, 0, 0, 0, 0, 0]);
        d.extend(2i32.to_le_bytes());
        d.extend(slot(9, 34, &[]));
        d.extend(slot(21, 1, &[(1, 0.0), (2, 0.5)]));
        d.extend(PAIR);
        d.extend(rest(&[(4, 12), (11008, 3)]));
        d.extend(b"\x00\x40\x00\x40");
        d.extend(RANCH);
        d.extend(slot(0, 0, &[]));
        d.extend(ACTOR);
        d
    }

    #[test]
    fn reads_and_edits_newbucks() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Player/Newbucks").unwrap(), 2760);
        assert_eq!(doc.view.pointer("/Player/Energy").unwrap(), 150);
        doc.set("/Player/Newbucks", Value::from(500_000)).unwrap();
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Player/Newbucks").unwrap(), 500_000);
        let s = out.windows(SUMMARY.len()).position(|w| w == SUMMARY).unwrap() + SUMMARY.len() + 15;
        assert_eq!(i32_at(&out, s), Some(500_000));
    }

    #[test]
    fn reads_the_1_3_records() {
        let mut d = sample();
        for (new, old) in [(PLAYER, PLAYER_1_3), (WORLD, WORLD_1_3), (ACTOR, ACTOR_1_3)] {
            let at = find_once(&d, new).unwrap();
            d[at..at + old.len()].copy_from_slice(old);
        }
        // The decorizer came later, with a flag.
        let at = find_once(&d, DECORATIONS).unwrap();
        d.drain(at - 1..at + DECORATIONS.len() + 2);
        let mut doc = parse(&d).unwrap();
        let now = parse(&sample()).unwrap();
        assert_eq!(doc.view, now.view);
        // Gadgets that came later aren't offered.
        assert_eq!([&doc, &now].map(|d| d.choices("/Blueprints").unwrap().len()), [111, 128]);
        assert!(doc.set("/Blueprints", json!(["Drone", "Chicken Cloner"])).is_err());
        doc.set("/Blueprints", json!(["Drone"])).unwrap();
        doc.set("/Player/Newbucks", Value::from(7)).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Player"]["Newbucks"], 7);
    }

    #[test]
    fn reads_upgrades_and_slots() {
        let doc = parse(&sample()).unwrap();
        assert_eq!(doc.view.pointer("/Upgrades/Jetpack"), Some(&json!(true)));
        assert_eq!(doc.view.pointer("/Upgrades/Tank 1"), Some(&json!(true)));
        assert_eq!(doc.view.pointer("/Upgrades/Air burst"), Some(&json!(false)));
        assert_eq!(doc.view.pointer("/Pack/0"), Some(&json!({"Item": "Mint Mango", "Count": 34})));
        assert_eq!(doc.view.pointer("/Pack/1"), Some(&json!({"Item": "Boom Slime", "Count": 1})));
        assert_eq!(doc.view.pointer("/Storage/0"), Some(&json!({"Item": "Empty slot", "Count": 0})));
    }

    #[test]
    fn upgrades_can_be_added_and_taken_away() {
        let mut doc = parse(&sample()).unwrap();
        doc.set("/Upgrades/Air burst", json!(true)).unwrap();
        doc.set("/Upgrades/Jetpack", json!(false)).unwrap();
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view.pointer("/Upgrades/Air burst"), Some(&json!(true)));
        assert_eq!(back.view.pointer("/Upgrades/Jetpack"), Some(&json!(false)));
        assert_eq!(back.view.pointer("/Upgrades/Tank 1"), Some(&json!(true)));
        assert_eq!(back.view.pointer("/Pack/1"), Some(&json!({"Item": "Boom Slime", "Count": 1})));
    }

    #[test]
    fn slots_change_item_and_count() {
        let mut doc = parse(&sample()).unwrap();
        doc.set("/Pack/0/Count", json!(40)).unwrap();
        doc.set("/Pack/1/Item", json!("Pink Plort")).unwrap();
        doc.set("/Storage/0/Item", json!("Gold Plort")).unwrap();
        doc.set("/Storage/0/Count", json!(25)).unwrap();
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Pack/0"), Some(&json!({"Item": "Mint Mango", "Count": 40})));
        assert_eq!(back.view.pointer("/Pack/1"), Some(&json!({"Item": "Pink Plort", "Count": 1})));
        assert_eq!(back.view.pointer("/Storage/0"), Some(&json!({"Item": "Gold Plort", "Count": 25})));
        // The slime's feelings went with the slime.
        assert!(out.len() < sample().len() + 8 * 3);
    }

    #[test]
    fn picking_empty_slot_empties_it_and_odd_items_are_refused() {
        let mut doc = parse(&sample()).unwrap();
        assert!(doc.set("/Pack/0/Count", json!(0)).is_err());
        doc.set("/Pack/0/Item", json!("Empty slot")).unwrap();
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view.pointer("/Pack/0"), Some(&json!({"Item": "Empty slot", "Count": 0})));
        assert!(doc.set("/Pack/1/Item", json!("5000")).is_err());
        assert!(doc.set("/Pack/1/Count", json!(101)).is_err());
    }

    #[test]
    fn filling_an_empty_slot_step_by_step_keeps_the_item() {
        let mut doc = parse(&sample()).unwrap();
        doc.set("/Storage/0/Item", json!("Gold Plort")).unwrap();
        doc.set("/Storage/0/Count", json!(25)).unwrap();
        assert_eq!(doc.view.pointer("/Storage/0"), Some(&json!({"Item": "Gold Plort", "Count": 25})));
    }

    #[test]
    fn refinery_counts_change_and_new_things_are_added() {
        let raw = sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.view["Refinery"]["Rad Plort"], 12);
        assert_eq!(doc.view["Refinery"]["Slime Fossil"], 0);
        assert!(doc.view["Refinery"].get("Red Echo").is_none());
        doc.set("/Refinery/Jellystone", json!(999)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), raw.len());
        doc.set("/Refinery/Slime Fossil", json!(40)).unwrap();
        assert!(doc.set("/Refinery/Slime Fossil", json!(1000)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), raw.len() + 10);
        let back = parse(&out).unwrap();
        assert_eq!(back.view["Refinery"], doc.view["Refinery"]);
        assert_eq!(back.view["Pack"], doc.view["Pack"]);
    }

    #[test]
    fn a_refinery_that_does_not_read_as_one_is_left_out() {
        let good = rest(&[(4, 12)]);
        // An echo is not something a refinery takes; an empty one is not told from the gadgets.
        for odd in [rest(&[(11012, 1)]), rest(&[])] {
            let raw = sample();
            let from = raw.windows(8).position(|w| w == &good[..8]).unwrap();
            let end = raw.windows(DECORATIONS.len()).position(|w| w == DECORATIONS).unwrap() + DECORATIONS.len() + 2;
            let d = [&raw[..from], &odd, &raw[end..]].concat();
            let doc = parse(&d).unwrap();
            assert!(doc.view.get("Refinery").is_none());
            assert_eq!(doc.view["Pack"][0]["Count"], 34);
        }
    }

    #[test]
    fn blueprints_are_learned_and_forgotten() {
        let raw = sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.view["Blueprints"], json!(["Novice Drill"]));
        doc.set("/Blueprints", json!(["Novice Drill", "Drone"])).unwrap();
        doc.set("/Upgrades/Jetpack", json!(true)).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        for bad in [json!(["Drone", "Drone"]), json!(["Hydro Shower"]), json!([18000]), json!("Drone")] {
            assert!(doc.set("/Blueprints", bad).is_err());
        }
        doc.set("/Blueprints", json!([])).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        let mut names: Vec<&str> = GADGETS.iter().map(|g| g.1).collect();
        names.sort_unstable();
        assert!(names.windows(2).all(|w| w[0] != w[1]) && GADGETS.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn plort_prices_reset() {
        let raw = sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.view["Market"]["Pink Plort"], 0.5);
        assert_eq!(doc.view["Market"]["Gold Plort"], 11.5);
        doc.set("/Market/Gold Plort", json!(0)).unwrap();
        assert!(doc.set("/Market/Pink Plort", json!(-1)).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(out.iter().zip(&raw).filter(|(a, b)| a != b).count() <= 4);
        assert_eq!(parse(&out).unwrap().view["Market"]["Gold Plort"], 0.0);
    }

    #[test]
    fn picking_an_item_sets_a_count() {
        let mut doc = parse(&sample()).unwrap();
        doc.set("/Storage/0/Item", json!("Pink Plort")).unwrap();
        assert_eq!(doc.view["Storage"][0]["Count"], 1);
        doc.set("/Pack/0/Item", json!("Empty slot")).unwrap();
        assert_eq!(doc.view["Pack"][0]["Count"], 0);
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Pack"], doc.view["Pack"]);
    }

    #[test]
    fn the_refinery_list_is_what_a_refinery_takes() {
        let mut want: Vec<&str> = ITEMS.iter().filter(|(i, _)| refined(i.parse().unwrap())).map(|(_, n)| *n).collect();
        let mut have = super::super::slime_items::REFINERY.to_vec();
        want.sort();
        have.sort();
        assert_eq!(have, want);
    }

    /// Real saves, from the folder in SLIME_SAVES (read with subfolders).
    #[test]
    #[ignore]
    fn real_saves() {
        let mut stack = vec![std::path::PathBuf::from(std::env::var("SLIME_SAVES").unwrap())];
        while let Some(dir) = stack.pop() {
            for p in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                let raw = std::fs::read(&p).unwrap();
                let Some(mut doc) = parse(&raw).or_else(|| super::super::slime2::parse(&raw)) else { continue };
                assert_eq!(doc.to_bytes().unwrap(), raw);
                println!("{p:?} {} {} values", doc.kind_name, doc.editable.len());
                for (k, v) in doc.view.as_object().unwrap() {
                    println!("  {k}: {}", v.to_string().chars().take(300).collect::<String>());
                }
                if std::env::var("SLIME_DEEP").is_err() {
                    continue;
                }
                // Every value goes to its lowest and highest and reads back.
                let mut all: Vec<String> = doc.editable.keys().cloned().collect();
                all.sort();
                for at in all {
                    let was = doc.view.pointer(&at).unwrap().clone();
                    for v in [json!(1), json!(0), json!(false), json!(true), json!("Pink Plort")] {
                        // A count of none empties the slot, which then reads back without its item.
                        if at.ends_with("/Count") && v == 0 {
                            continue;
                        }
                        if (v.is_string(), v.is_boolean()) == (was.is_string(), was.is_boolean()) && doc.set(&at, v).is_ok() {
                            let back = parse(&doc.to_bytes().unwrap()).or_else(|| super::super::slime2::parse(&doc.to_bytes().unwrap())).unwrap();
                            assert_eq!(back.view["Player"], doc.view["Player"], "{at}");
                            for k in ["Refinery", "Upgrades", "Blueprints", "Storage", "Plots"] {
                                assert_eq!(back.view.get(k), doc.view.get(k), "{at}");
                            }
                        }
                    }
                    let _ = doc.set(&at, was);
                }
                if let Ok(out) = std::env::var("SLIME_OUT") {
                    std::fs::write(out, doc.to_bytes().unwrap()).unwrap();
                }
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
