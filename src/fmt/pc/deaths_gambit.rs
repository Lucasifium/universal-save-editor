//! Death's Gambit saves: `player.sav` with the attributes and `inventory.sav` with the items.
//! Each is an INI text, once as base64 and right behind it once more with every letter moved up
//! by 0x7F, then zeros up to a fixed size.

use super::super::fields::{Builder, Checksum};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::ops::Range;
use std::sync::Arc;

const KIND: &str = "Death's Gambit save";
const UP: u32 = 0x7F;

/// What can be changed: the section and key in the text, the path on the screen and the highest value.
/// Shards and talent points go up to the most in a public save.
const VALUES: [(&str, &str, [&str; 2], i64); 14] = [
    ("STATS", "VITALITY", ["Attributes", "Vitality"], 100),
    ("STATS", "ENDURANCE", ["Attributes", "Endurance"], 100),
    ("STATS", "STRENGTH", ["Attributes", "Strength"], 100),
    ("STATS", "FINESSE", ["Attributes", "Finesse"], 100),
    ("STATS", "INTELLIGENCE", ["Attributes", "Intelligence"], 100),
    ("STATS", "HASTE", ["Attributes", "Haste"], 100),
    ("STATS", "LEVEL", ["Sorun", "Level"], 0),
    ("STATS", "DEATHS", ["Sorun", "Deaths"], 0),
    ("BOSSESKILLED", "normal", ["Sorun", "Bosses killed"], 0),
    ("BOSSESKILLED", "heroic", ["Sorun", "Heroic bosses killed"], 0),
    ("FEATHERS", "PotionMax", ["Sorun", "Phoenix Plumes"], 0),
    ("savepoint", "hope", ["Sorun", "Shards"], 1_182_196),
    ("STATS", "TALENTPOINTS", ["Sorun", "Talent points"], 862),
    ("STATS", "SPENTTALENTPOINTS", ["Sorun", "Talent points spent"], 0),
];

fn moved(text: &str) -> String {
    text.chars().filter_map(|c| char::from_u32(c as u32 + UP)).collect()
}

/// The text of a save.
fn open(d: &[u8]) -> Option<String> {
    d.starts_with(b"W").then_some(())?;
    let used = &d[..d.iter().position(|b| *b == 0)?];
    let end = used.iter().position(|b| *b >= 0x80)?;
    let text = String::from_utf8(STANDARD.decode(&used[..end]).ok()?).ok()?;
    let whole = d[used.len()..].iter().all(|b| *b == 0);
    (whole && text.starts_with('[') && moved(&text).as_bytes() == &used[end..]).then_some(text)
}

/// Puts the text back in its two forms. One that no longer fits is left out, so the check of the
/// saved file refuses it.
fn put(file: &[u8], text: &[u8]) -> Vec<u8> {
    let mut out = STANDARD.encode(text).into_bytes();
    out.extend(moved(&String::from_utf8_lossy(text)).into_bytes());
    if out.len() >= file.len() {
        return file.to_vec();
    }
    out.resize(file.len(), 0);
    out
}

/// Where the value of a key stands between its quotes.
fn value(text: &str, section: &str, key: &str) -> Option<Range<usize>> {
    let start = text.find(&format!("[{section}]\r\n"))? + section.len() + 4;
    let end = text[start..].find("\r\n[").map_or(text.len(), |n| start + n + 2);
    let mut at = start;
    for line in text[start..end].split_inclusive("\r\n") {
        if let Some(v) = line.strip_prefix(key).and_then(|l| l.strip_prefix("=\"")) {
            let from = at + line.len() - v.len();
            return Some(from..from + v.find('"')?);
        }
        at += line.len();
    }
    None
}

fn whole(text: &str) -> Option<i64> {
    let n: f64 = text.parse().ok()?;
    (n >= 0.0 && n.fract() == 0.0 && n < 1e9).then_some(n as i64)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() <= 1 << 20 && open(d).is_some()
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let mut text = String::from_utf8(std::mem::take(d)).map_err(|_| ODD)?;
    for (tag, now) in changes {
        let (section, key) = tag.split_once('|').ok_or(ODD)?;
        text.replace_range(value(&text, section, key).ok_or(ODD)?, &format!("{now}.000000"));
    }
    *d = text.into_bytes();
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let text = open(d).ok_or(ODD)?;
    let mut b = Builder::new(text.as_bytes());
    b.inside(d, put);
    for (section, key, path, most) in VALUES {
        let Some(now) = value(&text, section, key).and_then(|at| whole(&text[at])) else { continue };
        if most == 0 {
            b.info(&path, now);
        } else {
            b.count(&path, now, 0, most.max(now), format!("{section}|{key}"));
        }
    }
    if b.is_empty() {
        return Err(ODD.into());
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(post)))
}

/// The labels that only stand in the table above.
#[allow(dead_code)]
fn labels() -> [&'static str; 4] {
    [tx("Heroic bosses killed"), tx("Phoenix Plumes"), tx("Talent points spent"), tx("Haste")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(text: &str, len: usize) -> Vec<u8> {
        put(&vec![0; len], text.as_bytes())
    }

    fn player() -> Vec<u8> {
        sample("[BOSSESKILLED]\r\nheroic=\"2.000000\"\r\n[STATS]\r\nDEATHS=\"21.000000\"\r\nHASTE=\"7.000000\"\r\nVITALITY=\"9.000000\"\r\nLEVEL=\"15.000000\"\r\n[Build]\r\nVITALITY=\"3.000000\"\r\n", 1024)
    }

    #[test]
    fn both_copies_change() {
        let d = player();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((doc.kind_name.as_str(), &doc.view["Attributes"]["Vitality"]), (KIND, &9.into()));
        doc.set("/Attributes/Vitality", 100.into()).unwrap();
        assert!(doc.set("/Attributes/Haste", 101.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), 1024);
        let text = open(&out).unwrap();
        assert!(text.contains("VITALITY=\"100.000000\"\r\nLEVEL") && text.contains("[Build]\r\nVITALITY=\"3.0"));

        let bag = sample("[savepoint]\r\nhope=\"1182196.000000\"\r\n[STATS]\r\nTALENTPOINTS=\"8.000000\"\r\n[inventory]\r\nslot0=\"260:1:\"\r\n", 1024);
        let doc = parse(&bag).unwrap();
        assert_eq!((doc.kind_name.as_str(), &doc.view["Sorun"]["Shards"]), (KIND, &1_182_196.into()));
        assert!(!looks(&bag[..200]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("player.sav", &player(), 30);
    }
}
