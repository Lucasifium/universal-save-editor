//! The Legend of Heroes: Trails of Cold Steel II (493,976 bytes), III (1,311,424 bytes) and IV (1,463,976 bytes),
//! the PC releases (`saveNNN.dat`, `autosaveNN.dat`). III and IV start with a version word pair and the file length
//! at 8. Cold Steel IV has a CRC-32 at 12: the register starts at the body length and is not complemented at the end,
//! over everything after the first 16 bytes. Each save has a place for every character, three bags one after the other
//! (the first is the one in use, see `falcom_bag`), and the sepith and mira of each bag after them.
//!
//! The bags and the checksum follow the public Cold Steel II, III and IV inventory editors (MIT) and the SenPatcher
//! checksum tool; the code here is written for this editor.

use super::falcom_bag::Records;
use super::falcom_cs_items::{CS2, CS3, CS4};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

pub const KIND_CS2: &str = "Trails of Cold Steel II save";
pub const KIND_CS3: &str = "Trails of Cold Steel III save";
pub const KIND_CS4: &str = "Trails of Cold Steel IV save";

const BAG: Records = Records::Long(32);
const BAG_SIZE: usize = 0x1_0000;

struct Game {
    kind: &'static str,
    /// What the file can start with, by the release of the game; the last number is its size.
    headers: [&'static [u32]; 2],
    size: usize,
    bag: usize,
    items: &'static [(u16, u8, &'static str)],
    u_material: (u16, i64),
    sepith: usize,
    mira: usize,
    characters: usize,
    /// From one character to the next, and where the level and experience are.
    stride: usize,
    level: usize,
    experience: usize,
    top_level: i64,
    names: &'static [&'static str],
}

const CLASS_VII: [&str; 10] = ["Rean", "Alisa", "Elliot", "Laura", "Machias", "Emma", "Jusis", "Fie", "Gaius", "Millium"];
const CS2_NAMES: &[&str] = &["Crow", "Sara", "Angelica", "Towa", "Sharon", "Claire", "Toval", "Elise", "Alfin", "", "Lloyd", "Rixia"];
const NEW_CLASS_VII: &[&str] = &["Juna", "Kurt", "Altina", "Musse", "Ash", "Sara", "Aurelia"];

const GAMES: [Game; 3] = [
    Game {
        kind: KIND_CS2,
        headers: [&[0x7_8998, 8], &[0x7_8998, 9]],
        size: 0x7_8998,
        bag: 0x3_54EC,
        items: CS2,
        u_material: (50, 99),
        sepith: 0x6_6194,
        mira: 0x6_61D4,
        characters: 0x484,
        stride: 0x40,
        level: 36,
        experience: 40,
        top_level: 200,
        names: CS2_NAMES,
    },
    Game {
        kind: KIND_CS3,
        headers: [&[2, 1, 0x14_02C0], &[130, 1, 0x14_02C0]],
        size: 0x14_02C0,
        bag: 0x3_65A0,
        items: CS3,
        u_material: (60, 99),
        sepith: 0x6_7648,
        mira: 0x6_76A8,
        characters: 0x49C,
        stride: 0x5C,
        level: 56,
        experience: 52,
        top_level: 99,
        names: NEW_CLASS_VII,
    },
    Game {
        kind: KIND_CS4,
        headers: [&[3, 2, 0x16_56A8]; 2],
        size: 0x16_56A8,
        bag: 0x3_6F1C,
        items: CS4,
        u_material: (60, 999),
        sepith: 0x6_8244,
        mira: 0x6_82A4,
        characters: 0x4D8,
        stride: 0x5C,
        level: 64,
        experience: 60,
        top_level: 200,
        names: NEW_CLASS_VII,
    },
];

fn u16at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn u32at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

