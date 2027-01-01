//! Prodeus saves (`SaveGame_<n>.save`): lines of `name=value`, the player's in
//! `playerLoadout={`, and `variables={` with a line `name;true or false;number;number` for each
//! variable of the campaign.

use super::spans::{finish, read, Kind, Span};
use crate::i18n::tx;
use crate::tree::{child, TreeDoc};
use serde_json::{Map, Value};

pub const KIND: &str = "Prodeus save";
/// What everything in the shop costs together. A save with more ore keeps it.
const SHOP: i64 = 155;
/// Moves from the shop: the name in the loadout, and the line that says it was bought.
const MOVES: [(&str, &str, &str); 3] = [
    (tx("Double jump"), "haveDoubleJump", "shop_upgrade_double_jump"),
    (tx("Dash"), "haveDash", "shop_upgrade_dash"),
    (tx("Bandolier"), "haveBandolier", "shop_upgrade_bandolier"),
];

pub fn looks(d: &[u8]) -> bool {
    let d = d.strip_prefix(b"\xef\xbb\xbf").unwrap_or(d);
    d.starts_with(b"date=") && memchr::memmem::find(&d[..d.len().min(1024)], b"playerLoadout={").is_some() && memchr::memmem::find(d, b"\nvariables={").is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (mut player, mut spans) = (Map::new(), vec![]);
    let (mut at, mut block) = (0, "");
    let (mut have, mut bought) = ([None, None, None], [None, None, None]);
    let mut put = |player: &mut Map<String, Value>, label: &str, places: Vec<std::ops::Range<usize>>, kind: Kind| {
        let Some(v) = places.first().and_then(|r| read(&d[r.clone()], kind)) else { return };
        let kind = match (kind, v.as_i64()) {
            (Kind::Number(lo, hi), Some(n)) => Kind::Number(lo.min(n), hi.max(n)),
            _ => kind,
        };
        player.insert(label.into(), v);
        spans.push((child(&child("", "Player"), label), Span { at: places, lengths: vec![], kind }));
    };
    for line in d.split(|b| *b == b'\n') {
        let start = at;
        at += line.len() + 1;
        let text = std::str::from_utf8(line).map_err(|_| problem!(Encoding, "this save isn't UTF-8 text"))?.trim_end_matches('\r');
        match (block, text) {
            ("", "playerLoadout={") => block = "player",
            ("", "variables={") => block = "variables",
            (_, "}") => block = "",
            ("player", _) => {
                let Some((name, value)) = text.split_once('=') else { continue };
                let place = start + name.len() + 1..start + name.len() + 1 + value.len();
                match name {
                    "health" => put(&mut player, tx("Health"), vec![place], Kind::Number(1, 100)),
                    "armor" => put(&mut player, tx("Armor"), vec![place], Kind::Number(0, 100)),
                    _ => {
                        if let Some(i) = MOVES.iter().position(|m| m.1 == name) {
                            have[i] = Some(place);
                        }
                    }
                }
            }
            ("variables", _) => {
                let mut parts = text.split(';');
                let (Some(name), Some(on), Some(n)) = (parts.next(), parts.next(), parts.next()) else { continue };
                let first = start + name.len() + 1;
                if name == "OreVAR_Total" {
                    let from = first + on.len() + 1;
                    put(&mut player, tx("Ore"), vec![from..from + n.len()], Kind::Number(0, SHOP));
                } else if let Some(i) = MOVES.iter().position(|m| m.2 == name) {
                    bought[i] = Some(first..first + on.len());
                }
            }
            _ => {}
        }
    }
    for ((label, ..), (have, bought)) in MOVES.iter().zip(have.into_iter().zip(bought)) {
        // Both say the same: a move that is there but not bought could be bought again.
        if let Some(places) = have.zip(bought).filter(|(a, b)| d[a.clone()] == d[b.clone()]) {
            put(&mut player, label, vec![places.0, places.1], Kind::Capital);
        }
    }
    if spans.is_empty() {
        return Err(problem!(NoPlayer, "no player in this save").into());
    }
    Ok(finish(d, serde_json::json!({ "Player": player }), spans, KIND).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SAVE: &str = "\u{feff}date=2025-03-06 05:42:40\ndifficulty=3\nplayerLoadout={\nhealth=85\narmor=100\nweapons=Fists;Pistol\nhaveDoubleJump=False\nhaveDash=True\nhaveBandolier=False\n}\nvariables={\nOreVAR_Total;False;22;0\nshop_upgrade_dash;True;0;0\nshop_upgrade_double_jump;False;0;0\n}\nmapCompletion={\n}\n";

    #[test]
    fn a_move_changes_in_both_places() {
        let mut t = parse(SAVE.as_bytes()).unwrap();
        assert!(looks(SAVE.as_bytes()));
        assert_eq!(t.view, json!({"Player": {"Health": 85, "Armor": 100, "Ore": 22, "Double jump": false, "Dash": true}}));
        assert!(t.set("/Player/Ore", 156.into()).is_err());
        t.set("/Player/Ore", 155.into()).unwrap();
        t.set("/Player/Double jump", true.into()).unwrap();
        let want = SAVE.replace("False;22;", "False;155;").replace("haveDoubleJump=False", "haveDoubleJump=True").replace("jump;False", "jump;True");
        assert_eq!(String::from_utf8(t.to_bytes().unwrap()).unwrap(), want);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SaveGame_0.save", SAVE.as_bytes(), 200);
    }
}
