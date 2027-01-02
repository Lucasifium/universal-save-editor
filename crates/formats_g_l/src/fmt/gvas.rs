//! Unreal Engine 4/5 SaveGame files (`GVAS`).
//!
//! Every property tag carries the byte size of its value, so a property we don't
//! understand is simply skipped (shown read-only) instead of failing the whole file.
//! Numbers and booleans are patched in place; text edits also update the size field
//! of every enclosing property so the file stays consistent.
//!
//! Unreal Engine 5.4 and later write each property's complete type (`MapProperty` of
//! `NameProperty` to `IntProperty`, …) in the tag, so arrays, sets and maps are read
//! element by element there. Older saves name only `StructProperty`, not which struct, so the
//! ways a struct can be written are tried until one fills the property exactly (`As`).

mod bloodstained;
mod crash4;
mod outcast;
mod painkiller;
#[cfg(test)]
mod packed_tests;
mod stray;
mod untildawn;

use super::{gvas_add as add, gvas_pal as pal};
use crate::tree::{child, int_in, num, unique_key, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
enum Kind {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
    Bool,
    /// A UE 5.4 boolean kept in its tag's flags byte (bit 0x10); holds the other bits.
    TagBool(u8),
    Str,
    /// An enumerator, `EKind::Value`: it can become another one the save uses.
    Enum,
    /// A Palworld character field the save leaves out (`gvas_pal::FIELDS[n]`): written as a
    /// whole new property when changed. The flag is the early (`IntProperty`) layout.
    NewField(u8, bool),
    /// A Palworld passive skill: a name in its list, or (`false`) an empty slot after the
    /// list's last name. An empty value means no skill there.
    Passive(bool),
    /// An item the player doesn't own, by its number in the save's `Adder`: written as a new
    /// entry of the inventory.
    Add(u32),
    /// The same for a list of plain names or numbers, by its number in the `NameAdder`.
    AddName(u32),
    /// A number inside a JSON text; the flag is whether it is written with decimals.
    JsonNumber(bool),
    /// How many of an item a Palworld storage slot holds, with the most the item stacks to.
    Stack(u32),
    /// `true` or `false` inside a JSON text.
    JsonBool,
}

/// How a save differs from a plain `GVAS` file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dialect {
    Plain,
    /// Milestone's racing games: whole objects are written where other games write a path.
    Milestone,
    /// Unreal Engine 3 save objects: tags without GUIDs, lists without the type of what they hold.
    Unreal3,
    /// Tempest Rising: a byte behind an object's path.
    Tempest,
}

/// A property's complete type as UE 5.4+ writes it: a name and its parameters.
#[derive(Clone, Debug)]
struct TypeName {
    name: String,
    inner: Vec<TypeName>,
}

/// How an entry of an older save's map or set may be written.
#[derive(Clone, Copy, Debug)]
enum As {
    Scalar(Kind),
    /// A name, an enumerator or a path.
    Name,
    Text,
    Props,
    /// A struct of so many bytes in its own form (a GUID, a vector).
    Raw(usize),
}

/// How deep property lists may be nested; real saves stay far below it.
const MAX_DEPTH: usize = 64;

/// The most names offered for editing: each is a value of its own, and a big save has too many.
const MAX_NAMES: usize = 50_000;

/// UE 5.4 property tag flags.
/// The most numbers of one array that are listed one by one (the rest of a longer array is kept as it is).
const MAX_LISTED: usize = 100_000;

const TAG_ARRAY_INDEX: u8 = 0x01;
const TAG_GUID: u8 = 0x02;
const TAG_EXTENSIONS: u8 = 0x04;
const TAG_NATIVE: u8 = 0x08;
const TAG_BOOL_TRUE: u8 = 0x10;

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    kind: Kind,
    /// Offsets of the i32 size fields of every enclosing property (for text edits).
    /// Shared by the values of one struct (one list per value cost a world a gigabyte).
    sizes: Arc<[usize]>,
    /// The element count of the list this value is an element of, for one that can be added
    /// or taken out (Palworld passives).
    count: Option<usize>,
}

struct P<'a> {
    d: &'a [u8],
    pos: usize,
    leaves: Vec<Leaf>,
    /// Editable values as (pointer, leaf), in leaf order: a try that didn't fit takes its own
    /// off the end, with no walk over the whole list (a big world has over a million).
    editable: Vec<(String, usize)>,
    /// The same for names and enumerators, which are only offered where no game screen shows them.
    names: Vec<(String, usize)>,
    /// UE 5.4+ tags with complete type names.
    full_types: bool,
    /// UE5 large world coordinates (vectors of doubles).
    lwc: bool,
    /// UE 4.11 and older: property tags have no GUID flag.
    no_guid: bool,
    /// Package versions before 509: set and map tags don't name their key and value types.
    untyped_maps: bool,
    /// The values read so far would cost more memory than the tree may use, or the player
    /// cancelled: every read from here on fails, so the whole parse unwinds at once.
    stopped: &'a std::cell::Cell<Option<Stop>>,
    /// Palworld characters are read as properties (off when they would not fit in memory).
    pal: bool,
    /// Which layout this Palworld save's character fields use, once one has been seen.
    pal_early: Option<bool>,
    /// Passive slots, with the list they belong to (kept in step when one is emptied).
    passive_lists: HashMap<usize, String>,
    /// A Palworld world (`Level.sav`), of which only the characters are read.
    pal_world: bool,
    /// The next property's value is kept as bytes, unread.
    skip_next: bool,
    /// The next property is left out of the tree (a Palworld character's part never shown).
    drop_next: bool,
    /// The last list of size fields handed to a value, given again to the next value inside
    /// the same properties.
    last_chain: Arc<[usize]>,
    /// The lists new entries can be added to, by pointer, once read (see `gvas_add`).
    spots: HashMap<&'static str, Option<add::Spot>>,
    /// The end of the value being read: nothing past it is taken, so a value that isn't what
    /// it looks like fails at once instead of reading (or decoding as text) the rest of the file.
    limit: usize,
    dialect: Dialect,
    /// Property lists being read inside one another.
    depth: usize,
    /// Byte arrays that hold a property list are read as one (`NESTED`).
    nested: bool,
    /// The only array to do that with, when it isn't every one.
    nested_at: Option<&'static str>,
    /// A Bloodstained save, whose inventory and shards have layouts of their own.
    bloodstained: bool,
    /// The reader of the byte arrays of a game that packs its values its own way.
    packed: Option<Packed>,
}

/// The save classes that keep whole objects as byte arrays: Alaskan Road Truckers, Dispatch,
/// Ready or Not and Bloodstained.
const NESTED: &[&str] = &["ATSSaveGame", "AdHocSaveGameV2", "CommanderProfile", "StrashSaveGame", bloodstained::CLASS];
/// Games where only this array is read that way. Stray keeps whole levels in the others, which are
/// left alone.
const NESTED_AT: &[(&str, &str)] = &[(stray::CLASS, stray::DATA)];

/// Reads the byte array at a pointer up to its end, given its size fields and where its own count
/// is. `None` leaves it to the ordinary reading.
type Packed = fn(&mut P, usize, &str, &[usize], usize) -> Option<Value>;

