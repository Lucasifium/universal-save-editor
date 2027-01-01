//! Elden Ring Nightreign saves (`NR0000.sl2`): a BND4 archive like Elden Ring's, but every
//! `USER_DATA###` entry is `IV || AES-128-CBC(data)` with the game's own key, and the MD5 of
//! the data sits near the end of the data itself (bytes `len-28 .. len-12`, over `4 .. len-28`).
//!
//! The layout of a character entry (USER_DATA000 to 009) follows the MIT-licensed Nightreign
//! Relic Editor by alfizari: 5120 item states from 0x14 (8 bytes when empty, 88 for a weapon,
//! 16 for armour, 80 for a relic), then 0x94 bytes, then the character's name (UTF-16, up to
//! 16 letters). Murks are the u32 52 bytes after the name, Sigs the u32 64 bytes before it,
//! and the inventory's entry count is 0x5B8 bytes after it, followed by 3065 entries of 14
//! bytes.
//!
//! A relic's 80 bytes hold its id at +4 (with the top bit set), its three effects at +16, +20 and
//! +24 and the curse bound to each effect at +56, +60 and +64 (`0xFFFFFFFF` when empty).
//!
//! Murks, Sigs and relic effects are edited, in place: the edited entry gets its MD5 made again
//! and is encrypted again with the IV it had, so the other entries keep every byte.
//!
//! Relic effects are only changed to combinations the game itself makes, as checked against the
//! game's own tables (`nightreign_relics.txt`): every effect can roll in the pool of the slot it
//! sits in (some order of the three fits), an effect that only rolls on deep relics keeps a
//! curse, no two effects share a compatibility group, and the effects stay in the game's order
//! (by sort id, then id). Relics the game has flagged online for breaking these rules are made by
//! editors that skip them; a relic whose id or effects aren't in the tables isn't edited at all.

use crate::tree::{int_in, Backend, TreeDoc};
use aes::cipher::{block_padding::NoPadding, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use md5::{Digest, Md5};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use super::bytes::u32_at;

const KEY: [u8; 16] = [0x18, 0xF6, 0x32, 0x66, 0x05, 0xBD, 0x17, 0x8A, 0x55, 0x24, 0x52, 0x3A, 0xC0, 0xA0, 0xC6, 0x09];
const STATES: usize = 5120;
const ENTRIES: usize = 3065;
/// The most Murks or Sigs the screen writes (the game's own cap isn't published).
const MAX_AMOUNT: i128 = i32::MAX as i128;
/// The kind name the screen matches.
pub const KIND: &str = "Elden Ring Nightreign save";
/// An empty effect or curse slot.
const NONE_ID: u32 = u32::MAX;
/// How an empty effect or curse slot is shown.
pub const NO_EFFECT: &str = "(none)";
/// Where a relic's effects (1 to 3) and their curses (1 to 3) sit in its 80 bytes.
const FX_AT: [usize; 6] = [16, 20, 24, 56, 60, 64];
pub const FX_KEYS: [&str; 6] = ["Effect 1", "Effect 2", "Effect 3", "Curse 1", "Curse 2", "Curse 3"];
/// The game's relic colours, by their number in its tables.
pub const COLOURS: [&str; 5] = ["Red", "Blue", "Yellow", "Green", "White"];
/// A vessel's relic slots, then its deep relic slots.
pub const VESSEL_KEYS: [&str; 6] = ["Relic slot 1", "Relic slot 2", "Relic slot 3", "Deep slot 1", "Deep slot 2", "Deep slot 3"];
/// How an empty vessel slot is shown.
pub const EMPTY_SLOT: &str = "(empty)";
/// The block of hero loadouts starts with these bytes, 0x21A bytes after the inventory.
const LOADOUT_MAGIC: [u8; 20] = [0xC2, 0x00, 0x03, 0x00, 0x00, 0x2C, 0x00, 0x00, 0x03, 0x00, 0x0A, 0x00, 0x04, 0x00, 0x46, 0x00, 0x64, 0x00, 0x00, 0x00];
/// Vessels every hero has from the start, by the game's item (goods) id.
const STARTING_VESSELS: [u32; 10] = [9600, 9603, 9606, 9609, 9612, 9615, 9618, 9621, 9900, 9910];

struct Entry {
    name: String,
    offset: usize,
    size: usize,
}

fn entries(d: &[u8]) -> Option<Vec<Entry>> {
    if !d.starts_with(b"BND4") || d.len() < 0x40 {
        return None;
    }
    let count = u32_at(d, 0x0C)? as usize;
    if u32_at(d, 0x20)? != 0x20 || !(10..=64).contains(&count) {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let h = 0x40 + i * 0x20;
        if d.get(h..h + 8)? != b"\x40\x00\x00\x00\xff\xff\xff\xff" {
            return None;
        }
        let size = u32_at(d, h + 8)? as usize;
        let offset = u32_at(d, h + 0x10)? as usize;
        let name_off = u32_at(d, h + 0x14)? as usize;
        if offset.checked_add(size)? > d.len() || size < 64 || (size - 16) % 16 != 0 {
            return None;
        }
        let units: Vec<u16> = d.get(name_off..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).take(32).collect();
        out.push(Entry { name: String::from_utf16(&units).ok()?, offset, size });
    }
    Some(out)
}

fn decrypt(d: &[u8], e: &Entry) -> Option<Vec<u8>> {
    let raw = d.get(e.offset..e.offset + e.size)?;
    let (iv, body) = raw.split_at(16);
    let mut buf = body.to_vec();
    cbc::Decryptor::<aes::Aes128>::new(&KEY.into(), iv.into()).decrypt_padded_mut::<NoPadding>(&mut buf).ok()?;
    Some(buf)
}

fn sum_ok(p: &[u8]) -> bool {
    p.len() > 64 && Md5::digest(&p[4..p.len() - 28]).as_slice() == &p[p.len() - 28..p.len() - 12]
}

fn fix_sum(p: &mut [u8]) {
    let n = p.len();
    let h = Md5::digest(&p[4..n - 28]);
    p[n - 28..n - 12].copy_from_slice(&h);
}

/// A BND4 archive whose first entry opens with Nightreign's key and checksum.
pub fn looks(d: &[u8]) -> bool {
    let Some(es) = entries(d) else { return false };
    es.first().is_some_and(|e| e.name == "USER_DATA000" && decrypt(d, e).is_some_and(|p| sum_ok(&p)))
}

/// Where the character's values sit in a decrypted entry, if it holds a character.
struct Slot {
    name: String,
    name_at: usize,
    /// Where each relic's 80 bytes start.
    relics: Vec<usize>,
    items: u32,
}

fn slot(p: &[u8]) -> Option<Slot> {
    let mut o = 0x14usize;
    let mut relics = vec![];
    for _ in 0..STATES {
        let ga = u32_at(p, o)?;
        o += match ga & 0xF000_0000 {
            _ if ga == 0 => 8,
            0x8000_0000 => 88,
            0x9000_0000 => 16,
            0xC000_0000 => {
                relics.push(o);
                80
            }
            _ => 8,
        };
    }
    if p.len() < o {
        return None;
    }
    let name_at = o + 0x94;
    let units: Vec<u16> = p.get(name_at..name_at + 32)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
    if units.is_empty() || units.contains(&0xFFFF) {
        return None;
    }
    let name = String::from_utf16(&units).ok()?;
    let items = u32_at(p, name_at + 0x5B8)?;
    if items as usize > ENTRIES || p.len() < name_at + 0x5BC + ENTRIES * 14 + 28 {
        return None;
    }
    Some(Slot { name, name_at, relics, items })
}

struct RelicDef {
    colour: u8,
    deep: bool,
    /// The effect pools of effect slots 1 to 3 and curse slots 1 to 3 (-1: no such slot).
    pools: [i32; 6],
    name: String,
}

struct EffectDef {
    compat: i32,
    sort: i32,
    needs_curse: bool,
}

/// The game's relic and effect tables (`nightreign_relics.txt`).
struct VesselDef {
    /// 1-10, or 11 for a vessel any hero can use.
    hero: u8,
    goods: u32,
    /// Colours of relic slots 1-3 and deep relic slots 1-3 (4: any colour).
    slots: [u8; 6],
    name: String,
}

struct Tables {
    heroes: Vec<String>,
    vessels: HashMap<u32, VesselDef>,
    relics: HashMap<u32, RelicDef>,
    effects: HashMap<u32, EffectDef>,
    pools: HashMap<i32, std::sync::Arc<HashSet<u32>>>,
    labels: HashMap<u32, String>,
    by_label: HashMap<String, u32>,
}

fn tables() -> &'static Tables {
    static T: std::sync::OnceLock<Tables> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = Tables { heroes: vec![], vessels: HashMap::new(), relics: HashMap::new(), effects: HashMap::new(), pools: HashMap::new(), labels: HashMap::new(), by_label: HashMap::new() };
        let mut sets: HashMap<String, std::sync::Arc<HashSet<u32>>> = HashMap::new();
        let mut names: Vec<(u32, String)> = vec![];
        for line in crate::packed_text!("fmt/nightreign_relics.txt").lines().filter(|l| !l.starts_with('#')) {
            let f: Vec<&str> = line.split('\t').collect();
            let int = |i: usize| f.get(i).and_then(|s| s.parse::<i64>().ok());
            match f[0] {
                "R" if f.len() == 11 => {
                    let (Some(id), Some(colour), Some(deep)) = (int(1), int(2), int(3)) else { continue };
                    let pools: Vec<i32> = (4..10).filter_map(|i| int(i).map(|v| v as i32)).collect();
                    let Ok(pools) = <[i32; 6]>::try_from(pools) else { continue };
                    t.relics.insert(id as u32, RelicDef { colour: colour as u8, deep: deep != 0, pools, name: f[10].to_string() });
                }
                "E" if f.len() == 6 => {
                    let (Some(id), Some(compat), Some(sort), Some(needs)) = (int(1), int(2), int(3), int(4)) else { continue };
                    t.effects.insert(id as u32, EffectDef { compat: compat as i32, sort: sort as i32, needs_curse: needs != 0 });
                    names.push((id as u32, f[5].to_string()));
                }
                "H" if f.len() == 3 => t.heroes.push(f[2].to_string()),
                "V" if f.len() == 11 => {
                    let (Some(id), Some(hero), Some(goods)) = (int(1), int(2), int(3)) else { continue };
                    let slots: Vec<u8> = (4..10).filter_map(|i| int(i).map(|v| v as u8)).collect();
                    let Ok(slots) = <[u8; 6]>::try_from(slots) else { continue };
                    t.vessels.insert(id as u32, VesselDef { hero: hero as u8, goods: goods as u32, slots, name: f[10].to_string() });
                }
                "S" if f.len() > 2 => {
                    sets.insert(format!("S{}", f[1]), std::sync::Arc::new(f[2..].iter().filter_map(|s| s.parse().ok()).collect()));
                }
                "P" if f.len() > 2 => {
                    let Some(pool) = int(1) else { continue };
                    let set = match sets.get(f[2]) {
                        Some(s) => s.clone(),
                        None => std::sync::Arc::new(f[2..].iter().filter_map(|s| s.parse().ok()).collect()),
                    };
                    t.pools.insert(pool as i32, set);
                }
                _ => {}
            }
        }
        // Effects that share a name (one for plain relics, one for deep ones) are told apart by id.
        let mut count: HashMap<&str, usize> = HashMap::new();
        for (_, n) in &names {
            *count.entry(n.as_str()).or_default() += 1;
        }
        for (id, n) in &names {
            let label = if count[n.as_str()] > 1 { format!("{n} (#{id})") } else { n.clone() };
            t.by_label.insert(label.clone(), *id);
            t.labels.insert(*id, label);
        }
        t
    })
}

