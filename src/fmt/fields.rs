//! Fixed-size values at known places in a binary file: a little builder for the view and
//! a backend that writes them back in place, then fixes the file's checksum.
//!
//! Used by formats that are read with a hand-written walker (Mass Effect, Final Fantasy
//! VII, XCOM…): the walker finds where each value lives; this module edits it.

use crate::tree::{esc, int_in, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    U8,
    I8,
    I16,
    U16,
    /// Unsigned 24-bit (N64 saves pack times and flags into three bytes).
    U24,
    I32,
    U32,
    /// Unsigned 64-bit (money in some games).
    U64,
    I64,
    F32,
    /// A 32-bit float that holds a whole number (shown and edited as one).
    F32Int,
    /// A 64-bit float that holds a whole number (Chronicon keeps every number this way).
    F64Int,
    /// A 32-bit true/false.
    B32,
    /// A one-byte true/false.
    B8,
    /// Money kept as whole cents in a 32-bit float, shown and edited in dollars.
    CentsF32,
    /// Money kept as whole cents in a signed 32-bit integer, shown and edited in dollars.
    CentsI32,
    /// Money kept as tenths of the currency in a signed 32-bit integer (RollerCoaster Tycoon), shown and edited in whole units with one decimal.
    TenthsI32,
    /// The same in an unsigned 16-bit integer (Albion).
    TenthsU16,
    /// A one-byte binary-coded decimal (two digits), shown and edited as a plain number (Game Boy games).
    Bcd8,
    /// A two-byte little-endian binary-coded decimal (four digits).
    Bcd16,
    /// The same in three bytes (six digits).
    Bcd24,
    /// An unsigned 32-bit number kept in 1/256ths (Civilization VI gold), shown and edited
    /// whole; the fraction is dropped only when the value is changed.
    Fixed8U32,
    /// A share kept as a 0 to 1 float, shown and edited in percent with at most one decimal.
    PercentF32,
    /// The same share kept in one byte (255 is all of it).
    PercentU8,
    /// A whole percentage kept as so many 256ths, with 100 as 255.
    PercentOf256,
    /// An amount kept as whole parts in a signed 32-bit integer, this many to one, shown and
    /// edited with at most two decimals.
    PartsI32(u32),
    /// The same in an unsigned 16-bit integer.
    PartsU16(u16),
    /// A count kept as so many parts to one in an unsigned 16-bit integer, shown and edited in
    /// whole ones.
    WholesU16(u16),
}

fn from_bcd(mut n: u64) -> u64 {
    let (mut out, mut mul) = (0, 1);
    while n > 0 {
        out += (n & 0xf) * mul;
        mul *= 10;
        n >>= 4;
    }
    out
}

fn to_bcd(mut n: u64) -> u64 {
    let (mut out, mut shift) = (0, 0);
    while n > 0 {
        out |= (n % 10) << shift;
        shift += 4;
        n /= 10;
    }
    out
}

impl Kind {
    pub fn size(self) -> usize {
        match self {
            Kind::U8 | Kind::I8 | Kind::B8 | Kind::Bcd8 | Kind::PercentU8 | Kind::PercentOf256 => 1,
            Kind::I16 | Kind::U16 | Kind::Bcd16 | Kind::TenthsU16 | Kind::PartsU16(_) | Kind::WholesU16(_) => 2,
            Kind::U24 | Kind::Bcd24 => 3,
            Kind::U64 | Kind::I64 | Kind::F64Int => 8,
            _ => 4,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Leaf {
    pub at: usize,
    pub kind: Kind,
    pub big_endian: bool,
    /// Lowest and highest value the game accepts (on top of the type's own range).
    pub range: Option<(i64, i64)>,
    /// Names for the values 0, 1, 2… (shown as a drop-down).
    pub names: Option<Arc<Vec<String>>>,
    /// Other places that hold a copy of the same value (written too).
    pub also: Vec<usize>,
    /// Copies kept as another type (e.g. a float copy of a whole number), written too.
    pub also_as: Vec<(usize, Kind)>,
    /// Copies kept as the value minus an amount (a base value under a bonus), or as one part of so
    /// many of it, written too.
    pub also_less: Vec<(usize, i64, i64)>,
    /// For a pick list: the raw value each name stands for (instead of 0, 1, 2…).
    pub values: Option<Arc<Vec<u64>>>,
    /// A choice with no bytes of its own (see `Builder::option`): its tag and chosen name are
    /// handed to the format's `Post` step when saving.
    pub tag: Option<Arc<str>>,
    /// Only some bits of the value: (shift, width, bias). Shown as `bits + bias`; the other
    /// bits are kept as they are in the file when it's written.
    pub bits: Option<(u32, u32, i64)>,
    /// Which other fields the screen has depends on this one (see `Builder::moves`).
    pub moves: bool,
    /// Writing keeps this value in step with others (see `Builder::follows`).
    pub follows: bool,
}

/// Runs after the values are written, with the virtual choices that were changed
/// (tag, chosen name); it may change the file's layout (e.g. add records).
pub type Post = fn(&mut Vec<u8>, &[(Arc<str>, String)]) -> Result<(), String>;

/// Puts the edited inner bytes back into the file they were taken from (the original file, the
/// edited inner bytes): a save kept inside a container such as a GameCube `.gci`.
pub type Wrap = fn(&[u8], &[u8]) -> Vec<u8>;

/// For a layout where a row's name depends on the rows before it: does the file read back (second)
/// hold what was edited (first)? Used after `Post` ran.
pub type Agrees = fn(&Value, &Value) -> bool;

/// What the values should read back as (see `Builder::becomes`), from what the screen shows.
#[derive(Clone)]
pub struct Becomes(Arc<dyn Fn(&Value) -> Value + Send + Sync>);

impl std::fmt::Debug for Becomes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Becomes")
    }
}

/// How the file's checksum is kept right after an edit.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub enum Checksum {
    None,
    /// CRC-32/BZIP2 of everything before the last four bytes, stored there (little-endian).
    TrailingBzip2,
    /// Custom: called with the whole file after the values are written.
    Custom(fn(&mut Vec<u8>)),
    /// Like `Custom`, also given the offset of every value that was written (so only the
    /// blocks that changed get a new checksum).
    Touched(fn(&mut Vec<u8>, &[usize])),
    /// Like `Custom`, also given the file as it was before the changes, for totals that move
    /// with them.
    Against(fn(&mut Vec<u8>, &[u8])),
    /// For saves read from an unpacked copy: puts the file's packing back, always (even when
    /// nothing was changed), so the bytes written are the game's own format.
    Repack(fn(&mut Vec<u8>)),
}

