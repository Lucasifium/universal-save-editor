//! Elden Ring's item lists: what the character carries, the key items, and the storage box.
//!
//! Each list is a fixed array of 12-byte entries (handle, quantity, acquisition order),
//! after a count of the used ones; carried and key items share the two counters that
//! follow them (next equip index, next acquisition order), and storage has its own. The
//! handle's top four bits give the kind: 0xB… goods, 0xA… talismans (both are the item id
//! itself), and 0x8… weapons, 0x9… armor, 0xC… Ashes of War, which point into the slot's
//! item table ("gaitem" map, 0x1400 entries at 0x20). There a weapon takes 21 bytes
//! (handle, item id = base + affinity × 100 + level, two values, its Ash of War, a byte),
//! armor 16 and anything else 8, so adding a weapon or armor makes the table longer and
//! moves everything after it; the slot keeps its size by giving up unused bytes at its end
//! (past the last section, which editors write as zeros). An unused list entry is all
//! zeros; an unused table entry is handle 0, id 0xFFFFFFFF.
//!
//! The low 16 bits of a handle are the entry's index, and the index decides where the entry
//! goes: Ashes of War come first, in index order, then every other index in order, used or
//! not (see `lay_out`). Saves from before patch 1.04 or so order it differently, so nothing
//! that needs an entry is added to those.
//!
//! New items go after the last used entry of their list, whose place the next equip index
//! follows. The acquisition order counts up by one per item; since Shadow of the Erdtree the
//! entries hold it doubled, with a flag in the low bit. Two sorted lists elsewhere must know
//! a new item too: every item ever acquired, and the items that can be refilled from storage.
//!
//! An Ash of War's table entry is 8 bytes (handle 0xC…, id 0x8000_0000 + its id); a weapon
//! with one fitted points to it, so a fitted ash isn't touched.
//!
//! Sites of Grace and bosses are bits in the event flags, which follow the items ever
//! acquired and the tutorial data (see `walk`).
//!
//! The carried list sits a fixed distance after the attributes; storage follows the
//! equipment, the variable-length ammunition list and the face data. Checked against real
//! saves, ClayAmore's ER-Save-Editor and alfizari's Elden-Ring-Save-Editor.

use super::er_equip::{ARMOR, ASHES, TALISMANS, WEAPONS};
use super::er_flags::{BASE_COOKBOOKS, BASE_GRACES, BASE_MAPS, BASE_POOLS, BOSSES, COLOSSEUMS, COOKBOOKS, GRACES, MAPS, SUMMONING_POOLS, WHETBLADES};
use super::er_items::{GESTURES, GOODS};
use super::er_limits::{AMMO_INFO, CONTAINERS, GOODS_INFO};
use super::sekiro_inv::EMPTY;
use crate::tree::int_in;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};

const ENTRY: usize = 12;
const CARRIED_CAP: usize = 0xA80;
const KEY_CAP: usize = 0x180;
const STORAGE_CAP: usize = 0x780;
const STORAGE_KEY_CAP: usize = 0x80;
/// From Vigor to the carried items' count.
const INV_FROM_VIGOR: usize = 0x370;
/// From Vigor to the equipment the character wears (equip data and two copies of it).
const WORN_FROM_VIGOR: usize = 0x24C;
const WORN_LEN: usize = 0x58 + 0x74 + 0x58;
/// From the end of the carried lists: equipped spells, equipped items (quick slots and
/// pouch), gestures, then the ammunition count.
const SPELLS_LEN: usize = 0x74;
const EQUIP_ITEMS_LEN: usize = 0x8C;
const GESTURES_LEN: usize = 0x18;
/// Memorised spells: 14 slots of (spell id, -1), an empty one (-1, 0), then the active slot.
const SPELL_SLOTS: usize = 14;
/// Memory slots every character has; each Memory Stone adds one, up to eight of them.
const BASE_MEMORY: usize = 2;
const MAX_STONES: usize = 8;
const MEMORY_STONE: u32 = 10_030;
/// The gesture list after the storage boxes: one entry per gesture, in order, then this.
const GESTURE_LIST: usize = 0x40;
const GESTURE_PAD: u32 = 0xFFFF_FFFE;
/// The DLC's gestures (by unlocked id).
const DLC_GESTURES: [u32; 4] = [223, 225, 229, 231];
/// After the refill list: equipped items again, physick, a value and the face data.
const EQUIPPED_LEN: usize = 0x9C;
const AFTER_EQUIPPED: usize = 8 + 4 + 0x12F;
const GA_START: usize = 0x20;
const GA_COUNT: usize = 0x1400;
const GOOD: u32 = 0xB000_0000;
/// Bare fists, kept as a weapon.
const UNARMED: u32 = 110_000;
const TALISMAN: u32 = 0xA000_0000;
const ARMOR_ID: u32 = 0x1000_0000;
const ASH_ID: u32 = 0x8000_0000;
const GOOD_ID: u32 = 0x4000_0000;
const TALISMAN_ID: u32 = 0x2000_0000;
/// Most entries in the list of items ever acquired.
const ACQUIRED_CAP: usize = 0x1B58;
/// The flasks of Crimson and Cerulean Tears: an empty and a filled one per upgrade level.
const FLASKS: [std::ops::RangeInclusive<u32>; 2] = [1000..=1025, 1050..=1075];
pub const AFFINITIES: [&str; 13] = ["Standard", "Heavy", "Keen", "Quality", "Fire", "Flame Art", "Lightning", "Sacred", "Magic", "Cold", "Poison", "Blood", "Occult"];
/// Shown as the affinity of weapons that can't have one.
pub const NO_AFFINITY: &str = "\u{2014}";

fn u32_at(d: &[u8], o: usize) -> u32 {
    d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
}

fn put(d: &mut [u8], o: usize, v: u32) {
    d[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

fn entry(d: &[u8], o: usize) -> [u32; 3] {
    [u32_at(d, o), u32_at(d, o + 4), u32_at(d, o + 8)]
}

/// Used entries in a list, or `None` if one doesn't look like an entry.
fn used(d: &[u8], at: usize, cap: usize) -> Option<usize> {
    let mut n = 0;
    for i in 0..cap {
        let e = entry(d, at + i * ENTRY);
        match e[0] >> 28 {
            // The order of what was there before can stay behind.
            0 if e[0] == 0 && e[1] == 0 => {}
            0x8..=0xC => n += 1,
            _ => return None,
        }
    }
    Some(n)
}

/// Does a list's count match its used entries? Some saves count a few more than there are.
fn counts(d: &[u8], count_at: usize, used: usize) -> bool {
    (used..=used + 8).contains(&(u32_at(d, count_at) as usize))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Good,
    Weapon,
    Armor,
    Talisman,
    Ash,
}

impl Kind {
    fn of(handle: u32) -> Option<Kind> {
        Some(match handle >> 28 {
            0xB => Kind::Good,
            0x8 => Kind::Weapon,
            0x9 => Kind::Armor,
            0xA => Kind::Talisman,
            0xC => Kind::Ash,
            _ => return None,
        })
    }
}

/// Names by id and ids by name for one kind; names used twice get their id added.
pub(super) struct Names {
    pub(super) by_id: HashMap<u32, String>,
    pub(super) by_name: HashMap<String, u32>,
    /// "(empty)" first, then every name, sorted.
    pub(super) all: Arc<Vec<String>>,
}

impl Names {
    pub(super) fn new<'a>(items: impl Iterator<Item = (u32, &'a str)> + Clone) -> Names {
        let mut count: HashMap<&str, usize> = HashMap::new();
        for (_, n) in items.clone() {
            *count.entry(n).or_default() += 1;
        }
        let mut by_id = HashMap::new();
        let mut by_name = HashMap::new();
        for (id, n) in items {
            let shown = if count[n] > 1 { format!("{n} (#{id})") } else { n.to_string() };
            by_name.insert(shown.clone(), id);
            by_id.insert(id, shown);
        }
        let mut all: Vec<String> = by_name.keys().cloned().collect();
        all.sort_by_key(|s| s.to_lowercase());
        all.insert(0, EMPTY.into());
        Names { by_id, by_name, all: Arc::new(all) }
    }

    pub(super) fn name(&self, id: u32, what: &str) -> String {
        self.by_id.get(&id).cloned().unwrap_or_else(|| format!("{what} #{id}"))
    }
}

fn names(kind: Kind) -> &'static Names {
    static N: OnceLock<[Names; 5]> = OnceLock::new();
    let n = N.get_or_init(|| {
        [
            Names::new(GOODS.iter().map(|&(i, n)| (i, n))),
            Names::new(WEAPONS.iter().filter(|w| w.0 != UNARMED).map(|&(i, n, _, _)| (i, n))),
            Names::new(ARMOR.iter().map(|&(i, n)| (i, n))),
            Names::new(TALISMANS.iter().map(|&(i, n)| (i, n))),
            Names::new(ASHES.iter().map(|&(i, n)| (i, n))),
        ]
    });
    &n[kind as usize]
}

fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Good => "Item",
        Kind::Weapon => "Weapon",
        Kind::Armor => "Armor",
        Kind::Talisman => "Talisman",
        Kind::Ash => "Ash of War",
    }
}

