//! The Witcher 3 game data (after the CD Projekt LZ4 layer). Layout from the MIT-licensed
//! W3SavegameEditor (Atvaark): "SAV3", …, a name table (`NM` + `MANU` strings), a variable
//! table, and a footer ending in the variable table's offset and "SE". Offsets count from
//! the start of the original file, so the length of what came before this data is worked
//! out from where the name table must be.
//!
//! Script objects store properties as (name index, type index, size, value). The player's
//! `levelManager` (type `handle:W3LevelManager`) appears once: it holds `level` and the
//! `points` array (skill points, then experience; each {free, used}). The player's
//! `CInventoryComponent` follows in the same script stream; see `inventory`.
//!
//! Item names, stack sizes and Gwent cards come from the game's own definition tables.

use super::bytes::u16_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

fn u32_at(d: &[u8], o: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"SAV3") && d.ends_with(b"SE")
}

struct Names {
    list: Vec<String>,
    /// Where the name table starts (end of the searchable game data).
    at: usize,
    /// How far the file offsets stored in the tables are ahead of offsets in this data.
    base: usize,
    /// Just past the last name.
    end: usize,
}

impl Names {
    fn index(&self, n: &str) -> Option<u16> {
        self.list.iter().position(|x| x == n).map(|i| (i + 1) as u16)
    }
}

fn names(d: &[u8]) -> Option<Names> {
    let vt = u32_at(d, d.len() - 6)?;
    // The offsets count from the original file's start: find the shift that makes the
    // footer point at the "NM" marker.
    for base in 0..(1 << 21).min(vt) {
        let Some(sf) = (vt - base).checked_sub(10) else { break };
        let Some(nm) = u32_at(d, sf).and_then(|n| n.checked_sub(base)) else { continue };
        if d.get(nm..nm + 6) == Some(b"NMMANU") {
            let count = u32_at(d, nm + 6)?;
            if count > u16::MAX as usize {
                return None;
            }
            let mut p = nm + 14;
            let mut list = Vec::with_capacity(count.min(d.len() - p.min(d.len())));
            for _ in 0..count {
                let n = *d.get(p)? as usize;
                list.push(d.get(p + 1..p + 1 + n)?.iter().map(|&c| c as char).collect());
                p += 1 + n;
            }
            return Some(Names { list, at: nm, base, end: p });
        }
    }
    None
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    crate::fmt::find_bytes(hay, needle)
}

/// One story fact: its name and where its value is (a single entry's i16).
pub struct Fact {
    pub name: String,
    pub value_at: usize,
}

/// The story's fact table: "SBDF", a u32 count, then per fact a name (a length byte: bit 7
/// set for one byte per character, else UTF-16; bit 6 when more length bytes follow, 7
/// bits each), a u16, a u16 entry count and the entries ({i16 value, f32 time, f32 expiry
/// time}), then "EBDF". A fact's value is the sum of its entries. Only facts with one entry
/// are returned. `None` when the table doesn't read through to its end marker.
pub fn facts(d: &[u8]) -> Option<Vec<Fact>> {
    let at = find(d, b"SBDF")?;
    let n = u32_at(d, at + 4)?;
    let mut p = at + 8;
    let mut out = vec![];
    for _ in 0..n {
        let b = *d.get(p)?;
        p += 1;
        let mut len = (b & 0x3F) as usize;
        if b & 0x40 != 0 {
            let mut shift = 6;
            loop {
                let c = *d.get(p)?;
                p += 1;
                len |= ((c & 0x7F) as usize) << shift;
                shift += 7;
                if c & 0x80 == 0 || shift > 27 {
                    break;
                }
            }
        }
        let bytes = if b & 0x80 != 0 { len } else { len * 2 };
        let raw = d.get(p..p + bytes)?;
        p += bytes;
        let entries = u16::from_le_bytes(d.get(p + 2..p + 4)?.try_into().ok()?) as usize;
        p += 4;
        if b & 0x80 != 0 && entries == 1 && raw.is_ascii() {
            out.push(Fact { name: raw.iter().map(|&c| c as char).collect(), value_at: p });
        }
        p += entries * 10;
    }
    (d.get(p..p + 4)? == b"EBDF").then_some(out)
}

