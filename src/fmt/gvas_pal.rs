//! Palworld's world save (`Level.sav`): what the Unreal reader needs to show and edit the
//! players and Pals kept in `CharacterSaveParameterMap`.
//!
//! Each character there is a struct whose `RawData` byte array holds another property list
//! (`SaveParameter`, then 4 bytes and a group GUID); the reader reads it as properties.
//! Unreal leaves out a property whose value is the default, so a Pal at level 1, rank 1 or
//! with 0 in a stat has no field for it at all. Those fields are shown with their default
//! value and, when changed, written as a new property just before the list's `None`, with
//! every size around it grown to match. Layout facts: palworld-save-tools (MIT) and
//! palworld-save-pal (GPL-3.0); see THIRD_PARTY_NOTICES.md.

/// How wide a field the save itself uses. Early saves (before 0.2) used `IntProperty` for
/// level, rank and talents and `IntProperty` for experience; later ones `ByteProperty` and
/// `Int64Property`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    Small,
    Exp,
    U16,
}

/// Who a field belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Both,
    Pal,
    Player,
}

/// Fields shown even when the save leaves them out: (name, width, value when left out, who).
pub const FIELDS: &[(&str, Width, u8, Who)] = &[
    ("Level", Width::Small, 1, Who::Both),
    ("Exp", Width::Exp, 0, Who::Both),
    ("Rank", Width::Small, 1, Who::Pal),
    ("Rank_HP", Width::Small, 0, Who::Pal),
    ("Rank_Attack", Width::Small, 0, Who::Pal),
    ("Rank_Defence", Width::Small, 0, Who::Pal),
    ("Rank_CraftSpeed", Width::Small, 0, Who::Pal),
    ("Talent_HP", Width::Small, 0, Who::Pal),
    ("Talent_Shot", Width::Small, 0, Who::Pal),
    ("Talent_Defense", Width::Small, 0, Who::Pal),
    ("UnusedStatusPoint", Width::U16, 0, Who::Player),
];

/// Most passive skills a Pal can have.
pub const PASSIVE_SLOTS: usize = 4;

/// The struct type of a character's save parameters.
pub const CHARACTER_STRUCT: &str = "PalIndividualCharacterSaveParameter";

/// Is `ptr` a map whose keys are property lists (Palworld's character map)?
pub fn struct_keyed_map(ptr: &str) -> bool {
    ptr.ends_with("/CharacterSaveParameterMap")
}

/// Is `ptr` the raw bytes of one character in that map?
pub fn character_raw(ptr: &str) -> bool {
    ptr.ends_with("/RawData") && ptr.contains("/CharacterSaveParameterMap/")
}

/// Lists and structs of a character in a world that the world screen shows; the others (moves,
/// work speeds, equipment, health) are kept as bytes, unread, so that a world of tens of
/// thousands of Pals opens in seconds. Single values are all read.
const READ_LISTS: &[&str] = &["PassiveSkillList", "GotStatusPointList", "GotExStatusPointList"];

/// Is property `ptr` of type `ty` a part of a world's character that is left unread?
pub fn left_unread(ptr: &str, ty: &str) -> bool {
    let Some((parent, name)) = ptr.rsplit_once('/') else { return false };
    let single = !matches!(ty, "StructProperty" | "ArrayProperty" | "MapProperty" | "SetProperty");
    !single && character_params(parent) && !READ_LISTS.contains(&name)
}

/// Is `ptr` the parameters of one character in a world's character map?
pub fn character_params(ptr: &str) -> bool {
    ptr.ends_with("/RawData/SaveParameter") && ptr.contains("/CharacterSaveParameterMap/")
}

/// Is `name` one of the lists only a player's record means something by (stat points)?
pub fn player_list(name: &str) -> bool {
    matches!(name, "GotStatusPointList" | "GotExStatusPointList")
}

/// Is `ptr` a character's list of passive skills?
pub fn passive_list(ptr: &str) -> bool {
    ptr.ends_with("/SaveParameter/PassiveSkillList") && ptr.contains("/CharacterSaveParameterMap/")
}

/// What a property type in a character's parameters says about the save's widths: `Some(true)`
/// for the early (`IntProperty`) layout.
pub fn early_layout(name: &str, ty: &str) -> Option<bool> {
    let (_, w, _, _) = FIELDS.iter().find(|f| f.0 == name)?;
    match (w, ty) {
        (Width::Small, "IntProperty") | (Width::Exp, "IntProperty") => Some(true),
        (Width::Small, "ByteProperty") | (Width::Exp, "Int64Property") => Some(false),
        _ => None,
    }
}

/// The property type and value size of field `f` in a save of that layout.
pub fn property_type(f: usize, early: bool) -> (&'static str, usize) {
    match (FIELDS[f].1, early) {
        (Width::Small, false) => ("ByteProperty", 1),
        (Width::Small, true) | (Width::Exp, true) => ("IntProperty", 4),
        (Width::Exp, false) => ("Int64Property", 8),
        (Width::U16, _) => ("UInt16Property", 2),
    }
}

