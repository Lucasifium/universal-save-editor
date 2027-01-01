//! FromSoftware character slots (one `USER_DATA00x` entry of an `.sl2` save):
//! Elden Ring, Dark Souls III, Dark Souls II: Scholar of the First Sin and Sekiro.
//!
//! A slot is a large binary blob; each game's player block holds the attributes, level
//! and currency at fixed distances from each other. The block is found by its own
//! consistency (level = attributes − a class constant, a valid name nearby), and only
//! those values are rewritten, in place.
//!
//! Layouts follow published editors: souls_givifier (Dark Souls III / Elden Ring souls next to
//! the name), alfizari's Dark Souls II and Sekiro editors (stat offsets). Items are in
//! `sekiro_inv` and `er_inv`.

use super::bytes::{le16_or_0, le32_or_0};
use super::{ds1_inv, ds1_more, ds2_inv, ds3_inv, er_inv, sekiro_inv};

/// A game's item lists (their leaves come after the numeric fields).
#[derive(Clone, Debug)]
enum Inventory {
    Sekiro(sekiro_inv::Inventory),
    EldenRing(er_inv::Inventory),
    DarkSouls3(ds3_inv::Inventory),
    DarkSouls2(ds2_inv::Inventory),
    DarkSouls1(ds1_inv::Inventory),
}

macro_rules! each {
    ($s:expr, $i:ident => $e:expr) => {
        match $s {
            Inventory::Sekiro($i) => $e,
            Inventory::EldenRing($i) => $e,
            Inventory::DarkSouls3($i) => $e,
            Inventory::DarkSouls2($i) => $e,
            Inventory::DarkSouls1($i) => $e,
        }
    };
}

impl Inventory {
    fn owns(&self, leaf: usize) -> bool {
        each!(self, i => i.owns(leaf))
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        each!(self, i => i.check(leaf, v))
    }
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        each!(self, i => i.derived(leaf, view))
    }
    fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        each!(self, i => i.choices(leaf, view))
    }
    fn write(&self, out: &mut Vec<u8>, view: &Value, changes: &[(usize, Value)]) -> Result<(), String> {
        each!(self, i => i.write(out, view, changes))
    }
    fn reshapes(&self, leaf: usize) -> bool {
        match self {
            Inventory::DarkSouls2(i) => i.reshapes(leaf),
            Inventory::EldenRing(i) => i.reshapes(leaf),
            _ => false,
        }
    }
    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        match self {
            Inventory::EldenRing(i) => i.check_with(leaf, v, view),
            _ => Ok(()),
        }
    }
}
use super::souls_stats::{self, Bar};
use crate::tree::{int_in, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Game {
    EldenRing,
    DarkSouls3,
    DarkSouls2,
    DarkSouls1,
    Sekiro,
}

impl Game {
    pub fn name(self) -> &'static str {
        match self {
            Game::EldenRing => "Elden Ring character",
            Game::DarkSouls3 => "Dark Souls III character",
            Game::DarkSouls2 => "Dark Souls II character",
            Game::DarkSouls1 => "Dark Souls character",
            Game::Sekiro => "Sekiro character",
        }
    }
}

pub const ER_SLOT: usize = 0x28_0000;
const DS3_SLOT: usize = 0xC_0010;
const SEKIRO_SLOT: usize = 0x10_0000;
/// A Sekiro slot starts with -1 and 1000.
const SEKIRO_HEAD: &[u8] = &[0xFF, 0xFF, 0xFF, 0xFF, 0xE8, 0x03, 0, 0];
/// Sekiro: the New Game+ cycle lies this far before the health values.
const SEKIRO_NG_BEFORE_HP: usize = 0x538;
/// Dark Souls Remastered, decrypted (a length, the data, padding).
const DS1_SLOT: usize = 0x6_0010;
/// The slot sizes of Prepare to Die files; the first releases wrote longer slots.
const PTDE_SLOTS: [usize; 3] = [DS1_SLOT - 12, DS1_SLOT + 4, DS1_SLOT + 364];

const ER_SCADUTREE_MAX: i128 = 20;
const ER_REVERED_MAX: i128 = 10;
const ER_ATTRS: [&str; 8] = ["Vigor", "Mind", "Endurance", "Strength", "Dexterity", "Intelligence", "Faith", "Arcane"];
const ER_CLASSES: [&str; 10] = ["Vagabond", "Warrior", "Hero", "Bandit", "Astrologer", "Prophet", "Confessor", "Samurai", "Prisoner", "Wretch"];
/// Dark Souls III: (name, offset from Vigor). Two unused values sit before Vitality.
const DS3_ATTRS: [(&str, usize); 9] = [
    ("Vigor", 0x00),
    ("Attunement", 0x04),
    ("Endurance", 0x08),
    ("Vitality", 0x28),
    ("Strength", 0x0C),
    ("Dexterity", 0x10),
    ("Intelligence", 0x14),
    ("Faith", 0x18),
    ("Luck", 0x1C),
];
const DS3_CLASSES: [&str; 10] = ["Knight", "Mercenary", "Warrior", "Herald", "Thief", "Assassin", "Sorcerer", "Pyromancer", "Cleric", "Deprived"];
/// Dark Souls (Remastered): (name, offset); one byte each, eight bytes apart.
const DS1_ATTRS: [(&str, usize); 8] = [
    ("Vitality", 0x90),
    ("Attunement", 0x98),
    ("Endurance", 0xA0),
    ("Strength", 0xA8),
    ("Dexterity", 0xB0),
    ("Resistance", 0xD8),
    ("Intelligence", 0xB8),
    ("Faith", 0xC0),
];
pub const DS1_CLASSES: [&str; 10] = ["Warrior", "Knight", "Wanderer", "Thief", "Bandit", "Hunter", "Sorcerer", "Pyromancer", "Cleric", "Deprived"];
/// Each class's attribute total minus its starting soul level: soul level = total − this.
const DS1_LEVEL_MINUS: [u32; 10] = [82, 81, 83, 81, 82, 82, 79, 83, 82, 82];
/// Dark Souls II's starting classes by number; the others aren't playable.
const DS2_CLASSES: [(u8, &str); 8] = [(1, "Warrior"), (2, "Knight"), (4, "Bandit"), (6, "Cleric"), (7, "Sorcerer"), (8, "Explorer"), (9, "Swordsman"), (10, "Deprived")];
const DS2_CYCLE: usize = 0x408;
/// Dark Souls II: (name, offset in the slot); 16-bit, stored in this order (not the menu's).
const DS2_ATTRS: [(&str, usize); 9] = [
    ("Vigor", 0x24),
    ("Endurance", 0x26),
    ("Vitality", 0x28),
    ("Attunement", 0x2A),
    ("Strength", 0x2C),
    ("Dexterity", 0x2E),
    ("Adaptability", 0x34),
    ("Intelligence", 0x30),
    ("Faith", 0x32),
];

fn name_at(d: &[u8], o: usize) -> Option<String> {
    let units: Vec<u16> = d.get(o..o + 32)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
    let s = String::from_utf16(&units).ok()?;
    // Some saves carry a tab or line break typed after the name.
    let s = s.trim_end();
    (!s.is_empty() && s.chars().all(|c| !c.is_control())).then(|| s.to_string())
}

/// Candidate offsets for a block of `n` u32 attributes: every byte where they're all 1..=99.
fn attr_blocks(d: &[u8], n: usize, extra: usize) -> impl Iterator<Item = usize> + '_ {
    (0..d.len().saturating_sub(n * 4 + extra)).filter(move |&o| (0..n).all(|i| (1..=99).contains(&le32_or_0(d, o + i * 4))))
}

/// Elden Ring: offset of Vigor (the block isn't always 4-byte aligned).
fn find_er(d: &[u8]) -> Option<usize> {
    if d.len() != ER_SLOT {
        return None;
    }
    attr_blocks(d, 8, 0x100).find(|&o| {
        let sum: u32 = (0..8).map(|i| le32_or_0(d, o + i * 4)).sum();
        o >= 0x40 && le32_or_0(d, o + 0x2C) + 79 == sum && name_at(d, o + 0x60).is_some()
    })
    // An edited character's level can be off; the item table still ends right before it.
    .or_else(|| {
        let o = er_inv::after_table(d)?;
        let fits = (0..8).all(|i| (1..=99).contains(&le32_or_0(d, o + i * 4))) && (1..=713).contains(&le32_or_0(d, o + 0x2C));
        (fits && name_at(d, o + 0x60).is_some()).then_some(o)
    })
}

/// Dark Souls III: offset of Vigor.
fn find_ds3(d: &[u8]) -> Option<usize> {
    if d.len() != DS3_SLOT {
        return None;
    }
    attr_blocks(d, 8, 0x100).find(|&o| {
        let vit = le32_or_0(d, o + 0x28);
        let sum: u32 = (0..8).map(|i| le32_or_0(d, o + i * 4)).sum::<u32>() + vit;
        o >= 0x40
            && (1..=99).contains(&vit) && le32_or_0(d, o + 0x2C) + 89 == sum && name_at(d, o + 0x44).is_some()
    })
}

fn is_ds2(d: &[u8]) -> bool {
    if d.len() < 0x1000 || le32_or_0(d, 0) as usize != d.len() - 4 {
        return false;
    }
    let attrs: Vec<u16> = DS2_ATTRS.iter().map(|(_, o)| le16_or_0(d, *o)).collect();
    attrs.iter().all(|a| (1..=99).contains(a)) && le32_or_0(d, 0x3C) + 53 == attrs.iter().map(|&a| a as u32).sum::<u32>()
}

/// Dark Souls: the character's class, if the slot holds one (level = attributes − class constant).
fn ds1_class(d: &[u8]) -> Option<usize> {
    if d.len() != DS1_SLOT {
        return None;
    }
    let class = *d.get(0x11E)? as usize;
    let attrs: Vec<u32> = DS1_ATTRS.iter().map(|(_, o)| d[*o] as u32).collect();
    (class < 10
        && attrs.iter().all(|a| (1..=99).contains(a))
        // Trainers that max every attribute leave the old level behind.
        && (le16_or_0(d, 0xE0) as u32 + DS1_LEVEL_MINUS[class] == attrs.iter().sum::<u32>() || attrs.iter().all(|&a| a == 99))
        && name_at(d, 0xF8).is_some())
    .then_some(class)
}

/// Dark Souls: Prepare to Die Edition keeps the same character layout as the Remastered one,
/// 8 bytes earlier and 12 bytes shorter in all: the slot is shown padded to the Remastered size.
pub fn ptde_pad(d: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if !PTDE_SLOTS.contains(&d.len()) {
        return None;
    }
    // The first 8 bytes are not in the file; they mark the slot, whose item list starts earlier.
    // A longer slot's last bytes are set aside and put back as they were.
    let (body, tail) = d.split_at(DS1_SLOT - 12);
    let mut p = b"PTDE\0\0\0\0".to_vec();
    p.extend_from_slice(body);
    p.extend_from_slice(&[0; 4]);
    ds1_class(&p).map(|_| (p, tail.to_vec()))
}

pub fn ptde_unpad(d: &[u8], tail: &[u8]) -> Result<Vec<u8>, String> {
    let body = d.get(8..d.len().checked_sub(4).ok_or(problem!(CutOff, "slot too short"))?).ok_or(problem!(CutOff, "slot too short"))?;
    Ok([body, tail].concat())
}

/// Sekiro: offset of current HP (HP, max HP and base max HP, then posture the same way).
fn find_sekiro(d: &[u8]) -> Option<usize> {
    if d.len() != SEKIRO_SLOT {
        return None;
    }
    let bars = sekiro_bars(d)?;
    // Other games keep 1 MB files too, and numbers like the bars turn up in them by chance.
    (d.starts_with(SEKIRO_HEAD) || sekiro_inv::find(d).is_some()).then_some(bars)
}

fn sekiro_bars(d: &[u8]) -> Option<usize> {
    (0..d.len() - 0x200).step_by(4).find(|&o| {
        let hp = [le32_or_0(d, o), le32_or_0(d, o + 4), le32_or_0(d, o + 8)];
        let posture = [le32_or_0(d, o + 0x1C), le32_or_0(d, o + 0x20), le32_or_0(d, o + 0x24)];
        (100..=20_000).contains(&hp[1])
            && (1..=hp[1]).contains(&hp[0])
            && (100..=hp[1]).contains(&hp[2])
            && (50..=5_000).contains(&posture[1])
            && posture[0] <= posture[1]
            && (50..=posture[1]).contains(&posture[2])
            && (1..=99).contains(&le32_or_0(d, o + 0x30))
            // Sen within the game's limit
            && i128::from(le32_or_0(d, o + 0x64)) <= CURRENCY.1
            && le32_or_0(d, o + 0x13C) <= 9_999
    })
}

/// Which game's character this slot holds, if any.
pub fn detect(d: &[u8]) -> Option<Game> {
    match d.len() {
        ER_SLOT => find_er(d).map(|_| Game::EldenRing),
        DS3_SLOT => find_ds3(d).map(|_| Game::DarkSouls3),
        SEKIRO_SLOT => find_sekiro(d).map(|_| Game::Sekiro),
        DS1_SLOT => ds1_class(d).map(|_| Game::DarkSouls1),
        _ => is_ds2(d).then_some(Game::DarkSouls2),
    }
}

/// A slot's character name and level (soul level) for a quick look, without reading the rest.
/// `Some((None, None))`: a Sekiro save, which keeps no name or level. `None`: no character.
pub fn summary(d: &[u8]) -> Option<(Option<String>, Option<u32>)> {
    match d.len() {
        ER_SLOT => find_er(d).map(|b| (name_at(d, b + 0x60), Some(le32_or_0(d, b + 0x2C)))),
        DS3_SLOT => find_ds3(d).map(|b| (name_at(d, b + 0x44), Some(le32_or_0(d, b + 0x2C)))),
        SEKIRO_SLOT => find_sekiro(d).map(|_| (None, None)),
        DS1_SLOT => ds1_class(d).map(|_| (name_at(d, 0xF8), Some(le16_or_0(d, 0xE0) as u32))),
        n if PTDE_SLOTS.contains(&n) => ptde_pad(d).map(|(p, _)| (name_at(&p, 0xF8), Some(le16_or_0(&p, 0xE0) as u32))),
        _ => is_ds2(d).then(|| (name_at(d, 0x3C4), Some(le32_or_0(d, 0x3C)))),
    }
}

/// An editable number stored at one or more places (`offs`) with `width` bytes.
#[derive(Clone, Debug)]
struct Field {
    offs: Vec<usize>,
    width: usize,
    min: i128,
    max: i128,
    what: &'static str,
    /// Follows other values (level); edited only through them.
    derived: bool,
    /// A UTF-16 text of at most `max` characters, in `width` bytes (the rest zeroed).
    text: bool,
    /// The stored number is this much higher than the one shown.
    plus: u64,
}

/// Level = sum of these leaves − `minus`.
#[derive(Clone, Debug)]
struct LevelRule {
    level_ptr: String,
    level_leaf: usize,
    attr_ptrs: Vec<String>,
    minus: u64,
}

