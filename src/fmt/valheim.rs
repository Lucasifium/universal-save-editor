//! Valheim characters (`.fch`).
//!
//! The file is an i32 length N, N bytes of profile data, then an i32 64 and the SHA-512 of
//! those N bytes. All little-endian; text is a .NET string (7-bit length, then UTF-8).
//!
//! Profile data (versions 33–37, with player data 24–26 and inventory 101–106): version,
//! kills / deaths / crafts / builds, the worlds the character has been in (spawn points
//! and a mini-map each), name, player id, start seed, then the player data as one block:
//! health, stamina, guardian power, inventory (prefab name, stack, durability, grid
//! position, equipped, quality…), known recipes / stations / materials / biomes / texts,
//! looks, foods, and skills (id, level, progress). Gold is the stack of `Coins` items.
//!
//! Numbers are edited in place and the SHA-512 written again. Newer characters (profile 38 to
//! 47, player data up to 34) carry the statistics in a different block, extra metadata and,
//! from inventory version 108, a packed item record whose prefab is only a hash of its name;
//! the names are looked up in a table of the game's items (`data/valheim_items.tsv`: prefab, name,
//! stack size, top quality, durability, durability per quality level, kind).
//! Anything that doesn't read to the exact end of its block opens read-only instead.
//!
//! Format facts from cquaid/valheim-fch-editor (MIT) and Kakoen/valheim-save-tools and
//! bkaznowski/valheim-character-editor (facts only), and from jensbrak/Norn (GPL-3.0: the
//! version gates, the packed item record and its item-name list), checked against sample
//! characters of profile versions 36 to 46.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use serde_json::{Map, Value};
use crate::i18n::tx;
use sha2::{Digest, Sha512};

/// Skill ids (the game's `Skills.SkillType`).
pub const SKILLS: [(i32, &str); 24] = [
    (1, "Swords"),
    (2, tx("Knives")),
    (3, tx("Clubs")),
    (4, "Polearms"),
    (5, tx("Spears")),
    (6, tx("Blocking")),
    (7, "Axes"),
    (8, "Bows"),
    (9, tx("Elemental Magic")),
    (10, tx("Blood Magic")),
    (11, "Unarmed"),
    (12, tx("Pickaxes")),
    (13, tx("Wood Cutting")),
    (14, "Crossbows"),
    (100, tx("Jump")),
    (101, "Sneak"),
    (102, "Run"),
    (103, "Swim"),
    (104, "Fishing"),
    (105, "Cooking"),
    (106, "Farming"),
    (107, "Crafting"),
    (108, "Dodge"),
    (110, tx("Ride")),
];

pub fn skill_name(id: i32) -> String {
    SKILLS.iter().find(|s| s.0 == id).map_or_else(|| format!("Skill {id}"), |s| s.1.to_string())
}

/// Profile versions whose layout is read (33 to 37 and 38 to 46 checked on sample characters;
/// 47 follows the published format notes).
const PROFILE_OK: std::ops::RangeInclusive<i32> = 33..=47;
const PLAYER_OK: std::ops::RangeInclusive<i32> = 24..=34;
const INVENTORY_OK: std::ops::RangeInclusive<i32> = 101..=110;

static ITEM_TABLE: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| crate::packed_text!("fmt/data/valheim_items.tsv"));

/// One of the game's items.
pub struct Item {
    pub prefab: &'static str,
    /// The name the game shows, with the prefab name added where two items share one.
    pub name: String,
    /// Does the game have a name for it? (A few leftovers have none and aren't offered.)
    named: bool,
    pub stack: i64,
    pub quality: i64,
    /// 0 for an item that doesn't wear.
    durability: f64,
    per_level: f64,
    kind: u8,
}

/// Hair and beard styles are items too, of this kind.
const CUSTOMIZATION: u8 = 10;
const TROPHY: u8 = 13;

impl Item {
    /// The durability of an unworn one.
    pub fn full(&self, quality: i64) -> f64 {
        self.durability + self.per_level * (quality - 1).max(0) as f64
    }
    pub fn wears(&self) -> bool {
        self.durability > 0.0
    }
}

pub fn items() -> &'static [Item] {
    static ITEMS: std::sync::OnceLock<Vec<Item>> = std::sync::OnceLock::new();
    ITEMS.get_or_init(|| {
        let rows: Vec<Vec<&'static str>> = ITEM_TABLE.lines().map(|l| l.split('\t').collect::<Vec<_>>()).filter(|r| r.len() == 7).collect();
        let mut uses = std::collections::HashMap::<&str, usize>::new();
        for r in &rows {
            *uses.entry(r[1]).or_default() += 1;
        }
        let n = |s: &str| s.parse::<f64>().unwrap_or(0.0);
        rows.iter()
            .map(|r| Item {
                prefab: r[0],
                name: match r[1] {
                    "" => r[0].to_string(),
                    name if uses[name] > 1 => format!("{name} ({})", r[0]),
                    name => name.to_string(),
                },
                named: !r[1].is_empty(),
                stack: n(r[2]) as i64,
                quality: n(r[3]) as i64,
                durability: n(r[4]),
                per_level: n(r[5]),
                kind: n(r[6]) as u8,
            })
            .collect()
    })
}

pub fn item(prefab: &str) -> Option<&'static Item> {
    static M: std::sync::OnceLock<std::collections::HashMap<&'static str, usize>> = std::sync::OnceLock::new();
    M.get_or_init(|| items().iter().enumerate().map(|(i, x)| (x.prefab, i)).collect()).get(prefab).map(|&i| &items()[i])
}

/// The item shown under `name` in the lists to pick from.
pub fn item_named(name: &str) -> Option<&'static Item> {
    items().iter().find(|i| i.name == name && i.kind != CUSTOMIZATION)
}

/// The names of the items that can be put in a slot, A to Z, behind `first`.
fn addable(first: &'static [&'static str]) -> std::sync::Arc<Vec<String>> {
    let mut names: Vec<String> = items().iter().filter(|i| i.kind != CUSTOMIZATION && i.named).map(|i| i.name.clone()).collect();
    names.sort_by_key(|n| n.to_lowercase());
    std::sync::Arc::new(first.iter().map(|s| s.to_string()).chain(names).collect())
}

pub const EMPTY: &str = "(empty)";
pub const KEEP: &str = "Keep";
pub const REMOVE: &str = "Remove";
/// The inventory is eight slots wide and at least four rows high.
pub const COLUMNS: usize = 8;
const ROWS: usize = 4;
/// The most of one item a slot can be given (the largest stack size in the game's list).
const MOST: i64 = 999;

/// The powers of the Forsaken: what the character stores and the name shown.
const POWERS: [(&str, &str); 8] = [
    ("", "None"),
    ("GP_Bonemass", "Bonemass"),
    ("GP_Eikthyr", "Eikthyr"),
    ("GP_Fader", "Fader"),
    ("GP_Moder", "Moder"),
    ("GP_TheElder", "The Elder"),
    ("GP_Queen", "The Queen"),
    ("GP_Yagluth", "Yagluth"),
];

/// Hair (`Hair`) or beard (`Beard`) styles: prefab and name shown. The `_2` and `_3` versions
/// are what shows under a helmet.
fn styles(what: &str) -> Vec<(&'static str, String)> {
    let mut v: Vec<(&'static str, String)> = items().iter().filter(|i| i.kind == CUSTOMIZATION && i.prefab.starts_with(what) && !i.prefab.contains('_')).map(|i| (i.prefab, i.name.clone())).collect();
    v.sort_by_key(|x| x.1.to_lowercase());
    v
}

/// The game's string hash (`GetStableHashCode`).
fn stable_hash(s: &str) -> i32 {
    let (mut a, mut b) = (5381i32, 5381i32);
    let c: Vec<u16> = s.encode_utf16().collect();
    let mut i = 0;
    while i < c.len() && c[i] != 0 {
        a = (a << 5).wrapping_add(a) ^ i32::from(c[i]);
        if i == c.len() - 1 || c[i + 1] == 0 {
            break;
        }
        b = (b << 5).wrapping_add(b) ^ i32::from(c[i + 1]);
        i += 2;
    }
    a.wrapping_add(b.wrapping_mul(1_566_083_941))
}

/// The item name for a packed record's hash, if the game's list has it.
fn item_for_hash(h: i32) -> Option<&'static str> {
    static M: std::sync::OnceLock<std::collections::HashMap<i32, &'static str>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let mut m = std::collections::HashMap::new();
        for i in items() {
            m.entry(stable_hash(i.prefab)).or_insert(i.prefab);
        }
        m
    })
    .get(&h)
    .copied()
}