/// The id of a good by the name the editor shows for it.
#[cfg(test)]
pub fn good_id(name: &str) -> Option<u32> {
    names(Kind::Good).by_name.get(name).copied()
}

/// The most of a good the character can carry, by name.
#[cfg(test)]
pub fn most_carried(name: &str) -> Option<u32> {
    good_id(name).map(|id| most(Kind::Good, id, false))
}

/// A weapon's highest upgrade level and affinity mask, if known.
fn weapon_info(base: u32) -> Option<(Option<u8>, u16)> {
    static W: OnceLock<HashMap<u32, (Option<u8>, u16)>> = OnceLock::new();
    W.get_or_init(|| WEAPONS.iter().map(|&(i, _, m, a)| (i, (m, a))).collect()).get(&base).copied()
}

/// Arrows and bolts, the only weapons that stack.
fn is_ammo(base: u32) -> bool {
    (50_000_000..60_000_000).contains(&base)
}

/// What the game's data says about a good (see `GOODS_INFO`).
#[derive(Clone, Copy, Debug)]
struct Good {
    carried: u32,
    stored: u32,
    place: Place,
    refill: Option<bool>,
    container: Option<usize>,
}

/// The list a good belongs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Items,
    KeyItems,
    /// Never offered as a new item: leftovers, tutorial notes, gestures and the flasks.
    Nowhere,
}

fn good_info(id: u32) -> Option<Good> {
    let i = GOODS_INFO.binary_search_by_key(&id, |g| g.0).ok()?;
    let (_, carried, stored, place, refill, container) = GOODS_INFO[i];
    Some(Good {
        carried: carried.into(),
        stored: stored.into(),
        place: match place {
            0 => Place::Items,
            1 => Place::KeyItems,
            _ => Place::Nowhere,
        },
        refill: match refill {
            0 => None,
            r => Some(r == 2),
        },
        container: (container as usize).checked_sub(1),
    })
}

/// The most of an item (weapons: ammunition) one entry can hold, carried or stored.
fn most(kind: Kind, id: u32, stored: bool) -> u32 {
    let (c, s) = match kind {
        Kind::Good => good_info(id).map_or((999, 999), |g| (g.carried, g.stored)),
        Kind::Weapon if is_ammo(id) => AMMO_INFO.binary_search_by_key(&id, |a| a.0).map_or((99, 600), |i| (AMMO_INFO[i].1.into(), AMMO_INFO[i].2.into())),
        _ => (1, 1),
    };
    if stored { s } else { c }
}

fn is_flask(id: u32) -> bool {
    FLASKS.iter().any(|f| f.contains(&id))
}

/// The affinities a weapon can have, by name ("—" alone when it can't have one).
fn affinity_names(base: Option<u32>) -> Vec<String> {
    let mask = base.and_then(weapon_info).map_or(0, |(_, m)| m);
    let v: Vec<String> = AFFINITIES.iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, a)| a.to_string()).collect();
    if v.is_empty() {
        vec![NO_AFFINITY.into()]
    } else {
        v
    }
}

#[derive(Clone, Debug)]
struct List {
    section: &'static str,
    start: usize,
    cap: usize,
    count_at: usize,
    /// Next equip index, then next acquisition order (shared by carried and key items).
    next_at: usize,
}

/// An entry of the item table.
#[derive(Clone, Copy, Debug)]
struct Ga {
    off: usize,
    len: usize,
    id: u32,
    /// The weapon's own Ash of War (0 or 0xFFFFFFFF for its default skill).
    aow: u32,
}

#[derive(Clone, Debug)]
struct Row {
    list: usize,
    kind: Kind,
    off: usize,
    /// Pointers: item, quantity, level, affinity (the last three only where the kind has them).
    ptrs: [Option<String>; 4],
    /// Handle when the file was read.
    handle: Option<u32>,
    orig_name: String,
    orig_qty: u32,
    ga: Option<Ga>,
    /// Worn, held, or in a quick slot or the pouch.
    equipped: bool,
}

/// An item table laid out the way the game does it, so entries can be added and removed.
#[derive(Clone, Debug)]
struct Table {
    len: usize,
}

/// One grace, boss or gesture: its pointer in the view, the byte in the slot and the bit.
#[derive(Clone, Debug)]
struct Flag {
    ptr: String,
    at: usize,
    bit: u8,
    /// A gesture on the gesture wheel, which stays unlocked.
    on_wheel: bool,
}

/// One memorised spell slot.
#[derive(Clone, Debug)]
struct Spell {
    ptr: String,
    at: usize,
    orig: String,
}

#[derive(Clone, Debug)]
pub struct Inventory {
    lists: Vec<List>,
    rows: Vec<Row>,
    first_leaf: usize,
    vigor: usize,
    table: Option<Table>,
    /// Bytes that can be given up at the end of the slot.
    spare: usize,
    /// The refill list's count.
    refill_at: usize,
    /// The count of the items ever acquired.
    acquired_at: Option<usize>,
    /// Goods the game now keeps with the key items are still among the other items.
    old_places: bool,
    /// Leaves after the rows' (four per row).
    flags: Vec<Flag>,
    /// Leaves after the flags'.
    spells: Vec<Spell>,
    /// Spells the character carries, by name, sorted, "(empty)" first.
    known_spells: Arc<Vec<String>>,
}

/// Unused entries offered for new items of each kind at the end of each list (carried, key,
/// storage), counted back from the end: goods, weapons, armor, talismans, ashes. Saving puts
/// what was picked after the last used entry, as the game does, so these read back empty.
const OFFERED: [[usize; 5]; 3] = [[64, 32, 32, 16, 16], [16, 0, 0, 0, 0], [32, 0, 0, 0, 0]];

fn offered_kind(list: usize, cap: usize, i: usize) -> Option<Kind> {
    let mut end = cap;
    for (k, &n) in [Kind::Good, Kind::Weapon, Kind::Armor, Kind::Talisman, Kind::Ash].iter().zip(&OFFERED[list]) {
        if i < end && i + n >= end {
            return Some(*k);
        }
        end -= n;
    }
    None
}

struct Located {
    lists: Vec<List>,
    /// Handles and ids of what's worn, held and in quick slots.
    equipped: BTreeSet<u32>,
    /// End of the last known section.
    used_end: Option<usize>,
    /// Start of the event flags.
    flags_at: Option<usize>,
    refill_at: usize,
    acquired_at: Option<usize>,
    spells_at: usize,
    /// The gesture wheel (six gestures, each stored one less than its id).
    wheel_at: usize,
    /// The gesture list, when the storage boxes and the sections after them were found.
    gestures_at: Option<usize>,
}

/// Where the lists are, from the offset of Vigor; `None` unless the counts match.
fn locate(d: &[u8], vigor: usize) -> Option<Located> {
    let inv = vigor + INV_FROM_VIGOR;
    let key = inv + 4 + CARRIED_CAP * ENTRY;
    let next = key + 4 + KEY_CAP * ENTRY;
    let end = next + 8;
    if end > d.len()
        || !counts(d, inv, used(d, inv + 4, CARRIED_CAP)?)
        || !counts(d, key, used(d, key + 4, KEY_CAP)?)
    {
        return None;
    }
    let mut lists = vec![
        List { section: "Items", start: inv + 4, cap: CARRIED_CAP, count_at: inv, next_at: next },
        List { section: "Key items", start: key + 4, cap: KEY_CAP, count_at: key, next_at: next },
    ];
    let equip_items = end + SPELLS_LEN;
    let ammo = equip_items + EQUIP_ITEMS_LEN + GESTURES_LEN;
    let n_ammo = u32_at(d, ammo) as usize;
    let equipped_at = ammo + 4 + 8 * n_ammo;
    let mut equipped: BTreeSet<u32> = BTreeSet::new();
    for (at, len) in [(vigor + WORN_FROM_VIGOR, WORN_LEN), (equip_items, EQUIP_ITEMS_LEN), (equipped_at, EQUIPPED_LEN)] {
        for i in 0..len / 4 {
            let v = u32_at(d, at + i * 4);
            if matches!(v >> 28, 0x4 | 0x8 | 0x9 | 0xA | 0xB) {
                equipped.insert(v);
                // Goods may be referred to by id (0x4…) rather than handle.
                if v >> 28 == 0x4 {
                    equipped.insert(GOOD | (v & 0x0FFF_FFFF));
                }
            }
        }
    }
    let st = equipped_at + EQUIPPED_LEN + AFTER_EQUIPPED;
    let st_key = st + 4 + STORAGE_CAP * ENTRY;
    let st_next = st_key + 4 + STORAGE_KEY_CAP * ENTRY;
    let mut used_end = None;
    let mut flags_at = None;
    let mut acquired_at = None;
    let mut gestures_at = None;
    if n_ammo < 0x1000 && st_next + 8 <= d.len() {
        let storage = used(d, st + 4, STORAGE_CAP);
        let storage_key = used(d, st_key + 4, STORAGE_KEY_CAP);
        // The storage boxes are listed only when their entry counts add up. The section after
        // them sits at a fixed place, so the flags are found either way (and checked by `walk`).
        if let (Some(storage), Some(storage_key)) = (storage, storage_key) {
            let counted = counts(d, st, storage) && counts(d, st_key, storage_key);
            if counted {
                lists.push(List { section: "Storage", start: st + 4, cap: STORAGE_CAP, count_at: st, next_at: st_next });
            }
            if let Some((a, f, e)) = walk(d, st_next + 8) {
                flags_at = Some(f);
                acquired_at = Some(a);
                gestures_at = Some(st_next + 8);
                // Adding gear shifts the data after the storage boxes, so it needs them listed.
                used_end = counted.then_some(e);
            }
        }
    }
    // Memorised spells count as equipped, so they can't be swapped away in the item lists.
    for (id, _) in spell_slots(d, end).into_iter().flatten().flatten() {
        equipped.insert(GOOD | id);
    }
    Some(Located { lists, equipped, used_end, flags_at, refill_at: ammo, acquired_at, spells_at: end, wheel_at: equip_items + EQUIP_ITEMS_LEN, gestures_at })
}

