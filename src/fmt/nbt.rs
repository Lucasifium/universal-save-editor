//! Minecraft NBT: Java Edition (big-endian, usually gzipped — `level.dat`,
//! `playerdata/*.dat`) and Bedrock Edition (little-endian, `level.dat` with an
//! 8-byte header). Parsed into typed tags and written back exactly; a file is only
//! accepted if re-writing it unchanged reproduces it byte-for-byte.

use crate::tree::{child, int_in, num, unique_key, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub mod slots;
use slots::{Slots, Stack, SECTION};

#[derive(Clone, Debug, PartialEq)]
enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<i8>),
    String(String),
    List(u8, Vec<Tag>),
    Compound(Vec<(String, Tag)>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl Tag {
    fn id(&self) -> u8 {
        match self {
            Tag::Byte(_) => 1,
            Tag::Short(_) => 2,
            Tag::Int(_) => 3,
            Tag::Long(_) => 4,
            Tag::Float(_) => 5,
            Tag::Double(_) => 6,
            Tag::ByteArray(_) => 7,
            Tag::String(_) => 8,
            Tag::List(..) => 9,
            Tag::Compound(_) => 10,
            Tag::IntArray(_) => 11,
            Tag::LongArray(_) => 12,
        }
    }
}

struct R<'a> {
    d: &'a [u8],
    pos: usize,
    le: bool,
}

macro_rules! rd {
    ($self:ident, $t:ty) => {{
        const N: usize = std::mem::size_of::<$t>();
        let b: [u8; N] = $self.take(N)?.try_into().unwrap();
        if $self.le { <$t>::from_le_bytes(b) } else { <$t>::from_be_bytes(b) }
    }};
}

impl R<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.d.len()).ok_or(problem!(CutOff, "unexpected end of data"))?;
        let s = &self.d[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    fn len(&mut self) -> Result<usize, String> {
        let n = rd!(self, i32);
        if n < 0 || n as usize > self.d.len() {
            return Err(problem!(Damaged, "bad length").into());
        }
        Ok(n as usize)
    }
    fn string(&mut self) -> Result<String, String> {
        let n = rd!(self, u16) as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| problem!(Damaged, "invalid text").to_string())
    }
    fn payload(&mut self, id: u8, depth: usize) -> Result<Tag, String> {
        if depth > 512 {
            return Err(problem!(Layout, "nested too deep").into());
        }
        Ok(match id {
            1 => Tag::Byte(rd!(self, i8)),
            2 => Tag::Short(rd!(self, i16)),
            3 => Tag::Int(rd!(self, i32)),
            4 => Tag::Long(rd!(self, i64)),
            5 => Tag::Float(rd!(self, f32)),
            6 => Tag::Double(rd!(self, f64)),
            7 => {
                let n = self.len()?;
                Tag::ByteArray(self.take(n)?.iter().map(|&b| b as i8).collect())
            }
            8 => Tag::String(self.string()?),
            9 => {
                let elem = rd!(self, u8);
                let n = self.len()?;
                if elem == 0 && n > 0 {
                    return Err("list of End tags".into());
                }
                let mut items = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    items.push(self.payload(elem, depth + 1)?);
                }
                Tag::List(elem, items)
            }
            10 => {
                let mut fields = Vec::new();
                loop {
                    let t = rd!(self, u8);
                    if t == 0 {
                        break;
                    }
                    let name = self.string()?;
                    fields.push((name, self.payload(t, depth + 1)?));
                }
                Tag::Compound(fields)
            }
            11 => {
                let n = self.len()?;
                Tag::IntArray((0..n).map(|_| Ok(rd!(self, i32))).collect::<Result<_, String>>()?)
            }
            12 => {
                let n = self.len()?;
                Tag::LongArray((0..n).map(|_| Ok(rd!(self, i64))).collect::<Result<_, String>>()?)
            }
            _ => return Err(problem!(Layout, fmt "unknown tag {id}")),
        })
    }
}

struct W {
    out: Vec<u8>,
    le: bool,
}

macro_rules! wr {
    ($self:ident, $v:expr) => {{
        let v = $v;
        let b = if $self.le { v.to_le_bytes() } else { v.to_be_bytes() };
        $self.out.extend_from_slice(&b);
    }};
}

impl W {
    fn string(&mut self, s: &str) {
        wr!(self, s.len() as u16);
        self.out.extend_from_slice(s.as_bytes());
    }
    fn payload(&mut self, t: &Tag) {
        match t {
            Tag::Byte(v) => wr!(self, *v),
            Tag::Short(v) => wr!(self, *v),
            Tag::Int(v) => wr!(self, *v),
            Tag::Long(v) => wr!(self, *v),
            Tag::Float(v) => wr!(self, *v),
            Tag::Double(v) => wr!(self, *v),
            Tag::ByteArray(a) => {
                wr!(self, a.len() as i32);
                self.out.extend(a.iter().map(|&b| b as u8));
            }
            Tag::String(s) => self.string(s),
            Tag::List(elem, items) => {
                wr!(self, *elem);
                wr!(self, items.len() as i32);
                for i in items {
                    self.payload(i);
                }
            }
            Tag::Compound(fields) => {
                for (name, v) in fields {
                    wr!(self, v.id());
                    self.string(name);
                    self.payload(v);
                }
                wr!(self, 0u8);
            }
            Tag::IntArray(a) => {
                wr!(self, a.len() as i32);
                for v in a {
                    wr!(self, *v);
                }
            }
            Tag::LongArray(a) => {
                wr!(self, a.len() as i32);
                for v in a {
                    wr!(self, *v);
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Nbt {
    le: bool,
    /// Bedrock level.dat header: storage version.
    header: Option<i32>,
    root_name: String,
    root: Tag,
}

fn read(d: &[u8], le: bool, header: bool) -> Result<Nbt, String> {
    let (version, body) = if header {
        if d.len() < 9 {
            return Err(problem!(CutOff, "too short").into());
        }
        let len = i32::from_le_bytes(d[4..8].try_into().unwrap()) as usize;
        if len != d.len() - 8 {
            return Err(problem!(Damaged, "header length mismatch").into());
        }
        (Some(i32::from_le_bytes(d[0..4].try_into().unwrap())), &d[8..])
    } else {
        (None, d)
    };
    let mut r = R { d: body, pos: 0, le };
    if rd!(r, u8) != 10 {
        return Err(problem!(OtherFile, "not NBT").into());
    }
    let root_name = r.string()?;
    let root = r.payload(10, 0)?;
    if r.pos != body.len() {
        return Err(problem!(Damaged, "extra data after NBT").into());
    }
    Ok(Nbt { le, header: version, root_name, root })
}

fn write(n: &Nbt) -> Vec<u8> {
    let mut w = W { out: Vec::new(), le: n.le };
    wr!(w, 10u8);
    w.string(&n.root_name);
    w.payload(&n.root);
    match n.header {
        Some(v) => {
            let mut out = v.to_le_bytes().to_vec();
            out.extend_from_slice(&(w.out.len() as i32).to_le_bytes());
            out.extend(w.out);
            out
        }
        None => w.out,
    }
}

/// What an editable value is.
#[derive(Clone, Debug)]
enum Leaf {
    /// A tag, or an element of a numeric array tag, by its path.
    Tag(Vec<usize>),
    /// The count of an item inside another one, and the most it may be, in the versions that
    /// refuse a count above 99.
    Nested(Vec<usize>, i64),
    /// The level of an enchantment of a slot's item.
    Level(Vec<usize>, usize),
    /// The slot number of an item in a list.
    Place(Vec<usize>),
    /// A value the file gives a lowest and a highest number for (a Bedrock player's attribute).
    Between(Vec<usize>, f64, f64),
    /// A game rule kept as text: a whole number, or `true`/`false`.
    Rule(Vec<usize>, bool),
    Item(usize),
    /// Whether the item stores its count (or damage) already.
    Count(usize, bool),
    Damage(usize, bool),
    Enchantments(usize),
    /// Whether the item stores its potion by name already.
    Potion(usize, bool),
}

#[derive(Clone, Debug)]
struct NbtBackend {
    nbt: Nbt,
    leaves: Vec<Leaf>,
    slots: Option<Arc<Slots>>,
    /// For each slot, where the tree shows its item's own values: the count, the damage and the
    /// enchantment levels by name.
    shown: Arc<Vec<Shown>>,
    /// Pairs of values the game keeps twice, by where the tree shows them.
    twins: Arc<Vec<(String, String)>>,
}

#[derive(Clone, Debug, Default)]
struct Shown {
    count: Option<String>,
    damage: Option<String>,
    potion: Option<String>,
    levels: Vec<(String, String)>,
}

fn get<'a>(t: &'a Tag, path: &[usize]) -> Option<&'a Tag> {
    path.iter().try_fold(t, |cur, &i| match cur {
        Tag::Compound(f) => f.get(i).map(|(_, v)| v),
        Tag::List(_, items) => items.get(i),
        _ => None,
    })
}

fn get_mut<'a>(t: &'a mut Tag, path: &[usize]) -> Option<&'a mut Tag> {
    let mut cur = t;
    for &i in path {
        cur = match cur {
            Tag::Compound(f) => &mut f.get_mut(i)?.1,
            Tag::List(_, items) => items.get_mut(i)?,
            _ => return None,
        };
    }
    Some(cur)
}

/// Apply a value to a tag; `idx` addresses an element of a numeric array tag.
fn set(tag: &mut Tag, idx: Option<usize>, v: &Value) -> Result<(), String> {
    let int = |lo: i128, hi: i128, what: &str| int_in(v, lo, hi, what);
    match (tag, idx) {
        (Tag::Byte(x), None) => *x = int(-128, 127, "A byte value")? as i8,
        (Tag::Short(x), None) => *x = int(i16::MIN as i128, i16::MAX as i128, "A short value")? as i16,
        (Tag::Int(x), None) => *x = int(i32::MIN as i128, i32::MAX as i128, "An int value")? as i32,
        (Tag::Long(x), None) => *x = int(i64::MIN as i128, i64::MAX as i128, "A long value")? as i64,
        (Tag::Float(x), None) => *x = v.as_f64().ok_or(problem!(Number))? as f32,
        (Tag::Double(x), None) => *x = v.as_f64().ok_or(problem!(Number))?,
        (Tag::String(x), None) => {
            let s = v.as_str().ok_or(problem!(Text))?;
            if s.len() > u16::MAX as usize {
                return Err(problem!(TextTooLong, "text is too long for NBT").into());
            }
            *x = s.to_string();
        }
        (Tag::ByteArray(a), Some(i)) => *a.get_mut(i).ok_or(problem!(Lost, "bad index"))? = int(-128, 127, "A byte value")? as i8,
        (Tag::IntArray(a), Some(i)) => *a.get_mut(i).ok_or(problem!(Lost, "bad index"))? = int(i32::MIN as i128, i32::MAX as i128, "An int value")? as i32,
        (Tag::LongArray(a), Some(i)) => *a.get_mut(i).ok_or(problem!(Lost, "bad index"))? = int(i64::MIN as i128, i64::MAX as i128, "A long value")? as i64,
        _ => return Err(problem!(Fixed).into()),
    }
    Ok(())
}

/// A leaf path addresses a tag; for an element of a numeric array tag (ByteArray /
/// IntArray / LongArray) its last entry is the element index, which is split off here.
fn split(path: &[usize], tree: &Tag) -> (Vec<usize>, Option<usize>) {
    let mut t = tree;
    for (n, &i) in path.iter().enumerate() {
        match t {
            Tag::Compound(f) => t = &f[i].1,
            Tag::List(_, items) => t = &items[i],
            Tag::ByteArray(_) | Tag::IntArray(_) | Tag::LongArray(_) => return (path[..n].to_vec(), Some(i)),
            _ => break,
        }
    }
    (path.to_vec(), None)
}

impl NbtBackend {
    /// What the tree says slot `i` holds.
    fn stack(&self, view: &Value, i: usize) -> Result<Stack, String> {
        let row = format!("/{SECTION}/{}", self.rows()[i].row);
        let at = |k: &str| view.pointer(&format!("{row}/{k}"));
        let int = |k: &str| at(k).and_then(Value::as_i64).unwrap_or(0);
        let item = at("Item").and_then(Value::as_str).unwrap_or_default().to_string();
        if item.is_empty() {
            return Ok(Stack::default());
        }
        let text = at("Enchantments").and_then(Value::as_str).unwrap_or_default();
        let was = &self.rows()[i].was;
        let enchantments = if text == slots::text(&was.enchantments) { was.enchantments.clone() } else { slots::from_text(text)? };
        let potion = at("Potion").and_then(Value::as_str).unwrap_or_default().to_string();
        Ok(Stack { item, count: int("Count"), damage: int("Damage"), enchantments, potion })
    }

