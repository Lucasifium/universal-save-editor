//! Adventure games that keep the story as a plain list of named flags: AGON (behind a picture), The Mystery of the Mummy and The Moment of Silence (records of
//! fixed size, the value as text). The names are the games' own.

use super::super::bytes::f32_at;
use super::super::fields::{unique, Builder, Checksum, Kind};
use super::{Walk, ODD};
use crate::tree::TreeDoc;
use std::sync::Arc;

const AGON: &str = "AGON save";
const CODEX: &str = "AGON: The Mysterious Codex save";
const MUMMY: &str = "The Mystery of the Mummy save";
const SILENCE: &str = "The Moment of Silence save";

/// The first flag of each AGON game. The Mysterious Codex has a list of its own in every episode.
const AGON_FIRST: [(&[u8], &str); 5] = [
    (b"\x0b\0map_church\0", AGON),
    (b"\x0c\0read_smythe\0", CODEX),
    (b"\x05\0kapu\0", CODEX),
    (b"\x0c\0level_began\0", CODEX),
    (b"\x0c\0look_oldman\0", CODEX),
];
/// The most flags a list may have.
const MANY: u32 = 2000;

const SILENCE_START: &[u8] = b"MOS\0The Moment of Silence Savegame\0";
const SILENCE_FIRST: usize = 0x8A4;
const SILENCE_STEP: usize = 240;
const NAME: usize = 64;

fn word(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|c| c.is_ascii_graphic())
}

type Flags<'a> = Vec<(&'a str, usize)>;

fn agon(d: &[u8]) -> Option<(&'static str, Flags<'_>)> {
    d.starts_with(b"SAV1").then_some(())?;
    AGON_FIRST.iter().find_map(|(first, kind)| Some((*kind, agon_list(d, memchr::memmem::find(d, first)?.checked_sub(4)?)?)))
}

fn agon_list(d: &[u8], at: usize) -> Option<Flags<'_>> {
    let mut w = Walk { d, at };
    let count = w.u32().filter(|n| *n <= MANY)?;
    let mut out = vec![];
    for _ in 0..count {
        let n = u16::from_le_bytes(w.take(2)?.try_into().ok()?);
        let name = w.utf8(n.into())?.strip_suffix('\0').filter(|n| word(n))?;
        out.push((name, w.at));
        w.take(4)?;
    }
    Some(out)
}

fn mummy(d: &[u8]) -> Option<Flags<'_>> {
    let mut w = Walk::new(d);
    (w.take(4)? == b"SH02").then_some(())?;
    w.take(8)?;
    // The player and the slot, then the date.
    w.long_text()?;
    w.long_text()?;
    w.take(24)?;
    let count = w.u32().filter(|n| (1..=MANY).contains(n))?;
    let mut out = vec![];
    for _ in 0..count {
        let name = w.long_text().filter(|n| word(n))?;
        out.push((name, w.at));
        w.take(4)?;
    }
    Some(out)
}

/// Text in a field with zeros behind it.
fn field(d: &[u8], at: usize) -> Option<&str> {
    let part = d.get(at..at + NAME)?;
    std::str::from_utf8(&part[..memchr::memchr(0, part)?]).ok()
}