fn is_spell(id: u32) -> bool {
    (4000..8000).contains(&id) || (2_004_000..2_008_000).contains(&id)
}

/// The memorised spell slots (id and the second value, `None` when empty), or `None` if one
/// doesn't look like a spell slot.
fn spell_slots(d: &[u8], at: usize) -> Option<Vec<Option<(u32, u32)>>> {
    (0..SPELL_SLOTS)
        .map(|i| match (u32_at(d, at + i * 8), u32_at(d, at + i * 8 + 4)) {
            (u32::MAX, 0) => Some(None),
            (id, u32::MAX) if is_spell(id) => Some(Some((id, u32::MAX))),
            _ => None,
        })
        .collect()
}

/// The gesture list as (offset of the entry, unlocked id, unlocked), or `None` unless every
/// entry is a known gesture, in order, followed only by padding.
fn gesture_list(d: &[u8], at: usize) -> Option<Vec<(usize, u32, bool)>> {
    let mut out: Vec<(usize, u32, bool)> = vec![];
    let mut padding = false;
    for i in 0..GESTURE_LIST {
        let o = at + i * 4;
        let v = u32_at(d, o);
        // 0 is padding too on some slots, except as the first entry (Bow, still locked).
        if v == GESTURE_PAD || (v == 0 && i > 0) {
            padding = true;
            continue;
        }
        let id = v | 1;
        if padding || !GESTURES.iter().any(|g| g.0 == id) || out.last().is_some_and(|l| l.1 >= id) {
            return None;
        }
        out.push((o, id, v & 1 == 1));
    }
    (!out.is_empty()).then_some(out)
}

/// From the end of storage to the end of the last known section, checking the one marker
/// on the way (a value the game always writes as 2 on a used slot). Returns where the items
/// ever acquired and the event flags start, and where the sections end.
fn walk(d: &[u8], mut o: usize) -> Option<(usize, usize, usize)> {
    o += 0x40 * 4; // gestures
    o += 4 + 4 * u32_at(d, o) as usize; // unlocked regions
    o += 0x28 + 1 + 0x40 + 12 + 0x1008 + 0x34; // horse, menu and trophy data
    let acquired = o;
    o += 8 + ACQUIRED_CAP * 16; // items ever acquired
    o += 0x408 + 0x1D; // tutorial data, deaths, online state, play time
    let flags = o;
    o += 0x1B_F99F + 1; // event flags
    for _ in 0..5 {
        o += 4 + u32_at(d, o) as usize;
        if o > d.len() {
            return None;
        }
    }
    o += 0x3D + 0xF; // position
    if u32_at(d, o) != 2 {
        return None;
    }
    o += 4 + 0x2_0000 + 12 + 12 + 0x10 + 8 + 0x20 + 0x32 + 0x80;
    (o <= d.len()).then_some((acquired, flags, o))
}

/// Puts `ids` into the sorted list of items ever acquired. Entries are 16 bytes (id, a flag,
/// a value, zero) up to patch 1.10 and 8 bytes (id, flag) since; the ids only come out in
/// order when read the right way.
fn note_acquired(d: &mut [u8], at: usize, ids: &BTreeSet<u32>) -> Result<(), String> {
    let n = u32_at(d, at) as usize;
    let first = at + 8;
    let read = |d: &[u8], len: usize| -> Option<Vec<u32>> {
        let v: Vec<u32> = (0..n).map(|i| u32_at(d, first + i * len)).collect();
        v.windows(2).all(|w| w[0] < w[1]).then_some(v)
    };
    if n > ACQUIRED_CAP || first + ACQUIRED_CAP * 16 > d.len() {
        return Err(NOT_UNDERSTOOD.into());
    }
    // With one entry or none both readings work; the slot's version settles it.
    let old = n < 2 && u32_at(d, 0) < 200;
    let (len, have) = [16, 8]
        .into_iter()
        .filter(|&l| n >= 2 || (l == 16) == old)
        .find_map(|l| read(d, l).map(|v| (l, v)))
        .ok_or(NOT_UNDERSTOOD)?;
    let new: Vec<u32> = ids.iter().copied().filter(|id| have.binary_search(id).is_err()).collect();
    if have.len() + new.len() > ACQUIRED_CAP {
        return Err("this save's list of items ever acquired is full".into());
    }
    let mut entries: Vec<Vec<u8>> = (0..n).map(|i| d[first + i * len..first + (i + 1) * len].to_vec()).collect();
    for id in &new {
        let mut e = vec![0; len];
        put(&mut e, 0, *id);
        put(&mut e, 4, if len == 16 { 0xFFFF_FF01 } else { 1 });
        entries.push(e);
    }
    entries.sort_by_key(|e| u32_at(e, 0));
    for (i, e) in entries.iter().enumerate() {
        d[first + i * len..first + (i + 1) * len].copy_from_slice(e);
    }
    put(d, at, entries.len() as u32);
    Ok(())
}

const NOT_UNDERSTOOD: &str = "this save's item lists aren't laid out as expected, so nothing was added";

/// The refill list with `add` put in, or `None` if it isn't the sorted list it should be.
fn with_refills(d: &[u8], at: usize, add: &BTreeMap<u32, bool>) -> Option<Vec<u8>> {
    let n = u32_at(d, at) as usize;
    let have: Vec<(u32, u32)> = (0..n).map(|i| (u32_at(d, at + 4 + i * 8), u32_at(d, at + 8 + i * 8))).collect();
    if !have.windows(2).all(|w| w[0].0 < w[1].0) || have.iter().any(|e| e.1 > 1) {
        return None;
    }
    let mut all: BTreeMap<u32, u32> = add.iter().map(|(&id, &on)| (id, on as u32)).collect();
    all.extend(have);
    let mut out = (all.len() as u32).to_le_bytes().to_vec();
    for (id, on) in all {
        out.extend(id.to_le_bytes());
        out.extend(on.to_le_bytes());
    }
    Some(out)
}

fn record_len(handle: u32) -> usize {
    match handle >> 28 {
        0x8 => 21,
        0x9 => 16,
        _ => 8,
    }
}

/// Where the attributes would start, going by the item table before them.
pub fn after_table(d: &[u8]) -> Option<usize> {
    let mut o = GA_START;
    for _ in 0..GA_COUNT {
        o += record_len(u32_at(d, o));
    }
    (o + 0x34 + INV_FROM_VIGOR < d.len()).then_some(o + 0x34)
}

/// The item table's used entries by handle and its length, if it ends where the character
/// data begins.
fn read_table(d: &[u8], vigor: usize) -> Option<(HashMap<u32, Ga>, usize)> {
    if after_table(d) != Some(vigor) {
        return None;
    }
    let mut o = GA_START;
    let mut by_handle = HashMap::new();
    for _ in 0..GA_COUNT {
        let (h, id) = (u32_at(d, o), u32_at(d, o + 4));
        let len = record_len(h);
        if h != 0 {
            let aow = if len == 21 { u32_at(d, o + 16) } else { 0 };
            by_handle.insert(h, Ga { off: o, len, id, aow });
        }
        o += len;
    }
    Some((by_handle, o - GA_START))
}

/// The item table holding `entries`, in the game's order: Ashes of War by index, then every
/// other index. `None` when two entries want the same place.
fn lay_out(entries: &HashMap<u32, Vec<u8>>) -> Option<Vec<u8>> {
    let ashes: BTreeMap<usize, &Vec<u8>> = entries.iter().filter(|(h, _)| *h >> 28 == 0xC).map(|(h, e)| ((h & 0xFFFF) as usize, e)).collect();
    let others: BTreeMap<usize, &Vec<u8>> = entries.iter().filter(|(h, _)| *h >> 28 != 0xC).map(|(h, e)| ((h & 0xFFFF) as usize, e)).collect();
    let clash = ashes.keys().any(|i| others.contains_key(i)) || ashes.len() + others.len() != entries.len();
    if clash || ashes.keys().chain(others.keys()).any(|&i| i >= GA_COUNT) {
        return None;
    }
    const UNUSED: [u8; 8] = [0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF];
    let mut out: Vec<u8> = ashes.values().flat_map(|e| e.iter().copied()).collect();
    for i in (0..GA_COUNT).filter(|i| !ashes.contains_key(i)) {
        out.extend_from_slice(others.get(&i).map_or(&UNUSED[..], |e| e));
    }
    Some(out)
}

fn table_entries(d: &[u8], by_handle: &HashMap<u32, Ga>) -> HashMap<u32, Vec<u8>> {
    by_handle.iter().map(|(&h, g)| (h, d[g.off..g.off + g.len].to_vec())).collect()
}