#[derive(Clone, Debug)]
struct SlotBackend {
    raw: Vec<u8>,
    fields: Vec<Field>,
    level: Option<LevelRule>,
    /// Leaves that make up the level.
    attr_leaves: Vec<usize>,
    /// Item lists (leaves after `fields`).
    inv: Option<Inventory>,
    /// HP and the like, which follow an attribute.
    bars: Vec<Bar>,
}

impl SlotBackend {
    /// The bars set by this attribute, with its value in the view.
    fn bars_of<'a>(&'a self, leaf: usize, view: &'a Value) -> impl Iterator<Item = (&'a Bar, u32)> {
        self.bars.iter().filter(move |b| self.attr_ptr(leaf) == Some(&b.attribute)).filter_map(|b| Some((b, view.pointer(&b.attribute)?.as_u64()? as u32)))
    }

    fn attr_ptr(&self, leaf: usize) -> Option<&String> {
        let i = self.attr_leaves.iter().position(|&l| l == leaf)?;
        self.level.as_ref()?.attr_ptrs.get(i)
    }

    fn inv(&self, leaf: usize) -> Option<&Inventory> {
        self.inv.as_ref().filter(|i| i.owns(leaf))
    }
}

impl Backend for SlotBackend {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut out = self.raw.clone();
        for (leaf, v) in changes {
            if self.inv(*leaf).is_some() {
                continue;
            }
            let f = self.fields.get(*leaf).ok_or(problem!(NotInGame))?;
            if f.text {
                let units = text_units(v, f.max as usize)?;
                for &o in &f.offs {
                    let dst = out.get_mut(o..o + f.width).ok_or("the name is outside this slot")?;
                    dst.fill(0);
                    for (i, u) in units.iter().enumerate() {
                        dst[i * 2..i * 2 + 2].copy_from_slice(&u.to_le_bytes());
                    }
                }
                continue;
            }
            let n = int_in(v, f.min, f.max, f.what)? as u64 + f.plus;
            for &o in &f.offs {
                out[o..o + f.width].copy_from_slice(&n.to_le_bytes()[..f.width]);
            }
            for (bar, value) in self.bars_of(*leaf, view) {
                for (o, v) in bar.at.into_iter().zip(bar.at_level(&self.raw, value).into_iter().flatten()) {
                    out[o..o + 4].copy_from_slice(&v.to_le_bytes());
                }
            }
        }
        // Items last: adding a weapon or armor moves everything after the item table.
        if let Some(inv) = &self.inv {
            inv.write(&mut out, view, changes)?;
        }
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if let Some(inv) = self.inv(leaf) {
            return inv.check(leaf, v);
        }
        let f = self.fields.get(leaf).ok_or(problem!(NotInGame))?;
        if f.text {
            return text_units(v, f.max as usize).map(|_| ());
        }
        if f.derived {
            return Err("your level follows your attributes \u{2014} change those instead".into());
        }
        int_in(v, f.min, f.max, f.what).map(|_| ())
    }

    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        match self.inv(leaf) {
            Some(Inventory::DarkSouls3(i)) => return i.check_with(leaf, v, view),
            Some(Inventory::DarkSouls1(i)) => return i.check_with(leaf, v, view),
            Some(Inventory::DarkSouls2(i)) => return i.check_with(leaf, v, view),
            _ => {}
        }
        self.check(leaf, v)?;
        if let Some(inv) = self.inv(leaf) {
            return inv.check_with(leaf, v, view);
        }
        let (Some(rule), Some(n)) = (&self.level, v.as_i64()) else { return Ok(()) };
        if !self.attr_leaves.contains(&leaf) {
            return Ok(());
        }
        // The level follows the attributes: refuse a value that would push it out of its range.
        let Some(level_field) = self.fields.get(rule.level_leaf) else { return Ok(()) };
        let sum: i128 = rule
            .attr_ptrs
            .iter()
            .zip(&self.attr_leaves)
            .map(|(p, &l)| if l == leaf { n as i128 } else { view.pointer(p).and_then(Value::as_i64).unwrap_or(0) as i128 })
            .sum();
        let level = sum - rule.minus as i128;
        if level < level_field.min || level > level_field.max {
            return Err(format!("this would make your level {level}; it must stay between {} and {}", level_field.min, level_field.max));
        }
        Ok(())
    }

    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        if let Some(inv) = self.inv(leaf) {
            return inv.derived(leaf, view);
        }
        let Some(rule) = &self.level else { return vec![] };
        if !self.attr_leaves.contains(&leaf) {
            return vec![];
        }
        let sum: u64 = rule.attr_ptrs.iter().map(|p| view.pointer(p).and_then(Value::as_u64).unwrap_or(0)).sum();
        let mut out = vec![(rule.level_ptr.clone(), Value::from(sum.saturating_sub(rule.minus)))];
        for (bar, value) in self.bars_of(leaf, view) {
            let [now, most] = bar.shown(&self.raw, value);
            out.push((format!("/Status/{}", bar.name), Value::from(now)));
            out.push((format!("/Status/Max {}", bar.name), Value::from(most)));
        }
        out
    }

    fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        self.inv(leaf)?.choices(leaf, view)
    }

    fn reshapes(&self, leaf: usize) -> bool {
        self.inv(leaf).is_some_and(|i| i.reshapes(leaf))
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// A character name as UTF-16 units: one to `max` characters, no control characters.
fn text_units(v: &Value, max: usize) -> Result<Vec<u16>, String> {
    let s = v.as_str().ok_or(problem!(Empty))?;
    let s = s.trim();
    if s.is_empty() {
        return Err(problem!(Empty).into());
    }
    if s.chars().any(|c| c.is_control()) {
        return Err(problem!(Letters, "a name can't contain control characters").into());
    }
    let units: Vec<u16> = s.encode_utf16().collect();
    if units.len() > max {
        return Err(format!("a name can have {max} letters at most"));
    }
    Ok(units)
}

/// Builds the view and the backend's field list together.
struct Builder<'a> {
    d: &'a [u8],
    root: Map<String, Value>,
    editable: HashMap<String, usize>,
    fields: Vec<Field>,
    inv: Option<Inventory>,
    bars: Vec<Bar>,
}

impl<'a> Builder<'a> {
    fn new(d: &'a [u8]) -> Self {
        Self { d, root: Map::new(), editable: HashMap::new(), fields: vec![], inv: None, bars: vec![] }
    }

    fn section(&mut self, s: &str) -> &mut Map<String, Value> {
        self.root.entry(s.to_string()).or_insert_with(|| Value::Object(Map::new())).as_object_mut().unwrap()
    }

    fn read(&self, off: usize, width: usize) -> u64 {
        match width {
            1 => self.d.get(off).copied().unwrap_or(0) as u64,
            2 => le16_or_0(self.d, off) as u64,
            _ => le32_or_0(self.d, off) as u64,
        }
    }

    /// A value shown but not editable.
    fn show(&mut self, sec: &str, key: &str, v: impl Into<Value>) {
        self.section(sec).insert(key.into(), v.into());
    }

    /// An editable number (written to every offset in `offs`). Returns its leaf.
    fn num(&mut self, sec: &str, key: &str, offs: &[usize], width: usize, (min, max): (i128, i128), what: &'static str) -> usize {
        let v = self.read(offs[0], width);
        self.section(sec).insert(key.into(), Value::from(v));
        self.editable.insert(format!("/{sec}/{key}"), self.fields.len());
        self.fields.push(Field { offs: offs.to_vec(), width, min, max, what, derived: false, text: false, plus: 0 });
        self.fields.len() - 1
    }

    /// An editable text of up to `max` characters stored as UTF-16 in `width` bytes
    /// at every offset in `offs`.
    fn text(&mut self, sec: &str, key: &str, offs: &[usize], width: usize, max: usize) {
        let v = name_at(self.d, offs[0]).unwrap_or_default();
        self.section(sec).insert(key.into(), Value::from(v));
        self.editable.insert(format!("/{sec}/{key}"), self.fields.len());
        self.fields.push(Field { offs: offs.to_vec(), width, min: 0, max: max as i128, what: "Name", derived: false, text: true, plus: 0 });
    }

    /// A bar shown under Status that follows an attribute; `at` is its current value, with the
    /// highest and the base value behind it.
    fn bar(&mut self, name: &'static str, attribute: &str, at: usize, rule: fn(u32) -> u32) {
        pools(self, &[(name, at)]);
        let attribute = format!("/Attributes/{attribute}");
        let was = self.root.get("Attributes").and_then(|a| a.pointer(&attribute[11..])).and_then(Value::as_u64).unwrap_or(0) as u32;
        self.bars.push(Bar { name, attribute, was, at: [at, at + 4, at + 8], rule });
    }

    fn finish(mut self, game: Game, level: Option<(&str, &str, u64)>, attr_leaves: Vec<usize>, note: &str) -> TreeDoc {
        let level = level.map(|(sec, key, minus)| {
            let p = format!("/{sec}/{key}");
            let level_leaf = self.editable.get(&p).copied().unwrap_or(usize::MAX);
            if let Some(f) = self.fields.get_mut(level_leaf) {
                f.derived = true;
            }
            let attr_ptrs = attr_leaves.iter().filter_map(|l| self.editable.iter().find(|(_, v)| *v == l).map(|(k, _)| k.clone())).collect();
            LevelRule { level_ptr: p, level_leaf, attr_ptrs, minus }
        });
        let backend = SlotBackend { raw: self.d.to_vec(), fields: self.fields, level, attr_leaves, inv: self.inv, bars: self.bars };
        TreeDoc::new(Value::Object(self.root), self.editable, game.name(), Box::new(backend)).with_note(note)
    }
}

const ATTR: (i128, i128) = (1, 99);
const CURRENCY: (i128, i128) = (0, 999_999_999);

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    match detect(d).ok_or(problem!(Missing, "no FromSoftware character in this slot"))? {
        Game::EldenRing => parse_er(d),
        Game::DarkSouls3 => parse_ds3(d),
        Game::DarkSouls2 => parse_ds2(d),
        Game::DarkSouls1 => parse_ds1(d),
        Game::Sekiro => parse_sekiro(d),
    }
}

/// HP / FP / Stamina: current, maximum and base maximum, 4 bytes apart.
fn pools(b: &mut Builder, pools: &[(&str, usize)]) {
    for &(name, o) in pools {
        b.show("Status", name, b.read(o, 4));
        b.show("Status", &format!("Max {name}"), b.read(o + 4, 4));
    }
}

fn parse_er(d: &[u8]) -> Result<TreeDoc, String> {
    let base = find_er(d).ok_or(problem!(Missing, "no Elden Ring character in this slot"))?;
    let mut b = Builder::new(d);
    b.text("Character", "Name", &[base + 0x60], 0x22, 16);
    let class = d.get(base + 0x60 + 0x23).copied().unwrap_or(255) as usize;
    b.show("Character", "Starting class", ER_CLASSES.get(class).copied().unwrap_or("Unknown"));
    b.num("Character", "Level", &[base + 0x2C], 4, (1, 713), "Level");
    // Only shown: the slot also counts the finished playthroughs outside the flags, and the two
    // have to agree.
    if let Some(cycle) = er_inv::cycle(d, base) {
        b.show("Character", "New Game+ cycle", cycle);
    }
    b.num("Character", "Runes", &[base + 0x30], 4, CURRENCY, "Runes");
    b.show("Character", "Rune memory", b.read(base + 0x34, 4));
    // Shadow of the Erdtree blessing levels, one byte each (alfizari's Elden-Ring-Save-Editor, MIT):
    // Scadutree up to 20, Revered Spirit Ash up to 10. Left out when the bytes hold something else.
    for (key, off, max) in [("Scadutree Blessing", 0xC0, ER_SCADUTREE_MAX), ("Revered Spirit Ash Blessing", 0xC1, ER_REVERED_MAX)] {
        if b.read(base + off, 1) <= max as u64 {
            b.num("Character", key, &[base + off], 1, (0, max), "Blessing level");
        }
    }
    let attrs: Vec<usize> = ER_ATTRS.iter().enumerate().map(|(i, a)| b.num("Attributes", a, &[base + i * 4], 4, ATTR, "Attributes")).collect();
    pools(&mut b, &[("HP", base - 0x2C), ("FP", base - 0x20), ("Stamina", base - 0x10)]);
    b.inv = er_inv::build(d, base, b.fields.len(), &mut b.root, &mut b.editable).map(Inventory::EldenRing);
    use crate::i18n::{tr_any, tx};
    // Shown as one note, each sentence group in the player's language.
    let mut note = vec![];
    if b.inv.is_some() {
        note.push(tx("Items, Key items and Storage list your goods; weapons, armor, talismans and Ashes of War have lists of their own. Change an item or its quantity, or pick an item for one of the empty slots at the end to add it. A quantity stops at the most the game lets you carry or store."));
    }
    note.push(tx("Level is worked out from your attributes, and HP, FP and Stamina from those when the game loads. The load screen keeps showing the old level until you save in-game. Close the game before saving. Use Tools \u{203A} Open another file in this archive to pick another character slot."));
    let note = note.into_iter().map(tr_any).collect::<Vec<_>>().join(" ");
    Ok(b.finish(Game::EldenRing, Some(("Character", "Level", 79)), attrs, &note))
}

/// The Dark Souls screens' note, each part in the player's language.
fn souls_note(items: Option<&'static str>, worked_out: &'static str) -> String {
    use crate::i18n::{tr_any, tx};
    let end = tx("The load screen keeps showing the old level until you save in-game. Close the game before saving. Use Tools \u{203A} Open another file in this archive to pick another character slot.");
    items.into_iter().chain([worked_out, end]).map(tr_any).collect::<Vec<_>>().join(" ")
}

fn parse_ds3(d: &[u8]) -> Result<TreeDoc, String> {
    let base = find_ds3(d).ok_or(problem!(Missing, "no Dark Souls III character in this slot"))?;
    let mut b = Builder::new(d);
    b.text("Character", "Name", &[base + 0x44], 0x20, 16);
    if let Some(class) = DS3_CLASSES.get(b.read(base + 0x6A, 1) as usize) {
        b.show("Character", "Starting class", *class);
    }
    b.num("Character", "Soul level", &[base + 0x2C], 4, (1, 802), "Soul level");
    b.num("Character", "Souls", &[base + 0x30], 4, CURRENCY, "Souls");
    b.show("Character", "Soul memory", b.read(base + 0x34, 4));
    let attrs: Vec<usize> = DS3_ATTRS.iter().map(|(a, o)| b.num("Attributes", a, &[base + o], 4, ATTR, "Attributes")).collect();
    b.bar("HP", "Vigor", base - 0x2C, souls_stats::ds3_hp);
    b.bar("FP", "Attunement", base - 0x20, souls_stats::ds3_fp);
    b.bar("Stamina", "Endurance", base - 0x10, souls_stats::ds3_stamina);
    b.inv = ds3_inv::build(d, base, b.fields.len(), &mut b.root, &mut b.editable).map(Inventory::DarkSouls3);
    use crate::i18n::tx;
    let items = tx("Items, Key items, Storage, Weapons, Armor and Rings list what you have: change an item or its quantity, a weapon's level and infusion, or pick something for one of the empty slots at the end to add it.");
    let note = souls_note(b.inv.is_some().then_some(items), tx("Soul level, HP, FP and Stamina are worked out from your attributes."));
    Ok(b.finish(Game::DarkSouls3, Some(("Character", "Soul level", 89)), attrs, &note))
}

