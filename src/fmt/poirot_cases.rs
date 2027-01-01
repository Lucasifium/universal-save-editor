//! Agatha Christie - Hercule Poirot: The First Cases, `GameData_v3.bin`: base64 written as UTF-16
//! text, holding the length and a gzip stream of a .NET list of names and values. Nearly every
//! value is "0" or "1", and each of those texts is stored once and pointed at after that. So a
//! flag is changed by pointing it at the other text.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::collections::HashMap;

pub const KIND: &str = "Hercule Poirot: The First Cases save";
const MOST: usize = 64 << 20;
const CLASS: &[u8] = b"BGDataState";
/// The first name in the list.
const FIRST: &[u8] = b"\x14Options_LanguageText";
const TEXT: u8 = 6;
const POINTER: u8 = 9;

pub fn looks(d: &[u8]) -> bool {
    d.len() > 64 && d.len() % 2 == 0 && d[..64].chunks(2).all(|c| c[1] == 0 && (c[0].is_ascii_alphanumeric() || b"+/".contains(&c[0]))) && unpack(d).is_some_and(|o| memchr::memmem::find(&o, CLASS).is_some())
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let text: Vec<u8> = d.chunks_exact(2).map(|c| if c[1] == 0 { c[0] } else { 0 }).collect();
    let packed = STANDARD.decode(text).ok()?;
    super::zlib::ungzip(packed.get(4..)?, super::bytes::size_at(&packed, 0).filter(|n| *n <= MOST)?)
}

fn put_back(_: &[u8], new: &[u8]) -> Vec<u8> {
    let packed = [&(new.len() as u32).to_le_bytes()[..], &super::zlib::gzip(new, 6)].concat();
    STANDARD.encode(packed).bytes().flat_map(|c| [c, 0]).collect()
}

enum Entry<'a> {
    Text(&'a str),
    /// Where the pointer is, and the number of the text it points at.
    Pointer(usize, u32),
}

/// Every text in the list by its number, and the names and values in turn.
fn read(o: &[u8]) -> Option<(HashMap<u32, &str>, Vec<Entry<'_>>)> {
    let mut at = memchr::memmem::find(o, FIRST)?.checked_sub(5)?;
    let (mut texts, mut entries) = (HashMap::new(), vec![]);
    loop {
        let number = super::bytes::u32_at(o, at + 1);
        match *o.get(at)? {
            TEXT => {
                let (mut size, mut shift, mut start) = (0usize, 0, at + 5);
                loop {
                    let c = *o.get(start)?;
                    start += 1;
                    size |= usize::from(c & 0x7F) << shift;
                    shift += 7;
                    if c < 0x80 || shift > 28 {
                        break;
                    }
                }
                at = start.checked_add(size)?;
                let text = std::str::from_utf8(o.get(start..at)?).ok()?;
                texts.insert(number?, text);
                entries.push(Entry::Text(text));
            }
            POINTER => {
                entries.push(Entry::Pointer(at + 1, number?));
                at += 5;
            }
            // The next pair: its own number and that of the class.
            1 => at += 9,
            _ => return Some((texts, entries)),
        }
    }
}

/// Table, start of the name, column.
const FLAGS: [(&str, &str, &str); 9] = [
    ("Clues", "EvidenceUnlocked_", "Found"),
    ("Clues", "EvidenceActioned_", "Used"),
    ("MindMaps", "MindMapUnlocked_", "Unlocked"),
    ("MindMaps", "MindMapComplete_", "Complete"),
    ("Deductions", "LinkMade_", "Made"),
    ("Places", "ItemInspected_", "Inspected"),
    ("Places", "ItemLocked_", "Locked"),
    ("Achievements", "Achievement_ACH_", "Earned"),
    ("Talks", "PersistentBool_", "Done"),
];

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let o = unpack(d).ok_or(problem!(CutOff))?;
    let (texts, entries) = read(&o).ok_or(problem!(Missing, "the list of values was not found in this save"))?;
    let number = |t: &str| texts.iter().filter(|x| *x.1 == t).map(|x| *x.0).min();
    let (no, yes) = number("0").zip(number("1")).ok_or(problem!(Missing, "this save holds no flags"))?;
    let mut b = Builder::new(&o);
    for pair in entries.chunks_exact(2) {
        let name = match pair[0] {
            Entry::Text(t) => t,
            Entry::Pointer(_, n) => texts.get(&n).copied().unwrap_or(""),
        };
        let value = match pair[1] {
            Entry::Text(t) => t,
            Entry::Pointer(_, n) => texts.get(&n).copied().unwrap_or(""),
        };
        if matches!(name, "Act" | "Chapter") {
            b.info(&[name], value);
        }
        let Some((table, rest, column)) = FLAGS.iter().find_map(|f| Some((f.0, name.strip_prefix(f.1)?, f.2))) else { continue };
        match pair[1] {
            Entry::Pointer(at, n) if n == no || n == yes => {
                b.pick(&[table, rest, column], at, Kind::U32, &[("No".into(), no.into()), ("Yes".into(), yes.into())]);
            }
            _ => {}
        }
    }
    b.inside(d, put_back);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut o = b"\0\x01\0\0\0....BGDataState....".to_vec();
        let mut next = 7u32;
        let mut text = |o: &mut Vec<u8>, t: &str| {
            o.push(TEXT);
            o.extend(next.to_le_bytes());
            o.push(t.len() as u8);
            o.extend(t.as_bytes());
            next += 1;
            next - 1
        };
        text(&mut o, "Options_LanguageText");
        text(&mut o, "English");
        let mut known: HashMap<&str, u32> = HashMap::new();
        for (name, value) in [("Act", "1"), ("Chapter", "0"), ("EvidenceUnlocked_ch0_ev_garden", "1"), ("EvidenceUnlocked_ch0_ev_key", "0"), ("EvidenceActioned_ch0_ev_garden", "0"), ("MindMapUnlocked_ch0_mindmap", "1"), ("LinkMade_ch0_ded_1", "0")] {
            o.extend([1, 0xF4, 0xFF, 0xFF, 0xFF, 0xFA, 0xFF, 0xFF, 0xFF]);
            text(&mut o, name);
            match known.get(value) {
                Some(n) => {
                    o.push(POINTER);
                    o.extend(n.to_le_bytes());
                }
                None => {
                    known.insert(value, text(&mut o, value));
                }
            }
        }
        o.push(11);
        put_back(&[], &o)
    }

    #[test]
    fn flags_change() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Clues"]["ch0_ev_garden"], serde_json::json!({"Found": "Yes", "Used": "No"}));
        doc.set("/Clues/ch0_ev_key/Found", "Yes".into()).unwrap();
        doc.set("/Deductions/ch0_ded_1/Made", "Yes".into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