/// Adds the item sections to `root` (leaves numbered from `first_leaf`).
pub fn build(d: &[u8], vigor: usize, first_leaf: usize, root: &mut Map<String, Value>, editable: &mut HashMap<String, usize>) -> Option<Inventory> {
    let loc = locate(d, vigor)?;
    let table = read_table(d, vigor);
    let mut inv = Inventory {
        lists: loc.lists.clone(),
        rows: vec![],
        first_leaf,
        vigor,
        table: match (&table, loc.used_end) {
            (Some((by_handle, len)), Some(_)) if lay_out(&table_entries(d, by_handle)).is_some_and(|t| t == d[GA_START..GA_START + len]) => Some(Table { len: *len }),
            _ => None,
        },
        spare: loc.used_end.map_or(0, |end| d.len() - end),
        refill_at: loc.refill_at,
        acquired_at: loc.acquired_at,
        old_places: false,
        flags: vec![],
        spells: vec![],
        known_spells: Arc::new(vec![]),
    };
    let ga = table.map(|t| t.0).unwrap_or_default();
    let mut loc = loc;
    // An ash fitted to a weapon stays put.
    loc.equipped.extend(ga.values().filter(|g| g.len == 21 && g.aow != 0 && g.aow != u32::MAX).map(|g| g.aow));
    let mut sections: Vec<(&str, Map<String, Value>)> =
        ["Items", "Key items", "Storage", "Weapons", "Armor", "Talismans", "Ashes of War"].iter().map(|s| (*s, Map::new())).collect();
    for (li, l) in inv.lists.iter().enumerate() {
        for i in 0..l.cap {
            let off = l.start + i * ENTRY;
            let e = entry(d, off);
            let offered = offered_kind(li, l.cap, i);
            let kind = match (Kind::of(e[0]), offered) {
                (Some(k), _) => k,
                (None, Some(k)) if e[0] == 0 => k,
                _ => continue,
            };
            // Goods keep their lists; equipment from every list is gathered by kind.
            let (sec_i, key) = match kind {
                Kind::Good => (li, format!("Slot {}", i + 1)),
                k => {
                    let s = 2 + k as usize;
                    (s, if li == 0 { format!("Slot {}", i + 1) } else { format!("Storage {}", i + 1) })
                }
            };
            if kind != Kind::Good && li == 1 {
                continue; // equipment isn't kept with key items
            }
            let handle = (e[0] != 0).then_some(e[0]);
            let g = handle.and_then(|h| ga.get(&h).copied());
            if matches!(kind, Kind::Weapon | Kind::Armor | Kind::Ash) && handle.is_some() && g.is_none_or(|g| g.id == UNARMED) {
                continue; // not in the item table, or bare fists: leave it alone
            }
            let (name, level, affinity) = match (kind, handle) {
                (_, None) => (EMPTY.to_string(), 0, NO_AFFINITY.to_string()),
                (Kind::Good, Some(h)) | (Kind::Talisman, Some(h)) => (names(kind).name(h & 0x0FFF_FFFF, kind_word(kind)), 0, NO_AFFINITY.to_string()),
                (Kind::Armor | Kind::Ash, Some(_)) => (names(kind).name(g.unwrap().id & 0x0FFF_FFFF, kind_word(kind)), 0, NO_AFFINITY.to_string()),
                (Kind::Weapon, Some(_)) => {
                    let id = g.unwrap().id;
                    let base = id - id % 10_000;
                    let aff = ((id / 100) % 100) as usize;
                    let affinity = if weapon_info(base).is_some_and(|(_, m)| m != 0) { AFFINITIES.get(aff).map_or(NO_AFFINITY, |a| *a) } else { NO_AFFINITY };
                    (names(kind).name(base, "Weapon"), id % 100, affinity.to_string())
                }
            };
            let base = format!("/{}/{key}", sections[sec_i].0);
            let mut slot = Map::new();
            let mut ptrs: [Option<String>; 4] = Default::default();
            slot.insert("Item".into(), Value::from(name.clone()));
            ptrs[0] = Some(format!("{base}/Item"));
            if matches!(kind, Kind::Good | Kind::Weapon) {
                slot.insert("Quantity".into(), Value::from(if handle.is_some() { e[1] } else { 0 }));
                ptrs[1] = Some(format!("{base}/Quantity"));
            }
            if kind == Kind::Weapon {
                slot.insert("Level".into(), Value::from(level));
                slot.insert("Affinity".into(), Value::from(affinity));
                ptrs[2] = Some(format!("{base}/Level"));
                ptrs[3] = Some(format!("{base}/Affinity"));
            }
            sections[sec_i].1.insert(key, Value::Object(slot));
            let r = inv.rows.len();
            for (f, p) in ptrs.iter().enumerate() {
                if let Some(p) = p {
                    editable.insert(p.clone(), first_leaf + r * 4 + f);
                }
            }
            inv.rows.push(Row {
                list: li,
                kind,
                off,
                ptrs,
                handle,
                orig_name: name,
                orig_qty: if handle.is_some() { e[1] } else { 0 },
                ga: g,
                equipped: handle.is_some_and(|h| loc.equipped.contains(&h)),
            });
        }
    }
    inv.old_places = inv.rows.iter().any(|r| r.list == 0 && r.kind == Kind::Good && r.handle.is_some_and(|h| good_info(h & 0x0FFF_FFFF).is_some_and(|g| g.place == Place::KeyItems)));
    for (s, m) in sections {
        if s != "Storage" || inv.lists.len() > 2 {
            root.insert(s.into(), Value::Object(m));
        }
    }
    if let Some(at) = loc.flags_at {
        let leaf0 = first_leaf + inv.rows.len() * 4;
        for (section, list) in [("Sites of Grace", GRACES), ("Bosses defeated", BOSSES), ("Cookbooks", COOKBOOKS), ("Whetblades", WHETBLADES), ("Map fragments", MAPS), ("Summoning pools", SUMMONING_POOLS), ("Colosseums", COLOSSEUMS)] {
            let mut m = Map::new();
            for &(name, off, bit) in list {
                let o = at + off as usize;
                let Some(&b) = d.get(o) else { continue };
                let ptr = format!("/{section}/{}", name.replace('~', "~0").replace('/', "~1"));
                m.insert(name.to_string(), Value::Bool(b & (1 << bit) != 0));
                editable.insert(ptr.clone(), leaf0 + inv.flags.len());
                inv.flags.push(Flag { ptr, at: o, bit, on_wheel: false });
            }
            root.insert(section.into(), Value::Object(m));
        }
    }
    let leaf0 = first_leaf + inv.rows.len() * 4;
    if let Some(list) = loc.gestures_at.and_then(|at| gesture_list(d, at)) {
        // The wheel holds each gesture as one less than its id; an empty place holds -2.
        let wheel: BTreeSet<u32> = (0..6).map(|i| u32_at(d, loc.wheel_at + i * 4).wrapping_add(1)).collect();
        let mut m = Map::new();
        for (o, id, on) in list {
            let Some(&(_, name, can)) = GESTURES.iter().find(|g| g.0 == id) else { continue };
            if !can {
                continue;
            }
            let ptr = format!("/Gestures/{}", name.replace('~', "~0").replace('/', "~1"));
            m.insert(name.to_string(), Value::Bool(on));
            editable.insert(ptr.clone(), leaf0 + inv.flags.len());
            inv.flags.push(Flag { ptr, at: o, bit: 0, on_wheel: on && wheel.contains(&id) });
        }
        root.insert("Gestures".into(), Value::Object(m));
    }
    if let Some(slots) = spell_slots(d, loc.spells_at) {
        let carried: Vec<u32> = inv.lists.iter().take(2).flat_map(|l| (0..l.cap).map(move |i| u32_at(d, l.start + i * ENTRY))).filter(|h| h >> 28 == 0xB).map(|h| h & 0x0FFF_FFFF).collect();
        let stones = inv.lists.get(1).and_then(|l| (0..l.cap).find(|i| u32_at(d, l.start + i * ENTRY) == GOOD | MEMORY_STONE).map(|i| u32_at(d, l.start + i * ENTRY + 4) as usize)).unwrap_or(0);
        let goods = names(Kind::Good);
        // Only spells the editor knows by name, so a pick can always be written.
        let mut known: Vec<String> = carried.iter().filter(|&&id| is_spell(id)).filter_map(|id| goods.by_id.get(id).cloned()).collect::<BTreeSet<_>>().into_iter().collect();
        known.sort_by_key(|s| s.to_lowercase());
        known.insert(0, EMPTY.into());
        inv.known_spells = Arc::new(known);
        // The slots the character has memory for, and any beyond that already hold a spell.
        let last = slots.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
        let shown = (BASE_MEMORY + stones.min(MAX_STONES)).max(last);
        let mut m = Map::new();
        let leaf0 = leaf0 + inv.flags.len();
        for (i, s) in slots.iter().enumerate().take(shown) {
            let name = s.map_or(EMPTY.to_string(), |(id, _)| goods.name(id, "Spell"));
            let key = format!("Slot {}", i + 1);
            let ptr = format!("/Memorised spells/{key}");
            m.insert(key, Value::from(name.clone()));
            editable.insert(ptr.clone(), leaf0 + inv.spells.len());
            inv.spells.push(Spell { ptr, at: loc.spells_at + i * 8, orig: name });
        }
        root.insert("Memorised spells".into(), Value::Object(m));
    }
    Some(inv)
}

