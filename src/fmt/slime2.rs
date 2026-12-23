//! Slime Rancher 2 saves: the first game's tagged records, with names kept in tables.
//!
//! ```text
//! record     = tag (7-bit length + text, may be empty), i32 version, 00 30, body, 00 40
//! dictionary = i32 count, then key, value, 00 20 for each
//! ```
//!
//! A save starts with the table of item names (`SRGAME` then `SRITI`; since 1.3 an empty tag
//! then `INDXTBLLKUP`, which holds several tables), and items elsewhere are places in it. Then
//! comes the load screen's summary: the game version and its copy of the money. The player is
//! health, energy, radiation, the money, keys, the game version again, two positions, the
//! upgrades (id and level), the upgrade parts, the vacpack's slots, two or three lists of
//! gadget blueprints, and the refinery's counts. Money is newbucks, keys and newbucks ever
//! earned in early access (`SRPL`), and a list of `SRCRNCY` (id, amount, ever earned) later.
//! `SRRANCH` lists the land plots, each with its upgrades and what its silo or feeder holds.
//!
//! Records have no lengths, so each part is read in order from exact headers, and what doesn't
//! read cleanly is left out along with everything after it. Early access was worked out from a
//! public save; the later layouts are from SR2SE (MIT) and SavePrism's notes (MIT).

