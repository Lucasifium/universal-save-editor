//! RollerCoaster Tycoon 2 saved games (`.SV6`). The file is a row of chunks, each a one-byte
//! encoding (0 none, 1 run-length, 2 run-length plus repeats, 3 rotate), a 32-bit length and the
//! data, followed by a 32-bit checksum that is the plain sum of every byte before it. The last
//! chunk holds the park (entities, finances, settings); that chunk is what the editor opens, and
//! on save it is written back run-length packed with the file sum made right again. The earlier
//! chunks (header, objects, map) are copied as they were.
//!
//! The park's cash is kept scrambled (`rol32(x ^ 0xF4EC9621, 13)`); it is unscrambled here and
//! scrambled again on save. Chunk layout, the scrambling and the field positions follow
//! OpenRCT2 (GPL-3.0); see THIRD_PARTY_NOTICES.md.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use super::sv6_names::RIDES;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "RollerCoaster Tycoon 2 save";

/// What follows the entity list in the park chunk.
const TAIL: usize = 488_812;
const ENTITY: usize = 256;
const MAGIC: u32 = 0x0003_1144;

const CASH: usize = 5180;
const INITIAL_CASH: usize = 32;
const LOAN: usize = 36;
const FEE: usize = 44;
const MAX_LOAN: usize = 3380;
const LOAN_HASH: usize = 5128;
const FLAGS: usize = 40;
const RESEARCH: usize = 67;
const GUEST_HAPPINESS: usize = 3373;
const GUEST_CASH: usize = 3384;
const GUEST_HUNGER: usize = 3386;
const GUEST_THIRST: usize = 3387;
const OBJECTIVE: usize = 3388;
const OBJECTIVE_YEAR: usize = 3389;
const OBJECTIVE_MONEY: usize = 3392;
const OBJECTIVE_GUESTS: usize = 3396;
const LAND_PRICE: usize = 5044;
const RIGHTS_PRICE: usize = 5046;
const CASUALTIES: usize = 5234;
const INTEREST: usize = 8078;
/// Names the player gave, 1,024 of 32 bytes.
const NAMES: usize = 13624;
const RIDES_AT: usize = 46396;
const RIDE: usize = 0x260;

/// Rules of the park, by bit of its flags.
const RULES: &[(u32, &str)] = &[
    (2, tx("No landscape changes")),
    (3, tx("No tree removal")),
    (5, tx("No building above the trees")),
    (7, tx("No marketing campaigns")),
    (11, tx("Play without money")),
    (13, tx("Free park entry")),
    (12, tx("Guests are harder to attract")),
    (14, tx("Park rating is harder to keep up")),
    (6, tx("Guests prefer gentle rides")),
    (9, tx("Guests prefer intense rides")),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    /// Every chunk before the park chunk, as in the file.
    prefix: Arc<Vec<u8>>,
    /// The park chunk as unpacked (before the cash was unscrambled), to hand back an unchanged
    /// file untouched.
    original: Arc<Vec<u8>>,
    file: Arc<Vec<u8>>,
}

fn ror8(b: u8, n: u32) -> u8 {
    b.rotate_right(n)
}

pub(super) fn rle_decode(s: &[u8]) -> Option<Vec<u8>> {
    let mut o = Vec::with_capacity(s.len() * 2);
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c & 0x80 != 0 {
            let n = 257 - c as usize;
            o.resize(o.len() + n, *s.get(i + 1)?);
            i += 2;
        } else {
            let n = c as usize + 1;
            o.extend_from_slice(s.get(i + 1..i + 1 + n)?);
            i += 1 + n;
        }
        if o.len() > 0x0100_0000 {
            return None;
        }
    }
    Some(o)
}

fn repeat_decode(s: &[u8]) -> Option<Vec<u8>> {
    let mut o: Vec<u8> = Vec::with_capacity(s.len() * 2);
    let mut i = 0;
    while i < s.len() {
        if s[i] == 0xFF {
            o.push(*s.get(i + 1)?);
            i += 2;
        } else {
            let n = (s[i] & 7) as usize + 1;
            let back = 32 - (s[i] >> 3) as usize;
            let start = o.len().checked_sub(back)?;
            for k in 0..n {
                let b = *o.get(start + k)?;
                o.push(b);
            }
            i += 1;
        }
    }
    Some(o)
}

