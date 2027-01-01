//! Wartales: `save/*.dat`. `WTA5`, then three parts, each with its size before it and scrambled
//! word by word: a summary for the load list, a signature, and the whole game as hxbit (see
//! `hxbit.rs`), which later versions pack with zlib. The signature is a SHA-1 of the unpacked
//! game folded over itself.
//!
//! Layout from Wortoles (Geoffrey Migliacci, MIT). The game is one tree of objects without an
//! index, so all of it is read to find where the values are. Whole numbers take one or five
//! bytes; an edited one is put in place of the old, and nothing in the file points past it.

use super::fields::{Builder, Checksum, unique, OPEN};
use super::zlib::zlib;
use crate::tree::TreeDoc;
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Wartales save";
/// Real saves unpack to 5 to 10 MB.
const MAX_SIZE: u64 = 256 << 20;
const DEEPEST: usize = 256;
/// Every stack keeps `SALT ^ 31 * count` beside its count.
const SALT: i32 = 1_533_205_357;
/// Only keeps a number inside its field: the game has no such limit.
const MOST: i64 = OPEN;
/// The game's own limits.
const MAX_LEVEL: i64 = 15;
const MAX_JOB: i64 = 5;
const MAX_PATH: i64 = 12;
const MAX_QUALITY: i64 = 3;

const COMPANY: [(&str, &str); 11] = [
    ("Gold", "Krowns"),
    ("Influence", "Influence"),
    ("Happiness", "Happiness"),
    ("ActionPoint", "Valour points"),
    ("Knowledge", "Knowledge"),
    ("Discovery", "Discovery"),
    ("SeaLordsReputation", "Sea reputation"),
    ("PitToken", "Pit fame"),
    ("E2Manpower", "Manpower"),
    ("E2Materials", "Construction materials"),
    ("E2Supply", "Rations"),
];
const PATHS: [(&str, &str); 4] = [("PathMight", "Power and Glory"), ("PathTrade", "Trade and Craftsmanship"), ("PathCrime", "Crime and Chaos"), ("PathMystery", "Mysteries and Wisdom")];
const GEAR: [&str; 6] = ["weapon", "secondaryWeapon", "horseWeapon", "left", "armor", "helmet"];
const STATS: [(&str, &str); 6] =
    [("Strength", "Strength"), ("Dexterity", "Dexterity"), ("Constitution", "Constitution"), ("Willpower", "Willpower"), ("Movement", "Movement"), ("CritHitPercent", "Critical hit")];

fn scramble(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    for (i, w) in out.chunks_exact_mut(4).enumerate() {
        let v = u32::from_le_bytes([w[0], w[1], w[2], w[3]]) ^ (i as u32 * 4) ^ 0xCAFE_CAFE;
        w.copy_from_slice(&v.to_le_bytes());
    }
    out
}

fn signature(body: &[u8]) -> [u8; 20] {
    let mut h: [u8; 20] = Sha1::digest(body).into();
    for i in 0..12 {
        h[i] ^= h[i + 8];
    }
    h
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 64 && d.starts_with(b"WTA5")
}

/// Where the three parts are, their sizes left out.
fn parts(d: &[u8]) -> Option<[std::ops::Range<usize>; 3]> {
    let mut at = 4usize;
    let mut one = || {
        let n = u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize;
        let r = at + 4..(at + 4).checked_add(n)?;
        at = r.end;
        d.get(r.clone()).map(|_| r)
    };
    Some([one()?, one()?, one()?])
}

/// The game, unpacked, and whether it was packed.
fn open(d: &[u8]) -> Option<(Vec<u8>, bool)> {
    let [_, sign, body] = parts(d)?;
    let raw = scramble(&d[body]);
    let (out, packed) = if raw.first() == Some(&0x78) {
        let mut z = flate2::bufread::ZlibDecoder::new(&raw[..]);
        let mut out = vec![];
        z.by_ref().take(MAX_SIZE + 1).read_to_end(&mut out).ok()?;
        // Anything behind the packed data would be lost.
        if out.len() as u64 > MAX_SIZE || z.total_in() != raw.len() as u64 {
            return None;
        }
        (out, true)
    } else {
        (raw, false)
    };
    (scramble(&d[sign]) == signature(&out)).then_some((out, packed))
}

