//! Ni no Kuni: Wrath of the White Witch Remastered (`savedata00`..., 461,046 bytes, magic
//! `PLANET`). The save is plain data. After a text header (title, location, goal, play time)
//! comes a table of 866-byte character records from 0x17E2F (name, level, HP, MP and six stats
//! as little-endian 16-bit numbers). The record fields are those of the open-source Switch save
//! editor by turtle-insect (GPL-3.0); the PC file has its own stride and start.
//!
//! The Switch save (`ninokuni.sav`) is `ATEM`, the title and the text of the load screen, each
//! behind its length, and then the save itself as one zlib stream.

use super::fields::{Builder, Checksum, Kind};
use super::zlib::{unzlib_up_to, zlib};
use crate::tree::TreeDoc;

pub const KIND: &str = "Ni no Kuni save";

const LEN: usize = 461_046;
const FIRST: usize = 97_839;
const STRIDE: usize = 866;
const COUNT: usize = 10;

pub const KIND_NX: &str = "Ni no Kuni (Switch) save";
const NX_FIRST: usize = 0x17D35;
const NX_STRIDE: usize = 850;
/// Oliver, Drippy, Esther, Rashaad, Swaine, Marcassin (twice), Gascon and Pea.
const NX_COUNT: usize = 9;
const NX_MOST: usize = 0x10_0000;

/// A length in front of a text: seven bits in each byte, the lowest first.
fn length(d: &[u8], at: &mut usize) -> Option<usize> {
    let mut n = 0;
    for shift in [0, 7] {
        let b = *d.get(*at)?;
        *at += 1;
        n |= usize::from(b & 0x7F) << shift;
        if b < 0x80 {
            return Some(n);
        }
    }
    None
}

/// The text of a Switch save's load screen, and where its zlib stream starts.
fn nx_head(d: &[u8]) -> Option<(&str, usize)> {
    let mut at = 4;
    d.starts_with(b"ATEM").then_some(())?;
    at += length(d, &mut at)?;
    let size = length(d, &mut at)?;
    let text = std::str::from_utf8(d.get(at..at + size)?).ok()?;
    (d.get(at + size) == Some(&0x78)).then_some((text, at + size))
}

fn nx_open(d: &[u8]) -> Option<Vec<u8>> {
    let inner = unzlib_up_to(&d[nx_head(d)?.1..], NX_MOST)?;
    name_at(&inner, NX_FIRST).is_some().then_some(inner)
}

fn nx_put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    match (nx_head(outer), nx_open(outer)) {
        (Some((_, at)), Some(was)) if was != inner => [&outer[..at], &zlib(inner, 6), &outer[stream_end(outer, at)..]].concat(),
        _ => outer.to_vec(),
    }
}

/// Where the zlib stream that starts at `at` ends; anything after it is kept as it is.
fn stream_end(d: &[u8], at: usize) -> usize {
    use std::io::Read;
    let mut z = flate2::read::ZlibDecoder::new(&d[at..]);
    let _ = std::io::copy(&mut z.by_ref().take(NX_MOST as u64 + 1), &mut std::io::sink());
    (at + z.total_in() as usize).min(d.len())
}

/// Whether this is a Switch save, which is unpacked and packed again here.
pub fn packed(d: &[u8]) -> bool {
    nx_head(d).is_some() && nx_open(d).is_some()
}

fn name_at(d: &[u8], at: usize) -> Option<String> {
    let raw = d.get(at..at + 18)?;
    let end = raw.iter().position(|c| *c == 0)?;
    if end == 0 || !raw[..end].iter().all(|c| c.is_ascii_alphabetic() || *c == b' ' || *c == b'\'' || *c == b'-') || raw[end..].iter().any(|c| *c != 0) {
        return None;
    }
    Some(String::from_utf8_lossy(&raw[..end]).into_owned())
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && d.starts_with(b"PLANET\0\0") && name_at(d, FIRST).is_some() || packed(d)
}

/// Two lines of the load screen's text.
fn facts(b: &mut Builder, text: &str) {
    for name in ["Play time", "Location"] {
        let line = text.lines().find_map(|l| l.split_once(':').filter(|l| l.0.eq_ignore_ascii_case(name)));
        if let Some((_, value)) = line {
            b.info(&["Save", name], value.trim());
        }
    }
}

