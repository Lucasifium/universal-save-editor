//! Star Wars: The Force Unleashed II (`LEC_TFU2.BIN`): lines such as
//! `Persistence.Store.Slot[1].Profile.TimeSaved = "0";` up to the first NUL, filled up to a fixed
//! size, with every byte combined with 0x80 plus the low seven bits of its place. The slot being
//! played is there a second time as `Persistence.Slot`, so a change goes into both. The layout was
//! worked out from a public save.

use super::spans::{finish, read, Kind, Span};
use crate::tree::{esc, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::ops::Range;

pub const KIND: &str = "The Force Unleashed II save";
const FIRST: &[u8] = b"Persistence.ActiveSlot = ";

fn mask(d: &[u8]) -> Vec<u8> {
    d.iter().enumerate().map(|(i, b)| b ^ (0x80 | (i & 0x7F) as u8)).collect()
}

/// The text without what fills up the file.
pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    if !d.get(..FIRST.len()).is_some_and(|head| mask(head) == FIRST) {
        return None;
    }
    let mut text = mask(d);
    text.truncate(memchr::memchr(0, &text)?);
    Some(text)
}

pub fn pack(file: &[u8], text: &[u8]) -> Result<Vec<u8>, String> {
    if text.len() >= file.len() {
        return Err(problem!(NoRoom, "The save has no room for this").into());
    }
    let mut out = mask(file);
    out[..text.len()].copy_from_slice(text);
    out[text.len()] = 0;
    Ok(mask(&out))
}

pub fn looks(text: &[u8]) -> bool {
    text.starts_with(FIRST)
}

/// Every name in front of ` = ` with the place of its value, without quotes around it.
fn lines(d: &[u8]) -> HashMap<&str, Range<usize>> {
    let mut out = HashMap::new();
    let mut at = 0;
    for line in d.split(|b| *b == b'\n') {
        let parts = std::str::from_utf8(line).ok().and_then(|l| l.strip_suffix(';')?.split_once(" = "));
        if let Some((name, value)) = parts {
            let start = at + name.len() + 3;
            let quoted = value.len() >= 2 && value.starts_with('"') && value.ends_with('"');
            out.insert(name, start + usize::from(quoted)..start + value.len() - usize::from(quoted));
        }
        at += line.len() + 1;
    }
    out
}