fn put_back(original: &[u8], body: &[u8]) -> Vec<u8> {
    // `parse` opened this very file.
    let (Some([_, sign, at]), Some((old, packed))) = (parts(original), open(original)) else { return original.to_vec() };
    if old == body {
        return original.to_vec();
    }
    let mut out = original[..sign.start].to_vec();
    out.extend(scramble(&signature(body)));
    let data = if packed { zlib(body, 6) } else { body.to_vec() };
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(scramble(&data));
    out.extend(&original[at.end..]);
    out
}

#[derive(Clone, Debug)]
enum Type {
    Int,
    Float,
    Bool,
    Text,
    Bytes,
    Object(String),
    Interface,
    Enum(String),
    Map(Box<Type>, Box<Type>),
    List(Box<Type>),
    /// Name, whether it may be left out, type.
    Fields(Vec<(String, bool, Type)>),
    Maybe(Box<Type>),
    Any,
    Int64,
}

impl Type {
    /// Whether a structure keeps a bit saying if a field of this type is there.
    fn nullable(&self) -> bool {
        !matches!(self, Type::Int | Type::Float | Type::Bool | Type::Int64)
    }
}

struct Class {
    name: String,
    /// Written without saying what it is where only it fits.
    last: bool,
    names: Vec<String>,
    types: Vec<Option<Type>>,
}

/// A value and, for a whole number, where it is and in how many bytes.
#[derive(Clone, Debug, Default)]
enum Val {
    #[default]
    None,
    Int(i32, usize, usize),
    Text(String),
    Ref(i32),
    List(Vec<Val>),
    Map(Vec<(Val, Val)>),
    Fields(HashMap<String, Val>),
}

impl Val {
    fn get(&self, name: &str) -> &Val {
        const NONE: &Val = &Val::None;
        if let Val::Fields(f) = self { f.get(name).unwrap_or(NONE) } else { NONE }
    }

    fn text(&self) -> Option<&str> {
        if let Val::Text(s) = self { Some(s) } else { None }
    }

    fn list(&self) -> &[Val] {
        if let Val::List(l) = self { l } else { &[] }
    }

    fn map(&self) -> &[(Val, Val)] {
        if let Val::Map(l) = self { l } else { &[] }
    }

    fn number(&self) -> Option<i32> {
        if let Val::Int(v, ..) = self { Some(*v) } else { None }
    }
}

struct Object {
    class: String,
    fields: Val,
}

/// What the file says of its own classes.
#[derive(Default)]
struct Schema {
    classes: Vec<Class>,
    by_name: HashMap<String, usize>,
    by_index: HashMap<u16, usize>,
    by_hash: HashMap<u16, usize>,
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

struct Game<'a> {
    r: Reader<'a>,
    schema: &'a Schema,
    seen: HashSet<i32>,
    objects: HashMap<i32, Object>,
    /// Whether the values being read are of use to the screen.
    keep: bool,
    depth: usize,
}

/// How a class is named in the file where more than one fits.
fn hash(name: &str) -> u16 {
    let v = name.chars().fold(1u32, |v, c| v.wrapping_mul(223).wrapping_add(c as u32));
    (1 + (v & 0x3FFF_FFFF) % 65423) as u16
}

