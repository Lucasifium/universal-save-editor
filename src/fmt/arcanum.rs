//! Arcanum: Of Steamworks and Magick Obscura (`Slot0001.tfaf`): the files of a slot one after the
//! other, with their names and sizes in the `.tfai` beside it. The hero is an object in the file of
//! the map they stand on. Every object starts with a version, two ids and its type; lists of
//! numbers have a size, a count and a bit for each place in use.
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Arcanum save";
/// Version 119, then the kind of the first id.
const HEAD: [u8; 6] = [119, 0, 0, 0, 1, 0];
/// The object's own id (a GUID) and its type.
const ID: std::ops::Range<usize> = 36..52;
const TYPE: usize = 52;
const HERO: u8 = 15;
const GOLD: u8 = 8;
/// The hero's 28 stats come within this many bytes; a pile of gold is smaller than the second.
const NEAR: usize = 600;
const PILE: usize = 200;
const XP_MAX: i64 = 2_000_000_000;
const GOLD_MAX: i64 = 999_999;
const STATS: [&str; 8] = [tx("Strength"), tx("Dexterity"), tx("Constitution"), tx("Beauty"), tx("Intelligence"), tx("Perception"), tx("Willpower"), tx("Charisma")];
const LEVEL: usize = 17;
const XP: usize = 18;
const ALIGNMENT: usize = 19;
const FATE: usize = 20;
const UNSPENT: usize = 21;
/// Points spent on magick and on technology.
const MAGICK: usize = 22;
const TECH: usize = 23;
const SKILLS: [&str; 12] = [
    tx("Bow"), tx("Dodge"), tx("Melee"), tx("Throwing"), tx("Backstab"), tx("Pick pocket"), tx("Prowling"), tx("Spot trap"), tx("Gambling"), tx("Haggle"),
    tx("Heal"), tx("Persuasion"),
];
const TECH_SKILLS: [&str; 4] = [tx("Repair"), tx("Firearms"), tx("Pick locks"), tx("Disarm traps")];
const TRAINING: [&str; 4] = [tx("None"), tx("Apprentice"), tx("Expert"), tx("Master")];
const COLLEGES: [&str; 16] = [
    tx("Conveyance"), tx("Divination"), tx("Air"), tx("Earth"), tx("Fire"), tx("Water"), tx("Force"), tx("Mental"), tx("Meta"), tx("Morph"), tx("Nature"),
    tx("Black necromancy"), tx("White necromancy"), tx("Phantasm"), tx("Summoning"), tx("Temporal"),
];
/// The college the hero has mastered sits between the colleges and the disciplines.
const DISCIPLINES: usize = 17;
const TECHS: [&str; 8] = [
    tx("Herbology"), tx("Chemistry"), tx("Electric"), tx("Explosives"), tx("Gunsmithy"), tx("Mechanical"), tx("Smithy"), tx("Therapeutics"),
];