/// Where a quest fact is listed: its kind and area, from the quest code at the start of the
/// name (q = main, sq = side, mq = minor, mh = contracts, th = treasure hunts, cg = Gwent;
/// the first digit is the area). `None` for facts that aren't about a quest's story, such as
/// hit and kill counters, books read and music cues.
pub fn story_section(name: &str) -> Option<String> {
    const NOISE: [&str; 16] = [
        "weapon_hit", "was_killed", "_hit_by", "igni_hit", "bomb_hit", "BookReadState", "merchant_card", "_dd_start", "_eqp_", "_mus", "tut_",
        "spawn", "failsafe", "music", "cutscene", "achievement",
    ];
    if NOISE.iter().any(|x| name.contains(x)) || name.ends_with("_hit") || name.ends_with("_cs") || name.contains("_cs_") {
        return None;
    }
    let letters = name.bytes().take_while(u8::is_ascii_lowercase).count();
    let digit = name.as_bytes().get(letters).filter(|c| c.is_ascii_digit())?;
    let kind = match &name[..letters] {
        "q" => "Main quests",
        "sq" => "Side quests",
        "mq" => "Minor quests",
        "mh" => "Contracts",
        "th" => "Treasure hunts",
        "cg" => "Gwent",
        "ep" => return Some(if *digit == b'1' { "Hearts of Stone".into() } else { "Blood and Wine".into() }),
        _ => return None,
    };
    let area = match digit {
        b'0' => "White Orchard",
        b'1' => "Velen",
        b'2' => "Skellige",
        b'3' => "Novigrad",
        b'4' => "Kaer Morhen",
        b'5' => "the finale",
        b'6' => "Hearts of Stone",
        b'7' => "Blood and Wine",
        _ => return None,
    };
    Some(format!("{kind}: {area}"))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not Witcher 3 game data").into());
    }
    let nt = names(d).ok_or(problem!(Missing, "the name table wasn't found"))?;
    let ix = |n: &str| nt.index(n).ok_or_else(|| format!("no \u{201C}{n}\u{201D} in this save"));
    let int32 = ix("Int32")?;
    let pair = |a: u16, b: u16| [a.to_le_bytes(), b.to_le_bytes()].concat();
    let lm = find(&d[..nt.at], &pair(ix("levelManager")?, ix("handle:W3LevelManager")?)).ok_or(problem!(Missing, "the player's level data wasn't found"))?;
    let lm_size = u32_at(d, lm + 4).ok_or(problem!(Damaged, "bad level data"))?;
    let lm_end = (lm + 4).saturating_add(lm_size).min(nt.at);
    let block = &d[lm..lm_end];
    let mut b = Builder::new(d);
    // level (Int32): name, type, size 8, value.
    let level = pair(ix("level")?, int32);
    if let Some(o) = find(block, &[&level[..], &8u32.to_le_bytes()].concat()) {
        b.ranged(&["Geralt", "Level"], lm + o + 8, Kind::I32, 1, 100);
    }
    // points: an array of {free, used} — skill points, then experience. For experience "used" is what the levels
    // reached so far took (9000 at level 10, 22500 at level 19) and "free" is what has been earned since. Fields at their
    // default (0) aren't stored, so each element is read on its own, and a name no element has used yet isn't in the table.
    let (free, used) = (nt.index("free"), nt.index("used"));
    let arr = pair(ix("points")?, ix("array:2,0,SSpendablePoints")?);
    if let Some(o) = find(block, &arr) {
        let start = lm + o;
        let end = (start + 4).saturating_add(u32_at(d, start + 4).unwrap_or(0)).min(lm_end);
        let count = u32_at(d, start + 8).unwrap_or(0);
        let mut q = start + 12;
        for (n, (label, a, c)) in [("Skill points", "Unspent", "Spent"), ("Experience", "Toward next level", "Earlier levels")].into_iter().enumerate() {
            if n >= count || q >= end {
                break;
            }
            q += 1; // each element starts with a 0 byte
            // Properties until a 0 name.
            while q + 2 <= end {
                let name = u32_at(d, q).map(|x| x as u16).unwrap_or(0);
                if name == 0 {
                    q += 2;
                    break;
                }
                let size = u32_at(d, q + 4).unwrap_or(0);
                if size < 4 {
                    q = end;
                    break;
                }
                let ty = (u32_at(d, q).unwrap_or(0) >> 16) as u16;
                if ty == int32 && size == 8 {
                    let which = if Some(name) == free { Some(a) } else if Some(name) == used { Some(c) } else { None };
                    if let Some(w) = which {
                        b.ranged(&["Geralt", label, w], q + 8, Kind::I32, 0, i32::MAX as i64);
                    }
                }
                q = (q + 4).saturating_add(size);
            }
        }
    }
    let inv = inventory(d, &nt, lm_end);
    if let Some(inv) = &inv {
        show_inventory(&mut b, d, &nt, inv);
    }
    show_gwent(&mut b, d, &nt);
    // Story facts: 0/1 ones as flags, the rest as numbers.
    let mut story = 0;
    for f in facts(&d[..nt.at]).unwrap_or_default() {
        let Some(sec) = story_section(&f.name) else { continue };
        let v = i16::from_le_bytes([d[f.value_at], d[f.value_at + 1]]);
        let added = if v == 0 || v == 1 {
            b.ranged(&["Story flags", &sec, &f.name], f.value_at, Kind::I16, 0, 1)
        } else {
            b.ranged(&["Story numbers", &sec, &f.name], f.value_at, Kind::I16, i16::MIN as i64, i16::MAX as i64)
        };
        story += usize::from(added.is_some());
    }
    let note = if story > 0 {
        crate::i18n::tx("Geralt's crowns, level, and unspent skill points and experience, and the story's facts by quest (the choices made, who lived, \
         who was helped). The experience of earlier levels is what the level Geralt has now took in all, so change it together with the level. Turning a fact off sets it to 0: \
         scenes that only check whether a fact was ever recorded still see it.")
    } else {
        crate::i18n::tx("Geralt's crowns, level, and unspent skill points and experience. The experience of earlier levels is what the \
         level Geralt has now took in all, so change it together with the level.")
    };
    Ok(b.finish_with("The Witcher 3 game data", Checksum::None, Some(grow)).with_note(note))
}

// ------------------------------------------------------------------ Items

/// One kind of item from the game's item definitions.
struct ItemKind {
    name: &'static str,
    shown: &'static str,
    group: &'static str,
    /// The most one stack holds.
    stack: u16,
    /// Can be put in the bag: from the base game ('a'), Hearts of Stone ('e') or Blood and Wine ('b').
    add: Option<char>,
}

pub const MATERIALS: &str = "Crafting materials";
pub const ALCHEMY: &str = "Alchemy ingredients";
const QUEST: &str = "Quest items";
const OTHER: &str = "Other items";

fn item_kinds() -> &'static HashMap<&'static str, ItemKind> {
    static T: OnceLock<HashMap<&'static str, ItemKind>> = OnceLock::new();
    T.get_or_init(|| {
        let mut group = OTHER;
        let mut out = HashMap::new();
        for l in crate::packed_text!("fmt/data/witcher3_items.tsv").lines() {
            if let Some(g) = l.strip_prefix('#') {
                group = g;
                continue;
            }
            let mut f = l.split('\t');
            let name = f.next().unwrap_or_default();
            let shown = f.next().filter(|s| !s.is_empty()).unwrap_or(name);
            let stack = f.next().and_then(|n| n.parse().ok()).unwrap_or(1);
            out.insert(name, ItemKind { name, shown, group, stack, add: f.next().and_then(|a| a.chars().next()) });
        }
        out
    })
}

struct Card {
    index: u32,
    deck: &'static str,
    name: &'static str,
    add: Option<char>,
}

fn cards() -> &'static Vec<Card> {
    static T: OnceLock<Vec<Card>> = OnceLock::new();
    T.get_or_init(|| {
        crate::packed_text!("fmt/data/witcher3_gwent.tsv")
            .lines()
            .filter_map(|l| {
                let mut f = l.split('\t');
                Some(Card { index: f.next()?.parse().ok()?, deck: f.next()?, name: f.next()?, add: f.next().and_then(|a| a.chars().next()) })
            })
            .collect()
    })
}