/// The classes the screen reads values from.
fn wanted(class: &str) -> bool {
    matches!(class, "st.GameState" | "ent.Player" | "st.Unit" | "st.UnitTrait" | "st.Inventory") || ["st.item.", "st.Item", "st.player.Progress", "st.player.GlobalInventory", "st.unit."].iter().any(|p| class.starts_with(p))
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    /// A class's own number or hash.
    fn key(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }

    fn int(&mut self) -> Option<i32> {
        match self.byte()? {
            0x80 => Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?)),
            b => Some(b.into()),
        }
    }

    /// A length, stored one higher so that 0 can mean "none". Every entry takes at least a byte.
    fn count(&mut self) -> Option<Option<usize>> {
        let n = self.int()?;
        if n == 0 {
            return Some(None);
        }
        let n = usize::try_from(n).ok()? - 1;
        (n <= self.d.len() - self.at).then_some(Some(n))
    }

    fn text(&mut self) -> Option<Option<&'a str>> {
        match self.count()? {
            Some(n) => Some(Some(std::str::from_utf8(self.take(n)?).ok()?)),
            None => Some(None),
        }
    }

    fn kind(&mut self, depth: usize) -> Option<Type> {
        if depth > 32 {
            return None;
        }
        Some(match self.byte()? {
            1 => Type::Int,
            // Flags are one number too.
            17 => {
                self.kind(depth + 1)?;
                Type::Int
            }
            2 => Type::Float,
            3 => Type::Bool,
            4 => Type::Text,
            5 => Type::Bytes,
            6 => Type::Object(self.text()??.to_string()),
            19 => {
                self.text()??;
                Type::Interface
            }
            7 => Type::Enum(self.text()??.to_string()),
            8 => Type::Map(Box::new(self.kind(depth + 1)?), Box::new(self.kind(depth + 1)?)),
            9 | 12 => Type::List(Box::new(self.kind(depth + 1)?)),
            10 => {
                let mut fields = vec![];
                for _ in 0..self.count()?? {
                    self.int()?;
                    fields.push((self.text()??.to_string(), self.byte()? != 0, self.kind(depth + 1)?));
                }
                Type::Fields(fields)
            }
            11 => self.kind(depth + 1)?,
            13 => Type::Maybe(Box::new(self.kind(depth + 1)?)),
            15 => Type::Any,
            16 => Type::Int64,
            _ => return None,
        })
    }

    fn schema(&mut self) -> Option<Schema> {
        if self.text()?? != "HXS" || self.byte()? != 1 {
            return None;
        }
        let mut s = Schema::default();
        while let Some(name) = self.text()? {
            let index = self.key()?;
            self.take(4)?;
            s.by_hash.entry(hash(name)).or_insert(s.classes.len());
            s.by_index.insert(index, s.classes.len());
            s.by_name.insert(name.to_string(), s.classes.len());
            s.classes.push(Class { name: name.to_string(), last: false, names: vec![], types: vec![] });
        }
        self.int()?;
        for c in &mut s.classes {
            self.int()?;
            c.last = self.byte()? != 0;
            for _ in 0..self.count()?? {
                c.names.push(self.text()?.unwrap_or_default().to_string());
            }
            for _ in 0..self.count()?? {
                let none = self.d.get(self.at)? == &0;
                c.types.push(if none { self.byte().map(|_| None)? } else { Some(self.kind(0)?) });
            }
            if c.names.len() != c.types.len() {
                return None;
            }
        }
        Some(s)
    }
}

impl<'a> Game<'a> {
    /// All of it: the reading has to end where the file does.
    fn read(r: Reader<'a>, schema: &'a Schema) -> Option<(HashMap<i32, Object>, i32)> {
        let mut g = Game { r, schema, seen: HashSet::new(), objects: HashMap::new(), keep: false, depth: 0 };
        let Val::Ref(root) = g.object("st.GameState")? else { return None };
        (g.r.at == g.r.d.len()).then_some((g.objects, root))
    }

    /// An object where `class` fits, or one of those made from it.
    fn object(&mut self, class: &str) -> Option<Val> {
        let uid = self.r.int()?;
        if uid == 0 {
            return Some(Val::None);
        }
        if self.seen.contains(&uid) {
            return Some(Val::Ref(uid));
        }
        let s = self.schema;
        let i = match s.by_name.get(class).filter(|&&i| s.classes[i].last) {
            Some(i) => i,
            None => s.by_hash.get(&self.r.key()?)?,
        };
        self.body(uid, &s.classes[*i])
    }

    /// An object that could be of any class.
    fn any_object(&mut self) -> Option<Val> {
        let uid = self.r.int()?;
        if uid == 0 {
            return Some(Val::None);
        }
        if self.seen.contains(&uid) {
            return Some(Val::Ref(uid));
        }
        let s = self.schema;
        let i = s.by_index.get(&self.r.key()?)?;
        self.body(uid, &s.classes[*i])
    }

