//! Ninja Gaiden Sigma and Sigma 2 saves from the Master Collection on PC: the lines of the load
//! menu as wide text, then the running game as it was in memory. The menu line repeats the karma,
//! which proves the file is read right. The second game also keeps a CRC-32 of the twelve bytes
//! at 0xA10, among them a second stored number at 0xA14 whose own reach is not known. No edit
//! here touches those bytes, and neither number is worked out again.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const FIRST: &str = "Ninja Gaiden Sigma save";
const SECOND: &str = "Ninja Gaiden Sigma 2 save";
const FIRST_SIZE: usize = 240_976;
const SECOND_SIZE: usize = 35_968;
const MENU: usize = 0x100;
const MENU_END: usize = 0x300;

/// The place in the first game, which its menu line also has.
const AREA: usize = 0x3820c;
/// Essence and karma of both characters of the first game, one record after another.
const HEROES: [(&str, usize, usize); 2] = [("Ryu", 0x3882c, 0x384cc), ("Rachel", 0x39c7c, 0x3991c)];
const MOST_FIRST: i64 = 999_999_999;

/// The four characters of the second game, one record after another; every place counts from Ryu's.
const PARTY: [&str; 4] = ["Ryu", "Rachel", "Ayane", "Momiji"];
const RECORD: usize = 0x2c0;
/// Four copies of the health, and two of the magic.
const HEALTH: usize = 0x1454;
const MAGIC: usize = 0x1478;
/// The most seen in a save.
const MOST_HEALTH: i64 = 3_450;
const MOST_MAGIC: i64 = 1_000;
/// What a character carries, 4 bytes each: a u16 for the item, the count, and whether it's worn.
const BAG: std::ops::Range<usize> = 0x14a4..0x1580;
const HEALING: [(u16, &str); 3] = [(8, "Small herbs"), (9, "Grains of spiritual life"), (78, "Mushrooms")];
const MOST_HEALING: i64 = 3;

const ESSENCE: usize = 0x14a0;
const KARMA: usize = 0x1efc;
const MOST_SECOND: i64 = 999_999;

fn i32_at(d: &[u8], at: usize) -> Option<i64> {
    Some(i32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?).into())
}

/// The wide text at `at`, up to its zero.
fn text(d: &[u8], at: usize, end: usize) -> Option<String> {
    let wide = d.get(at..end)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]));
    String::from_utf16(&wide.take_while(|c| *c != 0).collect::<Vec<_>>()).ok()
}

/// The numbers of the menu line of the first game.
fn line(d: &[u8]) -> Option<Vec<i64>> {
    text(d, MENU, MENU + 0x100)?.split(" / ").map(|n| n.parse().ok()).collect()
}

fn is_first(d: &[u8]) -> bool {
    let known = |line: Vec<i64>| line.len() == 7 && i32_at(d, AREA) == Some(line[1]) && HEROES.iter().any(|h| i32_at(d, h.2) == Some(line[4]));
    d.len() == FIRST_SIZE && line(d).is_some_and(known)
}

fn is_second(d: &[u8]) -> bool {
    if d.len() != SECOND_SIZE {
        return false;
    }
    let menu: String = d[MENU..MENU_END].chunks_exact(2).map(|c| if c[1] == 0 && c[0].is_ascii_digit() { char::from(c[0]) } else { ' ' }).collect();
    let karma = i32_at(d, KARMA);
    menu.split_whitespace().any(|n| n.parse().ok() == karma) && i32_at(d, ESSENCE).is_some_and(|n| (0..=MOST_SECOND).contains(&n))
}