/// The Shadow of the Erdtree gestures, by name.
pub fn dlc_gestures() -> impl Iterator<Item = &'static str> {
    GESTURES.iter().filter(|g| DLC_GESTURES.contains(&g.0)).map(|g| g.1)
}

/// The Shadow of the Erdtree graces, by name (the rest are the base game's).
pub fn dlc_graces() -> impl Iterator<Item = &'static str> {
    GRACES[BASE_GRACES..].iter().map(|g| g.0)
}

/// The Shadow of the Erdtree summoning pools, by name.
pub fn dlc_pools() -> impl Iterator<Item = &'static str> {
    SUMMONING_POOLS[BASE_POOLS..].iter().map(|g| g.0)
}

/// The Shadow of the Erdtree cookbooks and map entries, by name.
pub fn dlc_extras() -> impl Iterator<Item = &'static str> {
    COOKBOOKS[BASE_COOKBOOKS..].iter().chain(&MAPS[BASE_MAPS..]).map(|g| g.0)
}

impl Inventory {
    /// (row, field: 0 item, 1 quantity, 2 level, 3 affinity) for one of these leaves.
    fn row(&self, leaf: usize) -> Option<(&Row, usize)> {
        let i = leaf.checked_sub(self.first_leaf)?;
        self.rows.get(i / 4).map(|r| (r, i % 4))
    }

    fn flag(&self, leaf: usize) -> Option<&Flag> {
        let i = leaf.checked_sub(self.first_leaf + self.rows.len() * 4)?;
        self.flags.get(i)
    }

    fn spell(&self, leaf: usize) -> Option<&Spell> {
        let i = leaf.checked_sub(self.first_leaf + self.rows.len() * 4 + self.flags.len())?;
        self.spells.get(i)
    }

    pub fn owns(&self, leaf: usize) -> bool {
        self.row(leaf).is_some() || self.flag(leaf).is_some() || self.spell(leaf).is_some()
    }

    /// Spells in the other memory slots, as the view has them.
    fn other_spells<'a>(&'a self, s: &Spell, view: &'a Value) -> BTreeSet<&'a str> {
        self.spells.iter().filter(|o| o.ptr != s.ptr).filter_map(|o| view.pointer(&o.ptr).and_then(Value::as_str)).filter(|n| *n != EMPTY).collect()
    }