use crate::tree::{esc, int_in, Backend, Patches, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const KIND: &str = "Slime Rancher 2 save";
const LOOKUP: &[u8] = b"\x0bINDXTBLLKUP\x01\x00\x00\x00\x00\x30";
const CURRENCY: &[u8] = b"\x07SRCRNCY\x01\x00\x00\x00\x00\x30";
const END: &[u8] = b"\x00\x40";
pub(super) const PAIR: &[u8] = b"\x00\x20";

/// Items the refinery holds; the first game's cap, and safe to show in three digits.
const MAX_REFINERY: i64 = 999;
const MAX_PARTS: i64 = 99;
const MAX_MONEY: i64 = 999_999_999;

/// `(id, name, levels)` of the vacpack upgrades, in the order the screen lists them.
pub const UPGRADES: &[(i32, &str, i64)] = &[
    (60, "Heart Module", 4),
    (30, "Power Core", 5),
    (130, "Regenerator", 2),
    (150, "Power Injector", 2),
    (20, "Tank Booster", 8),
    (EXTRA_TANK, "Extra Tank", 2),
    (WATER_TANK, "Water Tank", 1),
    (140, "Tank Guard", 3),
    (90, "Dash Boots", 2),
    (70, "Jetpack", 2),
    (10, "Pulse Wave", 1),
    (120, "Resource Harvester", 1),
    (50, "Golden Sureshot", 3),
    (160, "Shadow Sureshot", 1),
    (200, "Drone Archive Key", 1),
];
const EXTRA_TANK: i32 = 40;
const WATER_TANK: i32 = 80;

const MONEY: [(i32, &str); 3] = [(1, "Newbucks"), (2, "Rainbow Coins"), (3, "Sprinkles")];

/// Plot kinds with upgrades that change nothing else in the save: `(kind, name, upgrades)`.
/// Feeders and collectors are left alone, as the plot keeps a store for each.
const PLOTS: &[(i32, &str, &[(i32, &str)])] = &[
    (2, "Corrals", &[(1, "High Walls"), (11, "Air Net"), (13, "Solar Shield"), (2, "Music Box")]),
    (3, "Coops", &[(1, "High Walls"), (10, "Vitamizer")]),
    (4, "Gardens", &[(7, "Sprinkler"), (8, "Scareslime")]),
    (SILO, "Silos", &[(3, "Storage 2"), (4, "Storage 3"), (5, "Storage 4"), (BIG_SILO, "Improved Storage Capacity")]),
];
const SILO: i32 = 5;
const BIG_SILO: i32 = 20;

fn i32at(d: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// Reads forward through the save; every read says no at the end of the data.
pub(super) struct Cursor<'a> {
    pub d: &'a [u8],
    pub at: usize,
}

impl<'a> Cursor<'a> {
    pub fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let b = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(b)
    }
    pub fn is(&mut self, want: &[u8]) -> Option<()> {
        (self.take(want.len())? == want).then_some(())
    }
    pub fn i32(&mut self) -> Option<i32> {
        let v = i32at(self.d, self.at)?;
        self.at += 4;
        Some(v)
    }
    pub fn flag(&mut self) -> Option<bool> {
        match self.take(1)?[0] {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
    /// How many things follow, each at least `size` bytes.
    pub fn count(&mut self, size: usize) -> Option<usize> {
        let n = usize::try_from(self.i32()?).ok()?;
        (n <= (self.d.len() - self.at) / size).then_some(n)
    }
    pub fn text(&mut self) -> Option<&'a str> {
        let mut n = 0usize;
        for shift in [0, 7, 14] {
            let b = self.take(1)?[0];
            n |= usize::from(b & 0x7f) << shift;
            if b < 0x80 {
                // Writing assumes the shortest form of a length, the only one the game writes.
                (b != 0 || shift == 0).then_some(())?;
                return std::str::from_utf8(self.take(n)?).ok();
            }
        }
        None
    }
    /// The header of a record called `tag`; its version.
    pub fn open(&mut self, tag: &str) -> Option<i32> {
        (self.text()? == tag).then_some(())?;
        let version = self.i32()?;
        self.is(b"\x00\x30")?;
        (0..1000).contains(&version).then_some(version)
    }
    pub fn close(&mut self) -> Option<()> {
        self.is(END)
    }
    fn texts(&mut self) -> Option<Vec<String>> {
        let n = self.count(1)?;
        (0..n).map(|_| self.text().map(str::to_string)).collect()
    }
    pub fn ints(&mut self) -> Option<Vec<i32>> {
        let n = self.count(4)?;
        (0..n).map(|_| self.i32()).collect()
    }
    pub fn dict(&mut self) -> Option<Dict> {
        let from = self.at;
        let n = self.count(10)?;
        let mut pairs = Vec::with_capacity(n);
        for _ in 0..n {
            let key = self.i32()?;
            pairs.push((key, self.i32()?, self.at - 4));
            self.is(PAIR)?;
        }
        Some(Dict { from, end: self.at, pairs })
    }
    fn position(&mut self) -> Option<()> {
        self.open("SRV3")?;
        self.take(12)?;
        self.close()
    }
    fn slots(&mut self) -> Option<Vec<Slot>> {
        let n = self.count(38)?;
        (0..n).map(|_| self.slot()).collect()
    }
    fn slot(&mut self) -> Option<Slot> {
        let from = self.at;
        let version = self.open("SRAD").filter(|v| matches!(v, 1 | 2))?;
        let body = self.at;
        let (id, count) = (self.i32()?, self.i32()?);
        self.i32()?;
        self.open("SRSED")?;
        let n = self.count(8)?;
        self.take(8 * n)?;
        self.close()?;
        if version == 2 {
            self.flag()?;
        }
        self.close()?;
        Some(Slot { from, body, end: self.at, id, count })
    }
}

/// A dictionary of whole numbers: where it is, and `(key, value, where the value is)`.
#[derive(Clone, Debug)]
pub(super) struct Dict {
    from: usize,
    end: usize,
    pub pairs: Vec<(i32, i32, usize)>,
}

impl Dict {
    /// Writes `new` values: in place for keys the save has, at the end for others.
    pub fn patch(&self, p: &mut Patches, new: &[(i32, i32)]) {
        let mut added = Vec::new();
        let mut n = self.pairs.len() as i32;
        for (key, value) in new {
            match self.pairs.iter().find(|(k, ..)| k == key) {
                Some((.., at)) => p.add(*at, at + 4, value.to_le_bytes().to_vec()),
                None => {
                    n += 1;
                    added.extend(key.to_le_bytes());
                    added.extend(value.to_le_bytes());
                    added.extend(PAIR);
                }
            }
        }
        if !added.is_empty() {
            p.add(self.from, self.from + 4, n.to_le_bytes().to_vec());
            p.add(self.end, self.end, added);
        }
    }
}

/// One slot of the vacpack or of a plot's store.
#[derive(Clone, Debug)]
struct Slot {
    from: usize,
    body: usize,
    end: usize,
    id: i32,
    count: i32,
}

impl Slot {
    /// The slot's bytes with nothing of its old item left: no look, no feelings, not radiant.
    fn holding(&self, d: &[u8], id: i32, count: i32) -> Vec<u8> {
        let mut b = d[self.from..self.end].to_vec();
        let at = self.body - self.from;
        b[at..at + 4].copy_from_slice(&id.to_le_bytes());
        b[at + 4..at + 8].copy_from_slice(&count.to_le_bytes());
        b[at + 8..at + 12].fill(0);
        let feelings = at + 12 + 6 + 4 + 2;
        let n = i32at(&b, feelings).unwrap_or(0) as usize;
        for i in 0..n {
            b[feelings + 8 + 8 * i..feelings + 12 + 8 * i].fill(0);
        }
        // What is left before the closing marks is the radiant flag of the newer slots.
        let rest = feelings + 4 + 8 * n + 2;
        let close = b.len() - 2;
        b[rest..close].fill(0);
        b
    }
}

/// One currency: its id, how much, and where that is written.
#[derive(Clone, Debug)]
struct Purse {
    id: i32,
    amount: i32,
    at: usize,
}

#[derive(Clone, Debug)]
struct Plot {
    kind: i32,
    /// Where the list of upgrades starts, and the upgrades.
    from: usize,
    upgrades: Vec<i32>,
    store: Vec<Slot>,
}

#[derive(Clone, Debug)]
struct Save {
    raw: Arc<Vec<u8>>,
    items: Vec<String>,
    parts_names: Vec<String>,
    version: String,
    /// A save of early access.
    early: bool,
    /// The load screen's copy of the money.
    summary: Vec<Purse>,
    money: Vec<Purse>,
    /// Where health, energy and radiation are.
    vitals: usize,
    upgrades: Option<Dict>,
    parts: Option<Dict>,
    /// Where the count of vacpack slots is, and the slots.
    pack: Option<(usize, Vec<Slot>)>,
    refinery: Option<Dict>,
    plots: Vec<Plot>,
}

fn find(d: &[u8], pat: &[u8], from: usize) -> Option<usize> {
    super::find_bytes(d.get(from..)?, pat).map(|i| from + i)
}

/// The money at the cursor: a list of currencies.
fn purses(c: &mut Cursor) -> Option<Vec<Purse>> {
    let n = c.count(CURRENCY.len() + 14).filter(|n| *n <= 64)?;
    (0..n)
        .map(|_| {
            c.is(CURRENCY)?;
            let id = c.i32()?;
            let at = c.at;
            let amount = c.i32()?;
            c.i32()?;
            c.close()?;
            Some(Purse { id, amount, at })
        })
        .collect()
}

/// The one table of a save since 1.3 whose names start with `start`.
fn table(d: &[u8], start: &str) -> Option<Vec<String>> {
    let mut from = 0;
    while let Some(at) = find(d, LOOKUP, from) {
        from = at + 1;
        let mut c = Cursor { d, at: at + LOOKUP.len() };
        for _ in 0..c.count(1)? {
            c.text()?;
            c.open("INDXTBL")?;
            let names = c.texts()?;
            c.close()?;
            if names.iter().any(|n| n.starts_with(start)) {
                return Some(names);
            }
        }
    }
    None
}

pub fn looks(d: &[u8]) -> bool {
    let tag = match d.first() {
        Some(0) => 1,
        Some(6) if d.starts_with(b"\x06SRGAME") => 7,
        _ => return false,
    };
    d.get(tag + 4..tag + 6) == Some(b"\x00\x30") && d.get(tag + 6..).is_some_and(|r| r.starts_with(b"\x05SRITI") || r.starts_with(LOOKUP))
}

fn open(d: &[u8]) -> Option<Save> {
    if !looks(d) || !d.ends_with(END) {
        return None;
    }
    let newer = d[0] == 0;
    let mut c = Cursor { d, at: 0 };
    c.open(if newer { "" } else { "SRGAME" })?;
    let items = if newer {
        table(d, "IdentifiableType.")?
    } else {
        c.open("SRITI")?;
        let t = c.texts()?;
        c.close()?;
        t
    };
    // Early access keeps plain newbucks; its player and summary have tags of their own.
    let early = find(d, b"\x04SRPL", c.at);
    let (version, summary, player) = if let Some(at) = early {
        let mut s = Cursor { d, at: find(d, b"\x07SRGSUMM", c.at)? };
        s.open("SRGSUMM")?;
        let version = s.text()?.to_string();
        let summary = vec![Purse { id: 1, amount: i32at(d, s.at)?, at: s.at }];
        (version, summary, at)
    } else {
        // The summary's money follows the game version; the player's is the next.
        let first = find(d, CURRENCY, c.at)?.checked_sub(4)?;
        let mut s = Cursor { d, at: first };
        let summary = purses(&mut s)?;
        let player = find(d, CURRENCY, s.at)?.checked_sub(4 + 12 + 7)?;
        let text = (first.saturating_sub(80)..first).rev().find_map(|at| {
            let mut t = Cursor { d, at };
            let v = t.text()?;
            (t.at == first && v.len() > 4 && v.as_bytes()[0].is_ascii_digit()).then(|| v.to_string())
        })?;
        (text, summary, player)
    };
    let mut c = Cursor { d, at: player };
    c.open(if early.is_some() { "SRPL" } else { "" })?;
    let vitals = c.at;
    c.take(12)?;
    let money = if early.is_some() {
        let m = vec![Purse { id: 1, amount: c.i32()?, at: c.at - 4 }];
        c.take(8)?;
        m
    } else {
        purses(&mut c)?
    };
    let mut s = Save {
        raw: Arc::new(d.to_vec()),
        items,
        parts_names: vec![],
        version,
        early: early.is_some(),
        summary,
        money,
        vitals,
        upgrades: None,
        parts: None,
        pack: None,
        refinery: None,
        plots: vec![],
    };
    // The rest is shown as far as it reads as expected.
    let _ = player_rest(&mut c, &mut s);
    s.plots = plots(d, &s).unwrap_or_default();
    Some(s)
}

fn player_rest(c: &mut Cursor, s: &mut Save) -> Option<()> {
    if !s.early {
        c.i32()?;
    }
    (c.text()? == s.version).then_some(())?;
    c.position()?;
    c.position()?;
    c.open("SRPU")?;
    let upgrades = c.dict()?;
    c.close()?;
    s.upgrades = Some(upgrades);
    c.open("SRUPGRADECOMPONENTS")?;
    // The first versions list the parts without counts.
    let start = c.at;
    match c.dict().filter(|_| c.d.get(c.at..c.at + 2) == Some(END)) {
        Some(parts) => {
            let names = match find(c.d, b"\x05SRUCI", c.at) {
                Some(at) => {
                    let mut t = Cursor { d: c.d, at };
                    t.open("SRUCI")?;
                    t.texts()
                }
                None => table(c.d, "UpgradeComponent."),
            };
            s.parts_names = names.unwrap_or_default();
            s.parts = Some(parts);
        }
        None => {
            c.at = start;
            c.ints()?;
        }
    }
    c.close()?;
    let at = c.at;
    let pack = c.slots()?;
    if pack.iter().any(|p| !known(p, &s.items)) {
        return None;
    }
    s.pack = Some((at, pack));
    // Two lists of blueprints, and later a third of favourites; then the refinery.
    c.ints()?;
    c.ints()?;
    let at = c.at;
    let mut found = Vec::new();
    for lists in 0..2 {
        c.at = at;
        if lists == 1 && c.ints().is_none() {
            break;
        }
        let items = 0..s.items.len() as i32;
        found.extend(c.dict().filter(|r| !r.pairs.is_empty() && r.pairs.iter().all(|(k, v, _)| items.contains(k) && *v >= 0)));
    }
    if found.len() == 1 {
        s.refinery = found.pop();
    }
    Some(())
}

fn known(s: &Slot, items: &[String]) -> bool {
    s.count >= 0 && (s.id == -1 || usize::try_from(s.id).is_ok_and(|i| i < items.len()))
}

fn plots(d: &[u8], s: &Save) -> Option<Vec<Plot>> {
    let mut c = Cursor { d, at: find(d, b"\x07SRRANCH", s.vitals)? };
    c.open("SRRANCH")?;
    let n = c.count(60)?;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        (c.open("SRLP")? == 2).then_some(())?;
        c.take(32)?;
        let kind = c.i32()?;
        c.i32()?;
        c.text()?;
        let from = c.at;
        let upgrades = c.ints()?;
        let mut store = Vec::new();
        for _ in 0..c.count(7)? {
            c.text()?;
            store.extend(c.slots()?);
            c.is(PAIR)?;
        }
        c.ints()?;
        c.take(4)?;
        if c.flag()? {
            c.open("TRACKEDACTORLIST")?;
            let n = c.count(8)?;
            c.take(8 * n)?;
            c.close()?;
        }
        c.close()?;
        store.iter().all(|p| known(p, &s.items)).then_some(())?;
        out.push(Plot { kind, from, upgrades, store });
    }
    Some(out)
}

