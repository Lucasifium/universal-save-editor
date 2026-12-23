//! Dark Souls (Remastered)'s item list: 2048 entries of 28 bytes at a fixed place, key
//! items in the first 64. An entry is: kind (top four bits: 0 weapons, shields and
//! ammunition, 1 armor, 2 rings, 4 goods), item id (a weapon's is base + infusion × 100 +
//! level), quantity, order (the game's sort key × 4096 + the entry's position), an in-use
//! flag, durability and a zero. An unused entry is 0xFF with the flag 0 (or all zeros).
//! Two counts follow the equipment (everything else, then key items), and after the list
//! the highest position in use. What's equipped is kept as positions in this list plus a
//! copy of each item's id, which follows the item's id here.
//!
//! New items get the game's own durability and the menu place the item has in public saves.
//! Levels, infusions and quantities stop where the game stops them (`ds1_data`). Prepare to
//! Die Edition keeps the same list 0x88 bytes earlier. Layout from er-save-manager's notes
//! and alfizari's Dark-Souls-Remastered-Save-Editor (offsets here are 0x10 lower: the first
//! decrypted block isn't part of the data).

use super::ds1_data::{Upgrade, ARMOR_INFO, ARMOR_ORDER, CARRY, GOODS_KNOWN, GOODS_ORDER, KEY_GOODS, RING_ORDER, WEAPON_INFO, WEAPON_ORDER};
use super::ds1_more::{self, attuned, Flask, More, ATTUNED, SPELL_SLOTS};
use super::ds1_items::{ARMOR, GOODS, RINGS, WEAPONS};
use super::er_inv::{Names, NO_AFFINITY};
use super::sekiro_inv::EMPTY;
use crate::tree::int_in;
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};

const LIST: usize = 0x360;
const ENTRY: usize = 28;
const COUNT: usize = 2048;
const KEY_SLOTS: usize = 64;
/// The equipped items' positions (20 u32), then the copy of their ids (20 u32).
const EQUIPPED: usize = 0x298;
const EQUIPPED_IDS: usize = 0x304;
const EQUIP_SLOTS: usize = 20;
/// Item counts (everything but key items, then key items) and the highest position in use.
const COMMON_COUNT: usize = 0x354;
const KEY_COUNT: usize = 0x358;
const HIGHEST: usize = 0xE360;
/// Remastered only: the best weapon level reached, which online matchmaking goes by.
const WEAPON_LEVEL: usize = 0x169;
/// Everything from the equipment on lies this much earlier in Prepare to Die Edition.
const PTDE_SHIFT: usize = 0x88;
const MAX_QTY: u32 = 99;
const MAX_AMMO: u32 = 999;
/// The flame's levels are 100 apart, unlike any other weapon's.
const FLAMES: [u32; 2] = [1_330_000, 1_332_000];
const DARKSIGN: u32 = 117;
/// Bare fists and bare body parts: what the game puts on when something is taken off.
const UNARMED: u32 = 900_000;
const BARE: [u32; 4] = [900_000, 901_000, 902_000, 903_000];
/// What the story hands out: the Lord Souls and the Lordvessel.
const STORY: std::ops::RangeInclusive<u32> = 2500..=2510;
/// Highest level of an infusable weapon by infusion.
const INFUSION_LEVELS: [u32; 10] = [15, 5, 5, 5, 10, 5, 10, 5, 10, 5];
pub const INFUSIONS: [&str; 10] = ["Normal", "Crystal", "Lightning", "Raw", "Magic", "Enchanted", "Divine", "Occult", "Fire", "Chaos"];

fn u32_at(d: &[u8], o: usize) -> u32 {
    d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
}

fn put(d: &mut [u8], o: usize, v: u32) {
    d[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Good,
    Weapon,
    Armor,
    Ring,
    Key,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Good => "Item",
            Kind::Weapon => "Weapon",
            Kind::Armor => "Armor",
            Kind::Ring => "Ring",
            Kind::Key => "Key item",
        }
    }

    /// The entry's kind bits.
    fn bits(self) -> u32 {
        match self {
            Kind::Weapon => 0,
            Kind::Armor => 1 << 28,
            Kind::Ring => 2 << 28,
            Kind::Good | Kind::Key => 4 << 28,
        }
    }

    fn stacks(self) -> bool {
        matches!(self, Kind::Good | Kind::Key)
    }
}

