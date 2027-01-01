//! Characters of the Amiga versions of SSI's Gold Box role-playing games, one to a file: Pool of
//! Radiance (`CHRDATA1.sav`), Curse of the Azure Bonds and the two Savage Frontier games (`.guy`),
//! Secret of the Silver Blades (`.guy`, `.who`), Champions of Krynn (`CHRDATA1.sav`), Pools of
//! Darkness (`.pc`) and The Dark Queen of Krynn (`.qch`). What a character carries follows the
//! record in most of them. There is no checksum.
//!
//! Every game keeps the same record with parts added or taken out: a name of 16 bytes, the six
//! abilities and the percentage of an 18 Strength (each twice from the second game on: as rolled
//! and as it is now), race, class, age and Hit Points, seven kinds of money (copper, silver,
//! electrum, gold, platinum, gems, jewelry), a level for each class, and the experience. Numbers
//! are big-endian. The order of the fields was checked against the PC layouts in the coab project
//! (facts only).

use super::bytes::{be16_or_0 as be16, be32};
use super::fields::{open_to, Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

#[derive(Clone, Copy)]
struct Game {
    kind: &'static str,
    len: usize,
    name: usize,
    stats: usize,
    /// Each ability is there twice.
    pairs: bool,
    /// Race and class, where they are known.
    race: Option<usize>,
    class: Option<usize>,
    races: &'static [&'static str],
    age: usize,
    /// The most Hit Points and the ones left, and whether they take two bytes.
    hp: (usize, bool),
    hp_now: (usize, bool),
    /// The first of the kinds of money, with their names.
    money: (usize, &'static [&'static str]),
    levels: Option<(usize, &'static [&'static str])>,
    exp: usize,
    /// What tells games with the same record apart.
    is: fn(&[u8]) -> bool,
}

const STATS: [&str; 6] = ["Strength", "Intelligence", "Wisdom", "Dexterity", "Constitution", "Charisma"];
const RACES: &[&str] = &["Monster", "Dwarf", "Elf", "Gnome", "Half-Elf", "Halfling", "Half-Orc", "Human"];
const CLASSES: [&str; 17] = [
    "Cleric",
    "Druid",
    "Fighter",
    "Paladin",
    "Ranger",
    "Magic-User",
    "Thief",
    "Monk",
    "Cleric/Fighter",
    "Cleric/Fighter/Magic-User",
    "Cleric/Ranger",
    "Cleric/Magic-User",
    "Cleric/Thief",
    "Fighter/Magic-User",
    "Fighter/Thief",
    "Fighter/Magic-User/Thief",
    "Magic-User/Thief",
];
const COINS: &[&str] = &["Copper", "Silver", "Electrum", "Gold", "Platinum", "Gems", "Jewelry"];
const LEVELS: &[&str] = &["Cleric", "Druid", "Fighter", "Paladin", "Ranger", "Magic-User", "Thief", "Monk"];
const KNIGHT: usize = 7;

pub const POOL: &str = "Pool of Radiance character";
pub const AZURE: &str = "Curse of the Azure Bonds character";
pub const FRONTIER: &str = "Savage Frontier character";
pub const BLADES: &str = "Secret of the Silver Blades character";
pub const KRYNN: &str = "Champions of Krynn character";
pub const DARKNESS: &str = "Pools of Darkness character";
pub const QUEEN: &str = "The Dark Queen of Krynn character";

/// The five colours of the character's picture. The first games keep two in a byte.
fn paired_colours(d: &[u8]) -> bool {
    d[0x14a..0x14f].iter().any(|c| *c >= 0x20)
}

const SECOND: Game = Game {
    kind: AZURE,
    len: 0x1aa,
    name: 0,
    stats: 0x10,
    pairs: true,
    race: Some(0x74),
    class: Some(0x75),
    races: RACES,
    age: 0x76,
    hp: (0x78, false),
    hp_now: (0x1a9, false),
    money: (0xfc, COINS),
    levels: Some((0x10a, LEVELS)),
    exp: 0x128,
    is: paired_colours,
};