    fn rows(&self) -> &[slots::Slot] {
        self.slots.as_ref().map_or(&[], |s| &s.slots)
    }

    /// The file with `changes` made.
    fn changed(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Nbt, String> {
        let mut nbt = self.nbt.clone();
        let mut touched: Vec<usize> = vec![];
        for (id, v) in changes {
            match &self.leaves[*id] {
                Leaf::Tag(path) | Leaf::Nested(path, _) | Leaf::Level(path, _) | Leaf::Place(path) | Leaf::Between(path, ..) | Leaf::Rule(path, _) => {
                    let (path, idx) = split(path, &nbt.root);
                    set(get_mut(&mut nbt.root, &path).ok_or(problem!(Lost, "couldn't locate an edited value"))?, idx, v)?;
                }
                Leaf::Item(i) | Leaf::Count(i, _) | Leaf::Damage(i, _) | Leaf::Enchantments(i) | Leaf::Potion(i, _) => {
                    if !touched.contains(i) {
                        touched.push(*i);
                    }
                }
            }
        }
        if let (Some(slots), false) = (&self.slots, touched.is_empty()) {
            let wanted = touched.into_iter().map(|i| Ok((i, self.stack(view, i)?))).collect::<Result<Vec<_>, String>>()?;
            slots.apply(&mut nbt.root, &wanted, nbt.le)?;
        }
        Ok(nbt)
    }

    /// Is `v` what the file itself held there? That can always be put back.
    fn as_read(&self, leaf: usize, v: &Value) -> bool {
        let was = |i: &usize| &self.rows()[*i].was;
        match &self.leaves[leaf] {
            Leaf::Item(i) => v.as_str() == Some(&was(i).item),
            Leaf::Count(i, _) => v.as_i64() == Some(was(i).count),
            Leaf::Damage(i, _) => v.as_i64() == Some(was(i).damage),
            Leaf::Enchantments(i) => v.as_str() == Some(&slots::text(&was(i).enchantments)),
            Leaf::Potion(i, _) => v.as_str() == Some(&was(i).potion),
            _ => false,
        }
    }

    fn check_slot(&self, leaf: usize, v: &Value, item: impl Fn(usize) -> String) -> Result<(), String> {
        const EMPTY: &str = "this slot is empty: choose an item for it first";
        let Some(slots) = &self.slots else { return Ok(()) };
        match &self.leaves[leaf] {
            _ if self.as_read(leaf, v) => Ok(()),
            Leaf::Item(i) => slots.check_item(*i, v.as_str().ok_or(problem!(Text))?),
            Leaf::Count(i, _) => {
                let id = item(*i);
                if id.is_empty() {
                    return Err(EMPTY.into());
                }
                int_in(v, 1, i128::from(slots.edition.count_limit(&id)), "The count").map(|_| ())
            }
            Leaf::Damage(i, stored) => {
                let id = item(*i);
                let kinds = || slots.edition.legacy().filter(|it| id.strip_prefix("minecraft:") == Some(it.id));
                if slots::item(&id).is_none_or(|it| it.durability == 0) && kinds().next().is_some() {
                    let n = v.as_i64().ok_or(problem!(Whole))?;
                    return if kinds().any(|it| it.damage == n) { Ok(()) } else { Err(problem!(NotInGame, "this version of the game has no such kind of the item").into()) };
                }
                let most = match slots::item(&id) {
                    Some(it) => (it.durability - 1).max(0),
                    None if *stored => i64::from(i16::MAX),
                    None => 0,
                };
                int_in(v, 0, i128::from(most), "The damage").map(|_| ())
            }
            Leaf::Enchantments(i) => {
                let list = slots::from_text(v.as_str().ok_or(problem!(Text))?)?;
                if item(*i).is_empty() && !list.is_empty() {
                    return Err(EMPTY.into());
                }
                slots.check_enchantments(*i, &list)
            }
            Leaf::Potion(i, _) => slots.check_potion(&item(*i), v.as_str().ok_or(problem!(Text))?),
            _ => Ok(()),
        }
    }
}

impl Backend for NbtBackend {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        Ok(write(&self.changed(view, changes)?))
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match &self.leaves[leaf] {
            Leaf::Tag(path) | Leaf::Between(path, ..) if matches!(get(&self.nbt.root, path), Some(Tag::Float(_))) => crate::tree::round_f32(v),
            Leaf::Enchantments(_) => match v.as_str().map(slots::from_text) {
                Some(Ok(list)) => Value::String(slots::text(&list)),
                _ => v,
            },
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match &self.leaves[leaf] {
            Leaf::Tag(path) | Leaf::Level(path, _) | Leaf::Place(path) | Leaf::Nested(path, _) | Leaf::Between(path, ..) | Leaf::Rule(path, _) => {
                let (at, idx) = split(path, &self.nbt.root);
                let tag = get(&self.nbt.root, &at).ok_or(problem!(Lost, "missing value"))?;
                if let Leaf::Nested(_, most) = &self.leaves[leaf] {
                    int_in(v, 1, i128::from(*most), "The count")?;
                }
                match &self.leaves[leaf] {
                    Leaf::Between(_, lo, hi) if !v.as_f64().is_some_and(|x| (*lo..=*hi).contains(&x)) => return Err(format!("this must be a number from {lo} to {hi}")),
                    Leaf::Rule(_, true) if v.as_str().is_none_or(|s| s.parse::<i32>().is_err()) => return Err(problem!(Whole).into()),
                    Leaf::Rule(_, false) if !matches!(v.as_str(), Some("true" | "false")) => return Err(problem!(OnOff).into()),
                    _ => {}
                }
                if let (Leaf::Level(..), Tag::Int(_)) = (&self.leaves[leaf], tag) {
                    int_in(v, 1, i128::from(slots::MAX_LEVEL), "The level")?;
                }
                match (idx, tag) {
                    // Checked on a one-element copy: the arrays can be long.
                    (Some(i), Tag::ByteArray(a)) if i < a.len() => set(&mut Tag::ByteArray(vec![0]), Some(0), v),
                    (Some(i), Tag::IntArray(a)) if i < a.len() => set(&mut Tag::IntArray(vec![0]), Some(0), v),
                    (Some(i), Tag::LongArray(a)) if i < a.len() => set(&mut Tag::LongArray(vec![0]), Some(0), v),
                    (None, Tag::Compound(_) | Tag::List(..)) | (Some(_), _) => Err(problem!(Fixed).into()),
                    _ => set(&mut tag.clone(), None, v),
                }
            }
            _ => self.check_slot(leaf, v, |i| self.rows()[i].was.item.clone()),
        }
    }

    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        match &self.leaves[leaf] {
            Leaf::Item(_) | Leaf::Count(..) | Leaf::Damage(..) | Leaf::Enchantments(_) | Leaf::Potion(..) => {
                self.check_slot(leaf, v, |i| view.pointer(&format!("/{SECTION}/{}/Item", self.rows()[i].row)).and_then(Value::as_str).unwrap_or_default().to_string())
            }
            _ => self.check(leaf, v),
        }
    }

    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let Some(slots) = &self.slots else { return vec![] };
        if let Leaf::Tag(path) | Leaf::Between(path, ..) = &self.leaves[leaf] {
            // A value the game keeps twice: the other one follows.
            let Some(p) = Some(&self.twins).filter(|t| !t.is_empty()).and_then(|_| pointer(&self.nbt.root, path)) else { return vec![] };
            let other = self.twins.iter().find_map(|(a, b)| if *a == p { Some(b) } else if *b == p { Some(a) } else { None });
            let (Some(o), Some(v)) = (other, view.pointer(&p)) else { return vec![] };
            let whole = view.pointer(o).is_some_and(|v| v.is_i64() || v.is_u64());
            let v = if whole { v.as_f64().map_or(Value::Null, |n| Value::from(n.round() as i64)) } else { v.as_f64().map_or(Value::Null, num) };
            return vec![(o.clone(), v)];
        }
        let row = |i: usize, k: &str| format!("/{SECTION}/{}/{k}", self.rows()[i].row);
        // The levels shown with the item's own tags follow the slot's line of text.
        let levels = |i: usize, list: &[(String, i64)]| -> Vec<(String, Value)> {
            let now = |n: &str| list.iter().find(|(m, _)| m == n).map(|(_, l)| *l);
            self.shown[i].levels.iter().filter_map(|(n, p)| Some((p.clone(), now(n)?.into()))).collect()
        };
        match &self.leaves[leaf] {
            Leaf::Level(_, i) => {
                let text = |k: &str| view.pointer(&row(*i, k)).and_then(Value::as_str).unwrap_or_default();
                let Ok(mut list) = slots::from_text(text("Enchantments")) else { return vec![] };
                for (n, p) in &self.shown[*i].levels {
                    if let (Some(e), Some(l)) = (list.iter_mut().find(|(m, _)| m == n), view.pointer(p).and_then(Value::as_i64)) {
                        e.1 = l;
                    }
                }
                vec![(row(*i, "Enchantments"), slots::text(&list).into())]
            }
            Leaf::Enchantments(i) => {
                let list = view.pointer(&row(*i, "Enchantments")).and_then(Value::as_str).and_then(|t| slots::from_text(t).ok()).unwrap_or_default();
                levels(*i, &list)
            }
            Leaf::Item(i) => {
                let was = &self.rows()[*i].was;
                let mut now = self.stack(view, *i).unwrap_or_default();
                // From one kind of potion to another it stays the same potion.
                now.potion = match (slots.edition.holds_potion(&now.item), slots.check_potion(&now.item, &now.potion)) {
                    (false, _) => String::new(),
                    (true, Ok(())) => now.potion,
                    (true, Err(_)) => "minecraft:water".into(),
                };
                if now.item == was.item {
                    now = was.clone();
                } else if !now.item.is_empty() {
                    now.count = now.count.clamp(1, slots.edition.count_limit(&now.item));
                    if now.count > 1 {
                        now.count = now.count.min(slots.edition.stack_size(&now.item, 0).unwrap_or(i64::MAX));
                    }
                    now.damage = 0;
                    if self.rows()[*i].enchantments_fixed() {
                        now.enchantments.clear();
                    }
                    if slots.edition.known(&now.item) {
                        let suits = slots.edition.suitable(&now.item);
                        now.enchantments.retain(|(n, _)| n.contains(':') && !suits.is_empty() || suits.iter().any(|e| e.id == n));
                    }
                }
                let shown = &self.shown[*i];
                let mut out = vec![
                    (row(*i, "Count"), now.count.into()),
                    (row(*i, "Damage"), now.damage.into()),
                    (row(*i, "Enchantments"), slots::text(&now.enchantments).into()),
                    (row(*i, "Potion"), now.potion.clone().into()),
                ];
                out.extend(shown.potion.iter().map(|p| (p.clone(), now.potion.clone().into())));
                out.extend(shown.count.iter().map(|p| (p.clone(), now.count.into())));
                out.extend(shown.damage.iter().map(|p| (p.clone(), now.damage.into())));
                out.extend(levels(*i, &now.enchantments));
                out
            }
            _ => vec![],
        }
    }

