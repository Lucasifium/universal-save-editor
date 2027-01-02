//! Mayhem Brawler (`userState.hcsf`): what is unlocked and the stages that were finished. The
//! file is "HCSF", a version, a hash (FNV-1a with 64 bits) and a JSON text with every byte
//! turned by its place.

use super::super::bytes::{le32, le64};
use super::super::fields::{Builder, Checksum};
use super::{set_json, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use serde_json::Value;

const KIND: &str = "Mayhem Brawler save";
const HEAD: usize = 16;
const UNLOCKS: [(&str, &str); 2] = [("isArcadeModeUnlocked", "Arcade mode"), ("isChristinaUnlocked", "Christina")];

fn mask(at: usize) -> u8 {
    match at {
        2 => 3,
        _ => [2, (at + 1) as u8, 6, 0][at % 4],
    }
}

fn hash(d: &[u8]) -> u64 {
    d.iter().fold(0xCBF2_9CE4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01B3))
}

fn turned(d: &[u8]) -> Vec<u8> {
    d.iter().enumerate().map(|(i, b)| b ^ mask(i)).collect()
}

fn put(file: &[u8], text: &[u8]) -> Vec<u8> {
    let body = turned(text);
    [&file[..8], &hash(&body).to_le_bytes(), &body].concat()
}

fn open(d: &[u8]) -> Option<(String, Value)> {
    let ok = d.len() > HEAD && d.starts_with(b"HCSF") && le32(d, 4) == 1 && le64(d, 8) == hash(&d[HEAD..]);
    let text = String::from_utf8(ok.then(|| turned(&d[HEAD..]))?).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    v.get("finishedLevelArchive")?.is_array().then_some((text, v))
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (text, v) = open(d).ok_or(ODD)?;
    let mut b = Builder::new(text.as_bytes());
    b.inside(d, put);
    for (key, label) in UNLOCKS {
        if let Some(now) = v[key].as_bool() {
            b.choose_at(&["Unlocked", label], now, format!("/{key}"));
        }
    }
    for (i, stage) in v["finishedLevelArchive"].as_array().into_iter().flatten().enumerate() {
        let row = (i + 1).to_string();
        let n = |key: &str| stage[key].as_i64();
        if let (Some(hero), Some(level), Some(map), Some(hardest)) = (stage["hero"].as_str(), n("levelIndex"), n("mapIndex"), n("_highestDifficulty")) {
            b.info(&["Stages", &row, tx("Character")], hero.trim_start_matches("hc."));
            b.info(&["Stages", &row, tx("Level")], level.saturating_add(1));
            b.info(&["Stages", &row, tx("Map")], map.saturating_add(1));
            b.count(&["Stages", &row, tx("Highest difficulty")], hardest, 0, 3.max(hardest), format!("/finishedLevelArchive/{i}/_highestDifficulty"));
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(set_json)))
}

/// The labels that only stand in the table above.
#[allow(dead_code)]
fn labels() -> [&'static str; 2] {
    [tx("Arcade mode"), tx("Christina")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let text = "{\n    \"version\": 1,\n    \"isArcadeModeUnlocked\": false,\n    \"isChristinaUnlocked\": true,\n    \"finishedLevelArchive\": [\n        {\n            \"hero\": \"hc.Star\",\n            \"levelIndex\": 0,\n            \"mapIndex\": 1,\n            \"_highestDifficulty\": 1\n        }\n    ],\n    \"scale\": 0.8999999761581421\n}";
        put(b"HCSF\x01\0\0\0", text.as_bytes())
    }

    #[test]
    fn unlocks_and_stages() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Stages"]["1"], serde_json::json!({"Character": "Star", "Level": 1, "Map": 2, "Highest difficulty": 1}));
        doc.set("/Unlocked/Arcade mode", true.into()).unwrap();
        doc.set("/Stages/1/Highest difficulty", 3.into()).unwrap();
        assert!(doc.set("/Stages/1/Highest difficulty", 4.into()).is_err());
        let out = doc.to_bytes().unwrap();
        let text = open(&out).unwrap().0;
        assert_eq!(text, open(&d).unwrap().0.replace("Unlocked\": false", "Unlocked\": true").replace("ficulty\": 1", "ficulty\": 3"));
        let mut bad = d.clone();
        bad[40] ^= 1;
        assert!(!looks(&bad) && !looks(&vec![0; d.len()]) && !looks(&d[..12]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("userState.hcsf", &sample(), 30);
    }
}
