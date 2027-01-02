//! Four more games of the second PlayStation for the same table (see the parent modules): X-Men
//! Legends II, Crash Bandicoot: The Wrath of Cortex, Def Jam: Fight for NY and Fight Night Round 3.

use super::*;
use crate::fmt::deadspace2::mc02_sum;
use crate::fmt::{crc32, crc32_raw};

pub const LEGENDS: &str = "X-Men Legends II save";
pub const CORTEX: &str = "Crash Bandicoot: The Wrath of Cortex save";
pub const FIGHT_FOR_NY: &str = "Def Jam: Fight for NY save";
pub const ROUND_3: &str = "Fight Night Round 3 save";

/// X-Men Legends II: the line the menu shows and its CRC-32, then the save. The save's CRC-32 goes
/// on from the first one.
const LEGENDS_SIZE: usize = 0x2FC98;
const LINE: usize = 0x80;
const LINE_SUM: usize = 0x80;
const BODY: usize = 0x98;
const BODY_SUM: usize = 0x90;
const HEROES: [&str; 18] = [
    "Bishop", "Colossus", "Cyclops", "Deadpool", "Gambit", "Iceman", "Iron Man", "Juggernaut", "Magneto", "Nightcrawler", "Phoenix", "Professor X", "Rogue", "Scarlet Witch", "Storm", "Sunfire", "Toad",
    "Wolverine",
];
/// A hero has the names of four powers, each in 21 bytes, and the four stats this far behind them.
const POWER: usize = 21;
const STATS: usize = 0x62;

fn legends_sum(d: &[u8]) -> u32 {
    !crc32_raw(!crc32(&d[..LINE]), &d[BODY..])
}

/// Where the stats of each hero start. What a hero wears makes the space between two of them longer
/// or shorter. The stats are there twice, and the level is behind them.
fn heroes(d: &[u8]) -> Vec<usize> {
    let power = |at: usize| {
        let name = &d[at..at + POWER - 1];
        let n = name.iter().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || **c == b'_').count();
        name[n..].iter().all(|c| *c == 0).then_some(n)
    };
    let mut found = vec![];
    let mut at = BODY;
    while at + 0x100 < 0x8000.min(d.len()) && found.len() < HEROES.len() {
        let names: Option<usize> = (0..4).map(|i| power(at + i * POWER)).sum();
        let stats = at + STATS;
        if d[at - 1] <= 0x20 && names.is_some_and(|n| n > 0) && d[stats..stats + 4] == d[stats + 4..stats + 8] && (1..=99).contains(&d[stats + 12]) {
            found.push(stats);
            at = stats + 12;
        } else {
            at += 1;
        }
    }
    found
}

/// The Wrath of Cortex: 35 levels, bosses among them, each with what was won there.
const CORTEX_SIZE: usize = 0x1030;
const LEVEL: usize = 0x28;
const LEVEL_STEP: usize = 0x1C;
const LEVELS: usize = 35;
const BEATEN: u32 = 0x800;
/// The share of the game that is done, then how many crystals, relics, gems, second gems and gems
/// of all kinds there are.
const DONE: usize = 0x3FF;

fn won(d: &[u8]) -> impl Iterator<Item = u32> + '_ {
    (0..LEVELS).map(|i| le32_or_0(d, LEVEL + i * LEVEL_STEP))
}

fn cortex_counts(d: &[u8]) -> [u8; 6] {
    let with = |mask: u32| won(d).filter(|w| w & mask != 0).count() as u8;
    let (crystals, relics, gems, second, colored) = (with(8), with(7), with(0x10), with(0x20), with(0x7C0));
    let all = gems + second + colored;
    [crystals + relics + all + with(BEATEN), crystals, relics, gems, second, all]
}

/// EA's container: 28 bytes, a part for the menu and the rest, with a sum for each.
fn container(d: &[u8]) -> Option<[(usize, std::ops::Range<usize>); 3]> {
    let menu = 0x1C + le32_or_0(d, 8) as usize;
    let good = d.starts_with(b"20CM") && le32_or_0(d, 4) as usize == d.len() && menu < d.len() && menu + le32_or_0(d, 12) as usize == d.len();
    good.then(|| [(0x10, 0x1C..menu), (0x14, menu..d.len()), (0x18, 0..0x18)])
}

fn contained(d: &[u8], size: usize) -> bool {
    d.len() == size && container(d).is_some_and(|parts| parts.into_iter().all(|(at, part)| le32_or_0(d, at) == mc02_sum(&d[part])))
}

