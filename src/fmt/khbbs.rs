//! Kingdom Hearts Birth by Sleep Final Mix saves (one slot of the PC version's `KHBbSFM_WW.png`,
//! see `khpng`): 73,296 bytes with a sum of every 32-bit word after the header at 0x0C. Offsets
//! follow kikeprime/KH-Save-Editor (facts only).
//!
//! Commands sit in 512 records of ten bytes: number, level (the count, for an item), command
//! points, the ability a crystal gave it, and flags for the decks it is in. The decks point at
//! records by place, so a record never moves; the game leaves a used-up one with number 0.

use super::bytes::{le16, le32};
use super::fields::{Builder, Checksum, Kind};
use super::khbbs_commands::{Command, ABILITIES, GROUPS, ITEMS};
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::sync::Arc;

pub const KIND: &str = "Kingdom Hearts Birth by Sleep save";
const LEN: usize = 0x11E50;
/// A slot of the PC archive has some padding after the save.
pub const SLOT: usize = 0x12000;
const WHO: usize = 0x17;
const COMMANDS: usize = 0x3498;
const RECORD: usize = 10;
const RECORDS: usize = 512;
const PASSIVE: usize = 0x4D64;
const STATS: usize = 0x59D0;
const DIFFICULTY: usize = 0x11;

fn sum(d: &[u8]) -> u32 {
    d[0x10..LEN].chunks_exact(4).fold(0u32, |a, w| a.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]])))
}

pub fn looks(d: &[u8]) -> bool {
    matches!(d.len(), LEN | SLOT) && d.starts_with(b"BBSD") && le32(d, 8) as usize == LEN && le32(d, 0x0C) == sum(d)
}

fn fix(d: &mut Vec<u8>) {
    let s = sum(d);
    d[0x0C..0x10].copy_from_slice(&s.to_le_bytes());
}

fn record(i: usize) -> usize {
    COMMANDS + i * RECORD
}

/// Records never used, for new commands. One the game emptied keeps old numbers, so it's left alone.
fn unused(d: &[u8]) -> Option<usize> {
    (0..RECORDS).map(record).find(|&at| d[at..at + RECORD].iter().all(|&b| b == 0))
}

fn command(id: u16) -> Option<&'static Command> {
    GROUPS.iter().flat_map(|g| g.1).chain(ITEMS).find(|c| c.id == id)
}

fn level(n: u16) -> String {
    format!("Level {n}")
}