pub fn read(d: &[u8], at: usize, kind: Kind, be: bool) -> Option<Value> {
    let b = d.get(at..at + kind.size())?;
    let u = |n: usize| -> u64 {
        let mut x = 0u64;
        for i in 0..n {
            let byte = if be { b[i] } else { b[n - 1 - i] };
            x = (x << 8) | u64::from(byte);
        }
        x
    };
    Some(match kind {
        Kind::U8 => Value::from(b[0]),
        Kind::I8 => Value::from(b[0] as i8),
        Kind::I16 => Value::from(u(2) as u16 as i16),
        Kind::U16 => Value::from(u(2) as u16),
        Kind::U24 => Value::from(u(3) as u32),
        Kind::Bcd8 | Kind::Bcd16 | Kind::Bcd24 => Value::from(from_bcd(u(kind.size()))),
        Kind::I32 => Value::from(u(4) as u32 as i32),
        Kind::U32 => Value::from(u(4) as u32),
        Kind::U64 => Value::from(u(8)),
        Kind::I64 => Value::from(u(8) as i64),
        Kind::F32 => crate::tree::round_f32(Value::from(f64::from(f32::from_bits(u(4) as u32)))),
        Kind::F32Int => Value::from(f32::from_bits(u(4) as u32) as i64),
        Kind::F64Int => Value::from(f64::from_bits(u(8)) as i64),
        Kind::B32 => Value::Bool(u(4) != 0),
        Kind::B8 => Value::Bool(b[0] != 0),
        Kind::CentsF32 => crate::tree::num(f64::from(f32::from_bits(u(4) as u32)).round() / 100.0),
        Kind::CentsI32 => crate::tree::num(f64::from(u(4) as u32 as i32) / 100.0),
        Kind::TenthsI32 => crate::tree::num(f64::from(u(4) as u32 as i32) / 10.0),
        Kind::TenthsU16 => crate::tree::num(u(2) as f64 / 10.0),
        Kind::Fixed8U32 => Value::from(u(4) >> 8),
        Kind::PercentF32 => crate::tree::num((f64::from(f32::from_bits(u(4) as u32)) * 1000.0).round() / 10.0),
        Kind::PercentOf256 => Value::from((u32::from(b[0]) * 100 + 128) / 256),
        Kind::PercentU8 => crate::tree::num((f64::from(b[0]) / 0.255).round() / 10.0),
        Kind::PartsI32(one) => crate::tree::num((f64::from(u(4) as u32 as i32) / f64::from(one) * 100.0).round() / 100.0),
        Kind::PartsU16(one) => crate::tree::num((f64::from(u(2) as u16) / f64::from(one) * 100.0).round() / 100.0),
        Kind::WholesU16(one) => Value::from(u(2) as u16 / one),
    })
}

/// The highest whole number up to `n` that a 32-bit float holds exactly.
fn f32_at_most(n: i64) -> i64 {
    let f = n as f32;
    if f as i64 <= n { f as i64 } else { f.next_down() as i64 }
}

/// No limit: nothing is known about how high the game lets a value go, so it can be anything the
/// save has room for.
pub const OPEN: i64 = i64::MAX - 1;

/// No known limit either, but above `most` the save would no longer be taken for this game's.
pub const fn open_to(most: i64) -> i64 {
    OPEN - most
}

pub fn is_open(hi: i64) -> bool {
    hi > OPEN - (1 << 40) && hi <= OPEN
}

/// The highest a number written as text may be: with no known limit, what most games can read back.
pub fn most_as_text(hi: i64) -> i64 {
    match OPEN.saturating_sub(hi) {
        0 => i32::MAX.into(),
        most if is_open(hi) => most,
        _ => hi,
    }
}

/// The lowest and highest value of a leaf. Without a known limit that is what its bytes can hold.
fn limits(l: &Leaf) -> Option<(i64, i64)> {
    let (lo, hi) = l.range?;
    if hi != OPEN {
        return Some((lo, most_as_text(hi)));
    }
    if let Some((_, width, bias)) = l.bits {
        return Some((lo, ((1u64 << width) - 1) as i64 + bias));
    }
    let hi = match l.kind {
        // Whole numbers up to here come back the same.
        Kind::F32Int => 1 << 24,
        Kind::F64Int => 1 << 53,
        Kind::CentsF32 => (1 << 24) / 100,
        Kind::F32 => 1 << 30,
        // Many games read these as numbers that can be negative.
        Kind::U32 | Kind::I32 => i32::MAX.into(),
        Kind::TenthsI32 => i64::from(i32::MAX) / 10,
        Kind::TenthsU16 => i64::from(u16::MAX) / 10,
        Kind::CentsI32 => i64::from(i32::MAX) / 100,
        Kind::PercentOf256 | Kind::PercentF32 | Kind::PercentU8 => 100,
        _ => hi,
    };
    Some((lo.max(-hi), hi))
}