/// Falcom's checksum: CRC-32 over `d[16..]` with the body length as the starting value
/// and no final complement.
pub fn checksum(d: &[u8]) -> u32 {
    let mut crc = d.len() as u32 - 16;
    let table = crc32_table();
    for b in &d[16..] {
        crc = table[((crc ^ *b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc
}

fn crc32_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    for (i, e) in t.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *e = c;
    }
    t
}

impl Game {
    fn bag(&self) -> Range<usize> {
        self.bag..self.bag + BAG_SIZE
    }
}

fn game(d: &[u8]) -> Option<&'static Game> {
    GAMES.iter().find(|g| {
        d.len() == g.size
            && g.headers.iter().any(|h| h.iter().enumerate().all(|(i, v)| u32at(d, i * 4) == *v))
            && (g.kind != KIND_CS4 || u32at(d, 12) == checksum(d))
            && BAG.held(&d[g.bag()]).is_some()
    })
}

pub fn looks(d: &[u8]) -> bool {
    game(d).is_some()
}

fn fix_cs4(d: &mut Vec<u8>) {
    if d.len() == GAMES[2].size {
        let c = checksum(d);
        d[12..16].copy_from_slice(&c.to_le_bytes());
    }
}

/// The experience a level starts at. Some characters need 2% more or less than the others.
fn experience(kind: &str, who: usize, level: u32) -> u32 {
    let percent = match (kind, who) {
        (KIND_CS2, 1 | 2 | 7 | 9 | 13 | 14 | 18) | (KIND_CS3, 9) => 102,
        (KIND_CS2, 3 | 4 | 6 | 10 | 11 | 15 | 16 | 21) => 98,
        _ => 100,
    };
    level * (level + 3) * percent
}

/// Items carry their number as a tag, levels "level" and the character's place.
fn put(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let g = GAMES.iter().find(|g| d.len() == g.size).ok_or("This value is out of range")?;
    let mut items = vec![];
    for c in chosen {
        let Some(who) = c.0.strip_prefix("level") else {
            items.push(c);
            continue;
        };
        let (Ok(who), Ok(level)) = (who.parse::<usize>(), c.1.parse::<u16>()) else { return Err("This value is out of range".into()) };
        let at = g.characters + who * g.stride;
        d[at + g.level..at + g.level + 2].copy_from_slice(&level.to_le_bytes());
        d[at + g.experience..at + g.experience + 4].copy_from_slice(&experience(g.kind, who, level.into()).to_le_bytes());
    }
    BAG.refill(&mut d[g.bag()], items)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let g = game(d).ok_or("not a Trails of Cold Steel II, III or IV save")?;
    let mut b = Builder::new(d);
    let mira = i64::from(u32at(d, g.mira));
    b.ranged(&["Party", "Mira"], g.mira, Kind::U32, 0, mira.max(9_999_999));
    for (i, name) in ["Earth", "Water", "Fire", "Wind", "Time", "Space", "Mirage", "Mass"].iter().enumerate() {
        let at = g.sepith + 4 * i;
        b.ranged(&["Sepith", name], at, Kind::U32, 0, i64::from(u32at(d, at)).max(99_999));
    }
    for (i, name) in CLASS_VII.iter().chain(g.names).enumerate() {
        let at = g.characters + i * g.stride;
        let level = i64::from(u16at(d, at + g.level));
        // Those who aren't in the story yet, or not any more, have no health or are at level 1.
        if name.is_empty() || u32at(d, at + 4) == 0 || !(2..=g.top_level).contains(&level) {
            continue;
        }
        b.count(&["Characters", name, "Level"], level, 2, g.top_level, format!("level{i}"));
        b.ranged(&["Characters", name, "HP"], at, Kind::U32, 1, u32at(d, at + 4).into());
        b.ranged(&["Characters", name, "EP"], at + 8, Kind::U16, 0, u16at(d, at + 10).into());
        b.ranged(&["Characters", name, "CP"], at + 12, Kind::U16, 0, u16at(d, at + 14).into());
    }
    BAG.offer(&mut b, &d[g.bag()], g.items, |id, _| if id == g.u_material.0 { g.u_material.1 } else { 99 });
    let sum = if g.kind == KIND_CS4 { Checksum::Custom(fix_cs4) } else { Checksum::None };
    Ok(b.finish_with(g.kind, sum, Some(put)))
}

#[cfg(test)]
mod tests {
    use super::super::falcom_bag::number;
    use super::*;

    fn made(g: &Game) -> Vec<u8> {
        let mut d = vec![0u8; g.size];
        let mut put = |at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        for (i, v) in g.headers[1].iter().enumerate() {
            put(i * 4, *v);
        }
        for i in 0..BAG_SIZE / 32 {
            put(g.bag + i * 32, 9999);
        }
        for (i, (id, n)) in [(0u32, 5u32), (g.u_material.0.into(), 40), (152, 1)].into_iter().enumerate() {
            put(g.bag + i * 32, id | n << 16);
        }
        put(g.mira, 1_166_209);
        put(g.sepith + 28, 10_000);
        put(g.characters, 400);
        put(g.characters + 4, 500);
        put(g.characters + g.level, 50);
        put(g.characters + g.experience, 265_123);
        fix_cs4(&mut d);
        d
    }

    #[test]
    fn checksum_matches_the_value_a_known_implementation_gives() {
        // 0x3B618012: the same bytes through zlib's crc32 with the seed (length - 16) ^ 0xFFFFFFFF, complemented.
        let mut d = vec![0u8; GAMES[2].size];
        for (at, v) in [(0u32, 3u32), (4, 2), (8, 0x16_56A8), (0x3_6F1C, 5 << 16), (0x3_6F3C, 60 | 40 << 16), (0x3_6F5C, 152 | 1 << 16), (0x3_6F7C, 9999)] {
            d[at as usize..at as usize + 4].copy_from_slice(&v.to_le_bytes());
        }
        assert_eq!(checksum(&d), 0x3B61_8012);
    }

    #[test]
    fn items_levels_and_money() {
        for g in &GAMES {
            let d = made(g);
            let mut t = parse(&d).unwrap();
            assert_eq!(t.kind_name, g.kind);
            assert_eq!(t.to_bytes().unwrap(), d, "{}", g.kind);
            assert_eq!((&t.view["Party"]["Mira"], &t.view["Sepith"]["Mass"]), (&1_166_209.into(), &10_000.into()));
            assert_eq!(t.view["Characters"].as_object().unwrap().len(), 1);
            let most = g.u_material.1;
            for (p, v) in [("Items/Supplies/Tear Balm", 0), ("Items/Supplies/Teara Balm", 7), ("Items/Upgrade materials/U-Material", most), ("Characters/Rean/Level", 60), ("Party/Mira", 5)] {
                t.set(&format!("/{p}"), v.into()).unwrap();
            }
            assert!(t.set("/Items/Upgrade materials/U-Material", (most + 1).into()).is_err());
            assert!(t.set("/Items/Supplies/Teara Balm", 100.into()).is_err());
            assert!(t.set("/Characters/Rean/Level", (g.top_level + 1).into()).is_err());
            let out = t.to_bytes().unwrap();
            let held: Vec<_> = BAG.held(&out[g.bag()]).unwrap().iter().map(|r| (number(r), number(&r[2..]))).collect();
            assert_eq!(held, [(g.u_material.0, most as u16), (152, 1), (1, 7)]);
            let at = g.characters;
            assert_eq!((u16at(&out, at + g.level), u32at(&out, at + g.experience), u32at(&out, g.mira)), (60, 378_000, 5));
            assert_eq!(*parse(&out).unwrap().view, *t.view);
            // Everything else stays as it was.
            let mut back = out;
            for r in [12..16, at + g.level..at + g.level + 2, at + g.experience..at + g.experience + 4, g.bag(), g.mira..g.mira + 4] {
                back[r.clone()].copy_from_slice(&d[r]);
            }
            assert!(back == d);
        }
    }

    #[test]
    fn a_broken_save_is_refused() {
        for g in &GAMES {
            let d = made(g);
            let mut full = d.clone();
            full[g.bag()].fill(0);
            fix_cs4(&mut full);
            let mut version = d.clone();
            version[4] ^= 4;
            assert!(looks(&d) && !looks(&full) && !looks(&version) && !looks(&d[1..]));
        }
        let mut sum = made(&GAMES[2]);
        sum[12] ^= 1;
        assert!(!looks(&sum) && !looks(&[]));
    }

    #[test]
    fn every_item_has_its_own_name() {
        for items in [super::super::falcom_cs_items::CS1, CS2, CS3, CS4] {
            assert!(items.is_sorted_by(|a, b| a.0 < b.0));
            let mut names: Vec<_> = items.iter().map(|x| (x.1.to_ascii_uppercase(), x.2)).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), items.len());
        }
    }

    /// CS_SAMPLE = a save of any of the four games.
    #[test]
    fn public_sample_if_given() {
        use crate::formats::{decode_with, encode, Content, Options};
        let Ok(path) = std::env::var("CS_SAMPLE") else { return };
        let file = std::fs::read(path).unwrap();
        let mut opened = decode_with(&file, &Options::default());
        assert!(encode(&opened.layers, &opened.content).unwrap() == file, "unchanged");
        let Content::Tree(doc) = &mut opened.content else { panic!("not opened") };
        assert!(doc.kind_name.starts_with("Trails of Cold Steel"));
        println!("{}: {}", doc.kind_name, doc.view["Characters"]);
        doc.set("/Party/Mira", 1_234_567.into()).unwrap();
        doc.set("/Characters/Rean/Level", 77.into()).unwrap();
        doc.set("/Items/Supplies/Tear Balm", 0.into()).unwrap();
        doc.set("/Items/Supplies/Smoke Grenade", 42.into()).unwrap();
        if let Ok(to) = std::env::var("CS_OUT") {
            std::fs::write(to, encode(&opened.layers, &opened.content).unwrap()).unwrap();
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        for g in &GAMES {
            crate::edit_fuzz::edits_hold(g.kind, &made(g), 30);
        }
    }
}
