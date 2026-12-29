//! More games of `consoles`: what the table can't say about Super Mario World, Pikmin 3, Yoshi's
//! Crafted World, Captain Toad: Treasure Tracker and Bayonetta 2.

use super::bytes::{le16_or_0, le32_or_0};
use super::consoles::{choices, one, tables, Game};
use super::crc32;
use super::fields::{read, Builder, Checksum, Choices, Kind};

pub const SUPER_WORLD: &str = "Super Mario World save";
pub const PIKMIN_3: &str = "Pikmin 3 save";
pub const CRAFTED: &str = "Yoshi's Crafted World save";
pub const TRACKER: &str = "Captain Toad: Treasure Tracker save";
pub const BAYONETTA_2: &str = "Bayonetta 2 save";

pub(super) fn games() -> Vec<Game> {
    let game = |key, kind, slots, more, seal| Game { key, kind, slots, more, seal };
    vec![
        game("smw", SUPER_WORLD, dinosaur_land, |_, _| {}, Checksum::Against(seal_land)),
        game("pk3", PIKMIN_3, |d| one(planet(d)), |b, d| {
            let day = word(d, 8, true);
            b.info(&["Status", "Day"], day);
            b.ranged(&["Status", "Juice"], 0x10, Kind::F32, 0, 99);
        }, Checksum::None),
        game("ycw", CRAFTED, |d| one(d.len() == 9860 && d.starts_with(b"\x01\0\0\0emag\x01\0\0\0yalp\x01\0\0\0\xB5\x02\0\0")), |_, _| {}, Checksum::None),
        game("toad", TRACKER, |d| courses(d).map(|c| vec![(String::new(), c.0)]).unwrap_or_default(), stages, Checksum::Against(seal_stages)),
        game("bay", BAYONETTA_2, |d| one(matches!((d.len(), le32_or_0(d, 0)), (44_544, 0x0702_1420) | (45_056, 0x2014_0207))), wardrobe, Checksum::None),
    ]
}

/// The Wii U keeps the numbers of these the other way round.
pub(super) fn big(key: &str, d: &[u8]) -> bool {
    match key {
        "pk3" => true,
        "toad" => le32_or_0(d, 12) == TOAD.swap_bytes(),
        "bay" => d.len() == 44_544,
        _ => false,
    }
}

fn word(d: &[u8], at: usize, big: bool) -> u32 {
    read(d, at, Kind::U32, big).and_then(|v| v.as_u64()).unwrap_or(0) as u32
}

/// Super Mario World: three slots, then a copy of each. The 16-bit number behind the bytes of a
/// slot brings their sum to a set value.
const SLOT: usize = 143;
const COPIES: usize = 3 * SLOT;
const WHOLE: u16 = 0x5A5A;

fn land_sum(s: &[u8]) -> u16 {
    WHOLE.wrapping_sub(s[..SLOT - 2].iter().map(|b| u16::from(*b)).sum())
}

fn good_land(d: &[u8], at: usize) -> bool {
    le16_or_0(d, at + SLOT - 2) == land_sum(&d[at..at + SLOT])
}

fn dinosaur_land(d: &[u8]) -> Vec<(String, usize)> {
    if d.len() != 0x800 || d[2 * COPIES..].iter().any(|b| *b != d[0x7FF]) {
        return vec![];
    }
    (0..3).map(|i| (format!("Slot {}", i + 1), i * SLOT)).filter(|s| good_land(d, s.1)).collect()
}

fn seal_land(d: &mut Vec<u8>, old: &[u8]) {
    for at in (0..3).map(|i| i * SLOT) {
        if d[at..at + SLOT] != old[at..at + SLOT] {
            let sum = land_sum(&d[at..at + SLOT]);
            d[at + SLOT - 2..at + SLOT].copy_from_slice(&sum.to_le_bytes());
            d.copy_within(at..at + SLOT, at + COPIES);
        }
    }
}

/// Nothing marks a day of Pikmin 3: it starts with two addresses of the Wii U's memory that are
/// near each other, then the day.
fn planet(d: &[u8]) -> bool {
    let of = |at| word(d, at, true);
    matches!(d.len(), 4995 | 5015) && matches!(d[0], 0x77 | 0x78) && of(0).abs_diff(of(4)) < 0x1_0000 && of(8) <= 999 && of(0x14) <= 99
}

