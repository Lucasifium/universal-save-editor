//! Gauntlet and Helldivers saves.
//!
//! A CRC-32 of the rest, the size of what follows after 12 bytes, the unpacked size twice, an
//! empty number, then blocks of 65,536 bytes, each a zlib stream behind its size.
//!
//! Unpacked: the size without these 16 bytes, 0, 1, 0, then one Lua table. Every token is a
//! 32-bit number and starts at a multiple of four, only the two for tables follow a text at once:
//! 0 opens a table and 1 closes it, 3 is a text behind its length, 4 is true or false and 9 is a
//! 64-bit float at a multiple of eight. Inside a table each value stands in front of its name.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use crate::tree::TreeDoc;
use flate2::{bufread::ZlibDecoder, write::ZlibEncoder, Compression, Crc};
use std::io::{Read, Write};

pub const KIND: &str = "Arrowhead save";

const HEAD: usize = 20;
const BLOCK: usize = 65_536;
const MAX_SIZE: usize = 1 << 26;
const START: usize = 16;
const MOST: i64 = 999_999_999;

fn sum(d: &[u8]) -> u32 {
    let mut c = Crc::new();
    c.update(d);
    c.sum()
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let size = u32_at(d, 8)? as usize;
    if u32_at(d, 4)? as usize != d.len() - 12 || u32_at(d, 12)? as usize != size || size > MAX_SIZE || u32_at(d, 0)? != sum(&d[4..]) {
        return None;
    }
    let (mut out, mut at) = (vec![], HEAD);
    while at < d.len() {
        let end = (at + 4).checked_add(u32_at(d, at)? as usize)?;
        let before = out.len();
        if before >= size {
            return None;
        }
        ZlibDecoder::new(d.get(at + 4..end)?).take(BLOCK as u64 + 1).read_to_end(&mut out).ok()?;
        if out.len() - before != BLOCK {
            return None;
        }
        at = end;
    }
    (out.len() == size.next_multiple_of(BLOCK) && u32_at(&out, 0)? as usize + START == size).then_some(out)
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer[..HEAD].to_vec();
    for part in inner.chunks(BLOCK) {
        let mut z = ZlibEncoder::new(vec![], Compression::default());
        // Writing to memory can't fail.
        let Ok(z) = z.write_all(part).and_then(|()| z.finish()) else { return outer.to_vec() };
        out.extend((z.len() as u32).to_le_bytes());
        out.extend(z);
    }
    let size = out.len() as u32 - 12;
    out[4..8].copy_from_slice(&size.to_le_bytes());
    let crc = sum(&out[4..]);
    out[..4].copy_from_slice(&crc.to_le_bytes());
    out
}

enum Lua {
    Table(Vec<(String, Lua)>),
    Text(String),
    /// Where it is.
    Tick(usize),
    Number(f64, usize),
}

/// The next token that isn't a table's, and where it ends.
fn value(d: &[u8], at: usize) -> Option<(Lua, usize)> {
    let at = at.next_multiple_of(4);
    Some(match u32_at(d, at)? {
        3 => {
            let end = (at + 8).checked_add(u32_at(d, at + 4)? as usize)?;
            (Lua::Text(String::from_utf8_lossy(d.get(at + 8..end)?).into_owned()), end)
        }
        4 if u32_at(d, at + 4)? < 2 => (Lua::Tick(at + 4), at + 8),
        9 => {
            let at = (at + 4).next_multiple_of(8);
            (Lua::Number(f64::from_le_bytes(d.get(at..at + 8)?.try_into().ok()?), at), at + 8)
        }
        _ => return None,
    })
}

fn table(d: &[u8]) -> Option<Lua> {
    let mut open: Vec<(Vec<(String, Lua)>, Option<Lua>)> = vec![];
    let mut at = START;
    loop {
        let new = match u32_at(d, at)? {
            0 if open.len() < 64 && open.last().is_none_or(|o| o.1.is_none()) => {
                open.push((vec![], None));
                at = (at + 4).next_multiple_of(4);
                continue;
            }
            0 => return None,
            1 => {
                at = (at + 4).next_multiple_of(4);
                let (rows, waiting) = open.pop()?;
                if waiting.is_some() {
                    return None;
                }
                if open.is_empty() {
                    return (at == d.len().next_multiple_of(4)).then_some(Lua::Table(rows));
                }
                Lua::Table(rows)
            }
            _ => {
                let (v, end) = value(d, at)?;
                at = end;
                v
            }
        };
        let (rows, waiting) = open.last_mut()?;
        match waiting.take() {
            None => *waiting = Some(new),
            Some(v) => {
                let name = match new {
                    Lua::Text(s) => s,
                    Lua::Number(n, _) => n.to_string(),
                    _ => return None,
                };
                rows.push((name, v));
            }
        }
    }
}