fn encode(l: &Leaf, v: &Value) -> Result<Vec<u8>, String> {
    if l.tag.is_some() && l.kind == Kind::B8 {
        return v.as_bool().map(|_| vec![]).ok_or_else(|| "tick or untick it".into());
    }
    if l.tag.is_some() && l.kind == Kind::F32 {
        return encode(&Leaf { tag: None, ..l.clone() }, v).map(|_| vec![]);
    }
    if l.tag.is_some() && l.names.is_none() {
        let (lo, hi) = limits(l).unwrap_or((0, 0));
        return int_in(v, lo.into(), hi.into(), "This value").map(|_| vec![]);
    }
    if l.tag.is_some() {
        let s = v.as_str().ok_or("pick one from the list")?;
        return match &l.names {
            Some(n) if n.iter().any(|x| x == s) => Ok(vec![]),
            _ => Err("pick one from the list".into()),
        };
    }
    let n: u64 = match l.kind {
        // A single bit shown as a tick (see `Builder::tick`).
        _ if l.range.is_none() && l.names.is_none() && matches!(l.bits, Some((_, 1, 0))) => u64::from(v.as_bool().ok_or("tick or untick it")?),
        Kind::F32 => {
            let f = v.as_f64().ok_or("expected a number")?;
            // The limit first: the screens learn it from this message by trying a huge number.
            // As the 32 bits hold it: the limit itself can be shown as a rounder, higher number.
            if let Some((lo, hi)) = limits(l) {
                let held = f64::from(f as f32);
                if held < lo as f64 || held > hi as f64 {
                    return Err(format!("must be between {lo} and {hi}"));
                }
            }
            if !(f as f32).is_finite() {
                return Err("expected a number".into());
            }
            u64::from((f as f32).to_bits())
        }
        Kind::B32 | Kind::B8 => u64::from(v.as_bool().ok_or("tick or untick it")?),
        Kind::TenthsI32 | Kind::TenthsU16 => {
            let f = v.as_f64().filter(|f| f.is_finite()).ok_or("expected an amount")?;
            let (lo, hi) = limits(l).unwrap_or((0, if l.kind == Kind::TenthsU16 { 6553 } else { 9_999_999 }));
            if f < lo as f64 || f > hi as f64 {
                return Err(format!("must be between {lo} and {hi}"));
            }
            let tenths = (f * 10.0).round();
            if (tenths / 10.0 - f).abs() > 1e-6 {
                return Err("at most one decimal place".into());
            }
            u64::from(tenths as i64 as i32 as u32)
        }
        Kind::PercentOf256 => {
            let (lo, hi) = limits(l).unwrap_or((0, 100));
            let n = int_in(v, lo.into(), hi.into(), "This value")? as u64;
            ((n * 256 + 50) / 100).min(255)
        }
        Kind::PercentF32 | Kind::PercentU8 => {
            let f = v.as_f64().filter(|f| f.is_finite()).ok_or("expected an amount")?;
            let (lo, hi) = limits(l).unwrap_or((0, 100));
            if f < lo as f64 || f > hi as f64 {
                return Err(format!("must be between {lo} and {hi}"));
            }
            if ((f * 10.0).round() / 10.0 - f).abs() > 1e-6 {
                return Err("at most one decimal place".into());
            }
            if l.kind == Kind::PercentF32 {
                u64::from(((f / 100.0) as f32).to_bits())
            } else {
                (f * 2.55).round().clamp(0.0, 255.0) as u64
            }
        }
        Kind::CentsF32 | Kind::CentsI32 => {
            let f = v.as_f64().filter(|f| f.is_finite()).ok_or("expected an amount")?;
            let (lo, hi) = limits(l).unwrap_or((0, 9_999_999));
            if f < lo as f64 || f > hi as f64 {
                return Err(format!("must be between {lo} and {hi}"));
            }
            let cents = (f * 100.0).round();
            if (cents / 100.0 - f).abs() > 1e-6 {
                return Err("at most two decimal places".into());
            }
            if l.kind == Kind::CentsF32 {
                u64::from((cents as f32).to_bits())
            } else {
                u64::from(cents as i64 as i32 as u32)
            }
        }
        Kind::PartsI32(_) | Kind::PartsU16(_) => {
            let (top, one) = match l.kind {
                Kind::PartsI32(one) => (i64::from(i32::MAX), one),
                Kind::PartsU16(one) => (i64::from(u16::MAX), u32::from(one)),
                _ => unreachable!(),
            };
            let f = v.as_f64().filter(|f| f.is_finite()).ok_or("expected an amount")?;
            let most = top / i64::from(one);
            let (lo, hi) = limits(l).map_or((0, most), |(a, b)| (a.max(0), b.min(most)));
            if f < lo as f64 || f > hi as f64 {
                return Err(format!("must be between {lo} and {hi}"));
            }
            if ((f * 100.0).round() / 100.0 - f).abs() > 1e-6 {
                return Err("at most two decimal places".into());
            }
            u64::from((f * f64::from(one)).round() as u32)
        }
        Kind::WholesU16(one) => {
            let most = i64::from(u16::MAX / one);
            let (lo, hi) = limits(l).map_or((0, most), |(a, b)| (a.max(0), b.min(most)));
            int_in(v, lo.into(), hi.into(), "This value")? as u64 * u64::from(one)
        }
        Kind::Bcd8 | Kind::Bcd16 | Kind::Bcd24 => {
            let top = 100i64.pow(l.kind.size() as u32) - 1;
            let (lo, hi) = limits(l).map_or((0, top), |(a, b)| (a.max(0), b.min(top)));
            to_bcd(int_in(v, lo.into(), hi.into(), "This value")? as u64)
        }
        Kind::F32Int => {
            let (lo, hi) = limits(l).unwrap_or((-(1 << 24), 1 << 24));
            u64::from((int_in(v, lo.into(), hi.into(), "This value")? as f32).to_bits())
        }
        Kind::Fixed8U32 => {
            let (lo, hi) = limits(l).map_or((0, 0xFF_FFFF), |(a, b)| (a.max(0), b.min(0xFF_FFFF)));
            (int_in(v, lo.into(), hi.into(), "This value")? as u64) << 8
        }
        Kind::F64Int => {
            let (lo, hi) = limits(l).unwrap_or((-(1 << 40), 1 << 40));
            (int_in(v, lo.into(), hi.into(), "This value")? as f64).to_bits()
        }
        _ if l.values.is_some() => {
            let (names, values) = (l.names.as_ref().ok_or("pick one from the list")?, l.values.as_ref().unwrap());
            let s = v.as_str().ok_or("pick one from the list")?;
            values[names.iter().position(|n| n == s).ok_or("pick one from the list")?]
        }
        k => {
            let v = match (&l.names, v) {
                (Some(names), Value::String(s)) => Value::from(names.iter().position(|n| n == s).ok_or("pick one from the list")?),
                _ => v.clone(),
            };
            let (tmin, tmax): (i128, i128) = match k {
                Kind::U8 => (0, 255),
                Kind::I8 => (i8::MIN.into(), i8::MAX.into()),
                Kind::I16 => (i16::MIN.into(), i16::MAX.into()),
                Kind::U16 => (0, u16::MAX.into()),
                Kind::U24 => (0, 0xff_ffff),
                Kind::I32 => (i32::MIN.into(), i32::MAX.into()),
                Kind::U64 => (0, u64::MAX.into()),
                Kind::I64 => (i64::MIN.into(), i64::MAX.into()),
                _ => (0, u32::MAX.into()),
            };
            let (min, max) = limits(l).map_or((tmin, tmax), |(a, b)| (i128::from(a).max(tmin), i128::from(b).min(tmax)));
            int_in(&v, min, max, "This value")? as u64
        }
    };
    // A bit field: the shown value minus its bias, moved to its bits.
    let n = match l.bits {
        Some((shift, width, bias)) => ((n as i64 - bias) as u64 & ((1u64 << width) - 1)) << shift,
        None => n,
    };
    let size = l.kind.size();
    let mut out: Vec<u8> = (0..size).map(|i| (n >> (8 * i)) as u8).collect();
    if l.big_endian {
        out.reverse();
    }
    Ok(out)
}

#[derive(Clone, Debug)]
struct FieldsBackend {
    wrap: Option<(Arc<Vec<u8>>, Wrap)>,
    data: Arc<Vec<u8>>,
    leaves: Vec<Leaf>,
    checksum: Checksum,
    post: Option<Post>,
    agrees: Option<Agrees>,
    becomes: Option<Becomes>,
    shared: Arc<Shared>,
}

/// Values stored in the same bytes as others (a star in a level's list and in the total list, a
/// maximum and the flags it's made of), so the screen shows both change.
#[derive(Debug, Default)]
struct Shared {
    /// For each leaf, the others that writing it changes.
    with: HashMap<usize, Vec<usize>>,
    pointers: HashMap<usize, Vec<String>>,
}

/// Which bits of the value a leaf covers, laid out as in the file.
fn mask(l: &Leaf) -> Vec<u8> {
    let Some((shift, width, _)) = l.bits else { return vec![0xFF; l.kind.size()] };
    let m = ((1u64 << width) - 1) << shift;
    let mut out: Vec<u8> = (0..l.kind.size()).map(|i| (m >> (8 * i)) as u8).collect();
    if l.big_endian {
        out.reverse();
    }
    out
}

/// Every place a leaf is written to: offset and covered bits.
fn places(l: &Leaf) -> Vec<(usize, Vec<u8>)> {
    let mut out: Vec<(usize, Vec<u8>)> = std::iter::once(l.at).chain(l.also.iter().copied()).map(|at| (at, mask(l))).collect();
    out.extend(l.also_as.iter().map(|&(at, kind)| (at, vec![0xFF; kind.size()])));
    out.extend(l.also_less.iter().map(|&(at, ..)| (at, vec![0xFF; l.kind.size()])));
    out
}