pub(super) fn decode_chunk(enc: u8, s: &[u8]) -> Option<Vec<u8>> {
    match enc {
        0 => Some(s.to_vec()),
        1 => rle_decode(s),
        2 => repeat_decode(&rle_decode(s)?),
        3 => {
            let mut code = 1u32;
            Some(
                s.iter()
                    .map(|&b| {
                        let v = ror8(b, code);
                        code = (code + 2) % 8;
                        v
                    })
                    .collect(),
            )
        }
        _ => None,
    }
}

/// Run-length packing as the game reads it: a byte under 128 copies that many plus one bytes, a
/// byte from 129 repeats the next byte `257 - n` times.
pub(super) fn rle_encode(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len() / 2);
    let mut lit_start = 0;
    let mut i = 0;
    let flush = |o: &mut Vec<u8>, from: usize, to: usize| {
        let mut p = from;
        while p < to {
            let n = (to - p).min(128);
            o.push((n - 1) as u8);
            o.extend_from_slice(&s[p..p + n]);
            p += n;
        }
    };
    while i < s.len() {
        let mut run = 1;
        while i + run < s.len() && s[i + run] == s[i] && run < 128 {
            run += 1;
        }
        if run >= 3 {
            flush(&mut o, lit_start, i);
            o.push((257 - run) as u8);
            o.push(s[i]);
            i += run;
            lit_start = i;
        } else {
            i += run;
        }
    }
    flush(&mut o, lit_start, s.len());
    o
}

pub(super) fn sum(d: &[u8]) -> u32 {
    d.iter().fold(0u32, |a, &b| a.wrapping_add(b as u32))
}

fn unscramble(x: u32) -> u32 {
    (x ^ 0xF4EC_9621).rotate_left(13)
}

fn scramble(x: u32) -> u32 {
    x.rotate_right(13) ^ 0xF4EC_9621
}

/// The game's check over the starting cash, the loan and the maximum loan of the park data at `t`.
fn loan_hash(d: &[u8], t: usize) -> Option<u32> {
    let v = 0x0070_093A_u32.wrapping_sub(u32_at(d, t + INITIAL_CASH)?).rotate_right(5);
    let v = v.wrapping_sub(u32_at(d, t + LOAN)?).rotate_right(7);
    Some(v.wrapping_add(u32_at(d, t + MAX_LOAN)?).rotate_right(3))
}

/// Cheap test before any unpacking: the first chunk is the rotated 32-byte header.
pub fn maybe(d: &[u8]) -> bool {
    d.len() > 100_000 && d[0] == 3 && u32_at(d, 1) == Some(0x20)
}

fn tail_at(inner: &[u8]) -> Option<usize> {
    let n = inner.len().checked_sub(4 + TAIL)?;
    (n % ENTITY == 0 && matches!(n / ENTITY, 10_000 | 15_000)).then_some(inner.len() - TAIL)
}

/// The park chunk of a saved game (cash unscrambled), when the file's sum is right.
pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    if !maybe(d) {
        return None;
    }
    let body = d.len() - 4;
    if sum(&d[..body]) != u32_at(d, body)? {
        return None;
    }
    let mut p = 0;
    let mut chunks = Vec::new();
    while p < body {
        let enc = d[p];
        let len = u32_at(d, p + 1)? as usize;
        let end = (p + 5).checked_add(len).filter(|&e| e <= body)?;
        chunks.push((p, enc, end));
        p = end;
    }
    let header = decode_chunk(chunks.first()?.1, &d[5..chunks[0].2])?;
    // A saved game: type 0, the game's own magic number, no packed objects.
    if header.len() != 0x20 || header[0] != 0 || header[2] != 0 || header[3] != 0 || u32_at(&header, 8)? != MAGIC || chunks.len() != 5 {
        return None;
    }
    let (start, enc, end) = *chunks.last()?;
    let mut inner = decode_chunk(enc, &d[start + 5..end])?;
    let tail = tail_at(&inner)?;
    let original = Arc::new(inner.clone());
    let cash = u32_at(&inner, tail + CASH)?;
    inner[tail + CASH..tail + CASH + 4].copy_from_slice(&unscramble(cash).to_le_bytes());
    Some((Packed { prefix: Arc::new(d[..start].to_vec()), original, file: Arc::new(d.to_vec()) }, inner))
}

