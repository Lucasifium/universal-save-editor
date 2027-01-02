//! Diner Dash (`lunchprefs.txt`): one Macromedia Director list as text. Every profile has five
//! restaurants of ten shifts, each `[#unlocked: 1, #starred: 0]`.

use super::fields::{unique, Builder, Checksum};
use crate::tree::TreeDoc;
use memchr::memmem::find;
use std::sync::Arc;

pub const KIND: &str = "Diner Dash profiles";
const START: &[u8] = b"[#options: [#fullscreen: ";
const PLACES: [(&str, &str); 5] = [("#diner: [", "Diner"), ("#family: [", "Family"), ("#finedining: [", "Fine Dining"), ("#chezflos: [", "Chez Flo"), ("#goddess: [", "Goddess")];
const MARKS: [(&str, &[u8]); 2] = [("Unlocked", b"#unlocked: "), ("Starred", b"#starred: ")];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(START) && find(d, b"#profiles: [\"").is_some() && find(d, b"#goddess: [").is_some()
}

/// Every shift: its name and where the digits of its two marks are.
fn shifts(d: &[u8]) -> Option<Vec<(String, [usize; 2])>> {
    let mut at = find(d, b"#profiles: [")? + 12;
    let end = at + find(&d[at..], b"#unlockedBGs")?;
    let (mut names, mut out) = (vec![], vec![]);
    while let Some(stages) = find(&d[at..end], b": [#stages: [") {
        let name = d[at..at + stages].strip_suffix(b"\"").and_then(|x| x.rsplit(|&b| b == b'"').next())?;
        if name.len() > 64 || names.len() == 64 {
            return None;
        }
        let name = unique(&mut names, &String::from_utf8_lossy(name));
        at += stages;
        for (mark, place) in PLACES {
            at += find(&d[at..end], mark.as_bytes())? + mark.len();
            let mut n = 0;
            while d[at..end].starts_with(b"[") {
                let close = at + find(&d[at..end], b"]")?;
                let mut digits = [0; 2];
                for ((_, mark), digit) in MARKS.iter().zip(&mut digits) {
                    *digit = at + find(&d[at..close], mark)? + mark.len();
                    if !matches!(d[*digit], b'0' | b'1') || !matches!(d[*digit + 1], b',' | b']') {
                        return None;
                    }
                }
                n += 1;
                if n > 10 {
                    return None;
                }
                out.push((format!("{name}: {place} {n}"), digits));
                at = close + 1;
                if d[at..end].starts_with(b", ") {
                    at += 2;
                }
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

fn write(d: &mut Vec<u8>, changed: &[(Arc<str>, String)]) -> Result<(), String> {
    for (at, on) in changed {
        let at: usize = at.parse().map_err(|_| problem!(Lost, "unknown shift"))?;
        d[at] = if on == "true" { b'1' } else { b'0' };
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let shifts = shifts(d).ok_or(problem!(Damaged, "the profiles can't be read"))?;
    let mut b = Builder::new(d);
    for (name, digits) in &shifts {
        for ((label, _), &at) in MARKS.iter().zip(digits) {
            b.choose_at(&["Shifts", name, label], d[at] == b'1', at.to_string());
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(write)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shifts_open_and_close() {
        let stage = "[[#unlocked: 1, #starred: 1], [#unlocked: 0, #starred: 0]]";
        let profile = |n: &str| format!("\"{n}\": [#stages: [#diner: {stage}, #family: {stage}, #finedining: {stage}, #chezflos: {stage}, #goddess: {stage}], #savedGame: [#stage: 1, #level: 1], #name: \"{n}\", #seenItems: []]");
        let d = format!("[#options: [#fullscreen: 1, #music: 1, #sfx: 1], #profiles: [{}, {}], #unlockedBGs: [:], #hiscores: [], #currentProfile: \"Player\"]", profile("Player"), profile("Two")).into_bytes();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Shifts"].as_object().unwrap().len(), 20);
        assert_eq!(doc.view["Shifts"]["Player: Goddess 2"], json!({"Unlocked": false, "Starred": false}));
        doc.set("/Shifts/Two: Chez Flo 2/Unlocked", json!(true)).unwrap();
        doc.set("/Shifts/Player: Diner 1/Starred", json!(false)).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Shifts"]["Two: Chez Flo 2"], json!({"Unlocked": true, "Starred": false}));
        assert_eq!(again.view["Shifts"]["Player: Diner 1"], json!({"Unlocked": true, "Starred": false}));
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
        crate::edit_fuzz::edits_hold("lunchprefs.txt", &d, 20);
    }
}