fn effect_label(id: u32) -> String {
    match id {
        NONE_ID => NO_EFFECT.to_string(),
        _ => tables().labels.get(&id).cloned().unwrap_or_else(|| format!("Effect #{id}")),
    }
}

fn effect_id(label: &str) -> Option<u32> {
    if label == NO_EFFECT {
        return Some(NONE_ID);
    }
    tables().by_label.get(label).copied()
}

/// The order the game keeps a relic's effects in: by sort id, then id, empty slots last; each
/// curse moves with the effect it belongs to.
fn canonical(fx: [u32; 6]) -> [u32; 6] {
    let t = tables();
    let key = |e: u32| if e == NONE_ID { (i64::MAX, e) } else { (t.effects.get(&e).map_or(i64::MAX - 1, |d| d.sort as i64), e) };
    let mut pairs = [(fx[0], fx[3]), (fx[1], fx[4]), (fx[2], fx[5])];
    pairs.sort_by_key(|p| key(p.0));
    [pairs[0].0, pairs[1].0, pairs[2].0, pairs[0].1, pairs[1].1, pairs[2].1]
}

/// Is this a relic the game itself could make? See the module notes.
fn legal(relic: u32, fx: [u32; 6]) -> bool {
    const ORDERS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    let t = tables();
    let Some(r) = t.relics.get(&relic) else { return false };
    if fx.iter().any(|&e| e != NONE_ID && !t.effects.contains_key(&e)) {
        return false;
    }
    let rolls = |pool: i32, e: u32| t.pools.get(&pool).is_some_and(|s| s.contains(&e));
    let needs = |e: u32| e != NONE_ID && t.effects[&e].needs_curse;
    let fits = ORDERS.iter().any(|o| {
        (0..3).all(|i| {
            let (e, c) = (fx[o[i]], fx[o[i] + 3]);
            let (pe, pc) = (r.pools[i], r.pools[i + 3]);
            let effect_ok = if pe == -1 { e == NONE_ID } else { e != NONE_ID && rolls(pe, e) };
            let curse_ok = match (pc, c) {
                (_, NONE_ID) => !needs(e),
                (-1, _) => false,
                _ => e != NONE_ID && rolls(pc, c),
            };
            effect_ok && curse_ok
        })
    });
    let mut groups = HashSet::new();
    let clash = fx.iter().filter(|&&e| e != NONE_ID).map(|e| t.effects[e].compat).any(|g| g != -1 && !groups.insert(g));
    fits && !clash && canonical(fx) == fx
}

/// The labels slot `k` (0-2 effects, 3-5 curses) of `relic` can be set to, the others staying as
/// they are: the current one, and every one that leaves a relic the game could make.
fn options(relic: u32, fx: [u32; 6], k: usize) -> Vec<String> {
    let t = tables();
    let Some(r) = t.relics.get(&relic) else { return vec![effect_label(fx[k])] };
    let range = if k < 3 { 0..3 } else { 3..6 };
    let mut cands: HashSet<u32> = r.pools[range].iter().filter_map(|p| t.pools.get(p)).flat_map(|s| s.iter().copied()).collect();
    if k >= 3 {
        cands.insert(NONE_ID);
    }
    let mut out: Vec<String> = cands
        .into_iter()
        .filter(|&e| e != fx[k])
        .filter(|&e| {
            let mut n = fx;
            n[k] = e;
            legal(relic, canonical(n))
        })
        .map(effect_label)
        .collect();
    out.push(effect_label(fx[k]));
    out.sort_by_key(|l| (l != NO_EFFECT, l.to_lowercase()));
    out.dedup();
    out
}

#[derive(Clone, Debug)]
enum Leaf {
    /// Murks or Sigs: the entry's offset and size in the file, and the value's offset in its data.
    Amount { off: usize, size: usize, at: usize },
    /// One of a relic's six effect slots: the entry, where the relic starts in its data, the
    /// relic's id, its object in the view, the slot (0-2 effects, 3-5 curses) and what is in it.
    Effect { off: usize, size: usize, rec: usize, relic: u32, base: String, slot: usize, was: u32 },
    /// One of a vessel's six relic slots: the entry, where the vessel's six handles start in
    /// its data, the vessel's object in the view, the character's relics, the slot colours,
    /// and the hero's "current preset" byte when this is the vessel the hero has on.
    Vessel { off: usize, size: usize, at: usize, base: String, ch: usize, colours: [u8; 6], preset_at: Option<usize>, slot: usize },
    /// A random relic's colour: the entry, where the relic starts, its id as loaded and handle,
    /// its object in the view and the character.
    Colour { off: usize, size: usize, rec: usize, relic: u32, handle: u32, base: String, ch: usize },
}