fn i32_at(d: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

pub fn looks(d: &[u8]) -> bool {
    let Some(n) = i32_at(d, 0).filter(|&n| n > 8) else { return false };
    let n = n as usize;
    d.len() == n + 4 + 4 + 64 && i32_at(d, 4 + n) == Some(64) && i32_at(d, 4).is_some_and(|v| (1..=200).contains(&v))
}

fn hash_ok(d: &[u8]) -> bool {
    let n = i32_at(d, 0).unwrap_or(0) as usize;
    d.get(4..4 + n).is_some_and(|p| Sha512::digest(p)[..] == d[8 + n..])
}

/// Writes the SHA-512 of the profile data after it.
fn rehash(out: &mut Vec<u8>) {
    let n = i32_at(out, 0).unwrap_or(0) as usize;
    if out.len() == n + 72 {
        let h = Sha512::digest(&out[4..4 + n]);
        out[8 + n..].copy_from_slice(&h);
    }
}

struct R<'a, 'b> {
    b: &'b mut Builder<'a>,
    pos: usize,
    /// End of the block being read.
    end: usize,
    at: Layout,
}

/// Where the parts that can grow or shrink are.
#[derive(Clone, Default)]
struct Layout {
    /// Where the player data's length is stored.
    len_at: usize,
    /// The four lists that can be extended: recipes, materials, trophies, biomes.
    lists: [Option<ListAt>; 4],
    /// Inventory version, where the item count is, and where the last item ends.
    inventory: (i32, usize, usize),
    items: Vec<ItemAt>,
    /// Text that can be replaced (length included): guardian power, beard, hair.
    power: (usize, usize),
    beard: (usize, usize),
    hair: (usize, usize),
    /// Skills version, where the count is, where the last skill ends, and the ids in it.
    skills: (i32, usize, usize, Vec<i32>),
}

#[derive(Clone, Default)]
struct ItemAt {
    start: usize,
    end: usize,
    slot: (i32, i32),
}

/// A list of text in the file: where its count is, where it ends, and what it holds.
#[derive(Clone, Default)]
struct ListAt {
    count_at: usize,
    end: usize,
    have: Vec<String>,
}

const RECIPES: usize = 0;
const MATERIALS: usize = 1;
const TROPHIES: usize = 2;
const BIOMES: usize = 3;

impl R<'_, '_> {
    fn take(&mut self, n: usize) -> Result<usize, String> {
        let at = self.pos;
        if at.saturating_add(n) > self.end {
            return Err("the character ends early".into());
        }
        self.pos += n;
        Ok(at)
    }
    fn i32(&mut self) -> Result<i32, String> {
        let at = self.take(4)?;
        Ok(i32_at(self.b.d, at).unwrap())
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_bits(self.i32()? as u32))
    }
    fn u16(&mut self) -> Result<u16, String> {
        let at = self.take(2)?;
        Ok(u16::from_le_bytes([self.b.d[at], self.b.d[at + 1]]))
    }
    /// A .NET 7-bit encoded whole number (as used for text lengths).
    fn varint(&mut self) -> Result<usize, String> {
        let mut n = 0usize;
        for shift in (0..35).step_by(7) {
            let b = self.u8()?;
            n |= usize::from(b & 0x7F) << shift;
            if b & 0x80 == 0 {
                return if n <= self.end - self.pos { Ok(n) } else { Err("a list in the character is too long".into()) };
            }
        }
        Err("bad number".into())
    }
    /// A list of text and number pairs.
    fn dict(&mut self) -> Result<(), String> {
        for _ in 0..self.count()? {
            self.string()?;
            self.take(4)?;
        }
        Ok(())
    }
    fn u8(&mut self) -> Result<u8, String> {
        let at = self.take(1)?;
        Ok(self.b.d[at])
    }
    fn count(&mut self) -> Result<usize, String> {
        let n = self.i32()?;
        if n < 0 || n as usize > self.end - self.pos {
            return Err("a list in the character is too long".into());
        }
        Ok(n as usize)
    }
    fn string(&mut self) -> Result<String, String> {
        let mut n = 0usize;
        for shift in (0..35).step_by(7) {
            let b = self.u8()?;
            n |= usize::from(b & 0x7F) << shift;
            if b & 0x80 == 0 {
                let at = self.take(n)?;
                return Ok(String::from_utf8_lossy(&self.b.d[at..at + n]).into_owned());
            }
        }
        Err("bad text length".into())
    }
    /// Text that can be replaced later: what it says and where it is.
    fn string_at(&mut self) -> Result<(String, (usize, usize)), String> {
        let start = self.pos;
        let s = self.string()?;
        Ok((s, (start, self.pos)))
    }
    fn strings(&mut self) -> Result<Vec<String>, String> {
        let n = self.count()?;
        (0..n).map(|_| self.string()).collect()
    }
    /// A list of text that can be extended later (see `unlock`).
    fn list(&mut self, which: usize) -> Result<usize, String> {
        let count_at = self.pos;
        let have = self.strings()?;
        let n = have.len();
        self.at.lists[which] = Some(ListAt { count_at, end: self.pos, have });
        Ok(n)
    }
    fn pairs(&mut self) -> Result<(), String> {
        for _ in 0..self.count()? {
            self.string()?;
            self.string()?;
        }
        Ok(())
    }
}

/// A character this editor doesn't know the layout of: shown read-only with a reason.
fn read_only(d: &[u8], version: i32, why: String) -> TreeDoc {
    let mut b = Builder::new(d);
    b.info(&["Character", "Profile version"], version);
    b.info(&["Character", "Checksum"], if hash_ok(d) { "SHA-512 matches" } else { "SHA-512 doesn't match" });
    b.info(&["Character", "Read-only"], why.clone());
    b.finish("Valheim character", Checksum::None).with_note(why)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Valheim character".into());
    }
    let n = i32_at(d, 0).unwrap() as usize;
    let version = i32_at(d, 4).unwrap();
    if !PROFILE_OK.contains(&version) {
        let why = if version > *PROFILE_OK.end() {
            crate::i18n::trf(
                "This character was saved by a newer Valheim (profile version {0}). Only versions 33 to 47 are known, \
                 so it's shown read-only rather than risk a guessed layout.",
                &[&version],
            )
        } else {
            crate::i18n::trf("This character is from an old Valheim (profile version {0}); only versions 33 to 47 are supported, so it's shown read-only.", &[&version])
        };
        return Ok(read_only(d, version, why));
    }
    let mut b = Builder::new(d);
    let mut r = R { b: &mut b, pos: 8, end: 4 + n, at: Layout::default() };
    let note = match read_profile(&mut r, version) {
        Ok(note) => note,
        // A layout that doesn't read to its exact end is never edited on a guess.
        Err(e) => return Ok(read_only(d, version, crate::i18n::trf("This character's layout wasn't recognised ({0}), so it's shown read-only.", &[&e]))),
    };
    let at = r.at;
    if let Some(why) = note {
        return Ok(read_only(d, version, why));
    }
    b.info(&["Character", "Profile version"], version);
    b.info(&["Character", "Checksum"], "SHA-512, written again on save");
    offer_unlocks(&mut b, &at.lists);
    offer_slots(&mut b, &at);
    b.agree_by(agrees);
    Ok(b.finish_with("Valheim character", Checksum::Custom(rehash), Some(rebuild)))
}

/// The game's biomes, as the character stores them.
pub const BIOME_NAMES: [&str; 9] = ["Meadows", "BlackForest", "Swamp", "Mountain", "Plains", "Mistlands", "AshLands", "DeepNorth", "Ocean"];

/// The game's recipe and material keys (`data/valheim_unlocks.txt`: `R` recipes, `M` materials).
static UNLOCKS: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| crate::packed_text!("fmt/data/valheim_unlocks.txt"));

