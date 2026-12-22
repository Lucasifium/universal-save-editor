//! The binary form of an SCS truck simulator save ("BSII"), which Euro Truck Simulator 2
//! and American Truck Simulator write unless the player asks for text.
//!
//! The file is a run of blocks. Block type 0 describes a structure (its number, name and
//! typed fields, or a zero byte that ends the file); any other type is a unit of the
//! structure with that number: its name, then the fields in the described order. Short
//! names are packed into 64 bits, twelve letters in base 38. The view uses the same names
//! and layout as the text form (`fmt::sii`), so one screen serves both, and edits are
//! written in place.
//!
//! Layout checked against public saves of versions 2 and 3; the value types come from
//! public notes on SII_Decrypt (facts only).

use crate::tree::{child, f32_value, int_in, round_f32, unique_key, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

const LETTERS: &[u8; 37] = b"0123456789abcdefghijklmnopqrstuvwxyz_";

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"BSII") && matches!(d.get(4..8), Some([1..=3, 0, 0, 0]))
}

type Choices = Arc<Vec<(u32, String)>>;

/// What one stored value is.
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Text,
    /// A short name packed into 64 bits.
    Name,
    F32,
    I32,
    U32,
    I16,
    U16,
    I64,
    U64,
    Bool,
    /// One of a list of words the file itself gives.
    Choice(Choices),
    /// The name of another unit.
    Link,
    /// Position and rotation.
    Placement,
    /// Several values of one kind in a row (a position, a color).
    Row(Box<Kind>, usize),
    /// A count, then that many.
    List(Box<Kind>),
}

fn kind(t: u32, version: u32, choices: &mut Option<Choices>) -> Option<Kind> {
    use Kind::*;
    let row = |k, n| Row(Box::new(k), n);
    Some(match t {
        0x01 => Text,
        0x03 => Name,
        0x05 => F32,
        0x07 => row(F32, 2),
        0x09 => row(F32, 3),
        0x11 => row(I32, 3),
        0x17 => row(F32, 4),
        0x19 if version == 1 => row(F32, 7),
        0x19 => Placement,
        0x25 => I32,
        0x27 | 0x2f => U32,
        0x29 => I16,
        0x2b => U16,
        0x31 => I64,
        0x33 => U64,
        0x35 => Bool,
        0x37 => Choice(choices.take()?),
        0x39 | 0x3b | 0x3d => Link,
        // The list form of a type has the next number.
        0x02 | 0x04 | 0x06 | 0x08 | 0x0a | 0x12 | 0x18 | 0x1a | 0x26 | 0x28 | 0x2a | 0x2c | 0x32 | 0x34 | 0x36 | 0x3a | 0x3c | 0x3e => {
            List(Box::new(kind(t - 1, version, choices)?))
        }
        _ => return None,
    })
}

fn unpack_name(mut v: u64) -> Option<String> {
    let mut s = String::new();
    while v > 0 {
        s.push(char::from(*LETTERS.get(((v % 38) as usize).checked_sub(1)?)?));
        v /= 38;
    }
    Some(s)
}

