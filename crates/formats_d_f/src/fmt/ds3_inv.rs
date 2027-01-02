//! Dark Souls III's item lists: what the character carries, key items and the storage box.
//!
//! The slot starts with a directory of its sections (`ds3_more::Sections`) and an item table
//! (0x1800 entries at 0x70; weapons and armor take 60 bytes, an unused entry 8: handle 0, id
//! 0xFFFFFFFF) that ends 0x34 bytes before Vigor. The carried items sit 0x2E8 bytes after
//! Vigor: a count, 0x780 entries of 16 bytes (handle, item id, quantity, index), the key items'
//! count and 0x80 entries, a third list of the same size that stays empty, then the highest
//! index in use. The storage box, after a table of varying length, is laid out the same way.
//!
//! Goods (0xB… handle, 0x4… id) and rings (0xA…, 0x2…) are the item itself; weapons (0x8…) and
//! armor (0x9…) point into the item table by the handle's low 16 bits, where a weapon's id is
//! base + infusion × 100 + level. An entry's index is its place in the menu × 4096 plus its
//! position (from 0x80 up, key items from 0); equipment and quick items refer to it, and what
//! is worn has its id copied twice. Adding a weapon or armor makes the table 52 bytes longer
//! and moves every section behind it; the slot keeps its size by giving up filler at its end.
//! Item ids from alfizari's Dark-Souls-3-Save-Editor.

use super::bytes::{le32_or_0, put32};
use super::ds3_data::{ARMOR_DURABILITY, ARMOR_ORDER, CARRY, GOODS_ORDER, RING_ORDER, WEAPON_DURABILITY, WEAPON_ORDER};
use super::ds3_items::{ARMOR, GOODS, RINGS, WEAPONS};
use super::ds3_more::{self, More, Places, Sections};
use super::er_inv::Names;
use super::sekiro_inv::EMPTY;
use crate::tree::int_in;
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};

const ENTRY: usize = 16;
const CAP: usize = 0x780;
const KEY_CAP: usize = 0x80;
const GA_START: usize = 0x70;
const GA_COUNT: usize = 0x1800;
const GA_EQUIP_LEN: usize = 60;
/// Worn equipment: 22 indexes, ids and handles, from Vigor.
const WORN: usize = 22;
const WORN_INDEX: usize = 0x1BC;
const WORN_IDS: usize = 0x230;
/// The highest weapon level reached, from Vigor.
const WEAPON_LEVEL: usize = 0x6F;
const INV_FROM_VIGOR: usize = 0x2E8;
/// From a list: its key items' count, and the highest index in use.
const KEY_COUNT: usize = 0x7800;
const LAST_INDEX: usize = 0x8808;
/// From the highest index of the carried items: attuned spells, quick items and the table
/// before storage (u32 count, 8 bytes each).
const SPELLS_FROM_LAST: usize = 4;
const QUICK_FROM_LAST: usize = 0x78;
const QUICK_LEN: usize = 16;
const TABLE_FROM_LAST: usize = 0x11C;
const STORAGE_AFTER_TABLE: usize = 0x18C + 4;
const GESTURES_FROM_STORAGE: usize = 0x880C;
/// The slot's last bytes (padding), kept when the item table grows.
const KEEP_AT_END: usize = 13;
const UNARMED: u32 = 110_000;
/// The entries for an empty head, body, hands and legs.
const BARE: [u32; 4] = [900_000, 901_000, 902_000, 903_000];
/// Goods the game keeps for itself (a helper for bloodstains), not listed.
const HIDDEN: u32 = 94;
pub const INFUSIONS: [&str; 16] = [
    "Standard", "Heavy", "Sharp", "Refined", "Simple", "Crystal", "Fire", "Chaos", "Lightning", "Deep", "Dark", "Poison", "Blood", "Raw", "Blessed", "Hollow",
];
pub use super::er_inv::NO_AFFINITY;
/// Most of an item carried, unless `CARRY` says less; storage holds more.
const MAX_CARRIED: u32 = 99;
const MAX_STORED: u32 = 600;
/// Spells' ids start here.
const FIRST_SPELL: u32 = 1_200_000;
/// Weapons that take no infusion but go to +10 with plain titanite, and the one with no levels.
#[rustfmt::skip]
const PLAIN: [u32; 38] = [
    1_070_000, 1_120_000, 2_160_000, 2_220_000, 7_070_000, 8_170_000, 9_100_000, 9_110_000, 9_140_000, 12_060_000,
    13_050_000, 13_060_000, 13_070_000, 13_080_000, 13_140_000, 13_170_000, 13_180_000, 13_190_000, 13_210_000, 13_220_000,
    13_230_000, 13_260_000, 13_270_000, 13_290_000, 13_400_000, 13_410_000, 13_420_000, 14_010_000, 14_020_000, 14_040_000,
    14_050_000, 14_060_000, 14_090_000, 14_100_000, 14_110_000, 14_150_000, 14_170_000, 23_010_000,
];
const DARK_HAND: u32 = 11_040_000;
/// Unused things the item tables name but the game never hands out, so they aren't offered.
#[rustfmt::skip]
const CUT_GOODS: [u32; 17] = [277, 301, 442, 450, 451, 453, 713, 723, 1010, 2003, 2004, 2011, 2101, 2121, 2136, 2_410_000, 2_600_000];
const CUT_WEAPONS: [u32; 4] = [7_160_000, 9_210_000, 14_160_000, 22_060_000];

