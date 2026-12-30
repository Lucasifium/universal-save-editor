//! Mad Riders profiles (`pc.pro`): named values, each with the type of what it holds.

use super::super::fields::{Builder, Checksum, Kind};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

const KIND: &str = "Mad Riders profile";
/// The highest in public saves.
const MOST_XP: i64 = 130_737;
/// What the names of the achievements start with.
const DONE: &str = "Achievement_";

struct Entry<'a> {
    name: &'a str,
    at: Range<usize>,
}

fn entries(d: &[u8]) -> Option<Vec<Entry<'_>>> {
    let mut w = Walk::new(d);
    w.u32()?;
    let n = w.u32()?;
    let mut out = vec![];
    for _ in 0..(n < 1_000).then_some(n)? {
        let name = w.long_text()?;
        let size = match w.u8()? {
            0 => 4,
            3 | 4 | 6 => w.u32()? as usize,
            _ => return None,
        };
        let start = w.at;
        w.take(size)?;
        out.push(Entry { name, at: start..w.at });
    }
    (w.at == d.len()).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.get(8..20) == Some(b"\x07\0\0\0Options\x06")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = entries(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let xp = all.iter().find(|e| e.name == "exp" && e.at.len() == 8).ok_or(ODD)?;
    let at = xp.at.start + 4;
    b.ranged(&["Rider", tx("Experience")], at, Kind::I32, 0, MOST_XP.max(super::super::bytes::le32(d, at).into()));
    let done = all.iter().filter(|e| e.name.starts_with(DONE) && d[e.at.clone()].first().is_some_and(|b| *b != 0)).count();
    b.info(&["Rider", tx("Achievements")], done);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = b"\x7d\0\0\0\x04\0\0\0\x07\0\0\0Options\x06\x02\0\0\0ab\x04\0\0\0Mail\x04\0\0\0\0\x0d\0\0\0Achievement_A\0\x01\0\0\0\x03\0\0\0exp\x06\x08\0\0\0\0\0\0\0\xb1\xfe\x01\0";

    #[test]
    fn experience() {
        assert!(looks(SAMPLE));
        let mut doc = parse(SAMPLE).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAMPLE);
        assert_eq!((&doc.view["Rider"]["Experience"], &doc.view["Rider"]["Achievements"]), (&130_737.into(), &1.into()));
        doc.set("/Rider/Experience", 100_000.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Rider"]["Experience"], 100_000);
        assert!(parse(&SAMPLE[..SAMPLE.len() - 1]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("pc.pro", SAMPLE, 30);
    }
}