fn pack_name(s: &str) -> Result<u64, String> {
    if s.len() > 12 {
        return Err("this name can be at most 12 characters long".into());
    }
    s.bytes().rev().try_fold(0u64, |v, c| {
        let n = LETTERS.iter().position(|&l| l == c).ok_or("this name can only hold a-z, 0-9 and _")?;
        Ok(v * 38 + n as u64 + 1)
    })
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let b = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(b)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }
    fn text(&mut self) -> Option<&'a [u8]> {
        let n = self.u32()? as usize;
        self.take(n)
    }
    /// A name from a structure's description; every unit repeats it, so an absurd one is refused.
    fn name(&mut self) -> Option<String> {
        std::str::from_utf8(self.text().filter(|n| n.len() <= 128)?).ok().map(str::to_string)
    }
    /// A unit's name as the text form writes it: `_nameless.1d9.b9a0.91a0`, `garage.lyon`.
    fn link(&mut self) -> Option<String> {
        match self.u8()? {
            0 => Some("null".into()),
            0xff => {
                let v = self.u64()?;
                let groups: Vec<u64> = (0..4).rev().map(|i| v >> (16 * i) & 0xffff).skip_while(|&g| g == 0).collect();
                let mut s = String::from("_nameless");
                for (i, g) in groups.iter().enumerate() {
                    s += &if i == 0 { format!(".{g:x}") } else { format!(".{g:04x}") };
                }
                Some(s)
            }
            n => {
                let mut parts = Vec::with_capacity(n.into());
                for _ in 0..n {
                    let v = self.u64()?;
                    parts.push(unpack_name(v).unwrap_or_else(|| format!("{v:016x}")));
                }
                Some(parts.join("."))
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    kind: Kind,
}

#[derive(Clone, Debug)]
struct BsiiBackend {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
}

fn to_bytes(kind: &Kind, v: &Value) -> Result<Vec<u8>, String> {
    let int = |min: i128, max: i128| int_in(v, min, max, "this number");
    Ok(match kind {
        Kind::Text => {
            let s = v.as_str().ok_or("must be text")?;
            let mut b = u32::try_from(s.len()).map_err(|_| "this text is too long")?.to_le_bytes().to_vec();
            b.extend(s.as_bytes());
            b
        }
        Kind::Name => pack_name(v.as_str().ok_or("must be text")?)?.to_le_bytes().to_vec(),
        Kind::F32 => {
            let f = v.as_f64().ok_or("must be a number")? as f32;
            if !f.is_finite() {
                return Err("this number is too large".into());
            }
            f.to_le_bytes().to_vec()
        }
        Kind::I16 => (int(i16::MIN.into(), i16::MAX.into())? as i16).to_le_bytes().to_vec(),
        Kind::U16 => (int(0, u16::MAX.into())? as u16).to_le_bytes().to_vec(),
        Kind::I32 => (int(i32::MIN.into(), i32::MAX.into())? as i32).to_le_bytes().to_vec(),
        Kind::U32 => (int(0, u32::MAX.into())? as u32).to_le_bytes().to_vec(),
        Kind::I64 => (int(i64::MIN.into(), i64::MAX.into())? as i64).to_le_bytes().to_vec(),
        Kind::U64 => (int(0, u64::MAX.into())? as u64).to_le_bytes().to_vec(),
        Kind::Bool => vec![u8::from(v.as_bool().ok_or("must be on/off")?)],
        Kind::Choice(c) => {
            let s = v.as_str().ok_or("must be text")?;
            let found = c.iter().find(|(_, name)| name == s).ok_or_else(|| {
                let names: Vec<&str> = c.iter().map(|(_, n)| n.as_str()).collect();
                format!("must be one of: {}", names.join(", "))
            })?;
            found.0.to_le_bytes().to_vec()
        }
        Kind::Link | Kind::Placement | Kind::Row(..) | Kind::List(_) => return Err("this value can't be edited".into()),
    })
}

impl Backend for BsiiBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (id, v) in changes {
            let l = &self.leaves[*id];
            p.add(l.start, l.end, to_bytes(&l.kind, v)?);
        }
        p.apply(&self.raw)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        if self.leaves[leaf].kind == Kind::F32 {
            round_f32(v)
        } else {
            v
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        to_bytes(&self.leaves[leaf].kind, v).map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

struct Build<'a> {
    r: Reader<'a>,
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
}

impl Build<'_> {
    fn value(&mut self, kind: &Kind, ptr: &str) -> Option<Value> {
        let start = self.r.at;
        // `None` in the pair: shown, but not editable.
        let (shown, edit) = match kind {
            Kind::Text => {
                let b = self.r.text()?;
                match std::str::from_utf8(b) {
                    Ok(s) => (Value::from(s), true),
                    Err(_) => (Value::from(String::from_utf8_lossy(b)), false),
                }
            }
            Kind::Name => {
                let v = self.r.u64()?;
                match unpack_name(v).filter(|s| pack_name(s) == Ok(v)) {
                    Some(s) => (Value::from(s), true),
                    None => (Value::from(format!("{v:016x}")), false),
                }
            }
            Kind::F32 => {
                let f = self.r.f32()?;
                (f32_value(f), f.is_finite())
            }
            Kind::I16 => (Value::from(i16::from_le_bytes(self.r.take(2)?.try_into().ok()?)), true),
            Kind::U16 => (Value::from(u16::from_le_bytes(self.r.take(2)?.try_into().ok()?)), true),
            Kind::I32 => (Value::from(self.r.u32()? as i32), true),
            Kind::U32 => (Value::from(self.r.u32()?), true),
            Kind::I64 => (Value::from(self.r.u64()? as i64), true),
            Kind::U64 => (Value::from(self.r.u64()?), true),
            Kind::Bool => match self.r.u8()? {
                b @ 0..=1 => (Value::from(b == 1), true),
                _ => return None,
            },
            Kind::Choice(c) => {
                let v = self.r.u32()?;
                match c.iter().find(|(n, _)| *n == v) {
                    // A word that stands for two numbers would be written back as the first.
                    Some((_, s)) => (Value::from(s.as_str()), c.iter().filter(|(_, o)| o == s).count() == 1),
                    None => (Value::from(v), false),
                }
            }
            Kind::Link => (Value::from(self.r.link()?), false),
            Kind::Placement => {
                let mut f = [0f32; 8];
                for v in &mut f {
                    *v = self.r.f32()?;
                }
                // The fourth number holds the map sector, 12 bits each way.
                let sector = f[3] as i64;
                let x = f64::from(f[0]) + ((((sector & 0xfff) - 2048) << 9) as f64);
                let z = f64::from(f[2]) + ((((sector >> 12 & 0xfff) - 2048) << 9) as f64);
                (Value::from(format!("({x}, {}, {z}) ({}; {}, {}, {})", f[1], f[4], f[5], f[6], f[7])), false)
            }
            Kind::Row(k, n) => {
                return (0..*n).map(|i| self.value(k, &format!("{ptr}/{i}"))).collect::<Option<Vec<_>>>().map(Value::Array);
            }
            Kind::List(k) => {
                let n = self.r.u32()? as usize;
                if n > self.r.d.len() - self.r.at {
                    return None;
                }
                return (0..n).map(|i| self.value(k, &format!("{ptr}/{i}"))).collect::<Option<Vec<_>>>().map(Value::Array);
            }
        };
        if edit {
            self.editable.insert(ptr.to_string(), self.leaves.len());
            self.leaves.push(Leaf { start, end: self.r.at, kind: kind.clone() });
        }
        Some(shown)
    }
}

struct Structure {
    name: String,
    fields: Vec<(String, Kind)>,
}

fn structure(r: &mut Reader, version: u32) -> Option<(u32, Structure)> {
    let id = r.u32().filter(|&id| id != 0)?;
    let name = r.name()?;
    let mut fields = vec![];
    loop {
        let t = r.u32()?;
        if t == 0 {
            return Some((id, Structure { name, fields }));
        }
        let key = r.name()?;
        let mut choices = None;
        if t == 0x37 {
            let n = r.u32().filter(|&n| n <= 256)?;
            choices = Some(Arc::new((0..n).map(|_| Some((r.u32()?, r.name()?))).collect::<Option<Vec<_>>>()?));
        }
        fields.push((key, kind(t, version, &mut choices)?));
    }
}

/// Walks the blocks, handing each unit to `unit` with the reader at its name.
fn walk<'a>(b: &mut Build<'a>, mut unit: impl FnMut(&mut Build<'a>, &Structure) -> Option<()>) -> Option<()> {
    b.r.at = 4;
    let version = b.r.u32()?;
    let mut known: HashMap<u32, Structure> = HashMap::new();
    loop {
        match b.r.u32()? {
            0 => match b.r.u8()? {
                0 => return (b.r.at == b.r.d.len()).then_some(()),
                1 => {
                    let (id, s) = structure(&mut b.r, version)?;
                    known.insert(id, s);
                }
                _ => return None,
            },
            t => unit(b, known.get(&t)?)?,
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| "this binary SII file is damaged or of a newer kind".into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    if !looks(d) {
        return None;
    }
    let new = || Build { r: Reader { d, at: 0 }, leaves: vec![], editable: HashMap::new() };
    // As in the text form, a type seen once is named by its type alone. That takes a first
    // pass over the file.
    let mut counts: HashMap<String, usize> = HashMap::new();
    walk(&mut new(), |b, s| {
        b.r.link()?;
        for (_, k) in &s.fields {
            skip(&mut b.r, k)?;
        }
        *counts.entry(s.name.clone()).or_default() += 1;
        Some(())
    })?;
    let mut b = new();
    let mut root = Map::new();
    walk(&mut b, |b, s| {
        let name = b.r.link()?;
        let key = if counts[&s.name] == 1 { s.name.clone() } else { unique_key(&root, &format!("{} : {name}", s.name)) };
        let ptr = child("", &key);
        let mut map = Map::new();
        for (field, k) in &s.fields {
            let field = unique_key(&map, field);
            let v = b.value(k, &child(&ptr, &field))?;
            map.insert(field, v);
        }
        root.insert(key, Value::Object(map));
        Some(())
    })?;
    if root.is_empty() {
        return None;
    }
    let backend = BsiiBackend { raw: d.to_vec(), leaves: b.leaves };
    Some(TreeDoc::new(Value::Object(root), b.editable, super::sii::KIND, Box::new(backend)).with_note(super::sii::note()))
}

fn skip(r: &mut Reader, kind: &Kind) -> Option<()> {
    match kind {
        Kind::Text => r.text().map(|_| ()),
        Kind::Link => match r.u8()? {
            0xff => r.take(8).map(|_| ()),
            n => r.take(usize::from(n) * 8).map(|_| ()),
        },
        Kind::Bool => r.take(1).map(|_| ()),
        Kind::I16 | Kind::U16 => r.take(2).map(|_| ()),
        Kind::F32 | Kind::I32 | Kind::U32 | Kind::Choice(_) => r.take(4).map(|_| ()),
        Kind::Name | Kind::I64 | Kind::U64 => r.take(8).map(|_| ()),
        Kind::Placement => r.take(32).map(|_| ()),
        Kind::Row(k, n) => (0..*n).try_for_each(|_| skip(r, k)),
        Kind::List(k) => (0..r.u32()?).try_for_each(|_| skip(r, k)),
    }
}

/// A made-up save with one of everything the tests need.
#[cfg(test)]
pub fn sample() -> Vec<u8> {
    fn text(o: &mut Vec<u8>, s: &str) {
        o.extend((s.len() as u32).to_le_bytes());
        o.extend(s.as_bytes());
    }
    fn describe(o: &mut Vec<u8>, id: u32, name: &str, fields: &[(u32, &str)]) {
        o.extend([0, 0, 0, 0, 1]);
        o.extend(id.to_le_bytes());
        text(o, name);
        for (t, n) in fields {
            o.extend(t.to_le_bytes());
            text(o, n);
            if *t == 0x37 {
                o.extend(2u32.to_le_bytes());
                for (i, w) in ["random", "balanced"].iter().enumerate() {
                    o.extend((i as u32).to_le_bytes());
                    text(o, w);
                }
            }
        }
        o.extend([0; 4]);
    }
    fn unit(o: &mut Vec<u8>, id: u32, nameless: u64) {
        o.extend(id.to_le_bytes());
        link(o, nameless);
    }
    fn link(o: &mut Vec<u8>, nameless: u64) {
        o.push(0xff);
        o.extend(nameless.to_le_bytes());
    }
    let mut o = b"BSII\x03\0\0\0".to_vec();
    describe(
        &mut o,
        1,
        "economy",
        &[
            (0x39, "bank"),
            (0x27, "experience_points"),
            (0x27, "adr"),
            (0x27, "long_dist"),
            (0x27, "heavy"),
            (0x27, "fragile"),
            (0x27, "urgent"),
            (0x27, "mechanical"),
            (0x37, "default_training_policy"),
            (0x04, "visited_cities"),
        ],
    );
    unit(&mut o, 1, 0x1d9_b9a0_91a0);
    link(&mut o, 0x2a);
    for v in [40808u32, 7, 4, 3, 3, 3, 3, 1, 2] {
        o.extend(v.to_le_bytes());
    }
    for c in ["berlin", "paris"] {
        o.extend(pack_name(c).unwrap().to_le_bytes());
    }
    describe(&mut o, 2, "bank", &[(0x31, "money_account"), (0x31, "loan_limit"), (0x35, "app_enabled")]);
    unit(&mut o, 2, 0x2a);
    o.extend(49567i64.to_le_bytes());
    o.extend(500_000i64.to_le_bytes());
    o.push(1);
    describe(&mut o, 3, "player", &[(0x3a, "trucks"), (0x19, "truck_placement")]);
    unit(&mut o, 3, 0x3);
    o.extend(1u32.to_le_bytes());
    link(&mut o, 0x10_0001);
    for f in [1.5f32, 2.0, 3.5, 8_390_657.0, 1.0, 0.0, 0.0, 0.0] {
        o.extend(f.to_le_bytes());
    }
    describe(&mut o, 5, "vehicle_accessory", &[(0x01, "data_path")]);
    unit(&mut o, 5, 0x77);
    text(&mut o, "/def/vehicle/truck/volvo.fh16_2012/data.sii");
    unit(&mut o, 5, 0x78);
    text(&mut o, "/def/vehicle/truck/scania.r/data.sii");
    describe(
        &mut o,
        4,
        "vehicle",
        &[(0x05, "engine_wear"), (0x05, "fuel_relative"), (0x27, "odometer"), (0x01, "license_plate"), (0x06, "wheels_wear"), (0x3a, "accessories")],
    );
    // The player's truck, then one a dealer offers.
    for (id, plate, part) in [(0x10_0001u64, "AB<offset hshift=4>123|germany", 0x77), (0x10_0002, "ZZ 9|germany", 0x78)] {
        unit(&mut o, 4, id);
        o.extend(0.25f32.to_le_bytes());
        o.extend(0.5f32.to_le_bytes());
        o.extend(18027u32.to_le_bytes());
        text(&mut o, plate);
        o.extend(2u32.to_le_bytes());
        o.extend(0.1f32.to_le_bytes());
        o.extend(0.2f32.to_le_bytes());
        o.extend(1u32.to_le_bytes());
        link(&mut o, part);
    }
    o.extend([0; 5]);
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_and_edits_in_place() {
        let raw = sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw);
        let at = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned();
        assert_eq!(at(&doc, "/bank/money_account"), Some(json!(49567)));
        assert_eq!(at(&doc, "/economy/bank"), Some(json!("_nameless.2a")));
        assert_eq!(at(&doc, "/economy/visited_cities"), Some(json!(["berlin", "paris"])));
        assert_eq!(at(&doc, "/economy/default_training_policy"), Some(json!("balanced")));
        assert_eq!(at(&doc, "/player/truck_placement"), Some(json!("(513.5, 2, 3.5) (1; 0, 0, 0)")));
        let truck = "/vehicle : _nameless.10.0001";
        doc.set("/bank/money_account", json!(9_000_000_000i64)).unwrap();
        doc.set(&format!("{truck}/fuel_relative"), json!(1)).unwrap();
        doc.set(&format!("{truck}/license_plate"), json!("LONGER THAN BEFORE|germany")).unwrap();
        doc.set("/economy/visited_cities/0", json!("lyon")).unwrap();
        doc.set("/economy/default_training_policy", json!("random")).unwrap();
        doc.set("/bank/app_enabled", json!(false)).unwrap();
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view, doc.view);
        assert_eq!(at(&back, "/vehicle : _nameless.10.0002/odometer"), Some(json!(18027)));
    }

    #[test]
    fn refuses_what_a_field_cannot_hold() {
        let mut doc = parse(&sample()).unwrap();
        assert!(doc.set("/economy/adr", json!(-1)).is_err());
        assert!(doc.set("/economy/adr", json!(4_294_967_296u64)).is_err());
        assert!(doc.set("/economy/visited_cities/0", json!("San Francisco")).is_err());
        assert!(doc.set("/economy/visited_cities/0", json!("aaaaaaaaaaaaa")).is_err());
        assert!(doc.set("/economy/default_training_policy", json!("other")).is_err());
        assert!(!doc.editable.contains_key("/player/trucks/0"));
    }

    #[test]
    fn a_cut_or_padded_file_is_not_read() {
        let raw = sample();
        for n in 0..raw.len() {
            assert!(parse(&raw[..n]).is_err(), "cut at {n}");
        }
        let mut more = raw;
        more.push(0);
        assert!(parse(&more).is_err());
    }

    #[test]
    fn short_names_pack_and_unpack() {
        for s in ["", "a", "0", "cargo", "bfs_box_1234", "____________"] {
            assert_eq!(unpack_name(pack_name(s).unwrap()).as_deref(), Some(s));
        }
        assert_eq!(unpack_name(38), None);
    }
}
