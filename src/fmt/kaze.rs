//! Kaze and the Wild Masks saves (`savefile.kaz`): a .NET dictionary of texts, in base64 as a
//! whole. The text of `Slot0` and up is JSON in base64 once more, with a list of levels and what
//! was found in each.

use super::text_values::TextValues;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::ops::Range;

pub const KIND: &str = "Kaze and the Wild Masks save";
const DAY_ONE: &[u8] = b"\x16SaveRevisionFromDayOne";
/// .NET's mark for a text: this byte, a number of its own, the length and the text.
const TEXT: u8 = 6;

const TICKS: [(&str, &str); 7] = [
    ("isCompleted", "Completed"),
    ("bonus1Collected", tx("Bonus 1")),
    ("bonus2Collected", tx("Bonus 2")),
    ("hasLetterK", "K"),
    ("hasLetterA", "A"),
    ("hasLetterZ", "Z"),
    ("hasLetterE", "E"),
];

/// A length in seven bits a byte, and where the text after it starts.
fn length(d: &[u8], mut at: usize) -> Option<(usize, usize)> {
    let mut n = 0;
    for shift in (0..28).step_by(7) {
        let b = *d.get(at)?;
        at += 1;
        n |= usize::from(b & 127) << shift;
        if b < 128 {
            return Some((n, at));
        }
    }
    None
}

struct Slot {
    number: u8,
    /// The length and the text.
    at: Range<usize>,
    json: Vec<u8>,
}

fn slots(d: &[u8]) -> Vec<Slot> {
    memchr::memmem::find_iter(d, b"\x05Slot")
        .filter_map(|at| {
            let number = *d.get(at + 5)?;
            if !number.is_ascii_digit() || *d.get(at + 6)? != TEXT {
                return None;
            }
            let start = at + 11;
            let (n, text) = length(d, start)?;
            let end = text.checked_add(n)?;
            let json = STANDARD.decode(d.get(text..end)?).ok()?;
            let whole = json.starts_with(b"{") && !json.contains(&b'\n') && serde_json::from_slice::<serde::de::IgnoredAny>(&json).is_ok();
            whole.then_some(Slot { number, at: start..end, json })
        })
        .collect()
}

/// The slots changed together, one to a line.
fn put(file: &[u8], text: &[u8]) -> Vec<u8> {
    let (mut out, mut from) = (Vec::with_capacity(file.len() + 64), 0);
    for (slot, json) in slots(file).iter().zip(text.split(|&b| b == b'\n')) {
        out.extend(&file[from..slot.at.start]);
        from = slot.at.end;
        if slot.json == json {
            out.extend(&file[slot.at.clone()]);
            continue;
        }
        let text = STANDARD.encode(json);
        let mut n = text.len();
        while n > 127 {
            out.push(n as u8 | 128);
            n >>= 7;
        }
        out.push(n as u8);
        out.extend(text.as_bytes());
    }
    out.extend(&file[from..]);
    out
}

/// "Lv1-01_CarrotCarnage" gives "1-01 Carrot Carnage".
fn level(id: &str) -> String {
    let mut out = String::new();
    for c in id.strip_prefix("Lv").unwrap_or(id).chars() {
        if c.is_uppercase() && !out.ends_with(' ') && !out.is_empty() {
            out.push(' ');
        }
        out.push(if c == '_' { ' ' } else { c });
    }
    out.replace("- ", " ")
}