/// Passive skills a Pal can have, as (id, English name). From palworld-save-pal's game data:
/// the ones the game rolls on Pals, plus species and rare-only ones.
pub fn passives() -> &'static [(&'static str, &'static str)] {
    static LIST: std::sync::OnceLock<Vec<(&'static str, &'static str)>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| table(crate::packed_text!("fmt/data/palworld_passives.tsv")))
}

/// Pal species, as (character id, English name).
pub fn species() -> &'static [(&'static str, &'static str)] {
    static LIST: std::sync::OnceLock<Vec<(&'static str, &'static str)>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| table(crate::packed_text!("fmt/data/palworld_pals.tsv")))
}

/// Total experience at each level from 1 (player, Pal).
pub fn exp_table() -> &'static [(u64, u64)] {
    static LIST: std::sync::OnceLock<Vec<(u64, u64)>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        include_str!("data/palworld_exp.tsv")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .filter_map(|l| {
                let mut c = l.split('\t').skip(1).map(|x| x.trim().parse::<u64>());
                Some((c.next()?.ok()?, c.next()?.ok()?))
            })
            .collect()
    })
}

fn table(s: &'static str) -> Vec<(&'static str, &'static str)> {
    s.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).filter_map(|l| l.split_once('\t')).collect()
}

/// The English name of a passive skill id, if known.
pub fn passive_name(id: &str) -> Option<&'static str> {
    passives().iter().find(|(k, _)| *k == id).map(|(_, n)| *n)
}

/// The English name of a Pal species, if known. Alpha and raid versions (`BOSS_`, `RAID_`
/// and similar prefixes) take the name of the Pal.
pub fn species_name(id: &str) -> Option<&'static str> {
    let find = |k: &str| species().iter().find(|(x, _)| x.eq_ignore_ascii_case(k)).map(|(_, n)| *n);
    find(id).or_else(|| id.split_once('_').and_then(|(_, rest)| find(rest)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_read() {
        assert!(passives().len() > 100, "{}", passives().len());
        assert!(species().len() > 200, "{}", species().len());
        assert_eq!(exp_table()[0], (0, 0));
        assert!(exp_table().len() >= 80);
        assert!(exp_table().windows(2).all(|w| w[0].0 <= w[1].0 && w[0].1 <= w[1].1), "totals only grow");
        assert_eq!(passive_name("Legend"), Some("Legend"));
        assert_eq!(species_name("SheepBall"), Some("Lamball"));
        assert_eq!(species_name("BOSS_SheepBall"), Some("Lamball"));
        let mut ids: Vec<&str> = passives().iter().map(|p| p.0).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), passives().len(), "no passive twice");
    }
}

/// An item that stacks.
#[derive(Clone, Copy)]
pub struct Item {
    pub name: &'static str,
    /// Most the game keeps in one stack.
    pub cap: u32,
    pub material: bool,
}

/// Items that stack, by id in lower case (the game ignores case in names). Key items, eggs,
/// schematics and gear are left out.
pub fn item(id: &str) -> Option<&'static Item> {
    static LIST: std::sync::OnceLock<std::collections::HashMap<String, Item>> = std::sync::OnceLock::new();
    let list = LIST.get_or_init(|| {
        crate::packed_text!("fmt/data/palworld_items.tsv")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut c = l.split('\t');
                let id = c.next()?;
                Some((id, Item { name: c.next()?, cap: c.next()?.parse().ok()?, material: c.next() == Some("m") }))
            })
            .flat_map(|(id, item)| [(id.to_ascii_lowercase(), item), (id.to_string(), item)])
            .collect()
    });
    list.get(id).or_else(|| list.get(&id.to_ascii_lowercase()))
}

/// One stack in a world's item storage: the item's id and where its count is in the file.
pub struct Stack {
    pub slot: i32,
    pub id: String,
    pub count: i32,
    pub at: usize,
}

/// More stacks than this are left unread: listing them would slow a huge world down.
const MOST_STACKS: usize = 100_000;

/// A cursor over the property lists of a world's item storage.
struct Walk<'a> {
    d: &'a [u8],
    pos: usize,
}

/// One property: its name, type, struct or list type and value.
struct Prop<'a> {
    name: &'a [u8],
    ty: &'a [u8],
    of: &'a [u8],
    start: usize,
    end: usize,
}

