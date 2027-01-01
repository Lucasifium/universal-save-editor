//! Blast Corps (Nintendo 64): the cartridge's own memory (`.eep`, or the start of an emulator's
//! combined `.srm`) or the game's note on a Controller Pak, which holds four games.
//!
//! A game's first 0x100 bytes end in four one-byte sums, each over the remainders of every fourth
//! block of 0x20 bytes. The points, the rank and how far the game is follow from the levels.
//!
//! Layout after RyudoSynbios/game-tools-collection (MIT; see THIRD_PARTY_NOTICES.md).

use super::bytes::be32;
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::mpk;
use crate::tree::TreeDoc;

pub const KIND: &str = "Blast Corps save";

const EEPROM: usize = 0x200;
/// How far apart the four games of a Controller Pak are.
const SLOT: usize = 0xe00;
const SUMMED: usize = 0x100;

const RANKS: [&str; 31] = [
    "Rookie Wrecker", "Trained Crusher", "Experienced Ravager", "Decorated Damager", "Professional Razer", "Expert Destroyer",
    "Gifted Ruiner", "Accomplished Conqueror", "Master Despoiler", "Demolition Fanatic", "Grand Eradicator", "Heavy Duty Waster",
    "Total Pulveriser", "Champion Ransacker", "Mechanical Maestro", "Chief Obliterator", "Commanding Desolator",
    "Supreme Devastator", "Ultimate Annihilator", "Levelling Legend", "Destructive Psychopath", "Mindless Desecrator",
    "Hysterical Claustrophobe", "Uncontrollable Madman", "World Class Megalomaniac", "Captain of Carnage",
    "Single Minded Chaosmonger", "Grand High Slaughtermaster", "Lunatic Lord of Havoc", "Armageddon Adept", "You can stop now.",
];
const VEHICLES: [(usize, u32, &str); 12] = [
    (0x13, 1, "Sideswipe"),
    (0x13, 2, "Thunderfist"),
    (0x13, 3, "Skyfall"),
    (0x13, 4, "Ramdozer"),
    (0x13, 5, "Backlash"),
    (0x12, 0, "American Car"),
    (0x12, 1, "J-Bomb"),
    (0x12, 2, "Ballista"),
    (0x12, 5, "Police Car"),
    (0x12, 6, "Van"),
    (0x12, 7, "Racecar"),
    (0x11, 0, "Cyclone Suit"),
];
const SCIENTISTS: [&str; 6] = ["Argent Towers", "Ironstone Mine", "Tempest City", "Oyster Harbour", "Ebony Coast", "Glory Crossing"];

