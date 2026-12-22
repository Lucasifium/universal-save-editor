//! Trails through Daybreak I and II, Trails beyond the Horizon and Trails in the Sky 1st and 2nd Chapter (the
//! remakes), which share an engine.
//!
//! `user.dat` is the save itself, or one zstd frame of it (its own layer). It starts with two numbers and a CRC-32
//! (started at the length it covers and not inverted) of everything after it. `savedata` of the 2nd Chapter holds
//! that frame, the slot's picture and its text; the offsets and sizes of the three are at the start. Counts of the
//! items are in the order of the item numbers, four bytes each: the count, then marks. A character's experience at a
//! level is level × (level + 3) × their own rate, about 100.
//!
//! Field positions follow the notes of Trails Save Editor (Kolendi, MIT) and TrailsintheSky1stChapter
//! (turtle-insect, GPL-3.0).

use super::fields::{Builder, Checksum, Kind};
use super::trails_items::{DAYBREAK as DAYBREAK_ITEMS, DAYBREAK_2 as DAYBREAK_2_ITEMS, HORIZON as HORIZON_ITEMS, SKY_1ST as SKY_ITEMS, SKY_2ND as SKY_2ND_ITEMS};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const DAYBREAK: &str = "Trails through Daybreak save";
pub const DAYBREAK_2: &str = "Trails through Daybreak II save";
pub const HORIZON: &str = "Trails beyond the Horizon save";
pub const SKY_1ST: &str = "Trails in the Sky 1st Chapter save";
pub const SKY_2ND: &str = "Trails in the Sky 2nd Chapter save";
pub const KINDS: [&str; 5] = [DAYBREAK, DAYBREAK_2, HORIZON, SKY_1ST, SKY_2ND];
/// What the public saves of Daybreak stop at exactly.
const U_MATERIAL_CAP: i64 = 250;
pub const STACK: i64 = 99;
const MIRA_CAP: i64 = 9_999_999;
const SEPITH: [&str; 7] = ["Earth", "Water", "Fire", "Wind", "Time", "Space", "Mirage"];
const DIFFICULTY: &[&str] = &["Very Easy", "Easy", "Normal", "Hard", "Nightmare"];
const DIFFICULTY_2ND: &[&str] = &["Very Easy", "Easy", "Normal", "Advanced", "Hard", "Nightmare"];
/// Law, Gray and Chaos: the points of the highest level, those of level 3 and the holo core that comes with it.
const ALIGNMENT: [(&str, i64, u32, usize); 3] = [("Law", 120, 60, 3301), ("Gray", 100, 50, 3302), ("Chaos", 75, 30, 3303)];
const ALIGNMENT_AT: usize = 0x11044;

struct Game {
    kind: &'static str,
    size: usize,
    /// Where the characters are, the size of each, the highest level and, by number, their names and experience rates.
    characters: (usize, usize, i64, &'static [(usize, &'static str, i64)]),
    items: usize,
    names: &'static [(u16, u8, &'static str)],
    /// The most of an item that isn't 99: the first and last item number.
    caps: &'static [(u16, u16, i64)],
    sepith: usize,
    sepith_cap: i64,
    /// Other money, counted from the sepith.
    coins: &'static [(&'static str, usize, i64)],
    /// The difficulty of command battles.
    difficulty: usize,
}