// ---------------------------------------------------------------- names

/// The name players know an item by: `SlimeDefinition.PinkTabby` is a Pink Tabby Largo.
pub fn name_of(key: &str) -> String {
    static NAMES: std::sync::OnceLock<HashMap<&str, &str>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| crate::packed_text!("fmt/data/slime2_names.tsv").lines().filter_map(|l| l.split_once('\t')).collect());
    if let Some(n) = names.get(key) {
        return n.to_string();
    }
    let (kind, short) = key.split_once('.').unwrap_or(("", key));
    let mut words = String::new();
    let mut lower = false;
    for ch in short.chars() {
        if lower && (ch.is_ascii_uppercase() || ch.is_ascii_digit()) {
            words.push(' ');
        }
        lower = ch.is_ascii_lowercase();
        words.push(ch);
    }
    if kind == "SlimeDefinition" {
        words.push_str(if words.contains(' ') { " Largo" } else { " Slime" });
        return words;
    }
    for end in [" Craft", " Fruit", " Veggie", " Component"] {
        if let Some(w) = words.strip_suffix(end) {
            return w.to_string();
        }
    }
    words
}

/// Can the vacpack hold this? Slimes, plorts, food, chickens and resources; liquids have a
/// tank of their own.
fn vacable(key: &str) -> bool {
    match key.split_once('.') {
        Some(("SlimeDefinition", k)) => !k.starts_with("Glitch"),
        Some(("IdentifiableType", k)) => {
            ["Plort", "Craft", "Fruit", "Veggie", "Hen", "Rooster", "Chick"].iter().any(|e| k.ends_with(e)) && !k.starts_with("Unstable") || matches!(k, "SpicyTofu" | "MoondewNectar")
        }
        _ => false,
    }
}