fn names(kind: Kind) -> &'static Names {
    static N: OnceLock<[Names; 4]> = OnceLock::new();
    let i = match kind {
        Kind::Good | Kind::Key => 0,
        k => k as usize,
    };
    &N.get_or_init(|| [GOODS, WEAPONS, ARMOR, RINGS].map(|t| Names::new(t.iter().map(|&(i, n)| (i, n)))))[i]
}

/// Arrows and bolts: weapons with a quantity, no level.
fn is_ammo(id: u32) -> bool {
    (2_000_000..2_200_000).contains(&id)
}

fn info(base: u32) -> Option<(Upgrade, u32, u32)> {
    WEAPON_INFO.binary_search_by_key(&base, |w| w.0).ok().map(|i| (WEAPON_INFO[i].1, WEAPON_INFO[i].2 as u32, WEAPON_INFO[i].3 as u32))
}

/// A weapon's id as (base id, infusion, level).
fn split(id: u32) -> (u32, u32, u32) {
    if is_ammo(id) {
        return (id, 0, 0);
    }
    if let Some(&f) = FLAMES.iter().rev().find(|&&f| (f..f + 1600).contains(&id)) {
        return (f, 0, (id - f) / 100);
    }
    // A few boss weapons exist more than once, 100 apart, and some variants aren't in the lists.
    let whole = id - id % 1000;
    let exact = id - id % 100;
    match info(whole) {
        Some((Upgrade::Any | Upgrade::Ranged, ..)) => (whole, id % 1000 / 100, id % 100),
        _ => (exact, 0, id % 100),
    }
}

fn join(base: u32, infusion: u32, level: u32) -> u32 {
    if FLAMES.contains(&base) {
        base + level * 100
    } else {
        base + infusion * 100 + level
    }
}

/// Infusions a weapon takes (indexes into `INFUSIONS`); none for the ones that can't change.
fn infusions(base: u32) -> &'static [usize] {
    match info(base) {
        Some((Upgrade::Any, ..)) => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        Some((Upgrade::Ranged, ..)) => &[0, 1, 2, 4, 6, 8],
        _ => &[],
    }
}

/// The id that names an item: a weapon's or armor's without its level.
fn item_of(kind: Kind, id: u32) -> u32 {
    match kind {
        Kind::Weapon => split(id).0,
        Kind::Armor => id - id % 100,
        _ => id,
    }
}

fn level_of(kind: Kind, id: u32) -> u32 {
    match kind {
        Kind::Weapon => split(id).2,
        Kind::Armor => id % 100,
        _ => 0,
    }
}

/// Highest level of an item with this infusion, or the one it has if that's higher.
fn max_level(kind: Kind, base: u32, infusion: usize, had: u32) -> u32 {
    let most = match kind {
        Kind::Weapon => match info(base) {
            Some((Upgrade::Unique, max, _)) => max,
            Some(_) => INFUSION_LEVELS[infusion.min(9)],
            None => 0,
        },
        Kind::Armor => ARMOR_INFO.binary_search_by_key(&base, |a| a.0).map_or(0, |i| ARMOR_INFO[i].1 as u32),
        _ => 0,
    };
    most.max(had)
}

/// Durability of a new or repaired item; crystal weapons have a tenth.
fn durability(kind: Kind, base: u32, infusion: u32) -> u32 {
    match kind {
        Kind::Weapon => info(base).map_or(200, |i| if infusion == 1 { i.2 / 10 } else { i.2 }),
        Kind::Armor => ARMOR_INFO.binary_search_by_key(&base, |a| a.0).map_or(200, |i| ARMOR_INFO[i].2 as u32),
        _ => 0,
    }
}

/// Most of an item that can be carried.
fn most(kind: Kind, id: u32) -> u32 {
    match kind {
        Kind::Weapon if is_ammo(id) => MAX_AMMO,
        Kind::Good | Kind::Key => CARRY.binary_search_by_key(&id, |c| c.0).map_or(MAX_QTY, |i| CARRY[i].1 as u32),
        _ => 1,
    }
}

