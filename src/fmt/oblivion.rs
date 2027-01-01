//! The Elder Scrolls IV: Oblivion saves (`.ess`).
//!
//! ```text
//! "TES4SAVEGAME" major minor exe-time(16) header-version header-size
//! header: save number, name (u8 length), level u16, place (u8 length), days f32, ticks u32,
//!         game time(16), screenshot (size, width, height, pixels)
//! plugin list, then: form-id table offset, record count, 32 bytes, globals (u16 count of
//! (id, f32)), four u16-sized blocks, 4 bytes, created forms (u32 count of 20-byte headers with
//! a body), four u16-sized blocks, then the change records
//!   id u32, kind u8, flags u32, version u8, size u16, data
//! ```
//!
//! Nothing is compressed or checksummed, so values are patched in place. The player is two
//! change records: form 7 (the `NPC_` base, kind 35) holds the attributes (8 bytes), the base
//! data (flags, base spell, fatigue, barter gold, level offset, calc min/max), the base health
//! and the 21 skills; form 0x14 (the player reference, kind 50) holds the inventory, whose
//! entries are `item index u32, count u32, extra count u32`. The gold is the item whose form is
//! 0x0000000F. The record layout of the NPC change record follows the community documentation
//! of the format (Wrye Bash, GPL-3.0).

use super::bytes::{u16_at, u32_at};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const KIND: &str = "Oblivion save";
/// The same `.ess` as Oblivion Remastered keeps it inside its `.sav` (format 0.127).
pub const KIND_REMASTERED: &str = "Oblivion Remastered save";

pub(super) const ATTRIBUTES: [&str; 8] = ["Strength", "Intelligence", "Willpower", "Agility", "Speed", "Endurance", "Personality", "Luck"];
const SKILLS: [&str; 21] = [
    "Armorer", "Athletics", "Blade", "Block", "Blunt", "Hand to Hand", "Heavy Armor", "Alchemy", "Alteration", "Conjuration", "Destruction",
    "Illusion", "Mysticism", "Restoration", "Acrobatics", "Light Armor", "Marksman", "Mercantile", "Security", "Sneak", "Speechcraft",
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"TES4SAVEGAME")
}

struct Cur<'a> {
    d: &'a [u8],
    i: usize,
}

impl Cur<'_> {
    fn u8(&mut self) -> Result<u8, String> {
        let v = *self.d.get(self.i).ok_or(problem!(CutOff))?;
        self.i += 1;
        Ok(v)
    }
    fn u16(&mut self) -> Result<u16, String> {
        let b = self.d.get(self.i..self.i + 2).ok_or(problem!(CutOff))?;
        self.i += 2;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, String> {
        let b = self.d.get(self.i..self.i + 4).ok_or(problem!(CutOff))?;
        self.i += 4;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn skip(&mut self, n: usize) -> Result<(), String> {
        self.i = self.i.checked_add(n).filter(|&e| e <= self.d.len()).ok_or(problem!(CutOff))?;
        Ok(())
    }
    fn text(&mut self) -> Result<String, String> {
        let n = self.u8()? as usize;
        let b = self.d.get(self.i..self.i + n).ok_or(problem!(CutOff))?;
        self.i += n;
        let b = &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())];
        Ok(super::bethesda_legacy_text(b))
    }
}

/// A change record's data range and flags.
struct Change {
    flags: u32,
    at: usize,
    len: usize,
}

/// Where the parts of a save the editor uses are.
struct Layout {
    name: String,
    level: u16,
    level_at: usize,
    place: String,
    plugins: Vec<String>,
    /// Items made in the game (potions, enchanted gear, spells): form id to the name they were given.
    made: HashMap<u32, String>,
    npc: Change,
    player: Option<Change>,
    /// Where the header keeps the file offset of the form id list.
    ids_offset_at: usize,
    /// The form id list: its count, then the ids.
    ids_at: usize,
    ids: Vec<u32>,
}

fn layout(d: &[u8]) -> Result<Layout, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not an Oblivion save").into());
    }
    let mut c = Cur { d, i: 30 };
    let _header_version = c.u32()?;
    let header_size = c.u32()? as usize;
    let header_end = 38usize.checked_add(header_size).ok_or(problem!(Damaged, "bad header"))?;
    c.u32()?; // save number
    let name = c.text()?;
    let level_at = c.i;
    let level = c.u16()?;
    let place = c.text()?;
    c.i = header_end;
    let plugins = c.u8()? as usize;
    let mut plugin_names = Vec::with_capacity(plugins);
    for _ in 0..plugins {
        let n = c.u8()? as usize;
        let b = d.get(c.i..c.i + n).ok_or(problem!(CutOff))?;
        plugin_names.push(String::from_utf8_lossy(b).into_owned());
        c.skip(n)?;
    }
    c.skip(8 + 32)?;
    let globals = c.u16()? as usize;
    c.skip(globals.saturating_mul(8))?;
    for _ in 0..4 {
        let n = c.u16()? as usize;
        c.skip(n)?;
    }
    c.skip(4)?;
    let created = c.u32()? as usize;
    let mut made = HashMap::new();
    for _ in 0..created {
        c.skip(4)?;
        let size = c.u32()? as usize;
        let form = d.get(c.i + 4..c.i + 8).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or(problem!(CutOff))?;
        let start = c.i + 12;
        let body = start.checked_add(size).and_then(|end| d.get(start..end)).ok_or(problem!(CutOff))?;
        if let Some(name) = full_name(body) {
            made.insert(form, name);
        }
        c.i = start + size;
    }
    for _ in 0..4 {
        let n = c.u16()? as usize;
        c.skip(n)?;
    }
    // The record count sits right after the plugin list's table offset.
    let mut h = Cur { d, i: header_end + 1 };
    for _ in 0..plugins {
        let n = h.u8()? as usize;
        h.skip(n)?;
    }
    let ids_offset_at = h.i;
    h.u32()?;
    let records = h.u32()? as usize;

    let (mut npc, mut player) = (None, None);
    for _ in 0..records {
        let id = c.u32()?;
        let kind = c.u8()?;
        let flags = c.u32()?;
        c.u8()?;
        let len = c.u16()? as usize;
        let at = c.i;
        c.skip(len)?;
        match (id, kind) {
            (7, 35) if npc.is_none() => npc = Some(Change { flags, at, len }),
            (0x14, 50) if player.is_none() => player = Some(Change { flags, at, len }),
            _ => {}
        }
    }
    let npc = npc.ok_or(problem!(NoPlayer, "the save has no player record"))?;
    let tmp = c.u32()? as usize;
    c.skip(tmp)?;
    let ids_at = c.i;
    let count = c.u32()? as usize;
    let ids = (0..count).map(|_| c.u32()).collect::<Result<Vec<_>, _>>()?;
    Ok(Layout { name, level, level_at, place, plugins: plugin_names, made, npc, player, ids_offset_at, ids_at, ids })
}