pub fn close(p: &Packed, data: &[u8]) -> Result<Vec<u8>, String> {
    let tail = tail_at(data).ok_or(problem!(Damaged, "the park data has the wrong size"))?;
    let mut inner = data.to_vec();
    let cash = u32_at(&inner, tail + CASH).ok_or(problem!(CutOff, "short park data"))?;
    inner[tail + CASH..tail + CASH + 4].copy_from_slice(&scramble(cash).to_le_bytes());
    if inner == **p.original {
        return Ok((*p.file).clone());
    }
    let before = tail_at(&p.original).ok_or(problem!(Damaged, "the park data has the wrong size"))?;
    if loan_hash(&p.original, before) == u32_at(&p.original, before + LOAN_HASH) {
        let hash = loan_hash(&inner, tail).ok_or(problem!(CutOff, "short park data"))?;
        inner[tail + LOAN_HASH..tail + LOAN_HASH + 4].copy_from_slice(&hash.to_le_bytes());
    }
    let packed = rle_encode(&inner);
    let mut out = (*p.prefix).clone();
    out.push(1);
    out.extend_from_slice(&(packed.len() as u32).to_le_bytes());
    out.extend_from_slice(&packed);
    let s = sum(&out);
    out.extend_from_slice(&s.to_le_bytes());
    Ok(out)
}

pub fn looks(d: &[u8]) -> bool {
    tail_at(d).is_some_and(|t| u32_at(d, t + 5120) == Some(MAGIC))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let t = tail_at(d).ok_or(problem!(OtherFile, "not a RollerCoaster Tycoon 2 save"))?;
    let mut b = Builder::new(d);
    let money = |b: &mut Builder, name: &str, at: usize, hi: i64| {
        b.ranged(&["Park", name], t + at, Kind::TenthsI32, -100_000, hi);
    };
    money(&mut b, "Cash", CASH, 200_000_000);
    // The game also keeps the starting cash beside it; saves from a park that has not been
    // played keep both the same, so they are moved together.
    let cash = u32_at(d, t + CASH).unwrap_or(0);
    if u32_at(d, t + INITIAL_CASH) == Some(cash) {
        b.mirror(&["Park", "Cash"], t + INITIAL_CASH);
    }
    money(&mut b, "Bank loan", LOAN, 200_000_000);
    money(&mut b, "Maximum loan", MAX_LOAN, 200_000_000);
    b.ranged(&["Park", "Entrance fee (tenths of a unit)"], t + FEE, Kind::I16, 0, 3_000);
    b.ranged(&["Park", "Interest rate"], t + INTEREST, Kind::U8, 0, 80);
    b.ranged(&["Park", "Land price"], t + LAND_PRICE, Kind::TenthsU16, 0, 200);
    b.ranged(&["Park", "Construction rights price"], t + RIGHTS_PRICE, Kind::TenthsU16, 0, 200);
    b.ranged(&["Park", "Rating penalty for accidents"], t + CASUALTIES, Kind::U16, 0, 1_000);
    b.pick(&["Park", "Research funding"], t + RESEARCH, Kind::U8, &numbered(&["None", tx("Minimum funding"), tx("Normal funding"), tx("Maximum funding")], 0));
    for (bit, rule) in RULES {
        b.tick(&["Rules", rule], t + FLAGS, Kind::U32, *bit);
    }
    objective(&mut b, t);
    b.ranged(&["New guests", "Cash in pocket"], t + GUEST_CASH, Kind::TenthsU16, 0, 1_000);
    for (label, at) in [("Happiness", GUEST_HAPPINESS), ("Fullness", GUEST_HUNGER), ("Thirst quenched", GUEST_THIRST)] {
        b.ranged(&["New guests", label], t + at, Kind::PercentU8, 0, 100);
    }
    rides(&mut b, d, t);
    guests(&mut b, d, t);
    Ok(b.finish(KIND, Checksum::None).with_note(
        tx("Close the game first. Cash, loan and fees are in whole currency units with one decimal (the game keeps tenths)."),
    ))
}

/// Choices numbered from `first` on.
fn numbered(names: &[&str], first: u64) -> Vec<(String, u64)> {
    names.iter().zip(first..).map(|(n, i)| (n.to_string(), i)).collect()
}

