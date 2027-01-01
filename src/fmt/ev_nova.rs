//! Escape Velocity Nova pilots (`.plt`, the Windows version): two records with a length before
//! each, the pilot's and the galaxy's, then the name of the ship. The game scrambles both records
//! when it saves, and also reads them plain. Places as described by the Drydock project.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "EV Nova pilot";
/// Length of the pilot's record, which starts at 4, and of the galaxy's.
const PILOT: usize = 59_730;
const GALAXY: usize = 26_366;
const GALAXY_AT: usize = 4 + PILOT + 4;
const NICKNAME: usize = GALAXY_AT + 0x5D98;
const SHIP_NAME: usize = GALAXY_AT + GALAXY;
/// How many of each outfit, weapon and kind of ammunition the ship has. Numbers start at 128.
const OUTFITS: usize = 4126;
const WEAPONS: usize = 9246;
const AMMO_LEFT: usize = 9758;
const CREDITS: usize = 10_270;
const RATING: usize = 59_730;
const CARGO: usize = 8;

const CREDITS_MOST: i64 = OPEN;
const RATING_MOST: i64 = OPEN;
const GOODS: [&str; 6] = ["Food", "Industrial Goods", "Medical Supplies", "Luxury Goods", "Metal", "Equipment"];
/// Outfits by number, with how many of each a ship can take.
const UPGRADES: [(usize, &str, i64); 32] = [
    (177, "Fusion Reactor", 2), (178, "Thorium Reactor", 2), (179, "Fission Reactor", 2), (180, "Carbon Fiber", 4), (181, "Matrix Steel", 4),
    (182, "Titanium Lattice", 3), (183, "Spun Diamond", 3), (184, "Gravimetric Sensors", 1), (185, "IFF Decoder", 1), (186, "Auto-recharger", 1),
    (188, "Escape Pod", 1), (193, "Shield Recharger", 2), (194, "Organic Shield", 2), (195, "Shield Buffer", 10), (196, "Shield Organelles", 10),
    (197, "Afterburner", 1), (198, "Port & Polish", 1), (201, "Sutherland Alluvial Dampener", 2), (211, "Fed Cloaking Device", 1),
    (227, "Marine Platoon", 18), (228, "Solar Panels", 4), (235, "Matter/Antimatter Reactor", 1), (238, "Civilian IR Jammer", 1),
    (239, "Civilian Radar Jammer", 1), (240, "Military IR Jammer", 1), (241, "Military Radar Jammer", 1), (242, "Auroran IR Jammer", 1),
    (243, "Auroran Radar Jammer", 1), (256, "Battery Pack", 4), (262, "Ion Dissipator", 2), (271, "Asteroid Scoop", 1), (437, "Repair Droids", 1),
];
const LICENSES: [(usize, &str, i64); 7] = [
    (257, "Heavy Weapons License", 1), (258, "Missile Weapons License", 1), (259, "Fighter Bay License", 1),
    (260, "Protective Technologies License", 1), (263, "Capital Ships License", 1), (264, "Capital Warships License", 1),
    (265, "Exotic Ships & Weapons License", 1),
];
/// Ammunition by outfit number, the weapon that fires it, and how much a ship can take.
const AMMO: [(usize, usize, &str, i64); 13] = [
    (135, 134, "IR Missile", 200), (137, 135, "Radar Missile", 150), (139, 136, "Gravimetric Missile", 100), (141, 137, "Etheric Wake Missile", 75),
    (143, 138, "Raven Rocket", 300), (146, 140, "Stellar Grenade", 200), (152, 145, "Wraithii", 600), (156, 148, "Polaron Torpedo", 40),
    (170, 155, "Chaingun Ammunition", 2000), (176, 160, "EMP Torpedo", 20), (277, 182, "Polaron Multi-Torpedo", 20),
    (436, 230, "Hellhound Missile", 50), (226, 175, "Dart", 3),
];

fn long(d: &[u8], at: usize) -> i64 {
    i32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes")).into()
}

fn short(d: &[u8], at: usize) -> i64 {
    i16::from_le_bytes([d[at], d[at + 1]]).into()
}

/// Scrambles a record, or puts it back: every four bytes against the next number of a series.
fn scramble(record: &mut [u8]) {
    const STEP: u32 = 0xDEAD_BEEF;
    let mut key: u32 = 0xB36A_210F;
    for part in record.chunks_mut(4) {
        for (byte, k) in part.iter_mut().zip(key.to_be_bytes()) {
            *byte ^= k;
        }
        key = key.wrapping_add(STEP) ^ STEP;
    }
}

/// Where the two records are, and whether each is scrambled. The game takes a record as plain when
/// its first number is under 0x800.
fn records(d: &[u8]) -> [(std::ops::Range<usize>, bool); 2] {
    [4..4 + PILOT, GALAXY_AT..GALAXY_AT + GALAXY].map(|r| {
        let scrambled = d[r.start + 1] >= 8;
        (r, scrambled)
    })
}

fn plain(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    for (r, _) in records(d).into_iter().filter(|r| r.1) {
        scramble(&mut out[r]);
    }
    out
}

