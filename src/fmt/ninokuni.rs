//! Ni no Kuni: Wrath of the White Witch Remastered (`savedata00`..., magic `PLANET`). The save is
//! plain data. A text header (title, location, goal, play time) of any length comes first, so
//! everything is counted from the end. There is a table of nine 866-byte character records (name,
//! level, HP, MP and six stats as little-endian 16-bit numbers), then one record of 450 bytes for
//! each familiar, then the money. The file ends with older copies of the same, which stay as they are.
//! The record fields are those of the open-source Switch save editor by turtle-insect (GPL-3.0) and
//! of the PlayStation 3 codes in apollo-patches (GPL-3.0), which also name the familiars.
//!
//! The Switch save (`ninokuni.sav`) is `ATEM`, the title and the text of the load screen, each
//! behind its length, and then the save itself as one zlib stream.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::zlib::{unzlib_up_to, zlib};
use crate::tree::TreeDoc;

pub const KIND: &str = "Ni no Kuni save";

const LEN: std::ops::RangeInclusive<usize> = 460_000..=463_000;
/// From the first character's name to the end of the file.
const TO_END: usize = 363_207;
const PC: Layout = Layout { stride: 866, familiar: 450, head: 22, tag: 0, bond: 0x102, purse: 24 };

pub const KIND_NX: &str = "Ni no Kuni (Switch) save";
const NX_FIRST: usize = 0x17D35;
const NX: Layout = Layout { stride: 850, familiar: 434, head: 18, tag: 2, bond: 0xFA, purse: 16 };
/// Oliver, Drippy, Esther, Rashaad, Swaine, Marcassin (twice), Gascon and Pea.
const COUNT: usize = 9;
const NX_MOST: usize = 0x10_0000;

/// How a version lays out its records.
struct Layout {
    stride: usize,
    familiar: usize,
    /// From the start of a record to the name in it.
    head: usize,
    /// Where the kind of a record is.
    tag: usize,
    /// From a familiar's name to how close it has grown to the party.
    bond: usize,
    /// From the money to the end of its record.
    purse: usize,
}

/// Every record ends with the first half of this, and the next one starts with the second.
const MARK: &[u8] = &[0xFF, 0xFE, 0xFE, 0xFF];
const FAMILIAR: u8 = 0x0D;
const AFTER_MONEY: u8 = 0x80;
const MOST_FAMILIARS: usize = 1000;
const MOST_MONEY: i64 = OPEN;
const MOST_COINS: i64 = OPEN;

/// The kind of familiar behind a number, `hex<TAB>name` on each line.
fn species(id: u32) -> Option<&'static str> {
    static NAMES: std::sync::OnceLock<std::collections::HashMap<u32, &str>> = std::sync::OnceLock::new();
    let read = || {
        let lines = include_str!("ninokuni_familiars.txt").lines().filter_map(|l| l.split_once('\t'));
        lines.filter_map(|(id, name)| Some((u32::from_str_radix(id, 16).ok()?, name))).collect()
    };
    NAMES.get_or_init(read).get(&id).copied()
}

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
    LEN.contains(&d.len()) && d.starts_with(b"PLANET\0\0") && name_at(d, d.len() - TO_END).is_some() || packed(d)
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

/// The numbers a character and a familiar share, counted from the name.
fn stats(b: &mut Builder, path: [&str; 2], at: usize, most: i64) {
    let mut put = |f: &str, off: usize, kind: Kind, hi: i64| {
        b.ranged(&[path[0], path[1], f], at + off, kind, 0, hi);
    };
    put("Experience", 32, Kind::U32, MOST_MONEY);
    for (i, name) in ["Attack", "Defense", "Magic attack", "Magic defense", "Accuracy", "Evasion"].into_iter().enumerate() {
        put(name, 46 + 2 * i, Kind::U16, most);
    }
}