/// Captain Toad's own mark in the file it shares with other games of the studio.
const TOAD: u32 = 7;
const COURSE: usize = 40;
const OPEN: u32 = 1;
const CLEAR: u32 = 1 << 1;
const LOCKED: u32 = 1 << 2;
const FRESH: u32 = 1 << 3;
const CHALLENGE: u32 = 1 << 5;
const COMPLETE: u32 = 1 << 16;

/// Where the courses are, and how many.
fn courses(d: &[u8]) -> Option<(usize, usize)> {
    if d.len() != 0x800C || !matches!(le32_or_0(d, 12), TOAD | 0x0700_0000) {
        return None;
    }
    let big = big("toad", d);
    let number = |at| word(d, at, big) as usize;
    if number(0) != crc32(&d[4..]) as usize || number(4) > 2 || !matches!(number(0x1C), 520 | 544) {
        return None;
    }
    let mut at = 0x20 + number(0x1C);
    let seasons = if big || number(4) < 2 { 5 } else { 6 };
    for _ in 0..seasons {
        if number(at) != 60 {
            return None;
        }
        at += 64;
    }
    let count = number(at);
    (count <= 213).then_some((at + 4, count))
}

struct Stage {
    id: usize,
    episode: &'static str,
    gems: bool,
    challenge: bool,
    pixel: bool,
    name: &'static str,
}

/// The stages of the release that this save is from: the Wii U's has four of its own where the
/// others have four of Super Mario Odyssey.
fn list(big: bool, count: usize) -> impl Iterator<Item = Stage> {
    let of = |l: &'static str| {
        let (key, name) = l.split_once(':')?;
        let [id, episode, has] = key.split('.').map(|n| n.parse::<usize>().ok()).collect::<Option<Vec<_>>>()?.try_into().ok()?;
        let episode = *["Episode 1", "Episode 2", "Episode 3", "Bonus episode", "Special episode", "VR"].get(episode.wrapping_sub(1))?;
        Some((Stage { id, episode, gems: has & 1 > 0, challenge: has & 2 > 0, pixel: has & 4 > 0, name }, has))
    };
    tables().lists["toad"].iter().filter_map(move |l| of(l)).filter(move |(s, has)| s.id < count && has & if big { 16 } else { 8 } == 0).map(|(s, _)| s)
}

fn stages(b: &mut Builder, d: &[u8]) {
    let Some((first, count)) = courses(d) else { return };
    let big = b.big_endian;
    b.ranged(&["Status", "Lives"], 0x20 + 16, Kind::U32, 0, 99);
    for (i, what) in ["Episode 2", "Episode 3", "Bonus episode"].into_iter().enumerate() {
        b.tick(&["Unlocked episodes", what], 0x20, Kind::U32, i as u32);
    }
    for s in list(big, count) {
        let at = first + s.id * COURSE;
        let mut tick = |what: &str, at: usize, bit: u32| {
            b.tick(&[s.episode, s.name, what], at, Kind::U32, bit);
        };
        tick("Cleared", at, 1);
        if s.gems {
            (0..3).for_each(|i| tick(&format!("Super Gem {}", i + 1), at + 24, i));
        }
        if s.challenge {
            tick("Challenge", at, 5);
        }
        if s.pixel {
            tick("Pixel Toad", at, 8);
        }
    }
}

/// Opens a page once something was done on it, marks it as complete when nothing is left to do, and
/// writes the sum.
fn seal_stages(d: &mut Vec<u8>, old: &[u8]) {
    let Some((first, count)) = courses(old).filter(|_| d[..] != *old) else { return };
    let big = big("toad", d);
    let bytes = |n: u32| if big { n.to_be_bytes() } else { n.to_le_bytes() };
    for s in list(big, count) {
        let at = first + s.id * COURSE;
        if d[at..at + COURSE] == old[at..at + COURSE] {
            continue;
        }
        let mut flags = word(d, at, big);
        let gems = word(d, at + 24, big) & 7;
        if flags & (CLEAR | CHALLENGE) != 0 || gems > 0 {
            flags = (flags | OPEN) & !(LOCKED | FRESH);
        }
        let done = flags & CLEAR != 0 && (!s.gems || gems == 7) && (!s.challenge || flags & CHALLENGE != 0);
        flags = if done { flags | COMPLETE } else { flags & !COMPLETE };
        d[at..at + 4].copy_from_slice(&bytes(flags));
    }
    let sum = crc32(&d[4..]);
    d[..4].copy_from_slice(&bytes(sum));
}