/// Scrambles again the records that were scrambled in the file.
fn put(file: &[u8], edited: &[u8]) -> Vec<u8> {
    let mut out = edited.to_vec();
    for (r, _) in records(file).into_iter().filter(|r| r.1) {
        scramble(&mut out[r]);
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > SHIP_NAME && d.len() < SHIP_NAME + 256 && long(d, 0) == PILOT as i64 && long(d, 4 + PILOT) == GALAXY as i64
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not an EV Nova pilot").into());
    }
    let file = d;
    let d = &plain(file)[..];
    // The galaxy's record starts with the version of the save, 300 or a little more. A pilot moved
    // over from a Mac has its numbers the other way round.
    if !(300..0x800).contains(&short(d, GALAXY_AT)) {
        return Err(problem!(OtherFile, "This is not an EV Nova pilot in the Windows format").into());
    }
    let text = |d: &[u8]| -> String { d.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect() };
    let mut b = Builder::new(d);
    b.inside(file, put);
    // Some pilots keep the length of the nickname before it.
    let nickname = match d[NICKNAME] {
        n @ 1..=31 => &d[NICKNAME + 1..][..usize::from(n)],
        _ => &d[NICKNAME..][..63],
    };
    b.info(&["Pilot", "Nickname"], text(nickname));
    b.info(&["Pilot", "Ship"], text(&d[SHIP_NAME..]));
    b.ranged(&["Pilot", "Credits"], CREDITS, Kind::I32, 0, CREDITS_MOST.max(long(d, CREDITS)));
    b.ranged(&["Pilot", "Combat rating"], RATING, Kind::I32, 0, RATING_MOST.max(long(d, RATING)));
    for (i, good) in GOODS.iter().enumerate() {
        b.info(&["Cargo", good], short(d, CARGO + 2 * i));
    }
    for (group, outfits) in [("Upgrades", &UPGRADES[..]), ("Licenses", &LICENSES[..])] {
        for &(id, name, most) in outfits {
            let at = OUTFITS + 2 * (id - 128);
            b.ranged(&[group, name], at, Kind::I16, 0, most.max(short(d, at)));
        }
    }
    for (id, weapon, name, most) in AMMO {
        let (at, left) = (OUTFITS + 2 * (id - 128), AMMO_LEFT + 2 * (weapon - 128));
        // Only for a weapon the ship has, and only while both counts agree.
        if short(d, WEAPONS + 2 * (weapon - 128)) > 0 && short(d, at) == short(d, left) {
            b.ranged(&["Ammunition", name], at, Kind::I16, 0, most.max(short(d, at)));
            b.mirror(&["Ammunition", name], left);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; SHIP_NAME + 8];
        let put = |d: &mut Vec<u8>, at: usize, v: &[u8]| d[at..at + v.len()].copy_from_slice(v);
        put(&mut d, 0, &(PILOT as u32).to_le_bytes());
        put(&mut d, 4 + PILOT, &(GALAXY as u32).to_le_bytes());
        put(&mut d, GALAXY_AT, &300u16.to_le_bytes());
        put(&mut d, NICKNAME, b"\x06Player");
        put(&mut d, SHIP_NAME, b"Shuttle");
        put(&mut d, CREDITS, &25_000u32.to_le_bytes());
        put(&mut d, OUTFITS + 2 * (137 - 128), &[150, 0]);
        put(&mut d, WEAPONS + 2 * (135 - 128), &[3, 0]);
        put(&mut d, AMMO_LEFT + 2 * (135 - 128), &[150, 0]);
        d
    }

    #[test]
    fn credits_upgrades_and_ammunition_change() {
        let mut d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Pilot/Ship").unwrap(), "Shuttle");
        assert_eq!(doc.view.pointer("/Ammunition").unwrap().as_object().unwrap().len(), 1);
        assert!(doc.set("/Upgrades/Matrix Steel", 5.into()).is_err());
        doc.set("/Pilot/Credits", 1_000_000.into()).unwrap();
        doc.set("/Upgrades/Matrix Steel", 4.into()).unwrap();
        doc.set("/Ammunition/Radar Missile", 20.into()).unwrap();
        d[CREDITS..CREDITS + 4].copy_from_slice(&1_000_000u32.to_le_bytes());
        d[OUTFITS + 2 * (181 - 128)] = 4;
        d[OUTFITS + 2 * (137 - 128)] = 20;
        d[AMMO_LEFT + 2 * (135 - 128)] = 20;
        assert_eq!(doc.to_bytes().unwrap(), d);
        d[0] = 0;
        assert!(!looks(&d));
    }

    #[test]
    fn a_scrambled_pilot_stays_scrambled() {
        let plain = sample();
        let file = put(&{ let mut f = plain.clone(); f[5] = 8; f[GALAXY_AT + 1] = 8; f }, &plain);
        // An empty stretch shows the series itself.
        assert_eq!(file[4..12], [0xB3, 0x6A, 0x21, 0x0F, 0x4C, 0xBA, 0x61, 0x11]);
        let mut doc = parse(&file).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), file);
        doc.set("/Pilot/Credits", 77_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_ne!(out[CREDITS..CREDITS + 4], 77_000u32.to_le_bytes());
        assert_eq!(parse(&out).unwrap().view.pointer("/Pilot/Credits").unwrap(), 77_000);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
