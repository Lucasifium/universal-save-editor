//! Saves made at the start of a level in Alpha Prime and Shade: Wrath of Angels, which share an
//! engine: a few lines of text, and a checksum made from the numbers in them. Quick saves are
//! another, packed format.

use super::text_values::{between, TextValues};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Alpha Prime save";
pub const SHADE: &str = "Shade: Wrath of Angels save";
const CHECKSUM: &str = "\nChecksum = ";
/// How the two games start their saves.
const START: [&str; 2] = ["DifficultyLevel = \"", "Health = \""];

/// Saves of Alpha Prime from late in the game hold this many seconds of slow motion.
const MOST_SLOW: f64 = 40.0;
const MOST_HEALTH: i64 = 5000;
const MOST_AMMO: i64 = i32::MAX as i64;
/// The slot of the grenades, and how many can be carried.
const GRENADES: (i64, i64) = (8, 9);
/// The sword is improved four times.
const MOST_SWORD: i64 = 4;

/// The value of a line, without its quotation marks.
fn line(d: &[u8], name: &str) -> Option<Range<usize>> {
    let from = if d.starts_with(format!("{name} = ").as_bytes()) { 0 } else { memchr::memmem::find(d, format!("\n{name} = ").as_bytes())? };
    between(d, from, " = ", b'\n').map(|at| bare(d, at))
}

fn bare(d: &[u8], at: Range<usize>) -> Range<usize> {
    let quoted = d[at.clone()].len() > 1 && d[at.start] == b'"' && d[at.end - 1] == b'"';
    if quoted { at.start + 1..at.end - 1 } else { at }
}

/// The places of the numbers in a line, which a space parts.
fn numbers(d: &[u8], at: Range<usize>) -> Vec<Range<usize>> {
    let mut start = at.start;
    let parts = d[at].split(|b| *b == b' ').map(|part| {
        let here = start..start + part.len();
        start = here.end + 1;
        here
    });
    parts.filter(|p| !p.is_empty()).collect()
}

fn list(d: &[u8], name: &str) -> Vec<Range<usize>> {
    line(d, name).map_or(vec![], |at| numbers(d, at))
}

fn number(d: &[u8], at: &Range<usize>) -> Option<f64> {
    std::str::from_utf8(&d[at.clone()]).ok()?.parse().ok()
}

/// Every number, rounded and shifted by the place of its line, taken together.
fn seal(d: &[u8]) -> Option<i32> {
    let (mut sum, mut at, mut place) = (0, 0, 1);
    let end = memchr::memmem::find(d, CHECKSUM.as_bytes())?;
    while at < end && place < 32 {
        let stop = at + memchr::memchr(b'\n', &d[at..])?;
        let value = bare(d, between(&d[..=stop], at, " = ", b'\n')?);
        for n in numbers(d, value) {
            sum ^= (number(d, &n)?.round() as i32) << place;
        }
        (at, place) = (stop + 1, place + 1);
    }
    Some(!sum)
}

fn put(outer: &[u8], new: &[u8]) -> Vec<u8> {
    let mut d = new.to_vec();
    if let (true, Some(at), Some(sum)) = (new != outer, between(new, 0, CHECKSUM, b'\n'), seal(new)) {
        d.splice(at, sum.to_string().into_bytes());
    }
    d
}

pub fn looks(d: &[u8]) -> bool {
    d.len() < 4096 && START.iter().any(|s| d.starts_with(s.as_bytes())) && memchr::memmem::find(d, CHECKSUM.as_bytes()).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let sum = between(d, 0, CHECKSUM, b'\n').and_then(|at| std::str::from_utf8(&d[at]).ok()?.parse::<i32>().ok());
    if sum.is_none() || sum != seal(d) {
        return Err(problem!(Checksum, "This save is damaged: its checksum does not match").into());
    }
    let mut t = TextValues::new(d);
    t.inside(d, put);
    if d.starts_with(START[0].as_bytes()) {
        alpha_prime(&mut t, d);
        return Ok(t.finish(KIND));
    }
    shade(&mut t, d);
    Ok(t.finish(SHADE))
}