    fn body(&mut self, uid: i32, class: &'a Class) -> Option<Val> {
        self.seen.insert(uid);
        let before = std::mem::replace(&mut self.keep, wanted(&class.name));
        let mut fields = HashMap::new();
        for (name, t) in class.names.iter().zip(&class.types) {
            let v = self.value(t.as_ref()?)?;
            if self.keep {
                fields.insert(name.as_str(), v);
            }
        }
        if self.keep {
            let fields = fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
            self.objects.insert(uid, Object { class: class.name.clone(), fields: Val::Fields(fields) });
        }
        self.keep = before;
        Some(Val::Ref(uid))
    }

    fn value(&mut self, t: &'a Type) -> Option<Val> {
        if self.depth > DEEPEST {
            return None;
        }
        self.depth += 1;
        let v = self.value_of(t);
        self.depth -= 1;
        v
    }

    fn value_of(&mut self, t: &'a Type) -> Option<Val> {
        Some(match t {
            Type::Int => {
                let at = self.r.at;
                let v = self.r.int()?;
                Val::Int(v, at, self.r.at - at)
            }
            Type::Float => self.r.take(4).map(|_| Val::None)?,
            Type::Int64 => self.r.take(8).map(|_| Val::None)?,
            Type::Bool => (self.r.byte()? < 2).then_some(Val::None)?,
            Type::Text => match self.r.text()? {
                Some(s) if self.keep => Val::Text(s.to_string()),
                _ => Val::None,
            },
            Type::Bytes => self.skip_bytes()?,
            Type::Object(class) => self.object(class)?,
            Type::Interface => self.any_object()?,
            Type::Enum(name) => {
                let Some(i) = self.r.byte()?.checked_sub(1) else { return Some(Val::None) };
                let s = self.schema;
                let e = &s.classes[*s.by_name.get(name)?];
                match e.types.get(usize::from(i))? {
                    // What a case carries comes without a word on which parts are there.
                    Some(Type::Fields(f)) => {
                        for (_, _, t) in f {
                            self.value(t)?;
                        }
                    }
                    Some(t) => self.value(t).map(|_| ())?,
                    None => {}
                }
                Val::None
            }
            Type::List(t) => {
                let Some(n) = self.r.count()? else { return Some(Val::None) };
                let mut out = vec![];
                for _ in 0..n {
                    let v = self.value(t)?;
                    if self.keep {
                        out.push(v);
                    }
                }
                Val::List(out)
            }
            Type::Map(k, v) => {
                let Some(n) = self.r.count()? else { return Some(Val::None) };
                let mut out = vec![];
                for _ in 0..n {
                    let pair = (self.value(k)?, self.value(v)?);
                    if self.keep {
                        out.push(pair);
                    }
                }
                Val::Map(out)
            }
            Type::Fields(fields) => {
                let Some(there) = self.r.int()?.checked_sub(1).filter(|b| *b >= 0) else { return Some(Val::None) };
                let mut bit = 0;
                let mut out = HashMap::new();
                for (name, spare, t) in fields {
                    if *spare || t.nullable() {
                        let here = there.checked_shr(bit)? & 1 == 1;
                        bit += 1;
                        if !here {
                            continue;
                        }
                    }
                    let v = self.value(t)?;
                    if self.keep {
                        out.insert(name.clone(), v);
                    }
                }
                Val::Fields(out)
            }
            Type::Maybe(t) => match self.r.byte()? {
                0 => Val::None,
                1 => self.value(t)?,
                _ => return None,
            },
            Type::Any => self.any()?,
        })
    }

    fn skip_bytes(&mut self) -> Option<Val> {
        if let Some(n) = self.r.count()? {
            self.r.take(n)?;
        }
        Some(Val::None)
    }

    /// A value that says itself what it is.
    fn any(&mut self) -> Option<Val> {
        if self.depth > DEEPEST {
            return None;
        }
        self.depth += 1;
        match self.r.byte()? {
            0..=2 => {}
            3 => self.r.int().map(|_| ())?,
            4 => self.r.take(4).map(|_| ())?,
            5 => {
                for _ in 0..self.r.int()? {
                    self.r.text()?;
                    self.any()?;
                }
            }
            6 => self.r.text().map(|_| ())?,
            7 => {
                for _ in 0..self.r.int()? {
                    self.any()?;
                }
            }
            8 => self.skip_bytes().map(|_| ())?,
            9 => self.any_object().map(|_| ())?,
            _ => return None,
        }
        self.depth -= 1;
        Some(Val::None)
    }
}

