//! Bug Fables: The Everlasting Sapling (PC) `save0.dat` … `save2.dat`: UTF-8 text in which every
//! character is the save's character XOR 543. The plain text is 18 lines (header, party, global
//! values, medal shops, quests, items, medals, …) of `,` and `@` separated values.
//!
//! The line order, the field order and the names follow aldelaro5/Bug-Fables-Save-Editor (MIT; see
//! THIRD_PARTY_NOTICES.md). Only the values that change are rewritten; every other character is kept.

use super::fields::{Builder, Checksum, Choices, OPEN};
use crate::tree::TreeDoc;
use serde_json::Value;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Bug Fables save";
const KEY: u32 = 543;

const PARTY: usize = 1;
const GLOBAL: usize = 2;
const ITEMS: usize = 6;
const MEDALS: usize = 7;
const BONUSES: usize = 9;
const LIBRARY: usize = 10;

/// Values of the global line: (panel, name, index, highest). Index 6 and 7 are the map and area, 15 the icon.
const GLOBALS: [(&str, &str, usize, i64); 13] = [
    ("Bug Fables", "Berries", 5, 999),
    ("Bug Fables", "Rank", 0, 27),
    ("Bug Fables", "Experience", 1, OPEN),
    ("Bug Fables", "Experience needed", 2, OPEN),
    ("Bug Fables", "TP", 4, OPEN),
    ("Bug Fables", "Max TP", 3, OPEN),
    ("Bug Fables", "MP", 8, OPEN),
    ("Bug Fables", "Max MP", 9, OPEN),
    ("Bug Fables", "Inventory slots", 10, 99),
    ("Bug Fables", "Storage slots", 11, 99),
    ("Play time", "Hours", 12, OPEN),
    ("Play time", "Minutes", 13, 59),
    ("Play time", "Seconds", 14, 59),
];

/// One `@` entry per member on the party line. Index 0 is the member's id.
const MEMBER: [&str; 7] = ["HP", "Max HP", "Base HP", "Attack", "Base attack", "Defense", "Base defense"];
const NAMES: [&str; 3] = ["Vi", "Kabbu", "Leif"];

/// The entries of the stat bonus line, each `type,amount,who`.
fn bonuses(line: &str) -> Vec<[i64; 3]> {
    line.split('@').filter_map(|e| e.split(',').map(int).collect::<Option<Vec<_>>>()?.try_into().ok()).collect()
}

/// The bonus type of a base value and what it starts from. The game sets every base value to the
/// start plus the bonuses of the member and of the whole party (-1) again before each battle.
fn base_of(name: &str, who: i64) -> Option<(i64, i64)> {
    match name {
        "Base HP" => Some((0, if who == 1 { 9 } else { 7 })),
        "Base attack" => Some((1, 2)),
        "Base defense" => Some((2, 0)),
        _ => None,
    }
}

/// The two bags: (panel, which list of the items line, index of its size on the global line).
const BAGS: [(&str, usize, usize); 2] = [("Carried", 0, 10), ("Stored", 2, 11)];
const EMPTY: &str = "Empty";

/// Sections of the library whose names are known: (panel, section, kind of name).
const BOOKS: [(&str, usize, &str); 2] = [("Discoveries", 0, "discovery"), ("Recipes", 2, "recipe")];

struct Name {
    kind: &'static str,
    id: i64,
    name: &'static str,
    /// Food and battle items, which can be put in a bag at any time.
    free: bool,
}

fn names() -> &'static [Name] {
    static V: OnceLock<Vec<Name>> = OnceLock::new();
    V.get_or_init(|| {
        crate::packed_text!("fmt/data/bugfables.tsv")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut f = l.split('\t');
                Some(Name { kind: f.next()?, id: f.next()?.parse().ok()?, name: f.next()?, free: f.next().is_some() })
            })
            .collect()
    })
}

fn item(id: i64) -> String {
    names().iter().find(|n| n.kind == "item" && n.id == id).map_or_else(|| format!("Item {id}"), |n| n.name.to_string())
}

pub(super) fn xor(text: &str) -> Option<String> {
    text.chars().map(|c| char::from_u32(c as u32 ^ KEY)).collect()
}

fn int(t: &str) -> Option<i64> {
    t.trim().parse().ok()
}

