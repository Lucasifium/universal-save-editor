//! Mount & Blade: Warband saves (`sg00.sav` … `sg08.sav`): one plain little-endian record
//! stream, starting `WRDR`. The layout (header, game state, quests, sites, factions, parties,
//! the player party's extra stack data, map events, troops, item kinds) follows the record
//! list of int19h/warbend (MIT), itself taken from the M&B modding wiki's Savegame page.
//! Every list carries its own count, so the whole file is walked and must end exactly where
//! the last record does, or the save isn't opened.
//!
//! One part needs the troops before they are read: the player party's extra data has an
//! entry only for stacks of regular (non-hero) troops. The reader tries each possible
//! size of it and keeps the one where the file then ends exactly and the troops' own hero
//! flags agree. Heroes can be anywhere in the party: captured lords come after other prisoners.
//!
//! The screen edits fixed-size numbers in place: the player's and the party heroes' gold,
//! experience, unspent points, attributes, weapon proficiencies and skills (4 bits each), the
//! troops, wounded and prisoners of the player's party, and the player's inventory.
//!
//! The inventory is 96 slots of 8 bytes (item number, hit points, a reserved byte, quality),
//! then the 10 equipped slots, which are left alone. An empty slot has item -1. The screen
//! shows how many slots hold each item; raising a count fills free slots with plain new ones,
//! lowering it empties slots from the end. Only slots the player can see are filled: 36 plus
//! 6 per Inventory Management point (a public save at 10 points uses all 96). Item and troop
//! names, and new items, need the Native module's lists (`warband_names`); in other modules
//! the screen names them by number and only items already owned can be copied.
//!
//! With Fire & Sword (`sg00.sav`, game version 1143) writes the same record list with three
//! differences, worked out on public saves: each party has one more number, only the player's
//! own stack goes without extra data, and every troop has gold and an inventory, not just heroes.
//!
//! The first Mount & Blade (game versions 1003 and 1011) is the oldest form, worked out on
//! public saves: eight notes of a shorter shape instead of sixteen, no info pages or troop
//! classes, less in each party, and every troop with gold and an inventory, its unspent
//! points after the gold and its notes last. Its items and troops have lists of their own, so
//! troops go by number and the inventory is left alone.

use crate::tree::{int_in, round_f32, Backend, Patches, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

use super::warband_fire_names::{FIRE_ITEMS, FIRE_TROOPS};
use super::warband_names::{ITEMS, TROOPS};

pub const KIND: &str = "Mount & Blade: Warband save";
pub const KIND_FIRE: &str = "Mount & Blade: With Fire & Sword save";
pub const KIND_FIRST: &str = "Mount & Blade (2008) save";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Game {
    First,
    Warband,
    Fire,
}

const TF_HERO: u64 = 0x10;

/// The proficiency slots With Fire & Sword uses (its guns are the crossbow slot).
const FIRE_PROFS: [&str; 6] = ["One-handed weapons", "Two-handed weapons", "Polearms", "Archery", "Firearms", "Throwing"];
const ATTRS: [&str; 4] = ["Strength", "Agility", "Intelligence", "Charisma"];
const PROFS: [&str; 7] = ["One-handed weapons", "Two-handed weapons", "Polearms", "Archery", "Crossbows", "Throwing", "Firearms"];
/// The Native module's 24 skills by their slot (the other slots are reserved and stay as they are).
const SKILLS: [(usize, &str); 24] = [
    (0, "Trade"),
    (1, "Leadership"),
    (2, "Prisoner Management"),
    (7, "Persuasion"),
    (8, "Engineer"),
    (9, "First Aid"),
    (10, "Surgery"),
    (11, "Wound Treatment"),
    (12, "Inventory Management"),
    (13, "Spotting"),
    (14, "Path-finding"),
    (15, "Tactics"),
    (16, "Tracking"),
    (17, "Trainer"),
    (22, "Looting"),
    (23, "Horse Archery"),
    (24, "Riding"),
    (25, "Athletics"),
    (26, "Shield"),
    (27, "Weapon Master"),
    (33, "Power Draw"),
    (34, "Power Throw"),
    (35, "Power Strike"),
    (36, "Ironflesh"),
];
/// Native's sixteen companions, troops 194 to 209 (named only when those troops look like them).
const COMPANIONS: [&str; 16] = [
    "Borcha", "Marnid", "Ymira", "Rolf", "Baheshtur", "Firentis", "Deshavi", "Matheld", "Alayen", "Bunduk", "Katrina", "Lezalit", "Artimenner", "Jeremus", "Nizar", "Klethi",
];
const FIRST_COMPANION: usize = 194;
/// Where the same sixteen are in the first game.
const FIRST_COMPANION_2008: usize = 164;
const INV_SLOTS: usize = 96;
/// Game versions of With Fire & Sword.
const WFAS_VERSIONS: std::ops::Range<i32> = 1130..1150;
/// Game versions of the first Mount & Blade (its last was 1.011).
const FIRST_VERSIONS: std::ops::Range<i32> = 1000..1020;
/// Party stack flag: the stack is prisoners.
const PMF_PRISONER: i32 = 1;
/// More stacks than a party has.
const MAX_STACKS: usize = 512;
/// More map events than a campaign has at once.
const MAX_EVENTS: usize = 10_000;
/// Largest troop count the screen sets in one stack.
const MAX_STACK: i64 = 999;

struct Cur<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.d.get(self.p..self.p.checked_add(n)?)?;
        self.p += n;
        Some(s)
    }
    fn skip(&mut self, n: usize) -> Option<()> {
        self.take(n).map(|_| ())
    }
    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    /// A count that must fit what is left of the file at `each` bytes per entry at least.
    fn count(&mut self, each: usize) -> Option<usize> {
        let n = usize::try_from(self.i32()?).ok()?;
        (n.saturating_mul(each.max(1)) <= self.d.len() - self.p).then_some(n)
    }
    fn text(&mut self) -> Option<String> {
        let n = self.count(1)?;
        Some(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
    fn skip_text(&mut self) -> Option<()> {
        let n = self.count(1)?;
        self.skip(n)
    }
    fn notes(&mut self, game: Game) -> Option<()> {
        let (n, rest) = if game == Game::First { (8, 4 + 4) } else { (16, 4 + 4 + 1) };
        for _ in 0..n {
            self.skip_text()?;
            self.skip(rest)?;
        }
        Some(())
    }
    fn slots(&mut self) -> Option<()> {
        let n = self.count(8)?;
        self.skip(8 * n)
    }
}

#[derive(Default)]
struct Lists {
    items: &'static [(&'static str, u16, bool)],
    troops: &'static [&'static str],
}