/// The place in the menu of an item, or of the item with the nearest id.
fn order(kind: Kind, base: u32) -> u32 {
    let t = match kind {
        Kind::Weapon => WEAPON_ORDER,
        Kind::Armor => ARMOR_ORDER,
        Kind::Ring => RING_ORDER,
        Kind::Good | Kind::Key => GOODS_ORDER,
    };
    let i = t.partition_point(|e| e.0 < base);
    let near = [i.checked_sub(1), Some(i)].into_iter().flatten().filter_map(|i| t.get(i));
    near.min_by_key(|e| e.0.abs_diff(base)).map_or(0, |e| e.1)
}

/// Every sorcery, pyromancy and miracle: its name and goods id.
pub fn spells() -> &'static Vec<(String, u32)> {
    static S: OnceLock<Vec<(String, u32)>> = OnceLock::new();
    S.get_or_init(|| GOODS_KNOWN.iter().filter(|id| (3000..6000).contains(*id)).map(|&id| (names(Kind::Good).name(id, "Item"), id)).collect())
}

pub fn is_estus(good: u32) -> bool {
    (200..=215).contains(&good)
}

fn is_fixed(kind: Kind, id: u32) -> bool {
    match kind {
        Kind::Weapon => item_of(kind, id) == UNARMED,
        Kind::Armor => BARE.contains(&item_of(kind, id)),
        Kind::Ring => false,
        Kind::Good | Kind::Key => is_estus(id) || id == DARKSIGN,
    }
}

/// What an empty slot can take: "(empty)", then every name of the kind the game hands out.
fn offers(kind: Kind) -> &'static Vec<String> {
    static O: OnceLock<[Vec<String>; 5]> = OnceLock::new();
    &O.get_or_init(|| {
        [Kind::Good, Kind::Weapon, Kind::Armor, Kind::Ring, Kind::Key].map(|k| {
            let n = names(k);
            let real = |id: u32| match k {
                Kind::Weapon => is_ammo(id) && id % 100_000 != 99_000 || !is_fixed(k, id) && info(id).is_some(),
                Kind::Armor => !is_fixed(k, id) && ARMOR_INFO.binary_search_by_key(&id, |a| a.0).is_ok(),
                Kind::Ring => true,
                _ => GOODS_KNOWN.binary_search(&id).is_ok() && KEY_GOODS.contains(&id) == (k == Kind::Key) && !is_fixed(k, id) && !STORY.contains(&id),
            };
            n.all.iter().filter(|s| n.by_name.get(*s).is_none_or(|&id| real(id))).cloned().collect()
        })
    })[kind as usize]
}

fn is_there(name: &str) -> String {
    format!("{name} is there already \u{2014} change its quantity instead")
}

#[derive(Clone, Debug)]
struct Row {
    kind: Kind,
    slot: usize,
    off: usize,
    /// Pointers: item, quantity, level, infusion (only the ones the kind has).
    ptrs: [Option<String>; 4],
    /// Id and quantity when the file was read (a weapon's or armor's full id).
    id: Option<u32>,
    qty: u32,
    orig_name: String,
    /// Copies of this entry's id among the equipped items (offsets).
    equipped_ids: Vec<usize>,
    /// Equipped, or an attuned spell.
    in_use: bool,
    offered: bool,
}

#[derive(Clone, Debug)]
pub struct Inventory {
    rows: Vec<Row>,
    first_leaf: usize,
    shift: usize,
    more: More,
}

/// Unused entries offered for new items: (kind, first position, count). Always the same
/// entries, so the list reads back the same after saving.
const OFFERED: [(Kind, usize, usize); 5] =
    [(Kind::Key, 48, 16), (Kind::Ring, 1904, 16), (Kind::Armor, 1920, 32), (Kind::Weapon, 1952, 32), (Kind::Good, 1984, 64)];

fn offered_kind(i: usize) -> Option<Kind> {
    OFFERED.iter().find(|(_, s, n)| (*s..s + n).contains(&i)).map(|(k, _, _)| *k)
}

fn is_used(d: &[u8], off: usize) -> bool {
    u32_at(d, off + 16) == 1
}

