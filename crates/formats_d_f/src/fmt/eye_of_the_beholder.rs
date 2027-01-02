//! Eye of the Beholder, `EOBDATA.SAV` of the PC version: six characters of 243 bytes, then where
//! the party stands, the things in the game and the levels. The second game (`EOBDATA*.SAV`)
//! starts with a name and has longer characters, with more room for the hit points. Places as
//! described by the ScummVM project.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Eye of the Beholder save";
const PEOPLE: usize = 6;

struct Game {
    kind: &'static str,
    len: usize,
    /// Where the first character starts, how long each one is, and how many bytes the hit points
    /// take more than in the first game. Everything behind them moves by as much.
    first: usize,
    record: usize,
    wider: usize,
    levels: u8,
}

const GAMES: [Game; 2] = [
    Game { kind: KIND, len: 33_101, first: 0, record: 243, wider: 0, levels: 12 },
    Game { kind: "Eye of the Beholder II save", len: 46_891, first: 20, record: 345, wider: 2, levels: 16 },
];

impl Game {
    /// The dungeon level follows the characters.
    fn level(&self) -> usize {
        self.first + PEOPLE * self.record
    }
}

const RACES: [&str; 6] = ["Human", "Elf", "Half-elf", "Dwarf", "Gnome", "Halfling"];
const CLASSES: [&str; 15] = [
    "Fighter", "Ranger", "Paladin", "Mage", "Cleric", "Thief", "Fighter/Cleric", "Fighter/Thief", "Fighter/Mage", "Fighter/Mage/Thief", "Thief/Mage",
    "Cleric/Thief", "Fighter/Cleric/Mage", "Ranger/Cleric", "Cleric/Mage",
];
/// How many classes each of those is made of: each has a level and experience of its own.
const PARTS: [usize; 15] = [1, 1, 1, 1, 1, 1, 2, 2, 2, 3, 2, 2, 3, 2, 2];
const ALIGNMENTS: [&str; 9] = [
    "Lawful Good", "Neutral Good", "Chaotic Good", "Lawful Neutral", "True Neutral", "Chaotic Neutral", "Lawful Evil", "Neutral Evil", "Chaotic Evil",
];
/// Each attribute now, with what it returns to right behind it.
const STATS: [(&str, usize); 6] = [("Strength", 13), ("Intelligence", 17), ("Wisdom", 19), ("Dexterity", 21), ("Constitution", 23), ("Charisma", 25)];
const PARTS_OF: [[&str; 2]; 3] = [["Level", "Experience"], ["Second class level", "Second class experience"], ["Third class level", "Third class experience"]];
const EXPERIENCE_MOST: i64 = OPEN;

fn people(d: &[u8]) -> Option<(&'static Game, Vec<(usize, String)>)> {
    let game = GAMES.iter().find(|g| g.len == d.len())?;
    if !(1..=game.levels).contains(&d[game.level()]) || d[game.level() + 1] != 0 {
        return None;
    }
    let mut out: Vec<(usize, String)> = Vec::new();
    for i in 0..PEOPLE {
        let at = game.first + i * game.record;
        let r = &d[at..at + game.record];
        // A character's own number, which moves along when the party is put in another order.
        if usize::from(r[0]) >= PEOPLE {
            return None;
        }
        // The first bit is set for a place that is taken.
        if r[1] & 1 == 0 {
            continue;
        }
        let text = r[2..13].split(|b| *b == 0).next()?;
        let rest = &r[game.wider..];
        if text.is_empty() || !text.iter().all(|b| (0x20..0x7F).contains(b)) || rest[31] >= 12 || usize::from(rest[32]) >= CLASSES.len() || rest[33] >= 9 || rest[35] > 100 {
            return None;
        }
        let own = String::from_utf8_lossy(text).trim_end().to_string();
        let same = out.iter().filter(|(_, n)| *n == own || n.starts_with(&format!("{own} ("))).count();
        out.push((at, if same > 0 { format!("{own} ({})", same + 1) } else { own }));
    }
    (!out.is_empty()).then_some((game, out))
}

