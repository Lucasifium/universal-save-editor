//! Trails through Daybreak (Kuro no Kiseki) and Trails in the Sky 1st Chapter (2025), which share an engine.
//!
//! `user.dat` is the save itself, or one zstd frame of it (its own layer). It starts with two numbers and a CRC-32
//! (started at the length it covers and not inverted) of everything after it. Counts of the items are in the order
//! of the item numbers, four bytes each: the count, then marks. A character's experience at a level is 100 × level ×
//! (level + 3).
//!
//! Field positions follow the notes of Trails Save Editor (Kolendi, MIT) and TrailsintheSky1stChapter
//! (turtle-insect, GPL-3.0).

use super::fields::{Builder, Checksum, Kind};
use super::trails_items::{DAYBREAK as DAYBREAK_ITEMS, SKY_1ST as SKY_ITEMS};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const DAYBREAK: &str = "Trails through Daybreak save";
pub const SKY_1ST: &str = "Trails in the Sky 1st Chapter save";
/// Public saves of Daybreak hold up to 66,818.
const SEPITH_CAP: i64 = 50_000;
/// What two public Daybreak saves stop at exactly.
const U_MATERIAL_CAP: i64 = 250;
pub const STACK: i64 = 99;
const MIRA_CAP: i64 = 9_999_999;
const MAX_EXPERIENCE: i64 = 1_009_800;
const SEPITH: [&str; 7] = ["Earth", "Water", "Fire", "Wind", "Time", "Space", "Mirage"];
const DIFFICULTY: [&str; 5] = ["Very Easy", "Easy", "Normal", "Hard", "Nightmare"];
/// Law, Gray and Chaos: the points of the highest level, those of level 3 and the holo core that comes with it.
const ALIGNMENT: [(&str, i64, u32, usize); 3] = [("Law", 120, 60, 3301), ("Gray", 100, 50, 3302), ("Chaos", 75, 30, 3303)];
const ALIGNMENT_AT: usize = 0x11044;

struct Game {
    kind: &'static str,
    size: usize,
    /// Level, experience, HP, max HP, EP, max EP, CP, max CP.
    characters: (usize, usize, &'static [(usize, &'static str)]),
    items: usize,
    names: &'static [(u16, u8, &'static str)],
    sepith: usize,
    /// The difficulty of command battles.
    difficulty: usize,
}

const GAMES: [Game; 2] = [
    Game {
        kind: DAYBREAK,
        size: 0x19_03B0,
        characters: (0x9_BCE0, 1000, &[
            (0, "Van"), (1, "Agnès"), (2, "Feri"), (3, "Aaron"), (4, "Risette"), (5, "Quatre"), (6, "Judith"), (7, "Bergard"), (8, "Zin"), (9, "Kincaid"),
            (10, "Walter"), (11, "Cao"), (12, "Kurogane"), (13, "Elaine"), (14, "Fie"), (15, "Rixia"), (16, "Shizuna"), (17, "Lucrezia"), (18, "Sherid"),
            (19, "Naje"), (20, "Grendel"),
        ]),
        items: 0xB_7068,
        names: DAYBREAK_ITEMS,
        sepith: 0x19_0178,
        difficulty: 0x1_1038,
    },
    Game {
        kind: SKY_1ST,
        size: 0x1F_4008,
        characters: (0x10_258C, 664, &[(0, "Estelle"), (1, "Joshua"), (2, "Scherazard"), (3, "Olivier"), (4, "Kloe"), (5, "Tita"), (6, "Agate"), (7, "Zin")]),
        items: 0x11_671C,
        names: SKY_ITEMS,
        sepith: 0x1F_38D8,
        difficulty: 0x4_1034,
    },
];

fn u32_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}

fn crc(d: &[u8]) -> u32 {
    super::crc32_raw((d.len() - 12) as u32, &d[12..])
}

fn game(d: &[u8]) -> Option<&'static Game> {
    GAMES.iter().find(|g| d.len() == g.size && u32_at(d, 8) == crc(d))
}

#[cfg(test)]
pub fn looks(d: &[u8]) -> bool {
    game(d).is_some()
}

fn fix(d: &mut Vec<u8>) {
    let c = crc(d);
    d[8..12].copy_from_slice(&c.to_le_bytes());
}

