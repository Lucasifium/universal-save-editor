//! Fenimore Fillmore: The Westerner, `Save<number>.v12`: the game's memory, which holds a table of
//! the story's values. Each has a number made from its name, the value and the name in 128 bytes.
//! The names are the game's own, in Spanish.

use super::bytes::i32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "The Westerner save";
/// The name of the money, one of the values.
const SIGN: &[u8] = b"\0Dinero\0";
const STEP: usize = 136;

pub fn looks(d: &[u8]) -> bool {
    d.len() < 4 << 20 && d.get(4..200).is_some_and(|z| z.iter().all(|c| *c == 0)) && table(d).is_some_and(|t| t.len() > 50)
}

fn name(d: &[u8], at: usize) -> Option<&str> {
    let text = d.get(at..at + 128)?;
    let text = &text[..text.iter().position(|c| *c == 0)?];
    (text.len() > 1 && text.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')).then(|| std::str::from_utf8(text).ok())?
}

/// The names in the table, and where each value is.
fn table(d: &[u8]) -> Option<Vec<(&str, usize)>> {
    let mut at = memchr::memmem::find(d, SIGN)? + 1;
    while let Some(before) = at.checked_sub(STEP).filter(|a| *a >= 8 && name(d, *a).is_some()) {
        at = before;
    }
    let mut out = vec![];
    while let Some(n) = name(d, at) {
        out.push((n, at.checked_sub(4)?));
        at += STEP;
    }
    Some(out)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let table = table(d).filter(|_| looks(d)).ok_or(problem!(Missing, "the story was not found in this save"))?;
    let mut b = Builder::new(d);
    for (name, at) in table {
        let now = i64::from(i32_at(d, at).unwrap_or(0));
        // A few hold leftovers that are not a state.
        if name == "Dinero" {
            b.ranged(&["Money"], at, Kind::I32, now.min(0), now.max(9999));
        } else if (-1..100).contains(&now) {
            b.ranged(&["Story", name, "Value"], at, Kind::I32, now.min(0), 99);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; 300];
        d[..4].copy_from_slice(b"\xA9\xDC\x04\x24");
        for i in 0..60 {
            let (name, value) = match i {
                0 => ("sabeannie".into(), 1),
                30 => ("Dinero".into(), 0),
                31 => ("estado".into(), 99_811_396),
                _ => (format!("sabe{i}"), i % 4),
            };
            d.extend([7u32, value].iter().flat_map(|v| v.to_le_bytes()));
            d.extend(name.as_bytes());
            d.resize(300 + (i as usize + 1) * STEP, 0);
        }
        d.extend([0; 40]);
        d
    }

    #[test]
    fn story_changes() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Story"]["sabeannie"]["Value"], 1);
        assert!(doc.view["Story"].get("estado").is_none());
        doc.set("/Money", 50.into()).unwrap();
        doc.set("/Story/sabeannie/Value", 0.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