type Names = HashMap<(&'static str, &'static str), &'static str>;

/// A thing's name in the game: `of` is "i" for an item, "c" for a class, "t" for a trait. Those
/// not listed are called what the save calls them.
fn name_of(of: &str, id: &str) -> String {
    static NAMES: OnceLock<Names> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        crate::packed_text!("fmt/data/wartales_names.tsv").lines().filter_map(|l| l.split_once('\t')).filter_map(|(of, l)| l.split_once('\t').map(|(id, name)| ((of, id), name))).collect()
    });
    if let Some(name) = names.get(&(of, id)) {
        return name.to_string();
    }
    let (mut out, mut last) = (String::new(), ' ');
    for c in id.chars().map(|c| if c == '_' { ' ' } else { c }) {
        if last != ' ' && (c.is_uppercase() && !last.is_uppercase() || c.is_ascii_digit() && !last.is_ascii_digit()) {
            out.push(' ');
        }
        out.push(c);
        last = c;
    }
    out
}

/// Puts the changed numbers in. A tag is "where, bytes", and for a stack its check's as well.
fn write(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let mut puts: Vec<(usize, usize, i32)> = vec![];
    for (tag, v) in changes {
        let v: i32 = v.parse().map_err(|_| problem!(Whole))?;
        let tag: Vec<usize> = tag.split(' ').filter_map(|n| n.parse().ok()).collect();
        match tag[..] {
            [at, n] => puts.push((at, n, v)),
            [at, n, check, m] => puts.extend([(at, n, v), (check, m, SALT ^ v.wrapping_mul(31))]),
            // A number the save has twice.
            [at, n, copy, m, _] => puts.extend([(at, n, v), (copy, m, v)]),
            _ => return Err(problem!(Repack, "the save could not be written").into()),
        }
    }
    puts.sort_unstable();
    for (at, n, v) in puts.into_iter().rev() {
        let mut new = vec![];
        if (0..0x80).contains(&v) {
            new.push(v as u8);
        } else {
            new.push(0x80);
            new.extend(v.to_le_bytes());
        }
        d.splice(at..at + n, new);
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Wartales save").into());
    }
    let (body, _) = open(d).ok_or(problem!(CutOff))?;
    view(d, &body).ok_or_else(|| problem!(Damaged, "the company could not be read").into())
}

fn whole(b: &mut Builder, path: &[&str], v: &Val, lo: i64, hi: i64) {
    if let Val::Int(v, at, n) = *v {
        // What the game itself wrote stays a value that can be put back.
        let now = i64::from(v);
        b.count(path, now, lo.min(now), hi.max(now), format!("{at} {n}"));
    }
}

/// A number that is kept a second time, written to both places. A copy that says something else
/// is left alone.
fn twice(b: &mut Builder, path: &[&str], v: &Val, copy: Option<&Val>, lo: i64, hi: i64) {
    match (v, copy) {
        (&Val::Int(v, at, n), Some(&Val::Int(other, to, m))) if v == other => {
            let now = i64::from(v);
            b.count(path, now, lo.min(now), hi.max(now), format!("{at} {n} {to} {m} 0"));
        }
        _ => whole(b, path, v, lo, hi),
    }
}

/// How many are in one place of an inventory.
fn stack(b: &mut Builder, path: &[&str], cell: &Val) {
    if let (&Val::Int(v, at, n), &Val::Int(check, to, m)) = (cell.get("count"), cell.get("chk")) {
        // A check that isn't the usual one is of a version this doesn't know.
        if check == 0 || check == SALT ^ v.wrapping_mul(31) {
            b.count(path, v.into(), 1.min(v.into()), MOST.max(v.into()), format!("{at} {n} {to} {m}"));
        } else {
            b.info(path, v);
        }
    }
}