/// The bytes for `v` at each of the leaf's `places`.
fn writes(l: &Leaf, v: &Value) -> Result<Vec<(usize, Vec<u8>)>, String> {
    let bytes = encode(l, v)?;
    let mut out: Vec<(usize, Vec<u8>)> = std::iter::once(l.at).chain(l.also.iter().copied()).map(|at| (at, bytes.clone())).collect();
    for &(at, kind) in &l.also_as {
        let copy = Leaf { at, kind, also: vec![], also_as: vec![], also_less: vec![], bits: None, ..l.clone() };
        out.push((at, encode(&copy, v)?));
    }
    for &(at, less, parts) in &l.also_less {
        // An amount in parts keeps its bonus in the same parts.
        if let (Kind::PartsI32(_), &[a, b, c, d]) = (l.kind, bytes.as_slice()) {
            let read = if l.big_endian { i32::from_be_bytes } else { i32::from_le_bytes };
            let n = i64::from(read([a, b, c, d])).checked_sub(less).and_then(|n| i32::try_from(n).ok()).ok_or("This value is out of range")?;
            out.push((at, if l.big_endian { n.to_be_bytes() } else { n.to_le_bytes() }.to_vec()));
            continue;
        }
        let copy = Leaf { at, range: None, also: vec![], also_as: vec![], also_less: vec![], bits: None, ..l.clone() };
        let n = if l.kind == Kind::F32 {
            Value::from(v.as_f64().ok_or("This value must be a number")? - less as f64)
        } else {
            Value::from((v.as_i64().ok_or("This value must be a whole number")? / parts).checked_sub(less).ok_or("This value is out of range")?)
        };
        out.push((at, encode(&copy, &n)?));
    }
    Ok(out)
}

/// Writes the leaf's bits over `out`, which holds the file from `from` on (or a part of it).
fn lay(out: &mut [u8], from: usize, l: &Leaf, v: &Value) -> Result<Vec<usize>, String> {
    let writes = writes(l, v)?;
    for ((at, bytes), (_, mask)) in writes.iter().zip(places(l)) {
        for (i, (b, m)) in bytes.iter().zip(mask).enumerate() {
            if let Some(o) = (at + i).checked_sub(from).and_then(|i| out.get_mut(i)) {
                *o = *o & !m | b & m;
            }
        }
    }
    Ok(writes.into_iter().map(|w| w.0).collect())
}

/// What the screen shows for a leaf whose bytes are `b`. None when it would be left out.
fn shown(l: &Leaf, b: &[u8]) -> Option<Value> {
    let raw = read(b, 0, l.kind, l.big_endian)?;
    let raw = match l.bits {
        Some((shift, width, bias)) => {
            let n = (raw.as_u64()? >> shift) & ((1u64 << width) - 1);
            if l.names.is_none() && l.range.is_none() && (width, bias) == (1, 0) {
                return Some(Value::Bool(n == 1));
            }
            Value::from(n as i64 + bias)
        }
        None => raw,
    };
    match (&l.names, &l.values) {
        (Some(names), Some(values)) => {
            let n = raw.as_u64()?;
            names.get(values.iter().position(|v| *v == n)?).cloned().map(Value::String)
        }
        (Some(names), None) => names.get(raw.as_u64()? as usize).cloned().map(Value::String),
        _ => Some(raw),
    }
}

impl Shared {
    fn of(leaves: &[Leaf], editable: &HashMap<String, usize>) -> Shared {
        let stored = |i: &usize| leaves[*i].tag.is_none();
        let mut by_place: Vec<usize> = (0..leaves.len()).filter(stored).collect();
        by_place.sort_by_key(|&i| leaves[i].at);
        let mut with: HashMap<usize, Vec<usize>> = HashMap::new();
        for a in (0..leaves.len()).filter(stored) {
            for (at, bits) in places(&leaves[a]) {
                let first = by_place.partition_point(|&i| leaves[i].at + 8 <= at);
                for &b in by_place[first..].iter().take_while(|&&i| leaves[i].at < at + bits.len()) {
                    let l = &leaves[b];
                    let meet = |m: &[u8]| m.iter().enumerate().any(|(i, m)| (l.at + i).checked_sub(at).and_then(|i| bits.get(i)).is_some_and(|n| n & m != 0));
                    if a != b && meet(&mask(l)) {
                        let list = with.entry(a).or_default();
                        if !list.contains(&b) {
                            list.push(b);
                        }
                    }
                }
            }
        }
        let mut pointers: HashMap<usize, Vec<String>> = with.iter().flat_map(|(&a, l)| std::iter::once(a).chain(l.iter().copied())).map(|i| (i, vec![])).collect();
        if !pointers.is_empty() {
            for (p, i) in editable {
                if let Some(list) = pointers.get_mut(i) {
                    list.push(p.clone());
                }
            }
        }
        Shared { with, pointers }
    }
}

