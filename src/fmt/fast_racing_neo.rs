//! FAST Racing NEO (Wii U, `save<n>.bin`): `sSavedata` and JSON, with zeros up to the size the
//! game sets aside.

use super::text_values::{between, TextValues};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "FAST Racing NEO save";
const HEAD: &[u8] = b"sSavedata{\n\"unlockedVehicles\":";
const VEHICLES: i64 = 10;
const LEAGUES: i64 = 3;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD) && d.ends_with(b"\0")
}

/// The text, without the zeros behind it.
fn text(d: &[u8]) -> &[u8] {
    &d[..d.iter().rposition(|b| *b != 0).map_or(0, |n| n + 1)]
}

fn put(file: &[u8], text: &[u8]) -> Vec<u8> {
    let mut out = text.to_vec();
    if out.len() < file.len() {
        out.resize(file.len(), 0);
        return out;
    }
    vec![]
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = text(d);
    let mut t = TextValues::new(raw);
    t.inside(d, put);
    let value = |name: &str| between(raw, 0, &format!("\n\"{name}\":"), b',');
    t.whole(&[tx("Vehicles unlocked")], value("unlockedVehicles"), 1, VEHICLES);
    t.whole(&[tx("Leagues unlocked")], value("unlockedLeague"), 1, LEAGUES);
    t.tick(&[tx("Jukebox")], value("jukeboxUnlocked"));
    t.whole(&[tx("Online points")], value("onlinePoints"), 0, 999_999);
    Ok(t.finish(KIND).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut d = b"sSavedata{\n\"unlockedVehicles\":7,\n\"unlockedLeague\":1,\n\"jukeboxUnlocked\":0,\n\"league\":[],\n\"onlinePoints\":0,\n\"heroMode_oldUnlockedLevelNum\":0\n}\n".to_vec();
        d.resize(256, 0);
        d
    }

    #[test]
    fn the_file_keeps_its_size() {
        let d = save();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view, json!({"Vehicles unlocked": 7, "Leagues unlocked": 1, "Jukebox": false, "Online points": 0}));
        assert!(t.set("/Vehicles unlocked", 11.into()).is_err());
        t.set("/Vehicles unlocked", 10.into()).unwrap();
        t.set("/Jukebox", true.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view, json!({"Vehicles unlocked": 10, "Leagues unlocked": 1, "Jukebox": true, "Online points": 0}));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save0.bin", &save(), 200);
    }
}
