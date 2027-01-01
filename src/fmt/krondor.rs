//! Return to Krondor (`<name>.rtk`): a line of copyright, then gzip around plain text. A line is a
//! name and its value, and `begin` and `end` hold together what belongs to one thing.

use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;
use memchr::memmem;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::ops::Range;

const HEAD: &[u8] = b"(c) 1998 PyroTechnix,Inc.\x1a";
const PERSON: &[u8] = b"\n            CharInst ";
const ITEM: &[u8] = b"\n                InvItem ";
const MOST_TEXT: u64 = 32 << 20;

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![];
    flate2::read::GzDecoder::new(d.strip_prefix(HEAD)?).take(MOST_TEXT).read_to_end(&mut out).ok()?;
    ((out.len() as u64) < MOST_TEXT && out.starts_with(b"SavedGame")).then_some(out)
}

fn put(outer: &[u8], text: &[u8]) -> Vec<u8> {
    let mut e = flate2::GzBuilder::new().operating_system(11).write(HEAD.to_vec(), flate2::Compression::default());
    // Writing to memory can't fail.
    let _ = e.write_all(text);
    e.finish().unwrap_or_else(|_| outer.to_vec())
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD) && unpack(d).is_some()
}

/// The value on the line called `name`, `deep` spaces in. Where there are two, the first.
fn line(d: &[u8], part: &Range<usize>, deep: usize, name: &str) -> Option<Range<usize>> {
    let at = between(&d[..part.end], part.start, &format!("\n{}{name} : ", " ".repeat(deep)), b'\n')?;
    let comma = memchr::memchr(b',', &d[at.clone()]).map_or(at.end, |i| at.start + i);
    Some(at.start..comma)
}

/// The things that start with `start`: each one's name, and where it stands up to its `end`.
fn things<'a>(d: &'a [u8], part: &Range<usize>, start: &'a [u8], deep: usize) -> Vec<(String, Range<usize>)> {
    let end = format!("\n{}end", " ".repeat(deep));
    let found: Vec<usize> = memmem::find_iter(&d[part.clone()], start).map(|i| part.start + i).collect();
    found
        .iter()
        .enumerate()
        .filter_map(|(i, &at)| {
            let part = at..found.get(i + 1).copied().unwrap_or(part.end);
            let name = at + start.len()..at + start.len() + memchr::memchr(b'\n', &d[at + start.len()..part.end])?;
            let to = memmem::find(&d[name.end..part.end], end.as_bytes()).map_or(part.end, |i| name.end + i + 1);
            Some((String::from_utf8_lossy(&d[name.clone()]).trim().to_string(), name.end..to))
        })
        .collect()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let text = unpack(d).ok_or(problem!(OtherFile, "not a Return to Krondor save"))?;
    let mut t = TextValues::new(&text);
    let mut seen: HashSet<String> = HashSet::new();
    for (id, part) in things(&text, &(0..text.len()), PERSON, 12) {
        let who = id.split('_').next().unwrap_or(&id);
        if line(&text, &part, 16, "Level").is_none() || seen.contains(who) {
            continue;
        }
        seen.insert(who.to_string());
        t.whole(&["Party", who, "Level"], line(&text, &part, 16, "Level"), 1, 30);
        t.whole(&["Party", who, "Experience"], line(&text, &part, 16, "ExperiencePts"), 0, i32::MAX.into());
        t.whole(&["Party", who, "Advancement points"], line(&text, &part, 16, "AdvancementPts"), 0, i32::MAX.into());
        for (label, name) in [("Health", "Health"), ("Spell points", "SpellPts")] {
            // What is left, a comma and the most there can be.
            let Some(at) = line(&text, &part, 16, name) else { continue };
            let most = between(&text[..part.end], at.end, ", ", b'\n').and_then(|m| std::str::from_utf8(&text[m]).ok()?.trim().parse().ok()).unwrap_or(0);
            t.whole(&["Party", who, label], Some(at), 0, most);
        }
        let mut names: HashMap<String, usize> = HashMap::new();
        for (item, one) in things(&text, &part, ITEM, 16) {
            let Some(at) = line(&text, &one, 20, "Quantity") else { continue };
            let most = if item == "Gold" { 99_999 } else { 999 };
            let row = format!("{who}: {item}");
            let copies = names.entry(item).and_modify(|n| *n += 1).or_insert(1);
            let row = if *copies == 1 { row } else { format!("{row} ({copies})") };
            t.whole(&["Items", &row], Some(at), 1, most);
        }
    }
    if seen.is_empty() {
        return Err(problem!(Missing, "no party in this save").into());
    }
    t.inside(d, put);
    Ok(t.finish("Return to Krondor save"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_party_and_its_things_can_be_changed() {
        let item = |name: &str, n: &str| format!("                InvItem {name}\n                begin\n                    QualityPts : 500\n{n}                end\n\n");
        let text = format!(
            "SavedGame A\nbegin\n        Group Party\n            CharInst James_m0\n            begin\n                Level : 14\n                Health : 86, 160\n                AdvancementPts : 0\n                ExperiencePts : 100\n\n{}{}{}            end\n            CharInst Chest_m0\n            begin\n                Kind : 2\n            end\n",
            item("Lockpicks", ""),
            item("Gold", "                    Quantity : 9\n"),
            item("Gold", "                    Quantity : 4\n")
        );
        let d = put(&[], text.as_bytes());
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Party/Chest").is_none() && doc.view.pointer("/Items/James: Lockpicks").is_none());
        doc.set("/Items/James: Gold (2)", 900.into()).unwrap();
        doc.set("/Party/James/Health", 160.into()).unwrap();
        assert!(doc.set("/Party/James/Health", 161.into()).is_err());
        let want = text.replace("Quantity : 4", "Quantity : 900").replace("Health : 86", "Health : 160");
        assert_eq!(unpack(&doc.to_bytes().unwrap()).unwrap(), want.as_bytes());
        assert!(!looks(HEAD));
    }
}
