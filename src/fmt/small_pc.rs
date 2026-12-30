//! PC games (and one each for the Nintendo 3DS and the Saturn) whose save is a small block with every value at a fixed
//! place: a check that the file is the game's, then the values.

use super::bytes::{le16, le32, size_at};
use super::fields::{Builder, Checksum, Kind};
use super::sums::crc32;
use crate::tree::TreeDoc;

pub const CREEP: &str = "3-D Ultra Pinball: Creep Night saved game";
pub const POP2: &str = "Prince of Persia 2 save";
pub const GTA1: &str = "Grand Theft Auto (1997) players";
pub const TRAILS: &str = "Stronghold Crusader progress";
pub const BATTLESPIRE: &str = "Battlespire character";
pub const ZED: &str = "Z progress";
pub const KAM: &str = "KaM Remake campaigns";
pub const GENERALS: &str = "Command & Conquer: Generals mission save";
pub const SHREK3: &str = "Shrek the Third save";
pub const SHARPSHOOTER: &str = "Marine Sharpshooter 3 profile";
pub const ALBERT: &str = "Albert Odyssey: Legend of Eldean save";
pub const SNAKE: &str = "Metal Gear Solid: Snake Eater 3D save";

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let sized = match d.len() {
        7266 => creep_night(d),
        POP2_SIZE => prince_of_persia2(d),
        1009 => grand_theft_auto(d),
        796 => albert_odyssey(d),
        819 => crusader_trails(d),
        34_805 => battlespire(d),
        12_884 => zed(d),
        2048 => shrek_the_third(d),
        SNAKE_SIZE => snake_eater(d),
        _ => None,
    };
    sized.or_else(|| generals_mission(d)).or_else(|| kam_campaigns(d)).or_else(|| sharpshooter3(d))
}

/// The text up to the first zero, when all of it is plain.
fn text(b: &[u8]) -> Option<&str> {
    let end = b.iter().position(|c| *c == 0)?;
    std::str::from_utf8(&b[..end]).ok().filter(|t| !t.is_empty() && t.bytes().all(|c| (b' '..=b'~').contains(&c)))
}

fn creep_night(d: &[u8]) -> Option<TreeDoc> {
    if le32(d, 0) != 4 || le32(d, 4) > 1 || le32(d, 8) != 1 || le32(d, 0xC) != 5 || le32(d, 0x1C) != 30 || le32(d, 0x40) > 9 {
        return None;
    }
    let mut b = Builder::new(d);
    b.info(&["Table"], if le32(d, 4) == 0 { "Castle" } else { "Dungeon" });
    // The highest in public saves.
    b.ranged(&["Score"], 0x28, Kind::U32, 0, 948_000)?;
    b.ranged(&["Continues"], 0x40, Kind::U32, 0, 4)?;
    Some(b.finish(CREEP, Checksum::None))
}

/// The names of ten saves, then the ten of them.
const POP2_FIRST: usize = 0xFC;
const POP2_ONE: usize = 0x2597;
const POP2_SIZE: usize = POP2_FIRST + 10 * POP2_ONE;

fn prince_of_persia2(d: &[u8]) -> Option<TreeDoc> {
    let mut b = Builder::new(d);
    for slot in 0..10 {
        let Some(name) = text(&d[2 + slot * 25..][..25]) else { continue };
        let at = POP2_FIRST + slot * POP2_ONE;
        if le16(d, at + 4) > 75 || !(1..=15).contains(&d[at + 8]) {
            return None;
        }
        let row = format!("Slot {}", slot + 1);
        b.info(&["Saves", &row, "Name"], name);
        b.ranged(&["Saves", &row, "Minutes left"], at + 4, Kind::U16, 1, 75)?;
        b.info(&["Saves", &row, "Level"], d[at + 8]);
    }
    (!b.is_empty()).then(|| b.finish(POP2, Checksum::None))
}

const GTA1_LEVELS: [&str; 6] = ["Gangsta Bang", "Heist Almighty", "Mandarin Mayhem", "Tequila Slammer", "Bent Cop Blues", "Rasta Blasta"];

