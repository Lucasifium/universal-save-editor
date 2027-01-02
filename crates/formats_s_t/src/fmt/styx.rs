//! Styx: Master of Shadows saves. The player is a JSON text inside an Unreal save, and the file
//! holds it several times. The amounts have one digit, so nothing in the file moves.

use super::spans::{read, Kind, Span};
use crate::tree::TreeDoc;
use memchr::memmem::{find, find_iter};
use serde_json::{Map, Value};

pub const KIND: &str = "Styx: Master of Shadows save";
const PLAYER: &[u8] = b"\"ObjectArchetype\":\"StyxGame.Default__StyxPawn_Player\"";
/// The items a game sheet gives as a number the player can use up.
const ITEMS: [(&str, &str); 5] = [("Item_Heal", "Health vials"), ("Item_Amber", "Amber vials"), ("Item_SandBall", "Sand"), ("Item_Acid", "Acid"), ("Item_Knife", "Throwing knives")];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&[6, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF]) && find(d, PLAYER).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let players: Vec<(usize, &[u8])> = find_iter(d, PLAYER)
        .map(|at| {
            let start = memchr::memrchr(0, &d[..at]).map_or(0, |i| i + 1);
            let end = memchr::memchr(0, &d[at..]).map_or(d.len(), |i| at + i);
            (start, &d[start..end])
        })
        .collect();
    if players.is_empty() {
        return Err(problem!(NoPlayer, "no player in this save").into());
    }
    let sheets = players.iter().map(|(_, text)| serde_json::from_slice(text)).collect::<Result<Vec<Value>, _>>().map_err(|e| e.to_string())?;
    // An item can have another number in another copy, so its key is looked up in each.
    let item_key = |json: &Value, sheet: &str| {
        let n = (0..json["NumItems"].as_u64().unwrap_or(0).min(99)).find(|n| json[format!("Item_{n}_Sheet")].as_str().is_some_and(|s| s.ends_with(sheet)))?;
        Some(format!("\"Item_{n}_Quantity\":"))
    };
    let mut keys = vec![("Skill points", vec!["\"SkillPoint\":".to_string(); players.len()])];
    keys.extend(ITEMS.iter().map(|(sheet, label)| (*label, sheets.iter().filter_map(|json| item_key(json, sheet)).collect())));
    let (mut view, mut spans) = (Map::new(), vec![]);
    for (label, key) in keys.into_iter().filter(|(_, key)| key.len() == players.len()) {
        // One digit with a point, a comma or the closing bracket behind it.
        let places: Vec<_> = players
            .iter()
            .zip(key)
            .filter_map(|((start, text), key)| {
                let at = find(text, key.as_bytes())? + key.len();
                (text.get(at)?.is_ascii_digit() && matches!(text.get(at + 1)?, b'.' | b',' | b'}')).then_some(start + at..start + at + 1)
            })
            .collect();
        let kind = Kind::Number(0, 9);
        // Every copy has to say the same, or it is not clear which one counts.
        if places.len() == players.len() && places.iter().all(|p| d[p.clone()] == d[places[0].clone()]) {
            if let Some(v) = read(&d[places[0].clone()], kind) {
                view.insert(label.to_string(), v);
                spans.push((format!("/{label}"), Span { at: places, lengths: vec![], kind }));
            }
        }
    }
    if spans.is_empty() {
        return Err(problem!(Nothing, "nothing in this save can be changed").into());
    }
    Ok(super::spans::finish(d, view.into(), spans, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_with_another_number_in_a_copy_is_found_there() {
        let copy = |a: &str, b: &str| format!("{{\"ObjectArchetype\":\"StyxGame.Default__StyxPawn_Player\",\"NumItems\":2,\"Item_0_Quantity\":3,\"Item_0_Sheet\":\"{a}\",\"Item_1_Quantity\":3,\"Item_1_Sheet\":\"{b}\",\"SkillPoint\":0.0}}\0");
        let d = [&[6, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0][..], copy("Item_Amber", "Item_Knife").as_bytes(), copy("Item_Knife", "Item_Amber").as_bytes()].concat();
        let mut doc = parse(&d).unwrap();
        doc.set("/Amber vials", 8.into()).unwrap();
        let text = String::from_utf8_lossy(&doc.to_bytes().unwrap()).into_owned();
        assert_eq!(text.matches("Quantity\":8,\"Item_0_Sheet\":\"Item_Amber").count(), 1);
        assert_eq!(text.matches("Quantity\":8,\"Item_1_Sheet\":\"Item_Amber").count(), 1);
        assert_eq!(text.matches("Quantity\":8").count(), 2);
    }

    #[test]
    fn changes_every_copy_of_the_player() {
        let player = "{\"Name\":\"P\",\"ObjectArchetype\":\"StyxGame.Default__StyxPawn_Player\",\"NumItems\":2,\"Item_0_Quantity\":13,\"Item_0_Sheet\":\"ItemTuning.Item_Quest\",\"Item_1_Quantity\":3,\"Item_1_Sheet\":\"ItemTuning.Item_Amber\",\"SkillPoint\":0.000000,\"Skill_0_0\":true}";
        let d = [&[6, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0][..], player.as_bytes(), b"\0Rakash\0", player.as_bytes(), b"\0"].concat();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view, serde_json::json!({"Skill points": 0, "Amber vials": 3}));
        doc.set("/Skill points", 9.into()).unwrap();
        doc.set("/Amber vials", 1.into()).unwrap();
        assert!(doc.set("/Skill points", 10.into()).is_err());
        let new = doc.to_bytes().unwrap();
        let text = String::from_utf8_lossy(&new);
        assert_eq!(new.len(), d.len());
        assert_eq!(text.matches("\"SkillPoint\":9.000000").count(), 2);
        assert_eq!(text.matches("\"Item_1_Quantity\":1,").count(), 2);
        assert_eq!(text.matches("\"Item_0_Quantity\":13,").count(), 2);
        for end in 0..d.len() {
            let _ = looks(&d[..end]) && parse(&d[..end]).is_ok();
        }
    }
}