/// What the scenario asks for. The other goals keep numbers of their own in the same places, so
/// only these three can be swapped for each other.
fn objective(b: &mut Builder, t: usize) {
    let goals = numbered(&[tx("Guests by the end of a year"), tx("Park value by the end of a year"), tx("Just have fun")], 1);
    if b.pick(&["Objective", "Goal"], t + OBJECTIVE, Kind::U8, &goals).is_none() {
        return;
    }
    b.ranged(&["Objective", "By the end of year"], t + OBJECTIVE_YEAR, Kind::U8, 1, 25);
    b.ranged(&["Objective", "Guests needed"], t + OBJECTIVE_GUESTS, Kind::U16, 0, 5_000);
    b.ranged(&["Objective", "Park value needed"], t + OBJECTIVE_MONEY, Kind::TenthsI32, 0, 200_000_000);
}

fn u16_at(d: &[u8], at: usize) -> usize {
    d.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]).into())
}

/// A name the player gave, by the number the park keeps for it.
fn given_name(d: &[u8], t: usize, id: usize) -> Option<String> {
    let at = t + NAMES + (id & 0x3FF) * 32;
    let text = d.get(at..at + 32)?.split(|&c| c == 0).next()?;
    let text: String = text.iter().filter(|&&c| c >= 32).map(|&c| c as char).collect();
    ((0x8000..0xA000).contains(&id) && !text.trim().is_empty()).then_some(text)
}

fn rides(b: &mut Builder, d: &[u8], t: usize) {
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    for r in (0..255).map(|i| t + RIDES_AT + i * RIDE) {
        let Some(&kind) = RIDES.get(d[r] as usize) else { continue };
        let name = given_name(d, t, u16_at(d, r + 0x4A)).unwrap_or_else(|| format!("{kind} {}", u16_at(d, r + 0x4E)));
        let n = seen.entry(name.clone()).or_insert(0);
        *n += 1;
        let name = if *n > 1 { format!("{name} ({n})") } else { name };
        b.info(&["Rides", &name, "Kind"], kind);
        b.ranged(&["Rides", &name, "Price"], r + 0x138, Kind::TenthsU16, 0, 20);
        b.ranged(&["Rides", &name, "Reliability"], r + 0x197, Kind::U8, 0, 100);
        b.info(&["Rides", &name, "Customers so far"], u32_at(d, r + 0x150).unwrap_or(0));
    }
}

/// The guests inside the park. How they feel moves towards a target kept beside it, so both get
/// the new number.
fn guests(b: &mut Builder, d: &[u8], t: usize) {
    for e in (4..t).step_by(ENTITY) {
        let (peep, outside, staff) = (d[e] == 1, d[e + 0x2A] != 0, d[e + 0x2E] != 0);
        if !peep || outside || staff {
            continue;
        }
        let number = format!("Guest {}", u32_at(d, e + 0x9C).unwrap_or(0));
        let name = match given_name(d, t, u16_at(d, e + 0x22)) {
            Some(name) => format!("{name} ({number})"),
            None => number,
        };
        for (label, at, target) in GUEST {
            b.ranged(&["Guests", &name, label], e + at, Kind::PercentU8, 0, 100);
            if let Some(target) = target {
                b.mirror(&["Guests", &name, label], e + target);
            }
        }
        b.ranged(&["Guests", &name, "Cash in pocket"], e + 0xA0, Kind::TenthsI32, 0, 6_000);
    }
}

