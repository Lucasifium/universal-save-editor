//! Dinner With an Owl saves (`save.001`): lines of text with the state of every script and, near
//! the end, the values of the story. Every number stands in its line twice.

use super::super::fields::{Builder, Checksum};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

const KIND: &str = "Dinner With an Owl save";
const HEAD: &[u8] = b"mann\r\nnone\r\n";
/// With the highest in public saves.
const NUMBERS: [(&str, &str, i64); 2] = [("tag", "Day", 18), ("neustart", "Restarts", 6)];
const EVENTS: [(&str, &str); 5] = [
    ("erste_begegnung", "First meeting held"),
    ("gearbeitet", "Worked today"),
    ("waffe_bestellt", "Weapon ordered"),
    ("messer_erhalten", "Knife received"),
    ("eule_tot", "Owl dead"),
];

/// Where the numbers of a value stand: `i;<name>;<number>;no;;<number>`.
fn number(d: &[u8], name: &str) -> Option<(i64, [Range<usize>; 2])> {
    let head = format!("\r\ni;{name};");
    let from = memchr::memmem::find(d, head.as_bytes())? + head.len();
    let line = std::str::from_utf8(&d[from..from + d[from..].iter().position(|b| *b == b'\r')?]).ok()?;
    let (first, last) = line.split_once(";no;;")?;
    let n: i64 = first.parse().ok()?;
    (first == last && (0..100_000).contains(&n) && first == n.to_string())
        .then(|| (n, [from..from + first.len(), from + line.len() - last.len()..from + line.len()]))
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD) && number(d, "tag").is_some() && number(d, "neustart").is_some() && number(d, "eule_tot").is_some()
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (name, now) in changes {
        let now = match now.as_str() {
            "true" => "1",
            "false" => "0",
            n => n,
        };
        let (_, [first, last]) = number(d, name).ok_or(ODD)?;
        d.splice(last, now.bytes());
        d.splice(first, now.bytes());
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    for (name, label, most) in NUMBERS {
        if let Some((n, _)) = number(d, name) {
            b.count(&["Story", label], n, 0, most.max(n), name.into());
        }
    }
    for (name, label) in EVENTS {
        if let Some((n @ 0..=1, _)) = number(d, name) {
            b.choose_at(&["Events", label], n == 1, name.into());
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(post)))
}

/// The labels that only stand in the tables above.
#[allow(dead_code)]
fn labels() -> [&'static str; 7] {
    [tx("Day"), tx("Restarts"), tx("First meeting held"), tx("Worked today"), tx("Weapon ordered"), tx("Knife received"), tx("Owl dead")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"mann\r\nnone\r\n1;1000;1\r\nt;start\r\n2\r\ni;language;0;yes;English;0\r\n".to_vec();
        for (name, n) in [("tag", 9), ("erste_begegnung", 1), ("gearbeitet", 0), ("waffe_bestellt", 0), ("messer_erhalten", 0), ("eule_tot", 0), ("neustart", 2)] {
            d.extend(format!("i;{name};{n};no;;{n}\r\n").bytes());
        }
        d
    }

    #[test]
    fn days_and_events() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Story/Day", 18.into()).unwrap();
        doc.set("/Events/Owl dead", true.into()).unwrap();
        assert!(doc.set("/Story/Day", 100.into()).is_err());
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.contains("\r\ni;tag;18;no;;18\r\n") && out.contains("\r\ni;eule_tot;1;no;;1\r\n"));
        assert_eq!(out.len(), d.len() + 2);
        assert!(!looks(&vec![0; d.len()]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.001", &sample(), 30);
    }
}