static GAMES: [Game; 7] = [
    Game {
        kind: POOL,
        len: 0x120,
        stats: 0x10,
        pairs: false,
        race: Some(0x2e),
        class: Some(0x2f),
        age: 0x30,
        hp: (0x32, false),
        hp_now: (0x11d, false),
        money: (0x8a, COINS),
        levels: Some((0x98, LEVELS)),
        exp: 0xae,
        is: |d| d.len() == 0x120,
        ..SECOND
    },
    SECOND,
    Game { kind: FRONTIER, is: |d| !paired_colours(d), ..SECOND },
    Game {
        kind: BLADES,
        len: 0x154,
        race: None,
        class: Some(0x6c),
        races: &[],
        age: 0x6e,
        hp: (0x70, false),
        hp_now: (0x152, false),
        money: (0x9e, COINS),
        // Monks are gone.
        levels: Some((0xac, LEVELS.split_at(KNIGHT).0)),
        exp: 0xc8,
        is: |_| true,
        ..SECOND
    },
    Game {
        kind: KRYNN,
        len: 0x1aa,
        race: None,
        class: Some(0x5c),
        races: &[],
        age: 0x62,
        hp: (0x64, false),
        hp_now: (0x1a8, false),
        money: (0xfa, &["Gems", "Jewelry"]),
        levels: Some((0xfe, &["Cleric", "Druid", "Fighter", "Paladin", "Ranger", "Magic-User", "Thief", "Knight"])),
        exp: 0x11e,
        is: |d| d.len() == 0x1aa,
        ..SECOND
    },
    Game {
        kind: DARKNESS,
        len: 0x193,
        name: 0x60,
        stats: 0x70,
        race: None,
        class: None,
        races: &[],
        age: 0x7e,
        hp: (0x80, true),
        hp_now: (0x190, true),
        money: (0x4c, &["Platinum", "Gems", "Jewelry"]),
        levels: None,
        exp: 0x44,
        is: |d| d[0x184] == 1,
        ..SECOND
    },
    Game {
        kind: QUEEN,
        len: 0x192,
        name: 0x60,
        stats: 0x70,
        race: None,
        class: None,
        races: &[],
        age: 0x7e,
        hp: (0x80, true),
        hp_now: (0x190, false),
        money: (0x4e, &["Gems", "Jewelry"]),
        levels: None,
        exp: 0x44,
        is: |d| d[0x184] == 0,
        ..SECOND
    },
];

const fn wide(two: bool) -> Kind {
    if two { Kind::U16 } else { Kind::U8 }
}

impl Game {
    fn number(d: &[u8], (at, two): (usize, bool)) -> usize {
        if two { be16(d, at).into() } else { d[at].into() }
    }

    /// Where an ability is: as rolled, then as it is now.
    fn stat(&self, i: usize) -> [usize; 2] {
        if self.pairs { [self.stats + 2 * i, self.stats + 2 * i + 1] } else { [self.stats + i; 2] }
    }

