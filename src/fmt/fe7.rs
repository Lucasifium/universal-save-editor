//! Fire Emblem: The Blazing Blade (GBA) battery saves (`.sav`, 32 KiB, starting with `AGB-FE7`):
//! three save slots whose records start at 0x3f2c (0xd8c bytes each). A slot is in use when its
//! header entry at 0x64 + 0x10 * slot holds 0x11217; the slot's check sits in that entry, at 0x70,
//! and is a 32-bit value made of the sum of the record's 16-bit words (low half) and the xor of
//! those words (high half). Units are 0x24 bytes at 0x3f74 with their numbers packed in bits.
//!
//! Fire Emblem: The Sacred Stones (`AGB-FE9`, 64 KiB) keeps the same records at 0x3fc4 (0xdc8 bytes
//! each, units from 0x4c, no Merlinus: the convoy has a byte for each item, then six
//! bits for the uses of each). Its
//! order of fields and its numbers follow the fireemblem8u project (facts only).
//!
//! Fire Emblem: The Binding Blade (`AGB-FE6`, 64 KiB) has its header entries from 0x20 and records
//! of 0xdf0 bytes from 0x3be8, with 0x28 bytes for each unit: the character's number comes first,
//! so everything up to the experience sits a few bits further on. Its order of fields and its
//! numbers follow the fireemblem6j project (facts only).
//!
//! Offsets follow the MIT-licensed save editor in RyudoSynbios/game-tools-collection (see
//! THIRD_PARTY_NOTICES.md).

use super::bytes::le32;
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::i18n::tx;
use crate::tree::{ItemFirst, TreeDoc};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Fire Emblem: The Blazing Blade save";
pub const KIND_6: &str = "Fire Emblem: The Binding Blade save";
pub const KIND_8: &str = "Fire Emblem: The Sacred Stones save";
const EMPTY: &str = "Empty";
/// The Sacred Stones' mark of a slot in use.
const USED: u32 = 0x40624;
const PLACES: usize = 100;
/// Bits an item a unit carries and its uses take.
const ITEM_BITS: usize = 14;
const USES_BITS: usize = 6;

/// Where an item and its uses are: a byte and the bits to skip.
type Spot = [(usize, u32); 2];

/// How a unit's record is laid out where the games differ. Places are counted in bits.
struct Unit {
    len: usize,
    who: (usize, u32),
    class: usize,
    level: usize,
    exp: usize,
    dead: usize,
    /// The byte the weapon experience starts at.
    weapons: usize,
}

static UNIT: Unit = Unit { len: 0x24, who: (0x14 * 8, 8), class: 0, level: 7, exp: 12, dead: 31, weapons: 0x15 };
static UNIT_6: Unit = Unit { len: 0x28, who: (0, 7), class: 7, level: 14, exp: 25, dead: 19, weapons: 0x16 };