/// The infusion shown for a weapon.
fn infusion_name(base: Option<u32>, infusion: u32) -> &'static str {
    match base {
        Some(b) if !infusions(b).is_empty() => INFUSIONS.get(infusion as usize).copied().unwrap_or(NO_AFFINITY),
        _ => NO_AFFINITY,
    }
}

/// `ptde`: a Prepare to Die Edition slot.
pub fn build(d: &[u8], ptde: bool, first_leaf: usize, root: &mut Map<String, Value>, editable: &mut HashMap<String, usize>) -> Option<Inventory> {
    let shift = if ptde { PTDE_SHIFT } else { 0 };
    if d.len() < HIGHEST + 4 {
        return None;
    }
    let equipped: Vec<(usize, usize)> = (0..EQUIP_SLOTS).map(|i| (u32_at(d, EQUIPPED - shift + i * 4) as usize, EQUIPPED_IDS - shift + i * 4)).collect();
    let attuned: Vec<u32> = (0..SPELL_SLOTS).map(|i| u32_at(d, ATTUNED - shift + i * 8)).collect();
    let mut rows: Vec<Row> = vec![];
    let mut flasks = vec![];
    let mut sections: Vec<(&str, Map<String, Value>)> = ["Items", "Key items", "Weapons", "Armor", "Rings"].iter().map(|s| (*s, Map::new())).collect();
    for i in 0..COUNT {
        let off = LIST - shift + i * ENTRY;
        let (cat, id, qty) = (u32_at(d, off), u32_at(d, off + 4), u32_at(d, off + 8));
        let used = is_used(d, off);
        let offered = offered_kind(i);
        let kind = match (used, offered) {
            (true, _) => match cat >> 28 {
                0x4 if i < KEY_SLOTS => Kind::Key,
                0x4 => Kind::Good,
                0x0 => Kind::Weapon,
                0x1 => Kind::Armor,
                0x2 => Kind::Ring,
                _ => continue,
            },
            (false, Some(k)) => k,
            (false, None) => continue,
        };
        let sec = match kind {
            Kind::Good => 0,
            Kind::Key => 1,
            k => k as usize + 1,
        };
        let key = format!("Slot {}", i + 1);
        let base = format!("/{}/{key}", sections[sec].0);
        let mut slot = Map::new();
        let mut ptrs: [Option<String>; 4] = Default::default();
        let item = used.then(|| item_of(kind, id));
        let name = item.map_or(EMPTY.to_string(), |b| names(kind).name(b, kind.word()));
        let mut add = |f: usize, k: &str, v: Value| {
            slot.insert(k.into(), v);
            ptrs[f] = Some(format!("{base}/{k}"));
        };
        add(0, "Item", Value::from(name.clone()));
        if kind.stacks() || kind == Kind::Weapon {
            add(1, "Quantity", Value::from(if used { qty } else { 0 }));
        }
        if matches!(kind, Kind::Weapon | Kind::Armor) {
            add(2, "Level", Value::from(if used { level_of(kind, id) } else { 0 }));
        }
        if kind == Kind::Weapon {
            add(3, "Infusion", Value::from(infusion_name(item, split(id).1)));
        }
        sections[sec].1.insert(key, Value::Object(slot));
        let equipped_ids: Vec<usize> = equipped.iter().filter(|(p, _)| used && *p == i).map(|(_, at)| *at).collect();
        // The flask's level is set apart from the list, and resting fills it.
        let flask = used && kind == Kind::Good && is_estus(id);
        if flask {
            flasks.push(Flask { off, name: format!("{base}/Item"), copies: equipped_ids.clone() });
        }
        for (f, p) in ptrs.iter().enumerate() {
            if let Some(p) = p.as_ref().filter(|_| !flask) {
                editable.insert(p.clone(), first_leaf + rows.len() * 4 + f);
            }
        }
        let in_use = !equipped_ids.is_empty() || used && kind == Kind::Good && attuned.contains(&id);
        rows.push(Row { kind, slot: i, off, ptrs, id: used.then_some(id), qty, orig_name: name, equipped_ids, in_use, offered: offered == Some(kind) });
    }
    for (s, m) in sections {
        root.insert(s.into(), Value::Object(m));
    }
    let more = ds1_more::build(d, ptde, flasks, first_leaf + rows.len() * 4, root, editable);
    Some(Inventory { rows, first_leaf, shift, more })
}

