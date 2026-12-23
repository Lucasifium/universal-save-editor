//! SiN saves: the `<map>.sav` file in a save's folder holds everything in the level, Blade and the
//! things carried included. It is a run of typed values: a type and a length, both 32-bit, then
//! the data. An object writes the length of what follows its class name and its numbers.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "SiN save";
const TITLE: &[u8] = b"Sin Archive Version 2";

const INTEGER: u32 = 2;
const FLOAT: u32 = 8;
const TEXT: u32 = 11;
const OBJECT: u32 = 13;
const POINTER: u32 = 14;
/// A pointer the game clears when the thing it leads to is gone.
const SAFE_POINTER: u32 = 15;
/// Stands alone, with no length and no data.
const EVENT: u32 = 16;
const ENTITY: u32 = 18;

/// Where an item keeps its owner, and the most of it and how many there are, counted from its last
/// value: versions of the game differ in how many values come before.
const OWNER: usize = 11;
const MOST: usize = 4;
const AMOUNT: usize = 3;

const AMMO: [(&str, &str); 9] = [
    ("Bullet10mm", tx("10mm bullets")),
    ("ShotgunClip", tx("Shotgun shells")),
    ("Bullet50mm", tx("50mm bullets")),
    ("BulletPulse", tx("Pulse ammo")),
    ("BulletSniper", tx("Sniper bullets")),
    ("Rockets", "Rockets"),
    ("FlameFuel", tx("Flame fuel")),
    ("SpiderMines", tx("Spider mines")),
    ("ConcussionBattery", tx("Concussion batteries")),
];
const ARMOR: [(&str, &str); 3] = [("RiotHelmet", tx("Helmet")), ("FlakJacket", tx("Jacket")), ("FlakPants", tx("Leg armor"))];

type Token = (u32, Range<usize>);

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// The values from `at` up to `end`. An object is one value with everything in it.
fn tokens(d: &[u8], mut at: usize, end: usize) -> Option<Vec<Token>> {
    let mut all = Vec::new();
    while at < end {
        let kind = u32_at(d, at)?;
        if kind == EVENT {
            at += 4;
            continue;
        }
        // The class name comes first, then one number, or two for the things in the level.
        let numbers = match kind {
            OBJECT => 20,
            ENTITY => 32,
            _ => 0,
        };
        let name = if numbers > 0 { u32_at(d, at + 12)? as usize } else { 0 };
        let stop = (at + 8 + numbers).checked_add(name)?.checked_add(u32_at(d, at + 4)? as usize)?;
        if stop > end {
            return None;
        }
        all.push((kind, at + 8..stop));
        at = stop;
    }
    Some(all)
}

struct Thing<'a> {
    class: &'a [u8],
    parts: Vec<Token>,
}

fn things(d: &[u8]) -> Option<Vec<Thing<'_>>> {
    let mut all = Vec::new();
    for (_, at) in tokens(d, 0, d.len())?.into_iter().filter(|t| t.0 == ENTITY) {
        let parts = tokens(d, at.start, at.end)?;
        all.push(Thing { class: d.get(parts.first()?.1.clone())?, parts });
    }
    Some(all)
}

/// The value at place `n` if it is of this kind.
fn part(thing: &Thing, n: usize, kind: u32) -> Option<usize> {
    thing.parts.get(n).filter(|p| p.0 == kind && p.1.len() == 4).map(|p| p.1.start)
}

/// The value at place `n` from the end if it is of this kind.
fn last_part(thing: &Thing, n: usize, kind: u32) -> Option<usize> {
    part(thing, thing.parts.len().checked_sub(n)?, kind)
}

fn owner(d: &[u8], thing: &Thing) -> Option<u32> {
    u32_at(d, last_part(thing, OWNER, POINTER).or_else(|| last_part(thing, OWNER, SAFE_POINTER))?)
}