struct Game {
    kind: &'static str,
    tag: &'static [u8],
    sizes: &'static [usize],
    /// The records of the three slots.
    /// Where the header entries of the slots start, 0x10 bytes each, with the check at the end.
    entries: usize,
    base: usize,
    len: usize,
    /// Where the units start in a record.
    units: usize,
    unit: &'static Unit,
    unit_count: usize,
    /// The items left with Merlinus or the convoy: an item and its uses in two bytes, or all the
    /// items and then all the uses, packed.
    stock: usize,
    packed_stock: bool,
    stock_name: &'static str,
    heroes: [&'static str; 3],
    /// Set while a chapter is suspended.
    suspended: fn(&[u8]) -> bool,
    tables: fn() -> &'static Tables,
}

static GAMES: [Game; 3] = [
    Game {
        kind: KIND_6,
        tag: b"AGB-FE6",
        sizes: &[0x8000, 0x10000],
        entries: 0x20,
        base: 0x3be8,
        len: 0xdf0,
        units: 0x20,
        unit: &UNIT_6,
        unit_count: 52,
        stock: 0x840,
        packed_stock: false,
        stock_name: "Convoy",
        heroes: [""; 3],
        suspended: |d| [0x56, 0x66].iter().any(|at| d[*at] != 0xff),
        tables: || {
            static T: OnceLock<Tables> = OnceLock::new();
            T.get_or_init(|| Tables::read(crate::packed_text!("fmt/data/fe6.tsv")))
        },
    },
    Game {
        kind: KIND,
        tag: b"AGB-FE7",
        sizes: &[0x8000],
        entries: 0x64,
        base: 0x3f2c,
        len: 0xd8c,
        units: 0x48,
        unit: &UNIT,
        unit_count: 52,
        stock: 0x798,
        packed_stock: false,
        stock_name: "Merlinus",
        heroes: ["Lyn", "Eliwood", "Hector"],
        suspended: |d| d[0x9a] != 0xff,
        tables: || {
            static T: OnceLock<Tables> = OnceLock::new();
            T.get_or_init(|| Tables::read(crate::packed_text!("fmt/data/fe7.tsv")))
        },
    },
    Game {
        kind: KIND_8,
        tag: b"AGB-FE9",
        sizes: &[0x8000, 0x10000],
        entries: 0x64,
        base: 0x3fc4,
        len: 0xdc8,
        units: 0x4c,
        unit: &UNIT,
        unit_count: 51,
        stock: 0x79c,
        packed_stock: true,
        stock_name: "Convoy",
        heroes: ["Eirika", "Eirika", "Ephraim"],
        suspended: |d| [3, 4].iter().any(|n| le32(d, 0x64 + n * 0x10) == USED),
        tables: || {
            static T: OnceLock<Tables> = OnceLock::new();
            T.get_or_init(|| Tables::read(crate::packed_text!("fmt/data/fe8.tsv")))
        },
    },
];
/// Empty places of the stock offered to put something in.
const SPARE: usize = 10;
const LAST_LEVEL: i64 = 20;
/// What the experience reads as at the last level.
const NO_MORE: i64 = 127;
const WEAPONS: [&str; 8] = ["Sword", "Lance", "Axe", "Bow", "Staff", "Anima", "Light", "Dark"];
/// Experience for rank S.
const RANK_S: i64 = 251;
/// Name, byte, kind, bits to skip, bits, least and most.
type Packed = (&'static str, usize, Kind, u32, u32, i64, i64);
const STATS: [Packed; 7] = [
    ("Max HP", 5, Kind::U16, 4, 6, 1, 60),
    ("Strength / Magic", 6, Kind::U8, 2, 5, 0, 30),
    ("Skill", 6, Kind::U16, 7, 5, 0, 30),
    ("Speed", 7, Kind::U16, 4, 5, 0, 30),
    ("Luck", 9, Kind::U8, 3, 5, 0, 30),
    ("Defense", 8, Kind::U8, 1, 5, 0, 30),
    ("Resistance", 8, Kind::U16, 6, 5, 0, 30),
];
const NAMES: [&str; 70] = ["Eliwood", "Hector", "Lyn", "Raven", "Geitz", "Guy", "Karel", "Dorcas", "Bartre", "Citizen", "Oswin", "Fargus", "Wil", "Rebecca", "Louise", "Lucius", "Serra", "Renaud", "Erk", "Nino", "Pent", "Canas", "Kent", "Sain", "Lowen", "Marcus", "Priscilla", "Rath", "Florina", "Fiora", "Farina", "Heath", "Vaida", "Hawkeye", "Matthew", "Jaffar", "Ninian", "Nils", "Athos", "Merlinus", "Nils", "Uther", "Vaida", "Wallace", "Lyn", "Wil", "Kent", "Sain", "Florina", "Rath", "Dart", "Isadora", "Eleanora", "Legault", "Karla", "Harken", "Leila", "Bramimond", "Kishuna", "Groznyi", "Wire", "Bandit", "Zagan", "Boies", "Puzon", "Bandit", "Santals", "Nergal", "Erik", "Sealen"];

struct Tables {
    /// Character numbers and names.
    names: HashMap<usize, &'static str>,
    /// The name in Lyn's and Eliwood's stories, then in Hector's.
    chapters: HashMap<usize, [&'static str; 2]>,
    classes: HashMap<usize, &'static str>,
    items: HashMap<usize, &'static str>,
    menu: Choices,
}

impl Tables {
    fn read(text: &'static str) -> Self {
        let rows = |k: &'static str| text.lines().map(|l| l.split('\t').collect::<Vec<_>>()).filter(move |c| k.contains(c[0]));
        let id = |c: &[&str]| c[1].parse::<usize>().unwrap_or(0);
        let menu = std::iter::once((EMPTY.to_string(), 0)).chain(rows("I").map(|c| (c[2].to_string(), id(&c) as u64)));
        let names: HashMap<usize, &str> = rows("N").map(|c| (id(&c), c[2])).collect();
        Tables {
            names: if names.is_empty() { NAMES.iter().enumerate().map(|(i, n)| (i + 1, *n)).collect() } else { names },
            chapters: rows("H").map(|c| (id(&c), [c[2], c[3]])).collect(),
            classes: rows("K").map(|c| (id(&c), c[2])).collect(),
            // Rows marked X are things a unit can't be given: ballistas, coins, a dragon's breath.
            items: rows("IX").map(|c| (id(&c), c[2])).collect(),
            menu: Choices::new(&menu.collect::<Vec<_>>()),
        }
    }
}

fn slot_sum(g: &Game, d: &[u8], n: usize) -> u32 {
    let (mut sum, mut xor) = (0u32, 0u16);
    for w in d[g.base + n * g.len..g.base + (n + 1) * g.len].chunks_exact(2) {
        let v = u16::from_le_bytes([w[0], w[1]]);
        sum = sum.wrapping_add(u32::from(v));
        xor ^= v;
    }
    (sum & 0xffff) | (u32::from(xor) << 16)
}

fn used(g: &Game, d: &[u8], n: usize) -> bool {
    let entry = g.entries + n * 0x10;
    le32(d, entry) == g.magic() && le32(d, entry + 0xc) == slot_sum(g, d, n)
}

impl Game {
    /// What the header entry of a slot in use starts with.
    fn magic(&self) -> u32 {
        if self.packed_stock { USED } else { 0x11217 }
    }

    fn of(d: &[u8]) -> Option<&'static Game> {
        GAMES.iter().find(|g| g.sizes.contains(&d.len()) && d.starts_with(g.tag) && (0..3).any(|n| used(g, d, n)))
    }
}

pub fn looks(d: &[u8]) -> bool {
    Game::of(d).is_some()
}

/// Where the item `i` a unit at `o` carries is. Its uses follow.
fn carried(o: usize, i: usize) -> Spot {
    let (at, shift) = packed(o + 0xb, 2 + i * ITEM_BITS);
    [(at, shift), (at + 1, shift)]
}

fn packed(at: usize, bit: usize) -> (usize, u32) {
    (at + bit / 8, (bit % 8) as u32)
}

fn bits(d: &[u8], at: usize, shift: u32, width: u32) -> i64 {
    let v = u16::from_le_bytes([d[at], d[at + 1]]);
    i64::from(v >> shift & ((1 << width) - 1))
}

fn put(d: &mut [u8], at: usize, shift: u32, width: u32, v: i64) {
    let mask = ((1u16 << width) - 1) << shift;
    let new = u16::from_le_bytes([d[at], d[at + 1]]) & !mask | (v as u16) << shift & mask;
    d[at..at + 2].copy_from_slice(&new.to_le_bytes());
}

/// An item with its uses.
fn item(b: &mut Builder, t: &'static Tables, path: &[&str], uses: &str, [(at, shift), (left_at, left_shift)]: Spot) {
    let tag = format!("{at}:{shift}:{left_at}:{left_shift}");
    let id = bits(b.d, at, shift, 8);
    let left = bits(b.d, left_at, left_shift, 6);
    let name = t.items.get(&(id as usize)).copied().unwrap_or(if id == 0 { EMPTY } else { "Unknown" });
    if t.menu.has(id as u64) {
        b.option_from(path, &t.menu, name, format!("i:{tag}"));
    } else {
        b.info(path, name);
    }
    let beside: Vec<&str> = path[..path.len() - 1].iter().copied().chain([uses]).collect();
    b.count(&beside, left, i64::from(id != 0 && left != 0), 63, format!("u:{tag}"));
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let g = GAMES.iter().find(|g| d.starts_with(g.tag)).ok_or(problem!(OtherFile, "not a Fire Emblem save"))?;
    let t = (g.tables)();
    let changes: Vec<(&str, Spot, &str)> = changes
        .iter()
        .filter_map(|(t, v)| {
            let mut p = t.split(':');
            let kind = p.next()?;
            let mut spot = || Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?));
            let item = spot()?;
            Some((kind, [item, spot().unwrap_or(item)], v.as_str()))
        })
        .collect();
    let number = |v: &str| v.parse::<i64>().map_err(|_| problem!(Whole));
    for &(kind, [(at, shift), (left_at, left_shift)], v) in &changes {
        match kind {
            "i" => {
                let id = t.menu.value(v).unwrap_or(0) as i64;
                put(d, at, shift, 8, id);
            }
            "u" => put(d, left_at, left_shift, 6, number(v)?),
            // There is no experience to gain at the last level.
            _ => {
                put(d, at, shift, 5, number(v)?);
                let exp = bits(d, left_at, left_shift, 7);
                if number(v)? == LAST_LEVEL {
                    put(d, left_at, left_shift, 7, NO_MORE);
                } else if exp == NO_MORE {
                    put(d, left_at, left_shift, 7, 0);
                }
            }
        }
    }
    for &(_, [(at, shift), (left_at, left_shift)], _) in changes.iter().filter(|c| c.0 != "l") {
        if bits(d, at, shift, 8) == 0 {
            put(d, left_at, left_shift, 6, 0);
        } else if bits(d, left_at, left_shift, 6) == 0 {
            put(d, left_at, left_shift, 6, 1);
        }
    }
    let touched: Vec<usize> = changes.iter().flat_map(|c| c.1.map(|(at, _)| at)).collect();
    fix(d, &touched);
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let g = Game::of(d).ok_or(problem!(OtherFile, "not a Fire Emblem save"))?;
    let t = (g.tables)();
    let mut b = Builder::new(d);
    for n in (0..3).filter(|&n| used(g, d, n)) {
        let s = g.base + n * g.len;
        let slot = format!("Slot {}", n + 1);
        let hero = usize::from(d[s + 0x1b]);
        if g.kind != KIND_6 {
            b.info(&["Slots", &slot, "Main character"], g.heroes.get(hero.wrapping_sub(1)).copied().unwrap_or("Unknown"));
        }
        b.info(&["Slots", &slot, "Chapter"], t.chapters.get(&usize::from(d[s + 0xe])).map_or("Unknown", |c| c[usize::from(hero == 3)]));
        b.info(&["Slots", &slot, "Difficulty"], if d[s + 0x14] >> 6 & 1 == 1 { "Hard" } else { "Normal" });
        b.ranged(&["Slots", &slot, "Funds"], s + 8, Kind::U32, 0, 999_999);
        let mut seen: Vec<&str> = vec![];
        for u in 0..g.unit_count {
            let o = s + g.units + u * g.unit.len;
            let Some(&who) = t.names.get(&g.unit.who(d, o)) else { continue };
            seen.push(who);
            let dup = seen.iter().filter(|&&x| x == who).count();
            let row = if dup > 1 { format!("{slot}: {who} ({dup})") } else { format!("{slot}: {who}") };
            unit(&mut b, g.unit, t, &row, o);
        }
        let place = |i: usize| -> Spot {
            let at = s + g.stock;
            if g.packed_stock { [(at + i, 0), packed(at + PLACES, i * USES_BITS)] } else { [(at + 2 * i, 0), (at + 2 * i + 1, 0)] }
        };
        let full = (0..PLACES).rev().find(|&i| d[place(i)[0].0] != 0).map_or(0, |i| i + 1);
        for i in 0..(full + SPARE).min(PLACES) {
            item(&mut b, t, &[g.stock_name, &format!("{slot}: {}", i + 1), "Item"], "Uses", place(i));
        }
    }
    let note = if !(g.suspended)(d) {
        tx("Close the emulator first.")
    } else {
        tx("This file has a suspended chapter, which keeps its own copy. Start the chapter again to see what you changed.")
    };
    let mut doc = b.finish_with(g.kind, Checksum::Touched(fix), Some(post)).with_note(note);
    doc.rule(Arc::new(ItemFirst { item: |p| p.strip_suffix(" uses").map(str::to_string).or_else(|| Some(format!("{}Item", p.strip_suffix("Uses")?))), empty: EMPTY }));
    Ok(doc)
}