const EASY: usize = 0;
const MEDIUM: usize = 1;
const HARD: usize = 2;
const TRAINING: usize = 3;
const EXTRA: usize = 4;
const GROUPS: [&str; 5] = ["Easy levels", "Medium levels", "Hard levels", "Training levels", "Extra levels"];
/// The levels by their number in the save, in the order of the game.
const LEVELS: [(usize, usize, &str); 57] = [
    (0x00, EASY, "Simian Acres"),
    (0x03, EASY, "Blackridge Works"),
    (0x0a, EASY, "Argent Towers"),
    (0x0f, EASY, "Carrick Point"),
    (0x10, EASY, "Havoc District"),
    (0x02, MEDIUM, "Outland Farm"),
    (0x05, MEDIUM, "Shuttle Gully"),
    (0x0d, MEDIUM, "Ebony Coast"),
    (0x11, MEDIUM, "Ironstone Mine"),
    (0x12, MEDIUM, "Beeton Tracks"),
    (0x1d, MEDIUM, "Echo Marches"),
    (0x21, MEDIUM, "Tempest City"),
    (0x3a, MEDIUM, "Cromlech Court"),
    (0x01, HARD, "Angel City"),
    (0x04, HARD, "Glory Crossing"),
    (0x09, HARD, "Crystal Rift"),
    (0x0c, HARD, "Diamond Sands"),
    (0x0e, HARD, "Oyster Harbour"),
    (0x1a, HARD, "Obsidian Mile"),
    (0x39, HARD, "Ember Hamlet"),
    (0x13, TRAINING, "J-Bomb"),
    (0x37, TRAINING, "Backlash"),
    (0x1c, TRAINING, "Sideswipe"),
    (0x35, TRAINING, "Thunderfist"),
    (0x06, TRAINING, "Salvage Wharf"),
    (0x14, TRAINING, "Jade Plateau"),
    (0x15, TRAINING, "Marine Quarter"),
    (0x22, TRAINING, "Orion Plaza"),
    (0x19, TRAINING, "Sleek Streets"),
    (0x1e, TRAINING, "Kipling Plant"),
    (0x07, TRAINING, "Skyfall"),
    (0x08, TRAINING, "Twilight Foundry"),
    (0x16, TRAINING, "Cooter Creek"),
    (0x0b, TRAINING, "Skerries"),
    (0x1b, TRAINING, "Corvine Bluff"),
    (0x38, TRAINING, "Bison Ridge"),
    (0x25, TRAINING, "Geode Square"),
    (0x3b, TRAINING, "Lizard Island"),
    (0x36, TRAINING, "Saline Watch"),
    (0x24, TRAINING, "Dagger Pass"),
    (0x34, TRAINING, "Magma Peak"),
    (0x29, TRAINING, "Cobalt Quarry"),
    (0x20, TRAINING, "Morgan Hall"),
    (0x30, TRAINING, "Silver Junction"),
    (0x27, TRAINING, "Mica Park"),
    (0x2a, TRAINING, "Moraine Chase"),
    (0x23, TRAINING, "Glander's Ranch"),
    (0x18, TRAINING, "Baboon Catacomb"),
    (0x1f, TRAINING, "Falchion Field"),
    (0x33, TRAINING, "Dark Heartland"),
    (0x17, TRAINING, "Gibbon's Gate"),
    (0x32, EXTRA, "Shuttle Clear"),
    (0x28, EXTRA, "Moon"),
    (0x2b, EXTRA, "Mercury"),
    (0x2c, EXTRA, "Venus"),
    (0x2d, EXTRA, "Mars"),
    (0x2e, EXTRA, "Neptune"),
];
const SHUTTLE_CLEAR: usize = 0x32;
const MOON: usize = 0x28;

/// The places of the values a game keeps, from its start.
const POINTS: usize = 0xa;
const RANK: usize = 0xc;
const MONEY: usize = 0x14;
const LEVEL: usize = 0x18;
const RESCUED: usize = 0x90;
const PROGRESS: usize = 0x91;
const SUMS: usize = 0xfc;
/// Only the cartridge: the best time of each level and its check.
const TIMES: usize = 0x100;

fn sums(d: &[u8]) -> [u8; 4] {
    let mut out = [0u8; 4];
    for (i, block) in d[..SUMMED].chunks(0x20).enumerate() {
        let mut rest = 0u8;
        for (k, byte) in block.iter().chain([&0]).enumerate() {
            let byte = if i * 0x20 + k >= SUMS { 0 } else { *byte };
            for bit in (0..8).rev() {
                let over = rest & 0x80 != 0;
                rest = rest << 1 | byte >> bit & 1;
                if over {
                    rest ^= 0x85;
                }
            }
        }
        out[i % 4] = out[i % 4].wrapping_add(rest);
    }
    out
}

fn valid(d: &[u8]) -> bool {
    d.len() >= EEPROM && d[SUMS..SUMMED] == sums(d) && d[0].is_ascii_graphic()
}

fn is_blast(code: &[u8; 4]) -> bool {
    code.starts_with(b"NBC")
}

