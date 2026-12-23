//! Jagged Alliance: Back in Action and Crossfire (`savegameNNNN.dat`): the money, the list of
//! everything paid and earned with the balance after each, then a record for every person. A record
//! holds the name, the health and stamina left, ten attributes and skills, and further on the level
//! and the experience. Tags are four letters, stored backwards.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashSet;

const MONEY: usize = 42;
const LEDGER: usize = 46;
/// The kind of payment that hires a mercenary.
const HIRED: u32 = 4;
const PERSON: &[u8] = b"rahc\x02\0";
const PROGRESS: &[u8] = b"pxec\x01\0";
/// The bytes between the attributes and the level: the person's gear.
const GEAR: usize = 400;
/// A mercenary that only Crossfire has.
const CROSSFIRE: &[u8] = b"rahc\x02\0\x03\0\0\0Flo";
const ATTRIBUTES: [&str; 5] = ["Agility", "Dexterity", "Strength", "Intelligence", "Perception"];
const SKILLS: [&str; 5] = ["Medical", "Explosives", "Marksmanship", "Stealth", "Mechanical"];

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&[1, 1, 5]) && [(21, b"dlrw"), (32, b"cnfw"), (LEDGER, b"tcrt")].iter().all(|(at, tag)| d.get(*at..at + 4) == Some(&tag[..]))
}

/// Everyone the player hired, and the place of the last balance.
fn ledger(d: &[u8]) -> Option<(HashSet<String>, usize)> {
    let mut hired = HashSet::new();
    let mut at = LEDGER + 10;
    let mut balance = MONEY;
    for _ in 0..u32_at(d, LEDGER + 6)? {
        balance = at + 12;
        let len = u32_at(d, at + 16)? as usize;
        let name = d.get(at + 20..(at + 20).checked_add(len.checked_mul(2)?)?)?;
        if u32_at(d, at)? == HIRED && len < 50 {
            let name: Vec<u16> = name.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            hired.insert(String::from_utf16_lossy(&name));
        }
        at += 20 + len * 2;
    }
    Some((hired, balance))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Jagged Alliance: Back in Action save".into());
    }
    let (hired, balance) = ledger(d).ok_or("the list of payments is cut short")?;
    let mut b = Builder::new(d);
    b.ranged(&["Campaign", "Money"], MONEY, Kind::I32, 0, 9_999_999);
    if balance != MONEY && u32_at(d, balance) == u32_at(d, MONEY) {
        b.mirror(&["Campaign", "Money"], balance);
    }
    let mut seen = HashSet::new();
    for start in memchr::memmem::find_iter(d, PERSON).take(5_000) {
        let Some((name, at)) = person(d, start + PERSON.len()) else { continue };
        if seen.contains(name) {
            continue;
        }
        let end = (at + GEAR).min(d.len());
        // Not into the next person's record.
        let end = memchr::memmem::find(&d[at..end], PERSON).map_or(end, |n| at + n);
        let Some(progress) = memchr::memmem::find(&d[at..end], PROGRESS).map(|n| at + n + PROGRESS.len()) else { continue };
        if !u32_at(d, progress).is_some_and(|n| (1..=10).contains(&n)) {
            continue;
        }
        seen.insert(name);
        let group = if hired.contains(name) { "Team" } else { "Everyone else" };
        b.ranged(&[group, name, "Level"], progress, Kind::U32, 1, 10);
        // Level 10, the last, starts at 23,000.
        b.ranged(&[group, name, "Experience"], progress + 4, Kind::U32, 0, 23_000);
        for (i, stat) in ATTRIBUTES.iter().chain(&SKILLS).enumerate() {
            b.ranged(&[group, name, stat], at + 8 + i * 4, Kind::U32, 0, 100);
        }
    }
    if seen.is_empty() {
        return Err("no mercenaries in this save".into());
    }
    let crossfire = memchr::memmem::find(d, CROSSFIRE).is_some();
    Ok(b.finish(if crossfire { "Jagged Alliance: Crossfire save" } else { "Jagged Alliance: Back in Action save" }, Checksum::None))
}

/// The name at `at` when it is a person's own (townspeople and soldiers have names such as
/// `npc_male1` and `Bandit2`), and the place after it, where the health is.
fn person(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let len = u32_at(d, at)? as usize;
    if !(2..30).contains(&len) {
        return None;
    }
    let name = std::str::from_utf8(d.get(at + 4..at + 4 + len)?).ok()?;
    let own = name.starts_with(|c: char| c.is_ascii_uppercase()) && name.chars().all(|c| c.is_alphabetic() || c == '-');
    own.then_some((name, at + 4 + len))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(other: &str) -> Vec<u8> {
        let mut d = vec![0; MONEY];
        d[..3].copy_from_slice(&[1, 1, 5]);
        d[21..25].copy_from_slice(b"dlrw");
        d[32..36].copy_from_slice(b"cnfw");
        let numbers = |d: &mut Vec<u8>, n: &[u32]| d.extend(n.iter().flat_map(|n| n.to_le_bytes()));
        numbers(&mut d, &[700]);
        d.extend(b"tcrt\x01\0");
        numbers(&mut d, &[1, HIRED, 54_000, 0, 700, 5]);
        d.extend("Barry".encode_utf16().flat_map(u16::to_le_bytes));
        for name in ["Barry", other, "Bandit2"] {
            d.extend(PERSON);
            numbers(&mut d, &[name.len() as u32]);
            d.extend(name.as_bytes());
            d.extend([80f32, 72.0].iter().flat_map(|n| n.to_le_bytes()));
            numbers(&mut d, &[72, 78, 80, 85, 90, 20, 78, 50, 36, 44]);
            d.extend([0; 60]);
            d.extend(PROGRESS);
            numbers(&mut d, &[2, 500, 0]);
        }
        d
    }

    #[test]
    fn money_and_stats_change_in_place() {
        let d = save("Raven");
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Team/Barry/Marksmanship").unwrap(), 50);
        assert_eq!(doc.view.pointer("/Everyone else").unwrap().as_object().unwrap().len(), 1);
        doc.set("/Campaign/Money", 701.into()).unwrap();
        doc.set("/Team/Barry/Medical", 100.into()).unwrap();
        assert!(doc.set("/Team/Barry/Medical", 101.into()).is_err());
        let out = doc.to_bytes().unwrap();
        // The money, the last balance and the skill.
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
        assert_eq!(parse(&out).unwrap().view.pointer("/Team/Barry/Medical").unwrap(), 100);
    }

    #[test]
    fn cut_files_do_not_open_wrong() {
        let d = save("Flo");
        for end in 0..120 {
            assert!(parse(&d[..end]).is_err());
        }
        for end in 120..d.len() {
            let _ = parse(&d[..end]);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save("Raven"), 30);
        crate::edit_fuzz::edits_hold("save", &save("Flo"), 30);
    }
}