fn unlock_keys(tag: char) -> impl Iterator<Item = &'static str> {
    UNLOCKS.lines().filter_map(move |l| l.strip_prefix(tag).and_then(|k| k.strip_prefix(' ')))
}

/// Every name the game has for one of the lists.
fn all_of(which: usize) -> Vec<&'static str> {
    match which {
        RECIPES => unlock_keys('R').collect(),
        MATERIALS => unlock_keys('M').collect(),
        TROPHIES => items().iter().filter(|i| i.kind == TROPHY).map(|i| i.prefab).collect(),
        _ => BIOME_NAMES.to_vec(),
    }
}

const LIST_TITLES: [&str; 4] = ["Recipes", "Materials", "Trophies", "Biomes"];

/// "Keep / Unlock all" choices for the lists that are still missing some of the game's names, and
/// one per trophy not yet owned.
fn offer_unlocks(b: &mut Builder, lists: &[Option<ListAt>; 4]) {
    for (which, list) in lists.iter().enumerate() {
        let Some(list) = list else { continue };
        let missing: Vec<&str> = all_of(which).into_iter().filter(|k| !list.have.iter().any(|h| h == k)).collect();
        b.info(&["Unlock", LIST_TITLES[which], "Missing"], missing.len());
        if missing.is_empty() {
            continue;
        }
        b.option(&["Unlock", LIST_TITLES[which], "All"], vec!["Keep".into(), "Unlock all".into()], format!("U{which}"));
        if which == TROPHIES {
            for t in missing {
                b.option(&["Add trophies", t], vec!["Keep".into(), "Add".into()], format!("T{t}"));
            }
        }
    }
}

/// A row for every inventory slot under "New items": what to put there, how many and at which
/// quality. A slot in use can be emptied or given something else.
fn offer_slots(b: &mut Builder, at: &Layout) {
    // Mods add rows. A row beyond a byte is a damaged number, not a place to show.
    let rows = at.items.iter().filter_map(|i| u8::try_from(i.slot.1).ok()).map(|y| usize::from(y) + 1).max().unwrap_or(0).max(ROWS);
    let (free, used) = (addable(&[EMPTY]), addable(&[KEEP, REMOVE]));
    for y in 0..rows {
        for x in 0..COLUMNS {
            let slot = format!("{x},{y}");
            let taken = at.items.iter().any(|i| i.slot == (x as i32, y as i32));
            b.option_list(&["New items", &slot, "Item"], if taken { &used } else { &free }.clone(), 0, format!("I{slot}"));
            b.count(&["New items", &slot, "Stack"], 1, 1, MOST, format!("S{slot}"));
            b.count(&["New items", &slot, "Quality"], 1, 1, MOST, format!("Q{slot}"));
        }
    }
}

/// A .NET string: length, then the text.
fn text(s: &str) -> Vec<u8> {
    let mut out = vec![];
    let mut len = s.len();
    loop {
        let low = (len & 0x7F) as u8;
        len >>= 7;
        out.push(if len > 0 { low | 0x80 } else { low });
        if len == 0 {
            break;
        }
    }
    out.extend(s.as_bytes());
    out
}

/// A new, unworn item as the inventory version `iv` stores it.
fn new_record(iv: i32, item: &Item, slot: (i32, i32), stack: i64, quality: i64) -> Vec<u8> {
    let (stack, quality) = (stack.clamp(1, item.stack.max(1)), quality.clamp(1, item.quality.max(1)));
    // The game gives an item that doesn't wear a durability of 100.
    let durability = if item.wears() { item.full(quality) } else { 100.0 };
    let mut o = vec![];
    if iv >= 108 {
        o.extend(((durability * 100.0) as i32).to_le_bytes());
        // Picked up, and the parts that aren't at their default.
        let flags = 0x01 | 0x40 | if quality > 1 { 0x04 } else { 0 } | if stack > 1 { 0x08 } else { 0 };
        o.extend([slot.0 as u8, slot.1 as u8, 0, flags]);
        if quality > 1 {
            o.extend((quality as u16).to_le_bytes());
        }
        if stack > 1 {
            o.extend((stack as u16).to_le_bytes());
        }
        o.extend(stable_hash(item.prefab).to_le_bytes());
        if iv >= 109 {
            o.push(0);
        }
        return o;
    }
    o.extend(text(item.prefab));
    o.extend((stack as i32).to_le_bytes());
    o.extend((durability as f32).to_le_bytes());
    o.extend(slot.0.to_le_bytes());
    o.extend(slot.1.to_le_bytes());
    o.push(0); // equipped
    o.extend((quality as i32).to_le_bytes());
    if iv >= 102 {
        o.extend([0; 4]); // variant
    }
    if iv >= 103 {
        o.extend([0; 9]); // nobody crafted it
    }
    if iv >= 104 {
        o.extend([0; 4]); // custom data
    }
    if iv >= 105 {
        o.extend([0; 4]); // world level
    }
    if iv >= 106 {
        o.push(1); // picked up
    }
    if iv == 107 {
        o.push(0);
    }
    o
}

/// Sets the quality or the stack (`bit` 0x04 or 0x08) of a packed item that leaves it out.
fn set_left_out(record: &mut Vec<u8>, bit: u8, v: i64) {
    let Some(flags) = record.get(7).copied().filter(|f| f & bit == 0) else { return };
    // The stack comes after the quality.
    let at = if bit == 0x08 && flags & 0x04 != 0 { 10 } else { 8 };
    record[7] |= bit;
    record.splice(at..at, (v as u16).to_le_bytes());
}

