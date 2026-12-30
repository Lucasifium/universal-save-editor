//! Characters (`.apf`) of Atlantis Underwater Tycoon and Berkley Bass Tournament Tycoon: lines
//! of `[NAME] value`. The second game writes them as UTF-16, which is undone before this.

use crate::tree::{Backend, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

pub const ATLANTIS: &str = "Atlantis Underwater Tycoon character";
pub const BERKLEY: &str = "Berkley Bass Tournament Tycoon character";

const MOST: i64 = i32::MAX as i64;
const LEVELS: [(&str, &str); 5] = [
    ("CHARM_LEVEL", "Charm"),
    ("COMPASSION_LEVEL", "Compassion"),
    ("LEADERSHIP_LEVEL", "Leadership"),
    ("SMARTS_LEVEL", "Smarts"),
    ("STRENGTH_LEVEL", "Strength"),
];

/// The text with a question mark for every byte outside ASCII, so places in it stay the same.
fn text(d: &[u8]) -> Option<String> {
    (d.len() < 1 << 20 && d.starts_with(b"[PLAYER_NAME]")).then_some(())?;
    Some(d.iter().map(|b| if b.is_ascii() { *b as char } else { '?' }).collect())
}

/// What is behind this name up to the end of the line.
fn value(text: &str, name: &str) -> Option<Range<usize>> {
    let start = text.find(&format!("[{name}]"))? + name.len() + 2;
    let line = text[start..].split(['\r', '\n']).next()?;
    let value = line.trim();
    let start = start + line.len() - line.trim_start().len();
    Some(start..start + value.len())
}

fn number(text: &str, name: &str) -> Option<(i64, Range<usize>)> {
    let at = value(text, name)?;
    let n: i64 = text[at.clone()].parse().ok()?;
    (n.to_string() == text[at.clone()]).then_some((n, at))
}

#[derive(Clone, Debug)]
struct Points {
    save: Arc<Vec<u8>>,
    /// Where the number is in the file.
    at: Range<usize>,
    most: i64,
}

impl Backend for Points {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut out = (*self.save).clone();
        if let Some((_, v)) = changes.last() {
            let n = v.as_i64().ok_or("expected a whole number")?;
            out.splice(self.at.clone(), n.to_string().into_bytes());
        }
        Ok(out)
    }

    fn check(&self, _leaf: usize, v: &Value) -> Result<(), String> {
        match v.as_i64() {
            Some(n) if (0..=self.most).contains(&n) => Ok(()),
            _ => Err(format!("must be a whole number between 0 and {}", self.most)),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let text = text(d)?;
    let (points, at) = number(&text, "SKILL_POINTS").filter(|(n, _)| *n >= 0)?;
    let name = value(&text, "PLAYER_NAME").map(|at| text[at].trim_matches(['(', ')']).trim().to_string());
    let mut view = Map::from_iter([("Name".into(), json!(name)), ("Skill points".into(), points.into())]);
    for (key, label) in LEVELS {
        view.extend(number(&text, key).map(|(n, _)| (label.into(), n.into())));
    }
    let kind = if text.contains("[TURNAMENT]") { BERKLEY } else { ATLANTIS };
    let backend = Points { save: Arc::new(d.to_vec()), at, most: MOST.max(points) };
    let editable = HashMap::from([("/Skill points".into(), 0)]);
    Some(TreeDoc::new(view.into(), editable, kind, Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &str = "[PLAYER_NAME] (Ann Ö. Bay)\r\n[CHARACTER_INDEX] 0\r\n[SKILL_POINTS] 8\r\n[CHARM_LEVEL] 2\r\n[END]";

    #[test]
    fn changes_the_points_in_plain_text() {
        let d: Vec<u8> = SAVE.chars().map(|c| c as u8).collect();
        let mut doc = parse(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), &doc.view["Skill points"], &doc.view["Charm"]), (ATLANTIS, &json!(8), &json!(2)));
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Skill points", json!(5_000_000_000i64)).is_err());
        doc.set("/Skill points", json!(250)).unwrap();
        let new: Vec<u8> = SAVE.replace("] 8\r", "] 250\r").chars().map(|c| c as u8).collect();
        assert_eq!(doc.to_bytes().unwrap(), new);
        assert!(parse(b"[PLAYER_NAME] (A)\r\n[END]").is_none());
    }

    #[test]
    fn tells_the_games_apart() {
        let save = SAVE.replace("[END]", "[TURNAMENT]   0\r\n[END]");
        assert_eq!(parse(save.as_bytes()).unwrap().kind_name, BERKLEY);
        // The app undoes the UTF-16 around it and puts it back.
        let wide = |s: &str| [vec![0xFF, 0xFE], s.encode_utf16().flat_map(u16::to_le_bytes).collect()].concat();
        let file = crate::formats::decode(&wide(&save));
        let crate::formats::Content::Tree(mut doc) = file.content else { panic!("not recognised") };
        doc.set("/Skill points", json!(77)).unwrap();
        let new = crate::formats::encode(&file.layers, &crate::formats::Content::Tree(doc)).unwrap();
        assert_eq!(new, wide(&save.replace("] 8\r", "] 77\r")));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE", SAVE.as_bytes(), 30);
    }
}
