//! James Cameron's Avatar: The Game saves: a short header, then the save as XML text. The points
//! earned and the points for the conquest game are edited as text in place.

use super::super::fields::{Builder, Checksum};
use super::ODD;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

const KIND: &str = "Avatar: The Game save";
const HEAD: [u8; 12] = [1, 0, 0, 0, 0xC6, 0x41, 0xEB, 0xCE, 0, 0, 0, 0];
const XML: &[u8] = b"<Savegame>";

/// The element, its attribute, the path shown, and the highest in public saves.
const POINTS: [(&str, &str, &[&str], i64); 5] = [
    ("<BaseInfo ", " TotalEP=\"", &["Player", "Points earned"], 430_250),
    ("<Player0 ", " EPs=\"", &["Conquest", "1", "Points"], 89_102),
    ("<Player0 ", " newEPs=\"", &["Conquest", "1", "New points"], 86_050),
    ("<Player1 ", " EPs=\"", &["Conquest", "2", "Points"], 89_102),
    ("<Player1 ", " newEPs=\"", &["Conquest", "2", "New points"], 86_050),
];

fn find(d: &[u8], what: &[u8]) -> Option<usize> {
    memchr::memmem::find(d, what)
}

/// Where the digits of an attribute are.
fn digits(d: &[u8], element: &str, attribute: &str) -> Option<Range<usize>> {
    let from = find(d, element.as_bytes())?;
    let tag = &d[from..from + d[from..].iter().position(|b| *b == b'>')?];
    let start = from + find(tag, attribute.as_bytes())? + attribute.len();
    let n = d[start..].iter().position(|b| !b.is_ascii_digit())?;
    (n > 0 && d[start + n] == b'"').then_some(start..start + n)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&HEAD) && find(&d[..d.len().min(1_024)], XML).is_some() && digits(d, POINTS[0].0, POINTS[0].1).is_some()
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, now) in changes {
        let (element, attribute, ..) = POINTS.get(tag.parse::<usize>().map_err(|_| ODD)?).ok_or(ODD)?;
        let at = digits(d, element, attribute).ok_or(ODD)?;
        d.splice(at, now.bytes());
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    for (i, (element, attribute, path, most)) in POINTS.iter().enumerate() {
        let now = digits(d, element, attribute).and_then(|at| std::str::from_utf8(&d[at]).ok()?.parse::<i64>().ok());
        if let Some(now) = now.filter(|n| *n <= i64::from(i32::MAX)) {
            b.count(path, now, 0, now.max(*most), i.to_string());
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(post)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let xml = "<Savegame>\n<Metagame PlayerFaction=\"2\">\n<Player0 EPs=\"0\" newEPs=\"86050\" newPspEPs=\"0\" />\n<Player1 EPs=\"89102\" newEPs=\"0\" />\n</Metagame>\n<BaseInfo side=\"2\" TotalEP=\"430250\" />\n</Savegame>\n";
        [&HEAD[..], &[7; 40], xml.as_bytes()].concat()
    }

    #[test]
    fn points_are_written_into_the_text() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Conquest"]["1"], serde_json::json!({"Points": 0, "New points": 86_050}));
        doc.set("/Conquest/1/Points", 89_102.into()).unwrap();
        doc.set("/Player/Points earned", 5.into()).unwrap();
        assert!(doc.set("/Player/Points earned", 430_251.into()).is_err());
        let out = String::from_utf8_lossy(&doc.to_bytes().unwrap()).into_owned();
        assert!(out.contains("<Player0 EPs=\"89102\" newEPs=\"86050\"") && out.contains("TotalEP=\"5\" />"));
        assert!(!looks(&HEAD));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.sav", &sample(), 30);
    }
}