fn alpha_prime(t: &mut TextValues, d: &[u8]) {
    t.whole(&["Player", "Health"], line(d, "Health"), 1, MOST_HEALTH);
    t.decimal(&["Player", "Oxygen"], line(d, "Oxygen"), 0.0, 100.0, 4);
    t.decimal(&["Player", tx("Bullet time")], line(d, "BulletTime"), 0.0, MOST_SLOW, 4);
    for ((slot, spare), loaded) in list(d, "Weapons").iter().zip(list(d, "Ammo")).zip(list(d, "AmmoInMagazines")) {
        let Some(slot) = number(d, slot).map(|n| n as i64) else { continue };
        // The first and the last weapon use no ammo.
        if (2..=8).contains(&slot) {
            let row = format!("Slot {slot}");
            t.whole(&["Ammo", &row, "Spare ammo"], Some(spare), 0, if slot == GRENADES.0 { GRENADES.1 } else { MOST_AMMO });
            if let Some(n) = number(d, &loaded) {
                t.show(&["Ammo", &row, "Loaded"], n as i64);
            }
        }
    }
}

fn shade(t: &mut TextValues, d: &[u8]) {
    let most = |name| line(d, name).and_then(|at| number(d, &at)).map_or(0, |n| n as i64);
    t.padded(&["Player", "Health"], line(d, "Health"), 1, most("MaxHealth"), 6);
    t.padded(&["Player", tx("Daemon time")], line(d, "DaemonTime"), 0, most("DaemonTimeMax"), 6);
    t.whole(&["Player", tx("Tears")], line(d, "TearsNum"), 0, MOST_AMMO);
    t.whole(&["Player", tx("Sword level")], line(d, "SwordLevel"), 0, MOST_SWORD);
    // The magazine of the second kind holds eight rounds, that of the third a single bolt.
    for (at, name) in list(d, "Ammo").into_iter().skip(1).zip(["Pistol ammo", tx("Crossbow bolts")]) {
        t.whole(&["Ammo", name], Some(at), 0, MOST_AMMO);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &str = "DifficultyLevel = \"2\"\nCurrentWeapon = \"4\"\nBulletTime = \"16.7\"\nHealth = \"3140\"\nOxygen = \"100\"\n\
                        Flashlight = \"20\"\nWeapons = 1 2 3 4 8 9\nAmmo = 0 3 13 68 9 0\nAmmoInMagazines = 0 10 8 28 1 0\nChecksum = ";

    fn sample() -> Vec<u8> {
        format!("{SAVE}{}\n", seal(SAVE.as_bytes()).unwrap()).into_bytes()
    }

    #[test]
    fn the_checksum_follows_a_change() {
        // 2, 9, 0, 5000, 100, 20 and one weapon without ammo, each shifted by the place of its line.
        assert_eq!(seal(b"DifficultyLevel = \"2\"\nCurrentWeapon = \"9\"\nBulletTime = \"0\"\nHealth = \"5000\"\nOxygen = \"100\"\nFlashlight = \"20\"\nWeapons = 9\nAmmo = 0\nAmmoInMagazines = 0\nChecksum = "), Some(-79265));
        let d = sample();
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (KIND, d.clone()));
        assert!(doc.view["Ammo"].get("Slot 1").is_none());
        doc.set("/Player/Health", 5000.into()).unwrap();
        doc.set("/Ammo/Slot 2/Spare ammo", 999.into()).unwrap();
        assert!(doc.set("/Ammo/Slot 8/Spare ammo", 10.into()).is_err());
        let out = doc.to_bytes().unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        assert!(text.contains("Health = \"5000\"\n") && text.contains("Ammo = 0 999 13 68 9 0\n"));
        assert_eq!(parse(&out).unwrap().view["Ammo"]["Slot 2"]["Spare ammo"], 999);
        assert!(parse(text.replace("5000", "4000").as_bytes()).is_err());
    }

    #[test]
    fn shade_opens_too() {
        let text = "Health = \"4000.000000\"\nMaxHealth = \"6000.000000\"\nDaemonTime = \"200.000000\"\nDaemonTimeMax = \"200.000000\"\n\
                    SwordLevel = \"1\"\nDaemonLevel = \"0\"\nDifficultyLevel = \"2\"\nTearsNum = \"102\"\nAmmo = 0 13 84 0\nChecksum = ";
        let d = format!("{text}{}\n", seal(text.as_bytes()).unwrap()).into_bytes();
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (SHADE, d.clone()));
        doc.set("/Player/Health", 6000.into()).unwrap();
        doc.set("/Ammo/Crossbow bolts", 142.into()).unwrap();
        assert!(doc.set("/Player/Sword level", 5.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(String::from_utf8_lossy(&out).starts_with("Health = \"6000.000000\"\n"));
        assert_eq!(parse(&out).unwrap().view["Ammo"], serde_json::json!({"Pistol ammo": 13, "Crossbow bolts": 142}));
        crate::edit_fuzz::edits_hold("l020004.sav", &d, 20);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("l010003.sav", &sample(), 20);
    }
}
