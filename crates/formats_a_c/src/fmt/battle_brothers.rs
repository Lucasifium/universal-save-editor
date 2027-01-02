//! Battle Brothers saves (`.sav`): the version, a list of settings with their names, then the
//! world as one long stream. Every mercenary starts with the same 29 bytes, and the company's
//! money and supplies follow its name and banner. No checksum.

use super::bytes::{u16_at, u32_at};
use super::fields::{open_to, unique, Builder, Checksum, Kind};
use super::find_bytes;
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Battle Brothers save";
const BROTHER: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0x7D, 0x2C, 0x10, 0, 0, 0, 0, 0, 0, 0xD4, 0xC4, 0xA7, 0xE9, 0, 1, 0, 0, 1, 2, 0, 0, 0];
/// The text every mercenary's story is written from holds this word.
const STORY: &[u8] = b"%name%";
const MOST_BROTHERS: usize = 60;
const STATS: [&str; 8] = [tx("Hitpoints"), "Resolve", "Fatigue", tx("Melee skill"), tx("Ranged skill"), tx("Melee defense"), tx("Ranged defense"), "Initiative"];
/// The order of the talent stars.
const TALENTS: [&str; 8] = [tx("Hitpoints"), "Resolve", "Fatigue", "Initiative", tx("Melee skill"), tx("Ranged skill"), tx("Melee defense"), tx("Ranged defense")];

/// A text behind its 16-bit length, and what follows it.
fn text(d: &[u8], at: usize) -> Option<(&[u8], usize)> {
    let end = at + 2 + usize::from(u16_at(d, at)?);
    Some((d.get(at + 2..end)?, end))
}

fn decimal(d: &[u8], at: usize) -> Option<f32> {
    u32_at(d, at).map(f32::from_bits)
}

/// The company's banner as the settings give it.
fn banner(d: &[u8]) -> Option<&[u8]> {
    let at = find_bytes(d.get(..0x1000)?, b"\x06\0banner")?;
    text(d, at + 8).map(|(t, _)| t).filter(|t| t.starts_with(b"banner"))
}

/// Where the company's money is.
fn money(d: &[u8]) -> Option<usize> {
    let banner = banner(d)?;
    let mut needle = (banner.len() as u16).to_le_bytes().to_vec();
    needle.extend(banner);
    memchr::memmem::find_iter(d, &needle).filter(|&at| at > 0x1000).find_map(|at| {
        // The company's name ends where the banner starts.
        let named = (3..=64).any(|n| at >= n + 2 && u16_at(d, at - n - 2) == Some(n as u16));
        let end = at + needle.len();
        let amounts = |p: usize| (0..4).all(|k| decimal(d, p + 4 * k).is_some_and(|v| (0.0..=9_999_999.0).contains(&v) && v.fract() == 0.0)) && (0..4).any(|k| decimal(d, p + 4 * k) != Some(0.0));
        [5, 4].into_iter().map(|gap| end + gap).find(|&p| named && amounts(p))
    })
}

/// The eight attributes, after the figure's layers and the tags.
fn attributes(d: &[u8], start: usize) -> Option<usize> {
    let mut at = start + BROTHER.len() + 1;
    for _ in 0..*d.get(at - 1)? {
        at = text(d, at)?.1 + 65;
    }
    let tags = u16_at(d, at).filter(|&n| n < 200)?;
    at += 2;
    for _ in 0..tags {
        at = text(d, at)?.1;
        at += if *d.get(at)? == 2 { 2 } else { 5 };
    }
    let at = at + 1;
    (0..8).all(|k| u16_at(d, at + 2 * k).is_some_and(|v| (-999..=9_999).contains(&(v as i16)))).then_some(at)
}

struct Progress {
    name: String,
    xp: usize,
    level: usize,
    stars: Option<usize>,
}

/// Name, title, a decimal, experience, level and points, behind the story.
fn progress(d: &[u8], start: usize, end: usize) -> Option<Progress> {
    let story = start + find_bytes(d.get(start..end)?, STORY)?;
    let after = (0..2000).filter_map(|back| story.checked_sub(back)).find_map(|p| text(d, p).filter(|(t, e)| *e > story && t.len() > 20 && t.iter().all(|&b| b >= 9)).map(|(_, e)| e))?;
    (after..after + 0x60).find_map(|p| {
        let (name, p) = text(d, p).filter(|(t, _)| (1..=40).contains(&t.len()) && t.iter().all(|&b| b >= 0x20))?;
        let name = std::str::from_utf8(name).ok()?;
        let (title, p) = text(d, p).filter(|(t, _)| t.len() <= 40 && t.iter().all(|&b| b >= 0x20))?;
        let title = std::str::from_utf8(title).ok()?;
        decimal(d, p).filter(|v| (0.0..=1.0).contains(v) && (*v == 0.0 || *v > 0.001))?;
        let xp = p + 4;
        u32_at(d, xp).filter(|&v| v < 10_000_000)?;
        // Newer versions put six more bytes in between.
        let level = [xp + 4, xp + 10].into_iter().find(|&l| d.get(l).is_some_and(|v| (1..=33).contains(v)) && decimal(d, l + 4).is_some_and(|m| (0.01..=7.5).contains(&m)))?;
        let name = if title.is_empty() { name.to_string() } else { format!("{name} {title}") };
        Some(Progress { name, xp, level, stars: stars(d, level + 8) })
    })
}