/// A new weapon's or armor's table entry after its handle and id: durability, 0, 1, then five
/// empty gem places.
fn tail(durability: u32) -> [u8; 52] {
    let mut t = [0u8; 52];
    t[..4].copy_from_slice(&durability.to_le_bytes());
    t[8] = 1;
    for i in (15..52).step_by(8) {
        t[i] = 0x80;
    }
    t
}

fn entry(d: &[u8], o: usize) -> [u32; 4] {
    [le32_or_0(d, o), le32_or_0(d, o + 4), le32_or_0(d, o + 8), le32_or_0(d, o + 12)]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Good,
    Weapon,
    Armor,
    Ring,
}

impl Kind {
    fn of(handle: u32) -> Option<Kind> {
        Some(match handle >> 28 {
            0xB => Kind::Good,
            0x8 => Kind::Weapon,
            0x9 => Kind::Armor,
            0xA => Kind::Ring,
            _ => return None,
        })
    }

    fn word(self) -> &'static str {
        match self {
            Kind::Good => "Item",
            Kind::Weapon => "Weapon",
            Kind::Armor => "Armor",
            Kind::Ring => "Ring",
        }
    }

    /// The item id's kind bits.
    fn id_bits(self) -> u32 {
        match self {
            Kind::Good => 0x4000_0000,
            Kind::Weapon => 0,
            Kind::Armor => 0x1000_0000,
            Kind::Ring => 0x2000_0000,
        }
    }

    /// The place in the menu of an item, or of the item with the nearest id.
    fn order(self, id: u32) -> u32 {
        let t = match self {
            Kind::Good => GOODS_ORDER,
            Kind::Weapon => WEAPON_ORDER,
            Kind::Armor => ARMOR_ORDER,
            Kind::Ring => RING_ORDER,
        };
        let i = t.partition_point(|e| e.0 < id);
        let near = [i.checked_sub(1), Some(i)].into_iter().flatten().filter_map(|i| t.get(i));
        near.min_by_key(|e| e.0.abs_diff(id)).map_or(0, |e| e.1)
    }
}

fn names(kind: Kind) -> &'static Names {
    static N: OnceLock<[Names; 4]> = OnceLock::new();
    &N.get_or_init(|| {
        [
            Names::new(GOODS.iter().map(|&(i, n)| (i, n))),
            Names::new(WEAPONS.iter().filter(|w| w.0 != UNARMED).map(|&(i, n, _)| (i, n))),
            Names::new(ARMOR.iter().map(|&(i, n)| (i, n))),
            Names::new(RINGS.iter().map(|&(i, n)| (i, n))),
        ]
    })[kind as usize]
}

fn name_of(kind: Kind, id: u32) -> String {
    match kind {
        Kind::Good if ds3_more::is_flask(id) => ds3_more::flask_name(id),
        Kind::Weapon => names(kind).name(base_of(id), "Weapon"),
        k => names(k).name(id, k.word()),
    }
}

/// Goods the game keeps among the key items.
fn is_key(good: u32) -> bool {
    matches!(good, 390 | 490) || (2001..2160).contains(&good) && !matches!(good, 2003 | 2004 | 2101 | 2118 | 2136 | 2141 | 2143)
}

/// Things every character has one of, which quests or the menus count on.
fn is_fixed(good: u32) -> bool {
    ds3_more::is_flask(good) || matches!(good, 103 | 115 | 117)
}

fn is_spell(good: u32) -> bool {
    good >= FIRST_SPELL
}

/// What an empty slot can take: "(empty)", then every name of the kind the game hands out.
fn offers(kind: Kind, key: bool) -> &'static Vec<String> {
    static O: OnceLock<[Vec<String>; 5]> = OnceLock::new();
    let all = O.get_or_init(|| {
        [(Kind::Good, false), (Kind::Weapon, false), (Kind::Armor, false), (Kind::Ring, false), (Kind::Good, true)].map(|(k, key)| {
            let n = names(k);
            let real = |id: u32| match k {
                Kind::Good => is_key(id) == key && !is_fixed(id) && id != HIDDEN && !CUT_GOODS.contains(&id),
                Kind::Weapon => !CUT_WEAPONS.contains(&id),
                Kind::Armor => !BARE.contains(&id),
                Kind::Ring => true,
            };
            n.all.iter().filter(|s| n.by_name.get(*s).is_none_or(|&id| real(id))).cloned().collect()
        })
    });
    &all[if key { 4 } else { kind as usize }]
}

fn infusable(base: u32) -> bool {
    static W: OnceLock<HashMap<u32, bool>> = OnceLock::new();
    W.get_or_init(|| WEAPONS.iter().map(|&(i, _, f)| (i, f)).collect()).get(&base).copied().unwrap_or(false)
}