struct Troop {
    flags: u64,
    /// Offset of the four attributes; the proficiencies and skills follow.
    attrs: usize,
    /// Offset of skill points, attribute points, proficiency points, level.
    points: usize,
    /// Offset of gold, experience, health (heroes only in Warband).
    gold: Option<usize>,
    name: Option<String>,
}

/// One stack of the player's party: offsets of its troop count and wounded count, its flags,
/// and where its extra data keeps how many troops can be upgraded (regular troops only).
struct Stack {
    id: i32,
    count: usize,
    flags: i32,
    upgradeable: Option<usize>,
}

struct Save {
    version: i32,
    name: String,
    player: String,
    /// The player party's stacks.
    stacks: Vec<Stack>,
    troops: Vec<Troop>,
    items: usize,
    game: Game,
}

/// The save up to the end of the party list.
struct Head {
    version: i32,
    name: String,
    player: String,
    stacks: Vec<Stack>,
    /// Where the extra data of the player's stacks starts.
    end: usize,
}

fn header(c: &mut Cur) -> Option<(i32, String, String)> {
    if c.take(4)? != b"WRDR" {
        return None;
    }
    let version = c.i32()?;
    if !(1000..2000).contains(&version) {
        return None;
    }
    c.skip(4)?;
    let name = c.text()?;
    let player = c.text()?;
    c.skip(4 + 4)?;
    Some((version, name, player))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 4096 && header(&mut Cur { d, p: 0 }).is_some()
}

fn walk_head(d: &[u8], game: Game) -> Option<Head> {
    let first = game == Game::First;
    let mut c = Cur { d, p: 0 };
    let (version, name, player) = header(&mut c)?;
    c.skip(8 + 4 + 4)?;
    if version > 1136 {
        c.skip(20)?;
    }
    c.skip(8 + 6 * 4 + 4 * 4)?;
    c.skip_text()?;
    c.skip(1 + 10 * 4)?;
    c.skip_text()?;
    c.skip(6 * 4 + 8 + 4 + 3 * 4)?;
    if !first {
        for _ in 0..9 {
            c.skip_text()?;
        }
    }
    let n = c.count(8)?; // global variables
    c.skip(8 * n)?;
    let n = c.count(28)?; // triggers
    c.skip(28 * n)?;
    let n = c.count(8)?; // simple triggers
    c.skip(8 * n)?;
    for _ in 0..c.count(16)? {
        // quests
        c.skip(16)?;
        for _ in 0..3 {
            c.skip_text()?;
        }
        c.notes(game)?;
        c.slots()?;
    }
    if !first {
        for _ in 0..c.count(16)? {
            c.notes(game)?; // info pages
        }
    }
    for _ in 0..c.count(4)? {
        c.slots()?; // sites
    }
    let factions = c.count(4)?;
    for _ in 0..factions {
        c.slots()?;
        c.skip(4 * factions)?;
        c.skip_text()?;
        c.skip(1 + 4 + 4)?;
        c.notes(game)?;
    }
    let n = c.count(24)?; // map tracks
    c.skip(24 * n)?;
    for _ in 0..c.count(16)? {
        c.skip(12)?; // party templates
        c.slots()?;
    }
    let parties = c.count(4)?;
    c.skip(4)?;
    let mut player_party = None;
    for i in 0..parties {
        if c.i32()? == 0 {
            if i == 0 {
                return None;
            }
            continue;
        }
        c.skip(8)?;
        c.skip_text()?;
        c.skip_text()?;
        c.skip(8 + 8 * 4 + 7 * 4)?;
        let stacks = c.count(16)?;
        let mut st = Vec::with_capacity(stacks);
        for _ in 0..stacks {
            let id = c.i32()?;
            let count = c.p;
            c.skip(8)?;
            st.push(Stack { id, count, flags: c.i32()?, upgradeable: None });
        }
        c.skip(4 + 1)?;
        c.skip_text()?;
        c.skip(8 * 4)?;
        if (900..1000).contains(&version) || version >= 1020 {
            c.skip(4)?;
        }
        c.skip(8 + 4)?;
        if version > 1136 {
            c.skip(20)?;
        }
        if !first {
            c.skip(4)?;
        }
        if version > 1161 || game == Game::Fire {
            c.skip(4)?;
        }
        c.skip(1)?;
        for _ in 0..2 {
            let n = c.count(4)?;
            c.skip(4 * n)?;
        }
        c.notes(game)?;
        c.slots()?;
        if i == 0 {
            player_party = Some(st);
        }
    }
    Some(Head { version, name, player, stacks: player_party?, end: c.p })
}

/// The troops and the number of item kinds, when what follows the extra data of the player's
/// stacks (from `start`) ends where the file does.
fn walk_tail(d: &[u8], start: usize, game: Game) -> Option<(Vec<Troop>, usize)> {
    let mut c = Cur { d, p: start };
    let events = c.count(4).filter(|&n| n <= MAX_EVENTS)?;
    c.skip(4)?;
    for _ in 0..events {
        if c.i32()? == 0 {
            continue;
        }
        c.skip(4)?;
        c.skip_text()?;
        c.skip(4 + 6 * 4 + 4 + 4 + 8 + 4)?;
    }
    let n = c.count(64)?;
    let mut troops = Vec::with_capacity(n);
    for _ in 0..n {
        c.slots()?;
        let attrs = c.p;
        c.skip(16 + 28 + 24)?;
        if game == Game::First {
            let flags = c.u64()?;
            c.skip(4)?;
            let gold = c.p;
            c.skip(16 + 16 + 96 * 8 + 10 * 8 + 4 * 8)?;
            c.notes(game)?;
            troops.push(Troop { flags, attrs, points: gold + 16, gold: Some(gold), name: None });
            continue;
        }
        c.notes(game)?;
        let flags = c.u64()?;
        c.skip(4)?;
        let points = c.p;
        c.skip(16)?;
        let mut t = Troop { flags, attrs, points, gold: None, name: None };
        if game == Game::Fire || flags & TF_HERO != 0 {
            t.gold = Some(c.p);
            c.skip(16 + 96 * 8 + 10 * 8 + 4 * 8)?;
            if c.u8()? != 0 {
                t.name = Some(c.text()?);
                c.skip_text()?;
            }
        }
        c.skip(4)?;
        troops.push(t);
    }
    c.skip(42 * 4)?;
    let items = c.count(4)?;
    for _ in 0..items {
        c.slots()?; // item kinds
    }
    c.skip(16 + 16)?;
    (c.p == d.len()).then_some((troops, items))
}

