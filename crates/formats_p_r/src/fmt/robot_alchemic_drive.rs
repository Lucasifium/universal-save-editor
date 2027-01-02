//! Robot Alchemic Drive on the PlayStation 2 (`BASLUS-20445RAD`): six saves in 1,168 bytes.
//!
//! Everything from 0x10 is combined (XOR) with random numbers, of which the seed is at 4 and the
//! first two are kept at 8 and 12. Each save is 0xB4 bytes from 0x58: one byte that says it is in
//! use, three left over, then the game's own variables as 44 numbers. Their order, names and limits
//! follow public notes on the variables in the game's memory.

use super::bytes::le32;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Robot Alchemic Drive save";
const LEN: usize = 1_168;
const BODY: usize = 0x10;
const FIRST: usize = 0x58;
const SLOT: usize = 0xB4;
const SLOTS: usize = 6;

const PILOTS: [&str; 3] = ["Naoto", "Ryo", "Yui"];
/// The robots by the number the game gives them.
const ROBOTS: [&str; 3] = ["Vavel", "Gllang", "Laguiole"];
/// Places of the variables in a save.
const PILOT: usize = 0x04;
const ROBOT: usize = 0x08;
const CONTROLS: usize = 0x0C;
const EPISODE: usize = 0x34;
const MONEY: usize = 0x38;
const LAST_EPISODE: u32 = 53;

/// From 0x3C on, in the order of the save: name and highest level.
const UPGRADES: [(&str, u8); 30] = [
    ("Pilot: Shield", 3),
    ("Pilot: Booster", 3),
    ("Pilot: Drive", 3),
    ("Pilot: Grenade", 3),
    ("Vavel: Armor Reinforcement", 5),
    ("Vavel: Gigantic Booster", 1),
    ("Vavel: Dual Knuckle", 1),
    ("Vavel: Dive", 2),
    ("Vavel: Wavel Missile", 5),
    ("Vavel: Pyro Burner", 5),
    ("Vavel: Gravity Zero", 1),
    ("Vavel: Divine Upper", 1),
    ("Vavel: Blast Hook", 1),
    ("Laguiole: Armor Reinforcement", 5),
    ("Laguiole: Gigantic Boomerang", 1),
    ("Laguiole: Annihilator", 1),
    ("Laguiole: Sky Torpedo", 5),
    ("Laguiole: Aerial Missile", 5),
    ("Laguiole: Divine Laser", 1),
    ("Laguiole: Gravity Zero", 1),
    ("Gllang: Armor Reinforcement", 5),
    ("Gllang: Rapid Cannon", 2),
    ("Gllang: Fire All Ordnance", 1),
    ("Gllang: Gaia Axe", 1),
    ("Gllang: Iron Tusk", 1),
    ("Gllang: Detonator", 5),
    ("Gllang: Shoulder Missile", 5),
    ("Gllang: Leg Missile", 5),
    ("Gllang: Gravity Zero", 1),
    ("Gllang: Rapid Cannon Ammo", 5),
];
const UPGRADES_AT: usize = 0x3C;

/// The random numbers from a seed, before they are cut to the size asked for.
fn stream(mut x: u32) -> impl Iterator<Item = u32> {
    std::iter::from_fn(move || {
        x = x.wrapping_mul(0x41C6_4E6D).wrapping_add(12_345);
        Some(x >> 16)
    })
}

/// Turns the scrambled part plain, or back.
fn turn(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    for (b, x) in out[BODY..].iter_mut().zip(stream(le32(d, 4))) {
        *b ^= ((x * 255) >> 16) as u8;
    }
    out
}

fn slot_ok(s: &[u8]) -> bool {
    let n = |at| le32(s, at);
    s[0] == 0 || s[0] == 1 && n(PILOT) < 3 && n(ROBOT) < 3 && n(CONTROLS) < 2 && n(EPISODE) <= LAST_EPISODE && UPGRADES.iter().enumerate().all(|(i, u)| n(UPGRADES_AT + i * 4) <= u.1.into())
}

