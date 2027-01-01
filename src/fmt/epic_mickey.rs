//! Disney Epic Mickey (Wii): `save0.dat` to `save2.dat`, 65,536 bytes, big-endian, no checksum.
//! The file is a row of chunks. Mickey's own, `MICK`, has its length at 8 and its values from 0x10:
//! for each the length of the entry, where the next one starts, the name (closed by a zero and
//! filled up to four bytes) and the value. The file's head keeps the e-tickets once more.

use super::bytes::{be16_or_0, be32};
use super::fields::{read, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Disney Epic Mickey save";
const LEN: usize = 65_536;
const HEAD_TICKETS: usize = 0x14C;

/// Where each of Mickey's values is, by name.
fn values(d: &[u8]) -> Option<Vec<(&str, usize)>> {
    if d.len() != LEN || !d.starts_with(b"GAME\0\0\0\x10") {
        return None;
    }
    let chunk = (0x320..LEN - 0x10).step_by(4).find(|&at| &d[at..at + 4] == b"MICK" && be32(d, at + 8) == be32(d, at + 12))?;
    let (mut at, end) = (chunk + 0x10, chunk + 0x10 + be32(d, chunk + 8) as usize);
    let mut out = vec![];
    while at < end {
        let entry = d.get(at..at + usize::from(be16_or_0(d, at)))?;
        let name = entry.get(4..)?.split(|&b| b == 0).next()?;
        let value = 4 + (name.len() + 4) / 4 * 4;
        if value + 4 > entry.len() {
            return None;
        }
        out.push((std::str::from_utf8(name).ok()?, at + value));
        at += entry.len();
    }
    (at == end && out.iter().any(|(n, _)| *n == "TICKETS")).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    values(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let values = values(d).ok_or(problem!(OtherFile, "not an Epic Mickey save"))?;
    let find = |name: &str| values.iter().find(|(n, _)| *n == name).map(|v| v.1);
    let mut b = Builder::new(d);
    b.big_endian = true;
    // What Mickey has, the most he can hold and, for a sketch, the value that says he can draw it.
    for (label, now, most, learned) in [
        ("E-tickets", "TICKETS", "MAXTICKETS", None),
        ("Health", "HEALTH", "MAXHEALTH", None),
        ("Paint", "PAINTAMMO", "PAINTMAX", None),
        ("Thinner", "THINERAMMO", "THINNERMAX", None),
        ("Anvil sketches", "SKETCH_ANVIL", "SKETCH_ANVIL_1", Some("SKETCH_ANVIL:1")),
        ("TV sketches", "SKETCH_TV", "SKETCH_TV_0", Some("SKETCH_TV:1")),
        ("Watch sketches", "SKETCH_WATCH", "SKETCH_WATCH_2", Some("SKETCH_WATCH:1")),
    ] {
        let (Some(at), Some(top)) = (find(now), find(most)) else { continue };
        let kind = if label == "Paint" || label == "Thinner" { Kind::F32 } else { Kind::I32 };
        let top = if learned.is_some() || kind == Kind::F32 { f32::from_be_bytes(d[top..top + 4].try_into().unwrap()) as i64 } else { i64::from(be32(d, top) as i32) };
        let low = i64::from(label == "Health");
        let Some(v) = read(d, at, kind, true) else { continue };
        let fits = v.as_f64().is_some_and(|v| (low as f64..=top as f64).contains(&v)) && top <= 9_999;
        if fits && learned.is_none_or(|l| find(l).is_some()) {
            b.ranged(&["Mickey", label], at, kind, low, top);
            if label == "E-tickets" && be32(d, HEAD_TICKETS) == be32(d, at) {
                b.mirror(&["Mickey", label], HEAD_TICKETS);
            }
        } else {
            b.info(&["Mickey", label], v);
        }
        b.info(&["Can hold", label], top);
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; LEN];
        d[..8].copy_from_slice(b"GAME\0\0\0\x10");
        d[HEAD_TICKETS..][..4].copy_from_slice(&321u32.to_be_bytes());
        let mut body = vec![];
        for (name, v) in [
            ("MAXHEALTH", 7u32.to_be_bytes()),
            ("HEALTH", 3u32.to_be_bytes()),
            ("SKETCH_TV:1", 1u32.to_be_bytes()),
            ("SKETCH_TV_0", 10f32.to_be_bytes()),
            ("SKETCH_ANVIL:0", 0u32.to_be_bytes()),
            ("SKETCH_ANVIL_1", 5f32.to_be_bytes()),
            ("MAXTICKETS", 1000u32.to_be_bytes()),
            ("TICKETS", 321u32.to_be_bytes()),
            ("SKETCH_ANVIL", 0u32.to_be_bytes()),
            ("SKETCH_TV", 2u32.to_be_bytes()),
            ("PAINTAMMO", 12.5f32.to_be_bytes()),
            ("PAINTMAX", 30f32.to_be_bytes()),
        ] {
            let mut text = name.as_bytes().to_vec();
            text.resize((name.len() + 4) / 4 * 4, 0);
            let len = 8 + text.len();
            body.extend((len as u16).to_be_bytes());
            body.extend(((body.len() + len - 2) as u16).to_be_bytes());
            body.extend(text);
            body.extend(v);
        }
        let chunk = [&b"MICK\0\0\0\x03"[..], &(body.len() as u32).to_be_bytes(), &(body.len() as u32).to_be_bytes(), &body].concat();
        d[0x4430..][..chunk.len()].copy_from_slice(&chunk);
        d
    }

    #[test]
    fn values_stop_at_what_mickey_can_hold() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (KIND, d));
        assert_eq!((&doc.view["Mickey"]["Paint"], &doc.view["Can hold"]["TV sketches"]), (&json!(12.5), &json!(10)));
        assert!(doc.set("/Mickey/E-tickets", json!(1001)).is_err());
        assert!(doc.set("/Mickey/Health", json!(0)).is_err());
        assert!(!doc.editable.contains_key("/Mickey/Anvil sketches"));
        doc.set("/Mickey/E-tickets", json!(1000)).unwrap();
        doc.set("/Mickey/TV sketches", json!(10)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(be32(&out, HEAD_TICKETS), 1000);
        assert_eq!(parse(&out).unwrap().view["Mickey"]["E-tickets"], json!(1000));
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for at in 0x4430..0x4600 {
            for v in [0, 0x7F, 0xFF] {
                let mut d = d.clone();
                d[at] = v;
                let _ = parse(&d);
            }
        }
        // A chunk that runs past the end of the file.
        let mut d = sample();
        let chunk = d[0x4430..0x4600].to_vec();
        d[0x4430..0x4600].fill(0);
        d[LEN - 0x100..].copy_from_slice(&chunk[..0x100]);
        assert!(parse(&d).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save0.dat", &sample(), 20);
    }
}
