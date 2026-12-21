//! Dark Souls III beyond the item lists: single bonfires, bosses, gestures, attuned spells,
//! the Estus flasks and the New Game+ cycle.
//!
//! The slot starts with a directory of its sections, (offset, size) pairs counted from 4
//! bytes into the slot. Event flags are the section at 0x38: blocks of 1280 bytes, one for
//! the flags below 10,000 and one per map, each ten groups of 1000 flags kept as u32 words
//! with the first flag in the highest bit. The New Game+ count ends the section at 0x30; the
//! game also keeps one of the flags 50 to 56 set for it. Behind the storage box come 41
//! gestures (u16: twice the number, plus one when unlocked). Fourteen attuned spells follow
//! the carried items (goods id, 0xFFFFFFFF; unused 0xFFFFFFFF, 0), packed from the first,
//! then the selected one. Checked against a run of public saves of one playthrough.

use super::ds3_data::BONFIRES;
use super::ds3_flags::BOSSES;
use super::sekiro_inv::EMPTY;
use crate::tree::int_in;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

pub const SPELL_SLOTS: usize = 14;
const GESTURES: [&str; 34] = [
    "Beckon",
    "Praise the Sun",
    "Point up",
    "Point down",
    "Duel bow",
    "Welcome",
    "Prostration",
    "Proper bow",
    "Prayer",
    "Bow",
    "Wave",
    "Hurrah!",
    "Jump for joy",
    "Joy",
    "My thanks!",
    "Rejoice",
    "Rest",
    "By my sword",
    "Dignified bow",
    "Unmannered bow",
    "Lord of Cinder",
    "Curl up",
    "Stretch out",
    "Call over",
    "Collapse",
    "Quiet Resolve",
    "Patches Squat",
    "Applause",
    "Path of the Dragon",
    "Legion Etiquette",
    "Darkmoon Loyalty",
    "Sleep",
    "Toast",
    "Silent Ally",
];
/// Map (the flag's first four digits) and its block of flags.
const FLAG_BLOCKS: [(u32, usize); 16] = [
    (1300, 3),
    (1301, 4),
    (1310, 5),
    (1320, 7),
    (1330, 9),
    (1341, 11),
    (1350, 12),
    (1370, 15),
    (1380, 16),
    (1390, 17),
    (1400, 18),
    (1410, 19),
    (1450, 20),
    (1500, 23),
    (1510, 24),
    (1511, 25),
];
/// The first bonfire of the High Wall can be lit through any of these.
const HIGH_WALL: [u32; 4] = [13_000_009, 13_000_000, 13_000_003, 13_000_008];
/// The boss offsets count from here, before the flags.
const BOSSES_BEFORE_FLAGS: usize = 111;
/// The most uses the two Estus flasks can share, and their highest level.
const MAX_ESTUS: i128 = 15;
const MAX_FLASK: i128 = 10;

fn u32_at(d: &[u8], o: usize) -> u32 {
    d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
}

