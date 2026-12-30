//! Thea: The Awakening's `profile`: the experience of every god, then the tutorials that were
//! shown and the numbers of finished events. It is a Protocol Buffers message.

use super::super::fields::{Builder, Checksum};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

const KIND: &str = "Thea: The Awakening profile";
const TAG: &str = "TAG_BOG_";
/// The highest in public saves.
const MOST: i64 = 3476;

pub fn looks(d: &[u8]) -> bool {
    d.first() == Some(&0x0A) && d.get(2) == Some(&0x0A) && d.get(4..12) == Some(TAG.as_bytes())
}

/// Every god's name, experience and the bytes that hold it.
fn gods(d: &[u8]) -> Option<Vec<(&str, u64, Range<usize>)>> {
    let mut w = Walk::new(d);
    let mut out = vec![];
    while w.at < d.len() {
        let field = w.varint()?;
        if field & 7 == 0 {
            w.varint()?;
            continue;
        }
        let len = usize::try_from(w.varint()?).ok()?;
        let end = w.at.checked_add(len).filter(|end| *end <= d.len())?;
        match field {
            0x0A => {
                let start = w.at;
                (w.varint()? == 0x0A).then_some(())?;
                let name = w.net_text()?.strip_prefix(TAG)?;
                // A god without experience has no number at all.
                let xp = if w.at < end && w.varint()? == 0x10 { w.varint()? } else { 0 };
                (w.at == end).then_some(())?;
                out.push((name, xp, start..end));
            }
            _ if field & 7 == 2 => w.at = end,
            _ => return None,
        }
    }
    (!out.is_empty()).then_some(out)
}

fn varint(mut n: u64) -> Vec<u8> {
    let mut out = vec![];
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
    out
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (god, now) in changes {
        let (name, _, at) = gods(d).ok_or(ODD)?.into_iter().find(|(name, ..)| **name == **god).ok_or(ODD)?;
        let name = format!("{TAG}{name}");
        let mut entry = vec![0x0A, name.len() as u8];
        entry.extend(name.as_bytes());
        entry.push(0x10);
        entry.extend(varint(now.parse().map_err(|_| "Not a whole number")?));
        d.splice(at.start - 1..at.end, [vec![entry.len() as u8], entry].concat());
    }
    Ok(())
}

/// "ZORYA" gives "Zorya".
fn name(tag: &str) -> String {
    tag.chars().take(1).chain(tag.chars().skip(1).flat_map(char::to_lowercase)).collect()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    for (tag, xp, _) in gods(d).ok_or(ODD)? {
        let xp = i64::try_from(xp).map_err(|_| ODD)?;
        b.count(&["Gods", &name(tag), tx("Experience")], xp, 0, MOST.max(xp), tag.into());
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(post)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = b"\x0a\x12\x0a\x0dTAG_BOG_ZORYA\x10\x91\x15\x0a\x0f\x0a\x0dTAG_BOG_HOROS\x12\x07Gather1\x18\x8e\xe1\xbe\x1d\x12\x07Gather2";

    #[test]
    fn experience_grows_and_shrinks_the_entry() {
        assert!(looks(SAMPLE));
        let mut doc = parse(SAMPLE).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAMPLE);
        assert_eq!(doc.view["Gods"]["Zorya"]["Experience"], 2_705);
        doc.set("/Gods/Zorya/Experience", 5.into()).unwrap();
        doc.set("/Gods/Horos/Experience", 3_476.into()).unwrap();
        assert!(doc.set("/Gods/Horos/Experience", 3_477.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out, b"\x0a\x11\x0a\x0dTAG_BOG_ZORYA\x10\x05\x0a\x12\x0a\x0dTAG_BOG_HOROS\x10\x94\x1b\x12\x07Gather1\x18\x8e\xe1\xbe\x1d\x12\x07Gather2");
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("profile", SAMPLE, 30);
    }
}
