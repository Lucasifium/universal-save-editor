//! WRATH: Aeon of Ruin: a DarkPlaces (Quake) save, which is plain text. Every thing in the map is
//! a block of `"name" "value"` lines. The player's block holds health, armour and ammunition.
//! `VARFLD[n]` is a second name for a field at the start of the block, so both are written.

use super::spans::{finish, read, Kind, Span};
use crate::tree::TreeDoc;
use serde_json::{Map, Value};

const KIND: &str = "WRATH: Aeon of Ruin save";
/// Higher than anything the game hands out.
const MOST: i64 = i32::MAX as i64;
/// The label, the field and its second name.
const VALUES: [(&str, &str, &str); 10] = [
    ("Health", "health", "VARFLD[0]"),
    ("Armor", "rarmorvalue", ""),
    ("Dark armor", "darmorvalue", "VARFLD[2]"),
    ("Revolver rounds", "ammo_revolver", ""),
    ("Shotgun shells", "ammo_shotgun", ""),
    ("Spitter fangs", "ammo_spitter", ""),
    ("Retcher cysts", "ammo_retcher", ""),
    ("Cannon slag", "ammo_cannon", ""),
    ("Lances", "ammo_lance", ""),
    ("Crystals", "ammo_crystal", ""),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"5\n") && memchr::memmem::find(d, b"\"ammo_revolver\" \"").is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let player = memchr::memmem::find(d, b"\n\"classname\" \"player\"\n").ok_or(problem!(NoPlayer, "the player was not found"))?;
    let start = memchr::memmem::rfind(&d[..=player], b"\n{\n").ok_or(problem!(NoPlayer, "the player was not found"))? + 2;
    let end = player + memchr::memmem::find(&d[player..], b"\n}").ok_or(problem!(NoPlayer, "the player was not found"))?;
    let place = |field: &str| {
        let key = format!("\n\"{field}\" \"");
        let from = start + memchr::memmem::find(&d[start..end], key.as_bytes())? + key.len();
        Some(from..from + memchr::memchr(b'"', &d[from..end])?)
    };
    let (mut view, mut spans) = (Map::new(), vec![]);
    for (label, field, twin) in VALUES {
        // A field that is not in the file is zero, and there is nothing to change in place.
        let Some(at) = place(field) else { continue };
        let kind = if d[at.clone()].contains(&b'.') { Kind::Real(0.0, MOST as f64) } else { Kind::Number(0, MOST) };
        let twin = (!twin.is_empty()).then(|| place(twin)).flatten().filter(|t| d[t.clone()] == d[at.clone()]);
        let Some(now) = read(&d[at.clone()], kind) else { continue };
        view.insert(label.to_owned(), now);
        spans.push((format!("/Player/{label}"), Span { at: [Some(at), twin].into_iter().flatten().collect(), lengths: vec![], kind }));
    }
    if view.is_empty() {
        return Err(problem!(Missing, "the player has no values").into());
    }
    Ok(finish(d, Value::from(Map::from_iter([("Player".to_owned(), view.into())])), spans, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn edits_the_player_and_the_second_names() {
        let save = b"5\nThe_Hub\n100.0\n{\n\"self\" \"1\"\n}\n{\n\"health\" \"20\"\n\"classname\" \"monster\"\n}\n{\n\"modelindex\" \"3\"\n\"classname\" \"player\"\n\"health\" \"61\"\n\"VARFLD[0]\" \"61\"\n\"ammo_revolver\" \"58\"\n\"rarmorvalue\" \"10.5\"\n}\n{\n\"health\" \"61\"\n}\n";
        assert!(looks(save));
        assert!(!crate::fmt::quake::looks(save));
        let mut t = parse(save).unwrap();
        assert_eq!(t.view, json!({"Player": {"Health": 61, "Armor": 10.5, "Revolver rounds": 58}}));
        assert_eq!(t.to_bytes().unwrap(), save);
        t.set("/Player/Health", json!(100)).unwrap();
        t.set("/Player/Armor", json!(99.0)).unwrap();
        assert!(t.set("/Player/Revolver rounds", json!(5_000_000_000i64)).is_err());
        let text = String::from_utf8(save.to_vec()).unwrap();
        let new = text.replacen("\"health\" \"61\"\n\"VARFLD[0]\" \"61\"", "\"health\" \"100\"\n\"VARFLD[0]\" \"100\"", 1).replace("10.5", "99.0");
        assert_eq!(String::from_utf8(t.to_bytes().unwrap()).unwrap(), new);
    }

    #[test]
    fn a_player_whose_class_comes_first_is_not_mixed_up_with_the_entity_before() {
        let d = b"5\n0\n{\n\"health\" \"20\"\n\"classname\" \"monster\"\n}\n{\n\"classname\" \"player\"\n\"health\" \"61\"\n\"ammo_revolver\" \"5\"\n}\n";
        assert_eq!(parse(d).unwrap().view["Player"]["Health"], 61);
    }
}
