//! Warrior Kings saves (`*.sav`): the whole level as indented text. Each player has a block of its
//! own, and what the player owns are its `ITEM "food" 600. ` lines, eight spaces in.

use super::spans::{finish, read, Kind, Span};
use crate::tree::TreeDoc;
use serde_json::{Map, Value};

pub const KIND: &str = "Warrior Kings save";

const MOST: i64 = i32::MAX as i64;
const STOCK: [(&str, &str); 3] = [("food", "Food"), ("wood", "Wood"), ("gold", "Gold")];
const COUNTS: [(&str, &str); 2] = [("population count", "Population"), ("number of enemies killed", "Enemies killed")];

/// `1027 "Human Player" ` as the number and the name.
fn player(text: &str) -> Option<(&str, &str)> {
    let (id, name) = text.trim_end().split_once(' ')?;
    Some((id, name.strip_prefix('"')?.strip_suffix('"')?))
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() > 64 << 20 || !d.starts_with(b"FORMAT SCENARIO") {
        return None;
    }
    // Names can hold letters from an old code page, so the text is read line by line.
    let mut human = None;
    let mut inside: Option<Map<String, Value>> = None;
    let mut players = vec![];
    let mut spans = vec![];
    let mut at = 0;
    for line in d.split_inclusive(|b| *b == b'\n') {
        at += line.len();
        // Letters from an old code page each become one other letter. Only names can hold them.
        let text = &*String::from_utf8_lossy(line);
        if let Some(ids) = text.strip_prefix("NUM_HUMAN_PLAYERS 1 ") {
            human = Some(ids.trim_end().to_string());
        } else if let Some((id, name)) = text.strip_prefix("    PLAYER ").and_then(player) {
            if inside.is_some() {
                return None;
            }
            let mut row = Map::from_iter([("Player".to_string(), Value::from(name))]);
            row.insert("You".into(), (human.as_deref() == Some(id)).into());
            inside = Some(row);
        } else if text.starts_with("    END_PLAYER ") {
            players.push(Value::Object(inside.take()?));
        } else if let (Some(row), Some(rest)) = (&mut inside, text.strip_prefix("        ITEM \"")) {
            let Some((name, value)) = rest.split_once("\" ") else { continue };
            if !value.is_ascii() {
                continue;
            }
            // Counted from the end, as the text can be longer than its bytes.
            let from = at - value.len();
            let span = from..from + value.trim_end().len();
            let stock = STOCK.iter().find(|s| s.0 == name);
            let Some((_, label)) = stock.or_else(|| COUNTS.iter().find(|s| s.0 == name)) else { continue };
            let kind = Kind::Dotted(0, MOST);
            let Some(v) = read(&d[span.clone()], kind) else { continue };
            // A name given twice would leave it open which one counts.
            if row.insert(label.to_string(), v).is_some() {
                return None;
            }
            if stock.is_some() {
                spans.push((format!("/Players/{}/{label}", players.len()), Span { at: vec![span], lengths: vec![], kind }));
            }
        }
    }
    if inside.is_some() || players.is_empty() {
        return None;
    }
    Some(finish(d, Map::from_iter([("Players".to_string(), Value::Array(players))]).into(), spans, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SAVE: &str = "FORMAT SCENARIO \r\nNUM_HUMAN_PLAYERS 1 1027 \r\nLEVEL 1050 \"Standard\" \r\n    PLAYER 1026 \"Neutral Player\" \r\n        ITEM \"wood\" 5. \r\n    END_PLAYER 1026 \r\n    PLAYER 1027 \"Human Player\" \r\n        CHARACTER 9 \"Peasant\" \r\n            ITEM \"food\" 10. \r\n        END_CHARACTER 9 \r\n        ITEM \"population count\" 43. \r\n        ITEM \"food\" 1970.39941406 \r\n        ITEM \"gold\" 0. \r\n    END_PLAYER 1027 \r\nEND_LEVEL 1050 \r\n";

    #[test]
    fn changes_what_a_player_owns() {
        let mut doc = parse(SAVE.as_bytes()).unwrap();
        assert_eq!(doc.view["Players"][1], json!({"Player": "Human Player", "You": true, "Population": 43, "Food": 1970, "Gold": 0}));
        assert_eq!(doc.view["Players"][0]["You"], json!(false));
        assert_eq!(doc.to_bytes().unwrap(), SAVE.as_bytes());
        doc.set("/Players/1/Food", json!(5000)).unwrap();
        doc.set("/Players/1/Gold", json!(700)).unwrap();
        assert!(doc.set("/Players/1/Gold", json!(-1)).is_err());
        let new = SAVE.replace("1970.39941406", "5000.").replace("\"gold\" 0.", "\"gold\" 700.");
        assert_eq!(doc.to_bytes().unwrap(), new.as_bytes());
    }

    #[test]
    fn leaves_other_files_alone() {
        assert!(parse(b"FORMAT SCENARIO \r\n").is_none());
        assert!(parse(&SAVE.as_bytes()[..SAVE.len() - 60]).is_none());
        assert!(parse(SAVE.replace("\"gold\"", "\"food\"").as_bytes()).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE", SAVE.as_bytes(), 30);
    }
}