pub fn looks(d: &[u8]) -> bool {
    is_first(d) || is_second(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    if is_first(d) {
        for (name, essence, karma) in HEROES {
            b.ranged(&["Characters", name, tx("Essence")], essence, Kind::I32, 0, MOST_FIRST);
            b.info(&["Characters", name, tx("Karma")], i32_at(d, karma).unwrap_or(0));
        }
        return Ok(b.finish(FIRST, Checksum::None));
    }
    if !is_second(d) {
        return Err("This Ninja Gaiden save doesn't fit its own menu line.".into());
    }
    if let Some(chapter) = text(d, MENU, MENU + 0x40).filter(|t| !t.trim().is_empty()) {
        b.info(&["Player", "Chapter"], chapter.trim());
    }
    b.ranged(&["Player", tx("Essence")], ESSENCE, Kind::I32, 0, MOST_SECOND);
    b.info(&["Player", tx("Karma")], i32_at(d, KARMA).unwrap_or(0));
    for (i, name) in PARTY.into_iter().enumerate() {
        let r = i * RECORD;
        let same = |at: usize, n: usize| d[r + at..][..2 * n].chunks(2).all(|c| c == &d[r + at..][..2]);
        // A character who hasn't been played yet has a record of zeros.
        if !same(HEALTH, 4) || !same(MAGIC, 2) || d[r + HEALTH..][..2] == [0, 0] {
            continue;
        }
        let at = &["Characters", name, "Health"];
        b.ranged(at, r + HEALTH, Kind::U16, 1, MOST_HEALTH);
        (1..4).for_each(|k| b.mirror(at, r + HEALTH + 2 * k));
        let at = &["Characters", name, "Magic"];
        b.ranged(at, r + MAGIC, Kind::U16, 0, MOST_MAGIC);
        b.mirror(at, r + MAGIC + 2);
        for at in (r + BAG.start..r + BAG.end).step_by(4) {
            let id = u16::from_le_bytes([d[at], d[at + 1]]);
            if let Some((_, item)) = HEALING.iter().find(|h| h.0 == id && d[at + 2] > 0) {
                b.ranged(&["Characters", name, item], at + 2, Kind::U8, 1, MOST_HEALING);
            }
        }
    }
    Ok(b.finish(SECOND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(d: &mut [u8], at: usize, s: &str) {
        for (n, c) in s.encode_utf16().enumerate() {
            d[at + n * 2..at + n * 2 + 2].copy_from_slice(&c.to_le_bytes());
        }
    }

    fn put(d: &mut [u8], at: usize, v: i32) {
        d[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn first() -> Vec<u8> {
        let mut d = vec![0; FIRST_SIZE];
        wide(&mut d, 0, "Game Save");
        wide(&mut d, MENU, "4 / 74 / 4 / 120 / 2923 / 57 / 0");
        for (at, v) in [(AREA, 74), (HEROES[0].1, 5400), (HEROES[0].2, 199_093), (HEROES[1].1, 120), (HEROES[1].2, 2923)] {
            put(&mut d, at, v);
        }
        d
    }

    fn second() -> Vec<u8> {
        let mut d = vec![0; SECOND_SIZE];
        wide(&mut d, 0, "Saved Game / CHAPTER 6 CLEAR DATA");
        wide(&mut d, MENU, "CHAPTER 6-4 ");
        wide(&mut d, 0x258, "ESSENCE       19022");
        wide(&mut d, 0x282, "Karma         6765965");
        put(&mut d, ESSENCE, 19_022);
        put(&mut d, KARMA, 6_765_965);
        d
    }

    #[test]
    fn essence_changes_in_both_games() {
        for (d, kind, path, at) in [(first(), FIRST, "/Characters/Ryu/Essence", HEROES[0].1), (second(), SECOND, "/Player/Essence", ESSENCE)] {
            let mut doc = crate::fmt::parse_binary(&d).unwrap();
            assert_eq!(doc.kind_name, kind);
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set(path, 99_999.into()).unwrap();
            let mut want = d.clone();
            put(&mut want, at, 99_999);
            assert_eq!(doc.to_bytes().unwrap(), want);
        }
        assert_eq!(parse(&first()).unwrap().view["Characters"]["Rachel"], serde_json::json!({ "Essence": 120, "Karma": 2923 }));
        assert_eq!(parse(&second()).unwrap().view["Player"]["Chapter"], "CHAPTER 6-4");
    }

    #[test]
    fn a_save_that_does_not_fit_its_menu_line_is_left_alone() {
        let (mut a, mut b) = (first(), second());
        assert!(looks(&a) && looks(&b) && !looks(&a[1..]) && !looks(&[]));
        put(&mut a, HEROES[1].2, 2924);
        put(&mut b, KARMA, 1);
        assert!(!looks(&a) && !looks(&b));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("STORYSAVE_001.DAT", &second(), 20);
    }
}