fn refined(key: &str) -> bool {
    key.starts_with("IdentifiableType.") && (key.ends_with("Plort") || key.ends_with("Craft"))
}

fn liquid(key: &str) -> bool {
    key.starts_with("LiquidDefinition.")
}

const EMPTY: &str = "Empty slot";

// ---------------------------------------------------------------- the tree

#[derive(Clone, Copy, Debug, PartialEq)]
enum Leaf {
    Money(usize),
    Vital(usize),
    /// Index in `UPGRADES`, and the lowest level the screen may set.
    Upgrade(usize, i64),
    Part(i32),
    Refinery(i32),
    /// Vacpack slot or store slot (plot, slot).
    PackItem(usize),
    PackCount(usize),
    StoreItem(usize, usize),
    StoreCount(usize, usize, i64),
    PlotUpgrade(usize, i32),
}

#[derive(Clone, Debug)]
struct B {
    s: Arc<Save>,
    leaves: Arc<Vec<Leaf>>,
    /// The names a slot can be set to, A to Z after the empty slot, and their items.
    names: Arc<Vec<String>>,
    ids: Arc<HashMap<String, i32>>,
}

impl B {
    fn item_name(&self, id: i32) -> String {
        usize::try_from(id).ok().and_then(|i| self.s.items.get(i)).map_or(EMPTY.to_string(), |k| name_of(k))
    }
    fn check_leaf(&self, leaf: Leaf, v: &Value) -> Result<(), String> {
        let within = |lo: i64, hi: i64| int_in(v, lo.into(), hi.into(), NOT_WHOLE).map(|_| ());
        match leaf {
            // Limits of the editor, not of the game, so they aren't shown as a maximum.
            Leaf::Money(_) | Leaf::Vital(_) => {
                let max = if matches!(leaf, Leaf::Money(_)) { MAX_MONEY } else { 1000 };
                if v.as_i64().is_some_and(|n| (0..=max).contains(&n)) { Ok(()) } else { Err(format!("Must be a whole number from 0 to {max}")) }
            }
            Leaf::Upgrade(i, before) => {
                // Taking tanks away would take what is in them.
                let lo = if matches!(UPGRADES[i].0, EXTRA_TANK | WATER_TANK) { before } else { 0 };
                within(lo, UPGRADES[i].2.max(before))
            }
            Leaf::Part(_) => within(0, MAX_PARTS),
            Leaf::Refinery(_) => within(0, MAX_REFINERY),
            Leaf::PackCount(_) | Leaf::StoreCount(..) => within(0, self.slot(leaf).map_or(0, |(s, max)| max.max(s.count.into()))),
            Leaf::PackItem(_) | Leaf::StoreItem(..) => {
                let name = v.as_str().ok_or("must be an item's name")?;
                let own = self.slot(leaf).is_some_and(|(s, _)| self.item_name(s.id) == name);
                if own || self.ids.contains_key(name) { Ok(()) } else { Err("not an item a slot can hold".into()) }
            }
            Leaf::PlotUpgrade(..) => v.as_bool().map(|_| ()).ok_or("must be on or off".into()),
        }
    }
    fn slot(&self, leaf: Leaf) -> Option<(&Slot, i64)> {
        let s = &self.s;
        match leaf {
            Leaf::PackItem(i) | Leaf::PackCount(i) => Some((&s.pack.as_ref()?.1[i], 100)),
            Leaf::StoreItem(p, i) => Some((&s.plots[p].store[i], 0)),
            Leaf::StoreCount(p, i, max) => Some((&s.plots[p].store[i], max)),
            _ => None,
        }
    }
}

const NOT_WHOLE: &str = "this number";

/// What one slot of a silo holds, without and with its capacity upgrade.
fn silo_room(big: bool) -> i64 {
    if big { 200 } else { 100 }
}

/// Whether a slot can have this count: none without an item, and some with one. `own` is the
/// count in the file, which can always stay.
pub(super) fn count_fits(empty: bool, v: &Value, own: i64) -> Result<(), String> {
    let n = v.as_i64().unwrap_or(0);
    match (empty, n) {
        (true, 1..) => Err("pick an item for this slot first".into()),
        (false, 0) if own != 0 => Err("pick Empty slot as the item to empty this slot".into()),
        _ => Ok(()),
    }
}