fn parse_ds2(d: &[u8]) -> Result<TreeDoc, String> {
    use crate::i18n::tx;
    if !is_ds2(d) {
        return Err(problem!(Missing, "no Dark Souls II character in this slot").into());
    }
    let mut b = Builder::new(d);
    b.text("Character", "Name", &[0x3C4], 64, 14);
    if let Some(&(_, class)) = DS2_CLASSES.iter().find(|c| c.0 as u64 == b.read(0x404, 4)) {
        b.show("Character", "Starting class", class);
    }
    b.num("Character", "Soul level", &[0x3C], 4, (1, 838), "Soul level");
    b.num("Character", "Souls", &[0x40], 4, CURRENCY, "Souls");
    b.show("Character", "Soul memory", b.read(0x44, 4));
    // The first playthrough is stored as 1.
    let cycle = b.read(DS2_CYCLE, 4);
    if (1..=8).contains(&cycle) {
        let leaf = b.num("Character", "New Game+ cycle", &[DS2_CYCLE], 4, (0, 7), "New Game+ cycle");
        b.fields[leaf].plus = 1;
        b.show("Character", "New Game+ cycle", cycle - 1);
    }
    let attrs: Vec<usize> = DS2_ATTRS.iter().map(|(a, o)| b.num("Attributes", a, &[*o], 2, ATTR, "Attributes")).collect();
    b.show("Status", "HP", b.read(0x4C, 4));
    b.inv = ds2_inv::build(d, b.fields.len(), &mut b.root, &mut b.editable).map(Inventory::DarkSouls2);
    let items = tx("Items, Item box, Weapons, Armor, Rings and Key items list what you have: change an item or its quantity, a weapon's or armor's level, a weapon's infusion, or pick something for one of the empty slots at the end to add it.");
    let note = souls_note(b.inv.is_some().then_some(items), tx("Soul level is worked out from your attributes."));
    Ok(b.finish(Game::DarkSouls2, Some(("Character", "Soul level", 53)), attrs, &note))
}

/// Dark Souls: how much was offered to each covenant (one byte each).
const DS1_OFFERINGS: usize = 0x13D;

fn parse_ds1(d: &[u8]) -> Result<TreeDoc, String> {
    use crate::i18n::tx;
    let class = ds1_class(d).ok_or(problem!(Missing, "no Dark Souls character in this slot"))?;
    let mut b = Builder::new(d);
    // Remastered keeps the name twice; what follows it is left as it is.
    let twice = name_at(d, 0xF8) == name_at(d, 0x17C);
    b.text("Character", "Name", if twice { &[0xF8, 0x17C] } else { &[0xF8] }, 28, 13);
    b.show("Character", "Starting class", DS1_CLASSES[class]);
    b.num("Character", "Soul level", &[0xE0], 2, (1, 713), "Soul level");
    b.num("Character", "Souls", &[0xE4], 4, CURRENCY, "Souls");
    b.num("Character", "Humanity", &[0xD4], 1, (0, 99), "Humanity");
    let attrs: Vec<usize> = DS1_ATTRS.iter().map(|(a, o)| b.num("Attributes", a, &[*o], 1, ATTR, "Attributes")).collect();
    b.bar("HP", "Vitality", 0x64, souls_stats::ds1_hp);
    b.bar("Stamina", "Endurance", 0x80, souls_stats::ds1_stamina);
    for (i, name) in ds1_more::COVENANTS[3..].iter().enumerate() {
        b.num("Covenants", name, &[DS1_OFFERINGS + i], 1, (0, 99), "Offerings");
    }
    let ptde = d.starts_with(b"PTDE");
    b.inv = ds1_inv::build(d, ptde, b.fields.len(), &mut b.root, &mut b.editable).map(Inventory::DarkSouls1);
    let items = tx("Items, Key items, Weapons, Armor and Rings list what you have: change an item or its quantity, a weapon's or armor's level, a weapon's infusion, or pick something for one of the empty slots at the end to add it.");
    let note = souls_note(b.inv.is_some().then_some(items), tx("Soul level, HP and Stamina are worked out from your attributes."));
    Ok(b.finish(Game::DarkSouls1, Some(("Character", "Soul level", DS1_LEVEL_MINUS[class] as u64)), attrs, &note))
}

