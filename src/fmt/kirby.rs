//! Kirby Star Allies, Kirby and the Forgotten Land and Kirby's Dream Buffet (Switch).
//!
//! All three write MessagePack that describes itself: every node is a map with numbered keys,
//! 1 its name, 4 its value, 7 a list of nodes or values and 8 values by name. Numbers always
//! take five bytes. A block may be followed by the end of a longer, older one. Star Allies keeps
//! its three files in one `savedata.dat`, Forgotten Land has `file0` to `file2` and Dream Buffet has one `file`. Stage and
//! ability names follow the EdiZon configs and Yeet2121's Forgotten Land editor.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::{Arc, OnceLock};

pub const FORGOTTEN_LAND: &str = "Kirby and the Forgotten Land save";
pub const DREAM_BUFFET: &str = "Kirby's Dream Buffet save";
pub const STAR_ALLIES: &str = "Kirby Star Allies save";
const DATA: &str = include_str!("data/kirby.tsv");
const START: &[u8] = b"\x83\xA4meta";
/// Star Allies: where the first file is, and the room each one has.
const FIRST: usize = 0x10_0000;
const ROOM: usize = 0x18_0000;

const DONE: &str = "Successed";
const SHOWN: &str = "Disclosed";

fn rows(kind: &str) -> impl Iterator<Item = &'static Vec<&'static str>> + '_ {
    static T: OnceLock<Vec<Vec<&'static str>>> = OnceLock::new();
    T.get_or_init(|| DATA.lines().map(|l| l.split('\t').collect()).collect()).iter().filter(move |r| r[0] == kind)
}

enum Held {
    Number,
    Bool(bool),
    Text(String),
    List(Vec<Item>),
    Map(Vec<(Item, Item)>),
    Other,
}

struct Item {
    at: Range<usize>,
    held: Held,
    /// A whole number, wherever it's stored.
    number: i64,
}

/// Reads one item; `None` for anything damaged or too deep.
fn item(d: &[u8], at: usize, depth: usize) -> Option<Item> {
    let big = |from: usize, n: usize| Some(d.get(from..from + n)?.iter().fold(0usize, |v, &b| v << 8 | usize::from(b)));
    let b = *d.get(at)?;
    let (mut end, mut number) = (at + 1, 0);
    // How many bytes hold the length, and the length when it's in the first byte.
    let sized = |width: usize| Some((at + 1 + width, big(at + 1, width)?));
    let mut text = |(from, n): (usize, usize)| {
        end = from.checked_add(n)?;
        Some(Held::Text(String::from_utf8_lossy(d.get(from..end)?).into_owned()))
    };
    let (from, n, map) = match b {
        0x80..=0x8F => (at + 1, usize::from(b & 15), true),
        0x90..=0x9F => (at + 1, usize::from(b & 15), false),
        0xDC..=0xDF => {
            let (from, n) = sized(if b & 1 == 0 { 2 } else { 4 })?;
            (from, n, b >= 0xDE)
        }
        _ => {
            let held = match b {
                0..=0x7F => {
                    number = i64::from(b);
                    Held::Number
                }
                0xA0..=0xBF => text((at + 1, usize::from(b & 31)))?,
                0xD9..=0xDB => text(sized(1 << (b - 0xD9))?)?,
                0xC2 | 0xC3 => Held::Bool(b == 0xC3),
                0xC0 => Held::Other,
                0xCA | 0xCB => {
                    end += if b == 0xCA { 4 } else { 8 };
                    Held::Other
                }
                0xCC..=0xCF | 0xD0..=0xD3 => {
                    let width = 1 << (b & 3);
                    let bits = 64 - 8 * width as u32;
                    let v = big(at + 1, width)? as i64;
                    number = if b >= 0xD0 { v << bits >> bits } else { v };
                    end += width;
                    Held::Number
                }
                _ => return None,
            };
            d.get(at..end)?;
            return Some(Item { at: at..end, held, number });
        }
    };
    (depth < 60 && n <= d.len()).then_some(())?;
    end = from;
    let mut next = || {
        let i = item(d, end, depth + 1)?;
        end = i.at.end;
        Some(i)
    };
    let held = if map {
        Held::Map((0..n).map(|_| Some((next()?, next()?))).collect::<Option<_>>()?)
    } else {
        Held::List((0..n).map(|_| next()).collect::<Option<_>>()?)
    };
    Some(Item { at: at..end, held, number })
}