/// The player's `NPC_` change record: where each part its flags give is.
#[derive(Default)]
struct Npc {
    attrs: Option<usize>,
    acbs: Option<usize>,
    /// The spell list: a u16 count, then a form id index each.
    spells: Option<usize>,
    health: Option<usize>,
    skills: Option<usize>,
}

fn npc_parts(d: &[u8], npc: &Change) -> Result<Npc, String> {
    // In the order the flags are stored.
    let f = npc.flags;
    let mut spells = None;
    let mut p = npc.at;
    if f & 1 != 0 {
        p += 4;
    }
    let attrs = (f & 1 << 3 != 0).then(|| {
        let a = p;
        p += 8;
        a
    });
    let acbs = (f & 1 << 4 != 0).then(|| {
        let a = p;
        p += 16;
        a
    });
    if f & 1 << 6 != 0 {
        let n = d.get(p..p + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or(problem!(CutOff, "truncated record"))? as usize;
        p += 2 + 5 * n;
    }
    if f & 1 << 5 != 0 {
        spells = Some(p);
        let n = d.get(p..p + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or(problem!(CutOff, "truncated record"))? as usize;
        p += 2 + 4 * n;
    }
    if f & 1 << 8 != 0 {
        p += 4;
    }
    let health = (f & 1 << 2 != 0).then(|| {
        let a = p;
        p += 4;
        a
    });
    if f & 1 << 28 != 0 {
        let n = d.get(p..p + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or(problem!(CutOff, "truncated record"))? as usize;
        p += 2 + 5 * n;
    }
    if f & 1 << 7 != 0 {
        p += 1 + *d.get(p).ok_or(problem!(CutOff, "truncated record"))? as usize;
    }
    let skills = (f & 1 << 9 != 0).then_some(p);
    if let Some(s) = skills {
        p = s + 21;
    }
    // Combat style.
    if f & 1 << 10 != 0 {
        p += 4;
    }
    if p != npc.at + npc.len {
        return Err(problem!(Layout, "the player record has an unexpected layout").into());
    }
    Ok(Npc { attrs, acbs, spells, health, skills })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let l = layout(d)?;
    // 0.125 is the 2006 game; Oblivion Remastered writes 0.127.
    let remastered = d[13] >= 126;
    let Npc { attrs, acbs, spells, health, skills } = npc_parts(d, &l.npc)?;
    let Layout { name, level, level_at, place, plugins, made, player, ids, .. } = &l;
    let (level, level_at) = (*level, *level_at);
    let gold_index = ids.iter().position(|&id| id == 0x0F).map(|i| i as u32);

    let mut b = Builder::new(d);
    // Oblivion Remastered keeps text keys here; the real text is in the Unreal part of the save.
    if !name.is_empty() && !name.starts_with("UI_UserInputText_") {
        b.info(&["Character", "Name"], name.as_str());
    }
    if !place.is_empty() && !place.starts_with("LOC_") {
        b.info(&["Character", "Location"], place.as_str());
    }
    if let Some(a) = acbs {
        // The level is also in the file's header (the load screen).
        if level >= 1 && u16::from_le_bytes([d[a + 10], d[a + 11]]) == level {
            b.ranged(&["Character", "Level"], a + 10, Kind::I16, 1, 255);
            b.mirror(&["Character", "Level"], level_at);
        }
    }
    let bag = player.as_ref().and_then(|pl| inventory(d, pl));
    let stacks = bag.as_ref().map(|b| &b.stacks);
    // The gold stack, when the inventory reads to its end; else found by its pattern.
    let gold_at = stacks.and_then(|st| st.iter().find(|s| Some(s.item) == gold_index && s.count >= 0 && s.covered == 0).map(|s| s.at));
    if let Some(at) = gold_at {
        b.ranged(&["Character", "Gold"], at, Kind::U32, 0, i32::MAX as i64);
    } else if let (Some(g), Some(pl)) = (gold_index, player) {
        if pl.flags & (1 << 27) != 0 {
            let data = &d[pl.at..pl.at + pl.len];
            let hit = (0..data.len().saturating_sub(11)).find(|&o| {
                let w = |k: usize| u32::from_le_bytes(data[o + k..o + k + 4].try_into().unwrap());
                w(0) == g && (1..=i32::MAX as u32).contains(&w(4)) && w(8) == 0
            });
            if let Some(o) = hit {
                b.ranged(&["Character", "Gold"], pl.at + o + 4, Kind::U32, 0, i32::MAX as i64);
            }
        }
    }
    if let Some(a) = attrs {
        for (i, n) in ATTRIBUTES.iter().enumerate() {
            b.ranged(&["Attributes", n], a + i, Kind::U8, 0, 100);
        }
    }
    if let Some(s) = skills {
        for (i, n) in SKILLS.iter().enumerate() {
            b.ranged(&["Skills", n], s + i, Kind::U8, 0, 100);
        }
    }
    if let Some(h) = health {
        // The Remastered game keeps only what the level-ups added here (4 at level 2 with an
        // Endurance of 42) and adds the share of Endurance itself.
        let label = if remastered { "Health gained by levelling" } else { "Base health" };
        b.ranged(&["Character", label], h, Kind::U16, 1, OPEN);
    }
    let base_game = plugins.first().is_some_and(|p| p.eq_ignore_ascii_case("Oblivion.esm"));
    // Adding makes the save longer. The Unreal file around a Remastered save has to keep its
    // size, so nothing is added there.
    let add = base_game && !remastered && u32_at(d, l.ids_offset_at) == Some(l.ids_at as u32);
    if let Some(st) = stacks {
        add_items(&mut b, st, ids, base_game, made);
        if add {
            list_addable(&mut b, st, ids);
        }
    }
    if let Some(at) = spells.filter(|_| base_game) {
        list_spells(&mut b, &spell_forms(d, at, ids), made, add);
    }
    if b.is_empty() {
        return Err(problem!(Nothing, "nothing to edit in this save").into());
    }
    if remastered {
        let note = crate::i18n::tx("Level, gold, attributes, skills, the health gained by levelling and carried items of an Oblivion Remastered save. The save list keeps showing the old level until the game saves again. Back up the save first.");
        return Ok(b.finish(KIND_REMASTERED, Checksum::None).with_note(note));
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(add_chosen)).with_note(
        crate::i18n::tx("Level, gold, attributes, skills, base health, carried items and spells of an Oblivion .ess save. Items and spells can be added."),
    ))
}

/// The `FULL` (display name) subrecord of a record made in the game.
fn full_name(body: &[u8]) -> Option<String> {
    let mut i = 0;
    while i + 6 <= body.len() {
        let n = u16::from_le_bytes([body[i + 4], body[i + 5]]) as usize;
        let data = body.get(i + 6..i + 6 + n)?;
        if &body[i..i + 4] == b"FULL" {
            let t = &data[..data.iter().position(|&c| c == 0).unwrap_or(data.len())];
            // The game's own box for a name is far shorter than this.
            let name = super::bethesda_legacy_text(&t[..t.len().min(128)]);
            return (!name.trim().is_empty()).then(|| name.trim().to_string());
        }
        i += 6 + n;
    }
    None
}

/// One inventory entry of the player: the item (a place in the save's form id list, or the
/// form id of an item made in the game), the stored count and where it is, and how many of
/// the stack have changed properties (equipped, worn down, enchanted) that the count may not
/// drop below.
struct Stack {
    item: u32,
    count: i32,
    at: usize,
    covered: i64,
}

/// The player's inventory: its entries, where their u16 count is and where they end.
struct Bag {
    stacks: Vec<Stack>,
    count_at: usize,
    end: usize,
}

/// Reads one properties list (a u16 count of flagged values). Returns how many items it
/// describes (its "affected items" value, else one). `None` for a flag whose size isn't known.
fn properties(d: &[u8], p: &mut usize, end: usize) -> Option<i64> {
    let u16_at = |i: usize| (i + 2 <= end).then(|| u16::from_le_bytes([d[i], d[i + 1]]) as usize);
    let n = u16_at(*p)?;
    *p += 2;
    let mut affected = 1;
    for k in 0..n {
        let flag = *d.get(*p).filter(|_| *p < end)?;
        *p += 1;
        let size = match flag {
            0x1b | 0x1c | 0x25 | 0x35 | 0x47 | 0x50 => 0,
            0x2c | 0x2f | 0x33 | 0x55 | 0x5a => 1,
            0x2a => {
                affected = u16_at(*p)? as i64;
                2
            }
            0x11 | 0x22 | 0x27 | 0x28 | 0x29 | 0x2b | 0x2d | 0x2e | 0x37 | 0x3c | 0x3d | 0x41 | 0x48 | 0x4f | 0x52 | 0x53 | 0x5c => 4,
            0x36 => 5,
            0x31 => 6,
            0x39 => 12,
            0x1f => 14,
            0x3e => 16,
            0x1e => 20,
            0x32 => 28,
            0x20 => 63,
            // Script: script, u16 count of (index, type, a reference or an 8-byte number), one byte.
            0x12 => {
                let vars = u16_at(*p + 4)?;
                let mut q = *p + 6;
                for _ in 0..vars {
                    let kind = u16_at(q + 2)?;
                    q += 4 + if kind == 0xF000 { 4 } else { 8 };
                }
                q + 1 - *p
            }
            0x21 => 2 + 5 * u16_at(*p)?,
            0x23 => 2 + 4 * u16_at(*p)?,
            0x4e => 2 + 10 * u16_at(*p)?,
            0x3a => 6 + 61 * u16_at(*p + 4)?,
            0x4a => 1 + *d.get(*p).filter(|_| *p < end)? as usize,
            // Two blank bytes follow it unless it is the last property.
            0x4b => 6 + u16_at(*p + 4)? + if k + 1 < n { 2 } else { 0 },
            _ => return None,
        };
        *p = p.checked_add(size).filter(|&e| e <= end)?;
    }
    Some(affected)
}

/// The player's inventory, in the player reference's change record: the location data its
/// flags give, the 876-byte table of temporary attribute changes, the actor flag (0 for the
/// player), the form flags, then a u16 count of entries (item, count, then a u32 count of
/// properties lists). The properties section that follows has to read too, the check that
/// the layout was understood; otherwise `None`.
fn inventory(d: &[u8], pl: &Change) -> Option<Bag> {
    let (f, end) = (pl.flags, pl.at.checked_add(pl.len).filter(|&e| e <= d.len())?);
    if f & (1 << 27) == 0 {
        return None;
    }
    let u32_at = |i: usize| (i + 4 <= end).then(|| u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]));
    let mut p = pl.at;
    if f & (1 << 31) != 0 {
        p += 16;
    }
    p += if f & 2 != 0 {
        36
    } else if f & (4 | 8) != 0 {
        28
    } else if f & (1 << 23) != 0 {
        4
    } else {
        0
    };
    p += 876;
    if *d.get(p).filter(|_| p < end)? != 0 {
        return None;
    }
    p += 1;
    if f & 1 != 0 {
        p += 4;
    }
    let n = (p + 2 <= end).then(|| u16::from_le_bytes([d[p], d[p + 1]]))? as usize;
    let count_at = p;
    p += 2;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let (item, count, lists) = (u32_at(p)?, u32_at(p + 4)? as i32, u32_at(p + 8)?);
        let at = p + 4;
        p += 12;
        let mut covered = 0;
        for _ in 0..lists {
            covered += properties(d, &mut p, end)?;
        }
        out.push(Stack { item, count, at, covered });
    }
    let items_end = p;
    properties(d, &mut p, end)?;
    Some(Bag { stacks: out, count_at, end: items_end })
}