/// The highest level in public saves is where the experience stops; the caps are full stacks or, for what goes on
/// beyond 99, less than the most in them.
const GAMES: [Game; 5] = [
    Game {
        kind: DAYBREAK,
        size: 0x19_03B0,
        characters: (0x9_BCE0, 1000, 99, &[
            (0, "Van", 100), (1, "Agnès", 99), (2, "Feri", 100), (3, "Aaron", 98), (4, "Risette", 102), (5, "Quatre", 101), (6, "Judith", 100),
            (7, "Bergard", 100), (8, "Zin", 100), (9, "Kincaid", 100), (10, "Walter", 100), (11, "Cao", 100), (12, "Kurogane", 100), (13, "Elaine", 100),
            (14, "Fie", 100), (15, "Rixia", 100), (16, "Shizuna", 100), (17, "Lucrezia", 100), (18, "Sherid", 100), (19, "Naje", 100), (20, "Grendel", 100),
        ]),
        items: 0xB_7068,
        names: DAYBREAK_ITEMS,
        caps: &[(45, 46, U_MATERIAL_CAP)],
        sepith: 0x19_0178,
        sepith_cap: 99_999,
        coins: &[],
        difficulty: 0x1_1038,
    },
    Game {
        kind: SKY_1ST,
        size: 0x1F_4008,
        characters: (0x10_258C, 664, 120, &[
            (0, "Estelle", 100), (1, "Joshua", 99), (2, "Scherazard", 98), (3, "Olivier", 100), (4, "Kloe", 101), (5, "Tita", 101), (6, "Agate", 99),
            (7, "Zin", 98),
        ]),
        items: 0x11_671C,
        names: SKY_ITEMS,
        caps: SKY_CAPS,
        sepith: 0x1F_38D8,
        sepith_cap: 90_000,
        coins: &[],
        difficulty: 0x4_1034,
    },
    Game {
        kind: DAYBREAK_2,
        size: 0x27_1918,
        characters: (0x17_762C, 1132, 150, &[
            (0, "Van", 100), (1, "Agnès", 99), (2, "Feri", 100), (3, "Aaron", 98), (4, "Risette", 102), (5, "Quatre", 101), (6, "Judith", 100),
            (7, "Elaine", 100), (8, "Kincaid", 100), (9, "Renne", 100), (10, "Shizuna", 100), (11, "Swin", 100), (12, "Nadia", 100), (13, "Celis", 100),
            (14, "Leon", 100), (15, "Zin", 100), (16, "Fie", 100), (17, "Grendel", 100), (18, "Walter", 100), (19, "Lucrezia", 100), (20, "Kasim", 100),
            (21, "Kurogane", 100), (22, "Jorda", 100), (23, "Ixs", 100), (24, "Harwood", 100), (25, "Xiaolin", 100),
        ]),
        items: 0x19_6AD8,
        names: DAYBREAK_2_ITEMS,
        caps: &[(50, 52, 999), (38, 73, 200), (80, 81, 999)],
        sepith: 0x27_0CB8,
        sepith_cap: 99_999,
        coins: &[("S-Tokens", 0x24, 100_000)],
        difficulty: 0x4_1038,
    },
    Game {
        kind: HORIZON,
        size: 0x29_8C18,
        characters: (0x19_7398, 1252, 150, &[
            (0, "Van", 100), (1, "Agnès", 99), (2, "Feri", 100), (3, "Aaron", 98), (4, "Risette", 102), (5, "Quatre", 101), (6, "Judith", 100),
            (7, "Bergard", 102), (8, "Grendel", 100), (9, "Zin", 102), (10, "Elaine", 100), (11, "Kincaid", 98), (12, "Swin", 98), (13, "Nadia", 99),
            (14, "Rean", 100), (15, "Altina", 98), (16, "Crow", 101), (17, "Rufus", 101), (18, "Kevin", 100), (19, "Fie", 99), (20, "Rixia", 100),
            (21, "Renne", 100), (22, "Shizuna", 100), (23, "Leon", 100), (24, "Celis", 99), (25, "Jorda", 98), (26, "Walter", 98), (27, "Harwood", 98),
            (28, "Lucrezia", 98), (29, "Kasim", 98), (31, "Ryan", 98), (32, "Towa", 100), (33, "Mint", 98), (34, "Alvis", 98), (35, "Lapis", 100),
            (36, "Daswani", 98), (37, "Cao", 98), (38, "Regina", 98),
        ]),
        items: 0x1B_B4B0,
        names: HORIZON_ITEMS,
        caps: &[(38, 99, 200), (100, 101, 999)],
        sepith: 0x29_7960,
        sepith_cap: 99_999,
        coins: &[("G-Tokens", 0x24, 500_000), ("Casino tokens", 0x28, 300_000)],
        difficulty: 0x4_2038,
    },
    Game {
        kind: SKY_2ND,
        size: 0x20_BD50,
        characters: (0x11_4594, 672, 200, &[
            (0, "Estelle", 100), (1, "Joshua", 99), (2, "Scherazard", 98), (3, "Olivier", 100), (4, "Kloe", 101), (5, "Tita", 101), (6, "Agate", 99),
            (7, "Zin", 98), (24, "Josette", 101), (25, "Kevin", 99), (26, "Julia", 99), (27, "Mueller", 98),
        ]),
        items: 0x12_8A44,
        names: SKY_2ND_ITEMS,
        caps: SKY_CAPS,
        sepith: 0x20_B620,
        sepith_cap: 90_000,
        coins: &[("Medals", 0x24, 5_000)],
        difficulty: 0x5_1034,
    },
];
/// U-Materials and what monsters leave behind.
const SKY_CAPS: &[(u16, u16, i64)] = &[(80, 81, 250), (2026, 2039, 200)];