/// Which stacks have extra data depends on their troops, which come after it: try each amount,
/// and keep the one that ends at the end of the file and agrees with the troops. Stacks past
/// the 32nd have 8 bytes of it, the others 136.
fn walk(d: &[u8], game: Game) -> Option<Save> {
    let Head { version, name, player, mut stacks, end } = walk_head(d, game)?;
    let most = stacks.len().min(MAX_STACKS);
    (0..=17 * most.min(32) + most.saturating_sub(32)).find_map(|n| {
        let start = end + 8 * n;
        let (troops, items) = walk_tail(d, start, game)?;
        let hero = |id: i32| usize::try_from(id).ok().and_then(|i| troops.get(i)).is_some_and(|t| t.flags & TF_HERO != 0);
        let extra = |i: usize, id: i32| if game == Game::Fire { i > 0 } else { !hero(id) };
        let mut at = end;
        for (i, st) in stacks.iter_mut().enumerate() {
            st.upgradeable = extra(i, st.id).then_some(at + 4);
            at += if st.upgradeable.is_none() { 0 } else if i < 32 { 136 } else { 8 };
        }
        (at == start).then(|| Save { version, name: name.clone(), player: player.clone(), stacks: std::mem::take(&mut stacks), troops, items, game })
    })
}

fn read(d: &[u8]) -> Option<Save> {
    let version = i32_at(d, 4);
    if FIRST_VERSIONS.contains(&version) {
        return walk(d, Game::First);
    }
    WFAS_VERSIONS.contains(&version).then(|| walk(d, Game::Fire)).flatten().or_else(|| walk(d, Game::Warband))
}

#[derive(Clone, Copy, Debug)]
enum Field {
    Int { at: usize, min: i64, max: i64 },
    Float { at: usize, max: f64 },
    /// A 4-bit skill: byte offset, upper half?
    Nibble { at: usize, high: bool },
    /// The skill that decides how many inventory slots the player can use.
    Bag { at: usize, high: bool },
    /// A party stack's troop count (`at`), and where its upgradeable count is kept.
    Troops { at: usize, upgradeable: Option<usize> },
    /// A party stack's wounded count; `at` is the stack's troop count, the wounded follow it.
    Wounded { at: usize },
    /// How many of the player's inventory slots hold this item.
    Items { kind: i32 },
}

/// The player's inventory: where its 96 slots start, how many of them the player can see,
/// and the items new ones can be made of (empty in an unknown module).
#[derive(Clone, Debug)]
struct Inventory {
    at: usize,
    usable: usize,
    items: &'static [(&'static str, u16, bool)],
}

#[derive(Clone, Debug)]
struct WbBackend {
    raw: Vec<u8>,
    fields: Vec<Field>,
    inventory: Option<Inventory>,
}

fn slot(raw: &[u8], at: usize, k: usize) -> [u8; 8] {
    raw.get(at + 8 * k..at + 8 * k + 8).and_then(|b| b.try_into().ok()).unwrap_or([0xff; 8])
}

fn slot_item(s: &[u8; 8]) -> i32 {
    i32::from_le_bytes([s[0], s[1], s[2], s[3]])
}

const EMPTY_SLOT: [u8; 8] = [0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0];

impl Inventory {
    /// The slots after setting each listed item to its new number of slots: fewer empties
    /// that item's slots from the end, more fills the first free visible slots.
    fn apply(&self, raw: &[u8], want: &[(i32, usize)]) -> Result<Vec<[u8; 8]>, String> {
        let mut slots: Vec<[u8; 8]> = (0..INV_SLOTS).map(|k| slot(raw, self.at, k)).collect();
        let mut add = vec![];
        for &(kind, n) in want {
            let held: Vec<usize> = (0..INV_SLOTS).filter(|&k| slot_item(&slots[k]) == kind).collect();
            if n < held.len() {
                for &k in held.iter().rev().take(held.len() - n) {
                    slots[k] = EMPTY_SLOT;
                }
            } else if n > held.len() {
                let new = usize::try_from(kind).ok().and_then(|i| self.items.get(i)).filter(|it| it.2);
                let template = if let Some(&(_, hp, _)) = new {
                    let mut t = [0u8; 8];
                    t[..4].copy_from_slice(&kind.to_le_bytes());
                    t[4..6].copy_from_slice(&hp.to_le_bytes());
                    t
                } else {
                    // Another module's items, and Native items not offered new, are only copied from one the player has.
                    *held.first().map(|&k| &slots[k]).ok_or("this item can't be added")?
                };
                add.extend(std::iter::repeat_n(template, n - held.len()));
            }
        }
        let free: Vec<usize> = (0..self.usable.min(INV_SLOTS)).filter(|&k| slot_item(&slots[k]) < 0).collect();
        if add.len() > free.len() {
            return Err(format!("the inventory has room for {} more items, not {}", free.len(), add.len()));
        }
        for (k, t) in free.into_iter().zip(add) {
            slots[k] = t;
        }
        Ok(slots)
    }
}

/// A troop count of a stack. The game sets no limit; the screen keeps to whole numbers up to
/// `MAX_STACK`, worded so that the screen doesn't show it as the game's cap.
fn troops(v: &Value, min: i32) -> Result<i32, String> {
    let n = v.as_i64().ok_or("must be a whole number")?;
    if n < i64::from(min) {
        return Err(if min > 0 { "a stack needs at least one troop".into() } else { "can't be negative".into() });
    }
    if n > MAX_STACK {
        return Err(format!("the editor sets at most {MAX_STACK} troops in one stack"));
    }
    Ok(n as i32)
}

impl WbBackend {
    fn checked(&self, leaf: usize, v: &Value) -> Result<Field, String> {
        let f = *self.fields.get(leaf).ok_or("missing value")?;
        match f {
            Field::Int { min, max, .. } => {
                int_in(v, min.into(), max.into(), "this value")?;
            }
            Field::Float { max, .. } => {
                let x = v.as_f64().ok_or("must be a number")?;
                if !(0.0..=max).contains(&x) {
                    return Err(format!("this value must be between 0 and {max}"));
                }
            }
            Field::Nibble { .. } | Field::Bag { .. } => {
                int_in(v, 0, 10, "a skill")?;
            }
            Field::Troops { .. } => {
                troops(v, 1)?;
            }
            Field::Wounded { .. } => {
                troops(v, 0)?;
            }
            Field::Items { .. } => {
                int_in(v, 0, INV_SLOTS as i128, "the number of items")?;
            }
        }
        Ok(f)
    }
}