pub fn looks(d: &[u8]) -> bool {
    if d.len() != LEN || le32(d, 0) != 0 {
        return false;
    }
    let mut x = stream(le32(d, 4)).map(|x| (x * 65_535) >> 16);
    [8, 12].iter().all(|at| x.next() == Some(le32(d, *at))) && turn(d)[FIRST..FIRST + SLOT * SLOTS].chunks_exact(SLOT).all(slot_ok)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Robot Alchemic Drive save the editor knows").into());
    }
    let p = turn(d);
    let mut b = Builder::new(&p);
    b.inside(d, |_, inner| turn(inner));
    for i in 0..SLOTS {
        let at = FIRST + i * SLOT;
        if p[at] == 0 {
            continue;
        }
        let name = |list: [&str; 3], from| list[le32(&p, at + from) as usize].to_string();
        let robot = name(ROBOTS, ROBOT);
        let slot = format!("Slot {}", i + 1);
        b.info(&["Saves", &slot, tx("Episode")], le32(&p, at + EPISODE));
        b.info(&["Saves", &slot, tx("Pilot")], name(PILOTS, PILOT));
        b.info(&["Saves", &slot, tx("First robot")], robot.clone());
        b.info(&["Saves", &slot, tx("Money")], le32(&p, at + MONEY));
        b.named(&["Saves", &slot, tx("Controls")], at + CONTROLS, Kind::U32, &[tx("Easy"), tx("Normal")]);
        for (k, (upgrade, most)) in UPGRADES.iter().enumerate() {
            let (at, path) = (at + UPGRADES_AT + k * 4, ["Upgrades", upgrade, &slot]);
            // The strongest attack of these two is only sold when they are the first robot.
            let own = [("Iron Tusk", "Gllang"), ("Annihilator", "Laguiole")].iter().find(|(name, _)| upgrade.ends_with(name));
            if own.is_some_and(|(_, first)| *first != robot) {
                b.info(&path, le32(&p, at));
            } else {
                b.ranged(&path, at, Kind::U32, 0, (*most).into());
            }
        }
    }
    if b.is_empty() {
        return Err(problem!(Nothing, "This Robot Alchemic Drive file holds no saves").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut p = vec![0u8; LEN];
        p[4..8].copy_from_slice(&0x17D3_0000u32.to_le_bytes());
        for (i, x) in stream(0x17D3_0000).take(2).enumerate() {
            p[8 + i * 4..12 + i * 4].copy_from_slice(&((x * 65_535) >> 16).to_le_bytes());
        }
        let at = FIRST + SLOT;
        p[at] = 1;
        for (from, v) in [(PILOT, 2), (ROBOT, 1), (CONTROLS, 1), (EPISODE, 52), (MONEY, 305), (UPGRADES_AT, 3), (UPGRADES_AT + 29 * 4, 4)] {
            p[at + from] = v as u8;
            p[at + from + 1] = (v >> 8) as u8;
        }
        turn(&p)
    }

    #[test]
    fn upgrades_are_written_scrambled() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Saves"], serde_json::json!({"Slot 2": {"Episode": 52, "Pilot": "Yui", "First robot": "Gllang", "Money": 305, "Controls": "Normal"}}));
        assert_eq!(doc.view["Upgrades"]["Gllang: Rapid Cannon Ammo"]["Slot 2"], 4);
        doc.set("/Upgrades/Gllang: Iron Tusk/Slot 2", 1.into()).unwrap();
        assert!(doc.editable.get("/Upgrades/Laguiole: Annihilator/Slot 2").is_none());
        assert!(doc.set("/Upgrades/Vavel: Dive/Slot 2", 3.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 1);
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert!(!looks(&[0; LEN]) && !looks(&d[..LEN - 1]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("BASLUS-20445RAD", &sample(), 30);
    }
}