fn grand_theft_auto(d: &[u8]) -> Option<TreeDoc> {
    const FIRST: usize = 0x168;
    const ONE: usize = 0x4F;
    let mut b = Builder::new(d);
    for i in 0..8 {
        let at = FIRST + i * ONE;
        let name = text(&d[at..at + 15])?;
        let row = format!("Player {}", i + 1);
        b.info(&["Players", &row, "Name"], name);
        for (n, level) in GTA1_LEVELS.iter().enumerate() {
            let score = le32(d, at + 15 + n * 4) as i32;
            if !(-1..=999_999_999).contains(&score) {
                return None;
            }
            b.ranged(&["Players", &row, level], at + 15 + n * 4, Kind::I32, -1, 999_999_999)?;
        }
    }
    Some(b.finish(GTA1, Checksum::None))
}

/// `crusader.cfg`: how many missions of each trail are won, with the settings of the game.
fn crusader_trails(d: &[u8]) -> Option<TreeDoc> {
    const FIRST: usize = 0x1CF;
    const SECOND: usize = 0x2AF;
    if d[0x11D..0x124] != *b"Campai(" || le32(d, FIRST) > 50 || le32(d, SECOND) > 30 {
        return None;
    }
    let mut b = Builder::new(d);
    b.ranged(&["Trails", "First Edition trail"], FIRST, Kind::U32, 0, 50)?;
    b.ranged(&["Trails", "Warchest trail"], SECOND, Kind::U32, 0, 30)?;
    Some(b.finish(TRAILS, Checksum::None))
}

const ATTRIBUTES: [&str; 8] = ["Strength", "Intelligence", "Willpower", "Agility", "Endurance", "Personality", "Speed", "Luck"];

fn battlespire(d: &[u8]) -> Option<TreeDoc> {
    let name = text(&d[..8])?;
    let class = text(&d[0x17A..0x18A])?;
    if (0..16).any(|i| !(1..=100).contains(&le32(d, 0x20 + i * 4))) || text(&d[0x1B2..0x1C2]) != Some(class) {
        return None;
    }
    let mut b = Builder::new(d);
    b.info(&["Name"], name);
    b.info(&["Class"], class);
    // The attribute as it is now, after what drained or raised it, and what it goes back to.
    for (i, a) in ATTRIBUTES.iter().enumerate() {
        b.ranged(&["Attributes", a, "Now"], 0x20 + i * 4, Kind::U32, 1, 100)?;
        b.ranged(&["Attributes", a, "Normal"], 0x40 + i * 4, Kind::U32, 1, 100)?;
    }
    Some(b.finish(BATTLESPIRE, Checksum::None))
}

/// `saveinfo-<slot>` of the remastered Z: the levels that can be started and those won.
fn zed(d: &[u8]) -> Option<TreeDoc> {
    const OPEN: usize = 0;
    const WON: usize = 0x35;
    let ticks = |at: usize| d[at..at + 20].iter().all(|v| *v < 2);
    if !ticks(OPEN) || !ticks(WON) || d[0x69] != b'L' || d[0x94..0x96] != *b"V1" {
        return None;
    }
    let mut b = Builder::new(d);
    for i in 0..20 {
        let level = format!("Level {}", i + 1);
        b.field(&["Open", &level], OPEN + i, Kind::B8)?;
        b.field(&["Won", &level], WON + i, Kind::B8)?;
    }
    Some(b.finish(ZED, Checksum::None))
}

/// `Campaigns.dat`: the campaigns by three letters, each with the last mission that is open.
fn kam_campaigns(d: &[u8]) -> Option<TreeDoc> {
    /// Campaigns that come with the game, and their last mission.
    const KNOWN: [(&[u8], &str, u8); 2] = [(b"TSK", "The Shattered Kingdom", 20), (b"TPR", "The Peasants Rebellion", 14)];
    if d.get(..4)? != [0xEF, 0xBE, 0, 0] {
        return None;
    }
    let n = size_at(d, 4).filter(|n| (1..=200).contains(n))?;
    let mut b = Builder::new(d);
    let mut at = 8;
    for _ in 0..n {
        let id = d.get(at..at + 3).filter(|i| i.iter().all(|c| c.is_ascii_alphanumeric()))?;
        let open = *d.get(at + 3)?;
        let more = size_at(d, at + 4)?;
        let own = std::str::from_utf8(id).ok()?;
        match KNOWN.iter().find(|k| k.0 == id) {
            Some((_, name, last)) if open < *last => {
                b.bits(&["Campaigns", name], at + 3, Kind::U8, 0, 8, 1, 1, i64::from(*last))?;
            }
            _ => b.info(&["Other campaigns", own], u32::from(open) + 1),
        }
        at = at.checked_add(8)?.checked_add(more)?;
    }
    (at == d.len() && !b.is_empty()).then(|| b.finish(KAM, Checksum::None))
}