fn view(original: &[u8], d: &[u8]) -> Option<TreeDoc> {
    let mut r = Reader { d, at: 0 };
    let schema = r.schema()?;
    let (objects, root) = Game::read(r, &schema)?;
    let at = |v: &Val| if let Val::Ref(uid) = v { objects.get(uid) } else { None };
    let game = &objects.get(&root)?.fields;
    let player = &at(game.get("player"))?.fields;
    let find = |class: &str| objects.values().find(|o| o.class == class).map(|o| &o.fields);
    let mut b = Builder::new(d);

    if let Some(name) = game.get("gameName").text() {
        b.info(&["Company", "Save name"], name);
    }
    let cells = find("st.player.GlobalInventory").and_then(|g| at(g.get("globalInventory"))).map(|o| o.fields.get("content").list()).unwrap_or_default();
    for (id, name) in COMPANY {
        if let Some(cell) = cells.iter().find(|c| at(c.get("k")).is_some_and(|k| k.fields.get("kind").text() == Some(id))) {
            stack(&mut b, &["Company", name], cell);
        }
    }

    let (mut people, mut trades, mut worn) = (vec![], vec![], vec![]);
    // A piece can be met twice, on someone and in the bag. It is one piece, so it is listed once.
    let mut met = vec![];
    let mut gear = |b: &mut Builder, seen: &mut Vec<String>, label: String, item: &Object| {
        let Val::Int(_, place, _) = *item.fields.get("quality") else { return };
        if !met.contains(&place) {
            met.push(place);
            let label = unique(seen, &label);
            whole(b, &["Gear", &label, "Quality"], item.fields.get("quality"), 0, MAX_QUALITY);
            whole(b, &["Gear", &label, "Level"], item.fields.get("level"), 1, MAX_LEVEL);
        }
    };
    let called = |item: &Object| item.fields.get("kind").text().map(|k| name_of("i", k));
    for unit in player.get("allUnits").list().iter().filter_map(at) {
        let unit = &unit.fields;
        let who = unique(&mut people, unit.get("name").text().filter(|n| !n.is_empty()).unwrap_or("Companion"));
        // Later versions keep the class and its progress in objects of their own.
        let class = unit.get("systemData").map().iter().filter_map(|(_, v)| at(v)).find(|o| o.class == "st.unit.UnitClassesData").and_then(|o| at(o.fields.get("base"))).map(|o| &o.fields);
        let progress = class.and_then(|c| at(c.get("_progress"))).map_or(unit, |o| &o.fields);
        if let Some(kind) = unit.get("overrideUnitClass").text().or(class.unwrap_or(unit).get("kind").text()) {
            b.info(&["Party", &who, "Class"], name_of("c", kind));
        }
        whole(&mut b, &["Party", &who, "Level"], progress.get("level"), 1, MAX_LEVEL);
        whole(&mut b, &["Party", &who, "Experience"], progress.get("xp"), 0, MOST);
        whole(&mut b, &["Party", &who, "Attribute points"], unit.get("aptitudePoints"), 0, MOST);
        whole(&mut b, &["Party", &who, "Base wage"], unit.get("baseSalary"), 0, MOST);
        for (id, name) in STATS {
            // Points put in by hand; what the class brings is marked "base".
            let mut own = unit.get("upgrades").list().iter().filter(|u| u.get("a").text() == Some(id));
            if let (Some(u), None) = (own.next(), own.next()) {
                whole(&mut b, &["Bonuses", &who, name], u.get("v"), 0, MOST);
            }
        }
        for t in unit.get("traits").list().iter().filter_map(at).map(|o| &o.fields) {
            // A trait with experience is a profession; so is the one at work now.
            let id = t.get("kind").text().unwrap_or_default();
            // The unit keeps the level of each of its jobs once more.
            let job = unit.get("jobsLevel").map().iter().find(|(k, _)| k.text() == Some(id)).map(|(_, v)| v);
            if job.is_some() || t.get("xp").number().is_some_and(|x| x > 0) {
                let label = unique(&mut trades, &format!("{who}: {}", name_of("t", id)));
                twice(&mut b, &["Professions", &label, "Level"], t.get("level"), job, 0, MAX_JOB);
                whole(&mut b, &["Professions", &label, "Experience"], t.get("xp"), 0, MOST);
            }
        }
        for item in GEAR.iter().filter_map(|slot| at(unit.get(slot))) {
            if let Some(name) = called(item) {
                gear(&mut b, &mut worn, format!("{who}: {name}"), item);
            }
        }
    }

    let mut names = vec![];
    for cell in at(player.get("inventory")).map(|o| o.fields.get("content").list()).unwrap_or_default() {
        let Some((item, name)) = at(cell.get("k")).and_then(|i| Some((i, called(i)?))) else { continue };
        if matches!(item.class.as_str(), "st.item.Weapon" | "st.item.Armor" | "st.item.Helmet" | "st.item.Quality") {
            gear(&mut b, &mut worn, name, item);
        } else {
            let name = unique(&mut names, &name);
            stack(&mut b, &["Inventory", &name], cell);
        }
    }

    if let Some(progress) = find("st.player.Progress") {
        for p in progress.get("pathInfo").list() {
            if let Some((_, name)) = PATHS.iter().find(|(id, _)| p.get("path").text() == Some(id)) {
                whole(&mut b, &["Paths", name, "Level"], p.get("level"), 1, MAX_PATH);
                whole(&mut b, &["Paths", name, "Experience"], p.get("xp"), 0, MOST);
            }
        }
    }
    if b.is_empty() {
        return None;
    }
    b.inside(original, put_back);
    Some(b.finish_with(KIND, Checksum::None, Some(write)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn int(v: i32) -> Vec<u8> {
        if (0..0x80).contains(&v) { vec![v as u8] } else { [&[0x80][..], &v.to_le_bytes()].concat() }
    }

    fn text(s: &str) -> Vec<u8> {
        [int(s.len() as i32 + 1), s.as_bytes().to_vec()].concat()
    }

    fn many(l: &[Vec<u8>]) -> Vec<u8> {
        [int(l.len() as i32 + 1), l.concat()].concat()
    }

    fn of(class: &str) -> Vec<u8> {
        [vec![6], text(class)].concat()
    }

    fn list(t: Vec<u8>) -> Vec<u8> {
        [vec![9], t].concat()
    }

    fn parts_of(fields: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let one = |(n, t): &(&str, Vec<u8>)| [int(4), text(n), vec![0], t.clone()].concat();
        [vec![10], many(&fields.iter().map(one).collect::<Vec<_>>())].concat()
    }

    /// An object: its number, its class unless only that fits, its values.
    fn thing(uid: i32, class: &str, fields: &[Vec<u8>]) -> Vec<u8> {
        [int(uid), if class.is_empty() { vec![] } else { hash(class).to_be_bytes().to_vec() }, fields.concat()].concat()
    }

    fn stacked(count: i32, item: Vec<u8>) -> Vec<u8> {
        [int(2), int(SALT ^ 31 * count), int(count), item].concat()
    }

    fn body() -> Vec<u8> {
        let (whole, words) = (vec![1u8], vec![4u8]);
        let cell = parts_of(&[("chk", whole.clone()), ("count", whole.clone()), ("k", of("st.Item"))]);
        let classes: Vec<(&str, bool, Vec<(&str, Vec<u8>)>)> = vec![
            ("st.GameState", false, vec![("gameName", words.clone()), ("time", vec![2]), ("player", of("ent.Player")), ("inventory", of("st.player.GlobalInventory")), ("progress", of("st.player.Progress")), ("globals", vec![15])]),
            ("ent.Player", false, vec![("allUnits", list(of("st.Unit"))), ("inventory", of("st.Inventory"))]),
            (
                "st.Unit",
                false,
                vec![
                    ("name", words.clone()),
                    ("kind", words.clone()),
                    ("level", whole.clone()),
                    ("xp", whole.clone()),
                    ("aptitudePoints", whole.clone()),
                    ("baseSalary", whole.clone()),
                    ("traits", list(of("st.UnitTrait"))),
                    ("upgrades", list(parts_of(&[("a", words.clone()), ("base", vec![3]), ("v", whole.clone())]))),
                    ("weapon", of("st.Item")),
                    ("jobsLevel", vec![8, 4, 1]),
                ],
            ),
            ("st.UnitTrait", false, vec![("kind", words.clone()), ("level", whole.clone()), ("xp", whole.clone())]),
            ("st.Inventory", true, vec![("content", list(cell))]),
            ("st.Item", false, vec![("kind", words.clone())]),
            ("st.item.Weapon", false, vec![("kind", words.clone()), ("quality", whole.clone()), ("level", whole.clone())]),
            ("st.player.GlobalInventory", false, vec![("globalInventory", of("st.Inventory"))]),
            ("st.player.Progress", false, vec![("pathInfo", list(parts_of(&[("level", whole.clone()), ("path", words.clone()), ("xp", whole.clone())])))]),
        ];
        let mut d = [text("HXS"), vec![1]].concat();
        for (i, (name, ..)) in classes.iter().enumerate() {
            d.extend([text(name), (i as u16).to_be_bytes().to_vec(), vec![0; 4]].concat());
        }
        d.push(0);
        let mut about = vec![];
        for (_, last, fields) in &classes {
            about.extend([int(1), vec![u8::from(*last)]].concat());
            about.extend(many(&fields.iter().map(|f| text(f.0)).collect::<Vec<_>>()));
            about.extend(many(&fields.iter().map(|f| f.1.clone()).collect::<Vec<_>>()));
        }
        d.extend(int(about.len() as i32));
        d.extend(about);
        let item = |uid, kind| thing(uid, "st.Item", &[text(kind)]);
        let weapon = thing(20, "st.item.Weapon", &[text("DaggerStart"), int(1), int(3)]);
        let miner = thing(21, "st.UnitTrait", &[text("Miner"), int(2), int(500)]);
        let bonus = [int(2), text("Strength"), vec![0], int(4)].concat();
        let jobs = many(&[[text("Miner"), int(2)].concat()]);
        let unit = thing(10, "st.Unit", &[text("Ann"), text("Swordman"), int(5), int(200), int(1), int(14), many(&[miner]), many(&[bonus]), weapon, jobs]);
        let bag = thing(11, "", &[many(&[stacked(12, item(30, "IronOre")), vec![0], stacked(1, int(20))])]);
        let player = thing(2, "ent.Player", &[many(&[unit]), bag]);
        let purse = thing(3, "st.player.GlobalInventory", &[thing(12, "", &[many(&[stacked(317, item(31, "Gold")), stacked(58, item(32, "Influence"))])])]);
        let path = [int(2), int(3), text("PathCrime"), int(40)].concat();
        let progress = thing(4, "st.player.Progress", &[many(&[path])]);
        // The last value says itself what it is: a list of a number, a text and an object seen before.
        let globals = [vec![7], int(3), vec![3], int(500), vec![6], text("x"), vec![9], int(10)].concat();
        d.extend(thing(1, "st.GameState", &[text("Save"), 1.5f32.to_le_bytes().to_vec(), player, purse, progress, globals]));
        d
    }

    fn file(packed: bool) -> Vec<u8> {
        let part = |b: &[u8]| [(b.len() as u32).to_le_bytes().to_vec(), scramble(b)].concat();
        let b = body();
        let raw = if packed { zlib(&b, 6) } else { b.clone() };
        [b"WTA5".to_vec(), part(b"oy8:gameNamey4:Saveg"), part(&signature(&b)), part(&raw)].concat()
    }

    #[test]
    fn edits_change_only_their_own_numbers() {
        for packed in [false, true] {
            let d = file(packed);
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            assert_eq!((&t.view["Company"]["Krowns"], &t.view["Inventory"]["Iron Ore"], &t.view["Party"]["Ann"]["Class"]), (&317.into(), &12.into(), &"Swordsman".into()));
            for (p, v) in [("/Company/Krowns", 100_000), ("/Inventory/Iron Ore", 300), ("/Party/Ann/Level", 15), ("/Party/Ann/Experience", 5), ("/Professions/Ann: Miner/Level", 5), ("/Paths/Crime and Chaos/Level", 12)] {
                t.set(p, Value::from(v)).unwrap();
            }
            assert!(t.set("/Party/Ann/Level", 16.into()).is_err());
            let out = t.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert_eq!(again.view, t.view);
            let (new, _) = open(&out).unwrap();
            assert!(super::super::find_bytes(&new, &int(SALT ^ (31 * 100_000))).is_some());
            assert!(super::super::find_bytes(&new, &many(&[[text("Miner"), int(5)].concat()])).is_some());
        }
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = file(false);
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
        let b = body();
        for n in 0..b.len() {
            let mut x = b.clone();
            x[n] ^= 0xFF;
            let _ = view(&d, &x);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("plain", &file(false), 30);
        crate::edit_fuzz::edits_hold("packed", &file(true), 30);
    }
}