/// Health and the most of it: two decimals after three texts in a row.
fn health(player: &Thing) -> Option<usize> {
    let kinds: Vec<u32> = player.parts.iter().map(|p| p.0).collect();
    let n = kinds.windows(5).skip(80).position(|w| w == [TEXT, TEXT, TEXT, FLOAT, FLOAT])? + 83;
    part(player, n, FLOAT)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&[3, 0, 0, 0, 4, 0, 0, 0]) && d.get(8..12) == Some(b"SIN\0") && d.get(32..32 + TITLE.len()) == Some(TITLE)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "This SiN save is laid out in a way this editor does not know. Open the .sav file named after the level.";
    let things = things(d).ok_or(bad)?;
    let mut players = things.iter().filter(|t| t.class == b"Player");
    let (Some(player), None) = (players.next(), players.next()) else { return Err(bad.into()) };
    let at = health(player).ok_or(bad)?;
    let me = part(player, 2, INTEGER).and_then(|p| u32_at(d, p)).ok_or(bad)?;
    let float = |at: usize| u32_at(d, at).map_or(0.0, f32::from_bits);

    let mut b = Builder::new(d);
    let most = float(at + 12).max(float(at)).clamp(1.0, 999.0);
    b.ranged(&["Player", "Health"], at, Kind::F32, 1, most.ceil() as i64);
    let carried: Vec<&Thing> = things.iter().filter(|t| owner(d, t) == Some(me)).collect();
    for (group, names) in [("Armor", &ARMOR[..]), ("Ammo", &AMMO[..])] {
        for (class, name) in names {
            let mut same = carried.iter().filter(|t| t.class == class.as_bytes());
            let (Some(item), None) = (same.next(), same.next()) else { continue };
            let (Some(most), Some(amount)) = (last_part(item, MOST, INTEGER), last_part(item, AMOUNT, INTEGER)) else { continue };
            let most = u32_at(d, most).unwrap_or(0).min(9999);
            if u32_at(d, amount).is_some_and(|n| n <= most) {
                b.ranged(&[group, name], amount, Kind::U32, 0, most.into());
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        [&TEXT.to_le_bytes()[..], &(s.len() as u32).to_le_bytes(), s.as_bytes()].concat()
    }

    fn number(kind: u32, v: u32) -> Vec<u8> {
        [kind, 4, v].into_iter().flat_map(u32::to_le_bytes).collect()
    }

    fn entity(class: &str, index: u32, rest: &[Vec<u8>]) -> Vec<u8> {
        let rest = rest.concat();
        [&ENTITY.to_le_bytes()[..], &(rest.len() as u32).to_le_bytes(), &text(class), &number(2, 1), &number(2, index), &rest].concat()
    }

    /// The first items are laid out as in one version of the game, the others as in another.
    fn item(class: &str, index: u32, owner: u32, most: u32, amount: u32) -> Vec<u8> {
        let (before, pointer) = if index < 10 { (123, SAFE_POINTER) } else { (130, POINTER) };
        let mut rest = vec![number(INTEGER, 0); before];
        rest.push(number(pointer, owner));
        rest.extend(vec![number(INTEGER, 0); 6]);
        rest.extend([number(INTEGER, most), number(INTEGER, amount), number(10, 0), text("")]);
        entity(class, index, &rest)
    }

    fn sample() -> Vec<u8> {
        let mut player = vec![number(INTEGER, 0); 96];
        player.extend([text(""), text(""), text(""), number(FLOAT, 45f32.to_bits()), number(FLOAT, 100f32.to_bits())]);
        [
            number(3, u32::from_le_bytes(*b"SIN\0")),
            number(3, 2),
            text("Sin Archive Version 2"),
            EVENT.to_le_bytes().to_vec(),
            entity("Player", 7, &player),
            item("Rockets", 8, 7, 100, 5),
            // Lies in the level and belongs to nobody.
            item("ShotgunClip", 9, (-654_321i32) as u32, 50, 10),
            item("FlakJacket", 10, 7, 100, 60),
        ]
        .concat()
    }

    #[test]
    fn only_what_the_player_carries_is_shown() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Ammo"], serde_json::json!({ "Rockets": 5 }));
        doc.set("/Ammo/Rockets", 100.into()).unwrap();
        doc.set("/Armor/Jacket", 100.into()).unwrap();
        doc.set("/Player/Health", 100.0.into()).unwrap();
        let again = crate::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&again.view["Ammo"]["Rockets"], &again.view["Armor"]["Jacket"], again.view["Player"]["Health"].as_f64()), (&100.into(), &100.into(), Some(100.0)));
        assert!(parse(&d[..d.len() - 3]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("undergrd.sav", &sample(), 20);
    }
}