/// The short save the game writes at the start of a campaign mission: which mission it is and
/// the general's points brought into it.
fn generals_mission(d: &[u8]) -> Option<TreeDoc> {
    const HEAD: &[u8] = b"\x0fCHUNK_GameState";
    const CAMPAIGN: &[u8] = b"\x0eCHUNK_Campaign";
    if d.len() > 1024 || !d.starts_with(HEAD) || !d.ends_with(b"\x06SG_EOF") {
        return None;
    }
    let at = size_at(d, 16)?.checked_add(20)?;
    let chunk = d.get(at..)?.strip_prefix(CAMPAIGN)?;
    let start = d.len() - chunk.len();
    if size_at(d, start)?.checked_add(start + 4 + 7)? != d.len() || *d.get(start + 4)? != 3 {
        return None;
    }
    let word = |at: usize| {
        let n = usize::from(*d.get(at)?);
        Some((std::str::from_utf8(d.get(at + 1..at + 1 + n)?).ok()?, at + 1 + n))
    };
    let (side, next) = word(start + 5)?;
    let (mission, points) = word(next)?;
    let mut b = Builder::new(d);
    b.info(&["Campaign"], side);
    b.info(&["Mission"], mission);
    b.ranged(&["Experience"], points, Kind::I32, 0, 5000)?;
    b.named(&["Difficulty"], points + 4, Kind::U32, &["Easy", "Medium", "Hard"])?;
    (points + 8 + 7 == d.len()).then(|| b.finish(GENERALS, Checksum::None))
}

/// The save is a list of names, each with a number.
fn shrek_the_third(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(b"\x03\0ver\0\x01\0\0\0\x07\0chapMax\0") {
        return None;
    }
    let mut b = Builder::new(d);
    let mut at = 0;
    while let Some(n) = d.get(at..at + 2).map(|s| usize::from(u16::from_le_bytes([s[0], s[1]]))) {
        let Some(name) = d.get(at + 2..at + 2 + n).and_then(|s| std::str::from_utf8(s).ok()) else { break };
        // What follows the numbers is a block of its own kind.
        if d.get(at + 2 + n) != Some(&0) {
            break;
        }
        let v = at + 3 + n;
        match name {
            // Nothing says how high these go, so they are only shown.
            "dinars" => b.shown(&["Dinars"], v, Kind::I32).is_some(),
            "parchment" => b.shown(&["Parchment"], v, Kind::I32).is_some(),
            _ => {
                if let Some(who) = name.strip_prefix("costume") {
                    b.shown(&["Costumes", who], v, Kind::I32);
                } else if let Some(i) = name.strip_prefix("chalice_").and_then(|i| i.parse::<u32>().ok()).filter(|i| *i < 100) {
                    b.shown(&["Chalices", &format!("Chapter {}", i + 1)], v, Kind::I32);
                } else if name == "unlockables" {
                    for i in 0..25 {
                        b.tick(&["Unlocked", &format!("Extra {}", i + 1)], v, Kind::U32, i);
                    }
                }
                true
            }
        };
        at = v + 4;
    }
    (!b.is_empty()).then(|| b.finish(SHREK3, Checksum::None))
}

/// `<name>.uvx`: an Unreal package with one object, the player's place in the campaign. Its
/// properties are the number of a name, a type and size (0x22 for a whole number), the value.
fn sharpshooter3(d: &[u8]) -> Option<TreeDoc> {
    if d.len() > 1024 || !d.starts_with(&[0xC1, 0x83, 0x2A, 0x9E, 0x80, 0, 0x1D, 0]) {
        return None;
    }
    let mut at = size_at(d, 16)?;
    let mut names = vec![];
    for _ in 0..size_at(d, 12).filter(|n| *n <= 32)? {
        let n = usize::from(*d.get(at)?);
        names.push(d.get(at + 1..at + n)?);
        at += 1 + n + 4;
    }
    let level = names.iter().position(|n| *n == b"iMaxLevel")? as u8;
    if !names.contains(&&b"LadderInfo"[..]) {
        return None;
    }
    let mut places = (at..d.len().saturating_sub(6)).filter(|i| d[*i..i + 2] == [level, 0x22] && le32(d, i + 2) <= 10);
    let place = places.next()? + 2;
    if places.next().is_some() {
        return None;
    }
    let mut b = Builder::new(d);
    b.ranged(&["Last open mission"], place, Kind::I32, 0, 10)?;
    Some(b.finish(SHARPSHOOTER, Checksum::None))
}