impl Item {
    /// What a numbered key of a node holds.
    fn key(&self, n: i64) -> Option<&Item> {
        let Held::Map(m) = &self.held else { return None };
        m.iter().find(|(k, _)| matches!(k.held, Held::Number) && k.number == n).map(|(_, v)| v)
    }

    fn named(&self, name: &str) -> Option<&Item> {
        let Held::Map(m) = &self.held else { return None };
        m.iter().find(|(k, _)| k.text() == Some(name)).map(|(_, v)| v)
    }

    fn text(&self) -> Option<&str> {
        match &self.held {
            Held::Text(s) => Some(s),
            _ => None,
        }
    }

    fn list(&self) -> &[Item] {
        match self.key(7).map(|i| &i.held) {
            Some(Held::List(l)) => l,
            _ => &[],
        }
    }

    /// The node or value down a path of names.
    fn down(&self, path: &str) -> Option<&Item> {
        path.split('/').try_fold(self, |node, name| {
            node.list().iter().find(|c| c.key(1).and_then(Item::text) == Some(name)).or_else(|| node.key(8)?.named(name))
        })
    }

    /// Where the four bytes of a number are.
    fn number_at(&self, path: &str) -> Option<usize> {
        let v = self.down(path)?.key(4)?;
        (matches!(v.held, Held::Number) && v.at.len() == 5).then_some(v.at.start + 1)
    }

    fn bool_at(&self, path: &str) -> Option<usize> {
        let v = self.down(path)?.key(4)?;
        matches!(v.held, Held::Bool(_)).then_some(v.at.start)
    }
}

/// The nodes of one block of a save, if it's the kind of block named.
fn block(d: &[u8], at: usize, id: &str) -> Option<Item> {
    d.get(at..)?.starts_with(START).then_some(())?;
    let all = item(d, at, 0)?;
    (all.named("header")?.named("dataId")?.text()? == id).then_some(())?;
    let Held::Map(m) = all.held else { return None };
    m.into_iter().find(|(k, _)| k.text() == Some("root")).map(|(_, v)| v)
}

fn forgotten_land(d: &[u8]) -> Option<Item> {
    block(d, 0, "\"Balloon15\"::BackupFile").filter(|r| r.number_at("Player/PointStarCount").is_some())
}

fn dream_buffet(d: &[u8]) -> Option<Item> {
    block(d, 0, "\"Breakfast\"::BackupFile").filter(|r| r.number_at("Reward/RewardPoint").is_some())
}

/// The used files of a Star Allies save, counted from 0.
fn star_allies(d: &[u8]) -> Vec<(usize, Item)> {
    (0..3).filter_map(|i| Some((i, block(d, FIRST + i * ROOM, "\"Eclair\"::BackupFile")?))).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(START) && (forgotten_land(d).is_some() || dream_buffet(d).is_some() || !star_allies(d).is_empty())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !d.starts_with(START) {
        return Err(problem!(OtherFile, "not a Kirby save").into());
    }
    if let Some(root) = forgotten_land(d) {
        return Ok(land(d, &root));
    }
    if let Some(root) = dream_buffet(d) {
        return Ok(buffet(d, &root));
    }
    let files = star_allies(d);
    if files.is_empty() {
        return Err(problem!(OtherFile, "not a Kirby save").into());
    }
    Ok(allies(d, &files))
}

/// A tick: the two bytes that stand for true and false differ in the last bit.
fn tick(b: &mut Builder, path: &[&str], at: Option<usize>) {
    if let Some(at) = at {
        b.tick(path, at, Kind::U8, 0);
    }
}