/// A character's relics as vessel slots offer them.
#[derive(Debug, Default)]
struct OwnedRelics {
    /// (label, handle, deep, colour as loaded, the relic's object in the view), in the order the save keeps them.
    list: Vec<(String, u32, bool, u8, String)>,
    by_label: HashMap<String, u32>,
    /// Relics sitting in a vessel this editor doesn't edit: their colour stays.
    locked: HashSet<u32>,
    /// Whether the hero loadouts were found (if not, no relic changes colour).
    loadout_known: bool,
}

/// How a vessel's slot lists the relic at `x` in the character's list.
fn relic_label(r: &Value, x: usize) -> String {
    let fx: Vec<&str> = FX_KEYS[..3].iter().filter_map(|k| r.get(*k).and_then(Value::as_str)).collect();
    format!("{} #{}: {}", r["Relic"].as_str().unwrap_or_default(), x + 1, fx.join(", "))
}

/// A relic's colour as the view now has it (its colour can be changed), or as loaded.
fn colour_now(view: Option<&Value>, base: &str, loaded: u8) -> u8 {
    view.and_then(|v| v.pointer(&format!("{base}/Colour"))).and_then(Value::as_str).and_then(|n| COLOURS.iter().position(|&c| c == n)).map_or(loaded, |i| i as u8)
}

/// Can relic `h` sit in slot `k` (0-2 plain, 3-5 deep) of a vessel with these slot colours?
fn fits(owned: &OwnedRelics, colours: &[u8; 6], k: usize, h: u32, view: Option<&Value>) -> bool {
    h == 0 || owned.list.iter().any(|(_, x, deep, c, base)| *x == h && *deep == (k >= 3) && (colours[k] == 4 || colours[k] == colour_now(view, base, *c)))
}

/// Only the colour the relic now has (for one that can't change colour).
fn view_colour(view: &Value, relic: u32, handle: u32, owned: &OwnedRelics) -> Vec<String> {
    let loaded = tables().relics.get(&relic).map_or(0, |d| d.colour);
    let c = owned.list.iter().find(|e| e.1 == handle).map_or(loaded, |e| colour_now(Some(view), &e.4, loaded));
    vec![COLOURS[(c as usize).min(3)].to_string()]
}

/// Random relics come in families of four, one per colour, that differ only in the hundreds
/// digit of their id (`1 00 B C V S`: block, colour, variant, size) and share every effect pool.
fn family(relic: u32) -> u32 {
    if (1_000_000..3_000_000).contains(&relic) { relic - (relic / 100 % 10) * 100 } else { relic }
}

/// The relic of `relic`'s family in `colour` (0-3), if the game has one: same pools, same kind.
fn sibling(relic: u32, colour: u8) -> Option<u32> {
    let t = tables();
    let (r, c) = (t.relics.get(&relic)?, colour as u32);
    if !(1_000_000..3_000_000).contains(&relic) || c > 3 {
        return None;
    }
    let s = family(relic) + c * 100;
    t.relics.get(&s).filter(|d| d.colour as u32 == c && d.deep == r.deep && d.pools == r.pools).map(|_| s)
}

/// A vessel the game could hold: every relic fits its slot and none is in two slots of one row.
fn vessel_ok(owned: &OwnedRelics, colours: &[u8; 6], hs: [u32; 6], view: Option<&Value>) -> bool {
    let row_ok = |r: &[u32]| {
        let set: Vec<u32> = r.iter().copied().filter(|&h| h != 0).collect();
        set.iter().collect::<HashSet<_>>().len() == set.len()
    };
    (0..6).all(|k| fits(owned, colours, k, hs[k], view)) && row_ok(&hs[..3]) && row_ok(&hs[3..])
}

/// The decrypted data of the entry at `off`, decrypted once per write.
fn plain_of<'a>(raw: &[u8], plains: &'a mut HashMap<usize, Vec<u8>>, off: usize, size: usize) -> Result<&'a mut Vec<u8>, String> {
    Ok(match plains.entry(off) {
        std::collections::hash_map::Entry::Occupied(o) => o.into_mut(),
        std::collections::hash_map::Entry::Vacant(slot) => {
            let e = Entry { name: String::new(), offset: off, size };
            slot.insert(decrypt(raw, &e).ok_or(problem!(Decrypt, "the save's character data no longer decrypts"))?)
        }
    })
}

#[derive(Clone, Debug)]
struct NrBackend {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
    chars: Vec<std::sync::Arc<OwnedRelics>>,
}

impl NrBackend {
    /// A vessel's six relic handles as the view now has them (0: empty).
    fn handles_in(&self, view: &Value, base: &str, ch: usize) -> Option<[u32; 6]> {
        let owned = self.chars.get(ch)?;
        let mut hs = [0u32; 6];
        for (k, key) in VESSEL_KEYS.iter().enumerate() {
            let l = view.pointer(&format!("{base}/{key}"))?.as_str()?;
            hs[k] = if l == EMPTY_SLOT { 0 } else { *owned.by_label.get(l)? };
        }
        Some(hs)
    }

    /// The relics slot `slot` of a vessel can hold, the other slots staying as they are.
    fn vessel_options(&self, view: &Value, base: &str, ch: usize, colours: &[u8; 6], slot: usize) -> Option<Vec<String>> {
        let owned = self.chars.get(ch)?;
        let hs = self.handles_in(view, base, ch)?;
        let row = if slot < 3 { 0..3 } else { 3..6 };
        let mut out = vec![EMPTY_SLOT.to_string()];
        out.extend(owned.list.iter().filter(|(_, h, ..)| *h == hs[slot] || (fits(owned, colours, slot, *h, Some(view)) && !row.clone().any(|k| k != slot && hs[k] == *h))).map(|(l, ..)| l.clone()));
        Some(out)
    }

    /// Each of a character's vessels: its object in the view and its slot colours.
    fn vessels_of(&self, ch: usize) -> Vec<(&str, &[u8; 6])> {
        self.leaves.iter().filter_map(|l| match l { Leaf::Vessel { base, ch: c, colours, slot: 0, .. } if *c == ch => Some((base.as_str(), colours)), _ => None }).collect()
    }

    /// Does every vessel of the character still hold only relics that fit (colours as the view has them)?
    fn vessels_fit(&self, view: &Value, ch: usize) -> bool {
        let Some(owned) = self.chars.get(ch) else { return false };
        self.vessels_of(ch).into_iter().all(|(b, cs)| self.handles_in(view, b, ch).is_some_and(|hs| vessel_ok(owned, cs, hs, Some(view))))
    }

    /// The colours a relic can take: its family's, and only ones every vessel slot it is in takes.
    fn colour_options(&self, view: &Value, relic: u32, handle: u32, ch: usize) -> Vec<String> {
        let Some(owned) = self.chars.get(ch) else { return vec![] };
        if !owned.loadout_known || owned.locked.contains(&handle) {
            return view_colour(view, relic, handle, owned);
        }
        let held: Vec<u8> = self.vessels_of(ch).into_iter().filter_map(|(b, cs)| Some((self.handles_in(view, b, ch)?, cs))).flat_map(|(hs, cs)| (0..6).filter(move |&k| hs[k] == handle).map(move |k| cs[k])).collect();
        (0..4u8).filter(|&c| sibling(relic, c).is_some() && held.iter().all(|&s| s == 4 || s == c)).map(|c| COLOURS[c as usize].to_string()).collect()
    }

    /// A relic's six effect ids as the view now has them.
    fn effects_in(view: &Value, base: &str) -> Option<[u32; 6]> {
        let mut fx = [NONE_ID; 6];
        for (k, key) in FX_KEYS.iter().enumerate() {
            if let Some(v) = view.pointer(&format!("{base}/{key}")) {
                fx[k] = effect_id(v.as_str()?)?;
            }
        }
        Some(fx)
    }
}

