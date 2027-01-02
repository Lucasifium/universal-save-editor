//! Constance saves (`ConSaveSlot1_<time>.save`): the word `Xornstance!`, then a zip XORed with
//! that word. `save.json` in it keeps the game's facts as a list of ids and values, a value being
//! a letter for its type and then the value (`I900`). Worked out from public saves.

use super::spans::{finish, read, Kind, Span};
use crate::tree::TreeDoc;
use memchr::memmem::find_iter;
use serde_json::{Map, Value};

pub const KIND: &str = "Constance save";
const WORD: &[u8; 11] = b"Xornstance!";
/// What can be spent, and what is only shown (pieces found and what they turned into).
const ITEMS: [(&str, &str, bool); 7] = [
    ("Currency", "Glimmer", true),
    ("LightStone", "Lightstones", true),
    ("Eraser", "Erasers", true),
    ("HeartPiece", "Heart pieces", false),
    ("PaintPiece", "Paint pieces", false),
    ("Potion", "Potions", false),
    ("Polaroid", "Polaroids", false),
];

fn mask(d: &[u8]) -> Vec<u8> {
    d.iter().zip(WORD.iter().cycle()).map(|(b, k)| b ^ k).collect()
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let zip = mask(d.strip_prefix(WORD)?);
    zip.starts_with(b"PK\x03\x04").then_some(zip)
}

pub fn pack(zip: &[u8]) -> Vec<u8> {
    [&WORD[..], &mask(zip)].concat()
}

/// The number between `key`, which has to stand once, and `end`.
fn number(d: &[u8], key: &str, end: u8, most: i64) -> Option<(Value, Span)> {
    let mut found = find_iter(d, key);
    let (Some(at), None) = (found.next(), found.next()) else { return None };
    let from = at + key.len();
    let n = d[from..].iter().take(20).position(|b| *b == end)?;
    let kind = Kind::Number(0, most);
    Some((read(&d[from..from + n], kind)?, Span { at: vec![from..from + n], lengths: vec![], kind }))
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let (mut view, mut spans) = (Map::new(), vec![]);
    if let Some((v, span)) = number(d, "\"Player\":{\"Health\":", b',', 9_999) {
        view.insert("Health".into(), v);
        spans.push(("/Health".to_string(), span));
    }
    for (id, label, edit) in ITEMS {
        if let Some((v, span)) = number(d, &format!("\"id\":\"ps_item_{id}\",\"value\":\"I"), b'"', 99_999) {
            view.insert(label.into(), v);
            if edit {
                spans.push((format!("/{label}"), span));
            }
        }
    }
    (!spans.is_empty()).then(|| finish(d, view.into(), spans, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn made(health: u32, glimmer: u32) -> Vec<u8> {
        format!("\u{feff}{{\"Version\":1,\"Player\":{{\"Health\":{health},\"PotionFill\":30.0}},\"World\":{{\"Data\":[{{\"id\":\"ps_item_HeartPiece\",\"value\":\"I7\",\"timestamp\":0}},{{\"id\":\"ps_item_Currency\",\"value\":\"I{glimmer}\",\"timestamp\":1}}]}}}}").into_bytes()
    }

    #[test]
    fn glimmer_and_health_change() {
        let mut doc = parse(&made(48, 900)).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), made(48, 900));
        assert_eq!(doc.view, json!({"Health": 48, "Glimmer": 900, "Heart pieces": 7}));
        assert!(!doc.editable.contains_key("/Heart pieces"));
        doc.set("/Glimmer", 12_345.into()).unwrap();
        doc.set("/Health", 60.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), made(60, 12_345));
        crate::edit_fuzz::edits_hold("made", &pack_made(), 30);
    }

    /// A whole file: the JSON and another entry, in a zip under the mask.
    fn pack_made() -> Vec<u8> {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        for (name, text) in [("save.json", made(48, 900)), ("eventlog.bin", vec![1, 2, 3])] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(&text).unwrap();
        }
        pack(&zip.finish().unwrap().into_inner())
    }

    #[test]
    fn the_whole_file_opens() {
        let d = pack_made();
        assert_eq!(pack(&open(&d).unwrap()), d);
        let doc = crate::formats::decode(&d);
        assert!(matches!(&doc.content, crate::formats::Content::Tree(t) if t.kind_name == KIND));
        assert!(open(&d[..12]).is_none() && open(&d[1..]).is_none() && parse(b"{}").is_none());
    }
}