pub fn looks(d: &[u8]) -> bool {
    people(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (game, people) = people(d).ok_or(problem!(OtherFile, "This is not an Eye of the Beholder save"))?;
    let mut b = Builder::new(d);
    b.info(&["Party", "Dungeon level"], d[game.level()]);
    b.info(&["Party", "Characters"], people.len());
    for (at, who) in &people {
        let (at, who) = (*at, who.as_str());
        let rest = at + game.wider;
        let class = usize::from(d[rest + 32]);
        b.info(&["Characters", who, "Race"], RACES[usize::from(d[rest + 31] / 2)]);
        b.info(&["Characters", who, "Class"], CLASSES[class]);
        b.named(&["Characters", who, "Alignment"], rest + 33, Kind::U8, &ALIGNMENTS);
        if game.wider > 0 {
            b.ranged(&["Characters", who, "Hit points"], at + 27, Kind::I16, 0, OPEN);
            b.ranged(&["Characters", who, "Max hit points"], at + 29, Kind::I16, 1, OPEN);
        // Below zero is kept as a number above 127: such a character can't be helped from here.
        } else if d[at + 27] < 128 && d[at + 28] < 128 {
            b.ranged(&["Characters", who, "Hit points"], at + 27, Kind::U8, 0, 127);
            b.ranged(&["Characters", who, "Max hit points"], at + 28, Kind::U8, 1, 127);
        }
        b.ranged(&["Characters", who, "Food"], rest + 35, Kind::U8, 0, 100);
        for (i, [level, experience]) in PARTS_OF.into_iter().enumerate().take(PARTS[class]) {
            b.ranged(&["Experience", who, level], rest + 36 + i, Kind::U8, 1, 20);
            b.ranged(&["Experience", who, experience], rest + 39 + 4 * i, Kind::U32, 0, EXPERIENCE_MOST);
        }
        // The number shown is the one an attribute returns to. The one in play stands before it
        // and is written too, or a drained or raised character would keep the old score.
        for (n, o) in STATS {
            b.ranged(&["Attributes", who, n], at + o + 1, Kind::U8, 1, 25);
            b.mirror(&["Attributes", who, n], at + o);
        }
        b.ranged(&["Attributes", who, "Strength (%)"], at + 16, Kind::U8, 0, 100);
        b.mirror(&["Attributes", who, "Strength (%)"], at + 15);
    }
    Ok(b.finish(game.kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEN: usize = GAMES[0].len;
    const RECORD: usize = GAMES[0].record;
    const LEVEL: usize = PEOPLE * RECORD;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        d[LEVEL] = 3;
        for i in 0..PEOPLE {
            d[i * RECORD] = i as u8;
        }
        for (i, name) in [(0, b"ALDA"), (2, b"BRAN")] {
            let r = &mut d[i * RECORD..(i + 1) * RECORD];
            r[1] = 1;
            r[2..6].copy_from_slice(name);
            r[13..29].copy_from_slice(&[18, 18, 50, 50, 9, 9, 12, 12, 11, 11, 9, 9, 9, 9, 20, 21]);
            (r[31], r[32], r[35], r[36], r[37], r[40]) = (3, 6, 99, 3, 2, 0x10);
        }
        d
    }

    #[test]
    fn characters_change() {
        let mut d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = |p: &str| doc.view.pointer(p).unwrap().clone();
        assert_eq!(v("/Characters/BRAN/Class"), "Fighter/Cleric");
        assert_eq!(v("/Characters/BRAN/Race"), "Elf");
        assert_eq!(v("/Experience/ALDA/Experience"), 4096);
        assert!(doc.view.pointer("/Experience/ALDA/Third class level").is_none());
        doc.set("/Characters/BRAN/Max hit points", 90.into()).unwrap();
        doc.set("/Attributes/BRAN/Wisdom", 18.into()).unwrap();
        doc.set("/Experience/BRAN/Second class experience", 256.into()).unwrap();
        let r = 2 * RECORD;
        (d[r + 28], d[r + 19], d[r + 20], d[r + 44]) = (90, 18, 18, 1);
        assert_eq!(doc.to_bytes().unwrap(), d);
        // A drained score is set as well.
        d[r + 13] = 15;
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Attributes/BRAN/Strength").unwrap(), 18);
        doc.set("/Attributes/BRAN/Strength", 17.into()).unwrap();
        (d[r + 13], d[r + 14]) = (17, 17);
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    /// The same party with the wider hit points of the second game.
    fn second() -> Vec<u8> {
        let (first, game) = (sample(), &GAMES[1]);
        let mut d = vec![0; game.len];
        d[..4].copy_from_slice(b"Gate");
        d[game.level()] = 3;
        for (i, r) in first.chunks(RECORD).take(PEOPLE).enumerate() {
            let own = &mut d[game.first + i * game.record..][..game.record];
            own[..28].copy_from_slice(&r[..28]);
            own[29] = r[28];
            own[31..RECORD + 2].copy_from_slice(&r[29..]);
        }
        d
    }

    #[test]
    fn the_second_game_has_longer_characters() {
        let mut d = second();
        let mut doc = parse(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (GAMES[1].kind, d.clone()));
        for part in ["Attributes", "Experience", "Characters"] {
            assert_eq!(doc.view[part], parse(&sample()).unwrap().view[part]);
        }
        doc.set("/Characters/BRAN/Hit points", 300.into()).unwrap();
        doc.set("/Experience/BRAN/Second class experience", 256.into()).unwrap();
        let r = 20 + 2 * 345;
        (d[r + 27], d[r + 28], d[r + 46]) = (44, 1, 1);
        assert_eq!(doc.to_bytes().unwrap(), d);
        crate::edit_fuzz::edits_hold("sample", &d, 30);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