impl Backend for WbBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        let mut nibbles: HashMap<usize, u8> = HashMap::new();
        // Stacks by their count's offset: new troops, new wounded, upgradeable offset.
        let mut stacks: HashMap<usize, (Option<i32>, Option<i32>, Option<usize>)> = HashMap::new();
        let mut items: Vec<(i32, usize)> = vec![];
        for (id, v) in changes {
            match self.checked(*id, v)? {
                Field::Troops { at, upgradeable } => {
                    let e = stacks.entry(at).or_default();
                    e.0 = Some(troops(v, 1)?);
                    e.2 = upgradeable;
                }
                Field::Wounded { at } => {
                    stacks.entry(at).or_default().1 = Some(troops(v, 0)?);
                }
                Field::Items { kind } => {
                    let n = int_in(v, 0, INV_SLOTS as i128, "the number of items")? as usize;
                    items.retain(|(k, _)| *k != kind);
                    items.push((kind, n));
                }
                Field::Int { at, .. } => p.add(at, at + 4, (int_in(v, 0, u32::MAX.into(), "this value")? as u32).to_le_bytes().to_vec()),
                Field::Float { at, .. } => p.add(at, at + 4, (v.as_f64().unwrap_or(0.0) as f32).to_le_bytes().to_vec()),
                Field::Nibble { at, high } | Field::Bag { at, high } => {
                    let n = int_in(v, 0, 10, "a skill")? as u8;
                    let b = nibbles.entry(at).or_insert(self.raw[at]);
                    *b = if high { (*b & 0x0f) | (n << 4) } else { (*b & 0xf0) | n };
                }
            }
        }
        for (at, b) in nibbles {
            p.add(at, at + 1, vec![b]);
        }
        for (at, (troops, wounded, upgradeable)) in stacks {
            let n = troops.unwrap_or_else(|| i32_at(&self.raw, at));
            let w = wounded.unwrap_or_else(|| i32_at(&self.raw, at + 4));
            if w > n {
                return Err(format!("a stack of {n} troops can't have {w} wounded"));
            }
            p.add(at, at + 8, [n.to_le_bytes(), w.to_le_bytes()].concat());
            // Fewer troops than could be upgraded: only those left can be.
            if let Some(u) = upgradeable.filter(|&u| i32_at(&self.raw, u) > n) {
                p.add(u, u + 4, n.to_le_bytes().to_vec());
            }
        }
        if !items.is_empty() {
            let inv = self.inventory.as_ref().ok_or("this save has no inventory")?;
            let slots = inv.apply(&self.raw, &items)?;
            for (k, s) in slots.iter().enumerate() {
                if *s != slot(&self.raw, inv.at, k) {
                    p.add(inv.at + 8 * k, inv.at + 8 * k + 8, s.to_vec());
                }
            }
        }
        p.apply(&self.raw)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.fields.get(leaf) {
            Some(Field::Float { .. }) => round_f32(v),
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        self.checked(leaf, v).map(|_| ())
    }

    /// Item counts move items between slots: the free-slot count changes, and an item set to 0
    /// leaves the list. Inventory Management changes the free-slot count too.
    fn reshapes(&self, leaf: usize) -> bool {
        matches!(self.fields.get(leaf), Some(Field::Items { .. } | Field::Bag { .. }))
    }

    fn offers(&self, leaf: usize) -> bool {
        matches!(self.fields.get(leaf), Some(Field::Bag { .. }))
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn i32_at(d: &[u8], p: usize) -> i32 {
    d.get(p..p + 4).and_then(|b| b.try_into().ok()).map_or(0, i32::from_le_bytes)
}

fn f32_at(d: &[u8], p: usize) -> f32 {
    d.get(p..p + 4).and_then(|b| b.try_into().ok()).map_or(0.0, f32::from_le_bytes)
}

/// Do the sixteen troops from `first` on look like Native's companions (heroes, women where Native has them)?
fn native_companions(troops: &[Troop], first: usize) -> bool {
    const WOMEN: [usize; 5] = [2, 6, 7, 10, 15];
    troops.len() >= first + 16
        && (0..16).all(|k| {
            let f = troops[first + k].flags;
            f & TF_HERO != 0 && (f & 1 != 0) == WOMEN.contains(&k)
        })
}

struct Builder<'a> {
    d: &'a [u8],
    editable: HashMap<String, usize>,
    fields: Vec<Field>,
}