/// Where the frame with the save starts and ends in `savedata` of the 2nd Chapter.
fn frame_2nd(file: &[u8]) -> Option<std::ops::Range<usize>> {
    let n = |at: usize| file.get(at..at + 8).and_then(|b| usize::try_from(u64::from_le_bytes(b.try_into().ok()?)).ok());
    let (start, len, next) = (n(0)?, n(8)?, n(16)?);
    let end = start.checked_add(len)?;
    (start == 40 && next == end && n(32)? == next.checked_add(n(24)?)? && n(32)? <= file.len()).then_some(start..end)
}

/// The save in `savedata` of the 2nd Chapter.
fn unpack_2nd(file: &[u8]) -> Option<Vec<u8>> {
    let frame = file.get(frame_2nd(file)?)?;
    let size = GAMES[4].size;
    let plain = zstd::bulk::decompress(frame, size).ok()?;
    (plain.len() == size).then_some(plain)
}

/// Puts the save back, with the picture and text of the slot moved to where they now start.
fn pack_2nd(file: &[u8], plain: &[u8]) -> Vec<u8> {
    let (Some(frame), Ok(z)) = (frame_2nd(file), crate::formats::zstd_frame(plain)) else { return vec![] };
    let picture = u64::from_le_bytes(file[24..32].try_into().unwrap());
    let next = (frame.start + z.len()) as u64;
    let mut out = file[..frame.start].to_vec();
    for (at, v) in [(8, z.len() as u64), (16, next), (32, next + picture)] {
        out[at..at + 8].copy_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&z);
    out.extend_from_slice(&file[frame.end..]);
    out
}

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
    let g = GAMES.iter().find(|g| g.size == d.len()).ok_or("This value is out of range")?;
    let daybreak = g.kind == DAYBREAK;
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

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let inner = unpack_2nd(file);
    let d = inner.as_deref().unwrap_or(file);
    let g = game(d).ok_or("not a save of a Trails game of this engine")?;
    let daybreak = g.kind == DAYBREAK;
    let mut b = Builder::new(d);
    if inner.is_some() {
        b.inside(file, pack_2nd);
    }
    b.ranged(&["Party", "Mira"], g.sepith + 0x20, Kind::U32, 0, MIRA_CAP);
    for &(name, at, most) in g.coins {
        // Some saves hold more than the limit here, which is only what is known to be safe.
        b.ranged(&["Party", name], g.sepith + at, Kind::U32, 0, most.max(u32_at(d, g.sepith + at).into()));
    }
    b.named(&["Party", "Difficulty"], g.difficulty, Kind::U8, if g.kind == SKY_2ND { DIFFICULTY_2ND } else { DIFFICULTY });
    if ![SKY_1ST, SKY_2ND].contains(&g.kind) {
        let field: Vec<(String, u64)> = [("Easy", 1), ("Normal", 2), ("Hard", 3)].map(|(n, v)| (n.to_string(), v)).to_vec();
        b.pick(&["Party", "Field difficulty"], g.difficulty - 4, Kind::U8, &field);
    }
    if daybreak {
        for (i, (name, most, _, _)) in ALIGNMENT.into_iter().enumerate() {
            let now = u32_at(d, ALIGNMENT_AT + i * 4);
            if now >> 16 == 0x4000 {
                b.count(&["Alignment", name], i64::from(now & 0xFFFF), 0, most, format!("L{i}"));
            }
        }
    }
    for (i, s) in SEPITH.iter().enumerate() {
        b.ranged(&["Sepith", s], g.sepith + i * 4, Kind::U32, 0, g.sepith_cap);
    }
    b.ranged(&["Sepith", "Mass"], g.sepith + 28, Kind::U32, 0, g.sepith_cap);
    let (chars, step, top, who) = g.characters;
    // Horizon has one more number after the HP.
    let more = usize::from(g.kind == HORIZON);
    for &(i, name, rate) in who {
        let at = chars + i * step;
        // Nobody has joined yet in an empty record.
        if d[at] == 0 {
            continue;
        }
        let v = |i: usize| i64::from(u32_at(d, at + i * 4));
        b.info(&["Characters", name, "Level"], v(0));
        b.ranged(&["Characters", name, "Experience"], at + 4, Kind::U32, 0, top * (top + 3) * rate);
        b.ranged(&["Characters", name, "HP"], at + 8, Kind::U32, 0, v(3));
        b.ranged(&["Characters", name, "EP"], at + (4 + more) * 4, Kind::U32, 0, v(5 + more));
        b.ranged(&["Characters", name, "CP"], at + (6 + more) * 4, Kind::U32, 0, v(7 + more));
    }
    for &(id, kind, name) in g.names {
        let at = g.items + usize::from(id) * 4;
        let count = if daybreak { d[at].into() } else { u16::from_le_bytes([d[at], d[at + 1]]) };
        // The mark of an item that was in the bag at some time.
        let known = if daybreak { d[at + 1] != 0 } else { d[at + 2] & 1 != 0 };
        // One of each arts driver and plug-in is all there is.
        let most = if matches!(kind, b'P' | b'D') { 1 } else { g.caps.iter().find(|c| (c.0..=c.1).contains(&id)).map_or(STACK, |c| c.2) };
        // The bag doesn't count what is put on, and there is only one of each of these.
        if most == 1 && count == 0 && known {
            continue;
        }
        let path = ["Items", group(kind), name];
        if count == 0 && !known {
            b.count(&path, 0, 0, most, id.to_string());
        } else {
            b.ranged(&path, at, if daybreak { Kind::U8 } else { Kind::U16 }, 0, most.max(count.into()));
        }
    }
    Ok(b.finish_with(g.kind, Checksum::Custom(fix), Some(put)))
}

