//! Jagged Alliance (1995): what `DAY.SAV`, `QUICK.SAV` and the named saves share. Sixty hired
//! guns in 90-byte entries, then the island's state and the day's accounts. A save made in a
//! sector also has the people in play in front, 512 bytes each, with the attributes and the level
//! of the hired ones written again. Those are changed in both places from the sector's list.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

const PEOPLE: usize = 60;
const PERSON: usize = 90;
/// The nickname takes 10 bytes and the full name the next 30.
const FULL_NAME: usize = 10;
const NAMES: usize = 40;
/// The day's accounts, counted from the first entry.
const DAY: usize = 0x40b4;
const MONEY: usize = 0x40d8;

const IN_PLAY: usize = 512;
/// Your team comes first, then the guards.
const TEAM: usize = 8;
const FRIENDS: usize = 16;

/// (name on the screen, place in the entry of a person)
const SKILLS: [(&str, usize); 9] = [
    ("Health", 42),
    ("Agility", 44),
    ("Dexterity", 66),
    ("Wisdom", 46),
    ("Medical", 64),
    ("Explosives", 67),
    ("Mechanical", 65),
    ("Marksmanship", 45),
    ("Level", 68),
];
/// The same for a person in play.
const NOW: [(&str, usize); 10] = [
    ("Health", 21),
    ("Max health", 22),
    ("Agility", 29),
    ("Dexterity", 30),
    ("Wisdom", 31),
    ("Medical", 32),
    ("Explosives", 33),
    ("Mechanical", 34),
    ("Marksmanship", 35),
    ("Level", 36),
];

/// A name that fills its place up to a zero byte.
fn name(d: &[u8]) -> Option<&str> {
    let s = &d[..d.iter().position(|b| *b == 0)?];
    (s.len() > 1 && (s[0].is_ascii_uppercase() || s[0] == b'"') && s.iter().all(|b| (b' '..127).contains(b))).then(|| std::str::from_utf8(s).ok()).flatten()
}

fn person(e: &[u8]) -> bool {
    e.len() == PERSON && name(&e[..FULL_NAME]).is_some() && name(&e[FULL_NAME..NAMES]).is_some() && SKILLS.iter().all(|(_, at)| e[*at] <= 100)
}

/// Where the sixty start.
fn people(d: &[u8]) -> Option<usize> {
    if !(30_000..1 << 20).contains(&d.len()) {
        return None;
    }
    // Every save has the same person first.
    memchr::memmem::find_iter(d, b"Needle\0").find(|at| {
        d.get(*at..at + MONEY + 4).is_some_and(|l| l[FULL_NAME..].starts_with(b"Dr. Mark ") && l[..PEOPLE * PERSON].chunks(PERSON).all(person))
    })
}

/// The name, with a number behind it when someone before has the same.
fn row_name(seen: &mut Vec<String>, e: &[u8]) -> String {
    let who = name(e).unwrap_or_default();
    let mut row = who.to_owned();
    for n in 2.. {
        if !seen.contains(&row) {
            break;
        }
        row = format!("{who} ({n})");
    }
    seen.push(row.clone());
    row
}

/// Where the entry of the one hired under this nickname starts, if there is just one.
fn hired(d: &[u8], start: usize, nickname: &str) -> Option<usize> {
    let mut found = (0..PEOPLE).map(|i| start + i * PERSON).filter(|at| name(&d[*at..*at + FULL_NAME]) == Some(nickname));
    found.next().filter(|_| found.next().is_none())
}

/// Someone alive in this place of the sector's list.
fn in_play(e: &[u8], place: usize) -> bool {
    name(&e[..FULL_NAME]).is_some()
        && usize::from(e[12]) == place
        && e[20] == 1
        && NOW.iter().all(|(_, at)| e[*at] <= 100)
}

