//! Torchlight characters (`<n>.SVT`, also the game's `backup.tmp`).
//!
//! The file is plain: u32 version (0x17), class, difficulty, the hero's looks and place, name,
//! level, experience, fame, health, mana, unspent points, skill levels, spells, the four stats,
//! gold and the items, and at the end of the file its own size. The layout is the forerunner of
//! Torchlight II's (see [`super::torchlight2`]). Every number is changed in place.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::torchlight2::Rd;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashMap;

const VERSION: i32 = 0x17;
const DIFFICULTY: [&str; 4] = ["Easy", "Normal", "Hard", tx("Very Hard")];
/// Potions and scrolls stack this high.
const STACK: i64 = 20;
/// What the items that stack do when used; the save names it in every language.
const STACKS: [&str; 4] = ["HPBONUS", "MANABONUS", "PORTAL", "IDENTIFY"];

type R<T> = Result<T, String>;

/// The class, and where the difficulty is.
fn header(r: &mut Rd) -> R<(String, usize)> {
    if r.i32()? != VERSION {
        return Err(problem!(OtherFile, "not a Torchlight character").into());
    }
    let class = r.text()?;
    if class.is_empty() || !class.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(problem!(OtherFile, "not a Torchlight character").into());
    }
    let at = r.pos;
    r.take(4)?;
    Ok((class, at))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 400 && d.ends_with(&(d.len() as u32).to_le_bytes()) && header(&mut Rd { d, pos: 0 }).is_ok()
}

/// One effect; returns its name.
fn effect(r: &mut Rd) -> R<String> {
    let name = r.text()?;
    for _ in 0..3 {
        r.text()?;
    }
    r.take(73)?;
    Ok(name)
}

struct Item {
    name: String,
    stack_at: usize,
    stacks: bool,
}

