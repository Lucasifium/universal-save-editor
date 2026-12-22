//! Caesar III saves: a fixed run of pieces, many of them packed with PKWARE's "implode" behind
//! their packed size. The city's books are in the piece after the formations.

use super::fields::{Builder, Checksum, Kind};
use super::implode::{explode, implode};
use crate::tree::TreeDoc;

pub const KIND: &str = "Caesar III save";
/// The version every release of the game writes.
const VERSION: u32 = 0x66;
/// The pieces before the city's: how big each is, and whether it is packed.
const BEFORE: [(usize, bool); 21] = [
    (4, false),
    (4, false),
    (52_488, true),
    (26_244, true),
    (52_488, true),
    (52_488, true),
    (26_244, true),
    (52_488, true),
    (26_244, true),
    (26_244, true),
    (26_244, false),
    (26_244, true),
    (26_244, true),
    (26_244, true),
    (26_244, true),
    (26_244, true),
    (128_000, true),
    (1_200, true),
    (300_000, true),
    (6_400, true),
    (12, false),
];
const CITY: usize = 36_136;
/// Marks a piece kept as it is.
const PLAIN: usize = 0x8000_0000;

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// Where the piece at `at` keeps its bytes, and whether they are packed.
fn piece(d: &[u8], at: usize, size: usize, packed: bool) -> Option<(usize, usize, bool)> {
    let (from, n, packed) = match packed {
        false => (at, size, false),
        true => match u32_at(d, at)? {
            PLAIN => (at + 4, size, false),
            n => (at + 4, n, true),
        },
    };
    from.checked_add(n).filter(|&end| end <= d.len()).map(|end| (from, end, packed))
}

/// Where the city's piece is, from its size to its end.
fn city(d: &[u8]) -> Option<usize> {
    BEFORE.iter().try_fold(0, |at, &(size, packed)| Some(piece(d, at, size, packed)?.1))
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let (from, end, packed) = piece(d, city(d)?, CITY, true)?;
    let out = if packed { explode(&d[from..end], CITY)? } else { d[from..end].to_vec() };
    (out.len() == CITY).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    u32_at(d, 4) == Some(VERSION as usize) && u32_at(d, 0).is_some_and(|mission| mission < 64) && city(d).and_then(|at| piece(d, at, CITY, true)).is_some()
}

/// The file with the city's piece packed again: the original bytes when nothing changed.
fn put_back(original: &[u8], data: &[u8]) -> Vec<u8> {
    if unpack(original).as_deref() == Some(data) {
        return original.to_vec();
    }
    let Some((at, end)) = city(original).and_then(|at| Some((at, piece(original, at, CITY, true)?.1))) else { return original.to_vec() };
    let packed = implode(data);
    [&original[..at], &(packed.len() as u32).to_le_bytes(), &packed, &original[end..]].concat()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Caesar III save".into());
    }
    let data = unpack(d).ok_or("the city could not be unpacked")?;
    let mut b = Builder::new(&data);
    let read = |at| super::fields::read(&data, at, Kind::I32, false).unwrap_or_default();
    // A city in debt keeps its debt until it is changed.
    let low = |at| read(at).as_i64().unwrap_or(0).min(0);
    b.ranged(&["City", "Treasury"], 18_080, Kind::I32, low(18_080), 1_000_000);
    b.ranged(&["City", "Personal savings"], 35_172, Kind::I32, low(35_172), 1_000_000);
    b.ranged(&["City", "Tax rate"], 18_076, Kind::I32, 0, 25);
    b.info(&["City", "Population"], read(18_104));
    for (name, at) in [("Favor", 34_856), ("Prosperity", 34_848), ("Peace", 34_852), ("Culture", 34_844)] {
        b.ranged(&["Ratings", name], at, Kind::I32, 0, 100);
    }
    b.ranged(&["Ratings", "City sentiment"], 18_084, Kind::I32, 0, 100);
    b.ranged(&["Ratings", "City health"], 18_092, Kind::I32, 0, 100);
    b.inside(d, put_back);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn synthetic(packed: bool) -> Vec<u8> {
        let mut d = vec![];
        for (i, (size, is_packed)) in BEFORE.into_iter().enumerate() {
            if is_packed {
                let data = implode(&vec![0; size]);
                d.extend((data.len() as u32).to_le_bytes());
                d.extend(data);
            } else {
                d.extend(if i == 1 { VERSION.to_le_bytes().to_vec() } else { vec![0; size] });
            }
        }
        let mut data = vec![0; CITY];
        for (at, n) in [(18_080, 2500i32), (18_076, 7), (35_172, -20), (34_856, 45), (18_104, 1234), (18_084, 60)] {
            data[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        if packed {
            data = implode(&data);
            d.extend((data.len() as u32).to_le_bytes());
        } else {
            d.extend((PLAIN as u32).to_le_bytes());
        }
        d.extend(data);
        d.extend(b"the rest");
        d
    }

    #[test]
    fn the_citys_books_change_and_the_rest_stays() {
        for packed in [true, false] {
            let d = synthetic(packed);
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            assert_eq!((&t.view["City"]["Treasury"], &t.view["City"]["Personal savings"], &t.view["Ratings"]["Favor"], &t.view["City"]["Population"]), (&2500.into(), &(-20).into(), &45.into(), &1234.into()));
            assert!(t.set("/City/Tax rate", Value::from(26)).is_err());
            t.set("/City/Treasury", Value::from(90_000)).unwrap();
            t.set("/Ratings/Favor", Value::from(100)).unwrap();
            let out = t.to_bytes().unwrap();
            assert!(out.ends_with(b"the rest"));
            let at = city(&d).unwrap();
            assert_eq!(out[..at], d[..at]);
            let back = parse(&out).unwrap();
            assert_eq!((&back.view["City"]["Treasury"], &back.view["Ratings"]["Favor"], &back.view["City"]["Tax rate"]), (&90_000.into(), &100.into(), &7.into()));
        }
    }

    #[test]
    fn a_cut_save_never_panics() {
        let d = synthetic(true);
        for n in (0..d.len()).step_by(97) {
            let _ = parse(&d[..n]);
            let mut x = d.clone();
            x[n] ^= 0xFF;
            let _ = parse(&x);
        }
    }
}
