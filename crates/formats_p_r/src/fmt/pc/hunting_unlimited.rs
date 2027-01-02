//! Hunting Unlimited 2011's `.sdb` file: named values as UTF-16 text. The points come first, then
//! the best trophy of every animal.

use super::super::fields::{Builder, Checksum};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

const KIND: &str = "Hunting Unlimited 2011 save";

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// The digits of the points.
fn points(d: &[u8]) -> Option<Range<usize>> {
    let mut w = Walk::new(d);
    w.take(4)?;
    (w.u32()? == 6 && w.take(12)? == wide("Points") && w.u8()? == 1 && w.u32()? == 1).then_some(())?;
    (w.u32()? == 5 && w.take(10)? == wide("Value")).then_some(())?;
    let n = w.u32()?;
    (1..=9).contains(&n).then_some(())?;
    let digits = w.take(2 * n as usize)?;
    digits.chunks(2).all(|c| c[0].is_ascii_digit() && c[1] == 0).then_some(w.at - digits.len()..w.at)
}

pub fn looks(d: &[u8]) -> bool {
    points(d).is_some()
}

/// The number keeps its width, with zeros in front, so nothing after it moves.
fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let at = points(d).ok_or(ODD)?;
    for (_, now) in changes {
        let text = wide(&format!("{:0>1$}", now, at.len() / 2));
        if text.len() != at.len() {
            return Err(ODD.into());
        }
        d[at.clone()].copy_from_slice(&text);
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = points(d).ok_or(ODD)?;
    let digits = at.len() as u32 / 2;
    let now = d[at].chunks(2).fold(0, |n, c| n * 10 + i64::from(c[0] - b'0'));
    let mut b = Builder::new(d);
    b.count(&["Hunter", tx("Points")], now, 0, 10i64.pow(digits) - 1, "points".into());
    Ok(b.finish_with(KIND, Checksum::None, Some(post)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        [&b"\x09\0\0\0\x06\0\0\0"[..], &wide("Points"), b"\x01\x01\0\0\0\x05\0\0\0", &wide("Value"), b"\x05\0\0\0", &wide("01250"), b"rest"].concat()
    }

    #[test]
    fn points_keep_their_width() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Hunter"]["Points"], 1_250);
        doc.set("/Hunter/Points", 7.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Hunter"]["Points"], 7);
        doc.set("/Hunter/Points", 99_999.into()).unwrap();
        assert!(doc.set("/Hunter/Points", 100_000.into()).is_err());
        assert_eq!(doc.to_bytes().unwrap().len(), d.len());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.sdb", &sample(), 30);
    }
}