fn packed_for(class: &str) -> Option<Packed> {
    if outcast::is(class) {
        return Some(|p, end, ptr, sizes, count_at| ptr.ends_with(outcast::DATA).then(|| outcast::record(p, end, ptr, sizes, count_at))?);
    }
    match class.rsplit('.').next()? {
        crash4::CLASS => Some(crash4::value),
        untildawn::CLASS => Some(|p, end, ptr, sizes, _| (ptr == untildawn::DATA).then(|| untildawn::read(p, end, sizes))?),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stop {
    TooBig,
    Cancelled,
}

/// Native structs serialized as raw values: (name, component kind, count).
const NATIVE: &[(&str, &str, usize)] = &[
    ("Vector", "f", 3),
    ("Rotator", "f", 3),
    ("Vector2D", "f", 2),
    ("Vector4", "f", 4),
    ("Quat", "f", 4),
    ("LinearColor", "f32", 4),
    ("Color", "u8", 4),
    ("IntPoint", "i32", 2),
    ("IntVector", "i32", 3),
];

impl<'a> P<'a> {
    fn new(d: &'a [u8], pos: usize, stopped: &'a std::cell::Cell<Option<Stop>>) -> Self {
        P { d, pos, leaves: vec![], editable: Vec::new(), names: Vec::new(), full_types: false, lwc: false, no_guid: false, untyped_maps: false, stopped, pal: false, pal_early: None, passive_lists: HashMap::new(), pal_world: false, skip_next: false, drop_next: false, limit: d.len(), last_chain: Arc::new([]), dialect: Dialect::Plain, depth: 0, nested: false, nested_at: None, bloodstained: false, packed: None, spots: HashMap::new() }
    }
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if self.stopped.get().is_some() {
            return Err("stopped".into());
        }
        let end = self.pos.checked_add(n).filter(|&e| e <= self.limit).ok_or(problem!(CutOff, "unexpected end of data"))?;
        let s = &self.d[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn text_at(d: &[u8], at: usize) -> Option<String> {
        let stopped = std::cell::Cell::new(None);
        P::new(d, at, &stopped).fstring().ok()
    }
    fn fstring(&mut self) -> Result<String, String> {
        let n = self.i32()?;
        if n == 0 {
            return Ok(String::new());
        }
        if n > 0 {
            let b = self.take(n as usize)?;
            Ok(String::from_utf8_lossy(&b[..b.len() - 1]).into_owned())
        } else {
            let units = n.unsigned_abs() as usize;
            let b = self.take(units.saturating_mul(2))?;
            let u: Vec<u16> = b.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            Ok(String::from_utf16_lossy(&u[..u.len() - 1]))
        }
    }
    /// Every few thousand values: report how far the parse is, and stop when the tree would
    /// outgrow the memory or the player pressed Cancel.
    fn check_budget(&mut self) {
        crate::progress::report(self.pos as u64, self.d.len() as u64);
        if crate::progress::cancelled() {
            self.stopped.set(Some(Stop::Cancelled));
        } else if self.leaves.len() as u64 > crate::memory::most_values() {
            self.stopped.set(Some(Stop::TooBig));
        }
    }
    fn chain(&mut self, sizes: &[usize]) -> Arc<[usize]> {
        if *self.last_chain != *sizes {
            self.last_chain = sizes.into();
        }
        self.last_chain.clone()
    }
    fn guid(&mut self) -> Result<(), String> {
        if self.dialect == Dialect::Unreal3 || self.no_guid {
            return Ok(());
        }
        if self.u8()? != 0 {
            self.take(16)?;
        }
        Ok(())
    }
    fn leaf(&mut self, ptr: &str, start: usize, kind: Kind, sizes: &[usize], v: Value) -> Value {
        // A map key's value (its pointer starts with NUL) is read but never edited, so it isn't
        // listed: the leaf is dropped right after, with no walk over the whole list.
        if !ptr.starts_with('\u{0}') {
            self.editable.push((ptr.to_string(), self.leaves.len()));
        }
        let sizes = self.chain(sizes);
        self.leaves.push(Leaf { start, end: self.pos, kind, sizes, count: None });
        if self.leaves.len() % CHECK_EVERY == 0 {
            self.check_budget();
        }
        v
    }
    fn scalar(&mut self, kind: Kind, ptr: &str, sizes: &[usize]) -> Result<Value, String> {
        let start = self.pos;
        macro_rules! rd {
            ($t:ty) => {
                <$t>::from_le_bytes(self.take(std::mem::size_of::<$t>())?.try_into().unwrap())
            };
        }
        let v = match kind {
            Kind::I8 => Value::from(rd!(i8)),
            Kind::I16 => Value::from(rd!(i16)),
            Kind::I32 => Value::from(rd!(i32)),
            Kind::I64 => Value::from(rd!(i64)),
            Kind::U8 => Value::from(rd!(u8)),
            Kind::U16 => Value::from(rd!(u16)),
            Kind::U32 => Value::from(rd!(u32)),
            Kind::U64 => Value::from(rd!(u64)),
            Kind::F32 => crate::tree::f32_value(rd!(f32)),
            Kind::F64 => num(rd!(f64)),
            Kind::Bool => Value::Bool(rd!(u8) != 0),
            Kind::TagBool(_) => Value::Bool(rd!(u8) & TAG_BOOL_TRUE != 0),
            Kind::Str | Kind::Enum => Value::String(self.fstring()?),
            Kind::NewField(..) | Kind::Passive(_) | Kind::Add(_) | Kind::AddName(_) | Kind::Stack(_) | Kind::JsonNumber(_) | Kind::JsonBool => return Err(problem!(OtherFile, "not a value kind").into()),
        };
        Ok(self.leaf(ptr, start, kind, sizes, v))
    }
    fn kind_of(ty: &str) -> Option<Kind> {
        Some(match ty {
            "Int8Property" => Kind::I8,
            "Int16Property" => Kind::I16,
            "IntProperty" => Kind::I32,
            "Int64Property" => Kind::I64,
            "UInt16Property" => Kind::U16,
            "UInt32Property" => Kind::U32,
            "UInt64Property" => Kind::U64,
            "FloatProperty" => Kind::F32,
            "DoubleProperty" => Kind::F64,
            "StrProperty" => Kind::Str,
            _ => return None,
        })
    }
    /// A name, an enumerator or a path. Names can be changed where no game screen counts on them.
    fn name(&mut self, ptr: &str, sizes: &[usize]) -> Result<Value, String> {
        let start = self.pos;
        let s = self.fstring()?;
        if !self.pal && self.names.len() < MAX_NAMES && !ptr.starts_with('\u{0}') && !s.starts_with('/') {
            let kind = if s.contains("::") { Kind::Enum } else { Kind::Str };
            self.names.push((ptr.to_string(), self.leaves.len()));
            let sizes = self.chain(sizes);
            self.leaves.push(Leaf { start, end: self.pos, kind, sizes, count: None });
        }
        Ok(Value::String(s))
    }
    /// A `TextProperty`: text the player typed is changed in place, a translated one is only shown.
    fn text(&mut self, ptr: &str, sizes: &[usize]) -> Result<Value, String> {
        self.take(4)?;
        match self.u8()? {
            0xFF if self.pos == self.limit => Ok(Value::String(String::new())),
            0xFF => match self.i32()? {
                0 => Ok(Value::String(String::new())),
                1 => self.scalar(Kind::Str, ptr, sizes),
                _ => Err(problem!(Layout, "unknown text").into()),
            },
            0 => {
                self.fstring()?;
                self.fstring()?;
                self.fstring().map(Value::String)
            }
            11 => {
                self.fstring()?;
                self.fstring().map(Value::String)
            }
            _ => Err(problem!(Layout, "unknown text").into()),
        }
    }
    /// The ways an entry of type `ty` can be written, likeliest first.
    fn ways(ty: &str, key: bool) -> Result<Vec<As>, String> {
        Ok(match ty {
            // Keys are often places on a grid.
            "StructProperty" if key => vec![As::Props, As::Raw(16), As::Raw(8), As::Raw(12), As::Raw(24)],
            "StructProperty" => vec![As::Props, As::Raw(16), As::Raw(12), As::Raw(24), As::Raw(8), As::Raw(4), As::Raw(32)],
            "ByteProperty" => vec![As::Name, As::Scalar(Kind::U8)],
            "BoolProperty" => vec![As::Scalar(Kind::Bool)],
            "NameProperty" | "ObjectProperty" | "EnumProperty" | "SoftObjectProperty" => vec![As::Name],
            "TextProperty" => vec![As::Text],
            other => vec![As::Scalar(Self::kind_of(other).ok_or(problem!(Layout, "unsupported type in a list"))?)],
        })
    }
    fn entry(&mut self, way: As, ptr: &str, sizes: &[usize]) -> Result<Value, String> {
        match way {
            As::Scalar(kind) => self.scalar(kind, ptr, sizes),
            As::Name => self.name(ptr, sizes),
            As::Text => self.text(ptr, sizes),
            As::Props => self.props(ptr, sizes, None).map(Value::Object),
            As::Raw(n) => self.take(n).map(|b| Value::String(raw_text(b))),
        }
    }
    /// A UE 4 set or map (key type `kt`, value type `vt`, empty for a set): its values are
    /// editable in place; anything it can't read is left to the caller to skip.
    fn legacy_container(&mut self, kt: &str, vt: &str, ptr: &str, chain: &[usize]) -> Result<Value, String> {
        if self.i32()? != 0 {
            return Err("container with removed entries".into());
        }
        let n = self.count()?;
        if self.pal_world && !self.pal && pal::struct_keyed_map(ptr) {
            return Err("a Palworld world with too many characters to read".into());
        }
        let keys = match (self.pal, pal::struct_keyed_map(ptr)) {
            // Palworld's character map: each key is a little property list of two GUIDs.
            (true, true) => vec![As::Props],
            (true, false) if kt == "StructProperty" => vec![As::Raw(16)],
            _ => Self::ways(kt, true)?,
        };
        let values = if vt.is_empty() { vec![None] } else { Self::ways(vt, false)?.into_iter().map(Some).collect() };
        let (start, leaves) = (self.pos, self.leaves.len());
        let mut why = String::new();
        for &v in &values {
            for &k in &keys {
                match self.entries(n, k, v, ptr, chain) {
                    Ok(out) if self.pos == self.limit => {
                        self.spot(ptr, start - 4, chain, vec![]);
                        return Ok(out);
                    }
                    r => why = r.err().unwrap_or_else(|| "a list of another size".into()),
                }
                if self.stopped.get().is_some() {
                    return Err("stopped".into());
                }
                self.drop_leaves_from(leaves);
                self.pos = start;
            }
        }
        Err(why)
    }
    /// Remembers where a list that can be added to is.
    fn spot(&mut self, ptr: &str, count_at: usize, sizes: &[usize], starts: Vec<usize>) {
        let end = self.pos;
        if let Some(s) = self.spots.get_mut(ptr) {
            *s = Some(add::Spot { count_at, sizes: sizes.into(), starts, end });
        }
    }
    /// `n` entries of a map, or of a set when it has no values.
    fn entries(&mut self, n: usize, key: As, value: Option<As>, ptr: &str, chain: &[usize]) -> Result<Value, String> {
        let Some(value) = value else {
            return (0..n).map(|i| self.entry(key, &format!("{ptr}/{i}"), chain)).collect::<Result<Vec<_>, _>>().map(Value::Array);
        };
        let mut m = Map::new();
        for _ in 0..n {
            // Keys are shown as the entry's name, not edited.
            let leaves = self.leaves.len();
            let k = key_text(&self.entry(key, "\u{0}key", &[])?);
            self.forget_from(leaves);
            let k = unique_key(&m, &k);
            let v = self.entry(value, &child(ptr, &k), chain)?;
            m.insert(k, v);
        }
        Ok(Value::Object(m))
    }
    /// The counted list of save objects that follows the properties in some UE 5 saves.
    fn save_objects(&mut self) -> Result<Map<String, Value>, String> {
        if self.i32()? != 0 {
            return Err(problem!(Missing, "no save objects").into());
        }
        let n = self.count()?;
        let mut out = Map::new();
        for _ in 0..n {
            let class = self.fstring()?;
            if !class.starts_with('/') {
                return Err(problem!(Damaged, "bad save object").into());
            }
            self.take(16)?; // GUID
            self.i32()?;
            self.u8()?;
            let short = class.rsplit('.').next().unwrap_or(&class).to_string();
            let key = unique_key(&out, &short);
            let props = self.props(&child("/SaveObjects", &key), &[], None)?;
            self.i32()?;
            out.insert(key, Value::Object(props));
        }
        if self.d.len() - self.pos >= 10 {
            // A last, unnamed property list.
            self.i32()?;
            self.u8()?;
            let props = self.props(&child("/SaveObjects", "Trailer"), &[], None)?;
            self.i32()?;
            out.insert("Trailer".to_string(), Value::Object(props));
        }
        Ok(out)
    }
    /// LEGO Batman: Legacy of the Dark Knight: the property lists of the objects `SaveData` names
    /// follow the properties, one per entry, in the same order.
    fn tt_objects(&mut self, names: &[String]) -> Result<Map<String, Value>, String> {
        let mut out = Map::new();
        for name in names {
            self.i32()?;
            self.u8()?;
            let key = unique_key(&out, name);
            let props = self.props(&child("/SaveObjects", &key), &[], None)?;
            out.insert(key, Value::Object(props));
        }
        if self.d.len() - self.pos != 4 {
            return Err(problem!(CutOff, "save objects end early").into());
        }
        Ok(out)
    }
    /// A property list terminated by "None".
    fn props(&mut self, ptr: &str, sizes: &[usize], end: Option<usize>) -> Result<Map<String, Value>, String> {
        if self.depth >= MAX_DEPTH {
            return Err(problem!(Layout, "nested too deep").into());
        }
        self.depth += 1;
        let m = self.prop_list(ptr, sizes, end);
        self.depth -= 1;
        m
    }
    fn prop_list(&mut self, ptr: &str, sizes: &[usize], end: Option<usize>) -> Result<Map<String, Value>, String> {
        let mut m = Map::new();
        loop {
            if end.is_some_and(|e| self.pos >= e) {
                return Err("property list overran its struct".into());
            }
            let name = self.fstring()?;
            if name == "None" {
                return Ok(m);
            }
            let key = unique_key(&m, &name);
            // A Palworld world is mostly buildings, items and foliage, hundreds of megabytes of
            // values with no meaning on their own: only its characters are read; the rest is
            // kept as it is.
            self.drop_next = false;
            self.skip_next = self.pal_world && ptr == "/worldSaveData" && name != "CharacterSaveParameterMap";
            // Stat point lists mean something only for a player (the record says it is one
            // before them); a big world's Pals carry hundreds of thousands of such values.
            if self.pal_world && pal::player_list(&name) && pal::character_params(ptr) && m.get("IsPlayer") != Some(&Value::Bool(true)) {
                self.skip_next = true;
                self.drop_next = true;
            }
            let at = self.pos;
            let v = if self.full_types { self.prop5(&child(ptr, &key), sizes)? } else { self.prop(&child(ptr, &key), sizes)? };
            self.skip_next = false;
            let items = self.pal_world && !self.full_types && ptr == "/worldSaveData" && name == "ItemContainerSaveData";
            let v = if items { self.storages(at, &child(ptr, &key)).unwrap_or(v) } else { v };
            // A part of a world's character left unread isn't listed at all (it stays in the file).
            if !std::mem::take(&mut self.drop_next) {
                m.insert(key, v);
            }
        }
    }
    /// The item stacks in a Palworld world's storages, whose property (just passed) starts at
    /// `at`. Only the counts can be changed, in place.
    fn storages(&mut self, at: usize, ptr: &str) -> Option<Value> {
        let end = self.pos;
        let mut out = Map::new();
        for (id, stacks) in pal::storages(self.d, at)? {
            let storage = unique_key(&out, &id);
            let p = child(ptr, &storage);
            let mut slots = Map::new();
            for s in stacks {
                let cap = pal::item(&s.id)?.cap;
                let key = unique_key(&slots, &s.slot.to_string());
                self.pos = s.at + 4;
                let count = self.leaf(&format!("{p}/{key}/Count"), s.at, Kind::Stack(cap), &[], Value::from(s.count));
                slots.insert(key, serde_json::json!({ "Item": s.id, "Count": count }));
            }
            out.insert(storage, Value::Object(slots));
        }
        self.pos = end;
        Some(Value::Object(out))
    }
    /// One property after its name: type, size, tag data, value.
    fn prop(&mut self, ptr: &str, sizes: &[usize]) -> Result<Value, String> {
        let ty = self.fstring()?;
        if self.pal && self.pal_early.is_none() && ptr.contains("/SaveParameter/") {
            self.pal_early = pal::early_layout(ptr.rsplit('/').next().unwrap_or_default(), &ty);
        }
        if self.pal_world && pal::left_unread(ptr, &ty) {
            self.skip_next = true;
            self.drop_next = true;
        }
        let size_off = self.pos;
        let size = self.i32()?;
        let _index = self.i32()?;
        if size < 0 || size as usize > self.d.len() {
            return Err(problem!(Damaged, "bad property size").into());
        }
        let size = size as usize;
        let mut chain = sizes.to_vec();
        chain.push(size_off);
        match ty.as_str() {
            "BoolProperty" => {
                let v = self.scalar(Kind::Bool, ptr, &chain)?;
                self.guid()?;
                Ok(v)
            }
            "StructProperty" => {
                let st = self.fstring()?;
                if self.dialect != Dialect::Unreal3 {
                    self.take(16)?;
                }
                self.guid()?;
                let start = self.pos;
                Ok(self.value_or_skip(start, size, |p| p.struct_value(&st, size, ptr, &chain)))
            }
            "ByteProperty" | "EnumProperty" => {
                let en = self.fstring()?;
                self.guid()?;
                let start = self.pos;
                Ok(self.value_or_skip(start, size, |p| {
                    if ty == "ByteProperty" && en == "None" && size == 1 {
                        p.scalar(Kind::U8, ptr, &chain)
                    } else {
                        p.name(ptr, &chain)
                    }
                }))
            }
            "ArrayProperty" if self.dialect == Dialect::Unreal3 => {
                let start = self.pos;
                Ok(self.value_or_skip(start, size, |p| p.untyped_array(start + size, ptr, &chain)))
            }
            "ObjectProperty" if self.dialect == Dialect::Milestone => {
                self.guid()?;
                let start = self.pos;
                Ok(self.value_or_skip(start, size, |p| {
                    if p.d.get(start..start + 4).is_some_and(|n| u32::from_le_bytes(n.try_into().unwrap()) as usize + 4 == size) {
                        return p.fstring().map(Value::String);
                    }
                    let v = p.whole_object(ptr, &chain)?;
                    // An object may add data of its own after its properties (a picture, say).
                    p.pos = start + size;
                    Ok(v)
                }))
            }
            "ArrayProperty" => {
                let inner = self.fstring()?;
                self.guid()?;
                let start = self.pos;
                Ok(self.value_or_skip(start, size, |p| p.array(&inner, start + size, ptr, &chain)))
            }
            "NameProperty" | "ObjectProperty" | "SoftObjectProperty" | "InterfaceProperty" | "ClassProperty" => {
                self.guid()?;
                let start = self.pos;
                Ok(self.value_or_skip(start, size, |p| p.name(ptr, &chain)))
            }
            "TextProperty" => {
                self.guid()?;
                let start = self.pos;
                Ok(self.value_or_skip(start, size, |p| p.text(ptr, &chain)))
            }
            "SetProperty" | "MapProperty" => {
                // Older tags don't name the types: try text keys with property-list (or small
                // fixed-size) values, and leave the bytes alone if that doesn't fit.
                let (kt, vt) = if self.untyped_maps {
                    ("NameProperty".to_string(), if ty == "MapProperty" { "StructProperty".to_string() } else { String::new() })
                } else {
                    let kt = self.fstring()?;
                    (kt, if ty == "MapProperty" { self.fstring()? } else { String::new() })
                };
                self.guid()?;
                let start = self.pos;
                if self.pos.saturating_add(size) > self.d.len() {
                    return Err(problem!(CutOff, "property runs past the file").into());
                }
                let value = self.value_or_skip(start, size, |p| p.legacy_container(&kt, &vt, ptr, &chain));
                Ok(match value {
                    Value::String(_) => Value::String(format!("<{ty}: {size} bytes>")),
                    v => v,
                })
            }
            other => {
                self.guid()?;
                let start = self.pos;
                match Self::kind_of(other) {
                    Some(k) => Ok(self.value_or_skip(start, size, |p| p.scalar(k, ptr, &chain))),
                    None => {
                        self.take(size)?;
                        Ok(Value::String(format!("<{other}: {size} bytes>")))
                    }
                }
            }
        }
    }
    fn type_name(&mut self, depth: usize) -> Result<TypeName, String> {
        let name = self.fstring()?;
        let n = self.i32()?;
        if !(0..=8).contains(&n) || depth > 16 {
            return Err(problem!(Damaged, "bad property type").into());
        }
        let inner = (0..n).map(|_| self.type_name(depth + 1)).collect::<Result<_, _>>()?;
        Ok(TypeName { name, inner })
    }
    /// One UE 5.4+ property after its name: complete type, size, flags, value.
    fn prop5(&mut self, ptr: &str, sizes: &[usize]) -> Result<Value, String> {
        let ty = self.type_name(0)?;
        if self.pal_world && pal::left_unread(ptr, &ty.name) {
            self.skip_next = true;
            self.drop_next = true;
        }
        let size_off = self.pos;
        let size = self.i32()?;
        if size < 0 || size as usize > self.d.len() {
            return Err(problem!(Damaged, "bad property size").into());
        }
        let size = size as usize;
        let flags_at = self.pos;
        let flags = self.u8()?;
        if flags & !0x1F != 0 || flags & TAG_EXTENSIONS != 0 {
            return Err(problem!(Layout, "unsupported property tag flags").into());
        }
        if flags & TAG_ARRAY_INDEX != 0 {
            self.i32()?;
        }
        if flags & TAG_GUID != 0 {
            self.take(16)?;
        }
        if ty.name == "BoolProperty" {
            // The value is the flag; nothing follows.
            let end = self.pos;
            self.pos = flags_at;
            let v = self.scalar(Kind::TagBool(flags & !TAG_BOOL_TRUE), ptr, sizes)?;
            self.leaves.last_mut().unwrap().end = flags_at + 1;
            self.pos = end;
            return Ok(v);
        }
        let mut chain = sizes.to_vec();
        chain.push(size_off);
        let start = self.pos;
        Ok(self.value_or_skip(start, size, |p| {
            // A byte with an enum type is the enumerator's name, unless it's one raw byte.
            if ty.name == "ByteProperty" && size == 1 {
                return p.scalar(Kind::U8, ptr, &chain);
            }
            p.typed(&ty, ptr, &chain, flags & TAG_NATIVE != 0)
        }))
    }
    /// A value of a known UE 5.4+ type (also the elements of arrays, sets and maps).
    fn typed(&mut self, ty: &TypeName, ptr: &str, sizes: &[usize], native: bool) -> Result<Value, String> {
        let param = |i: usize| ty.inner.get(i).ok_or_else(|| format!("{} without its type", ty.name));
        match ty.name.as_str() {
            "StructProperty" => {
                let st = param(0)?.name.as_str();
                if let Some(r) = self.native5(st, ptr, sizes) {
                    return r;
                }
                if native {
                    return Err("struct in its own binary form".into());
                }
                self.props(ptr, sizes, None).map(Value::Object)
            }
            "ArrayProperty" | "SetProperty" => {
                let inner = param(0)?;
                if ty.name == "SetProperty" && self.i32()? != 0 {
                    return Err("set with removed entries".into());
                }
                let count_at = self.pos;
                let n = self.count()?;
                if inner.name == "ByteProperty" && inner.inner.is_empty() && self.pal && pal::character_raw(ptr) {
                    if let Some(v) = self.character(self.pos + n, ptr, sizes, count_at) {
                        return Ok(v);
                    }
                }
                if inner.name == "ByteProperty" && inner.inner.is_empty() && (n > 4096 || (self.pal && n > 256)) {
                    self.take(n)?;
                    return Ok(Value::String(format!("<{n} bytes>")));
                }
                (0..n).map(|i| self.typed(inner, &format!("{ptr}/{i}"), sizes, false)).collect::<Result<Vec<_>, _>>().map(Value::Array)
            }
            "MapProperty" => {
                let (kt, vt) = (param(0)?, param(1)?);
                if self.i32()? != 0 {
                    return Err("map with removed entries".into());
                }
                let n = self.count()?;
                let mut m = Map::new();
                for _ in 0..n {
                    // Keys are shown as the entry's name, not edited.
                    let leaves = self.leaves.len();
                    let key = key_text(&self.typed(kt, "\u{0}key", sizes, false)?);
                    self.forget_from(leaves);
                    let k = unique_key(&m, &key);
                    let v = self.typed(vt, &child(ptr, &k), sizes, false)?;
                    m.insert(k, v);
                }
                Ok(Value::Object(m))
            }
            "BoolProperty" => self.scalar(Kind::Bool, ptr, sizes),
            "ByteProperty" if ty.inner.is_empty() => self.scalar(Kind::U8, ptr, sizes),
            // Shown, not editable: the game loads whatever it names.
            "ObjectProperty" if self.dialect == Dialect::Tempest => {
                let path = self.fstring()?;
                match self.u8()? {
                    0 => Ok(Value::String(path)),
                    _ => Err("an object with more behind its path".into()),
                }
            }
            "ByteProperty" | "EnumProperty" | "NameProperty" | "ObjectProperty" | "ClassProperty" | "InterfaceProperty" => self.name(ptr, sizes),
            "TextProperty" => self.text(ptr, sizes),
            "SoftObjectProperty" | "SoftClassProperty" => {
                let parts = [self.fstring()?, self.fstring()?, self.fstring()?];
                Ok(Value::String(parts.iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(":")))
            }
            other => match Self::kind_of(other) {
                Some(k) => self.scalar(k, ptr, sizes),
                None => Err(problem!(Layout, fmt "unsupported type {other}")),
            },
        }
    }
    /// An element count that can't be more than the bytes left.
    fn count(&mut self) -> Result<usize, String> {
        let n = self.i32()?;
        if n < 0 || n as usize > self.limit.saturating_sub(self.pos) {
            return Err(problem!(Damaged, "bad element count").into());
        }
        Ok(n as usize)
    }
    /// Structs UE 5 writes as raw values.
    fn native5(&mut self, st: &str, ptr: &str, sizes: &[usize]) -> Option<Result<Value, String>> {
        let (kind, n) = match st {
            "Vector" | "Rotator" => (if self.lwc { Kind::F64 } else { Kind::F32 }, 3),
            "Vector2D" => (if self.lwc { Kind::F64 } else { Kind::F32 }, 2),
            "Vector4" | "Quat" => (if self.lwc { Kind::F64 } else { Kind::F32 }, 4),
            "LinearColor" => (Kind::F32, 4),
            "Color" => (Kind::U8, 4),
            "IntPoint" => (Kind::I32, 2),
            "IntVector" => (Kind::I32, 3),
            "DateTime" | "Timespan" => return Some(self.scalar(Kind::I64, ptr, sizes)),
            "Guid" => return Some(self.take(16).map(|b| Value::String(b.iter().map(|x| format!("{x:02x}")).collect()))),
            "InstancedStruct" => return Some(self.instanced_struct(ptr, sizes)),
            _ => return None,
        };
        Some((0..n).map(|i| self.scalar(kind, &format!("{ptr}/{i}"), sizes)).collect::<Result<Vec<_>, _>>().map(Value::Array))
    }
    /// A struct that names its own type: the type's path, the size of what follows and its
    /// properties. One in a binary form of its own stays as bytes.
    fn instanced_struct(&mut self, ptr: &str, sizes: &[usize]) -> Result<Value, String> {
        let class = self.fstring()?;
        if !class.is_empty() && !class.starts_with('/') {
            return Err("struct without its type".into());
        }
        let size_off = self.pos;
        let size = self.count()?;
        if size == 0 {
            return Ok(Value::Object(Map::new()));
        }
        let mut chain = sizes.to_vec();
        chain.push(size_off);
        let start = self.pos;
        Ok(self.value_or_skip(start, size, |p| p.props(ptr, &chain, None).map(Value::Object)))
    }
    /// A Milestone object: its address in the game's memory, five zeros, its class, its
    /// properties and a zero.
    fn whole_object(&mut self, ptr: &str, chain: &[usize]) -> Result<Value, String> {
        self.object_class()?;
        let v = self.props(ptr, chain, None)?;
        self.i32()?;
        Ok(Value::Object(v))
    }
    fn object_class(&mut self) -> Result<String, String> {
        self.take(8)?;
        let zeros = self.take(5)? == [0; 5];
        let class = self.fstring()?;
        if !zeros || !class.starts_with('/') {
            return Err(problem!(OtherFile, "not an object").into());
        }
        Ok(class.rsplit('.').next().unwrap_or(&class).to_string())
    }
    /// An Unreal Engine 3 list. Nothing says what it holds, so it is read as each kind in turn
    /// and has to end exactly where its size says; anything else is kept as it is.
    fn untyped_array(&mut self, end: usize, ptr: &str, chain: &[usize]) -> Result<Value, String> {
        let n = self.count()?;
        let (from, leaves) = (self.pos, self.leaves.len());
        let mut objects = vec![];
        while objects.len() < n {
            let Ok(o) = self.props(&format!("{ptr}/{}", objects.len()), chain, Some(end)) else { break };
            objects.push(Value::Object(o));
        }
        if objects.len() == n && self.pos == end {
            return Ok(Value::Array(objects));
        }
        self.pos = from;
        self.forget_from(leaves);
        let mut texts = Vec::new();
        for i in 0..n {
            let at = self.pos;
            let t = self.fstring()?;
            texts.push(self.json_text(at, &t, &format!("{ptr}/{i}"), chain).unwrap_or(Value::String(t)));
        }
        if self.pos != end {
            return Err(problem!(OtherFile, "not a list of texts").into());
        }
        Ok(Value::Array(texts))
    }
    /// The text whose length is at `at`, read as JSON when it is an object, with its numbers
    /// and switches editable where they stand.
    fn json_text(&mut self, at: usize, text: &str, ptr: &str, chain: &[usize]) -> Option<Value> {
        // Beyond ASCII a letter may not be one byte in the file.
        if !text.starts_with('{') || self.pos - at != text.len() + 5 || self.d.get(at + 4..at + 4 + text.len())? != text.as_bytes() {
            return None;
        }
        let after = self.pos;
        let mut sizes = chain.to_vec();
        sizes.push(at);
        let leaves = self.leaves.len();
        self.pos = at + 4;
        // Never past the text, whose last byte is a zero.
        let limit = std::mem::replace(&mut self.limit, after - 1);
        let v = self.json_value(ptr, &sizes, 0).filter(|_| self.pos == after - 1);
        self.limit = limit;
        self.pos = after;
        if v.is_none() {
            self.forget_from(leaves);
        }
        v
    }
    fn json_value(&mut self, ptr: &str, sizes: &[usize], depth: usize) -> Option<Value> {
        let byte = |p: &Self| p.d[..p.limit].get(p.pos).copied();
        match byte(self)? {
            _ if depth > 64 => None,
            open @ (b'{' | b'[') => {
                self.pos += 1;
                let (mut map, mut list) = (Map::new(), vec![]);
                let close = if open == b'{' { b'}' } else { b']' };
                loop {
                    if byte(self)? == close && map.is_empty() && list.is_empty() {
                        break;
                    }
                    if open == b'{' {
                        let key = unique_key(&map, &self.json_string()?);
                        if byte(self)? != b':' {
                            return None;
                        }
                        self.pos += 1;
                        let v = self.json_value(&child(ptr, &key), sizes, depth + 1)?;
                        map.insert(key, v);
                    } else {
                        list.push(self.json_value(&format!("{ptr}/{}", list.len()), sizes, depth + 1)?);
                    }
                    match byte(self)? {
                        b',' => self.pos += 1,
                        b if b == close => break,
                        _ => return None,
                    }
                }
                self.pos += 1;
                Some(if open == b'{' { Value::Object(map) } else { Value::Array(list) })
            }
            b'"' => self.json_string().map(Value::String),
            _ => {
                let start = self.pos;
                let len = self.d[start..self.limit].iter().position(|b| matches!(b, b',' | b'}' | b']'))?;
                let word = std::str::from_utf8(&self.d[start..start + len]).ok()?;
                let v: Value = serde_json::from_str(word).ok()?;
                let decimals = word.contains('.');
                self.pos += len;
                Some(match v {
                    Value::Number(_) => self.leaf(ptr, start, Kind::JsonNumber(decimals), sizes, v),
                    Value::Bool(_) => self.leaf(ptr, start, Kind::JsonBool, sizes, v),
                    v => v,
                })
            }
        }
    }
    fn json_string(&mut self) -> Option<String> {
        let rest = self.d[..self.limit].get(self.pos..)?;
        if rest.first() != Some(&b'"') {
            return None;
        }
        let mut i = 1;
        while *rest.get(i)? != b'"' {
            i += if rest[i] == b'\\' { 2 } else { 1 };
        }
        self.pos += i + 1;
        serde_json::from_slice(&rest[..=i]).ok()
    }
    /// Parse a value that must occupy exactly `size` bytes; on any mismatch, skip it
    /// (read-only) and drop leaves registered while trying.
    fn value_or_skip(&mut self, start: usize, size: usize, f: impl FnOnce(&mut Self) -> Result<Value, String>) -> Value {
        // Leaves are numbered in order, so the ones added by a failed try are those past `leaves`
        // (no copy of the whole map per value: big saves have tens of thousands of them).
        let leaves = self.leaves.len();
        if std::mem::take(&mut self.skip_next) {
            self.pos = start + size;
            return Value::String(format!("<{size} bytes>"));
        }
        let outer = self.limit;
        self.limit = start.saturating_add(size).min(outer);
        let r = f(self);
        self.limit = outer;
        // A value that failed part-way may have left a mark meant for one of its own properties.
        self.skip_next = false;
        self.drop_next = false;
        match r {
            Ok(v) if self.pos == start + size => v,
            r => {
                if std::env::var_os("GVAS_DEBUG").is_some() {
                    eprintln!("SKIP {size} bytes: {:?}", r.as_ref().err());
                }
                self.forget_from(leaves);
                self.pos = start + size;
                Value::String(format!("<{size} bytes>"))
            }
        }
    }
    fn native(&mut self, st: &str, size: usize, ptr: &str, sizes: &[usize]) -> Option<Result<Value, String>> {
        let &(_, comp, n) = NATIVE.iter().find(|(name, _, _)| *name == st)?;
        let kind = match comp {
            "f" if size == n * 8 => Kind::F64, // UE5 large world coordinates
            "f" | "f32" => Kind::F32,
            "u8" => Kind::U8,
            _ => Kind::I32,
        };
        Some((0..n).map(|i| self.scalar(kind, &format!("{ptr}/{i}"), sizes)).collect::<Result<Vec<_>, _>>().map(Value::Array))
    }
    fn struct_value(&mut self, st: &str, size: usize, ptr: &str, sizes: &[usize]) -> Result<Value, String> {
        if st == "Guid" && size == 16 {
            return Ok(Value::String(self.take(16)?.iter().map(|b| format!("{b:02x}")).collect()));
        }
        if let Some(r) = self.native(st, size, ptr, sizes) {
            return r;
        }
        let end = self.pos + size;
        if st == "GrimItemInstanceHandle" {
            // Titan Quest II: the item's package and asset paths, then the instance data
            // (kept as it is). The asset's last part names the item.
            let package = self.fstring()?;
            let asset = self.fstring()?;
            if self.pos > end || !package.starts_with('/') {
                return Err(problem!(OtherFile, "not an item handle").into());
            }
            self.pos = end;
            let item = asset.rsplit(['.', '/']).next().unwrap_or(&asset).to_string();
            let mut m = Map::new();
            m.insert("Item".into(), Value::String(item));
            m.insert("Asset".into(), Value::String(asset));
            return Ok(Value::Object(m));
        }
        if st == "GameplayTagContainer" {
            // The names of its tags; shown, not editable.
            let n = self.count()?;
            return (0..n).map(|_| self.fstring().map(Value::String)).collect::<Result<_, _>>().map(Value::Array);
        }
        if matches!(st, "SoftObjectPath" | "SoftClassPath") {
            // The asset's path (its package and its name apart from UE 5.1 on), then the object
            // inside it. Shown, not editable: the game loads whatever it names.
            let mut parts = vec![];
            while self.pos < end && parts.len() < 3 {
                parts.push(self.fstring()?);
            }
            let within = parts.pop().ok_or(problem!(OtherFile, "not a path"))?;
            let mut path = parts.join(".");
            if !within.is_empty() {
                path = format!("{path}:{within}");
            }
            return Ok(Value::String(path));
        }
        let first = self.leaves.len();
        let mut m = self.props(ptr, sizes, Some(end))?;
        if self.pal && st == pal::CHARACTER_STRUCT {
            // Shown but not editable: turning a player into a Pal (or back) changes which fields
            // the record has, and the game does not expect it.
            let p = child(ptr, "IsPlayer");
            // Only this struct's own values are looked at (they are the last ones listed).
            let own = self.editable.iter().rev().take_while(|e| e.1 >= first).position(|e| e.0 == p);
            if let Some(i) = own.map(|back| self.editable.len() - 1 - back) {
                self.editable.remove(i);
            }
            self.left_out_fields(&mut m, ptr, sizes);
        }
        Ok(Value::Object(m))
    }
    /// Forgets the values registered from leaf `from` on (a try that didn't fit).
    fn drop_leaves_from(&mut self, from: usize) {
        if self.leaves.len() > from {
            self.forget_from(from);
            self.passive_lists.retain(|id, _| *id < from);
        }
    }
    /// Takes the leaves from `from` on, and their pointers, off the end.
    fn forget_from(&mut self, from: usize) {
        self.leaves.truncate(from);
        for list in [&mut self.editable, &mut self.names] {
            while list.last().is_some_and(|e| e.1 >= from) {
                list.pop();
            }
        }
    }
    /// One passive skill slot: a name read at `start` (`present`), or an empty slot there.
    #[allow(clippy::too_many_arguments)]
    fn passive(&mut self, ptr: &str, start: usize, present: bool, sizes: &[usize], count_at: usize, list: &str, v: Value) -> Value {
        let id = self.leaves.len();
        self.editable.push((ptr.to_string(), id));
        let sizes = self.chain(sizes);
        self.leaves.push(Leaf { start, end: self.pos, kind: Kind::Passive(present), sizes, count: Some(count_at) });
        self.passive_lists.insert(id, list.to_string());
        v
    }
    /// A Palworld character's `RawData`: its property list, 4 bytes and a group GUID, ending at
    /// `end`. `None` (nothing read) when the bytes aren't that.
    fn character(&mut self, end: usize, ptr: &str, sizes: &[usize], count_at: usize) -> Option<Value> {
        let (pos, leaves) = (self.pos, self.leaves.len());
        let mut chain = sizes.to_vec();
        chain.push(count_at);
        match self.props(ptr, &chain, Some(end)) {
            Ok(m) if self.pos + 20 == end => {
                self.pos = end;
                Some(Value::Object(m))
            }
            _ => {
                self.pos = pos;
                self.drop_leaves_from(leaves);
                None
            }
        }
    }
    /// Shows the character fields this save leaves out (at their default value), each ready to
    /// be written as a new property just before the list's `None`.
    fn left_out_fields(&mut self, m: &mut Map<String, Value>, ptr: &str, sizes: &[usize]) {
        // Only the older tags can be written here; UE 5.4 ones are left as they are.
        let none_at = self.pos.wrapping_sub(9);
        if self.full_types || self.d.get(none_at..self.pos) != Some(b"\x05\0\0\0None\0".as_slice()) {
            return;
        }
        let player = m.get("IsPlayer") == Some(&Value::Bool(true));
        for (i, &(name, _, default, who)) in pal::FIELDS.iter().enumerate() {
            let fits = who == pal::Who::Both || (who == pal::Who::Player) == player;
            if !fits || m.contains_key(name) {
                continue;
            }
            let p = child(ptr, name);
            self.editable.push((p, self.leaves.len()));
            let sizes = self.chain(sizes);
            self.leaves.push(Leaf { start: none_at, end: none_at, kind: Kind::NewField(i as u8, false), sizes, count: None });
            m.insert(name.to_string(), Value::from(default));
        }
    }
    /// Whether the next bytes start a Titan Quest II block: a name, a class path and a byte size
    /// that fits before `end`. The position is left where it was.
    fn looks_like_blocks(&mut self, n: usize, end: usize) -> bool {
        let at = self.pos;
        let ok = n > 0
            && (|| -> Result<bool, String> {
                let name = self.fstring()?;
                let class = self.fstring()?;
                let size = self.i32()?;
                Ok(!name.is_empty() && class.starts_with('/') && size >= 0 && self.pos.saturating_add(size as usize) <= end)
            })()
            .unwrap_or(false);
        self.pos = at;
        ok
    }
    /// The property list that fills a byte array up to `end` (four zeros can follow it), or `None`
    /// with nothing read when the bytes are something else.
    fn packed_list(&mut self, end: usize, ptr: &str, sizes: &[usize], count_at: usize) -> Option<Map<String, Value>> {
        let (start, leaves, limit) = (self.pos, self.leaves.len(), self.limit);
        if !starts_with_property(self.d.get(start..end)?) {
            return None;
        }
        self.limit = end;
        let chain = [sizes, &[count_at]].concat();
        let m = self.props(ptr, &chain, Some(end)).ok();
        self.limit = limit;
        let whole = self.pos <= end && end - self.pos <= 4 && self.d[self.pos..end].iter().all(|&b| b == 0);
        if m.is_none() || !whole {
            self.pos = start;
            self.drop_leaves_from(leaves);
            return None;
        }
        self.pos = end;
        m
    }
    /// Shows values at other pointers than where they were read.
    fn moved(&mut self, to: &HashMap<String, String>) {
        for (ptr, _) in self.editable.iter_mut().chain(&mut self.names) {
            if let Some(new) = to.get(ptr) {
                ptr.clone_from(new);
            }
        }
    }
    /// Takes values off the list of what can be changed; they are still shown.
    fn fixed(&mut self, at: &std::collections::HashSet<String>) {
        self.editable.retain(|(ptr, _)| !at.contains(ptr));
    }
    fn array(&mut self, inner: &str, end: usize, ptr: &str, sizes: &[usize]) -> Result<Value, String> {
        let count_at = self.pos;
        let n = self.i32()?;
        if n < 0 {
            return Err(problem!(Damaged, "bad array length").into());
        }
        let n = n as usize;
        if inner == "ByteProperty" && self.pal && end.checked_sub(self.pos) == Some(n) && pal::character_raw(ptr) {
            if let Some(v) = self.character(end, ptr, sizes, count_at) {
                return Ok(v);
            }
        }
        // Palworld keeps most of a world (items, buildings, bases) as long byte arrays of its own
        // format: listed byte by byte they made a big world too large to open, and a byte there
        // means nothing on its own.
        if inner == "ByteProperty" && (self.pal || self.nested_at.is_some_and(|at| at != ptr)) && n > 256 && end.checked_sub(self.pos) == Some(n) {
            self.pos = end;
            return Ok(Value::String(format!("<{n} bytes>")));
        }
        if inner == "ByteProperty" && (self.nested || self.nested_at == Some(ptr)) && end.checked_sub(self.pos) == Some(n) {
            if let Some(m) = self.packed_list(end, ptr, sizes, count_at) {
                return Ok(Value::Object(m));
            }
            if self.bloodstained && matches!(ptr, bloodstained::INVENTORY | bloodstained::SHARDS) {
                let (at, leaves) = (self.pos, self.leaves.len());
                let read = if ptr == bloodstained::INVENTORY { bloodstained::inventory(self, end, ptr) } else { bloodstained::shards(self, end, ptr) };
                if read.is_ok() || self.stopped.get().is_some() {
                    return read;
                }
                self.pos = at;
                self.drop_leaves_from(leaves);
            }
        }
        if let Some(read) = self.packed.filter(|_| inner == "ByteProperty" && end <= self.d.len() && end.checked_sub(self.pos) == Some(n)) {
            let (at, leaves) = (self.pos, self.leaves.len());
            if let Some(v) = read(self, end, ptr, sizes, count_at) {
                return Ok(v);
            }
            if self.stopped.get().is_some() {
                return Err("stopped".into());
            }
            self.pos = at;
            self.drop_leaves_from(leaves);
        }
        let item = |i: usize| format!("{ptr}/{i}");
        let mut out = Vec::new();
        match inner {
            "StructProperty" => {
                self.fstring()?;
                self.fstring()?;
                let size_off = self.pos;
                let total = self.i32()? as usize;
                self.i32()?;
                let st = self.fstring()?;
                self.take(16)?;
                self.guid()?;
                let mut chain = sizes.to_vec();
                chain.push(size_off);
                let each = if n > 0 { total / n } else { 0 };
                // Only Titan Quest II's `m_SerializedSaveGameData/DataArray` holds named blocks; any
                // other game's `SaveGameData` struct array is read as ordinary property lists.
                if st == "SaveGameData" && ptr.ends_with("/m_SerializedSaveGameData/DataArray") && self.looks_like_blocks(n, end) {
                    // Titan Quest II: each element is a named block (name, class, byte size, one
                    // flag byte, then a property list). The name becomes the element's `key`.
                    for i in 0..n {
                        let name = self.fstring()?;
                        let class = self.fstring()?;
                        let block_off = self.pos;
                        let size = usize::try_from(self.i32()?).map_err(|_| problem!(Damaged, "bad block size"))?;
                        let start = self.pos;
                        let block_end = start.checked_add(size).filter(|&e| e <= end).ok_or(problem!(CutOff, "block runs past its array"))?;
                        // Later versions put a flag byte before the properties.
                        let name_len = self.d.get(start..start + 4).map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
                        let plain = (2..=256).contains(&name_len) && self.d.get(start + 3 + name_len as usize) == Some(&0);
                        if !plain {
                            self.u8()?;
                        }
                        let mut inner = chain.clone();
                        inner.push(block_off);
                        let mut m = Map::new();
                        m.insert("key".into(), Value::String(name));
                        m.insert("class".into(), Value::String(class));
                        m.extend(self.props(&item(i), &inner, Some(block_end))?);
                        if self.pos > block_end {
                            return Err("block overran its size".into());
                        }
                        self.pos = block_end;
                        out.push(Value::Object(m));
                    }
                    return Ok(Value::Array(out));
                }
                let mut starts = vec![];
                for i in 0..n {
                    starts.push(self.pos);
                    // Elements of a property-list struct differ in size; each ends at its own "None".
                    let raw = st == "Guid" || NATIVE.iter().any(|(name, _, _)| *name == st);
                    out.push(if raw { self.struct_value(&st, each, &item(i), &chain)? } else { Value::Object(self.props(&item(i), &chain, None)?) });
                }
                self.spot(ptr, count_at, &chain, starts);
            }
            "BoolProperty" => (0..n).try_for_each(|i| self.scalar(Kind::Bool, &item(i), sizes).map(|v| out.push(v)))?,
            // An embedded file compressed by Unreal (Hogwarts Legacy's database uses Oodle,
            // which has no open decoder): far too many bytes to list, and nothing to edit.
            "ByteProperty" if end - self.pos == n && n > 4096 && self.d[self.pos..].starts_with(&[0xC1, 0x83, 0x2A, 0x9E]) => {
                self.pos = end;
                return Ok(Value::String(format!("<{n} bytes of compressed Unreal data>")));
            }
            // A long byte array is an embedded blob (a packed record list, a picture): listed byte
            // by byte it takes hundreds of times its size and a byte there means nothing on its
            // own. It is kept as it is, like the long arrays inside maps.
            "ByteProperty" if end - self.pos == n && n > 4096 => {
                self.pos = end;
                return Ok(Value::String(format!("<{n} bytes>")));
            }
            "ByteProperty" if end - self.pos == n => (0..n).try_for_each(|i| self.scalar(Kind::U8, &item(i), sizes).map(|v| out.push(v)))?,
            "NameProperty" if self.pal && pal::passive_list(ptr) => {
                for i in 0..n {
                    let start = self.pos;
                    let v = Value::String(self.fstring()?);
                    out.push(self.passive(&item(i), start, true, sizes, count_at, ptr, v));
                }
                for i in n..n.max(pal::PASSIVE_SLOTS) {
                    let at = self.pos;
                    out.push(self.passive(&item(i), at, false, sizes, count_at, ptr, Value::String(String::new())));
                }
            }
            // A byte with an enum type is the enumerator's name.
            "NameProperty" | "EnumProperty" | "ObjectProperty" | "SoftObjectProperty" | "ByteProperty" => {
                (0..n).try_for_each(|i| self.name(&item(i), sizes).map(|v| out.push(v)))?;
                self.spot(ptr, count_at, sizes, vec![]);
            }
            "TextProperty" => (0..n).try_for_each(|i| self.text(&item(i), sizes).map(|v| out.push(v)))?,
            other => {
                let k = Self::kind_of(other).ok_or(problem!(Layout, "unsupported array type"))?;
                // Every listed number is an editable value of its own, about a hundred bytes of
                // tree: a count that is damaged (or a list of millions) would take gigabytes.
                // A long list that fills the property is kept as it is.
                let room = end.saturating_sub(self.pos);
                if n > MAX_LISTED && room % n == 0 && (1..=8).contains(&(room / n)) {
                    self.pos = end;
                    return Ok(Value::String(format!("<{n} values>")));
                }
                (0..n).try_for_each(|i| self.scalar(k, &item(i), sizes).map(|v| out.push(v)))?;
                if matches!(other, "IntProperty" | "StrProperty") {
                    self.spot(ptr, count_at, sizes, vec![]);
                }
            }
        }
        Ok(Value::Array(out))
    }
}

#[derive(Clone, Debug)]
struct GvasBackend {
    /// The save's bytes, shared (not copied) with the reader that unpacked them.
    raw: Arc<Vec<u8>>,
    leaves: Vec<Leaf>,
    /// Palworld passive slots and the list each belongs to.
    passive_lists: HashMap<usize, String>,
    /// The enumerators the save uses, by enum.
    enums: Arc<HashMap<String, Arc<Vec<String>>>>,
    /// Makes new inventory entries, in the games where that is known to work.
    adder: Option<Arc<add::Adder>>,
    name_adder: Option<Arc<add::NameAdder>>,
    /// Where the game's own hash of the values is, in a save that has one the editor works out.
    hash: Option<(usize, usize)>,
}

/// The bytes of a struct that isn't named: whole numbers or decimals when that is what they
/// look like, a GUID's digits otherwise.
fn raw_text(b: &[u8]) -> String {
    let hex = || b.iter().map(|b| format!("{b:02x}")).collect();
    if b.len() == 16 {
        return hex();
    }
    let ints: Vec<i32> = b.chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect();
    if ints.iter().all(|n| n.unsigned_abs() < 1 << 20) {
        return ints.iter().map(i32::to_string).collect::<Vec<_>>().join(", ");
    }
    let near = |f: &f64| *f == 0.0 || (1e-6..1e9).contains(&f.abs());
    let floats: Vec<f64> = match b.len() {
        24 | 32 => b.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect(),
        _ => b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap()).into()).collect(),
    };
    if floats.iter().all(near) {
        return floats.iter().map(|f| format!("{f:.2}")).collect::<Vec<_>>().join(", ");
    }
    hex()
}

/// `EKind::Value` → `EKind`.
fn enum_of(s: &str) -> &str {
    s.split_once("::").map_or("", |(e, _)| e)
}

/// A map key as the entry's name: text as is, numbers written out, struct fields joined.
fn key_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Object(m) => m.values().map(key_text).collect::<Vec<_>>().join("|"),
        Value::Array(a) => a.iter().map(key_text).collect::<Vec<_>>().join("|"),
        other => other.to_string(),
    }
}

