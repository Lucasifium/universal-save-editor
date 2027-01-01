//! Ori and the Will of the Wisps, `saveFile<n>.uberstate`: groups of numbered states, each with a
//! type, and one state that holds Ori: the abilities, Spirit Light, ore, keystones, shards,
//! health, energy and the time played. Nothing is packed or checked.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use crate::tree::TreeDoc;

pub const KIND: &str = "Ori and the Will of the Wisps save";

/// The group and the state that hold Ori, and the group and the state of the difficulty.
const ORI: (u16, u16) = (3440, 37811);
const DIFFICULTY: (u16, u16) = (34543, 30984);

/// The abilities by their place in the list.
const ABILITIES: [(usize, &str); 24] = [
    (0, "Bash"), (2, "Wall Jump"), (4, "Double Jump"), (5, "Launch"), (9, "Glide"), (14, "Water Breath"), (38, "Light Burst"),
    (44, "Grapple"), (49, "Flash"), (61, "Spike"), (64, "Regenerate"), (84, "Spirit Arc"), (85, "Spirit Smash"),
    (87, "Spirit Edge"), (88, "Burrow"), (89, "Dash"), (91, "Swim Dash"), (93, "Spirit Star"), (95, "Seir"), (102, "Blaze"),
    (103, "Sentry"), (105, "Flap"), (107, "Ancestral Light 1"), (108, "Ancestral Light 2"),
];

/// The spirit shards by number.
const SHARDS: [(usize, &str); 31] = [
    (1, "Overcharge"), (2, "Triple Jump"), (3, "Wingclip"), (4, "Bounty"), (5, "Swap"), (8, "Magnet"), (9, "Splinter"),
    (13, "Reckless"), (14, "Quickshot"), (18, "Resilience"), (19, "Light Harvest"), (22, "Vitality"), (23, "Life Harvest"),
    (25, "Energy Harvest"), (26, "Energy"), (27, "Life Pact"), (28, "Last Stand"), (30, "Sense"), (32, "Ultra Bash"),
    (33, "Ultra Grapple"), (34, "Overflow"), (35, "Thorn"), (36, "Catalyst"), (38, "Turmoil"), (39, "Sticky"), (40, "Finesse"),
    (41, "Spirit Surge"), (43, "Lifeforce"), (44, "Deflector"), (46, "Fracture"), (47, "Arcing"),
];

/// Where the parts of the state with Ori start, and where the state ends.
struct Ori {
    abilities: usize,
    purse: usize,
    shards: usize,
    stats: usize,
    difficulty: usize,
    end: usize,
}

const SHARD_COUNT: usize = 48;
const SHARD: usize = 7;

fn count(d: &[u8], at: usize, most: usize) -> Option<usize> {
    let n = u32_at(d, at)? as usize;
    (n <= most).then_some(n)
}

fn ori(d: &[u8], at: usize) -> Option<Ori> {
    let n = count(d, at, 1000)?;
    if n <= ABILITIES[ABILITIES.len() - 1].0 {
        return None;
    }
    let abilities = at + 4;
    // Spirit Light, ore and keystones, with eight empty bytes in front.
    let purse = abilities + n * 3 + 8;
    let seen = purse + 16;
    let worn = seen + 4 + count(d, seen, 1000)? * 4;
    let shards = worn + 4 + count(d, worn, 100)? * 2 + 15;
    if count(d, shards, SHARD_COUNT)? != SHARD_COUNT || (0..SHARD_COUNT).any(|i| d.get(shards + 4 + i * SHARD) != Some(&(i as u8))) {
        return None;
    }
    let stats = shards + 4 + SHARD_COUNT * SHARD;
    let mut at = stats + 44;
    // The parts of the map seen in each area.
    let areas = count(d, at, 1000)?;
    at += 4;
    for _ in 0..areas {
        at += 6 + count(d, at + 2, 100_000)? * 3;
    }
    // Four records of the clock, the place on the map, the saves made and the number of the game.
    at += 4 + count(d, at, 1000)? * 13 + 12 + 4 + 16 + 5;
    let end = at + 8 + 1 + 4 + 4;
    (end <= d.len()).then_some(Ori { abilities, purse, shards, stats, difficulty: at, end })
}

/// Every group in turn, up to the two states that are looked for.
fn find(d: &[u8]) -> Option<(Ori, Option<usize>)> {
    let groups = count(d, 4, 10_000)?;
    let (mut at, mut found, mut difficulty) = (8, None, None);
    for _ in 0..groups {
        let group = u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?);
        let states = count(d, at + 6, 100_000)?;
        at += 10;
        for _ in 0..states {
            let head = d.get(at..at + 3)?;
            let state = u16::from_le_bytes([head[0], head[1]]);
            at += 3;
            at += match head[2] {
                1 | 2 => 4,
                3 | 4 => 1,
                6 => 2,
                5 if (group, state) == ORI && found.is_none() => {
                    let all = ori(d, at)?;
                    let size = all.end - at;
                    found = Some(all);
                    size
                }
                _ => return None,
            };
            if (group, state) == DIFFICULTY && head[2] == 1 {
                difficulty = Some(at - 4);
            }
        }
    }
    (at <= d.len()).then_some((found?, difficulty))
}