/// The base game's items, form id to (name, kind). Facts from the item tables on UESP.
fn item_names() -> &'static HashMap<u32, (&'static str, &'static str)> {
    static T: std::sync::OnceLock<HashMap<u32, (&'static str, &'static str)>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        crate::packed_text!("fmt/data/oblivion_items.tsv")
            .lines()
            .filter_map(|l| {
                let mut c = l.split('\t');
                let id = u32::from_str_radix(c.next()?, 16).ok()?;
                Some((id, (c.next()?, c.next()?)))
            })
            .collect()
    })
}

/// The clothes every character starts in; the save keeps them as a change from that, so
/// their stored count isn't what is carried. Left out.
const START_KIT: [u32; 4] = [0x027318, 0x027319, 0x02731A, 0x0BE335];

/// Lists the carried items under "Inventory", by section. Named items of the base game can
/// be changed (not below the items with properties of their own); keys, quest items, items
/// made in the game and items without a name are shown only.
fn add_items(b: &mut Builder, stacks: &[Stack], ids: &[u32], base_game: bool, made: &HashMap<u32, String>) {
    let mut taken: HashSet<(&str, String)> = HashSet::new();
    let mut copies: HashMap<(&str, String), usize> = HashMap::new();
    for s in stacks {
        if s.count < 1 {
            continue;
        }
        let (form, made_name) = match ids.get(s.item as usize) {
            Some(&id) => (id, None),
            None if s.item >> 24 == 0xFF => (s.item, made.get(&s.item)),
            None => continue,
        };
        if form == 0x0F || (form >> 24 == 0 && START_KIT.contains(&form)) {
            continue;
        }
        let known = (base_game && form >> 24 == 0).then(|| item_names().get(&form)).flatten();
        let (section, name, editable) = match (known, made_name) {
            (Some(&(name, kind)), _) => {
                (section(kind), name.to_string(), !matches!(kind, "key" | "quest"))
            }
            (None, Some(n)) => ("Other", n.clone(), false),
            (None, None) => ("Other", format!("Item {form:08X}"), false),
        };
        let mut key = name.clone();
        while !taken.insert((section, key.clone())) {
            let k = copies.entry((section, name.clone())).or_insert(1);
            *k += 1;
            key = format!("{name} ({k})");
        }
        if editable {
            b.ranged(&["Inventory", section, &key], s.at, Kind::U32, s.covered.max(1), i32::MAX as i64);
        } else {
            b.info(&["Inventory", section, &key], s.count);
        }
    }
}