fn item(r: &mut Rd, depth: usize) -> R<Item> {
    if depth > 4 {
        return Err(problem!(Damaged, "bad item").into());
    }
    r.take(8)?; // the kind of item
    let name = r.text()?;
    r.text()?;
    r.text()?;
    r.take(139)?; // its own id, place, looks
    let stack_at = r.pos;
    r.take(8)?; // stack, sockets
    for _ in 0..r.count(100)? {
        item(r, depth + 1)?;
    }
    r.take(24)?;
    let n = r.i16()?;
    if n < 0 {
        return Err(problem!(Damaged, "bad item").into());
    }
    r.take(8 * n as usize)?;
    let mut stacks = false;
    for list in 0..3 {
        for k in 0..r.count(1000)? {
            let name = effect(r)?;
            // The second list is what using the item does.
            stacks |= list == 1 && k == 0 && STACKS.contains(&name.as_str());
        }
    }
    Ok(Item { name, stack_at, stacks })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Torchlight character").into());
    }
    let mut b = Builder::new(d);
    let mut r = Rd { d, pos: 0 };
    let (class, diff_at) = header(&mut r)?;
    b.info(&["Hero", "Class"], class);
    if d[diff_at..diff_at + 4].iter().skip(1).all(|&x| x == 0) && usize::from(d[diff_at]) < DIFFICULTY.len() {
        b.named(&["Hero", "Difficulty"], diff_at, Kind::I32, &DIFFICULTY);
    }
    r.take(77)?;
    let name = r.text()?;
    b.info(&["Hero", "Name"], name);
    r.take(84)?;
    let max = i32::MAX as i64;
    let level = r.i32()?;
    if !(1..=100).contains(&level) {
        return Err(format!("level {level}"));
    }
    b.ranged(&["Progress", "Level"], r.pos - 4, Kind::I32, 1, 100);
    b.ranged(&["Progress", "Experience"], r.pos, Kind::I32, 0, max);
    r.take(4)?;
    for k in ["Fame level", "Fame"] {
        let v = r.i32()?;
        b.info(&["Progress", k], v);
    }
    // Each is followed by its highest value before the stats and gear are counted.
    b.ranged(&["Health and mana", "Health"], r.pos, Kind::F32, 1, OPEN);
    r.take(12)?;
    b.ranged(&["Health and mana", "Mana"], r.pos, Kind::F32, 0, OPEN);
    r.take(20)?;
    let play = f32::from_le_bytes(r.take(4)?.try_into().unwrap());
    if !play.is_finite() || play < 0.0 {
        return Err(problem!(Damaged, "bad play time").into());
    }
    b.info(&["Hero", "Play time (seconds)"], play.round() as i64);
    r.take(4)?;
    for k in ["Attribute points", "Skill points"] {
        b.ranged(&["Points", k], r.pos, Kind::I32, 0, 10_000);
        r.take(4)?;
    }
    r.take(28)?;
    let skills = r.count(10_000)?;
    r.take(4 * skills)?;
    for _ in 0..4 {
        let name = r.text()?;
        let level = r.i32()?;
        if !name.is_empty() {
            b.info(&["Spells", &name], level);
        }
    }
    r.take(28)?;
    for k in ["Strength", "Dexterity", "Defense", "Magic"] {
        b.ranged(&["Stats", k], r.pos, Kind::I32, 0, OPEN);
        r.take(4)?;
    }
    b.ranged(&["Progress", "Gold"], r.pos, Kind::I32, 0, max);
    r.take(4 + 16)?;
    // Named marks some characters carry, then the items.
    for _ in 0..r.count(1000)? {
        r.text()?;
    }
    // Every item has to be read, so the stacks are certain to be where they should.
    let mut seen: HashMap<String, usize> = HashMap::new();
    for _ in 0..r.count(100_000)? {
        let it = item(&mut r, 0)?;
        if it.stacks {
            let name = if it.name.trim().is_empty() { "Item".to_string() } else { it.name };
            let n = seen.entry(name.clone()).or_default();
            *n += 1;
            let label = if *n > 1 { format!("{name} ({n})") } else { name };
            b.ranged(&["Items", &label], it.stack_at, Kind::I32, 1, STACK);
        }
    }
    Ok(b.finish("Torchlight character", Checksum::None).with_note(
        crate::i18n::tx("Level, experience, gold, unspent points, the four stats, health, mana, and the potions and scrolls carried. This file has no checksum; values are changed in place."),
    ))
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    use super::*;

    fn text(d: &mut Vec<u8>, s: &str) {
        d.extend((s.encode_utf16().count() as i16).to_le_bytes());
        d.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
    }

    fn int(d: &mut Vec<u8>, v: i32) {
        d.extend(v.to_le_bytes());
    }

    fn effect(d: &mut Vec<u8>, name: &str) {
        text(d, name);
        d.extend([0; 6 + 73]);
    }

    fn item(d: &mut Vec<u8>, name: &str, stack: i32, use_: Option<&str>, gem: bool) {
        d.extend([7; 8]);
        text(d, name);
        text(d, "");
        text(d, "");
        d.extend([0; 139]);
        int(d, stack);
        int(d, i32::from(gem));
        int(d, i32::from(gem));
        if gem {
            item(d, "Cracked Ember", 1, None, false);
        }
        d.extend([0; 24]);
        d.extend(1i16.to_le_bytes());
        d.extend([0; 8]);
        int(d, 1);
        effect(d, "OFTHEBEAR");
        int(d, i32::from(use_.is_some()));
        if let Some(u) = use_ {
            effect(d, u);
        }
        int(d, 0);
    }

    /// A made-up character.
    pub fn sample() -> Vec<u8> {
        made(&[])
    }

    /// `marks`: the names a later game keeps between the gold and the items.
    fn made(marks: &[&str]) -> Vec<u8> {
        let mut d = vec![];
        int(&mut d, VERSION);
        text(&mut d, "Alchemist");
        int(&mut d, 1);
        d.extend([0; 77]);
        text(&mut d, "Tester");
        d.extend([0; 84]);
        for v in [20, 12_345, 3, 999] {
            int(&mut d, v);
        }
        d.extend(500.0f32.to_le_bytes());
        d.extend([0; 8]);
        d.extend(120.0f32.to_le_bytes());
        d.extend([0; 16]);
        d.extend(3600.0f32.to_le_bytes());
        d.extend([0; 4]);
        int(&mut d, 5);
        int(&mut d, 4);
        d.extend([0; 28]);
        for v in [2, 1, 0] {
            int(&mut d, v);
        }
        for s in ["HEAL SELF", "", "", ""] {
            text(&mut d, s);
            int(&mut d, 1);
        }
        d.extend([0; 28]);
        for v in [10, 20, 30, 40, 777] {
            int(&mut d, v);
        }
        d.extend([0; 16]);
        int(&mut d, marks.len() as i32);
        for m in marks {
            text(&mut d, m);
        }
        int(&mut d, 3);
        item(&mut d, "Health Potion", 5, Some("HPBONUS"), false);
        item(&mut d, "Sword", 1, None, true);
        item(&mut d, "Health Potion", 2, Some("HPBONUS"), false);
        d.extend([0; 300]);
        let n = d.len() as i32 + 4;
        int(&mut d, n);
        d
    }

    #[test]
    fn reads_and_edits_in_place() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        for (p, want) in [
            ("/Hero/Class", "Alchemist".into()),
            ("/Hero/Name", "Tester".into()),
            ("/Hero/Difficulty", "Normal".into()),
            ("/Hero/Play time (seconds)", 3600.into()),
            ("/Progress/Level", 20.into()),
            ("/Progress/Gold", 777.into()),
            ("/Stats/Defense", 30.into()),
            ("/Points/Attribute points", 5.into()),
            ("/Points/Skill points", 4.into()),
            ("/Health and mana/Mana", serde_json::Value::from(120.0)),
            ("/Spells/HEAL SELF", 1.into()),
            ("/Items/Health Potion", 5.into()),
            ("/Items/Health Potion (2)", 2.into()),
        ] {
            assert_eq!(doc.view.pointer(p), Some(&want), "{p}");
        }
        // Gear doesn't stack, so it isn't listed.
        assert!(doc.view.pointer("/Items/Sword").is_none());
        doc.set("/Progress/Gold", 778.into()).unwrap();
        doc.set("/Items/Health Potion (2)", 20.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view.pointer("/Items/Health Potion (2)"), Some(&20.into()));
    }

    #[test]
    fn named_marks_ahead_of_the_items_are_skipped() {
        let t = parse(&made(&["Town portal", "Shrine"])).unwrap();
        assert_eq!(t.view.pointer("/Items/Health Potion"), Some(&5.into()));
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = sample();
        assert!(!looks(&d[..d.len() - 1]));
        for cut in 0..d.len() {
            let mut bad = d[..cut].to_vec();
            let n = bad.len() as u32 + 4;
            bad.extend(n.to_le_bytes());
            let _ = parse(&bad);
        }
        // An item count that runs into the rest of the file.
        let at = d.windows(4).rposition(|w| w == 3i32.to_le_bytes()).unwrap();
        let mut bad = d.clone();
        bad[at..at + 4].copy_from_slice(&90_000i32.to_le_bytes());
        assert!(parse(&bad).is_err());
    }

    /// SAVE_EDITOR_TL1 = a folder of .SVT files.
    #[test]
    #[ignore]
    fn real_saves() {
        crate::fmt::grimdawn::tests::research("SAVE_EDITOR_TL1", |n| n.to_lowercase().ends_with(".svt"), "Torchlight character", &["/Progress/Gold", "/Stats/Strength", "/Health and mana/Mana", "/Points/Skill points"]);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