    fn fits(&self, d: &[u8]) -> bool {
        if d.len() < self.len || !(self.is)(d) {
            return false;
        }
        let name = &d[self.name..self.name + 16];
        let end = name.iter().position(|c| *c == 0).unwrap_or(16);
        let named = end > 0 && name[..end].iter().all(|c| (0x20..0x7f).contains(c)) && name[end..].iter().all(|c| *c == 0);
        let stats = (0..6).all(|i| self.stat(i).iter().all(|at| (3..=25).contains(&d[*at])));
        let percent = self.stat(6).iter().all(|at| d[*at] <= 100);
        let (most, left) = (Self::number(d, self.hp), Self::number(d, self.hp_now));
        let kind = self.class.is_none_or(|at| usize::from(d[at]) < CLASSES.len()) && self.race.is_none_or(|at| (1..self.races.len()).contains(&d[at].into()));
        let levels = self.levels.is_none_or(|(at, names)| {
            let l = &d[at..at + names.len()];
            l.iter().all(|x| *x <= 40) && l.iter().any(|x| *x > 0)
        });
        named && stats && percent && (1..=9_999).contains(&most) && left <= 9_999 && kind && levels && (10..5000).contains(&be16(d, self.age)) && be32(d, self.exp) < 100_000_000
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.len() <= 0x2000 && GAMES.iter().any(|g| g.fits(d))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let g = GAMES.iter().find(|g| g.fits(d)).ok_or(problem!(OtherFile, "not a Gold Box character"))?;
    let mut b = Builder::new(d);
    b.big_endian = true;
    let name = &d[g.name..g.name + 16];
    b.info(&["Character", "Name"], String::from_utf8_lossy(name).trim_end_matches('\0').to_string());
    if let Some(at) = g.race {
        b.info(&["Character", "Race"], g.races[usize::from(d[at])]);
    }
    if let Some(at) = g.class {
        let class = usize::from(d[at]);
        b.info(&["Character", "Class"], if g.kind == KRYNN && class == KNIGHT { "Knight" } else { CLASSES[class] });
    }
    b.ranged(&["Character", "Age"], g.age, Kind::U16, 10, open_to(4_999));
    b.ranged(&["Character", "Experience"], g.exp, Kind::U32, 0, open_to(99_999_999));
    b.ranged(&["Character", "HP"], g.hp_now.0, wide(g.hp_now.1), 0, open_to(9_999));
    b.ranged(&["Character", "Max HP"], g.hp.0, wide(g.hp.1), 1, open_to(9_999));
    if let Some((at, names)) = g.levels {
        for (i, class) in names.iter().enumerate().filter(|(i, _)| d[at + i] > 0) {
            b.info(&["Levels", class], d[at + i]);
        }
    }
    let groups: &[&str] = if g.pairs { &["Abilities", "Abilities now"] } else { &["Abilities"] };
    for (part, group) in groups.iter().enumerate() {
        for (i, stat) in STATS.iter().enumerate() {
            b.ranged(&[group, stat], g.stat(i)[part], Kind::U8, 3, 25);
        }
        b.ranged(&[group, "Strength %"], g.stat(6)[part], Kind::U8, 0, 100);
    }
    for (i, coin) in g.money.1.iter().enumerate() {
        b.ranged(&["Money", coin], g.money.0 + 2 * i, Kind::U16, 0, OPEN);
    }
    Ok(b.finish(g.kind, Checksum::None).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(g: &Game) -> Vec<u8> {
        let mut d = vec![0; g.len];
        d[g.name..g.name + 4].copy_from_slice(b"HERO");
        for i in 0..6 {
            for at in g.stat(i) {
                d[at] = 12;
            }
        }
        if let Some(at) = g.race {
            d[at] = 7;
        }
        if let Some(at) = g.class {
            d[at] = 2;
        }
        if let Some((at, _)) = g.levels {
            d[at + 2] = 5;
        }
        d[g.age + 1] = 20;
        d[g.hp.0 + usize::from(g.hp.1)] = 30;
        d[g.hp_now.0 + usize::from(g.hp_now.1)] = 24;
        d[g.exp + 2..g.exp + 4].copy_from_slice(&[0x4e, 0x20]);
        if g.kind == AZURE {
            d[0x14a] = 0xb3;
        }
        if g.kind == DARKNESS {
            d[0x184] = 1;
        }
        d
    }

    #[test]
    fn each_game_is_told_apart_and_edited() {
        for g in &GAMES {
            let d = sample(g);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, g.kind);
            assert_eq!(doc.to_bytes().unwrap(), d, "{}", g.kind);
            assert_eq!(doc.view.pointer("/Character/Experience").unwrap(), 20_000);
            assert_eq!(doc.view.pointer("/Character/HP").unwrap(), 24);
            doc.set("/Money/Gems", 300.into()).unwrap();
            doc.set("/Abilities/Strength", 18.into()).unwrap();
            assert!(doc.set("/Abilities/Strength %", 101.into()).is_err());
            let out = doc.to_bytes().unwrap();
            let gems = g.money.0 + 2 * g.money.1.iter().position(|m| *m == "Gems").unwrap();
            assert_eq!(be16(&out, gems), 300);
            assert_eq!(out[g.stats], 18);
            assert_eq!(parse(&out).unwrap().kind_name, g.kind);
            crate::edit_fuzz::edits_hold(g.kind, &d, 20);
        }
    }

    #[test]
    fn other_files_are_left_alone() {
        let mut d = sample(&GAMES[0]);
        d[0x11] = 200;
        assert!(!looks(&d));
        assert!(!looks(&[0; 0x200]));
        assert!(!looks(&[0x41; 0x200]));
    }
}