/// Puts the choices with no bytes of their own into the character: names added to its lists, new,
/// changed and removed items, new skills, its looks and its power. Then fixes the lengths.
fn rebuild(out: &mut Vec<u8>, chosen: &[(std::sync::Arc<str>, String)]) -> Result<(), String> {
    let mut add: [Vec<String>; 4] = Default::default();
    let mut all = [false; 4];
    // Read the layout again from the bytes about to be changed.
    let n = i32_at(out, 0).filter(|&n| n >= 8).ok_or("not a Valheim character")? as usize;
    let version = i32_at(out, 4).unwrap_or(0);
    let snapshot = out.clone();
    let mut b = Builder::new(&snapshot);
    let mut r = R { b: &mut b, pos: 8, end: 4 + n, at: Layout::default() };
    read_profile(&mut r, version).map_err(|e| format!("The character's layout changed while saving ({e})."))?;
    let at = r.at;
    let iv = at.inventory.0;
    // What goes where: start, end, new bytes.
    let mut splices: Vec<(usize, usize, Vec<u8>)> = vec![];
    let mut slots = std::collections::BTreeMap::<&str, (&str, i64, i64)>::new();
    let mut records = std::collections::BTreeMap::<usize, Vec<u8>>::new();
    let mut skills: Vec<(i32, i64)> = vec![];
    let replace = |style: &[(&'static str, String)], name: &str| style.iter().find(|s| s.1 == name).map(|s| text(s.0));
    for (tag, name) in chosen {
        let Some(kind) = tag.chars().next() else { continue };
        let rest = &tag[kind.len_utf8()..];
        let number = || name.parse::<i64>().unwrap_or(1);
        match kind {
            'U' if name != KEEP => {
                if let Some(w) = rest.parse::<usize>().ok().filter(|&w| w < 4) {
                    all[w] = true;
                }
            }
            'T' if name != KEEP => add[TROPHIES].push(rest.to_string()),
            'I' => slots.entry(rest).or_insert(("", 1, 1)).0 = name,
            'S' => slots.entry(rest).or_insert(("", 1, 1)).1 = number(),
            'Q' => slots.entry(rest).or_insert(("", 1, 1)).2 = number(),
            // The stack or quality of a packed item that leaves it out.
            's' | 'q' => {
                let i = rest.parse::<usize>().ok().filter(|&i| i < at.items.len()).ok_or("an item is gone")?;
                let record = records.entry(i).or_insert_with(|| out[at.items[i].start..at.items[i].end].to_vec());
                set_left_out(record, if kind == 's' { 0x08 } else { 0x04 }, number());
            }
            'K' => skills.extend(rest.parse().ok().map(|id| (id, number())).filter(|k| k.1 > 0)),
            'G' => {
                let power = POWERS.iter().find(|p| p.1 == name).ok_or("pick a power from the list")?;
                splices.push((at.power.0, at.power.1, text(power.0)));
            }
            'B' => splices.push((at.beard.0, at.beard.1, replace(&styles("Beard"), name).ok_or("pick a beard from the list")?)),
            'H' => splices.push((at.hair.0, at.hair.1, replace(&styles("Hair"), name).ok_or("pick a hair style from the list")?)),
            _ => {}
        }
    }
    let mut count = at.items.len();
    let mut fresh = vec![];
    for (slot, (name, stack, quality)) in slots {
        let Some((x, y)) = slot.split_once(',').and_then(|(x, y)| Some((x.parse::<i32>().ok()?, y.parse::<i32>().ok()?))) else { continue };
        let old = at.items.iter().position(|i| i.slot == (x, y));
        if name == REMOVE {
            if let Some(i) = old {
                records.insert(i, vec![]);
                count -= 1;
            }
        } else if let Some(item) = item_named(name) {
            if !(1..=item.stack.max(1)).contains(&stack) || !(1..=item.quality.max(1)).contains(&quality) {
                return Err(format!("Inventory slot {slot}: that stack or quality doesn't fit the item picked for it."));
            }
            let record = new_record(iv, item, (x, y), stack, quality);
            match old {
                Some(i) => drop(records.insert(i, record)),
                None => {
                    fresh.extend(record);
                    count += 1;
                }
            }
        }
    }
    splices.extend(records.into_iter().map(|(i, bytes)| (at.items[i].start, at.items[i].end, bytes)));
    let (_, count_at, items_end) = at.inventory;
    if count != at.items.len() {
        let n = if iv >= 108 { (count as u16).to_le_bytes().to_vec() } else { (count as i32).to_le_bytes().to_vec() };
        splices.push((count_at, count_at + n.len(), n));
    }
    splices.push((items_end, items_end, fresh));
    let (sv, skills_at, skills_end, ref ids) = at.skills;
    skills.retain(|(id, _)| !ids.contains(id));
    if !skills.is_empty() {
        splices.push((skills_at, skills_at + 4, ((ids.len() + skills.len()) as i32).to_le_bytes().to_vec()));
        let mut bytes = vec![];
        for (id, level) in skills {
            bytes.extend(id.to_le_bytes());
            bytes.extend((level.min(100) as f32).to_le_bytes());
            if sv >= 2 {
                bytes.extend([0; 4]); // progress towards the next level
            }
        }
        splices.push((skills_end, skills_end, bytes));
    }
    for (w, list) in at.lists.iter().enumerate() {
        let Some(list) = list else { continue };
        let mut names = std::mem::take(&mut add[w]);
        if all[w] {
            names.extend(all_of(w).into_iter().map(String::from));
        }
        let mut seen: std::collections::HashSet<&str> = list.have.iter().map(String::as_str).collect();
        let new: Vec<&String> = names.iter().filter(|n| seen.insert(n.as_str())).collect();
        if new.is_empty() {
            continue;
        }
        splices.push((list.count_at, list.count_at + 4, ((list.have.len() + new.len()) as i32).to_le_bytes().to_vec()));
        splices.push((list.end, list.end, new.iter().flat_map(|n| text(n)).collect()));
    }
    // From the end backwards, so the positions still to be used stay where they were. New items
    // start where the last one ends, so they go in before that one is touched.
    splices.sort_by_key(|s| std::cmp::Reverse((s.0, s.1)));
    let before = out.len();
    for (start, end, bytes) in splices {
        out.splice(start..end, bytes);
    }
    let grown = out.len() as i64 - before as i64;
    for p in [0, at.len_at] {
        let v = i64::from(i32_at(out, p).unwrap_or(0)) + grown;
        out[p..p + 4].copy_from_slice(&(v as i32).to_le_bytes());
    }
    Ok(())
}

/// Does the character read back hold everything that was edited? Items are matched by their slot,
/// as the "(2)" after a name moves when an item is added or removed.
fn agrees(now: &Value, back: &Value) -> bool {
    let same = |a: &Value, b: &Value| a == b || matches!((a.as_f64(), b.as_f64()), (Some(a), Some(b)) if (a - b).abs() < 0.01);
    for part in ["Stats", "Vitals", "Looks", "Skills"] {
        let (Some(a), b) = (now.get(part).and_then(Value::as_object), back.get(part)) else { continue };
        if !a.iter().all(|(k, v)| b.and_then(|b| b.get(k)).is_some_and(|b| same(v, b))) {
            return false;
        }
    }
    let held = |v: &Value| -> std::collections::BTreeMap<String, (String, Value)> {
        let items = v.get("Inventory").and_then(Value::as_object);
        items.into_iter().flatten().map(|(k, i)| (i["Slot"].as_str().unwrap_or_default().to_string(), (k.split(" (").next().unwrap_or(k).to_string(), i.clone()))).collect()
    };
    let (mut want, have) = (held(now), held(back));
    for (slot, new) in now.get("New items").and_then(Value::as_object).into_iter().flatten() {
        let name = new["Item"].as_str().unwrap_or_default();
        if name == REMOVE {
            want.remove(slot);
        } else if let Some(i) = item_named(name) {
            let number = |k: &str, top: i64| Value::from(new[k].as_i64().unwrap_or(1).clamp(1, top.max(1)));
            want.insert(slot.clone(), (i.prefab.to_string(), serde_json::json!({ "Stack": number("Stack", i.stack), "Quality": number("Quality", i.quality) })));
        }
    }
    want.len() == have.len()
        && want.iter().all(|(slot, (name, item))| {
            have.get(slot).is_some_and(|(n, h)| n == name && ["Stack", "Quality", "Durability"].iter().all(|k| item.get(*k).is_none_or(|v| h.get(*k).is_some_and(|h| same(v, h)))))
        })
}

/// Reads the profile into the builder. `Ok(Some(reason))`: a part whose layout isn't known.
fn read_profile(r: &mut R, version: i32) -> Result<Option<String>, String> {
    // Statistics: four counters before 38, a float per statistic from 38, and from 46 (and 44)
    // ten difficulty slots each with its own collections.
    if version >= 46 || version == 44 {
        let stats = r.count()?;
        let slots = r.count()?;
        for slot in 0..slots {
            let at = r.take(stats.saturating_mul(4))?;
            if slot == 0 {
                for (k, idx) in [("Kills", 6usize), ("Deaths", 0), ("Crafts", 1), ("Builds", 2)] {
                    if idx < stats {
                        // Counters kept as whole floats; past 16 million a float skips numbers.
                        r.b.ranged(&["Stats", k], at + idx * 4, Kind::F32Int, 0, 16_000_000);
                    }
                }
            }
            for _ in 0..3 {
                r.dict()?; // known worlds, world keys, commands
            }
            for _ in 0..r.count()? {
                r.dict()?; // enemy stats by kind of kill
            }
            for _ in 0..5 {
                r.dict()?; // items picked up, crafted, pickables, foods eaten, pieces placed
            }
        }
    } else if version >= 38 {
        let stats = r.count()?;
        let at = r.take(stats.saturating_mul(4))?;
        for (k, idx) in [("Kills", 6usize), ("Deaths", 0), ("Crafts", 1), ("Builds", 2)] {
            if idx < stats {
                r.b.ranged(&["Stats", k], at + idx * 4, Kind::F32Int, 0, 2_000_000_000);
            }
        }
    } else {
        for k in ["Kills", "Deaths", "Crafts", "Builds"] {
            let at = r.take(4)?;
            r.b.ranged(&["Stats", k], at, Kind::I32, 0, i32::MAX as i64);
        }
    }
    if version >= 40 {
        r.u8()?; // first spawn
    }
    for _ in 0..r.count()? {
        r.take(8)?; // world id
        for _ in 0..2 {
            r.u8()?; // custom spawn point / logout point (flag + position)
            r.take(12)?;
        }
        if version >= 30 {
            r.u8()?; // death point
            r.take(12)?;
        }
        r.take(12)?; // home point
        if version >= 29 && r.u8()? != 0 {
            let m = r.count()?;
            r.take(m)?; // mini-map
        }
    }
    let name = r.string()?;
    r.b.info(&["Character", "Name"], name);
    r.take(8)?; // player id
    r.string()?; // start seed
    if version >= 38 {
        r.u8()?; // used cheats
        r.take(8)?; // creation date
        if version < 46 && version != 44 {
            for _ in 0..3 {
                r.dict()?; // known worlds, world keys, commands
            }
            if version >= 42 {
                for _ in 0..3 {
                    r.dict()?; // enemy, pickup and craft stats
                }
            }
        }
    }
    if r.u8()? == 0 {
        return Ok(Some(crate::i18n::tx("This character has no player data yet (never entered a world), so there's nothing to edit.").into()));
    }
    let len = r.count()?;
    r.at.len_at = r.pos - 4;
    let (start, outer_end) = (r.pos, r.end);
    r.end = start + len;
    let note = read_player(r)?;
    if note.is_none() && r.pos != r.end {
        return Err("the player data has more in it than expected".into());
    }
    r.pos = start + len;
    r.end = outer_end;
    if note.is_none() && r.pos != r.end {
        return Err("the character has more in it than expected".into());
    }
    Ok(note)
}

fn read_player(r: &mut R) -> Result<Option<String>, String> {
    let pv = r.i32()?;
    if !PLAYER_OK.contains(&pv) {
        return Ok(Some(crate::i18n::trf("Its player data has version {0}; only 24 to 34 are known, so it's shown read-only.", &[&pv])));
    }
    let max = r.f32()?;
    r.b.info(&["Vitals", "Max health"], crate::tree::f32_value(max));
    let at = r.take(4)?;
    r.b.ranged(&["Vitals", "Health"], at, Kind::F32, 0, 100_000);
    let at = r.take(4)?;
    r.b.ranged(&["Vitals", "Stamina"], at, Kind::F32, 0, 100_000);
    if pv < 28 {
        r.u8()?; // first spawn (player data versions 8 to 27)
    }
    r.f32()?; // time since death
    let (gp, at) = r.string_at()?;
    r.at.power = at;
    match POWERS.iter().position(|p| p.0 == gp) {
        Some(now) => r.b.option_at(&["Vitals", "Guardian power"], POWERS.iter().map(|p| p.1.to_string()).collect(), now, "G".into()),
        None => r.b.info(&["Vitals", "Guardian power"], gp),
    }
    r.f32()?; // guardian power cooldown

    let iv = r.i32()?;
    if !INVENTORY_OK.contains(&iv) {
        return Ok(Some(crate::i18n::trf("Its inventory has version {0}; only 101 to 110 are known, so it's shown read-only.", &[&iv])));
    }
    let mut keys = Map::new();
    let count_at = r.pos;
    let items = if iv >= 108 { r.u16()? as usize } else { r.count()? };
    for i in 0..items {
        let start = r.pos;
        let slot = if iv >= 108 { read_packed_item(r, iv, i, &mut keys)? } else { read_item(r, iv, &mut keys)? };
        r.at.items.push(ItemAt { start, end: r.pos, slot });
    }
    r.at.inventory = (iv, count_at, r.pos);
    let recipes = r.list(RECIPES)?;
    let stations = r.count()?;
    for _ in 0..stations {
        r.string()?;
        r.i32()?;
    }
    let materials = r.list(MATERIALS)?;
    if pv < 19 || pv >= 21 {
        r.strings()?; // tutorials shown
    }
    r.strings()?; // uniques
    let trophies = r.list(TROPHIES)?;
    // Known biomes: names from 33 (and 31), ids before.
    let biomes = if pv >= 33 || pv == 31 {
        r.list(BIOMES)?
    } else {
        let n = r.count()?;
        r.take(n.saturating_mul(4))?;
        n
    };
    r.pairs()?; // known texts
    for (k, v) in [("Known recipes", recipes), ("Known materials", materials), ("Trophies", trophies), ("Biomes found", biomes)] {
        r.b.info(&["Progress", k], v);
    }
    for (what, title, tag) in [("Beard", "Beard", "B"), ("Hair", "Hair", "H")] {
        let (now, at) = r.string_at()?;
        *(if tag == "B" { &mut r.at.beard } else { &mut r.at.hair }) = at;
        let styles = styles(what);
        match styles.iter().position(|s| s.0 == now) {
            Some(i) => r.b.option_at(&["Looks", title], styles.into_iter().map(|s| s.1).collect(), i, tag.into()),
            None => r.b.info(&["Looks", title], now),
        }
    }
    r.take(24)?; // skin and hair colour
    let at = r.take(4)?;
    r.b.named(&["Looks", "Body"], at, Kind::I32, &["Male", "Female"]);
    let mut foods = vec![];
    for _ in 0..r.count()? {
        foods.push(Value::String(r.string()?));
        r.take(if pv >= 25 { 4 } else { 8 })?;
    }
    r.b.info(&["Vitals", "Foods eaten"], Value::Array(foods));
    let sv = r.i32()?;
    let skills_at = r.pos;
    let mut ids = vec![];
    for _ in 0..r.count()? {
        let id = r.i32()?;
        ids.push(id);
        let name = skill_name(id);
        let at = r.take(4)?;
        r.b.ranged(&["Skills", &name], at, Kind::F32, 0, 100);
        if sv >= 2 {
            r.take(4)?; // progress towards the next level
        }
    }
    for (id, name) in SKILLS.iter().filter(|s| !ids.contains(&s.0)) {
        r.b.count(&["Skills", name], 0, 0, 100, format!("K{id}"));
    }
    r.at.skills = (sv, skills_at, r.pos, ids);
    if pv >= 26 {
        r.pairs()?; // custom data
        r.take(12)?; // stamina, max eitr, eitr
    }
    if pv >= 33 || pv == 31 {
        let n = r.count()?;
        r.take(n)?; // the build menu's recent and favourite pieces
    }
    if pv >= 34 {
        for _ in 0..2 {
            let n = r.count()?;
            r.take(n.saturating_mul(8))?; // drop pity counters, upgrade seeds
        }
    }
    Ok(None)
}

/// The most durability an item can be given: an unworn one at its top quality.
fn most_durability(info: Option<&Item>, now: f64) -> i64 {
    info.map_or(1_000_000, |i| i.full(i.quality).max(now).ceil() as i64).max(100)
}

/// An item before inventory version 108: the prefab name is spelled out.
fn read_item(r: &mut R, iv: i32, keys: &mut Map<String, Value>) -> Result<(i32, i32), String> {
    let name = r.string()?;
    let key = crate::tree::unique_key(keys, &name);
    keys.insert(key.clone(), Value::Null);
    let info = item(&name);
    let at = r.take(4)?;
    let now = i32_at(r.b.d, at).unwrap_or(0).into();
    r.b.ranged(&["Inventory", &key, "Stack"], at, Kind::I32, 1, info.map_or(i32::MAX.into(), |i| i.stack.max(now)));
    let at = r.take(4)?;
    let now = i32_at(r.b.d, at).map_or(0.0, |v| f64::from(f32::from_bits(v as u32)));
    r.b.ranged(&["Inventory", &key, "Durability"], at, Kind::F32, 0, most_durability(info, now));
    let (x, y) = (r.i32()?, r.i32()?);
    r.b.info(&["Inventory", &key, "Slot"], format!("{x},{y}"));
    let eq = r.u8()? != 0;
    r.b.info(&["Inventory", &key, "Equipped"], eq);
    if iv >= 101 {
        let at = r.take(4)?;
        let now = i32_at(r.b.d, at).unwrap_or(0).into();
        r.b.ranged(&["Inventory", &key, "Quality"], at, Kind::I32, 1, info.map_or(100, |i| i.quality.max(now)));
    }
    if iv >= 102 {
        r.i32()?; // variant
    }
    if iv >= 103 {
        r.take(8)?;
        let crafter = r.string()?;
        if !crafter.is_empty() {
            r.b.info(&["Inventory", &key, "Crafted by"], crafter);
        }
    }
    if iv >= 104 {
        r.pairs()?;
    }
    if iv >= 105 {
        r.i32()?; // world level
    }
    if iv >= 106 {
        r.u8()?; // picked up
    }
    if iv == 107 {
        r.u8()?; // cheated
    }
    Ok((x, y))
}

/// An item from inventory version 108: a flag byte says which of its parts are stored, and the
/// prefab is a hash of its name. Stack and quality are two-byte numbers, edited when stored.
fn read_packed_item(r: &mut R, iv: i32, index: usize, keys: &mut Map<String, Value>) -> Result<(i32, i32), String> {
    let dur_at = r.take(4)?;
    let (x, y) = (r.u8()?, r.u8()?);
    r.u8()?; // world level
    let flags = r.u8()?;
    let quality_at = if flags & 0x04 != 0 { Some(r.take(2)?) } else { None };
    let stack_at = if flags & 0x08 != 0 { Some(r.take(2)?) } else { None };
    if flags & 0x10 != 0 {
        r.take(4)?; // variant
    }
    let mut crafter = String::new();
    if flags & 0x20 != 0 {
        r.take(8)?;
        crafter = r.string()?;
    }
    let hash = if flags & 0x40 != 0 { r.i32()? } else { 0 };
    if flags & 0x80 != 0 {
        for _ in 0..r.varint()? {
            r.string()?;
            r.string()?;
        }
    }
    if iv >= 109 {
        r.u8()?; // cheated
    }
    let name = match item_for_hash(hash) {
        Some(n) => n.to_string(),
        None if hash == 0 => "Unknown item".to_string(),
        None => format!("Item {:08X}", hash as u32),
    };
    let key = crate::tree::unique_key(keys, &name);
    keys.insert(key.clone(), Value::Null);
    let info = item(&name);
    let word = |r: &R, at: usize| i64::from(u16::from_le_bytes([r.b.d[at], r.b.d[at + 1]]));
    // A single unit and the first quality level are left out of the record.
    let most = |now: i64, top: Option<i64>, unknown: i64| top.map_or(unknown, |t| t.max(now));
    let (stack, quality) = (info.map(|i| i.stack), info.map(|i| i.quality));
    match stack_at {
        Some(at) => drop(r.b.ranged(&["Inventory", &key, "Stack"], at, Kind::U16, 1, most(word(r, at), stack, u16::MAX.into()))),
        None if stack.is_some_and(|s| s > 1) => r.b.count(&["Inventory", &key, "Stack"], 1, 1, stack.unwrap_or(1), format!("s{index}")),
        None => r.b.info(&["Inventory", &key, "Stack"], 1),
    }
    let worn = f64::from(i32_at(r.b.d, dur_at).unwrap_or(0)) / 100.0;
    r.b.ranged(&["Inventory", &key, "Durability"], dur_at, Kind::CentsI32, 0, most_durability(info, worn));
    r.b.info(&["Inventory", &key, "Slot"], format!("{x},{y}"));
    r.b.info(&["Inventory", &key, "Equipped"], flags & 0x02 != 0);
    match quality_at {
        Some(at) => drop(r.b.ranged(&["Inventory", &key, "Quality"], at, Kind::U16, 1, most(word(r, at), quality, 100))),
        None if quality.is_some_and(|q| q > 1) => r.b.count(&["Inventory", &key, "Quality"], 1, 1, quality.unwrap_or(1), format!("q{index}")),
        None => r.b.info(&["Inventory", &key, "Quality"], 1),
    }
    if !crafter.is_empty() {
        r.b.info(&["Inventory", &key, "Crafted by"], crafter);
    }
    Ok((x.into(), y.into()))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn s(out: &mut Vec<u8>, t: &str) {
        out.push(t.len() as u8);
        out.extend(t.as_bytes());
    }
    fn i(out: &mut Vec<u8>, v: i32) {
        out.extend(v.to_le_bytes());
    }
    fn f(out: &mut Vec<u8>, v: f32) {
        out.extend(v.to_le_bytes());
    }

    /// A made-up profile-37 character with two items and two skills.
    pub fn synthetic(version: i32) -> Vec<u8> {
        synthetic_with(version, &[("Coins", 120, 1), ("SwordTest", 1, 3)])
    }

    /// The same character carrying `items` (prefab, stack, quality).
    pub fn synthetic_with(version: i32, items: &[(&str, i32, i32)]) -> Vec<u8> {
        let mut p = vec![];
        i(&mut p, 26); // player data version
        for v in [100.0, 75.5, 80.0] {
            f(&mut p, v);
        }
        p.push(0); // first spawn
        f(&mut p, 1.0);
        s(&mut p, "GP_Test");
        f(&mut p, 0.0);
        i(&mut p, 104);
        i(&mut p, items.len() as i32);
        for &(name, stack, q) in items {
            s(&mut p, name);
            i(&mut p, stack);
            f(&mut p, 50.0);
            i(&mut p, 1);
            i(&mut p, 0);
            p.push(0);
            i(&mut p, q);
            i(&mut p, 0);
            p.extend(0i64.to_le_bytes());
            s(&mut p, "");
            i(&mut p, 0);
        }
        i(&mut p, 1); // recipes
        s(&mut p, "Recipe_Test");
        i(&mut p, 1); // stations
        s(&mut p, "station");
        i(&mut p, 1);
        for _ in 0..4 {
            i(&mut p, 0);
        }
        i(&mut p, 1); // biomes
        i(&mut p, 1);
        i(&mut p, 0); // texts
        s(&mut p, "Beard1");
        s(&mut p, "Hair1");
        p.extend([0u8; 24]);
        i(&mut p, 0);
        i(&mut p, 1); // foods
        s(&mut p, "FoodTest");
        f(&mut p, 600.0);
        i(&mut p, 2); // skills
        i(&mut p, 2);
        for (id, lv) in [(1, 12.5f32), (102, 30.0)] {
            i(&mut p, id);
            f(&mut p, lv);
            f(&mut p, 0.25);
        }
        i(&mut p, 0); // custom data
        for v in [50.0, 0.0, 0.0] {
            f(&mut p, v);
        }

        let mut d = vec![];
        i(&mut d, version);
        for v in [1, 2, 3, 4] {
            i(&mut d, v);
        }
        i(&mut d, 1); // worlds
        d.extend(7i64.to_le_bytes());
        for _ in 0..3 {
            d.push(0);
            d.extend([0u8; 12]);
        }
        d.extend([0u8; 12]);
        d.push(1);
        i(&mut d, 3);
        d.extend([9, 9, 9]);
        s(&mut d, "Tester");
        d.extend(1i64.to_le_bytes());
        s(&mut d, "");
        d.push(1);
        i(&mut d, p.len() as i32);
        d.extend(p);

        let mut out = vec![];
        i(&mut out, d.len() as i32);
        out.extend(&d);
        i(&mut out, 64);
        out.extend(Sha512::digest(&d));
        out
    }

    #[test]
    fn reads_and_edits_a_synthetic_character() {
        let d = synthetic(37);
        assert!(looks(&d) && hash_ok(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, "Valheim character");
        let v = &doc.view;
        assert_eq!(v.pointer("/Character/Name"), Some(&Value::from("Tester")));
        assert_eq!(v.pointer("/Stats/Deaths"), Some(&Value::from(2)));
        assert_eq!(v.pointer("/Vitals/Health"), Some(&Value::from(75.5)));
        assert_eq!(v.pointer("/Inventory/Coins/Stack"), Some(&Value::from(120)));
        assert_eq!(v.pointer("/Inventory/SwordTest/Quality"), Some(&Value::from(3)));
        assert_eq!(v.pointer("/Skills/Run"), Some(&Value::from(30.0)));
        assert_eq!(v.pointer("/Progress/Known recipes"), Some(&Value::from(1)));
        assert!(doc.set("/Skills/Swords", Value::from(150.0)).is_err());
        doc.set("/Inventory/Coins/Stack", Value::from(999)).unwrap();
        doc.set("/Skills/Swords", Value::from(100.0)).unwrap();
        doc.set("/Vitals/Health", Value::from(100.0)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert!(hash_ok(&out));
        let again = parse(&out).unwrap();
        assert_eq!(again.view, doc.view);
        // Unchanged: the same bytes.
        assert_eq!(parse(&d).unwrap().to_bytes().unwrap(), d);
    }

    fn u16b(out: &mut Vec<u8>, v: u16) {
        out.extend(v.to_le_bytes());
    }

    /// A made-up profile-47 character (packed items, ten difficulty slots, player data 34).
    pub fn synthetic_packed() -> Vec<u8> {
        let mut p = vec![];
        i(&mut p, 34);
        for v in [100.0, 75.5, 80.0] {
            f(&mut p, v);
        }
        f(&mut p, 1.0); // time since death
        s(&mut p, "GP_Test");
        f(&mut p, 0.0);
        i(&mut p, 110);
        u16b(&mut p, 3);
        // Coins: stack 120, name hash.
        i(&mut p, 5000);
        p.extend([0, 0, 0, 0x08 | 0x40]);
        u16b(&mut p, 120);
        i(&mut p, stable_hash("Coins"));
        p.push(0); // cheated
        // Wood: one unit, nothing but the hash.
        i(&mut p, 0);
        p.extend([1, 0, 0, 0x40]);
        i(&mut p, stable_hash("Wood"));
        p.push(0);
        // A hash the list doesn't know, equipped, quality 3, one custom pair.
        i(&mut p, 10_050);
        p.extend([2, 0, 0, 0x02 | 0x04 | 0x40 | 0x80]);
        u16b(&mut p, 3);
        i(&mut p, 12345);
        p.push(1);
        s(&mut p, "k");
        s(&mut p, "v");
        p.push(0);
        i(&mut p, 1); // recipes
        s(&mut p, "Recipe_Test");
        i(&mut p, 1); // stations
        s(&mut p, "station");
        i(&mut p, 1);
        for _ in 0..3 {
            i(&mut p, 0); // materials, tutorials, uniques
        }
        i(&mut p, 0); // trophies
        i(&mut p, 1); // biomes (names)
        s(&mut p, "Meadows");
        i(&mut p, 0); // texts
        s(&mut p, "Beard1");
        s(&mut p, "Hair1");
        p.extend([0u8; 24]);
        i(&mut p, 0);
        i(&mut p, 1); // foods
        s(&mut p, "FoodTest");
        f(&mut p, 600.0);
        i(&mut p, 2); // skills
        i(&mut p, 1);
        i(&mut p, 1);
        f(&mut p, 12.5);
        f(&mut p, 0.25);
        i(&mut p, 0); // custom data
        for v in [50.0, 0.0, 0.0] {
            f(&mut p, v);
        }
        i(&mut p, 4); // build menu blob
        p.extend([0u8; 4]);
        i(&mut p, 1); // drop pity counters
        p.extend([0u8; 8]);
        i(&mut p, 0); // upgrade seeds

        let mut d = vec![];
        i(&mut d, 47);
        i(&mut d, 205);
        i(&mut d, 10);
        for slot in 0..10 {
            for k in 0..205 {
                f(&mut d, if slot == 0 && k == 0 { 7.0 } else { 0.0 });
            }
            for _ in 0..3 {
                i(&mut d, 0);
            }
            i(&mut d, 5);
            for _ in 0..5 {
                i(&mut d, 0);
            }
            for _ in 0..5 {
                i(&mut d, 0);
            }
        }
        d.push(1); // first spawn
        i(&mut d, 1); // worlds
        d.extend(7i64.to_le_bytes());
        for _ in 0..3 {
            d.push(0);
            d.extend([0u8; 12]);
        }
        d.extend([0u8; 12]);
        d.push(0);
        s(&mut d, "Tester");
        d.extend(1i64.to_le_bytes());
        s(&mut d, "");
        d.push(0); // used cheats
        d.extend(0i64.to_le_bytes());
        d.push(1);
        i(&mut d, p.len() as i32);
        d.extend(p);

        let mut out = vec![];
        i(&mut out, d.len() as i32);
        out.extend(&d);
        i(&mut out, 64);
        out.extend(Sha512::digest(&d));
        out
    }

    #[test]
    fn unlocks_lists_and_keeps_the_lengths_right() {
        for d in [synthetic(37), synthetic_packed()] {
            let mut doc = parse(&d).unwrap();
            let before = |doc: &TreeDoc, k: &str| doc.view.pointer(&format!("/Progress/{k}")).and_then(Value::as_i64).unwrap();
            // Nothing chosen: the same bytes.
            assert_eq!(doc.to_bytes().unwrap(), d);
            let known = before(&doc, "Known recipes");
            doc.set("/Unlock/Recipes/All", Value::from("Unlock all")).unwrap();
            // Before player data 33 the biomes are stored as numbers and are left alone.
            let named_biomes = doc.view.pointer("/Unlock/Biomes/All").is_some();
            if named_biomes {
                doc.set("/Unlock/Biomes/All", Value::from("Unlock all")).unwrap();
            }
            doc.set("/Add trophies/TrophyBoar", Value::from("Add")).unwrap();
            doc.set("/Inventory/Coins/Stack", Value::from(777)).ok();
            let out = doc.to_bytes().unwrap();
            assert!(looks(&out) && hash_ok(&out), "length and SHA-512 are written again");
            let again = parse(&out).unwrap();
            assert!(before(&again, "Known recipes") > known + 300);
            assert_eq!(before(&again, "Trophies"), before(&parse(&d).unwrap(), "Trophies") + 1);
            if named_biomes {
                assert_eq!(before(&again, "Biomes found"), BIOME_NAMES.len() as i64);
            }
            // Everything else reads the same.
            for k in ["/Character/Name", "/Vitals/Health", "/Skills/Run"] {
                assert_eq!(again.view.pointer(k), parse(&d).unwrap().view.pointer(k), "{k}");
            }
            // A second unlock changes nothing more.
            assert_eq!(again.view.pointer("/Unlock/Recipes/Missing"), Some(&Value::from(0)));
            assert!(again.view.pointer("/Unlock/Recipes/All").is_none());
        }
    }

    #[test]
    fn reads_and_edits_a_packed_character() {
        let d = synthetic_packed();
        assert!(looks(&d) && hash_ok(&d));
        let mut doc = parse(&d).unwrap();
        assert!(!doc.editable.is_empty(), "{:?}", doc.note);
        let v = &doc.view;
        assert_eq!(v.pointer("/Character/Profile version"), Some(&Value::from(47)));
        assert_eq!(v.pointer("/Stats/Deaths"), Some(&Value::from(7)));
        assert_eq!(v.pointer("/Inventory/Coins/Stack"), Some(&Value::from(120)));
        assert_eq!(v.pointer("/Inventory/Coins/Durability"), Some(&Value::from(50.0)));
        assert_eq!(v.pointer("/Inventory/Wood/Stack"), Some(&Value::from(1)));
        assert_eq!(v.pointer("/Inventory/Item 00003039/Quality"), Some(&Value::from(3)));
        assert_eq!(v.pointer("/Inventory/Item 00003039/Equipped"), Some(&Value::from(true)));
        assert_eq!(v.pointer("/Skills/Swords"), Some(&Value::from(12.5)));
        assert_eq!(v.pointer("/Progress/Biomes found"), Some(&Value::from(1)));
        // One unit isn't stored as a number, but the stack can still be raised.
        assert!(doc.set("/Inventory/Wood/Stack", Value::from(51)).is_err());
        assert!(doc.set("/Inventory/Coins/Stack", Value::from(1000)).is_err());
        doc.set("/Inventory/Coins/Stack", Value::from(999)).unwrap();
        doc.set("/Inventory/Item 00003039/Quality", Value::from(4)).unwrap();
        doc.set("/Vitals/Health", Value::from(100.0)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert!(hash_ok(&out));
        let again = parse(&out).unwrap();
        assert_eq!(again.view, doc.view);
        assert_eq!(parse(&d).unwrap().to_bytes().unwrap(), d);
    }

    #[test]
    fn adds_changes_and_removes_items() {
        for d in [synthetic(37), synthetic_packed()] {
            let mut doc = parse(&d).unwrap();
            let sword = item("SwordIron").unwrap();
            // Two synthetic items share a slot before version 108; the packed ones don't.
            let packed = doc.view.pointer("/Inventory/Wood").is_some();
            for (p, v) in [("Item", Value::from(sword.name.clone())), ("Quality", 3.into())] {
                doc.set(&format!("/New items/7,3/{p}"), v).unwrap();
            }
            doc.set("/New items/6,3/Item", Value::from("Wood")).unwrap();
            doc.set("/New items/6,3/Stack", Value::from(50)).unwrap();
            if packed {
                doc.set("/Inventory/Wood/Stack", Value::from(20)).unwrap();
                doc.set("/New items/0,0/Item", Value::from(REMOVE)).unwrap();
            }
            doc.set("/Skills/Fishing", Value::from(33)).unwrap();
            doc.set("/Looks/Hair", Value::from("Dragonslayer")).unwrap();
            doc.set("/Looks/Body", Value::from("Female")).unwrap();
            doc.set("/Unlock/Recipes/All", Value::from("Unlock all")).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(looks(&out) && hash_ok(&out));
            let back = parse(&out).unwrap();
            assert!(!back.editable.is_empty(), "{:?}", back.note);
            if packed {
                assert!(doc.agrees_with(&back));
                assert!(back.view.pointer("/Inventory/Coins").is_none());
                assert_eq!(back.view.pointer("/Inventory/Wood/Stack"), Some(&Value::from(20)));
                assert_eq!(back.view.pointer("/Inventory/Wood (2)/Stack"), Some(&Value::from(50)));
            }
            let s = &back.view["Inventory"]["SwordIron"];
            assert_eq!((&s["Stack"], &s["Quality"], &s["Slot"]), (&Value::from(1), &Value::from(3), &Value::from("7,3")));
            assert_eq!(s["Durability"].as_f64(), Some(sword.full(3)));
            assert_eq!(back.view["Skills"]["Fishing"].as_f64(), Some(33.0));
            assert_eq!(back.view["Looks"]["Hair"], "Dragonslayer");
            assert_eq!(back.view["Looks"]["Body"], "Female");
        }
    }

    #[test]
    fn item_names_to_pick_from_are_unique() {
        let names = addable(&[KEEP, REMOVE]);
        let mut n: Vec<&String> = names.iter().collect();
        n.sort();
        n.dedup();
        assert_eq!(n.len(), names.len());
        assert!(names[2..].iter().all(|n| item_named(n).is_some()));
        assert!(items().iter().all(|i| i.stack <= MOST && i.stack > 0 && i.quality > 0));
    }

    #[test]
    fn a_layout_that_does_not_read_to_its_end_opens_read_only() {
        // The note is translated as the save is read; other tests change the language.
        let _lock = crate::i18n::LANG_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut d = synthetic_packed();
        // Claim one more item than the record holds.
        let at = d.windows(2).position(|w| w == [3, 0]).unwrap();
        d[at] = 4;
        rehash(&mut d);
        let doc = parse(&d).unwrap();
        assert!(doc.editable.is_empty());
        assert!(doc.note.is_some());
    }

    #[test]
    fn the_name_hash_matches_the_game() {
        // Values taken from characters saved by the game.
        assert_eq!(item_for_hash(stable_hash("Torch")), Some("Torch"));
        assert_eq!(item_for_hash(stable_hash("ArmorRagsChest")), Some("ArmorRagsChest"));
        assert_eq!(stable_hash(""), 5381i32.wrapping_add(5381i32.wrapping_mul(1_566_083_941)));
    }

    #[test]
    fn newer_characters_open_read_only() {
        // The note is translated as the save is read; other tests change the language.
        let _lock = crate::i18n::LANG_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut d = synthetic(37);
        d[4..8].copy_from_slice(&48i32.to_le_bytes());
        rehash(&mut d);
        let doc = parse(&d).unwrap();
        assert!(doc.editable.is_empty());
        assert!(doc.note.as_deref().unwrap().contains("profile version 48"));
        assert_eq!(doc.view.pointer("/Character/Profile version"), Some(&Value::from(48)));
    }

    /// VALHEIM_SAVES = real `.fch` files separated by `|`: each opens, writes back unchanged,
    /// and an edit (coins or a stack + 1, a skill) reads back with the rest unchanged and a
    /// valid SHA-512.
    #[test]
    #[ignore]
    fn real_characters() {
        let list = std::env::var("VALHEIM_SAVES").expect("set VALHEIM_SAVES");
        for path in list.split('|').filter(|s| !s.is_empty()) {
            let raw = std::fs::read(path).unwrap();
            let dec = crate::formats::decode(&raw);
            let crate::formats::Content::Tree(t) = &dec.content else { panic!("{path}: not a tree") };
            assert_eq!(t.kind_name, "Valheim character", "{path}");
            assert!(!t.editable.is_empty(), "{path}: read-only: {:?}", t.note);
            assert_eq!(crate::formats::encode(&dec.layers, &dec.content).unwrap(), raw, "{path}: unchanged differs");
            let mut doc = (**t).clone();
            let item = doc.view.get("Inventory").and_then(Value::as_object).and_then(|m| m.keys().find(|k| k.starts_with("Coins")).or_else(|| m.keys().next()).cloned());
            if let Some(item) = &item {
                let p = format!("/Inventory/{}/Stack", crate::tree::esc(item));
                let n = doc.view.pointer(&p).and_then(Value::as_i64).unwrap();
                // A packed item stored as a single unit has no stack to change.
                if n > 1 {
                    doc.set(&p, Value::from(n - 1)).unwrap();
                }
            }
            let skill = doc.view.get("Skills").and_then(Value::as_object).and_then(|m| m.keys().next().cloned());
            if let Some(sk) = &skill {
                doc.set(&format!("/Skills/{}", crate::tree::esc(sk)), Value::from(42)).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            assert!(hash_ok(&out), "{path}: hash");
            let diff = raw.iter().zip(&out).filter(|(a, b)| a != b).count();
            let back = parse(&out).unwrap();
            assert!(doc.agrees_with(&back), "{path}: reads back differently");
            println!("{path}: {} items, {} skills, edited {item:?} and {skill:?}: {diff} bytes differ (incl. 64-byte hash)", doc.view.get("Inventory").and_then(Value::as_object).map_or(0, |m| m.len()), doc.view.get("Skills").and_then(Value::as_object).map_or(0, |m| m.len()));
            // Items added, swapped and removed, a new skill and a power: reads back as edited.
            let free: Vec<String> = doc.view["New items"].as_object().unwrap().iter().filter(|(_, v)| v["Item"] == EMPTY).map(|(k, _)| k.clone()).collect();
            let used: Vec<String> = doc.view["New items"].as_object().unwrap().iter().filter(|(_, v)| v["Item"] == KEEP).map(|(k, _)| k.clone()).collect();
            for (slot, name, stack, quality) in free.iter().take(1).map(|s| (s, super::item("SwordIron").unwrap().name.as_str(), 1, 2)).chain(used.iter().take(1).map(|s| (s, "Wood", 41, 1))).chain(used.iter().skip(1).take(1).map(|s| (s, REMOVE, 1, 1))) {
                for (k, v) in [("Item", Value::from(name)), ("Stack", stack.into()), ("Quality", quality.into())] {
                    doc.set(&format!("/New items/{slot}/{k}"), v).unwrap();
                }
            }
            doc.set("/Vitals/Guardian power", Value::from("Moder")).ok();
            for (id, name) in SKILLS {
                if doc.view["Skills"][name] == 0 && doc.choices(&format!("/Skills/{name}")).is_none() {
                    doc.set(&format!("/Skills/{name}"), Value::from(id % 50 + 1)).unwrap();
                }
            }
            let out = doc.to_bytes().unwrap();
            let back = parse(&out).unwrap();
            assert!(!back.editable.is_empty(), "{path}: {:?}", back.note);
            assert!(doc.agrees_with(&back), "{path}: new items read back differently");
            println!("  slots: added {:?}, swapped and removed {:?}", free.first(), used.iter().take(2).collect::<Vec<_>>());
            if let Ok(dir) = std::env::var("VALHEIM_OUT") {
                std::fs::write(format!("{dir}/{}", std::path::Path::new(path).file_name().unwrap().to_string_lossy()), &out).unwrap();
            }
        }
    }
}