/// Items the bag has never held, which also get the mark for a known item, and the alignment points.
fn put(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let daybreak = d.len() == GAMES[0].size;
    let g = &GAMES[usize::from(!daybreak)];
    let mut give = |id: usize, n: u16| {
        let at = g.items + id * 4;
        if daybreak {
            (d[at], d[at + 1]) = (n.min(255) as u8, 2);
        } else {
            d[at..at + 2].copy_from_slice(&n.to_le_bytes());
            d[at + 2] |= 1;
        }
    };
    let mut points = vec![];
    for (tag, n) in chosen {
        let n: u16 = n.parse().map_err(|_| "This value is out of range")?;
        match tag.strip_prefix('L') {
            Some(i) => points.push((i.parse::<usize>().map_err(|_| "This value is out of range")?, n)),
            None if n > 0 => give(tag.parse().map_err(|_| "This item isn't in the save")?, n),
            None => {}
        }
    }
    for (i, n) in points {
        let at = ALIGNMENT_AT + i * 4;
        d[at..at + 2].copy_from_slice(&n.to_le_bytes());
        // The game hands this holo core over when level 3 is reached; one in use has a count of 0 and its marks.
        let (_, _, third, core) = ALIGNMENT[i];
        let at = g.items + core * 4;
        if u32::from(n) >= third && u32_at(d, at) == 0 {
            (d[at], d[at + 1]) = (1, 2);
        }
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let g = game(d).ok_or("not a save of Trails through Daybreak or Trails in the Sky 1st Chapter")?;
    let daybreak = g.kind == DAYBREAK;
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Mira"], g.sepith + 0x20, Kind::U32, 0, MIRA_CAP);
    b.named(&["Party", "Difficulty"], g.difficulty, Kind::U8, &DIFFICULTY);
    if daybreak {
        let field: Vec<(String, u64)> = [("Easy", 1), ("Normal", 2), ("Hard", 3)].map(|(n, v)| (n.to_string(), v)).to_vec();
        b.pick(&["Party", "Field difficulty"], g.difficulty - 4, Kind::U8, &field);
        for (i, (name, most, _, _)) in ALIGNMENT.into_iter().enumerate() {
            let now = u32_at(d, ALIGNMENT_AT + i * 4);
            if now >> 16 == 0x4000 {
                b.count(&["Alignment", name], i64::from(now & 0xFFFF), 0, most, format!("L{i}"));
            }
        }
    }
    for (i, s) in SEPITH.iter().enumerate() {
        b.ranged(&["Sepith", s], g.sepith + i * 4, Kind::U32, 0, SEPITH_CAP);
    }
    b.ranged(&["Sepith", "Mass"], g.sepith + 28, Kind::U32, 0, SEPITH_CAP);
    let (chars, step, who) = g.characters;
    for &(i, name) in who {
        let at = chars + i * step;
        // Nobody has joined yet in an empty record.
        if d[at] == 0 {
            continue;
        }
        let v = |i: usize| i64::from(u32_at(d, at + i * 4));
        b.info(&["Characters", name, "Level"], v(0));
        b.ranged(&["Characters", name, "Experience"], at + 4, Kind::U32, 0, MAX_EXPERIENCE);
        b.ranged(&["Characters", name, "HP"], at + 8, Kind::U32, 0, v(3));
        b.ranged(&["Characters", name, "EP"], at + 16, Kind::U32, 0, v(5));
        b.ranged(&["Characters", name, "CP"], at + 24, Kind::U32, 0, v(7));
    }
    for &(id, kind, name) in g.names {
        let at = g.items + usize::from(id) * 4;
        let most = match (kind, daybreak) {
            // One of each is all there is.
            (b'P' | b'D', _) => 1,
            (b'M', _) if name.starts_with("U-") => U_MATERIAL_CAP,
            _ => STACK,
        };
        // The bag doesn't count what is put on, and there is only one of each of these.
        if most == 1 && d[at] == 0 && u32_at(d, at) != 0 {
            continue;
        }
        let path = ["Items", group(kind), name];
        if u32_at(d, at) == 0 {
            b.count(&path, 0, 0, most, id.to_string());
        } else {
            b.ranged(&path, at, if daybreak { Kind::U8 } else { Kind::U16 }, 0, most);
        }
    }
    Ok(b.finish_with(g.kind, Checksum::Custom(fix), Some(put)))
}

fn group(kind: u8) -> &'static str {
    match kind {
        b'S' => "Supplies",
        b'M' => "Upgrade materials",
        b'I' => "Ingredients",
        b'F' => "Food and drinks",
        b'W' => "Weapons",
        b'T' => "Weapon parts",
        b'A' => "Clothing",
        b'B' => "Shoes",
        b'C' => "Accessories",
        b'Q' => "Quartz",
        b'P' => "Arts plug-ins",
        _ => "Arts drivers",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn sample(g: &Game) -> Vec<u8> {
        let mut d = vec![0u8; g.size];
        let mut put = |at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(0, 1);
        put(4, 1);
        put(g.sepith + 0x20, 1234);
        put(g.difficulty, 0x4000_0002);
        put(g.difficulty - 4, 0x4000_0001);
        for i in 0..3 {
            put(ALIGNMENT_AT + i * 4, 0x4000_0014);
        }
        for (i, v) in [12, 18_500, 300, 700, 90, 100, 10, 200].into_iter().enumerate() {
            put(g.characters.0 + i * 4, v);
        }
        put(g.items + 4, 0x0203);
        put(g.items + 5 * 4, if g.kind == DAYBREAK { 0x0200 } else { 0x1_0000 });
        fix(&mut d);
        d
    }

    #[test]
    fn values_items_and_checksum() {
        for g in &GAMES {
            let daybreak = g.kind == DAYBREAK;
            let mut d = sample(g);
            if !daybreak {
                d[g.items + 4..g.items + 8].copy_from_slice(&[3, 0, 1, 0]);
                fix(&mut d);
            }
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, g.kind);
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Characters"].as_object().unwrap().len(), 1);
            assert_eq!(doc.view["Items"]["Supplies"]["Tear Balm"], 3);
            let first = g.characters.2[0].1;
            for (p, v) in [
                ("/Party/Mira", Value::from(5_000_000)),
                ("/Party/Difficulty", "Nightmare".into()),
                ("/Sepith/Mass", 40_000.into()),
                (&format!("/Characters/{first}/HP"), 700.into()),
                ("/Items/Supplies/Tear Balm", 99.into()),
                ("/Items/Supplies/EP Charge I", 7.into()),
                ("/Items/Supplies/EP Charge II", 8.into()),
                ("/Items/Upgrade materials/U-Material", 250.into()),
            ] {
                doc.set(p, v).unwrap();
            }
            assert!(doc.set("/Items/Supplies/Tear Balm", Value::from(100)).is_err());
            assert!(doc.set(&format!("/Characters/{first}/HP"), Value::from(701)).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!((out.len(), u32_at(&out, 8)), (g.size, crc(&out)));
            assert_eq!(u32_at(&out, g.difficulty), 0x4000_0004);
            assert_eq!(u32_at(&out, g.items + 6 * 4), if daybreak { 0x0208 } else { 0x1_0008 }, "marked as known");
            assert_eq!(*parse(&out).unwrap().view, *doc.view);
        }
    }

    #[test]
    fn alignment_brings_its_holo_core() {
        let g = &GAMES[0];
        let mut doc = parse(&sample(g)).unwrap();
        assert_eq!(doc.view["Alignment"]["Gray"], 20);
        doc.set("/Alignment/Law", 59.into()).unwrap();
        doc.set("/Alignment/Chaos", 30.into()).unwrap();
        assert!(doc.set("/Alignment/Chaos", 76.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(u32_at(&out, ALIGNMENT_AT), 0x4000_003B);
        assert_eq!((u32_at(&out, g.items + 3301 * 4), u32_at(&out, g.items + 3303 * 4)), (0, 0x0201));
        let mut d = sample(g);
        d[g.items + 3303 * 4 + 1] = 2;
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        doc.set("/Alignment/Chaos", 60.into()).unwrap();
        assert_eq!(u32_at(&doc.to_bytes().unwrap(), g.items + 3303 * 4), 0x0200, "in use already");
    }

    #[test]
    fn another_size_or_a_broken_sum_is_refused() {
        let mut d = sample(&GAMES[0]);
        d[100] ^= 1;
        assert!(!looks(&d));
        d.push(0);
        fix(&mut d);
        assert!(!looks(&d));
    }

    #[test]
    fn every_item_fits_the_save_and_has_its_own_name() {
        for g in &GAMES {
            assert!(g.names.is_sorted_by_key(|x| x.0));
            let mut names: Vec<_> = g.names.iter().map(|x| (x.1, x.2)).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), g.names.len());
        }
    }

    /// TRAILS_SAMPLE = a user.dat.
    #[test]
    fn public_sample_if_given() {
        use crate::formats::{decode_with, encode, Content, Options};
        let Ok(path) = std::env::var("TRAILS_SAMPLE") else { return };
        let file = std::fs::read(path).unwrap();
        let mut opened = decode_with(&file, &Options::default());
        let Content::Tree(doc) = &mut opened.content else { panic!("not opened") };
        for p in doc.editable.iter().map(|(p, _)| p.to_string()).collect::<Vec<_>>() {
            if p.starts_with("/Items/Quartz") {
                doc.set(&p, 9.into()).unwrap();
            }
        }
        doc.set("/Party/Mira", 7_654_321.into()).unwrap();
        doc.set("/Items/Food and drinks/Royal Omelette", 5.into()).ok();
        let out = encode(&opened.layers, &opened.content).unwrap();
        assert_eq!(out[..4], file[..4]);
        if out.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) {
            assert_eq!(out[4..9], file[4..9], "the frame header the game writes");
        }
        if let Ok(to) = std::env::var("TRAILS_OUT") {
            std::fs::write(to, out).unwrap();
        }
    }
}