impl Backend for B {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let (s, d) = (&*self.s, &self.s.raw[..]);
        let mut p = Patches::default();
        let (mut upgrades, mut parts, mut refinery) = (vec![], vec![], vec![]);
        let mut slots: Vec<(usize, &Slot, Value)> = Vec::new();
        let mut plots: Vec<(usize, Vec<i32>)> = Vec::new();
        let mut tanks = 0;
        let mut water = false;
        for (id, v) in changes {
            let leaf = self.leaves[*id];
            let int = || v.as_i64().and_then(|n| i32::try_from(n).ok()).ok_or("must be a whole number");
            match leaf {
                Leaf::Money(i) => {
                    let (m, n) = (&s.money[i], int()?);
                    p.add(m.at, m.at + 4, n.to_le_bytes().to_vec());
                    // The load screen's copy follows, when it was the same.
                    if let Some(c) = s.summary.iter().find(|c| c.id == m.id && c.amount == m.amount) {
                        p.add(c.at, c.at + 4, n.to_le_bytes().to_vec());
                    }
                }
                Leaf::Vital(i) => p.add(s.vitals + 4 * i, s.vitals + 4 * i + 4, int()?.to_le_bytes().to_vec()),
                Leaf::Upgrade(i, before) => {
                    let n = int()?;
                    match UPGRADES[i].0 {
                        EXTRA_TANK => tanks = i64::from(n) - before,
                        WATER_TANK => water = i64::from(n) > before,
                        _ => {}
                    }
                    upgrades.push((UPGRADES[i].0, n - 1));
                }
                Leaf::Part(k) => parts.push((k, int()?)),
                Leaf::Refinery(k) => refinery.push((k, int()?)),
                Leaf::PackItem(_) | Leaf::PackCount(_) | Leaf::StoreItem(..) | Leaf::StoreCount(..) => {
                    let (slot, _) = self.slot(leaf).ok_or("no such slot")?;
                    if !slots.iter().any(|(at, ..)| *at == slot.from) {
                        let at = match leaf {
                            Leaf::PackItem(i) | Leaf::PackCount(i) => format!("/Pack/{i}"),
                            Leaf::StoreItem(p, i) | Leaf::StoreCount(p, i, _) => format!("/Storage/{}", self.row(p, i)),
                            _ => String::new(),
                        };
                        slots.push((slot.from, slot, view.pointer(&at).cloned().unwrap_or(Value::Null)));
                    }
                }
                Leaf::PlotUpgrade(i, u) => {
                    let at = plots.iter().position(|(p, _)| *p == i).unwrap_or_else(|| {
                        plots.push((i, s.plots[i].upgrades.clone()));
                        plots.len() - 1
                    });
                    let list = &mut plots[at].1;
                    list.retain(|x| *x != u);
                    if v.as_bool().ok_or("must be on or off")? {
                        list.push(u);
                    }
                }
            }
        }
        for (dict, new) in [(&s.upgrades, upgrades), (&s.parts, parts), (&s.refinery, refinery)] {
            if let (Some(dict), false) = (dict, new.is_empty()) {
                dict.patch(&mut p, &new);
            }
        }
        // More tanks need more slots. The water tank is always the last one,
        // and these are added first so that an edit of that slot comes after them.
        if let (Some((at, pack)), true) = (&s.pack, tanks > 0 || water) {
            let last = pack.last().ok_or("the vacpack has no slots")?;
            let had_water = s.level(WATER_TANK) > 0;
            let empty = last.holding(d, -1, 0);
            let n = pack.len() + tanks.max(0) as usize + usize::from(water);
            p.add(*at, at + 4, (n as i32).to_le_bytes().to_vec());
            let place = if had_water { last.from } else { last.end };
            p.add(place, place, empty.repeat(n - pack.len()));
        }
        for (_, slot, row) in slots {
            let name = row["Item"].as_str().ok_or("missing item")?;
            let count = row["Count"].as_i64().and_then(|n| i32::try_from(n).ok()).ok_or("missing count")?;
            // An empty slot has neither an item nor a count.
            let id = if name == self.item_name(slot.id) { slot.id } else { *self.ids.get(name).ok_or("not an item a slot can hold")? };
            let (id, count) = if id == -1 || count == 0 { (-1, 0) } else { (id, count) };
            if id == slot.id {
                p.add(slot.body + 4, slot.body + 8, count.to_le_bytes().to_vec());
            } else {
                p.add(slot.from, slot.end, slot.holding(d, id, count));
            }
        }
        for (i, list) in plots {
            let plot = &s.plots[i];
            let mut b = (list.len() as i32).to_le_bytes().to_vec();
            list.iter().for_each(|u| b.extend(u.to_le_bytes()));
            p.add(plot.from, plot.from + 4 + 4 * plot.upgrades.len(), b);
        }
        p.apply(d)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        self.check_leaf(self.leaves[leaf], v)
    }
    /// A slot has both an item and a count or neither, and a silo's room follows its upgrade.
    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        let leaf = self.leaves[leaf];
        let big = |p: usize| {
            let nth = self.s.plots[..p].iter().filter(|p| p.kind == SILO).count();
            view.pointer(&format!("/Plots/Silos/{nth}/Improved Storage Capacity")).and_then(Value::as_bool)
        };
        let (at, max) = match leaf {
            Leaf::PackCount(i) => (format!("/Pack/{i}"), 100),
            Leaf::StoreCount(p, i, max) if self.s.plots[p].kind == SILO => (format!("/Storage/{}", self.row(p, i)), big(p).map_or(max, silo_room)),
            Leaf::StoreCount(p, i, max) => (format!("/Storage/{}", self.row(p, i)), max),
            Leaf::PlotUpgrade(p, BIG_SILO) if v == false && big(p) == Some(true) => {
                let full = (0..self.s.plots[p].store.len()).any(|i| view["Storage"][self.row(p, i)]["Count"].as_i64() > Some(silo_room(false)));
                return if full { Err("lower this silo's counts to 100 first".into()) } else { Ok(()) };
            }
            _ => return self.check_leaf(leaf, v),
        };
        let own = self.slot(leaf).map_or(0, |(s, _)| i64::from(s.count));
        if v.as_i64() != Some(own) {
            int_in(v, 0.into(), max.into(), NOT_WHOLE)?;
        }
        count_fits(view.pointer(&format!("{at}/Item")) == Some(&EMPTY.into()), v, own)
    }
    fn choices(&self, leaf: usize, _view: &Value) -> Option<Arc<Vec<String>>> {
        matches!(self.leaves[leaf], Leaf::PackItem(_) | Leaf::StoreItem(..)).then(|| self.names.clone())
    }
    /// An item put in an empty slot starts at one; an emptied slot holds none.
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let at = match self.leaves[leaf] {
            Leaf::PackItem(i) => format!("/Pack/{i}"),
            Leaf::StoreItem(p, i) => format!("/Storage/{}", self.row(p, i)),
            _ => return vec![],
        };
        let get = |k: &str| view.pointer(&format!("{at}/{k}"));
        let empty = get("Item").and_then(Value::as_str) == Some(EMPTY);
        match get("Count").and_then(Value::as_i64) {
            Some(0) if !empty => vec![(format!("{at}/Count"), 1.into())],
            Some(n) if n != 0 && empty => vec![(format!("{at}/Count"), 0.into())],
            _ => vec![],
        }
    }
    fn reshapes(&self, leaf: usize) -> bool {
        !matches!(self.leaves[leaf], Leaf::Money(_) | Leaf::Vital(_) | Leaf::Part(_) | Leaf::PlotUpgrade(..))
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

impl B {
    /// The row a store slot has in the screen's list: the slots of all plots in order.
    fn row(&self, plot: usize, slot: usize) -> usize {
        self.s.plots[..plot].iter().map(|p| p.store.len()).sum::<usize>() + slot
    }
}

impl Save {
    /// The level of an upgrade; 0 is not owned (the save has -1 or no entry).
    fn level(&self, id: i32) -> i64 {
        self.upgrades.iter().flat_map(|u| &u.pairs).find(|(k, ..)| *k == id).map_or(0, |(_, v, _)| i64::from(*v) + 1).max(0)
    }
}

/// The tree being put together: its values, and which can be edited.
#[derive(Default)]
struct Build {
    edit: HashMap<String, usize>,
    leaves: Vec<Leaf>,
}

impl Build {
    fn leaf(&mut self, at: String, leaf: Leaf) {
        self.edit.insert(at, self.leaves.len());
        self.leaves.push(leaf);
    }
    /// Adds a named value to a group, unless the name is taken.
    fn put(&mut self, group: &str, m: &mut Map<String, Value>, name: &str, v: impl Into<Value>, leaf: Leaf) {
        if !m.contains_key(name) {
            m.insert(name.to_string(), v.into());
            self.leaf(format!("/{group}/{}", esc(name)), leaf);
        }
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let s = open(d)?;
    let mut b = Build::default();
    let mut root = Map::new();
    root.insert("Game version".into(), s.version.clone().into());

    let mut m = Map::new();
    for (i, p) in s.money.iter().enumerate() {
        if let Some((_, name)) = MONEY.iter().find(|(id, _)| *id == p.id) {
            b.put("Player", &mut m, name, p.amount, Leaf::Money(i));
        }
    }
    for (i, name) in ["Health", "Energy", "Radiation"].iter().enumerate() {
        b.put("Player", &mut m, name, i32at(d, s.vitals + 4 * i)?, Leaf::Vital(i));
    }
    root.insert("Player".into(), m.into());

    if s.upgrades.is_some() {
        let mut m = Map::new();
        for (i, (id, name, _)) in UPGRADES.iter().enumerate() {
            let n = s.level(*id);
            m.insert(name.to_string(), n.into());
            // Another tank needs a slot to go with it, which is only known for early access.
            if s.early && s.pack.as_ref().is_some_and(|p| !p.1.is_empty()) || !matches!(*id, EXTRA_TANK | WATER_TANK) {
                b.leaf(format!("/Upgrades/{name}"), Leaf::Upgrade(i, n));
            }
        }
        root.insert("Upgrades".into(), m.into());
    }
    if let Some(parts) = &s.parts {
        let mut m = Map::new();
        for (id, n, _) in &parts.pairs {
            if let Some(key) = usize::try_from(*id).ok().and_then(|i| s.parts_names.get(i)) {
                b.put("Upgrade parts", &mut m, &name_of(key), *n, Leaf::Part(*id));
            }
        }
        root.insert("Upgrade parts".into(), m.into());
    }

    let mut ids: HashMap<String, i32> = HashMap::from([(EMPTY.to_string(), -1)]);
    for (i, key) in s.items.iter().enumerate().filter(|(_, k)| vacable(k)) {
        ids.entry(name_of(key)).or_insert(i as i32);
    }
    let mut names: Vec<String> = ids.keys().filter(|n| *n != EMPTY).cloned().collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.insert(0, EMPTY.to_string());
    let item = |id: i32| usize::try_from(id).ok().and_then(|i| s.items.get(i));
    let shown = |id: i32| item(id).map_or(EMPTY.to_string(), |k| name_of(k));

    if let Some((_, pack)) = &s.pack {
        let mut rows = Vec::new();
        for (i, slot) in pack.iter().enumerate() {
            rows.push(json!({ "Item": shown(slot.id), "Count": slot.count }));
            let water = item(slot.id).is_some_and(|k| liquid(k)) || (slot.id == -1 && i + 1 == pack.len() && s.level(WATER_TANK) > 0);
            if !water {
                b.leaf(format!("/Pack/{i}/Item"), Leaf::PackItem(i));
            }
            if !water || slot.id != -1 {
                b.leaf(format!("/Pack/{i}/Count"), Leaf::PackCount(i));
            }
        }
        root.insert("Pack".into(), rows.into());
    }
    if let Some(r) = &s.refinery {
        let mut m = Map::new();
        for (id, n, _) in &r.pairs {
            if let Some(key) = item(*id) {
                b.put("Refinery", &mut m, &name_of(key), *n, Leaf::Refinery(*id));
            }
        }
        for (i, key) in s.items.iter().enumerate().filter(|(_, k)| refined(k)) {
            b.put("Refinery", &mut m, &name_of(key), 0, Leaf::Refinery(i as i32));
        }
        root.insert("Refinery".into(), m.into());
    }
    let (mut store, mut plots) = (Vec::new(), Map::new());
    let mut seen: HashMap<i32, usize> = HashMap::new();
    for (p, plot) in s.plots.iter().enumerate() {
        let nth = seen.entry(plot.kind).or_default();
        *nth += 1;
        let max = silo_room(plot.kind == SILO && plot.upgrades.contains(&BIG_SILO));
        for (i, slot) in plot.store.iter().enumerate() {
            // Only silos take anything; feeders and collectors are filled by what they serve.
            if plot.kind == SILO {
                b.leaf(format!("/Storage/{}/Item", store.len()), Leaf::StoreItem(p, i));
                b.leaf(format!("/Storage/{}/Count", store.len()), Leaf::StoreCount(p, i, max));
            } else if slot.id != -1 {
                b.leaf(format!("/Storage/{}/Count", store.len()), Leaf::StoreCount(p, i, max));
            }
            let place = PLOTS.iter().find(|k| k.0 == plot.kind).map_or(String::new(), |k| format!("{} {nth}", k.1.trim_end_matches('s')));
            store.push(json!({ "Place": place, "Item": shown(slot.id), "Count": slot.count }));
        }
        if let Some((_, kind, ups)) = PLOTS.iter().find(|k| k.0 == plot.kind) {
            let rows = plots.entry(kind.to_string()).or_insert_with(|| json!([])).as_array_mut()?;
            let mut m = Map::new();
            for (u, name) in *ups {
                m.insert(name.to_string(), plot.upgrades.contains(u).into());
                b.leaf(format!("/Plots/{kind}/{}/{name}", rows.len()), Leaf::PlotUpgrade(p, *u));
            }
            rows.push(m.into());
        }
    }
    if !store.is_empty() {
        root.insert("Storage".into(), store.into());
    }
    if !plots.is_empty() {
        root.insert("Plots".into(), plots.into());
    }
    let backend = B { s: Arc::new(s), leaves: Arc::new(b.leaves), names: Arc::new(names), ids: Arc::new(ids) };
    Some(TreeDoc::new(Value::Object(root), b.edit, KIND, Box::new(backend)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        let mut d = vec![s.len() as u8];
        d.extend(s.as_bytes());
        d
    }
    fn n(v: &[i32]) -> Vec<u8> {
        v.iter().flat_map(|v| v.to_le_bytes()).collect()
    }
    fn record(tag: &str, version: i32, body: &[u8]) -> Vec<u8> {
        [&text(tag), &n(&[version])[..], b"\x00\x30", body, END].concat()
    }
    fn dict(pairs: &[(i32, i32)]) -> Vec<u8> {
        let mut d = n(&[pairs.len() as i32]);
        for (k, v) in pairs {
            d.extend(n(&[*k, *v]));
            d.extend(PAIR);
        }
        d
    }
    fn texts(list: &[&str]) -> Vec<u8> {
        [n(&[list.len() as i32]), list.iter().flat_map(|t| text(t)).collect()].concat()
    }
    fn slot(version: i32, id: i32, count: i32) -> Vec<u8> {
        let mut b = n(&[id, count, 0]);
        b.extend(record("SRSED", 1, &[n(&[2, 1]), 0.5f32.to_le_bytes().to_vec(), n(&[2]), 0.25f32.to_le_bytes().to_vec()].concat()));
        if version == 2 {
            b.push(u8::from(id == 4));
        }
        record("SRAD", version, &b)
    }

    const ITEMS: [&str; 8] = [
        "IdentifiableType.PinkPlort",
        "IdentifiableType.JellystoneCraft",
        "IdentifiableType.Player",
        "GadgetDefinition.HydroTurret",
        "SlimeDefinition.PinkTabby",
        "LiquidDefinition.Water",
        "IdentifiableType.Hen",
        "SlimeDefinition.Tabby",
    ];
    const PARTS: [&str; 2] = ["UpgradeComponent.HeartModuleComponent", "UpgradeComponent.JetpackComponent"];

    /// A save of early access (1), 1.2 (10) or 1.3 (11).
    pub(crate) fn sample(version: i32) -> Vec<u8> {
        let early = version == 1;
        let v = if early { 1 } else { 2 };
        let money = |amount: i32| {
            if early { n(&[amount]) } else { [n(&[2]), record("SRCRNCY", 1, &n(&[1, amount, 9000])), record("SRCRNCY", 1, &n(&[2, 6, 7]))].concat() }
        };
        let position = record("SRV3", 1, &[0; 12]);
        let mut b = Vec::new();
        if version >= 11 {
            let table = |names: &[&str]| record("INDXTBL", 1, &texts(names));
            b.extend(record("INDXTBLLKUP", 1, &[n(&[1]), text("IdentifiableType"), table(&ITEMS)].concat()));
            b.extend(record("INDXTBLLKUP", 1, &[n(&[1]), text("UpgradeComponent"), table(&PARTS)].concat()));
        } else {
            b.extend(record("SRITI", 1, &texts(&ITEMS)));
        }
        let game = "1.2.3 [20260101]";
        b.extend(record(if early { "SRGSUMM" } else { "" }, 3, &[text(game), money(1234), n(&[5])].concat()));
        // The player.
        let mut p = n(&[100, 150, 0]);
        p.extend(money(1234));
        p.extend(if early { n(&[0, 9000]) } else { n(&[0]) });
        p.extend(text(game));
        p.extend([position.clone(), position].concat());
        p.extend(record("SRPU", 1, &dict(&[(60, 1), (EXTRA_TANK, 0), (WATER_TANK, 0), (70, -1)])));
        p.extend(record("SRUPGRADECOMPONENTS", 1, &if early { n(&[1, 1]) } else { dict(&[(1, 3)]) }));
        p.extend(n(&[4]));
        for (id, count) in [(4, 12), (-1, 0), (0, 30), (5, 20)] {
            p.extend(slot(v, id, count));
        }
        p.extend(n(&[1, 3, 0]));
        if !early {
            p.extend(n(&[1, 3]));
        }
        p.extend(dict(&[(0, 7), (3, 1)]));
        p.extend([0; 6]);
        b.extend(record(if early { "SRPL" } else { "" }, version, &p));
        // Two plots: a corral with a feeder, a silo.
        let mut r = n(&[2]);
        for (kind, ups, store) in [(2, vec![1, 9], slot(v, 6, 40)), (SILO, vec![3, BIG_SILO], slot(v, 0, 150))] {
            let mut l = vec![0; 32];
            l.extend(n(&[kind, -1]));
            l.extend(text("plot0123456789"));
            l.extend(n(&[ups.len() as i32]));
            l.extend(n(&ups));
            l.extend(n(&[1]));
            l.extend(text("58d5bd4fc903e1c49aba61495aa74014"));
            l.extend([n(&[1]), store, PAIR.to_vec()].concat());
            l.extend(n(&[4, 0, 0, 0, 0, 0]));
            l.push(1);
            l.extend(record("TRACKEDACTORLIST", 1, &[n(&[1]), vec![0; 8]].concat()));
            r.extend(record("SRLP", 2, &l));
        }
        b.extend(record("SRRANCH", 3, &r));
        if version == 10 {
            b.extend(record("SRUCI", 1, &texts(&PARTS)));
        }
        record(if version >= 11 { "" } else { "SRGAME" }, version, &b)
    }

    #[test]
    fn every_layout_opens_and_saves_back_as_it_was() {
        for version in [1, 10, 11] {
            let raw = sample(version);
            assert!(!crate::fmt::slime::looks(&raw) || crate::fmt::slime::parse(&raw).is_none());
            let doc = parse(&raw).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), raw);
            let v = &doc.view;
            assert_eq!((v["Player"]["Newbucks"].clone(), v["Player"]["Energy"].clone()), (json!(1234), json!(150)));
            assert_eq!(v["Upgrades"]["Heart Module"], 2);
            assert_eq!(v["Upgrades"]["Jetpack"], 0);
            assert_eq!(v["Pack"][0], json!({"Item": "Pink Tabby Largo", "Count": 12}));
            assert_eq!(v["Pack"][1], json!({"Item": "Empty slot", "Count": 0}));
            assert_eq!(v["Refinery"], json!({"Pink Plort": 7, "Hydro Turret": 1, "Jellystone": 0}));
            assert_eq!(v["Storage"][0], json!({"Place": "Corral 1", "Item": "Hen Hen", "Count": 40}));
            assert_eq!(v["Plots"]["Silos"][0]["Improved Storage Capacity"], true);
            assert_eq!(v.get("Upgrade parts").map(|p| p["Jetpack Drive"].clone()), (version != 1).then(|| json!(3)));
            assert_eq!(v["Player"].get("Rainbow Coins").is_some(), version != 1);
        }
    }

    #[test]
    fn edits_read_back() {
        for version in [1, 10, 11] {
            let raw = sample(version);
            let mut doc = parse(&raw).unwrap();
            for (at, v) in [
                ("/Player/Newbucks", json!(500_000)),
                ("/Upgrades/Heart Module", json!(4)),
                ("/Upgrades/Dash Boots", json!(1)),
                ("/Pack/0/Item", json!("Tabby Slime")),
                ("/Pack/1/Item", json!("Jellystone")),
                ("/Pack/1/Count", json!(50)),
                ("/Pack/2/Item", json!("Empty slot")),
                ("/Pack/3/Count", json!(100)),
                ("/Refinery/Jellystone", json!(400)),
                ("/Refinery/Hydro Turret", json!(9)),
                ("/Storage/1/Count", json!(200)),
                ("/Plots/Corrals/0/Air Net", json!(true)),
                ("/Plots/Corrals/0/High Walls", json!(false)),
            ] {
                doc.set(at, v).unwrap_or_else(|e| panic!("{version} {at}: {e}"));
            }
            let out = doc.to_bytes().unwrap();
            let back = parse(&out).unwrap();
            assert_eq!(back.view, doc.view);
            let s = open(&out).unwrap();
            assert_eq!(s.summary[0].amount, 500_000);
            // The feeder the plot has stays, and the radiant look left with its slime.
            assert_eq!(s.plots[0].upgrades, [9, 11]);
            assert_eq!(s.pack.unwrap().1[0].id, 7);
        }
    }

    #[test]
    fn more_tanks_bring_their_slots() {
        let mut doc = parse(&sample(1)).unwrap();
        doc.set("/Upgrades/Extra Tank", json!(2)).unwrap();
        doc.set("/Pack/3/Count", json!(3)).unwrap();
        assert!(doc.set("/Upgrades/Extra Tank", json!(0)).is_err());
        assert!(doc.set("/Upgrades/Water Tank", json!(0)).is_err());
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view["Pack"].as_array().unwrap().len(), 5);
        assert_eq!(back.view["Pack"][3]["Item"], "Empty slot");
        assert_eq!(back.view["Pack"][4], json!({"Item": "Water", "Count": 3}));
        assert_eq!(back.view["Refinery"], doc.view["Refinery"]);
        for version in [10, 11] {
            let doc = parse(&sample(version)).unwrap();
            assert_eq!(doc.view["Upgrades"]["Extra Tank"], 1);
            assert!(!doc.editable.contains_key("/Upgrades/Extra Tank") && !doc.editable.contains_key("/Upgrades/Water Tank"));
        }
    }

    #[test]
    fn what_cannot_be_stored_is_refused() {
        let mut doc = parse(&sample(11)).unwrap();
        for (at, v) in [
            ("/Pack/0/Item", json!("Hydro Turret")),
            ("/Pack/0/Count", json!(101)),
            ("/Storage/0/Item", json!("Tabby Slime")),
            ("/Storage/1/Count", json!(201)),
            ("/Refinery/Jellystone", json!(1000)),
            ("/Upgrades/Jetpack", json!(3)),
            ("/Player/Newbucks", json!(-1)),
        ] {
            assert!(!doc.editable.contains_key(at) || doc.set(at, v).is_err(), "{at}");
        }
        assert!(!doc.editable.contains_key("/Pack/3/Item"), "the water tank holds only water");
        assert!(!doc.editable.contains_key("/Storage/0/Item"));
    }

    #[test]
    fn a_slot_has_an_item_and_a_count_or_neither() {
        let mut doc = parse(&sample(11)).unwrap();
        // The water and what a feeder serves can't be picked again, so they never run out.
        for at in ["/Pack/3/Count", "/Storage/0/Count", "/Storage/1/Count"] {
            assert!(doc.set(at, json!(0)).is_err(), "{at}");
        }
        doc.set("/Storage/1/Item", json!("Empty slot")).unwrap();
        assert_eq!(doc.view["Storage"][1]["Count"], 0);
        assert!(doc.set("/Storage/1/Count", json!(5)).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn a_silo_holds_what_its_upgrade_allows() {
        let mut doc = parse(&sample(11)).unwrap();
        let big = "/Plots/Silos/0/Improved Storage Capacity";
        doc.set("/Storage/1/Count", json!(200)).unwrap();
        assert!(doc.set(big, json!(false)).is_err());
        doc.set("/Storage/1/Count", json!(100)).unwrap();
        doc.set(big, json!(false)).unwrap();
        assert!(doc.set("/Storage/1/Count", json!(101)).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn a_length_written_the_long_way_is_refused() {
        let raw = sample(11);
        let at = raw.windows(6).position(|w| w == b"\x05SRSED").unwrap();
        let long = [&raw[..at], b"\x85\x00", &raw[at + 1..]].concat();
        if let Some(mut doc) = parse(&long) {
            let _ = doc.set("/Pack/0/Item", json!("Empty slot"));
            let _ = doc.to_bytes();
        }
    }

    #[test]
    fn damaged_saves_never_crash() {
        for version in [1, 10, 11] {
            let raw = sample(version);
            for cut in 0..raw.len() {
                assert!(parse(&raw[..cut]).is_none_or(|t| t.to_bytes().unwrap() == raw[..cut]));
            }
            for at in 0..raw.len() {
                let mut d = raw.clone();
                d[at] ^= 0xff;
                if let Some(mut t) = parse(&d) {
                    assert_eq!(t.to_bytes().unwrap(), d);
                    for (at, v) in [("/Pack/0/Item", json!("Empty slot")), ("/Pack/3/Count", json!(3)), ("/Upgrades/Extra Tank", json!(2))] {
                        let _ = t.editable.contains_key(at).then(|| t.set(at, v));
                    }
                    let _ = t.to_bytes();
                }
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(3), 30);
    }
}