    fn get<'a>(row: &Row, view: &'a Value, f: usize) -> Option<&'a Value> {
        row.ptrs[f].as_ref().and_then(|p| view.pointer(p))
    }

    fn id_of(kind: Kind, name: &str) -> Option<u32> {
        names(kind).by_name.get(name).copied()
    }

    pub fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if let Some(f) = self.flag(leaf) {
            let on = v.as_bool().ok_or_else(|| "tick or untick it".to_string())?;
            if f.on_wheel && !on {
                return Err("this gesture is on your gesture wheel \u{2014} take it off in the game first".into());
            }
            return Ok(());
        }
        if let Some(s) = self.spell(leaf) {
            let name = v.as_str().ok_or("pick a spell from the list")?;
            if name != s.orig && !self.known_spells.iter().any(|k| k == name) {
                return Err(format!("you don't carry \u{201C}{name}\u{201D} \u{2014} only spells you have can be memorised"));
            }
            return Ok(());
        }
        let (row, f) = self.row(leaf).ok_or("unknown value")?;
        match f {
            // The item's own limit depends on what the entry holds by then: see `check_with`.
            1 => return int_in(v, 0, 999.max(row.orig_qty.into()), "Quantity").map(|_| ()),
            2 => return int_in(v, 0, 25, "Level").map(|_| ()),
            3 => {
                let had = row.ga.map(|g| AFFINITIES.get(((g.id / 100) % 100) as usize).copied().unwrap_or(NO_AFFINITY));
                if row.ga.is_some_and(|g| g.aow != 0 && g.aow != u32::MAX) && v.as_str() != had {
                    return Err("this weapon has an Ash of War on it, which sets its affinity \u{2014} change it in the game".into());
                }
                return Ok(());
            }
            _ => {}
        }
        let name = v.as_str().ok_or("pick an item from the list")?;
        let what = kind_word(row.kind).to_lowercase();
        if name != row.orig_name && name != EMPTY && Self::id_of(row.kind, name).is_none() {
            return Err(format!("\u{201C}{name}\u{201D} isn't an Elden Ring {what}"));
        }
        if row.equipped && name != row.orig_name {
            return Err(format!("this {what} is equipped or in a quick slot \u{2014} take it off in the game first"));
        }
        if row.kind == Kind::Weapon && name != row.orig_name && row.ga.is_some_and(|g| g.aow != 0 && g.aow != u32::MAX) {
            return Err("this weapon has an Ash of War on it \u{2014} take it off in the game first".into());
        }
        // Ammunition both carried and stored can share one item table entry.
        if name != row.orig_name && name != EMPTY && self.rows.iter().any(|r| r.off != row.off && r.ga.is_some() && r.handle == row.handle) {
            return Err("this ammunition is both carried and stored \u{2014} pick the new kind in an empty slot instead".into());
        }
        if name == EMPTY && row.handle.is_some() && !self.removable(row) {
            return Err(format!("this {what} can't be removed here"));
        }
        if name != EMPTY && row.handle.is_none() && matches!(row.kind, Kind::Weapon | Kind::Armor | Kind::Ash) && self.table.is_none() {
            return Err("new weapons, armor and Ashes of War can't be added to this save".into());
        }
        if row.kind == Kind::Good && name != row.orig_name && row.handle.is_some_and(|h| is_flask(h & 0x0FFF_FFFF)) {
            return Err("a flask can't be swapped for something else".into());
        }
        if name != row.orig_name && name != EMPTY && Self::id_of(row.kind, name).is_some_and(|id| !self.offers(row, id)) {
            return Err(format!("\u{201C}{name}\u{201D} can't be put in {}", self.lists[row.list].section));
        }
        Ok(())
    }

    /// Can this entry be emptied? Key items and flasks stay.
    fn removable(&self, row: &Row) -> bool {
        if matches!(row.kind, Kind::Weapon | Kind::Armor | Kind::Ash) && self.table.is_none() {
            return false;
        }
        row.list != 1 && (row.kind != Kind::Good || row.handle.is_some_and(|h| good_info(h & 0x0FFF_FFFF).is_some_and(|g| g.place == Place::Items)))
    }

    /// Does the game keep this item in the row's list?
    fn offers(&self, row: &Row, id: u32) -> bool {
        if row.kind != Kind::Good {
            return true;
        }
        let Some(g) = good_info(id) else { return false };
        match row.list {
            0 => g.place == Place::Items || (g.place == Place::KeyItems && self.old_places),
            1 => g.place == Place::KeyItems,
            _ => g.stored > 0 && (g.place == Place::Items || (g.place == Place::KeyItems && self.old_places)),
        }
    }

    /// What the other entries of this kind hold, and the list each is in: goods, talismans and
    /// ammunition are carried and stored once each; other gear can repeat.
    fn elsewhere<'a>(&'a self, row: &Row, view: &'a Value) -> BTreeMap<&'a str, usize> {
        self.rows
            .iter()
            .filter(|r| (r.list == 2) == (row.list == 2) && r.kind == row.kind && r.off != row.off)
            .filter_map(|r| Self::get(r, view, 0).and_then(Value::as_str).map(|n| (n, r.list)))
            .filter(|(n, _)| match row.kind {
                Kind::Good | Kind::Talisman => *n != EMPTY,
                Kind::Weapon => Self::id_of(Kind::Weapon, n).is_some_and(is_ammo),
                Kind::Armor | Kind::Ash => false,
            })
            .collect()
    }

    /// The most this row can hold of the item called `name`, and why when a pot or bottle
    /// is what runs out.
    fn room(&self, row: &Row, name: &str, view: &Value) -> (u32, Option<&'static str>) {
        let same = name == row.orig_name;
        let Some(id) = Self::id_of(row.kind, name) else { return (row.orig_qty.max(999), None) };
        let mut max = most(row.kind, id, row.list == 2);
        let mut lacking = None;
        if let Some(c) = good_info(id).filter(|_| row.kind == Kind::Good && row.list < 2).and_then(|g| g.container) {
            let count = |pick: &dyn Fn(u32) -> bool| -> u32 {
                self.rows
                    .iter()
                    .filter(|r| r.kind == Kind::Good && r.list < 2 && r.off != row.off)
                    .filter(|r| Self::get(r, view, 0).and_then(Value::as_str).and_then(|n| Self::id_of(Kind::Good, n)).is_some_and(pick))
                    .filter_map(|r| Self::get(r, view, 1).and_then(Value::as_u64))
                    .sum::<u64>() as u32
            };
            let left = count(&|id| id == CONTAINERS[c]).saturating_sub(count(&|id| good_info(id).is_some_and(|g| g.container == Some(c))));
            if left < max {
                max = left;
                lacking = Some(["Cracked Pots", "Ritual Pots", "Perfume Bottles", "Hefty Cracked Pots"][c]);
            }
        }
        // More than the limit is kept when the save already has it.
        (if same { max.max(row.orig_qty) } else { max }, lacking)
    }

    /// `check`, plus the limits that depend on the other values.
    pub fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        let Some((row, f)) = self.row(leaf) else { return Ok(()) };
        match f {
            0 => {
                let name = v.as_str().unwrap_or(EMPTY);
                let now = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
                if name != now && row.kind == Kind::Good && row.list < 2 && self.spells.iter().any(|s| now != EMPTY && view.pointer(&s.ptr).and_then(Value::as_str) == Some(now)) {
                    return Err(format!("\u{201C}{now}\u{201D} is memorised \u{2014} take it out of its memory slot first"));
                }
                if name != EMPTY && name != now {
                    if let Some(&l) = self.elsewhere(row, view).get(name) {
                        return Err(format!("{} already has {name} \u{2014} change its quantity instead", self.lists[l].section));
                    }
                }
                if name != EMPTY && name != row.orig_name {
                    if let (0, Some(c)) = self.room(row, name, view) {
                        return Err(format!("you need more {c} to carry this"));
                    }
                }
                Ok(())
            }
            1 => {
                let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
                if name == EMPTY {
                    return Ok(());
                }
                match self.room(row, name, view) {
                    (max, Some(c)) if v.as_u64().is_some_and(|n| n > max.max(1) as u64) => Err(format!("you have {c} for {max} of these")),
                    (max, _) => int_in(v, 0, max.max(1).into(), "Quantity").map(|_| ()),
                }
            }
            _ => Ok(()),
        }
    }

    /// Adding, removing or swapping an item moves things, so the saved file reads back with
    /// new items in other slots.
    pub fn reshapes(&self, leaf: usize) -> bool {
        self.row(leaf).is_some_and(|(r, f)| f == 0 || r.handle.is_none())
    }

    /// Keeps a row consistent: an empty slot holds nothing; a weapon's level and affinity
    /// stay within what it can have.
    pub fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let Some((row, _)) = self.row(leaf) else { return vec![] };
        let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
        let empty = name == EMPTY;
        let mut out = vec![];
        let mut set = |f: usize, v: Value| {
            if let Some(p) = &row.ptrs[f] {
                if view.pointer(p) != Some(&v) {
                    out.push((p.clone(), v));
                }
            }
        };
        let qty = Self::get(row, view, 1).and_then(Value::as_u64).unwrap_or(0);
        match row.kind {
            Kind::Good => set(1, Value::from(if empty { 0 } else { qty.clamp(1, self.room(row, name, view).0.max(1) as u64) })),
            Kind::Weapon => {
                let base = Self::id_of(Kind::Weapon, name).or_else(|| (name == row.orig_name).then(|| row.ga.map(|g| g.id - g.id % 10_000)).flatten());
                let ammo = base.is_some_and(is_ammo);
                set(1, Value::from(if empty { 0 } else if ammo { qty.clamp(1, self.room(row, name, view).0.max(1) as u64) } else { 1 }));
                let level = Self::get(row, view, 2).and_then(Value::as_u64).unwrap_or(0);
                let max = match base.and_then(weapon_info) {
                    Some((Some(m), _)) => m as u64,
                    // Unknown: keep the level it had.
                    _ if name == row.orig_name => row.ga.map_or(0, |g| (g.id % 100) as u64),
                    _ => 0,
                };
                set(2, Value::from(if empty { 0 } else { level.min(max) }));
                let allowed = affinity_names(if empty { None } else { base });
                let aff = Self::get(row, view, 3).and_then(Value::as_str).unwrap_or(NO_AFFINITY);
                if !allowed.iter().any(|a| a == aff) {
                    set(3, Value::from(allowed[0].clone()));
                }
            }
            _ => {}
        }
        out
    }

    pub fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        if let Some(s) = self.spell(leaf) {
            let taken = self.other_spells(s, view);
            let mut all: Vec<String> = self.known_spells.iter().filter(|n| !taken.contains(n.as_str())).cloned().collect();
            if s.orig != EMPTY && !all.contains(&s.orig) {
                all.insert(1, s.orig.clone());
            }
            return Some(Arc::new(all));
        }
        let (row, f) = self.row(leaf)?;
        match f {
            0 => {}
            3 => {
                let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
                let base = Self::id_of(Kind::Weapon, name).or_else(|| (name == row.orig_name).then(|| row.ga.map(|g| g.id - g.id % 10_000)).flatten());
                return Some(Arc::new(affinity_names(if name == EMPTY { None } else { base })));
            }
            _ => return None,
        }
        let taken = self.elsewhere(row, view);
        if row.kind == Kind::Good && row.handle.is_some_and(|h| is_flask(h & 0x0FFF_FFFF)) {
            return Some(Arc::new(vec![row.orig_name.clone()]));
        }
        let known = names(row.kind);
        let mut all: Vec<String> =
            known.all.iter().filter(|n| !taken.contains_key(n.as_str())).filter(|n| **n == EMPTY || **n == row.orig_name || self.offers(row, known.by_name[n.as_str()])).cloned().collect();
        if row.handle.is_some() && !self.removable(row) {
            all.retain(|n| n != EMPTY);
        }
        if row.orig_name != EMPTY && Self::id_of(row.kind, &row.orig_name).is_none() {
            all.insert(0, row.orig_name.clone());
        }
        Some(Arc::new(all))
    }

    /// Writes the changed rows (and the lists' counters) into `out`; adding or removing a
    /// weapon or armor resizes the item table.
    pub fn write(&self, out: &mut Vec<u8>, view: &Value, changes: &[(usize, Value)]) -> Result<(), String> {
        // Flags first: resizing the item table below moves them along with everything else.
        for (leaf, _) in changes {
            if let Some(f) = self.flag(*leaf) {
                let on = view.pointer(&f.ptr).and_then(Value::as_bool).unwrap_or(false);
                if on {
                    out[f.at] |= 1 << f.bit;
                } else {
                    out[f.at] &= !(1 << f.bit);
                }
            }
            if let Some(s) = self.spell(*leaf) {
                let name = view.pointer(&s.ptr).and_then(Value::as_str).unwrap_or(EMPTY);
                if name != EMPTY && self.other_spells(s, view).contains(name) {
                    return Err(format!("\u{201C}{name}\u{201D} is already memorised \u{2014} pick another spell"));
                }
                let (id, second) = if name == EMPTY {
                    (u32::MAX, 0)
                } else {
                    let id = Self::id_of(Kind::Good, name).filter(|&id| is_spell(id)).ok_or_else(|| format!("\u{201C}{name}\u{201D} isn't an Elden Ring spell"))?;
                    (id, u32::MAX)
                };
                put(out, s.at, id);
                put(out, s.at + 4, second);
            }
        }
        let touched: BTreeSet<usize> = changes.iter().filter_map(|(l, _)| l.checked_sub(self.first_leaf).map(|i| i / 4)).filter(|&r| r < self.rows.len()).collect();
        if touched.is_empty() {
            return Ok(());
        }
        let mut pending = Pending::default();
        let mut swapped = vec![];
        for r in touched {
            let row = &self.rows[r];
            let what = kind_word(row.kind).to_lowercase();
            let id = self.wanted(row, view)?;
            let qty = match row.kind {
                Kind::Good | Kind::Weapon => (Self::get(row, view, 1).and_then(Value::as_u64).unwrap_or(1) as u32).max(1),
                _ => 1,
            };
            let o = row.off;
            match (row.handle, id) {
                (None, None) => {}
                (Some(h), None) => {
                    out[o..o + ENTRY].fill(0);
                    let at = self.lists[row.list].count_at;
                    let n = u32_at(out, at).saturating_sub(1);
                    put(out, at, n);
                    if row.ga.is_some() {
                        pending.gone.push(h);
                    }
                }
                (None, Some(id)) => pending.new.push((row, id, qty)),
                (Some(h), Some(id)) => match (row.kind, row.ga) {
                    (Kind::Weapon | Kind::Armor | Kind::Ash, Some(g)) => {
                        put(out, g.off + 4, id);
                        if row.kind == Kind::Weapon {
                            put(out, o + 4, qty);
                        }
                        if id != g.id {
                            pending.note(row.kind, id);
                        }
                    }
                    (Kind::Good | Kind::Talisman, _) => {
                        let nh = if row.kind == Kind::Good { GOOD } else { TALISMAN } | id;
                        if nh != h {
                            put(out, o, nh);
                            swapped.push((row, nh));
                            pending.note(row.kind, id);
                        }
                        if row.kind == Kind::Good {
                            put(out, o + 4, qty);
                        }
                    }
                    _ => return Err(format!("this {what} isn't in the item table")),
                },
            }
        }
        // An entry another list still uses stays.
        pending.gone.retain(|&h| !self.lists.iter().any(|l| (0..l.cap).any(|k| u32_at(out, l.start + k * ENTRY) == h)));
        let table = self.place(out, &mut pending)?;
        for (row, handle) in swapped {
            self.once(out, row, handle)?;
        }
        if let Some(at) = self.acquired_at {
            note_acquired(out, at, &pending.acquired)?;
        } else if pending.new.iter().any(|(r, _, _)| matches!(r.kind, Kind::Weapon | Kind::Armor | Kind::Ash)) {
            return Err(NOT_UNDERSTOOD.into());
        }
        // A memorised spell has to stay among the items (checked before the table moves them).
        for s in &self.spells {
            let name = view.pointer(&s.ptr).and_then(Value::as_str).unwrap_or(EMPTY);
            let Some(id) = Self::id_of(Kind::Good, name).filter(|_| self.known_spells.iter().any(|k| k == name)) else { continue };
            let carried = self.lists.iter().take(2).any(|l| (0..l.cap).any(|k| u32_at(out, l.start + k * ENTRY) == GOOD | id));
            if !carried {
                return Err(format!("\u{201C}{name}\u{201D} is memorised \u{2014} take it out of its memory slot before removing it"));
            }
        }
        // Last, the two sections that change length, the later one first. The slot keeps its
        // size: unused bytes at the end make up the difference.
        let len = out.len();
        let mut spare = self.spare;
        let old = 4 + 8 * u32_at(out, self.refill_at) as usize;
        let mut vigor = self.vigor;
        if let Some(t) = table {
            let was = self.table.as_ref().map_or(0, |t| t.len);
            if t.len() > was + spare {
                return Err("there's no room left in this save for more weapons and armor".into());
            }
            spare = spare + was - t.len();
            vigor = vigor + t.len() - was;
            // A save with no room left for a refill entry goes without: that only means the
            // item isn't topped up from storage until the game lists it itself.
            self.refill(out, &pending, old, spare);
            out.splice(GA_START..GA_START + was, t);
        } else {
            self.refill(out, &pending, old, spare);
        }
        out.resize(len, 0);
        self.confirm(out, vigor, view)
    }

    fn refill(&self, out: &mut Vec<u8>, pending: &Pending, old: usize, spare: usize) {
        if let Some(list) = with_refills(out, self.refill_at, &pending.refills).filter(|l| l.len() <= old + spare) {
            out.splice(self.refill_at..self.refill_at + old, list);
        }
    }

    /// The id a row should hold: the good's, talisman's or armor's own, or a weapon's with its
    /// level and affinity, as the item table has it. `None` when it's empty.
    fn wanted(&self, row: &Row, view: &Value) -> Result<Option<u32>, String> {
        let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
        if name == EMPTY {
            return Ok(None);
        }
        let id = match (row.handle, row.ga) {
            (Some(_), Some(g)) if name == row.orig_name && row.kind == Kind::Weapon => g.id - g.id % 10_000,
            (Some(_), Some(g)) if name == row.orig_name => return Ok(Some(g.id)),
            (Some(h), None) if name == row.orig_name => h & 0x0FFF_FFFF,
            _ => Self::id_of(row.kind, name).ok_or_else(|| format!("\u{201C}{name}\u{201D} isn't an Elden Ring {}", kind_word(row.kind).to_lowercase()))?,
        };
        Ok(Some(match row.kind {
            Kind::Weapon => {
                let level = Self::get(row, view, 2).and_then(Value::as_u64).unwrap_or(0) as u32;
                let aff = Self::get(row, view, 3).and_then(Value::as_str).unwrap_or(NO_AFFINITY);
                id + AFFINITIES.iter().position(|a| *a == aff).unwrap_or(0) as u32 * 100 + level
            }
            Kind::Armor => ARMOR_ID | id,
            Kind::Ash => ASH_ID | id,
            Kind::Good | Kind::Talisman => id,
        }))
    }

    /// Refuses more than one entry of a good or talisman in the same list.
    fn once(&self, d: &[u8], row: &Row, handle: u32) -> Result<(), String> {
        let l = &self.lists[row.list];
        if (0..l.cap).filter(|k| u32_at(d, l.start + k * ENTRY) == handle).count() > 1 {
            let name = names(row.kind).name(handle & 0x0FFF_FFFF, kind_word(row.kind));
            return Err(format!("{} already has {name} \u{2014} change its quantity instead", l.section));
        }
        Ok(())
    }

    /// Writes the new items into their lists, and returns the item table when it changed.
    fn place(&self, out: &mut [u8], pending: &mut Pending) -> Result<Option<Vec<u8>>, String> {
        let geared = |k: Kind| matches!(k, Kind::Weapon | Kind::Armor | Kind::Ash);
        let mut entries = match &self.table {
            Some(_) if !pending.gone.is_empty() || pending.new.iter().any(|n| geared(n.0.kind)) => {
                let (by_handle, _) = read_table(out, self.vigor).ok_or(NOT_UNDERSTOOD)?;
                Some(table_entries(out, &by_handle))
            }
            _ => None,
        };
        if let Some(e) = &mut entries {
            for h in &pending.gone {
                e.remove(h);
            }
        }
        // The game writes the part above the index alike for a run of entries: go on with it.
        let part = entries.as_ref().and_then(|e| e.keys().map(|h| h & 0x00FF_0000).max()).unwrap_or(0x0080_0000);
        let mut used: BTreeSet<u32> = entries.iter().flat_map(|e| e.keys()).map(|h| h & 0xFFFF).collect();
        let doubled = self.doubled(out);
        for (row, id, qty) in std::mem::take(&mut pending.new) {
            let handle = match row.kind {
                Kind::Good => GOOD | id,
                Kind::Talisman => TALISMAN | id,
                k => {
                    let e = entries.as_mut().ok_or(NOT_UNDERSTOOD)?;
                    let index = (0..GA_COUNT as u32).find(|i| !used.contains(i)).ok_or("the item table is full")?;
                    used.insert(index);
                    let h = part
                        | index
                        | match k {
                            Kind::Weapon => 0x8000_0000,
                            Kind::Armor => 0x9000_0000,
                            _ => 0xC000_0000,
                        };
                    let mut entry = vec![0; record_len(h)];
                    put(&mut entry, 0, h);
                    put(&mut entry, 4, id);
                    e.insert(h, entry);
                    h
                }
            };
            let l = &self.lists[row.list];
            let free = |k: &usize| u32_at(out, l.start + k * ENTRY) == 0;
            let after = (0..l.cap).rfind(|k| !free(k)).map_or(0, |k| k + 1);
            let slot = (after..l.cap).chain(0..after).find(free).ok_or_else(|| format!("{} is full", l.section))?;
            let (equip, order) = (u32_at(out, l.next_at), u32_at(out, l.next_at + 4));
            let o = l.start + slot * ENTRY;
            put(out, o, handle);
            put(out, o + 4, qty);
            put(out, o + 8, if doubled { order * 2 } else { order });
            put(out, l.next_at + 4, order + 1);
            // Counts on from the key items before the list; adding a key item leaves it alone.
            let first = if row.list == 2 { STORAGE_KEY_CAP } else { KEY_CAP };
            if row.list != 1 {
                put(out, l.next_at, equip.max((first + slot) as u32));
            }
            let n = u32_at(out, l.count_at) + 1;
            put(out, l.count_at, n);
            if matches!(row.kind, Kind::Good | Kind::Talisman) {
                self.once(out, row, handle)?;
            }
            pending.note(row.kind, id);
        }
        entries.map(|e| lay_out(&e).ok_or_else(|| NOT_UNDERSTOOD.to_string())).transpose()
    }

    /// Do the lists hold twice the acquisition order? Some entry is past the next one then.
    fn doubled(&self, d: &[u8]) -> bool {
        u32_at(d, 0) >= 200
            || self.lists.iter().any(|l| {
                let next = u32_at(d, l.next_at + 4);
                (0..l.cap).any(|k| u32_at(d, l.start + k * ENTRY) != 0 && u32_at(d, l.start + k * ENTRY + 8) > next)
            })
    }

    /// Reads the lists back and makes sure they hold what was asked for: new items land in
    /// other slots than the ones they were picked in, so the usual comparison can't tell.
    fn confirm(&self, out: &[u8], vigor: usize, view: &Value) -> Result<(), String> {
        let mut root = Map::new();
        let back = build(out, vigor, 0, &mut root, &mut HashMap::new()).ok_or(NOT_UNDERSTOOD)?;
        let root = Value::Object(root);
        let held = |inv: &Inventory, view: &Value| {
            let mut v: Vec<String> = inv
                .rows
                .iter()
                .filter(|r| Self::get(r, view, 0).is_some_and(|n| n != EMPTY))
                .map(|r| format!("{} {:?} {:?}", r.list, r.kind, (0..4).map(|f| Self::get(r, view, f)).collect::<Vec<_>>()))
                .collect();
            v.sort();
            v
        };
        if back.lists.len() != self.lists.len() || held(&back, &root) != held(self, view) {
            return Err(NOT_UNDERSTOOD.into());
        }
        Ok(())
    }
}