fn is_ammo(base: u32) -> bool {
    base < 1_000_000
}

/// A weapon's base id (ammunition ids are whole items).
fn base_of(id: u32) -> u32 {
    if is_ammo(id) {
        id
    } else {
        id - id % 10_000
    }
}

/// Highest level: +10 with plain titanite, +5 for the weapons that take twinkling titanite or
/// scales, or the level it has if that's higher. Ammunition and the Dark Hand have none.
fn max_level(base: u32, has: u32) -> u32 {
    if is_ammo(base) || base == DARK_HAND {
        has
    } else if infusable(base) || PLAIN.contains(&base) {
        10
    } else {
        has.max(5)
    }
}

fn infusion_names(base: Option<u32>) -> Vec<String> {
    match base {
        Some(b) if infusable(b) => INFUSIONS.iter().map(|s| s.to_string()).collect(),
        _ => vec![NO_AFFINITY.into()],
    }
}

/// Most of an item a list takes.
fn most(kind: Kind, id: u32, stored: bool) -> u32 {
    let carried = match kind {
        Kind::Good => CARRY.iter().find(|c| c.0 == id).map_or(MAX_CARRIED, |c| c.1 as u32),
        Kind::Weapon if is_ammo(id) => MAX_CARRIED,
        _ => 1,
    };
    match (stored, carried) {
        (true, 1) | (false, _) => carried,
        _ if kind == Kind::Good && is_spell(id) => MAX_CARRIED,
        _ => MAX_STORED,
    }
}

fn is_there(name: &str) -> String {
    format!("{name} is there already \u{2014} change its quantity instead")
}

fn durability(kind: Kind, id: u32) -> u32 {
    let t = if kind == Kind::Weapon { WEAPON_DURABILITY } else { ARMOR_DURABILITY };
    t.binary_search_by_key(&id, |e| e.0).map_or(50, |i| t[i].1 as u32)
}

const CARRIED: usize = 0;
const STORED: usize = 1;
const KEYS: usize = 2;

#[derive(Clone, Debug)]
struct List {
    which: usize,
    start: usize,
    cap: usize,
    count_at: usize,
    last_at: usize,
}

impl List {
    /// An entry's index without its place in the menu.
    fn index(&self, pos: usize) -> u32 {
        (pos + if self.which == KEYS { 0 } else { KEY_CAP }) as u32
    }
}

#[derive(Clone, Copy, Debug)]
struct Ga {
    off: usize,
    id: u32,
}

#[derive(Clone, Debug)]
struct Row {
    list: usize,
    kind: Kind,
    pos: usize,
    off: usize,
    ptrs: [Option<String>; 4],
    handle: Option<u32>,
    /// The id without its kind bits (a weapon's whole id), and the quantity when read.
    id: u32,
    qty: u32,
    orig_name: String,
    ga: Option<Ga>,
    /// Where a worn weapon's id is copied.
    worn: Vec<usize>,
    /// Worn or in a quick slot.
    in_use: bool,
    offered: bool,
}

#[derive(Clone, Debug)]
struct Table {
    /// Unused entries: (offset, position).
    free: Vec<(usize, usize)>,
    sections: Sections,
    /// Filler that a longer table can take.
    room: usize,
}

#[derive(Clone, Debug)]
pub struct Inventory {
    lists: Vec<List>,
    rows: Vec<Row>,
    first_leaf: usize,
    table: Option<Table>,
    weapon_level: usize,
    more: More,
}

/// Unused entries reserved at the end of each list (carried, storage, key items) per kind:
/// goods, weapons, armor, rings (see Elden Ring's `OFFERED`).
const OFFERED: [[usize; 4]; 3] = [[64, 32, 32, 16], [32, 0, 0, 0], [16, 0, 0, 0]];

fn offered_kind(list: usize, cap: usize, i: usize) -> Option<Kind> {
    let mut end = cap;
    for (k, &n) in [Kind::Good, Kind::Weapon, Kind::Armor, Kind::Ring].iter().zip(&OFFERED[list]) {
        if i < end && i + n >= end {
            return Some(*k);
        }
        end -= n;
    }
    None
}

/// An unused list entry: the game writes `0, 0xFFFFFFFF, 0, 0`; never-used ones are zeros.
fn is_free(e: [u32; 4]) -> bool {
    e == [0; 4] || e == [0, u32::MAX, 0, 0]
}

fn valid(e: [u32; 4]) -> bool {
    is_free(e) || matches!(e[0] >> 28, 0x8..=0xB)
}

/// The item table's weapons and armor by handle and its unused entries, if it ends where the
/// character data begins.
fn read_table(d: &[u8], vigor: usize) -> Option<(HashMap<u32, Ga>, Vec<(usize, usize)>)> {
    let mut o = GA_START;
    let mut by_handle = HashMap::new();
    let mut free = vec![];
    for pos in 0..GA_COUNT {
        let (h, id) = (le32_or_0(d, o), le32_or_0(d, o + 4));
        if h == 0 && id == u32::MAX {
            free.push((o, pos));
        }
        if matches!(h >> 28, 0x8 | 0x9) {
            by_handle.insert(h, Ga { off: o, id });
            o += GA_EQUIP_LEN;
        } else {
            o += 8;
        }
        if o > d.len() {
            return None;
        }
    }
    // A new entry's handle is its position: leave out the ones a handle already uses.
    let taken: BTreeSet<usize> = by_handle.keys().map(|h| (h & 0xFFFF) as usize).collect();
    free.retain(|f| !taken.contains(&f.1));
    (o + 0x34 == vigor).then_some((by_handle, free))
}

