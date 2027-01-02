//! Neighbours From Hell's `userdata.ngh`: XML in UTF-16 with every byte XORed with 0x2F, the state
//! and the audience rating of every episode.

use super::fields::{Builder, Checksum};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Neighbours From Hell progress";

const KEY: u8 = 0x2F;
const STATES: [(&str, &str); 2] = [("playable", tx("Can be played")), ("perfect", tx("Won, perfect"))];

fn open(d: &[u8]) -> Option<String> {
    if d.len() % 2 != 0 || d.len() > 1 << 20 || !d.starts_with(&[0xFF ^ KEY, 0xFE ^ KEY]) {
        return None;
    }
    let units: Vec<u16> = d[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0] ^ KEY, c[1] ^ KEY])).collect();
    String::from_utf16(&units).ok().filter(|t| t.contains("<userdata>") && t.contains("<level name=\""))
}

fn close(text: &str) -> Vec<u8> {
    [0xFEFF].into_iter().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).map(|b| b ^ KEY).collect()
}

/// Where the value of an attribute of the element called `name` is.
fn value(text: &str, element: &str, name: &str, attr: &str) -> Option<std::ops::Range<usize>> {
    let from = text.find(&format!("<{element} name=\"{name}\""))?;
    let line = &text[from..from + text[from..].find("/>")?];
    let at = from + line.find(&format!(" {attr}=\""))? + attr.len() + 3;
    Some(at..at + text[at..].find('"')?)
}

/// `level_barbecue` as a label.
fn label(id: &str) -> String {
    let t = id.trim_start_matches("level_").replace('_', " ");
    let mut c = t.chars();
    c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
}

fn write(d: &mut Vec<u8>, edits: &[(Arc<str>, String)]) -> Result<(), String> {
    let mut text = open(d).ok_or(problem!(OtherFile, "not a save of Neighbours From Hell"))?;
    for (tag, new) in edits {
        let (level, attr) = tag.split_once('/').ok_or(problem!(Lost, "no such value"))?;
        let at = value(&text, "level", level, attr).ok_or(problem!(Lost, "no such value"))?;
        let new = STATES.iter().find(|s| s.1 == new).map_or(new.as_str(), |s| s.0);
        text.replace_range(at, new);
    }
    *d = close(&text);
    Ok(())
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let text = open(d)?;
    let mut b = Builder::new(d);
    for part in text.split("<level name=\"").skip(1) {
        let id = &part[..part.find('"')?];
        let get = |attr: &str| value(&text, "level", id, attr).map(|r| &text[r]);
        let row = label(id);
        let (state, rating) = (get("state")?, get("quota")?.parse::<i64>().ok()?);
        let mut names: Vec<String> = STATES.iter().map(|s| s.1.to_string()).collect();
        let now = STATES.iter().position(|s| s.0 == state).unwrap_or_else(|| {
            names.push(state.to_string());
            names.len() - 1
        });
        b.option_at(&["Episodes", &row, "State"], names, now, format!("{id}/state"));
        b.count(&["Episodes", &row, "Rating"], rating, 0, 100, format!("{id}/quota"));
    }
    if b.is_empty() || close(&text) != d {
        return None;
    }
    Some(b.finish_with(KIND, Checksum::None, Some(write)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        close(concat!(
            "<?xml version=\"1.0\"?>\r\n\r\n<userdata>\r\n\t<set name=\"set01\" state=\"playable\"/>\r\n",
            "\t<level name=\"tutorial_1\" state=\"perfect\" score=\"1\" quota=\"100\"/>\r\n",
            "\t<level name=\"level_pie\" state=\"playable\" score=\"0\" quota=\"0\"/>\r\n",
            "\t<level name=\"level_art\" state=\"locked\" score=\"0\" quota=\"0\"/>\r\n</userdata>\r\n",
        ))
    }

    #[test]
    fn changes_an_episode() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Episodes"]["Tutorial 1"], json!({"State": "Won, perfect", "Rating": 100}));
        assert_eq!(doc.view["Episodes"]["Art"]["State"], json!("locked"));
        doc.set("/Episodes/Pie/State", json!("Won, perfect")).unwrap();
        doc.set("/Episodes/Pie/Rating", json!(100)).unwrap();
        doc.set("/Episodes/Art/State", json!("Can be played")).unwrap();
        let text = open(&doc.to_bytes().unwrap()).unwrap();
        assert!(text.contains("name=\"level_pie\" state=\"perfect\" score=\"0\" quota=\"100\""));
        assert!(text.contains("name=\"level_art\" state=\"playable\" score=\"0\" quota=\"0\""));
    }

    #[test]
    fn leaves_other_files_alone() {
        assert!(parse(&save()[2..]).is_none());
        assert!(parse(&close("<userdata></userdata>")).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