pub fn looks(d: &[u8]) -> bool {
    // The version, the groups, and the first group with its version and its states.
    d.len() < 1 << 20 && u32_at(d, 0).is_some_and(|v| (1..100).contains(&v)) && u32_at(d, 10) == Some(1) && find(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (o, difficulty) = find(d).ok_or(problem!(OtherFile, "Not an Ori and the Will of the Wisps save"))?;
    let mut b = Builder::new(d);
    for (i, label) in ["Spirit Light", "Gorlek Ore", "Keystones"].into_iter().enumerate() {
        b.ranged(&["Ori", label], o.purse + i * 4, Kind::I32, 0, i32::MAX.into());
    }
    for (label, at, kind) in [
        ("Shard slots", 0, Kind::I32),
        ("Health", 8, Kind::F32),
        ("Maximum health", 12, Kind::I32),
        ("Energy", 16, Kind::F32),
        ("Maximum energy", 20, Kind::F32),
    ] {
        let most = if at == 0 { 8 } else { i32::MAX.into() };
        b.ranged(&["Ori", label], o.stats + at, kind, 0, most);
    }
    // The difficulty stands three times; one that differs is left alone.
    let copies: Vec<usize> = [Some(o.difficulty), Some(o.difficulty + 4), difficulty].into_iter().flatten().collect();
    if copies.iter().all(|at| u32_at(d, *at) == u32_at(d, o.difficulty)) {
        let path = ["Ori", "Difficulty"];
        if b.named(&path, o.difficulty, Kind::I32, &["Easy", "Normal", "Hard"]).is_some() {
            copies[1..].iter().for_each(|at| b.mirror(&path, *at));
        }
    }
    for (i, name) in ABILITIES {
        b.field(&["Abilities", name, "Owned"], o.abilities + i * 3, Kind::B8);
    }
    for (i, name) in SHARDS {
        let at = o.shards + 4 + i * SHARD;
        b.field(&["Shards", name, "Owned"], at + 3, Kind::B8);
        b.ranged(&["Shards", name, "Level"], at + 1, Kind::U8, 0, 3);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn state(id: u16, kind: u8, value: &[u8]) -> Vec<u8> {
        [&id.to_le_bytes()[..], &[kind], value].concat()
    }

    fn group(id: u16, states: &[Vec<u8>]) -> Vec<u8> {
        [&id.to_le_bytes()[..], &[1, 0, 0, 0], &(states.len() as u32).to_le_bytes(), &states.concat()].concat()
    }

    fn sample() -> Vec<u8> {
        let words = |all: &[u32]| all.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let mut abilities = [0u8, 0, 0xFF].repeat(110);
        abilities[87 * 3] = 1;
        let shards: Vec<u8> = (0..48).flat_map(|i| [i, u8::from(i == 8) * 2, 0, u8::from(i == 8), 1, 0xFF, 0xFF]).collect();
        let stats = words(&[3, 40, 80f32.to_bits(), 80, 5f32.to_bits(), 8f32.to_bits(), 56, 2, 26, 28, 0]);
        let ori = [
            words(&[110]), abilities, vec![0; 8], words(&[1512, 3, 1, 0]), words(&[2, 0, 0x0100_03E8]), words(&[3]), vec![0; 6], vec![0; 15],
            words(&[48]), shards, stats, words(&[1]), vec![1, 0], words(&[2]), vec![0; 6], words(&[4]), vec![0; 52], vec![0; 12],
            words(&[589]), vec![7; 16], vec![0, 14, 0, 0, 0], words(&[2, 2]), vec![0], words(&[0, 0]),
        ];
        let groups = [
            group(192, &[state(80, 3, &[0])]),
            group(937, &[state(5, 6, &[0, 0]), state(6, 2, &[0; 4]), state(7, 1, &[4, 0, 0, 0]), state(8, 4, &[9])]),
            group(ORI.0, &[state(ORI.1, 5, &ori.concat()), state(1, 3, &[1])]),
            group(DIFFICULTY.0, &[state(DIFFICULTY.1, 1, &[2, 0, 0, 0])]),
        ];
        [words(&[11, 4]), groups.concat(), vec![0; 20]].concat()
    }

    #[test]
    fn ori_is_found_among_the_states() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(
            t.view["Ori"],
            json!({"Spirit Light": 1512, "Gorlek Ore": 3, "Keystones": 1, "Shard slots": 3, "Health": 80.0, "Maximum health": 80, "Energy": 5.0, "Maximum energy": 8.0, "Difficulty": "Hard"})
        );
        assert_eq!(t.view["Abilities"]["Spirit Edge"]["Owned"], true);
        assert_eq!(t.view["Abilities"]["Bash"]["Owned"], false);
        assert_eq!(t.view["Shards"]["Magnet"], json!({"Owned": true, "Level": 2}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Ori/Difficulty", json!("Easy")).unwrap();
        t.set("/Ori/Keystones", json!(4)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 4);
        assert_eq!(parse(&out).unwrap().view, t.view);
        for cut in 0..d.len() - 20 {
            assert!(!looks(&d[..cut]));
        }
    }
}