/// Adds the item sections to `root` (leaves numbered from `first_leaf`). `None` if the
/// carried list isn't where it should be.
pub fn build(d: &[u8], vigor: usize, first_leaf: usize, root: &mut Map<String, Value>, editable: &mut HashMap<String, usize>) -> Option<Inventory> {
    let inv = vigor + INV_FROM_VIGOR;
    let last = inv + LAST_INDEX;
    let all_valid = |start: usize, n: usize| (0..n).all(|i| valid(entry(d, start + i * ENTRY)));
    if last + 4 > d.len() || !all_valid(inv, CAP) {
        return None;
    }
    let mut lists = vec![List { which: CARRIED, start: inv, cap: CAP, count_at: inv - 4, last_at: last }];
    let keys = inv + KEY_COUNT + 4;
    if le32_or_0(d, keys - 4) as usize <= KEY_CAP && all_valid(keys, KEY_CAP) {
        lists.push(List { which: KEYS, start: keys, cap: KEY_CAP, count_at: keys - 4, last_at: last });
    }
    let t_at = last + TABLE_FROM_LAST;
    let n = le32_or_0(d, t_at) as usize;
    let copies = t_at + 4 + n.min(0x1000) * 8;
    let st = copies + STORAGE_AFTER_TABLE;
    let stored = n < 0x1000 && st + GESTURES_FROM_STORAGE + 0xA4 <= d.len() && all_valid(st, CAP);
    if stored {
        lists.push(List { which: STORED, start: st, cap: CAP, count_at: st - 4, last_at: st + LAST_INDEX });
    }
    let sections = Sections::read(d);
    let (ga, table) = match read_table(d, vigor) {
        Some((ga, free)) => {
            let table = sections.clone().map(|sections| Table { free, room: (d.len() - KEEP_AT_END).saturating_sub(sections.end()), sections });
            (ga, table.filter(|_| stored))
        }
        None => (HashMap::new(), None),
    };
    // Indexes in use: worn equipment, then quick items and the menu's shortcuts.
    let worn: Vec<u32> = (0..WORN).map(|k| le32_or_0(d, vigor + WORN_INDEX + k * 4)).collect();
    let quick: Vec<u32> = (0..QUICK_LEN).map(|k| last + QUICK_FROM_LAST + k * 8 + usize::from(k >= 10) * 4 + 4).map(|o| le32_or_0(d, o)).collect();
    let ring_slots = (0..WORN).map(|k| le32_or_0(d, vigor + WORN_IDS + k * 4)).map(|id| if matches!(id, 20310 | 20320) { 1 } else if id == 20330 { 2 } else { 0 }).sum();
    let mut rows: Vec<Row> = vec![];
    let mut flasks = vec![];
    let mut sections_out: Vec<(&str, Map<String, Value>)> = ["Items", "Key items", "Storage", "Weapons", "Armor", "Rings"].iter().map(|s| (*s, Map::new())).collect();
    for l in &lists {
        for i in 0..l.cap {
            let off = l.start + i * ENTRY;
            let e = entry(d, off);
            let offered = offered_kind(l.which, l.cap, i);
            let kind = match (Kind::of(e[0]), offered) {
                (Some(k), _) if e[1] != u32::MAX => k,
                (None, Some(k)) if is_free(e) => k,
                _ => continue,
            };
            let handle = (e[0] != 0).then_some(e[0]);
            let g = handle.and_then(|h| ga.get(&h).copied());
            if handle.is_some() {
                let id = e[1] & 0x0FFF_FFFF;
                let bare = kind == Kind::Weapon && id == UNARMED || kind == Kind::Armor && BARE.contains(&id);
                if bare || kind == Kind::Good && id == HIDDEN || matches!(kind, Kind::Weapon | Kind::Armor) && g.is_none() {
                    continue;
                }
            }
            let (sec_i, key) = match (kind, l.which) {
                (Kind::Good, CARRIED) => (0, format!("Slot {}", i + 1)),
                (Kind::Good, KEYS) => (1, format!("Slot {}", i + 1)),
                (Kind::Good, _) => (2, format!("Slot {}", i + 1)),
                (k, STORED) => (2 + k as usize, format!("Storage {}", i + 1)),
                (k, _) => (2 + k as usize, format!("Slot {}", i + 1)),
            };
            let id = g.map_or(e[1], |g| g.id) & 0x0FFF_FFFF;
            let base = format!("/{}/{key}", sections_out[sec_i].0);
            let mut slot = Map::new();
            let mut ptrs: [Option<String>; 4] = Default::default();
            let name = if handle.is_some() { name_of(kind, id) } else { EMPTY.to_string() };
            slot.insert("Item".into(), Value::from(name.clone()));
            ptrs[0] = Some(format!("{base}/Item"));
            if matches!(kind, Kind::Good | Kind::Weapon) {
                slot.insert("Quantity".into(), Value::from(if handle.is_some() { e[2] } else { 0 }));
                ptrs[1] = Some(format!("{base}/Quantity"));
            }
            if kind == Kind::Weapon {
                let whole = handle.is_none() || is_ammo(id);
                let infusion = INFUSIONS.get(((id % 10_000) / 100) as usize).filter(|_| !whole && infusable(base_of(id))).copied().unwrap_or(NO_AFFINITY);
                slot.insert("Level".into(), Value::from(if whole { 0 } else { id % 100 }));
                slot.insert("Infusion".into(), Value::from(infusion));
                ptrs[2] = Some(format!("{base}/Level"));
                ptrs[3] = Some(format!("{base}/Infusion"));
            }
            sections_out[sec_i].1.insert(key, Value::Object(slot));
            let r = rows.len();
            let flask = kind == Kind::Good && handle.is_some() && ds3_more::is_flask(id);
            for (f, p) in ptrs.iter().enumerate() {
                // Resting fills the flasks, and their level is set for both at once.
                if let Some(p) = p.as_ref().filter(|_| !flask) {
                    editable.insert(p.clone(), first_leaf + r * 4 + f);
                }
            }
            let index = l.index(i);
            let used = |k: &u32| handle.is_some() && l.which != STORED && *k == index;
            let worn: Vec<usize> = worn.iter().enumerate().filter(|(_, k)| used(k)).map(|(k, _)| k).collect();
            if flask && l.which == CARRIED {
                flasks.push((id >= 190, off, format!("{base}/Item")));
            }
            rows.push(Row {
                list: l.which,
                kind,
                pos: i,
                off,
                ptrs,
                handle,
                id: if handle.is_some() { id } else { 0 },
                qty: e[2],
                orig_name: name,
                ga: g,
                in_use: !worn.is_empty() || quick.iter().any(used),
                worn: worn.into_iter().flat_map(|k| [Some(vigor + WORN_IDS + k * 4), stored.then_some(copies + k * 4)]).flatten().collect(),
                offered: offered == Some(kind),
            });
        }
    }
    for (s, m) in sections_out {
        if match s {
            "Key items" => lists.iter().any(|l| l.which == KEYS),
            "Storage" => stored,
            _ => true,
        } {
            root.insert(s.into(), Value::Object(m));
        }
    }
    flasks.sort_unstable();
    let both = flasks.len() == 2 && !flasks[0].0 && flasks[1].0;
    let places = Places {
        vigor,
        spells: last + SPELLS_FROM_LAST,
        gestures: stored.then_some(st + GESTURES_FROM_STORAGE),
        flasks: if both { flasks.into_iter().map(|f| (f.1, f.2)).collect() } else { vec![] },
        quick_ids: stored.then_some(copies + WORN * 4..copies + (WORN + QUICK_LEN) * 4),
        ring_slots,
        spells_known: spells_known(),
    };
    let more = ds3_more::build(d, sections.as_ref(), places, first_leaf + rows.len() * 4, root, editable);
    Some(Inventory { lists, rows, first_leaf, table, weapon_level: vigor + WEAPON_LEVEL, more })
}