fn show<'a>(b: &mut Builder, path: &mut Vec<&'a str>, rows: &'a [(String, Lua)]) {
    let mut names = std::collections::HashSet::new();
    for (name, v) in rows {
        if !names.insert(name) {
            continue;
        }
        // No name of the game is near this long.
        if name.len() > 256 {
            continue;
        }
        path.push(name);
        match v {
            Lua::Table(rows) => show(b, path, rows),
            Lua::Text(s) => b.info(path, s.as_str()),
            Lua::Tick(at) => {
                b.field(path, *at, Kind::B32);
            }
            Lua::Number(n, at) if n.fract() == 0.0 && (0.0..=MOST as f64).contains(n) => {
                b.ranged(path, *at, Kind::F64Int, 0, MOST);
            }
            Lua::Number(n, _) => b.info(path, *n),
        }
        path.pop();
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let inner = unpack(d)?;
    let Lua::Table(rows) = table(inner.get(..u32_at(d, 8)? as usize)?)? else { return None };
    let mut b = Builder::new(&inner);
    show(&mut b, &mut vec![], &rows);
    if b.is_empty() {
        return None;
    }
    b.inside(d, put);
    Some(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// `{` and `}` for tables, a text, a number or a truth value.
    enum T {
        Open,
        Close,
        S(&'static str),
        N(f64),
        B(bool),
    }
    use T::*;

    fn save(tokens: &[T]) -> Vec<u8> {
        let mut d = vec![0; START];
        d[8] = 1;
        let align = |d: &mut Vec<u8>, n: usize| d.resize(d.len().next_multiple_of(n), 0);
        for t in tokens {
            if matches!(t, S(_) | N(_) | B(_)) {
                align(&mut d, 4);
            }
            match t {
                Open => d.extend([0; 4]),
                Close => d.extend([1, 0, 0, 0]),
                S(s) => d.extend([&[3, 0, 0, 0], &(s.len() as u32).to_le_bytes()[..], s.as_bytes()].concat()),
                B(b) => d.extend([4, 0, 0, 0, u8::from(*b), 0, 0, 0]),
                N(n) => {
                    d.extend([9, 0, 0, 0]);
                    align(&mut d, 8);
                    d.extend(n.to_le_bytes());
                }
            }
            if matches!(t, Open | Close) {
                align(&mut d, 4);
            }
        }
        let size = d.len() as u32;
        d[..4].copy_from_slice(&(size - 16).to_le_bytes());
        align(&mut d, BLOCK);
        let mut head = vec![0; HEAD];
        head[8..12].copy_from_slice(&size.to_le_bytes());
        head[12..16].copy_from_slice(&size.to_le_bytes());
        put(&head, &d)
    }

    fn sample() -> Vec<u8> {
        save(&[
            Open, Open, Open, N(75799.0), S("gold"), Open, N(3.0), S("relic_boots"), Close, S("item_sets"), Close, S("warrior"), Close, S("hero"),
            B(true), S("gore_enabled"), N(0.45), S("dead_zone"), Open, S("first"), N(1.0), S("other"), N(2.0), Close, S("list!"), Open, Close, S("none"), Close,
        ])
    }

    #[test]
    fn reads_and_edits() {
        let d = sample();
        let mut t = parse(&d).unwrap();
        assert_eq!(
            t.view,
            json!({
                "hero": {"warrior": {"gold": 75799, "item_sets": {"relic_boots": 3}}},
                "gore_enabled": true, "dead_zone": 0.45, "list!": {"1": "first", "2": "other"}
            })
        );
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/hero/warrior/gold", json!(500_000)).unwrap();
        t.set("/gore_enabled", json!(false)).unwrap();
        assert!(t.set("/hero/warrior/gold", json!(-1)).is_err());
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view["hero"]["warrior"]["gold"], json!(500_000));
        assert_eq!(back.view["gore_enabled"], json!(false));
        assert_eq!(back.view["dead_zone"], json!(0.45));
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = sample();
        for i in 0..d.len() {
            assert!(parse(&d[..i]).is_none());
            let mut bad = d.clone();
            bad[i] ^= 0x55;
            assert!(parse(&bad).is_none());
        }
        let inner = unpack(&d).unwrap();
        let size = u32_at(&d, 8).unwrap() as usize;
        for i in START..size {
            for x in [1, 2, 4, 0xFF] {
                let mut bad = inner[..size].to_vec();
                bad[i] ^= x;
                let _ = table(&bad);
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
