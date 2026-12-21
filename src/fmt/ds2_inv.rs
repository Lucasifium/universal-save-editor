//! Dark Souls II: Scholar of the First Sin's item lists, at fixed places in the character
//! slot: everything owned (carried, and in Bonfire storage, marked by a flag) and the key
//! items. An entry is 16 bytes: item id, flags (0x100: in the item box), quantity (a spell's
//! casts; for weapons, armor and rings the durability, as a float), and the upgrade level
//! (low byte; a weapon's infusion in the next). An unused entry has id 0. Equipment is referred to by
//! its position in the list (a table of 16-bit positions), so entries never move here.
//! Levels, infusions, quantities and durability stop where the game's own tables stop them
//! (`ds2_data`). Checked against public saves, alfizari's Dark-Souls-2-Save-Editor and
//! er-save-manager's notes on the format.

use super::ds2_data;
use super::ds2_items::{ARMOR, GOODS, KEY_ITEMS, LOST, RINGS, WEAPONS};
use super::er_inv::{Names, NO_AFFINITY};
use super::sekiro_inv::EMPTY;
use crate::tree::int_in;
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};

const ENTRY: usize = 16;
/// (start, end) of the main list and the key items (after the slot's 4-byte length).
const MAIN: (usize, usize) = (0x1E30, 0x10E20);
const KEY: (usize, usize) = (0x10E34, 0x11DF4);
/// The positions equipment uses (u16 each, 0xFFFF for none): weapons, armor, rings,
/// ammunition, belt items and spells.
const EQUIP_INDEX: usize = 0x11E34;
const EQUIP_INDEX_COUNT: usize = 42;
/// The first of the four ammunition positions in that table, and the quantities of the
/// equipped ammunition (u16 each), which the game keeps apart.
const EQUIP_AMMO: usize = 14;
const AMMO_QUANTITY: usize = 0x260;
const IN_BOX: u32 = 0x100;
pub const INFUSIONS: [&str; 10] = ["Normal", "Fire", "Magic", "Lightning", "Dark", "Poison", "Bleed", "Raw", "Enchanted", "Mundane"];
fn u32_at(d: &[u8], o: usize) -> u32 {
    d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
}

fn u16_at(d: &[u8], o: usize) -> u16 {
    d.get(o..o + 2).map_or(0, |b| u16::from_le_bytes(b.try_into().unwrap()))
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

    fn equipment(self) -> bool {
        matches!(self, Kind::Weapon | Kind::Armor | Kind::Ring)
    }
}

fn names(kind: Kind) -> &'static Names {
    static N: OnceLock<[Names; 5]> = OnceLock::new();
    &N.get_or_init(|| {
        [GOODS, WEAPONS, ARMOR, RINGS, KEY_ITEMS].map(|t| Names::new(t.iter().map(|&(i, n)| (i, n))))
    })[kind as usize]
}

/// An item's name; one the game doesn't have keeps its number, so it isn't taken for the real one.
fn name_of(kind: Kind, id: u32) -> String {
    match LOST.iter().find(|l| l.0 == id) {
        Some((_, n, _)) => format!("{n} (#{id})"),
        None => names(kind).name(id, kind.word()),
    }
}

/// What an empty slot can take: "(empty)", then every item of the kind the game hands out.
fn offers(kind: Kind) -> &'static Vec<String> {
    static O: OnceLock<[Vec<String>; 5]> = OnceLock::new();
    &O.get_or_init(|| {
        [Kind::Good, Kind::Weapon, Kind::Armor, Kind::Ring, Kind::Key].map(|k| {
            let n = names(k);
            n.all.iter().filter(|s| n.by_name.get(*s).is_none_or(|id| ds2_data::HIDDEN.binary_search(id).is_err())).cloned().collect()
        })
    })[kind as usize]
}