pub(super) fn fstring_bytes(s: &str) -> Vec<u8> {
    if s.is_empty() {
        return 0i32.to_le_bytes().to_vec();
    }
    if s.is_ascii() {
        let mut out = ((s.len() + 1) as i32).to_le_bytes().to_vec();
        out.extend_from_slice(s.as_bytes());
        out.push(0);
        out
    } else {
        let units: Vec<u16> = s.encode_utf16().collect();
        let mut out = (-((units.len() + 1) as i32)).to_le_bytes().to_vec();
        for u in units {
            out.extend_from_slice(&u.to_le_bytes());
        }
        out.extend_from_slice(&[0, 0]);
        out
    }
}

fn encode(kind: Kind, v: &Value) -> Result<Vec<u8>, String> {
    macro_rules! int {
        ($t:ty) => {
            (int_in(v, <$t>::MIN as i128, <$t>::MAX as i128, "This number")? as $t).to_le_bytes().to_vec()
        };
    }
    Ok(match kind {
        Kind::I8 => int!(i8),
        Kind::I16 => int!(i16),
        Kind::I32 => int!(i32),
        Kind::I64 => int!(i64),
        Kind::U8 => int!(u8),
        Kind::U16 => int!(u16),
        Kind::U32 => int!(u32),
        Kind::U64 => int!(u64),
        Kind::F32 => (v.as_f64().ok_or(problem!(Number))? as f32).to_le_bytes().to_vec(),
        Kind::F64 => v.as_f64().ok_or(problem!(Number))?.to_le_bytes().to_vec(),
        Kind::Bool => vec![v.as_bool().ok_or(problem!(OnOff))? as u8],
        Kind::TagBool(rest) => vec![rest | if v.as_bool().ok_or(problem!(OnOff))? { TAG_BOOL_TRUE } else { 0 }],
        Kind::Str | Kind::Enum => fstring_bytes(v.as_str().ok_or(problem!(Text))?),
        Kind::JsonNumber(false) => match v.as_i64() {
            Some(n) => n.to_string().into_bytes(),
            None => return Err(problem!(Whole).into()),
        },
        // The games write four decimals.
        Kind::JsonNumber(true) => format!("{:.4}", v.as_f64().filter(|n| n.is_finite()).ok_or(problem!(Number))?).into_bytes(),
        Kind::JsonBool => v.as_bool().ok_or(problem!(OnOff))?.to_string().into_bytes(),
        Kind::Stack(cap) => (int_in(v, 1, cap as i128, "This number")? as i32).to_le_bytes().to_vec(),
        Kind::NewField(f, early) => new_field(f as usize, early, v)?,
        Kind::Passive(_) => match v.as_str().ok_or(problem!(Text))? {
            "" => vec![],
            id if pal::passive_name(id).is_some() => fstring_bytes(id),
            _ => return Err(problem!(NotInGame, "not a passive skill this editor knows").into()),
        },
        Kind::Add(_) | Kind::AddName(_) => return Err(problem!(Fixed, "not a value kind").into()),
    })
}