/// The flags that are true or false.
fn silence(d: &[u8]) -> Option<Flags<'_>> {
    d.starts_with(SILENCE_START).then_some(())?;
    let mut out = vec![];
    for at in (SILENCE_FIRST..).step_by(SILENCE_STEP) {
        match (field(d, at)?, field(d, at + NAME)?) {
            (name, "true" | "false") if word(name) => out.push((name, at + NAME)),
            (name, _) if word(name) => {}
            _ => break,
        }
    }
    (!out.is_empty()).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    agon(d).is_some() || mummy(d).is_some() || silence(d).is_some()
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, now) in changes {
        let at: usize = tag.parse().map_err(|_| ODD)?;
        let text = d.get_mut(at..at + 6).ok_or(ODD)?;
        text.copy_from_slice(if now == "true" { b"true\0\0" } else { b"false\0" });
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    let mut seen = vec![];
    if let Some(all) = silence(d) {
        b.info(&["Entries"], all.len());
        for (name, at) in all {
            b.choose_at(&["Story", &unique(&mut seen, name), "Value"], d[at] == b't', at.to_string());
        }
        return Ok(b.finish_with(SILENCE, Checksum::None, Some(post)));
    }
    let (kind, number, all) = match agon(d) {
        Some((kind, all)) => (kind, Kind::I32, all),
        None => (MUMMY, Kind::F32Int, mummy(d).ok_or(ODD)?),
    };
    b.info(&["Entries"], all.len());
    for (name, at) in all {
        let now = match number {
            Kind::I32 => super::super::bytes::i32_at(d, at).map_or(-1.0, |n| n as f32),
            _ => f32_at(d, at).unwrap_or(-1.0),
        };
        let name = unique(&mut seen, name);
        let path = ["Story", name.as_str(), "Value"];
        // Yes or no. A count has no known limit and is shown only, and places and the like have other numbers.
        if now == 0.0 || now == 1.0 {
            b.ranged(&path, at, number, 0, 1);
        } else if now.fract() == 0.0 && (2.0..100.0).contains(&now) {
            b.info(&path, now as i64);
        }
    }
    Ok(b.finish(kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples() -> [(&'static str, Vec<u8>); 4] {
        let agon = |first: &str| {
            let mut a = b"SAV1\x09\0level_03\0picture".to_vec();
            a.extend(3u32.to_le_bytes());
            for (name, v) in [(first, 0i32), ("mb_level", 3), ("barrel", -2)] {
                a.extend((name.len() as u16 + 1).to_le_bytes());
                a.extend([name.as_bytes(), b"\0", &v.to_le_bytes()].concat());
            }
            a.extend([0, 0, 0, 0, 0xFE, 0xFF]);
            a
        };
        let text = |s: &str| [&(s.len() as u32).to_le_bytes()[..], s.as_bytes()].concat();
        let mut m = [&b"SH02\0-C\0\0\0\xc0\x3f"[..], &text("User0"), &text("Slot0"), &[7; 24], &[2, 0, 0, 0]].concat();
        for (name, v) in [("LOADMODE", 0f32), ("SAFE_STATUS", 1.0)] {
            m.extend([&text(name)[..], &v.to_le_bytes()].concat());
        }
        m.extend([0xFF; 20]);
        let mut s = SILENCE_START.to_vec();
        s.resize(SILENCE_FIRST + 4 * SILENCE_STEP, 0);
        for (i, (name, v)) in [("bIstNacht", "false"), ("___input", ""), ("b01ZippoTaken", "true")].into_iter().enumerate() {
            let at = SILENCE_FIRST + i * SILENCE_STEP;
            s[at..at + name.len()].copy_from_slice(name.as_bytes());
            s[at + NAME..at + NAME + v.len()].copy_from_slice(v.as_bytes());
        }
        [(AGON, agon("map_church")), (CODEX, agon("kapu")), (MUMMY, m), (SILENCE, s)]
    }

    #[test]
    fn the_story_changes() {
        let edits = [("map_church", serde_json::json!(1)), ("kapu", 1.into()), ("SAFE_STATUS", 0.into()), ("bIstNacht", true.into())];
        for ((kind, d), (name, to)) in samples().into_iter().zip(edits) {
            assert!(looks(&d), "{kind}");
            let mut doc = parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (kind, d.clone()));
            assert_eq!(doc.view["Story"].as_object().unwrap().len(), 2, "{kind}");
            doc.set(&format!("/Story/{name}/Value"), to).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!((parse(&out).unwrap().view, out.len()), (doc.view, d.len()));
            for n in 0..d.len() {
                looks(&d[..n]);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for (_, d) in samples() {
            crate::edit_fuzz::edits_hold("agon.sav", &d, 20);
        }
    }
}
