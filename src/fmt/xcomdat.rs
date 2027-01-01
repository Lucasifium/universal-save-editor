//! X-COM: UFO Defense and Terror from the Deep (original DOS saves): each save slot is a folder
//! `GAME_1` … `GAME_10` of fixed-record `.DAT` files with no packing or checksum.
//!
//! * `LIGLOB.DAT` starts with the funds, a signed 32-bit number.
//! * `SOLDIER.DAT` is 250 records of 68 bytes (70 in Terror from the Deep), in another order in
//!   each game. A stat is the recruit's value plus what was gained since.
//! * `BASE.DAT` is 8 records of 292 bytes (296): stores as 16-bit counts, the 6 by 6 grid of
//!   facilities, and the days each still takes to build.
//!
//! The funds position is the one documented by Jeff Lawson's X-COM II save editor (3-clause
//! BSD) and the UFOpaedia wiki; the soldier and base records are the UFOpaedia's. See
//! THIRD_PARTY_NOTICES.md.

use super::fields::{read, Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;
use std::path::Path;
use std::sync::Arc;

pub const KIND: &str = "X-COM save";

#[derive(Clone, Copy, PartialEq)]
enum File {
    Funds,
    Soldiers,
    Bases,
}

/// Where a soldier's record keeps things.
struct Soldier {
    size: usize,
    rank: usize,
    missions: usize,
    kills: usize,
    wounds: usize,
    name: (usize, usize),
    /// Name, recruit's value, gained since, most a soldier can train to.
    stats: [(&'static str, usize, usize, i64); 8],
    /// Recruit's value (110 less ten times this) and gained since (in tens).
    bravery: (usize, usize),
    psi: [(&'static str, usize, i64); 2],
    armor: usize,
    armors: [&'static str; 4],
    ranks: [&'static str; 6],
}

const UFO_SOLDIER: Soldier = Soldier {
    size: 68,
    rank: 0,
    missions: 8,
    kills: 10,
    wounds: 12,
    name: (16, 25),
    stats: [
        ("Time units", 42, 53, 81),
        ("Health", 43, 54, 61),
        ("Energy", 44, 55, 101),
        ("Reactions", 45, 56, 105),
        ("Strength", 46, 57, 71),
        ("Firing accuracy", 47, 58, 125),
        ("Throwing accuracy", 48, 59, 125),
        ("Melee accuracy", 49, 60, 125),
    ],
    bravery: (52, 61),
    psi: [("Psi strength", 50, 100), ("Psi skill", 51, 105)],
    armor: 62,
    armors: ["None", "Personal Armor", "Power Suit", "Flying Suit"],
    ranks: ["Rookie", "Squaddie", "Sergeant", "Captain", "Colonel", "Commander"],
};

const DEEP_SOLDIER: Soldier = Soldier {
    size: 70,
    rank: 10,
    missions: 18,
    kills: 14,
    wounds: 16,
    name: (35, 27),
    stats: [
        ("Time units", 26, 1, 81),
        ("Health", 27, 4, 61),
        ("Energy", 28, 23, 101),
        ("Reactions", 69, 24, 105),
        ("Strength", 34, 5, 71),
        ("Firing accuracy", 33, 25, 125),
        ("Throwing accuracy", 29, 63, 125),
        ("Melee accuracy", 68, 66, 125),
    ],
    bravery: (64, 62),
    psi: [("M.C. strength", 67, 100), ("M.C. skill", 65, 105)],
    armor: 30,
    armors: ["None", "Plastic Aqua Armor", "Ion Armor", "Magnetic Ion Armor"],
    ranks: ["Seaman", "Able Seaman", "Ensign", "Lieutenant", "Commander", "Captain"],
};

const SOLDIERS: usize = 250;

/// Where a base's record keeps things.
struct Base {
    size: usize,
    stores: usize,
    engineers: usize,
    scientists: usize,
    engineers_name: &'static str,
    facilities: usize,
    days: usize,
    items: &'static [&'static str],
}

const UFO_BASE: Base = Base {
    size: 292,
    stores: 0x60,
    engineers: 0x5e,
    scientists: 0x5f,
    engineers_name: "Engineers",
    facilities: 0x16,
    days: 0x3a,
    items: &UFO_ITEMS,
};

const DEEP_BASE: Base = Base {
    size: 296,
    stores: 0x10,
    engineers: 0x122,
    scientists: 0x123,
    engineers_name: "Technicians",
    facilities: 0xda,
    days: 0xfe,
    items: &DEEP_ITEMS,
};

const BASES: usize = 8;
const FACILITIES: usize = 36;
const EMPTY: u8 = 0xff;
/// A base can't hold more of one item: the game stops counting there.
const STACK: i64 = 9999;

/// What each count in the stores is, in order; "" is a slot the game doesn't use.
#[rustfmt::skip]
const UFO_ITEMS: [&str; 96] = [
    "Stingray Launcher", "Avalanche Launcher", "Cannon", "Fusion Ball Launcher", "Laser Cannon", "Plasma Beam",
    "Stingray Missiles", "Avalanche Missiles", "Cannon Rounds", "Fusion Balls", "Tank (Cannon)", "Tank (Rocket Launcher)",
    "Tank (Laser Cannon)", "Hovertank (Plasma)", "Hovertank (Launcher)", "Pistol", "Pistol Clip", "Rifle", "Rifle Clip",
    "Heavy Cannon", "HC-AP Ammo", "HC-HE Ammo", "HC-IN Ammo", "Auto-Cannon", "AC-AP Ammo", "AC-HE Ammo", "AC-IN Ammo",
    "Rocket Launcher", "Small Rocket", "Large Rocket", "Incendiary Rocket", "Laser Pistol", "Laser Rifle", "Heavy Laser",
    "Grenade", "Smoke Grenade", "Proximity Grenade", "High Explosive", "Motion Scanner", "Medi-Kit", "Psi-Amp", "Stun Rod",
    "Electro-flare", "", "", "", "", "", "", "Heavy Plasma", "Heavy Plasma Clip", "Plasma Rifle", "Plasma Rifle Clip",
    "Plasma Pistol", "Plasma Pistol Clip", "Blaster Launcher", "Blaster Bomb", "Small Launcher", "Stun Bomb",
    "Alien Grenade", "Elerium-115", "Mind Probe", "", "", "", "Sectoid Corpse", "Snakeman Corpse", "Ethereal Corpse",
    "Muton Corpse", "Floater Corpse", "Celatid Corpse", "Silacoid Corpse", "Chryssalid Corpse", "Reaper Corpse",
    "Sectopod Corpse", "Cyberdisc Corpse", "", "", "", "", "UFO Power Source", "UFO Navigation", "UFO Construction",
    "Alien Food", "Alien Reproduction", "Alien Entertainment", "Alien Surgery", "Examination Room", "Alien Alloys",
    "Alien Habitat", "Personal Armor", "Power Suit", "Flying Suit", "HWP Cannon Shells", "HWP Rockets", "HWP Fusion Bomb",
];

#[rustfmt::skip]
const DEEP_ITEMS: [&str; 97] = [
    "Ajax Launcher", "D.U.P. Head Launcher", "Craft Gas Cannon", "P.W.T. Cannon", "Gauss Cannon", "Sonic Oscillator",
    "Ajax Torpedoes", "D.U.P. Head Torpedoes", "Gas Rounds (x50)", "P.W.T. Ammo", "Coelacanth (Gas Cannon)",
    "Coelacanth (Aqua Jet)", "Coelacanth (Gauss)", "Displacer (Sonic)", "Displacer (P.W.T.)", "Dart Gun", "Dart Clip",
    "Jet Harpoon", "Harpoon Clip", "Gas Cannon", "GC-AP Bolts", "GC-HE Bolts", "GC-Phosphorous Bolts", "Hydro-Jet Cannon",
    "HJ-AP Ammo", "HJ-HE Ammo", "HJ-P Ammo", "Torpedo Launcher", "Small Torpedo", "Large Torpedo", "Phosphor Torpedo",
    "Gauss Pistol", "Gauss Rifle", "Heavy Gauss", "Magna-Blast Grenade", "Dye Grenade", "Particle Disturbance Grenade",
    "Magna-Pack Explosive", "Particle Disturbance Sensor", "Medi-Kit", "M.C. Disruptor", "Thermal Tazer", "Chemical-flare",
    "Vibro Blade", "Thermic Lance", "Heavy Thermic Lance", "", "", "", "Sonic Cannon", "Cannon Power Clip",
    "Sonic-Blasta Rifle", "Blasta Power Clip", "Sonic Pistol", "Pistol Power Clip", "Disruptor Pulse Launcher",
    "Disruptor Ammo", "Thermal Shok Launcher", "Thermal Shok Bomb", "Sonic Pulser", "Zrbite", "M.C. Reader",
    "Gauss Pistol Clip", "Gauss Rifle Clip", "Heavy Gauss Clip", "Aquatoid Corpse", "Gill Man Corpse",
    "Lobster Man Corpse", "Tasoth Corpse", "Calcinite Corpse", "Deep One Corpse", "Bio-Drone Corpse", "Tentaculat Corpse",
    "Triscene Corpse", "Hallucinoid Corpse", "Xarquid Corpse", "", "", "", "", "Ion-Beam Accelerators",
    "Magnetic Navigation", "Alien Sub Construction", "Alien Cryogenics", "Alien Cloning", "Alien Learning Arrays",
    "Alien Implanter", "Examination Room", "Aqua Plastics", "Alien Re-animation Zone", "Plastic Aqua Armor", "Ion Armor",
    "Magnetic Ion Armor", "Solid Harpoon Bolts", "Aqua Jet Missiles", "P.W. Torpedo", "Gauss Cannon Ammo",
];

/// The files have no signature: only the name and the exact size tell them.
fn file(d: &[u8], path: Option<&Path>) -> Option<File> {
    let name = path?.file_name()?.to_string_lossy().to_ascii_uppercase();
    match name.as_str() {
        "LIGLOB.DAT" if (4..=4096).contains(&d.len()) => Some(File::Funds),
        "SOLDIER.DAT" if [&UFO_SOLDIER, &DEEP_SOLDIER].iter().any(|l| l.size * SOLDIERS == d.len()) => Some(File::Soldiers),
        "BASE.DAT" if [&UFO_BASE, &DEEP_BASE].iter().any(|l| l.size * BASES == d.len()) => Some(File::Bases),
        _ => None,
    }
}

pub fn looks(d: &[u8], path: Option<&Path>) -> bool {
    file(d, path).is_some()
}

pub fn parse(d: &[u8], path: Option<&Path>) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    let file = file(d, path).ok_or(problem!(OtherFile, "Not an X-COM save file"))?;
    match file {
        File::Funds => {
            b.ranged(&["Funds", "Money"], 0, Kind::I32, 0, 2_146_000_000);
        }
        File::Soldiers => soldiers(&mut b, if d.len() == SOLDIERS * UFO_SOLDIER.size { &UFO_SOLDIER } else { &DEEP_SOLDIER }),
        File::Bases => bases(&mut b, if d.len() == BASES * UFO_BASE.size { &UFO_BASE } else { &DEEP_BASE }),
    }
    if b.is_empty() {
        return Err(problem!(Nothing, "Nothing to edit in this X-COM file").into());
    }
    let game = match d.len() {
        n if n == SOLDIERS * UFO_SOLDIER.size || n == BASES * UFO_BASE.size => "X-COM: UFO Defense",
        _ if file == File::Funds => "",
        _ => "X-COM: Terror from the Deep",
    };
    if !game.is_empty() {
        b.info(&["File", "Game"], game);
    }
    b.info(&["File", "Holds"], match file {
        File::Funds => "Funds",
        File::Soldiers => "Soldiers",
        File::Bases => "Bases",
    });
    let note = match file {
        File::Funds => crate::i18n::tx(
            "Close the game (and DOSBox) first. The game's money is a signed 32-bit number: keep it well under 2,000,000,000, \
             because monthly income is added to it and a total past the limit wraps around.",
        ),
        _ => crate::i18n::tx("Close the game (and DOSBox) first."),
    };
    Ok(b.finish_with(KIND, Checksum::None, Some(post)).with_note(note))
}

/// The text up to the first zero byte; the game leaves old bytes behind it.
fn text(d: &[u8]) -> String {
    let end = d.iter().position(|c| *c == 0).unwrap_or(d.len());
    d[..end].iter().map(|c| if (0x20..0x7f).contains(c) { *c as char } else { '?' }).collect::<String>().trim().to_string()
}

/// `name`, or with a number after it when it's taken.
fn unique(name: String, used: &mut Vec<String>, spare: String) -> String {
    let name = if name.is_empty() { spare } else { name };
    let mut out = name.clone();
    let mut n = 2;
    while used.contains(&out) {
        out = format!("{name} ({n})");
        n += 1;
    }
    used.push(out.clone());
    out
}

fn soldiers(b: &mut Builder, l: &Soldier) {
    let d = b.d;
    let armors = Choices::new(&l.armors.iter().zip(0..).map(|(n, v)| (n.to_string(), v)).collect::<Vec<_>>());
    let mut used = vec![];
    for i in 0..SOLDIERS {
        let at = i * l.size;
        let r = &d[at..at + l.size];
        // 0xffff marks the dead and the slots never used.
        if u16::from_le_bytes([r[l.rank], r[l.rank + 1]]) as usize >= l.ranks.len() {
            continue;
        }
        let who = unique(text(&r[l.name.0..l.name.0 + l.name.1]), &mut used, format!("Soldier {}", i + 1));
        b.named(&["Soldiers", &who, "Rank"], at + l.rank, Kind::U16, &l.ranks);
        for (name, first, gained, cap) in l.stats {
            let (first, now) = (r[first] as i64, r[first] as i64 + r[gained] as i64);
            b.bits(&["Soldiers", &who, name], at + gained, Kind::U8, 0, 8, first, first, cap.max(now));
        }
        let (first, gained) = (110 - 10 * r[l.bravery.0] as i64, r[l.bravery.1]);
        let steps: Vec<(String, u64)> = (0..=10).map(|n| (first + 10 * n, n as u64)).filter(|(v, _)| (0..=100).contains(v)).map(|(v, n)| (v.to_string(), n)).collect();
        if steps.iter().any(|(_, n)| *n == gained as u64) {
            b.pick(&["Soldiers", &who, "Bravery"], at + l.bravery.1, Kind::U8, &steps);
        }
        for (name, off, cap) in l.psi {
            b.ranged(&["Soldiers", &who, name], at + off, Kind::U8, 0, cap.max(r[off] as i64));
        }
        b.pick_from(&["Soldiers", &who, "Armor"], at + l.armor, Kind::U8, &armors);
        for (name, off) in [("Missions", l.missions), ("Kills", l.kills), ("Days to recover", l.wounds)] {
            let now = i16::from_le_bytes([r[off], r[off + 1]]) as i64;
            b.ranged(&["Soldiers", &who, name], at + off, Kind::I16, 0, if off == l.wounds { now.max(99) } else { STACK });
        }
    }
}

fn bases(b: &mut Builder, l: &Base) {
    let d = b.d;
    let mut stores: Vec<(usize, usize)> = vec![];
    for i in 0..BASES {
        let at = i * l.size;
        let r = &d[at..at + l.size];
        let grid = &r[l.facilities..l.facilities + FACILITIES];
        // A base that was never built, or was lost, has no access lift (air lock).
        if grid.iter().filter(|f| **f == 0).count() != 1 || grid.iter().any(|f| *f > 0x13 && *f != EMPTY) {
            continue;
        }
        let row = format!("Base {}", i + 1);
        let name = text(&r[..16]);
        b.info(&["Bases", &row, "Name"], name);
        b.ranged(&["Bases", &row, l.engineers_name], at + l.engineers, Kind::U8, 0, 255);
        b.ranged(&["Bases", &row, "Scientists"], at + l.scientists, Kind::U8, 0, 255);
        let days = &r[l.days..l.days + FACILITIES];
        let building = grid.iter().zip(days).filter(|(f, n)| **f != EMPTY && **n > 1 && **n != EMPTY).count();
        b.info(&["Bases", &row, "Being built"], building as i64);
        if building > 0 {
            b.choose(&["Bases", &row, "Ready tomorrow"], format!("{}:{}:{}", at, l.facilities, l.days));
        }
        stores.push((i, at + l.stores));
    }
    for (n, item) in l.items.iter().enumerate().filter(|(_, item)| !item.is_empty()) {
        for (i, at) in &stores {
            let at = at + 2 * n;
            let now = read(d, at, Kind::I16, false).and_then(|v| v.as_i64()).unwrap_or(0);
            b.ranged(&["Stores", item, &format!("Base {}", i + 1)], at, Kind::I16, 0, STACK.max(now));
        }
    }
}

/// Puts one day on the clock of everything a base is building. The game finishes it itself at
/// midnight, and works out the base's radar and room again when it does.
fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, _) in changes.iter().filter(|(_, v)| v == "true") {
        let n: Vec<usize> = tag.split(':').filter_map(|p| p.parse().ok()).collect();
        let [at, facilities, days] = n[..] else { return Err(problem!(Lost, "Unknown base").into()) };
        for i in 0..FACILITIES {
            if d[at + facilities + i] != EMPTY && d[at + days + i] != EMPTY && d[at + days + i] > 1 {
                d[at + days + i] = 1;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn soldiers_file(l: &Soldier) -> Vec<u8> {
        let mut d = vec![0u8; l.size * SOLDIERS];
        for r in d.chunks_exact_mut(l.size) {
            r[l.rank..l.rank + 2].copy_from_slice(&[0xff, 0xff]);
        }
        for (i, name) in ["Player", "Player"].iter().enumerate() {
            let r = &mut d[(i + 3) * l.size..(i + 4) * l.size];
            r[l.rank..l.rank + 2].copy_from_slice(&[1, 0]);
            r[l.name.0..l.name.0 + name.len()].copy_from_slice(name.as_bytes());
            for (_, first, gained, _) in l.stats {
                r[first] = 40;
                r[gained] = 7;
            }
            r[l.bravery.0] = 9;
            r[l.bravery.1] = 2;
        }
        d
    }

    fn bases_file(l: &Base) -> Vec<u8> {
        let mut d = vec![0u8; l.size * BASES];
        for (i, r) in d.chunks_exact_mut(l.size).enumerate() {
            r[l.facilities..l.facilities + FACILITIES].fill(EMPTY);
            r[l.days..l.days + FACILITIES].fill(EMPTY);
            if i == 0 {
                r[..4].copy_from_slice(b"Home");
                r[l.facilities + 14] = 0;
                r[l.days + 14] = 0;
                r[l.facilities + 15] = 2;
                r[l.days + 15] = 12;
                r[l.stores] = 5;
            }
        }
        d
    }

    fn open(d: &[u8], name: &str) -> TreeDoc {
        parse(d, Some(Path::new(name))).unwrap()
    }

    #[test]
    fn soldiers_of_both_games() {
        for l in [&UFO_SOLDIER, &DEEP_SOLDIER] {
            let d = soldiers_file(l);
            let mut t = open(&d, "SOLDIER.DAT");
            assert_eq!(t.view["Soldiers"].as_object().unwrap().len(), 2);
            let p = &t.view["Soldiers"]["Player"];
            assert_eq!((&p["Time units"], &p["Bravery"], &p["Rank"]), (&json!(47), &json!("40"), &json!(l.ranks[1])));
            assert_eq!(t.to_bytes().unwrap(), d);
            t.set("/Soldiers/Player (2)/Time units", json!(81)).unwrap();
            assert!(t.set("/Soldiers/Player (2)/Health", json!(62)).is_err());
            let out = t.to_bytes().unwrap();
            assert_eq!(out[4 * l.size + l.stats[0].2], 41);
            assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 1);
        }
    }

    #[test]
    fn bases_of_both_games() {
        for l in [&UFO_BASE, &DEEP_BASE] {
            let d = bases_file(l);
            let mut t = open(&d, "BASE.DAT");
            assert_eq!(t.view["Bases"].as_object().unwrap().len(), 1);
            assert_eq!(t.view["Stores"][l.items[0]]["Base 1"], json!(5));
            assert_eq!(t.to_bytes().unwrap(), d);
            t.set("/Bases/Base 1/Ready tomorrow", json!(true)).unwrap();
            let out = t.to_bytes().unwrap();
            assert_eq!((out[l.days + 15], out[l.days + 14], out[l.days]), (1, 0, EMPTY));
            assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 1);
            // The file read back has nothing left to finish, and is still what was asked for.
            use crate::formats::{verified, Content};
            assert!(verified(&Content::Tree(Box::new(open(&out, "BASE.DAT"))), &Content::Tree(Box::new(t))));
        }
    }

    #[test]
    fn public_samples() {
        for name in ["SOLDIER.DAT", "BASE.DAT", "LIGLOB.DAT"] {
            let Ok(dir) = std::env::var("XCOM_SAMPLES") else { return };
            for slot in dir.split(':') {
                let path = Path::new(slot).join(name);
                let d = std::fs::read(&path).unwrap();
                assert_eq!(parse(&d, Some(&path)).unwrap().to_bytes().unwrap(), d);
            }
        }
    }

    #[test]
    fn only_by_name_and_size() {
        let d = bases_file(&DEEP_BASE);
        assert!(!looks(&d, Some(Path::new("OTHER.DAT"))) && !looks(&d, None) && !looks(&d[1..], Some(Path::new("BASE.DAT"))));
        assert!(looks(&1000i32.to_le_bytes(), Some(Path::new("liglob.dat"))));
    }
}