fn characters(b: &mut Builder, first: usize, stride: usize, count: usize) {
    for i in 0..count {
        let Some(name) = name_at(b.d, first + i * stride) else { continue };
        let at = first + i * stride;
        let slot = format!("Slot {} - {}", i + 1, name);
        let p = |f: &str| -> Vec<String> { vec!["Characters".to_string(), slot.clone(), f.to_string()] };
        let put = |b: &mut Builder, f: &str, off: usize, kind: Kind, lo: i64, hi: i64| {
            let path = p(f);
            let path: Vec<&str> = path.iter().map(|s| s.as_str()).collect();
            b.ranged(&path, at + off, kind, lo, hi);
        };
        put(b, "Level", 36, Kind::U8, 1, 99);
        put(b, "HP", 38, Kind::U16, 0, 9999);
        put(b, "Max HP", 40, Kind::U16, 1, 9999);
        put(b, "MP", 42, Kind::U16, 0, 9999);
        put(b, "Max MP", 44, Kind::U16, 1, 9999);
        put(b, "Physical attack", 46, Kind::U16, 1, 9999);
        put(b, "Physical defense", 48, Kind::U16, 1, 9999);
        put(b, "Trick", 50, Kind::U16, 1, 9999);
        put(b, "Toughness", 52, Kind::U16, 1, 9999);
        put(b, "Speed", 54, Kind::U16, 1, 9999);
        put(b, "Skill", 56, Kind::U16, 1, 9999);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Ni no Kuni save".into());
    }
    if let (Some((text, _)), Some(inner)) = (nx_head(d), nx_open(d)) {
        let mut b = Builder::new(&inner);
        b.inside(d, nx_put);
        facts(&mut b, text);
        characters(&mut b, NX_FIRST, NX_STRIDE, NX_COUNT);
        return Ok(b.finish(KIND_NX, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")));
    }
    let mut b = Builder::new(d);
    if let Some(head) = d.get(0x20..0x20 + 0x666) {
        let text: Vec<&[u8]> = head.split(|c| *c == 0).collect();
        // Title, summary, then the multi-line description with the play time.
        if let Some(t) = text.get(2).and_then(|t| std::str::from_utf8(t).ok()) {
            facts(&mut b, t);
        }
    }
    characters(&mut b, FIRST, STRIDE, COUNT);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first. Turn Steam Cloud sync off for the game, or the cloud copy may replace an edited save.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made() -> Vec<u8> {
        let mut d = vec![0u8; LEN];
        d[..8].copy_from_slice(b"PLANET\0\0");
        d[0x20..0x20 + 30].copy_from_slice(b"Title\0Short\0Play Time: 1:02\n\0\0");
        for (i, n) in ["Player", "Pet"].iter().enumerate() {
            let at = FIRST + i * STRIDE;
            d[at..at + n.len()].copy_from_slice(n.as_bytes());
            d[at + 36] = 5;
            for (k, v) in [100u16, 100, 20, 20, 7, 8, 9, 10, 11, 12].iter().enumerate() {
                d[at + 38 + k * 2..at + 40 + k * 2].copy_from_slice(&v.to_le_bytes());
            }
        }
        d
    }

    #[test]
    fn opens_and_edits_in_place() {
        let d = made();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Characters/Slot 1 - Player/Max HP").unwrap(), 100);
        assert_eq!(doc.view.pointer("/Characters/Slot 2 - Pet/Speed").unwrap(), 11);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Characters/Slot 1 - Player/Level", serde_json::Value::from(99)).unwrap();
        assert!(doc.set("/Characters/Slot 1 - Player/Level", serde_json::Value::from(100)).is_err());
        doc.set("/Characters/Slot 2 - Pet/Max HP", serde_json::Value::from(9999)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(out[FIRST + 36], 99);
        let at = FIRST + STRIDE + 40;
        assert_eq!(u16::from_le_bytes([out[at], out[at + 1]]), 9999);
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
    }

    #[test]
    fn other_files_are_not_taken() {
        assert!(!looks(&vec![0u8; LEN]));
        assert!(!looks(&made()[..1000]));
    }

    #[test]
    fn a_switch_save_is_unpacked_and_packed_again() {
        let mut inner = vec![0u8; NX_FIRST + NX_STRIDE * NX_COUNT + 100];
        inner[NX_FIRST..][..6].copy_from_slice(b"Player");
        inner[NX_FIRST + 36] = 5;
        let text = format!("Location: Town\nPlay Time: 1:02\n{}", "x".repeat(150));
        let mut d = b"ATEM\x05Title".to_vec();
        d.extend([text.len() as u8 & 0x7F | 0x80, (text.len() >> 7) as u8]);
        d.extend(text.as_bytes());
        let head = d.len();
        // Packed at another level than an edited save is.
        d.extend(zlib(&inner, 9));
        d.extend(b"tail");
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Save"], serde_json::json!({"Location": "Town", "Play time": "1:02"}));
        doc.set("/Characters/Slot 1 - Player/Level", 50.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(new[..head], d[..head]);
        inner[NX_FIRST + 36] = 50;
        assert_eq!(nx_open(&new).unwrap(), inner);
        assert!(new.ends_with(b"tail"));
        crate::edit_fuzz::edits_hold("ninokuni.sav", &d, 20);
        for n in 0..head + 20 {
            assert!(!looks(&d[..n]));
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(), 30);
    }
}