pub fn slots(key: &str, d: &[u8]) -> Vec<(String, usize)> {
    let one = |yes: bool| if yes { vec![("Value".to_string(), 0)] } else { vec![] };
    match key {
        "xml2" if d.len() == LEGENDS_SIZE && le32_or_0(d, LINE_SUM) == crc32(&d[..LINE]) && le32_or_0(d, BODY_SUM) == legends_sum(d) => {
            let found = heroes(d);
            // The names go by their order, so all have to be there.
            if found.len() == HEROES.len() { HEROES.iter().zip(found).map(|(name, at)| (name.to_string(), at)).collect() } else { vec![] }
        }
        "woc" => one(d.len() == CORTEX_SIZE && d[11] == 100 && d[0x102B] == 1 && won(d).all(|w| w <= 0xFFF) && has(d, DONE, &cortex_counts(d))),
        "ffny" => one(contained(d, 22888) && has(d, 0x1C, b"DJFFNY::User")),
        // The settings are in a file of the same kind, without a boxer.
        "fnr3" => one(contained(d, 14364) && le32_or_0(d, 0x1C) == 0x1E73 && d[0x128..0x13A].iter().any(|b| *b != 0)),
        _ => vec![],
    }
}

/// Heroes and levels have their values side by side.
pub fn place<'a>(key: &str, group: &'a str, name: &'a str, column: &'a str) -> Option<[&'a str; 3]> {
    match key {
        "xml2" => Some([group, column, name]),
        "woc" if group != "Status" => Some(["Levels", name, group]),
        _ => None,
    }
}

/// The step that makes a game's own checks again after an edit.
pub fn seal_of(key: &str) -> Option<Checksum> {
    Some(match key {
        "xml2" => Checksum::Against(|d, before| {
            for stats in heroes(before) {
                d.copy_within(stats..stats + 4, stats + 4);
            }
            let sum = legends_sum(d);
            put(d, BODY_SUM, &sum.to_le_bytes());
        }),
        "woc" => Checksum::Touched(|d, _| {
            let counts = cortex_counts(d);
            put(d, DONE, &counts);
        }),
        "ffny" | "fnr3" => Checksum::Touched(|d, _| {
            for (at, part) in container(d).into_iter().flatten() {
                let sum = mc02_sum(&d[part]);
                put(d, at, &sum.to_le_bytes());
            }
        }),
        _ => return None,
    })
}

/// A small save of a game with one slot in use, for the tests of the parent modules.
#[cfg(any(test, feature = "testing"))]
pub fn sample(key: &str) -> Vec<u8> {
    let mut d = vec![0; [("xml2", LEGENDS_SIZE), ("woc", CORTEX_SIZE), ("ffny", 22888)].into_iter().find(|s| s.0 == key).map_or(14364, |s| s.1)];
    let len = d.len() as u32;
    match key {
        "xml2" => {
            put(&mut d, 0, b"10:20 - Sanctuary (Normal)");
            for i in 0..HEROES.len() {
                // What each wears takes some room more.
                let at = 0xB00 + i * 0x240 + i % 5 * 7;
                put(&mut d, at - 1, &[8]);
                put(&mut d, at, b"power1");
                put(&mut d, at + 3 * POWER, b"blocking");
                put(&mut d, at + STATS, &[10, 20, 30, i as u8, 10, 20, 30, i as u8, 5, 0, 1, 0, 40]);
            }
            let sum = crc32(&d[..LINE]);
            put(&mut d, LINE_SUM, &sum.to_le_bytes());
            let sum = legends_sum(&d);
            put(&mut d, BODY_SUM, &sum.to_le_bytes());
        }
        "woc" => {
            put(&mut d, 0, b"PLAYER  \0\x01\0d");
            put(&mut d, 0x102B, &[1]);
            put(&mut d, LEVEL, &[0x1B]);
            put(&mut d, LEVEL + 21 * LEVEL_STEP, &BEATEN.to_le_bytes());
            put(&mut d, 0x3FC, &[53, 5]);
            let counts = cortex_counts(&d);
            put(&mut d, DONE, &counts);
        }
        _ => {
            let menu: u32 = if key == "ffny" { 0x40 } else { 0x1C };
            put(&mut d, 0, b"20CM");
            put(&mut d, 4, &[len.to_le_bytes(), menu.to_le_bytes(), (len - 0x1C - menu).to_le_bytes()].concat());
            if key == "ffny" {
                put(&mut d, 0x1C, b"DJFFNY::User 17");
                put(&mut d, 0x70, &44_011u32.to_le_bytes());
                put(&mut d, 0x78, &2_875u32.to_le_bytes());
            } else {
                put(&mut d, 0x1C, &0x1E73u32.to_le_bytes());
                put(&mut d, 0x128, &[25, 0, 25]);
                put(&mut d, 0x1A8, &36_900u32.to_le_bytes());
            }
            if let Some(Checksum::Touched(seal)) = seal_of(key) {
                seal(&mut d, &[]);
            }
        }
    }
    d
}