pub fn estus_name(good: u32) -> String {
    names(Kind::Good).name(good, "Item")
}

impl Inventory {
    fn row(&self, leaf: usize) -> Option<(&Row, usize)> {
        let i = leaf.checked_sub(self.first_leaf)?;
        self.rows.get(i / 4).map(|r| (r, i % 4))
    }

    pub fn owns(&self, leaf: usize) -> bool {
        self.row(leaf).is_some() || self.more.owns(leaf)
    }

    fn get<'a>(row: &Row, view: &'a Value, f: usize) -> Option<&'a Value> {
        row.ptrs[f].as_ref().and_then(|p| view.pointer(p))
    }

    /// The base id a row shows: by name, or the one it had.
    fn id_in(row: &Row, name: &str) -> Option<u32> {
        if name == row.orig_name {
            if let Some(id) = row.id {
                return Some(item_of(row.kind, id));
            }
        }
        names(row.kind).by_name.get(name).copied()
    }

    pub fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Some((row, f)) = self.row(leaf) else { return self.more.check(leaf, v) };
        match f {
            1 => return int_in(v, 0, if row.kind == Kind::Weapon { MAX_AMMO } else { MAX_QTY }.max(row.qty) as i128, "Quantity").map(|_| ()),
            2 => return int_in(v, 0, 15, "Level").map(|_| ()),
            3 => {
                let known = v.as_str().is_some_and(|s| s == NO_AFFINITY || INFUSIONS.contains(&s));
                return if known { Ok(()) } else { Err("pick an infusion from the list".into()) };
            }
            _ => {}
        }
        let name = v.as_str().ok_or("pick an item from the list")?;
        let what = row.kind.word().to_lowercase();
        if name == row.orig_name {
            return Ok(());
        }
        if !offers(row.kind).iter().any(|n| n == name) {
            return Err(format!("\u{201C}{name}\u{201D} isn't a Dark Souls {what} that can go here"));
        }
        if row.id.is_some_and(|id| is_fixed(row.kind, id)) || row.kind == Kind::Key && row.id.is_some() && !row.offered {
            return Err(format!("{} has to stay: the game counts on it", row.orig_name));
        }
        if row.in_use {
            return Err(format!("this {what} is equipped \u{2014} take it off in the game first"));
        }
        // Items elsewhere would drop out of the list (only the reserved entries are listed empty).
        if name == EMPTY && row.id.is_some() && !row.offered {
            return Err(format!("this {what} can't be removed here \u{2014} drop or sell it in the game"));
        }
        Ok(())
    }

    pub fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        if self.more.owns(leaf) {
            return self.more.check_with(leaf, v, view, &|n| self.carried(n, view));
        }
        self.check(leaf, v)?;
        let Some((row, 0)) = self.row(leaf) else { return Ok(()) };
        let name = v.as_str().unwrap_or(EMPTY);
        let now = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
        if row.kind == Kind::Good && name != now && attuned(view).contains(&now) {
            return Err(format!("{now} is attuned: take it out of its spell slot first"));
        }
        if name != EMPTY && name != row.orig_name && self.taken(row, view).contains(name) {
            return Err(is_there(name));
        }
        Ok(())
    }

    /// An empty slot holds nothing, equipment is held once, and levels, infusions and
    /// quantities stay within what the item can have (or had).
    pub fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let Some((row, _)) = self.row(leaf) else { return self.more.derived(leaf, view) };
        let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
        let base = if name == EMPTY { None } else { Self::id_in(row, name) };
        let was = row.id.filter(|_| name == row.orig_name);
        let mut out = vec![];
        let mut set = |f: usize, v: Value| {
            if let Some(p) = &row.ptrs[f] {
                if view.pointer(p) != Some(&v) {
                    out.push((p.clone(), v));
                }
            }
        };
        let qty = Self::get(row, view, 1).and_then(Value::as_u64).unwrap_or(0) as u32;
        set(1, Value::from(base.map_or(0, |b| qty.clamp(1, most(row.kind, b).max(if was.is_some() { row.qty } else { 1 })))));
        let shown = Self::get(row, view, 3).and_then(Value::as_str).unwrap_or(NO_AFFINITY);
        let allowed = base.map_or(&[][..], infusions);
        let picked = INFUSIONS.iter().position(|i| *i == shown);
        let had = was.filter(|_| row.kind == Kind::Weapon).map(|id| split(id).1 as usize);
        let infusion = picked.filter(|i| allowed.contains(i) || Some(*i) == had).unwrap_or(0);
        set(3, Value::from(infusion_name(base, infusion as u32)));
        let level = Self::get(row, view, 2).and_then(Value::as_u64).unwrap_or(0) as u32;
        let had_level = was.filter(|_| had.is_none_or(|h| h == infusion)).map_or(0, |id| level_of(row.kind, id));
        set(2, Value::from(base.map_or(0, |b| level.min(max_level(row.kind, b, infusion, had_level)))));
        out
    }

    fn carried(&self, name: &str, view: &Value) -> bool {
        self.rows.iter().any(|r| r.kind == Kind::Good && Self::get(r, view, 0).and_then(Value::as_str) == Some(name))
    }

    /// What the other rows hold, for the kinds that are kept once with a quantity.
    fn taken<'a>(&self, row: &Row, view: &'a Value) -> BTreeSet<&'a str> {
        if !row.kind.stacks() {
            return BTreeSet::new();
        }
        let others = self.rows.iter().filter(|r| r.kind == row.kind && r.off != row.off);
        others.filter_map(|r| Self::get(r, view, 0).and_then(Value::as_str)).filter(|n| *n != EMPTY).collect()
    }

    pub fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        let Some((row, f)) = self.row(leaf) else { return self.more.choices(leaf, view, &|n| self.carried(n, view)) };
        if f == 3 {
            let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
            let base = if name == EMPTY { None } else { Self::id_in(row, name) };
            let mut all: Vec<String> = base.map_or(&[][..], infusions).iter().map(|&i| INFUSIONS[i].to_string()).collect();
            let now = Self::get(row, view, 3).and_then(Value::as_str).unwrap_or(NO_AFFINITY);
            if !all.iter().any(|a| a == now) {
                all.insert(0, now.to_string());
            }
            return Some(Arc::new(all));
        }
        if f != 0 {
            return None;
        }
        if row.id.is_some_and(|id| is_fixed(row.kind, id)) {
            return Some(Arc::new(vec![row.orig_name.clone()]));
        }
        let taken = self.taken(row, view);
        let mut all: Vec<String> = offers(row.kind).iter().filter(|n| !taken.contains(n.as_str())).cloned().collect();
        if row.id.is_some() && (row.in_use || !row.offered) {
            all.retain(|n| n != EMPTY);
        }
        if !all.contains(&row.orig_name) {
            all.insert(0, row.orig_name.clone());
        }
        Some(Arc::new(all))
    }

    pub fn write(&self, out: &mut [u8], view: &Value, changes: &[(usize, Value)]) -> Result<(), String> {
        // A spell that was attuned without being carried can stay that way.
        self.more.write(out, view, changes, &|n| self.carried(n, view) || !self.rows.iter().any(|r| r.orig_name == n))?;
        let touched: BTreeSet<usize> = changes.iter().filter_map(|(l, _)| l.checked_sub(self.first_leaf).map(|i| i / 4)).filter(|&r| r < self.rows.len()).collect();
        if touched.is_empty() {
            return Ok(());
        }
        let (mut common, mut key) = (0i64, 0i64);
        let mut highest = u32_at(out, HIGHEST - self.shift);
        let mut added = vec![];
        for r in touched {
            let row = &self.rows[r];
            let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
            let qty = Self::get(row, view, 1).and_then(Value::as_u64).unwrap_or(1) as u32;
            let level = Self::get(row, view, 2).and_then(Value::as_u64).unwrap_or(0) as u32;
            let what = row.kind.word().to_lowercase();
            let base = if name == EMPTY { None } else { Some(Self::id_in(row, name).ok_or_else(|| format!("\u{201C}{name}\u{201D} isn't a Dark Souls {what}"))?) };
            let shown = Self::get(row, view, 3).and_then(Value::as_str).unwrap_or(NO_AFFINITY);
            let infusion = INFUSIONS.iter().position(|i| *i == shown).unwrap_or(0) as u32;
            let full = base.map(|b| match row.kind {
                Kind::Weapon => join(b, infusion, level),
                Kind::Armor => b + level,
                _ => b,
            });
            let o = row.off;
            let count = if row.slot < KEY_SLOTS { &mut key } else { &mut common };
            let (Some(id), Some(base)) = (full, base) else {
                if row.id.is_some() {
                    out[o..o + ENTRY].fill(0xFF);
                    put(out, o + 16, 0);
                    *count -= 1;
                }
                continue;
            };
            let same_item = row.id.is_some_and(|w| item_of(row.kind, w) == base);
            if !same_item {
                if row.kind.stacks() {
                    added.push((row.kind, id));
                }
                put(out, o, row.kind.bits());
                put(out, o + 12, (order(row.kind, base) << 12) | row.slot as u32);
                put(out, o + 16, 1);
                put(out, o + 24, 0);
            }
            if row.id.is_none() {
                *count += 1;
                highest = highest.max(row.slot as u32);
            }
            let reinfused = row.kind == Kind::Weapon && row.id.is_some_and(|w| split(w).1 != infusion);
            if !same_item || reinfused {
                put(out, o + 20, durability(row.kind, base, infusion));
            }
            put(out, o + 4, id);
            put(out, o + 8, if row.kind.stacks() || row.kind == Kind::Weapon { qty.max(1) } else { 1 });
            for &at in &row.equipped_ids {
                put(out, at, id);
            }
            if row.kind == Kind::Weapon && self.shift == 0 && !infusions(base).is_empty() {
                // An infused weapon counts from the level its path starts at.
                let from = [0, 10, 10, 5, 5, 10, 5, 10, 5, 10][infusion.min(9) as usize];
                let reached = (level + from).min(15) as u8;
                if out[WEAPON_LEVEL] <= 15 {
                    out[WEAPON_LEVEL] = out[WEAPON_LEVEL].max(reached);
                }
            }
        }
        for (kind, id) in added {
            if self.rows.iter().filter(|r| r.kind == kind && is_used(out, r.off) && u32_at(out, r.off + 4) == id).count() > 1 {
                return Err(is_there(&names(kind).name(id, kind.word())));
            }
        }
        for (at, d) in [(COMMON_COUNT - self.shift, common), (KEY_COUNT - self.shift, key)] {
            if d != 0 {
                let n = (u32_at(out, at) as i64 + d).max(0) as u32;
                put(out, at, n);
            }
        }
        put(out, HIGHEST - self.shift, highest);
        Ok(())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Marks every entry unused, as the game does.
    pub fn blank(d: &mut [u8]) {
        for i in 0..COUNT {
            let o = LIST + i * ENTRY;
            d[o..o + ENTRY].fill(0xFF);
            put(d, o + 16, 0);
        }
    }

    /// Puts an item in the list: `cat` is the kind's top four bits.
    pub fn add(d: &mut [u8], slot: usize, cat: u32, id: u32, qty: u32) {
        let o = LIST + slot * ENTRY;
        put(d, o, cat << 28);
        put(d, o + 4, id);
        put(d, o + 8, qty);
        put(d, o + 12, (7 << 12) | slot as u32);
        put(d, o + 16, 1);
        put(d, o + 20, 200);
        put(d, o + 24, 0);
        let at = if slot < KEY_SLOTS { KEY_COUNT } else { COMMON_COUNT };
        let n = u32_at(d, at) + 1;
        put(d, at, n);
        let h = u32_at(d, HIGHEST).max(slot as u32);
        put(d, HIGHEST, h);
    }

    /// Equips the item at `slot` in the first right-hand slot.
    pub fn equip(d: &mut [u8], slot: usize) {
        let id = u32_at(d, LIST + slot * ENTRY + 4);
        put(d, EQUIPPED + 4, slot as u32);
        put(d, EQUIPPED_IDS + 4, id);
    }

    /// (common count, key count, highest position in use).
    pub fn counts(d: &[u8]) -> (u32, u32, u32) {
        (u32_at(d, COMMON_COUNT), u32_at(d, KEY_COUNT), u32_at(d, HIGHEST))
    }
}