fn number(b: &mut Builder, path: &[&str], at: Option<usize>, most: i64) {
    if let Some(at) = at {
        b.ranged(path, at, Kind::I32, 0, most);
    }
}

fn allies(d: &[u8], files: &[(usize, Item)]) -> TreeDoc {
    let mut b = Builder::new(d);
    b.big_endian = true;
    for (i, root) in files {
        let file = format!("File {}", i + 1);
        number(&mut b, &["Files", &file, "Lives"], root.number_at("story/hero/restPlayer"), 999);
        number(&mut b, &["Files", &file, "Point Stars"], root.number_at("story/hero/pointStarNum"), 99);
        for (n, s) in rows("A").enumerate() {
            let row = format!("{}-{:02}", i + 1, n + 1);
            let at = |field: &str| root.bool_at(&format!("story/stages/{}/{field}", s[1]));
            if at("isOpened").is_none() {
                continue;
            }
            b.info(&["Stages", &row, "Stage"], s[2]);
            b.info(&["Stages", &row, "File"], file.as_str());
            for (name, field) in [("Opened", "isOpened"), ("Unlocked", "isUnlocked"), ("Cleared", "isCleared"), ("Big Switch", "isPushedSwitch"), ("Rare piece", "isGotRarePiece")] {
                tick(&mut b, &["Stages", &row, name], at(field));
            }
        }
        for (n, f) in rows("F").enumerate() {
            let at = root.bool_at(&format!("story/helpers/{}/isUnlocked", f[1]));
            if at.is_some() {
                let row = format!("{}-{:02}", i + 1, n + 1);
                b.info(&["Dream Friends", &row, "Friend"], f[2]);
                b.info(&["Dream Friends", &row, "File"], file.as_str());
                tick(&mut b, &["Dream Friends", &row, "Unlocked"], at);
            }
        }
    }
    b.finish(STAR_ALLIES, Checksum::None).with_note(tx("Close the game or emulator first. Names show in English."))
}

/// The rewards of Dream Buffet are kept by name: a number whose last bit says it's unlocked, or
/// for the character treats how many there are, 0 or 1.
fn buffet(d: &[u8], root: &Item) -> TreeDoc {
    let mut b = Builder::new(d);
    b.big_endian = true;
    number(&mut b, &["Kirby", "Reward points"], root.number_at("Reward/RewardPoint"), 99_999);
    for (group, node, count) in [("Costumes", "PcSkin", ""), ("Colors", "Color", ""), ("Character Treats", "Sweet", "Count")] {
        let Some(Held::Map(all)) = root.down(&format!("Reward/{node}")).and_then(|n| n.key(8)).map(|i| &i.held) else { continue };
        for (name, held) in all {
            let held = if count.is_empty() { Some(held) } else { held.down(count).and_then(|c| c.key(4)) };
            let (Some(name), Some(n)) = (name.text().filter(|n| *n != "None"), held) else { continue };
            if matches!(n.held, Held::Number) && n.at.len() == 5 && (0..=3).contains(&n.number) {
                b.tick(&[group, &split_words(name), "Unlocked"], n.at.start + 1, Kind::U32, 0);
            }
        }
    }
    b.finish(DREAM_BUFFET, Checksum::None).with_note(tx("Close the game or emulator first. Names show in English."))
}

/// The hidden Waddle Dees and the missions of a stage: the values, and how many count.
struct Stage<'a> {
    found: &'a [Item],
    missions: &'a [Item],
    /// The first mission of an ordinary stage is finding every Waddle Dee.
    all_found: Option<&'a Item>,
}

fn stage<'a>(root: &'a Item, row: &[&str]) -> Option<Stage<'a>> {
    let list = |name: &str| root.down(&format!("StoryStages/{}/Mission/{name}", row[1])).map(Item::list);
    let (found, phases) = (list("IsRescuedArray")?, list("CustomMissionPhaseArray")?);
    let n = |i: usize| row[i].parse::<usize>().ok();
    let from = usize::from(row[5] == "0");
    let found = found.get(..n(3)?)?;
    let missions = phases.get(from..from + n(4)?)?;
    let sound = found.iter().all(|i| matches!(i.held, Held::Bool(_))) && phases.iter().all(|i| i.text().is_some());
    sound.then_some(Stage { found, missions, all_found: phases.first().filter(|_| from == 1) })
}

