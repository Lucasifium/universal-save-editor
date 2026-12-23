//! Robin Hood: The Legend of Sherwood (`Savegame/Profile_001/Savegame_000`): the campaign with its money,
//! and every merry man with his skills and supplies. Layout as described by the OpenSherwood project.

use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Robin Hood: The Legend of Sherwood save";
const MAGIC: &[u8] = b"GSHR\x30\0\0\0";
/// The campaign as it was when the mission began comes first, then the campaign as it is now. Both start
/// with the same mark.
const FIRST: usize = 16;
const MARK: usize = 16;
/// Behind the mark, the state of the siege and of the last recruit, one byte in all before the counters.
const COUNTERS: usize = MARK + 1;
const SKILLS_MARK: [u8; 16] = [0x7D, 0xB9, 0x62, 0xA4, 0x53, 0x63, 0x7C, 0x9E, 0x9B, 0xD6, 0xE9, 0xF4, 0x18, 0x38, 0xF5, 0xC1];
const STATE_MARK: [u8; 16] = [0x79, 0x16, 0xC6, 0x08, 0xB9, 0xA8, 0xE3, 0x9C, 0x38, 0x18, 0xF2, 0xB4, 0x89, 0x2F, 0xEE, 0xDE];
const STATE: usize = 48;
const NAME: usize = STATE + 25;
/// What each man carries, with the most the game hands out.
const SUPPLIES: [(&str, i64); 9] = [
    ("Ale", 8), ("Apples", 8), ("Arrows", 15), ("Nets", 8), ("Healing herbs", 15), ("Purses", 8), ("Meat", 8), ("Stones", 15), ("Wasp nests", 8),
];
const MEN_MOST: usize = 1000;
const MONEY_MOST: i64 = 9_999_999;
const CLOVERS_MOST: i64 = 10;

fn u16_at(d: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?)))
}

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn find(d: &[u8], mark: &[u8], from: usize) -> Option<usize> {
    d.get(from..)?.windows(mark.len()).position(|w| w == mark).map(|i| from + i)
}

/// The name of the man whose record starts here, and where the name ends.
fn man(d: &[u8], at: usize) -> Option<(String, usize)> {
    if d.get(at..at + 16)? != SKILLS_MARK || d.get(at + 32..at + STATE)? != STATE_MARK {
        return None;
    }
    let len = u16_at(d, at + NAME - 2)?;
    if !(1..=40).contains(&len) {
        return None;
    }
    let end = at + NAME + 2 * len;
    let units: Vec<u16> = d.get(at + NAME..end)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let name = String::from_utf16(&units).ok()?;
    (!name.chars().any(char::is_control)).then_some((name, end))
}

struct Save {
    campaign: usize,
    /// Each man, where the campaign has him, and where the level has him when he is in it.
    men: Vec<(String, usize, Option<usize>)>,
}

fn read(d: &[u8]) -> Option<Save> {
    if !d.starts_with(MAGIC) {
        return None;
    }
    let campaign = find(d, d.get(FIRST..FIRST + MARK)?, FIRST + MARK)?;
    let mut at = find(d, &SKILLS_MARK, campaign)?;
    let count = u32_at(d, at.checked_sub(4)?)?;
    if !(1..=MEN_MOST).contains(&count) || at < campaign + COUNTERS + 27 * 4 {
        return None;
    }
    let mut men: Vec<(String, usize, Option<usize>)> = Vec::new();
    let (mut names, mut seen) = (Vec::new(), Vec::new());
    for _ in 0..count {
        let (own, end) = man(d, at)?;
        men.push((unique(&mut seen, &own), at, None));
        names.push(own);
        // The number of his profile, and whether he is in the mission.
        at = end + 5;
    }
    while let Some(i) = find(d, &SKILLS_MARK, at) {
        if let Some((own, _)) = man(d, i) {
            // Men of one name are in the same order in both.
            if let Some((m, _)) = men.iter_mut().zip(&names).find(|(m, n)| **n == own && m.2.is_none()) {
                m.2 = Some(i);
            }
        }
        at = i + 16;
    }
    Some(Save { campaign, men })
}