/// What a guest feels: label, place and the place of the target.
const GUEST: [(&str, usize, Option<usize>); 5] =
    [("Happiness", 0x3A, Some(0x3B)), ("Fullness", 0x3E, None), ("Thirst quenched", 0x3F, None), ("Nausea", 0x3C, Some(0x3D)), ("Need for a toilet", 0x40, None)];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_round_trip() {
        let mut v = vec![0u8; 1000];
        v.extend((0..=255u8).cycle().take(700));
        v.extend(std::iter::repeat(7).take(300));
        v.push(1);
        v.push(2);
        assert_eq!(rle_decode(&rle_encode(&v)).unwrap(), v);
    }

    #[test]
    fn cash_scrambling_round_trip() {
        for x in [0u32, 1, 97_269_310, 0xFFFF_FFFF] {
            assert_eq!(unscramble(scramble(x)), x);
        }
    }

    #[test]
    fn loan_check_matches_a_new_park() {
        // A park with 10,000 in cash, the same loan and a maximum of 20,000.
        let mut d = vec![0u8; 6000];
        for (at, n) in [(INITIAL_CASH, 100_000u32), (LOAN, 100_000), (MAX_LOAN, 200_000)] {
            d[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        assert_eq!(loan_hash(&d, 0), Some(0x5D34_6223));
    }

    #[test]
    fn guests_rides_and_rules_edit() {
        let mut d = vec![0u8; 4 + 10_000 * ENTITY + TAIL];
        let t = d.len() - TAIL;
        d[t + 5120..t + 5124].copy_from_slice(&MAGIC.to_le_bytes());
        d[t + OBJECTIVE] = 1;
        for i in 0..255 {
            d[t + RIDES_AT + i * RIDE] = 255;
        }
        // Dodgems 2, at a price of 1.5, and a named ride.
        let r = t + RIDES_AT;
        d[r] = 25;
        d[r + 0x4E] = 2;
        d[r + 0x138] = 15;
        d[r + RIDE] = 11;
        d[r + RIDE + 0x4A..r + RIDE + 0x4C].copy_from_slice(&0x8003u16.to_le_bytes());
        d[t + NAMES + 96..t + NAMES + 100].copy_from_slice(b"Zoom");
        // One guest in the park, one outside and one of the staff.
        for (i, (outside, staff)) in [(0, 0), (1, 0), (0, 1)].into_iter().enumerate() {
            let e = 4 + i * ENTITY;
            d[e] = 1;
            d[e + 0x2A] = outside;
            d[e + 0x2E] = staff;
            d[e + 0x9C] = 7 + i as u8;
        }
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Rides"]["Dodgems 2"]["Price"], 1.5);
        assert_eq!(doc.view["Rides"]["Zoom"]["Kind"], "Car Ride");
        assert_eq!(doc.view["Guests"].as_object().unwrap().keys().collect::<Vec<_>>(), ["Guest 7"]);
        for (p, v) in [
            ("/Guests/Guest 7/Happiness", serde_json::json!(100)),
            ("/Rides/Zoom/Reliability", serde_json::json!(100)),
            ("/Rules/No tree removal", serde_json::json!(true)),
            ("/Objective/Goal", serde_json::json!("Just have fun")),
        ] {
            doc.set(p, v).unwrap();
        }
        // One byte can't hold every percentage, so the screen shows what the save will hold.
        let mut half = parse(&d).unwrap();
        half.set("/Guests/Guest 7/Happiness", serde_json::json!(50)).unwrap();
        half.set("/Rides/Zoom/Price", serde_json::json!(4.3)).unwrap();
        assert_eq!(parse(&half.to_bytes().unwrap()).unwrap().view, half.view);
        let out = doc.to_bytes().unwrap();
        let changed: Vec<usize> = (0..d.len()).filter(|&i| d[i] != out[i]).collect();
        assert_eq!(changed, [4 + 0x3A, 4 + 0x3B, t + FLAGS, t + OBJECTIVE, r + RIDE + 0x197]);
        assert_eq!((out[4 + 0x3A], out[4 + 0x3B], out[t + FLAGS], out[t + OBJECTIVE]), (255, 255, 8, 3));
    }

    /// Run with `SV6_SAMPLE=<path to an .SV6>` to check a real park (not part of the normal test run).
    #[test]
    #[ignore]
    fn real_park_round_trip() {
        use crate::formats::{decode, encode, Content};
        let Ok(path) = std::env::var("SV6_SAMPLE") else { return };
        let raw = std::fs::read(path).unwrap();
        let mut d = decode(&raw);
        assert!(matches!(d.content, Content::Tree(_)), "park not recognised");
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw, "unchanged park must be written byte for byte");
        let Content::Tree(t) = &mut d.content else { unreachable!() };
        t.set("/Park/Cash", serde_json::json!(123456.7)).unwrap();
        let bytes = encode(&d.layers, &d.content).unwrap();
        let again = decode(&bytes);
        let Content::Tree(t2) = &again.content else { panic!("edited park not recognised") };
        assert_eq!(t2.view.pointer("/Park/Cash"), Some(&serde_json::json!(123456.7)));
        let Content::Tree(t1) = &d.content else { unreachable!() };
        assert_eq!(t1.view, t2.view);
    }
}