/// The value of `key` as it is written, up to the next comma or bracket.
fn value(d: &[u8], within: &Range<usize>, key: &str) -> Option<Range<usize>> {
    let key = format!("\"{key}\":");
    let start = within.start + memchr::memmem::find(&d[within.clone()], key.as_bytes())? + key.len();
    let end = start + d[start..within.end].iter().position(|b| b",}]".contains(b))?;
    Some(start..end)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"\0\x01\0\0\0") && memchr::memmem::find(d, DAY_ONE).is_some() && !slots(d).is_empty()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Kaze and the Wild Masks save").into());
    }
    let slots = slots(d);
    let text = slots.iter().map(|s| &s.json[..]).collect::<Vec<_>>().join(&b'\n');
    let mut t = TextValues::new(&text);
    let mut from = 0;
    for slot in &slots {
        let end = from + slot.json.len();
        let name = format!("Slot {}", slot.number - b'0');
        let head = "\"levelId\":\"";
        let starts: Vec<usize> = memchr::memmem::find_iter(&text[from..end], head).map(|at| from + at + head.len()).collect();
        let mut levels: Vec<(String, Range<usize>)> = vec![];
        for (i, &start) in starts.iter().enumerate() {
            let last = starts.get(i + 1).copied().unwrap_or(end);
            let Some(n) = text[start..last].iter().position(|&b| b == b'"') else { continue };
            levels.push((level(&String::from_utf8_lossy(&text[start..start + n])), start + n..last));
        }
        levels.sort_by(|a, b| a.0.cmp(&b.0));
        levels.dedup_by(|a, b| a.0 == b.0);
        for (level, at) in &levels {
            for (key, shown) in TICKS {
                t.flag(&["Levels", &name, level, shown], value(&text, at, key));
            }
            if let Some(n) = value(&text, at, "crystals").and_then(|r| std::str::from_utf8(&text[r]).ok()?.parse::<i64>().ok()) {
                t.show(&["Levels", &name, level, tx("Crystals")], n);
            }
        }
        from = end + 1;
    }
    t.inside(d, put);
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(out: &mut Vec<u8>, id: u8, s: &str) {
        out.extend([TEXT, id, 0, 0, 0]);
        let mut n = s.len();
        while n > 127 {
            out.push(n as u8 | 128);
            n >>= 7;
        }
        out.push(n as u8);
        out.extend(s.as_bytes());
    }

    fn sample() -> Vec<u8> {
        let one = |id: &str, k: bool| {
            format!(
                r#"{{"levelId":"{id}","saveData":{{"isCompleted":true,"performance":{{"bonus1Collected":true,"bonus2Collected":false,"hasLetterK":{k},"hasLetterA":true,"hasLetterZ":true,"hasLetterE":true,"crystals":105}}}}}}"#
            )
        };
        let json = |k| format!(r#"{{"totalPlayTime":21153.39,"_serializedLevelData":[{},{}]}}"#, one("Lv1-01_CarrotCarnage", k), one("Lv1-05-TubaraoIntro", true));
        let mut d = b"\0\x01\0\0\0\xff\xff\xff\xff\x01\0\0\0\0\0\0\0".to_vec();
        text(&mut d, 10, "SaveRevisionFromDayOne");
        text(&mut d, 11, "1");
        text(&mut d, 12, "Slot0");
        text(&mut d, 13, &STANDARD.encode(json(false)));
        text(&mut d, 14, "Slot2");
        text(&mut d, 15, &STANDARD.encode(json(true)));
        d.push(11);
        d
    }

    #[test]
    fn levels_open_and_change() {
        let raw = sample();
        let mut doc = parse(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Levels"]["Slot 0"]["1-01 Carrot Carnage"]["K"], json!(false));
        assert_eq!(doc.view["Levels"]["Slot 2"]["1-05 Tubarao Intro"]["Crystals"], json!(105));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Levels/Slot 0/1-01 Carrot Carnage/K", json!(true)).unwrap();
        doc.set("/Levels/Slot 2/1-05 Tubarao Intro/Bonus 2", json!(true)).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Levels"]["Slot 0"]["1-01 Carrot Carnage"]["K"], json!(true));
        assert_eq!(again.view["Levels"]["Slot 0"]["1-05 Tubarao Intro"]["Bonus 2"], json!(false));
        assert_eq!(again.view["Levels"]["Slot 2"]["1-05 Tubarao Intro"]["Bonus 2"], json!(true));
    }

    #[test]
    fn broken_files_are_refused() {
        let raw = sample();
        for n in [0, 20, 60, 120] {
            assert!(parse(&raw[..n]).is_err());
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("savefile.kaz", &STANDARD.encode(sample()).into_bytes(), 20);
    }
}
