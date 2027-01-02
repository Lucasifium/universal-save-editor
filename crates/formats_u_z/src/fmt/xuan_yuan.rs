//! Xuan-Yuan Sword 5 and its follow-up The Clouds Faraway: the unpacked length, the length of the
//! rest and one zlib stream, flushed but not closed. The unpacked save opens with a header whose eighth number is the end
//! of the characters, which lie in records of 312 or 356 bytes.

use super::bytes::{le32_or_0, put32, size_at, u32_at};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::io::{Read, Write};

pub const KIND_5: &str = "Xuan-Yuan Sword 5 save";
pub const KIND_CLOUDS: &str = "Xuan-Yuan Sword: The Clouds Faraway save";
const MOST: usize = 4 << 20;

struct Layout {
    kind: &'static str,
    /// The first character's level.
    first: usize,
    record: usize,
    end: usize,
    /// After where the party stands.
    money: usize,
}

const LAYOUTS: [Layout; 2] = [Layout { kind: KIND_5, first: 0xAD8, record: 312, end: 0x1DBC, money: 0xB0 }, Layout { kind: KIND_CLOUDS, first: 0x56C, record: 356, end: 0x1574, money: 0xD4 }];

fn open(d: &[u8]) -> Option<(Vec<u8>, &'static Layout)> {
    let size = size_at(d, 0).filter(|n| (0x4000..MOST).contains(n))?;
    if size_at(d, 4)? != d.len() - 8 || d.get(8) != Some(&0x78) {
        return None;
    }
    let mut raw = vec![0; size];
    flate2::read::ZlibDecoder::new(&d[8..]).read_exact(&mut raw).ok()?;
    let layout = LAYOUTS.iter().find(|l| size_at(&raw, 0x1C) == Some(l.end))?;
    (u32_at(&raw, layout.first - 0x28)? == 1).then_some((raw, layout))
}

fn close(outer: &[u8], raw: &[u8]) -> Vec<u8> {
    let level = if outer.get(9) == Some(&0xDA) { 9 } else { 6 };
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(level));
    z.write_all(raw).and_then(|()| z.flush()).expect("writing to memory");
    let packed = z.get_ref();
    let mut out = vec![0; 8];
    put32(&mut out, 0, raw.len() as u32);
    put32(&mut out, 4, packed.len() as u32);
    out.extend_from_slice(packed);
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 0x400 && size_at(d, 4) == Some(d.len() - 8) && open(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (raw, layout) = open(d).ok_or(problem!(OtherFile, "Not a Xuan-Yuan Sword 5 save"))?;
    let mut b = Builder::new(&raw);
    b.inside(d, close);
    let seconds = le32_or_0(&raw, 0x10);
    b.info(&["Game", tx("Play time")], format!("{}:{:02}", seconds / 3600, seconds / 60 % 60));
    b.ranged(&["Game", "Money"], layout.money, Kind::U32, 0, OPEN);
    for i in 0..(layout.end - layout.first) / layout.record {
        let at = layout.first + i * layout.record;
        if le32_or_0(&raw, at - 0x28) == 0 || !(1..=99).contains(&le32_or_0(&raw, at)) || le32_or_0(&raw, at + 8) == 0 {
            continue;
        }
        let name = format!("Character {}", le32_or_0(&raw, at - 0x28));
        b.ranged(&["Characters", &name, "Level"], at, Kind::U32, 1, 99);
        b.ranged(&["Characters", &name, "HP"], at + 4, Kind::U32, 1, OPEN);
        b.ranged(&["Characters", &name, tx("Max HP")], at + 8, Kind::U32, 1, OPEN);
        if le32_or_0(&raw, at + 0x10) != 0 {
            b.open(&["Characters", &name, "MP"], at + 0x10, Kind::U16);
            b.ranged(&["Characters", &name, tx("Max MP")], at + 0x12, Kind::U16, 1, OPEN);
        }
    }
    Ok(b.finish(layout.kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put16;
    use serde_json::json;

    fn sample(layout: &Layout) -> Vec<u8> {
        let mut raw = vec![0; 0x8000];
        put32(&mut raw, 0x10, 7794);
        put32(&mut raw, 0x1C, layout.end as u32);
        put32(&mut raw, layout.money, 3830);
        for i in 0..4 {
            let at = layout.first + i * layout.record;
            for (k, v) in [(at - 0x28, i as u32 + 1), (at, 42), (at + 4, 1424), (at + 8, 1500)] {
                put32(&mut raw, k, v);
            }
            if i != 2 {
                put16(&mut raw, at + 0x10, 333);
                put16(&mut raw, at + 0x12, 340);
            }
        }
        for (i, b) in raw[0x2000..].iter_mut().enumerate() {
            *b = (i.wrapping_mul(2_654_435_761) >> 13) as u8;
        }
        close(&[], &raw)
    }

    #[test]
    fn both_games_open_and_change() {
        for layout in &LAYOUTS {
            let raw = sample(layout);
            let mut doc = reader::fmt::parse_binary(&raw).unwrap();
            assert_eq!(doc.kind_name, layout.kind);
            assert_eq!(doc.view["Game"], json!({"Play time": "2:09", "Money": 3830}));
            assert_eq!(doc.view["Characters"]["Character 2"], json!({"Level": 42, "HP": 1424, "Max HP": 1500, "MP": 333, "Max MP": 340}));
            assert_eq!(doc.view["Characters"]["Character 3"], json!({"Level": 42, "HP": 1424, "Max HP": 1500}));
            assert_eq!(doc.to_bytes().unwrap(), raw);
            doc.set("/Characters/Character 4/Level", json!(99)).unwrap();
            let again = reader::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(again.view, doc.view);
        }
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample(&LAYOUTS[0]);
        d.push(0);
        assert!(!looks(&d));
        assert!(!looks(&vec![0; 0x1000]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.sav", &sample(&LAYOUTS[0]), 10);
        crate::edit_fuzz::edits_hold("save.sav", &sample(&LAYOUTS[1]), 10);
    }
}