/// Where the first of the party of Albert Odyssey is, how far apart they are, and their names.
const PARTY: usize = 0x21;
const MEMBER: usize = 0x34;
const MEMBERS: [(&str, &str); 5] = [("PIKE", "Pike"), ("EKA", "Eka"), ("LEOS", "Leos"), ("GRY", "Gry"), ("AMON", "Amon")];

fn albert_odyssey(d: &[u8]) -> Option<TreeDoc> {
    if MEMBERS.iter().enumerate().any(|(i, m)| !d[PARTY + i * MEMBER..].starts_with(m.0.as_bytes())) {
        return None;
    }
    let mut b = Builder::new(d);
    b.big_endian = true;
    for (i, (_, name)) in MEMBERS.iter().enumerate() {
        let at = PARTY + i * MEMBER;
        for (label, place) in [("HP", 9), ("Most HP", 7), ("MP", 13), ("Most MP", 11)] {
            b.shown(&["Party", name, label], at + place, Kind::U16)?;
        }
        // The highest in public saves.
        b.ranged(&["Party", name, "Experience"], at + 0x23, Kind::U32, 0, 2185)?;
    }
    Some(b.finish(ALBERT, Checksum::None))
}

const SNAKE_SIZE: usize = 20_768;
/// How much of each weapon there is, or -1 when Snake doesn't carry it.
const SNAKE_WEAPONS: usize = 0x98E;
const SNAKE_WEAPON: [(&str, bool); 30] = [
    ("Survival Knife", false),
    ("Fork", false),
    ("Cig Spray", true),
    ("Handkerchief", true),
    ("MK22", true),
    ("M1911A1", true),
    ("EZ Gun", false),
    ("SAA", true),
    ("Patriot", false),
    ("Scorpion", true),
    ("XM16E1", true),
    ("AK-47", true),
    ("M63", true),
    ("M37", true),
    ("SVD", true),
    ("Mosin-Nagant", true),
    ("RPG-7", true),
    ("Torch", false),
    ("Grenade", true),
    ("WP Grenade", true),
    ("Stun Grenade", true),
    ("Chaff Grenade", true),
    ("Smoke Grenade", true),
    ("Magazine", true),
    ("TNT", true),
    ("C3", true),
    ("Claymore", true),
    ("Book", true),
    ("Mousetrap", true),
    ("Directional Microphone", false),
];
const SNAKE_ITEMS: usize = 0xB9A;
const SNAKE_ITEM: [(&str, bool); 9] = [
    ("Life Medicine", true),
    ("Pentazemin", true),
    ("Fake Death Pill", true),
    ("Revival Pill", false),
    ("Cigar", false),
    ("Binoculars", false),
    ("Thermal Goggles", false),
    ("Night Vision Goggles", false),
    ("Camera", false),
];
const SNAKE_BUG_JUICE: usize = 0xBC8;
const SNAKE_MEDICINE: usize = 0xBCC;