/// A new value for a property `rewrite` copies.
pub enum Put {
    Text(String),
    Int(i64),
    Bool(bool),
    Bytes(Vec<u8>),
}

/// A copy of a property list (older tags) with some of its values replaced: `with` is asked for
/// each property by its pointer, those of structs inside included.
pub fn rewrite(list: &[u8], with: &mut dyn FnMut(&str) -> Option<Put>) -> Result<Vec<u8>, String> {
    let stopped = std::cell::Cell::new(None);
    let mut p = P::new(list, 0, &stopped);
    let mut out = Vec::new();
    rewrite_list(&mut p, "", with, &mut out)?;
    if p.pos != list.len() {
        return Err("more than one property list".into());
    }
    Ok(out)
}

fn rewrite_list(p: &mut P, ptr: &str, with: &mut dyn FnMut(&str) -> Option<Put>, out: &mut Vec<u8>) -> Result<(), String> {
    loop {
        let from = p.pos;
        let name = p.fstring()?;
        if name == "None" {
            out.extend(&p.d[from..p.pos]);
            return Ok(());
        }
        let here = child(ptr, &name);
        let ty = p.fstring()?;
        out.extend(&p.d[from..p.pos]);
        let size = usize::try_from(p.i32()?).map_err(|_| problem!(Damaged, "bad property size"))?;
        let tag = p.pos;
        p.i32()?; // array index
        let put = with(&here);
        if ty == "BoolProperty" {
            let value = p.pos;
            p.u8()?;
            p.guid()?;
            out.extend((size as i32).to_le_bytes());
            out.extend(&p.d[tag..value]);
            match put {
                Some(Put::Bool(b)) => out.push(b as u8),
                None => out.push(p.d[value]),
                _ => return Err(format!("{name} is on/off")),
            }
            out.extend(&p.d[value + 1..p.pos]);
            continue;
        }
        let mut inner = String::new();
        match ty.as_str() {
            "StructProperty" => {
                inner = p.fstring()?;
                p.take(16)?;
            }
            "ByteProperty" | "EnumProperty" | "ArrayProperty" | "SetProperty" => {
                p.fstring()?;
            }
            "MapProperty" => {
                p.fstring()?;
                p.fstring()?;
            }
            _ => {}
        }
        p.guid()?;
        let start = p.pos;
        let own_form = inner == "Guid" || NATIVE.iter().any(|n| n.0 == inner);
        let value = match (put, ty.as_str()) {
            (None, "StructProperty") if !own_form => {
                let mut v = Vec::new();
                rewrite_list(p, &here, with, &mut v)?;
                if p.pos != start + size {
                    return Err(format!("{name} has another size"));
                }
                v
            }
            (None, _) => p.take(size)?.to_vec(),
            (Some(put), _) => {
                p.take(size)?;
                // A byte longer than one is an enumerator's name.
                let kind = if matches!(ty.as_str(), "NameProperty" | "EnumProperty") || (ty == "ByteProperty" && size > 4) { Some(Kind::Str) } else { P::kind_of(&ty) };
                match (put, kind) {
                    (Put::Bytes(b), _) if inner == "Guid" && size == b.len() => b,
                    (Put::Text(t), Some(Kind::Str)) => fstring_bytes(&t),
                    (Put::Int(n), Some(k)) if !matches!(k, Kind::Str) => encode(k, &Value::from(n))?,
                    _ => return Err(problem!(Kind, fmt "{name} is another kind of value")),
                }
            }
        };
        out.extend((value.len() as i32).to_le_bytes());
        out.extend(&p.d[tag..start]);
        out.extend(value);
    }
}