impl Backend for FieldsBackend {
    fn no_known_limit(&self, leaf: usize) -> bool {
        self.leaves[leaf].range.is_some_and(|r| is_open(r.1))
    }

    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let now = |i: usize| self.shared.pointers.get(&i).and_then(|p| p.iter().find_map(|p| view.pointer(p)));
        let (Some(others), Some(new)) = (self.shared.with.get(&leaf), now(leaf)) else { return vec![] };
        let mut out = vec![];
        for &other in others {
            let l = &self.leaves[other];
            let Some(mut bytes) = self.data.get(l.at..l.at + l.kind.size()).map(<[u8]>::to_vec) else { continue };
            // What is in those bytes now: the file's, with what was edited on top.
            if let Some(v) = now(other).filter(|v| shown(l, &bytes).as_ref() != Some(*v)) {
                let any = Leaf { range: l.range.map(|_| (i64::MIN, i64::MAX)), ..l.clone() };
                if lay(&mut bytes, l.at, &any, v).is_err() {
                    continue;
                }
            }
            if lay(&mut bytes, l.at, &self.leaves[leaf], new).is_err() {
                continue;
            }
            if let Some(v) = shown(l, &bytes) {
                out.extend(self.shared.pointers[&other].iter().map(|p| (p.clone(), v.clone())));
            }
        }
        out
    }

    fn agrees(&self, view: &Value, _changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        self.agrees.map(|f| f(view, other))
    }

    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if let (Some((outer, _)), true) = (&self.wrap, changes.is_empty()) {
            return Ok(outer.as_ref().clone());
        }
        let mut out = self.data.as_ref().clone();
        let mut chosen: Vec<(Arc<str>, String)> = vec![];
        let mut touched: Vec<usize> = vec![];
        for (leaf, v) in changes {
            let l = &self.leaves[*leaf];
            if let Some(tag) = &l.tag {
                encode(l, v)?;
                chosen.push((tag.clone(), v.as_str().map_or_else(|| v.to_string(), str::to_string)));
                continue;
            }
            let done = match lay(&mut out, 0, l, v) {
                // A value that changed because it shares its bytes with an edited one can be past
                // its own limits.
                Err(_) if l.range.is_some() && self.shared.pointers.contains_key(leaf) => lay(&mut out, 0, &Leaf { range: Some((i64::MIN, i64::MAX)), ..l.clone() }, v),
                done => done,
            };
            touched.extend(done?);
        }
        if let (Some(post), false) = (self.post, chosen.is_empty()) {
            post(&mut out, &chosen)?;
        }
        if let Checksum::Repack(f) = self.checksum {
            f(&mut out);
        } else if !changes.is_empty() {
            match self.checksum {
                Checksum::None => {}
                Checksum::TrailingBzip2 => {
                    let n = out.len() - 4;
                    let crc = super::crc32_bzip2(&out[..n]);
                    out[n..].copy_from_slice(&crc.to_le_bytes());
                }
                Checksum::Custom(f) => f(&mut out),
                Checksum::Touched(f) => f(&mut out, &touched),
                Checksum::Against(f) => f(&mut out, &self.data),
                Checksum::Repack(_) => {}
            }
        }
        if let Some((outer, put)) = &self.wrap {
            out = put(outer, &out);
            if out.is_empty() {
                return Err("The edited save could not be put back into its file".into());
            }
        }
        Ok(out)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.leaves[leaf].kind {
            Kind::F32 => crate::tree::round_f32(v),
            // Above 16,777,216 a 32-bit float can't hold every whole number.
            Kind::F32Int => v.as_i64().map_or(v, |n| Value::from(n as f32 as i64)),
            // Shown as a decimal number, and as the nearest one the save can hold.
            Kind::CentsF32 | Kind::CentsI32 | Kind::TenthsI32 | Kind::TenthsU16 | Kind::PercentF32 | Kind::PercentU8 | Kind::PartsI32(_) | Kind::PartsU16(_) => {
                let l = &self.leaves[leaf];
                let held = encode(l, &v).ok().and_then(|b| read(&b, 0, l.kind, l.big_endian));
                held.or_else(|| v.as_f64().map(crate::tree::num)).unwrap_or(v)
            }
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        encode(&self.leaves[leaf], v).map(|_| ())
    }

    fn choices(&self, leaf: usize, _view: &Value) -> Option<Arc<Vec<String>>> {
        self.leaves[leaf].names.clone()
    }

    fn reshapes(&self, leaf: usize) -> bool {
        self.leaves[leaf].tag.is_some() || self.leaves[leaf].moves
    }

    fn offers(&self, leaf: usize) -> bool {
        self.leaves[leaf].moves
    }

    fn expected(&self, view: &Value) -> Option<Value> {
        self.becomes.as_ref().map(|f| f.0(view))
    }

    fn sums_up(&self) -> bool {
        true
    }

    fn follows(&self, leaf: usize) -> bool {
        self.leaves[leaf].follows
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// What a field can be set to: names and the values they stand for.
pub struct Choices {
    names: Arc<Vec<String>>,
    values: Arc<Vec<u64>>,
}

impl Choices {
    pub fn new(options: &[(String, u64)]) -> Self {
        Choices { names: Arc::new(options.iter().map(|(n, _)| n.clone()).collect()), values: Arc::new(options.iter().map(|(_, v)| *v).collect()) }
    }

    pub fn has(&self, v: u64) -> bool {
        self.values.contains(&v)
    }

    /// The name of a raw value.
    pub fn name(&self, v: u64) -> Option<&str> {
        self.values.iter().position(|x| *x == v).map(|i| self.names[i].as_str())
    }

    /// The raw value behind a name.
    pub fn value(&self, name: &str) -> Option<u64> {
        self.names.iter().position(|n| n == name).map(|i| self.values[i])
    }
}

/// `name`, or `name (2)` and so on when an earlier one has it, so that no two share a path.
pub fn unique(seen: &mut Vec<String>, name: &str) -> String {
    let mut own = name.to_string();
    let number = |s: &String| if s == name { Some(1u64) } else { s.strip_prefix(name)?.strip_prefix(" (")?.strip_suffix(')')?.parse::<u32>().ok().map(u64::from) };
    // Go on from the last one of this name: a long list can hold thousands of them.
    let mut n = if seen.contains(&own) { seen.iter().rev().find_map(number).unwrap_or(1) } else { 1 };
    while seen.contains(&own) {
        n += 1;
        own = format!("{name} ({n})");
    }
    seen.push(own.clone());
    own
}

/// Builds the view as nested objects while recording where each editable value lives.
pub struct Builder<'a> {
    pub d: &'a [u8],
    pub big_endian: bool,
    view: Map<String, Value>,
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
    wrap: Option<(Arc<Vec<u8>>, Wrap)>,
    agrees: Option<Agrees>,
    becomes: Option<Becomes>,
    shows: bool,
}

impl<'a> Builder<'a> {
    pub fn new(d: &'a [u8]) -> Self {
        Self { d, big_endian: false, view: Map::new(), leaves: vec![], editable: HashMap::new(), wrap: None, agrees: None, becomes: None, shows: false }
    }

    fn slot(&mut self, path: &[&str]) -> Option<&mut Map<String, Value>> {
        let mut m = &mut self.view;
        for k in &path[..path.len() - 1] {
            m = m.entry(k.to_string()).or_insert_with(|| Value::Object(Map::new())).as_object_mut()?;
        }
        Some(m)
    }

    /// A read-only value.
    pub fn info(&mut self, path: &[&str], v: impl Into<Value>) {
        let last = path[path.len() - 1].to_string();
        if let Some(m) = self.slot(path) {
            m.insert(last, v.into());
        }
    }

    /// An editable value whose highest number in the game isn't known.
    pub fn open(&mut self, path: &[&str], at: usize, kind: Kind) -> Option<Value> {
        let now = read(self.d, at, kind, self.big_endian)?;
        let lo = if now.as_f64().is_some_and(|n| n < 0.0) { -OPEN } else { 0 };
        self.ranged(path, at, kind, lo, OPEN)
    }

    /// Editable from `lo` up to the limit in `hi`, or as high as the save can hold without one.
    pub fn limited(&mut self, path: &[&str], at: usize, kind: Kind, lo: i64, hi: Option<i64>) -> Option<Value> {
        match hi {
            Some(hi) => self.ranged(path, at, kind, lo, hi),
            None => self.ranged(path, at, kind, lo, OPEN),
        }
    }

    /// An editable value at `at`; returns it (None if it's outside the file).
    pub fn field(&mut self, path: &[&str], at: usize, kind: Kind) -> Option<Value> {
        self.field_with(path, at, kind, None, None)
    }

    pub fn ranged(&mut self, path: &[&str], at: usize, kind: Kind, lo: i64, hi: i64) -> Option<Value> {
        // The highest value has to be one that the field can hold.
        let hi = if !is_open(hi) && matches!(kind, Kind::F32 | Kind::F32Int) { f32_at_most(hi) } else { hi };
        self.field_with(path, at, kind, Some((lo, hi)), None)
    }

    pub fn named(&mut self, path: &[&str], at: usize, kind: Kind, names: &[&str]) -> Option<Value> {
        let names: Arc<Vec<String>> = Arc::new(names.iter().map(|s| s.to_string()).collect());
        self.field_with(path, at, kind, Some((0, names.len() as i64 - 1)), Some(names))
    }

    /// A value that can only be one of `options` (name, raw value), shown as a drop-down.
    /// The current value must be one of them; otherwise nothing is added.
    pub fn pick(&mut self, path: &[&str], at: usize, kind: Kind, options: &[(String, u64)]) -> Option<Value> {
        self.pick_from(path, at, kind, &Choices::new(options))
    }