fn characters(b: &mut Builder, first: usize, l: &Layout) {
    for i in 0..COUNT {
        let at = first + i * l.stride;
        let Some(name) = name_at(b.d, at) else { continue };
        let slot = format!("{}. {name}", i + 1);
        let mut put = |f: &str, off: usize, kind: Kind, lo: i64, hi: i64| {
            b.ranged(&["Characters", &slot, f], at + off, kind, lo, hi);
        };
        put("Level", 36, Kind::U8, 1, 99);
        put("HP", 38, Kind::U16, 0, OPEN);
        put("Max HP", 40, Kind::U16, 1, OPEN);
        put("MP", 42, Kind::U16, 0, OPEN);
        put("Max MP", 44, Kind::U16, 1, OPEN);
        stats(b, ["Characters", &slot], at, 9999);
    }
}

/// The familiars, and where their records end.
fn familiars(b: &mut Builder, first: usize, l: &Layout) -> usize {
    let mut at = first - l.head + COUNT * l.stride;
    for i in 1..=MOST_FAMILIARS {
        let d = b.d;
        if d.get(at - MARK.len()..at) != Some(MARK) || d.get(at + l.tag) != Some(&FAMILIAR) || d.len() < at + l.familiar {
            break;
        }
        let name = at + l.head;
        if let Some(kind) = u32_at(d, name - 4).and_then(species) {
            let own = d[name..name + 32].split(|&c| c == 0).next().unwrap_or_default();
            let own = String::from_utf8_lossy(own);
            let slot = if own.is_empty() || own == kind { format!("{i}. {kind}") } else { format!("{i}. {own} ({kind})") }.replace('/', " ");
            b.ranged(&["Familiars", &slot, "Level"], name + 36, Kind::U8, 1, 99);
            b.ranged(&["Familiars", &slot, "Familiarity"], name + l.bond, Kind::U8, 0, 5);
            stats(b, ["Familiars", &slot], name, 999);
        }
        at += l.familiar;
    }
    at
}