/// The plain save text, when `d` is a PC save.
fn plain(d: &[u8]) -> Option<String> {
    // The text starts with the player's X position: a digit or '-' (0x30..0x39, 0x2D XOR 543).
    let first = std::str::from_utf8(d.get(..2)?).ok()?.chars().next()? as u32 ^ KEY;
    if !(first == 0x2D || (0x30..=0x39).contains(&first)) {
        return None;
    }
    let text = xor(std::str::from_utf8(d).ok()?)?;
    let lines: Vec<&str> = text.split('\n').collect();
    let whole = |l: &str, n: usize| l.split(',').count() == n && l.split(',').all(|t| int(t).is_some());
    let fits = lines.len() >= 18 && lines[0].split(',').count() == 10 && whole(lines[GLOBAL], 16) && lines[PARTY].split('@').all(|m| whole(m, 8));
    fits.then_some(text)
}

pub fn looks(d: &[u8]) -> bool {
    plain(d).is_some()
}

/// The filled slots move up, as the game keeps them.
fn moved_up(view: &Value) -> Value {
    let mut v = view.clone();
    for (bag, ..) in BAGS {
        let Some(Value::Object(rows)) = v.get_mut("Items") else { continue };
        let mut slots: Vec<&mut Value> = rows.values_mut().filter_map(|r| r.get_mut(bag)).collect();
        let full: Vec<Value> = slots.iter().filter(|s| ***s != EMPTY).map(|s| (**s).clone()).collect();
        for (i, s) in slots.iter_mut().enumerate() {
            **s = full.get(i).cloned().unwrap_or_else(|| EMPTY.into());
        }
    }
    v
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "not a Bug Fables save";
    let text = plain(d).ok_or(bad)?;
    let lines: Vec<&str> = text.split('\n').collect();
    let mut b = Builder::new(d);
    let global: Vec<i64> = lines[GLOBAL].split(',').filter_map(int).collect();
    for (panel, name, i, most) in GLOBALS {
        // The game sets the highest TP again from the stat bonuses and the worn medals when it loads.
        if name == "Max TP" {
            b.info(&[panel, name], global[i]);
            continue;
        }
        b.count(&[panel, name], global[i], 0, most.max(global[i]), format!("{GLOBAL} 0 {i}"));
    }
    for (m, line) in lines[PARTY].split('@').enumerate() {
        let f: Vec<i64> = line.split(',').filter_map(int).collect();
        let who = usize::try_from(f[0]).ok().and_then(|i| NAMES.get(i)).map_or_else(|| format!("Member {}", f[0]), |n| n.to_string());
        for (i, name) in MEMBER.iter().enumerate() {
            // The game works these three out again from the base value and the worn medals when it loads.
            if matches!(*name, "Max HP" | "Attack" | "Defense") {
                b.info(&["Party", &who, name], f[i + 1]);
                continue;
            }
            let mut tag = format!("{PARTY} {m} {}", i + 1);
            if let Some((kind, start)) = base_of(name, f[0]) {
                let sum: i64 = bonuses(lines[BONUSES]).iter().filter(|e| e[0] == kind && (e[2] == f[0] || e[2] == -1)).map(|e| e[1]).sum();
                // A base value the bonuses don't add up to would be replaced by their sum.
                if f[i + 1] != start + sum {
                    b.info(&["Party", &who, name], f[i + 1]);
                    continue;
                }
                tag = format!("base {m} {} {kind} {} {}", i + 1, f[0], f[i + 1]);
            }
            b.count(&["Party", &who, name], f[i + 1], f[i + 1].min(0), 999.max(f[i + 1]), tag);
        }
    }

    let mut food: Vec<(String, u64)> = names().iter().filter(|n| n.kind == "item" && n.free).map(|n| (n.name.to_string(), n.id as u64)).collect();
    food.sort();
    food.insert(0, (EMPTY.into(), 0));
    let food = Choices::new(&food);
    let lists: Vec<Vec<i64>> = lines[ITEMS].split('@').map(|l| l.split(',').filter_map(int).collect()).collect();
    for (bag, list, size) in BAGS {
        let held = lists.get(list).map_or(&[][..], Vec::as_slice);
        for n in 0..held.len().max(global[size].clamp(0, 99) as usize) {
            let now = held.get(n).map_or_else(|| EMPTY.to_string(), |id| item(*id));
            let slot = format!("Slot {}", n + 1);
            // Something the story put there stays until it's used in the game.
            if food.value(&now).is_some() {
                b.option_from(&["Items", &slot, bag], &food, &now, format!("bag {list} {n}"));
            } else {
                b.info(&["Items", &slot, bag], now);
            }
        }
    }
    for (n, id) in lists.get(1).map_or(&[][..], Vec::as_slice).iter().enumerate() {
        b.info(&["Items", &format!("Slot {}", n + 1), "Key items"], item(*id));
    }

    let medals: Vec<(i64, i64)> = lines[MEDALS].split('@').filter_map(|m| m.split_once(',')).filter_map(|(id, on)| Some((int(id)?, int(on)?))).collect();
    for n in names().iter().filter(|n| n.kind == "medal") {
        let mut mine = medals.iter().filter(|(id, _)| *id == n.id).peekable();
        let owned = mine.peek().is_some();
        // One that is worn can't be taken away.
        if mine.any(|(_, on)| *on != -2) {
            b.info(&["Medals", n.name, "Owned"], true);
        } else {
            b.choose_at(&["Medals", n.name, "Owned"], owned, format!("medal {}", n.id));
        }
    }
    let books: Vec<Vec<&str>> = lines[LIBRARY].split('@').map(|l| l.split(',').collect()).collect();
    for (panel, section, kind) in BOOKS {
        for n in names().iter().filter(|n| n.kind == kind) {
            if let Some(on) = books.get(section).and_then(|b| b.get(n.id as usize)).filter(|t| matches!(**t, "True" | "False")) {
                b.choose_at(&[panel, n.name, if panel == "Recipes" { "Learned" } else { "Found" }], *on == "True", format!("{LIBRARY} {section} {}", n.id));
            }
        }
    }
    b.becomes(moved_up);
    Ok(b.finish_with(KIND, Checksum::None, Some(write)).with_note(crate::i18n::tx("Close the game first.")))
}

