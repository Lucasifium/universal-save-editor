//! The Rogue Prince of Persia `run.sav`: one text as .NET's BinaryWriter puts it (its length
//! first), then zeros up to a fixed file size. The text is a run of parts, each a line with its
//! class, a line of `=`, JSON and another line of `=`. It is opened as one JSON object with a
//! member per part, named after the part's class.

use super::framed::{seven_bit, write_seven_bit};
use serde::de::IgnoredAny;
use serde_json::Deserializer;
use std::ops::Range;

const FIRST: &[u8] = b"GameplaySaveManager+";
const LINE: &str = "=================\r\n";

/// Each part's name and where its JSON is in the text.
fn parts(text: &str) -> Option<Vec<(&str, Range<usize>)>> {
    let (mut out, mut at) = (vec![], 0);
    while at < text.len() {
        let head = text[at..].find(LINE)?;
        let name = text[at..at + head].trim_end().split_once(',')?.0.rsplit('+').next()?;
        let from = at + head + LINE.len();
        // The line of `=` is looked for at the start of a line, where a text in the JSON can't be.
        let to = from + text[from..].find("\r\n=================\r\n")?;
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric()) || out.iter().any(|(n, _)| *n == name) {
            return None;
        }
        out.push((name, from..to));
        at = to + 2 + LINE.len();
    }
    (!out.is_empty()).then_some(out)
}

fn text(d: &[u8]) -> Option<&str> {
    let (n, head) = seven_bit(d)?;
    let end = head.checked_add(n)?;
    let text = d.get(head..end)?;
    (text.starts_with(FIRST) && d[end..].iter().all(|b| *b == 0)).then(|| std::str::from_utf8(text).ok()).flatten()
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    if !d.get(..FIRST.len() + 4)?.windows(FIRST.len()).any(|w| w == FIRST) {
        return None;
    }
    let text = text(d)?;
    let all: Vec<String> = parts(text)?.into_iter().map(|(name, at)| format!("\"{name}\": {}", &text[at])).collect();
    Some(format!("{{\n{}\n}}", all.join(",\n")).into_bytes())
}

/// The next JSON value of `s` as its text, and what follows it.
fn value(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start();
    let mut read = Deserializer::from_str(s).into_iter::<IgnoredAny>();
    read.next()?.ok()?;
    Some(s.split_at(read.byte_offset()))
}

/// The members of a JSON object, each as the text it has.
fn members(s: &str) -> Option<Vec<(String, &str)>> {
    let mut rest = s.trim_start().strip_prefix('{')?;
    let mut out = vec![];
    loop {
        rest = rest.trim_start().trim_start_matches(',').trim_start();
        if rest.starts_with('}') {
            return Some(out);
        }
        let (key, after) = value(rest)?;
        let (v, after) = value(after.trim_start().strip_prefix(':')?)?;
        out.push((serde_json::from_str(key).ok()?, v));
        rest = after;
    }
}

pub fn pack(old: &[u8], json: &[u8]) -> Result<Vec<u8>, String> {
    let was = text(old).ok_or(problem!(Damaged, "the save can't be read"))?;
    let json = std::str::from_utf8(json).map_err(|_| problem!(Encoding, "this save isn't UTF-8 text"))?;
    let (parts, new) = (parts(was).ok_or(problem!(Damaged, "the save can't be read"))?, members(json).ok_or(problem!(Json, "the save isn't valid JSON"))?);
    if parts.len() != new.len() {
        return Err(problem!(CantAdd, "parts of the save can't be added or removed").into());
    }
    let (mut text, mut from) = (String::new(), 0);
    for (name, at) in parts {
        text += &was[from..at.start];
        text += new.iter().find(|m| m.0 == name).ok_or(problem!(Missing, "a part of the save is missing"))?.1;
        from = at.end;
    }
    text += &was[from..];
    let mut out = Vec::with_capacity(old.len());
    write_seven_bit(text.len(), &mut out);
    out.extend_from_slice(text.as_bytes());
    if out.len() > old.len() {
        return Err(problem!(WontFit, "The save no longer fits in its file").into());
    }
    out.resize(old.len(), 0);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up save in a file of 4 KB.
    fn save() -> Vec<u8> {
        let part = |name: &str, json: &str| format!("{name}, Assembly-CSharp, Version=0.0.0.0\r\n{LINE}{json}\r\n{LINE}");
        let text = [
            part("GameplaySaveManager+GameplaySaveMetaDataSection", "{\r\n  \"saveVersion\": 14\r\n}"),
            part("MetaProgressionManagerSaver+MetaProgressionManagerSaveSection", "{\r\n  \"persistentSpiritShards\": 40,\r\n  \"skillPoints\": 2,\r\n  \"corruptedBlood\": 7\r\n}"),
            part("PlayerSaver+PlayerSaveData", "{\r\n  \"currentGold\": 120,\r\n  \"playerStats\": {\r\n    \"Health\": 100.0\r\n  }\r\n}"),
        ]
        .concat();
        let mut d = vec![];
        write_seven_bit(text.len(), &mut d);
        d.extend(text.as_bytes());
        d.resize(4096, 0);
        d
    }

    #[test]
    fn a_longer_text_moves_its_length_and_keeps_the_file_size() {
        let d = save();
        let doc = crate::formats::decode(&d);
        assert_eq!(doc.content.kind(), "JSON");
        assert_eq!(crate::formats::encode(&doc.layers, &doc.content).unwrap(), d);
        let json = String::from_utf8(open(&d).unwrap()).unwrap();
        let out = pack(&d, json.replace("120", "99999").as_bytes()).unwrap();
        assert_eq!((out.len(), out[0]), (d.len(), d[0] + 2));
        assert!(String::from_utf8(open(&out).unwrap()).unwrap().contains("\"currentGold\": 99999,"));
        assert!(pack(&d, json.replace("120", &"1".repeat(5000)).as_bytes()).is_err());
        assert!(pack(&d, b"{}").is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("run.sav", &save(), 200);
    }
}