/// A whole new property for Palworld character field `f`, holding `v`.
fn new_field(f: usize, early: bool, v: &Value) -> Result<Vec<u8>, String> {
    let (ty, len) = pal::property_type(f, early);
    let value = match ty {
        "ByteProperty" => encode(Kind::U8, v)?,
        "IntProperty" if pal::FIELDS[f].1 == pal::Width::Small => (int_in(v, 0, 255, "This number")? as i32).to_le_bytes().to_vec(),
        "IntProperty" => encode(Kind::I32, v)?,
        "Int64Property" => encode(Kind::I64, v)?,
        _ => encode(Kind::U16, v)?,
    };
    debug_assert_eq!(value.len(), len);
    let mut out = fstring_bytes(pal::FIELDS[f].0);
    out.extend(fstring_bytes(ty));
    out.extend((len as i32).to_le_bytes());
    out.extend(0i32.to_le_bytes());
    if ty == "ByteProperty" {
        out.extend(fstring_bytes("None"));
    }
    out.push(0); // no property GUID
    out.extend(value);
    Ok(out)
}

impl Backend for GvasBackend {
    fn read_only_reason(&self, view: &Value, _ptr: &str) -> Option<String> {
        if self.hash.is_none() && view.get("IntFacts").is_some() && view.pointer(painkiller::HASH).is_some() {
            return Some(crate::i18n::tr(FACTS_LOCKED).to_string());
        }
        commander_checksum(view).then(|| crate::i18n::tr(COMMANDER_LOCKED).to_string())
    }
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        let mut size_delta: HashMap<usize, i64> = HashMap::new();
        let mut added = 0;
        for (id, v) in changes {
            let l = &self.leaves[*id];
            if let (Kind::Add(i), Some(a)) = (l.kind, &self.adder) {
                let n = a.amount(i as usize, v)?;
                if n > 0 {
                    let entry = a.element(&self.raw, i as usize, n, added)?;
                    let seen = a.unseen(i as usize).map(fstring_bytes);
                    for (spot, bytes) in [(Some(&a.list), Some(entry)), (a.seen.as_ref(), seen)] {
                        let (Some(spot), Some(bytes)) = (spot, bytes) else { continue };
                        for &s in spot.sizes.iter() {
                            *size_delta.entry(s).or_default() += bytes.len() as i64;
                        }
                        *size_delta.entry(spot.count_at).or_default() += 1;
                        p.add(spot.end, spot.end, bytes);
                    }
                    added += 1;
                }
                continue;
            }
            if let (Kind::AddName(i), Some(a)) = (l.kind, &self.name_adder) {
                if v.as_bool().ok_or(problem!(OnOff))? {
                    let (list, id) = a.items[i as usize];
                    let (spot, bytes) = (&a.lists[list].1, add::entry_bytes(id));
                    for &s in spot.sizes.iter() {
                        *size_delta.entry(s).or_default() += bytes.len() as i64;
                    }
                    *size_delta.entry(spot.count_at).or_default() += 1;
                    p.add(spot.end, spot.end, bytes);
                }
                continue;
            }
            let bytes = encode(l.kind, v)?;
            let delta = bytes.len() as i64 - (l.end - l.start) as i64;
            if delta != 0 {
                for &s in l.sizes.iter() {
                    *size_delta.entry(s).or_default() += delta;
                }
            }
            // A passive slot filled or emptied: its list has one name more or less.
            if let (Some(count), Kind::Passive(was)) = (l.count, l.kind) {
                let now = v.as_str().is_some_and(|s| !s.is_empty());
                if now != was {
                    *size_delta.entry(count).or_default() += if now { 1 } else { -1 };
                }
            }
            p.add(l.start, l.end, bytes);
        }
        for (off, delta) in size_delta {
            let old = i32::from_le_bytes(self.raw[off..off + 4].try_into().unwrap()) as i64;
            let new = i32::try_from(old + delta).map_err(|_| "property too large")?;
            p.add(off, off + 4, new.to_le_bytes().to_vec());
        }
        if let (Some((start, end)), false) = (self.hash, changes.is_empty()) {
            let hash = painkiller::hash(view).ok_or("the save's hash can't be worked out")?;
            p.add(start, end, fstring_bytes(&hash));
        }
        let out = p.apply(&self.raw)?;
        // The Plucky Squire keeps what its header shows in the packed game state too.
        if is_plucky(&self.raw) { super::plucky::follow(&self.raw, out) } else { Ok(out) }
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        let l = &self.leaves[leaf];
        match l.kind {
            Kind::F32 => crate::tree::round_f32(v),
            // As it will be written, and so read again. The save's own number stays as it is.
            Kind::JsonNumber(true) => {
                let number = |b: &[u8]| serde_json::from_slice::<Value>(b).ok();
                if number(&self.raw[l.start..l.end]).as_ref() == Some(&v) {
                    return v;
                }
                encode(l.kind, &v).ok().and_then(|b| number(&b)).unwrap_or(v)
            }
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let kind = self.leaves[leaf].kind;
        if let (Kind::Enum, Some(s)) = (kind, v.as_str()) {
            if !self.choices(leaf, &Value::Null).is_some_and(|l| l.iter().any(|x| x == s)) {
                return Err(problem!(PickOne).into());
            }
        }
        if let (Kind::Add(i), Some(a)) = (kind, &self.adder) {
            return a.amount(i as usize, v).map(|_| ());
        }
        if let Kind::AddName(_) = kind {
            return v.as_bool().map(|_| ()).ok_or_else(|| problem!(OnOff).into());
        }
        encode(kind, v).map(|_| ())
    }