fn write(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let bad = "That change can't be written to this save";
    let text = plain(d).ok_or(bad)?;
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let mut bags: Vec<Vec<String>> = lines[ITEMS].split('@').map(|l| l.split(',').filter(|t| !t.is_empty()).map(str::to_string).collect()).collect();
    let mut moved = false;
    for (tag, new) in chosen {
        let tag: Vec<&str> = tag.split(' ').collect();
        match tag[..] {
            ["bag", list, slot] => {
                let id = names().iter().find(|n| n.kind == "item" && n.free && n.name == new).map_or(String::new(), |n| n.id.to_string());
                let (bag, slot) = (bags.get_mut(list.parse::<usize>().map_err(|_| bad)?).ok_or(bad)?, slot.parse::<usize>().map_err(|_| bad)?);
                if bag.len() <= slot {
                    bag.resize(slot + 1, String::new());
                }
                bag[slot] = id;
                moved = true;
            }
            ["medal", id] => {
                let mut all: Vec<&str> = lines[MEDALS].split('@').filter(|m| !m.is_empty() && (new == "true" || m.split(',').next() != Some(id))).collect();
                let add = format!("{id},-2");
                if new == "true" {
                    all.push(&add);
                }
                lines[MEDALS] = all.join("@");
            }
            ["base", part, i, kind, who, was] => {
                let num = |t: &str| int(t).ok_or(bad);
                let (kind, who, more) = (num(kind)?, num(who)?, num(new)? - num(was)?);
                let mut parts: Vec<String> = lines[PARTY].split('@').map(str::to_string).collect();
                let part = parts.get_mut(usize::try_from(num(part)?).map_err(|_| bad)?).ok_or(bad)?;
                let mut f: Vec<&str> = part.split(',').collect();
                *f.get_mut(usize::try_from(num(i)?).map_err(|_| bad)?).ok_or(bad)? = new.as_str();
                *part = f.join(",");
                lines[PARTY] = parts.join("@");
                // The difference goes into the member's own bonus, which is what the game keeps.
                let mut all: Vec<String> = lines[BONUSES].split('@').filter(|e| !e.is_empty()).map(str::to_string).collect();
                let mine = all.iter().rposition(|e| matches!(bonuses(e)[..], [[k, _, w]] if k == kind && w == who));
                match mine {
                    Some(n) => all[n] = format!("{kind},{},{who}", bonuses(&all[n])[0][1] + more),
                    None => all.push(format!("{kind},{more},{who}")),
                }
                lines[BONUSES] = all.join("@");
            }
            [line, part, i] => {
                let at = |t: &str| t.parse::<usize>().map_err(|_| bad.to_string());
                let line = lines.get_mut(at(line)?).ok_or(bad)?;
                let mut parts: Vec<String> = line.split('@').map(str::to_string).collect();
                let part = parts.get_mut(at(part)?).ok_or(bad)?;
                let mut f: Vec<&str> = part.split(',').collect();
                *f.get_mut(at(i)?).ok_or(bad)? = match new.as_str() {
                    "true" => "True",
                    "false" => "False",
                    n => n,
                };
                *part = f.join(",");
                *line = parts.join("@");
            }
            _ => return Err(bad.into()),
        }
    }
    if moved {
        lines[ITEMS] = bags.iter().map(|b| b.iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join("@");
    }
    *d = xor(&lines.join("\n")).ok_or(bad)?.into_bytes();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let book = ["True", "False", "False"].join(",");
        let plain = format!("-7,0,3.17,False,True,False,False,False,False,Test\n0,17,17,17,9,4,0,2@1,22,22,22,2,2,0,0@2,22,22,22,2,2,0,0\n27,140,140,39,39,367,0,1,2,32,5,4,99,2,46,6\n@\n@\n0@61\n0,1,27@27,41@\n0,-2@0,-2@2,-1\n@\n0,10,-1@0,3,1@0,5,2@1,2,0@2,2,0\n{book}@{book}@{book}@{book}@{book}\n0\n\n0\n0\n0\n0\n0,0@0,0");
        xor(&plain).unwrap().into_bytes()
    }

    fn line(d: &[u8], n: usize) -> String {
        plain(d).unwrap().split('\n').nth(n).unwrap().to_string()
    }

    #[test]
    fn round_trip_and_edit() {
        let d = sample();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Bug Fables"]["Berries"], 367);
        t.set("/Bug Fables/Berries", json!(999)).unwrap();
        assert!(t.set("/Bug Fables/Berries", json!(1000)).is_err());
        // What the game works out when it loads is shown, not offered.
        for worked_out in ["/Party/Kabbu/Max HP", "/Party/Vi/Attack", "/Party/Leif/Defense", "/Bug Fables/Max TP"] {
            assert!(t.editable.get(worked_out).is_none(), "{worked_out}");
        }
        assert_eq!(t.view["Party"]["Vi"]["Attack"], 9);
        assert_eq!(t.view["Bug Fables"]["Max TP"], 39);
        t.set("/Party/Kabbu/Base HP", json!(60)).unwrap();
        t.set("/Recipes/Leaf Salad/Learned", json!(true)).unwrap();
        t.set("/Discoveries/Snakemouth Den/Found", json!(false)).unwrap();
        let out = t.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(*back.view, *t.view);
        assert_eq!(line(&out, PARTY), "0,17,17,17,9,4,0,2@1,22,22,60,2,2,0,0@2,22,22,22,2,2,0,0");
        // Kabbu's own HP bonus takes the 38 more, so the game arrives at 60 again.
        assert_eq!(line(&out, BONUSES), "0,10,-1@0,41,1@0,5,2@1,2,0@2,2,0");
        assert_eq!(line(&out, LIBRARY), "False,False,False@True,False,False@True,True,False@True,False,False@True,False,False");
        assert!(!looks(b"{\"a\": 1}"));
    }

    #[test]
    fn a_base_value_without_a_bonus_of_its_own_gets_one() {
        let mut t = parse(&sample()).unwrap();
        t.set("/Party/Leif/Base attack", json!(5)).unwrap();
        t.set("/Party/Vi/Base HP", json!(20)).unwrap();
        let out = t.to_bytes().unwrap();
        // The new entries come in the order of the party: Vi's HP, then Leif's attack.
        assert_eq!(line(&out, BONUSES), "0,10,-1@0,3,1@0,5,2@1,2,0@2,2,0@0,3,0@1,3,2");
        assert_eq!(*parse(&out).unwrap().view, *t.view);
    }

    #[test]
    fn bags_fill_from_the_top_and_keep_story_items() {
        let mut t = parse(&sample()).unwrap();
        assert_eq!(t.view["Items"]["Slot 3"]["Carried"], "Explorer Permit");
        assert!(t.editable.get("/Items/Slot 3/Carried").is_none());
        t.set("/Items/Slot 1/Carried", json!("Empty")).unwrap();
        t.set("/Items/Slot 5/Carried", json!("Mushroom")).unwrap();
        t.set("/Items/Slot 2/Stored", json!("Clear Water")).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(line(&out, ITEMS), "1,27,13@27,41@12");
        let back = parse(&out).unwrap();
        let carried: Vec<&str> = (1..=5).map(|n| back.view["Items"][format!("Slot {n}")]["Carried"].as_str().unwrap()).collect();
        assert_eq!(carried, ["Honey Drop", "Explorer Permit", "Mushroom", "Empty", "Empty"]);
    }

    #[test]
    fn medals_are_added_unworn_and_a_worn_one_stays() {
        let mut t = parse(&sample()).unwrap();
        assert!(t.editable.get("/Medals/Detector/Owned").is_none());
        t.set("/Medals/HP Plus/Owned", json!(false)).unwrap();
        t.set("/Medals/Hard Mode/Owned", json!(true)).unwrap();
        assert_eq!(line(&t.to_bytes().unwrap(), MEDALS), "2,-1@11,-2");
    }

    #[test]
    fn public_sample() {
        let Ok(p) = std::env::var("BUGFABLES_SAMPLE") else { return };
        let d = std::fs::read(p).unwrap();
        assert_eq!(parse(&d).unwrap().to_bytes().unwrap(), d);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
