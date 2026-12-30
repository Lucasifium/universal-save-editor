//! Resident Evil 6 (`savedata.bin`): the version, the length of the body, the sum of the body's
//! 32-bit words, a fixed tag, then the body itself.
//!
//! The PlayStation 4 save (as decrypted by the console tools) starts with 0x28 bytes of its own,
//! then the version and length, the sum at 0x30 of the words from 0x34 on (the place is the one
//! save-decrypters uses, GPL-3.0) and the body.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::spans::u32_at;
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Resident Evil 6 save";

const SIZE: usize = 39_416;
const VERSION: u32 = 0x1207_1801;
const BODY: usize = 0x18;
const POINTS: usize = 0x70C;
const MOST: i64 = OPEN;
/// The skills by number, from 1. Their marks, a byte each, start 8 bytes after the points: 3 is a skill
/// you own, the lower numbers are for one in the shop or still locked. The names and the meaning of the
/// marks come from the PlayStation 3 cheat codes in apollo-patches, whose saves have the same block.
const SKILLS: &str = "Firearms Lv1,Firearms Lv2,Firearms Lv3,Melee Lv1,Melee Lv2,Melee Lv3,Defense Lv1,Defense Lv2,Defense Lv3,Critical Rate Lv1,Critical Rate Lv2,Critical Rate Lv3,Piercing Lv1,Piercing Lv2,Piercing Lv3,J'avo Killer Lv1,J'avo Killer Lv2,Zombie Hunter Lv1,Zombie Hunter Lv2,Hand Grenade Master,Handgun Master,Shotgun Master,Magnum Master,Sniper Rifle Master,Machine Pistol Master,Assault Rifle Master,Grenade Launcher Master,Crossbow Master,Infinite Handgun,Infinite Shotgun,Infinite Magnum,Infinite Sniper Rifle,Infinite Machine Pistol,Infinite Assault Rifle,Infinite Grenade Launcher,Infinite Crossbow,AR Ammo Pickup Increase,Shotgun Shell Pickup Increase,Magnum Ammo Pickup Increase,Rifle Ammo Pickup Increase,Grenade Pickup Increase,Arrow Pickup Increase,Last Shot,Run Silent,Quick Reload,Lock-On Lv1,Lock-On Lv2,Rock Steady Lv1,Rock Steady Lv2,Breakout,Item Drop Increase,Recovery Lv1,Recovery Lv2,Combat Gauge Boost Lv1,Combat Gauge Boost Lv2,Eagle Eye,Team-up,Field Medic Lv1,Field Medic Lv2,Lone Wolf,Shooting Wild,Go For Broke!,Time Bonus +,Combo Bonus +,Limit Breaker,Blitz Play,Quick Shot Damage Increase,Power Counter,Second Wind,Martial Arts Master,Target Master,Last Stand,Revenge,Preemptive Strike,Gunslinger,Dying Breath,Pharmacist,Medic,First Responder,Take It Easy,Natural Healing";
const OWNED: u8 = 3;
const PS4_SIZE: usize = 28_712;
const PS4_VERSION: u32 = 0x1207_1800;

/// Where things are: the sum, the words it covers, the skill points and the date.
struct Layout {
    sum: usize,
    body: usize,
    points: usize,
    date: usize,
}

const PC: Layout = Layout { sum: 8, body: BODY, points: POINTS, date: 0x20 };
const PS4: Layout = Layout { sum: 0x30, body: 0x34, points: 0x720, date: 0x38 };

fn sum(d: &[u8], body: usize) -> u32 {
    d[body..].chunks_exact(4).fold(0, |a, w| a.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]])))
}

fn layout(d: &[u8]) -> Option<&'static Layout> {
    let pc = d.len() == SIZE && u32_at(d, 0) == Some(VERSION) && u32_at(d, 4) == Some(SIZE as u32);
    let ps4 = d.len() == PS4_SIZE && u32_at(d, 0x28) == Some(PS4_VERSION) && u32_at(d, 0x2C) == Some((PS4_SIZE - 0x28) as u32);
    let l = if pc { &PC } else if ps4 { &PS4 } else { return None };
    (u32_at(d, l.sum) == Some(sum(d, l.body))).then_some(l)
}

fn seal(d: &mut Vec<u8>) {
    let l = if d.len() == PS4_SIZE { &PS4 } else { &PC };
    let s = sum(d, l.body);
    d[l.sum..l.sum + 4].copy_from_slice(&s.to_le_bytes());
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let l = layout(d)?;
    let mut b = Builder::new(d);
    b.ranged(&["Skill points"], l.points, Kind::U32, 0, MOST)?;
    for (name, at) in SKILLS.split(',').zip(l.points + 9..) {
        let without = if d[at] == OWNED { 2 } else { d[at] };
        let choices = [(tx("Not owned").to_string(), u64::from(without)), (tx("Owned").to_string(), u64::from(OWNED))];
        b.pick(&["Skills", name], at, Kind::U8, &choices);
    }
    let [year, month, day, hour, minute] = [0, 4, 8, 12, 16].map(|at| u32_at(d, l.date + at).unwrap_or(0));
    b.info(&["Saved"], format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02}"));
    Some(b.finish(KIND, Checksum::Custom(seal)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..4].copy_from_slice(&VERSION.to_le_bytes());
        d[4..8].copy_from_slice(&(SIZE as u32).to_le_bytes());
        for (at, v) in [(0x20, 2013u32), (0x24, 4), (0x28, 8), (0x2C, 18), (0x30, 59), (POINTS, 79_000)] {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        seal(&mut d);
        d
    }

    #[test]
    fn changes_the_skill_points() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!((&doc.view["Skill points"], &doc.view["Saved"]), (&json!(79_000), &json!("2013-04-08 18:59")));
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Skill points", json!(i64::from(i32::MAX) + 1)).is_err());
        doc.set("/Skill points", json!(i32::MAX)).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(parse(&new).unwrap().view["Skill points"], json!(i32::MAX));
        assert_eq!(new[POINTS + 4..], d[POINTS + 4..]);
    }

    #[test]
    fn skills_can_be_owned() {
        let mut doc = parse(&save()).unwrap();
        assert_eq!(doc.view["Skills"].as_object().unwrap().len(), 81);
        assert_eq!(doc.view["Skills"]["Handgun Master"], json!("Not owned"));
        doc.set("/Skills/Handgun Master", json!("Owned")).unwrap();
        doc.set("/Skills/Natural Healing", json!("Owned")).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!((new[0x714 + 0x15], new[0x714 + 0x51], new[0x714 + 0x52]), (OWNED, OWNED, 0));
        let mut doc = parse(&new).unwrap();
        doc.set("/Skills/Handgun Master", json!("Not owned")).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[0x714 + 0x15], 2);
    }

    #[test]
    fn leaves_other_files_alone() {
        let mut d = save();
        assert!(parse(&d[..SIZE - 4]).is_none());
        d[POINTS] ^= 1;
        assert!(parse(&d).is_none());
    }

    #[test]
    fn playstation_saves() {
        let mut d = vec![0; PS4_SIZE];
        d[0x28..0x2C].copy_from_slice(&PS4_VERSION.to_le_bytes());
        d[0x2C..0x30].copy_from_slice(&((PS4_SIZE - 0x28) as u32).to_le_bytes());
        d[PS4.points..PS4.points + 4].copy_from_slice(&500u32.to_le_bytes());
        seal(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Skill points", json!(800)).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Skill points"], json!(800));
    }

}