/// Where the hero's lists begin.
#[derive(Clone, Copy)]
struct Hero {
    head: usize,
    stats: usize,
    skills: Option<usize>,
    tech_skills: Option<usize>,
    magick: Option<usize>,
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

/// The list of `want` numbers at `at`: where its numbers are (none when it isn't stored) and what
/// follows it.
fn list(d: &[u8], at: usize, want: u32) -> Option<(Option<usize>, usize)> {
    if *d.get(at)? == 0 {
        return Some((None, at + 1));
    }
    let end = at + 13 + 4 * want as usize;
    let words = u32_at(d, end)?;
    let used: u32 = (0..words.min(8) as usize).map(|k| u32_at(d, end + 4 + 4 * k).map_or(0, u32::count_ones)).sum();
    let fits = d[at] == 1 && u32_at(d, at + 1)? == 4 && u32_at(d, at + 5)? == want && words <= 8 && used == want;
    fits.then_some((Some(at + 13), end + 4 + 4 * words as usize))
}

fn object(d: &[u8], at: usize, kind: u8) -> bool {
    d[at..].starts_with(&HEAD) && d.get(at + TYPE..at + TYPE + 4) == Some(&[kind, 0, 0, 0])
}

fn hero_at(d: &[u8], head: usize) -> Option<Hero> {
    let (stats, next) = (head + TYPE + 4..(head + NEAR).min(d.len())).filter(|&k| d[k] == 1).find_map(|k| match list(d, k, 28)? {
        (Some(v), next) => Some((v, next)),
        _ => None,
    })?;
    let stat = |k: usize| u32_at(d, stats + 4 * k).unwrap_or(u32::MAX);
    if !(0..8).all(|k| (1..=20).contains(&stat(k))) || !(1..=51).contains(&stat(LEVEL)) || stat(26) > 1 || stat(27) > 11 {
        return None;
    }
    let (skills, next) = list(d, next, 12)?;
    let (tech_skills, next) = list(d, next, 4)?;
    let (magick, _) = list(d, next, 25)?;
    Some(Hero { head, stats, skills, tech_skills, magick })
}

fn hero(d: &[u8]) -> Option<Hero> {
    let mut found = (0..d.len().saturating_sub(NEAR)).filter(|&k| d[k] == HEAD[0] && object(d, k, HERO)).filter_map(|k| hero_at(d, k));
    let one = found.next()?;
    found.next().is_none().then_some(one)
}

/// The amount in the pile of gold the hero carries: the last number of an object that names them
/// as its owner.
fn gold(d: &[u8], h: Hero) -> Option<usize> {
    let mut owner = vec![2, 0, 0, 0, 0, 0, 0, 0];
    owner.extend(&d[h.head + ID.start..h.head + ID.end]);
    let mut found = (0..d.len()).filter(|&k| d[k] == HEAD[0] && object(d, k, GOLD)).filter_map(|k| {
        let end = d.len().min(k + PILE);
        // The next object may name the same owner.
        let end = d[k + 1..end].windows(HEAD.len()).position(|w| w == HEAD).map_or(end, |p| k + 1 + p);
        let at = d[k..end].windows(owner.len()).position(|w| w == owner)? + k + owner.len() + 4;
        u32_at(&d[..end], at).map(|_| at)
    });
    let one = found.next()?;
    found.next().is_none().then_some(one)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 10_000 && hero(d).is_some()
}

/// The game keeps how many points went into magick and technology beside the points themselves.
fn put(old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut o = new.to_vec();
    let Some(h) = hero(old) else { return o };
    let sum = |d: &[u8], at: Option<usize>, n: usize, mask: u32| at.map_or(0, |at| (0..n).map(|k| u32_at(d, at + 4 * k).unwrap_or(0) & mask).fold(0, u32::wrapping_add));
    let magick = |d: &[u8]| sum(d, h.magick, COLLEGES.len(), !0);
    let tech = |d: &[u8]| sum(d, h.magick.map(|m| m + 4 * DISCIPLINES), TECHS.len(), !0).wrapping_add(sum(d, h.tech_skills, TECH_SKILLS.len(), 63));
    for (k, was, now) in [(MAGICK, magick(old), magick(new)), (TECH, tech(old), tech(new))] {
        let at = h.stats + 4 * k;
        if was != now {
            let v = u32_at(old, at).unwrap_or(0).wrapping_add(now).wrapping_sub(was);
            o[at..at + 4].copy_from_slice(&(v as i32).max(0).to_le_bytes());
        }
    }
    o
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let h = hero(d).ok_or("This save has no character in it.")?;
    let mut b = Builder::new(d);
    let hero = tx("Character");
    let stat = |k: usize| h.stats + 4 * k;
    b.info(&[hero, tx("Level")], u32_at(d, stat(LEVEL)).unwrap_or(0));
    if let Some(at) = gold(d, h) {
        b.ranged(&[hero, tx("Gold")], at, Kind::I32, 1, GOLD_MAX);
    }
    b.ranged(&[hero, tx("Experience")], stat(XP), Kind::I32, 0, XP_MAX);
    b.ranged(&[hero, tx("Unspent points")], stat(UNSPENT), Kind::I32, 0, 56);
    b.ranged(&[hero, tx("Fate points")], stat(FATE), Kind::I32, 0, 100);
    b.ranged(&[hero, tx("Alignment")], stat(ALIGNMENT), Kind::I32, -1000, 1000);
    for (k, name) in STATS.iter().enumerate() {
        b.ranged(&[tx("Attributes"), name], stat(k), Kind::I32, 1, 20);
    }
    let training: Vec<(String, u64)> = TRAINING.iter().zip(0..).map(|(n, k)| (n.to_string(), k)).collect();
    for (at, names) in [(h.skills, &SKILLS[..]), (h.tech_skills, &TECH_SKILLS[..])] {
        for (at, name) in at.into_iter().flat_map(|at| (0..).map(move |k| at + 4 * k)).zip(names) {
            b.bits(&[tx("Skills"), name, tx("Points")], at, Kind::U32, 0, 6, 0, 0, 5);
            b.pick_bits(&[tx("Skills"), name, tx("Training")], at, Kind::U32, 6, 2, &training);
        }
    }
    if let Some(at) = h.magick {
        for (k, name) in COLLEGES.iter().enumerate() {
            b.ranged(&[tx("Magick"), name], at + 4 * k, Kind::I32, 0, 5);
        }
        for (k, name) in TECHS.iter().enumerate() {
            b.ranged(&[tx("Technology"), name], at + 4 * (DISCIPLINES + k), Kind::I32, 0, 7);
        }
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn numbers(d: &mut Vec<u8>, v: &[i32]) {
        d.push(1);
        for n in [4, v.len() as u32, 0x28F3] {
            d.extend(n.to_le_bytes());
        }
        v.iter().for_each(|n| d.extend(n.to_le_bytes()));
        d.extend(2u32.to_le_bytes());
        d.extend(((1u64 << v.len()) - 1).to_le_bytes());
    }

    fn head(d: &mut Vec<u8>, id: u8, kind: u8) {
        d.extend(HEAD);
        d.extend([7; 30]);
        d.extend([id; 16]);
        d.extend([kind, 0, 0, 0]);
    }

    fn sample() -> Vec<u8> {
        let mut d = vec![0xFF; 9000];
        // A pile on the ground right before the hero's own.
        head(&mut d, 4, GOLD);
        d.extend([0; 10]);
        head(&mut d, 5, GOLD);
        d.extend([0; 40]);
        d.extend([1, 2, 0, 0, 0, 0, 0, 0, 0]);
        d.extend([9; 16]);
        d.extend([60, 0, 0, 0]);
        d.extend(629i32.to_le_bytes());
        head(&mut d, 6, GOLD);
        d.extend([0; 90]);
        head(&mut d, 9, HERO);
        d.extend([0; 200]);
        let mut s = [8, 11, 8, 8, 9, 8, 10, 9].to_vec();
        s.extend([0; 20]);
        for (k, v) in [(LEVEL, 7), (XP, 20352), (ALIGNMENT, 235), (FATE, 1), (MAGICK, 5), (25, 20), (26, 1), (27, 3)] {
            s[k] = v;
        }
        numbers(&mut d, &s);
        numbers(&mut d, &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 65]);
        numbers(&mut d, &[0; 4]);
        let mut m = [0; 25];
        (m[0], m[6], m[16]) = (3, 2, -1);
        numbers(&mut d, &m);
        d.extend([0; 2000]);
        d
    }

    #[test]
    fn the_hero_and_their_gold_are_edited() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Character"]["Gold"], 629);
        assert_eq!(doc.view["Character"]["Experience"], 20352);
        assert_eq!(doc.view["Skills"]["Persuasion"]["Training"], "Apprentice");
        doc.set("/Character/Gold", json!(5000)).unwrap();
        doc.set("/Attributes/Strength", json!(20)).unwrap();
        doc.set("/Magick/Fire", json!(4)).unwrap();
        doc.set("/Skills/Repair/Points", json!(3)).unwrap();
        doc.set("/Skills/Repair/Training", json!("Expert")).unwrap();
        doc.set("/Technology/Smithy", json!(2)).unwrap();
        for (path, v) in [("/Attributes/Beauty", 21), ("/Magick/Air", 6), ("/Character/Unspent points", 57), ("/Skills/Bow/Points", 6)] {
            assert!(doc.set(path, json!(v)).is_err(), "{path}");
        }
        let o = doc.to_bytes().unwrap();
        let h = hero(&o).unwrap();
        assert_eq!(u32_at(&o, gold(&o, h).unwrap()), Some(5000));
        assert_eq!([MAGICK, TECH].map(|k| u32_at(&o, h.stats + 4 * k).unwrap()), [9, 5]);
        assert_eq!(u32_at(&o, h.tech_skills.unwrap()), Some(2 << 6 | 3));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Slot0001.tfaf", &sample(), 20);
    }

    #[test]
    fn a_file_without_a_hero_is_not_taken() {
        let mut d = sample();
        let h = hero(&d).unwrap();
        d[h.stats] = 0;
        assert!(!looks(&d));
        assert!(!looks(&vec![119; 20_000]));
    }
}
