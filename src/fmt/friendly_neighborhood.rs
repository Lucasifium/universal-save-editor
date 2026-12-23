//! My Friendly Neighborhood: text files of `name,value:` pairs. `intData` holds the numbers of a
//! save, `stringData` what is in the case, `permData` what stays between games.

use super::text_values::TextValues;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "My Friendly Neighborhood save";

const MOST: i64 = i32::MAX as i64;

/// Numbers by the name the game gives them, and where they are shown.
const NUMBERS: &[(&str, &str, &str)] = &[
    ("MyHealth", "Player", "Health"),
    ("EquippedAmmo", "Player", "Loaded ammo"),
    ("EquippedAmmoShotgun", "Player", "Loaded shotgun ammo"),
    ("EquippedGrenade", "Player", "Grenades"),
    ("CheatTapeAmount", "Unlocks", "Cheat tapes"),
];
const TICKS: &[(&str, &str, &str)] = &[
    ("MapGotten", "Maps", "Studio map"),
    ("ExteriorMapGotten", "Maps", "Exterior map"),
    ("BasementMapGotten", "Maps", "Basement map"),
    ("UnlockedMegaWrench", "Unlocks", "Mega wrench"),
    ("UnlockedChipmunkVoices", "Unlocks", "Chipmunk voices"),
    ("UnlockedRecordingMode", "Unlocks", "Recording mode"),
    ("UnlockedSpeedrunMode", "Unlocks", "Speedrun mode"),
];

/// Every pair with the place of its value.
fn pairs(d: &[u8]) -> impl Iterator<Item = (&str, Range<usize>)> {
    let mut at = 0;
    d.split(|&c| c == b':').filter_map(move |p| {
        let from = at;
        at += p.len() + 1;
        let comma = memchr::memchr(b',', p)?;
        Some((std::str::from_utf8(&p[..comma]).ok()?, from + comma + 1..from + p.len()))
    })
}

pub fn looks(d: &[u8]) -> bool {
    if d.starts_with(b"TeleportLocation,") {
        return memchr::memmem::find(&d[..d.len().min(400)], b":inventory,").is_some();
    }
    let has = |name: &[u8]| memchr::memmem::find(&d[..d.len().min(4000)], name).is_some();
    (d.starts_with(b"Difficulty,") && has(b":MyHealth,") && has(b":InventoryID,"))
        || (d.starts_with(b"BestSpeedrunTime,") && has(b":SaveAmount00,"))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut t = TextValues::new(d);
    // -1 stands for something the player never had.
    for (name, at) in pairs(d).filter(|p| d[p.1.clone()] != *b"-1") {
        if let Some((_, group, label)) = NUMBERS.iter().find(|n| n.0 == name) {
            t.whole(&[group, label], Some(at), 0, MOST);
        } else if let Some((_, group, label)) = TICKS.iter().find(|n| n.0 == name) {
            t.tick(&[group, label], Some(at));
        } else if name == "inventory" {
            case(&mut t, d, at);
        }
    }
    Ok(t.finish(KIND).with_note(crate::i18n::tx("Close the game first.")))
}

/// `item|amount|turned|column|row|...!` for everything in the case.
fn case(t: &mut TextValues, d: &[u8], at: Range<usize>) {
    let mut from = at.start;
    let mut n = 0;
    for item in d[at].split(|&c| c == b'!') {
        let start = from;
        from += item.len() + 1;
        let mut parts = item.split(|&c| c == b'|');
        let (Some(id), Some(amount)) = (parts.next(), parts.next()) else { continue };
        let Ok(kind) = std::str::from_utf8(id).unwrap_or("").parse::<i64>() else { continue };
        n += 1;
        let row = n.to_string();
        let place = start + id.len() + 1;
        t.show(&["Items", &row, "Item"], format!("Item {kind}"));
        t.whole(&["Items", &row, "Amount"], Some(place..place + amount.len()), 1, MOST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_maps_and_the_case_change() {
        let d = b"Difficulty,-1:MyHealth,2:MapGotten,1:InventoryID,48:EquippedAmmo,25:EquippedGrenade,-1:";
        assert!(looks(d));
        let mut t = parse(d).unwrap();
        assert_eq!(t.view["Player"]["Loaded ammo"], json!(25));
        assert_eq!(t.to_bytes().unwrap(), d);
        assert!(t.set("/Player/Health", json!(-1)).is_err());
        t.set("/Player/Health", json!(4)).unwrap();
        t.set("/Player/Loaded ammo", json!(100)).unwrap();
        t.set("/Maps/Studio map", json!(false)).unwrap();
        assert_eq!(
            t.to_bytes().unwrap(),
            b"Difficulty,-1:MyHealth,4:MapGotten,0:InventoryID,48:EquippedAmmo,100:EquippedGrenade,-1:"
        );

        let d = b"TeleportLocation,Lobby:inventory,49|1|0|1|0|4||False|0!9|26|0|5|1|10||False|0!:GameTime,29.5:";
        assert!(looks(d));
        let mut t = parse(d).unwrap();
        assert_eq!(t.view["Items"]["2"], json!({"Item": "Item 9", "Amount": 26}));
        t.set("/Items/2/Amount", json!(5)).unwrap();
        assert!(t.to_bytes().unwrap().ends_with(b"!9|5|0|5|1|10||False|0!:GameTime,29.5:"));
    }
}