/// The sections of the game's own inventory.
fn section(kind: &str) -> &'static str {
    match kind {
        "weapon" | "arrow" => "Weapons",
        "armor" | "clothing" => "Armor and clothing",
        "potion" | "ingredient" => "Potions and ingredients",
        "key" | "quest" => "Keys and quest items",
        _ => "Misc",
    }
}

/// The most of one item "Add items" puts in.
const ADD_MAX: i64 = OPEN;

/// Lists the base game's items the character doesn't carry under "Add items", one per name.
/// Left out: keys, quest items, diaries and journals (most belong to a quest), gold and the
/// clothes a new character starts in.
fn list_addable(b: &mut Builder, stacks: &[Stack], ids: &[u32]) {
    let carried: HashSet<u32> = stacks.iter().filter_map(|s| ids.get(s.item as usize).copied()).collect();
    let names = item_names();
    let mut taken: HashSet<&str> = names.iter().filter(|(id, _)| carried.contains(id)).map(|(_, (name, _))| *name).collect();
    let mut list: Vec<(u32, &str, &str)> = names.iter().map(|(&id, &(name, kind))| (id, name, kind)).collect();
    list.sort_unstable();
    for (id, name, kind) in list {
        let left_out = matches!(kind, "key" | "quest") || matches!(id, 0x0F | 0x15..=0x17) || START_KIT.contains(&id) || (kind == "book" && (name.contains("Diary") || name.contains("Journal")));
        if !left_out && taken.insert(name) {
            b.count(&["Add items", section(kind), name], 0, 0, ADD_MAX, format!("I{id:X}"));
        }
    }
}