/// What Bayonetta 2's fighter wears: the lists depend on who it is.
fn wardrobe(b: &mut Builder, d: &[u8]) {
    let who = word(d, 0xA324, b.big_endian);
    let mut pick = |what: &str, list: String, at: usize| {
        if let Some(list) = tables().lists.get(list.as_str()) {
            b.pick_from(&["Equipment", what], at, Kind::U32, &Choices::new(&choices(list)));
        }
    };
    pick("Costume", format!("bay.c{who}"), 0xA318);
    (0..4).for_each(|i| pick(&format!("Weapon {}", i + 1), format!("bay.w{who}"), 0xA210 + i * 4));
}

#[cfg(test)]
pub(super) fn sample(key: &str) -> Vec<u8> {
    let put = |d: &mut [u8], at: usize, bytes: &[u8]| d[at..at + bytes.len()].copy_from_slice(bytes);
    match key {
        "smw" => {
            let mut d = vec![0; 0x800];
            for at in [0, COPIES] {
                d[at + 0x8C] = 12;
                let sum = land_sum(&d[at..at + SLOT]);
                put(&mut d, at + SLOT - 2, &sum.to_le_bytes());
            }
            d
        }
        "pk3" => {
            let mut d = vec![0; 4995];
            put(&mut d, 0, &[0x77, 1, 0, 0, 0x77, 1, 0x20, 0, 0, 0, 0, 9, 0, 0, 0, 0, 0x41, 0x20]);
            d
        }
        "ycw" => {
            let mut d = vec![0; 9860];
            put(&mut d, 0, b"\x01\0\0\0emag\x01\0\0\0yalp\x01\0\0\0\xB5\x02\0\0");
            d
        }
        "toad" => {
            let mut d = vec![0; 0x800C];
            put(&mut d, 8, &[0, 0, 0x80, 0x0C, 0, 0, 0, 7]);
            put(&mut d, 0x1C, &544u32.to_be_bytes());
            (0..5).for_each(|i| put(&mut d, 0x20 + 544 + i * 64, &60u32.to_be_bytes()));
            put(&mut d, 0x20 + 544 + 5 * 64, &183u32.to_be_bytes());
            let sum = crc32(&d[4..]);
            put(&mut d, 0, &sum.to_be_bytes());
            d
        }
        _ => {
            let mut d = vec![0; 45_056];
            put(&mut d, 0, &[7, 2, 0x14, 0x20]);
            d
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::consoles::parse;
    use super::*;

    #[test]
    fn a_stage_is_complete_once_nothing_is_left() {
        let mut doc = parse(&sample("toad")).unwrap();
        for what in ["Cleared", "Super Gem 1", "Super Gem 2", "Super Gem 3", "Challenge"] {
            doc.set(&format!("/Episode 1/Mushroom Mesa/{what}"), true.into()).unwrap();
        }
        doc.set("/Episode 1/Shy Guy Heights/Super Gem 1", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let (first, _) = courses(&out).unwrap();
        assert_eq!(word(&out, first + 6 * COURSE, true), OPEN | CLEAR | CHALLENGE | COMPLETE);
        assert_eq!(word(&out, first + 9 * COURSE, true), OPEN);
    }

    #[test]
    fn a_slot_of_super_mario_world_goes_to_its_copy() {
        let mut doc = parse(&sample("smw")).unwrap();
        doc.set("/Progress/Exits found/Slot 1", 96.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(good_land(&out, 0) && out[..SLOT] == out[COPIES..COPIES + SLOT]);
        assert_eq!(out[0x8C], 96);
    }
}