/// `LightBlue` as `Light Blue`, and the few names that need more than that.
fn words(s: &str) -> String {
    let fixed = match s {
        "Guykiller" => "Guybrush Threepkiller",
        "Nemoidian" => "Neimoidian",
        "Kota" => "General Kota",
        "TFU1Classic" => "Classic (first game)",
        "TFU1UltimateEvil" => "Ultimate evil (first game)",
        "TFU1UltimateGood" => "Ultimate good (first game)",
        _ => "",
    };
    let mut out = String::from(fixed);
    for c in s.chars().filter(|_| fixed.is_empty()) {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

struct Slot<'a> {
    d: &'a [u8],
    all: &'a HashMap<&'a str, Range<usize>>,
    prefix: String,
    active: bool,
}

impl Slot<'_> {
    fn text(&self, name: &str) -> Option<&str> {
        std::str::from_utf8(&self.d[self.all.get(format!("{}{name}", self.prefix).as_str())?.clone()]).ok()
    }

    /// The value and its place, or places when this is the slot being played.
    fn value(&self, name: &str, kind: Kind) -> Option<(Value, Span)> {
        let here = self.all.get(format!("{}{name}", self.prefix).as_str())?.clone();
        // Whole numbers stand there as `235588` in quotes or as `16500.000000`.
        let (v, kind) = match (read(&self.d[here.clone()], kind), kind) {
            (Some(v), _) => (v, kind),
            (None, Kind::Number(least, most)) => {
                let kind = Kind::Whole(least, most);
                (read(&self.d[here.clone()], kind)?, kind)
            }
            _ => return None,
        };
        let mut at = vec![here];
        if self.active {
            at.extend(self.all.get(format!("Persistence.Slot.{name}").as_str()).cloned());
        }
        Some((v, Span { at, lengths: vec![], kind }))
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Force Unleashed II save").into());
    }
    let all = lines(d);
    let active = all.get("Persistence.ActiveSlot").and_then(|r| std::str::from_utf8(&d[r.clone()]).ok()?.parse::<f64>().ok()).unwrap_or(0.0);
    let (mut slots, mut view, mut spans) = (Map::new(), Map::new(), vec![]);
    for n in 1..=9 {
        let slot = Slot { d, all: &all, prefix: format!("Persistence.Store.Slot[{n}]."), active: f64::from(n) == active };
        if slot.text("Profile.TimeSaved").is_none_or(|t| !t.contains(':')) {
            continue;
        }
        let mut row = Map::new();
        for (label, name, most) in [("Force points", "TFU2Campaign.CampaignData.XP", 9_999_999), ("Force Fury", "TFU2Campaign.CampaignData.ForceFuryPoints", 1000)] {
            if let Some((v, span)) = slot.value(name, Kind::Number(0, most)) {
                row.insert(label.into(), v);
                spans.push((format!("/Slots/Slot {n}/{label}"), span));
            }
        }
        slots.insert(format!("Slot {n}"), row.into());
        if !slot.active {
            continue;
        }
        let mut names: Vec<&str> = all.keys().filter_map(|k| k.strip_prefix(slot.prefix.as_str())?.strip_prefix("Profile.")).collect();
        names.sort_unstable();
        let (mut costumes, mut crystals) = (Map::new(), Map::new());
        for full in names {
            let Some(name) = full.strip_suffix("Unlocked") else { continue };
            let (list, title, id) = match (name.strip_prefix("Costumes."), name.strip_prefix("SaberCrystals.").and_then(|c| c.strip_suffix("Crystal"))) {
                (Some(id), _) => (&mut costumes, "Costumes", id),
                (_, Some(id)) => (&mut crystals, "Saber crystals", id),
                _ => continue,
            };
            let (shown, mut row) = (words(id), Map::new());
            for (label, field, kind) in [("Unlocked", "Unlocked", Kind::Unlocked), ("Count", "Quantity", Kind::Number(0, 2))] {
                if let Some((v, span)) = slot.value(&format!("Profile.{name}{field}"), kind) {
                    row.insert(label.into(), v);
                    spans.push((format!("/{title}/{}/{label}", esc(&shown)), span));
                }
            }
            list.insert(shown, row.into());
        }
        view.insert("Costumes".into(), costumes.into());
        view.insert("Saber crystals".into(), crystals.into());
    }
    if slots.is_empty() {
        return Err(problem!(Missing, "no slot is in use yet").into());
    }
    let mut all_view = json!({ "Slots": slots });
    all_view.as_object_mut().ok_or(problem!(Missing, "no view"))?.extend(view);
    Ok(finish(d, all_view, spans, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(points: &str, fett: &str, blue: &str) -> String {
        let slot = |p: &str| {
            format!("{p}Profile.TimeSaved = \"2018:03:03:10:42:56\";\n{p}TFU2Campaign.CampaignData.XP = {points};\n{p}TFU2Campaign.CampaignData.ForceFuryPoints = 250.000000;\n{p}Profile.Costumes.BobaFettUnlocked = {fett};\n{p}Profile.SaberCrystals.LightBlueCrystalUnlocked = true;\n{p}Profile.SaberCrystals.LightBlueCrystalQuantity = {blue};\n")
        };
        format!("Persistence.ActiveSlot = 1.000000;\n{}{}Persistence.Store.Slot[2].Profile.TimeSaved = \"0\";\n", slot("Persistence.Slot."), slot("Persistence.Store.Slot[1]."))
    }

    fn file(text: &str) -> Vec<u8> {
        let mut d = text.as_bytes().to_vec();
        d.push(0);
        d.extend(b"left over");
        d.resize(4096, 0);
        mask(&d)
    }

    #[test]
    fn changes_go_into_both_copies() {
        let d = file(&text("\"235588\"", "0.000000", "2.000000"));
        let inner = open(&d).unwrap();
        assert_eq!(pack(&d, &inner).unwrap(), d);
        let mut doc = parse(&inner).unwrap();
        assert_eq!(
            doc.view,
            json!({"Slots": {"Slot 1": {"Force points": 235588, "Force Fury": 250}}, "Costumes": {"Boba Fett": {"Unlocked": false}}, "Saber crystals": {"Light Blue": {"Unlocked": true, "Count": 2}}})
        );
        assert!(doc.set("/Saber crystals/Light Blue/Count", 3.into()).is_err());
        doc.set("/Slots/Slot 1/Force points", 1_000_000.into()).unwrap();
        doc.set("/Costumes/Boba Fett/Unlocked", true.into()).unwrap();
        doc.set("/Saber crystals/Light Blue/Count", 1.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(String::from_utf8(out.clone()).unwrap(), text("\"1000000\"", "2.000000", "1.000000"));
        let saved = pack(&d, &out).unwrap();
        assert_eq!((saved.len(), open(&saved).unwrap()), (d.len(), out));
    }

    #[test]
    fn a_text_that_no_longer_fits_is_refused() {
        let d = file(&text("1500.000000", "0.000000", "0.000000"));
        assert_eq!(parse(&open(&d).unwrap()).unwrap().view["Slots"]["Slot 1"]["Force points"], 1500);
        assert!(pack(&d, &vec![b'a'; d.len()]).is_err());
        assert!(open(&mask(&[b'a'; 100])).is_none() && open(&d[..10]).is_none() && open(&d[..200]).is_none());
        assert!(parse(FIRST).is_err());
    }
}