    /// Passive skills stay packed at the front of their list: emptying one moves the ones after
    /// it up, and a name put in a later empty slot moves to the first empty one.
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let Some(list) = self.passive_lists.get(&leaf) else { return vec![] };
        let Some(Value::Array(a)) = view.pointer(list) else { return vec![] };
        let mut packed: Vec<Value> = a.iter().filter(|v| v.as_str().is_some_and(|s| !s.is_empty())).cloned().collect();
        packed.resize(a.len(), Value::String(String::new()));
        packed.into_iter().enumerate().map(|(i, v)| (format!("{list}/{i}"), v)).collect()
    }

    fn choices(&self, leaf: usize, _view: &Value) -> Option<std::sync::Arc<Vec<String>>> {
        if matches!(self.leaves[leaf].kind, Kind::Enum) {
            let l = &self.leaves[leaf];
            let was = P::text_at(&self.raw, l.start)?;
            return self.enums.get(enum_of(&was)).cloned();
        }
        static IDS: std::sync::OnceLock<std::sync::Arc<Vec<String>>> = std::sync::OnceLock::new();
        matches!(self.leaves[leaf].kind, Kind::Passive(_))
            .then(|| IDS.get_or_init(|| std::sync::Arc::new(std::iter::once(String::new()).chain(pal::passives().iter().map(|p| p.0.to_string())).collect())).clone())
    }

    fn reshapes(&self, leaf: usize) -> bool {
        matches!(self.leaves[leaf].kind, Kind::Add(_) | Kind::AddName(_))
    }

    fn offered(&self) -> Vec<String> {
        vec![add::VIEW.to_string()]
    }
    fn sums_up(&self) -> bool {
        self.hash.is_some()
    }
    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        if let Some(a) = &self.name_adder {
            let adds = changes.iter().filter_map(|(id, v)| match self.leaves[*id].kind {
                Kind::AddName(i) if v == &Value::Bool(true) => Some(i as usize),
                _ => None,
            });
            let adds: Vec<usize> = adds.collect();
            return (!adds.is_empty()).then(|| a.agrees(view, &adds, other));
        }
        let a = self.adder.as_ref()?;
        let adds = changes.iter().filter_map(|(id, v)| match self.leaves[*id].kind {
            Kind::Add(i) => Some((i as usize, a.amount(i as usize, v).ok()?)),
            _ => None,
        });
        let adds: Vec<(usize, i64)> = adds.filter(|a| a.1 > 0).collect();
        (!adds.is_empty()).then(|| a.agrees(view, &adds, other))
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// Is this a save of `plucky::KIND`? Its class name stands in the file's header.
fn is_plucky(d: &[u8]) -> bool {
    crate::fmt::find_bytes(&d[..d.len().min(8192)], b"GameSlotSave\0").is_some()
}

/// Values between checks of the budget and the Cancel button.
const CHECK_EVERY: usize = 4096;

/// A save whose tree wouldn't fit in the free memory is left to the hex view and Value search.
const TOO_BIG: &str = "too big for the tree view";

thread_local! {
    /// Palworld characters are read as properties; turned off for a world too big for that.
    static PAL_CHARACTERS: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    parse_shared(d, None)
}

/// Reads a save that is handed over rather than borrowed, so that the editor keeps it without
/// a copy (a Palworld world unpacks to hundreds of megabytes). The bytes come back when they
/// aren't an Unreal save this reader can open.
pub fn parse_owned(d: Vec<u8>) -> Result<TreeDoc, Vec<u8>> {
    let own = Arc::new(d);
    let r = parse_shared(&own, Some(&own));
    match r {
        Ok(t) => Ok(t),
        Err(_) => Err(Arc::try_unwrap(own).unwrap_or_else(|a| a.as_ref().clone())),
    }
}

fn parse_shared(d: &[u8], own: Option<&Arc<Vec<u8>>>) -> Result<TreeDoc, String> {
    // A Palworld world with more characters than the memory holds as values still opens,
    // with the characters left as bytes (as before they were read).
    let first = match parse_checked(d, own) {
        Err(e) if e == TOO_BIG && crate::fmt::find_bytes(d, b"CharacterSaveParameterMap").is_some() => {
            PAL_CHARACTERS.with(|c| c.set(false));
            let r = parse_checked(d, own);
            PAL_CHARACTERS.with(|c| c.set(true));
            r
        }
        r => r,
    };
    match first {
        Err(e) if e == TOO_BIG => {
            crate::progress::note_too_big(d.len());
            Err(e)
        }
        r => r,
    }
}

/// The result of a second way of reading: the first reading's error is the one reported
/// when both fail, except that running out of memory or Cancel is always reported as such.
fn retry(first: Result<TreeDoc, String>, second: impl FnOnce() -> Result<TreeDoc, String>, e: String) -> Result<TreeDoc, String> {
    let stop = |r: &Result<TreeDoc, String>| matches!(r, Err(x) if x == TOO_BIG || x == "cancelled");
    let r = if first.is_ok() || stop(&first) { first } else { second() };
    if stop(&r) || r.is_ok() {
        r
    } else {
        Err(e)
    }
}