pub fn looks(d: &[u8]) -> bool {
    people(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let start = people(d).ok_or(problem!(OtherFile, "not a Jagged Alliance save"))?;
    let mut b = Builder::new(d);
    let day = d.get(start + DAY..start + DAY + 4).map(|n| u32::from_le_bytes([n[0], n[1], n[2], n[3]]));
    if let Some(day) = day.filter(|n| (1..10_000).contains(n)) {
        b.info(&["Island", "Day"], day);
        b.ranged(&["Island", "Money"], start + MONEY, Kind::I32, 0, OPEN);
    }
    // (where the entry starts, skill) of the roster values that a person in play carries along.
    let mut carried = std::collections::HashSet::new();
    // The guards have a name whether they are there or not.
    if let Some(first) = memchr::memmem::find(&d[..start], b"GUARD 8\0").and_then(|n| n.checked_sub(TEAM * IN_PLAY)) {
        let friends = d[first..start].chunks_exact(IN_PLAY).take(FRIENDS).enumerate().filter(|(i, e)| in_play(e, *i));
        let mut seen = vec![];
        for (i, e) in friends {
            let who = &row_name(&mut seen, &e[..FULL_NAME]);
            for (skill, at) in NOW {
                let lo = i64::from(skill == "Max health" || skill == "Level");
                let at = first + i * IN_PLAY + at;
                b.ranged(&["In the sector", who, skill], at, Kind::U8, lo, if skill == "Level" { 10 } else { 100 });
                // Health stays apart: the person in play has a present and a full value of it.
                let roster = hired(d, start, who).zip(SKILLS.iter().find(|s| s.0 == skill && skill != "Health"));
                if let Some((entry, (_, n))) = roster.filter(|(entry, (_, n))| d[entry + n] == d[at]) {
                    b.mirror(&["In the sector", who, skill], entry + n);
                    carried.insert((entry, skill));
                }
            }
        }
    }
    let mut seen = vec![];
    for i in 0..PEOPLE {
        let at = start + i * PERSON;
        let who = &row_name(&mut seen, &d[at + FULL_NAME..at + NAMES]);
        b.ranged(&["Mercenaries", who, "Daily wage"], at + 40, Kind::U16, 0, 65_535);
        for (skill, n) in SKILLS.into_iter().filter(|s| !carried.contains(&(at, s.0))) {
            b.ranged(&["Mercenaries", who, skill], at + n, Kind::U8, i64::from(skill == "Level"), if skill == "Level" { 10 } else { 100 });
        }
    }
    Ok(b.finish("Jagged Alliance save", Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(sector: bool) -> Vec<u8> {
        let mut d = vec![0; 0x170];
        if sector {
            for (place, n, hp) in [(0u8, "Vinny", 81u8), (3, "Bob", 40), (8, "GUARD 8", 30)] {
                let at = 0x170 + usize::from(place) * IN_PLAY;
                d.resize(at + IN_PLAY, 0);
                d[at..at + n.len()].copy_from_slice(n.as_bytes());
                d[at + 11..at + 15].copy_from_slice(&[5, place, 6, 9]);
                d[at + 20..at + 37].copy_from_slice(&[1, hp, 90, 0, 0, 0, 0, 0, 100, 82, 73, 49, 0, 16, 92, 56, 2]);
            }
            d.resize(d.len() + 3 * IN_PLAY + 7, 0);
        }
        let start = d.len();
        for i in 0..PEOPLE {
            let mut e = vec![0; PERSON];
            let (nick, full) = if i == 0 { ("Needle".to_owned(), "Dr. Mark \"Needle\" K".to_owned()) } else { (format!("N{i}"), format!("Merc {}", i.min(58))) };
            e[..nick.len()].copy_from_slice(nick.as_bytes());
            e[FULL_NAME..FULL_NAME + full.len()].copy_from_slice(full.as_bytes());
            e[40..47].copy_from_slice(&[0x6c, 7, 92, 100, 80, 62, 88]);
            e[64..69].copy_from_slice(&[98, 34, 81, 6, 2]);
            d.extend(e);
        }
        d.resize(start + 35_000, 0);
        d[start + DAY] = 2;
        d[start + MONEY..start + MONEY + 4].copy_from_slice(&22_065u32.to_le_bytes());
        d
    }

    #[test]
    fn both_kinds_open_and_change() {
        for sector in [false, true] {
            let d = save(sector);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Island"]["Money"], 22_065);
            assert_eq!(doc.view["Mercenaries"].as_object().unwrap().len(), PEOPLE);
            assert!(doc.view["Mercenaries"]["Merc 58 (2)"].is_object());
            assert_eq!(doc.view["Mercenaries"]["Merc 5"]["Daily wage"], 1900);
            assert_eq!(doc.view["Mercenaries"]["Merc 5"]["Dexterity"], 81);
            assert_eq!(doc.view.get("In the sector").map(|t| t.as_object().unwrap().len()), sector.then_some(3));
            doc.set("/Island/Money", 500_000.into()).unwrap();
            doc.set("/Mercenaries/Merc 5/Medical", 100.into()).unwrap();
            assert!(doc.set("/Mercenaries/Merc 5/Medical", 101.into()).is_err());
            if sector {
                assert_eq!(doc.view["In the sector"]["Bob"]["Mechanical"], 92);
                doc.set("/In the sector/Bob/Health", 95.into()).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            assert_eq!(parse(&out).unwrap().view, doc.view);
        }
    }

    #[test]
    fn a_hired_person_in_play_is_one_row_for_both_places() {
        let mut d = save(true);
        let start = d.len() - 35_000;
        let entry = start + 5 * PERSON;
        d[entry..entry + 4].copy_from_slice(b"Bob\0");
        // Bob in play: Mechanical 92 in both, Agility 100 against the roster's own number.
        let agility = d[entry + 44];
        d[entry + 65] = 92;
        let mut doc = parse(&d).unwrap();
        let bob = &doc.view["Mercenaries"]["Merc 5"];
        assert_eq!((bob.get("Mechanical"), bob["Agility"].as_u64()), (None, Some(agility.into())));
        assert!(bob.get("Health").is_some());
        doc.set("/In the sector/Bob/Mechanical", 50.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[entry + 65], out[0x170 + 3 * IN_PLAY + 34]), (50, 50));
    }

    #[test]
    fn cut_files_are_refused() {
        let d = save(true);
        for n in (0..d.len()).step_by(97) {
            let _ = parse(&d[..n]);
        }
        assert!(!looks(&d[..29_000]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(true), 30);
    }
}