impl<'a> Walk<'a> {
    fn i32(&mut self) -> Option<i32> {
        let b = self.d.get(self.pos..self.pos.checked_add(4)?)?;
        self.pos += 4;
        Some(i32::from_le_bytes(b.try_into().ok()?))
    }
    fn skip(&mut self, n: usize) -> Option<()> {
        self.pos = self.pos.checked_add(n).filter(|&p| p <= self.d.len())?;
        Some(())
    }
    /// A plain (one byte per letter) name.
    fn name(&mut self) -> Option<&'a [u8]> {
        let n = usize::try_from(self.i32()?).ok()?;
        let start = self.pos;
        self.skip(n)?;
        Some(self.d[start..self.pos].strip_suffix(&[0]).unwrap_or_default())
    }
    /// The next property, with the cursor put after it; `Some(None)` at the end of the list.
    #[allow(clippy::option_option)]
    fn prop(&mut self) -> Option<Option<Prop<'a>>> {
        let name = self.name()?;
        if name == b"None" {
            return Some(None);
        }
        let ty = self.name()?;
        let size = usize::try_from(self.i32()?).ok()?;
        self.i32()?;
        let mut of: &[u8] = b"";
        match ty {
            b"StructProperty" => {
                of = self.name()?;
                self.skip(16)?;
            }
            b"ArrayProperty" | b"SetProperty" | b"ByteProperty" | b"EnumProperty" => of = self.name()?,
            b"MapProperty" => {
                of = self.name()?;
                self.name()?;
            }
            b"BoolProperty" => self.skip(1)?,
            _ => {}
        }
        let guid = *self.d.get(self.pos)?;
        self.skip(if guid == 0 { 1 } else { 17 })?;
        let start = self.pos;
        self.skip(size)?;
        Some(Some(Prop { name, ty, of, start, end: self.pos }))
    }
}

/// The stacks of every storage in `ItemContainerSaveData`, whose property type starts at `at`:
/// (storage id, stacks). `None` when it isn't laid out as expected.
pub fn storages(d: &[u8], at: usize) -> Option<Vec<(String, Vec<Stack>)>> {
    let mut w = Walk { d, pos: at };
    if w.name()? != b"MapProperty" {
        return None;
    }
    let size = usize::try_from(w.i32()?).ok()?;
    w.i32()?;
    if w.name()? != b"StructProperty" || w.name()? != b"StructProperty" {
        return None;
    }
    w.skip(1)?;
    let end = w.pos.checked_add(size).filter(|&e| e <= d.len())?;
    let mut w = Walk { d: &d[..end], pos: w.pos };
    if w.i32()? != 0 {
        return None;
    }
    let n = w.i32()?;
    let (mut out, mut total) = (Vec::new(), 0);
    for _ in 0..n {
        let mut id = String::new();
        while let Some(p) = w.prop()? {
            if p.name == b"ID" && p.of == b"Guid" && p.end - p.start == 16 {
                id = d[p.start..p.end].iter().map(|b| format!("{b:02x}")).collect();
            }
        }
        let mut stacks = Vec::new();
        while let Some(p) = w.prop()? {
            if p.name == b"Slots" && p.of == b"StructProperty" {
                slots(&d[..p.end], p.start, &mut stacks)?;
            }
        }
        total += stacks.len();
        if total > MOST_STACKS {
            return None;
        }
        if !id.is_empty() && !stacks.is_empty() {
            out.push((id, stacks));
        }
    }
    (w.pos == end).then_some(out)
}

/// The stacks in one storage's list of slots.
fn slots(d: &[u8], at: usize, out: &mut Vec<Stack>) -> Option<()> {
    let mut w = Walk { d, pos: at };
    let n = w.i32()?;
    w.name()?;
    w.name()?;
    w.skip(8)?;
    w.name()?;
    w.skip(16)?;
    w.skip(1)?;
    for _ in 0..n {
        // Early saves keep the slot as properties, later ones as bytes in `RawData`.
        let (mut slot, mut id, mut count, mut raw) = (0, None, None, None);
        while let Some(p) = w.prop()? {
            let mut v = Walk { d: &d[..p.end], pos: p.start };
            match (p.name, p.ty) {
                (b"SlotIndex", b"IntProperty") => slot = v.i32()?,
                (b"StackCount", b"IntProperty") => count = Some((p.start, v.i32()?)),
                (b"ItemId", b"StructProperty") => {
                    while let Some(q) = v.prop()? {
                        if q.name == b"StaticId" && q.ty == b"NameProperty" {
                            id = Walk { d: &d[..q.end], pos: q.start }.name();
                        }
                    }
                }
                (b"RawData", b"ArrayProperty") if p.of == b"ByteProperty" => raw = raw_slot(&d[..p.end], p.start),
                _ => {}
            }
        }
        let found = match (id, count, raw) {
            (Some(id), Some((at, count)), None) => Some((slot, id, at, count)),
            (None, None, Some(r)) => Some(r),
            _ => None,
        };
        let Some((slot, id, at, count)) = found else { continue };
        let Ok(id) = std::str::from_utf8(id) else { continue };
        if count > 0 && item(id).is_some() {
            out.push(Stack { slot, id: id.to_string(), count, at });
        }
    }
    (w.pos == d.len()).then_some(())
}

/// A slot kept as bytes: (slot, item id, where the count is, count).
fn raw_slot(d: &[u8], at: usize) -> Option<(i32, &[u8], usize, i32)> {
    let mut w = Walk { d, pos: at };
    if usize::try_from(w.i32()?).ok()? != d.len() - w.pos {
        return None;
    }
    let slot = w.i32()?;
    let at = w.pos;
    let count = w.i32()?;
    let id = w.name()?;
    w.skip(32)?; // the item's own two ids
    (slot >= 0).then_some((slot, id, at, count))
}
