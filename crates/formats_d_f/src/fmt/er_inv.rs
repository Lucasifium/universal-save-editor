//! Elden Ring's item lists: what the character carries, the key items, and the storage box.
//!
//! Each list is a fixed array of 12-byte entries (handle, quantity, acquisition order),
//! after a count of the used ones; carried and key items share the two counters that
//! follow them (next equip index, next acquisition order), and storage has its own. The
//! handle's top four bits give the kind: 0xB… goods, 0xA… talismans (both are the item id
//! itself), and 0x8… weapons, 0x9… armor, 0xC… Ashes of War, which point into the slot's
//! item table ("gaitem" map, 0x1400 entries, see `ga_start`). There a weapon takes 21 bytes
//! (handle, item id = base + affinity × 100 + level, two values, its Ash of War, a byte),
//! armor 16 and anything else 8, so adding a weapon or armor makes the table longer and
//! moves everything after it; the slot keeps its size by giving up unused bytes at its end
//! (past the last section, where the game leaves whatever its memory held). An unused list entry is all
//! zeros; an unused table entry is handle 0, id 0xFFFFFFFF.
//!
//! The low 16 bits of a handle are the entry's index, and the index decides where the entry
//! goes: Ashes of War come first, in index order, then every other index in order, used or
//! not (see `lay_out`). A table in any other order is left alone, and nothing that needs an
//! entry is added to it.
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
//! The carried list sits a fixed distance after the attributes; storage follows the equipment,
//! the variable-length ammunition list and the face data. The layout follows ClayAmore's
//! ER-Save-Editor and alfizari's Elden-Ring-Save-Editor.

use super::bytes::{le32_or_0, put32};
use super::er_ashes::{ASH_FITS, FITTED};
use super::er_equip::{ARMOR, ASHES, TALISMANS, WEAPONS};
use super::er_flags::{BASE_BELLS, BELL_BEARINGS, BASE_COOKBOOKS, BASE_GRACES, BASE_MAPS, BASE_POOLS, BOSSES, COLOSSEUMS, COOKBOOKS, GRACES, MAPS, SUMMONING_POOLS, WHETBLADES};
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
/// Each Talisman Pouch adds a talisman slot; the character data counts the added ones.
const TALISMAN_POUCH: u32 = 10_040;
const POUCHES_FROM_VIGOR: usize = 0x8A;
const MAX_POUCHES: u32 = 3;
/// Most charges of the Crimson flask, then of the Cerulean one.
const CHARGES_FROM_VIGOR: usize = 0xC5;
const MAX_CHARGES: u64 = 14;
/// In the equipped items (quick slots and pouch): the Great Rune's handle and place.
const GREAT_RUNE: usize = 0x84;
/// In the equipped items' ids: the quick slots and the pouch.
const QUICK_IDS: std::ops::Range<usize> = 22..38;
/// The gesture list after the storage boxes: one entry per gesture, in order, then this.
const GESTURE_LIST: usize = 0x40;
const GESTURE_PAD: u32 = 0xFFFF_FFFE;
/// The DLC's gestures (by unlocked id).
const DLC_GESTURES: [u32; 4] = [223, 225, 229, 231];
/// After the refill list: equipped items again, physick, a value and the face data.
const EQUIPPED_LEN: usize = 0x9C;
const AFTER_EQUIPPED: usize = 8 + 4 + 0x12F;
const GA_COUNT: usize = 0x1400;
const GOOD: u32 = 0xB000_0000;
/// Bare fists, kept as a weapon.
const UNARMED: u32 = 110_000;
const TALISMAN: u32 = 0xA000_0000;
const ARMOR_ID: u32 = 0x1000_0000;
const ASH_ID: u32 = 0x8000_0000;
const GOOD_ID: u32 = 0x4000_0000;
const TALISMAN_ID: u32 = 0x2000_0000;
/// More entries than this isn't a refill list.
const MAX_REFILLS: usize = 0x1000;
/// Most entries in the list of items ever acquired.
const ACQUIRED_CAP: usize = 0x1B58;
/// The flasks of Crimson and Cerulean Tears: an empty and a filled one per upgrade level.
const FLASKS: [std::ops::RangeInclusive<u32>; 2] = [1000..=1025, 1050..=1075];
pub const AFFINITIES: [&str; 13] = ["Standard", "Heavy", "Keen", "Quality", "Fire", "Flame Art", "Lightning", "Sacred", "Magic", "Cold", "Poison", "Blood", "Occult"];
/// Shown as the affinity of weapons that can't have one.
pub const NO_AFFINITY: &str = "\u{2014}";

/// Where the item table starts: patches up to 1.05 or so (version 81) have a shorter header.
fn ga_start(d: &[u8]) -> usize {
    if (1..=81).contains(&le32_or_0(d, 0)) { 0x10 } else { 0x20 }
}

