//! Mafia: The City of Lost Heaven saves, `mafia000.010` and the like. After 24 plain bytes the
//! file is scrambled in runs: each 32-bit number is mixed with a key that grows by a step, and
//! the step grows by the number itself. The one to three bytes left at the end of a run are plain.
//!
//! The runs are the header, two blocks whose sizes the header gives, and then everyone and
//! everything in the level: 140 bytes with a name, a model, a kind and a size, then that many bytes.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Mafia: The City of Lost Heaven save";
const PLAIN: usize = 24;
const KEY: u32 = 0x2310_1976;
const STEP: u32 = 0x1007_2002;
/// The header without the part whose size it gives at `MORE`.
const HEADER: usize = 0x158;
const MORE: usize = 0x70;
const BLOCKS: usize = 0x140;
const LABEL: usize = 140;
/// In the header: the player's health as a whole percent of the most of it.
const PERCENT: usize = 0x40;
/// The kind of the one character that is played.
const PLAYER: u32 = 2;

/// In the player's record: health, the most of it, and the length without what is only there
/// when he sits in a car.
const HEALTH: usize = 0xF6;
const MOST_HEALTH: usize = 0x136;
const ON_FOOT: usize = 641;
/// Places of 16 bytes: 1 is what he holds, 3 to 7 the coat, 8 the big gun.
const HELD: usize = 0x18F;
const CARRIED: Range<usize> = 3..9;

const REVOLVER: &str = "Revolver";
const RIFLE: &str = "Rifle";
const WEAPONS: [(u32, &str, u32); 10] = [
    (6, REVOLVER, 100),
    (7, REVOLVER, 100),
    (8, REVOLVER, 100),
    (9, tx("Colt 1911"), 100),
    (10, tx("Thompson 1928"), 200),
    (11, "Shotgun", 100),
    (12, tx("Sawed-off shotgun"), 100),
    (13, RIFLE, 100),
    (14, RIFLE, 100),
    (15, "Grenades", 100),
];

struct Scrambler {
    key: u32,
    step: u32,
}

impl Scrambler {
    fn new() -> Self {
        Self { key: KEY, step: STEP }
    }

    /// Works one run in place, from the file to plain bytes or back.
    fn run(&mut self, d: &mut [u8], to_plain: bool) {
        for word in d.chunks_exact_mut(4) {
            let old = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
            let new = old ^ self.key;
            self.step = self.step.wrapping_add(if to_plain { new } else { old });
            self.key = self.key.wrapping_add(self.step);
            word.copy_from_slice(&new.to_le_bytes());
        }
    }
}

/// Goes through every run, and gives the changed bytes with the player's record. Where a run ends
/// is read from the plain bytes, which are there before or after the change.
fn work(d: &[u8], to_plain: bool) -> Option<(Vec<u8>, Vec<Range<usize>>)> {
    let mut out = d.to_vec();
    let mut s = Scrambler::new();
    let mut at = PLAIN;
    let mut run = |out: &mut Vec<u8>, size: usize| -> Option<Range<usize>> {
        let r = at..at.checked_add(size)?;
        s.run(out.get_mut(r.clone())?, to_plain);
        at = r.end;
        Some(r)
    };
    // Cutting a run at a multiple of four changes nothing, so the header can be read in two parts.
    run(&mut out, HEADER - PLAIN)?;
    let plain = |out: &[u8], at: usize| u32_at(if to_plain { out } else { d }, at).map(|n| n as usize);
    let (more, first, second) = (plain(&out, MORE)?, plain(&out, BLOCKS)?, plain(&out, BLOCKS + 4)?);
    run(&mut out, more)?;
    run(&mut out, first)?;
    let mut end = run(&mut out, second)?.end;
    let mut players = Vec::new();
    while end < d.len() {
        let label = run(&mut out, LABEL)?;
        let (kind, size) = (plain(&out, label.end - 12)?, plain(&out, label.end - 8)?);
        let body = run(&mut out, size)?;
        end = body.end;
        if kind == PLAYER as usize {
            players.push(body);
        }
    }
    Some((out, players))
}

/// The player's health and the header's percent for it, from plain bytes.
fn health(open: &[u8], him: &Range<usize>) -> Option<(f32, u32)> {
    let float = |at| u32_at(open, him.start + at).map(f32::from_bits);
    let (now, most) = (float(HEALTH)?, float(MOST_HEALTH)?);
    Some((now, (f64::from(now) * 100.0 / f64::from(most)) as u32))
}