impl Backend for NrBackend {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.clone());
        }
        let mut out = self.raw.clone();
        let mut plains: HashMap<usize, Vec<u8>> = HashMap::new();
        let mut done = HashSet::new();
        for (id, v) in changes {
            match self.leaves.get(*id).ok_or(problem!(Lost, "couldn't locate an edited value"))? {
                Leaf::Amount { off, size, at } => {
                    let n = int_in(v, 0, MAX_AMOUNT, "this amount")? as u32;
                    let p = plain_of(&self.raw, &mut plains, *off, *size)?;
                    p.get_mut(*at..*at + 4).ok_or(problem!(Lost, "couldn't locate an edited value"))?.copy_from_slice(&n.to_le_bytes());
                }
                Leaf::Vessel { off, size, at, base, ch, colours, preset_at, .. } => {
                    if !done.insert((*off, *at, 0u8)) {
                        continue;
                    }
                    let hs = self.handles_in(view, base, *ch).ok_or("a vessel slot holds a relic this character doesn't have")?;
                    if !vessel_ok(&self.chars[*ch], colours, hs, Some(view)) {
                        return Err("a vessel was given a relic that doesn't fit its slot, so the save wasn't written".into());
                    }
                    let p = plain_of(&self.raw, &mut plains, *off, *size)?;
                    for (k, h) in hs.iter().enumerate() {
                        p.get_mut(at + k * 4..at + k * 4 + 4).ok_or(problem!(Lost, "couldn't locate an edited vessel"))?.copy_from_slice(&h.to_le_bytes());
                    }
                    // The hero's relics no longer come from a saved preset.
                    if let Some(b) = preset_at.and_then(|i| p.get_mut(i)) {
                        *b = 0xFF;
                    }
                }
                Leaf::Colour { off, size, rec, relic, handle, base, ch } => {
                    if !done.insert((*off, *rec, 2u8)) {
                        continue;
                    }
                    let name = view.pointer(&format!("{base}/Colour")).and_then(Value::as_str).ok_or(problem!(Lost, "couldn't locate an edited relic"))?;
                    let c = COLOURS.iter().position(|&x| x == name).ok_or("not a relic colour")? as u8;
                    let new = sibling(*relic, c).ok_or(problem!(Lost, "the game has no relic like this one in that colour"))?;
                    if !self.vessels_fit(view, *ch) || !self.colour_options(view, *relic, *handle, *ch).iter().any(|x| x == name) {
                        return Err("a relic's new colour doesn't fit a vessel slot it is in, so the save wasn't written".into());
                    }
                    let p = plain_of(&self.raw, &mut plains, *off, *size)?;
                    let word = |p: &Vec<u8>, at: usize| p.get(at..at + 4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes);
                    if word(p, *rec) != Some(*handle) || word(p, rec + 4).map(|s| family(s & 0x00FF_FFFF)) != Some(family(*relic)) {
                        return Err(problem!(Lost, "couldn't locate an edited relic").into());
                    }
                    // The id is kept twice in the record.
                    for at in [rec + 4, rec + 8] {
                        p.get_mut(at..at + 4).ok_or(problem!(Lost, "couldn't locate an edited relic"))?.copy_from_slice(&(new | 0x8000_0000).to_le_bytes());
                    }
                }
                Leaf::Effect { off, size, rec, relic, base, .. } => {
                    if !done.insert((*off, *rec, 1u8)) {
                        continue;
                    }
                    // Written in the game's order (each curse with its effect); the screen keeps the
                    // order they were picked in, so undo and redo put back exactly what was there.
                    let fx = canonical(Self::effects_in(view, base).ok_or("a relic effect isn't one the game has")?);
                    if !legal(*relic, fx) {
                        return Err("a relic was given effects the game never puts together, so the save wasn't written".into());
                    }
                    let p = plain_of(&self.raw, &mut plains, *off, *size)?;
                    let stored = p.get(*rec + 4..*rec + 8).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes);
                    // The colour may be changed in the same save: same family, same pools.
                    if stored.map(|s| family(s & 0x00FF_FFFF)) != Some(family(*relic)) {
                        return Err(problem!(Lost, "couldn't locate an edited relic").into());
                    }
                    for (k, at) in FX_AT.iter().enumerate() {
                        p.get_mut(rec + at..rec + at + 4).ok_or(problem!(Lost, "couldn't locate an edited relic"))?.copy_from_slice(&fx[k].to_le_bytes());
                    }
                }
            }
        }
        for (off, mut p) in plains {
            fix_sum(&mut p);
            let iv: [u8; 16] = out[off..off + 16].try_into().map_err(|_| problem!(Decrypt, "bad IV"))?;
            let n = p.len();
            cbc::Encryptor::<aes::Aes128>::new(&KEY.into(), &iv.into()).encrypt_padded_mut::<NoPadding>(&mut p, n).map_err(|_| problem!(SameSize, "the character data must stay a multiple of 16 bytes"))?;
            out[off + 16..off + 16 + n].copy_from_slice(&p);
        }
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match self.leaves.get(leaf) {
            Some(Leaf::Effect { .. }) => v.as_str().and_then(effect_id).map(|_| ()).ok_or_else(|| problem!(PickOne).to_string()),
            Some(Leaf::Colour { .. }) => v.as_str().filter(|n| COLOURS[..4].contains(n)).map(|_| ()).ok_or_else(|| problem!(PickOne).to_string()),
            Some(Leaf::Vessel { ch, .. }) => match v.as_str() {
                Some(l) if l == EMPTY_SLOT || self.chars.get(*ch).is_some_and(|o| o.by_label.contains_key(l)) => Ok(()),
                _ => Err(problem!(PickOne).to_string()),
            },
            _ => int_in(v, 0, MAX_AMOUNT, "this amount").map(|_| ()),
        }
    }

    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        if let Some(Leaf::Colour { relic, handle, ch, .. }) = self.leaves.get(leaf) {
            self.check(leaf, v)?;
            let ok = self.colour_options(view, *relic, *handle, *ch).iter().any(|x| Some(x.as_str()) == v.as_str());
            return if ok { Ok(()) } else { Err("This relic doesn't come in that colour, or a vessel slot it is in doesn't take it".into()) };
        }
        if let Some(Leaf::Vessel { base, ch, colours, slot, .. }) = self.leaves.get(leaf) {
            self.check(leaf, v)?;
            let ok = self.vessel_options(view, base, *ch, colours, *slot).is_some_and(|o| o.iter().any(|x| Some(x.as_str()) == v.as_str()));
            return if ok { Ok(()) } else { Err(problem!(WrongPlace, "That relic doesn't fit this slot (colour, deep or already in the vessel)").into()) };
        }
        let Some(Leaf::Effect { relic, base, slot, .. }) = self.leaves.get(leaf) else { return self.check(leaf, v) };
        self.check(leaf, v)?;
        let fx = Self::effects_in(view, base).ok_or(problem!(PickOne))?;
        if options(*relic, fx, *slot).iter().any(|o| Some(o.as_str()) == v.as_str()) {
            Ok(())
        } else {
            Err("The game never gives this relic that effect alongside the others it has".into())
        }
    }

    fn choices(&self, leaf: usize, view: &Value) -> Option<std::sync::Arc<Vec<String>>> {
        if let Some(Leaf::Colour { relic, handle, ch, .. }) = self.leaves.get(leaf) {
            return Some(std::sync::Arc::new(self.colour_options(view, *relic, *handle, *ch)));
        }
        if let Some(Leaf::Vessel { base, ch, colours, slot, .. }) = self.leaves.get(leaf) {
            return self.vessel_options(view, base, *ch, colours, *slot).map(std::sync::Arc::new);
        }
        let Some(Leaf::Effect { relic, base, slot, .. }) = self.leaves.get(leaf) else { return None };
        let fx = Self::effects_in(view, base)?;
        Some(std::sync::Arc::new(options(*relic, fx, *slot)))
    }

    fn sums_up(&self) -> bool {
        true
    }

    /// A relic with a new effect reads back with its effects in the game's order, and vessels
    /// list it by those.
    fn expected(&self, view: &Value) -> Option<Value> {
        let mut out = view.clone();
        for l in &self.leaves {
            let Leaf::Effect { base, slot, was, .. } = l else { continue };
            let changed = view.pointer(&format!("{base}/{}", FX_KEYS[*slot])).and_then(Value::as_str).and_then(effect_id) != Some(*was);
            if let (true, Some(fx), Some(Value::Object(relic))) = (changed, Self::effects_in(view, base), out.pointer_mut(base)) {
                for (key, id) in FX_KEYS.iter().zip(canonical(fx)) {
                    if let Some(v) = relic.get_mut(*key) {
                        *v = Value::from(effect_label(id));
                    }
                }
            }
        }
        for l in &self.leaves {
            let Leaf::Vessel { base, ch, slot, .. } = l else { continue };
            let at = format!("{base}/{}", VESSEL_KEYS[*slot]);
            let (Some(shown), Some(owned)) = (view.pointer(&at).and_then(Value::as_str), self.chars.get(*ch)) else { continue };
            let Some(relic) = owned.by_label.get(shown).and_then(|h| owned.list.iter().find(|r| r.1 == *h)) else { continue };
            let label = out.pointer(&relic.4).zip(relic.4.rsplit('/').next().and_then(|x| x.parse().ok())).map(|(r, x)| relic_label(r, x));
            if let (Some(label), Some(v)) = (label, out.pointer_mut(&at)) {
                *v = Value::from(label);
            }
        }
        Some(out)
    }

    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        // A relic of another colour has that colour's name.
        let Some(Leaf::Colour { relic, base, .. }) = self.leaves.get(leaf) else { return vec![] };
        let c = view.pointer(&format!("{base}/Colour")).and_then(Value::as_str).and_then(|n| COLOURS.iter().position(|&x| x == n));
        match c.and_then(|c| sibling(*relic, c as u8)).and_then(|s| tables().relics.get(&s)) {
            Some(d) if !d.name.is_empty() => vec![(format!("{base}/Relic"), Value::from(d.name.clone()))],
            _ => vec![],
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// A relic's entry in the view, and the slots that can be edited on it.
fn relic_view(p: &[u8], rec: usize) -> Option<(u32, [u32; 6], Map<String, Value>, Vec<usize>)> {
    let t = tables();
    let relic = u32_at(p, rec + 4)? & 0x00FF_FFFF;
    let mut fx = [NONE_ID; 6];
    for (k, at) in FX_AT.iter().enumerate() {
        fx[k] = u32_at(p, rec + at)?;
    }
    let def = t.relics.get(&relic);
    let mut m = Map::new();
    let name = match def {
        Some(d) if !d.name.is_empty() => d.name.clone(),
        _ => format!("Relic {relic}"),
    };
    m.insert("Relic".into(), Value::from(name));
    if let Some(d) = def {
        m.insert("Colour".into(), Value::from(COLOURS.get(d.colour as usize).copied().unwrap_or("Red")));
        m.insert("Deep".into(), Value::from(d.deep));
    }
    let has_curses = def.is_some_and(|d| d.pools[3..].iter().any(|&p| p != -1));
    let mut slots = vec![];
    for k in 0..6 {
        let shown = if k < 3 { fx[k] != NONE_ID } else { fx[k - 3] != NONE_ID && (has_curses || fx[k] != NONE_ID) };
        if shown {
            m.insert(FX_KEYS[k].into(), Value::from(effect_label(fx[k])));
            slots.push(k);
        }
    }
    // Only relics whose id and effects are all in the game's tables are edited.
    let known = def.is_some() && !(20_000..=30_035).contains(&relic) && fx.iter().all(|&e| e == NONE_ID || t.labels.contains_key(&e));
    Some((relic, fx, m, if known { slots } else { vec![] }))
}

/// A vessel in the hero loadouts: its hero (1-10), id, where its six relic handles start, and
/// the hero's "current preset" byte when the hero has this vessel on.
struct VesselAt {
    hero: u8,
    id: u32,
    at: usize,
    preset_at: Option<usize>,
    /// A shared vessel in the heroes' own list: its relics are counted, the vessel isn't shown.
    shown: bool,
}

/// The vessels of the ten heroes (four shared ones in each hero's block, then each hero's own),
/// after the inventory that ends at `inv_end`. Empty if the block isn't where it should be.
fn loadout(p: &[u8], inv_end: usize) -> Vec<VesselAt> {
    let t = tables();
    let start = inv_end + 0x21A;
    if p.get(start..start + LOADOUT_MAGIC.len()) != Some(&LOADOUT_MAGIC[..]) {
        return vec![];
    }
    let mut c = start + LOADOUT_MAGIC.len();
    let mut out = vec![];
    // Each hero: number, current preset (0xFF: none), 2 bytes, the vessel on, then four shared vessels.
    let mut current: HashMap<u8, (u32, usize)> = HashMap::new();
    let mut seen = HashSet::new();
    for _ in 0..10 {
        let (Some(&hero), Some(cur)) = (p.get(c), u32_at(p, c + 4)) else { return vec![] };
        if !(1..=10).contains(&hero) || !seen.insert(hero) {
            return vec![];
        }
        current.insert(hero, (cur, c + 1));
        c += 8;
        for _ in 0..4 {
            let Some(id) = u32_at(p, c) else { return vec![] };
            out.push(VesselAt { hero, id, at: c + 4, preset_at: None, shown: true });
            c += 28;
        }
    }
    // Then each hero's own vessels, up to a zero id.
    for _ in 0..512 {
        let Some(id) = u32_at(p, c) else { return vec![] };
        if id == 0 {
            break;
        }
        // A shared vessel in this list belongs to whichever hero the game last filed; it isn't edited.
        let hero = t.vessels.get(&id).map(|v| v.hero).filter(|h| (1..=10).contains(h));
        out.push(VesselAt { hero: hero.unwrap_or(0), id, at: c + 4, preset_at: None, shown: hero.is_some() });
        c += 28;
    }
    if p.len() < c + 6 * 4 {
        return vec![];
    }
    for v in &mut out {
        if let Some(&(cur, at)) = current.get(&v.hero) {
            if cur == v.id {
                v.preset_at = Some(at);
            }
        }
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let es = entries(d).ok_or(problem!(OtherFile, "not a Nightreign save"))?;
    let mut chars = vec![];
    let mut editable = HashMap::new();
    let mut leaves = vec![];
    let mut owned_by_char = vec![];
    for e in es.iter().filter(|e| e.name.starts_with("USER_DATA") && e.name[9..].parse::<u32>().is_ok_and(|n| n < 10)) {
        let Some(p) = decrypt(d, e) else { continue };
        if !sum_ok(&p) {
            return Err(problem!(Damaged, fmt "{} doesn't match its checksum", e.name));
        }
        let Some(s) = slot(&p) else { continue };
        let i = chars.len();
        let murks = u32_at(&p, s.name_at + 52).ok_or(problem!(CutOff))?;
        let sigs = u32_at(&p, s.name_at - 64).ok_or(problem!(CutOff))?;
        editable.insert(format!("/Characters/{i}/Murks"), leaves.len());
        leaves.push(Leaf::Amount { off: e.offset, size: e.size, at: s.name_at + 52 });
        editable.insert(format!("/Characters/{i}/Sigs"), leaves.len());
        leaves.push(Leaf::Amount { off: e.offset, size: e.size, at: s.name_at - 64 });
        let mut list = vec![];
        // Where each relic record sits in the list (a record that can't be read is left out).
        let mut list_at = HashMap::new();
        for (n, &rec) in s.relics.iter().enumerate() {
            let Some((relic, fx, m, slots)) = relic_view(&p, rec) else { continue };
            list_at.insert(n, list.len());
            let base = format!("/Characters/{i}/Relic list/{}", list.len());
            // Colour: random relics whose id is kept the same in both places, effects all known.
            let ids = (u32_at(&p, rec), u32_at(&p, rec + 4), u32_at(&p, rec + 8));
            if let (false, Some(h), Some(a), Some(b)) = (slots.is_empty(), ids.0, ids.1, ids.2) {
                if a == b && a >> 24 == 0x80 && (0..4).filter(|&c| sibling(relic, c).is_some()).count() > 1 {
                    editable.insert(format!("{base}/Colour"), leaves.len());
                    leaves.push(Leaf::Colour { off: e.offset, size: e.size, rec, relic, handle: h, base: base.clone(), ch: i });
                }
            }
            for k in slots {
                editable.insert(format!("{base}/{}", FX_KEYS[k]), leaves.len());
                leaves.push(Leaf::Effect { off: e.offset, size: e.size, rec, relic, base: base.clone(), slot: k, was: fx[k] });
            }
            list.push(Value::Object(m));
        }
        // What the inventory holds: vessels (goods) and relics.
        let inv = s.name_at + 0x5BC;
        let held: Vec<u32> = (0..ENTRIES).filter_map(|k| u32_at(&p, inv + k * 14)).filter(|&h| h != 0).collect();
        let held_set: HashSet<u32> = held.iter().copied().collect();
        let goods: HashSet<u32> = held.iter().filter(|h| *h & 0xF000_0000 == 0xB000_0000).map(|h| h & 0x00FF_FFFF).chain(STARTING_VESSELS).collect();
        let t = tables();
        let mut owned = OwnedRelics::default();
        for (n, &rec) in s.relics.iter().enumerate() {
            let (Some(h), Some(id)) = (u32_at(&p, rec), u32_at(&p, rec + 4)) else { continue };
            let Some(def) = t.relics.get(&(id & 0x00FF_FFFF)) else { continue };
            if !held_set.contains(&h) {
                continue;
            }
            let Some((x, r)) = list_at.get(&n).and_then(|&x| list.get(x).map(|r| (x, r))) else { continue };
            let label = relic_label(r, x);
            owned.by_label.insert(label.clone(), h);
            owned.list.push((label, h, def.deep, def.colour, format!("/Characters/{i}/Relic list/{x}")));
        }
        let ch = owned_by_char.len();
        let mut vessels = vec![];
        let all = loadout(&p, inv + ENTRIES * 14);
        owned.loadout_known = !all.is_empty();
        for v in all {
            let held_here = (0..6).filter_map(|k| u32_at(&p, v.at + k * 4)).filter(|&h| h != 0);
            let Some(def) = t.vessels.get(&v.id).filter(|d| v.shown && goods.contains(&d.goods)) else {
                owned.locked.extend(held_here);
                continue;
            };
            let hs: Vec<u32> = (0..6).filter_map(|k| u32_at(&p, v.at + k * 4)).collect();
            let label_of = |h: u32| if h == 0 { Some(EMPTY_SLOT.to_string()) } else { owned.list.iter().find(|(_, x, ..)| *x == h).map(|(l, ..)| l.clone()) };
            let labels: Vec<String> = hs.iter().filter_map(|&h| label_of(h)).collect();
            let base = format!("/Characters/{i}/Relic vessels/{}", vessels.len());
            let mut m = Map::new();
            m.insert("Hero".into(), Value::from(t.heroes.get(v.hero as usize - 1).cloned().unwrap_or_default()));
            m.insert("Vessel".into(), Value::from(def.name.clone()));
            m.insert("Equipped".into(), Value::from(v.preset_at.is_some()));
            m.insert("Slot colours".into(), def.slots.iter().map(|&c| Value::from(if c < 4 { COLOURS[c as usize] } else { "Any" })).collect());
            // A vessel holding something this editor can't name is shown, not edited.
            let can_edit = labels.len() == 6 && vessel_ok(&owned, &def.slots, <[u32; 6]>::try_from(hs.clone()).unwrap_or_default(), None);
            for (k, key) in VESSEL_KEYS.iter().enumerate() {
                let shown = labels.get(k).cloned().filter(|_| labels.len() == 6).unwrap_or_else(|| format!("Relic {:#X}", hs.get(k).copied().unwrap_or(0)));
                m.insert((*key).into(), Value::from(shown));
                if !can_edit {
                    owned.locked.extend(hs.get(k).copied().filter(|&h| h != 0));
                }
                if can_edit {
                    editable.insert(format!("{base}/{key}"), leaves.len());
                    leaves.push(Leaf::Vessel { off: e.offset, size: e.size, at: v.at, base: base.clone(), ch, colours: def.slots, preset_at: v.preset_at, slot: k });
                }
            }
            vessels.push(Value::Object(m));
        }
        owned_by_char.push(std::sync::Arc::new(owned));
        let mut m = Map::new();
        m.insert("Name".into(), Value::from(s.name));
        m.insert("Slot".into(), Value::from(e.name.clone()));
        m.insert("Murks".into(), Value::from(murks));
        m.insert("Sigs".into(), Value::from(sigs));
        m.insert("Relics".into(), Value::from(s.relics.len()));
        m.insert("Inventory entries".into(), Value::from(s.items));
        m.insert("Relic list".into(), Value::Array(list));
        if !vessels.is_empty() {
            m.insert("Relic vessels".into(), Value::Array(vessels));
        }
        chars.push(Value::Object(m));
    }
    if chars.is_empty() {
        return Err(problem!(NoPlayer, "this Nightreign save holds no character").into());
    }
    let view = json!({ "Characters": chars });
    Ok(TreeDoc::new(view, editable, KIND, Box::new(NrBackend { raw: d.to_vec(), leaves, chars: owned_by_char })))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up archive: one character entry (and nine empty ones), laid out the way the game does.
    pub(crate) fn sample(murks: u32, sigs: u32) -> Vec<u8> {
        let n = 10usize;
        let size_plain = 0x18000usize;
        let mut plains = vec![];
        for i in 0..n {
            let mut p = vec![0u8; size_plain];
            p[0..4].copy_from_slice(&[0x10, 0x00, 0x10, 0x00]);
            let mut o = 0x14;
            let mut relic_at = vec![];
            // Two relics and one weapon among the states.
            for s in 0..STATES {
                let ga: u32 = match s {
                    100 | 101 if i == 0 => 0xC080_0000 + s as u32,
                    102 if i == 0 => 0x8080_0000 + s as u32,
                    _ => 0,
                };
                p[o..o + 4].copy_from_slice(&ga.to_le_bytes());
                if ga & 0xF000_0000 == 0xC000_0000 {
                    relic_at.push(o);
                }
                o += match ga & 0xF000_0000 {
                    _ if ga == 0 => 8,
                    0x8000_0000 => 88,
                    _ => 80,
                };
            }
            let name_at = o + 0x94;
            // The first relic: a deep one the game makes (two effects, no curses).
            if let Some(&r) = relic_at.first() {
                let words: [u32; 20] = [0xC080_0064, 0x801E_9043, 0x801E_9043, NONE_ID, 6_642_100, 7_003_400, NONE_ID, NONE_ID, NONE_ID, 0xFF00_0000, 0, 0, NONE_ID, NONE_ID, NONE_ID, NONE_ID, NONE_ID, NONE_ID, 0, 0];
                for (k, w) in words.iter().enumerate() {
                    p[r + k * 4..r + k * 4 + 4].copy_from_slice(&w.to_le_bytes());
                }
            }
            if i == 0 {
                for (k, u) in "Player".encode_utf16().enumerate() {
                    p[name_at + k * 2..name_at + k * 2 + 2].copy_from_slice(&u.to_le_bytes());
                }
                p[name_at + 52..name_at + 56].copy_from_slice(&murks.to_le_bytes());
                p[name_at - 64..name_at - 60].copy_from_slice(&sigs.to_le_bytes());
                p[name_at + 0x5B8..name_at + 0x5BC].copy_from_slice(&3u32.to_le_bytes());
                // The deep relic is held, and sits in Wylder's Urn (on him, from preset 0).
                let inv = name_at + 0x5BC;
                p[inv..inv + 8].copy_from_slice(&[0x64, 0x00, 0x80, 0xC0, 1, 0, 0, 0]);
                let mut c = inv + ENTRIES * 14 + 0x21A;
                p[c..c + 20].copy_from_slice(&LOADOUT_MAGIC);
                c += 20;
                for hero in 1..=10u8 {
                    p[c] = hero;
                    p[c + 1] = if hero == 1 { 0 } else { 0xFF };
                    p[c + 4..c + 8].copy_from_slice(&(hero as u32 * 1000).to_le_bytes());
                    c += 8 + 4 * 28;
                }
                p[c..c + 4].copy_from_slice(&1000u32.to_le_bytes());
                p[c + 16..c + 20].copy_from_slice(&0xC080_0064u32.to_le_bytes());
            } else {
                p[name_at..name_at + 4].fill(0xFF);
            }
            fix_sum(&mut p);
            plains.push(p);
        }
        let mut head = vec![0u8; 0x40 + n * 0x20 + n * 26];
        head[0..4].copy_from_slice(b"BND4");
        head[0x0C..0x10].copy_from_slice(&(n as u32).to_le_bytes());
        head[0x20..0x24].copy_from_slice(&0x20u32.to_le_bytes());
        let mut data_at = head.len();
        let mut body = vec![];
        for (i, p) in plains.iter().enumerate() {
            let h = 0x40 + i * 0x20;
            let name_off = 0x40 + n * 0x20 + i * 26;
            head[h..h + 8].copy_from_slice(b"\x40\x00\x00\x00\xff\xff\xff\xff");
            head[h + 8..h + 12].copy_from_slice(&((p.len() + 16) as u32).to_le_bytes());
            head[h + 0x10..h + 0x14].copy_from_slice(&(data_at as u32).to_le_bytes());
            head[h + 0x14..h + 0x18].copy_from_slice(&(name_off as u32).to_le_bytes());
            for (k, u) in format!("USER_DATA{i:03}").encode_utf16().enumerate() {
                head[name_off + k * 2..name_off + k * 2 + 2].copy_from_slice(&u.to_le_bytes());
            }
            let iv = [i as u8 + 1; 16];
            let mut ct = p.clone();
            let len = ct.len();
            cbc::Encryptor::<aes::Aes128>::new(&KEY.into(), &iv.into()).encrypt_padded_mut::<NoPadding>(&mut ct, len).unwrap();
            body.extend_from_slice(&iv);
            body.extend_from_slice(&ct);
            data_at += p.len() + 16;
        }
        [head, body].concat()
    }

    #[test]
    fn reads_and_edits_murks_and_sigs() {
        let d = sample(23_768, 11);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d, "unedited saves write back unchanged");
        assert_eq!(doc.view.pointer("/Characters/0/Name").unwrap(), "Player");
        assert_eq!(doc.view.pointer("/Characters/0/Murks").unwrap(), 23_768);
        assert_eq!(doc.view.pointer("/Characters/0/Sigs").unwrap(), 11);
        assert_eq!(doc.view.pointer("/Characters/0/Relics").unwrap(), 2);
        assert!(doc.view.pointer("/Characters/1").is_none(), "empty slots are left out");
        doc.set("/Characters/0/Murks", Value::from(500_000)).unwrap();
        doc.set("/Characters/0/Sigs", Value::from(99)).unwrap();
        assert!(doc.set("/Characters/0/Sigs", Value::from(-1)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Characters/0/Murks").unwrap(), 500_000);
        assert_eq!(back.view.pointer("/Characters/0/Sigs").unwrap(), 99);
        // Only the edited entry changed.
        let es = entries(&d).unwrap();
        assert_eq!(out[es[1].offset..], d[es[1].offset..]);
    }

    #[test]
    fn the_game_tables_load() {
        let t = tables();
        assert!(t.relics.len() > 1_000 && t.effects.len() > 1_500 && t.pools.len() > 500);
        assert!(t.relics[&2_003_011].deep);
        // Every name maps back to its effect.
        assert!(t.labels.iter().all(|(id, l)| t.by_label[l] == *id));
    }

    #[test]
    fn relic_effects_change_only_to_combinations_the_game_makes() {
        let d = sample(1, 1);
        let mut doc = parse(&d).unwrap();
        let base = "/Characters/0/Relic list/0";
        assert_eq!(doc.view.pointer(&format!("{base}/Colour")).unwrap(), "Red");
        let first = doc.view.pointer(&format!("{base}/Effect 1")).unwrap().as_str().unwrap().to_string();
        let second = doc.view.pointer(&format!("{base}/Effect 2")).unwrap().as_str().unwrap().to_string();
        assert!(doc.view.pointer(&format!("{base}/Effect 3")).is_none(), "an empty third slot isn't shown");
        assert!(legal(2_003_011, [6_642_100, 7_003_400, NONE_ID, NONE_ID, NONE_ID, NONE_ID]));
        // The second relic has no id the game knows: shown, not editable.
        assert!(!doc.editable.keys().any(|k| k.starts_with("/Characters/0/Relic list/1/")));
        let opts = doc.choices(&format!("{base}/Effect 1")).unwrap();
        assert!(opts.len() > 5 && opts.contains(&first));
        assert!(!opts.contains(&second), "two effects of one group are never offered");
        // Something no deep relic rolls is refused.
        let plain = effect_label(7_000_000);
        assert!(!opts.contains(&plain));
        assert!(doc.set(&format!("{base}/Effect 1"), Value::from(plain)).is_err());
        // An offered effect is taken, the effects are kept in the game's order, and the save reads back so.
        let pick = opts.iter().find(|o| **o != first).unwrap().clone();
        doc.set(&format!("{base}/Effect 1"), Value::from(pick.clone())).unwrap();
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        let fx = |doc: &TreeDoc| canonical(NrBackend::effects_in(&doc.view, base).unwrap());
        assert_eq!(fx(&back), fx(&doc));
        assert!(doc.agrees_with(&back));
        // Undo and redo put back exactly what was picked.
        doc.set(&format!("{base}/Effect 1"), Value::from(first.clone())).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set(&format!("{base}/Effect 1"), Value::from(pick.clone())).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), out);
        assert!(legal(2_003_011, fx(&back)));
        assert!([fx(&back)[0], fx(&back)[1]].contains(&effect_id(&pick).unwrap()));
        let es = entries(&d).unwrap();
        assert_eq!(out[es[1].offset..], d[es[1].offset..]);
    }

    /// `NR_SAMPLES=a.sl2,b.sl2 cargo test nightreign_public_saves -- --ignored`: every relic the
    /// game made reads as one the game makes, and an offered change on each kind saves and reads back.
    #[test]
    #[ignore]
    fn nightreign_public_saves() {
        let Ok(list) = std::env::var("NR_SAMPLES") else { return };
        for path in list.split(',') {
            let d = std::fs::read(path).unwrap();
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            // Every relic the game made, straight from the file.
            let (mut relics, mut legal_n) = (0, 0);
            for e in entries(&d).unwrap().iter().filter(|e| e.name.starts_with("USER_DATA") && e.name[9..].parse::<u32>().is_ok_and(|n| n < 10)) {
                let Some(p) = decrypt(&d, e) else { continue };
                let Some(s) = slot(&p) else { continue };
                for &rec in &s.relics {
                    let (relic, fx, _, _) = relic_view(&p, rec).unwrap();
                    relics += 1;
                    legal_n += legal(relic, fx) as usize;
                }
            }
            let mut edited = 0;
            let ptrs: Vec<String> = doc.editable.keys().filter(|k| k.ends_with("/Effect 1")).cloned().collect();
            for p in ptrs.iter().step_by(37).take(40) {
                let cur = doc.view.pointer(p).unwrap().clone();
                if let Some(o) = doc.choices(p).unwrap().iter().find(|o| Value::from(o.as_str()) != cur) {
                    doc.set(p, Value::from(o.as_str())).unwrap();
                    edited += 1;
                }
            }
            // Colours: another offered colour on a spread of relics.
            let mut recoloured = 0;
            let cptrs: Vec<String> = doc.editable.keys().filter(|k| k.ends_with("/Colour")).cloned().collect();
            for p in cptrs.iter().step_by(23).take(50) {
                let cur = doc.view.pointer(p).unwrap().clone();
                if let Some(o) = doc.choices(p).unwrap().iter().find(|o| Value::from(o.as_str()) != cur) {
                    doc.set(p, Value::from(o.as_str())).unwrap();
                    recoloured += 1;
                }
            }
            eprintln!("{path}: {} relics can change colour, {recoloured} changed", cptrs.len());
            // Vessel slots: an offered relic on a spread of them.
            let mut moved = 0;
            let vptrs: Vec<String> = doc.editable.keys().filter(|k| k.contains("/Relic vessels/")).cloned().collect();
            for p in vptrs.iter().step_by(7).take(60) {
                let cur = doc.view.pointer(p).unwrap().clone();
                let opts = doc.choices(p).unwrap();
                if let Some(o) = opts.iter().rev().find(|o| Value::from(o.as_str()) != cur) {
                    doc.set(p, Value::from(o.as_str())).unwrap();
                    moved += 1;
                }
            }
            eprintln!("{path}: {relics} relics, {legal_n} as the game makes them, {edited} edited, {} vessel slots, {moved} changed", vptrs.len());
            assert!(legal_n * 1000 >= relics * 995);
            let out = doc.to_bytes().unwrap();
            let back = parse(&out).unwrap();
            for c in 0..doc.view["Characters"].as_array().unwrap().len() {
                let n = doc.view["Characters"][c]["Relic list"].as_array().unwrap().len();
                for r in 0..n {
                    let base = format!("/Characters/{c}/Relic list/{r}");
                    let (a, b) = (NrBackend::effects_in(&doc.view, &base), NrBackend::effects_in(&back.view, &base));
                    // Unedited relics keep their bytes (the game itself has one with a tie ordered the other way).
                    assert!(b == a || b == a.map(canonical), "edited relics read back as edited, in the game's order");
                    assert_eq!(doc.view.pointer(&format!("{base}/Colour")), back.view.pointer(&format!("{base}/Colour")));
                    assert_eq!(doc.view.pointer(&format!("{base}/Relic")), back.view.pointer(&format!("{base}/Relic")));
                }
            }
            for c in 0..doc.view["Characters"].as_array().unwrap().len() {
                let (a, b) = (&doc.view["Characters"][c]["Relic vessels"], &back.view["Characters"][c]["Relic vessels"]);
                for (va, vb) in a.as_array().into_iter().flatten().zip(b.as_array().into_iter().flatten()) {
                    for key in VESSEL_KEYS {
                        // Labels carry the name and effects as loaded, so compare the relic's number.
                        let name = |v: &Value| v[key].as_str().unwrap().split(':').next().unwrap().rsplit(" #").next().unwrap().to_string();
                        assert_eq!(name(va), name(vb), "vessel slots read back as set");
                    }
                }
            }
            if let Ok(dir) = std::env::var("NR_OUT") {
                std::fs::write(std::path::Path::new(&dir).join(std::path::Path::new(path).file_name().unwrap()), &out).unwrap();
            }
        }
    }

    #[test]
    fn vessels_take_only_relics_that_fit() {
        let d = sample(1, 1);
        let mut doc = parse(&d).unwrap();
        let base = "/Characters/0/Relic vessels/0";
        assert_eq!(doc.view.pointer(&format!("{base}/Vessel")).unwrap(), "Wylder's Urn");
        assert_eq!(doc.view.pointer(&format!("{base}/Equipped")).unwrap(), true);
        assert_eq!(doc.view["Characters"][0]["Relic vessels"].as_array().unwrap().len(), 1, "vessels not owned are left out");
        let held = doc.view.pointer(&format!("{base}/Deep slot 1")).unwrap().as_str().unwrap().to_string();
        assert!(held.starts_with("Deep ") || held.contains(" #1: "), "{held}");
        // A deep relic never goes in a plain slot, nor in a slot of another colour, nor twice in a row.
        assert_eq!(*doc.choices(&format!("{base}/Relic slot 1")).unwrap(), vec![EMPTY_SLOT.to_string()]);
        assert_eq!(*doc.choices(&format!("{base}/Deep slot 3")).unwrap(), vec![EMPTY_SLOT.to_string()]);
        assert_eq!(*doc.choices(&format!("{base}/Deep slot 2")).unwrap(), vec![EMPTY_SLOT.to_string()]);
        assert!(doc.set(&format!("{base}/Relic slot 1"), Value::from(held.clone())).is_err());
        assert!(doc.set(&format!("{base}/Deep slot 2"), Value::from(held.clone())).is_err());
        // Moved to the other red deep slot: saved, read back, and the hero's preset is let go.
        doc.set(&format!("{base}/Deep slot 1"), Value::from(EMPTY_SLOT)).unwrap();
        assert!(doc.choices(&format!("{base}/Deep slot 2")).unwrap().contains(&held));
        doc.set(&format!("{base}/Deep slot 2"), Value::from(held.clone())).unwrap();
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer(&format!("{base}/Deep slot 1")).unwrap(), EMPTY_SLOT);
        assert_eq!(back.view.pointer(&format!("{base}/Deep slot 2")).unwrap().as_str().unwrap(), held);
        let es = entries(&out).unwrap();
        let p = decrypt(&out, &es[0]).unwrap();
        let s = slot(&p).unwrap();
        let blocks = s.name_at + 0x5BC + ENTRIES * 14 + 0x21A + 20;
        assert_eq!(p[blocks + 1], 0xFF);
        assert_eq!(out[es[1].offset..], d[es[1].offset..]);
        // Undo puts back exactly what was there.
        doc.set(&format!("{base}/Deep slot 2"), Value::from(EMPTY_SLOT)).unwrap();
        doc.set(&format!("{base}/Deep slot 1"), Value::from(held)).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn a_relic_changes_colour_only_within_its_family_and_its_vessel_slots() {
        let d = sample(1, 1);
        let mut doc = parse(&d).unwrap();
        let (relic, vessel) = ("/Characters/0/Relic list/0", "/Characters/0/Relic vessels/0");
        // In Wylder's Urn's red deep slot, it stays red.
        assert_eq!(*doc.choices(&format!("{relic}/Colour")).unwrap(), vec!["Red".to_string()]);
        assert!(doc.set(&format!("{relic}/Colour"), Value::from("Blue")).is_err());
        let held = doc.view.pointer(&format!("{vessel}/Deep slot 1")).unwrap().as_str().unwrap().to_string();
        doc.set(&format!("{vessel}/Deep slot 1"), Value::from(EMPTY_SLOT)).unwrap();
        assert_eq!(doc.choices(&format!("{relic}/Colour")).unwrap().len(), 4);
        doc.set(&format!("{relic}/Colour"), Value::from("Blue")).unwrap();
        assert_ne!(doc.view.pointer(&format!("{relic}/Relic")).unwrap(), "Deep Grand Burning Scene");
        // Now it goes in the blue deep slot, not the red one.
        assert!(!doc.choices(&format!("{vessel}/Deep slot 1")).unwrap().contains(&held));
        assert!(doc.choices(&format!("{vessel}/Deep slot 3")).unwrap().contains(&held));
        doc.set(&format!("{vessel}/Deep slot 3"), Value::from(held.clone())).unwrap();
        // An effect changed too: both are written.
        let opts = doc.choices(&format!("{relic}/Effect 1")).unwrap();
        let first = doc.view.pointer(&format!("{relic}/Effect 1")).unwrap().clone();
        let pick = opts.iter().find(|o| Value::from(o.as_str()) != first).unwrap().clone();
        doc.set(&format!("{relic}/Effect 1"), Value::from(pick)).unwrap();
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer(&format!("{relic}/Colour")).unwrap(), "Blue");
        assert_eq!(back.view.pointer(&format!("{relic}/Relic")), doc.view.pointer(&format!("{relic}/Relic")));
        let es = entries(&out).unwrap();
        let p = decrypt(&out, &es[0]).unwrap();
        let rec = slot(&p).unwrap().relics[0];
        assert_eq!(u32_at(&p, rec + 4), Some(0x8000_0000 | 2_003_111));
        assert_eq!(u32_at(&p, rec + 8), Some(0x8000_0000 | 2_003_111));
        assert!(legal(2_003_111, NrBackend::effects_in(&back.view, relic).unwrap()));
        // A relic outside the random families keeps its colour.
        assert!(sibling(103, 1).is_none());
    }

    #[test]
    fn colour_families_share_their_pools() {
        let t = tables();
        let random: Vec<u32> = t.relics.keys().copied().filter(|r| (1_000_000..3_000_000).contains(r)).collect();
        assert!(random.len() > 500);
        assert!(random.iter().all(|&r| (0..4).all(|c| sibling(r, c).is_some())), "every random relic comes in all four colours");
    }

    #[test]
    fn other_archives_are_not_taken() {
        let mut d = sample(1, 1);
        // A different key (another FromSoftware game) doesn't open.
        let es = entries(&d).unwrap();
        d[es[0].offset + 20] ^= 0xFF;
        assert!(!looks(&d));
        assert!(!looks(b"BND4 not really"));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(5000, 3), 30);
    }
}
