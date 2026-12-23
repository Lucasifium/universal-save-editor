//! Star Wars Jedi Knight: Dark Forces II and Mysteries of the Sith saves (`.jks`): the pack Kyle or
//! Mara carries is one message per kind of item, each 28 bytes behind its number and its length,
//! and the head of the file has a copy of all the amounts for the list of saves. Field order from
//! OpenJKDF2.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Jedi Knight save";
pub const MYSTERIES: &str = "Mysteries of the Sith save";

const LEVEL: usize = 132;
const AMOUNTS: usize = 268;
const ITEMS: usize = 200;
const HEAD: usize = 1580;
/// What stands before each item: the number of the message and its length.
const MARK: [u8; 8] = [0x10, 0, 0, 0, 0x1c, 0, 0, 0];
/// The fewest items a pack has; other messages may start with the same bytes.
const FEWEST: usize = 40;

const SUPPLIES: [(&str, usize, i64); 8] = [
    (tx("Shields"), 60, 200),
    (tx("Bacta tanks"), 40, 5),
    (tx("Battery"), 13, 200),
    (tx("Force mana"), 14, 400),
    (tx("Energy cells"), 11, 500),
    (tx("Power cells"), 12, 500),
    (tx("Rail charges"), 15, 30),
    (tx("Jedi rank"), 20, 8),
];
const POWERS: [(&str, usize); 14] = [
    (tx("Force Jump"), 21),
    (tx("Force Speed"), 22),
    (tx("Force Seeing"), 23),
    (tx("Force Pull"), 24),
    (tx("Force Healing"), 25),
    (tx("Force Persuasion"), 26),
    (tx("Force Blinding"), 27),
    (tx("Force Absorb"), 28),
    (tx("Force Protection"), 29),
    (tx("Force Throw"), 30),
    (tx("Force Grip"), 31),
    (tx("Force Lightning"), 32),
    (tx("Force Destruction"), 33),
    (tx("Deadly Sight"), 34),
];
const WEAPONS: [(&str, usize); 7] = [
    ("Bryar pistol", 2),
    (tx("Stormtrooper rifle"), 3),
    (tx("Bowcaster"), 5),
    (tx("Imperial repeater"), 6),
    (tx("Rail detonator"), 7),
    (tx("Concussion rifle"), 9),
    (tx("Lightsaber"), 10),
];
const LATER_WEAPONS: [(&str, usize); 10] = [
    ("Bryar pistol", 122),
    (tx("BlasTech pistol"), 132),
    (tx("Stormtrooper rifle"), 123),
    (tx("Scoped rifle"), 133),
    (tx("Tusken prod"), 135),
    (tx("Imperial repeater"), 126),
    (tx("Rail detonator"), 127),
    (tx("Concussion rifle"), 129),
    (tx("Carbonite gun"), 140),
    (tx("Lightsaber"), 131),
];
/// The most one power goes up to.
const MOST_STARS: i64 = 4;
const MOST_THROWN: i64 = 30;

pub fn looks(d: &[u8]) -> bool {
    d.len() > HEAD && matches!((u32_at(d, 0), d.get(4..8)), (Some(6), Some(b"JK1\0")) | (Some(2006), Some(b"JKM\0")))
}

/// Where the amount of every item stands.
fn pack(d: &[u8], step: usize) -> Option<Vec<Option<usize>>> {
    let item = |at: usize| {
        let whose = d.get(at + 8..at + 10)?;
        let which = u16::from_le_bytes(d.get(at + 10..at + 12)?.try_into().ok()?) as usize;
        (d.get(at..at + 8)? == MARK && which < ITEMS && d.len() >= at + 36).then_some((whose, which))
    };
    let mut from = HEAD;
    while let Some(start) = d.get(from..).and_then(|r| r.windows(8).position(|w| w == MARK)).map(|n| n + from) {
        let (mut all, mut at, mut count, mut last) = (vec![None; ITEMS], start, 0, None);
        while let Some((whose, which)) = item(at) {
            if last.is_some_and(|(w, n)| w != whose || which <= n) {
                break;
            }
            last = Some((whose, which));
            all[which] = Some(at + 12);
            count += 1;
            at += step;
        }
        if count >= FEWEST {
            return Some(all);
        }
        from = start + 1;
    }
    None
}