pub fn looks(d: &[u8]) -> bool {
    read(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let Save { campaign, men } = read(d).ok_or("This is not a Robin Hood: The Legend of Sherwood save.")?;
    let counter = |i: usize| campaign + COUNTERS + 4 * i;
    let mut b = Builder::new(d);
    b.ranged(&["Campaign", "Money"], counter(1), Kind::I32, 0, MONEY_MOST);
    b.ranged(&["Campaign", "Clovers"], counter(0), Kind::I32, 0, CLOVERS_MOST);
    b.ranged(&["Campaign", "Score"], counter(2), Kind::I32, 0, 99_999_999);
    b.field(&["Campaign", "Enemies spared"], counter(4), Kind::I32);
    b.field(&["Campaign", "Enemies killed"], counter(5), Kind::I32);
    b.info(&["Campaign", "Men so far"], men.len());
    for (name, own, level) in &men {
        // In a mission the game plays on with the level's copy of a man.
        let at = level.unwrap_or(*own);
        let mut put = |path: [&str; 3], from: usize, kind: Kind, most: i64| {
            b.ranged(&path, at + from, kind, 0, most);
            let n = kind.size();
            if at != *own && d[at + from..at + from + n] == d[own + from..own + from + n] {
                b.mirror(&path, own + from);
            }
        };
        put(["Merry men", name, "Health"], STATE, Kind::U16, 100);
        put(["Merry men", name, "Combat"], 16, Kind::U32, 100);
        put(["Merry men", name, "Archery"], 24, Kind::U32, 100);
        for (i, (supply, most)) in SUPPLIES.iter().enumerate() {
            put(["Supplies", name, supply], STATE + 3 + 2 * i, Kind::U16, *most);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_man(d: &mut Vec<u8>, name: &str, combat: u32, arrows: u16) {
        d.extend(SKILLS_MARK);
        for v in [combat, 5, 100, 0] {
            d.extend(v.to_le_bytes());
        }
        d.extend(STATE_MARK);
        d.extend([100, 0, 0]);
        for i in 0..9 {
            d.extend(if i == 2 { arrows } else { 0 }.to_le_bytes());
        }
        d.extend([0xFF, 0xFF]);
        d.extend((name.len() as u16).to_le_bytes());
        for c in name.encode_utf16() {
            d.extend(c.to_le_bytes());
        }
    }

    fn sample() -> Vec<u8> {
        let mut d = [MAGIC, b"HQ\0\0\x30\0\0\0"].concat();
        for money in [100u32, 2175] {
            d.extend([0x42; MARK]);
            d.push(0xFF);
            for v in [2, money, 500, 0, 7, 3] {
                d.extend(v.to_le_bytes());
            }
            d.resize(d.len() + 21 * 4 + 40, 0);
            d.extend(3u32.to_le_bytes());
            for (name, combat, arrows) in [("Robin Hood", 92, 15), ("Much Little", 1, 0), ("Much Little", 2, 0)] {
                put_man(&mut d, name, combat, arrows);
                d.extend([1, 0, 0, 0, 1]);
            }
        }
        d.resize(d.len() + 60, 3);
        put_man(&mut d, "Robin Hood", 92, 12);
        d.resize(d.len() + 60, 3);
        d
    }

    #[test]
    fn money_and_men_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = |p: &str| doc.view.pointer(p).unwrap().clone();
        assert_eq!(v("/Campaign/Money"), 2175);
        assert_eq!(v("/Merry men/Robin Hood/Combat"), 92);
        assert_eq!(v("/Merry men/Much Little (2)/Combat"), 2);
        assert_eq!(v("/Supplies/Robin Hood/Arrows"), 12);
        doc.set("/Campaign/Money", 100_000.into()).unwrap();
        doc.set("/Merry men/Robin Hood/Combat", 100.into()).unwrap();
        doc.set("/Supplies/Robin Hood/Arrows", 15.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        let men = read(&new).unwrap().men;
        let (own, level) = (men[0].1, men[0].2.unwrap());
        assert_eq!((new[own + 16], new[level + 16]), (100, 100));
        assert_eq!((new[own + STATE + 7], new[level + STATE + 7]), (15, 15));
        assert_eq!(parse(&new).unwrap().view.pointer("/Campaign/Money").unwrap(), 100_000);
        // The campaign as it was when the mission began stays.
        assert_eq!(new[..FIRST + 300], d[..FIRST + 300]);
        assert!(doc.set("/Merry men/Robin Hood/Health", 101.into()).is_err());
    }

    #[test]
    fn other_files_are_left_alone() {
        let d = sample();
        assert!(!looks(&d[..400]) && !looks(&d[1..]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("robin hood", &sample(), 30);
    }
}