impl Unit {
    /// The number of the character in the record at `o`.
    fn who(&self, d: &[u8], o: usize) -> usize {
        let (at, shift) = packed(o, self.who.0);
        bits(d, at, shift, self.who.1) as usize
    }
}

fn unit(b: &mut Builder, u: &Unit, t: &'static Tables, row: &str, o: usize) {
    let d = b.d;
    let get = |bit: usize, width: u32| {
        let (at, shift) = packed(o, bit);
        bits(d, at, shift, width)
    };
    b.info(&["Characters", row, "Class"], t.classes.get(&(get(u.class, 7) as usize)).copied().unwrap_or("Unknown"));
    b.info(&["Characters", row, "Status"], if get(u.dead, 1) == 1 { "Defeated" } else { "Available" });
    let (level, exp) = (get(u.level, 5), get(u.exp, 7));
    let ((at, shift), (exp_at, exp_shift)) = (packed(o, u.level), packed(o, u.exp));
    b.count(&["Characters", row, "Level"], level, 1, LAST_LEVEL.max(level), format!("l:{at}:{shift}:{exp_at}:{exp_shift}"));
    if exp != NO_MORE {
        b.bits(&["Characters", row, "Experience"], exp_at, Kind::U16, exp_shift, 7, 0, 0, 99);
    }
    for (name, at, kind, shift, width, lo, hi) in STATS {
        b.bits(&["Characters", row, name], o + at, kind, shift, width, 0, lo, hi);
    }
    for (i, weapon) in WEAPONS.iter().enumerate().filter(|(i, _)| d[o + u.weapons + i] != 0) {
        let at = o + u.weapons + i;
        b.ranged(&["Weapon experience", row, weapon], at, Kind::U8, 1, RANK_S.max(d[at].into()));
    }
    for i in 0..5 {
        item(b, t, &["Equipment", row, &format!("Item {}", i + 1)], &format!("Item {} uses", i + 1), carried(o, i));
    }
}