    fn reshapes(&self, leaf: usize) -> bool {
        matches!(self.leaves[leaf], Leaf::Item(_) | Leaf::Count(_, false) | Leaf::Damage(_, false) | Leaf::Enchantments(_) | Leaf::Potion(_, false) | Leaf::Place(_))
    }

    fn sums_up(&self) -> bool {
        true
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        // The file read back must show exactly what the changed tags show.
        Some(self.changed(view, changes).is_ok_and(|n| tree(n).0 == *other))
    }

    /// The player's slots, for the item lists of the game screen.
    fn attachment(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        self.slots.clone().map(|s| s as Arc<dyn std::any::Any + Send + Sync>)
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

struct B {
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
}

impl B {
    fn leaf(&mut self, ptr: &str, path: &[usize], v: Value) -> Value {
        self.add(ptr, Leaf::Tag(path.to_vec()));
        v
    }

    fn add(&mut self, ptr: &str, leaf: Leaf) {
        self.editable.insert(ptr.to_string(), self.leaves.len());
        self.leaves.push(leaf);
    }

    /// Makes the value already shown at `ptr` another view of `leaf`, shown at `row` too.
    fn share(&mut self, ptr: &str, row: &str, leaf: Leaf) {
        match self.editable.get(ptr).copied() {
            Some(i) => {
                self.leaves[i] = leaf;
                self.editable.insert(row.to_string(), i);
            }
            None => self.add(row, leaf),
        }
    }

    fn view(&mut self, t: &Tag, ptr: &str, path: &mut Vec<usize>) -> Value {
        let arr = |b: &mut Self, vals: Vec<Value>, path: &mut Vec<usize>| {
            Value::Array(
                vals.into_iter()
                    .enumerate()
                    .map(|(i, v)| {
                        path.push(i);
                        let r = b.leaf(&format!("{ptr}/{i}"), path, v);
                        path.pop();
                        r
                    })
                    .collect(),
            )
        };
        match t {
            Tag::Byte(v) => self.leaf(ptr, path, Value::from(*v)),
            Tag::Short(v) => self.leaf(ptr, path, Value::from(*v)),
            Tag::Int(v) => self.leaf(ptr, path, Value::from(*v)),
            Tag::Long(v) => self.leaf(ptr, path, Value::from(*v)),
            Tag::Float(v) => self.leaf(ptr, path, crate::tree::f32_value(*v)),
            Tag::Double(v) => self.leaf(ptr, path, num(*v)),
            Tag::String(s) => self.leaf(ptr, path, Value::String(s.clone())),
            Tag::ByteArray(a) => arr(self, a.iter().map(|&x| Value::from(x)).collect(), path),
            Tag::IntArray(a) => arr(self, a.iter().map(|&x| Value::from(x)).collect(), path),
            Tag::LongArray(a) => arr(self, a.iter().map(|&x| Value::from(x)).collect(), path),
            Tag::List(_, items) => Value::Array(
                items
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        path.push(i);
                        let r = self.view(c, &format!("{ptr}/{i}"), path);
                        path.pop();
                        r
                    })
                    .collect(),
            ),
            Tag::Compound(fields) => {
                let mut m = Map::new();
                for (i, (name, c)) in fields.iter().enumerate() {
                    let key = unique_key(&m, name);
                    path.push(i);
                    let r = self.view(c, &child(ptr, &key), path);
                    path.pop();
                    m.insert(key, r);
                }
                Value::Object(m)
            }
        }
    }
}