impl Stage<'_> {
    fn found(&self) -> usize {
        self.found.iter().filter(|i| matches!(i.held, Held::Bool(true))).count()
    }

    fn done(&self) -> usize {
        self.missions.iter().filter(|i| i.text() == Some(DONE)).count()
    }
}

fn split_words(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, &x) in c.iter().enumerate() {
        let after = |p: fn(&char) -> bool| i > 0 && p(&c[i - 1]);
        let starts = x.is_ascii_uppercase() && (after(char::is_ascii_lowercase) || after(char::is_ascii_digit) || i > 0 && c.get(i + 1).is_some_and(char::is_ascii_lowercase));
        if starts || x.is_ascii_digit() && after(char::is_ascii_lowercase) {
            out.push(' ');
        }
        out.push(x);
    }
    out
}

const EVOLVED: [&str; 4] = ["IsEvolved", "IsGotBlueprint", "IsAddedAbilityRoom", "IsAddedAbilityList"];

fn land(d: &[u8], root: &Item) -> TreeDoc {
    let mut b = Builder::new(d);
    b.big_endian = true;
    number(&mut b, &["Kirby", "Star Coins"], root.number_at("Player/PointStarCount"), 99_999);
    number(&mut b, &["Kirby", "Rare Stones"], root.number_at("Player/RarePieceCount"), 999);
    for (i, s) in rows("S").enumerate() {
        let Some(st) = stage(root, s) else { continue };
        let row = format!("{:02}", i + 1);
        b.info(&["Stages", &row, "Stage"], s[2]);
        let cleared = root.down(&format!("StoryStages/{}/IsCleared", s[1])).and_then(|n| n.key(4)).is_some_and(|v| matches!(v.held, Held::Bool(true)));
        b.info(&["Stages", &row, "Cleared"], cleared);
        for (name, now, most, tag) in [("Hidden Waddle Dees", st.found(), st.found.len(), 'w'), ("Missions done", st.done(), st.missions.len(), 'm')] {
            // Missions appear with the first visit.
            if most > 0 && cleared {
                b.count(&["Stages", &row, name], now as i64, 0, most as i64, format!("{tag}{i}"));
            } else {
                b.info(&["Stages", &row, name], now as i64);
            }
        }
    }
    for (i, a) in rows("B").enumerate() {
        let row = format!("{:02}", i + 1);
        let node = format!("CopyAbilitySubKindDatas/{}", a[1]);
        let Some(on) = root.down(&format!("{node}/{}", EVOLVED[0])).and_then(|n| n.key(4)) else { continue };
        b.info(&["Copy Abilities", &row, "Ability"], a[2]);
        let path = ["Copy Abilities", &row, "Available"];
        if matches!(on.held, Held::Bool(true)) {
            b.info(&path, true);
        } else {
            b.choose(&path, format!("a{i}"));
        }
    }
    if let Some(Held::Map(figures)) = root.down("Figures").and_then(|n| n.key(8)).map(|i| &i.held) {
        for (n, (name, node)) in figures.iter().enumerate() {
            let (Some(name), Some(at)) = (name.text(), node.down("GetNum").and_then(|c| c.key(4))) else { continue };
            if name == "Invalid" || at.at.len() != 5 {
                continue;
            }
            let row = format!("{n:03}");
            b.info(&["Figures", &row, "Figure"], split_words(name));
            let path = ["Figures", &row, "Owned"];
            if at.number > 0 {
                b.info(&path, true);
            } else {
                b.choose(&path, format!("f{}", at.at.start));
            }
        }
    }
    b.finish_with(FORGOTTEN_LAND, Checksum::None, Some(apply)).with_note(tx("Close the game or emulator first. Hidden Waddle Dees and missions can be changed in stages you have cleared. Names show in English."))
}