fn snake_eater(d: &[u8]) -> Option<TreeDoc> {
    if d[8..12] != [1, 0, 0x28, 0] || crc32(&d[4..]) != le32(d, 0) {
        return None;
    }
    let count = |at: usize| le16(d, at) as i16;
    if (0..30).any(|i| !(-1..=999).contains(&count(SNAKE_WEAPONS + i * 2))) {
        return None;
    }
    let mut b = Builder::new(d);
    for (i, (name, ammo)) in SNAKE_WEAPON.iter().enumerate() {
        let at = SNAKE_WEAPONS + i * 2;
        if *ammo {
            b.ranged(&["Weapons", name], at, Kind::I16, -1, 999)?;
        } else {
            b.ranged(&["Weapons", name], at, Kind::I16, -1, 1)?;
        }
    }
    for (i, (name, many)) in SNAKE_ITEM.iter().enumerate() {
        b.ranged(&["Items", name], SNAKE_ITEMS + i * 2, Kind::I16, 0, if *many { 999 } else { 1 })?;
    }
    b.ranged(&["Items", "Bug Juice"], SNAKE_BUG_JUICE, Kind::I16, 0, 999)?;
    for i in 0..10 {
        b.ranged(&["Medical supplies", &format!("Supply {}", i + 1)], SNAKE_MEDICINE + i * 2, Kind::I16, 0, 99)?;
    }
    Some(b.finish(SNAKE, Checksum::Custom(|d| {
        let sum = crc32(&d[4..]);
        d[..4].copy_from_slice(&sum.to_le_bytes());
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::{put16, put32};
    use serde_json::json;

    fn pinball() -> Vec<u8> {
        let mut d = vec![0; 7266];
        for (at, v) in [(0, 4), (8, 1), (0xC, 5), (0x18, 1), (0x1C, 30), (0x20, 1), (0x28, 10_000), (0x40, 2)] {
            put32(&mut d, at, v);
        }
        d
    }

    fn prince() -> Vec<u8> {
        let mut d = vec![0; POP2_SIZE];
        d[2..7].copy_from_slice(b"FIRST");
        d[POP2_FIRST + 4] = 63;
        d[POP2_FIRST + 8] = 5;
        d
    }

    fn gangster() -> Vec<u8> {
        let mut d = vec![0; 1009];
        for i in 0..8 {
            let at = 0x168 + i * 0x4F;
            d[at..at + 6].copy_from_slice(b"PLAYER");
            d[at + 19..at + 39].fill(0xFF);
        }
        d
    }

    fn crusader() -> Vec<u8> {
        let mut d = vec![0; 819];
        d[0x11D..0x124].copy_from_slice(b"Campai(");
        d[0x1CF] = 12;
        d
    }

    fn spire() -> Vec<u8> {
        let mut d = vec![0; 34_805];
        d[..4].copy_from_slice(b"HERO");
        for i in 0..16 {
            put32(&mut d, 0x20 + i * 4, 50 + i as u32);
        }
        d[0x17A..0x17F].copy_from_slice(b"Ninja");
        d[0x1B2..0x1B7].copy_from_slice(b"Ninja");
        d
    }

    fn robots() -> Vec<u8> {
        let mut d = vec![0; 12_884];
        d[..3].fill(1);
        d[0x35..0x37].fill(1);
        d[0x69..0x6C].copy_from_slice(b"L3:");
        d[0x94..0x98].copy_from_slice(b"V1.3");
        d
    }

    fn knights() -> Vec<u8> {
        let mut d = vec![0xEF, 0xBE, 0, 0, 2, 0, 0, 0];
        for (id, open) in [(b"TSK", 3), (b"WAR", 12)] {
            d.extend(id);
            d.extend([open, 2, 0, 0, 0, 0, 0]);
        }
        d
    }

    fn general() -> Vec<u8> {
        let mut d = b"\x0fCHUNK_GameState".to_vec();
        d.extend([3, 0, 0, 0, 9, 9, 9]);
        d.extend(b"\x0eCHUNK_Campaign");
        d.extend([1 + 4 + 10 + 8, 0, 0, 0, 3, 3]);
        d.extend(b"usa\x09mission04");
        d.extend([0x20, 3, 0, 0, 1, 0, 0, 0]);
        d.extend(b"\x06SG_EOF");
        d
    }

    fn ogre() -> Vec<u8> {
        let mut d = vec![];
        for (name, v) in [("ver", 1u32), ("chapMax", 4), ("dinars", 300), ("chalice_0", 2), ("costumePuss", 1), ("unlockables", 5)] {
            d.extend((name.len() as u16).to_le_bytes());
            d.extend(name.as_bytes());
            d.push(0);
            d.extend(v.to_le_bytes());
        }
        d.resize(2048, 0xFF);
        d
    }

    fn snake() -> Vec<u8> {
        let mut d = vec![0; SNAKE_SIZE];
        d[8..12].copy_from_slice(&[1, 0, 0x28, 0]);
        put16(&mut d, SNAKE_WEAPONS + 8, 60);
        put16(&mut d, SNAKE_WEAPONS + 10, 0xFFFF);
        let sum = crc32(&d[4..]);
        put32(&mut d, 0, sum);
        d
    }

    fn eldean() -> Vec<u8> {
        let mut d = vec![0; 796];
        for (i, (name, _)) in MEMBERS.iter().enumerate() {
            let at = PARTY + i * MEMBER;
            d[at..at + name.len()].copy_from_slice(name.as_bytes());
            d[at + 8] = 38;
            d[at + 10] = 38;
        }
        d
    }

    fn marine() -> Vec<u8> {
        let mut d = vec![0xC1, 0x83, 0x2A, 0x9E, 0x80, 0, 0x1D, 0, 1, 0, 0, 0, 3, 0, 0, 0, 0x40, 0, 0, 0];
        d.resize(0x40, 0);
        for n in ["None", "LadderInfo", "iMaxLevel"] {
            d.push(n.len() as u8 + 1);
            d.extend(n.as_bytes());
            d.extend([0, 0x10, 0, 7, 0]);
        }
        d.extend([1, 5, 0x82, 2, 0x22, 4, 0, 0, 0, 0, 9, 7, 0, 0]);
        d
    }

    /// One value of every game: what it reads, a change, and how many bytes that moves.
    #[test]
    fn reads_and_changes_every_game() {
        for (d, kind, path, now, new, moved) in [
            (pinball(), CREEP, "/Score", json!(10_000), json!(10_001), 1),
            (prince(), POP2, "/Saves/Slot 1/Minutes left", json!(63), json!(75), 1),
            (gangster(), GTA1, "/Players/Player 2/Heist Almighty", json!(-1), json!(0), 4),
            (crusader(), TRAILS, "/Trails/First Edition trail", json!(12), json!(50), 1),
            (spire(), BATTLESPIRE, "/Attributes/Strength/Now", json!(50), json!(100), 1),
            (robots(), ZED, "/Open/Level 4", json!(false), json!(true), 1),
            (knights(), KAM, "/Campaigns/The Shattered Kingdom", json!(4), json!(20), 1),
            (general(), GENERALS, "/Experience", json!(800), json!(5000), 2),
            (ogre(), SHREK3, "/Unlocked/Extra 2", json!(false), json!(true), 1),
            (eldean(), ALBERT, "/Party/Eka/Experience", json!(0), json!(2000), 2),
            (marine(), SHARPSHOOTER, "/Last open mission", json!(4), json!(10), 1),
            (snake(), SNAKE, "/Weapons/MK22", json!(60), json!(999), 6),
        ] {
            let mut doc = parse(&d).unwrap_or_else(|| panic!("{kind}"));
            assert_eq!(doc.kind_name, kind);
            assert_eq!(doc.to_bytes().unwrap(), d, "{kind}");
            assert_eq!(doc.view.pointer(path), Some(&now), "{kind}");
            doc.set(path, new.clone()).unwrap();
            let out = doc.to_bytes().unwrap();
            let n = out.iter().zip(&d).filter(|(a, b)| a != b).count();
            assert!(n <= moved && n > 0, "{kind}: {n}");
            assert_eq!(parse(&out).unwrap().view.pointer(path), Some(&new), "{kind}");
        }
    }

    #[test]
    fn leaves_other_files_alone() {
        for size in [7266, POP2_SIZE, 1009, 819, 34_805, 12_884, 2048, SNAKE_SIZE] {
            for fill in [0, 1, 0xFF] {
                assert!(parse(&vec![fill; size]).is_none(), "{size}");
            }
        }
        let mut d = general();
        d.pop();
        assert!(parse(&d).is_none());
        assert!(parse(&knights()[..20]).is_none());
        // A chapter that can't be.
        let mut d = ogre();
        let at = d.windows(9).position(|w| w == b"chalice_0").unwrap();
        d.splice(at - 2..at + 9, *b"\x12\0chalice_4294967295");
        d.truncate(2048);
        assert!(parse(&d).unwrap().view.get("Chalices").is_none());
    }

    /// Runs of edits, saved and read back.
    #[test]
    fn runs_of_edits_hold() {
        for (name, d) in [
            ("pinball", pinball()),
            ("prince", prince()),
            ("gangster", gangster()),
            ("crusader", crusader()),
            ("spire", spire()),
            ("robots", robots()),
            ("knights", knights()),
            ("general", general()),
            ("ogre", ogre()),
            ("eldean", eldean()),
            ("marine", marine()),
            ("snake", snake()),
        ] {
            crate::edit_fuzz::edits_hold(name, &d, 10);
        }
    }
}