/// The talent stars: after what changed the mood, before eight lists of the same length.
fn stars(d: &[u8], at: usize) -> Option<usize> {
    let mut p = at + 1;
    for _ in 0..*d.get(at)? {
        p = text(d, p + 1)?.1 + 4;
    }
    (p..p + 16).find(|&p| {
        let Some(own) = d.get(p..p + 8) else { return false };
        let Some(&n) = d.get(p + 8) else { return false };
        let n = usize::from(n);
        own.iter().all(|&s| s <= 3) && n > 3 && (0..8).all(|k| d.get(p + 8 + k * (n + 1)).is_some_and(|&c| usize::from(c) == n))
    })
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 0x1000 && u16_at(d, 0).is_some_and(|v| (20..1000).contains(&v)) && banner(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Battle Brothers save").into());
    }
    let mut b = Builder::new(d);
    if let Some(at) = money(d) {
        // The place is only known as long as one of the four isn't zero.
        b.ranged(&["Company", "Crowns"], at, Kind::F32Int, i64::from(decimal(d, at) != Some(0.0)), open_to(9_999_999));
        for (k, name) in ["Ammunition", "Tools", tx("Medical supplies")].into_iter().enumerate() {
            b.ranged(&["Company", name], at + 4 + 4 * k, Kind::F32Int, 0, open_to(9_999_999));
        }
    }
    let starts: Vec<usize> = memchr::memmem::find_iter(d, &BROTHER).take(MOST_BROTHERS).collect();
    let mut seen = Vec::new();
    for (i, &start) in starts.iter().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(d.len()).min(start + 0x8000);
        let Some(p) = progress(d, start, end) else { continue };
        let name = unique(&mut seen, &p.name);
        b.ranged(&["Mercenaries", &name, "Level"], p.level, Kind::U8, 1, 33);
        b.ranged(&["Mercenaries", &name, "Experience"], p.xp, Kind::U32, 0, open_to(9_999_999));
        b.ranged(&["Mercenaries", &name, "Perk points"], p.level + 1, Kind::U8, 0, 33);
        b.ranged(&["Mercenaries", &name, tx("Level-ups to spend")], p.level + 3, Kind::U8, 0, 33);
        if let Some(at) = attributes(d, start) {
            for (k, stat) in STATS.iter().enumerate() {
                b.ranged(&["Attributes", &name, stat], at + 2 * k, Kind::I16, -999, open_to(9_999));
            }
        }
        if let Some(at) = p.stars {
            for (k, stat) in TALENTS.iter().enumerate() {
                b.ranged(&["Talent stars", &name, stat], at + k, Kind::U8, 0, 3);
            }
        }
    }
    if b.is_empty() {
        return Err("Neither the company nor a mercenary was found.".into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put(d: &mut Vec<u8>, s: &str) {
        d.extend((s.len() as u16).to_le_bytes());
        d.extend(s.as_bytes());
    }

    fn sample() -> Vec<u8> {
        let mut d = 187u16.to_le_bytes().to_vec();
        for s in ["Company", "banner", "banner_16", "days", "1"] {
            put(&mut d, s);
        }
        d.resize(0x1200, 0);
        for (name, title) in [("Hans", ""), ("Adler", "the Bold")] {
            d.extend(BROTHER);
            d.push(1);
            put(&mut d, "arrow");
            d.extend([7; 65]);
            d.extend(2u16.to_le_bytes());
            put(&mut d, "Devoured");
            d.extend([2, 0]);
            put(&mut d, "human");
            d.extend([0; 5]);
            d.push(9);
            for v in [51i16, 43, 102, 61, 42, 7, -6, 108] {
                d.extend(v.to_le_bytes());
            }
            d.extend([0; 40]);
            put(&mut d, "%name% is not known to be a big talker.");
            d.extend([1, 0, 0xF1, 0x38, 0xA2, 0xEF]);
            put(&mut d, name);
            put(&mut d, title);
            d.extend(1f32.to_le_bytes());
            d.extend(91u32.to_le_bytes());
            d.extend([1, 0, 0, 0]);
            d.extend(2.9f32.to_le_bytes());
            d.extend([1, 1]);
            put(&mut d, "Won a battle");
            d.extend(134f32.to_le_bytes());
            d.extend([0; 8]);
            d.extend([3, 2, 1, 0, 0, 0, 0, 0]);
            for _ in 0..8 {
                d.push(10);
                d.extend([6; 10]);
            }
        }
        d.extend([0; 6]);
        put(&mut d, "The Company");
        put(&mut d, "banner_16");
        d.extend([0x10, 1, 1, 0, 0]);
        for v in [2000f32, 40.0, 20.0, 20.0] {
            d.extend(v.to_le_bytes());
        }
        d.extend([0; 64]);
        d
    }

    #[test]
    fn company_and_mercenaries_open() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Company"], json!({"Crowns": 2000, "Ammunition": 40, "Tools": 20, "Medical supplies": 20}));
        assert_eq!(doc.view["Mercenaries"]["Adler the Bold"], json!({"Level": 1, "Experience": 91, "Perk points": 0, "Level-ups to spend": 0}));
        assert_eq!(doc.view["Attributes"]["Hans"]["Ranged defense"], json!(-6));
        assert_eq!(doc.view["Talent stars"]["Hans"]["Resolve"], json!(2));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Company/Crowns", json!(50_000)).unwrap();
        doc.set("/Attributes/Hans/Initiative", json!(150)).unwrap();
        let again = reader::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(&vec![0; 0x2000]));
        assert!(!looks(&sample()[..0x800]));
        assert!(parse(&sample()[..0x1100]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.sav", &sample(), 20);
    }
}