/// The pointer the tree shows the tag at `path` under.
fn pointer(root: &Tag, path: &[usize]) -> Option<String> {
    let mut at = root;
    let mut out = String::new();
    for &i in path {
        match at {
            Tag::Compound(f) => {
                let (name, v) = f.get(i)?;
                // A name used twice is shown under another one the second time.
                if f[..i].iter().any(|(n, _)| n == name) {
                    return None;
                }
                out = child(&out, name);
                at = v;
            }
            Tag::List(_, items) => {
                out = format!("{out}/{i}");
                at = items.get(i)?;
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Holds the counts of the items inside `t` (a shulker box, a bundle) to what the game reads.
fn limit_nested(t: &Tag, ptr: &str, b: &mut B) {
    match t {
        Tag::Compound(f) => {
            let item = f.iter().find_map(|(k, v)| if let ("id", Tag::String(s)) = (k.as_str(), v) { Some(s).filter(|s| s.contains(':')) } else { None });
            for (k, v) in f {
                let p = child(ptr, k);
                if let (Some(id), "count") = (item, k.as_str()) {
                    // What is there already can stay, even above the item's usual stack.
                    let have = if let Tag::Int(n) = v { i64::from(*n) } else { 1 };
                    let most = slots::item(id).map_or(slots::MAX_COUNT, |i| i.stack).max(have.min(slots::MAX_COUNT));
                    if let Some(&l) = b.editable.get(&p) {
                        if let Leaf::Tag(path) = b.leaves[l].clone() {
                            b.leaves[l] = Leaf::Nested(path, most);
                        }
                    }
                }
                limit_nested(v, &p, b);
            }
        }
        Tag::List(_, items) => items.iter().enumerate().for_each(|(i, v)| limit_nested(v, &format!("{ptr}/{i}"), b)),
        _ => {}
    }
}

/// Shows the player's slots as a section of their own, sharing the values already shown.
fn show_slots(root: &Tag, view: &mut Value, b: &mut B, slots: &Slots) -> Vec<Shown> {
    let mut shown = vec![];
    let mut section = Map::new();
    for (i, s) in slots.slots.iter().enumerate() {
        let row = format!("/{SECTION}/{}", s.row);
        let it = s.at.as_ref().and_then(|p| get(root, p));
        let at = |below: Vec<usize>| pointer(root, &[&s.at.clone()?[..], &below].concat());
        let key = |k: &str| match it {
            Some(Tag::Compound(f)) => f.iter().position(|(n, _)| n == k).and_then(|i| at(vec![i])),
            _ => None,
        };
        // An empty Bedrock slot's own tags stay out of it: filling it writes all of them.
        let filled = !s.was.item.is_empty();
        let mut show = Shown::default();
        let id = key(if slots.edition == slots::Edition::Bedrock { "Name" } else { "id" });
        b.share(id.as_deref().unwrap_or(""), &format!("{row}/Item"), Leaf::Item(i));
        show.count = key(slots.edition.count_key());
        b.share(show.count.as_deref().unwrap_or(""), &format!("{row}/Count"), Leaf::Count(i, filled && show.count.is_some()));
        if let Some(it) = it.filter(|_| filled) {
            show.damage = slots.edition.damage_at(it).and_then(at);
            show.potion = slots.edition.potion_at(it).filter(|_| slots.edition.holds_potion(&s.was.item)).and_then(at);
            let fixed = s.enchantments_fixed();
            for (name, _, path) in slots.edition.read_enchantments(it, &s.was.item).into_iter().filter(|_| !fixed) {
                let Some(p) = at(path) else { continue };
                if let Some(&l) = b.editable.get(&p) {
                    if let Leaf::Tag(path) = b.leaves[l].clone() {
                        b.leaves[l] = Leaf::Level(path, i);
                        show.levels.push((name, p));
                    }
                }
            }
        }
        b.share(show.damage.as_deref().unwrap_or(""), &format!("{row}/Damage"), Leaf::Damage(i, show.damage.is_some()));
        b.share(show.potion.as_deref().unwrap_or(""), &format!("{row}/Potion"), Leaf::Potion(i, show.potion.is_some()));
        // Bedrock keeps the potion as a number, which follows its row.
        if let Some(p) = key("Damage").filter(|_| slots.edition == slots::Edition::Bedrock && slots::is_potion(&s.was.item)) {
            b.editable.remove(&p);
        }
        if !s.enchantments_fixed() {
            b.add(&format!("{row}/Enchantments"), Leaf::Enchantments(i));
        }
        let stack = serde_json::json!({ "Item": s.was.item, "Count": s.was.count, "Damage": s.was.damage, "Enchantments": slots::text(&s.was.enchantments), "Potion": s.was.potion });
        let (list, name) = s.row.split_once('/').unwrap_or(("", &s.row));
        let rows = section.entry(list).or_insert_with(|| if name == "0" { Value::Array(vec![]) } else { Value::Object(Map::new()) });
        match rows {
            Value::Array(a) => a.push(stack),
            Value::Object(m) => {
                m.insert(name.to_string(), stack);
            }
            _ => {}
        }
        if let (Some(it), Some(p)) = (it, at(vec![])) {
            if slots.edition.count_key() == "count" {
                limit_nested(it, &p, b);
            }
        }
        if let Some(p) = key("Slot").filter(|_| slots.edition != slots::Edition::Bedrock) {
            if let Some(&l) = b.editable.get(&p) {
                if let Leaf::Tag(path) = b.leaves[l].clone() {
                    b.leaves[l] = Leaf::Place(path);
                }
            }
        }
        shown.push(show);
    }
    if let Value::Object(m) = view {
        m.insert(SECTION.to_string(), Value::Object(section));
    }
    shown
}

/// Holds a Bedrock player's attributes to the range stored with each, and pairs the level and
/// its progress with the copies kept beside them.
fn limit_attributes(view: &Value, b: &mut B) -> Vec<(String, String)> {
    let mut twins = vec![];
    for (i, a) in view.get("Attributes").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let n = |k: &str| a.get(k).and_then(Value::as_f64);
        let p = format!("/Attributes/{i}/Current");
        let (Some(lo), Some(hi), Some(&l)) = (n("Min"), n("Max"), b.editable.get(&p)) else { continue };
        if let (Leaf::Tag(path), true) = (b.leaves[l].clone(), lo <= hi) {
            b.leaves[l] = Leaf::Between(path, lo, hi);
        }
        let twin = match a.get("Name").and_then(Value::as_str) {
            Some("minecraft:player.level") => "/PlayerLevel",
            Some("minecraft:player.experience") => "/PlayerLevelProgress",
            _ => continue,
        };
        if view.pointer(twin).is_some_and(Value::is_number) {
            if let (Some(&t), true) = (b.editable.get(twin), lo <= hi) {
                if let Leaf::Tag(path) = b.leaves[t].clone() {
                    b.leaves[t] = Leaf::Between(path, lo, hi);
                }
            }
            twins.push((p, twin.to_string()));
        }
    }
    twins
}

/// Keeps Java's game rules, stored as text up to 1.21.10, to what the game can read.
fn limit_rules(view: &Value, b: &mut B) {
    for (k, v) in view.pointer("/Data/GameRules").and_then(Value::as_object).into_iter().flatten() {
        let number = match v.as_str() {
            Some("true" | "false") => false,
            Some(s) if s.parse::<i32>().is_ok() => true,
            _ => continue,
        };
        if let Some(&l) = b.editable.get(&child("/Data/GameRules", k)) {
            if let Leaf::Tag(path) = b.leaves[l].clone() {
                b.leaves[l] = Leaf::Rule(path, number);
            }
        }
    }
}

/// The tree of a file, its editable values and what writes them.
fn tree(nbt: Nbt) -> (Value, HashMap<String, usize>, NbtBackend) {
    let mut b = B { leaves: vec![], editable: HashMap::new() };
    let mut view = b.view(&nbt.root, "", &mut vec![]);
    let mut slots = slots::find(&nbt.root, nbt.le).filter(|_| view.get(SECTION).is_none());
    for s in slots.iter_mut().flat_map(|s| &mut s.slots) {
        s.pointer = s.at.as_ref().and_then(|p| pointer(&nbt.root, p));
    }
    let shown = slots.as_ref().map(|s| show_slots(&nbt.root, &mut view, &mut b, s)).unwrap_or_default();
    limit_rules(&view, &mut b);
    let twins = if slots.as_ref().is_some_and(|s| s.edition == slots::Edition::Bedrock) { limit_attributes(&view, &mut b) } else { vec![] };
    (view, b.editable, NbtBackend { nbt, leaves: b.leaves, slots: slots.map(Arc::new), shown: Arc::new(shown), twins: Arc::new(twins) })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let candidates = [(false, false), (true, true), (true, false)];
    for (le, header) in candidates {
        if !header && d.first() != Some(&10) {
            continue;
        }
        let Ok(nbt) = read(d, le, header) else { continue };
        // Only trust it if writing it back reproduces the file exactly.
        if write(&nbt) != d {
            continue;
        }
        let name = if le { "Minecraft NBT (Bedrock)" } else { "Minecraft NBT (Java)" };
        let (view, editable, backend) = tree(nbt);
        let advanced = if backend.slots.is_some() { vec![SECTION.to_string()] } else { vec![] };
        return Ok(TreeDoc::new(view, editable, name, Box::new(backend)).with_advanced(advanced));
    }
    Err(problem!(OtherFile, "not NBT").into())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Made-up files from JSON: whole numbers become ints, others floats.
    fn from_json(v: &Value) -> Tag {
        match v {
            Value::Object(m) => Tag::Compound(m.iter().map(|(k, v)| (k.clone(), from_json(v))).collect()),
            Value::Array(a) => {
                let items: Vec<Tag> = a.iter().map(from_json).collect();
                Tag::List(items.first().map_or(0, Tag::id), items)
            }
            Value::String(s) => Tag::String(s.clone()),
            v => v.as_i64().map_or_else(|| Tag::Float(v.as_f64().unwrap_or(0.0) as f32), |n| Tag::Int(n as i32)),
        }
    }

    pub(crate) fn from_view(le: bool, header: bool, v: &Value) -> Vec<u8> {
        write(&Nbt { le, header: header.then_some(10), root_name: String::new(), root: from_json(v) })
    }

    /// A Java `level.dat` with its player.
    pub(crate) fn java_world() -> Vec<u8> {
        let rules = ["doDaylightCycle", "doFireTick", "doImmediateRespawn", "doInsomnia", "doMobLoot", "doMobSpawning", "doPatrolSpawning", "doTraderSpawning", "fallDamage", "keepInventory", "mobGriefing", "disableRaids"];
        let mut rules: Map<String, Value> = rules.iter().map(|r| (r.to_string(), "true".into())).collect();
        rules.extend(["randomTickSpeed", "spawnRadius", "maxEntityCramming", "playersSleepingPercentage"].map(|k| (k.to_string(), "24".into())));
        let mut root = serde_json::json!({"Data": {
            "LevelName": "My World", "DataVersion": 4189, "Version": {"Name": "1.21.4"}, "GameType": 0, "Difficulty": 2, "allowCommands": 0, "hardcore": 0,
            "raining": 0, "thundering": 0, "DayTime": 6000, "SpawnX": -40, "SpawnY": 70, "SpawnZ": 128,
            "Player": {
                "XpLevel": 12, "Health": 17.5, "foodLevel": 18, "playerGameType": 0, "XpP": 0.25, "XpTotal": 210, "Score": 480, "foodSaturationLevel": 4.5,
                "Dimension": "minecraft:overworld", "Pos": [12.5, 64.0, -30.5], "SpawnX": 10, "SpawnY": 65, "SpawnZ": -28,
                "Inventory": [
                    {"Slot": 0, "id": "minecraft:diamond_sword", "count": 1, "components": {"minecraft:damage": 40, "minecraft:enchantments": {"levels": {"minecraft:sharpness": 3}}}},
                    {"Slot": 4, "id": "minecraft:iron_ingot", "count": 20}, {"Slot": 103, "id": "minecraft:iron_helmet", "count": 1}
                ],
                "EnderItems": [{"Slot": 3, "id": "minecraft:string", "count": 7}]
            }
        }});
        root["Data"]["GameRules"] = Value::Object(rules);
        from_view(false, false, &root)
    }

    /// The player of a Bedrock world.
    pub(crate) fn bedrock_sample() -> Vec<u8> {
        let slots = |n: usize, filled: &[(usize, &str, i64)]| -> Vec<Value> {
            (0..n)
                .map(|i| {
                    let (name, count) = filled.iter().find(|f| f.0 == i).map_or(("", 0), |f| (f.1, f.2));
                    serde_json::json!({"Count": count, "Damage": 0, "Name": name, "Slot": i, "WasPickedUp": 0})
                })
                .collect()
        };
        let attr = |name: &str, now: f64, max: f64| serde_json::json!({"Name": format!("minecraft:{name}"), "Min": 0.0, "Current": now, "Max": max});
        from_view(
            true,
            false,
            &serde_json::json!({
                "identifier": "minecraft:player", "PlayerGameMode": 5, "PlayerLevel": 9, "PlayerLevelProgress": 0.5, "Pos": [12.5, 65.5, -30.5], "DimensionId": 0,
                "Attributes": [attr("player.level", 9.0, 24791.0), attr("player.experience", 0.5, 1.0), attr("health", 20.0, 20.0), attr("player.hunger", 18.0, 20.0), attr("player.saturation", 4.5, 20.0)],
                "Inventory": slots(36, &[(0, "minecraft:iron_pickaxe", 1), (3, "minecraft:diamond", 12)]),
                "EnderChestInventory": slots(27, &[(1, "minecraft:coal", 30)]), "Armor": slots(4, &[(0, "minecraft:iron_helmet", 1)]), "Offhand": slots(1, &[])
            }),
        )
    }

    /// The level and its progress are kept twice, and an attribute stays in its own range.
    #[test]
    fn bedrock_attributes() {
        let raw = bedrock_sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        let v = |d: &TreeDoc, p: &str| d.view.pointer(p).and_then(Value::as_f64).unwrap();
        doc.set("/Attributes/0/Current", 30.into()).unwrap().expect("editable");
        assert_eq!(v(&doc, "/PlayerLevel"), 30.0);
        doc.set("/PlayerLevelProgress", 0.25.into()).unwrap().expect("editable");
        assert_eq!(v(&doc, "/Attributes/1/Current"), 0.25);
        assert!(doc.set("/Attributes/2/Current", 21.into()).is_err());
        assert!(doc.set("/Attributes/0/Current", (-1).into()).is_err());
        assert!(doc.set("/PlayerLevel", i32::MAX.into()).is_err() && doc.set("/PlayerLevel", (-1).into()).is_err());
        doc.set("/Attributes/2/Current", 5.5.into()).unwrap().expect("editable");
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(doc.view, again.view);
        assert_eq!((v(&again, "/PlayerLevel"), v(&again, "/Attributes/0/Current"), v(&again, "/Attributes/2/Current")), (30.0, 30.0, 5.5));
    }

    /// Java keeps its rules as text: each keeps to what it was, a number or true/false.
    #[test]
    fn java_game_rules_as_text() {
        let mut doc = parse(&java_world()).unwrap();
        let set = |d: &mut TreeDoc, k: &str, v: &str| d.set(&format!("/Data/GameRules/{k}"), v.into()).is_ok();
        assert!(set(&mut doc, "keepInventory", "false"));
        assert!(!set(&mut doc, "keepInventory", "no"));
        assert!(set(&mut doc, "randomTickSpeed", "100"));
        assert!(!set(&mut doc, "randomTickSpeed", "fast"));
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    fn sample(le: bool, header: bool) -> Vec<u8> {
        let root = Tag::Compound(vec![(
            "Data".into(),
            Tag::Compound(vec![
                ("LevelName".into(), Tag::String("My World".into())),
                ("Time".into(), Tag::Long(123456)),
                ("hardcore".into(), Tag::Byte(0)),
                ("SpawnX".into(), Tag::Int(-40)),
                ("Pos".into(), Tag::List(6, vec![Tag::Double(1.5), Tag::Double(64.0), Tag::Double(-3.25)])),
                ("Inv".into(), Tag::IntArray(vec![1, 2, 3])),
            ]),
        )]);
        write(&Nbt { le, header: header.then_some(10), root_name: String::new(), root })
    }

    /// The "Max crafting materials" button on a made-up Java player: materials go to 64,
    /// progression items stay as they are.
    #[test]
    fn minecraft_crafting_materials_round_trip() {
        let item = |slot: i8, id: &str, count: Option<Tag>| {
            let mut c = vec![("Slot".to_string(), Tag::Byte(slot)), ("id".to_string(), Tag::String(id.into()))];
            if let Some(n) = count {
                c.push(("Count".to_string(), n));
            }
            Tag::Compound(c)
        };
        let ender = Tag::Compound(vec![("Slot".into(), Tag::Byte(0)), ("id".into(), Tag::String("minecraft:string".into())), ("Count".into(), Tag::Byte(5))]);
        let root = Tag::Compound(vec![(
            "Data".into(),
            Tag::Compound(vec![(
                "Player".into(),
                Tag::Compound(vec![
                    ("foodLevel".into(), Tag::Int(20)),
                    ("Inventory".into(), Tag::List(10, vec![
                        item(0, "minecraft:iron_ingot", Some(Tag::Byte(9))),
                        item(1, "minecraft:ender_pearl", Some(Tag::Byte(3))),
                        item(2, "minecraft:eye_of_ender", Some(Tag::Byte(2))),
                        item(3, "minecraft:diamond", None),
                    ])),
                    ("EnderItems".into(), Tag::List(10, vec![ender])),
                ]),
            )]),
        )]);
        let raw = write(&Nbt { le: false, header: None, root_name: String::new(), root });
        let mut doc = parse(&raw).unwrap();
        let view = doc.view.clone();
        let mut cx = crate::game_ui::GameCtx { root: &view, baseline: &view, tree: Some(&doc), edits: vec![], archive: None, open_entry: None };
        assert_eq!(crate::game_ui::max_crafting_materials(crate::game_ui::Game::Minecraft, &mut cx), 3);
        for (p, v) in cx.edits {
            doc.set(&p, v).unwrap().expect("editable");
        }
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        let v = |p: &str| again.view.pointer(p).cloned().unwrap();
        assert_eq!(v("/Data/Player/Inventory/0/Count"), 64);
        assert_eq!(v("/Data/Player/Inventory/1/Count"), 3);
        assert_eq!(v("/Data/Player/Inventory/2/Count"), 2);
        assert_eq!(v("/Data/Player/Inventory/3/Count"), 64, "a stack without a count gets one");
        assert_eq!(v("/Data/Player/EnderItems/0/Count"), 64);
    }

    /// A player file of the newest layout (item components, `equipment`): detected as Minecraft,
    /// an enchantment level and a durability value edited, and every tag it doesn't know written
    /// back exactly as read.
    #[test]
    fn minecraft_player_file_with_item_components() {
        use Tag::*;
        let c = |fields: Vec<(&str, Tag)>| Compound(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
        let sword = c(vec![
            ("Slot", Byte(0)),
            ("id", String("minecraft:diamond_sword".into())),
            ("count", Int(1)),
            ("components", c(vec![
                ("minecraft:damage", Int(12)),
                ("minecraft:enchantments", c(vec![("minecraft:sharpness", Int(5)), ("minecraft:mending", Int(1))])),
                ("minecraft:custom_data", c(vec![("mod_tag", LongArray(vec![1, 2, 3]))])),
            ])),
        ]);
        let book = c(vec![
            ("Slot", Byte(1)),
            ("id", String("minecraft:enchanted_book".into())),
            ("count", Int(1)),
            ("components", c(vec![("minecraft:stored_enchantments", c(vec![("minecraft:protection", Int(4))]))])),
        ]);
        let root = c(vec![
            ("DataVersion", Int(4325)),
            ("foodLevel", Int(20)),
            ("XpLevel", Int(30)),
            ("Inventory", List(10, vec![sword, book])),
            ("equipment", c(vec![("head", c(vec![("id", String("minecraft:iron_helmet".into())), ("count", Int(1))]))])),
            ("UnknownFutureTag", ByteArray(vec![1, -2, 3])),
        ]);
        let raw = write(&Nbt { le: false, header: None, root_name: std::string::String::new(), root });
        let mut doc = parse(&raw).unwrap();
        assert_eq!(crate::game_ui::detect(&doc.kind_name, &doc.view), Some(crate::game_ui::Game::Minecraft));
        assert_eq!(at(&doc, "Inventory/0/Enchantments"), "sharpness 5, mending 1");
        assert_eq!(at(&doc, "Inventory/1/Enchantments"), "protection 4");
        // The enchantment level and the damage are editable leaves; the level keeps its int type.
        let level = "/Inventory/0/components/minecraft:enchantments/minecraft:sharpness".to_string();
        doc.set(&level, Value::from(10)).unwrap().expect("editable");
        doc.set("/Inventory/0/components/minecraft:damage", Value::from(0)).unwrap().expect("editable");
        assert!(doc.set(&level, Value::from(i64::MAX)).is_err());
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer(&level).unwrap(), 10);
        assert_eq!(again.view.pointer("/Inventory/0/components/minecraft:damage").unwrap(), 0);
        // Only those two values differ in the file.
        let mut expected = doc.clone();
        expected.set(&level, Value::from(5)).unwrap();
        expected.set("/Inventory/0/components/minecraft:damage", Value::from(12)).unwrap();
        assert_eq!(expected.to_bytes().unwrap(), raw);
    }

    fn compound(fields: Vec<(&str, Tag)>) -> Tag {
        Tag::Compound(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    /// A player with a worn, enchanted sword in slot 0, cobblestone in slot 4 and a helmet, as
    /// each version stores them.
    fn player(version: i32) -> Vec<u8> {
        use Tag::*;
        let s = |t: &str| String(t.to_string());
        let new = version >= 3837;
        let ench = match version {
            v if v < 1519 => ("tag", c1("ench", List(10, vec![compound(vec![("id", Short(16)), ("lvl", Short(3))])]))),
            v if v < 3837 => ("tag", compound(vec![("Damage", Int(7)), ("Enchantments", List(10, vec![compound(vec![("id", s("minecraft:sharpness")), ("lvl", Short(3))])]))])),
            v if v < 4325 => ("components", compound(vec![("minecraft:damage", Int(7)), ("minecraft:enchantments", c1("levels", c1("minecraft:sharpness", Int(3))))])),
            _ => ("components", compound(vec![("minecraft:damage", Int(7)), ("minecraft:enchantments", c1("minecraft:sharpness", Int(3))), ("minecraft:custom_name", s("Edge"))])),
        };
        let count = |n: i8| if new { ("count", Int(n.into())) } else { ("Count", Byte(n)) };
        let mut sword = vec![("Slot", Byte(0)), ("id", s("minecraft:iron_sword")), count(1), ench];
        if version < 1519 {
            sword.push(("Damage", Short(7)));
        }
        let mut inv = vec![compound(sword), compound(vec![("Slot", Byte(4)), ("id", s("minecraft:cobblestone")), count(20)])];
        let helmet = |mut f: Vec<(&str, Tag)>| {
            f.extend([("id", s("minecraft:iron_helmet")), count(1)]);
            compound(f)
        };
        let mut p = vec![("DataVersion", Int(version)), ("foodLevel", Int(20)), ("XpLevel", Int(1))];
        if version >= 4325 {
            p.push(("equipment", c1("head", helmet(vec![]))));
        } else {
            inv.push(helmet(vec![("Slot", Byte(103))]));
        }
        p.push(("Inventory", List(10, inv)));
        p.push(("EnderItems", List(0, vec![])));
        write(&Nbt { le: false, header: None, root_name: std::string::String::new(), root: compound(p) })
    }

    fn c1(k: &str, v: Tag) -> Tag {
        compound(vec![(k, v)])
    }

    /// Saves, reads back and checks the read-back as the app does.
    fn saved(doc: &TreeDoc) -> TreeDoc {
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert!(doc.view == again.view || (doc.reshaped() && doc.agrees_with(&again)));
        again
    }

    /// An item with the same enchantment twice keeps both, whatever else is changed on it.
    #[test]
    fn a_doubled_enchantment_stays() {
        use Tag::*;
        let e = |l: i16| compound(vec![("id", String("minecraft:sharpness".into())), ("lvl", Short(l))]);
        let sword = compound(vec![
            ("Slot", Byte(0)),
            ("id", String("minecraft:iron_sword".into())),
            ("Count", Byte(1)),
            ("tag", compound(vec![("Damage", Int(7)), ("Enchantments", List(10, vec![e(3), e(0)]))])),
        ]);
        let root = compound(vec![("DataVersion", Int(3465)), ("foodLevel", Int(20)), ("Inventory", List(10, vec![sword]))]);
        let mut doc = parse(&write(&Nbt { le: false, header: None, root_name: std::string::String::new(), root })).unwrap();
        assert!(!doc.editable.contains_key(&format!("/{SECTION}/Inventory/0/Enchantments")));
        assert_eq!(at(&doc, "Inventory/0/Enchantments"), "sharpness 3, sharpness 0");
        doc.set("/Inventory/0/tag/Enchantments/0/lvl", 9.into()).unwrap().expect("editable");
        put(&mut doc, "Inventory/0/Damage", 0).unwrap();
        let levels = |d: &TreeDoc| (0..2).map(|i| d.view.pointer(&format!("/Inventory/0/tag/Enchantments/{i}/lvl")).cloned().unwrap()).collect::<Vec<_>>();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(levels(&again), [9, 0]);
        assert_eq!(at(&again, "Inventory/0/Damage"), 0);
        put(&mut doc, "Inventory/0/Item", "minecraft:diamond_sword").unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((at(&again, "Inventory/0/Item"), at(&again, "Inventory/0/Enchantments")), (&"minecraft:diamond_sword".into(), &"".into()));
    }

    /// Replacing a Bedrock item doesn't leave the old one's kind behind (an arrow from a potion
    /// would be a tipped one), and a list with a broken entry isn't offered.
    #[test]
    fn a_replaced_bedrock_item_is_plain() {
        let mut nbt = read(&bedrock_sample(), true, false).unwrap();
        let set_tag = |nbt: &mut Nbt, key: &str, v: Option<Tag>| {
            let Tag::Compound(p) = &mut nbt.root else { unreachable!() };
            let Tag::List(_, l) = &mut p.iter_mut().find(|(k, _)| k == "Inventory").unwrap().1 else { unreachable!() };
            let Tag::Compound(it) = &mut l[3] else { unreachable!() };
            it.retain(|(k, _)| k != key);
            it.extend(v.map(|v| (key.to_string(), v)));
        };
        set_tag(&mut nbt, "Damage", Some(Tag::Short(22)));
        let mut doc = parse(&write(&nbt)).unwrap();
        put(&mut doc, "Inventory/3/Item", "minecraft:arrow").unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view.pointer("/Inventory/3/Damage").unwrap(), 0);
        set_tag(&mut nbt, "Count", None);
        let doc = parse(&write(&nbt)).unwrap();
        assert!(doc.view.pointer(&format!("/{SECTION}/Inventory")).is_none());
        assert_eq!(at(&doc, "Ender chest/1/Count"), 30);
    }

    fn at<'a>(doc: &'a TreeDoc, p: &str) -> &'a Value {
        doc.view.pointer(&format!("/{SECTION}/{p}")).unwrap()
    }

    fn put(doc: &mut TreeDoc, p: &str, v: impl Into<Value>) -> Result<(), String> {
        doc.set(&format!("/{SECTION}/{p}"), v.into()).map(|_| ())
    }

    #[test]
    fn slots_read_the_same_in_every_version() {
        for v in [0, 1976, 2586, 3465, 3700, 3955, 4189, 4325, 4671, 5141] {
            let raw = player(v);
            let doc = parse(&raw).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), raw);
            assert_eq!(at(&doc, "Inventory/0"), &serde_json::json!({"Item": "minecraft:iron_sword", "Count": 1, "Damage": 7, "Enchantments": "sharpness 3", "Potion": ""}), "{v}");
            assert_eq!(at(&doc, "Inventory/4/Count"), 20, "{v}");
            assert_eq!(at(&doc, "Inventory/5/Item"), "", "{v}");
            assert_eq!(at(&doc, "Armour/Head/Item"), "minecraft:iron_helmet", "{v}");
            assert_eq!(at(&doc, "Ender chest").as_array().unwrap().len(), 27, "{v}");
        }
    }

    #[test]
    fn slots_are_filled_emptied_and_enchanted() {
        for v in [1976, 3465, 3955, 4325, 5141] {
            let mut doc = parse(&player(v)).unwrap();
            put(&mut doc, "Inventory/5/Item", "minecraft:diamond").unwrap();
            assert_eq!(at(&doc, "Inventory/5/Count"), 1);
            put(&mut doc, "Inventory/5/Count", 64).unwrap();
            put(&mut doc, "Ender chest/26/Item", "minecraft:enchanted_book").unwrap();
            put(&mut doc, "Ender chest/26/Enchantments", "mending 1").unwrap();
            put(&mut doc, "Armour/Off hand/Item", "minecraft:shield").unwrap();
            put(&mut doc, "Armour/Off hand/Enchantments", "unbreaking 3").unwrap();
            put(&mut doc, "Inventory/4/Item", "").unwrap();
            put(&mut doc, "Armour/Head/Item", "").unwrap();
            put(&mut doc, "Inventory/0/Enchantments", "unbreaking 3, sharpness 5").unwrap();
            put(&mut doc, "Inventory/0/Damage", 0).unwrap();
            let again = saved(&doc);
            assert_eq!(at(&again, "Inventory/5"), &serde_json::json!({"Item": "minecraft:diamond", "Count": 64, "Damage": 0, "Enchantments": "", "Potion": ""}));
            assert_eq!(at(&again, "Ender chest/26/Enchantments"), "mending 1");
            assert_eq!(at(&again, "Armour/Off hand/Enchantments"), "unbreaking 3");
            assert_eq!(at(&again, "Inventory/4/Item"), "");
            assert_eq!(at(&again, "Armour/Head/Item"), "");
            assert_eq!(at(&again, "Inventory/0/Enchantments"), "sharpness 5, unbreaking 3");
            assert_eq!(at(&again, "Inventory/0/Damage"), 0);
            // An emptied enchantment list goes away with its tag.
            let mut doc = again;
            put(&mut doc, "Armour/Off hand/Enchantments", "").unwrap();
            let again = saved(&doc);
            let off = |k: &str| [format!("/Inventory/3/{k}"), format!("/equipment/offhand/{k}")].iter().any(|p| again.view.pointer(p).is_some());
            assert!(!off("tag") && !off("components"), "{v}");
        }
    }

    #[test]
    fn a_replaced_item_starts_new_unless_both_wear_out() {
        let mut doc = parse(&player(5141)).unwrap();
        put(&mut doc, "Inventory/0/Item", "minecraft:netherite_sword").unwrap();
        assert_eq!(at(&doc, "Inventory/0/Damage"), 0);
        let again = saved(&doc);
        assert_eq!(again.view.pointer("/Inventory/0/components/minecraft:custom_name").unwrap(), "Edge");
        assert_eq!(at(&again, "Inventory/0/Enchantments"), "sharpness 3");
        put(&mut doc, "Inventory/0/Item", "minecraft:dirt").unwrap();
        assert_eq!(at(&doc, "Inventory/0/Enchantments"), "");
        assert!(saved(&doc).view.pointer("/Inventory/0/components").is_none());
        // Back to what it was: the file is untouched again.
        put(&mut doc, "Inventory/0/Item", "minecraft:iron_sword").unwrap();
        assert_eq!(doc.to_bytes().unwrap(), player(5141));
    }

    #[test]
    fn slots_refuse_what_the_game_would_drop() {
        let mut doc = parse(&player(3955)).unwrap();
        // Not in this version, not an id, over the stack size, unknown or too high enchantments.
        assert!(put(&mut doc, "Inventory/5/Item", "minecraft:pale_oak_log").is_err());
        assert!(put(&mut doc, "Inventory/5/Item", "Diamond").is_err());
        assert!(put(&mut doc, "Inventory/5/Count", 3).is_err());
        assert!(put(&mut doc, "Inventory/4/Count", 65).is_err());
        assert!(put(&mut doc, "Inventory/4/Count", 0).is_err());
        assert!(put(&mut doc, "Inventory/0/Enchantments", "sharpness 256").is_err());
        assert!(put(&mut doc, "Inventory/0/Enchantments", "lunge 1").is_err());
        assert!(put(&mut doc, "Inventory/0/Enchantments", "sharpness").is_err());
        assert!(put(&mut doc, "Inventory/0/Damage", 250).is_err());
        // Items of a mod are accepted by id.
        put(&mut doc, "Inventory/5/Item", "somemod:steel_ingot").unwrap();
        assert_eq!(at(&saved(&doc), "Inventory/5/Count"), 1);
        // Two items moved into one slot.
        let mut doc = parse(&player(3955)).unwrap();
        doc.set("/Inventory/1/Slot", Value::from(5)).unwrap();
        assert_eq!(at(&saved(&doc), "Inventory/5/Item"), "minecraft:cobblestone");
        put(&mut doc, "Inventory/5/Item", "minecraft:diamond").unwrap();
        assert!(doc.to_bytes().is_err());
        // Before 1.13 the damage says which kind of an item it is.
        let mut doc = parse(&player(0)).unwrap();
        assert!(put(&mut doc, "Inventory/5/Item", "minecraft:lapis_lazuli").is_err());
        assert!(put(&mut doc, "Inventory/5/Item", "minecraft:end_rod").is_err());
        assert!(put(&mut doc, "Inventory/0/Enchantments", "mending 1").is_err());
        put(&mut doc, "Inventory/5/Item", "minecraft:dye").unwrap();
        assert!(put(&mut doc, "Inventory/5/Damage", 16).is_err());
        put(&mut doc, "Inventory/5/Damage", 4).unwrap();
        put(&mut doc, "Inventory/6/Item", "minecraft:diamond").unwrap();
        doc = saved(&doc);
        assert_eq!(at(&doc, "Inventory/5/Damage"), 4);
        assert_eq!(at(&doc, "Inventory/6/Item"), "minecraft:diamond");
        put(&mut doc, "Inventory/0/Enchantments", "sharpness 5, unbreaking 3").unwrap();
        put(&mut doc, "Inventory/4/Item", "").unwrap();
        let mut again = saved(&doc);
        assert_eq!(again.view.pointer("/Inventory/0/tag/ench/1/id").unwrap(), 34);
        assert_eq!(at(&again, "Inventory/4/Item"), "");
        // An item only the old versions name starts plain too.
        put(&mut again, "Inventory/0/Item", "minecraft:dye").unwrap();
        let again = saved(&again);
        assert_eq!(at(&again, "Inventory/0/Enchantments"), "");
        assert!(again.view.pointer("/Inventory/0/tag").is_none());
    }

    /// The item's own tags and its row in the slots are one value.
    #[test]
    fn slots_follow_the_items_own_values() {
        let mut doc = parse(&player(4325)).unwrap();
        doc.set("/Inventory/0/components/minecraft:enchantments/minecraft:sharpness", Value::from(4)).unwrap();
        assert_eq!(at(&doc, "Inventory/0/Enchantments"), "sharpness 4");
        put(&mut doc, "Inventory/0/Enchantments", "sharpness 2, mending 1").unwrap();
        assert_eq!(doc.view.pointer("/Inventory/0/components/minecraft:enchantments/minecraft:sharpness").unwrap(), 2);
        doc.set("/Inventory/1/count", Value::from(9)).unwrap();
        assert_eq!(at(&doc, "Inventory/4/Count"), 9);
        assert!(doc.set("/Inventory/1/count", Value::from(100)).is_err());
        let again = saved(&doc);
        assert_eq!(at(&again, "Inventory/0/Enchantments"), "sharpness 2, mending 1");
        assert_eq!(again.view.pointer("/Inventory/1/count").unwrap(), 9);
    }

    fn bedrock_player() -> Vec<u8> {
        use Tag::*;
        let s = |t: &str| String(t.to_string());
        let empty = |slot: i8| compound(vec![("Count", Byte(0)), ("Damage", Short(0)), ("Name", s("")), ("Slot", Byte(slot)), ("WasPickedUp", Byte(0))]);
        let mut inv: Vec<Tag> = (0..36).map(empty).collect();
        inv[0] = compound(vec![
            ("Count", Byte(1)), ("Damage", Short(0)), ("Name", s("minecraft:golden_axe")), ("Slot", Byte(0)), ("WasPickedUp", Byte(0)),
            ("tag", compound(vec![("Damage", Int(4)), ("ench", List(10, vec![compound(vec![("id", Short(10)), ("lvl", Short(1))])]))])),
        ]);
        inv[1] = compound(vec![("Block", c1("name", s("minecraft:stone"))), ("Count", Byte(64)), ("Damage", Short(0)), ("Name", s("minecraft:stone")), ("Slot", Byte(1)), ("WasPickedUp", Byte(0))]);
        let root = compound(vec![("Inventory", List(10, inv)), ("PlayerGameMode", Int(0)), ("identifier", s("minecraft:player"))]);
        write(&Nbt { le: true, header: None, root_name: std::string::String::new(), root })
    }

    #[test]
    fn potions_keep_their_kind() {
        for (v, stored) in [(1139, "tag/Potion"), (3465, "tag/Potion"), (4325, "components/minecraft:potion_contents/potion")] {
            let mut doc = parse(&player(v)).unwrap();
            put(&mut doc, "Inventory/5/Item", "minecraft:splash_potion").unwrap();
            assert_eq!(at(&doc, "Inventory/5/Potion"), "minecraft:water");
            put(&mut doc, "Inventory/5/Potion", "minecraft:strong_healing").unwrap();
            assert!(put(&mut doc, "Inventory/5/Potion", "minecraft:wither").is_err());
            assert!(put(&mut doc, "Inventory/0/Potion", "minecraft:healing").is_err());
            let mut doc = saved(&doc);
            let raw = format!("/Inventory/{}/{stored}", if v < 4325 { 3 } else { 2 });
            assert_eq!(doc.view.pointer(&raw).unwrap(), "minecraft:strong_healing", "{v}");
            // Another kind of bottle holds the same potion, and any other item none.
            put(&mut doc, "Inventory/5/Item", "minecraft:lingering_potion").unwrap();
            put(&mut doc, "Inventory/0/Item", "minecraft:tipped_arrow").unwrap();
            put(&mut doc, "Inventory/0/Potion", "minecraft:poison").unwrap();
            let mut doc = saved(&doc);
            assert_eq!(at(&doc, "Inventory/5/Potion"), "minecraft:strong_healing", "{v}");
            assert_eq!(at(&doc, "Inventory/0/Potion"), "minecraft:poison", "{v}");
            put(&mut doc, "Inventory/5/Item", "minecraft:diamond").unwrap();
            let doc = saved(&doc);
            assert_eq!(at(&doc, "Inventory/5/Potion"), "");
            assert!(doc.view.pointer(&raw).is_none(), "{v}");
        }
        // Java 1.8 says it with the damage; Bedrock always does.
        assert!(!slots::Edition::Java(1).holds_potion("minecraft:potion"));
        let mut doc = parse(&bedrock_player()).unwrap();
        put(&mut doc, "Inventory/2/Item", "minecraft:potion").unwrap();
        put(&mut doc, "Inventory/2/Potion", "minecraft:strong_healing").unwrap();
        let mut doc = saved(&doc);
        assert_eq!(doc.view.pointer("/Inventory/2/Damage").unwrap(), 22);
        assert!(!doc.editable.contains_key("/Inventory/2/Damage"));
        put(&mut doc, "Inventory/2/Item", "minecraft:splash_potion").unwrap();
        assert_eq!(saved(&doc).view.pointer("/Inventory/2/Damage").unwrap(), 22);
    }

    #[test]
    fn bedrock_slots() {
        let raw = bedrock_player();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(at(&doc, "Inventory/0/Enchantments"), "smite 1");
        // Blocks need their block state, so only other items can be added.
        assert!(put(&mut doc, "Inventory/2/Item", "minecraft:dirt").is_err());
        put(&mut doc, "Inventory/2/Item", "minecraft:diamond_sword").unwrap();
        put(&mut doc, "Inventory/2/Enchantments", "sharpness 5, fire_aspect 2").unwrap();
        put(&mut doc, "Inventory/0/Damage", 0).unwrap();
        put(&mut doc, "Inventory/1/Item", "").unwrap();
        let again = saved(&doc);
        assert_eq!(again.view.pointer("/Inventory/2/tag/ench/0"), Some(&serde_json::json!({"id": 9, "lvl": 5})));
        assert_eq!(again.view.pointer("/Inventory/1"), Some(&serde_json::json!({"Count": 0, "Damage": 0, "Name": "", "Slot": 1, "WasPickedUp": 0})));
        let mut doc = again;
        put(&mut doc, "Inventory/2/Item", "").unwrap();
        assert_eq!(saved(&doc).view.pointer("/Inventory/2/Name").unwrap(), "");
    }

    #[test]
    fn the_item_tables_hold_together() {
        let ids: std::collections::HashSet<_> = slots::items().iter().map(|i| i.id).collect();
        assert_eq!(ids.len(), slots::items().len());
        assert!(slots::items().iter().all(|i| (1..=64).contains(&i.stack) && (i.durability == 0 || i.stack == 1)));
        let ed = slots::Edition::Java(5141);
        let sword: Vec<_> = ed.suitable("minecraft:diamond_sword").iter().map(|e| e.id).collect();
        assert!(sword.contains(&"sharpness") && sword.contains(&"sweeping_edge") && !sword.contains(&"efficiency"));
        assert!(ed.suitable("minecraft:dirt").is_empty());
        assert!(slots::Edition::Bedrock.suitable("minecraft:enchanted_book").len() > 35);
    }

    /// Research aid: SAVE_EDITOR_NBT = a folder of player files and `level.dat`s. Each is edited
    /// in several slots, saved and read back, and written to SAVE_EDITOR_NBT_OUT.
    #[test]
    #[ignore]
    fn real_files() {
        let out = std::env::var("SAVE_EDITOR_NBT_OUT").unwrap();
        for e in std::fs::read_dir(std::env::var("SAVE_EDITOR_NBT").unwrap()).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let raw = std::fs::read(e.path()).unwrap();
            let mut d = vec![];
            if std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&raw[..]), &mut d).is_err() {
                d = raw;
            }
            let Ok(mut doc) = parse(&d) else { continue };
            assert_eq!(doc.to_bytes().unwrap(), d, "{name}");
            let Some(rows) = doc.view.get(SECTION).cloned() else { println!("{name}: no slots"); continue };
            let inv = rows["Inventory"].as_array().unwrap();
            let (mut added, mut done) = (0, vec![]);
            for (i, s) in inv.iter().enumerate() {
                if s["Item"] == "" {
                    if added < 3 {
                        let (item, ench) = [("minecraft:diamond_sword", "sharpness 5, unbreaking 3"), ("minecraft:enchanted_book", "mending 1"), ("minecraft:diamond", "")][added];
                        put(&mut doc, &format!("Inventory/{i}/Item"), item).unwrap();
                        put(&mut doc, &format!("Inventory/{i}/Enchantments"), ench).unwrap();
                        added += 1;
                        done.push(format!("+{i} {item}"));
                    }
                } else if i % 4 == 1 {
                    put(&mut doc, &format!("Inventory/{i}/Item"), "").unwrap();
                    done.push(format!("-{i}"));
                } else if s["Enchantments"] != "" {
                    put(&mut doc, &format!("Inventory/{i}/Enchantments"), "unbreaking 3").unwrap();
                    done.push(format!("e{i}"));
                }
            }
            put(&mut doc, "Armour/Head/Item", "minecraft:diamond_helmet").unwrap();
            put(&mut doc, "Armour/Off hand/Item", "").unwrap();
            saved(&doc);
            std::fs::write(format!("{out}/{name}"), doc.to_bytes().unwrap()).unwrap();
            println!("{name}: {}", done.join(" "));
        }
    }

    #[test]
    fn java_and_bedrock() {
        for (le, header) in [(false, false), (true, true)] {
            let raw = sample(le, header);
            let mut doc = parse(&raw).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), raw);
            assert_eq!(doc.view.pointer("/Data/LevelName").unwrap(), "My World");
            doc.set("/Data/Time", Value::from(999)).unwrap();
            doc.set("/Data/Pos/1", Value::from(80.0)).unwrap();
            doc.set("/Data/Inv/2", Value::from(7)).unwrap();
            assert!(doc.set("/Data/hardcore", Value::from(300)).is_err(), "byte range enforced");
            let again = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(again.view.pointer("/Data/Time").unwrap(), 999);
            assert_eq!(again.view.pointer("/Data/Pos/1").unwrap().as_f64(), Some(80.0));
            assert_eq!(again.view.pointer("/Data/Inv/2").unwrap(), 7);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(false, false), 30);
        crate::edit_fuzz::edits_hold("player", &player(3463), 30);
    }
}
