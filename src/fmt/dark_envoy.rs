//! Dark Envoy saves (`*.save`): a zip archive with the world in its last part. That part,
//! `.packed_data.bin`, holds thousands of small text files, one for every object of the world:
//! the count, then a name with its length, a size and the text. One of them is the player.

use super::text_values::{between, TextValues};
use super::uprops::u32_at;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use serde_json::Value;
use std::io::{Read, Write};
use std::ops::Range;

pub const KIND: &str = "Dark Envoy save";
const PART: &[u8] = b".packed_data.bin";
const LOCAL: usize = 30;
/// The end of the closing directory.
const CLOSE: usize = 22;
const BIGGEST: usize = 512 << 20;
const MOST_FILES: usize = 1_000_000;
const MOST_MEMBERS: usize = 32;
/// Between the texts that are shown.
const MARK: u8 = 0;
const MOST_GOLD: i64 = 999_999;
const MOST_LOOT: i64 = 999;

struct Entry {
    head: usize,
    data: Range<usize>,
}

fn u16_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?) as usize)
}

/// Where the closing directory describes the part at `head`, counted from the directory's start.
fn listed(tail: &[u8], head: usize) -> Option<usize> {
    let mut at = 0;
    while tail.get(at..at + 4)? == b"PK\x01\x02" {
        if u32_at(tail, at + 42)? == head {
            return Some(at);
        }
        at += 46 + u16_at(tail, at + 28)? + u16_at(tail, at + 30)? + u16_at(tail, at + 32)?;
    }
    None
}

/// The last part, with the world in it.
fn world(d: &[u8]) -> Option<Entry> {
    let mut at = 0;
    while d.get(at..at + 4)? == b"PK\x03\x04" {
        let start = at.checked_add(LOCAL + u16_at(d, at + 26)? + u16_at(d, at + 28)?)?;
        let end = start.checked_add(u32_at(d, at + 18)?).filter(|e| *e <= d.len())?;
        if d.get(at + LOCAL..at + LOCAL + PART.len()) == Some(PART) {
            // Packed the usual way, with the sizes in front.
            let plain = u16_at(d, at + 6)? & 9 == 0 && u16_at(d, at + 8) == Some(8);
            let tail = &d[end..];
            let close = tail.len().checked_sub(CLOSE)?;
            let whole = tail[close..].starts_with(b"PK\x05\x06") && u32_at(tail, close + 16) == Some(end);
            return (plain && whole && listed(tail, at).is_some()).then_some(Entry { head: at, data: start..end });
        }
        at = end;
    }
    None
}

fn unpack(d: &[u8], e: &Entry) -> Option<Vec<u8>> {
    let size = u32_at(d, e.head + 22).filter(|n| *n <= BIGGEST)?;
    let mut out = vec![];
    flate2::read::DeflateDecoder::new(&d[e.data.clone()]).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size && out.starts_with(b"bin\n\x01\0\0\0")).then_some(out)
}

struct Text {
    /// Where the size stands, right in front of the text.
    size: usize,
    at: Range<usize>,
}

/// The texts whose name `wanted` picks.
fn texts(d: &[u8], wanted: impl Fn(&[u8]) -> bool) -> Option<Vec<(Vec<u8>, Text)>> {
    let count = u32_at(d, 8).filter(|n| *n <= MOST_FILES)?;
    let (mut at, mut found) = (12, vec![]);
    for _ in 0..count {
        let first = *d.get(at)? as usize;
        let (len, from) = if first < 128 { (first, at + 1) } else { (first & 127 | (*d.get(at + 1)? as usize) << 7, at + 2) };
        let name = d.get(from..from.checked_add(len)?)?;
        let size = from + len;
        let start = size + 4;
        let end = start.checked_add(u32_at(d, size)?).filter(|e| *e <= d.len())?;
        if wanted(name) {
            found.push((name.to_vec(), Text { size, at: start..end }));
        }
        at = end;
    }
    (at == d.len()).then_some(found)
}

const UNITS: &[u8] = b"\nUnits:\n";

/// The player's text and those of the party, in the order of the party.
fn shown(d: &[u8]) -> Option<Vec<Text>> {
    let player = texts(d, |n| n.starts_with(b"player/"))?.pop()?.1;
    let list = super::find_bytes(&d[player.at.clone()], UNITS).map_or(player.at.end, |a| player.at.start + a + UNITS.len());
    let mut ids = vec![];
    for line in d[list..player.at.end].split(|b| *b == b'\n') {
        let Some(id) = line.strip_prefix(b"- &$").filter(|_| ids.len() < MOST_MEMBERS) else { break };
        ids.push([b"unit/", id.trim_ascii_end(), b".yaml"].concat());
    }
    let mut units = texts(d, |n| ids.iter().any(|id| id == n))?;
    units.sort_by_key(|u| ids.iter().position(|id| *id == u.0));
    let all: Vec<Text> = std::iter::once(player).chain(units.into_iter().map(|u| u.1)).collect();
    all.iter().all(|t| !d[t.at.clone()].contains(&MARK)).then_some(all)
}