pub fn group(kind: u8) -> &'static str {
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
        b'E' => "Elements",
        b'P' => "Arts plug-ins",
        b'K' => "Books",
        b'X' => "Fish and bait",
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
            let first = g.characters.3[0].1;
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
            assert_eq!(u32_at(&out, g.difficulty), if g.kind == SKY_2ND { 0x4000_0005 } else { 0x4000_0004 });
            assert_eq!(u32_at(&out, g.items + 6 * 4), if daybreak { 0x0208 } else { 0x1_0008 }, "marked as known");
            assert_eq!(*parse(&out).unwrap().view, *doc.view);
        }
    }

    #[test]
    fn the_2nd_chapter_keeps_the_picture_and_text() {
        let plain = sample(&GAMES[4]);
        let z = crate::formats::zstd_frame(&plain).unwrap();
        let mut file = vec![];
        for v in [40, z.len(), 40 + z.len(), 7, 47 + z.len()] {
            file.extend_from_slice(&(v as u64).to_le_bytes());
        }
        file.extend_from_slice(&z);
        file.extend_from_slice(b"picturetext");
        let mut doc = parse(&file).unwrap();
        assert_eq!(doc.kind_name, SKY_2ND);
        assert_eq!(doc.to_bytes().unwrap(), file);
        doc.set("/Party/Mira", 77.into()).unwrap();
        doc.set("/Items/Quartz/Action 1", 3.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(out.ends_with(b"picturetext"));
        let again = unpack_2nd(&out).unwrap();
        assert_eq!((again.len(), u32_at(&again, 8)), (plain.len(), crc(&again)));
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        file[16] ^= 1;
        assert!(parse(&file).is_err());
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
        if !file.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) {
            assert!(encode(&opened.layers, &opened.content).unwrap() == file, "unchanged");
        }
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

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(&GAMES[0]), 30);
        crate::edit_fuzz::edits_hold("sample", &sample(&GAMES[4]), 30);
    }
}