/// Highest level, durability and infusions (bits) of a weapon, armor or ring.
fn limits(id: u32) -> Option<(u32, u16, u16)> {
    if let Ok(i) = ds2_data::WEAPONS.binary_search_by_key(&id, |w| w.0) {
        let w = ds2_data::WEAPONS[i];
        return Some((w.1 as u32, w.2, w.3));
    }
    if let Ok(i) = ds2_data::ARMOR.binary_search_by_key(&id, |a| a.0) {
        return Some((ds2_data::ARMOR[i].1 as u32, ds2_data::ARMOR[i].2, 0));
    }
    ds2_data::RINGS.binary_search_by_key(&id, |r| r.0).ok().map(|i| (0, ds2_data::RINGS[i].1, 0))
}

/// Infusions a weapon takes (indexes into `INFUSIONS`); none when it can't be infused.
fn infusions(id: u32) -> Vec<usize> {
    let bits = limits(id).map_or(0, |l| l.2);
    (0..INFUSIONS.len()).filter(|i| bits & !1 != 0 && bits >> i & 1 == 1).collect()
}

/// Most of an item that can be held, and how many a new one starts with (a spell its casts).
fn held(id: u32) -> (u32, u32) {
    if let Ok(i) = ds2_data::SPELLS.binary_search_by_key(&id, |s| s.0) {
        return (ds2_data::SPELLS[i].2 as u32, ds2_data::SPELLS[i].1 as u32);
    }
    (ds2_data::HELD.binary_search_by_key(&id, |h| h.0).map_or(99, |i| ds2_data::HELD[i].1 as u32), 1)
}

/// An item's kind by id (the save doesn't say; ids of different kinds overlap in range).
fn kind_of(id: u32) -> Option<Kind> {
    static K: OnceLock<HashMap<u32, Kind>> = OnceLock::new();
    K.get_or_init(|| {
        let mut m = HashMap::new();
        for (t, k) in [(GOODS, Kind::Good), (KEY_ITEMS, Kind::Key), (RINGS, Kind::Ring), (ARMOR, Kind::Armor), (WEAPONS, Kind::Weapon)] {
            for &(i, _) in t {
                m.insert(i, k);
            }
        }
        for &(i, _, k) in LOST {
            m.insert(i, [Kind::Good, Kind::Weapon, Kind::Armor, Kind::Ring, Kind::Key][k as usize]);
        }
        m
    })
    .get(&id)
    .copied()
}

fn is_there(name: &str) -> String {
    format!("{name} is there already \u{2014} change its quantity instead")
}

#[derive(Clone, Debug)]
struct Row {
    kind: Kind,
    off: usize,
    ptrs: [Option<String>; 4],
    id: Option<u32>,
    orig_name: String,
    /// The quantity, level and infusion it had.
    qty: u32,
    level: u32,
    infusion: u32,
    boxed: bool,
    equipped: bool,
    offered: bool,
    /// Where the game keeps this entry's quantity again, for equipped ammunition.
    ammo: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Inventory {
    rows: Vec<Row>,
    first_leaf: usize,
}

/// Unused entries offered for new items, as (kind, first position, count, in the box): far
/// enough into the list that the game can still put items it moves to the box after them.
const OFFERED: [(Kind, usize, usize, bool); 5] =
    [(Kind::Ring, 1904, 16, false), (Kind::Armor, 1920, 32, false), (Kind::Weapon, 1952, 32, false), (Kind::Good, 1984, 64, false), (Kind::Good, 2048, 32, true)];
const OFFERED_KEYS: usize = 16;

fn offered_kind(i: usize) -> Option<(Kind, bool)> {
    OFFERED.iter().find(|(_, s, n, _)| (*s..s + n).contains(&i)).map(|(k, _, _, b)| (*k, *b))
}

/// The infusion shown for a weapon.
fn infusion_name(id: Option<u32>, infusion: u32) -> &'static str {
    match id {
        Some(i) if infusion != 0 || !infusions(i).is_empty() => INFUSIONS.get(infusion as usize).copied().unwrap_or(NO_AFFINITY),
        _ => NO_AFFINITY,
    }
}