    /// Like `pick`, with a list that many fields share.
    pub fn pick_from(&mut self, path: &[&str], at: usize, kind: Kind, options: &Choices) -> Option<Value> {
        let raw = read(self.d, at, kind, self.big_endian)?.as_u64()?;
        let i = options.values.iter().position(|v| *v == raw)?;
        let ptr: String = path.iter().map(|k| format!("/{}", esc(k))).collect();
        let id = self.leaves.len();
        let (names, values) = (options.names.clone(), options.values.clone());
        self.leaves.push(Leaf { at, kind, big_endian: self.big_endian, range: None, names: Some(names), also: vec![], also_as: vec![], also_less: vec![], values: Some(values), tag: None, bits: None, moves: false, follows: false });
        self.editable.insert(ptr, id);
        let last = path[path.len() - 1].to_string();
        let shown = Value::String(options.names[i].clone());
        self.slot(path)?.insert(last, shown.clone());
        Some(shown)
    }

    /// A choice that isn't stored anywhere yet (e.g. "add this item"): shown as a drop-down
    /// starting at `names[0]`; when it's changed, `tag` and the chosen name go to the `Post`
    /// step given to `finish_with`.
    pub fn option(&mut self, path: &[&str], names: Vec<String>, tag: String) {
        self.option_at(path, names, 0, tag);
    }

    /// The same, with the choice in use now at `now` in `names`.
    pub fn option_at(&mut self, path: &[&str], names: Vec<String>, now: usize, tag: String) {
        self.option_list(path, Arc::new(names), now, tag);
    }

    /// The same, for a long list of names many choices share.
    pub fn option_list(&mut self, path: &[&str], names: Arc<Vec<String>>, now: usize, tag: String) {
        let Some(first) = names.get(now).cloned() else { return };
        let ptr: String = path.iter().map(|k| format!("/{}", esc(k))).collect();
        let id = self.leaves.len();
        self.leaves.push(Leaf { at: 0, kind: Kind::U8, big_endian: false, range: None, names: Some(names), also: vec![], also_as: vec![], also_less: vec![], values: None, tag: Some(tag.into()), bits: None, moves: false, follows: false });
        self.editable.insert(ptr, id);
        let last = path[path.len() - 1].to_string();
        if let Some(m) = self.slot(path) {
            m.insert(last, Value::String(first));
        }
    }

    /// The same, with a list that many fields share.
    pub fn option_from(&mut self, path: &[&str], options: &Choices, now: &str, tag: String) {
        self.option_at(path, vec![now.to_string()], 0, tag);
        if let Some(l) = self.leaves.last_mut() {
            l.names = Some(options.names.clone());
        }
    }

    /// A count with no number of its own in the file (how many records of one kind there are),
    /// now `n`: when it's changed, `tag` and the new number go to the `Post` step.
    pub fn count(&mut self, path: &[&str], n: i64, lo: i64, hi: i64, tag: String) {
        let ptr: String = path.iter().map(|k| format!("/{}", esc(k))).collect();
        let id = self.leaves.len();
        self.leaves.push(Leaf { at: 0, kind: Kind::I32, big_endian: false, range: Some((lo, hi)), names: None, also: vec![], also_as: vec![], also_less: vec![], values: None, tag: Some(tag.into()), bits: None, moves: false, follows: false });
        self.editable.insert(ptr, id);
        self.info(path, n);
    }

    /// A number the file doesn't hold yet, shown as 0: when it's changed, `tag` and the new number
    /// go to the `Post` step, which adds it as a value of this `kind`.
    pub fn missing(&mut self, path: &[&str], kind: Kind, hi: i64, tag: String) {
        self.count(path, 0, 0, hi, tag);
        if let Some(l) = self.leaves.last_mut() {
            l.kind = kind;
        }
        if kind == Kind::F32 {
            self.info(path, 0.0);
        }
    }

    /// A box to tick for something the file doesn't hold yet (a spell to learn), now unticked:
    /// when it's ticked, `tag` and "true" go to the `Post` step.
    pub fn choose(&mut self, path: &[&str], tag: String) {
        self.choose_at(path, false, tag);
    }

    /// As `choose`, for a box that is `now` ticked or not.
    pub fn choose_at(&mut self, path: &[&str], now: bool, tag: String) {
        let ptr: String = path.iter().map(|k| format!("/{}", esc(k))).collect();
        let id = self.leaves.len();
        self.leaves.push(Leaf { at: 0, kind: Kind::B8, big_endian: false, range: None, names: None, also: vec![], also_as: vec![], also_less: vec![], values: None, tag: Some(tag.into()), bits: None, moves: false, follows: false });
        self.editable.insert(ptr, id);
        self.info(path, now);
    }

    fn field_with(&mut self, path: &[&str], at: usize, kind: Kind, range: Option<(i64, i64)>, names: Option<Arc<Vec<String>>>) -> Option<Value> {
        let raw = read(self.d, at, kind, self.big_endian)?;
        let shown = match (&names, raw.as_u64()) {
            (Some(n), Some(i)) if (i as usize) < n.len() => Value::String(n[i as usize].clone()),
            (Some(_), Some(_)) => {
                // An out-of-list value stays a plain number (and read-only).
                self.info(path, raw.clone());
                return Some(raw);
            }
            _ => raw.clone(),
        };
        let ptr: String = path.iter().map(|k| format!("/{}", esc(k))).collect();
        let id = self.leaves.len();
        self.leaves.push(Leaf { at, kind, big_endian: self.big_endian, range, names, also: vec![], also_as: vec![], also_less: vec![], values: None, tag: None, bits: None, moves: false, follows: false });
        self.editable.insert(ptr, id);
        let last = path[path.len() - 1].to_string();
        self.slot(path)?.insert(last, shown);
        Some(raw)
    }

    /// An editable bit field of the value at `at`: `width` bits from `shift`, shown as
    /// `bits + bias` and limited to `lo..=hi` (shown values). The other bits stay as they are.
    #[allow(clippy::too_many_arguments)]
    pub fn bits(&mut self, path: &[&str], at: usize, kind: Kind, shift: u32, width: u32, bias: i64, lo: i64, hi: i64) -> Option<Value> {
        let raw = read(self.d, at, kind, self.big_endian)?.as_u64()?;
        let shown = Value::from(((raw >> shift) & ((1u64 << width) - 1)) as i64 + bias);
        let hi = if is_open(hi) { hi } else { hi.min(((1u64 << width) - 1) as i64 + bias) };
        let ptr: String = path.iter().map(|k| format!("/{}", esc(k))).collect();
        let id = self.leaves.len();
        self.leaves.push(Leaf { at, kind, big_endian: self.big_endian, range: Some((lo, hi)), names: None, also: vec![], also_as: vec![], also_less: vec![], values: None, tag: None, bits: Some((shift, width, bias)), moves: false, follows: false });
        self.editable.insert(ptr, id);
        let last = path[path.len() - 1].to_string();
        self.slot(path)?.insert(last, shown.clone());
        Some(shown)
    }

    /// One bit of the value at `at`, shown as a tick. The other bits stay as they are.
    pub fn tick(&mut self, path: &[&str], at: usize, kind: Kind, bit: u32) -> Option<Value> {
        let raw = read(self.d, at, kind, self.big_endian)?.as_u64()?;
        let shown = Value::Bool(raw >> bit & 1 == 1);
        let ptr: String = path.iter().map(|k| format!("/{}", esc(k))).collect();
        let id = self.leaves.len();
        self.leaves.push(Leaf { at, kind, big_endian: self.big_endian, range: None, names: None, also: vec![], also_as: vec![], also_less: vec![], values: None, tag: None, bits: Some((bit, 1, 0)), moves: false, follows: false });
        self.editable.insert(ptr, id);
        let last = path[path.len() - 1].to_string();
        self.slot(path)?.insert(last, shown.clone());
        Some(shown)
    }