fn parse_checked(d: &[u8], own: Option<&Arc<Vec<u8>>>) -> Result<TreeDoc, String> {
    match parse_as(d, false, 0, own) {
        Err(e) if e == TOO_BIG || e == "cancelled" => Err(e),
        Err(e) if e.contains("unexpected data after properties") => retry(parse_as(d, true, 0, own), || parse_as_magic(d, false, 0, b"GVAS", true, own), e),
        // Mortal Shell (UE 4.25) puts an 8-byte timestamp between the class name and the
        // properties; Wandering Sword (UE 4.26) a 4-byte zero.
        Err(e) => retry(parse_as(d, false, 8, own), || parse_as(d, false, 4, own), e),
        r => r,
    }
}

/// `sections`: the properties are several lists one after another (Ace Combat 8 packs its
/// save that way), each shown as "Section n".
fn parse_as(d: &[u8], sections: bool, stamp: usize, own: Option<&Arc<Vec<u8>>>) -> Result<TreeDoc, String> {
    parse_as_magic(d, sections, stamp, b"GVAS", false, own)
}

/// SaveExtension slot files (Atomic Heart) start with the number 1 where `GVAS` would be.
#[cfg(any(test, feature = "testing"))]
pub fn parse_slot(d: &[u8]) -> Result<TreeDoc, String> {
    parse_as_magic(d, false, 0, &[1, 0, 0, 0], false, None)
}

/// The document of a file that was read to its end.
fn document(mut p: P, props: Map<String, Value>, name: String, raw: Arc<Vec<u8>>, rule: Option<&'static add::Rule>, names: Option<&'static add::NameRule>) -> TreeDoc {
    let mut view = Value::Object(props);
    // The packed state changes its length with the values in it, so no length is shown.
    if name == super::plucky::KIND {
        if let Some(data) = view.pointer_mut("/ActiveState/Data") {
            *data = Value::String("<compressed Unreal data>".into());
        }
    }
    let mut enums: HashMap<String, Vec<String>> = HashMap::new();
    // A screen shows names as what they are; without one, the player may change them.
    if !p.names.is_empty() && !base::screens::any(&name, &view) {
        for (ptr, id) in p.names {
            if matches!(p.leaves[id].kind, Kind::Enum) {
                let s = view.pointer(&ptr).and_then(Value::as_str).unwrap_or_default();
                let known = enums.entry(enum_of(s).to_string()).or_default();
                if let Err(at) = known.binary_search_by(|x| x.as_str().cmp(s)) {
                    known.insert(at, s.to_string());
                }
            }
            p.editable.push((ptr, id));
        }
    } else {
        // An added item gives its empty place a type, and a car can get another body, engine or part.
        p.editable.extend(p.names.into_iter().filter(|(ptr, _)| super::trials_of_mana::is_item_type(&name, ptr) || super::txr_names::is_car_part(&name, ptr)));
        if view.pointer(super::txr_names::CARS).is_some() {
            enums.insert("EVehicleTuneLevel".into(), (0..=9).map(super::txr_names::level_text).collect());
        }
    }
    let adder = rule.and_then(|r| {
        let list = p.spots.remove(r.list)??;
        let seen = r.seen.and_then(|s| p.spots.remove(s)?);
        let (a, shown, places) = add::Adder::new(&raw, r, &view, list, seen)?;
        for (i, (group, name)) in places.iter().enumerate() {
            p.editable.push((child(&child(&child("", add::VIEW), group), name), p.leaves.len()));
            p.leaves.push(Leaf { start: a.list.end, end: a.list.end, kind: Kind::Add(i as u32), sizes: a.list.sizes.clone(), count: None });
        }
        view.as_object_mut()?.insert(add::VIEW.into(), shown);
        Some(Arc::new(a))
    });
    let name_adder = names.and_then(|r| {
        let (a, shown, places) = add::NameAdder::new(r, &view, |ptr| p.spots.remove(ptr)?)?;
        for (i, ((group, name), item)) in places.iter().zip(&a.items).enumerate() {
            let spot = &a.lists[item.0].1;
            p.editable.push((child(&child(&child("", add::VIEW), group), name), p.leaves.len()));
            p.leaves.push(Leaf { start: spot.end, end: spot.end, kind: Kind::AddName(i as u32), sizes: spot.sizes.clone(), count: None });
        }
        view.as_object_mut()?.insert(add::VIEW.into(), shown);
        Some(Arc::new(a))
    });
    // A hash the editor works out is written again, never edited.
    let hash = p.editable.iter().position(|e| painkiller::is(&name) && e.0 == painkiller::HASH).map(|at| p.editable.remove(at).1);
    let hash = hash.filter(|_| painkiller::sound(&view)).map(|id| (p.leaves[id].start, p.leaves[id].end));
    let locked = commander_checksum(&view) || painkiller::is(&name) && hash.is_none();
    if locked {
        p.editable.clear();
    }
    let editable: crate::pointers::PtrMap = p.editable.into_iter().collect();
    let enums = Arc::new(enums.into_iter().map(|(k, v)| (k, Arc::new(v))).collect());
    let backend = GvasBackend { raw, leaves: p.leaves, passive_lists: p.passive_lists, enums, adder, name_adder, hash };
    let mut doc = TreeDoc::new(view, editable, name, Box::new(backend));
    if locked {
        doc.note = Some(if painkiller::is(&doc.kind_name) { FACTS_LOCKED } else { COMMANDER_LOCKED }.into());
    }
    doc
}

const FACTS_LOCKED: &str = crate::i18n::tx("This save has a checksum from the game that the editor can't work out again, so it opens for viewing only.");
const COMMANDER_LOCKED: &str = crate::i18n::tx("This commander file has a checksum from the game that the editor can't work out again, so it opens for viewing only.");

/// Ready or Not writes `GameChecksum` into some commander files and leaves it out of others.
/// Its value differs from file to file, and no common sum over any part of the file gives it,
/// so a file that has one isn't changed.
fn commander_checksum(view: &Value) -> bool {
    view.get("GameChecksum").is_some() && view.get("Campaign").is_some()
}

/// Milestone's racing games (Ride, MotoGP, Supercross) write `mgvs` where other games have `GVAS`.
/// Some follow the class name with a version and the time of saving.
pub fn parse_milestone(d: &[u8]) -> Result<TreeDoc, String> {
    [0, 16, 20].iter().find_map(|&stamp| parse_as_magic(d, false, stamp, MILESTONE, true, None).ok()).ok_or_else(|| problem!(OtherFile, "not a Milestone save").into())
}

pub const MILESTONE: &[u8] = b"mgvs";

/// Whether the name and the type of a property come first.
pub fn starts_with_property(d: &[u8]) -> bool {
    let text = |at: usize| {
        let n = u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize;
        let s = d.get(at + 4..at + 4 + n)?;
        (n > 2 && n < 64 && s[n - 1] == 0 && s[..n - 1].iter().all(u8::is_ascii_graphic)).then_some((s, at + 4 + n))
    };
    text(0).and_then(|(_, at)| text(at)).is_some_and(|(kind, _)| kind.ends_with(b"Property\0"))
}

/// A property list with nothing in front of it but the number 1: Bus Simulator 18 (an unfinished
/// `None` list ends it) and, with -1 after the 1, the save objects of Unreal Engine 3 games.
pub fn parse_bare(d: &[u8]) -> Result<TreeDoc, String> {
    let (at, dialect, name) = match d {
        [1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, ..] => (8, Dialect::Unreal3, "Unreal Engine 3 save"),
        [1, 0, 0, 0, ..] => (4, Dialect::Plain, "Unreal Engine properties"),
        // The Pathless: the list from the first byte on.
        _ if starts_with_property(d) => (0, Dialect::Plain, "Unreal Engine properties"),
        _ => return Err(problem!(OtherFile, "not a property list").into()),
    };
    let stopped = std::cell::Cell::new(None);
    let mut p = P::new(d, at, &stopped);
    p.dialect = dialect;
    let props = p.props("", &[], None)?;
    if props.is_empty() || d[p.pos..].iter().any(|&b| b != 0) || d.len() - p.pos > 16 {
        return Err(problem!(Layout, "unexpected data after properties").into());
    }
    Ok(document(p, props, name.to_string(), Arc::new(d.to_vec()), None, None))
}

/// Saves with a head of their own instead of `GVAS`: Banishers: Ghosts of New Eden and Tempest Rising.
pub fn parse_headed(d: &[u8]) -> Result<TreeDoc, String> {
    let stopped = std::cell::Cell::new(None);
    let mut p = P::new(d, 0, &stopped);
    // The kind of save, the version and the engine; the property list follows.
    if d.starts_with(b"@DNESAV@\x04\0\0\0\0\0\0\0") {
        p.pos = 16;
        let class = p.fstring()?;
        p.take(4)?;
        if !p.fstring()?.starts_with("5.0") {
            return Err(problem!(Layout, "a different engine").into());
        }
        p.lwc = true;
        let props = p.props("", &[], None)?;
        if props.is_empty() || d[p.pos..] != [0; 4] {
            return Err(problem!(Layout, "unexpected data after properties").into());
        }
        return Ok(document(p, props, format!("Unreal Engine save ({class})"), Arc::new(d.to_vec()), None, None));
    }
    // Versions like those of `GVAS`, then the profile's class, size and properties.
    if d.starts_with(b"GDVS\x01\0\0\0") {
        p.pos = 16;
        let engine = p.take(10)?;
        p.full_types = (engine[0], engine[2]) >= (5, 4);
        p.lwc = true;
        if !p.full_types || p.fstring()? != "UE5" || p.i32()? != 3 {
            return Err(problem!(Layout, "a different engine").into());
        }
        p.dialect = Dialect::Tempest;
        let versions = p.count()?;
        p.take(versions.saturating_mul(20))?;
        let class = p.fstring()?;
        let size_at = p.pos;
        let size = p.count()?;
        let end = p.pos.checked_add(size).filter(|&e| e <= d.len()).ok_or(problem!(CutOff, "the properties run past the end"))?;
        if p.u8()? != 0 {
            return Err(problem!(Layout, "a different layout").into());
        }
        let props = p.props("", &[size_at], Some(end))?;
        if props.is_empty() || p.pos > end || d[p.pos..] != [0; 8] || end != d.len() - 4 {
            return Err(problem!(Layout, "unexpected data after properties").into());
        }
        let short = class.rsplit('.').next().unwrap_or_default().to_string();
        return Ok(document(p, props, format!("Unreal Engine save ({short})"), Arc::new(d.to_vec()), None, None));
    }
    Err(problem!(Missing, "no such head").into())
}

/// `Player.sav` of the Easy Multi Save plugin (Of Ash and Steel): the size of all that follows,
/// where the player stands and looks, the player's property list behind its size, then the
/// character's components (a name with every letter moved down by one, a transform, the size and
/// the property list) and the name of the level. Unreal 5 games keep doubles, and the body the
/// player moves in a second set of the same after the first (SurrounDead).
pub fn parse_multi_save(d: &[u8]) -> Result<TreeDoc, String> {
    const BODY: &str = "Body";
    let bad = || "not an Easy Multi Save player".to_string();
    if d.len() < 128 || d.len() > 1 << 26 || u32::from_le_bytes([d[0], d[1], d[2], d[3]]) as usize != d.len() - 4 {
        return Err(bad());
    }
    let stopped = std::cell::Cell::new(None);
    // The plugin's other files are one list behind its own size (SurrounDead).
    if u32::from_le_bytes([d[4], d[5], d[6], d[7]]) as usize == d.len() - 8 {
        let mut p = P::new(d, 8, &stopped);
        p.lwc = true;
        let props = p.props("", &[0, 4], Some(d.len()))?;
        if props.is_empty() || d.len() < p.pos || d.len() - p.pos > 4 || d[p.pos..].iter().any(|&b| b != 0) {
            return Err(bad());
        }
        return Ok(document(p, props, "Easy Multi Save data".to_string(), Arc::new(d.to_vec()), None, None));
    }
    fn part(p: &mut P, ptr: &str) -> Result<Map<String, Value>, String> {
        let at = p.pos;
        let end = usize::try_from(p.i32()?).ok().and_then(|n| p.pos.checked_add(n)).filter(|&e| e <= p.d.len());
        let end = end.ok_or(problem!(CutOff, "a part runs past the end"))?;
        let props = p.props(ptr, &[0, at], Some(end))?;
        // Four or eight zeros can follow the list.
        if end < p.pos || end - p.pos > 8 || p.d[p.pos..end].iter().any(|&b| b != 0) {
            return Err(problem!(Layout, "unexpected data after properties").into());
        }
        p.pos = end;
        Ok(props)
    }
    /// A property list and the components after it.
    fn whole(p: &mut P, ptr: &str, transform: usize) -> Result<Map<String, Value>, String> {
        let mut view = part(p, ptr)?;
        for _ in 0..p.count()? {
            let n = p.count()?;
            let name: String = p.take(n)?.iter().map(|&b| char::from(b.wrapping_add(1))).collect();
            if name.is_empty() || name.len() > 256 || view.contains_key(&name) {
                return Err("a component without a name of its own".into());
            }
            p.take(transform)?;
            let props = part(p, &child(ptr, &name))?;
            view.insert(name, Value::Object(props));
        }
        Ok(view)
    }
    let mut p = P::new(d, 4 + 44, &stopped);
    let mut view = whole(&mut p, "", 40);
    if view.is_err() {
        p = P::new(d, 4 + 24, &stopped);
        p.lwc = true;
        view = whole(&mut p, "", 80);
        if let Ok(v) = &mut view {
            if v.contains_key(BODY) {
                return Err(bad());
            }
            p.take(48)?;
            v.insert(BODY.into(), Value::Object(whole(&mut p, &child("", BODY), 80)?));
        }
    }
    if p.take(8)? != [0; 8] || !p.fstring()?.starts_with('/') || p.pos != d.len() {
        return Err(bad());
    }
    Ok(document(p, view?, "Easy Multi Save player".to_string(), Arc::new(d.to_vec()), None, None))
}