fn put(d: &mut [u8], o: usize, v: u32) {
    d[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

/// Byte (from the start of the flags) and bit of an event flag.
fn flag_at(flag: u32) -> Option<(usize, u8)> {
    let block = if flag < 10_000 { 0 } else { FLAG_BLOCKS.iter().find(|b| b.0 == flag / 10_000)?.1 };
    let bit = (flag % 1000) as usize;
    Some((block * 1280 + (flag / 1000 % 10) as usize * 128 + bit / 32 * 4 + 3 - bit % 32 / 8, 0x80 >> (bit % 8)))
}

/// The slot's directory: where each section starts and how long it is.
#[derive(Clone, Debug)]
pub struct Sections(Vec<(usize, usize, usize)>);

/// Offsets of the directory's pairs. The first holds the item table and the character, and the
/// next three lie inside it; the rest follow one after another.
const PAIRS: [usize; 9] = [0x10, 0x18, 0x28, 0x30, 0x38, 0x40, 0x48, 0x50, 0x58];

impl Sections {
    /// `None` unless every section is where the one before it ends.
    pub fn read(d: &[u8]) -> Option<Sections> {
        let p: Vec<(usize, usize, usize)> = PAIRS.iter().map(|&at| (at, u32_at(d, at) as usize, u32_at(d, at + 4) as usize)).collect();
        let end = |i: usize| p[i].1 + p[i].2;
        let inside = p[1].1 == p[0].1 && end(1) == p[2].1 && end(2) == p[3].1 && end(3) <= end(0);
        let chained = end(0) == p[4].1 && (5..PAIRS.len()).all(|i| end(i - 1) == p[i].1);
        (p[0].1 == 0x6C && inside && chained && end(PAIRS.len() - 1) + 4 <= d.len()).then_some(Sections(p))
    }

    fn range(&self, pair: usize) -> Range<usize> {
        let &(_, o, n) = self.0.iter().find(|s| s.0 == pair).expect("a known section");
        o + 4..o + 4 + n
    }

    /// Where the last section ends; filler follows.
    pub fn end(&self) -> usize {
        self.range(0x58).end
    }

    /// Writes the directory for an item table that is `by` bytes longer (or shorter).
    pub fn grow(&self, d: &mut [u8], by: i64) {
        for (i, &(at, o, n)) in self.0.iter().enumerate() {
            let (o, n) = if i < 2 { (o as i64, n as i64 + by) } else { (o as i64 + by, n as i64) };
            put(d, at, o as u32);
            put(d, at + 4, n as u32);
        }
    }
}

/// Where the parts this file reads are, given by the item lists.
pub struct Places {
    pub vigor: usize,
    /// The attuned spells.
    pub spells: usize,
    /// The gestures, if the storage box was found.
    pub gestures: Option<usize>,
    /// Estus and Ashen Estus Flask entries among the carried items: (offset, name's pointer).
    pub flasks: Vec<(usize, String)>,
    /// The copy of the quick items' ids, which follows a flask's level.
    pub quick_ids: Option<Range<usize>>,
    /// Spell slots from rings that are worn.
    pub ring_slots: usize,
    /// Every spell by name.
    pub spells_known: Arc<Vec<(String, u32)>>,
}

#[derive(Clone, Debug)]
enum What {
    /// Ticked when any bit of `read` is set; ticking sets `set`, unticking clears `read`.
    Flag { read: Vec<(usize, u8)>, set: Vec<(usize, u8)> },
    /// The cycle's count and, while they agree with it, the seven flags that go with it.
    Cycle { at: usize, laps: Option<[(usize, u8); 7]> },
    /// Uses given to a flask, and the other flask's pointer.
    Uses { at: usize, other: String },
    FlaskLevel,
    Spell { slot: usize },
}

#[derive(Clone, Debug)]
struct Leaf {
    ptr: String,
    what: What,
}

#[derive(Clone, Debug)]
pub struct More {
    first_leaf: usize,
    leaves: Vec<Leaf>,
    spells: usize,
    ring_slots: usize,
    flasks: Vec<(usize, String)>,
    quick_ids: Option<Range<usize>>,
    known: Arc<Vec<(String, u32)>>,
}

pub fn is_flask(good: u32) -> bool {
    (150..=171).contains(&good) || (190..=211).contains(&good)
}

pub fn flask_name(good: u32) -> String {
    let (name, first) = if good < 190 { ("Estus Flask", 150) } else { ("Ashen Estus Flask", 190) };
    match (good - first) / 2 {
        0 => name.to_string(),
        n => format!("{name} +{n}"),
    }
}

/// The id of a flask by name, as full or empty as `was` (odd ids are filled flasks).
pub fn flask_id(name: &str, was: u32) -> Option<u32> {
    let first = if was < 190 { 150 } else { 190 };
    (0..=MAX_FLASK as u32).map(|n| first + n * 2 + (was & 1)).find(|&id| flask_name(id) == name)
}

/// Spells that can be attuned at an Attunement of `a`.
pub fn attunement_slots(a: u64) -> usize {
    [10, 14, 18, 24, 30, 40, 50, 60, 80, 99].iter().filter(|&&n| a >= n).count()
}

fn is_set(d: &[u8], bits: &[(usize, u8)], all: bool) -> bool {
    let on = |&(at, m): &(usize, u8)| d.get(at).is_some_and(|b| b & m == m);
    if all {
        bits.iter().all(on)
    } else {
        bits.iter().any(on)
    }
}

fn escape(s: &str) -> String {
    s.replace('~', "~0").replace('/', "~1")
}

pub fn build(d: &[u8], sections: Option<&Sections>, p: Places, first_leaf: usize, root: &mut Map<String, Value>, editable: &mut HashMap<String, usize>) -> More {
    let mut out = More { first_leaf, leaves: vec![], spells: p.spells, ring_slots: p.ring_slots, flasks: p.flasks, quick_ids: p.quick_ids, known: p.spells_known };
    let mut add = |root: &mut Map<String, Value>, section: &str, key: &str, v: Value, what: What| {
        let ptr = format!("/{}/{}", escape(section), escape(key));
        if let Some(m) = root.entry(section.to_string()).or_insert_with(|| Value::Object(Map::new())).as_object_mut() {
            m.insert(key.to_string(), v);
            editable.insert(ptr.clone(), first_leaf + out.leaves.len());
            out.leaves.push(Leaf { ptr, what });
        }
    };
    if let Some(s) = sections {
        let flags = s.range(0x38);
        let bit = |f: u32| flag_at(f).map(|(at, m)| (flags.start + at, m)).filter(|b| b.0 < flags.end);
        let ng = s.range(0x30).end - 4;
        let cycle = u32_at(d, ng);
        if cycle <= 7 {
            let laps: Option<Vec<(usize, u8)>> = (50..57).map(bit).collect();
            let laps = laps.and_then(|l| <[(usize, u8); 7]>::try_from(l).ok()).filter(|l| l.iter().enumerate().all(|(i, b)| is_set(d, &[*b], true) == (i == cycle.min(6) as usize)));
            add(root, "Character", "New Game+ cycle", Value::from(cycle), What::Cycle { at: ng, laps });
        }
        for &(area, name, flag) in BONFIRES {
            let Some(b) = bit(flag) else { continue };
            let read = if flag == HIGH_WALL[0] { HIGH_WALL.iter().filter_map(|&f| bit(f)).collect() } else { vec![b] };
            let key = if area.trim_end_matches(" (DLC)") == name { area.to_string() } else { format!("{area}: {name}") };
            add(root, "Bonfires", &key, Value::Bool(is_set(d, &read, false)), What::Flag { read, set: vec![b] });
        }
        for (i, &(name, ..)) in BOSSES.iter().enumerate().filter(|&(i, b)| i == 0 || BOSSES[i - 1].0 != b.0) {
            let mut bits: Vec<(usize, u8)> = vec![];
            for &(_, off, mask) in BOSSES[i..].iter().take_while(|b| b.0 == name) {
                let at = flags.start + off as usize - BOSSES_BEFORE_FLAGS;
                bits.extend(mask.to_le_bytes().into_iter().enumerate().filter(|&(_, m)| m != 0).map(|(i, m)| (at + i, m)));
            }
            if bits.iter().all(|b| b.0 < flags.end) {
                add(root, "Bosses defeated", name, Value::Bool(is_set(d, &bits, true)), What::Flag { read: bits.clone(), set: bits });
            }
        }
    }
    if let Some(at) = p.gestures {
        let words: Vec<(u32, u32)> = (0..41).map(|k| u32_at(d, at + k * 4)).map(|w| (w & 0xFFFF, w >> 16)).collect();
        if words.iter().enumerate().all(|(k, w)| w.0 >> 1 == k as u32 + 1 && w.1 == k as u32) {
            for (k, name) in GESTURES.iter().enumerate() {
                let bits = vec![(at + k * 4, 1)];
                add(root, "Gestures", name, Value::Bool(words[k].0 & 1 == 1), What::Flag { read: bits.clone(), set: bits });
            }
        }
    }
    // Two bytes: how the flask uses are shared out.
    let at = p.vigor + 0xBE;
    let uses = [d[at], d[at + 1]];
    if out.flasks.len() == 2 && (1..=MAX_ESTUS as u32).contains(&uses.iter().map(|&u| u as u32).sum()) {
        const KEYS: [&str; 2] = ["Estus Flask uses", "Ashen Estus Flask uses"];
        for i in 0..2 {
            add(root, "Flasks", KEYS[i], Value::from(uses[i]), What::Uses { at: at + i, other: format!("/Flasks/{}", KEYS[1 - i]) });
        }
        let level = |i: usize| (u32_at(d, out.flasks[i].0 + 4) & 0xFFF).saturating_sub(if i == 0 { 150 } else { 190 }) / 2;
        if level(0) == level(1) {
            add(root, "Flasks", "Flask level", Value::from(level(0)), What::FlaskLevel);
        }
    }
    let records: Vec<(u32, u32)> = (0..SPELL_SLOTS).map(|i| (u32_at(d, out.spells + i * 8), u32_at(d, out.spells + i * 8 + 4))).collect();
    let used = records.iter().take_while(|r| r.0 != u32::MAX).count();
    let packed = records.iter().enumerate().all(|(i, r)| if i < used { r.1 == u32::MAX && out.known.iter().any(|k| k.1 == r.0) } else { *r == (u32::MAX, 0) });
    if packed {
        for (i, r) in records.iter().enumerate() {
            let name = out.known.iter().find(|k| k.1 == r.0).map_or(EMPTY.to_string(), |k| k.0.clone());
            add(root, "Attuned spells", &format!("Slot {}", i + 1), Value::from(name), What::Spell { slot: i });
        }
    }
    out
}

/// The spells in the view's attunement slots, in order.
fn attuned(view: &Value) -> Vec<String> {
    let slots = view.get("Attuned spells").and_then(Value::as_object);
    slots.into_iter().flat_map(|m| m.values()).filter_map(Value::as_str).filter(|s| *s != EMPTY).map(str::to_string).collect()
}

impl More {
    fn leaf(&self, leaf: usize) -> Option<&Leaf> {
        self.leaves.get(leaf.checked_sub(self.first_leaf)?)
    }

    pub fn owns(&self, leaf: usize) -> bool {
        self.leaf(leaf).is_some()
    }

    fn slots(&self, view: &Value) -> usize {
        let a = view.pointer("/Attributes/Attunement").and_then(Value::as_u64).unwrap_or(0);
        (attunement_slots(a) + self.ring_slots).min(SPELL_SLOTS)
    }

    /// `carried`: whether the named spell is among the carried items.
    pub fn check(&self, leaf: usize, v: &Value, view: Option<(&Value, &dyn Fn(&str) -> bool)>) -> Result<(), String> {
        let l = self.leaf(leaf).ok_or("unknown value")?;
        match &l.what {
            What::Flag { .. } => v.as_bool().map(|_| ()).ok_or_else(|| "tick or untick it".to_string()),
            What::Cycle { .. } => int_in(v, 0, 7, "New Game+ cycle").map(|_| ()),
            What::FlaskLevel => int_in(v, 0, MAX_FLASK, "Flask level").map(|_| ()),
            What::Uses { other, .. } => {
                let n = int_in(v, 0, MAX_ESTUS, "Uses")?;
                let other = view.and_then(|(w, _)| w.pointer(other)).and_then(Value::as_i64).unwrap_or(0) as i128;
                if n + other > MAX_ESTUS {
                    return Err(format!("the two flasks share {MAX_ESTUS} uses; the other one has {other}"));
                }
                Ok(())
            }
            What::Spell { slot } => {
                let name = v.as_str().ok_or("pick a spell from the list")?;
                let Some((w, carried)) = view.filter(|_| name != EMPTY) else { return Ok(()) };
                if !self.known.iter().any(|k| k.0 == name) {
                    return Err(format!("\u{201C}{name}\u{201D} isn't a Dark Souls III spell"));
                }
                if w.pointer(&l.ptr) == Some(v) {
                    return Ok(());
                }
                if !carried(name) {
                    return Err("you can only attune a spell you carry".into());
                }
                if attuned(w).iter().any(|n| n == name) {
                    return Err("this spell is attuned already".into());
                }
                if *slot >= self.slots(w) {
                    return Err("your Attunement is too low for this slot".into());
                }
                Ok(())
            }
        }
    }

    pub fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        match self.leaf(leaf).map(|l| &l.what) {
            // Attuned spells close ranks: the game keeps no gap between them.
            Some(What::Spell { .. }) => {
                let mut names = attuned(view).into_iter();
                (1..=SPELL_SLOTS).map(|i| (format!("/Attuned spells/Slot {i}"), Value::from(names.next().unwrap_or_else(|| EMPTY.into())))).collect()
            }
            Some(What::FlaskLevel) => {
                let n = view.pointer("/Flasks/Flask level").and_then(Value::as_u64).unwrap_or(0) as u32;
                self.flasks.iter().enumerate().map(|(i, f)| (f.1.clone(), Value::from(flask_name([150, 190][i] + n * 2)))).collect()
            }
            _ => vec![],
        }
    }

    pub fn choices(&self, leaf: usize, view: &Value, carried: &dyn Fn(&str) -> bool) -> Option<Arc<Vec<String>>> {
        let l = self.leaf(leaf)?;
        let What::Spell { .. } = l.what else { return None };
        let now = view.pointer(&l.ptr).and_then(Value::as_str).unwrap_or(EMPTY);
        let taken = attuned(view);
        let mut all = vec![EMPTY.to_string()];
        all.extend(self.known.iter().map(|k| &k.0).filter(|n| *n == now || (carried(n) && !taken.contains(n))).cloned());
        Some(Arc::new(all))
    }

    pub fn write(&self, out: &mut [u8], view: &Value, changes: &[(usize, Value)], carried: &dyn Fn(&str) -> bool, items_changed: bool) -> Result<(), String> {
        let mut spells = false;
        for (leaf, _) in changes {
            let Some(l) = self.leaf(*leaf) else { continue };
            let v = view.pointer(&l.ptr).unwrap_or(&Value::Null);
            match &l.what {
                What::Flag { read, set } => {
                    let on = v.as_bool().unwrap_or(false);
                    for &(at, m) in if on { set } else { read } {
                        if on {
                            out[at] |= m;
                        } else {
                            out[at] &= !m;
                        }
                    }
                }
                What::Cycle { at, laps } => {
                    let n = int_in(v, 0, 7, "New Game+ cycle")? as u32;
                    put(out, *at, n);
                    for (i, &(at, m)) in laps.iter().flatten().enumerate() {
                        out[at] = if i == n.min(6) as usize { out[at] | m } else { out[at] & !m };
                    }
                }
                What::Uses { at, .. } => out[*at] = int_in(v, 0, MAX_ESTUS, "Uses")? as u8,
                What::FlaskLevel => {
                    let n = int_in(v, 0, MAX_FLASK, "Flask level")? as u32;
                    for (i, &(at, _)) in self.flasks.iter().enumerate() {
                        // Even ids are the empty flask of a level, odd ones the filled flask.
                        let was = u32_at(out, at + 4) & 0xFFF;
                        let id = [150, 190][i] + n * 2 + (was & 1);
                        put(out, at, 0xB000_0000 | id);
                        put(out, at + 4, 0x4000_0000 | id);
                        for o in self.quick_ids.clone().into_iter().flatten().step_by(4) {
                            if u32_at(out, o) == 0x4000_0000 | was {
                                put(out, o, 0x4000_0000 | id);
                            }
                        }
                    }
                }
                What::Spell { .. } => spells = true,
            }
        }
        let names = attuned(view);
        if let Some(gone) = names.iter().find(|n| (spells || items_changed) && !carried(n)) {
            return Err(format!("{gone} is attuned, so it has to stay among your items"));
        }
        if spells {
            for i in 0..SPELL_SLOTS {
                let id = names.get(i).and_then(|n| self.known.iter().find(|k| k.0 == *n)).map(|k| k.1);
                put(out, self.spells + i * 8, id.unwrap_or(u32::MAX));
                put(out, self.spells + i * 8 + 4, if id.is_some() { u32::MAX } else { 0 });
            }
            // The selected spell: none without spells, else one that's there.
            let at = self.spells + SPELL_SLOTS * 8;
            let selected = u32_at(out, at) as usize;
            put(out, at, if names.is_empty() { u32::MAX } else if selected < names.len() { selected as u32 } else { 0 });
        }
        Ok(())
    }
}