const NOT_OWNED: &str = "Not owned";

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Kingdom Hearts Birth by Sleep save").into());
    }
    let mut b = Builder::new(d);
    let who = match d[WHO] {
        1 | 4 | 13 => 0,
        2 | 5 | 14 => 1,
        3 | 6 | 15 => 2,
        _ => return Err("this Birth by Sleep save belongs to no known character".into()),
    };
    b.info(&["Character", "Played as"], ["Ventus", "Aqua", "Terra"][who]);
    if let Some(n) = ["Beginner Mode", "Standard Mode", "Proud Mode", "Critical Mode"].get(usize::from(d[DIFFICULTY])) {
        b.info(&["Character", "Difficulty"], *n);
    }
    b.ranged(&["Character", "Level"], STATS + 0x0C, Kind::U16, 1, 99);
    b.ranged(&["Character", "Experience"], STATS, Kind::U32, 0, 2_304_666);
    b.ranged(&["Character", "Munny"], STATS + 4, Kind::U32, 0, 999_999);
    // 0x10 of the stats is the max HP before HP Boost; 0x0E is the figure with it.
    for (n, at) in [("Strength", 0x2E), ("Magic", 0x18), ("Defense", 0x1A), ("Max HP", 0x0E)] {
        b.info(&["Character", n], le16(d, STATS + at));
    }
    b.info(&["Character", "Arena medals"], le32(d, STATS + 8));
    b.info(&["Character", "Arena level"], le16(d, STATS + 0x1C));

    let mut owned: HashMap<u16, Vec<usize>> = HashMap::new();
    for at in (0..RECORDS).map(record) {
        owned.entry(le16(d, at)).or_default().push(at);
    }
    let room = unused(d).is_some();
    let named = |c: &Command, i: usize| if i == 0 { c.name.to_string() } else { format!("{} ({})", c.name, i + 1) };
    for (group, commands) in GROUPS {
        for c in *commands {
            let path = ["Commands", group, c.name];
            let mut steps = vec![];
            // Only the best copy is shown; the first one of equals, so that raising it keeps it here.
            if let Some(&at) = owned.get(&c.id).and_then(|v| v.iter().min_by_key(|&&at| std::cmp::Reverse(le16(d, at + 2)))) {
                let (now, ability) = (le16(d, at + 2), le16(d, at + 6));
                // Reaching the top level is also what teaches a crystal's ability, so a command
                // carrying one is left for the game to raise.
                if now < c.top && ability == 0 {
                    steps.extend([level(now), level(c.top)]);
                    b.option(&path, steps, format!("level {at}"));
                } else {
                    b.info(&path, level(now));
                }
            } else if c.who & (1 << who) != 0 && room {
                steps.extend([NOT_OWNED.to_string(), level(1)]);
                if c.top > 1 {
                    steps.push(level(c.top));
                }
                b.option(&path, steps, format!("add {}", c.id));
            }
        }
    }
    for c in ITEMS {
        for (i, &at) in owned.get(&c.id).into_iter().flatten().enumerate() {
            b.ranged(&["Items", &named(c, i)], at + 2, Kind::U16, 1, 99);
        }
        if !owned.contains_key(&c.id) && c.who & (1 << who) != 0 && room {
            b.count(&["Items", c.name], 0, 0, 99, format!("item {}", c.id));
        }
    }
    for (i, (name, full)) in ABILITIES.iter().enumerate() {
        // Zero EXP stops all experience; the game gives it at the start.
        if *name == "Zero EXP" {
            continue;
        }
        // The low six bits after the counts only say whether the menu has shown it.
        if times(le32(d, PASSIVE + 4 * i)) >= times(*full) {
            b.info(&["Abilities", name], true);
        } else {
            b.choose(&["Abilities", name], format!("ability {i}"));
        }
    }
    Ok(b.finish_with(KIND, Checksum::Custom(fix), Some(post)).with_note(crate::i18n::tr("Close the game first. Strength, magic and defense follow the level.")))
}

/// How often an ability has been learned: bits 6 to 8 of its word.
fn times(word: u32) -> u32 {
    word >> 6 & 7
}