fn put(file: &[u8], text: &[u8]) -> Vec<u8> {
    let build = || {
        let e = world(file)?;
        let mut d = unpack(file, &e)?;
        let mut old = shown(&d)?;
        let mut new: Vec<&[u8]> = text.split(|b| *b == MARK).collect();
        if old.len() != new.len() {
            return None;
        }
        // From the back, so what is still to come stays where it was.
        while let Some((i, _)) = old.iter().enumerate().max_by_key(|t| t.1.at.start) {
            let (t, n) = (old.swap_remove(i), new.swap_remove(i));
            d.splice(t.at.clone(), n.iter().copied());
            d[t.size..t.size + 4].copy_from_slice(&(n.len() as u32).to_le_bytes());
        }
        let mut z = flate2::write::DeflateEncoder::new(file[..e.data.start].to_vec(), flate2::Compression::default());
        z.write_all(&d).ok()?;
        let mut out = z.finish().ok()?;
        let packed = out.len() - e.data.start;
        let mut tail = file[e.data.end..].to_vec();
        let (row, close) = (listed(&tail, e.head)?, tail.len() - CLOSE);
        for (at, v) in [(14, super::borderlands::crc32(&d)), (18, packed as u32), (22, d.len() as u32)] {
            out[e.head + at..e.head + at + 4].copy_from_slice(&v.to_le_bytes());
            tail[row + at + 2..row + at + 6].copy_from_slice(&v.to_le_bytes());
        }
        tail[close + 16..close + 20].copy_from_slice(&(out.len() as u32).to_le_bytes());
        out.extend(tail);
        Some(out)
    };
    build().unwrap_or_default()
}

/// A number to show, without the ".0" of a whole one.
fn whole(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        Value::from(n as i64)
    } else {
        crate::tree::num(n)
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.get(LOCAL..LOCAL + 5) == Some(b".meta") && world(d).is_some()
}

/// The indented lines under the heading `name`.
fn section(d: &[u8], within: &Range<usize>, name: &str) -> Option<Range<usize>> {
    let start = within.start + super::find_bytes(&d[within.clone()], format!("\n{name}:\n").as_bytes())? + name.len() + 2;
    let depth = name.len() - name.trim_start().len();
    let mut at = start;
    while let Some(next) = memchr::memchr(b'\n', &d[at + 1..within.end]).map(|n| at + 1 + n) {
        let line = &d[at + 1..next];
        let inner = line.iter().take_while(|b| **b == b' ').count();
        if inner <= depth && !line.starts_with(b"-") {
            break;
        }
        at = next;
    }
    Some(start..(at + 1).min(within.end))
}

fn value(d: &[u8], within: &Range<usize>, name: &str) -> Option<Range<usize>> {
    between(&d[..within.end], within.start, &format!("\n{name}: "), b'\n')
}

