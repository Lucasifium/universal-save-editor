//! Rise of the Argonauts (`ArgoSave_N.sav`): Unreal's own CRC of the whole file, then names and
//! numbers with the high byte first. A list of named values holds the powers of the four gods and
//! the weapons and armour that Jason has: the name, its kind, a number and a decimal number.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

const SWITCH: u8 = 3;
const GODS: [&str; 4] = ["Ares", "Hermes", "Apollo", "Athena"];
const SETS: [&str; 5] = ["Default", "Iolcus", "Mycenae", "Saria", "Kythra"];
const PIECES: [&str; 5] = ["Sword", "Spear", "Mace", "Shield", "Armor"];
const POWER: &[u8] = b"_Purchased\0";
/// The first power in every save.
const FIRST: &[u8] = b"\0\0\0\x1cAres_Armor_Damage_Purchased\0\x03";

fn crc(d: &[u8]) -> u32 {
    let head = [0; 4];
    let bytes = head.iter().chain(d.get(4..).unwrap_or_default());
    !bytes.fold(u32::MAX, |crc, b| {
        (0..8).fold(crc ^ u32::from(*b) << 24, |c, _| if c >> 31 == 1 { c << 1 ^ 0x04C1_1DB7 } else { c << 1 })
    })
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 1000 && memchr::memmem::find(d, FIRST).is_some() && d[..4] == crc(d).to_be_bytes()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Rise of the Argonauts save".into());
    }
    let mut b = Builder::new(d);
    // One power is listed twice; both copies change together.
    let mut seen: Vec<(String, &str)> = vec![];
    for end in memchr::memmem::find_iter(d, POWER).take(200) {
        let Some((name, at)) = switch(d, end, POWER.len()) else { continue };
        let Some((god, power)) = name.split_once('_') else { continue };
        let Some(god) = GODS.iter().find(|g| **g == god) else { continue };
        let power = power.replace('_', " ").replace("argo", "Argo");
        let path = [*god, &power, "Unlocked"];
        if seen.iter().any(|x| x.0 == power && x.1 == *god) {
            b.mirror(&path, at);
        } else {
            b.field(&path, at, Kind::B8);
            seen.push((power, god));
        }
    }
    for set in SETS {
        for piece in PIECES {
            let name = format!("{set}{piece}");
            let key = [&(name.len() as u32 + 1).to_be_bytes()[..], name.as_bytes(), &[0, SWITCH]].concat();
            let Some(start) = memchr::memmem::find(d, &key) else { continue };
            let at = start + key.len() + 3;
            if on_or_off(d, at) {
                b.field(&["Equipment", &format!("{set} {}", piece.to_lowercase()), "Owned"], at, Kind::B8);
            }
        }
    }
    Ok(b.finish("Rise of the Argonauts save", Checksum::Custom(|d| {
        let crc = crc(d).to_be_bytes();
        d[..4].copy_from_slice(&crc);
    })))
}

/// The name that ends at `end` with `tail` more bytes, and the place of its switch.
fn switch(d: &[u8], end: usize, tail: usize) -> Option<(&str, usize)> {
    let start = (4..end).rev().take(60).find(|s| {
        d[s - 4..*s] == ((end + tail - s) as u32).to_be_bytes()
    })?;
    let after = end + tail;
    let at = after + 4;
    (d.get(after) == Some(&SWITCH) && on_or_off(d, at)).then_some(())?;
    Some((std::str::from_utf8(&d[start..end]).ok()?, at))
}

fn on_or_off(d: &[u8], at: usize) -> bool {
    at >= 3 && matches!(d.get(at - 3..=at), Some([0, 0, 0, 0 | 1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Vec<u8> {
        let mut d = vec![0; 1200];
        for (name, on) in [
            ("Ares_Armor_Damage_Purchased", 1u32),
            ("Hermes_Dodge_Attack_Purchased", 0),
            ("Hermes_Dodge_Attack_Purchased", 0),
            ("SariaMace", 0),
        ] {
            d.extend((name.len() as u32 + 1).to_be_bytes());
            d.extend(name.as_bytes());
            d.extend([0, SWITCH]);
            d.extend(on.to_be_bytes());
            d.extend([0; 4]);
        }
        let crc = crc(&d).to_be_bytes();
        d[..4].copy_from_slice(&crc);
        d
    }

    #[test]
    fn powers_and_gear_switch_on() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Ares/Armor Damage/Unlocked").unwrap(), true);
        doc.set("/Hermes/Dodge Attack/Unlocked", true.into()).unwrap();
        doc.set("/Equipment/Saria mace/Owned", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(out[4..].iter().zip(&d[4..]).filter(|(a, b)| a != b).count(), 3);
        assert_eq!(parse(&out).unwrap().view.pointer("/Equipment/Saria mace/Owned").unwrap(), true);
    }

    #[test]
    fn the_crc_is_the_games_own() {
        // CRC-32/BZIP2 of eight zero bytes, worked out bit by bit.
        assert_eq!(crc(&[0; 8]), !(0..64).fold(u32::MAX, |c, _| if c >> 31 == 1 { c << 1 ^ 0x04C1_1DB7 } else { c << 1 }));
        let mut d = save();
        d[50] ^= 1;
        assert!(!looks(&d));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