impl Builder<'_> {
    fn add(&mut self, ptr: String, f: Field) {
        self.editable.insert(ptr, self.fields.len());
        self.fields.push(f);
    }

    fn troop(&mut self, t: &Troop, base: &str, name: &str, game: Game) -> Value {
        let fire = game == Game::Fire;
        let d = self.d;
        let mut o = Map::new();
        o.insert("Name".into(), json!(name));
        if let Some(g) = t.gold {
            o.insert("Gold".into(), json!(u32::from_le_bytes(d[g..g + 4].try_into().unwrap_or_default())));
            self.add(format!("{base}/Gold"), Field::Int { at: g, min: 0, max: i32::MAX.into() });
            o.insert("Experience".into(), json!(i32_at(d, g + 4)));
            self.add(format!("{base}/Experience"), Field::Int { at: g + 4, min: 0, max: i32::MAX.into() });
        }
        o.insert("Level".into(), json!(i32_at(d, t.points + 12)));
        for (k, what) in ["Skill points", "Attribute points", "Weapon points"].iter().enumerate() {
            o.insert((*what).into(), json!(i32_at(d, t.points + 4 * k)));
            self.add(format!("{base}/{what}"), Field::Int { at: t.points + 4 * k, min: 0, max: 100_000 });
        }
        for (k, a) in ATTRS.iter().enumerate() {
            o.insert((*a).into(), json!(i32_at(d, t.attrs + 4 * k)));
            self.add(format!("{base}/{a}"), Field::Int { at: t.attrs + 4 * k, min: 0, max: 63 });
        }
        let mut prof = Map::new();
        let profs: &[&str] = match game {
            Game::First => &PROFS[..6],
            Game::Warband => &PROFS,
            Game::Fire => &FIRE_PROFS,
        };
        for (k, w) in profs.iter().enumerate() {
            let at = t.attrs + 16 + 4 * k;
            prof.insert((*w).into(), crate::tree::f32_value(f32_at(d, at)));
            self.add(format!("{base}/Weapon proficiencies/{w}"), Field::Float { at, max: 1000.0 });
        }
        o.insert("Weapon proficiencies".into(), Value::Object(prof));
        let mut skills = Map::new();
        for (slot, s) in SKILLS {
            let s = match slot {
                23 if fire => "Shooting from Horseback",
                34 if fire => "Grenade Throwing",
                _ => s,
            };
            let at = t.attrs + 44 + slot / 2;
            let high = slot % 2 == 1;
            let b = d[at];
            skills.insert(s.into(), json!(if high { b >> 4 } else { b & 0x0f }));
            // Inventory Management
            self.add(format!("{base}/Skills/{s}"), if slot == 12 { Field::Bag { at, high } } else { Field::Nibble { at, high } });
        }
        o.insert("Skills".into(), Value::Object(skills));
        Value::Object(o)
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Mount & Blade: Warband save".into());
    }
    let s = read(d).ok_or("this save's layout isn't one the editor knows (a newer game version or a module that changes the save)")?;
    let player_troop = s.troops.first().filter(|t| t.gold.is_some()).ok_or("the player's character is missing")?;
    let mut b = Builder { d, editable: HashMap::new(), fields: vec![] };
    let mut view = Map::new();
    view.insert("Save name".into(), json!(s.name));
    view.insert("Game version".into(), json!(s.version));
    let player = b.troop(player_troop, "/Player", &s.player, s.game);
    view.insert("Player".into(), player);
    // Native's lists: game versions up to 1.168 (603 items, 930 troops) and later ones.
    let lists = match (s.game, s.items, s.troops.len()) {
        (Game::Warband, 603, 930) | (Game::Warband, 620, 1072) => Lists { items: &ITEMS, troops: &TROOPS },
        (Game::Fire, 922, 1411) => Lists { items: &FIRE_ITEMS, troops: &FIRE_TROOPS },
        _ => Lists::default(),
    };
    let known = !lists.items.is_empty();
    let first_companion = if s.game == Game::First { FIRST_COMPANION_2008 } else { FIRST_COMPANION };
    let named = s.game != Game::Fire && native_companions(&s.troops, first_companion);
    let troop_name = |id: i32| match usize::try_from(id).ok().and_then(|i| lists.troops.get(i)).filter(|n| !n.is_empty()) {
        Some(n) => (*n).to_string(),
        None => format!("Troop {id}"),
    };
    let mut heroes = vec![];
    for id in s.stacks.iter().skip(1).filter(|st| st.flags & PMF_PRISONER == 0).map(|st| st.id) {
        let Some(t) = usize::try_from(id).ok().and_then(|i| s.troops.get(i)) else { continue };
        if t.flags & TF_HERO == 0 || t.gold.is_none() {
            continue;
        }
        let i = id as usize;
        let name = t.name.clone().unwrap_or_else(|| match i.checked_sub(first_companion) {
            Some(k) if named && k < 16 => COMPANIONS[k].to_string(),
            _ if s.game == Game::Fire => troop_name(id),
            _ => format!("Troop {i}"),
        });
        let row = b.troop(t, &format!("/Companions/{}", heroes.len()), &name, s.game);
        heroes.push(row);
    }
    view.insert("Companions".into(), Value::Array(heroes));
    let (mut troops, mut prisoners) = (vec![], vec![]);
    for st in &s.stacks {
        let Some(upgradeable) = st.upgradeable else { continue };
        // With Fire & Sword keeps extra data for companions too; they are in their own list.
        if s.game == Game::Fire && usize::try_from(st.id).ok().and_then(|i| s.troops.get(i)).is_some_and(|t| t.flags & TF_HERO != 0) {
            continue;
        }
        let prisoner = st.flags & PMF_PRISONER != 0;
        let (list, base) = if prisoner { (&mut prisoners, "Prisoners") } else { (&mut troops, "Troops") };
        let base = format!("/{base}/{}", list.len());
        b.add(format!("{base}/Troops"), Field::Troops { at: st.count, upgradeable: Some(upgradeable) });
        b.add(format!("{base}/Wounded"), Field::Wounded { at: st.count });
        list.push(json!({ "Name": troop_name(st.id), "Troops": i32_at(d, st.count), "Wounded": i32_at(d, st.count + 4) }));
    }
    view.insert("Troops".into(), Value::Array(troops));
    view.insert("Prisoners".into(), Value::Array(prisoners));
    let inventory = player_troop.gold.filter(|_| s.game != Game::First).map(|g| {
        // Inventory Management is skill slot 12, the low half of the skills' seventh byte.
        let im = usize::from(d[player_troop.attrs + 44 + 6] & 0x0f);
        Inventory { at: g + 16, usable: (36 + 6 * im).min(INV_SLOTS), items: lists.items }
    });
    if let Some(inv) = &inventory {
        let held: Vec<i32> = (0..INV_SLOTS).map(|k| slot_item(&slot(d, inv.at, k))).collect();
        let mut kinds: Vec<i32> = held.iter().copied().filter(|&k| k >= 0).collect();
        if known {
            kinds.extend((0..lists.items.len()).filter(|&i| lists.items[i].2).map(|i| i as i32));
        }
        kinds.sort_unstable();
        kinds.dedup();
        let label = |k: i32| match usize::try_from(k).ok().and_then(|i| lists.items.get(i)).filter(|it| !it.0.is_empty()) {
            Some(it) => it.0.to_string(),
            None => format!("Item {k}"),
        };
        let mut seen: HashMap<String, usize> = HashMap::new();
        for &k in &kinds {
            *seen.entry(label(k)).or_default() += 1;
        }
        let mut list = Map::new();
        for &k in &kinds {
            let name = label(k);
            // Native has several items of one name; the number tells them apart.
            let key = if seen[&name] > 1 { format!("{name} (#{k})") } else { name };
            b.add(format!("/Inventory/{}", crate::json_view::pointer_escape(&key)), Field::Items { kind: k });
            list.insert(key, json!(held.iter().filter(|&&h| h == k).count()));
        }
        view.insert("Inventory".into(), Value::Object(list));
        view.insert("Free inventory slots".into(), json!((0..inv.usable).filter(|&k| held[k] < 0).count()));
    }
    let backend = WbBackend { raw: d.to_vec(), fields: b.fields, inventory };
    Ok(TreeDoc::new(Value::Object(view), b.editable, match s.game {
        Game::First => KIND_FIRST,
        Game::Warband => KIND,
        Game::Fire => KIND_FIRE,
    }, Box::new(backend)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    struct W(Vec<u8>);
    impl W {
        fn i(&mut self, v: i32) -> &mut Self {
            self.0.extend_from_slice(&v.to_le_bytes());
            self
        }
        fn z(&mut self, n: usize) -> &mut Self {
            self.0.extend(std::iter::repeat_n(0u8, n));
            self
        }
        fn s(&mut self, t: &str) -> &mut Self {
            self.i(t.len() as i32);
            self.0.extend_from_slice(t.as_bytes());
            self
        }
        fn notes(&mut self, game: Game) -> &mut Self {
            for _ in 0..if game == Game::First { 8 } else { 16 } {
                self.s("").z(if game == Game::First { 8 } else { 9 });
            }
            self
        }
        fn slots(&mut self, n: usize) -> &mut Self {
            self.i(n as i32).z(8 * n)
        }
    }

    /// A made-up save (game version 1172) with every list present but short: one quest,
    /// two factions, a player party of the player, one companion and one regular stack, and
    /// 210 troops of which 0 and 194..=209 are heroes.
    pub fn sample() -> Vec<u8> {
        made_up(Game::Warband)
    }

    fn made_up(game: Game) -> Vec<u8> {
        let (fire, first) = (game == Game::Fire, game == Game::First);
        let companions = if first { FIRST_COMPANION_2008 } else { FIRST_COMPANION };
        let mut w = W(b"WRDR".to_vec());
        w.i(match game {
            Game::First => 1011,
            Game::Warband => 1172,
            Game::Fire => 1143,
        })
        .i(1).s("Player save").s("Player").i(44).z(4);
        w.z(8 + 4 + 4 + if first { 0 } else { 20 } + 8 + 24 + 16).s("").z(1 + 40).s("log").z(24 + 8 + 4 + 12);
        for _ in 0..if first { 0 } else { 9 } {
            w.s("class");
        }
        w.i(2).z(16).i(1).z(28).i(1).z(8);
        w.i(1).z(16).s("t").s("x").s("g").notes(game).slots(3);
        if !first {
            w.i(1).notes(game);
        }
        w.i(2).slots(0).slots(1);
        w.i(2);
        for f in ["Commoners", "Player Faction"] {
            w.slots(2).z(8).s(f).z(9).notes(game);
        }
        w.i(1).z(24);
        w.i(1).z(12).slots(0);
        // Parties: the player's, then an empty entry.
        w.i(2).i(2).i(1).z(8).s("p_main_party").s("Player").z(8 + 32 + 28);
        // The player, a companion, 12 troops of 7 (3 wounded, 5 upgradeable), 2 prisoners of 8.
        w.i(4);
        for (id, n, hurt, flags) in [(0, 1, 0, 0), (companions as i32, 1, 0, 0), (7, 12, 3, 0), (8, 2, 0, 1)] {
            w.i(id).i(n).i(hurt).i(flags);
        }
        w.z(5).s("").z(32).z(if first { 12 + 1 + 4 + 4 } else { 4 + 12 + 20 + 4 + 4 + 1 + 4 + 4 }).notes(game).slots(1);
        w.i(0);
        // Extra data for the two regular stacks (index < 32: with 32 face codes).
        w.z(if fire { 8 + 128 } else { 0 }).z(4).i(5).z(128).z(8 + 128);
        w.i(1).i(1).i(1).i(0).s("battle").z(48);
        w.i(210);
        for t in 0..210usize {
            let hero = t == 0 || (companions..companions + 16).contains(&t);
            w.slots(1);
            let (a, sk) = if t == 0 { ([12, 9, 6, 7], 0x31u8) } else if t == 195 { ([15, 14, 13, 12], 0x02) } else { ([5, 5, 4, 4], 0) };
            for v in a {
                w.i(v);
            }
            for k in 0..7 {
                w.0.extend_from_slice(&(10.0f32 * (k + 1) as f32).to_le_bytes());
            }
            w.0.push(sk);
            w.z(23);
            if !first {
                w.notes(game);
            }
            let mut flags = if hero { TF_HERO } else { 0 };
            if [2, 6, 7, 10, 15].iter().any(|k| companions + k == t) {
                flags |= 1;
            }
            w.0.extend_from_slice(&flags.to_le_bytes());
            w.z(4);
            let gold = if t == 0 { 2500 } else { 0 };
            if first {
                w.i(gold).i(9000).z(8);
            }
            w.i(2).i(3).i(4).i(if t == 0 { 12 } else { 5 });
            if hero || game != Game::Warband {
                if !first {
                    w.i(gold).i(9000).z(8);
                }
                // Inventory: the player has item 5 in slot 0 and item 9 in slot 3.
                for k in 0..96 {
                    match (t, k) {
                        (0, 0) => w.i(5).z(4),
                        (0, 3) => w.i(9).i(0x2a_0000),
                        _ => w.i(-1).z(4),
                    };
                }
                w.z(80 + 32).z(if first { 0 } else { 1 });
            }
            if first {
                w.notes(game);
            } else {
                w.z(4);
            }
        }
        w.z(42 * 4).i(2).slots(0).slots(0).z(32);
        w.0
    }

    #[test]
    fn a_changed_inventory_skill_reads_back() {
        let raw = sample();
        for n in [0, 10] {
            let mut doc = parse(&raw).unwrap();
            doc.set("/Player/Skills/Inventory Management", json!(n)).unwrap();
            let back = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(back.view.pointer("/Player/Skills/Inventory Management"), Some(&json!(n)));
            let tree = |t: TreeDoc| crate::formats::Content::Tree(Box::new(t));
            let mut other = back.clone();
            assert!(crate::formats::verified(&tree(back), &tree(doc.clone())), "{n}");
            // Another skill that differs in the file read back is still noticed.
            other.set("/Player/Skills/Trade", json!(9)).unwrap();
            assert!(!crate::formats::verified(&tree(other), &tree(doc)), "{n}");
        }
    }

    #[test]
    fn walks_the_whole_save_and_edits_in_place() {
        let raw = sample();
        assert!(looks(&raw));
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        let v = &doc.view;
        assert_eq!(v.pointer("/Player/Name"), Some(&json!("Player")));
        assert_eq!(v.pointer("/Player/Gold"), Some(&json!(2500)));
        assert_eq!(v.pointer("/Player/Level"), Some(&json!(12)));
        assert_eq!(v.pointer("/Player/Strength"), Some(&json!(12)));
        assert_eq!(v.pointer("/Player/Skills/Trade"), Some(&json!(1)));
        assert_eq!(v.pointer("/Player/Skills/Leadership"), Some(&json!(3)));
        assert_eq!(v.pointer("/Player/Weapon proficiencies/Polearms"), Some(&json!(30.0)));
        assert_eq!(v.pointer("/Companions/0/Name"), Some(&json!("Borcha")));
        assert_eq!(v.pointer("/Companions").and_then(Value::as_array).map(Vec::len), Some(1));
        doc.set("/Player/Gold", json!(100000)).unwrap();
        doc.set("/Player/Skills/Leadership", json!(10)).unwrap();
        doc.set("/Player/Weapon proficiencies/Archery", json!(250)).unwrap();
        doc.set("/Companions/0/Attribute points", json!(5)).unwrap();
        assert!(doc.set("/Player/Skills/Trade", json!(11)).is_err());
        assert!(doc.set("/Player/Gold", json!(-1)).is_err());
        assert!(!doc.editable.contains_key("/Player/Level"));
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), raw.len());
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Player/Gold"), Some(&json!(100000)));
        assert_eq!(again.view.pointer("/Player/Skills/Leadership"), Some(&json!(10)));
        assert_eq!(again.view.pointer("/Player/Skills/Trade"), Some(&json!(1)), "the other half of the byte is kept");
        assert_eq!(again.view.pointer("/Player/Weapon proficiencies/Archery"), Some(&json!(250.0)));
        assert_eq!(again.view.pointer("/Companions/0/Attribute points"), Some(&json!(5)));
    }

    #[test]
    fn with_fire_and_sword_keeps_an_inventory_for_every_troop() {
        let raw = made_up(Game::Fire);
        assert!(walk(&raw, Game::Warband).is_none());
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND_FIRE);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        let v = &doc.view;
        assert_eq!(v.pointer("/Player/Gold"), Some(&json!(2500)));
        assert_eq!(v.pointer("/Player/Weapon proficiencies/Firearms"), Some(&json!(50.0)));
        assert_eq!(v.pointer("/Player/Skills/Grenade Throwing"), Some(&json!(0)));
        assert_eq!(v.pointer("/Companions").and_then(Value::as_array).map(Vec::len), Some(1));
        assert_eq!(v.pointer("/Troops").and_then(Value::as_array).map(Vec::len), Some(1), "the companion isn't listed twice");
        doc.set("/Troops/0/Troops", json!(4)).unwrap();
        doc.set("/Inventory/Item 9", json!(2)).unwrap();
        let out = doc.to_bytes().unwrap();
        let s = read(&out).unwrap();
        assert_eq!(i32_at(&out, s.stacks[2].upgradeable.unwrap()), 4);
        assert_eq!(parse(&out).unwrap().view.pointer("/Inventory/Item 9"), Some(&json!(2)));
        assert_eq!((FIRE_ITEMS[126].0, FIRE_ITEMS[604].0, FIRE_TROOPS[339]), ("Bread", "Pistol", "Prince Yuri Boryatinsky"));
        assert_eq!(FIRE_ITEMS[149], ("Saddle Horse", 110, true));
    }

    #[test]
    fn the_first_game_has_points_after_gold_and_no_item_list() {
        let raw = made_up(Game::First);
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND_FIRST);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        let v = &doc.view;
        for (path, want) in [("/Player/Gold", 2500), ("/Player/Experience", 9000), ("/Player/Level", 12), ("/Player/Skill points", 2), ("/Player/Skills/Leadership", 3)] {
            assert_eq!(v.pointer(path), Some(&json!(want)), "{path}");
        }
        assert_eq!(v.pointer("/Companions/0/Name"), Some(&json!("Borcha")));
        assert_eq!(v.pointer("/Troops/0/Troops"), Some(&json!(12)));
        assert!(v.get("Inventory").is_none() && v.pointer("/Player/Weapon proficiencies/Firearms").is_none());
        doc.set("/Player/Gold", json!(100_000)).unwrap();
        doc.set("/Player/Skills/Inventory Management", json!(10)).unwrap();
        doc.set("/Troops/0/Troops", json!(4)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), raw.len());
        assert_eq!(parse(&out).unwrap().view.pointer("/Player/Gold"), Some(&json!(100_000)));
        assert_eq!(i32_at(&out, read(&out).unwrap().stacks[2].upgradeable.unwrap()), 4);
        crate::edit_fuzz::edits_hold("sg00.sav", &raw, 20);
    }

    #[test]
    fn captured_lords_between_other_prisoners_have_no_extra_data() {
        // Troop 7 becomes a hero, so of the four stacks only the last has extra data.
        let mut raw = sample();
        let s = read(&raw).unwrap();
        let flags = s.troops[7].points - 12;
        raw[flags] |= TF_HERO as u8;
        assert!(read(&raw).is_none(), "the extra data no longer agrees with the troops");
        let at = s.stacks[2].upgradeable.unwrap() - 4;
        let end = s.stacks[2].count;
        raw.drain(at..at + 136);
        // A hero also has gold and an inventory.
        let hero = s.troops[7].points + 16 - 136;
        raw.splice(hero..hero, [vec![0; 16 + 96 * 8 + 80 + 32], vec![0]].concat());
        let s = read(&raw).unwrap();
        assert_eq!((s.stacks[2].count, s.stacks[2].upgradeable, s.stacks[3].upgradeable), (end, None, Some(at + 4)));
    }

    #[test]
    fn troops_and_items_are_counted_and_changed_in_place() {
        let raw = sample();
        let mut doc = parse(&raw).unwrap();
        let v = &doc.view;
        assert_eq!(v.pointer("/Troops/0/Name"), Some(&json!("Troop 7")), "not Native's lists: named by number");
        assert_eq!(v.pointer("/Troops/0/Troops"), Some(&json!(12)));
        assert_eq!(v.pointer("/Troops/0/Wounded"), Some(&json!(3)));
        assert_eq!(v.pointer("/Prisoners/0/Troops"), Some(&json!(2)));
        assert_eq!(v.pointer("/Inventory/Item 5"), Some(&json!(1)));
        assert_eq!(v.pointer("/Inventory/Item 9"), Some(&json!(1)));
        // No Inventory Management: 36 visible slots, two used.
        assert_eq!(v.pointer("/Free inventory slots"), Some(&json!(34)));
        assert!(doc.set("/Troops/0/Troops", json!(0)).is_err());
        assert!(doc.set("/Troops/0/Troops", json!(1000)).is_err());
        doc.set("/Troops/0/Troops", json!(4)).unwrap();
        doc.set("/Prisoners/0/Wounded", json!(1)).unwrap();
        doc.set("/Inventory/Item 9", json!(3)).unwrap();
        doc.set("/Inventory/Item 5", json!(0)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), raw.len());
        let again = parse(&out).unwrap();
        let v = &again.view;
        assert_eq!(v.pointer("/Troops/0/Troops"), Some(&json!(4)));
        assert_eq!(v.pointer("/Troops/0/Wounded"), Some(&json!(3)));
        assert_eq!(v.pointer("/Prisoners/0/Wounded"), Some(&json!(1)));
        assert_eq!(v.pointer("/Inventory/Item 9"), Some(&json!(3)));
        assert_eq!(v.pointer("/Inventory/Item 5"), None);
        assert_eq!(v.pointer("/Free inventory slots"), Some(&json!(33)));
        // What the app checks before writing: the file reads back as edited.
        assert!(crate::formats::verified(&crate::formats::Content::Tree(Box::new(again.clone())), &crate::formats::Content::Tree(Box::new(doc.clone()))));
        // The copies are exact (another module: no list to make new ones from) and fill the first free slots.
        let s = read(&out).unwrap();
        let inv = s.troops[0].gold.unwrap() + 16;
        assert_eq!(slot(&out, inv, 0), [9, 0, 0, 0, 0, 0, 0x2a, 0]);
        assert_eq!(slot(&out, inv, 1), slot(&out, inv, 3));
        // Fewer troops than could be upgraded: the upgradeable count follows.
        assert_eq!(i32_at(&out, s.stacks[2].upgradeable.unwrap()), 4);

        let mut doc = parse(&raw).unwrap();
        doc.set("/Troops/0/Wounded", json!(13)).unwrap();
        assert!(doc.to_bytes().is_err(), "more wounded than troops");
        let mut doc = parse(&raw).unwrap();
        doc.set("/Inventory/Item 9", json!(40)).unwrap();
        assert!(doc.to_bytes().is_err(), "more items than free visible slots");
    }

    #[test]
    fn native_lists_name_items_and_offer_new_ones() {
        assert_eq!(ITEMS[121].0, "Bread");
        assert_eq!(ITEMS[150], ("Charger", 165, true));
        assert!(!ITEMS[0].2 && !ITEMS[1].2 && !ITEMS[602].2 && !ITEMS[610].2);
        assert_eq!(TROOPS[0], "Player");
        assert_eq!(TROOPS[FIRST_COMPANION], COMPANIONS[0]);
        let inv = Inventory { at: 0, usable: 40, items: &ITEMS };
        let mut raw = vec![];
        for k in 0..96 {
            raw.extend_from_slice(if k == 0 { &[121, 0, 0, 0, 37, 0, 0, 0] } else { &EMPTY_SLOT });
        }
        let slots = inv.apply(&raw, &[(150, 1), (121, 2)]).unwrap();
        assert_eq!(slots[0], [121, 0, 0, 0, 37, 0, 0, 0], "the bread already there is kept");
        assert_eq!(slots[1], [150, 0, 0, 0, 165, 0, 0, 0], "a new horse has its full hit points");
        assert_eq!(slots[2], [121, 0, 0, 0, 0, 0, 0, 0], "new bread is plain and whole");
        assert!(inv.apply(&raw, &[(0, 1)]).is_err(), "the invalid item can't be added");
        let mut owned = raw.clone();
        owned[8..16].copy_from_slice(&[1, 0, 0, 0, 0, 0, 0, 3]);
        assert_eq!(inv.apply(&owned, &[(1, 2)]).unwrap()[2], [1, 0, 0, 0, 0, 0, 0, 3], "an owned item not offered new is copied");
        assert!(inv.apply(&raw, &[(150, 40)]).is_err(), "only 39 free visible slots");
    }

    #[test]
    fn a_save_that_does_not_end_where_its_records_do_is_refused() {
        let mut raw = sample();
        raw.push(0);
        assert!(looks(&raw));
        assert!(parse(&raw).is_err());
        raw.truncate(raw.len() - 9);
        assert!(parse(&raw).is_err());
        assert!(!looks(b"WRDX not a save"));
    }

    #[test]
    fn opens_on_its_screen() {
        use crate::formats::{decode_with, encode, Content, Options};
        let raw = sample();
        let opts = Options::for_path(std::path::Path::new("sg00.sav"));
        let mut d = decode_with(&raw, &opts);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
        let Content::Tree(t) = &mut d.content else { panic!("not a tree") };
        let screen = crate::game_ui::simple::detect(&t.kind_name, &t.view).map(crate::game_ui::simple::game_name);
        assert_eq!(screen, Some("Mount & Blade: Warband"));
        t.set("/Player/Charisma", json!(20)).unwrap();
        let out = encode(&d.layers, &d.content).unwrap();
        assert_eq!(parse(&out).unwrap().view.pointer("/Player/Charisma"), Some(&json!(20)));
    }

    /// Research: a real save (`WARBAND_SAMPLE`) reads back with the edits and nothing else changed.
    #[test]
    #[ignore]
    fn real_save_edit_round_trip() {
        let Ok(f) = std::env::var("WARBAND_SAMPLE") else { return };
        let raw = std::fs::read(f).unwrap();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        let before = doc.view.clone();
        let mut edits = vec![("/Player/Gold".to_string(), json!(500000)), ("/Player/Skills/Riding".into(), json!(7)), ("/Player/Weapon proficiencies/Archery".into(), json!(300))];
        if doc.view.pointer("/Troops/0").is_some() {
            edits.push(("/Troops/0/Troops".into(), json!(77)));
            edits.push(("/Troops/0/Wounded".into(), json!(0)));
        }
        if doc.view.pointer("/Free inventory slots").and_then(Value::as_i64) > Some(1) {
            let new = if doc.kind_name == KIND_FIRE { "/Inventory/Bread" } else { "/Inventory/Charger" };
            edits.push((new.into(), json!(1 + doc.view.pointer(new).and_then(Value::as_i64).unwrap())));
        }
        for (p, v) in &edits {
            doc.set(p, v.clone()).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        for (p, v) in &edits {
            assert_eq!(again.view.pointer(p).and_then(Value::as_f64), v.as_f64(), "{p}");
        }
        let changed = raw.iter().zip(&out).filter(|(a, b)| a != b).count();
        println!("{} -> {}; {changed} bytes changed", before.pointer("/Player/Gold").unwrap(), again.view.pointer("/Player/Gold").unwrap());
        assert!(changed <= 40 && out.len() == raw.len());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
        crate::edit_fuzz::edits_hold("made_up", &made_up(Game::Fire), 30);
        crate::edit_fuzz::edits_hold("made_up", &made_up(Game::Warband), 30);
    }
}