    /// Like `pick`, for a bit field (`width` bits from `shift`) of the value at `at`.
    pub fn pick_bits(&mut self, path: &[&str], at: usize, kind: Kind, shift: u32, width: u32, options: &[(String, u64)]) -> Option<Value> {
        let raw = (read(self.d, at, kind, self.big_endian)?.as_u64()? >> shift) & ((1u64 << width) - 1);
        let i = options.iter().position(|(_, v)| *v == raw)?;
        let names: Arc<Vec<String>> = Arc::new(options.iter().map(|(n, _)| n.clone()).collect());
        let values: Arc<Vec<u64>> = Arc::new(options.iter().map(|(_, v)| *v).collect());
        let ptr: String = path.iter().map(|k| format!("/{}", esc(k))).collect();
        let id = self.leaves.len();
        self.leaves.push(Leaf { at, kind, big_endian: self.big_endian, range: None, names: Some(names), also: vec![], also_as: vec![], also_less: vec![], values: Some(values), tag: None, bits: Some((shift, width, 0)), moves: false, follows: false });
        self.editable.insert(ptr, id);
        let last = path[path.len() - 1].to_string();
        let shown = Value::String(options[i].0.clone());
        self.slot(path)?.insert(last, shown.clone());
        Some(shown)
    }

    /// Shows the editable value at `from` at `to` as well: one value in two places, so a change
    /// in either shows in both.
    pub fn alias(&mut self, from: &[&str], to: &[&str]) {
        let ptr = |p: &[&str]| -> String { p.iter().map(|k| format!("/{}", esc(k))).collect() };
        let Some(&id) = self.editable.get(&ptr(from)) else { return };
        let (last, up) = from.split_last().expect("a path");
        let mut m = &self.view;
        for k in up {
            let Some(Value::Object(o)) = m.get(*k) else { return };
            m = o;
        }
        let Some(v) = m.get(*last).cloned() else { return };
        if let Some(slot) = self.slot(to) {
            slot.insert(to[to.len() - 1].to_string(), v);
            self.editable.insert(ptr(to), id);
        }
    }

    /// Writes the value last added at `path` to `at` as well (a copy the game keeps).
    pub fn mirror(&mut self, path: &[&str], at: usize) {
        let ptr: String = path.iter().map(|k| format!("/{}", esc(k))).collect();
        if let Some(&id) = self.editable.get(&ptr) {
            if at + self.leaves[id].kind.size() <= self.d.len() {
                self.leaves[id].also.push(at);
            }
        }
    }

    /// Like `mirror`, for a copy the game keeps as another type (`kind`).
    pub fn mirror_as(&mut self, path: &[&str], at: usize, kind: Kind) {
        let ptr: String = path.iter().map(|k| format!("/{}", esc(k))).collect();
        if let Some(&id) = self.editable.get(&ptr) {
            if at + kind.size() <= self.d.len() {
                self.leaves[id].also_as.push((at, kind));
            }
        }
    }

    /// Writes the value last added at `path` to `at` as well, less `less` (a base value the
    /// game keeps under a bonus), in the same type. For `PartsI32`, `less` is in parts.
    pub fn mirror_less(&mut self, path: &[&str], at: usize, less: i64) {
        self.mirror_part(path, at, less, 1);
    }

    /// The same for a whole number that is divided by `parts` first.
    pub fn mirror_part(&mut self, path: &[&str], at: usize, less: i64, parts: i64) {
        let ptr: String = path.iter().map(|k| format!("/{}", esc(k))).collect();
        if let Some(&id) = self.editable.get(&ptr) {
            if at + self.leaves[id].kind.size() <= self.d.len() && self.leaves[id].bits.is_none() && self.leaves[id].names.is_none() {
                self.leaves[id].also_less.push((at, less, parts));
            }
        }
    }

    /// True when no editable value was added.
    /// The screen offers other choices (see `option`) after the value at `path` (just added)
    /// changes, or facts worked out from it, so those are left out when the file read back is
    /// compared.
    pub fn moves(&mut self, path: &[&str]) {
        let ptr: String = path.iter().map(|k| format!("/{}", esc(k))).collect();
        if let Some(&id) = self.editable.get(&ptr) {
            self.leaves[id].moves = true;
        }
    }

    /// Writing the file changes the value at `path` (just added) along with one that `moves`.
    pub fn follows(&mut self, path: &[&str]) {
        let ptr: String = path.iter().map(|k| format!("/{}", esc(k))).collect();
        if let Some(&id) = self.editable.get(&ptr) {
            self.leaves[id].follows = true;
        }
    }

    /// Nothing was read, neither to change nor to show.
    pub fn is_empty(&self) -> bool {
        self.leaves.is_empty() && !self.shows
    }

    /// Everything read so far is only shown.
    pub fn lock(&mut self) {
        self.leaves.clear();
        self.editable.clear();
        self.shows = true;
    }

    /// The bytes given to `Builder::new` were taken out of `outer`; edits are put back with `put`.
    pub fn inside(&mut self, outer: &[u8], put: Wrap) {
        self.wrap = Some((Arc::new(outer.to_vec()), put));
    }

    /// Checks a file read back after a change of layout with `f`.
    pub fn agree_by(&mut self, f: Agrees) {
        self.agrees = Some(f);
    }

    /// The `Post` step adds to values that can be edited themselves: `f` says what they become.
    pub fn becomes(&mut self, f: impl Fn(&Value) -> Value + Send + Sync + 'static) {
        self.becomes = Some(Becomes(Arc::new(f)));
    }

    pub fn finish(self, kind_name: &str, checksum: Checksum) -> TreeDoc {
        self.finish_with(kind_name, checksum, None)
    }