fn post(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, value) in chosen {
        let (what, n) = tag.split_once(' ').ok_or(problem!(Lost, "unknown change"))?;
        let n: usize = n.parse().map_err(|_| problem!(Lost, "unknown change"))?;
        let step: u16 = value.trim_start_matches("Level ").parse().unwrap_or(0);
        match what {
            "ability" if value == "true" => d[PASSIVE + 4 * n..][..4].copy_from_slice(&ABILITIES[n].1.to_le_bytes()),
            "level" => {
                let c = command(le16(d, n)).ok_or(problem!(Lost, "unknown command"))?;
                if step == c.top {
                    d[n + 2..n + 4].copy_from_slice(&step.to_le_bytes());
                    d[n + 4..n + 6].copy_from_slice(&c.points.to_le_bytes());
                }
            }
            "add" | "item" if step > 0 => {
                let c = command(n as u16).ok_or(problem!(Lost, "unknown command"))?;
                let at = unused(d).ok_or(problem!(NoRoom, "This save has no room for another command"))?;
                let points = if what == "add" && step == c.top { c.points } else { 0 };
                for (k, v) in [c.id, step, points].into_iter().enumerate() {
                    d[at + 2 * k..at + 2 * k + 2].copy_from_slice(&v.to_le_bytes());
                }
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Vec<u8> {
        let mut d = vec![0u8; SLOT];
        d[..4].copy_from_slice(b"BBSD");
        d[8..12].copy_from_slice(&(LEN as u32).to_le_bytes());
        d[WHO] = 2;
        d[DIFFICULTY] = 1;
        d[STATS + 0x0C] = 10;
        // Max HP with HP Boost, and without it.
        d[STATS + 0x0E] = 111;
        d[STATS + 0x10] = 86;
        // Fire at level 2, and Blizzard with a crystal's ability on it.
        d[record(0)..record(0) + 6].copy_from_slice(&[0x83, 0, 2, 0, 90, 0]);
        d[record(1)..record(1) + 8].copy_from_slice(&[0x8A, 0, 1, 0, 0, 0, 0xCB, 1]);
        d[record(2) + 2] = 1; // used up
        fix(&mut d);
        d
    }

    #[test]
    fn adds_and_raises_commands() {
        let d = save();
        let mut t = parse(&d).unwrap();
        assert!(t.to_bytes().unwrap() == d);
        assert_eq!(t.view.pointer("/Character/Max HP").unwrap(), 111);
        assert!(!t.editable.contains_key("/Commands/Magic commands/Blizzard"));
        assert!(!t.view["Commands"]["Attack commands"].as_object().unwrap().contains_key("Chaos Blade"), "Terra's own");
        t.set("/Commands/Magic commands/Fire", "Level 3".into()).unwrap();
        t.set("/Commands/Magic commands/Thundaga", "Level 4".into()).unwrap();
        t.set("/Items/Elixir", 99.into()).unwrap();
        assert!(t.set("/Items/Potion", 100.into()).is_err());
        t.set("/Abilities/Once More", true.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out[record(0)..record(1)], [0x83, 0, 3, 0, 240, 0, 0, 0, 0, 0]);
        assert_eq!(out[record(1)..record(3)], d[record(1)..record(3)]);
        let again = parse(&out).unwrap();
        assert!(again.view == t.view, "{:#?}", again.view);
        assert_eq!(le16(&out, record(3) + 2).max(le16(&out, record(4) + 2)), 99);
    }

    #[test]
    fn tables_are_in_order() {
        for (g, list) in GROUPS.iter().chain(&[("Items", ITEMS)]) {
            assert!(list.windows(2).all(|w| w[0].id < w[1].id), "{g}");
            assert!(list.iter().all(|c| (1..8).contains(&c.who) && (c.top == 1) == (c.points == 0 && c.top != 99)), "{g}");
        }
    }

    /// `KHBBS_SAMPLE`: a real `KHBbSFM_WW.png`. Everything is added and raised in every slot.
    #[test]
    #[ignore]
    fn real_file_keeps_everything_else() {
        let Ok(p) = std::env::var("KHBBS_SAMPLE") else { return };
        let png = std::fs::read(p).unwrap();
        let names = crate::fmt::khpng::unpack(&png, None).unwrap().1;
        for name in &names {
            let (i, _, d) = crate::fmt::khpng::unpack(&png, Some(name)).unwrap();
            let mut t = parse(&d).unwrap();
            assert!(t.to_bytes().unwrap() == d);
            let all: Vec<String> = t.editable.keys().map(|p| p.to_string()).collect();
            let mut n = 0;
            for p in all.iter().filter(|p| !p.starts_with("/Character")) {
                if p.starts_with("/Items") {
                    t.set(p, 99.into()).unwrap();
                } else if p.starts_with("/Abilities") {
                    t.set(p, true.into()).unwrap();
                } else {
                    let name = p.rsplit('/').next().unwrap();
                    let c = GROUPS.iter().flat_map(|g| g.1).find(|c| name.split(" (").next() == Some(c.name)).unwrap();
                    t.set(p, level(c.top).into()).unwrap();
                }
                n += 1;
            }
            let out = t.to_bytes().unwrap();
            assert!(parse(&out).unwrap().view == t.view);
            let inside = |i: usize| (COMMANDS..record(RECORDS)).contains(&i) || (0x0C..0x10).contains(&i);
            assert!((0..d.len()).filter(|&i| d[i] != out[i]).all(inside));
            let chunk = crate::fmt::khpng::repack(&png, i, &out).unwrap();
            assert_eq!(chunk.len(), crate::fmt::khpng::chunk(&png).unwrap().len());
            println!("{name}: {n} changes");
        }
        assert!(names.len() >= 3);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