fn number(d: &[u8], at: Option<Range<usize>>) -> Option<f64> {
    std::str::from_utf8(&d[at?]).ok()?.trim().parse().ok()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = world(d).and_then(|e| unpack(d, &e)).ok_or("This is not a Dark Envoy save.")?;
    let parts = shown(&inner).ok_or("The party in this Dark Envoy save could not be read.")?;
    let text = parts.iter().map(|t| &inner[t.at.clone()]).collect::<Vec<_>>().join(&MARK);
    let mut t = TextValues::new(&text);
    t.inside(d, put);
    let mut from = 0;
    for (n, part) in parts.iter().enumerate() {
        let at = from..from + part.at.len();
        from = at.end + 1;
        if n == 0 {
            let loot = section(&text, &at, "Loot").ok_or("This Dark Envoy save has no loot in it.")?;
            match value(&text, &loot, "  Gold") {
                Some(at) => t.whole(&["Loot", "Gold"], Some(at), 0, MOST_GOLD),
                // The game leaves the line out while there is no gold.
                None => {
                    if let Some(ingots) = super::find_bytes(&text[loot.clone()], b"\n  Ingots:\n") {
                        t.missing(&["Loot", "Gold"], loot.start + ingots + 1, ("  Gold: ".into(), "\n".into()), 0, MOST_GOLD, 0);
                    }
                }
            }
            t.whole(&["Loot", tx("Knowledge fragments")], value(&text, &loot, "  KnowledgeFragments"), 0, MOST_LOOT);
            t.whole(&["Loot", tx("Soul cores")], value(&text, &loot, "  SoulCores"), 0, MOST_LOOT);
            if let Some(ingots) = section(&text, &loot, "  Ingots") {
                for (label, id) in [(tx("Ingots, tier 1"), "    1"), (tx("Ingots, tier 2"), "    2"), (tx("Ingots, tier 3"), "    3")] {
                    t.whole(&["Loot", label], value(&text, &ingots, id), 0, MOST_LOOT);
                }
            }
            if let Some(n) = number(&text, value(&text, &at, "Experience")) {
                t.show(&["Loot", "Experience"], whole(n));
            }
            continue;
        }
        let name = n.to_string();
        if let Some(level) = number(&text, value(&text, &at, "  Level")) {
            t.show(&["Party", &name, "Level"], whole(level));
        }
        if let Some(health) = section(&text, &at, "  Health") {
            if let Some(most) = number(&text, value(&text, &health, "    Max")).filter(|m| *m >= 1.0) {
                t.decimal(&["Party", &name, "Health"], value(&text, &health, "    Value"), 1.0, most, 1);
                t.show(&["Party", &name, "Highest health"], whole(most));
            }
        }
        for (label, id) in [("Attribute points", "  AttributePoints"), ("Skill points", "  ClassPoints")] {
            if let Some(points) = section(&text, &at, id) {
                t.show(&["Party", &name, label], whole(number(&text, value(&text, &points, "    Value")).unwrap_or(0.0)));
            }
        }
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(name: &str, d: &[u8]) -> Vec<u8> {
        let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::fast());
        z.write_all(d).unwrap();
        let z = z.finish().unwrap();
        let mut out = b"PK\x03\x04\x14\0\0\x08\x08\0\0\0\0\0".to_vec();
        for n in [super::super::borderlands::crc32(d), z.len() as u32, d.len() as u32, name.len() as u32] {
            out.extend(n.to_le_bytes());
        }
        [out, name.into(), z].concat()
    }

    fn save(gold: &str) -> Vec<u8> {
        let unit = |hp: &str| format!("1\nunit\n\nStats:\n  AttributePoints:\n    Max: 25\n  ClassPoints:\n    Max: 34\n    Value: 8.0\n  Health:\n    Max: 240\n    PerSecond: 2.0\n    Value: {hp}\n  Level: 2\nTeam: 2\n");
        let player = format!("1\nplayer\n\nExperience: 10\nLoot:\n  EnchantmentRecipes:\n  - &$b \n{gold}  Ingots:\n    1: 9\n    2: 0\n    3: 0\n  SoulCores: 8\nUnits:\n- &$b \n- &$a \nUnlockedPopups:\n");
        let all = [("game/x.yaml", "1\n".to_string()), ("unit/a.yaml", unit("100.5")), ("player/p.yaml", player), ("unit/b.yaml", unit("240.0")), ("unit/c.yaml", unit("1.0"))];
        let mut d = b"bin\n\x01\0\0\0".to_vec();
        d.extend((all.len() as u32).to_le_bytes());
        for (name, text) in all {
            d.push(name.len() as u8);
            d.extend(name.as_bytes());
            d.extend((text.len() as u32).to_le_bytes());
            d.extend(text.as_bytes());
        }
        let mut file = part(".meta", b"bin\n");
        let head = file.len();
        file.extend(part(".packed_data.bin", &d));
        let end = file.len();
        let mut row = b"PK\x01\x02\x14\0".to_vec();
        row.extend(&file[head + 4..head + 28]);
        row.resize(42, 0);
        row.extend((head as u32).to_le_bytes());
        row.extend(PART);
        let mut close = b"PK\x05\x06".to_vec();
        close.resize(CLOSE, 0);
        close[16..20].copy_from_slice(&(end as u32).to_le_bytes());
        [file, row, close].concat()
    }

    #[test]
    fn loot_and_health_change_between_the_other_texts() {
        let d = save("  Gold: 180\n");
        assert!(looks(&d) && !looks(&d[..60]));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Party"]["1"]["Health"], 240.0);
        assert_eq!(t.view["Party"]["2"]["Health"], 100.5);
        t.set("/Loot/Gold", 45_000.into()).unwrap();
        t.set("/Loot/Ingots, tier 3", 20.into()).unwrap();
        t.set("/Party/2/Health", 240.into()).unwrap();
        assert!(t.set("/Party/1/Health", 241.into()).is_err());
        let out = t.to_bytes().unwrap();
        assert!(looks(&out));
        let t = parse(&out).unwrap();
        assert_eq!((&t.view["Loot"]["Gold"], &t.view["Loot"]["Ingots, tier 3"], &t.view["Party"]["2"]["Health"]), (&45_000.into(), &20.into(), &240.0.into()));
        let e = world(&out).unwrap();
        assert_eq!(out[e.data.end + 16..e.data.end + 28], out[e.head + 14..e.head + 26]);
        assert_eq!(texts(&unpack(&out, &e).unwrap(), |_| true).unwrap().len(), 5);
    }

    #[test]
    fn gold_that_was_left_out_gets_its_line() {
        let d = save("");
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Loot"]["Gold"], 0);
        t.set("/Loot/Gold", 7.into()).unwrap();
        let out = t.to_bytes().unwrap();
        let inner = unpack(&out, &world(&out).unwrap()).unwrap();
        assert!(crate::fmt::find_bytes(&inner, b"  - &$b \n  Gold: 7\n  Ingots:\n").is_some());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save("  Gold: 180\n"), 30);
        crate::edit_fuzz::edits_hold("save", &save(""), 30);
    }
}