    pub fn finish_with(self, kind_name: &str, checksum: Checksum, post: Option<Post>) -> TreeDoc {
        let shared = Arc::new(Shared::of(&self.leaves, &self.editable));
        let backend = FieldsBackend { wrap: self.wrap, data: Arc::new(self.d.to_vec()), leaves: self.leaves, checksum, post, agrees: self.agrees, becomes: self.becomes, shared };
        TreeDoc::new(Value::Object(self.view), self.editable, kind_name, Box::new(backend))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The highest amount a decimal takes is shown rounded up, and that is accepted.
    #[test]
    fn a_decimal_reaches_its_limit() {
        let mut b = Builder::new(&[0; 4]);
        b.ranged(&["Money"], 0, Kind::F32, 0, 999_999_999);
        let mut doc = b.finish("test", Checksum::None);
        doc.set("/Money", 999_999_936.into()).unwrap();
        assert!(doc.set("/Money", doc.view["Money"].clone()).is_ok());
        assert!(doc.set("/Money", 1_000_000_100.into()).is_err());
        assert_eq!(doc.to_bytes().unwrap(), 999_999_936f32.to_le_bytes());
    }

    /// Two values in the same bytes change together on the screen and in the file.
    #[test]
    fn values_that_share_bytes_change_together() {
        let d = [0b0000_0001u8, 0, 7, 0];
        let mut b = Builder::new(&d);
        b.ranged(&["Stars"], 0, Kind::U8, 0, 9);
        b.tick(&["Level 1"], 0, Kind::U8, 0);
        b.tick(&["Level 2"], 0, Kind::U8, 1);
        b.tick(&["Same as level 2"], 0, Kind::U16, 1);
        b.field(&["Other"], 1, Kind::U8);
        b.field(&["Copied"], 2, Kind::U8);
        b.field(&["Copy"], 3, Kind::U8);
        b.mirror(&["Copied"], 3);
        let mut doc = b.finish("test", Checksum::None);
        doc.set("/Level 2", true.into()).unwrap();
        assert_eq!(doc.view["Stars"], 3);
        assert_eq!(doc.view["Same as level 2"], true);
        doc.set("/Level 1", false.into()).unwrap();
        assert_eq!((&doc.view["Stars"], &doc.view["Level 2"]), (&2.into(), &true.into()));
        doc.set("/Stars", 9.into()).unwrap();
        assert_eq!((&doc.view["Level 1"], &doc.view["Same as level 2"]), (&true.into(), &false.into()));
        doc.set("/Same as level 2", true.into()).unwrap();
        doc.set("/Copied", 5.into()).unwrap();
        assert_eq!((&doc.view["Copy"], &doc.view["Other"]), (&5.into(), &0.into()));
        // 11 is past what "Stars" takes itself.
        assert_eq!(doc.view["Stars"], 11);
        assert_eq!(doc.to_bytes().unwrap(), [11, 0, 5, 5]);
    }

    /// A decimal with a limit shows it, and one too big for the file is refused either way.
    #[test]
    fn decimals_keep_their_limit() {
        let d = [2.5f32.to_le_bytes(), 1f32.to_le_bytes()].concat();
        let mut b = Builder::new(&d);
        b.ranged(&["Herbs"], 0, Kind::F32, 0, 30);
        b.field(&["Fuel"], 4, Kind::F32);
        let mut doc = b.finish("test", Checksum::None);
        assert_eq!(doc.range("/Herbs"), Some((0.0.into(), 30.0.into())));
        assert_eq!(doc.range("/Fuel"), None);
        for ptr in ["/Herbs", "/Fuel"] {
            assert!(doc.set(ptr, 1e300.into()).is_err(), "{ptr}");
        }
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn a_value_kept_in_step_may_differ_unless_edited() {
        let doc = |d: &[u8]| {
            let mut b = Builder::new(d);
            b.field(&["Weapon"], 0, Kind::U8);
            b.moves(&["Weapon"]);
            b.field(&["Ammo"], 1, Kind::U8);
            b.follows(&["Ammo"]);
            b.field(&["Money"], 2, Kind::U8);
            b.finish("test", Checksum::None)
        };
        let mut d = doc(&[1, 20, 5]);
        d.set("/Weapon", Value::from(2)).unwrap();
        assert!(d.agrees_with(&doc(&[2, 0, 5])));
        assert!(!d.agrees_with(&doc(&[1, 20, 5])) && !d.agrees_with(&doc(&[2, 0, 6])));
        d.set("/Ammo", Value::from(30)).unwrap();
        assert!(!d.agrees_with(&doc(&[2, 0, 5])) && d.agrees_with(&doc(&[2, 30, 5])));
    }

    #[test]
    fn edits_in_place_and_fixes_crc() {
        let mut d = vec![1u8, 0, 0, 0, 0, 0, 0x80, 0x3F, 2, 0, 0, 0, 0];
        let n = d.len() - 4;
        let crc = crate::fmt::crc32_bzip2(&d[..n]);
        d[n..].copy_from_slice(&crc.to_le_bytes());
        let mut b = Builder::new(&d);
        assert_eq!(b.field(&["A", "n"], 0, Kind::I32), Some(Value::from(1)));
        b.field(&["A", "f"], 4, Kind::F32);
        b.named(&["mode"], 8, Kind::U8, &["Easy", "Normal", "Hard"]);
        let mut doc = b.finish("test", Checksum::TrailingBzip2);
        assert_eq!(doc.view.pointer("/mode"), Some(&Value::from("Hard")));
        assert!(doc.set("/mode", Value::from("Sideways")).is_err());
        doc.set("/A/n", Value::from(500)).unwrap();
        doc.set("/mode", Value::from("Easy")).unwrap();
        // A pick list writes the raw value of the chosen name.
        let mut b = Builder::new(&[7, 0, 0, 0]);
        b.pick(&["level"], 0, Kind::U32, &[("Level 1".into(), 5), ("Level 2".into(), 7), ("Level 3".into(), 9)]);
        let mut p = b.finish("pick", Checksum::None);
        assert_eq!(p.view.pointer("/level"), Some(&Value::from("Level 2")));
        p.set("/level", Value::from("Level 3")).unwrap();
        assert_eq!(p.to_bytes().unwrap(), vec![9, 0, 0, 0]);
        // A virtual choice reaches the post step and can change the layout.
        fn grow(out: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
            for (tag, name) in chosen {
                if name == "Add" {
                    out.extend(tag.as_bytes());
                }
            }
            Ok(())
        }
        let mut b = Builder::new(&[1]);
        b.option(&["add", "x"], vec!["Don't add".into(), "Add".into()], "X".into());
        let mut v = b.finish_with("virtual", Checksum::None, Some(grow));
        assert!(v.set("/add/x", Value::from("Maybe")).is_err());
        v.set("/add/x", Value::from("Add")).unwrap();
        assert_eq!(v.to_bytes().unwrap(), vec![1, b'X']);
        // Bit fields keep the bits around them; `Touched` hears where values were written.
        fn mark(out: &mut Vec<u8>, at: &[usize]) {
            out[3] = at.len() as u8;
        }
        let mut b = Builder::new(&[0xB4, 0x12, 0, 0]);
        assert_eq!(b.bits(&["qty"], 0, Kind::U16, 11, 5, 1, 1, 30), Some(Value::from(3)));
        b.pick_bits(&["id"], 0, Kind::U16, 0, 9, &[("Herb".into(), 0xB4), ("Nut".into(), 0xB5)]);
        let mut bf = b.finish("bits", Checksum::Touched(mark));
        assert!(bf.set("/qty", Value::from(31)).is_err());
        bf.set("/qty", Value::from(30)).unwrap();
        bf.set("/id", Value::from("Nut")).unwrap();
        assert_eq!(bf.to_bytes().unwrap(), vec![0xB5, 0xEA, 0, 2]);
        let mut b = Builder::new(&[0b101, 0, 0, 0]);
        assert_eq!(b.tick(&["a"], 0, Kind::U32, 0), Some(Value::Bool(true)));
        assert_eq!(b.tick(&["b"], 0, Kind::U32, 9), Some(Value::Bool(false)));
        let mut ticks = b.finish("ticks", Checksum::None);
        assert!(ticks.set("/a", Value::from(3)).is_err());
        ticks.set("/a", Value::Bool(false)).unwrap();
        ticks.set("/b", Value::Bool(true)).unwrap();
        assert_eq!(ticks.to_bytes().unwrap(), vec![0b100, 2, 0, 0]);
        let out = doc.to_bytes().unwrap();
        assert_eq!(&out[..4], &500i32.to_le_bytes());
        assert_eq!(out[8], 0);
        let crc = crate::fmt::crc32_bzip2(&out[..n]);
        assert_eq!(&out[n..], &crc.to_le_bytes());
    }
}