fn parse_sekiro(d: &[u8]) -> Result<TreeDoc, String> {
    let o = find_sekiro(d).ok_or(problem!(Missing, "no Sekiro character in this slot"))?;
    let mut b = Builder::new(d);
    b.num("Character", "Sen", &[o + 0x64], 4, CURRENCY, "Sen");
    // One byte 0x538 before the health values (alfizari's Sekiro-Save-Editor).
    if let Some(ng) = o.checked_sub(SEKIRO_NG_BEFORE_HP).filter(|&n| d[n] <= 7) {
        b.num("Character", "New Game+ cycle", &[ng], 1, (0, 7), "New Game+ cycle");
    }
    b.num("Character", "Attack Power", &[o + 0x30], 4, (1, 99), "Attack Power");
    // How many Spirit Emblems can be carried; those carried are an item (Items, Spirit Emblem).
    b.num("Character", "Spirit Emblem capacity", &[o + 0x12E], 1, (0, 99), "Spirit Emblem capacity");
    // Vitality and posture are stored three times (current, maximum, base); edit all together.
    // `find_sekiro` knows the character by them, so they stay within what it looks for.
    b.num("Status", "Vitality", &[o, o + 4, o + 8], 4, (100, 20_000), "Vitality");
    b.num("Status", "Posture", &[o + 0x1C, o + 0x20, o + 0x24], 4, (50, 5_000), "Posture");
    // Skills: experience toward the next skill point (the game hands out a point once it's
    // full), how many points have been earned and all experience ever gained. Points to
    // spend are an item (Items, Skill Point).
    b.num("Skills", "Skill experience", &[o + 0x148], 4, (0, 999_999_999), "Skill experience");
    b.show("Skills", "Skill points earned", b.read(o + 0x13C, 4));
    b.show("Skills", "Total experience", b.read(o + 0x140, 4));
    b.inv = sekiro_inv::build(d, b.fields.len(), &mut b.root, &mut b.editable).map(Inventory::Sekiro);
    let items = if b.inv.is_some() {
        "Items, Key items and Storage list what you have: change an item or its quantity, or pick an item for an empty slot to add it. \
         The game caps what you carry at each item's limit and keeps the rest in Storage. \
         Key items belong in Key items. "
    } else {
        ""
    };
    let note = format!(
        "{items}Vitality and Posture are the bars' sizes (Prayer Beads and Gourd Seeds raise them in the game). \
         Close the game before saving. Use Tools \u{203A} Open another file in this archive to pick another save slot."
    );
    Ok(b.finish(Game::Sekiro, None, vec![], &note))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put32(d: &mut [u8], o: usize, v: u32) {
        d[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn put_name(d: &mut [u8], o: usize, name: &str) {
        for (i, u) in name.encode_utf16().enumerate() {
            d[o + i * 2..o + i * 2 + 2].copy_from_slice(&u.to_le_bytes());
        }
    }

    #[test]
    fn elden_ring_name_edits() {
        let mut d = vec![0u8; ER_SLOT];
        let base = 0xAFC5;
        for i in 0..8 {
            put32(&mut d, base + i * 4, 10);
        }
        put32(&mut d, base + 0x2C, 1);
        put_name(&mut d, base + 0x60, "Tarnished");
        d[base + 0x60 + 0x23] = 9;
        let mut doc = parse(&d).unwrap();
        assert!(doc.view.pointer("/Character/New Game+ cycle").is_none(), "no event flags in this slot");
        doc.set("/Character/Name", Value::from("Maiden \u{00C9}lise")).unwrap();
        assert!(doc.set("/Character/Name", Value::from("")).is_err());
        assert!(doc.set("/Character/Name", Value::from("A name that is far too long")).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[base + 0x60 + 0x23], 9, "the class byte after the name is untouched");
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Character/Name").unwrap(), "Maiden \u{00C9}lise");
        assert_eq!(back.view, doc.view);
    }

    #[test]
    fn elden_ring_unaligned_block() {
        let mut d = vec![0u8; ER_SLOT];
        let base = 0xAFC5; // as in a sample save: not 4-byte aligned
        for i in 0..8 {
            put32(&mut d, base + i * 4, 10);
        }
        put32(&mut d, base + 0x2C, 1);
        put32(&mut d, base + 0x30, 500);
        put32(&mut d, base - 0x28, 400);
        put_name(&mut d, base + 0x60, "Tarnished");
        d[base + 0x60 + 0x23] = 9;
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, "Elden Ring character");
        assert_eq!(doc.view.pointer("/Character/Name").unwrap(), "Tarnished");
        assert_eq!(doc.view.pointer("/Character/Starting class").unwrap(), "Wretch");
        assert_eq!(doc.view.pointer("/Status/Max HP").unwrap(), 400);
        assert!(doc.set("/Character/Level", Value::from(50)).is_err());
        doc.set("/Attributes/Vigor", Value::from(40)).unwrap();
        assert_eq!(doc.view.pointer("/Character/Level").unwrap(), 31);
        doc.set("/Character/Runes", Value::from(1_000_000)).unwrap();
        assert!(doc.set("/Attributes/Mind", Value::from(100)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(le32_or_0(&out, base + 0x2C), 31);
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn elden_ring_items() {
        use super::er_inv::tests::{add, blank, quick, storage_at};
        let mut d = vec![0u8; ER_SLOT];
        let base = 0xAFC5;
        for i in 0..8 {
            put32(&mut d, base + i * 4, 10);
        }
        put32(&mut d, base + 0x2C, 1);
        put_name(&mut d, base + 0x60, "Tarnished");
        blank(&mut d, base, 3);
        add(&mut d, base, 0, 0, 10100, 10); // Smithing Stone [1]
        add(&mut d, base, 0, 1, 2900, 5); // Golden Rune [1], in a quick slot
        quick(&mut d, base, 2900);
        add(&mut d, base, 1, 0, 8000, 2); // Stonesword Key
        add(&mut d, base, 2, 0, 10100, 400);
        let mut doc = parse(&d).unwrap();
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
        assert_eq!(v(&doc, "/Items/Slot 1/Item"), "Smithing Stone [1]");
        assert_eq!(v(&doc, "/Key items/Slot 1/Item"), "Stonesword Key");
        assert_eq!(v(&doc, "/Storage/Slot 1/Quantity"), 400);
        assert!(v(&doc, "/Items/Slot 3").is_null(), "only the empty slots at the end are offered");
        // Each item has its own limit, and only goes in a list the game keeps it in.
        assert!(doc.set("/Storage/Slot 1889/Item", Value::from("Rune Arc")).is_ok());
        assert!(doc.set("/Storage/Slot 1889/Quantity", Value::from(601)).is_err());
        doc.set("/Storage/Slot 1889/Quantity", Value::from(600)).unwrap();
        doc.set("/Storage/Slot 1889/Item", Value::from(sekiro_inv::EMPTY)).unwrap();
        assert!(doc.set("/Items/Slot 2625/Item", Value::from("Stonesword Key")).is_err(), "a key item");
        assert!(doc.set("/Key items/Slot 369/Item", Value::from("Smithing Stone [1]")).is_err(), "not a key item");
        // Throwing pots take up a Cracked Pot each.
        assert!(doc.set("/Items/Slot 2625/Item", Value::from("Fire Pot")).is_err(), "no Cracked Pot");
        doc.set("/Key items/Slot 369/Item", Value::from("Cracked Pot")).unwrap();
        doc.set("/Key items/Slot 369/Quantity", Value::from(3)).unwrap();
        doc.set("/Items/Slot 2625/Item", Value::from("Fire Pot")).unwrap();
        assert!(doc.set("/Items/Slot 2625/Quantity", Value::from(4)).is_err());
        for p in ["/Items/Slot 2625/Item", "/Key items/Slot 369/Item"] {
            doc.set(p, Value::from(sekiro_inv::EMPTY)).unwrap();
        }
        assert_eq!(v(&doc, "/Items/Slot 2625/Item"), sekiro_inv::EMPTY);

        assert!(doc.set("/Key items/Slot 1/Item", Value::from(sekiro_inv::EMPTY)).is_err(), "key items stay");
        assert!(doc.set("/Items/Slot 2/Item", Value::from("Smithing Stone [2]")).is_err(), "in a quick slot");
        assert!(doc.set("/Items/Slot 1/Quantity", Value::from(1000)).is_err());
        doc.set("/Items/Slot 2/Quantity", Value::from(20)).unwrap();
        doc.set("/Storage/Slot 1/Quantity", Value::from(999)).unwrap();

        // The "Max upgrade materials" button.
        let root = doc.view.clone();
        let mut cx = crate::game_ui::GameCtx { root: &root, baseline: &root, tree: Some(&doc), edits: vec![], archive: None, open_entry: None };
        crate::game_ui::give_materials(crate::game_ui::Game::EldenRing, &mut cx);
        let edits = cx.edits;
        for (p, val) in edits {
            doc.set(&p, val).unwrap();
        }
        assert_eq!(v(&doc, "/Items/Slot 1/Quantity"), 999);
        assert_eq!(v(&doc, "/Items/Slot 2625/Item"), "Smithing Stone [2]");
        assert_eq!(v(&doc, "/Items/Slot 2662/Item"), "Great Ghost Glovewort");

        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert!(doc.reshaped() && doc.agrees_with(&back));
        assert_eq!(v(&back, "/Items/Slot 3/Item"), "Smithing Stone [2]", "new items follow the last one");
        assert_eq!(v(&back, "/Items/Slot 40/Item"), "Great Ghost Glovewort");
        let inv = base + 0x370;
        assert_eq!(le32_or_0(&out, inv), 2 + 38, "carried count");
        let e = inv + 4 + 2 * 12;
        assert_eq!([le32_or_0(&out, e), le32_or_0(&out, e + 4), le32_or_0(&out, e + 8)], [0xB000_0000 | 10101, 999, 100]);
        let next = inv + 4 + 0xA80 * 12 + 4 + 0x180 * 12;
        assert_eq!([le32_or_0(&out, next), le32_or_0(&out, next + 4)], [0x180 + 39, 100 + 38], "the last slot used, and the order after the last item's");
        let st = storage_at(&out, base).unwrap();
        assert_eq!(le32_or_0(&out, st), 1);
        assert_eq!(le32_or_0(&out, st + 8), 999);
    }

    #[test]
    fn elden_ring_flags_found_when_storage_count_is_off() {
        use crate::fmt::er_inv::tests::{blank, mark_end, storage_at, with_table};
        let mut d = vec![0u8; ER_SLOT];
        let base = with_table(&mut d, &[(0x8080_0010, 1_000_000)]);
        for i in 0..8 {
            put32(&mut d, base + i * 4, 10);
        }
        put32(&mut d, base + 0x2C, 1);
        put_name(&mut d, base + 0x60, "Tarnished");
        blank(&mut d, base, 0);
        mark_end(&mut d, base);
        let with = |d: &[u8]| parse(d).unwrap().view;
        let ok = with(&d);
        assert!(ok.get("Storage").is_some() && ok.get("Sites of Grace").is_some());
        // Some saves count a couple more storage entries than are present.
        let at = storage_at(&d, base).unwrap();
        put32(&mut d, at, 2);
        assert_eq!(with(&d), ok);
        put32(&mut d, at, 200);
        let off = with(&d);
        assert!(off.get("Storage").is_none(), "an unchecked storage list isn't shown");
        assert_eq!(off.get("Sites of Grace"), ok.get("Sites of Grace"), "the flags are still read");
    }

    #[test]
    fn elden_ring_cycle_from_the_flags() {
        use crate::fmt::er_inv::tests::{blank, flags_at, mark_end, with_table};
        let mut d = vec![0u8; ER_SLOT];
        let base = with_table(&mut d, &[(0x8080_0010, 1_000_000)]);
        for i in 0..8 {
            put32(&mut d, base + i * 4, 10);
        }
        put32(&mut d, base + 0x2C, 1);
        put_name(&mut d, base + 0x60, "Tarnished");
        blank(&mut d, base, 0);
        mark_end(&mut d, base);
        let at = flags_at(&d, base).unwrap();
        // Flags 50 to 57: the last six bits of byte 6, then the first two of byte 7.
        for (bytes, cycle) in [([0x20, 0], Some(0)), ([0x10, 0], Some(1)), ([0x08, 0], Some(2)), ([0x01, 0], Some(5)), ([0, 0x80], Some(6)), ([0, 0x40], Some(7)), ([0, 0], None), ([0x30, 0], None)] {
            d[at + 6..at + 8].copy_from_slice(&bytes);
            let doc = parse(&d).unwrap();
            assert_eq!(doc.view.pointer("/Character/New Game+ cycle").and_then(Value::as_u64), cycle);
            assert!(!doc.editable.contains_key("/Character/New Game+ cycle"), "only shown");
        }
    }

    #[test]
    fn elden_ring_gestures_and_spells() {
        use crate::fmt::er_inv::tests::{add, blank, mark_end, spells_wheel_gestures, with_table};
        let mut d = vec![0u8; ER_SLOT];
        let base = with_table(&mut d, &[]);
        for i in 0..8 {
            put32(&mut d, base + i * 4, 10);
        }
        put32(&mut d, base + 0x2C, 1);
        put_name(&mut d, base + 0x60, "Tarnished");
        blank(&mut d, base, 0);
        add(&mut d, base, 0, 0, 4000, 1); // Glintstone Pebble
        add(&mut d, base, 0, 1, 4070, 1); // Glintstone Arc
        add(&mut d, base, 0, 2, 6000, 1); // Catch Flame
        add(&mut d, base, 1, 0, 10030, 1); // one Memory Stone: three slots
        mark_end(&mut d, base);
        let (spells, wheel, gestures) = spells_wheel_gestures(&d, base);
        let gestures = gestures.unwrap();
        // Slot 1 holds Glintstone Pebble; the rest are empty, as the game writes them.
        for i in 0..14 {
            let (id, second) = if i == 0 { (4000, u32::MAX) } else { (u32::MAX, 0) };
            put32(&mut d, spells + i * 8, id);
            put32(&mut d, spells + i * 8 + 4, second);
        }
        // Bow and Wave unlocked, Polite Bow locked, an unused gesture, then padding; Wave on the wheel.
        for (i, v) in [1u32, 2, 15, 220].into_iter().chain(std::iter::repeat(0xFFFF_FFFE).take(60)).enumerate() {
            put32(&mut d, gestures + i * 4, v);
        }
        for i in 0..6 {
            put32(&mut d, wheel + i * 4, if i == 0 { 14 } else { 0xFFFF_FFFE });
        }
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d, "unchanged, it saves byte for byte");
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
        assert_eq!(v(&doc, "/Gestures"), serde_json::json!({"Bow": true, "Polite Bow": false, "Wave": true}), "unused gestures aren't listed");
        assert_eq!(v(&doc, "/Memorised spells"), serde_json::json!({"Slot 1": "[Sorcery] Glintstone Pebble", "Slot 2": "(empty)", "Slot 3": "(empty)"}));
        assert!(doc.set("/Gestures/Wave", Value::Bool(false)).is_err(), "on the gesture wheel");
        doc.set("/Gestures/Bow", Value::Bool(false)).unwrap();
        doc.set("/Gestures/Polite Bow", Value::Bool(true)).unwrap();
        assert!(doc.set("/Memorised spells/Slot 2", Value::from("[Sorcery] Comet")).is_err(), "not carried");
        assert!(doc.set("/Memorised spells/Slot 2", Value::from("[Sorcery] Glintstone Pebble")).is_err(), "memorised already");
        assert!(!doc.choices("/Memorised spells/Slot 2").unwrap().contains(&"[Sorcery] Glintstone Pebble".to_string()), "already memorised");
        doc.set("/Memorised spells/Slot 2", Value::from("[Incantation] Catch Flame")).unwrap();
        doc.set("/Memorised spells/Slot 1", Value::from("(empty)")).unwrap();
        assert!(doc.set("/Items/Slot 3/Item", Value::from("(empty)")).is_err(), "a memorised spell stays in the items");
        assert!(doc.set("/Items/Slot 3/Item", Value::from("Smithing Stone [1]")).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view, "saving reads back exactly what's on screen");
        assert_eq!([le32_or_0(&out, gestures), le32_or_0(&out, gestures + 4), le32_or_0(&out, gestures + 8)], [0, 3, 15]);
        assert_eq!([le32_or_0(&out, spells), le32_or_0(&out, spells + 4)], [u32::MAX, 0]);
        assert_eq!([le32_or_0(&out, spells + 8), le32_or_0(&out, spells + 12)], [6000, u32::MAX]);
        let changed = (0..d.len()).filter(|&i| d[i] != out[i]).count();
        assert_eq!(changed, 2 + 16, "only the gesture and spell bytes change");
    }

    #[test]
    fn elden_ring_weapons_and_armor() {
        use crate::fmt::er_equip::{ARMOR, TALISMANS, WEAPONS};
        use crate::fmt::er_inv::tests::{add_handle, blank, mark_end, wear, with_table};
        let mut d = vec![0u8; ER_SLOT];
        put32(&mut d, 0, 100); // a slot from patch 1.0x
        // Heavy Dagger +5, and a Longsword that's worn.
        let base = with_table(&mut d, &[(0x8080_0010, 1_000_000 + 100 + 5), (0x8080_0011, 2_000_000)]);
        for i in 0..8 {
            put32(&mut d, base + i * 4, 10);
        }
        put32(&mut d, base + 0x2C, 1);
        put_name(&mut d, base + 0x60, "Tarnished");
        blank(&mut d, base, 0);
        add_handle(&mut d, base, 0, 0, 0x8080_0010, 1);
        add_handle(&mut d, base, 0, 1, 0x8080_0011, 1);
        wear(&mut d, base, 0x8080_0011);
        mark_end(&mut d, base);
        let mut doc = parse(&d).unwrap();
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
        assert_eq!(v(&doc, "/Weapons/Slot 1/Item"), "Dagger");
        assert_eq!(v(&doc, "/Weapons/Slot 1/Level"), 5);
        assert_eq!(v(&doc, "/Weapons/Slot 1/Affinity"), "Heavy");
        assert_eq!(v(&doc, "/Weapons/Slot 2/Item"), "Longsword");

        doc.set("/Weapons/Slot 1/Level", Value::from(25)).unwrap();
        doc.set("/Weapons/Slot 1/Affinity", Value::from("Keen")).unwrap();
        assert!(doc.set("/Weapons/Slot 1/Level", Value::from(26)).is_err());
        assert!(doc.set("/Weapons/Slot 2/Item", Value::from("Dagger")).is_err(), "worn");

        // Adding: a weapon that can take affinities, armor and a talisman.
        let (&(_, sword, _, _), somber) = (
            WEAPONS.iter().find(|w| w.2 == Some(25) && w.3 != 0).unwrap(),
            WEAPONS.iter().find(|w| w.2 == Some(10) && w.3 == 0).unwrap(),
        );
        doc.set("/Weapons/Slot 2593/Item", Value::from(sword)).unwrap();
        assert_eq!(v(&doc, "/Weapons/Slot 2593/Affinity"), "Standard");
        doc.set("/Weapons/Slot 2593/Level", Value::from(25)).unwrap();
        doc.set("/Weapons/Slot 2594/Item", Value::from(somber.1)).unwrap();
        doc.set("/Weapons/Slot 2594/Level", Value::from(25)).unwrap();
        assert_eq!(v(&doc, "/Weapons/Slot 2594/Level"), 10, "somber weapons stop at +10");
        assert_eq!(v(&doc, "/Weapons/Slot 2594/Affinity"), super::er_inv::NO_AFFINITY);
        doc.set("/Armor/Slot 2561/Item", Value::from(ARMOR[0].1)).unwrap();
        doc.set("/Talismans/Slot 2545/Item", Value::from(TALISMANS[0].1)).unwrap();

        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let back = parse(&out).unwrap();
        assert!(doc.agrees_with(&back));
        assert_eq!(v(&back, "/Talismans/Slot 3/Item"), TALISMANS[0].1);
        assert_eq!(v(&back, "/Armor/Slot 4/Item"), ARMOR[0].1);
        assert_eq!(v(&back, "/Weapons/Slot 5/Item"), sword);
        assert_eq!(v(&back, "/Weapons/Slot 5/Level"), 25);
        assert_eq!(v(&back, "/Weapons/Slot 6/Item"), somber.1);
        // The character data moved by the two new weapons and the armor (13 + 13 + 8 bytes).
        let moved = super::find_er(&out).unwrap();
        assert_eq!(moved, base + 34);
        assert_eq!(le32_or_0(&out, moved + 0x370), 2 + 4, "carried count");
        // New entries take the first free indexes, and each index has its place.
        assert_eq!([le32_or_0(&out, 0x20), le32_or_0(&out, 0x20 + 4)], [0x9080_0000, 0x1000_0000 | ARMOR[0].0]);
        assert_eq!([le32_or_0(&out, 0x20 + 16), le32_or_0(&out, 0x20 + 20)], [0x8080_0001, WEAPONS.iter().find(|w| w.1 == sword).unwrap().0 + 25]);
        assert_eq!(le32_or_0(&out, 0x20 + 37), 0x8080_0002);
        let dagger = 0x20 + 16 + 42 + 13 * 8;
        assert_eq!([le32_or_0(&out, dagger), le32_or_0(&out, dagger + 4)], [0x8080_0010, 1_000_000 + 200 + 25], "Keen Dagger +25");
        // Everything new was put on the list of items ever acquired, in order.
        let have = super::er_inv::tests::acquired(&out, moved);
        assert_eq!(have.len(), 5, "the dagger's new level and affinity too");
        assert!(have.windows(2).all(|w| w[0] < w[1]) && have.contains(&(1_000_000 + 200 + 25)) && have.contains(&(0x2000_0000 | TALISMANS[0].0)));

        // Removing what was added puts the item table back as it was.
        let mut doc2 = back;
        for p in ["/Talismans/Slot 3/Item", "/Armor/Slot 4/Item", "/Weapons/Slot 5/Item", "/Weapons/Slot 6/Item"] {
            doc2.set(p, Value::from(sekiro_inv::EMPTY)).unwrap();
        }
        let out2 = doc2.to_bytes().unwrap();
        assert!(doc2.agrees_with(&parse(&out2).unwrap()));
        assert_eq!(super::find_er(&out2), Some(base));
        assert_eq!(out2[0x20..0x20 + 16 * 8], d[0x20..0x20 + 16 * 8], "the free table entries are back");
        assert_eq!(le32_or_0(&out2, base + 0x370), 2);
    }

    /// Entries from the current patch: orders are doubled and the list of items ever acquired
    /// has short entries; arrows and refillable goods go on the refill list.
    #[test]
    fn elden_ring_current_patch_additions() {
        use crate::fmt::er_inv::tests::{acquired, add_handle, blank, mark_end, refills, with_table};
        let mut d = vec![0u8; ER_SLOT];
        put32(&mut d, 0, 250);
        let base = with_table(&mut d, &[(0x8080_0000, 2_000_000)]);
        for i in 0..8 {
            put32(&mut d, base + i * 4, 10);
        }
        put32(&mut d, base + 0x2C, 1);
        put_name(&mut d, base + 0x60, "Tarnished");
        blank(&mut d, base, 1);
        add_handle(&mut d, base, 0, 0, 0x8080_0000, 1);
        mark_end(&mut d, base);
        let mut doc = parse(&d).unwrap();
        doc.set("/Weapons/Slot 2593/Item", Value::from("Arrow")).unwrap();
        doc.set("/Weapons/Slot 2593/Quantity", Value::from(99)).unwrap();
        assert!(doc.set("/Weapons/Slot 2593/Quantity", Value::from(100)).is_err());
        doc.set("/Weapons/Slot 2594/Item", Value::from("Milady")).unwrap();
        assert!(doc.view.pointer("/Weapons/Slot 2594/Quantity").unwrap() == 1);
        doc.set("/Items/Slot 2625/Item", Value::from("Throwing Dagger")).unwrap();
        doc.set("/Ashes of War/Slot 2529/Item", Value::from(crate::fmt::er_equip::ASHES[0].1)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert!(doc.agrees_with(&parse(&out).unwrap()));
        let moved = super::find_er(&out).unwrap();
        assert_eq!(moved, base + 2 * 13);
        // The Ash of War comes first, though its index isn't.
        assert_eq!(le32_or_0(&out, 0x20) >> 28, 0xC);
        assert_eq!(le32_or_0(&out, 0x20 + 8), 0x8080_0000);
        let e = moved + 0x374;
        assert_eq!([0, 1, 2, 3, 4].map(|i| le32_or_0(&out, e + i * 12 + 8)), [50, 200, 202, 204, 206], "twice the order");
        assert_eq!(acquired(&out, moved).len(), 4);
        assert_eq!(refills(&out, moved), [(0, 0), (50_000_000, 1), (0x4000_0000 | 1700, 1)]);
    }

    /// Changing equipment, on a character last saved on an early patch.
    #[test]
    fn elden_ring_equipment() {
        use crate::fmt::er_equip::ARMOR;
        use crate::fmt::er_inv::tests::{add_handle, blank, equip, equipped, mark_end, with_table};
        let mut d = vec![0u8; ER_SLOT];
        put32(&mut d, 0, 70);
        const FIST: u32 = 110_000;
        const BODY: u32 = 0x1000_0000;
        // Bare hands and body, two weapons and a helmet.
        let helmet = ARMOR.iter().find(|a| (a.0 % 1000) / 100 == 0 && a.0 > 20_000).unwrap();
        let mut table = vec![(0x8080_0000, FIST), (0x8080_0001, 2_000_000), (0x8080_0002, 1_000_000)];
        table.extend((0..4).map(|i| (0x9080_0003 + i, BODY | (10_000 + i * 100))));
        table.push((0x9080_0007, BODY | helmet.0));
        let base = with_table(&mut d, &table);
        for i in 0..8 {
            put32(&mut d, base + i * 4, 10);
        }
        put32(&mut d, base + 0x2C, 1);
        put_name(&mut d, base + 0x60, "Tarnished");
        blank(&mut d, base, 0);
        for (slot, &(handle, _)) in table.iter().enumerate() {
            add_handle(&mut d, base, 0, slot, handle, 1);
        }
        for place in 0..6 {
            equip(&mut d, base, place, 0, FIST);
        }
        equip(&mut d, base, 1, 1, 2_000_000);
        for i in 0..4 {
            equip(&mut d, base, 12 + i, 3 + i, table[3 + i].1);
        }
        mark_end(&mut d, base);

        let mut doc = parse(&d).unwrap();
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
        assert_eq!(v(&doc, "/Equipment/Right hand 1"), "Longsword");
        assert_eq!(v(&doc, "/Equipment/Left hand 1"), sekiro_inv::EMPTY);
        assert_eq!(v(&doc, "/Equipment/Head"), sekiro_inv::EMPTY);
        assert!(!doc.view.pointer("/Armor").unwrap().to_string().contains("#10000"), "bare skin isn't listed");
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Equipment/Left hand 1", Value::from("Longsword")).is_err(), "in the other hand");
        assert!(doc.set("/Equipment/Head", Value::from("Dagger")).is_err());

        doc.set("/Equipment/Right hand 1", Value::from("Dagger")).unwrap();
        doc.set("/Equipment/Left hand 1", Value::from("Longsword")).unwrap();
        doc.set("/Equipment/Head", Value::from(helmet.1)).unwrap();
        let out = doc.to_bytes().unwrap();
        let mut back = parse(&out).unwrap();
        assert!(doc.agrees_with(&back));
        assert_eq!(super::find_er(&out), Some(base));
        assert_eq!(equipped(&out, base, 1), [0x180 + 2, 1_000_000, 0x8080_0002, 1_000_000]);
        assert_eq!(equipped(&out, base, 0), [0x180 + 1, 2_000_000, 0x8080_0001, 2_000_000]);
        assert_eq!(equipped(&out, base, 12), [0x180 + 7, helmet.0, 0x9080_0007, BODY | helmet.0]);

        // Raising only the level of an equipped weapon changes its equipment slot too.
        let mut doc = parse(&out).unwrap();
        doc.set("/Weapons/Slot 3/Level", Value::from(3)).unwrap();
        let raised = doc.to_bytes().unwrap();
        assert!(doc.reshaped() && doc.agrees_with(&parse(&raised).unwrap()));
        assert_eq!(equipped(&raised, base, 1), [0x180 + 2, 1_000_003, 0x8080_0002, 1_000_003]);
        assert_eq!(v(&parse(&raised).unwrap(), "/Equipment/Right hand 1"), "Dagger +3");

        // Taking everything off again puts the bare hands and the bare head back.
        back.set("/Equipment/Right hand 1", Value::from(sekiro_inv::EMPTY)).unwrap();
        back.set("/Equipment/Left hand 1", Value::from(sekiro_inv::EMPTY)).unwrap();
        back.set("/Equipment/Head", Value::from(sekiro_inv::EMPTY)).unwrap();
        let bare = back.to_bytes().unwrap();
        assert_eq!(equipped(&bare, base, 1), equipped(&d, base, 0));
        assert_eq!(equipped(&bare, base, 12), equipped(&d, base, 12));
    }

    /// Flasks, physick tears, the Great Rune, talisman pouches and fitting an Ash of War.
    #[test]
    fn elden_ring_flasks_tears_runes_and_ashes() {
        use crate::fmt::er_inv::tests::{add, add_handle, blank, mark_end, with_table};
        let mut d = vec![0u8; ER_SLOT];
        put32(&mut d, 0, 250);
        let base = with_table(&mut d, &[(0x8080_0000, 2_000_000)]);
        for i in 0..8 {
            put32(&mut d, base + i * 4, 10);
        }
        put32(&mut d, base + 0x2C, 1);
        put_name(&mut d, base + 0x60, "Tarnished");
        d[base + 0xC5] = 3;
        d[base + 0xC6] = 1;
        d[base + 0x8A] = 1;
        blank(&mut d, base, 1);
        add_handle(&mut d, base, 0, 0, 0x8080_0000, 1);
        for (slot, id, n) in [(1, 1001, 3), (2, 1051, 1), (3, 11000, 1), (4, 11001, 1)] {
            add(&mut d, base, 0, slot, id, n);
        }
        for (slot, id, n) in [(0, 10040, 1), (1, 10030, 2), (2, 191, 1)] {
            add(&mut d, base, 1, slot, id, n);
        }
        mark_end(&mut d, base);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d, "unchanged");
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
        assert_eq!([v(&doc, "/Flasks/Crimson Tears charges"), v(&doc, "/Flasks/Cerulean Tears charges"), v(&doc, "/Flasks/Flask level")], [3, 1, 0]);

        // Charges fill the flask, and both together stay within the game's 14.
        doc.set("/Flasks/Crimson Tears charges", Value::from(10)).unwrap();
        assert_eq!(v(&doc, "/Items/Slot 2/Quantity"), 10);
        assert!(doc.set("/Flasks/Cerulean Tears charges", Value::from(8)).is_err());
        doc.set("/Flasks/Crimson Tears charges", Value::from(6)).unwrap();
        doc.set("/Flasks/Cerulean Tears charges", Value::from(8)).unwrap();
        assert!(doc.set("/Flasks/Crimson Tears charges", Value::from(15)).is_err());
        // One level for both flasks.
        doc.set("/Flasks/Flask level", Value::from(12)).unwrap();
        assert!(doc.set("/Flasks/Flask level", Value::from(13)).is_err());
        assert_eq!([v(&doc, "/Items/Slot 2/Item"), v(&doc, "/Items/Slot 3/Item")], ["Flask of Crimson Tears +12", "Flask of Cerulean Tears +12"]);

        // A tear goes in one of the two slots, and has to be carried.
        let tears = doc.choices("/Flasks/Physick tear 1").unwrap();
        assert_eq!(tears.len(), 3);
        doc.set("/Flasks/Physick tear 1", Value::from(tears[1].clone())).unwrap();
        assert!(!doc.choices("/Flasks/Physick tear 2").unwrap().contains(&tears[1]));
        assert!(doc.set("/Flasks/Physick tear 2", Value::from(tears[1].clone())).is_err());
        doc.set("/Flasks/Physick tear 2", Value::from(tears[2].clone())).unwrap();

        let rune = doc.choices("/Great Rune/Equipped").unwrap()[1].clone();
        doc.set("/Great Rune/Equipped", Value::from(rune)).unwrap();

        doc.set("/Character/Talisman pouches", Value::from(3)).unwrap();
        assert!(doc.set("/Character/Talisman pouches", Value::from(4)).is_err());
        doc.set("/Key items/Slot 2/Quantity", Value::from(5)).unwrap();

        // An Ash of War picked in this same edit goes on a weapon that can have it, once.
        let ash = "Ash of War: Bloodhound's Step";
        let ash = doc.choices("/Ashes of War/Slot 2529/Item").unwrap().iter().find(|n| ash.ends_with(n.as_str())).unwrap().clone();
        assert_eq!(doc.choices("/Weapons/Slot 1/Ash of War").unwrap().len(), 1, "none to fit yet");
        doc.set("/Ashes of War/Slot 2529/Item", Value::from(ash.clone())).unwrap();
        doc.set("/Weapons/Slot 1/Ash of War", Value::from(ash.clone())).unwrap();
        doc.set("/Weapons/Slot 2593/Item", Value::from("Dagger")).unwrap();
        assert!(!doc.choices("/Weapons/Slot 2593/Ash of War").unwrap().contains(&ash), "already on another weapon");
        assert!(doc.set("/Weapons/Slot 2593/Ash of War", Value::from(ash.clone())).is_err());

        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert!(doc.agrees_with(&back));
        for p in ["/Flasks", "/Great Rune", "/Character/Talisman pouches", "/Weapons/Slot 1"] {
            assert_eq!(v(&back, p), v(&doc, p), "{p}");
        }
        assert_eq!([v(&back, "/Key items/Slot 1/Quantity"), v(&back, "/Key items/Slot 2/Quantity")], [3, 5]);
        let moved = super::find_er(&out).unwrap();
        assert_eq!([out[moved + 0xC5], out[moved + 0xC6], out[moved + 0x8A]], [6, 8, 3]);

        // What's in use can't be taken away.
        let mut doc = back;
        assert!(doc.set("/Key items/Slot 3/Item", Value::from(sekiro_inv::EMPTY)).is_err());
        assert!(doc.set("/Items/Slot 4/Item", Value::from(sekiro_inv::EMPTY)).is_err());
        assert!(doc.set("/Ashes of War/Slot 6/Item", Value::from(sekiro_inv::EMPTY)).is_err());
        assert!(doc.set("/Character/Talisman pouches", Value::from(2)).is_err());
        assert!(doc.set("/Key items/Slot 1/Quantity", Value::from(2)).is_err());
        // Putting single values back can't leave the flasks at two levels or a tear in both slots.
        doc.set("/Flasks/Flask level", Value::from(3)).unwrap();
        doc.set("/Items/Slot 3/Item", Value::from("Flask of Cerulean Tears +12")).unwrap();
        assert_eq!([v(&doc, "/Flasks/Flask level"), v(&doc, "/Items/Slot 2/Item")], [Value::from(12), "Flask of Crimson Tears +12".into()]);
        let (one, two) = (v(&doc, "/Flasks/Physick tear 1"), v(&doc, "/Flasks/Physick tear 2"));
        doc.set("/Flasks/Physick tear 1", Value::from(sekiro_inv::EMPTY)).unwrap();
        doc.set("/Flasks/Physick tear 2", one.clone()).unwrap();
        assert!(doc.set("/Flasks/Physick tear 1", one.clone()).is_err());
        doc.set("/Flasks/Physick tear 2", two).unwrap();
        // Nor a tear that isn't carried any more.
        doc.set("/Items/Slot 4/Item", Value::from("Rune Arc")).unwrap();
        doc.set("/Flasks/Physick tear 1", one.clone()).unwrap();
        assert!(doc.to_bytes().is_err());
        doc.set("/Flasks/Physick tear 1", Value::from(sekiro_inv::EMPTY)).unwrap();
        // An ash that doesn't fit the weapon put back comes off with it.
        doc.set("/Weapons/Slot 1/Item", Value::from("Longbow")).unwrap();
        assert_eq!(v(&doc, "/Weapons/Slot 1/Ash of War"), sekiro_inv::EMPTY);
        doc.set("/Ashes of War/Slot 2529/Item", Value::from("Mighty Shot")).unwrap();
        doc.set("/Weapons/Slot 1/Ash of War", Value::from("Mighty Shot")).unwrap();
        doc.set("/Weapons/Slot 1/Item", Value::from("Longsword")).unwrap();
        assert_eq!(v(&doc, "/Weapons/Slot 1/Ash of War"), sekiro_inv::EMPTY);
        doc.set("/Ashes of War/Slot 2529/Item", Value::from(sekiro_inv::EMPTY)).unwrap();
        assert!(doc.agrees_with(&parse(&doc.to_bytes().unwrap()).unwrap()));

        // Two of the same ash: taking the fitted one away leaves the other on the weapon.
        doc.set("/Weapons/Slot 1/Ash of War", Value::from(ash.clone())).unwrap();
        doc.set("/Ashes of War/Slot 2529/Item", Value::from(ash.clone())).unwrap();
        doc.set("/Ashes of War/Slot 6/Item", Value::from(sekiro_inv::EMPTY)).unwrap();
        let mut doc = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(v(&doc, "/Weapons/Slot 1/Ash of War"), ash.as_str());
        doc.set("/Weapons/Slot 1/Ash of War", Value::from(sekiro_inv::EMPTY)).unwrap();
        let slot = doc.view["Ashes of War"].as_object().unwrap().iter().find(|(_, v)| v["Item"] == ash.as_str()).unwrap().0.clone();
        doc.set(&format!("/Ashes of War/{slot}/Item"), Value::from(sekiro_inv::EMPTY)).unwrap();
        assert!(doc.agrees_with(&parse(&doc.to_bytes().unwrap()).unwrap()));
    }

    /// The last item taken away and another added in one save, and an entry left at none.
    #[test]
    fn elden_ring_swaps_and_empty_stacks() {
        use crate::fmt::er_inv::tests::{add, add_handle, blank, mark_end, with_table};
        let mut d = vec![0u8; ER_SLOT];
        let base = with_table(&mut d, &[(0x8080_0000, 2_000_000), (0x8080_0001, 1_000_000)]);
        for i in 0..8 {
            put32(&mut d, base + i * 4, 10);
        }
        put32(&mut d, base + 0x2C, 1);
        put_name(&mut d, base + 0x60, "Tarnished");
        blank(&mut d, base, 0);
        add_handle(&mut d, base, 0, 0, 0x8080_0000, 1);
        add(&mut d, base, 0, 1, 1700, 0);
        add_handle(&mut d, base, 0, 2, 0x8080_0001, 1);
        mark_end(&mut d, base);
        let mut doc = parse(&d).unwrap();
        doc.set("/Weapons/Slot 3/Item", Value::from(sekiro_inv::EMPTY)).unwrap();
        doc.set("/Weapons/Slot 2593/Item", Value::from("Uchigatana")).unwrap();
        doc.set("/Items/Slot 2/Quantity", Value::from(4)).unwrap();
        doc.set("/Items/Slot 2/Quantity", Value::from(0)).unwrap();
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert!(doc.agrees_with(&back));
        assert_eq!(back.view.pointer("/Weapons/Slot 4/Item").unwrap(), "Uchigatana");
        assert_eq!(back.view.pointer("/Items/Slot 2/Quantity").unwrap(), 0);
        assert_eq!(super::find_er(&out), Some(base));
    }

    #[test]
    fn dark_souls_3_ammunition_carried_and_stored_keeps_its_kind() {
        use crate::fmt::ds3_inv::tests::{add, with_table};
        let mut d = vec![0u8; DS3_SLOT];
        let base = with_table(&mut d, &[(0x8080_0000, 400_000), (0x8080_0001, 2_010_003)]);
        for (i, v) in [12u32, 10, 11, 13, 12, 9, 9, 7].iter().enumerate() {
            put32(&mut d, base + i * 4, *v);
        }
        put32(&mut d, base + 0x28, 15);
        put32(&mut d, base + 0x2C, 9);
        put_name(&mut d, base + 0x44, "Ash");
        for (o, v) in [(0x2C, 454), (0x28, 454), (0x24, 454)] {
            put32(&mut d, base - o, v);
        }
        // Standard Arrows in both places with one item table entry between them.
        add(&mut d, base, 0, 0, 0x8080_0000, 400_000, 50);
        add(&mut d, base, 0, 1, 0x8080_0001, 2_010_003, 1);
        add(&mut d, base, 1, 0, 0x8080_0000, 400_000, 200);
        let mut doc = parse(&d).unwrap();
        assert!(doc.set("/Weapons/Slot 1/Item", Value::from("Dagger")).is_err(), "the stored arrows would change too");
        assert!(doc.set("/Weapons/Storage 1/Item", Value::from("Dagger")).is_err());
        assert!(doc.set("/Weapons/Storage 1/Item", Value::from("Empty")).is_err(), "the carried arrows would go too");
        doc.set("/Weapons/Slot 1/Quantity", Value::from(60)).unwrap();
        doc.set("/Weapons/Slot 2/Item", Value::from("Dagger")).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/Weapons/Slot 1/Quantity"), Some(&Value::from(60)));
        assert_eq!(again.view.pointer("/Weapons/Storage 1/Quantity"), Some(&Value::from(200)));
        assert_eq!(again.view.pointer("/Weapons/Slot 2/Item"), Some(&Value::from("Dagger")));
    }

    #[test]
    fn dark_souls_3_items() {
        use crate::fmt::ds3_inv::tests::{add, wear, with_table, worn_ids};
        let mut d = vec![0u8; DS3_SLOT];
        // A Long Sword +3 in the item table, worn.
        let base = with_table(&mut d, &[(0x8080_0000, 2_010_003)]);
        for (i, v) in [12u32, 10, 11, 13, 12, 9, 9, 7].iter().enumerate() {
            put32(&mut d, base + i * 4, *v);
        }
        put32(&mut d, base + 0x28, 15);
        put32(&mut d, base + 0x2C, 9);
        put_name(&mut d, base + 0x44, "Ash");
        for (o, v) in [(0x2C, 454), (0x28, 454), (0x24, 454)] {
            put32(&mut d, base - o, v);
        }
        add(&mut d, base, 0, 0, 0x8080_0000, 2_010_003, 1);
        add(&mut d, base, 0, 1, 0xB000_03E8, 0x4000_03E8, 4); // Titanite Shard
        add(&mut d, base, 0, 2, 0xB000_0124, 0x4000_0124, 4); // Firebomb
        add(&mut d, base, 0, 3, 0xB013_D620, 0x4013_D620, 1); // Soul Arrow
        add(&mut d, base, 0, 4, 0xB000_0097, 0x4000_0097, 3); // Estus Flask
        add(&mut d, base, 0, 5, 0xB000_00BE, 0x4000_00BE, 1); // Ashen Estus Flask, empty
        add(&mut d, base, 2, 0, 0xB000_07D1, 0x4000_07D1, 1); // Lift Chamber Key
        wear(&mut d, base, 0);
        (d[base + 0xBE], d[base + 0xBF]) = (3, 1);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d, "unchanged, it saves byte for byte");
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
        assert_eq!(v(&doc, "/Weapons/Slot 1/Level"), 3);
        assert_eq!(v(&doc, "/Items/Slot 2/Item"), "Titanite Shard");
        assert_eq!(v(&doc, "/Key items/Slot 1/Item"), "Lift Chamber Key");
        assert!(doc.set("/Weapons/Slot 1/Item", Value::from("Dagger")).is_err(), "worn");
        doc.set("/Weapons/Slot 1/Level", Value::from(10)).unwrap();
        doc.set("/Items/Slot 2/Quantity", Value::from(99)).unwrap();
        assert!(doc.set("/Items/Slot 2/Quantity", Value::from(100)).is_err());
        doc.set("/Items/Slot 3/Quantity", Value::from(99)).unwrap();
        assert_eq!(v(&doc, "/Items/Slot 3/Quantity"), 20, "no more Firebombs than that");
        assert!(!doc.editable.contains_key("/Items/Slot 5/Item"), "the flask stays");
        assert!(doc.set("/Key items/Slot 1/Item", Value::from("Cell Key")).is_err(), "key items stay");
        // A new weapon in the reserved slots (0x780 - 64 - 32 = 1824).
        doc.set("/Weapons/Slot 1825/Item", Value::from("Dagger")).unwrap();
        doc.set("/Weapons/Slot 1825/Infusion", Value::from("Sharp")).unwrap();
        assert!(doc.set("/Weapons/Slot 1825/Level", Value::from(11)).is_err());
        doc.set("/Weapons/Slot 1825/Level", Value::from(10)).unwrap();
        doc.set("/Weapons/Slot 1826/Item", Value::from("Talisman")).unwrap();
        doc.set("/Weapons/Slot 1826/Level", Value::from(10)).unwrap();
        assert_eq!(v(&doc, "/Weapons/Slot 1826/Level"), 10, "no infusions, but plain titanite");
        // Attributes move the level and the bars.
        doc.set("/Attributes/Vigor", Value::from(27)).unwrap();
        assert_eq!((v(&doc, "/Status/Max HP"), v(&doc, "/Status/HP")), (Value::from(1000), Value::from(1000)));
        // Flasks and spells.
        assert!(doc.set("/Flasks/Estus Flask uses", Value::from(15)).is_err(), "the flasks share 15");
        doc.set("/Flasks/Ashen Estus Flask uses", Value::from(0)).unwrap();
        assert!(doc.set("/Flasks/Estus Flask uses", Value::from(0)).is_err(), "one use has to stay");
        doc.set("/Flasks/Ashen Estus Flask uses", Value::from(1)).unwrap();
        doc.set("/Flasks/Estus Flask uses", Value::from(14)).unwrap();
        doc.set("/Flasks/Flask level", Value::from(10)).unwrap();
        assert_eq!(v(&doc, "/Items/Slot 6/Item"), "Ashen Estus Flask +10");
        assert!(doc.set("/Attuned spells/Slot 1", Value::from("Soul Stream")).is_err(), "not carried");
        assert!(doc.set("/Attuned spells/Slot 2", Value::from("Soul Arrow")).is_err(), "one slot at Attunement 10");
        doc.set("/Attuned spells/Slot 1", Value::from("Soul Arrow")).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(&out[out.len() - 13..], &d[d.len() - 13..], "the slot's last bytes stay");
        let back = parse(&out).unwrap();
        assert_eq!(back.view, doc.view);
        assert_eq!(super::find_ds3(&out), Some(base + 104), "the item table grew by two weapons");
        let moved = base + 104;
        for (pair, off, len) in [(0x10, 0, 104), (0x18, 0, 104), (0x28, 104, 0), (0x30, 104, 0), (0x38, 104, 0), (0x58, 104, 0)] {
            assert_eq!([le32_or_0(&out, pair), le32_or_0(&out, pair + 4)], [le32_or_0(&d, pair) + off, le32_or_0(&d, pair + 4) + len], "section {pair:#x}");
        }
        let entry = |i: usize| (0..4).map(|k| le32_or_0(&out, moved + 0x2E8 + i * 16 + k * 4)).collect::<Vec<u32>>();
        assert_eq!(entry(1824)[..3], [0x8080_0001, 1_000_210, 1], "its handle is its place in the item table");
        assert_eq!(entry(1824)[3] & 0xFFF, 0x80 + 1824);
        assert_eq!([le32_or_0(&out, 0x70 + 60 + 8), le32_or_0(&out, 0x70 + 60 + 16)], [50, 1], "a Dagger's durability");
        assert_eq!(le32_or_0(&out, moved + 0x2E8 + 0x8808), 0x80 + 1825, "the highest index in use");
        assert_eq!(le32_or_0(&out, moved + 0x2E4), 6 + 2);
        for at in worn_ids(&out, moved) {
            assert_eq!(le32_or_0(&out, at), 2_010_010, "both copies of the worn weapon's id");
        }
        assert_eq!(out[moved + 0x6F], 10);
        assert_eq!([entry(4)[1], entry(5)[1]], [0x4000_00AB, 0x4000_00D2], "a filled and an empty flask");
        // Taking the weapons out again gives the table its old length.
        let mut doc = back;
        for i in [1825, 1826] {
            doc.set(&format!("/Weapons/Slot {i}/Item"), Value::from(sekiro_inv::EMPTY)).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_eq!(out[0x10..0x60], d[0x10..0x60], "the sections are where they were");
        assert_eq!(out[0x70 + 60..base - 0x34], d[0x70 + 60..base - 0x34]);
    }

    #[test]
    fn dark_souls_2_items() {
        let mut d = vec![0u8; 0x1B2C0];
        let n = d.len() as u32 - 4;
        put32(&mut d, 0, n);
        for (i, v) in [7u16, 6, 6, 5, 15, 11, 5, 5, 5].iter().enumerate() {
            d[0x24 + i * 2..0x26 + i * 2].copy_from_slice(&v.to_le_bytes());
        }
        put32(&mut d, 0x3C, 12);
        d[0x11E34..0x11E34 + 84].fill(0xFF);
        // Broadsword +2 (durability 60.0), worn; 3 Lifegems.
        let e = |d: &mut Vec<u8>, slot: usize, vals: [u32; 4]| {
            for (k, v) in vals.iter().enumerate() {
                put32(d, 0x1E30 + slot * 16 + k * 4, *v);
            }
        };
        e(&mut d, 0, [1_230_000, 0, 60f32.to_bits(), 2]);
        e(&mut d, 1, [60_010_000, 0, 3, 0]);
        d[0x11E34..0x11E36].copy_from_slice(&0u16.to_le_bytes());
        // Equipped arrows, whose quantity is kept twice, and a boxed item.
        e(&mut d, 2, [60_760_000, 0, 40, 0]);
        d[0x11E34 + 28..0x11E34 + 30].copy_from_slice(&2u16.to_le_bytes());
        d[0x260..0x262].copy_from_slice(&40u16.to_le_bytes());
        e(&mut d, 3, [60_010_000, 0x100, 20, 0]);
        // A dagger as another tool wrote it, with an id the game has no item for.
        e(&mut d, 4, [900_008_400, 0, 60f32.to_bits(), 0]);
        put32(&mut d, 0x404, 2);
        put32(&mut d, 0x408, 1);
        put_name(&mut d, 0x3C4, "Bearer");
        let mut doc = parse(&d).unwrap();
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
        assert_eq!(v(&doc, "/Weapons/Slot 1/Item"), "Broadsword");
        assert_eq!(v(&doc, "/Weapons/Slot 1/Level"), 2);
        assert_eq!(v(&doc, "/Items/Slot 2/Item"), "Lifegem");
        assert!(doc.set("/Weapons/Slot 1/Item", Value::from("Dagger")).is_err(), "worn");
        assert_eq!(v(&doc, "/Weapons/Slot 5/Item"), "Dagger (#900008400)");
        doc.set("/Weapons/Slot 5/Item", Value::from("Dagger")).unwrap();
        doc.set("/Weapons/Slot 1/Level", Value::from(9)).unwrap();
        assert!(doc.set("/Weapons/Slot 1/Level", Value::from(11)).is_err());
        doc.set("/Weapons/Slot 1/Infusion", Value::from("Raw")).unwrap();
        // A boss weapon stops at +5.
        doc.set("/Weapons/Slot 1953/Item", Value::from("Drakewing Ultra Greatsword")).unwrap();
        doc.set("/Weapons/Slot 1953/Level", Value::from(9)).unwrap();
        assert_eq!(v(&doc, "/Weapons/Slot 1953/Level"), 5);
        // A staff only takes some of the infusions.
        doc.set("/Weapons/Slot 1954/Item", Value::from("Witchtree Branch")).unwrap();
        assert_eq!(*doc.choices("/Weapons/Slot 1954/Infusion").unwrap(), ["Normal", "Magic", "Dark"]);
        doc.set("/Weapons/Slot 1954/Infusion", Value::from("Fire")).unwrap();
        assert_eq!(v(&doc, "/Weapons/Slot 1954/Infusion"), "Normal");
        doc.set("/Armor/Slot 1921/Item", Value::from("Knight Helm")).unwrap();
        doc.set("/Armor/Slot 1921/Level", Value::from(10)).unwrap();
        doc.set("/Items/Slot 3/Quantity", Value::from(999)).unwrap();
        doc.set("/Item box/Slot 2049/Item", Value::from("Titanite Slab")).unwrap();
        assert!(doc.set("/Item box/Slot 2050/Item", Value::from("Lifegem")).is_err(), "in the box already");
        doc.set("/Items/Slot 1985/Item", Value::from("Soul Arrow")).unwrap();
        assert_eq!(v(&doc, "/Items/Slot 1985/Quantity"), 30, "a spell's casts");
        doc.set("/Items/Slot 1985/Quantity", Value::from(99)).unwrap();
        assert_eq!(v(&doc, "/Items/Slot 1985/Quantity"), 40);
        doc.set("/Key items/Slot 252/Item", Value::from("Gesture: Joy")).unwrap();
        assert_eq!(v(&doc, "/Character/Starting class"), "Knight");
        assert_eq!(v(&doc, "/Character/New Game+ cycle"), 0);
        doc.set("/Character/New Game+ cycle", Value::from(7)).unwrap();
        doc.set("/Character/Name", Value::from("Fourteen chars")).unwrap();
        assert!(doc.set("/Character/Name", Value::from("Fifteen letters")).is_err());
        doc.set("/Rings/Slot 1905/Item", Value::from("Life Ring")).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let at = |slot: usize| (0..4).map(|k| le32_or_0(&out, 0x1E30 + slot * 16 + k * 4)).collect::<Vec<u32>>();
        assert_eq!(at(0), [1_230_000, 0, 60f32.to_bits(), 0x709]);
        assert_eq!(at(4)[0], 1_000_000);
        assert_eq!(at(1920), [21_050_100, 0, 80f32.to_bits(), 10], "with the game's own durability");
        assert_eq!(at(2048)[1..3], [0x100, 1]);
        assert_eq!(le16_or_0(&out, 0x260), 999, "both copies of the equipped arrows");
        assert_eq!(le32_or_0(&out, 0x408), 8);
        // Emptied again, the box entry is still offered.
        let mut doc = parse(&out).unwrap();
        doc.set("/Item box/Slot 2049/Item", Value::from("(empty)")).unwrap();
        doc.set("/Items/Slot 1985/Item", Value::from("(empty)")).unwrap();
        let back = doc.to_bytes().unwrap();
        assert_eq!(parse(&back).unwrap().view, doc.view);
    }

    #[test]
    fn dark_souls_1_character() {
        use crate::fmt::ds1_inv::tests::{add, blank, counts, equip};
        let mut d = vec![0u8; DS1_SLOT];
        blank(&mut d);
        // A Knight: Vit 14, Att 10, End 10, Str 11, Dex 11, Res 10, Int 9, Fth 11 → SL 5.
        for ((_, o), v) in DS1_ATTRS.iter().zip([14u8, 10, 10, 11, 11, 10, 9, 11]) {
            d[*o] = v;
        }
        d[0x11E] = 1;
        d[0xE0] = 5;
        put32(&mut d, 0xE4, 1000);
        put_name(&mut d, 0xF8, "Oscar");
        add(&mut d, 64, 0, 201_003, 1); // Longsword +3
        equip(&mut d, 64);
        add(&mut d, 65, 4, 1000, 7); // Titanite Shard
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, "Dark Souls character");
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
        assert_eq!(v(&doc, "/Character/Starting class"), "Knight");
        assert_eq!(v(&doc, "/Items/Slot 66/Item"), "Titanite Shard");
        doc.set("/Attributes/Strength", Value::from(20)).unwrap();
        assert_eq!(v(&doc, "/Character/Soul level"), 14);
        // Attributes that would take the level below 1 are refused when set, not at save.
        assert!(doc.set("/Attributes/Vitality", Value::from(1)).is_ok(), "level 1 is the floor");
        assert!(doc.set("/Attributes/Endurance", Value::from(1)).is_err());
        assert_eq!(v(&doc, "/Attributes/Endurance"), 10);
        doc.set("/Attributes/Vitality", Value::from(14)).unwrap();
        doc.set("/Items/Slot 66/Quantity", Value::from(99)).unwrap();
        assert!(doc.set("/Weapons/Slot 65/Level", Value::from(16)).is_err());
        doc.set("/Weapons/Slot 65/Level", Value::from(12)).unwrap();
        // An infusion goes up to a level of its own.
        doc.set("/Weapons/Slot 65/Infusion", Value::from("Lightning")).unwrap();
        assert_eq!(v(&doc, "/Weapons/Slot 65/Level"), 5);
        doc.set("/Weapons/Slot 65/Infusion", Value::from("Normal")).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_eq!(out[0xA8], 20);
        assert_eq!(le32_or_0(&out, 0x360 + 64 * 28 + 4), 201_005);
        assert_eq!(le32_or_0(&out, 0x304 + 4), 201_005, "the equipped copy follows");
        assert_eq!(out[0x169], 5, "the best weapon level reached");
        assert!(doc.set("/Weapons/Slot 65/Item", Value::from("Dagger")).is_err(), "equipped");
        assert!(doc.set("/Items/Slot 66/Item", Value::from("(empty)")).is_err(), "not one of the slots for new items");

        // Adding: a second Longsword (with the game's own menu place and durability), a ring,
        // armor and a material, in the slots kept for new items.
        let mut doc = parse(&out).unwrap();
        assert_eq!(counts(&out), (2, 0, 65));
        doc.set("/Weapons/Slot 1953/Item", Value::from("Longsword")).unwrap();
        doc.set("/Weapons/Slot 1953/Level", Value::from(4)).unwrap();
        assert_eq!(v(&doc, "/Weapons/Slot 1953/Infusion"), "Normal");
        doc.set("/Rings/Slot 1905/Item", Value::from("Havel's Ring")).unwrap();
        doc.set("/Armor/Slot 1921/Item", Value::from("Catarina Helm")).unwrap();
        doc.set("/Armor/Slot 1921/Level", Value::from(7)).unwrap();
        assert_eq!(v(&doc, "/Armor/Slot 1921/Level"), 5, "twinkling titanite armor stops at +5");
        doc.set("/Items/Slot 1985/Item", Value::from("Green Titanite Shard")).unwrap();
        doc.set("/Items/Slot 1985/Quantity", Value::from(12)).unwrap();
        assert!(!doc.choices("/Items/Slot 1986/Item").unwrap().contains(&"Titanite Shard".to_string()), "already carried");
        let added = doc.to_bytes().unwrap();
        assert_eq!(parse(&added).unwrap().view, doc.view, "saving reads back what's on screen");
        assert_eq!(counts(&added), (6, 0, 1984));
        let e = |d: &[u8], slot: usize| (0..7).map(|k| le32_or_0(d, 0x360 + slot * 28 + k * 4)).collect::<Vec<u32>>();
        assert_eq!(e(&added, 1952), vec![0, 201_004, 1, (11100 << 12) | 1952, 1, 200, 0]);
        assert_eq!([e(&added, 1984)[..3].to_vec(), vec![e(&added, 1984)[3] & 0xFFF, e(&added, 1984)[4]]].concat(), [4 << 28, 1020, 12, 1984, 1]);
        assert_eq!(e(&added, 1904)[..2], [2 << 28, 100]);

        // Removing what was added.
        let mut doc = parse(&added).unwrap();
        for p in ["/Weapons/Slot 1953/Item", "/Rings/Slot 1905/Item", "/Armor/Slot 1921/Item", "/Items/Slot 1985/Item"] {
            doc.set(p, Value::from("(empty)")).unwrap();
        }
        let removed = doc.to_bytes().unwrap();
        assert_eq!(parse(&removed).unwrap().view, doc.view);
        assert_eq!(counts(&removed).0, 2);
        assert_eq!(e(&removed, 1952)[4], 0, "unused again");
    }

    /// The flags of a Dark Souls slot follow a record that isn't at a fixed place.
    fn ds1_flags(d: &mut [u8]) -> usize {
        let at = 0x1F000;
        d[at..at + 10].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 1, 2, 3, 0, 0, 8]);
        at + 13
    }

    #[test]
    fn dark_souls_1_progress() {
        use crate::fmt::ds1_inv::tests::{add, blank, equip};
        let mut d = vec![0u8; DS1_SLOT];
        blank(&mut d);
        for ((_, o), v) in DS1_ATTRS.iter().zip([14u8, 10, 10, 11, 11, 10, 9, 11]) {
            d[*o] = v;
        }
        d[0x11E] = 1;
        d[0xE0] = 5;
        for (o, v) in [(0x64, 659), (0x68, 659), (0x6C, 659), (0x80, 91), (0x84, 91), (0x88, 91)] {
            put32(&mut d, o, v);
        }
        put_name(&mut d, 0xF8, "Oscar");
        put_name(&mut d, 0x17C, "Oscar");
        add(&mut d, 64, 4, 203, 1); // Estus Flask +1, filled
        equip(&mut d, 64);
        let flags = ds1_flags(&mut d);
        put32(&mut d, flags - 0xC13, 1);
        // Firelink Shrine, lit; the Undead Burg one, never lit.
        let fire = flags + 0x17000;
        for (i, (id, state)) in [(1_021_960, 10), (1_011_962, 0)].into_iter().enumerate() {
            put32(&mut d, fire + i * 16, 11);
            put32(&mut d, fire + i * 16 + 4, id);
            put32(&mut d, fire + i * 16 + 8, state);
        }
        d[fire + 14] = 1;
        // Quelaag is flag 9, the Taurus Demon 11010901.
        let (quelaag, taurus) = (flags + 2, flags + 0x500 + 2 * 0x500 + 900 / 32 * 4 + 3);
        d[quelaag] = 0x40 | 0x01;
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
        assert_eq!(v(&doc, "/Character/New Game+ cycle"), 1);
        assert_eq!(v(&doc, "/Flasks/Flask level"), 1);
        assert_eq!(v(&doc, "/Bosses defeated/Chaos Witch Quelaag"), true);
        assert_eq!(v(&doc, "/Bosses defeated/Taurus Demon"), false);
        assert_eq!(v(&doc, "/Bonfires kindled/Firelink Shrine"), 0);
        assert_eq!(v(&doc, "/Bonfires kindled/Undead Burg"), Value::Null, "only lit bonfires are listed");
        assert_eq!(v(&doc, "/Covenants/Covenant"), "None");
        assert!(doc.set("/Character/Name", Value::from("Fourteen chars")).is_err());
        doc.set("/Character/Name", Value::from("Solaire")).unwrap();
        doc.set("/Character/New Game+ cycle", Value::from(6)).unwrap();
        assert!(doc.set("/Character/New Game+ cycle", Value::from(7)).is_err());
        doc.set("/Flasks/Flask level", Value::from(3)).unwrap();
        assert_eq!(v(&doc, "/Items/Slot 65/Item"), "Estus Flask+3", "the item follows");
        assert!(!doc.editable.contains_key("/Items/Slot 65/Item"), "only through its level");
        doc.set("/Bonfires kindled/Firelink Shrine", Value::from(3)).unwrap();
        doc.set("/Bosses defeated/Chaos Witch Quelaag", Value::from(false)).unwrap();
        doc.set("/Bosses defeated/Taurus Demon", Value::from(true)).unwrap();
        doc.set("/Covenants/Covenant", Value::from("Warrior of Sunlight")).unwrap();
        doc.set("/Covenants/Warrior of Sunlight", Value::from(10)).unwrap();
        doc.set("/Attributes/Vitality", Value::from(30)).unwrap();
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view, doc.view);
        assert_eq!(out[0xF8..0x114], out[0x17C..0x198], "both copies of the name");
        assert_eq!(le32_or_0(&out, flags - 0xC13), 6);
        assert_eq!([le32_or_0(&out, 0x360 + 64 * 28 + 4), le32_or_0(&out, 0x304 + 4)], [207, 207]);
        assert_eq!([out[fire + 8], out[fire + 14]], [40, 4]);
        assert_eq!(out[quelaag], 0x01, "only the boss's own bit is cleared");
        assert_eq!(out[taurus], 0x04);
        assert_eq!([out[0x163], out[0x13D]], [3, 10]);
        assert_eq!([0x64, 0x68, 0x6C].map(|o| le32_or_0(&out, o)), [souls_stats::ds1_hp(30); 3]);
        // Two such records, or none: nothing that depends on the flags is offered.
        let mut twice = d.clone();
        twice[0x1E100..0x1E10A].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 1, 2, 3, 0, 0, 8]);
        assert_eq!(v(&parse(&twice).unwrap(), "/Bosses defeated"), Value::Null);
    }

    #[test]
    fn dark_souls_1_spells_and_warps() {
        use crate::fmt::ds1_inv::tests::{add, blank};
        let mut d = vec![0u8; DS1_SLOT];
        blank(&mut d);
        for ((_, o), v) in DS1_ATTRS.iter().zip([14u8, 14, 10, 11, 11, 10, 9, 11]) {
            d[*o] = v;
        }
        d[0x11E] = 1;
        d[0xE0] = 9;
        put_name(&mut d, 0xF8, "Oscar");
        for (i, id) in [4010, 5040, 5500, 3000, 4510].into_iter().enumerate() {
            add(&mut d, 64 + i, 4, id, 1);
        }
        let spells = 0xE364;
        for i in 0..12 {
            put32(&mut d, spells + i * 8, u32::MAX);
        }
        for (i, v) in [4010, 11, 5040, 6].into_iter().enumerate() {
            put32(&mut d, spells + i * 4, v);
        }
        put32(&mut d, spells + 96, 1);
        let flags = ds1_flags(&mut d);
        // Flags 200 (Firelink Shrine) and 205 (Sunlight Altar): fifth word's bits 8 and 13.
        d[flags + 26] = 0x80;
        let doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
        let slots = |d: &[u8]| (0..4).map(|i| le32_or_0(d, spells + i * 4)).collect::<Vec<u32>>();
        assert_eq!(v(&doc, "/Attuned spells/Slot 2"), "Miracle: Replenishment");
        assert_eq!([v(&doc, "/Bonfire warps/Firelink Shrine"), v(&doc, "/Bonfire warps/Undead Burg: Sunlight Altar")], [true, false]);

        let mut doc = parse(&d).unwrap();
        let pick = |doc: &mut TreeDoc, n: u8, s: &str| doc.set(&format!("/Attuned spells/Slot {n}"), Value::from(s));
        assert!(pick(&mut doc, 1, "Miracle: Heal").is_err(), "not carried");
        assert!(pick(&mut doc, 1, "Miracle: Replenishment").is_err(), "attuned already");
        assert!(pick(&mut doc, 1, "Pyromancy: Chaos Storm").is_err(), "fills two slots");
        assert!(!doc.choices("/Attuned spells/Slot 1").unwrap().contains(&"Pyromancy: Chaos Storm".to_string()));
        pick(&mut doc, 3, "Miracle: Lightning Spear").unwrap();
        assert!(pick(&mut doc, 4, "Sorcery: Soul Arrow").is_err(), "three slots at 14");
        let heal = doc.view.pointer("/Items").and_then(Value::as_object).unwrap().iter().find(|(_, r)| r["Item"] == "Miracle: Replenishment").unwrap().0;
        let heal = format!("/Items/{heal}/Item");
        assert!(doc.set(&heal, Value::from("(empty)")).is_err(), "attuned");
        // Taking the first one out moves the others up, with the uses they have left.
        pick(&mut doc, 1, "(empty)").unwrap();
        doc.set("/Bonfire warps/Undead Burg: Sunlight Altar", Value::from(true)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_eq!(slots(&out), [5040, 6, 5500, 0]);
        assert_eq!([le32_or_0(&out, spells + 16), le32_or_0(&out, spells + 96)], [u32::MAX, 1]);
        assert_eq!(out[flags + 26], 0x84);
        for _ in 0..2 {
            pick(&mut doc, 1, "(empty)").unwrap();
        }
        assert_eq!(le32_or_0(&doc.to_bytes().unwrap(), spells + 96), u32::MAX, "none selected");

        // An attuned spell has to stay among the items, and one that fills two slots locks the list.
        put32(&mut d, spells + 8, 4510);
        assert_eq!(v(&parse(&d).unwrap(), "/Attuned spells"), Value::Null);
    }

    #[test]
    fn prepare_to_die_items() {
        use crate::fmt::ds1_inv::tests::{add, blank};
        let mut d = vec![0u8; DS1_SLOT];
        blank(&mut d);
        add(&mut d, 64, 0, 201_003, 1);
        // The same list lies 0x88 bytes earlier, in a slot marked as this edition's.
        d.copy_within(0x298.., 0x298 - 0x88);
        for ((_, o), v) in DS1_ATTRS.iter().zip([14u8, 10, 10, 11, 11, 10, 9, 11]) {
            d[*o] = v;
        }
        d[0x11E] = 1;
        d[0xE0] = 5;
        put_name(&mut d, 0xF8, "Oscar");
        d[..8].copy_from_slice(b"PTDE\0\0\0\0");
        let mut doc = parse(&d).unwrap();
        doc.set("/Weapons/Slot 65/Level", Value::from(15)).unwrap();
        doc.set("/Rings/Slot 1905/Item", Value::from("Havel's Ring")).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_eq!(le32_or_0(&out, 0x360 - 0x88 + 64 * 28 + 4), 201_015);
        assert_eq!([le32_or_0(&out, 0x354 - 0x88), le32_or_0(&out, 0xE360 - 0x88)], [2, 1904]);
        assert_eq!(out[0x169], d[0x169], "Remastered only");

        // The file's slot is the marked one without its first 8 and last 4 bytes. The first
        // releases add more at the end, which stays as it was.
        for more in [0, 16, 376] {
            let file = [&d[8..d.len() - 4], &vec![7; more]].concat();
            let (padded, tail) = ptde_pad(&file).unwrap();
            assert_eq!(ptde_unpad(&padded, &tail).unwrap(), file);
        }
    }

    #[test]
    fn dark_souls_3_knight() {
        let mut d = vec![0u8; DS3_SLOT];
        let base = 0x115F4;
        // Knight: Vig 12, Att 10, End 11, Str 13, Dex 12, Int 9, Fth 9, Lck 7, Vit 15 → SL 9.
        for (i, v) in [12u32, 10, 11, 13, 12, 9, 9, 7].iter().enumerate() {
            put32(&mut d, base + i * 4, *v);
        }
        put32(&mut d, base + 0x28, 15);
        put32(&mut d, base + 0x2C, 9);
        put32(&mut d, base + 0x30, 60);
        put_name(&mut d, base + 0x44, "Ash");
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, "Dark Souls III character");
        assert_eq!(doc.view.pointer("/Attributes/Vitality").unwrap(), 15);
        doc.set("/Attributes/Luck", Value::from(17)).unwrap();
        assert_eq!(doc.view.pointer("/Character/Soul level").unwrap(), 19);
        doc.set("/Character/Souls", Value::from(123_456)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(le32_or_0(&out, base + 0x1C), 17);
        assert_eq!(le32_or_0(&out, base + 0x2C), 19);
        assert_eq!(le32_or_0(&out, base + 0x30), 123_456);
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn dark_souls_3_flags_name_and_cycle() {
        use crate::fmt::ds3_inv::tests::{cycle_at, flags_at, with_table};
        let mut d = vec![0u8; DS3_SLOT];
        let base = with_table(&mut d, &[]);
        for (i, v) in [12u32, 10, 11, 13, 12, 9, 9, 7].iter().enumerate() {
            put32(&mut d, base + i * 4, *v);
        }
        put32(&mut d, base + 0x28, 15);
        put32(&mut d, base + 0x2C, 9);
        put_name(&mut d, base + 0x44, "Ash");
        let (flags, cycle) = (flags_at(&d), cycle_at(&d));
        // Iudex Gundyr's byte (flags 14000800 to 807) holds other bits too.
        let gundyr = flags + 18 * 1280 + 100 + 3;
        d[gundyr] = 0xFF;
        // The High Wall's first bonfire, lit through its second flag.
        let wall = flags + 3 * 1280 + 2;
        d[wall] = 0x40;
        let mut doc = parse(&d).unwrap();
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
        assert_eq!(v(&doc, "/Character/New Game+ cycle"), 0);
        assert_eq!(v(&doc, "/Bosses defeated/Iudex Gundyr"), true);
        assert_eq!(v(&doc, "/Bosses defeated/Vordt of the Boreal Valley"), false);
        assert_eq!(v(&doc, "/Bonfires/High Wall of Lothric"), true);
        assert_eq!(v(&doc, "/Bonfires/High Wall of Lothric: Tower on the Wall"), false);
        assert_eq!(v(&doc, "/Gestures/Beckon"), false);
        doc.set("/Bosses defeated/Iudex Gundyr", Value::from(false)).unwrap();
        doc.set("/Bosses defeated/Vordt of the Boreal Valley", Value::from(true)).unwrap();
        doc.set("/Bonfires/High Wall of Lothric: Tower on the Wall", Value::from(true)).unwrap();
        doc.set("/Bonfires/High Wall of Lothric", Value::from(false)).unwrap();
        doc.set("/Gestures/Praise the Sun", Value::from(true)).unwrap();
        assert!(doc.set("/Bonfires/High Wall of Lothric", Value::from("yes")).is_err());
        doc.set("/Character/New Game+ cycle", Value::from(5)).unwrap();
        assert!(doc.set("/Character/New Game+ cycle", Value::from(8)).is_err());
        doc.set("/Character/Name", Value::from("Maiden \u{00C9}lise")).unwrap();
        assert!(doc.set("/Character/Name", Value::from("")).is_err());
        assert!(doc.set("/Character/Name", Value::from("12345678901234567")).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[gundyr], 0x1F, "only the boss's own bits are cleared");
        assert_eq!(out[flags + 3 * 1280 + 103], 0xC0);
        assert_eq!([out[wall], out[wall + 1]], [0, 0x04]);
        assert_eq!([out[cycle], out[flags + 5]], [5, 0x01], "the cycle and flag 55 instead of 50");
        let back = parse(&out).unwrap();
        assert_eq!(v(&back, "/Character/Name"), "Maiden \u{00C9}lise");
        assert_eq!(back.view, doc.view);
        // A cycle that isn't a number a game could hold is not trusted.
        d[cycle] = 200;
        assert_eq!(v(&parse(&d).unwrap(), "/Character/New Game+ cycle"), Value::Null);
    }

    #[test]
    fn sekiro_new_game_plus() {
        let mut d = sekiro_slot(0x8F70C);
        let o = find_sekiro(&d).unwrap();
        d[o - SEKIRO_NG_BEFORE_HP] = 3;
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Character/New Game+ cycle").unwrap(), 3);
        doc.set("/Character/New Game+ cycle", Value::from(7)).unwrap();
        assert!(doc.set("/Character/New Game+ cycle", Value::from(8)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[o - SEKIRO_NG_BEFORE_HP], 7);
        assert_eq!(parse(&out).unwrap().view, doc.view);
        d[o - SEKIRO_NG_BEFORE_HP] = 99;
        assert!(parse(&d).unwrap().view.pointer("/Character/New Game+ cycle").is_none());
    }

    #[test]
    fn dark_souls_2_stat_order() {
        let mut d = vec![0u8; 0x1B2C0];
        let n = d.len() as u32 - 4;
        put32(&mut d, 0, n);
        // Warrior: Vig 7, End 6, Vit 6, Att 5, Str 15, Dex 11, Int 5, Fth 5, Adp 5 → SL 12.
        for (i, v) in [7u16, 6, 6, 5, 15, 11, 5, 5, 5].iter().enumerate() {
            d[0x24 + i * 2..0x26 + i * 2].copy_from_slice(&v.to_le_bytes());
        }
        put32(&mut d, 0x3C, 12);
        put_name(&mut d, 0x3C4, "Bearer");
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, "Dark Souls II character");
        assert_eq!(doc.view.pointer("/Attributes/Strength").unwrap(), 15);
        doc.set("/Attributes/Adaptability", Value::from(25)).unwrap();
        assert_eq!(doc.view.pointer("/Character/Soul level").unwrap(), 32);
        let out = doc.to_bytes().unwrap();
        assert_eq!(le16_or_0(&out, 0x34), 25, "Adaptability is stored after Faith");
        assert_eq!(le32_or_0(&out, 0x3C), 32);
    }

    #[test]
    fn sekiro_needs_sen_within_the_limit() {
        // a 1 MB block from another game whose numbers happen to look like the bars
        let mut d = vec![0u8; SEKIRO_SLOT];
        d[..8].copy_from_slice(SEKIRO_HEAD);
        let o = 0x40000;
        for (k, v) in [100, 1024, 126].into_iter().enumerate() {
            put32(&mut d, o + k * 4, v);
        }
        for (k, v) in [73, 91, 73].into_iter().enumerate() {
            put32(&mut d, o + 0x1C + k * 4, v);
        }
        put32(&mut d, o + 0x30, 9);
        put32(&mut d, o + 0x64, 1_500_000_000);
        assert_eq!(detect(&d), None);
        put32(&mut d, o + 0x64, 850);
        assert_eq!(detect(&d), Some(Game::Sekiro));
        put32(&mut d, o + 0x13C, 50_000); // skill points earned: far past anything reachable
        assert_eq!(detect(&d), None);
    }

    #[test]
    fn another_games_save_is_not_sekiro() {
        // Shadow of Mordor: 1 MB, and somewhere in it numbers that pass for the bars.
        let mut d = vec![0u8; SEKIRO_SLOT];
        d[..4].copy_from_slice(b"SAVE");
        d[4] = 1;
        for (k, v) in [960u32, 960, 960].into_iter().enumerate() {
            put32(&mut d, 0x3446C + k * 4, v);
            put32(&mut d, 0x3446C + 0x1C + k * 4, 360);
        }
        put32(&mut d, 0x3446C + 0x30, 27);
        assert!(sekiro_bars(&d).is_some());
        assert_eq!(detect(&d), None);
        assert!(summary(&d).is_none());
        assert!(parse(&d).is_err());
    }

    #[test]
    fn sekiro_bars_change_together() {
        let mut d = vec![0u8; SEKIRO_SLOT];
        d[..8].copy_from_slice(SEKIRO_HEAD);
        let o = 0x3446C;
        for k in 0..3 {
            put32(&mut d, o + k * 4, 960);
            put32(&mut d, o + 0x1C + k * 4, 360);
        }
        put32(&mut d, o + 0x30, 27);
        put32(&mut d, o + 0x64, 850);
        d[o + 0x12E] = 19;
        put32(&mut d, o + 0x13C, 115); // skill points earned
        put32(&mut d, o + 0x148, 46_244); // skill experience
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, "Sekiro character");
        assert_eq!(doc.view.pointer("/Skills/Skill points earned").unwrap(), 115);
        doc.set("/Skills/Skill experience", Value::from(90_000)).unwrap();
        assert_eq!(doc.view.pointer("/Character/Spirit Emblem capacity").unwrap(), 19);
        assert!(doc.view.pointer("/Items").is_none(), "no item tables in this buffer");
        doc.set("/Status/Vitality", Value::from(1200)).unwrap();
        doc.set("/Character/Sen", Value::from(9999)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!([le32_or_0(&out, o), le32_or_0(&out, o + 4), le32_or_0(&out, o + 8)], [1200; 3]);
        assert_eq!(le32_or_0(&out, o + 0x64), 9999);
        assert_eq!(out[o + 0x12E], 19);
        assert_eq!(le32_or_0(&out, o + 0x148), 90_000);
        assert_eq!(le32_or_0(&out, o + 0x13C), 115);
    }

    fn sekiro_slot(t: usize) -> Vec<u8> {
        use super::sekiro_inv::tests::{add, blank, quick};
        let mut d = blank(SEKIRO_SLOT, t);
        let o = 0x3446C;
        for k in 0..3 {
            put32(&mut d, o + k * 4, 960);
            put32(&mut d, o + 0x1C + k * 4, 360);
        }
        put32(&mut d, o + 0x30, 27);
        add(&mut d, t, 0, 0, 1000, 17); // Spirit Emblem
        add(&mut d, t, 0, 1, 3000, 4); // Healing Gourd, in a quick-item slot
        quick(&mut d, t, 3000);
        add(&mut d, t, 1, 0, 2300, 1); // Kusabimaru
        add(&mut d, t, 2, 0, 1000, 500);
        d
    }

    #[test]
    fn sekiro_items() {
        let t = 0x8F70C;
        let d = sekiro_slot(t);
        let mut doc = parse(&d).unwrap();
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
        assert_eq!(v(&doc, "/Items/Slot 1/Item"), "Spirit Emblem");
        assert_eq!(v(&doc, "/Items/Slot 1/Quantity"), 17);
        assert_eq!(v(&doc, "/Key items/Slot 1/Item"), "Kusabimaru");
        assert_eq!(v(&doc, "/Storage/Slot 1/Quantity"), 500);
        assert_eq!(v(&doc, "/Items/Slot 3/Item"), sekiro_inv::EMPTY);
        assert_eq!(v(&doc, "/Items/Slot 320/Item"), sekiro_inv::EMPTY);
        assert!(v(&doc, "/Items/Slot 321").is_null(), "a fixed number of slots is listed");

        // The gourd is on a quick-item slot: its quantity can change, the item can't.
        assert!(doc.set("/Items/Slot 2/Item", Value::from("Oil")).is_err());
        doc.set("/Items/Slot 2/Quantity", Value::from(9)).unwrap();
        // Adding: an empty slot gets an item and at least one of it.
        doc.set("/Items/Slot 3/Item", Value::from("Oil")).unwrap();
        assert_eq!(v(&doc, "/Items/Slot 3/Quantity"), 1);
        doc.set("/Items/Slot 3/Quantity", Value::from(12)).unwrap();
        assert!(!doc.choices("/Items/Slot 4/Item").unwrap().contains(&"Oil".to_string()), "already carried");
        assert!(doc.choices("/Key items/Slot 2/Item").unwrap().contains(&"Oil".to_string()), "other tables are separate");
        assert!(doc.set("/Items/Slot 4/Item", Value::from("Excalibur")).is_err());
        // Removing.
        doc.set("/Items/Slot 1/Item", Value::from(sekiro_inv::EMPTY)).unwrap();
        assert_eq!(v(&doc, "/Items/Slot 1/Quantity"), 0);
        doc.set("/Storage/Slot 1/Quantity", Value::from(999)).unwrap();
        assert!(doc.set("/Storage/Slot 1/Quantity", Value::from(10_000)).is_err());

        let out = doc.to_bytes().unwrap();
        let entry = |o: usize| [le32_or_0(&out, o), le32_or_0(&out, o + 4), le32_or_0(&out, o + 8), le32_or_0(&out, o + 12)];
        assert_eq!(entry(t), [0, u32::MAX, 0, 0]);
        assert_eq!(entry(t + 16)[2], 9);
        let oil = entry(t + 32);
        assert_eq!(oil[..3], [0xB000_0000 | 3520, 0x4000_0000 | 3520, 12]);
        assert_eq!(oil[3], 0x102, "the next index, after the two already given out");
        assert_eq!(le32_or_0(&out, t - 0x10), 0x102, "last index");
        assert_eq!(le32_or_0(&out, t - 0xC), 2, "carried count: one added, one removed");
        assert_eq!(le32_or_0(&out, t - 8), 1, "key items unchanged");
        // Saving re-reads the file and needs exactly what's on screen.
        assert_eq!(parse(&out).unwrap().view, doc.view);
        // Nothing outside the edited entries and headers moved.
        let changed: Vec<usize> = (0..d.len()).filter(|&i| d[i] != out[i]).collect();
        assert!(changed.iter().all(|&i| (t - 0x10..t + 0x30).contains(&i) || (t + 0x9094..t + 0x90A4).contains(&i)), "{changed:x?}");
    }

    #[test]
    fn sekiro_items_found_when_shifted() {
        let t = 0x8E6FC; // where a real slot keeps them
        let doc = parse(&sekiro_slot(t)).unwrap();
        assert_eq!(doc.view.pointer("/Items/Slot 2/Item").unwrap(), "Healing Gourd");
        assert_eq!(doc.to_bytes().unwrap(), sekiro_slot(t));
    }

    /// Real slots dumped by `bughunt::dump_fromsoft_slots` (SAVE_EDITOR_SLOTS = folder). With
    /// SAVE_EDITOR_EDITS (a JSON object of pointers and values) each is also edited and
    /// written next to itself as `.edited`.
    #[test]
    #[ignore]
    fn real_slots() {
        let dir = std::env::var("SAVE_EDITOR_SLOTS").expect("SAVE_EDITOR_SLOTS");
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let d = std::fs::read(e.path()).unwrap();
            let Ok(mut doc) = parse(&d) else { continue };
            assert_eq!(doc.to_bytes().unwrap(), d, "unchanged slot must round-trip");
            let Ok(edits) = std::env::var("SAVE_EDITOR_EDITS") else {
                println!("{}: {}\n  {}", e.file_name().to_string_lossy(), doc.kind_name, doc.view);
                continue;
            };
            let edits: Map<String, Value> = serde_json::from_str(&edits).unwrap();
            for (p, v) in edits {
                if let Err(why) = doc.set(&p, v) {
                    println!("{}: {p}: {why}", e.file_name().to_string_lossy());
                }
            }
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, doc.view, "saving reads back exactly what's on screen");
            std::fs::write(e.path().with_extension("edited"), out).unwrap();
        }
    }
}