/// What a save has to register once every row was looked at.
#[derive(Default)]
struct Pending<'a> {
    /// Items to add: the row they were picked in, the id and the quantity.
    new: Vec<(&'a Row, u32, u32)>,
    /// Handles of item table entries to give up.
    gone: Vec<u32>,
    acquired: BTreeSet<u32>,
    refills: BTreeMap<u32, bool>,
}

impl Pending<'_> {
    /// An item the character may not have had before (ids as in the item table).
    fn note(&mut self, kind: Kind, id: u32) {
        let good = if kind == Kind::Good { good_info(id) } else { None };
        self.acquired.insert(match kind {
            Kind::Good => GOOD_ID | id,
            Kind::Talisman => TALISMAN_ID | id,
            _ => id,
        });
        if let Some(on) = good.and_then(|g| g.refill) {
            self.refills.insert(GOOD_ID | id, on);
        } else if kind == Kind::Weapon && is_ammo(id) {
            self.refills.insert(id, true);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// From Vigor to the storage's counters, with an empty refill list.
    const STORAGE_NEXT_FROM_VIGOR: usize = INV_FROM_VIGOR
        + 4 + CARRIED_CAP * ENTRY + 4 + KEY_CAP * ENTRY + 8
        + SPELLS_LEN + EQUIP_ITEMS_LEN + GESTURES_LEN + 4
        + EQUIPPED_LEN + AFTER_EQUIPPED
        + 4 + STORAGE_CAP * ENTRY + 4 + STORAGE_KEY_CAP * ENTRY;

    /// Lays out empty lists after Vigor at `vigor` with `ammo` arrows registered.
    pub fn blank(d: &mut [u8], vigor: usize, ammo: u32) {
        let inv = vigor + INV_FROM_VIGOR;
        let next = inv + 4 + CARRIED_CAP * ENTRY + 4 + KEY_CAP * ENTRY;
        put(d, next, 10);
        put(d, next + 4, 100);
        put(d, vigor + STORAGE_NEXT_FROM_VIGOR + 8 * ammo as usize, 0x80);
        put(d, vigor + STORAGE_NEXT_FROM_VIGOR + 8 * ammo as usize + 4, 100);
        let ammo_at = next + 8 + SPELLS_LEN + EQUIP_ITEMS_LEN + GESTURES_LEN;
        put(d, ammo_at, ammo);
    }

    /// An item table of unused entries and `weapons` (handle, id), ending where the
    /// character data at the returned Vigor offset starts; the slot's end marker is set.
    pub fn with_table(d: &mut Vec<u8>, weapons: &[(u32, u32)]) -> usize {
        let entries = weapons
            .iter()
            .map(|&(h, id)| {
                let mut e = vec![0; 21];
                put(&mut e, 0, h);
                put(&mut e, 4, id);
                (h, e)
            })
            .collect();
        let t = lay_out(&entries).unwrap();
        d[GA_START..GA_START + t.len()].copy_from_slice(&t);
        GA_START + t.len() + 0x34
    }

    /// Writes the "2" that `walk_to_end` checks (after the lists are laid out).
    pub fn mark_end(d: &mut [u8], vigor: usize) {
        let loc = locate(d, vigor).unwrap();
        let st = &loc.lists[2];
        let mut o = st.next_at + 8 + 0x40 * 4;
        o += 4 + 4 * u32_at(d, o) as usize;
        o += 0x28 + 1 + 0x40 + 12 + 0x1008 + 0x34 + 8 + 0x1B58 * 16 + 0x408 + 0x1D + 0x1B_F99F + 1;
        for _ in 0..5 {
            o += 4 + u32_at(d, o) as usize;
        }
        o += 0x3D + 0xF;
        put(d, o, 2);
    }

    /// Adds goods `id` to list 0 (carried), 1 (key) or 2 (storage) at `slot`.
    pub fn add(d: &mut [u8], vigor: usize, list: usize, slot: usize, id: u32, qty: u32) {
        add_handle(d, vigor, list, slot, GOOD | id, qty);
    }

    pub fn add_handle(d: &mut [u8], vigor: usize, list: usize, slot: usize, handle: u32, qty: u32) {
        let l = &locate(d, vigor).unwrap().lists[list];
        let o = l.start + slot * ENTRY;
        put(d, o, handle);
        put(d, o + 4, qty);
        put(d, o + 8, 50 + slot as u32);
        put(d, l.count_at, u32_at(d, l.count_at) + 1);
    }

    /// Puts goods `id` in the first quick slot.
    pub fn quick(d: &mut [u8], vigor: usize, id: u32) {
        let next = vigor + INV_FROM_VIGOR + 4 + CARRIED_CAP * ENTRY + 4 + KEY_CAP * ENTRY;
        put(d, next + 8 + SPELLS_LEN, 0x4000_0000 | id);
    }

    /// Wears the item with this handle (first right-hand weapon slot).
    pub fn wear(d: &mut [u8], vigor: usize, handle: u32) {
        put(d, vigor + WORN_FROM_VIGOR + 4, handle);
    }

    /// Where the memorised spells, the gesture wheel and the gesture list start.
    pub fn spells_wheel_gestures(d: &[u8], vigor: usize) -> (usize, usize, Option<usize>) {
        let l = locate(d, vigor).unwrap();
        (l.spells_at, l.wheel_at, l.gestures_at)
    }

    /// The ids in the list of items ever acquired.
    pub fn acquired(d: &[u8], vigor: usize) -> Vec<u32> {
        let at = locate(d, vigor).unwrap().acquired_at.unwrap();
        let len = if u32_at(d, 0) < 200 { 16 } else { 8 };
        (0..u32_at(d, at) as usize).map(|i| u32_at(d, at + 8 + i * len)).collect()
    }

    pub fn refills(d: &[u8], vigor: usize) -> Vec<(u32, u32)> {
        let at = locate(d, vigor).unwrap().refill_at;
        (0..u32_at(d, at) as usize).map(|i| (u32_at(d, at + 4 + i * 8), u32_at(d, at + 8 + i * 8))).collect()
    }

    /// Adds, swaps and removes on every slot in SAVE_EDITOR_SLOTS, written to SAVE_EDITOR_OUT.
    #[test]
    #[ignore]
    fn real_slot_edits() {
        let (dir, to) = (std::env::var("SAVE_EDITOR_SLOTS").unwrap(), std::env::var("SAVE_EDITOR_OUT").unwrap());
        std::thread::scope(|sc| {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let to = to.clone();
                sc.spawn(move || {
                    let raw = std::fs::read(e.path()).unwrap();
                    let Ok(mut doc) = crate::fmt::fromsoft::parse(&raw) else { return println!("{:?} not opened", e.path()) };
                    assert_eq!(doc.to_bytes().unwrap(), raw);
                    let mut log = vec![];
                    let mut set = |doc: &mut crate::tree::TreeDoc, p: String, v: Value| log.push(format!("{p}={v}: {:?}", doc.set(&p, v.clone()).err()));
                    for (sec, picks) in [
                        ("Weapons", vec!["Milady", "Arrow", "Uchigatana", "Moonveil"]),
                        ("Armor", vec!["Fur Raiment", "Vagabond Knight Helm"]),
                        ("Talismans", vec!["Radagon Icon"]),
                        ("Ashes of War", vec!["Bloodhound's Step"]),
                        ("Items", vec!["Rune Arc", "Lord's Rune", "Throwing Dagger", "Fire Pot"]),
                        ("Key items", vec!["Stonesword Key", "Cracked Pot"]),
                        ("Storage", vec!["Rune Arc", "Lord's Rune"]),
                    ] {
                        let Some(Value::Object(m)) = doc.view.get(sec).cloned() else { continue };
                        let mut free = m.iter().filter(|(_, v)| v["Item"] == EMPTY).map(|(k, _)| k.clone());
                        for p in picks {
                            let Some(k) = free.next() else { break };
                            set(&mut doc, format!("/{sec}/{k}/Item"), p.into());
                            if sec == "Weapons" {
                                set(&mut doc, format!("/{sec}/{k}/Level"), 10.into());
                            }
                            set(&mut doc, format!("/{sec}/{k}/Quantity"), 7.into());
                        }
                        // Take the third item away if it can be.
                        if let Some((k, _)) = m.iter().filter(|(_, v)| v["Item"] != EMPTY).nth(2) {
                            set(&mut doc, format!("/{sec}/{k}/Item"), EMPTY.into());
                        }
                        if let (Some((k, _)), "Weapons") = (m.iter().find(|(_, v)| v["Item"] != EMPTY), sec) {
                            set(&mut doc, format!("/{sec}/{k}/Level"), 3.into());
                        }
                    }
                    let name = e.file_name().to_string_lossy().to_string();
                    match doc.to_bytes() {
                        Ok(out) => {
                            assert!(doc.agrees_with(&crate::fmt::fromsoft::parse(&out).unwrap()));
                            std::fs::write(format!("{to}/{name}"), out).unwrap();
                            println!("{name} ok\n   {}", log.iter().filter(|l| !l.ends_with(": None")).cloned().collect::<Vec<_>>().join("\n   "));
                        }
                        Err(e) => println!("{name} FAILED {e}\n   {}", log.join("\n   ")),
                    }
                });
            }
        });
    }

    #[test]
    fn goods_info_is_complete_and_sorted() {
        assert!(GOODS_INFO.windows(2).all(|w| w[0].0 < w[1].0) && AMMO_INFO.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(GOODS.iter().all(|g| good_info(g.0).is_some()));
        assert!(WEAPONS.iter().filter(|w| is_ammo(w.0)).all(|w| AMMO_INFO.iter().any(|a| a.0 == w.0)));
        assert!(CONTAINERS.iter().all(|&c| good_info(c).is_some_and(|g| g.place == Place::KeyItems)));
    }

    pub fn storage_at(d: &[u8], vigor: usize) -> Option<usize> {
        locate(d, vigor).and_then(|l| l.lists.get(2).map(|s| s.count_at))
    }
}