pub fn build(d: &[u8], first_leaf: usize, root: &mut Map<String, Value>, editable: &mut HashMap<String, usize>) -> Option<Inventory> {
    if d.len() < EQUIP_INDEX + EQUIP_INDEX_COUNT * 2 {
        return None;
    }
    let worn: Vec<usize> = (0..EQUIP_INDEX_COUNT).map(|i| u16_at(d, EQUIP_INDEX + i * 2) as usize).collect();
    let mut inv = Inventory { rows: vec![], first_leaf };
    let mut sections: Vec<(&str, Map<String, Value>)> =
        ["Items", "Item box", "Weapons", "Armor", "Rings", "Key items"].iter().map(|s| (*s, Map::new())).collect();
    let n_main = (MAIN.1 - MAIN.0) / ENTRY;
    let n_key = (KEY.1 - KEY.0) / ENTRY;
    for (list, (start, n)) in [(MAIN.0, n_main), (KEY.0, n_key)].into_iter().enumerate() {
        for i in 0..n {
            let off = start + i * ENTRY;
            let (id, flags, qty, extra) = (u32_at(d, off), u32_at(d, off + 4), u32_at(d, off + 8), u32_at(d, off + 12));
            let offered = if list == 0 { offered_kind(i) } else { (i >= n - OFFERED_KEYS).then_some((Kind::Key, false)) };
            let kind = match (id, offered) {
                (0, Some((k, _))) => k,
                (0, None) => continue,
                (id, _) if list == 1 => kind_of(id).filter(|k| *k == Kind::Key).unwrap_or(Kind::Key),
                (id, _) => match kind_of(id) {
                    Some(Kind::Key) | None => continue, // unknown: left alone
                    Some(k) => k,
                },
            };
            let boxed = if id == 0 { offered.is_some_and(|o| o.1) } else { flags & IN_BOX != 0 };
            let sec = match kind {
                Kind::Good if boxed => 1,
                Kind::Good => 0,
                Kind::Key => 5,
                k => k as usize + 1,
            };
            let key = format!("Slot {}", i + 1);
            // What an unused entry still holds besides its id means nothing.
            let (level, infusion) = if id == 0 { (0, 0) } else { (extra & 0xFF, extra >> 8 & 0xFF) };
            let name = if id == 0 { EMPTY.to_string() } else { name_of(kind, id) };
            let base = format!("/{}/{key}", sections[sec].0);
            let mut slot = Map::new();
            let mut ptrs: [Option<String>; 4] = Default::default();
            slot.insert("Item".into(), Value::from(name.clone()));
            ptrs[0] = Some(format!("{base}/Item"));
            if matches!(kind, Kind::Good | Kind::Key) {
                slot.insert("Quantity".into(), Value::from(if id == 0 { 0 } else { qty }));
                ptrs[1] = Some(format!("{base}/Quantity"));
            }
            if matches!(kind, Kind::Weapon | Kind::Armor) {
                slot.insert("Level".into(), Value::from(level));
                ptrs[2] = Some(format!("{base}/Level"));
            }
            if kind == Kind::Weapon {
                slot.insert("Infusion".into(), Value::from(infusion_name((id != 0).then_some(id), infusion)));
                ptrs[3] = Some(format!("{base}/Infusion"));
            }
            if boxed && kind != Kind::Good {
                slot.insert("In the item box".into(), Value::from(true));
            }
            sections[sec].1.insert(key, Value::Object(slot));
            let r = inv.rows.len();
            for (f, p) in ptrs.iter().enumerate() {
                if let Some(p) = p {
                    editable.insert(p.clone(), first_leaf + r * 4 + f);
                }
            }
            inv.rows.push(Row {
                kind,
                off,
                ptrs,
                id: (id != 0).then_some(id),
                orig_name: name,
                qty,
                level,
                infusion,
                boxed,
                equipped: list == 0 && worn.contains(&i),
                offered: offered.is_some_and(|o| o.0 == kind),
                ammo: (0..4).find(|&k| list == 0 && worn[EQUIP_AMMO + k] == i).map(|k| AMMO_QUANTITY + k * 2).filter(|&at| qty != 0 && u16_at(d, at) as u32 == qty),
            });
        }
    }
    for (s, m) in sections {
        root.insert(s.into(), Value::Object(m));
    }
    Some(inv)
}