/// The game's own bytes: the cartridge's memory, or the note.
fn open(d: &[u8]) -> Option<Vec<u8>> {
    if matches!(d.len(), 0x200 | 0x800 | 296_960) && valid(d) {
        return Some(d[..EEPROM].to_vec());
    }
    let note = mpk::take(d, is_blast, false)?.1;
    (note.len() > EEPROM && !slots(&note).is_empty()).then_some(note)
}

fn put_back(outer: &[u8], new: &[u8]) -> Vec<u8> {
    if new.len() == EEPROM {
        return [new, &outer[EEPROM..]].concat();
    }
    mpk::put(outer, new, is_blast, false)
}

/// Where each game in use starts.
fn slots(d: &[u8]) -> Vec<usize> {
    let all = if d.len() == EEPROM { 1 } else { 4 };
    (0..all).map(|i| i * SLOT).filter(|at| d.get(*at..).is_some_and(valid)).collect()
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

fn cleared(level: u8) -> bool {
    (1..=5).contains(&level)
}

/// Works out the points, the rank and how far the game is from the medals.
fn tally(d: &mut [u8]) {
    let (mut done, mut medals, mut on_earth) = ([0usize; 5], [0usize; 5], [0usize; 5]);
    for (i, group, _) in LEVELS {
        let level = d[LEVEL + i];
        if !cleared(level) {
            continue;
        }
        if group <= HARD || i == SHUTTLE_CLEAR {
            done[group] += 1;
        }
        medals[usize::from(level) - 1] += 1;
        if group != EXTRA || i == SHUTTLE_CLEAR {
            on_earth[usize::from(level) - 1] += 1;
        }
    }
    let gold = medals[2] + medals[3];
    let again = d[PROGRESS] >= 0xb;
    let steps: &[(bool, u8)] = &if again {
        vec![(gold == 57, 0xc), (medals[3] == 57, 0xd)]
    } else {
        vec![
            (done[EASY] == 5, 2),
            (done[MEDIUM] == 8, 3),
            (done[HARD] == 7, 4),
            ((d[RESCUED] & 0x3f).count_ones() == 6, 6),
            (done[EXTRA] == 1, 7),
            (cleared(d[LEVEL + MOON]), 8),
            (on_earth[2] + on_earth[3] == 52, 9),
            (gold == 57, 0xa),
        ]
    };
    let start = if again { 0xb } else { 1 };
    let progress = steps.iter().take_while(|s| s.0).last().map_or(start, |s| s.1);
    let points = done.iter().sum::<usize>() * if again { 6 } else { 3 } + medals[0] + 2 * medals[1] + 3 * medals[2] + 4 * medals[3];
    let points = if points == 354 { 360 } else { points };
    d[PROGRESS] = progress;
    d[RANK] = (points / 12) as u8;
    d[POINTS..RANK].copy_from_slice(&(points as u16).to_be_bytes());
    // Three hidden ones: the opening, the ending and the way to the shuttle.
    d[LEVEL + 0x2f] = 5;
    d[LEVEL + 0x31] = if progress >= 5 { 5 } else { 0 };
    d[LEVEL + 0x26] = if progress >= 7 { 5 } else { 0 };
}

fn fix(d: &mut Vec<u8>, old: &[u8]) {
    let decides = |d: &[u8]| (d[LEVEL..LEVEL + 0x3c].to_vec(), d[RESCUED]);
    for at in slots(old) {
        let (d, old) = (&mut d[at..at + EEPROM], &old[at..at + EEPROM]);
        if decides(d) != decides(old) {
            tally(d);
            for (i, _, _) in LEVELS {
                let time = TIMES + i * 4;
                match (cleared(old[LEVEL + i]), cleared(d[LEVEL + i])) {
                    (false, true) => d[time..time + 4].copy_from_slice(&[0, 0, 0x55, 0xaa]),
                    (true, false) => d[time..time + 4].fill(0xff),
                    _ => {}
                }
            }
        }
        let new = sums(d);
        d[SUMS..SUMMED].copy_from_slice(&new);
    }
}

pub fn parse(save: &[u8]) -> Result<TreeDoc, String> {
    let d = open(save).ok_or(problem!(OtherFile, "not a Blast Corps save"))?;
    let mut b = Builder::new(&d);
    b.inside(save, put_back);
    b.big_endian = true;
    b.info(&["Info", "Slots in use"], slots(&d).len());
    for at in slots(&d) {
        let slot = format!("Slot {}", at / SLOT + 1);
        let slot = slot.as_str();
        let name: String = d[at..at + 7].iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect();
        b.info(&[slot, "Name"], name);
        b.info(&[slot, "Rank"], RANKS.get(usize::from(d[at + RANK])).copied().unwrap_or("-"));
        b.info(&[slot, "Points"], be32(&d, at + POINTS - 2) & 0xffff);
        b.ranged(&[slot, "Money"], at + MONEY, Kind::U32, 0, OPEN);
        for (byte, bit, vehicle) in VEHICLES {
            b.tick(&[slot, "Vehicles", vehicle], at + byte, Kind::U8, bit);
        }
        // On a Controller Pak every level also keeps what was knocked down in it.
        let cartridge = d.len() == EEPROM;
        for (scientist, bit) in SCIENTISTS.iter().zip(0..) {
            let path = [slot, "Scientists", scientist];
            b.tick(&path, at + RESCUED, Kind::U8, bit);
            b.moves(&path);
        }
        for (i, group, level) in LEVELS {
            let path = [slot, "Levels", level];
            b.info(&[slot, "Levels", level, "Group"], GROUPS[group]);
            let path = [path[0], path[1], path[2], "Medal"];
            let place = at + LEVEL + i;
            let mut medals = vec![("-", u64::from(d[place] & 8))];
            medals.extend([("Bronze", 1), ("Silver", 2), ("Gold", 3), ("Platinum", 4)]);
            if group <= HARD {
                medals.insert(1, ("Path cleared", 5));
            }
            let medals: Vec<(String, u64)> = medals.into_iter().map(|(n, v)| (n.to_string(), v)).collect();
            if cartridge {
                b.pick(&path, place, Kind::U8, &medals);
                b.moves(&path);
            } else {
                b.info(&path, medals.iter().find(|m| m.1 == u64::from(d[place])).map_or("-", |m| m.0.as_str()));
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Against(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up cartridge with the first level cleared.
#[cfg(test)]
pub(crate) fn sample() -> Vec<u8> {
    let mut d = vec![0; EEPROM];
    d[..6].copy_from_slice(b"PLAYER");
    d[MONEY + 2] = 9;
    d[LEVEL] = 3;
    d[TIMES..].fill(0xff);
    tally(&mut d);
    let new = sums(&d);
    d[SUMS..SUMMED].copy_from_slice(&new);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_medal_moves_the_points_and_starts_the_time() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Slot 1"]["Points"], 6);
        for level in ["Blackridge Works", "Argent Towers", "Carrick Point", "Havoc District"] {
            doc.set(&format!("/Slot 1/Levels/{level}/Medal"), "Platinum".into()).unwrap();
        }
        let new = doc.to_bytes().unwrap();
        let again = parse(&new).unwrap();
        assert_eq!((&again.view["Slot 1"]["Points"], &again.view["Slot 1"]["Rank"]), (&34.into(), &"Experienced Ravager".into()));
        assert_eq!((new[PROGRESS], &new[TIMES + 12..TIMES + 16]), (2, &[0, 0, 0x55, 0xaa][..]));
    }

    #[test]
    fn a_pak_keeps_its_levels() {
        let mut note = vec![0; SLOT * 4];
        note[SLOT..SLOT + EEPROM].copy_from_slice(&sample());
        let pak = mpk::build(&[(*b"NBCE", note), (*b"NSFE", vec![7; 256])]);
        let mut doc = parse(&pak).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), pak);
        doc.set("/Slot 2/Money", 5000.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Slot 2"]["Money"], 5000);
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Blast Corps", &sample(), 40);
    }
}
