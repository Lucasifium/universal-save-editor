//! Shadowgrounds: Survivor saves (`save_<number>.dhs`): a script in plain text that puts every
//! variable back when it runs. Most variables are lists of four, one for each player; a saved
//! campaign uses the first.

use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Shadowgrounds: Survivor save";

/// The three survivors: the name the script uses, and their weapons with the ammunition for each.
const SURVIVORS: [(&str, &str, &[Weapon]); 3] = [
    ("Marine", "marine", &[("Assault rifle", "rifle", i32::MAX as i64), ("Rocket launcher", "rocketlauncher", i32::MAX as i64), ("Grenades", "grenade", 16)]),
    ("Napalm", "napalm", &[("Shotgun", "shotgun", i32::MAX as i64), ("Flamethrower", "flamethrower", i32::MAX as i64), ("Minigun", "minigun", i32::MAX as i64), ("Grenades", "grenade", 16)]),
    ("Sniper", "sniper", &[("Railgun", "railgun", i32::MAX as i64), ("Laser rifle", "laserrifle", i32::MAX as i64), ("Grenades", "grenade", 16)]),
];
/// The name on screen, the name in the script, and the most ammunition.
type Weapon = (&'static str, &'static str, i64);

const SUPPLIES: [(&str, &str, i64); 3] = [("Medikits", "medikit", 5), ("Weapon parts", "upgradepart", i32::MAX as i64), ("Character parts", "characterpart", i32::MAX as i64)];

/// Where the first player's value of a list stands.
fn first(d: &[u8], name: &str) -> Option<Range<usize>> {
    between(d, 0, &format!("setArrayVariableValues {name},"), b',')
}

fn word(d: &[u8], before: &str, after: u8) -> Option<String> {
    Some(String::from_utf8_lossy(&d[between(d, 0, before, after)?]).into_owned())
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"#!dhs") && first(d, "marine_upgradepart_amount").is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Shadowgrounds: Survivor save").into());
    }
    let mut t = TextValues::new(d);
    for (name, id, weapons) in SURVIVORS {
        for (shown, item, most) in SUPPLIES {
            t.whole(&[name, shown], first(d, &format!("{id}_{item}_amount")), 0, most);
        }
        for (shown, weapon, most) in weapons {
            t.tick(&["Weapons", name, shown, "Owned"], first(d, &format!("{id}_has_{weapon}")));
            t.whole(&["Weapons", name, shown, "Ammo"], first(d, &format!("{id}_{weapon}ammo")), 0, *most);
        }
    }
    if let Some(when) = word(d, "savegameTime \"", b'"') {
        t.show(&["Save", "Saved"], when);
    }
    // time 05:36:04 kills 1281 secrets 5 explevel 7
    let stats = word(d, "savegameStats \"", b'"').unwrap_or_default();
    let mut words = stats.split_whitespace();
    while let (Some(name), Some(value)) = (words.next(), words.next()) {
        match (name, value.parse::<i64>()) {
            ("time", _) => t.show(&["Save", "Time played"], value),
            ("kills", Ok(n)) => t.show(&["Save", "Kills"], n),
            ("secrets", Ok(n)) => t.show(&["Save", "Secrets"], n),
            _ => {}
        }
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &str = "#!dhs -nopp\r\nsavegameTime \"2010/10/16 - 21:43\"\r\nsavegameStats \"time 05:36:04 kills 1281 secrets 5 explevel 7\"\r\n\
        permanentGlobal int[4],marine_has_rifle; setArrayVariableValues marine_has_rifle,0,0,0,0\r\n\
        permanentGlobal int[4],marine_rifleammo; setArrayVariableValues marine_rifleammo,60,1,2,3\r\n\
        permanentGlobal int[4],marine_upgradepart_amount; setArrayVariableValues marine_upgradepart_amount,62,0,0,0\r\n";

    #[test]
    fn only_the_first_player_changes() {
        let mut doc = parse(SAVE.as_bytes()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAVE.as_bytes());
        assert_eq!(doc.view.pointer("/Save/Kills").unwrap(), 1281);
        doc.set("/Marine/Weapon parts", 100.into()).unwrap();
        doc.set("/Weapons/Marine/Assault rifle/Owned", true.into()).unwrap();
        doc.set("/Weapons/Marine/Assault rifle/Ammo", 900.into()).unwrap();
        let want = SAVE.replace(",62,", ",100,").replace("rifle,0,", "rifle,1,").replace(",60,", ",900,");
        assert_eq!(String::from_utf8(doc.to_bytes().unwrap()).unwrap(), want);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE", SAVE.as_bytes(), 30);
    }
}