fn entry(d: &[u8], o: usize) -> [u32; 3] {
    [le32_or_0(d, o), le32_or_0(d, o + 4), le32_or_0(d, o + 8)]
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
    (used..=used + 8).contains(&(le32_or_0(d, count_at) as usize))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
pub struct Names {
    pub by_id: HashMap<u32, String>,
    pub by_name: HashMap<String, u32>,
    /// "(empty)" first, then every name, sorted.
    pub all: Arc<Vec<String>>,
}

impl Names {
    pub fn new<'a>(items: impl Iterator<Item = (u32, &'a str)> + Clone) -> Names {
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

    pub fn name(&self, id: u32, what: &str) -> String {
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
#[cfg(any(test, feature = "testing"))]
pub fn good_id(name: &str) -> Option<u32> {
    names(Kind::Good).by_name.get(name).copied()
}

/// The most of a good the character can carry, by name.
#[cfg(any(test, feature = "testing"))]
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

/// Crystal Tears for the Flask of Wondrous Physick.
fn is_tear(id: u32) -> bool {
    (11_000..12_000).contains(&id) || (2_011_000..2_012_000).contains(&id)
}

/// Great Runes restored at their Divine Tower.
fn is_great_rune(id: u32) -> bool {
    (191..=196).contains(&id)
}

/// Can the Ash of War `ash` go on this weapon?
fn fits(ash: u32, base: u32) -> bool {
    let class = FITTED.binary_search_by_key(&base, |w| w.0).ok().map(|i| FITTED[i].1);
    let on = ASH_FITS.binary_search_by_key(&ash, |a| a.0).map_or(0, |i| ASH_FITS[i].1);
    class.is_some_and(|c| on & (1 << c) != 0)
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

/// Leaves per row: item, quantity, level, affinity, Ash of War.
const FIELDS: usize = 5;

#[derive(Clone, Debug)]
struct Row {
    list: usize,
    kind: Kind,
    off: usize,
    /// Pointers to its fields (all but the item only where the kind has them).
    ptrs: [Option<String>; FIELDS],
    /// Handle when the file was read.
    handle: Option<u32>,
    orig_name: String,
    orig_qty: u32,
    orig_ash: String,
    ga: Option<Ga>,
    /// Worn, held, or in a quick slot or the pouch.
    equipped: bool,
}

impl Row {
    /// A flask changes with its level only, and a Talisman Pouch the character has stays.
    fn stays(&self) -> bool {
        self.kind == Kind::Good && self.handle.is_some_and(|h| h == GOOD | TALISMAN_POUCH || is_flask(h & 0x0FFF_FFFF))
    }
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

/// A setting of its own next to the lists: the byte or bytes at `at`, or a row it follows.
#[derive(Clone, Debug)]
struct Extra {
    ptr: String,
    at: usize,
    orig: Value,
    kind: Setting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Setting {
    /// Most charges of the Crimson or the Cerulean flask.
    Charges(usize),
    /// Upgrade level of both flasks.
    FlaskLevel,
    /// Crystal Tear mixed in the Flask of Wondrous Physick.
    Tear,
    GreatRune,
    TalismanPouches,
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
    /// Leaves after the spells'.
    extras: Vec<Extra>,
    /// Where the equipped items' ids are (quick slots and pouch from the 23rd).
    worn_ids: usize,
    /// Spells the character carries, by name, sorted, "(empty)" first.
    known_spells: Arc<Vec<String>>,
    /// Leaves after the extras'.
    worn: Vec<WornSlot>,
    /// What the carried items are called there, by their place in the file.
    worn_labels: OnceLock<HashMap<usize, String>>,
    /// The places that can be left empty.
    bare: BTreeSet<usize>,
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
    let n_ammo = le32_or_0(d, ammo) as usize;
    let equipped_at = ammo + 4 + 8 * n_ammo;
    let mut equipped: BTreeSet<u32> = BTreeSet::new();
    for (at, len) in [(vigor + WORN_FROM_VIGOR, WORN_LEN), (equip_items, EQUIP_ITEMS_LEN), (equipped_at, EQUIPPED_LEN)] {
        for i in 0..len / 4 {
            let v = le32_or_0(d, at + i * 4);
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
    if n_ammo < MAX_REFILLS && st_next + 8 <= d.len() {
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

/// The New Game+ cycle (0 is the first playthrough), from event flags 50 to 57: the game keeps
/// the one for the current cycle set. `None` unless exactly one of them is.
pub fn cycle(d: &[u8], vigor: usize) -> Option<u32> {
    let at = locate(d, vigor)?.flags_at?;
    // A byte holds eight flags, the lowest number in its highest bit.
    let mut on = (0..8).filter(|n| d[at + (50 + n) / 8] & (0x80 >> ((50 + n) % 8)) != 0);
    let n = on.next()?;
    on.next().is_none().then_some(n as u32)
}

fn is_spell(id: u32) -> bool {
    (4000..8000).contains(&id) || (2_004_000..2_008_000).contains(&id)
}

/// The memorised spell slots (id and the second value, `None` when empty), or `None` if one
/// doesn't look like a spell slot.
fn spell_slots(d: &[u8], at: usize) -> Option<Vec<Option<(u32, u32)>>> {
    (0..SPELL_SLOTS)
        .map(|i| match (le32_or_0(d, at + i * 8), le32_or_0(d, at + i * 8 + 4)) {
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
        let v = le32_or_0(d, o);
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
    o += 4 + 4 * le32_or_0(d, o) as usize; // unlocked regions
    o += 0x28 + 1 + 0x40 + 12 + 0x1008 + 0x34; // horse, menu and trophy data
    let acquired = o;
    o += 8 + ACQUIRED_CAP * 16; // items ever acquired
    o += 0x408 + 0x1D; // tutorial data, deaths, online state, play time
    let flags = o;
    o += 0x1B_F99F + 1; // event flags
    for _ in 0..5 {
        o += 4 + le32_or_0(d, o) as usize;
        if o > d.len() {
            return None;
        }
    }
    o += 0x3D + 0xF; // position
    if le32_or_0(d, o) != 2 {
        return None;
    }
    o += 4 + 0x2_0000 + 12 + 12 + 0x10 + 8 + 0x20 + 0x32 + 0x80;
    (o <= d.len()).then_some((acquired, flags, o))
}

/// Puts `ids` into the sorted list of items ever acquired. Entries are 16 bytes (id, a flag,
/// a value, zero) up to patch 1.10 and 8 bytes (id, flag) since; the ids only come out in
/// order when read the right way.
fn note_acquired(d: &mut [u8], at: usize, ids: &BTreeSet<u32>) -> Result<(), String> {
    let n = le32_or_0(d, at) as usize;
    let first = at + 8;
    let read = |d: &[u8], len: usize| -> Option<Vec<u32>> {
        let v: Vec<u32> = (0..n).map(|i| le32_or_0(d, first + i * len)).collect();
        v.windows(2).all(|w| w[0] < w[1]).then_some(v)
    };
    if n > ACQUIRED_CAP || first + ACQUIRED_CAP * 16 > d.len() {
        return Err(NOT_UNDERSTOOD.into());
    }
    // With one entry or none both readings work; the slot's version settles it.
    let old = n < 2 && le32_or_0(d, 0) < 200;
    let (len, have) = [16, 8]
        .into_iter()
        .filter(|&l| n >= 2 || (l == 16) == old)
        .find_map(|l| read(d, l).map(|v| (l, v)))
        .ok_or(NOT_UNDERSTOOD)?;
    let new: Vec<u32> = ids.iter().copied().filter(|id| have.binary_search(id).is_err()).collect();
    if have.len() + new.len() > ACQUIRED_CAP {
        return Err(problem!(NoRoom, "this save's list of items ever acquired is full").into());
    }
    let mut entries: Vec<Vec<u8>> = (0..n).map(|i| d[first + i * len..first + (i + 1) * len].to_vec()).collect();
    for id in &new {
        let mut e = vec![0; len];
        put32(&mut e, 0, *id);
        put32(&mut e, 4, if len == 16 { 0xFFFF_FF01 } else { 1 });
        entries.push(e);
    }
    entries.sort_by_key(|e| le32_or_0(e, 0));
    for (i, e) in entries.iter().enumerate() {
        d[first + i * len..first + (i + 1) * len].copy_from_slice(e);
    }
    put32(d, at, entries.len() as u32);
    Ok(())
}

const NOT_UNDERSTOOD: &str = "this save's item lists aren't laid out as expected, so nothing was added";

/// The refill list with `add` put in, or `None` if it isn't the sorted list it should be.
fn with_refills(d: &[u8], at: usize, add: &BTreeMap<u32, bool>) -> Option<Vec<u8>> {
    let n = le32_or_0(d, at) as usize;
    if n >= MAX_REFILLS {
        return None;
    }
    let have: Vec<(u32, u32)> = (0..n).map(|i| (le32_or_0(d, at + 4 + i * 8), le32_or_0(d, at + 8 + i * 8))).collect();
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
    let mut o = ga_start(d);
    for _ in 0..GA_COUNT {
        o += record_len(le32_or_0(d, o));
    }
    (o + 0x34 + INV_FROM_VIGOR < d.len()).then_some(o + 0x34)
}

/// The item table's used entries by handle and its length, if it ends where the character
/// data begins.
fn read_table(d: &[u8], vigor: usize) -> Option<(HashMap<u32, Ga>, usize)> {
    if after_table(d) != Some(vigor) {
        return None;
    }
    let mut o = ga_start(d);
    let mut by_handle = HashMap::new();
    for _ in 0..GA_COUNT {
        let (h, id) = (le32_or_0(d, o), le32_or_0(d, o + 4));
        let len = record_len(h);
        if h != 0 {
            let aow = if len == 21 { le32_or_0(d, o + 16) } else { 0 };
            by_handle.insert(h, Ga { off: o, len, id, aow });
        }
        o += len;
    }
    Some((by_handle, o - ga_start(d)))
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
            (Some((by_handle, len)), Some(_)) if lay_out(&table_entries(d, by_handle)).is_some_and(|t| t == d[ga_start(d)..ga_start(d) + len]) => Some(Table { len: *len }),
            _ => None,
        },
        spare: loc.used_end.map_or(0, |end| d.len() - end),
        refill_at: loc.refill_at,
        acquired_at: loc.acquired_at,
        old_places: false,
        flags: vec![],
        spells: vec![],
        extras: vec![],
        worn_ids: loc.refill_at + 4 + 8 * le32_or_0(d, loc.refill_at) as usize,
        known_spells: Arc::new(vec![]),
        worn: vec![],
        worn_labels: OnceLock::new(),
        bare: BTreeSet::new(),
    };
    let ga = table.map(|t| t.0).unwrap_or_default();
    let mut loc = loc;
    // An ash stays put while it's on a weapon that isn't in the lists (see `check_with` for the rest).
    let listed: BTreeSet<u32> = inv.lists.iter().flat_map(|l| (0..l.cap).map(|k| le32_or_0(d, l.start + k * ENTRY))).collect();
    loc.equipped.extend(ga.iter().filter(|(h, g)| g.len == 21 && g.aow != 0 && g.aow != u32::MAX && (inv.table.is_none() || !listed.contains(h))).map(|(_, g)| g.aow));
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
            if matches!(kind, Kind::Weapon | Kind::Armor | Kind::Ash) && handle.is_some() && g.is_none_or(|g| is_bare(g.id)) {
                continue; // not in the item table, or bare hands or skin: leave it alone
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
            let mut ptrs: [Option<String>; FIELDS] = Default::default();
            let mut ash = EMPTY.to_string();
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
                if let Some(a) = g.and_then(|g| ga.get(&g.aow)) {
                    ash = names(Kind::Ash).name(a.id & 0x0FFF_FFFF, kind_word(Kind::Ash));
                }
                slot.insert("Ash of War".into(), Value::from(ash.clone()));
                ptrs[4] = Some(format!("{base}/Ash of War"));
            }
            sections[sec_i].1.insert(key, Value::Object(slot));
            let r = inv.rows.len();
            for (f, p) in ptrs.iter().enumerate() {
                if let Some(p) = p {
                    editable.insert(p.clone(), first_leaf + r * FIELDS + f);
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
                orig_ash: ash,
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
        let leaf0 = first_leaf + inv.rows.len() * FIELDS;
        for (section, list) in [("Sites of Grace", GRACES), ("Bosses defeated", BOSSES), ("Cookbooks", COOKBOOKS), ("Whetblades", WHETBLADES), ("Map fragments", MAPS), ("Summoning pools", SUMMONING_POOLS), ("Colosseums", COLOSSEUMS), ("Bell bearings", BELL_BEARINGS)] {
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
    let leaf0 = first_leaf + inv.rows.len() * FIELDS;
    if let Some(list) = loc.gestures_at.and_then(|at| gesture_list(d, at)) {
        // The wheel holds each gesture as one less than its id; an empty place holds -2.
        let wheel: BTreeSet<u32> = (0..6).map(|i| le32_or_0(d, loc.wheel_at + i * 4).wrapping_add(1)).collect();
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
        let carried: Vec<u32> = inv.lists.iter().take(2).flat_map(|l| (0..l.cap).map(move |i| le32_or_0(d, l.start + i * ENTRY))).filter(|h| h >> 28 == 0xB).map(|h| h & 0x0FFF_FFFF).collect();
        let stones = inv.lists.get(1).and_then(|l| (0..l.cap).find(|i| le32_or_0(d, l.start + i * ENTRY) == GOOD | MEMORY_STONE).map(|i| le32_or_0(d, l.start + i * ENTRY + 4) as usize)).unwrap_or(0);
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
    inv.build_extras(d, root, editable);
    inv.build_worn(d, root, editable);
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

/// The Shadow of the Erdtree bell bearings, by name.
pub fn dlc_bells() -> impl Iterator<Item = &'static str> {
    BELL_BEARINGS[BASE_BELLS..].iter().map(|g| g.0)
}

/// The Shadow of the Erdtree cookbooks and map entries, by name.
pub fn dlc_extras() -> impl Iterator<Item = &'static str> {
    COOKBOOKS[BASE_COOKBOOKS..].iter().chain(&MAPS[BASE_MAPS..]).map(|g| g.0)
}

impl Inventory {
    /// (row, field: 0 item, 1 quantity, 2 level, 3 affinity) for one of these leaves.
    fn row(&self, leaf: usize) -> Option<(&Row, usize)> {
        let i = leaf.checked_sub(self.first_leaf)?;
        self.rows.get(i / FIELDS).map(|r| (r, i % FIELDS))
    }

    fn flag(&self, leaf: usize) -> Option<&Flag> {
        let i = leaf.checked_sub(self.first_leaf + self.rows.len() * FIELDS)?;
        self.flags.get(i)
    }

    fn spell(&self, leaf: usize) -> Option<&Spell> {
        let i = leaf.checked_sub(self.first_leaf + self.rows.len() * FIELDS + self.flags.len())?;
        self.spells.get(i)
    }

    fn extra(&self, leaf: usize) -> Option<&Extra> {
        let i = leaf.checked_sub(self.extras_leaf())?;
        self.extras.get(i)
    }

    fn extras_leaf(&self) -> usize {
        self.first_leaf + self.rows.len() * FIELDS + self.flags.len() + self.spells.len()
    }

    pub fn owns(&self, leaf: usize) -> bool {
        self.row(leaf).is_some() || self.flag(leaf).is_some() || self.spell(leaf).is_some() || self.extra(leaf).is_some() || self.worn_slot(leaf).is_some()
    }

    /// The first carried row holding goods that `pick` wants, as the file has them.
    fn carried(&self, pick: impl Fn(u32) -> bool) -> Option<(&Row, u32)> {
        self.rows.iter().filter(|r| r.list < 2 && r.kind == Kind::Good).find_map(|r| r.handle.map(|h| (r, h & 0x0FFF_FFFF)).filter(|(_, id)| pick(*id)))
    }

    /// The goods that `pick` wants among those carried in the view, by name.
    fn owned(&self, view: &Value, pick: impl Fn(u32) -> bool) -> BTreeSet<String> {
        self.rows
            .iter()
            .filter(|r| r.list < 2 && r.kind == Kind::Good)
            .filter_map(|r| Self::get(r, view, 0).and_then(Value::as_str))
            .filter(|n| Self::id_of(Kind::Good, n).is_some_and(&pick))
            .map(str::to_string)
            .collect()
    }

    /// Flasks, the Great Rune and talisman slots, each only where the save holds what's expected.
    fn build_extras(&mut self, d: &[u8], root: &mut Map<String, Value>, editable: &mut HashMap<String, usize>) {
        let goods = names(Kind::Good);
        let mut found: Vec<(&str, &str, usize, Value, Setting)> = vec![];
        let charges = [0, 1].map(|i| d[self.vigor + CHARGES_FROM_VIGOR + i] as u64);
        let levels: Vec<u32> = FLASKS.iter().filter_map(|f| self.carried(|id| f.contains(&id)).map(|(_, id)| (id - f.start()) / 2)).collect();
        if levels.len() == 2 && (1..=MAX_CHARGES).contains(&(charges[0] + charges[1])) {
            for (i, name) in ["Crimson Tears charges", "Cerulean Tears charges"].into_iter().enumerate() {
                found.push(("Flasks", name, self.vigor + CHARGES_FROM_VIGOR + i, charges[i].into(), Setting::Charges(i)));
            }
            if levels[0] == levels[1] {
                found.push(("Flasks", "Flask level", 0, levels[0].into(), Setting::FlaskLevel));
            }
        }
        let tears = [0, 4].map(|o| (self.worn_ids + EQUIPPED_LEN + o, le32_or_0(d, self.worn_ids + EQUIPPED_LEN + o)));
        if tears.iter().all(|t| t.1 == u32::MAX || (t.1 >> 28 == 4 && is_tear(t.1 & 0x0FFF_FFFF))) && self.carried(is_tear).is_some() {
            for (name, (at, t)) in ["Physick tear 1", "Physick tear 2"].into_iter().zip(tears) {
                let v = if t == u32::MAX { EMPTY.into() } else { goods.name(t & 0x0FFF_FFFF, "Item") };
                found.push(("Flasks", name, at, v.into(), Setting::Tear));
            }
        }
        let at = self.spells_end() + GREAT_RUNE;
        let (rune, place) = (le32_or_0(d, at), le32_or_0(d, at + 4));
        let on = rune >> 28 == 0xB && is_great_rune(rune & 0x0FFF_FFFF);
        if (on || (rune == 0 && place == u32::MAX)) && self.carried(is_great_rune).is_some() {
            let v = if on { goods.name(rune & 0x0FFF_FFFF, "Item") } else { EMPTY.into() };
            found.push(("Great Rune", "Equipped", at, v.into(), Setting::GreatRune));
        }
        let pouches = d[self.vigor + POUCHES_FROM_VIGOR] as u32;
        let held = self.carried(|id| id == TALISMAN_POUCH).map_or(0, |(r, _)| r.orig_qty);
        if pouches == held && held <= MAX_POUCHES {
            found.push(("Character", "Talisman pouches", self.vigor + POUCHES_FROM_VIGOR, held.into(), Setting::TalismanPouches));
        }
        let leaf0 = self.extras_leaf();
        for (section, name, at, orig, kind) in found {
            let ptr = format!("/{section}/{name}");
            if let Some(m) = root.entry(section).or_insert_with(|| Value::Object(Map::new())).as_object_mut() {
                m.insert(name.into(), orig.clone());
            }
            editable.insert(ptr.clone(), leaf0 + self.extras.len());
            self.extras.push(Extra { ptr, at, orig, kind });
        }
    }

    /// Where the equipped items (quick slots, pouch, Great Rune) start.
    fn spells_end(&self) -> usize {
        self.refill_at - GESTURES_LEN - EQUIP_ITEMS_LEN
    }

    fn setting(&self, kind: Setting) -> Option<&Extra> {
        self.extras.iter().find(|e| e.kind == kind)
    }

    fn check_extra(&self, e: &Extra, v: &Value) -> Result<(), String> {
        match e.kind {
            Setting::Charges(_) => int_in(v, 0, MAX_CHARGES.into(), "Charges").map(|_| ()),
            Setting::FlaskLevel => int_in(v, 0, 12, "Flask level").map(|_| ()),
            // A pouch the character has can't be taken away again.
            Setting::TalismanPouches => int_in(v, e.orig.as_u64().unwrap_or(0).into(), MAX_POUCHES.into(), "Talisman pouches").map(|_| ()),
            Setting::Tear | Setting::GreatRune => v.as_str().map(|_| ()).ok_or_else(|| problem!(PickOne).into()),
        }
    }

    /// What a tear slot or the Great Rune can hold: something carried that isn't in use.
    fn picks(&self, e: &Extra, view: &Value) -> Option<Vec<String>> {
        let mut all: Vec<String> = match e.kind {
            Setting::GreatRune => self.owned(view, is_great_rune).into_iter().collect(),
            Setting::Tear => {
                let other = self.extras.iter().find(|o| o.kind == Setting::Tear && o.ptr != e.ptr).and_then(|o| view.pointer(&o.ptr)).and_then(Value::as_str);
                self.owned(view, is_tear).into_iter().filter(|n| Some(n.as_str()) != other).collect()
            }
            _ => return None,
        };
        all.sort_by_key(|n| n.to_lowercase());
        all.insert(0, EMPTY.into());
        // What the save has can stay, unless the other slot took it.
        let elsewhere = |o: &str| self.extras.iter().any(|x| x.kind == e.kind && x.ptr != e.ptr && view.pointer(&x.ptr).and_then(Value::as_str) == Some(o));
        if let Some(o) = e.orig.as_str().filter(|o| !all.iter().any(|n| n == o) && !elsewhere(o)) {
            all.insert(1, o.into());
        }
        Some(all)
    }

    /// The Ashes of War that can go on this row's weapon: ones carried or stored that no other
    /// weapon has.
    fn ashes_for(&self, row: &Row, view: &Value) -> Vec<String> {
        let mut out = vec![EMPTY.to_string()];
        let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
        let Some(base) = Self::id_of(Kind::Weapon, name).filter(|b| FITTED.binary_search_by_key(b, |w| w.0).is_ok()) else { return out };
        let mut left: BTreeMap<&str, i32> = BTreeMap::new();
        for r in &self.rows {
            let (f, n) = match r.kind {
                Kind::Ash => (0, 1),
                Kind::Weapon if r.off != row.off => (4, -1),
                _ => continue,
            };
            if let Some(a) = Self::get(r, view, f).and_then(Value::as_str).filter(|a| *a != EMPTY) {
                *left.entry(a).or_default() += n;
            }
        }
        let mut free: Vec<String> =
            left.into_iter().filter(|(a, n)| *n > 0 && Self::id_of(Kind::Ash, a).is_some_and(|a| fits(a, base))).map(|(a, _)| a.to_string()).collect();
        free.sort_by_key(|n| n.to_lowercase());
        out.extend(free);
        out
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
        if self.worn_slot(leaf).is_some() {
            return v.as_str().map(|_| ()).ok_or_else(|| problem!(PickOne).into());
        }
        if let Some(e) = self.extra(leaf) {
            return self.check_extra(e, v);
        }
        if let Some(f) = self.flag(leaf) {
            let on = v.as_bool().ok_or_else(|| problem!(OnOff).to_string())?;
            if f.on_wheel && !on {
                return Err(problem!(InUse, "this gesture is on your gesture wheel \u{2014} take it off in the game first").into());
            }
            return Ok(());
        }
        if let Some(s) = self.spell(leaf) {
            let name = v.as_str().ok_or(problem!(PickOne))?;
            if name != s.orig && !self.known_spells.iter().any(|k| k == name) {
                return Err(format!("you don't carry \u{201C}{name}\u{201D} \u{2014} only spells you have can be memorised"));
            }
            return Ok(());
        }
        let (row, f) = self.row(leaf).ok_or(problem!(NotInGame))?;
        match f {
            // The item's own limit depends on what the entry holds by then: see `check_with`.
            1 => return int_in(v, 0, 999.max(row.orig_qty.into()), "Quantity").map(|_| ()),
            2 => return int_in(v, 0, 25, "Level").map(|_| ()),
            3 | 4 => return v.as_str().map(|_| ()).ok_or_else(|| problem!(PickOne).into()),
            _ => {}
        }
        let name = v.as_str().ok_or(problem!(PickOne))?;
        let what = kind_word(row.kind).to_lowercase();
        if name != row.orig_name && name != EMPTY && Self::id_of(row.kind, name).is_none() {
            return Err(problem!(NotInGame, fmt "\u{201C}{name}\u{201D} isn't an Elden Ring {what}"));
        }
        if row.equipped && name != row.orig_name {
            return Err(problem!(InUse, fmt "this {what} is equipped or in a quick slot \u{2014} take it off in the game first"));
        }
        // Ammunition both carried and stored can share one item table entry.
        if name != row.orig_name && name != EMPTY && self.rows.iter().any(|r| r.off != row.off && r.ga.is_some() && r.handle == row.handle) {
            return Err("this ammunition is both carried and stored \u{2014} pick the new kind in an empty slot instead".into());
        }
        if name == EMPTY && row.handle.is_some() && !self.removable(row) {
            return Err(problem!(CantRemove, fmt "this {what} can't be removed here"));
        }
        if name != EMPTY && row.handle.is_none() && matches!(row.kind, Kind::Weapon | Kind::Armor | Kind::Ash) && self.table.is_none() {
            return Err(problem!(CantAdd, "new weapons, armor and Ashes of War can't be added to this save").into());
        }
        if name != row.orig_name && row.stays() {
            return Err(format!("{} can't be swapped for something else", row.orig_name));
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
        // A flask holds the charges it was given.
        if let Some(i) = FLASKS.iter().position(|f| row.kind == Kind::Good && f.contains(&id)) {
            if let Some(n) = self.setting(Setting::Charges(i)).and_then(|e| view.pointer(&e.ptr)).and_then(Value::as_u64) {
                max = max.min((n as u32).max(1));
            }
        }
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
        if let Some(w) = self.worn_slot(leaf) {
            return self.check_worn(w, v, view);
        }
        if let Some(e) = self.extra(leaf) {
            if let (Some(all), Some(name)) = (self.picks(e, view), v.as_str()) {
                if !all.iter().any(|n| n == name) {
                    return Err(format!("you don't carry \u{201C}{name}\u{201D}, or it's already in use"));
                }
            }
            if let Setting::Charges(i) = e.kind {
                let other = self.setting(Setting::Charges(1 - i)).and_then(|o| view.pointer(&o.ptr)).and_then(Value::as_u64).unwrap_or(0);
                if v.as_u64().unwrap_or(0) + other == 0 {
                    return Err("one flask needs at least one charge".into());
                }
                if v.as_u64().unwrap_or(0) + other > MAX_CHARGES {
                    return Err(format!("the two flasks share {MAX_CHARGES} charges: lower the other one first"));
                }
            }
            return Ok(());
        }
        if let Some((s, name)) = self.spell(leaf).zip(v.as_str()) {
            if name != EMPTY && self.other_spells(s, view).contains(name) {
                return Err(format!("\u{201C}{name}\u{201D} is already memorised \u{2014} pick another spell"));
            }
        }
        let Some((row, f)) = self.row(leaf) else { return Ok(()) };
        match f {
            0 => {
                let name = v.as_str().unwrap_or(EMPTY);
                let now = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
                if name != now && row.kind == Kind::Good && row.list < 2 && self.spells.iter().any(|s| now != EMPTY && view.pointer(&s.ptr).and_then(Value::as_str) == Some(now)) {
                    return Err(problem!(InUse, fmt "\u{201C}{now}\u{201D} is memorised \u{2014} take it out of its memory slot first"));
                }
                if name != now && row.list < 2 && self.extras.iter().any(|e| matches!(e.kind, Setting::Tear | Setting::GreatRune) && now != EMPTY && view.pointer(&e.ptr).and_then(Value::as_str) == Some(now)) {
                    return Err(problem!(InUse, fmt "\u{201C}{now}\u{201D} is in use \u{2014} take it off first"));
                }
                if row.kind == Kind::Ash && name != now && self.fitted(now, view) >= self.rows.iter().filter(|r| r.kind == Kind::Ash && Self::get(r, view, 0).and_then(Value::as_str) == Some(now)).count() && now != EMPTY {
                    return Err(problem!(InUse, fmt "\u{201C}{now}\u{201D} is on a weapon \u{2014} take it off first"));
                }
                if name != now && self.worn_by(row, view).is_some() {
                    return Err(problem!(InUse, fmt "\u{201C}{now}\u{201D} is equipped \u{2014} pick something else for that equipment slot first"));
                }
                if name != EMPTY && name != now {
                    if let Some(&l) = self.elsewhere(row, view).get(name) {
                        return Err(problem!(AlreadyThere, fmt "{} already has {name} \u{2014} change its quantity instead", self.lists[l].section));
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
                if row.handle == Some(GOOD | TALISMAN_POUCH) && v.as_u64().is_some_and(|n| n < row.orig_qty.into()) {
                    return Err(problem!(CantRemove, "talisman slots can't be taken away").into());
                }
                match self.room(row, name, view) {
                    (max, Some(c)) if v.as_u64().is_some_and(|n| n > max.max(1) as u64) => Err(format!("you have {c} for {max} of these")),
                    (max, _) => int_in(v, 0, max.max(1).into(), "Quantity").map(|_| ()),
                }
            }
            3 => {
                let name = Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(EMPTY);
                let now = Self::get(row, view, 3);
                let base = self.weapon_base(row, name);
                if Some(v) != now && !affinity_names(base).iter().any(|a| Some(a.as_str()) == v.as_str()) {
                    return Err("this weapon can't have that affinity".into());
                }
                Ok(())
            }
            4 => {
                let now = Self::get(row, view, 4);
                if Some(v) != now && !self.ashes_for(row, view).iter().any(|a| Some(a.as_str()) == v.as_str()) {
                    return Err(problem!(WrongPlace, "that Ash of War doesn't fit this weapon, or none is free").into());
                }
                if Some(v) != now && self.table.is_none() {
                    return Err("Ashes of War can't be changed on this save".into());
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// How many weapons have this Ash of War on them in the view.
    fn fitted(&self, ash: &str, view: &Value) -> usize {
        self.rows.iter().filter(|r| r.kind == Kind::Weapon && Self::get(r, view, 4).and_then(Value::as_str) == Some(ash)).count()
    }

    /// The weapon called `name` in this row, without level and affinity.
    fn weapon_base(&self, row: &Row, name: &str) -> Option<u32> {
        Self::id_of(Kind::Weapon, name).or_else(|| (name == row.orig_name).then(|| row.ga.map(|g| g.id - g.id % 10_000)).flatten())
    }

    /// Adding, removing or swapping an item moves things, so the saved file reads back with
    /// new items in other slots.
    pub fn reshapes(&self, leaf: usize) -> bool {
        // Memory Stones open more memory slots.
        let opens = |r: &Row, f: usize| f == 1 && r.handle == Some(GOOD | MEMORY_STONE);
        // The equipment slots call a weapon by its level and affinity.
        let renames = |r: &Row, f: usize| (f == 2 || f == 3) && r.list == 0 && !self.worn.is_empty();
        self.row(leaf).is_some_and(|(r, f)| f == 0 || r.handle.is_none() || opens(r, f) || renames(r, f)) || self.extra(leaf).is_some_and(|e| e.kind == Setting::TalismanPouches) || self.worn_slot(leaf).is_some()
    }

    /// Keeps a row consistent: an empty slot holds nothing; a weapon's level and affinity
    /// stay within what it can have.
    pub fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        if let Some(e) = self.extra(leaf) {
            return self.derived_from(e, view);
        }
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
        // Some saves hold entries of none: those can stay as they are.
        let least = (name != row.orig_name || row.orig_qty > 0) as u64;
        match row.kind {
            Kind::Good => set(1, Value::from(if empty { 0 } else { qty.clamp(least, self.room(row, name, view).0.max(1) as u64) })),
            Kind::Weapon => {
                let base = self.weapon_base(row, name);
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
                // An Ash of War that doesn't fit the new weapon comes off.
                let ash = Self::get(row, view, 4).and_then(Value::as_str).unwrap_or(EMPTY);
                if ash != EMPTY && (name != row.orig_name || ash != row.orig_ash) && !base.zip(Self::id_of(Kind::Ash, ash)).is_some_and(|(b, a)| fits(a, b)) {
                    set(4, Value::from(EMPTY));
                }
            }
            _ => {}
        }
        // Both flasks have the same level, which shows as a setting too.
        let level = |id: u32| FLASKS.iter().find(|f| f.contains(&id)).map(|f| (id - f.start()) / 2);
        if let (Some(e), Some(n)) = (self.setting(Setting::FlaskLevel), Self::id_of(row.kind, name).filter(|_| row.kind == Kind::Good).and_then(level)) {
            if view.pointer(&e.ptr).and_then(Value::as_u64) != Some(n.into()) {
                out.push((e.ptr.clone(), n.into()));
                out.extend(self.flasks_at(n).into_iter().filter(|(p, _)| Some(p) != row.ptrs[0].as_ref()));
            }
        }
        // The talisman pouches show as a number of their own too.
        if row.kind == Kind::Good {
            if let Some(e) = self.setting(Setting::TalismanPouches) {
                let n = self.pouch_row(view).and_then(|r| Self::get(r, view, 1)).and_then(Value::as_u64).unwrap_or(0);
                let involved = row.handle == Some(GOOD | TALISMAN_POUCH) || Self::id_of(Kind::Good, name) == Some(TALISMAN_POUCH) || n == 0;
                if involved && view.pointer(&e.ptr).and_then(Value::as_u64) != Some(n) {
                    out.push((e.ptr.clone(), n.into()));
                }
            }
        }
        out
    }

    fn pouch_row(&self, view: &Value) -> Option<&Row> {
        self.rows.iter().find(|r| r.list < 2 && r.kind == Kind::Good && Self::get(r, view, 0).and_then(Value::as_str).and_then(|n| Self::id_of(Kind::Good, n)) == Some(TALISMAN_POUCH))
    }

    /// The names of the carried flasks at level `n`.
    fn flasks_at(&self, n: u32) -> Vec<(String, Value)> {
        let mut out = vec![];
        for f in &FLASKS {
            for r in self.rows.iter().filter(|r| r.kind == Kind::Good && r.list < 2) {
                let Some(id) = r.handle.map(|h| h & 0x0FFF_FFFF).filter(|id| f.contains(id)) else { continue };
                if let Some(p) = &r.ptrs[0] {
                    out.push((p.clone(), names(Kind::Good).name(f.start() + 2 * n + id % 2, "Item").into()));
                }
            }
        }
        out
    }

    /// The item rows that follow a setting.
    fn derived_from(&self, e: &Extra, view: &Value) -> Vec<(String, Value)> {
        let n = view.pointer(&e.ptr).and_then(Value::as_u64).unwrap_or(0) as u32;
        let goods = names(Kind::Good);
        let mut out = vec![];
        match e.kind {
            // Full flasks, as after a rest. An empty flask is another item, so it stays empty.
            Setting::Charges(i) => {
                if let Some((r, id)) = self.carried(|id| FLASKS[i].contains(&id)) {
                    if let (true, Some(q)) = (id % 2 == 1, &r.ptrs[1]) {
                        out.push((q.clone(), n.max(1).into()));
                    }
                }
            }
            Setting::FlaskLevel => out = self.flasks_at(n),
            Setting::TalismanPouches => {
                let row = self.pouch_row(view).or_else(|| {
                    let list = if self.old_places { 0 } else { 1 };
                    self.rows.iter().find(|r| r.list == list && r.kind == Kind::Good && Self::get(r, view, 0).is_some_and(|v| v == EMPTY))
                });
                if let Some([Some(item), Some(qty), ..]) = row.map(|r| &r.ptrs) {
                    out.push((item.clone(), if n == 0 { EMPTY.into() } else { goods.name(TALISMAN_POUCH, "Item").into() }));
                    out.push((qty.clone(), n.into()));
                }
            }
            Setting::Tear | Setting::GreatRune => {}
        }
        out
    }

    pub fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        if let Some(w) = self.worn_slot(leaf) {
            return Some(Arc::new(self.wearable(w, view)));
        }
        if let Some(e) = self.extra(leaf) {
            return self.picks(e, view).map(Arc::new);
        }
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
                let base = self.weapon_base(row, name);
                return Some(Arc::new(affinity_names(if name == EMPTY { None } else { base })));
            }
            4 => {
                let mut all = self.ashes_for(row, view);
                if let Some(now) = Self::get(row, view, 4).and_then(Value::as_str).filter(|a| !all.iter().any(|b| b == a)) {
                    all.insert(1, now.to_string());
                }
                return Some(Arc::new(all));
            }
            _ => return None,
        }
        let taken = self.elsewhere(row, view);
        if row.stays() {
            return Some(Arc::new(vec![Self::get(row, view, 0).and_then(Value::as_str).unwrap_or(&row.orig_name).to_string()]));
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
                    let id = Self::id_of(Kind::Good, name).filter(|&id| is_spell(id)).ok_or_else(|| problem!(NotInGame, fmt "\u{201C}{name}\u{201D} isn't an Elden Ring spell"))?;
                    (id, u32::MAX)
                };
                put32(out, s.at, id);
                put32(out, s.at + 4, second);
            }
        }
        let touched: BTreeSet<usize> = changes.iter().filter_map(|(l, _)| l.checked_sub(self.first_leaf).map(|i| i / FIELDS)).filter(|&r| r < self.rows.len()).collect();
        let settings: Vec<&Extra> = changes.iter().filter_map(|(l, _)| self.extra(*l)).collect();
        let dressed = changes.iter().any(|(l, _)| self.worn_slot(*l).is_some());
        if touched.is_empty() && settings.is_empty() && !dressed {
            return Ok(());
        }
        let mut pending = Pending::default();
        let mut swapped = vec![];
        for r in touched {
            let row = &self.rows[r];
            let what = kind_word(row.kind).to_lowercase();
            let id = self.wanted(row, view)?;
            let qty = match row.kind {
                Kind::Good | Kind::Weapon => (Self::get(row, view, 1).and_then(Value::as_u64).unwrap_or(1) as u32).max((row.handle.is_none() || row.orig_qty > 0) as u32),
                _ => 1,
            };
            let o = row.off;
            match (row.handle, id) {
                (None, None) => {}
                (Some(h), None) => {
                    out[o..o + ENTRY].fill(0);
                    let at = self.lists[row.list].count_at;
                    let n = le32_or_0(out, at).saturating_sub(1);
                    put32(out, at, n);
                    if row.ga.is_some() {
                        pending.gone.push(h);
                    }
                }
                (None, Some(id)) => {
                    pending.new.push((row, id, qty));
                    let ash = Self::get(row, view, 4).and_then(Value::as_str).unwrap_or(EMPTY);
                    if ash != EMPTY {
                        pending.fits.push((o, Self::id_of(Kind::Ash, ash)));
                    }
                }
                (Some(h), Some(id)) => match (row.kind, row.ga) {
                    (Kind::Weapon | Kind::Armor | Kind::Ash, Some(g)) => {
                        put32(out, g.off + 4, id);
                        if row.kind == Kind::Weapon {
                            put32(out, o + 4, qty);
                            let ash = Self::get(row, view, 4).and_then(Value::as_str).unwrap_or(EMPTY);
                            if ash != row.orig_ash {
                                pending.fits.push((o, Self::id_of(Kind::Ash, ash)));
                            }
                        }
                        if id != g.id {
                            pending.note(row.kind, id);
                        }
                    }
                    (Kind::Good | Kind::Talisman, _) => {
                        let nh = if row.kind == Kind::Good { GOOD } else { TALISMAN } | id;
                        if nh != h {
                            put32(out, o, nh);
                            swapped.push((row, nh));
                            if is_flask(id) && row.kind == Kind::Good {
                                self.same_quick_slots(out, h & 0x0FFF_FFFF, id);
                            } else {
                                pending.note(row.kind, id);
                            }
                        }
                        if row.kind == Kind::Good {
                            put32(out, o + 4, qty);
                        }
                    }
                    _ => return Err(format!("this {what} isn't in the item table")),
                },
            }
        }
        // A weapon whose own Ash of War entry goes or becomes another takes the next of the kind.
        let changed: BTreeSet<u32> = self
            .rows
            .iter()
            .filter(|r| r.kind == Kind::Ash && Self::get(r, view, 0).and_then(Value::as_str) != Some(&r.orig_name))
            .filter_map(|r| r.handle)
            .collect();
        for r in self.rows.iter().filter(|r| r.kind == Kind::Weapon && r.ga.is_some_and(|g| g.len == 21 && changed.contains(&g.aow))) {
            let kept = Self::get(r, view, 0).is_some_and(|n| n != EMPTY) && !pending.fits.iter().any(|(o, _)| *o == r.off);
            if kept {
                let ash = Self::get(r, view, 4).and_then(Value::as_str).unwrap_or(EMPTY);
                pending.fits.push((r.off, Self::id_of(Kind::Ash, ash)));
            }
        }
        self.write_worn(out, view)?;
        // An entry another list still uses stays.
        pending.gone.retain(|&h| !self.lists.iter().any(|l| (0..l.cap).any(|k| le32_or_0(out, l.start + k * ENTRY) == h)));
        let table = self.place(out, &mut pending)?;
        for (row, handle) in swapped {
            self.once(out, row, handle)?;
        }
        if let Some(at) = self.acquired_at {
            note_acquired(out, at, &pending.acquired)?;
        } else if pending.new.iter().any(|(r, _, _)| matches!(r.kind, Kind::Weapon | Kind::Armor | Kind::Ash)) {
            return Err(NOT_UNDERSTOOD.into());
        }
        for e in settings {
            self.write_setting(out, e, view)?;
        }
        // What's in use has to stay among the items (checked before the table moves them).
        for e in self.extras.iter().filter(|e| matches!(e.kind, Setting::Tear | Setting::GreatRune)) {
            let name = view.pointer(&e.ptr).and_then(Value::as_str).unwrap_or(EMPTY);
            let Some(id) = Self::id_of(Kind::Good, name) else { continue };
            let carried = self.lists.iter().take(2).any(|l| (0..l.cap).any(|k| le32_or_0(out, l.start + k * ENTRY) == GOOD | id));
            if !carried && (e.orig != *name || self.carried(|i| i == id).is_some()) {
                return Err(problem!(InUse, fmt "\u{201C}{name}\u{201D} is in use \u{2014} take it off before removing it"));
            }
            if self.extras.iter().any(|o| o.kind == e.kind && o.ptr != e.ptr && view.pointer(&o.ptr) == Some(&Value::from(name)) && (e.orig != *name || o.orig != *name)) {
                return Err(format!("\u{201C}{name}\u{201D} is in both tear slots \u{2014} pick another"));
            }
        }
        for s in &self.spells {
            let name = view.pointer(&s.ptr).and_then(Value::as_str).unwrap_or(EMPTY);
            let Some(id) = Self::id_of(Kind::Good, name).filter(|_| self.known_spells.iter().any(|k| k == name)) else { continue };
            let carried = self.lists.iter().take(2).any(|l| (0..l.cap).any(|k| le32_or_0(out, l.start + k * ENTRY) == GOOD | id));
            if !carried {
                return Err(problem!(InUse, fmt "\u{201C}{name}\u{201D} is memorised \u{2014} take it out of its memory slot before removing it"));
            }
        }
        // Last, the two sections that change length, the later one first. The slot keeps its
        // size: unused bytes at the end make up the difference.
        let len = out.len();
        let mut spare = self.spare;
        let old = 4 + 8 * le32_or_0(out, self.refill_at) as usize;
        let mut vigor = self.vigor;
        if let Some(t) = table {
            let was = self.table.as_ref().map_or(0, |t| t.len);
            if t.len() > was + spare {
                return Err(problem!(NoRoom, "there's no room left in this save for more weapons and armor").into());
            }
            spare = spare + was - t.len();
            vigor = vigor + t.len() - was;
            // A save with no room left for a refill entry goes without: that only means the
            // item isn't topped up from storage until the game lists it itself.
            self.refill(out, &pending, old, spare);
            let start = ga_start(out);
            out.splice(start..start + was, t);
        } else {
            self.refill(out, &pending, old, spare);
        }
        out.resize(len, 0);
        self.confirm(out, vigor, view)
    }

    /// The quick slots and the pouch refer to a flask by its level.
    fn same_quick_slots(&self, out: &mut [u8], old: u32, new: u32) {
        for o in QUICK_IDS.map(|i| self.worn_ids + i * 4) {
            if le32_or_0(out, o) == GOOD_ID | old {
                put32(out, o, GOOD_ID | new);
            }
        }
    }

    fn write_setting(&self, out: &mut [u8], e: &Extra, view: &Value) -> Result<(), String> {
        let v = view.pointer(&e.ptr).ok_or(problem!(NotInGame))?;
        self.check_extra(e, v)?;
        let n = v.as_u64().unwrap_or(0) as u8;
        let id = v.as_str().filter(|n| *n != EMPTY).and_then(|n| Self::id_of(Kind::Good, n));
        // Where the item is: key items count from 0, the others go on from there.
        let place = |id: u32| {
            [(1, 0), (0, KEY_CAP)].into_iter().find_map(|(l, first)| {
                let l = &self.lists[l];
                (0..l.cap).find(|k| le32_or_0(out, l.start + k * ENTRY) == GOOD | id).map(|k| (first + k) as u32)
            })
        };
        let gone = || format!("{v} isn't among the items");
        match e.kind {
            Setting::Charges(_) | Setting::TalismanPouches => out[e.at] = n,
            Setting::FlaskLevel => {} // the flasks' rows
            Setting::Tear => {
                if let Some(id) = id {
                    place(id).ok_or_else(gone)?;
                }
                put32(out, e.at, id.map_or(u32::MAX, |id| GOOD_ID | id));
            }
            Setting::GreatRune => {
                let (h, at) = match id {
                    Some(id) => (GOOD | id, place(id).ok_or_else(gone)?),
                    None => (0, u32::MAX),
                };
                put32(out, e.at, h);
                put32(out, e.at + 4, at);
            }
        }
        Ok(())
    }

    fn refill(&self, out: &mut Vec<u8>, pending: &Pending, old: usize, spare: usize) {
        if pending.refills.is_empty() {
            return;
        }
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
            _ => Self::id_of(row.kind, name).ok_or_else(|| problem!(NotInGame, fmt "\u{201C}{name}\u{201D} isn't an Elden Ring {}", kind_word(row.kind).to_lowercase()))?,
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
        if (0..l.cap).filter(|k| le32_or_0(d, l.start + k * ENTRY) == handle).count() > 1 {
            let name = names(row.kind).name(handle & 0x0FFF_FFFF, kind_word(row.kind));
            return Err(problem!(AlreadyThere, fmt "{} already has {name} \u{2014} change its quantity instead", l.section));
        }
        Ok(())
    }

    /// Writes the new items into their lists, and returns the item table when it changed.
    fn place(&self, out: &mut [u8], pending: &mut Pending) -> Result<Option<Vec<u8>>, String> {
        let geared = |k: Kind| matches!(k, Kind::Weapon | Kind::Armor | Kind::Ash);
        let mut entries = match &self.table {
            Some(_) if !pending.gone.is_empty() || !pending.fits.is_empty() || pending.new.iter().any(|n| geared(n.0.kind)) => {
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
        let mut placed = HashMap::new();
        for (row, id, qty) in std::mem::take(&mut pending.new) {
            let handle = match row.kind {
                Kind::Good => GOOD | id,
                Kind::Talisman => TALISMAN | id,
                k => {
                    let e = entries.as_mut().ok_or(NOT_UNDERSTOOD)?;
                    let index = (0..GA_COUNT as u32).find(|i| !used.contains(i)).ok_or(problem!(NoRoom, "the item table is full"))?;
                    used.insert(index);
                    let h = part
                        | index
                        | match k {
                            Kind::Weapon => 0x8000_0000,
                            Kind::Armor => 0x9000_0000,
                            _ => 0xC000_0000,
                        };
                    let mut entry = vec![0; record_len(h)];
                    put32(&mut entry, 0, h);
                    put32(&mut entry, 4, id);
                    e.insert(h, entry);
                    h
                }
            };
            let l = &self.lists[row.list];
            // A slot emptied by this same save waits for the next one, so the file reads back
            // the way the lists look on screen.
            let held: BTreeSet<usize> = self.rows.iter().filter(|r| r.handle.is_some()).map(|r| r.off).collect();
            let free = |k: &usize| le32_or_0(out, l.start + k * ENTRY) == 0 && !held.contains(&(l.start + k * ENTRY));
            let after = (0..l.cap).rfind(|k| !free(k)).map_or(0, |k| k + 1);
            let slot = (after..l.cap).chain(0..after).find(free).ok_or_else(|| problem!(NoRoom, fmt "{} is full", l.section))?;
            let (equip, order) = (le32_or_0(out, l.next_at), le32_or_0(out, l.next_at + 4));
            let o = l.start + slot * ENTRY;
            put32(out, o, handle);
            put32(out, o + 4, qty);
            put32(out, o + 8, if doubled { order * 2 } else { order });
            put32(out, l.next_at + 4, order + 1);
            // Counts on from the key items before the list; adding a key item leaves it alone.
            let first = if row.list == 2 { STORAGE_KEY_CAP } else { KEY_CAP };
            if row.list != 1 {
                put32(out, l.next_at, equip.max((first + slot) as u32));
            }
            let n = le32_or_0(out, l.count_at) + 1;
            put32(out, l.count_at, n);
            if matches!(row.kind, Kind::Good | Kind::Talisman) {
                self.once(out, row, handle)?;
            }
            pending.note(row.kind, id);
            placed.insert(row.off, handle);
        }
        self.fit(out, pending, &placed, entries.as_mut())?;
        entries.map(|e| lay_out(&e).ok_or_else(|| NOT_UNDERSTOOD.to_string())).transpose()
    }

    /// Points weapons at the Ashes of War picked for them: a free one of the kind for each.
    fn fit(&self, out: &[u8], pending: &Pending, placed: &HashMap<usize, u32>, entries: Option<&mut HashMap<u32, Vec<u8>>>) -> Result<(), String> {
        if pending.fits.is_empty() {
            return Ok(());
        }
        let entries = entries.ok_or(NOT_UNDERSTOOD)?;
        let weapon = |off: usize| placed.get(&off).copied().unwrap_or_else(|| le32_or_0(out, off));
        for &(off, _) in &pending.fits {
            put32(entries.get_mut(&weapon(off)).ok_or(NOT_UNDERSTOOD)?, 16, 0);
        }
        let listed: BTreeSet<u32> = self.lists.iter().flat_map(|l| (0..l.cap).map(|k| le32_or_0(out, l.start + k * ENTRY))).filter(|h| h >> 28 == 0xC).collect();
        let mut used: BTreeSet<u32> = entries.values().filter(|e| e.len() == 21).map(|e| le32_or_0(e, 16)).collect();
        for &(off, ash) in &pending.fits {
            let Some(ash) = ash else { continue };
            let free = listed.iter().copied().find(|h| !used.contains(h) && entries.get(h).is_some_and(|e| le32_or_0(e, 4) == ASH_ID | ash));
            let h = free.ok_or_else(|| format!("no \u{201C}{}\u{201D} is free", names(Kind::Ash).name(ash, "Ash of War")))?;
            used.insert(h);
            put32(entries.get_mut(&weapon(off)).ok_or(NOT_UNDERSTOOD)?, 16, h);
        }
        Ok(())
    }

    /// Do the lists hold twice the acquisition order? Some entry is past the next one then.
    fn doubled(&self, d: &[u8]) -> bool {
        le32_or_0(d, 0) >= 200
            || self.lists.iter().any(|l| {
                let next = le32_or_0(d, l.next_at + 4);
                (0..l.cap).any(|k| le32_or_0(d, l.start + k * ENTRY) != 0 && le32_or_0(d, l.start + k * ENTRY + 8) > next)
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
                .map(|r| format!("{} {:?} {:?}", r.list, r.kind, (0..FIELDS).map(|f| Self::get(r, view, f)).collect::<Vec<_>>()))
                .collect();
            v.sort();
            v
        };
        let settings = self.extras.iter().all(|e| view.pointer(&e.ptr) == Some(root.pointer(&e.ptr).unwrap_or(&e.orig)));
        if !settings || !self.same_worn(&back, view) || back.lists.len() != self.lists.len() || held(&back, &root) != held(self, view) {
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
    /// Weapons, by where their list entry is, and the Ash of War each should have.
    fits: Vec<(usize, Option<u32>)>,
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

/// A place for a weapon, ammunition, armor or a talisman the character uses.
#[derive(Clone, Debug)]
struct WornSlot {
    ptr: String,
    /// Which of the 22 places it is.
    place: usize,
    orig: String,
    handle: u32,
}

/// The equipment slots by name, in the order the game's menu has them, and their place in
/// each of the four copies the save keeps.
const WORN_SLOTS: [(&str, usize); 18] = [
    ("Right hand 1", 1),
    ("Right hand 2", 3),
    ("Right hand 3", 5),
    ("Left hand 1", 0),
    ("Left hand 2", 2),
    ("Left hand 3", 4),
    ("Arrows 1", 6),
    ("Arrows 2", 8),
    ("Bolts 1", 7),
    ("Bolts 2", 9),
    ("Head", 12),
    ("Chest", 13),
    ("Arms", 14),
    ("Legs", 15),
    ("Talisman 1", 17),
    ("Talisman 2", 18),
    ("Talisman 3", 19),
    ("Talisman 4", 20),
];
/// Places the game doesn't use.
const UNUSED_PLACES: [usize; 4] = [10, 11, 16, 21];
/// From Vigor: where each item is, its id and its handle (the ids again in `worn_ids`).
const WORN_INDEX: usize = WORN_FROM_VIGOR;
const WORN_ID: usize = WORN_FROM_VIGOR + 0x58 + 0x1C;
const WORN_HANDLE: usize = WORN_FROM_VIGOR + 0x58 + 0x74;
/// The bare head; body, arms and legs follow 100 apart.
const BARE: u32 = 10_000;

/// What the game puts in a hand or on a body part with nothing on it.
fn is_bare(id: u32) -> bool {
    id == UNARMED || (0..4).any(|i| id == ARMOR_ID | (BARE + i * 100))
}

/// Talismans of the same kind that don't share a name or neighbouring ids.
const SAME_KIND: [&[&str]; 3] = [
    &["Green Turtle Talisman", "Two-Headed Turtle Talisman"],
    &["Arrow's Reach Talisman", "Arrow's Soaring Sting Talisman", "Arrow's Sting Talisman"],
    &["Crucible Scale Talisman", "Crucible Feather Talisman", "Fine Crucible Feather Talisman", "Crucible Knot Talisman", "Talisman of All Crucibles"],
];

/// The game lets only one talisman of a kind be worn (say a medallion and its +1).
fn same_kind(a: u32, b: u32) -> bool {
    let n = names(Kind::Talisman);
    let base = |id: u32| n.by_id.get(&id).map(|s| s.split(" +").next().unwrap_or(s));
    a / 10 == b / 10 || base(a).is_some_and(|x| base(b).is_some_and(|y| x == y || SAME_KIND.iter().any(|g| g.contains(&x) && g.contains(&y))))
}

impl Inventory {
    fn worn_slot(&self, leaf: usize) -> Option<&WornSlot> {
        self.worn.get(leaf.checked_sub(self.extras_leaf() + self.extras.len())?)
    }

    /// Bare hands or a bare body part for a place: a carried entry with that item's id.
    fn bare_entry(&self, d: &[u8], place: usize) -> Option<(u32, usize)> {
        let id = match place {
            0..=5 => UNARMED,
            12..=15 => ARMOR_ID | (BARE + (place as u32 - 12) * 100),
            _ => return None,
        };
        let table = read_table(d, self.vigor)?.0;
        let l = &self.lists[0];
        (0..l.cap).map(|k| (le32_or_0(d, l.start + k * ENTRY), k)).find(|(h, _)| table.get(h).is_some_and(|g| g.id == id))
    }

    /// Can this carried item go in this place?
    fn suits(row: &Row, place: usize) -> bool {
        let id = row.ga.map_or(0, |g| g.id & 0x0FFF_FFFF);
        let ammo = (id / 1_000_000) % 100;
        row.list == 0
            && row.handle.is_some()
            && match (row.kind, place) {
                (Kind::Weapon, 0..=5) => !is_ammo(id - id % 10_000),
                (Kind::Weapon, 6 | 8) => matches!(ammo, 50 | 51),
                (Kind::Weapon, 7 | 9) => matches!(ammo, 52 | 53),
                (Kind::Armor, 12..=15) => (id % 1000) / 100 == place as u32 - 12,
                (Kind::Talisman, 17..=20) => true,
                _ => false,
            }
    }

    /// What a carried item is called in the equipment slots: its slot tells copies apart.
    fn worn_label<'a>(&'a self, row: &'a Row) -> &'a str {
        let title = |r: &Row| match (r.kind, r.ga) {
            (Kind::Weapon, Some(g)) => {
                let (level, aff) = (g.id % 100, ((g.id / 100) % 100) as usize);
                let aff = AFFINITIES.get(aff).filter(|_| aff > 0).map_or(String::new(), |a| format!("{a} "));
                format!("{aff}{}{}", r.orig_name, if level > 0 { format!(" +{level}") } else { String::new() })
            }
            _ => r.orig_name.clone(),
        };
        let labels = self.worn_labels.get_or_init(|| {
            let carried = |r: &Row| r.list == 0 && r.handle.is_some();
            let mut copies: HashMap<(Kind, String), usize> = HashMap::new();
            for r in self.rows.iter().filter(|r| carried(r)) {
                *copies.entry((r.kind, title(r))).or_default() += 1;
            }
            let label = |r: &Row| {
                let t = title(r);
                let others = copies.get(&(r.kind, t.clone())).copied().unwrap_or(0) - usize::from(carried(r));
                if others > 0 { format!("{t} (Slot {})", (r.off - self.lists[0].start) / ENTRY + 1) } else { t }
            };
            self.rows.iter().filter(|r| r.list == 0).map(|r| (r.off, label(r))).collect()
        });
        labels.get(&row.off).map_or(row.orig_name.as_str(), String::as_str)
    }

    /// The equipment slots, when every copy of them agrees with the items carried.
    fn build_worn(&mut self, d: &[u8], root: &mut Map<String, Value>, editable: &mut HashMap<String, usize>) {
        let Some((table, _)) = read_table(d, self.vigor) else { return };
        if le32_or_0(d, self.refill_at) as usize >= MAX_REFILLS || self.worn_ids + EQUIPPED_LEN > d.len() {
            return;
        }
        let handle = |p: usize| le32_or_0(d, self.vigor + WORN_HANDLE + p * 4);
        let l = &self.lists[0];
        let sound = |p: usize| match handle(p) {
            0 | u32::MAX => !matches!(p, 0..=5 | 12..=15),
            h => {
                let k = le32_or_0(d, self.vigor + WORN_INDEX + p * 4).wrapping_sub(KEY_CAP as u32) as usize;
                let id = le32_or_0(d, self.vigor + WORN_ID + p * 4);
                k < l.cap && le32_or_0(d, l.start + k * ENTRY) == h && le32_or_0(d, self.worn_ids + p * 4) & 0x0FFF_FFFF == id && (h >> 28 == 0xA || table.contains_key(&h))
            }
        };
        if !UNUSED_PLACES.iter().all(|&p| matches!(handle(p), 0 | u32::MAX)) || !WORN_SLOTS.iter().all(|s| sound(s.1)) {
            return;
        }
        let open = 1 + (d[self.vigor + POUCHES_FROM_VIGOR] as usize).min(MAX_POUCHES as usize);
        let mut m = Map::new();
        let leaf0 = self.extras_leaf() + self.extras.len();
        let mut worn = vec![];
        for (name, place) in WORN_SLOTS {
            let h = handle(place);
            if place >= 17 + open && h == 0 {
                continue;
            }
            // Something the item lists don't show, such as an unknown weapon, can't be named.
            let row = self.rows.iter().find(|r| r.list == 0 && r.handle == Some(h));
            let bare = matches!(h, 0 | u32::MAX) || table.get(&h).is_some_and(|g| is_bare(g.id));
            let orig = match row {
                _ if bare => EMPTY.to_string(),
                Some(r) => self.worn_label(r).to_string(),
                None => return,
            };
            let ptr = format!("/Equipment/{name}");
            m.insert(name.into(), orig.clone().into());
            editable.insert(ptr.clone(), leaf0 + worn.len());
            worn.push(WornSlot { ptr, place, orig, handle: h });
        }
        root.insert("Equipment".into(), Value::Object(m));
        // From here on these follow the equipment slots (see `worn_by`).
        for r in self.rows.iter_mut().filter(|r| matches!(r.kind, Kind::Weapon | Kind::Armor | Kind::Talisman)) {
            r.equipped = false;
        }
        self.worn = worn;
        self.bare = WORN_SLOTS.iter().map(|s| s.1).filter(|&p| matches!(p, 6..=9 | 17..=20) || self.bare_entry(d, p).is_some()).collect();
    }

    fn worn_name<'a>(w: &WornSlot, view: &'a Value) -> &'a str {
        view.pointer(&w.ptr).and_then(Value::as_str).unwrap_or(EMPTY)
    }

    /// The equipment slot this carried item is in.
    fn worn_by(&self, row: &Row, view: &Value) -> Option<&WornSlot> {
        if row.list != 0 || row.handle.is_none() || self.worn.is_empty() {
            return None;
        }
        let label = self.worn_label(row);
        self.worn.iter().find(|w| Self::suits(row, w.place) && Self::worn_name(w, view) == label)
    }

    /// The row an equipment slot's value stands for.
    fn worn_row(&self, w: &WornSlot, name: &str) -> Option<&Row> {
        self.rows.iter().find(|r| Self::suits(r, w.place) && self.worn_label(r) == name)
    }

    /// What can go in this equipment slot: carried items no other slot has.
    fn wearable(&self, w: &WornSlot, view: &Value) -> Vec<String> {
        let taken: Vec<&Row> = self.worn.iter().filter(|o| o.place != w.place).filter_map(|o| self.worn_row(o, Self::worn_name(o, view))).collect();
        let mut all: Vec<String> = self
            .rows
            .iter()
            .filter(|r| Self::suits(r, w.place) && Self::get(r, view, 0).and_then(Value::as_str) == Some(&r.orig_name))
            .filter(|r| !taken.iter().any(|t| t.off == r.off))
            .filter(|r| {
                let id = |r: &Row| r.handle.unwrap_or(0) & 0x0FFF_FFFF;
                r.kind != Kind::Talisman || !taken.iter().any(|t| t.kind == Kind::Talisman && same_kind(id(t), id(r)))
            })
            .map(|r| self.worn_label(r).to_string())
            .collect();
        all.sort_by_cached_key(|n| n.to_lowercase());
        if w.orig == EMPTY || self.bare.contains(&w.place) {
            all.insert(0, EMPTY.into());
        }
        let now = Self::worn_name(w, view);
        if !all.iter().any(|n| n == now) {
            all.insert(0, now.to_string());
        }
        all
    }

    fn check_worn(&self, w: &WornSlot, v: &Value, view: &Value) -> Result<(), String> {
        let name = v.as_str().unwrap_or(EMPTY);
        if name == Self::worn_name(w, view) || self.wearable(w, view).iter().any(|n| n == name) {
            return Ok(());
        }
        if name == EMPTY {
            return Err("this slot can't be emptied here: pick something else for it".into());
        }
        Err(problem!(WrongPlace, fmt "\u{201C}{name}\u{201D} can't go in this slot, or it's in use in another one"))
    }

    /// Writes the equipment slots that changed, and those whose weapon changed its level or affinity.
    fn write_worn(&self, out: &mut [u8], view: &Value) -> Result<(), String> {
        for w in &self.worn {
            let name = Self::worn_name(w, view);
            let (handle, slot, id) = if name == EMPTY {
                if w.orig == EMPTY {
                    continue;
                }
                match self.bare_entry(out, w.place) {
                    Some((h, k)) => (h, k as u32, if w.place < 12 { UNARMED } else { BARE + (w.place as u32 - 12) * 100 }),
                    None if matches!(w.place, 6..=9 | 17..=20) => (0, u32::MAX, u32::MAX),
                    None => return Err("this slot can't be emptied here: pick something else for it".into()),
                }
            } else {
                let row = self.worn_row(w, name).ok_or_else(|| format!("\u{201C}{name}\u{201D} isn't among the items"))?;
                if Self::get(row, view, 0).and_then(Value::as_str) != Some(&row.orig_name) {
                    return Err(problem!(InUse, fmt "\u{201C}{name}\u{201D} is equipped \u{2014} pick something else for that equipment slot first"));
                }
                if self.worn.iter().any(|o| o.place != w.place && self.worn_row(o, Self::worn_name(o, view)).is_some_and(|r| r.off == row.off)) {
                    return Err(format!("\u{201C}{name}\u{201D} is in two equipment slots"));
                }
                let h = row.handle.unwrap_or(0);
                let id = row.ga.map_or(h & 0x0FFF_FFFF, |g| le32_or_0(out, g.off + 4) & 0x0FFF_FFFF);
                if h == w.handle && row.ga.is_none_or(|g| g.id & 0x0FFF_FFFF == id) {
                    continue;
                }
                (h, ((row.off - self.lists[0].start) / ENTRY) as u32, id)
            };
            let kind = match w.place {
                _ if handle == 0 => 0,
                12..=15 => ARMOR_ID,
                17..=20 => TALISMAN_ID,
                _ => 0,
            };
            put32(out, self.vigor + WORN_INDEX + w.place * 4, if handle == 0 { u32::MAX } else { slot + KEY_CAP as u32 });
            put32(out, self.vigor + WORN_ID + w.place * 4, id);
            put32(out, self.vigor + WORN_HANDLE + w.place * 4, handle);
            put32(out, self.worn_ids + w.place * 4, kind | id);
        }
        Ok(())
    }

    /// Does the saved file, read back, wear what was picked?
    fn same_worn(&self, back: &Inventory, view: &Value) -> bool {
        self.worn.iter().all(|w| {
            let name = Self::worn_name(w, view);
            let Some(b) = back.worn.iter().find(|b| b.place == w.place) else { return name == EMPTY };
            match self.worn_row(w, name) {
                Some(row) => row.handle == Some(b.handle),
                None => b.orig == EMPTY,
            }
        })
    }
}

#[cfg(any(test, feature = "testing"))]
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
        put32(d, next, 10);
        put32(d, next + 8 + SPELLS_LEN + GREAT_RUNE + 4, u32::MAX);
        put32(d, next + 4, 100);
        put32(d, vigor + STORAGE_NEXT_FROM_VIGOR + 8 * ammo as usize, 0x80);
        put32(d, vigor + STORAGE_NEXT_FROM_VIGOR + 8 * ammo as usize + 4, 100);
        let ammo_at = next + 8 + SPELLS_LEN + EQUIP_ITEMS_LEN + GESTURES_LEN;
        put32(d, ammo_at, ammo);
        // No tears in the physick.
        let tears = ammo_at + 4 + 8 * ammo as usize + EQUIPPED_LEN;
        put32(d, tears, u32::MAX);
        put32(d, tears + 4, u32::MAX);
    }

    /// An item table of unused entries and `weapons` (handle, id), ending where the
    /// character data at the returned Vigor offset starts; the slot's end marker is set.
    pub fn with_table(d: &mut Vec<u8>, weapons: &[(u32, u32)]) -> usize {
        let entries = weapons
            .iter()
            .map(|&(h, id)| {
                let mut e = vec![0; if h >> 28 == 9 { 16 } else { 21 }];
                put32(&mut e, 0, h);
                put32(&mut e, 4, id);
                (h, e)
            })
            .collect();
        let t = lay_out(&entries).unwrap();
        let start = ga_start(d);
        d[start..start + t.len()].copy_from_slice(&t);
        start + t.len() + 0x34
    }

    /// Where the event flags start (after `mark_end`).
    pub fn flags_at(d: &[u8], vigor: usize) -> Option<usize> {
        locate(d, vigor)?.flags_at
    }

    /// Writes the "2" that `walk_to_end` checks (after the lists are laid out).
    pub fn mark_end(d: &mut [u8], vigor: usize) {
        let loc = locate(d, vigor).unwrap();
        let st = &loc.lists[2];
        let mut o = st.next_at + 8 + 0x40 * 4;
        o += 4 + 4 * le32_or_0(d, o) as usize;
        o += 0x28 + 1 + 0x40 + 12 + 0x1008 + 0x34 + 8 + 0x1B58 * 16 + 0x408 + 0x1D + 0x1B_F99F + 1;
        for _ in 0..5 {
            o += 4 + le32_or_0(d, o) as usize;
        }
        o += 0x3D + 0xF;
        put32(d, o, 2);
    }

    /// Adds goods `id` to list 0 (carried), 1 (key) or 2 (storage) at `slot`.
    pub fn add(d: &mut [u8], vigor: usize, list: usize, slot: usize, id: u32, qty: u32) {
        add_handle(d, vigor, list, slot, GOOD | id, qty);
    }

    pub fn add_handle(d: &mut [u8], vigor: usize, list: usize, slot: usize, handle: u32, qty: u32) {
        let l = &locate(d, vigor).unwrap().lists[list];
        let o = l.start + slot * ENTRY;
        put32(d, o, handle);
        put32(d, o + 4, qty);
        put32(d, o + 8, 50 + slot as u32);
        put32(d, l.count_at, le32_or_0(d, l.count_at) + 1);
    }

    /// Puts goods `id` in the first quick slot.
    pub fn quick(d: &mut [u8], vigor: usize, id: u32) {
        let next = vigor + INV_FROM_VIGOR + 4 + CARRIED_CAP * ENTRY + 4 + KEY_CAP * ENTRY;
        put32(d, next + 8 + SPELLS_LEN, 0x4000_0000 | id);
    }

    /// Wears the item with this handle (first right-hand weapon slot).
    pub fn wear(d: &mut [u8], vigor: usize, handle: u32) {
        put32(d, vigor + WORN_FROM_VIGOR + 4, handle);
    }

    /// Wears the carried item at `slot` in one of the 22 places, in all four copies.
    pub fn equip(d: &mut [u8], vigor: usize, place: usize, slot: usize, id: u32) {
        let l = locate(d, vigor).unwrap();
        let handle = le32_or_0(d, l.lists[0].start + slot * ENTRY);
        put32(d, vigor + WORN_INDEX + place * 4, (slot + KEY_CAP) as u32);
        put32(d, vigor + WORN_ID + place * 4, id & 0x0FFF_FFFF);
        put32(d, vigor + WORN_HANDLE + place * 4, handle);
        let ids = l.lists[0].next_at + 8 + SPELLS_LEN + EQUIP_ITEMS_LEN + GESTURES_LEN;
        put32(d, ids + 4 + 8 * le32_or_0(d, ids) as usize + place * 4, id);
    }

    /// The four copies of what one of the 22 places holds: slot, id, handle and full id.
    pub fn equipped(d: &[u8], vigor: usize, place: usize) -> [u32; 4] {
        let l = locate(d, vigor).unwrap();
        let ids = l.lists[0].next_at + 8 + SPELLS_LEN + EQUIP_ITEMS_LEN + GESTURES_LEN;
        let ids = ids + 4 + 8 * le32_or_0(d, ids) as usize;
        [vigor + WORN_INDEX, vigor + WORN_ID, vigor + WORN_HANDLE, ids].map(|at| le32_or_0(d, at + place * 4))
    }

    /// Where the memorised spells, the gesture wheel and the gesture list start.
    pub fn spells_wheel_gestures(d: &[u8], vigor: usize) -> (usize, usize, Option<usize>) {
        let l = locate(d, vigor).unwrap();
        (l.spells_at, l.wheel_at, l.gestures_at)
    }

    /// The ids in the list of items ever acquired.
    pub fn acquired(d: &[u8], vigor: usize) -> Vec<u32> {
        let at = locate(d, vigor).unwrap().acquired_at.unwrap();
        let len = if le32_or_0(d, 0) < 200 { 16 } else { 8 };
        (0..le32_or_0(d, at) as usize).map(|i| le32_or_0(d, at + 8 + i * len)).collect()
    }

    pub fn refills(d: &[u8], vigor: usize) -> Vec<(u32, u32)> {
        let at = locate(d, vigor).unwrap().refill_at;
        (0..le32_or_0(d, at) as usize).map(|i| (le32_or_0(d, at + 4 + i * 8), le32_or_0(d, at + 8 + i * 8))).collect()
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
                    // Settings that aren't list rows, set to other values the save allows.
                    let settings: Vec<String> = [
                        "/Flasks/Flask level",
                        "/Flasks/Crimson Tears charges",
                        "/Flasks/Cerulean Tears charges",
                        "/Character/Talisman pouches",
                        "/Flasks/Physick tear 1",
                        "/Flasks/Physick tear 2",
                        "/Great Rune/Equipped",
                    ]
                    .map(String::from)
                    .into_iter()
                    .filter(|p| doc.view.pointer(p).is_some())
                    .collect();
                    for p in settings {
                        let v = match p.as_str() {
                            "/Flasks/Flask level" => Value::from(9),
                            "/Flasks/Crimson Tears charges" => Value::from(8),
                            "/Flasks/Cerulean Tears charges" => Value::from(5),
                            "/Character/Talisman pouches" => Value::from(3),
                            _ => doc.choices(&p).and_then(|c| c.last().cloned()).unwrap_or_default().into(),
                        };
                        set(&mut doc, p, v);
                    }
                    // The first weapon that takes one gets the last Ash of War it can have.
                    let weapons: Vec<String> = doc.view["Weapons"].as_object().unwrap().iter().filter(|(_, v)| v["Item"] != EMPTY).map(|(k, _)| k.clone()).collect();
                    for k in weapons {
                        let p = format!("/Weapons/{k}/Ash of War");
                        let Some(c) = doc.choices(&p).filter(|c| c.len() > 1) else { continue };
                        set(&mut doc, p, c.last().cloned().into());
                        break;
                    }
                    // Every equipment slot gets the last thing it can have, some of them nothing.
                    for (i, (n, _)) in WORN_SLOTS.iter().enumerate() {
                        let p = format!("/Equipment/{n}");
                        let Some(c) = doc.choices(&p) else { continue };
                        let v = if i % 5 == 2 { c.first() } else { c.last() };
                        set(&mut doc, p, v.cloned().into());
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