fn fix(d: &mut Vec<u8>, touched: &[usize]) {
    let Some(g) = GAMES.iter().find(|g| d.starts_with(g.tag)) else { return };
    for n in 0..3 {
        if touched.iter().any(|at| (g.base + n * g.len..g.base + (n + 1) * g.len).contains(at)) {
            let c = slot_sum(g, d, n);
            let at = g.entries + n * 0x10 + 0xc;
            d[at..at + 4].copy_from_slice(&c.to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static G: &Game = &GAMES[1];

    fn sample_8() -> Vec<u8> {
        let g = &GAMES[2];
        let mut d = vec![0u8; 0x10000];
        d[..8].copy_from_slice(b"AGB-FE9\0");
        d[0x64..0x68].copy_from_slice(&USED.to_le_bytes());
        d[g.base + g.units + 0x14] = 0x19;
        let c = slot_sum(g, &d, 0);
        d[0x70..0x74].copy_from_slice(&c.to_le_bytes());
        d
    }

    #[test]
    fn the_sacred_stones_convoy() {
        let d = sample_8();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_8);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Characters/Slot 1: L'Arachel/Level", 12.into()).unwrap();
        for (i, (item, uses)) in [("Elixir", 3), ("Garm", 30), ("Heal", 20)].iter().enumerate() {
            doc.set(&format!("/Convoy/Slot 1: {}/Item", i + 1), (*item).into()).unwrap();
            doc.set(&format!("/Convoy/Slot 1: {}/Uses", i + 1), (*uses).into()).unwrap();
        }
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Convoy"]["Slot 1: 2"]["Item"], "Garm");
        assert_eq!(again.view["Convoy"]["Slot 1: 3"]["Uses"], 20);
        assert_eq!(again.view["Characters"]["Slot 1: L'Arachel"]["Level"], 12);
        crate::edit_fuzz::edits_hold("sacred stones", &d, 30);
    }

    #[test]
    fn the_binding_blade() {
        let g = &GAMES[0];
        let mut d = vec![0u8; 0x8000];
        d[..8].copy_from_slice(b"AGB-FE6\0");
        d[0x30..0x34].copy_from_slice(&0x11217u32.to_le_bytes());
        (d[0x56], d[0x66]) = (0xff, 0xff);
        // Roy as a level 7 Lord in slot 2, with 30 experience.
        let o = g.base + g.len + g.units;
        d[o..o + 4].copy_from_slice(&(1u32 | 1 << 7 | 7 << 14 | 30 << 25).to_le_bytes());
        let c = slot_sum(g, &d, 1);
        d[0x3c..0x40].copy_from_slice(&c.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_6);
        assert_eq!(doc.to_bytes().unwrap(), d);
        let roy = "/Characters/Slot 2: Roy";
        assert_eq!(doc.view.pointer(&format!("{roy}/Class")).unwrap(), "Lord");
        assert_eq!(doc.view.pointer(&format!("{roy}/Experience")).unwrap(), 30);
        doc.set(&format!("{roy}/Level"), 20.into()).unwrap();
        doc.set("/Equipment/Slot 2: Roy/Item 1", "Rapier".into()).unwrap();
        doc.set("/Convoy/Slot 2: 1/Item", "Vulnerary".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let word = le32(&out, o);
        assert_eq!((word & 0x3fff, word >> 14 & 31, word >> 25), (0x81, 20, NO_MORE as u32));
        let again = parse(&out).unwrap();
        assert_eq!(again.view["Equipment"]["Slot 2: Roy"]["Item 1"], "Rapier");
        assert_eq!(again.view["Convoy"]["Slot 2: 1"]["Uses"], 1);
        crate::edit_fuzz::edits_hold("binding blade", &d, 30);
    }

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; 0x8000];
        d[..8].copy_from_slice(b"AGB-FE7\0");
        for n in [1, 2] {
            d[0x64 + n * 0x10..0x68 + n * 0x10].copy_from_slice(&0x11217u32.to_le_bytes());
        }
        // Lyn (character 2, stored as 3) at level 2 with 17 maximum HP in slot 3.
        let o = G.base + 2 * G.len + G.units;
        d[o + 0x14] = 3;
        let w = (2u16 << 7) | 2;
        d[o..o + 2].copy_from_slice(&w.to_le_bytes());
        let hp = 17u16 << 4;
        d[o + 5..o + 7].copy_from_slice(&hp.to_le_bytes());
        for n in [1, 2] {
            let c = slot_sum(G, &d, n);
            d[0x70 + n * 0x10..0x74 + n * 0x10].copy_from_slice(&c.to_le_bytes());
        }
        d
    }

    #[test]
    fn edits_units_and_funds_and_remakes_the_check() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Slots/Slot 1").is_none());
        assert_eq!(doc.view.pointer("/Characters/Slot 3: Lyn/Level").unwrap(), 2);
        assert_eq!(doc.view.pointer("/Characters/Slot 3: Lyn/Max HP").unwrap(), 17);
        assert!(doc.set("/Characters/Slot 3: Lyn/Level", 21.into()).is_err());
        doc.set("/Characters/Slot 3: Lyn/Level", 20.into()).unwrap();
        doc.set("/Characters/Slot 3: Lyn/Max HP", 40.into()).unwrap();
        doc.set("/Slots/Slot 3/Funds", 5000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let o = G.base + 2 * G.len + G.units;
        assert_eq!(u16::from_le_bytes([out[o], out[o + 1]]) >> 7 & 31, 20);
        assert_eq!(u16::from_le_bytes([out[o], out[o + 1]]) & 0x7f, 2, "the class bits stay");
        assert_eq!(le32(&out, G.base + 2 * G.len + 8), 5000);
        assert_eq!(bits(&out, o + 1, 4, 7), NO_MORE);
        assert!(used(G, &out, 2));

        let mut doc = parse(&out).unwrap();
        doc.set("/Equipment/Slot 3: Lyn/Item 2", "Mani Katti".into()).unwrap();
        doc.set("/Equipment/Slot 3: Lyn/Item 5", "Vulnerary".into()).unwrap();
        doc.set("/Equipment/Slot 3: Lyn/Item 5 uses", 3.into()).unwrap();
        doc.set("/Merlinus/Slot 3: 1/Item", "Chest key".into()).unwrap();
        let changed = doc.to_bytes().unwrap();
        let again = parse(&changed).unwrap();
        for (at, v) in [("Item 1", "Empty".into()), ("Item 2", "Mani Katti".into()), ("Item 2 uses", 1.into()), ("Item 3 uses", 0.into()), ("Item 5 uses", serde_json::Value::from(3))] {
            assert_eq!(again.view["Equipment"]["Slot 3: Lyn"][at], v, "{at}");
        }
        assert_eq!(changed[o + 0x14], 3, "the character after the items stays");
        assert_eq!(changed[G.base + 2 * G.len + G.stock..G.base + 2 * G.len + G.stock + 4], [0x68, 1, 0, 0]);
        assert_eq!(&out[..0x64 + 0x20], &d[..0x64 + 0x20]);
    }

    #[test]
    #[ignore = "needs FE7_SAVES, a folder of saves"]
    fn real_saves() {
        for f in std::fs::read_dir(std::env::var("FE7_SAVES").expect("FE7_SAVES")).unwrap().flatten() {
            let d = std::fs::read(f.path()).unwrap();
            let Ok(mut doc) = parse(&d) else { println!("no: {:?}", f.file_name()); continue };
            assert_eq!(doc.to_bytes().unwrap(), d);
            let fields: Vec<String> = doc.editable.iter().map(|(p, _)| p.to_string()).collect();
            let mut n = 0;
            for p in &fields {
                let new = match doc.view.pointer(p).unwrap().clone() {
                    serde_json::Value::String(_) => "Elixir".into(),
                    v => serde_json::Value::from(v.as_i64().unwrap() + 1),
                };
                n += usize::from(doc.set(p, new).is_ok());
            }
            let out = doc.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert!(doc.view == again.view || doc.reshaped() && doc.agrees_with(&again));
            println!("{:?}: {n} of {} edited", f.file_name(), fields.len());
            if let Ok(to) = std::env::var("FE7_OUT") {
                std::fs::write(std::path::Path::new(&to).join(f.file_name()), out).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