/// The marks the game puts on an item it holds some of.
fn held(which: usize) -> u32 {
    match which {
        11 | 12 | 14 | 15 | 20 => 1,
        21..=39 => 12,
        _ => 5,
    }
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn real(d: &[u8], at: usize) -> Option<f32> {
    u32_at(d, at).map(f32::from_bits).filter(|n| n.is_finite())
}

/// Marks an item as held where its amount, at `at`, is above zero.
fn mark(d: &mut [u8], at: usize) {
    if real(d, at).is_none_or(|n| n <= 0.0) || d.get(at - 12..at - 4) != Some(&MARK) {
        return;
    }
    let which = u16::from_le_bytes([d[at - 2], d[at - 1]]) as usize;
    if let Some(marks) = u32_at(d, at + 4) {
        let marks = marks | held(which);
        d[at + 4..at + 8].copy_from_slice(&marks.to_le_bytes());
    }
}

fn settle(d: &mut Vec<u8>, written: &[usize]) {
    for at in written.iter().filter(|at| **at > HEAD) {
        mark(d, *at);
    }
}

/// Weapons are either there or not: one of them or none.
fn arm(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, now) in changes {
        let at: usize = tag.parse().map_err(|_| "This weapon has no place in the save")?;
        let which = d.get(at - 2..at).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).ok_or("This weapon has no place in the save")?;
        let count = if now == "true" { 1.0f32 } else { 0.0 };
        d[at..at + 4].copy_from_slice(&count.to_le_bytes());
        d[AMOUNTS + which * 4..AMOUNTS + which * 4 + 4].copy_from_slice(&count.to_le_bytes());
        mark(d, at);
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| "This save has a layout that is not known yet.".into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let later = d.get(4..7)? == b"JKM";
    let all = pack(d, if later { 40 } else { 36 })?;
    let mut b = Builder::new(d);
    let level = d[LEVEL..LEVEL + 128].split(|c| *c == 0).next().unwrap_or_default();
    b.info(&["Save", tx("Level")], String::from_utf8_lossy(level).trim_end_matches(".jkl"));
    let name: Vec<u16> = d[1068..HEAD].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    b.info(&["Save", tx("Name")], String::from_utf16_lossy(&name));
    let mut number = |group: &str, label: &str, which: usize, most: i64| {
        let Some((at, n)) = all[which].and_then(|at| Some((at, real(d, at)?))) else { return };
        if (0.0..=most as f32).contains(&n) {
            b.ranged(&[group, label], at, Kind::F32, 0, most);
            if real(d, AMOUNTS + which * 4) == Some(n) {
                b.mirror(&[group, label], AMOUNTS + which * 4);
            }
        } else {
            b.info(&[group, label], n);
        }
    };
    for (label, which, most) in SUPPLIES {
        number("Supplies", label, which, most);
    }
    let (thermal, sequencer) = if later { (124, 128) } else { (4, 8) };
    number("Supplies", tx("Thermal detonators"), thermal, MOST_THROWN);
    number("Supplies", tx("Sequencer charges"), sequencer, MOST_THROWN);
    for (label, which) in POWERS {
        number("Powers", label, which, MOST_STARS);
    }
    for &(label, which) in if later { &LATER_WEAPONS[..] } else { &WEAPONS[..] } {
        if let Some((at, n)) = all[which].and_then(|at| Some((at, real(d, at)?))) {
            if n == 0.0 || n == 1.0 {
                b.choose_at(&["Weapons", label, "Carried"], n == 1.0, at.to_string());
            }
        }
    }
    (!b.is_empty()).then(|| b.finish_with(if later { MYSTERIES } else { KIND }, Checksum::Touched(settle), Some(arm)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(later: bool) -> Vec<u8> {
        let mut d = vec![0; HEAD];
        d[..4].copy_from_slice(&(if later { 2006u32 } else { 6 }).to_le_bytes());
        d[4..7].copy_from_slice(if later { b"JKM" } else { b"JK1" });
        d[LEVEL..LEVEL + 9].copy_from_slice(b"05cor.jkl");
        for which in 1..150u16 {
            let n: f32 = match which {
                11 => 50.0,
                21 => 2.0,
                _ => 0.0,
            };
            let at = AMOUNTS + which as usize * 4;
            d[at..at + 4].copy_from_slice(&n.to_le_bytes());
            if later {
                d.extend(which.to_le_bytes());
                d.extend([9, 0xfa]);
            }
            d.extend(MARK);
            d.extend([0, 0]);
            d.extend(which.to_le_bytes());
            d.extend(n.to_le_bytes());
            d.extend([0; 20]);
        }
        d
    }

    #[test]
    fn supplies_powers_and_weapons_change_in_both_games() {
        for later in [false, true] {
            let d = made(later);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Save"]["Level"], "05cor");
            assert_eq!(doc.view["Supplies"]["Energy cells"], 50.0);
            doc.set("/Supplies/Bacta tanks", crate::tree::num(5.0)).unwrap();
            doc.set("/Powers/Force Grip", crate::tree::num(4.0)).unwrap();
            doc.set("/Weapons/Lightsaber/Carried", true.into()).unwrap();
            assert!(doc.set("/Powers/Force Jump", crate::tree::num(5.0)).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let again = parse(&out).unwrap();
            assert_eq!(again.view["Supplies"]["Bacta tanks"], 5.0);
            assert_eq!(again.view["Powers"]["Force Grip"], 4.0);
            assert_eq!(again.view["Weapons"]["Lightsaber"]["Carried"], true);
            let all = pack(&out, if later { 40 } else { 36 }).unwrap();
            let saber = if later { 131 } else { 10 };
            for (which, marks) in [(40, 5), (31, 12), (saber, 5)] {
                assert_eq!(u32_at(&out, all[which].unwrap() + 4), Some(marks));
                assert_eq!(real(&out, AMOUNTS + which * 4), real(&out, all[which].unwrap()));
            }
        }
    }

    #[test]
    fn a_save_cut_short_is_refused() {
        let d = made(false);
        assert!(parse(&d[..HEAD + 300]).is_err());
        assert!(!looks(&d[..200]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(false), 30);
    }
}