/// The base game's spells: form id, name, school and whether a merchant sells it. Facts from
/// the spell tables on UESP.
fn spells() -> impl Iterator<Item = (u32, &'static str, &'static str, bool)> {
    crate::packed_text!("fmt/data/oblivion_spells.tsv").lines().filter_map(|l| {
        let mut c = l.split('\t');
        Some((u32::from_str_radix(c.next()?, 16).ok()?, c.next()?, c.next()?, c.next() == Some("a")))
    })
}

/// The form ids of the spell list at `at`.
fn spell_forms(d: &[u8], at: usize, ids: &[u32]) -> Vec<u32> {
    let n = u16_at(d, at).unwrap_or(0) as usize;
    (0..n).filter_map(|i| u32_at(d, at + 2 + 4 * i)).map(|i| ids.get(i as usize).copied().unwrap_or(i)).collect()
}

/// Lists the known spells and, with `add`, the ones a merchant sells, by school. Powers,
/// abilities and diseases are kept in the same list; they aren't shown.
fn list_spells(b: &mut Builder, known: &[u32], made: &HashMap<u32, String>, add: bool) {
    let known: HashSet<u32> = known.iter().copied().collect();
    let mut shown: HashSet<(&str, &str)> = HashSet::new();
    // The known ones first: where two spells share a name, the one the character has is shown.
    for pass in [true, false] {
        for (id, name, school, sold) in spells() {
            let knows = known.contains(&id);
            if knows != pass || !(knows || (sold && add)) || !shown.insert((school, name)) {
                continue;
            }
            if knows {
                b.info(&["Spells", school, name], true);
            } else {
                b.choose(&["Spells", school, name], format!("S{id:X}"));
            }
        }
    }
    let mut own: Vec<&String> = known.iter().filter_map(|id| made.get(id)).collect();
    own.sort_unstable();
    for name in own {
        b.info(&["Spells", "Other", name], true);
    }
}