/// Tags: `w` a stage's hidden Waddle Dees and `m` its missions, `a` an ability, by row of the
/// tables; `f` a figure, by where its count is.
fn apply(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let bad = || String::from("the save can't be read back");
    let root = forgotten_land(d).ok_or_else(bad)?;
    let mut pieces: Vec<(Range<usize>, Vec<u8>)> = vec![];
    let flag = |on: bool| vec![if on { 0xC3 } else { 0xC2 }];
    let word = |s: &str| [&[0xA0 | s.len() as u8], s.as_bytes()].concat();
    for (tag, value) in chosen {
        let n: usize = tag[1..].parse().map_err(|_| bad())?;
        match tag.as_bytes()[0] {
            kind @ (b'w' | b'm') => {
                let st = rows("S").nth(n).and_then(|r| stage(&root, r)).ok_or_else(bad)?;
                let want: usize = value.parse().map_err(|_| problem!(Whole))?;
                let waddle = kind == b'w';
                let (list, now) = if waddle { (st.found, st.found()) } else { (st.missions, st.done()) };
                let on = |i: &Item| matches!(i.held, Held::Bool(true)) || i.text() == Some(DONE);
                // The first ones missing are added, the last ones there are taken away.
                let change: Vec<&Item> = if want > now { list.iter().filter(|i| !on(i)).take(want - now).collect() } else { list.iter().rev().filter(|i| on(i)).take(now - want).collect() };
                let more = want > now;
                pieces.extend(change.iter().map(|i| (i.at.clone(), if waddle { flag(more) } else { word(if more { DONE } else { SHOWN }) })));
                if let Some(all) = st.all_found.filter(|_| waddle) {
                    pieces.push((all.at.clone(), word(if want == list.len() { DONE } else { SHOWN })));
                }
            }
            b'a' if value == "true" => {
                let key = rows("B").nth(n).ok_or_else(bad)?[1];
                let mut set = |path: String| -> Result<(), String> {
                    let at = root.bool_at(&path).ok_or_else(bad)?;
                    pieces.push((at..at + 1, flag(true)));
                    Ok(())
                };
                for field in EVOLVED {
                    set(format!("CopyAbilitySubKindDatas/{key}/{field}"))?;
                }
                // The abilities are named for what they evolve from: `ToyHammer`, `Hammer`.
                let base = rows("B").map(|r| r[1]).filter(|b| key.ends_with(b)).min_by_key(|b| b.len()).unwrap_or(key);
                for field in ["IsGotten", "IsAddedAbilityRoom"] {
                    set(format!("CopyAbilitys/{base}/{field}"))?;
                }
            }
            b'f' if value == "true" => pieces.push((n + 1..n + 5, vec![0, 0, 0, 1])),
            _ => {}
        }
    }
    pieces.sort_by_key(|(at, _)| std::cmp::Reverse(at.start));
    pieces.dedup_by(|a, b| a.0 == b.0);
    let size = d.len();
    for (at, new) in pieces {
        d.splice(at, new);
    }
    // What follows the block is left over from an older save.
    d.resize(size, 0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn tables_and_words() {
        assert_eq!([rows("A").count(), rows("B").count(), rows("F").count(), rows("S").count()], [45, 36, 13, 33]);
        // Three more for clearing a stage: the game's 300 Waddle Dees.
        let n = |s: &str| s.parse::<usize>().unwrap();
        assert_eq!(rows("S").map(|r| n(r[3]) + n(r[4]) + if n(r[4]) > 0 { 3 } else { 0 }).sum::<usize>(), 300);
        for (a, b) in [("KirbyNormal", "Kirby Normal"), ("MaskDededeEX", "Mask Dedede EX"), ("CapsuleToyMachine4", "Capsule Toy Machine 4"), ("UFO", "UFO")] {
            assert_eq!(split_words(a), b);
        }
        for a in rows("B") {
            let base = rows("B").map(|r| r[1]).filter(|b| a[1].ends_with(b)).min_by_key(|b| b.len()).unwrap();
            assert!(rows("B").filter(|r| r[1].ends_with(base)).count() >= 2, "{base}");
        }
    }

    #[test]
    fn dream_buffet_rewards() {
        let d = b"\x83\xA4meta\x80\xA6header\x81\xA6dataId\xB7\"Breakfast\"::BackupFile\xA4root\x81\x07\x91\x82\x01\xA6Reward\x07\x93\x82\x01\xABRewardPoint\x04\xD2\0\0\x03\xE8\x82\x01\xA6PcSkin\x08\x82\xA4None\xCE\0\0\0\x01\xA8MetaKing\xCE\0\0\0\0\x82\x01\xA5Sweet\x08\x81\xA5Kirby\x81\x07\x91\x82\x01\xA5Count\x04\xD2\0\0\0\x01";
        let mut doc = parse(d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (DREAM_BUFFET, d.to_vec()));
        assert_eq!(doc.view["Costumes"], serde_json::json!({"Meta King": {"Unlocked": false}}));
        assert_eq!((&doc.view["Kirby"]["Reward points"], &doc.view["Character Treats"]["Kirby"]["Unlocked"]), (&1000.into(), &true.into()));
        doc.set("/Costumes/Meta King/Unlocked", true.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(new.iter().zip(d).filter(|(a, b)| a != b).count(), 1);
        assert_eq!(parse(&new).unwrap().view["Costumes"]["Meta King"]["Unlocked"], true);
    }

    #[test]
    fn damaged_blocks_are_refused() {
        let good = b"\x83\xA4meta\x80\xA6header\x81\xA6dataId\xB7\"Balloon15\"::BackupFile\xA4root\x81\x07\x91\x82\x01\xA6Player\x07\x91\x82\x01\xAEPointStarCount\x04\xD2\0\0\x03\xB6";
        assert!(looks(good));
        for i in 0..good.len() {
            assert!(!looks(&good[..i]));
            for v in [0, 0x7F, 0xC1, 0xDD, 0xDF, 0xFF] {
                let mut d = good.to_vec();
                d[i] = v;
                let _ = parse(&d);
            }
        }
        // Lists in lists, far deeper than any save.
        assert!(!looks(&[START, &[0x91; 5000]].concat()));
    }

    /// Real saves in the folder `KIRBY_SAVES`: they read, stay the same, and every edit reads back.
    #[test]
    #[ignore]
    fn real_saves() {
        let mut seen = 0;
        for e in std::fs::read_dir(std::env::var("KIRBY_SAVES").expect("KIRBY_SAVES")).unwrap().flatten() {
            let d = std::fs::read(e.path()).unwrap();
            let Ok(doc) = parse(&d) else {
                println!("{:?} is something else", e.path());
                continue;
            };
            seen += 1;
            assert_eq!(doc.to_bytes().unwrap(), d);
            let mut all = parse(&d).unwrap();
            for (p, _) in doc.editable.iter() {
                let new: Value = match doc.view.pointer(&p).unwrap() {
                    Value::Bool(b) => (!b).into(),
                    Value::Number(n) if n.as_i64().unwrap() > 0 => (n.as_i64().unwrap() - 1).into(),
                    Value::Number(_) => 1.into(),
                    v => panic!("{p}: {v}"),
                };
                all.set(&p, new).unwrap();
            }
            let out = all.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let again = parse(&out).unwrap();
            for (p, _) in doc.editable.iter() {
                assert_eq!(all.view.pointer(&p), again.view.pointer(&p), "{p}");
            }
            assert!(*all.view == *again.view || all.reshaped() && all.agrees_with(&again));
            println!("{:?}: {} editable\n{}", e.path(), doc.editable.iter().count(), doc.view.to_string().chars().take(1500).collect::<String>());
            if let Ok(to) = std::env::var("KIRBY_OUT") {
                std::fs::write(std::path::Path::new(&to).join(e.file_name()), out).unwrap();
            }
        }
        assert!(seen > 0);
    }
}