/// `tail_ok`: bytes after the properties (Maneater's world actors) are kept as they are.
fn parse_as_magic(d: &[u8], sections: bool, stamp: usize, magic: &[u8], tail_ok: bool, own: Option<&Arc<Vec<u8>>>) -> Result<TreeDoc, String> {
    let stopped = std::cell::Cell::new(None);
    let r = parse_body(d, sections, stamp, magic, tail_ok, &stopped, own);
    match stopped.get() {
        Some(Stop::TooBig) => Err(TOO_BIG.into()),
        Some(Stop::Cancelled) => Err("cancelled".into()),
        None => r,
    }
}

fn parse_body(d: &[u8], sections: bool, stamp: usize, magic: &[u8], tail_ok: bool, stopped: &std::cell::Cell<Option<Stop>>, own: Option<&Arc<Vec<u8>>>) -> Result<TreeDoc, String> {
    let mut p = P::new(d, 0, stopped);
    if p.take(4)? != magic {
        return Err(problem!(OtherFile, "not GVAS").into());
    }
    let save_version = p.i32()?;
    let package = p.i32()?; // UE4 package version
    p.no_guid = (1..503).contains(&package);
    p.untyped_maps = (1..509).contains(&package);
    // UE5 package version (some UE4.25 games write save version 3 without it: the engine
    // major version, 4, follows directly instead).
    if save_version >= 3 && !matches!(p.d.get(p.pos..p.pos + 2), Some(&[4, 0])) {
        p.i32()?;
    }
    let engine = p.take(10)?; // engine major/minor/patch + changelist
    let (major, minor) = (u16::from_le_bytes([engine[0], engine[1]]), u16::from_le_bytes([engine[2], engine[3]]));
    p.full_types = (major, minor) >= (5, 4);
    if magic == MILESTONE {
        p.dialect = Dialect::Milestone;
    }
    p.lwc = major >= 5;
    p.fstring()?; // branch
    // Save version 1 (UE 4.9 to 4.11) has no list of custom versions. Milestone's games write
    // version 0 and do have one.
    if save_version != 1 {
        p.i32()?; // custom version format
        let n = p.i32()?;
        if !(0..10_000).contains(&n) {
            return Err(problem!(Damaged, "bad custom version count").into());
        }
        p.take((n as usize).saturating_mul(20))?;
    }
    let class = p.fstring()?;
    p.pal = class.starts_with("/Script/Pal.") && PAL_CHARACTERS.with(|c| c.get());
    p.pal_world = class == "/Script/Pal.PalWorldSaveGame";
    let short = class.rsplit('.').next().unwrap_or(&class).to_string();
    p.nested = NESTED.contains(&short.as_str());
    p.nested_at = NESTED_AT.iter().find(|n| n.0 == short).map(|n| n.1);
    p.bloodstained = short == bloodstained::CLASS;
    p.packed = packed_for(&class);
    let rule = add::rule(&short).filter(|_| !p.full_types);
    if let Some(r) = rule {
        p.spots = std::iter::once(r.list).chain(r.seen).map(|l| (l, None)).collect();
    }
    let names = add::name_rule(&short).filter(|_| !p.full_types);
    if let Some(r) = names {
        p.spots.extend(r.lists.iter().map(|l| (l.0, None)));
    }
    // Abiotic Factor puts its own version and the size of the rest first; its world saves
    // name that version.
    let mut outer = vec![];
    if class.starts_with("/Game/Blueprints/Saves/Abiotic_") {
        const NAMED: &[u8] = b"\x11\0\0\0ABF_SAVE_VERSION\0";
        if p.d[p.pos..].starts_with(NAMED) {
            p.take(NAMED.len() + 4)?;
        }
        if p.d[p.pos..].starts_with(&[1, 0, 0, 0]) {
            p.take(4)?;
            outer.push(p.pos);
            if p.count()? != d.len() - p.pos {
                return Err(problem!(Layout, "unexpected data after properties").into());
            }
        }
    }
    if p.full_types {
        p.u8()?; // flags byte after the class name (0)
    }
    if stamp > 0 {
        p.take(stamp)?;
    }
    let props = if sections {
        let mut out = Map::new();
        while p.pos < d.len() {
            let key = format!("Section {}", out.len() + 1);
            let m = p.props(&child("", &key), &[], None)?;
            out.insert(key, Value::Object(m));
        }
        out
    } else {
        p.props("", &outer, None)?
    };
    let mut props = props;
    if p.full_types && d.len() - p.pos > 16 && d[p.pos..].iter().any(|&b| b != 0) {
        // Some UE 5 games (Mortal Shell II) follow the properties with a counted list of
        // save objects, each a class, a GUID and its own property list.
        let (pos, leaves) = (p.pos, p.leaves.len());
        let named: Option<Vec<String>> = (class == "/Script/TtSaveSystem.TtSaveGame")
            .then(|| props.get("SaveData")?.as_array()?.iter().map(|o| Some(o.pointer("/ClassName/AssetName")?.as_str()?.to_string())).collect())
            .flatten();
        let mut tt = false;
        let objects = match named {
            Some(names) => p.tt_objects(&names).inspect(|_| tt = true),
            None => p.save_objects(),
        };
        match objects {
            Ok(objs) => {
                if tt {
                    // The list says which objects follow, so it stays as it is.
                    for list in [&mut p.editable, &mut p.names] {
                        list.retain(|(ptr, _)| !ptr.starts_with("/SaveData/"));
                    }
                }
                props.insert("SaveObjects".to_string(), Value::Object(objs));
            }
            Err(_) => {
                p.pos = pos;
                p.forget_from(leaves);
            }
        }
    }
    if magic == MILESTONE {
        // A career file has no properties of its own: the whole career is an object after them.
        let (pos, leaves) = (p.pos, p.leaves.len());
        let career = (|| {
            p.i32()?;
            let at = p.pos;
            let class = p.object_class()?;
            p.pos = at;
            Ok::<_, String>((p.whole_object(&child("", &class), &[])?, class))
        })();
        match career {
            Ok((v, class)) if !props.contains_key(&class) => {
                props.insert(class, v);
            }
            _ => {
                p.pos = pos;
                p.forget_from(leaves);
            }
        }
    }
    let trailing = d.len() - p.pos;
    // Wandering Sword (the 4-byte header variant) follows its properties with its own
    // binary records; they are kept byte for byte.
    if trailing > 16 && stamp != 4 && !tail_ok && d[p.pos..].iter().any(|&b| b != 0) {
        return Err(problem!(Layout, fmt "unexpected data after properties ({trailing} bytes)"));
    }
    // Fields a Palworld save left out are written the way its other characters' are.
    let early = p.pal_early.unwrap_or(false);
    for l in &mut p.leaves {
        if let Kind::NewField(f, _) = l.kind {
            l.kind = Kind::NewField(f, early);
        }
    }
    let raw = own.cloned().unwrap_or_else(|| Arc::new(d.to_vec()));
    let name = if short.is_empty() { "Unreal Engine save".to_string() } else { format!("Unreal Engine save ({short})") };
    if outcast::is(&class) {
        outcast::lift(&mut p, &mut props);
    }
    if short == crash4::CLASS {
        crash4::lift(&mut p, &mut props);
    }
    let mut doc = document(p, props, name, raw, rule, names);
    if outcast::is(&class) {
        outcast::finish(&mut doc);
    }
    if short == crash4::CLASS {
        crash4::finish(&mut doc);
    }
    if short == super::trials_of_mana::CLASS {
        doc.rule(Arc::new(super::trials_of_mana::Bag));
    }
    if short == bloodstained::CLASS {
        bloodstained::finish(&mut doc);
    }
    if short == stray::CLASS {
        stray::finish(&mut doc);
    }
    Ok(doc)
}

#[cfg(any(test, feature = "testing"))]
pub mod tests;

#[cfg(test)]
mod research {
    /// Research: why a GVAS file doesn't parse (SAVE_EDITOR_GVAS = file).
    #[test]
    #[ignore]
    fn gvas_error() {
        let Ok(f) = std::env::var("SAVE_EDITOR_GVAS") else { return };
        match super::parse(&std::fs::read(f).unwrap()) {
            Ok(t) => println!("OK {}", t.kind_name),
            Err(e) => println!("ERR {e}"),
        }
    }
}


#[cfg(test)]
mod research_slot {
    #[test]
    #[ignore]
    fn slot_error() {
        let Ok(f) = std::env::var("SAVE_EDITOR_SLOT") else { return };
        match super::parse_slot(&std::fs::read(f).unwrap()) {
            Ok(t) => println!("OK {}", t.kind_name),
            Err(e) => println!("ERR {e}"),
        }
    }
}

#[cfg(test)]
mod old_engine_tests {
    fn text(d: &mut Vec<u8>, s: &str) {
        d.extend((s.len() as i32 + 1).to_le_bytes());
        d.extend(s.as_bytes());
        d.push(0);
    }

    /// UE 4.9 to 4.11: save version 1 has no custom versions, and tags have no GUID flag.
    #[test]
    fn a_save_of_the_first_version_is_read() {
        let mut d = b"GVAS".to_vec();
        d.extend(1i32.to_le_bytes());
        d.extend(482i32.to_le_bytes());
        d.extend([4, 0, 10, 0, 0, 0, 0, 0, 0, 0]);
        text(&mut d, "++UE4+Release-4.10");
        text(&mut d, "ExampleSaveGame");
        text(&mut d, "Gold");
        text(&mut d, "IntProperty");
        d.extend(4i32.to_le_bytes());
        d.extend(0i32.to_le_bytes());
        d.extend(250i32.to_le_bytes());
        text(&mut d, "None");
        d.extend(0i32.to_le_bytes());
        let t = super::parse(&d).unwrap();
        assert_eq!(t.view["Gold"], 250);
        assert_eq!(t.to_bytes().unwrap(), d);
    }

    /// Before package 509 (UE 4.14) a map's tag doesn't name its key and value types.
    #[test]
    fn a_map_without_type_names_is_read() {
        for package in [504, 508] {
            map_without_type_names(package);
        }
    }

    fn map_without_type_names(package: i32) {
        let mut body = Vec::new();
        body.extend([0u8; 4]);
        body.extend(1i32.to_le_bytes());
        text(&mut body, "ACH_COLLECTOR");
        text(&mut body, "Cur");
        text(&mut body, "UInt32Property");
        body.extend(4i32.to_le_bytes());
        body.extend(0i32.to_le_bytes());
        body.push(0);
        body.extend(33u32.to_le_bytes());
        text(&mut body, "None");
        let mut d = b"GVAS".to_vec();
        d.extend(1i32.to_le_bytes());
        d.extend(package.to_le_bytes());
        d.extend([4, 0, 12, 0, 0, 0, 0, 0, 0, 0]);
        text(&mut d, "++UE4+Release-4.12");
        text(&mut d, "ExampleSaveGame");
        text(&mut d, "Achievements");
        text(&mut d, "MapProperty");
        d.extend((body.len() as i32).to_le_bytes());
        d.extend(0i32.to_le_bytes());
        d.push(0);
        d.extend(&body);
        text(&mut d, "None");
        d.extend(0i32.to_le_bytes());
        let mut t = super::parse(&d).unwrap();
        assert_eq!(t.view["Achievements"]["ACH_COLLECTOR"]["Cur"], 33);
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Achievements/ACH_COLLECTOR/Cur", 40.into()).unwrap();
        assert_eq!(super::parse(&t.to_bytes().unwrap()).unwrap().view["Achievements"]["ACH_COLLECTOR"]["Cur"], 40);
    }
}