/// Scrambles the edited bytes again. A new health is written to the header's percent too, if that
/// matched the health when the file was opened.
fn put(d: &[u8], open: &[u8]) -> Vec<u8> {
    let mut new = open.to_vec();
    if let Some((was, players)) = work(d, true) {
        if let [him] = &players[..] {
            if let (Some((before, percent)), Some((after, now))) = (health(&was, him), health(open, him)) {
                if before != after && u32_at(&was, PERCENT) == Some(percent) {
                    new[PERCENT..PERCENT + 4].copy_from_slice(&now.to_le_bytes());
                }
            }
        }
    }
    work(&new, false).map_or(new, |(d, _)| d)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > HEADER && d.starts_with(b"GvaS") && u32_at(d, PLAIN) == Some(u32::from_le_bytes(*b"SavG") ^ KEY)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "This Mafia save is laid out in a way this editor does not know.";
    let (open, players) = work(d, true).ok_or(bad)?;
    let him = match &players[..] {
        [one] => one.clone(),
        [] => return Err(problem!(Missing, "This save is from the start of a mission and holds no health or ammo yet. Open one from later in the mission").into()),
        _ => return Err(bad.into()),
    };
    let float = |at| u32_at(&open, him.start + at).map(f32::from_bits).filter(|v| (1.0..=9999.0).contains(v));
    let (Some(now), Some(most), Some(in_car)) = (float(HEALTH), float(MOST_HEALTH), him.len().checked_sub(ON_FOOT)) else { return Err(bad.into()) };
    if now > most {
        return Err(bad.into());
    }
    let mut b = Builder::new(&open);
    b.inside(d, put);
    b.ranged(&["Player", "Health"], him.start + HEALTH, Kind::F32, 1, most as i64);
    let mut seen: Vec<&str> = Vec::new();
    for place in std::iter::once(1).chain(CARRIED) {
        let at = him.start + HELD + in_car + place * 16;
        let (Some(id), Some(loaded), Some(spare)) = (u32_at(&open, at), u32_at(&open, at + 4), u32_at(&open, at + 8)) else { break };
        let Some((_, name, most)) = WEAPONS.iter().find(|w| w.0 == id) else { continue };
        if loaded > 100 || spare > *most {
            continue;
        }
        seen.push(name);
        let label = match seen.iter().filter(|n| *n == name).count() {
            1 => name.to_string(),
            n => format!("{name} {n}"),
        };
        b.info(&["Weapons", &label, "Loaded"], loaded);
        b.ranged(&["Weapons", &label, "Spare ammo"], at + 8, Kind::U32, 0, (*most).into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(name: &str, kind: u32, body: &[u8]) -> Vec<u8> {
        let mut d = vec![0; LABEL];
        d[..name.len()].copy_from_slice(name.as_bytes());
        d[128..132].copy_from_slice(&kind.to_le_bytes());
        d[132..136].copy_from_slice(&(body.len() as u32).to_le_bytes());
        d[136..].fill(255);
        d.extend(body);
        d
    }

    /// The plain bytes of a save with the man in it, sitting in a car or not.
    fn open(in_car: usize, player: bool) -> Vec<u8> {
        let mut d = vec![0; HEADER + 75 + 12 + 8];
        d[..4].copy_from_slice(b"GvaS");
        d[PLAIN..PLAIN + 4].copy_from_slice(b"SavG");
        for (at, v) in [(0x40, 44), (MORE, 75), (BLOCKS, 12), (BLOCKS + 4, 8)] {
            d[at..at + 4].copy_from_slice(&u32::to_le_bytes(v));
        }
        d.extend(thing("salina", 8, &[7; 93]));
        if player {
            let mut him = vec![0; ON_FOOT + in_car];
            him[HEALTH..HEALTH + 4].copy_from_slice(&155.25f32.to_le_bytes());
            him[MOST_HEALTH..MOST_HEALTH + 4].copy_from_slice(&350f32.to_le_bytes());
            for (place, id, loaded, spare) in [(1, 10u32, 37u32, 46u32), (3, 8, 0, 7), (4, 7, 5, 0), (5, 9, 4, 20), (8, 12, 2, 12), (9, 0, 0, 0)] {
                let at = HELD + in_car + place * 16;
                him[at..at + 12].copy_from_slice(&[id, loaded, spare].map(u32::to_le_bytes).concat());
            }
            d.extend(thing("Tommy", PLAYER, &him));
        }
        d.extend(thing("door", 5, &[1; 78]));
        d
    }

    #[test]
    fn health_and_spare_ammo_can_be_changed() {
        for in_car in [0, 9] {
            let d = put(&[], &open(in_car, true));
            assert_eq!(work(&d, true).unwrap().0, open(in_car, true));
            let mut doc = reader::fmt::parse_binary(&d).unwrap();
            assert_eq!(doc.kind_name, KIND);
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Player"]["Health"].as_f64(), Some(155.25));
            assert_eq!(doc.view["Weapons"]["Thompson 1928"], serde_json::json!({ "Loaded": 37, "Spare ammo": 46 }));
            assert_eq!(doc.view["Weapons"]["Revolver 2"]["Loaded"], 5);
            assert_eq!(doc.view["Weapons"].as_object().unwrap().len(), 5);
            doc.set("/Player/Health", 350.0.into()).unwrap();
            assert_eq!(work(&doc.to_bytes().unwrap(), true).unwrap().0[PERCENT], 100);
            doc.set("/Weapons/Colt 1911/Spare ammo", 100.into()).unwrap();
            let again = reader::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!((again.view["Player"]["Health"].as_f64(), &again.view["Weapons"]["Colt 1911"]["Spare ammo"]), (Some(350.0), &100.into()));
        }
    }

    #[test]
    fn a_mission_start_is_refused() {
        let d = put(&[], &open(0, false));
        assert!(looks(&d));
        assert!(parse(&d).unwrap_err().contains("start of a mission"));
        assert!(parse(&d[..d.len() - 5]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("mafia000.010", &put(&[], &open(0, true)), 20);
    }
}
