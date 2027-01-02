//! Outlast saves (`OL_<date>.sav`): the checkpoint, the objectives and notes, and at the very end
//! the camera's batteries.

use super::super::bytes::{f32_at, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Outlast save";
/// The most batteries that can be carried.
const MOST: u32 = 10;

struct Head<'a> {
    checkpoint: &'a str,
    seconds: u32,
}

fn head(d: &[u8]) -> Option<Head<'_>> {
    let mut w = Walk::new(d);
    (w.u32()? == 2).then_some(())?;
    let checkpoint = w.long_text()?.strip_suffix('\0')?;
    let (year, month, day) = (w.u32()?, w.u32()?, w.u32()?);
    w.u32()?;
    let seconds = w.u32()?;
    let plain = !checkpoint.is_empty() && checkpoint.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let dated = (2013..2200).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day);
    let marked = memchr::memmem::find(&d[w.at..d.len().min(w.at + 64)], b"Objective_").is_some();
    let end = d.len().checked_sub(8).filter(|e| *e > w.at + 64)?;
    let camera = le32(d, end) <= MOST && f32_at(d, end + 4).is_some_and(|c| (0.0..=1.0).contains(&c));
    (plain && dated && marked && camera).then_some(Head { checkpoint, seconds })
}

pub fn looks(d: &[u8]) -> bool {
    d.len() < 1 << 20 && head(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let h = head(d).ok_or(ODD)?;
    let end = d.len() - 8;
    let mut b = Builder::new(d);
    b.ranged(&["Camera", tx("Batteries")], end, Kind::U32, 0, MOST.into());
    b.field(&["Camera", tx("Battery charge (%)")], end + 4, Kind::PercentF32);
    b.info(&["Save", tx("Last checkpoint")], h.checkpoint.replace('_', " "));
    b.info(&["Save", tx("Minutes played")], h.seconds / 60);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = Vec::new();
        let words = |d: &mut Vec<u8>, all: &[u32]| all.iter().for_each(|v| d.extend(v.to_le_bytes()));
        words(&mut d, &[2, 11]);
        d.extend(b"Lab_Start1\0");
        words(&mut d, &[2013, 12, 13, 14_500, 4_640, 2, 1, 16]);
        d.extend(b"Objective_Start\0");
        words(&mut d, &[0; 20]);
        words(&mut d, &[2, 0.5f32.to_bits()]);
        d
    }

    #[test]
    fn batteries() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Camera"]["Batteries"], &doc.view["Save"]["Last checkpoint"]), (&2.into(), &"Lab Start1".into()));
        doc.set("/Camera/Batteries", 10.into()).unwrap();
        doc.set("/Camera/Battery charge (%)", 100.into()).unwrap();
        assert!(doc.set("/Camera/Batteries", 11.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[out.len() - 8..], [10, 0, 0, 0, 0, 0, 0x80, 0x3F]);
        assert!(!looks(&vec![0; d.len()]));
        for n in 0..d.len() {
            looks(&d[..n]);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("OL_2013-12-13_4-1-40.sav", &sample(), 30);
    }
}