fn spells_known() -> Arc<Vec<(String, u32)>> {
    static S: OnceLock<Arc<Vec<(String, u32)>>> = OnceLock::new();
    S.get_or_init(|| {
        let n = names(Kind::Good);
        Arc::new(n.all.iter().filter_map(|s| n.by_name.get(s).map(|&id| (s.clone(), id))).filter(|s| is_spell(s.1)).collect())
    })
    .clone()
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

    /// Whether the carried items show this one.
    fn carries(&self, view: &Value, name: &str) -> bool {
        self.rows.iter().filter(|r| r.list == CARRIED && r.kind == Kind::Good).any(|r| Self::get(r, view, 0).and_then(Value::as_str) == Some(name))
    }

    /// The base id a row shows: by name, or the one it had.
    fn id_in(row: &Row, name: &str) -> Option<u32> {
        if name == row.orig_name && row.handle.is_some() {
            return Some(if row.kind == Kind::Weapon { base_of(row.id) } else { row.id });
        }
        names(row.kind).by_name.get(name).copied()
    }

    pub fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Some((row, f)) = self.row(leaf) else { return self.more.check(leaf, v, None) };
        match f {
            1 => return int_in(v, 0, if row.list == STORED { MAX_STORED } else { MAX_CARRIED }.max(row.qty) as i128, "Quantity").map(|_| ()),
            2 => return int_in(v, 0, 10, "Level").map(|_| ()),
            3 => return Ok(()),
            _ => {}
        }
        let name = v.as_str().ok_or(problem!(PickOne))?;
        let what = row.kind.word().to_lowercase();
        if name == row.orig_name {
            return Ok(());
        }
        if !offers(row.kind, row.list == KEYS).iter().any(|n| n == name) {
            return Err(problem!(NotInGame, fmt "\u{201C}{name}\u{201D} isn't a Dark Souls III {what} that can go here"));
        }
        if row.kind == Kind::Good && row.handle.is_some() && (is_fixed(row.id) || (row.list == KEYS && !row.offered)) {
            return Err(format!("{} has to stay: the game counts on it", row.orig_name));
        }
        if row.in_use {
            return Err(problem!(InUse, fmt "this {what} is equipped \u{2014} take it off in the game first"));
        }
        // Ammunition both carried and stored can share one item table entry.
        let shared = self.rows.iter().any(|r| r.off != row.off && r.ga.is_some() && r.handle == row.handle);
        if name != EMPTY && shared {
            return Err("this ammunition is both carried and stored \u{2014} pick the new kind in an empty slot instead".into());
        }
        if name == EMPTY && (!row.offered || shared) {
            return Err(problem!(CantRemove, fmt "this {what} can't be removed here \u{2014} drop or sell it in the game"));
        }
        if row.handle.is_none() && matches!(row.kind, Kind::Weapon | Kind::Armor) && self.table.is_none() {
            return Err(problem!(CantAdd, "new weapons and armor can't be added to this save").into());
        }
        Ok(())
    }

    pub fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        if self.more.owns(leaf) {
            return self.more.check(leaf, v, Some((view, &|n| self.carries(view, n))));
        }
        self.check(leaf, v)?;
        let Some((row, 0)) = self.row(leaf) else { return Ok(()) };
        let name = v.as_str().unwrap_or(EMPTY);
        if name != EMPTY && name != row.orig_name && self.taken(row, view).contains(name) {
            return Err(is_there(name));
        }
        Ok(())
    }

    pub fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let Some((row, _)) = self.row(leaf) else { return self.more.derived(leaf, view) };
        let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
        let id = if name == EMPTY { None } else { Self::id_in(row, name) };
        let same = name == row.orig_name && row.handle.is_some();
        let mut out = vec![];
        let mut set = |f: usize, v: Value| {
            if let Some(p) = &row.ptrs[f] {
                if view.pointer(p) != Some(&v) {
                    out.push((p.clone(), v));
                }
            }
        };
        let qty = Self::get(row, view, 1).and_then(Value::as_u64).unwrap_or(0) as u32;
        set(1, Value::from(id.map_or(0, |id| qty.clamp(1, most(row.kind, id, row.list == STORED).max(if same { row.qty } else { 1 })))));
        if row.kind == Kind::Weapon {
            let max = id.map_or(0, |b| max_level(b, if same && !is_ammo(row.id) { row.id % 100 } else { 0 }));
            let level = Self::get(row, view, 2).and_then(Value::as_u64).unwrap_or(0) as u32;
            set(2, Value::from(level.min(max)));
            let allowed = infusion_names(id);
            let inf = Self::get(row, view, 3).and_then(Value::as_str).unwrap_or(NO_AFFINITY);
            if !allowed.iter().any(|a| a == inf) {
                set(3, Value::from(allowed[0].clone()));
            }
        }
        out
    }

    /// What the other rows of a list hold, for the kinds that are kept once with a quantity.
    fn taken<'a>(&self, row: &Row, view: &'a Value) -> BTreeSet<&'a str> {
        if !matches!(row.kind, Kind::Good | Kind::Ring) {
            return BTreeSet::new();
        }
        let others = self.rows.iter().filter(|r| r.list == row.list && r.kind == row.kind && r.off != row.off);
        others.filter_map(|r| Self::get(r, view, 0).and_then(Value::as_str)).filter(|n| *n != EMPTY).collect()
    }

    pub fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        let Some((row, f)) = self.row(leaf) else { return self.more.choices(leaf, view, &|n| self.carries(view, n)) };
        match f {
            0 => {}
            3 => {
                let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
                return Some(Arc::new(infusion_names(if name == EMPTY { None } else { Self::id_in(row, name) })));
            }
            _ => return None,
        }
        let taken = self.taken(row, view);
        let mut all: Vec<String> = offers(row.kind, row.list == KEYS).iter().filter(|n| !taken.contains(n.as_str())).cloned().collect();
        if row.handle.is_some() && !row.offered {
            all.retain(|n| n != EMPTY);
        }
        if !all.contains(&row.orig_name) {
            all.insert(0, row.orig_name.clone());
        }
        Some(Arc::new(all))
    }

    pub fn write(&self, out: &mut Vec<u8>, view: &Value, changes: &[(usize, Value)]) -> Result<(), String> {
        let touched: BTreeSet<usize> = changes.iter().filter_map(|(l, _)| l.checked_sub(self.first_leaf).map(|i| i / 4)).filter(|&r| r < self.rows.len()).collect();
        // Everything that keeps its place first: a longer item table moves the rest along.
        self.more.write(out, view, changes, &|n| self.carries(view, n), !touched.is_empty())?;
        if touched.is_empty() {
            return Ok(());
        }
        let mut free = self.table.iter().flat_map(|t| &t.free);
        let mut table_ops: Vec<(usize, usize, Vec<u8>)> = vec![];
        let mut added: Vec<(usize, Kind, u32)> = vec![];
        for r in touched {
            let row = &self.rows[r];
            let list = self.lists.iter().find(|l| l.which == row.list).ok_or(problem!(Lost, "unknown list"))?;
            let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
            let qty = Self::get(row, view, 1).and_then(Value::as_u64).unwrap_or(1).max(1) as u32;
            let level = Self::get(row, view, 2).and_then(Value::as_u64).unwrap_or(0) as u32;
            let what = row.kind.word().to_lowercase();
            let same = name == row.orig_name && row.handle.is_some();
            // The id without its kind bits; a weapon's with its infusion and level.
            let id = if name == EMPTY { None } else { Some(Self::id_in(row, name).ok_or_else(|| problem!(NotInGame, fmt "\u{201C}{name}\u{201D} isn't a Dark Souls III {what}"))?) };
            let id = id.map(|id| match row.kind {
                Kind::Weapon if !is_ammo(id) => {
                    let infusion = Self::get(row, view, 3).and_then(Value::as_str).unwrap_or(NO_AFFINITY);
                    // An infusion the lists don't know stays as it is.
                    let kept = if same { row.id % 10_000 / 100 } else { 0 };
                    id + INFUSIONS.iter().position(|a| *a == infusion).map_or(kept, |i| i as u32) * 100 + level
                }
                _ => id,
            });
            let o = row.off;
            let Some(id) = id else {
                if row.handle.is_some() {
                    out[o..o + ENTRY].fill(0);
                    put32(out, o + 4, u32::MAX);
                    let n = le32_or_0(out, list.count_at).wrapping_sub(1);
                    put32(out, list.count_at, n);
                    if let Some(g) = row.ga {
                        table_ops.push((g.off, GA_EQUIP_LEN, [0u32, u32::MAX].iter().flat_map(|v| v.to_le_bytes()).collect()));
                    }
                }
                continue;
            };
            let full = row.kind.id_bits() | id;
            let handle = match (row.kind, row.handle) {
                (Kind::Good, _) => 0xB000_0000 | id,
                (Kind::Ring, _) => 0xA000_0000 | id,
                (_, Some(h)) => {
                    let g = row.ga.ok_or_else(|| format!("this {what} isn't in the item table"))?;
                    put32(out, g.off + 4, full);
                    if !same {
                        put32(out, g.off + 8, durability(row.kind, if row.kind == Kind::Weapon { base_of(id) } else { id }));
                    }
                    h
                }
                (k, None) => {
                    let &(at, pos) = free.next().ok_or(problem!(NoRoom, "the item table is full"))?;
                    // The low 16 bits are the entry's position in the table.
                    let h = if k == Kind::Weapon { 0x8080_0000 } else { 0x9080_0000 } | pos as u32;
                    let mut e = Vec::with_capacity(GA_EQUIP_LEN);
                    e.extend(h.to_le_bytes());
                    e.extend(full.to_le_bytes());
                    e.extend(tail(durability(k, if k == Kind::Weapon { base_of(id) } else { id })));
                    table_ops.push((at, 8, e));
                    h
                }
            };
            put32(out, o, handle);
            put32(out, o + 4, full);
            put32(out, o + 8, if matches!(row.kind, Kind::Good | Kind::Weapon) { qty } else { 1 });
            if !same {
                if matches!(row.kind, Kind::Good | Kind::Ring) {
                    added.push((row.list, row.kind, handle));
                }
                let order = row.kind.order(if row.kind == Kind::Weapon { base_of(id) } else { id }) + level;
                put32(out, o + 12, (order << 12) | list.index(row.pos));
            }
            if row.handle.is_none() {
                let n = le32_or_0(out, list.count_at).wrapping_add(1);
                put32(out, list.count_at, n);
                let last = le32_or_0(out, list.last_at).max(list.index(row.pos));
                put32(out, list.last_at, last);
            }
            if row.kind == Kind::Weapon {
                for &at in &row.worn {
                    put32(out, at, full);
                }
                // The best weapon level counts double for weapons that stop at +5.
                let reached = if max_level(base_of(id), 0) == 5 { level * 2 } else { level };
                if !is_ammo(id) && out[self.weapon_level] <= 10 {
                    out[self.weapon_level] = out[self.weapon_level].max(reached.min(10) as u8);
                }
            }
        }
        for (which, kind, handle) in added {
            let l = self.lists.iter().find(|l| l.which == which).ok_or(problem!(Lost, "unknown list"))?;
            if (0..l.cap).filter(|k| le32_or_0(out, l.start + k * ENTRY) == handle).count() > 1 {
                return Err(is_there(&name_of(kind, handle & 0x0FFF_FFFF)));
            }
        }
        if !table_ops.is_empty() {
            let table = self.table.as_ref().ok_or(problem!(CantAdd, "new weapons and armor can't be added to this save"))?;
            let len = out.len();
            let grow: i64 = table_ops.iter().map(|(_, old, new)| new.len() as i64 - *old as i64).sum();
            if grow > table.room as i64 {
                return Err(problem!(NoRoom, "there is no room left in this save for that many new weapons and armor").into());
            }
            table.sections.grow(out, grow);
            table_ops.sort_by(|a, b| b.0.cmp(&a.0));
            for (at, old, new) in table_ops {
                out.splice(at..at + old, new);
            }
            // Keep the size: take (or give back) filler just before the slot's last bytes.
            let keep: Vec<u8> = out[out.len() - KEEP_AT_END..].to_vec();
            out.truncate(out.len() - KEEP_AT_END);
            out.resize(len - KEEP_AT_END, 0);
            out.extend(keep);
        }
        Ok(())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// An item table with `weapons` (handle, id) first, then unused entries; returns where
    /// Vigor goes. Writes the directory too: no items, storage or flags yet.
    pub fn with_table(d: &mut [u8], weapons: &[(u32, u32)]) -> usize {
        let mut o = GA_START;
        for &(h, id) in weapons {
            put32(d, o, h);
            put32(d, o + 4, id);
            d[o + 8..o + GA_EQUIP_LEN].copy_from_slice(&tail(75));
            o += GA_EQUIP_LEN;
        }
        for _ in weapons.len()..GA_COUNT {
            put32(d, o, 0);
            put32(d, o + 4, u32::MAX);
            o += 8;
        }
        let vigor = o + 0x34;
        for k in 0..WORN {
            put32(d, vigor + WORN_INDEX + k * 4, u32::MAX);
            put32(d, vigor + WORN_IDS + k * 4, u32::MAX);
        }
        let last = vigor + INV_FROM_VIGOR + LAST_INDEX;
        for k in 0..ds3_more::SPELL_SLOTS {
            put32(d, last + SPELLS_FROM_LAST + k * 8, u32::MAX);
        }
        for k in 0..QUICK_LEN {
            put32(d, last + QUICK_FROM_LAST + k * 8 + usize::from(k >= 10) * 4 + 4, u32::MAX);
        }
        let gestures = storage(d, vigor) + GESTURES_FROM_STORAGE;
        for k in 0..41u32 {
            put32(d, gestures + k as usize * 4, k << 16 | (k + 1) * 2);
        }
        // Everything up to the gestures, the New Game+ count's section, then the flags.
        let end = gestures + 0xA4;
        let mut at = end - 4 + 8 + 0x20;
        for (pair, o, n) in [(0x10, 0x6C, end - 4 + 8 + 0x20 - 0x6C), (0x18, 0x6C, end - 4 - 0x6C), (0x28, end - 4, 4), (0x30, end, 4)] {
            put32(d, pair, o as u32);
            put32(d, pair + 4, n as u32);
        }
        for (pair, n) in [(0x38, 0x33E01), (0x40, 0x100), (0x48, 0x50), (0x50, 0x20004), (0x58, 0x5B)] {
            put32(d, pair, at as u32);
            put32(d, pair + 4, n);
            at += n as usize;
        }
        let flags = flags_at(d);
        d[flags + 5] |= 0x20; // flag 50: the first playthrough
        vigor
    }

    fn storage(d: &[u8], vigor: usize) -> usize {
        let t = vigor + INV_FROM_VIGOR + LAST_INDEX + TABLE_FROM_LAST;
        t + 4 + le32_or_0(d, t) as usize * 8 + STORAGE_AFTER_TABLE
    }

    pub fn flags_at(d: &[u8]) -> usize {
        le32_or_0(d, 0x38) as usize + 4
    }

    pub fn cycle_at(d: &[u8]) -> usize {
        (le32_or_0(d, 0x30) + le32_or_0(d, 0x34)) as usize
    }

    /// Puts an entry in the carried list (0), storage (1) or the key items (2) at `slot`.
    pub fn add(d: &mut [u8], vigor: usize, list: usize, slot: usize, handle: u32, id: u32, qty: u32) {
        let inv = vigor + INV_FROM_VIGOR;
        let start = [inv, storage(d, vigor), inv + KEY_COUNT + 4][list];
        let o = start + slot * ENTRY;
        put32(d, o, handle);
        put32(d, o + 4, id);
        put32(d, o + 8, qty);
        let index = slot as u32 + if list == 2 { 0 } else { 0x80 };
        put32(d, o + 12, index);
        put32(d, start - 4, le32_or_0(d, start - 4) + 1);
        let last = if list == 1 { start } else { inv } + LAST_INDEX;
        put32(d, last, le32_or_0(d, last).max(index));
    }

    /// Wears the weapon at `slot` in the second hand slot.
    pub fn wear(d: &mut [u8], vigor: usize, slot: usize) {
        let id = le32_or_0(d, vigor + INV_FROM_VIGOR + slot * ENTRY + 4);
        put32(d, vigor + WORN_INDEX + 4, 0x80 + slot as u32);
        for at in worn_ids(d, vigor) {
            put32(d, at, id);
        }
    }

    /// The two copies of the id in the second hand slot.
    pub fn worn_ids(d: &[u8], vigor: usize) -> [usize; 2] {
        [vigor + WORN_IDS + 4, storage(d, vigor) - STORAGE_AFTER_TABLE + 4]
    }
}