impl Inventory {
    fn row(&self, leaf: usize) -> Option<(&Row, usize)> {
        let i = leaf.checked_sub(self.first_leaf)?;
        self.rows.get(i / 4).map(|r| (r, i % 4))
    }

    pub fn owns(&self, leaf: usize) -> bool {
        self.row(leaf).is_some()
    }

    /// An empty entry has no box flag, so an item that is emptied can move to another list: out
    /// of the box, or into it in the entries that are offered for the box.
    pub fn reshapes(&self, leaf: usize) -> bool {
        self.row(leaf).is_some_and(|(r, f)| f == 0 && if r.offered { r.boxed != Self::for_box(r) } else { r.boxed })
    }

    /// One of the entries offered for the item box.
    fn for_box(row: &Row) -> bool {
        OFFERED.iter().any(|(_, s, n, b)| *b && (MAIN.0 + s * ENTRY..MAIN.0 + (s + n) * ENTRY).contains(&row.off))
    }

    /// The id a row shows: by name, or the one it had.
    fn id_in(row: &Row, name: &str) -> Option<u32> {
        if name == row.orig_name {
            return row.id;
        }
        names(row.kind).by_name.get(name).copied()
    }

    fn get<'a>(row: &Row, view: &'a Value, f: usize) -> Option<&'a Value> {
        row.ptrs[f].as_ref().and_then(|p| view.pointer(p))
    }

    pub fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let (row, f) = self.row(leaf).ok_or("unknown value")?;
        match f {
            1 => return int_in(v, 0, 999.max(row.qty) as i128, "Quantity").map(|_| ()),
            2 => return int_in(v, 0, 10.max(row.level) as i128, "Level").map(|_| ()),
            3 => {
                let known = v.as_str().is_some_and(|s| s == NO_AFFINITY || INFUSIONS.contains(&s));
                return if known { Ok(()) } else { Err("pick an infusion from the list".into()) };
            }
            _ => {}
        }
        let name = v.as_str().ok_or("pick an item from the list")?;
        let what = row.kind.word().to_lowercase();
        if name != row.orig_name && !offers(row.kind).iter().any(|n| n == name) {
            return Err(format!("\u{201C}{name}\u{201D} isn't a Dark Souls II {what}"));
        }
        if row.equipped && name != row.orig_name {
            return Err(format!("this {what} is equipped \u{2014} take it off in the game first"));
        }
        if name == EMPTY && row.id.is_some() && !row.offered {
            return Err(format!("this {what} can't be removed here \u{2014} drop or sell it in the game"));
        }
        Ok(())
    }

    pub fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        self.check(leaf, v)?;
        let Some((row, 0)) = self.row(leaf) else { return Ok(()) };
        let name = v.as_str().unwrap_or(EMPTY);
        if name != EMPTY && name != row.orig_name && self.taken(row, view).contains(name) {
            return Err(is_there(name));
        }
        Ok(())
    }

    /// An empty slot holds nothing, and levels, infusions and quantities stay within what the
    /// item can have (or had).
    pub fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let Some((row, f)) = self.row(leaf) else { return vec![] };
        let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
        let id = if name == EMPTY { None } else { Self::id_in(row, name) };
        let same = id.is_some() && id == row.id;
        let mut out = vec![];
        let mut set = |f: usize, v: Value| {
            if let Some(p) = &row.ptrs[f] {
                if view.pointer(p) != Some(&v) {
                    out.push((p.clone(), v));
                }
            }
        };
        let qty = Self::get(row, view, 1).and_then(Value::as_u64).unwrap_or(0) as u32;
        set(
            1,
            Value::from(id.map_or(0, |i| {
                let (most, first) = held(i);
                // A spell just picked starts with its own casts.
                let qty = if f == 0 && !same && (qty == 0 || first > 1) { first } else { qty };
                qty.clamp(1, most.max(if same { row.qty } else { 1 }))
            })),
        );
        let shown = Self::get(row, view, 3).and_then(Value::as_str).unwrap_or(NO_AFFINITY);
        let allowed = id.map_or(vec![], infusions);
        let picked = INFUSIONS.iter().position(|i| *i == shown);
        let infusion = picked.filter(|i| allowed.contains(i) || same && *i as u32 == row.infusion).unwrap_or(0) as u32;
        // An infusion the game doesn't know stays as it is until another is picked.
        let odd = same && picked.is_none() && row.infusion as usize >= INFUSIONS.len();
        set(3, Value::from(if odd { NO_AFFINITY } else { infusion_name(id, infusion) }));
        let level = Self::get(row, view, 2).and_then(Value::as_u64).unwrap_or(0) as u32;
        set(2, Value::from(id.map_or(0, |i| level.min(limits(i).map_or(0, |l| l.0).max(if same { row.level } else { 0 })))));
        out
    }

    /// What the other rows of the list hold, for items kept once with a quantity.
    fn taken<'a>(&self, row: &Row, view: &'a Value) -> BTreeSet<&'a str> {
        if row.kind.equipment() {
            return BTreeSet::new();
        }
        let others = self.rows.iter().filter(|r| r.kind == row.kind && r.boxed == row.boxed && r.off != row.off);
        others.filter_map(|r| Self::get(r, view, 0).and_then(Value::as_str)).filter(|n| *n != EMPTY).collect()
    }

    pub fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        let (row, f) = self.row(leaf)?;
        if f == 3 {
            let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
            let id = if name == EMPTY { None } else { Self::id_in(row, name) };
            let mut all: Vec<String> = id.map_or(vec![], infusions).iter().map(|&i| INFUSIONS[i].to_string()).collect();
            let now = Self::get(row, view, 3).and_then(Value::as_str).unwrap_or(NO_AFFINITY);
            if !all.iter().any(|a| a == now) {
                all.insert(0, now.to_string());
            }
            return Some(Arc::new(all));
        }
        if f != 0 {
            return None;
        }
        let taken = self.taken(row, view);
        let mut all: Vec<String> = offers(row.kind).iter().filter(|n| !taken.contains(n.as_str())).cloned().collect();
        if row.id.is_some() && (row.equipped || !row.offered) {
            all.retain(|n| n != EMPTY);
        }
        if !all.contains(&row.orig_name) {
            all.insert(0, row.orig_name.clone());
        }
        Some(Arc::new(all))
    }

    pub fn write(&self, out: &mut [u8], view: &Value, changes: &[(usize, Value)]) -> Result<(), String> {
        let touched: BTreeSet<usize> = changes.iter().filter_map(|(l, _)| l.checked_sub(self.first_leaf).map(|i| i / 4)).filter(|&r| r < self.rows.len()).collect();
        let mut added = vec![];
        for r in touched {
            let row = &self.rows[r];
            let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
            let qty = Self::get(row, view, 1).and_then(Value::as_u64).unwrap_or(1) as u32;
            let level = Self::get(row, view, 2).and_then(Value::as_u64).unwrap_or(0) as u32;
            let what = row.kind.word().to_lowercase();
            let id = if name == EMPTY { None } else { Some(Self::id_in(row, name).ok_or_else(|| format!("\u{201C}{name}\u{201D} isn't a Dark Souls II {what}"))?) };
            let shown = Self::get(row, view, 3).and_then(Value::as_str).unwrap_or(NO_AFFINITY);
            let o = row.off;
            match (row.id, id) {
                (None, None) => {}
                (Some(_), None) => out[o..o + ENTRY].fill(0),
                (was, Some(id)) => {
                    let new = was != Some(id);
                    if new && matches!(row.kind, Kind::Good | Kind::Key) {
                        added.push((row.kind, row.boxed, id));
                    }
                    put(out, o, id);
                    if was.is_none() {
                        put(out, o + 4, if row.boxed { IN_BOX } else { 0 });
                    }
                    if !row.kind.equipment() {
                        put(out, o + 8, qty.max(1));
                        if let Some(at) = row.ammo.filter(|_| !new) {
                            out[at..at + 2].copy_from_slice(&(qty.max(1) as u16).to_le_bytes());
                        }
                    } else if new {
                        put(out, o + 8, limits(id).map_or(30.0, |l| l.1 as f32).to_bits());
                    }
                    if new {
                        put(out, o + 12, 0);
                    }
                    if matches!(row.kind, Kind::Weapon | Kind::Armor) {
                        out[o + 12] = level as u8;
                    }
                    if row.kind == Kind::Weapon {
                        if let Some(i) = INFUSIONS.iter().position(|n| *n == shown) {
                            out[o + 13] = i as u8;
                        } else if new || (row.infusion as usize) < INFUSIONS.len() {
                            out[o + 13] = 0;
                        }
                    }
                }
            }
        }
        for (kind, boxed, id) in added {
            let n = self.rows.iter().filter(|r| r.kind == kind && r.boxed == boxed && u32_at(out, r.off) == id).count();
            if n > 1 {
                return Err(is_there(&name_of(kind, id)));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emptying_a_boxed_item_changes_the_lists() {
        let mut d = vec![0u8; EQUIP_INDEX + EQUIP_INDEX_COUNT * 2];
        d[EQUIP_INDEX..].fill(0xFF);
        // Carried, in an entry that is offered for the box, and a level left in an unused one.
        put(&mut d, MAIN.0 + 2050 * ENTRY, GOODS[2].0);
        put(&mut d, MAIN.0 + 2050 * ENTRY + 8, 5);
        put(&mut d, MAIN.0 + 1953 * ENTRY + 12, 0x105);
        for (k, flags) in [(0, IN_BOX), (1, 0)] {
            let o = MAIN.0 + k * ENTRY;
            put(&mut d, o, GOODS[k].0);
            put(&mut d, o + 4, flags);
            put(&mut d, o + 8, 5);
        }
        let (mut root, mut editable) = (Map::new(), HashMap::new());
        let inv = build(&d, 0, &mut root, &mut editable).unwrap();
        let boxed = editable["/Item box/Slot 1/Item"];
        let carried = editable["/Items/Slot 2/Item"];
        assert!(inv.reshapes(boxed) && inv.reshapes(editable["/Items/Slot 2051/Item"]));
        assert!(!inv.reshapes(editable["/Item box/Slot 2049/Item"]));
        assert_eq!(root["Weapons"]["Slot 1954"], serde_json::json!({"Item": EMPTY, "Level": 0, "Infusion": NO_AFFINITY}));
        assert!(!inv.reshapes(carried) && !inv.reshapes(editable["/Item box/Slot 1/Quantity"]));
        // Emptied, the entry is all zero: it reads back outside the box.
        let mut view = Value::Object(root);
        *view.pointer_mut("/Item box/Slot 1/Item").unwrap() = Value::from(EMPTY);
        inv.write(&mut d, &view, &[(boxed, Value::from(EMPTY))]).unwrap();
        let (mut root, mut editable) = (Map::new(), HashMap::new());
        build(&d, 0, &mut root, &mut editable).unwrap();
        assert!(!editable.contains_key("/Item box/Slot 1/Item"));
    }
}