fn everything(b: &mut Builder, first: usize, l: &Layout) {
    characters(b, first, l);
    let after = familiars(b, first, l);
    let start = [MARK, &[0; 2][..l.tag], &[AFTER_MONEY]].concat();
    // A damaged save can end before the last character.
    let rest = b.d.get(after..).unwrap_or_default();
    if let Some(at) = memchr::memmem::find(rest, &start).map(|n| after + n - l.purse) {
        b.ranged(&["Save", "Guilders"], at, Kind::U32, 0, MOST_MONEY);
        b.ranged(&["Save", "Casino coins"], at + 4, Kind::U32, 0, MOST_COINS);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Ni no Kuni save").into());
    }
    if let (Some((text, _)), Some(inner)) = (nx_head(d), nx_open(d)) {
        let mut b = Builder::new(&inner);
        b.inside(d, nx_put);
        facts(&mut b, text);
        everything(&mut b, NX_FIRST, &NX);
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
    everything(&mut b, d.len() - TO_END, &PC);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first. Turn Steam Cloud sync off for the game, or the cloud copy may replace an edited save.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: usize = 461_046;
    const FIRST: usize = SIZE - TO_END;
    const STRIDE: usize = PC.stride;
    const NX_STRIDE: usize = NX.stride;
    const NX_COUNT: usize = COUNT;

    /// Two familiars and the money, after the characters.
    fn add_familiars(d: &mut [u8], first: usize, l: &Layout) {
        let mut at = first - l.head + COUNT * l.stride;
        d[at - 4..at].copy_from_slice(MARK);
        for (id, own) in [(0x9DBA_6A2Au32, "Boggly"), (0x290A_CECC, "")] {
            d[at + l.tag] = FAMILIAR;
            let name = at + l.head;
            d[name - 4..name].copy_from_slice(&id.to_le_bytes());
            d[name..name + own.len()].copy_from_slice(own.as_bytes());
            d[name + 36] = 12;
            d[name + 46] = 200;
            d[name + l.bond] = 3;
            at += l.familiar;
            d[at - 4..at].copy_from_slice(MARK);
        }
        d[at + l.tag] = 0x10;
        at += 200;
        d[at..at + 4].copy_from_slice(MARK);
        d[at + 4 + l.tag] = AFTER_MONEY;
        d[at - l.purse..][..8].copy_from_slice(&[0x40, 0xE2, 1, 0, 7, 0, 0, 0]);
    }

    fn made() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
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
        add_familiars(&mut d, FIRST, &PC);
        d
    }

    #[test]
    fn familiars_and_money() {
        let d = made();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Save"]["Guilders"], 123_456);
        assert_eq!(doc.view["Save"]["Casino coins"], 7);
        let all = doc.view["Familiars"].as_object().unwrap();
        assert_eq!(all.keys().collect::<Vec<_>>(), ["1. Boggly (Hoggle-Boggle)", "2. Dynamite"]);
        assert_eq!(all["2. Dynamite"], serde_json::json!({"Level": 12, "Familiarity": 3, "Experience": 0, "Attack": 200, "Defense": 0, "Magic attack": 0, "Magic defense": 0, "Accuracy": 0, "Evasion": 0}));
        doc.set("/Familiars/2. Dynamite/Familiarity", 5.into()).unwrap();
        doc.set("/Save/Guilders", 500.into()).unwrap();
        assert!(doc.set("/Familiars/2. Dynamite/Attack", 1000.into()).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        // The header's text can be longer; everything else is counted from the end.
        let longer = [&d[..0x20], &[b'x'; 5], &d[0x20..]].concat();
        assert_eq!(parse(&longer).unwrap().view["Familiars"], parse(&d).unwrap().view["Familiars"]);
    }

    #[test]
    fn opens_and_edits_in_place() {
        let d = made();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Characters/1. Player/Max HP").unwrap(), 100);
        assert_eq!(doc.view.pointer("/Characters/2. Pet/Accuracy").unwrap(), 11);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Characters/1. Player/Level", serde_json::Value::from(99)).unwrap();
        assert!(doc.set("/Characters/1. Player/Level", serde_json::Value::from(100)).is_err());
        doc.set("/Characters/2. Pet/Max HP", serde_json::Value::from(9999)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(out[FIRST + 36], 99);
        let at = FIRST + STRIDE + 40;
        assert_eq!(u16::from_le_bytes([out[at], out[at + 1]]), 9999);
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
    }

    #[test]
    fn other_files_are_not_taken() {
        assert!(!looks(&vec![0u8; SIZE]));
        assert!(!looks(&made()[..1000]));
    }

    #[test]
    fn a_switch_save_is_unpacked_and_packed_again() {
        let mut inner = vec![0u8; NX_FIRST + NX_STRIDE * NX_COUNT + 100];
        inner[NX_FIRST..][..6].copy_from_slice(b"Player");
        inner[NX_FIRST + 36] = 5;
        inner.resize(NX_FIRST + NX_STRIDE * NX_COUNT + 2000, 0);
        add_familiars(&mut inner, NX_FIRST, &NX);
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
        assert_eq!(doc.view["Save"], serde_json::json!({"Location": "Town", "Play time": "1:02", "Guilders": 123_456, "Casino coins": 7}));
        doc.set("/Characters/1. Player/Level", 50.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(new[..head], d[..head]);
        inner[NX_FIRST + 36] = 50;
        assert_eq!(nx_open(&new).unwrap(), inner);
        assert!(new.ends_with(b"tail"));
        crate::edit_fuzz::edits_hold("ninokuni.sav", &d, 20);
        for n in 0..head + 20 {
            assert!(!looks(&d[..n]));
        }
        for size in [NX_FIRST + 18, NX_FIRST + 100, NX_FIRST + 7700, NX_FIRST + 8000] {
            let short = [&d[..head], &zlib(&inner[..size], 6)].concat();
            let level = parse(&short).unwrap().view["Characters"]["1. Player"]["Level"].as_u64();
            assert_eq!(level, (size > NX_FIRST + 36).then_some(50));
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(), 30);
    }
}