/// Puts the chosen items ("I" and the form id, the count) and spells ("S" and the form id) at
/// the end of the player's lists of each. Both lists hold places in the save's form id list,
/// which gets the ids it lacks.
fn add_chosen(out: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let l = layout(out)?;
    if u32_at(out, l.ids_offset_at) != Some(l.ids_at as u32) {
        return Err("the form id list isn't where the save says".into());
    }
    let (mut items, mut spells, mut new_ids) = (vec![], vec![], vec![]);
    for (tag, v) in chosen {
        let id = tag.get(1..).and_then(|t| u32::from_str_radix(t, 16).ok()).ok_or("not a form id")?;
        let count = if tag.starts_with('I') { v.parse::<i32>().map_err(|_| problem!(Whole))? } else { i32::from(v == "true") };
        if count <= 0 {
            continue;
        }
        let at = l.ids.iter().chain(&new_ids).position(|&i| i == id).unwrap_or_else(|| {
            new_ids.push(id);
            l.ids.len() + new_ids.len() - 1
        }) as u32;
        if tag.starts_with('I') {
            items.push([at, count as u32, 0]);
        } else {
            spells.push(at);
        }
    }
    // (where, the bytes) of each insertion; the counts and sizes are written first, in place.
    let mut parts: Vec<(usize, Vec<u8>)> = vec![];
    let mut grow = |out: &mut Vec<u8>, record: &Change, count_at: usize, n: usize, end: usize, bytes: Vec<u8>| -> Result<(), String> {
        let full = "the character has too many items or spells for the save to hold more";
        let count = u16_at(out, count_at).and_then(|c| c.checked_add(n.try_into().ok()?)).ok_or(full)?;
        let size = u16::try_from(record.len + bytes.len()).map_err(|_| full)?;
        out[count_at..count_at + 2].copy_from_slice(&count.to_le_bytes());
        out[record.at - 2..record.at].copy_from_slice(&size.to_le_bytes());
        parts.push((end, bytes));
        Ok(())
    };
    if !items.is_empty() {
        let pl = l.player.as_ref().ok_or(problem!(NoPlayer, "the save has no player record"))?;
        let bag = inventory(out, pl).ok_or(problem!(Reread, "the inventory no longer reads"))?;
        let bytes = items.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        grow(out, pl, bag.count_at, items.len(), bag.end, bytes)?;
    }
    if !spells.is_empty() {
        let at = npc_parts(out, &l.npc)?.spells.ok_or(problem!(Lost, "the save has no spell list"))?;
        let end = at + 2 + 4 * u16_at(out, at).ok_or(problem!(CutOff, "truncated record"))? as usize;
        grow(out, &l.npc, at, spells.len(), end, spells.iter().flat_map(|v| v.to_le_bytes()).collect())?;
    }
    let moved: usize = parts.iter().map(|p| p.1.len()).sum();
    let ids_at = u32::try_from(l.ids_at + moved).map_err(|_| problem!(WontFit))?;
    out[l.ids_offset_at..l.ids_offset_at + 4].copy_from_slice(&ids_at.to_le_bytes());
    if !new_ids.is_empty() {
        let count = (l.ids.len() + new_ids.len()) as u32;
        out[l.ids_at..l.ids_at + 4].copy_from_slice(&count.to_le_bytes());
        parts.push((l.ids_at + 4 + 4 * l.ids.len(), new_ids.iter().flat_map(|v| v.to_le_bytes()).collect()));
    }
    // From the end of the file, so the earlier places stay where they were found.
    parts.sort_by_key(|p| std::cmp::Reverse(p.0));
    for (at, bytes) in parts {
        out.splice(at..at, bytes);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn bz(s: &str) -> Vec<u8> {
        let mut v = vec![s.len() as u8 + 1];
        v.extend(s.as_bytes());
        v.push(0);
        v
    }

    /// A small save with the player's NPC record and an inventory holding gold.
    pub fn synthetic(level: u16, gold: u32) -> Vec<u8> {
        // Player reference: some bytes, then the inventory.
        let mut pl = vec![0u8; 8];
        pl.extend(1u32.to_le_bytes()); // gold's item index is 1
        pl.extend(gold.to_le_bytes());
        pl.extend(0u32.to_le_bytes());
        pl.extend([0u8; 12]);
        with_player(level, pl, 1 << 27, &[0, 0x0F, 7])
    }

    /// A save whose player reference holds `player` (with `flags`) and whose form id list is `ids`.
    pub fn with_player(level: u16, player: Vec<u8>, player_flags: u32, ids: &[u32]) -> Vec<u8> {
        let mut header = 1u32.to_le_bytes().to_vec();
        header.extend(bz("Tester"));
        header.extend(level.to_le_bytes());
        header.extend(bz("Cheydinhal"));
        header.extend([0u8; 4 + 4 + 16]);
        header.extend([0u8; 12]);
        let mut d = b"TES4SAVEGAME".to_vec();
        d.extend([0, 125]);
        d.extend([0u8; 16]);
        d.extend(125u32.to_le_bytes());
        d.extend((header.len() as u32).to_le_bytes());
        d.extend(header);
        d.push(1);
        d.push(12);
        d.extend(b"Oblivion.esm");
        d.extend(0u32.to_le_bytes()); // form table offset (unused here)
        d.extend(2u32.to_le_bytes()); // records
        d.extend([0u8; 32]);
        d.extend(1u16.to_le_bytes());
        d.extend([1, 0, 0, 0, 0, 0, 0x80, 0x3F]);
        for _ in 0..4 {
            d.extend(0u16.to_le_bytes());
        }
        d.extend([0u8; 4]);
        d.extend(0u32.to_le_bytes()); // created
        for _ in 0..4 {
            d.extend(0u16.to_le_bytes());
        }
        // NPC record: attributes, base data, health, skills.
        let mut npc = vec![];
        npc.extend([40u8, 41, 42, 43, 44, 45, 46, 47]);
        let mut acbs = vec![0u8; 16];
        acbs[10..12].copy_from_slice(&level.to_le_bytes());
        npc.extend(acbs);
        npc.extend([0x72, 0x01, 0, 0]);
        npc.extend((0..21u8).map(|i| 10 + i));
        let flags = (1u32 << 3) | (1 << 4) | (1 << 2) | (1 << 9);
        d.extend(7u32.to_le_bytes());
        d.push(35);
        d.extend(flags.to_le_bytes());
        d.push(125);
        d.extend((npc.len() as u16).to_le_bytes());
        d.extend(npc);
        d.extend(0x14u32.to_le_bytes());
        d.push(50);
        d.extend(player_flags.to_le_bytes());
        d.push(125);
        d.extend((player.len() as u16).to_le_bytes());
        d.extend(player);
        d.extend(0u32.to_le_bytes()); // temp effects
        d.extend((ids.len() as u32).to_le_bytes());
        for id in ids {
            d.extend(id.to_le_bytes());
        }
        d
    }

    /// The player reference as the game writes it: moved, temporary attribute changes, actor
    /// flag, then the inventory `(item index, count, properties lists)` and a properties section.
    fn player_with(items: &[(u32, i32, &[&[u8]])]) -> Vec<u8> {
        let mut pl = vec![0u8; 28 + 876 + 1];
        pl.extend((items.len() as u16).to_le_bytes());
        for (item, count, lists) in items {
            pl.extend(item.to_le_bytes());
            pl.extend(count.to_le_bytes());
            pl.extend((lists.len() as u32).to_le_bytes());
            for l in *lists {
                pl.extend(*l);
            }
        }
        // Properties of the player: one script value (a reference), then some unknown bytes.
        pl.extend([1, 0, 0x12, 9, 0, 0, 0, 1, 0, 3, 0, 0x00, 0xF0, 5, 0, 0, 0, 0]);
        pl.extend([0xAB; 40]);
        pl
    }

    #[test]
    fn lists_carried_items_by_name() {
        // Form ids: 0 null, 1 gold, 2 Alkanet Flower, 3 Iron Arrow, 4 a key, 5 sack cloth shirt, 6 unknown, 7 Iron Longsword.
        let ids = [0, 0x0F, 0x03365C, 0x017829, 0x024FE9, 0x027319, 0x0F0F0F, 0x000C0C];
        let equipped: &[u8] = &[1, 0, 0x1b];
        let worn: &[u8] = &[2, 0, 0x2b, 0, 0, 0x20, 0x41, 0x2a, 3, 0];
        let pl = player_with(&[
            (1, 250, &[]),
            (2, 4, &[]),
            (3, 20, &[equipped]),
            (4, 1, &[]),
            (5, -1, &[]),
            (6, 2, &[]),
            (7, 5, &[equipped, worn]),
            (0xFF00_0001, 1, &[]),
        ]);
        let d = with_player(12, pl, (1 << 27) | 4, &ids);
        let mut doc = parse(&d).unwrap();
        let v = &doc.view;
        assert_eq!(v.pointer("/Character/Gold"), Some(&serde_json::json!(250)));
        assert_eq!(v.pointer("/Inventory/Potions and ingredients/Alkanet Flower"), Some(&serde_json::json!(4)));
        assert_eq!(v.pointer("/Inventory/Weapons/Iron Arrow"), Some(&serde_json::json!(20)));
        assert_eq!(v.pointer("/Inventory/Keys and quest items/A Rusty Key"), Some(&serde_json::json!(1)));
        assert_eq!(v.pointer("/Inventory/Weapons/Iron Longsword"), Some(&serde_json::json!(5)));
        assert_eq!(v.pointer("/Inventory/Other/Item 000F0F0F"), Some(&serde_json::json!(2)));
        // The starting clothes (stored as a change from them) and gold aren't listed as items.
        assert!(!v["Inventory"].to_string().contains("Sack Cloth") && v.pointer("/Inventory/Misc/Gold").is_none());
        // Named items change; keys and unnamed items don't; a stack keeps its items with properties.
        doc.set("/Inventory/Potions and ingredients/Alkanet Flower", serde_json::json!(99)).unwrap();
        assert!(!doc.editable.contains_key("/Inventory/Keys and quest items/A Rusty Key"));
        assert!(!doc.editable.contains_key("/Inventory/Other/Item 000F0F0F") && !doc.editable.contains_key("/Inventory/Other/Item FF000001"));
        assert!(doc.set("/Inventory/Weapons/Iron Longsword", serde_json::json!(3)).is_err(), "one equipped and three worn swords");
        doc.set("/Inventory/Weapons/Iron Longsword", serde_json::json!(4)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Inventory/Potions and ingredients/Alkanet Flower"), Some(&serde_json::json!(99)));
        assert_eq!(back.view.pointer("/Inventory/Weapons/Iron Longsword"), Some(&serde_json::json!(4)));
        assert_eq!(parse(&d).unwrap().to_bytes().unwrap(), d, "unchanged saves are written back as they were");
    }

    #[test]
    fn items_and_spells_are_added() {
        let ids = [0, 0x0F, 0x03365C, 0x0A97DF];
        let pl = player_with(&[(1, 250, &[]), (2, 4, &[])]);
        let mut d = with_player(12, pl, (1 << 27) | 4, &ids);
        // Give the player's base record a spell list that knows Flare, and the header the
        // place of the form id list.
        let npc = d.windows(9).position(|w| w[..5] == [7, 0, 0, 0, 35]).unwrap();
        let flags = u32_at(&d, npc + 5).unwrap() | 1 << 5;
        d[npc + 5..npc + 9].copy_from_slice(&flags.to_le_bytes());
        let size = u16_at(&d, npc + 10).unwrap() + 6;
        d[npc + 10..npc + 12].copy_from_slice(&size.to_le_bytes());
        d.splice(npc + 12 + 24..npc + 12 + 24, [1, 0, 3, 0, 0, 0]);
        let l = layout(&d).unwrap();
        d[l.ids_offset_at..l.ids_offset_at + 4].copy_from_slice(&(l.ids_at as u32).to_le_bytes());

        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Spells/Destruction/Flare"), Some(&serde_json::json!(true)));
        assert!(doc.view.pointer("/Add items/Potions and ingredients/Alkanet Flower").is_none(), "it is carried");
        doc.set("/Add items/Weapons/Iron Arrow", serde_json::json!(50)).unwrap();
        doc.set("/Add items/Misc/Lockpick", serde_json::json!(9)).unwrap();
        doc.set("/Inventory/Potions and ingredients/Alkanet Flower", serde_json::json!(7)).unwrap();
        doc.set("/Spells/Alteration/Protect", serde_json::json!(true)).unwrap();
        let out = doc.to_bytes().unwrap();
        let l2 = layout(&out).unwrap();
        assert_eq!(out.len(), d.len() + 2 * 12 + 4 + 3 * 4);
        assert_eq!(l2.ids.len(), ids.len() + 3);
        assert_eq!(u32_at(&out, l2.ids_offset_at), Some(l2.ids_at as u32));
        let back = parse(&out).unwrap();
        for (p, v) in [("Weapons/Iron Arrow", 50), ("Misc/Lockpick", 9), ("Potions and ingredients/Alkanet Flower", 7)] {
            assert_eq!(back.view.pointer(&format!("/Inventory/{p}")), Some(&serde_json::json!(v)), "{p}");
        }
        assert_eq!(back.view.pointer("/Spells/Alteration/Protect"), Some(&serde_json::json!(true)));
        assert_eq!(back.view.pointer("/Character/Base health"), Some(&serde_json::json!(370)));
    }

    #[test]
    fn a_full_record_takes_no_more_items() {
        let many: Vec<(u32, i32, &[&[u8]])> = (0..5300).map(|_| (2, 1, &[] as &[&[u8]])).collect();
        let mut d = with_player(12, player_with(&many), (1 << 27) | 4, &[0, 0x0F, 0x03365C]);
        let l = layout(&d).unwrap();
        d[l.ids_offset_at..l.ids_offset_at + 4].copy_from_slice(&(l.ids_at as u32).to_le_bytes());
        let mut doc = parse(&d).unwrap();
        let adds: Vec<String> = doc.editable.keys().filter(|k| k.starts_with("/Add items/")).take(200).cloned().collect();
        for k in &adds {
            doc.set(k, serde_json::json!(1)).unwrap();
        }
        assert!(doc.to_bytes().is_err(), "the record's size is a u16");
    }

    #[test]
    fn leaves_out_an_inventory_it_cannot_read_to_the_end() {
        // An unknown property flag (0x99): no item list, the rest of the save still opens.
        let ids = [0, 0x0F, 0x03365C];
        let odd: &[u8] = &[1, 0, 0x99];
        let pl = player_with(&[(1, 250, &[]), (2, 4, &[odd])]);
        let d = with_player(12, pl, (1 << 27) | 4, &ids);
        let doc = parse(&d).unwrap();
        assert!(doc.view.get("Inventory").is_none());
        assert_eq!(doc.view.pointer("/Character/Level"), Some(&serde_json::json!(12)));
    }

    #[test]
    fn reads_and_edits_in_place() {
        let d = synthetic(17, 4321);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Character/Level"), Some(&serde_json::json!(17)));
        assert_eq!(doc.view.pointer("/Character/Gold"), Some(&serde_json::json!(4321)));
        assert_eq!(doc.view.pointer("/Character/Base health"), Some(&serde_json::json!(370)));
        assert_eq!(doc.view.pointer("/Attributes/Speed"), Some(&serde_json::json!(44)));
        assert_eq!(doc.view.pointer("/Skills/Speechcraft"), Some(&serde_json::json!(30)));
        doc.set("/Character/Gold", serde_json::json!(500_000)).unwrap();
        doc.set("/Character/Level", serde_json::json!(30)).unwrap();
        doc.set("/Skills/Blade", serde_json::json!(100)).unwrap();
        assert!(doc.set("/Skills/Blade", serde_json::json!(300)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Character/Gold"), Some(&serde_json::json!(500_000)));
        assert_eq!(back.view.pointer("/Character/Level"), Some(&serde_json::json!(30)));
        assert_eq!(back.view.pointer("/Skills/Blade"), Some(&serde_json::json!(100)));
        // The header's copy of the level follows (it is what the load screen shows).
        let mut c = Cur { d: &out, i: 38 + 4 };
        c.text().unwrap();
        assert_eq!(c.u16().unwrap(), 30);
    }

    #[test]
    fn refuses_junk_and_cut_off_saves() {
        assert!(parse(b"TES4SAVEGAME").is_err());
        let d = synthetic(5, 10);
        assert!(parse(&d[..d.len() / 2]).is_err());
        assert!(parse(b"not an oblivion save at all").is_err());
    }

    /// Research aid: SAVE_EDITOR_OB = an Oblivion `.ess`.
    #[test]
    #[ignore]
    fn real_save() {
        let d = std::fs::read(std::env::var("SAVE_EDITOR_OB").unwrap()).unwrap();
        let mut doc = parse(&d).unwrap();
        println!("{}", serde_json::to_string_pretty(&doc.view["Character"]).unwrap());
        assert_eq!(doc.to_bytes().unwrap(), d, "an unedited save is written back byte for byte");
        doc.set("/Character/Gold", serde_json::json!(777_777)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view.pointer("/Character/Gold"), Some(&serde_json::json!(777_777)));
        // Every carried item is listed; a named one can be changed and reads back.
        let inv = doc.view["Inventory"].as_object().expect("the inventory reads");
        for (section, items) in inv {
            println!("{section}: {}", items.as_object().unwrap().len());
        }
        let mut doc = parse(&d).unwrap();
        let ptr = doc.editable.keys().filter(|k| k.starts_with("/Inventory/")).min().unwrap().clone();
        doc.set(&ptr, serde_json::json!(55)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 1, "only the count changes");
        assert_eq!(parse(&out).unwrap().view.pointer(&ptr), Some(&serde_json::json!(55)));
        // Every ninth item and spell on offer is added and reads back; nothing else changes.
        let mut doc = parse(&d).unwrap();
        let on: Vec<String> = doc.editable.keys().filter(|k| k.starts_with("/Add items/") || (k.starts_with("/Spells/") && doc.view.pointer(k) == Some(&serde_json::json!(false)))).cloned().collect();
        println!("{} items and spells on offer", on.len());
        for k in on.iter().step_by(9) {
            doc.set(k, if k.starts_with("/S") { serde_json::json!(true) } else { serde_json::json!(3) }).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        for k in on.iter().step_by(9) {
            let want = if k.starts_with("/S") { serde_json::json!(true) } else { serde_json::json!(3) };
            assert_eq!(again.view.pointer(&k.replacen("/Add items", "/Inventory", 1)), Some(&want), "{k}");
        }
        assert!(doc.agrees_with(&again));
        if let Ok(p) = std::env::var("SAVE_EDITOR_OB_OUT") {
            std::fs::write(p, out).unwrap();
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(5, 100), 30);
    }
}