/// The names of the item groups and Gwent decks, for the translation check.
#[allow(dead_code)] // only the tests call it
pub fn group_names() -> Vec<&'static str> {
    let groups = crate::packed_text!("fmt/data/witcher3_items.tsv").lines().filter_map(|l| l.strip_prefix('#'));
    let mut out: Vec<&str> = groups.chain(cards().iter().map(|c| c.deck)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Which expansions the save was made with: their quests' names are in the name table.
fn has_content(names: &Names, from: char) -> bool {
    let prefix = match from {
        'e' => "q60",
        'b' => "q70",
        _ => return true,
    };
    names.list.iter().any(|n| n.starts_with(prefix))
}

struct Item {
    name: u16,
    flags: u16,
    qty_at: usize,
    durability_at: usize,
    worn: bool,
}

struct Inventory {
    /// Where the highest item id (u16) is, followed by the item count (u16).
    head: usize,
    last_id: u16,
    end: usize,
    items: Vec<Item>,
}

const QUEST_FLAG: u16 = 0x0800;
const HIDDEN_FLAG: u16 = 0x1000;
const EQUIPPED_FLAG: u16 = 0x0020;
const ENCHANTED_FLAGS: u16 = 0xC000;

/// The player's items: u16 name "CInventoryComponent", u16 highest id, u16 count, then per
/// item: u16 name, u16 random seed, u16 flags, a u8, five zero bytes, u8 socket count, two
/// names when enchanted, two dye names, u16 quantity, f32 durability (-1: none), u8 count of
/// {u16 name, u32 value, u8 type}, u16 id, u8 count of fitted runes ({u16 name, u16 seed,
/// u16, u8 count of names}), u8 count of ability names, the slot's name when equipped, and a
/// counted list of names when enchanted.
fn inventory(d: &[u8], names: &Names, from: usize) -> Option<Inventory> {
    let tag = names.index("CInventoryComponent")?.to_le_bytes();
    let mut at = from;
    while let Some(i) = find(&d[at..names.at], &tag) {
        let head = at + i + 2;
        if let Some(inv) = read_inventory(d, names, head) {
            return Some(inv);
        }
        at = head - 1;
    }
    None
}

fn read_inventory(d: &[u8], names: &Names, head: usize) -> Option<Inventory> {
    let known = |o: usize| u16_at(d, o).filter(|&n| n as usize <= names.list.len());
    let named = |o: usize| known(o).filter(|&n| n != 0);
    let (last_id, count) = (u16_at(d, head)?, u16_at(d, head + 2)?);
    if count == 0 || last_id < count {
        return None;
    }
    let mut p = head + 4;
    let list = |p: &mut usize| -> Option<()> {
        let n = *d.get(*p)? as usize;
        for k in 0..n {
            named(*p + 1 + 2 * k)?;
        }
        *p += 1 + 2 * n;
        Some(())
    };
    let mut items = Vec::with_capacity(count as usize);
    let mut ids = HashSet::new();
    for _ in 0..count {
        let name = named(p)?;
        let flags = u16_at(d, p + 4)?;
        if d.get(p + 7..p + 12)? != [0; 5] {
            return None;
        }
        p += 13;
        if flags & ENCHANTED_FLAGS != 0 {
            named(p)?;
            named(p + 2)?;
            p += 4;
        }
        known(p)?;
        known(p + 2)?;
        let (qty_at, durability_at) = (p + 4, p + 6);
        let durability = f32::from_le_bytes(d.get(p + 6..p + 10)?.try_into().ok()?);
        if u16_at(d, qty_at)? == 0 || !(-1.0..=1000.0).contains(&durability) {
            return None;
        }
        let mods = *d.get(p + 10)? as usize;
        p += 11;
        for _ in 0..mods {
            named(p)?;
            if *d.get(p + 6)? > 2 {
                return None;
            }
            p += 7;
        }
        let id = u16_at(d, p)?;
        if id > last_id || !ids.insert(id) {
            return None;
        }
        p += 2;
        let runes = *d.get(p)?;
        p += 1;
        for _ in 0..runes {
            named(p)?;
            p += 6;
            list(&mut p)?;
        }
        list(&mut p)?;
        let worn = flags & EQUIPPED_FLAG != 0;
        if worn {
            named(p)?;
            p += 2;
        }
        if flags & ENCHANTED_FLAGS != 0 {
            list(&mut p)?;
        }
        items.push(Item { name, flags, qty_at, durability_at, worn });
    }
    (p <= names.at).then_some(Inventory { head, last_id, end: p, items })
}

/// Ingredients first, then the other groups by name, and quest items last.
fn group_order(group: &str) -> (u8, &str) {
    let rank = match group {
        MATERIALS => 0,
        ALCHEMY => 1,
        OTHER => 3,
        QUEST => 4,
        _ => 2,
    };
    (rank, group)
}

/// `name`, or `name (2)`, `name (3)`… when it's taken.
fn unused(taken: &mut HashSet<String>, name: &str) -> String {
    let mut out = name.to_string();
    let mut n = 2;
    while !taken.insert(out.clone()) {
        out = format!("{name} ({n})");
        n += 1;
    }
    out
}

fn show_inventory(b: &mut Builder, d: &[u8], names: &Names, inv: &Inventory) {
    let kinds = item_kinds();
    let mut taken: HashMap<&str, HashSet<String>> = HashMap::new();
    let mut carried = HashSet::new();
    let mut rows: Vec<(&str, String, &Item, Option<&ItemKind>, bool)> = vec![];
    for it in &inv.items {
        let raw = names.list[it.name as usize - 1].as_str();
        carried.insert(raw);
        if it.flags & HIDDEN_FLAG != 0 && !kinds.get(raw).is_some_and(|k| k.group == "Diagrams and recipes") {
            continue;
        }
        if raw == "Crowns" {
            b.ranged(&["Geralt", "Crowns"], it.qty_at, Kind::U16, 1, u16::MAX as i64);
            continue;
        }
        // Gwent cards are listed with the collection.
        if raw.starts_with("gwint_card_") {
            continue;
        }
        let kind = kinds.get(raw);
        let gear = d[it.durability_at + 3] & 0x80 == 0;
        let group = if it.flags & QUEST_FLAG != 0 && !gear { QUEST } else { kind.map_or(OTHER, |k| k.group) };
        let mut label = kind.map_or(raw, |k| k.shown).to_string();
        if it.worn && gear {
            label += " *";
        }
        rows.push((group, label, it, kind, gear));
    }
    rows.sort_by_key(|r| (group_order(r.0), r.1.to_lowercase()));
    for (group, label, it, kind, gear) in rows {
        let label = unused(taken.entry(group).or_default(), &label);
        if gear {
            // Gear: its condition, 0 to 100.
            b.ranged(&["Gear", group, &label], it.durability_at, Kind::F32, 0, 100);
            continue;
        }
        let qty = u16_at(d, it.qty_at).unwrap_or(0) as i64;
        let path = ["Inventory", group, &label];
        match kind {
            Some(k) if group != QUEST && k.stack > 1 => {
                b.ranged(&path, it.qty_at, Kind::U16, 1, (k.stack as i64).max(qty));
            }
            _ => b.info(&path, qty),
        }
    }
    if inv.last_id > u16::MAX - 1000 || enclosing(d, names, inv.end).is_none() {
        return;
    }
    let from_expansion = ['e', 'b'].map(|c| (c, has_content(names, c)));
    let mut add: Vec<&ItemKind> = kinds
        .values()
        .filter(|k| k.add.is_some_and(|c| from_expansion.iter().all(|(e, has)| *e != c || *has)) && !carried.contains(k.name))
        .collect();
    add.sort_by_key(|k| (group_order(k.group), k.shown.to_lowercase(), k.name));
    let mut taken: HashMap<&str, HashSet<String>> = HashMap::new();
    for k in add {
        let label = unused(taken.entry(k.group).or_default(), k.shown);
        b.count(&["Add items", k.group, &label], 0, 0, k.stack as i64, format!("item:{}", k.name));
    }
}

// ------------------------------------------------------------------ Gwent

/// One of the two card lists of the Gwent manager (normal cards, leaders).
struct CardList {
    /// The list's size (a u32).
    size_at: usize,
    /// Where the first card's block starts.
    first: usize,
    /// (card, copies)
    cards: Vec<(u32, u32)>,
}

const CARD_BLOCK: usize = 24;

/// A card list: `BS` + name, `VL` "Size" + type + u32, then per card a 24-byte `BS` block
/// with two `VL` numbers, the card's index and how many copies are owned.
fn card_list(d: &[u8], names: &Names, list: &str, card: &str) -> Option<CardList> {
    let head = [b"BS", &names.index(list)?.to_le_bytes()[..], b"VL", &names.index("Size")?.to_le_bytes()].concat();
    let at = find(&d[..names.at], &head)?;
    let size_at = at + head.len() + 2;
    let first = size_at + 4;
    let n = u32_at(d, size_at)?;
    let block = [b"BS", &names.index(card)?.to_le_bytes()[..], b"VL", &names.index("cardIndex")?.to_le_bytes()].concat();
    let copies = [b"VL", &names.index("numCopies")?.to_le_bytes()[..]].concat();
    if n > 1000 {
        return None;
    }
    let mut cards = vec![];
    for k in 0..n {
        let c = d.get(first + k * CARD_BLOCK..first + (k + 1) * CARD_BLOCK)?;
        if !c.starts_with(&block) || c[14..18] != copies[..] || c[8..10] != c[18..20] {
            return None;
        }
        cards.push((u32_at(c, 10)? as u32, u32_at(c, 20)? as u32));
    }
    (!cards.is_empty()).then_some(CardList { size_at, first, cards })
}

const CARD_LISTS: [(&str, &str); 2] = [("SBCollectionCardSize", "SBCollectionCard"), ("SBLeaderCollectionCardSize", "SBLeaderCollectionCard")];

/// Leader cards have their own list and are numbered from 1001.
fn list_of(card: u32) -> usize {
    usize::from(card > 1000)
}

fn show_gwent(b: &mut Builder, d: &[u8], names: &Names) {
    let lists = CARD_LISTS.map(|(l, c)| card_list(d, names, l, c));
    if lists.iter().all(Option::is_none) {
        return;
    }
    let room = Tables::read(d, names).is_some();
    let mut owned: HashMap<u32, u32> = HashMap::new();
    for (c, n) in lists.iter().flatten().flat_map(|l| &l.cards) {
        let e = owned.entry(*c).or_default();
        *e = e.saturating_add(*n);
    }
    let from_expansion = ['e', 'b'].map(|c| (c, has_content(names, c)));
    let mut taken: HashMap<&str, HashSet<String>> = HashMap::new();
    for c in cards() {
        let have = owned.get(&c.index).copied();
        let offered = room && c.add.is_some_and(|a| from_expansion.iter().all(|(e, has)| *e != a || *has));
        if have.is_none() && !(offered && lists[list_of(c.index)].is_some()) {
            continue;
        }
        let label = unused(taken.entry(c.deck).or_default(), c.name);
        match have {
            Some(n) => b.info(&["Gwent", c.deck, &label], n),
            None => b.option(&["Gwent", c.deck, &label], vec!["Don't add".into(), "Add".into()], format!("card:{}", c.index)),
        }
    }
}

// ------------------------------------------------------------------ Adding things

/// Sizes and positions a save keeps of its own parts, for a change at `at`: the position
/// of the script stream ("SS", u32 length) around it, when the save's table lists one.
fn enclosing(d: &[u8], names: &Names, at: usize) -> Option<usize> {
    let t = Tables::read(d, names)?;
    let mut streams = t.parts.iter().filter(|&&(o, n)| o < at && at < o + n && d.get(o..o + 2) == Some(b"SS"));
    let (o, n) = *streams.next()?;
    (streams.next().is_none() && n.checked_sub(6).is_some_and(|len| u32_at(d, o + 2) == Some(len))).then_some(o)
}

/// The tables at the end of the save: "RB" root blocks ({u16 name, u32 offset}), the names,
/// "ENOD", the offsets of "NM" and "RB", "SC" with every part's {u32 offset, u32 size}, the
/// offset just after "SC" and "SE".
struct Tables {
    roots_at: usize,
    roots: usize,
    /// (offset in this data, size)
    parts: Vec<(usize, usize)>,
}

impl Tables {
    fn read(d: &[u8], names: &Names) -> Option<Self> {
        if d.get(names.end..names.end + 4) != Some(&[0; 4]) || d.get(names.end + 4..names.end + 8)? != b"ENOD" {
            return None;
        }
        let p = names.end + 8;
        let rb = u32_at(d, p + 4)?.checked_sub(names.base)?;
        let sc = u32_at(d, d.len() - 6)?.checked_sub(names.base + 2)?;
        if u32_at(d, p)? != names.at + names.base || d.get(rb..rb + 2)? != b"RB" || sc != p + 8 || d.get(sc..sc + 2)? != b"SC" {
            return None;
        }
        let roots = u32_at(d, rb + 2)?;
        let n = u32_at(d, sc + 2)?;
        let fits = |head: usize, each: usize, count: usize, end: usize| count.checked_mul(each).and_then(|b| b.checked_add(head)) == Some(end);
        if !fits(rb + 6, 6, roots, names.at) || !fits(sc + 12, 8, n, d.len()) {
            return None;
        }
        let parts = (0..n).map(|k| Some((u32_at(d, sc + 6 + 8 * k)?.checked_sub(names.base)?, u32_at(d, sc + 10 + 8 * k)?))).collect::<Option<_>>()?;
        Some(Self { roots_at: rb + 6, roots, parts })
    }
}

/// Bytes to put in at one place, and the parts they hold ({offset inside them, size}).
struct Insert {
    at: usize,
    bytes: Vec<u8>,
    parts: Vec<(usize, usize)>,
}

/// Puts the pieces into the save and keeps its tables right. A part grows when a piece
/// goes strictly inside it, and moves when it starts at or after the piece.
fn insert(d: &mut Vec<u8>, names: &Names, mut pieces: Vec<Insert>, new_names: &[String]) -> Option<()> {
    let t = Tables::read(d, names)?;
    pieces.sort_by_key(|p| p.at);
    if pieces.iter().any(|p| p.at > t.roots_at - 6) {
        return None;
    }
    let moved = |o: usize| o + pieces.iter().filter(|p| p.at <= o).map(|p| p.bytes.len()).sum::<usize>();
    let mut parts: Vec<(usize, usize)> = Vec::with_capacity(t.parts.len() + pieces.len() * 3);
    let mut waiting: Vec<&Insert> = pieces.iter().filter(|p| !p.parts.is_empty()).collect();
    for &(o, n) in &t.parts {
        let grown: usize = pieces.iter().filter(|p| o < p.at && p.at < o + n).map(|p| p.bytes.len()).sum();
        // The table is in the order the parts end: new ones go before the first part that ends later.
        while let Some(i) = waiting.iter().position(|p| o + n > p.at) {
            let p = waiting.remove(i);
            let start = p.at + pieces.iter().filter(|q| q.at < p.at).map(|q| q.bytes.len()).sum::<usize>();
            parts.extend(p.parts.iter().map(|&(a, s)| (start + a, s)));
        }
        parts.push((moved(o), n + grown));
    }
    let base = names.base;
    let le = |n: usize| (n as u32).to_le_bytes();
    let mut out = Vec::with_capacity(d.len() + 4096);
    let mut from = 0;
    for p in &pieces {
        out.extend(&d[from..p.at]);
        out.extend(&p.bytes);
        from = p.at;
    }
    let roots_start = t.roots_at - 6;
    out.extend(&d[from..roots_start]);
    let rb = out.len();
    out.extend(&d[roots_start..t.roots_at]);
    for k in 0..t.roots {
        let e = t.roots_at + 6 * k;
        out.extend(&d[e..e + 2]);
        out.extend(le(moved(u32_at(d, e + 2)?.checked_sub(base)?) + base));
    }
    let nm = out.len();
    out.extend(b"NMMANU");
    out.extend(le(names.list.len() + new_names.len()));
    out.extend(&d[names.at + 10..names.end]);
    for n in new_names {
        out.push(u8::try_from(n.len()).ok()?);
        out.extend(n.as_bytes());
    }
    out.extend(&d[names.end..names.end + 8]);
    out.extend(le(nm + base));
    out.extend(le(rb + base));
    let sc = out.len();
    out.extend(b"SC");
    out.extend(le(parts.len()));
    for (o, n) in parts {
        out.extend(le(o + base));
        out.extend(le(n));
    }
    out.extend(le(sc + 2 + base));
    out.extend(b"SE");
    *d = out;
    Some(())
}

/// Adds the chosen items and Gwent cards.
fn grow(out: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let mut items: Vec<(&ItemKind, u16)> = vec![];
    let mut new_cards: Vec<u32> = vec![];
    for (tag, v) in chosen {
        if let Some(name) = tag.strip_prefix("item:") {
            let k = item_kinds().get(name).ok_or(problem!(NotInGame))?;
            let n: u16 = v.parse().map_err(|_| problem!(Damaged, "bad item count"))?;
            if n > k.stack {
                return Err(format!("a stack of {} holds {}", k.shown, k.stack));
            }
            if n > 0 {
                items.push((k, n));
            }
        } else if let Some(c) = tag.strip_prefix("card:") {
            if v == "Add" {
                new_cards.push(c.parse().map_err(|_| problem!(Damaged, "bad card"))?);
            }
        }
    }
    if items.is_empty() && new_cards.is_empty() {
        return Ok(());
    }
    let fail = || "this save's layout isn't the one the editor knows, so nothing can be added to it".to_string();
    let nt = names(out).ok_or_else(fail)?;
    let mut new_names: Vec<String> = vec![];
    let mut pieces: Vec<Insert> = vec![];
    if !items.is_empty() {
        let lm = find(&out[..nt.at], &[nt.index("levelManager").ok_or_else(fail)?.to_le_bytes(), nt.index("handle:W3LevelManager").ok_or_else(fail)?.to_le_bytes()].concat()).ok_or_else(fail)?;
        let lm_end = (lm + 4).saturating_add(u32_at(out, lm + 4).ok_or_else(fail)?);
        let inv = inventory(out, &nt, lm_end.min(nt.at)).ok_or_else(fail)?;
        let stream = enclosing(out, &nt, inv.end).ok_or_else(fail)?;
        let dyes = [nt.index("Dye Default").ok_or_else(fail)?.to_le_bytes(), nt.index("dye_default").ok_or_else(fail)?.to_le_bytes()].concat();
        let mut bytes = vec![];
        let mut id = inv.last_id;
        for (k, n) in &items {
            let name = match nt.index(k.name) {
                Some(i) => i,
                None => {
                    new_names.push(k.name.to_string());
                    u16::try_from(nt.list.len() + new_names.len()).map_err(|_| fail())?
                }
            };
            id = id.checked_add(1).ok_or_else(fail)?;
            // Any seed will do: it only varies items whose stats are rolled, and these have none.
            let seed = 1 + (id as u32 * 7919 % 32749) as u16;
            let flags: u16 = if k.group == "Runes and glyphs" { 0x07 } else { 0x0F };
            for v in [name, seed, flags] {
                bytes.extend(v.to_le_bytes());
            }
            bytes.extend([1, 0, 0, 0, 0, 0, 0]);
            bytes.extend(&dyes);
            bytes.extend(n.to_le_bytes());
            bytes.extend((-1.0f32).to_le_bytes());
            bytes.push(0);
            bytes.extend(id.to_le_bytes());
            bytes.extend([0, 0]);
        }
        let count = u16_at(out, inv.head + 2).and_then(|c| c.checked_add(items.len() as u16)).ok_or_else(fail)?;
        out[inv.head..inv.head + 2].copy_from_slice(&id.to_le_bytes());
        out[inv.head + 2..inv.head + 4].copy_from_slice(&count.to_le_bytes());
        let size = u32_at(out, stream + 2).ok_or_else(fail)? + bytes.len();
        out[stream + 2..stream + 6].copy_from_slice(&(size as u32).to_le_bytes());
        pieces.push(Insert { at: inv.end, bytes, parts: vec![] });
    }
    for (l, (list, card)) in CARD_LISTS.iter().enumerate() {
        let add: Vec<u32> = new_cards.iter().copied().filter(|&c| list_of(c) == l).collect();
        if add.is_empty() {
            continue;
        }
        let cl = card_list(out, &nt, list, card).ok_or_else(fail)?;
        let mut bytes = vec![];
        let mut parts = vec![];
        for c in &add {
            let at = bytes.len();
            let mut one = out[cl.first..cl.first + CARD_BLOCK].to_vec();
            one[10..14].copy_from_slice(&c.to_le_bytes());
            one[20..24].copy_from_slice(&1u32.to_le_bytes());
            bytes.extend(one);
            parts.extend([(at + 4, 10), (at + 14, 10), (at, CARD_BLOCK)]);
        }
        let n = (cl.cards.len() + add.len()) as u32;
        out[cl.size_at..cl.size_at + 4].copy_from_slice(&n.to_le_bytes());
        // Before the first card, which is inside the list's block and starts a part of its own.
        pieces.push(Insert { at: cl.first, bytes, parts });
    }
    // The tables were read from offsets that the edits above didn't move, except the script stream's size.
    insert(out, &nt, pieces, &new_names).ok_or_else(fail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const NAMES: [&str; 25] = [
        "Int32", "levelManager", "handle:W3LevelManager", "level", "points", "array:2,0,SSpendablePoints", "free", "used", "CInventoryComponent",
        "Crowns", "Dye Default", "dye_default", "Coal", "Long Steel Sword", "steel", "damage", "SBCollectionCardSize", "Size", "SBCollectionCard", "cardIndex",
        "numCopies", "CR4GwintManager", "saveInfo", "gwint_card_nekker", "q001_intro",
    ];

    fn n(name: &str) -> [u8; 2] {
        (NAMES.iter().position(|x| *x == name).unwrap() as u16 + 1).to_le_bytes()
    }

    /// An item with no dye of its own: name, flags, count, condition, id, slot when equipped.
    fn item(name: &str, flags: u16, qty: u16, condition: f32, id: u16) -> Vec<u8> {
        let mut o = [&n(name)[..], &[7, 0], &flags.to_le_bytes(), &[1, 0, 0, 0, 0, 0, 0], &n("Dye Default"), &n("dye_default"), &qty.to_le_bytes(), &condition.to_le_bytes()].concat();
        let has_stat = condition >= 0.0;
        o.push(has_stat as u8);
        if has_stat {
            o.extend([&n("damage")[..], &50.0f32.to_le_bytes(), &[0]].concat());
        }
        o.extend(id.to_le_bytes());
        o.extend([0, 0]);
        if flags & EQUIPPED_FLAG != 0 {
            o.extend(n("steel"));
        }
        o
    }

    /// A small save with one Gwent card and three items. `base`: what came before the data.
    fn sample(base: usize) -> Vec<u8> {
        let le = |v: usize| (v as u32).to_le_bytes();
        let mut d = b"SAV3\0\0\0\0\0\0\0\0".to_vec();
        let mut parts = vec![];
        let vl = |name: &str, v: usize| [&b"VL"[..], &n(name), &n("Int32"), &le(v)].concat();
        // The Gwent manager, holding the card list, holding a card.
        let list = d.len();
        d.extend([&b"BS"[..], &n("CR4GwintManager"), b"BS", &n("SBCollectionCardSize"), &vl("Size", 1), b"BS", &n("SBCollectionCard"), &vl("cardIndex", 1), &vl("numCopies", 2)].concat());
        parts.extend([(list + 8, 10), (list + 22, 10), (list + 32, 10), (list + 18, 24), (list + 4, 38), (list, 42)]);
        // The player's script stream.
        let ss = d.len();
        let mut stream = [&n("levelManager")[..], &n("handle:W3LevelManager"), &le(16), &n("level"), &n("Int32"), &le(8), &le(12)].concat();
        stream.extend([&n("CInventoryComponent")[..], &40u16.to_le_bytes(), &3u16.to_le_bytes()].concat());
        stream.extend(item("Crowns", 0x0F, 500, -1.0, 3));
        stream.extend(item("Coal", 0x0F, 9, -1.0, 40));
        stream.extend(item("Long Steel Sword", 0x20, 1, 62.5, 12));
        stream.extend([0; 6]);
        d.extend([&b"SS"[..], &le(stream.len()), &stream].concat());
        parts.push((ss, stream.len() + 6));
        let rb = d.len();
        d.extend([&b"RB"[..], &le(1), &n("saveInfo"), &le(ss + base)].concat());
        let nm = d.len();
        d.extend([&b"NMMANU"[..], &le(NAMES.len()), &le(0)].concat());
        for s in NAMES {
            d.push(s.len() as u8);
            d.extend(s.as_bytes());
        }
        d.extend([&[0; 4][..], b"ENOD", &le(nm + base), &le(rb + base)].concat());
        let sc = d.len();
        d.extend([&b"SC"[..], &le(parts.len())].concat());
        for (o, s) in parts {
            d.extend([le(o + base), le(s)].concat());
        }
        d.extend([&le(sc + 2 + base)[..], b"SE"].concat());
        d
    }

    #[test]
    fn items_and_cards_read_edit_and_add() {
        let base = 3084;
        let d = sample(base);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Geralt"]["Crowns"], 500);
        assert_eq!(t.view["Inventory"][MATERIALS]["Coal"], 9);
        assert_eq!(t.view["Gear"]["Weapons"].as_object().unwrap().values().next().unwrap(), &Value::from(62.5));
        assert_eq!(t.view["Gwent"].as_object().unwrap().values().flat_map(|m| m.as_object().unwrap().values()).filter(|v| **v == 2).count(), 1);
        assert_eq!(t.to_bytes().unwrap(), d);
        assert!(t.set("/Geralt/Crowns", Value::from(65_536)).is_err());
        assert!(t.set("/Inventory/Crafting materials/Coal", Value::from(101)).is_err());
        // Changing counts keeps the size.
        t.set("/Geralt/Crowns", Value::from(65_535)).unwrap();
        t.set("/Inventory/Crafting materials/Coal", Value::from(100)).unwrap();
        assert_eq!(t.to_bytes().unwrap().len(), d.len());
        // New things: an ingredient and a rune (their names aren't in the save yet) and a card.
        assert!(t.view["Add items"][MATERIALS].get("Coal").is_none(), "already carried");
        t.set("/Add items/Crafting materials/Dimeritium ore", Value::from(30)).unwrap();
        let rune = t.view["Add items"]["Runes and glyphs"].as_object().unwrap().keys().next().unwrap().clone();
        t.set(&format!("/Add items/Runes and glyphs/{}", crate::tree::esc(&rune)), Value::from(1)).unwrap();
        let (deck, card) = t.view["Gwent"].as_object().unwrap().iter().find_map(|(g, m)| Some((g.clone(), m.as_object()?.iter().find(|(_, v)| *v == "Don't add")?.0.clone()))).unwrap();
        let card = format!("/Gwent/{}/{}", crate::tree::esc(&deck), crate::tree::esc(&card));
        t.set(&card, Value::from("Add")).unwrap();
        let out = t.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!(again.view["Inventory"][MATERIALS]["Dimeritium ore"], 30);
        assert_eq!(again.view["Inventory"]["Runes and glyphs"][&rune], 1);
        assert_eq!(again.view["Inventory"][MATERIALS]["Coal"], 100);
        assert_eq!(again.view["Geralt"]["Crowns"], 65_535);
        assert_eq!(again.view["Geralt"]["Level"], 12);
        assert_eq!(again.view.pointer(&card), Some(&Value::from(1)));
        assert_eq!(again.to_bytes().unwrap(), out);
        // Every part in the table still starts with its tag, holds whole parts and ends in order.
        let nt = names(&out).unwrap();
        assert_eq!(nt.base, base);
        let tables = Tables::read(&out, &nt).unwrap();
        assert_eq!(tables.parts.len(), 7 + 3);
        assert!(tables.parts.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0 + w[1].1));
        assert!(tables.parts.iter().all(|&(o, _)| [&b"BS"[..], b"SS", b"VL"].contains(&&out[o..o + 2])));
        assert_eq!(tables.parts.iter().map(|p| p.1).collect::<Vec<_>>()[..7], [10, 10, 10, 24, 10, 10, 24]);
        let root = u32_at(&out, tables.roots_at + 2).unwrap() - base;
        assert_eq!(&out[root..root + 2], b"SS");
        assert_eq!(u32_at(&out, root + 2).unwrap() + 6, tables.parts.last().unwrap().1);
        // A damaged table: values can still be changed, nothing is offered to add.
        let mut bad = d.clone();
        let at = names(&bad).unwrap().end + 18;
        bad[at] += 1;
        let t = parse(&bad).unwrap();
        assert!(t.view.get("Add items").is_none());
        assert!(t.view["Gwent"].as_object().unwrap().values().flat_map(|m| m.as_object().unwrap().values()).all(Value::is_number));
        assert_eq!(t.view["Geralt"]["Crowns"], 500);
    }

    /// A new character's save has no name for points already spent.
    #[test]
    fn a_name_nothing_uses_can_be_missing() {
        let mut d = sample(3084);
        let view = parse(&d).unwrap().view;
        let at = crate::fmt::find_bytes(&d, b"\x04used").unwrap();
        d[at + 1..at + 5].copy_from_slice(b"kept");
        let t = parse(&d).unwrap();
        assert_eq!(t.view, view);
        assert_eq!(t.to_bytes().unwrap(), d);
    }

    #[test]
    fn tables_are_well_formed() {
        assert!(item_kinds().values().all(|k| k.stack > 0 && !k.shown.is_empty()));
        assert!(item_kinds().values().filter(|k| k.add.is_some()).all(|k| k.name.len() < 256 && k.group != QUEST));
        assert!([MATERIALS, ALCHEMY].iter().all(|g| group_names().contains(g)));
        let ids: HashSet<u32> = cards().iter().map(|c| c.index).collect();
        assert_eq!(ids.len(), cards().len());
    }

    #[test]
    fn an_impossible_name_count_is_refused() {
        let mut d = b"NMMANU".to_vec();
        d.extend(u32::MAX.to_le_bytes());
        d.extend([0; 8]);
        let footer = d.len() as u32;
        d.extend(0u32.to_le_bytes()); // where the names start
        d.extend([0; 6]);
        d.extend((footer + 10).to_le_bytes());
        d.extend([0; 2]);
        assert!(super::names(&d).is_none());
    }

    #[test]
    fn story_fact_table_reads() {
        let mut d = b"xxSBDF".to_vec();
        d.extend(3u32.to_le_bytes());
        // An ASCII name with one entry (value 1).
        d.push(0x80 | 9);
        d.extend(b"q206_test");
        d.extend([0, 0, 1, 0, 1, 0]);
        d.extend(1.0f32.to_le_bytes());
        d.extend((-1.0f32).to_le_bytes());
        // A UTF-16 name with two entries: skipped.
        d.push(2);
        d.extend([b'a', 0, b'b', 0]);
        d.extend([0, 0, 2, 0]);
        d.extend([0u8; 20]);
        // A 70-character name (two length bytes) with no entries: skipped.
        d.extend([0x80 | 0x40 | (70 & 0x3F), 70 >> 6]);
        d.extend([b'z'; 70]);
        d.extend([0, 0, 0, 0]);
        d.extend(b"EBDF");
        let f = super::facts(&d).unwrap();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].name, "q206_test");
        assert_eq!(d[f[0].value_at], 1);
        assert_eq!(super::story_section("q206_test").as_deref(), Some("Main quests: Skellige"));
        assert_eq!(super::story_section("mq3035_radovid_dead").as_deref(), Some("Minor quests: Novigrad"));
        assert_eq!(super::story_section("q002_bandit_weapon_hit_by_GERALT"), None);
        assert_eq!(super::story_section("statistic_known_potions"), None);
        // A table that doesn't end where it should isn't used.
        d.truncate(d.len() - 1);
        assert!(super::facts(&d).is_none());
    }

    /// Research aid: SAVE_EDITOR_W3 = unpacked Witcher 3 game data.
    #[test]
    #[ignore]
    fn real_save() {
        let d = std::fs::read(std::env::var("SAVE_EDITOR_W3").unwrap()).unwrap();
        let t = std::time::Instant::now();
        let doc = super::parse(&d).unwrap();
        println!("{:?} {}", t.elapsed(), serde_json::to_string_pretty(&doc.view).unwrap());
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    /// Research aid: SAVE_EDITOR_W3_SAV = a `.sav` file. Flips a story fact through the
    /// whole file (LZ4 layer included) and reads it back.
    #[test]
    #[ignore]
    fn real_story_facts() {
        use crate::formats::{decode, encode, Content};
        let raw = std::fs::read(std::env::var("SAVE_EDITOR_W3_SAV").unwrap()).unwrap();
        let mut d = decode(&raw);
        let Content::Tree(t) = &mut d.content else { panic!("no tree") };
        let flags = t.view.get("Story flags").and_then(Value::as_object).cloned().unwrap_or_default();
        let n: usize = flags.values().map(|m| m.as_object().map_or(0, |o| o.len())).sum();
        println!("{n} story flags in {} sections", flags.len());
        for (sec, m) in &flags {
            println!("  {sec}: {}", m.as_object().map_or(0, |o| o.len()));
        }
        for k in ["mq3035_radovid_dead", "mq3035_fdb_dijkstra_dead", "q206_cerys_queen", "q208_cerys_won", "mq7023_romance_triss"] {
            let hit = flags.iter().find_map(|(s, m)| m.get(k).map(|v| (s.clone(), v.clone())));
            println!("  {k}: {hit:?}");
        }
        let p = format!("/Story flags/{}/mq3035_radovid_dead", crate::tree::esc("Minor quests: Novigrad"));
        assert_eq!(t.view.pointer(&p), Some(&Value::from(1)));
        t.set(&p, Value::from(0)).unwrap();
        let out = encode(&d.layers, &d.content).unwrap();
        let again = decode(&out);
        let Content::Tree(t2) = &again.content else { panic!("re-read failed") };
        assert_eq!(t2.view.pointer(&p), Some(&Value::from(0)));
        assert_eq!(t2.view.get("Story flags").and_then(Value::as_object).map(|m| m.len()), Some(flags.len()));
    }

    /// Research aid: SAVE_EDITOR_W3_SAV = a `.sav` file, SAVE_EDITOR_W3_OUT = where to write
    /// the save after adding items and cards and changing counts.
    #[test]
    #[ignore]
    fn real_items() {
        use crate::formats::{decode, encode, Content};
        let raw = std::fs::read(std::env::var("SAVE_EDITOR_W3_SAV").unwrap()).unwrap();
        let mut d = decode(&raw);
        let Content::Tree(t) = &mut d.content else { panic!("no tree") };
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({"g": t.view["Geralt"], "gear": t.view["Gear"], "inv": t.view["Inventory"], "gwent": t.view["Gwent"]})).unwrap());
        let add = t.view["Add items"].as_object().unwrap().clone();
        for (g, m) in &add {
            println!("add {g}: {}", m.as_object().unwrap().len());
            for k in m.as_object().unwrap().keys() {
                t.set(&format!("/Add items/{}/{}", crate::tree::esc(g), crate::tree::esc(k)), Value::from(1)).unwrap();
            }
        }
        let decks = t.view["Gwent"].as_object().unwrap().clone();
        for (g, m) in &decks {
            for (k, v) in m.as_object().unwrap() {
                if v.is_string() {
                    t.set(&format!("/Gwent/{}/{}", crate::tree::esc(g), crate::tree::esc(k)), Value::from("Add")).unwrap();
                }
            }
        }
        t.set("/Geralt/Crowns", Value::from(65535)).unwrap();
        let out = encode(&d.layers, &d.content).unwrap();
        std::fs::write(std::env::var("SAVE_EDITOR_W3_OUT").unwrap(), &out).unwrap();
        let again = decode(&out);
        let Content::Tree(t2) = &again.content else { panic!("re-read failed") };
        assert!(t2.view.get("Add items").is_none(), "{}", t2.view["Add items"]);
        assert_eq!(t2.view["Geralt"]["Crowns"], 65535);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(100), 30);
    }
}
