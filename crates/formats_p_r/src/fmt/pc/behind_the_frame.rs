//! Behind the Frame's `saveData.txt`: JSON under a repeating key. Every part of it is a list
//! entry with a name and another JSON text in base64.

use super::super::fields::{Builder, Checksum};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::Value;
use std::sync::Arc;

const KIND: &str = "Behind the Frame save";
const KEY: &[u8] = b"SILVER LINING STUDIO ALL RIGHT RESERVED";
const START: &[u8] = b"{\"StringData\":[";

/// The colours found so far, in the game and in The Jack Chapter.
const COLOURS: [(&str, &str); 6] = [
    ("YellowCinema", tx("Yellow")),
    ("GreenCinema", tx("Green")),
    ("RedCinema", tx("Red")),
    ("BlueCinema", tx("Blue")),
    ("WhiteCinema", tx("White")),
    ("PurpleCinema", tx("Purple")),
];
const PARTS: [(&str, &str); 2] = [("Colors", "PigmentData"), ("Colors, The Jack Chapter", "PigmentData_DLC")];

fn mask(d: &[u8]) -> Vec<u8> {
    d.iter().zip(KEY.iter().cycle()).map(|(b, k)| b ^ k).collect()
}

fn open(d: &[u8]) -> Option<Value> {
    (d.len() > START.len() && mask(&d[..START.len()]) == START).then_some(())?;
    serde_json::from_slice(&mask(d)).ok()
}

fn entry<'a>(all: &'a mut Value, name: &str) -> Option<&'a mut Value> {
    all["StringData"].as_array_mut()?.iter_mut().find(|e| e["Key"] == name)?.get_mut("Value")
}

fn part(all: &mut Value, name: &str) -> Option<Value> {
    serde_json::from_slice(&STANDARD.decode(entry(all, name)?.as_str()?).ok()?).ok()
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some_and(|mut v| part(&mut v, "DeviceData").is_some_and(|p| p["PassChapter"].is_u64()))
}

/// `changes` name the part and the value in it.
fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let mut all = open(d).ok_or(ODD)?;
    for (tag, now) in changes {
        let (name, key) = tag.split_once('/').ok_or(ODD)?;
        let mut inner = part(&mut all, name).ok_or(ODD)?;
        inner[key] = serde_json::from_str(now).map_err(|_| ODD)?;
        *entry(&mut all, name).ok_or(ODD)? = STANDARD.encode(inner.to_string()).into();
    }
    *d = mask(all.to_string().as_bytes());
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut all = open(d).ok_or(ODD)?;
    let device = part(&mut all, "DeviceData").ok_or(ODD)?;
    let flow = part(&mut all, "FlowData").unwrap_or_default();
    let mut b = Builder::new(d);
    b.info(&["Story", "Chapter"], flow["Chapter"].as_u64().unwrap_or_default());
    b.info(&["Story", "Step"], flow["Step"].as_u64().unwrap_or_default());
    b.count(&["Story", tx("Chapters finished")], device["PassChapter"].as_i64().unwrap_or_default(), 0, 6, "DeviceData/PassChapter".into());
    for (group, name) in PARTS {
        let Some(found) = part(&mut all, name) else { continue };
        for (key, colour) in COLOURS {
            if let Some(have) = found[key].as_bool() {
                b.choose_at(&[group, colour, "Found"], have, format!("{name}/{key}"));
            }
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(post)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let e = |k: &str, v: &str| format!("{{\"Key\":\"{k}\",\"Value\":\"{}\"}}", STANDARD.encode(v));
        let parts = [
            e("FlowData", r#"{"Chapter":2,"Step":3,"PassGroups":[]}"#),
            e("PigmentData", r#"{"YellowCinema":false,"GreenCinema":true}"#),
            e("PigmentData_DLC", r#"{"YellowCinema":false,"GreenCinema":false}"#),
            e("DeviceData", r#"{"Language":"French","MusicVolume":0.5,"PassChapter":1}"#),
        ];
        mask(format!("{{\"StringData\":[{}],\"IntData\":[]}}", parts.join(",")).as_bytes())
    }

    #[test]
    fn colours_and_chapters_change() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Colors"]["Green"]["Found"], true);
        doc.set("/Colors/Yellow/Found", true.into()).unwrap();
        doc.set("/Story/Chapters finished", 6.into()).unwrap();
        assert!(doc.set("/Story/Chapters finished", 7.into()).is_err());
        let out = doc.to_bytes().unwrap();
        let mut again = parse(&out).unwrap();
        assert_eq!(again.view, doc.view);
        // Back to what it was gives the file it was.
        again.set("/Colors/Yellow/Found", false.into()).unwrap();
        again.set("/Story/Chapters finished", 1.into()).unwrap();
        assert_eq!(again.to_bytes().unwrap(), d);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("saveData.txt", &sample(), 30);
    }
}
