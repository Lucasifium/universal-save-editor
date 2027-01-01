//! ArcaniA: Gothic 4 and ArcaniA: Fall of Setarrif saves (`.sav`).
//!
//! A tree of named records without a checksum. The hero is a list of components near the end of
//! the file, each behind its name. `ActorComponentVariables` holds the hero's level, the
//! experience since the last level and how much the next one takes. `ActorComponentInventory` is
//! a list of stacks: an item number written as text, and how many there are.

use super::bytes::{f32_at, size_at};
use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use memchr::memmem;

pub const KIND: &str = "ArcaniA save";
const START: &[u8] = b"\x56\x34\x12\0\0\xFF\xFF\xFF\xFF\x0D\0\0\0SaveGameRoot\0";
/// A full stack; the game starts another one after that.
const STACK: i64 = 999;
/// Far more stacks than a bag holds.
const STACKS_MOST: usize = 10_000;
const EXPERIENCE: usize = 276;
const NEXT_LEVEL: usize = 280;
const LEVEL: usize = 296;

/// Where the component's own data starts. Its name is written once in the hero's record and once
/// more in front of the data.
fn component(d: &[u8], name: &str) -> Option<usize> {
    let mark = [&(name.len() as u32 + 1).to_le_bytes(), name.as_bytes(), &[0]].concat();
    let mut found = memmem::find_iter(d, &mark);
    found.next()?;
    Some(found.next()? + mark.len())
}

struct Stack {
    item: String,
    count: usize,
}

fn stacks(d: &[u8]) -> Option<Vec<Stack>> {
    let at = component(d, "ActorComponentInventory")?;
    let count = size_at(d, at + 8)?;
    if count > STACKS_MOST {
        return None;
    }
    let mut at = at + 12;
    let mut out = vec![];
    for _ in 0..count {
        // The first stack names its class, the later ones point back at it.
        let class = if d.get(at..at + 5)? == b"\0\xFF\xFF\xFF\xFF" { size_at(d, at + 5)?.checked_add(9)? } else { 4 };
        at = at.checked_add(class).filter(|&a| a < d.len())?;
        let len = size_at(d, at + 5)?;
        if size_at(d, at)? != 1 || !(2..12).contains(&len) {
            return None;
        }
        at += 9;
        let item = std::str::from_utf8(d.get(at..at + len - 1)?).ok().filter(|t| t.bytes().all(|b| b.is_ascii_digit()))?;
        at += len;
        size_at(d, at)?;
        out.push(Stack { item: item.into(), count: at });
        at += 20;
    }
    Some(out)
}

/// The experience the next level takes.
fn next_level(d: &[u8], at: usize) -> Option<f32> {
    let next = f32_at(d, at + NEXT_LEVEL)?;
    let has = f32_at(d, at + EXPERIENCE)?;
    (next >= 1.0 && next < 1e9 && (0.0..=next).contains(&has) && size_at(d, at + LEVEL)? < 1000).then_some(next)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(START) && view(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    view(d).ok_or_else(|| problem!(OtherFile, "This is not an ArcaniA save").into())
}

fn view(d: &[u8]) -> Option<TreeDoc> {
    let hero = component(d, "ActorComponentVariables")?;
    let next = next_level(d, hero)?;
    let mut b = Builder::new(d);
    b.info(&["Hero", "Level"], size_at(d, hero + LEVEL)?);
    b.ranged(&["Hero", "Experience since the last level"], hero + EXPERIENCE, Kind::F32, 0, next as i64);
    b.info(&["Hero", "Experience the next level takes"], next as i64);
    let mut names = vec![];
    for s in stacks(d)? {
        let name = unique(&mut names, &format!("Item {}", s.item));
        b.ranged(&["Items", &name], s.count, Kind::U32, 1, STACK);
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(t: &str) -> Vec<u8> {
        [&(t.len() as u32 + 1).to_le_bytes(), t.as_bytes(), &[0]].concat()
    }

    fn sample() -> Vec<u8> {
        let named = |name: &str| [text(name), vec![0; 4], text(name)].concat();
        let mut hero = vec![0; 400];
        hero[EXPERIENCE..EXPERIENCE + 4].copy_from_slice(&120.5f32.to_le_bytes());
        hero[NEXT_LEVEL..NEXT_LEVEL + 4].copy_from_slice(&1322.5f32.to_le_bytes());
        hero[LEVEL] = 3;
        let mut d = [START, &named("ActorComponentVariables"), &hero, &named("ActorComponentInventory"), &[4, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0]].concat();
        for (i, (item, count)) in [("98021", 144u32), ("521319", 999), ("521319", 7)].into_iter().enumerate() {
            match i {
                0 => d.extend([&b"\0\xFF\xFF\xFF\xFF"[..], &text("ActorStack")].concat()),
                _ => d.extend([0x17, 0, 0, 0]),
            }
            d.extend([&[1, 0, 0, 0, 1][..], &text(item), &count.to_le_bytes(), &[0; 16]].concat());
        }
        d.extend([0; 40]);
        d
    }

    #[test]
    fn hero_and_items_are_shown() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Items"], json!({"Item 98021": 144, "Item 521319": 999, "Item 521319 (2)": 7}));
        assert_eq!(doc.view["Hero"]["Level"], json!(3));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Items/Item 521319 (2)", json!(500)).unwrap();
        assert!(doc.set("/Items/Item 98021", json!(1000)).is_err());
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Items"]["Item 521319 (2)"], json!(500));
    }

    #[test]
    fn cut_off_files_are_refused() {
        let d = sample();
        for i in 0..d.len() - 60 {
            assert!(!looks(&d[..i]), "{i}");
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold(KIND, &sample(), 60);
    }
}
