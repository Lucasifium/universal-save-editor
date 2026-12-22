//! Soldier of Fortune II saves (`auto_<level>.sof2` and quick saves): chunks as in the other Raven
//! games. The chunk `CVAR` is zlib text and holds what the player carries into the level, one
//! block for each of the game's variables. Only the text of a changed value is rewritten.

use super::fields::{Builder, Checksum, Kind};
use super::raven::check;
use crate::tree::TreeDoc;
use std::io::{Read, Write};
use std::ops::Range;

pub const KIND: &str = "Soldier of Fortune II save";
const MAGIC: [u8; 4] = [0x34, 0x12, 0xcd, 0xab];
/// The text is about 27 KB.
const TEXT_MOST: usize = 1 << 20;

/// The label, the variable, the lowest value and the most.
const VALUES: [(&str, &str, &str, i32, i32); 18] = [
    ("Player", "Health", "mi_health", 1, 100),
    ("Player", "Armor", "mi_armor", 0, 100),
    ("Ammo", ".45 ACP", "am_045acp", 0, 144),
    ("Ammo", "9 mm", "am_9mm", 0, 360),
    ("Ammo", "5.56 mm", "am_556mm", 0, 360),
    ("Ammo", "7.62 mm", "am_762mm", 0, 25),
    ("Ammo", "7.62 mm belt", "am_762mmbelt", 0, 178),
    ("Ammo", "12 gauge", "am_12gauge", 0, 120),
    ("Ammo", "40 mm grenades", "am_40mmgrenade", 0, 20),
    ("Ammo", "40 mm explosive grenades", "am_40mmhegrenade", 0, 6),
    ("Grenades", "M67", "am_m67", 0, 7),
    ("Grenades", "F1", "am_f1", 0, 10),
    ("Grenades", "L2A2", "am_l2a2", 0, 10),
    ("Grenades", "MDN11", "am_mdn11", 0, 10),
    ("Grenades", "M84 flash", "am_m84", 0, 10),
    ("Grenades", "M15 smoke", "am_m15", 0, 5),
    ("Grenades", "AN-M14 incendiary", "am_anm14", 0, 5),
    ("Ammo", "Throwing knives", "am_knife", 0, 6),
];

fn le(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// The chunk with the variables and its text.
fn open(d: &[u8]) -> Option<(Range<usize>, Vec<u8>)> {
    if !d.starts_with(b"MMOC") {
        return None;
    }
    let mut at = 0;
    while at < d.len() {
        let end = (at + 16).checked_add(le(d, at + 8)?)?;
        if d.get(end..end.checked_add(4)?)? != MAGIC {
            return None;
        }
        if d[at..at + 4] == *b"RAVC" {
            let mut text = vec![];
            flate2::read::ZlibDecoder::new(&d[at + 16..end]).take(TEXT_MOST as u64).read_to_end(&mut text).ok()?;
            let whole = text.len() == le(d, at + 4)? && check(&text) as usize == le(d, at + 12)?;
            return whole.then_some((at..end + 4, text));
        }
        at = end + 4;
    }
    None
}

/// Where the value of a variable stands in the text.
fn value(text: &[u8], name: &str) -> Option<Range<usize>> {
    let key = format!("\r\n\tname\t\t{name}\r\n\tvalue\t\t");
    let start = memchr::memmem::find(text, key.as_bytes())? + key.len();
    Some(start..start + memchr::memchr(b'\r', &text[start..])?)
}

fn number(text: &[u8], name: &str) -> i32 {
    value(text, name).and_then(|r| std::str::from_utf8(&text[r]).ok()?.parse().ok()).unwrap_or(-1)
}

/// The values the screen shows, in a row. One the save has not set yet reads as -1.
fn gather(text: &[u8]) -> Vec<u8> {
    VALUES.iter().flat_map(|v| number(text, v.2).to_le_bytes()).collect()
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some_and(|(_, text)| value(&text, "mi_health").is_some())
}

fn squeeze(text: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    z.write_all(text).and_then(|()| z.finish()).unwrap_or_default()
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let rebuilt = || {
        let (at, mut text) = open(outer)?;
        for ((v, a), b) in VALUES.iter().zip(gather(&text).chunks(4)).zip(inner.chunks(4)) {
            if a != b {
                let new = i32::from_le_bytes(b.try_into().ok()?).to_string();
                text.splice(value(&text, v.2)?, new.into_bytes());
            }
        }
        let packed = squeeze(&text);
        let mut chunk = b"RAVC".to_vec();
        for n in [text.len() as u32, packed.len() as u32, check(&text)] {
            chunk.extend(n.to_le_bytes());
        }
        chunk.extend(packed);
        chunk.extend(MAGIC);
        let mut out = outer.to_vec();
        out.splice(at, chunk);
        Some(out)
    };
    // An empty result is reported as a save that could not be written.
    rebuilt().unwrap_or_default()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (_, text) = open(d).ok_or("What the player carries was not found in this Soldier of Fortune II save.")?;
    if number(&text, "mi_health") < 1 {
        return Err("This save was made before the player has anything. Open one from a later level.".into());
    }
    let inner = gather(&text);
    let mut b = Builder::new(&inner);
    b.inside(d, put);
    for (shown, name) in [("Map", "mapname"), ("Difficulty", "g_skill")] {
        if let Some(at) = value(&text, name) {
            b.info(&["Save", shown], String::from_utf8_lossy(&text[at]).into_owned());
        }
    }
    for (i, (group, shown, name, low, most)) in VALUES.iter().enumerate() {
        let now = number(&text, name);
        if now >= *low {
            b.ranged(&[group, shown], 4 * i, Kind::I32, i64::from(*low), i64::from(*most.max(&now)));
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(health: &str) -> Vec<u8> {
        let text: String = [("mapname", "air2"), ("am_045acp", "90"), ("mi_armor", "55"), ("am_f1", "0"), ("mi_health", health), ("am_knife", "\"\"")]
            .map(|(name, v)| format!("cvar\r\n{{\r\n\tname\t\t{name}\r\n\tvalue\t\t{v}\r\n\tflag\t\tmisc\r\n}}\r\n"))
            .concat();
        let mut d = vec![];
        for (tag, text, body) in [(b"MMOC", &b"air2"[..], b"air2".to_vec()), (b"RAVC", text.as_bytes(), squeeze(text.as_bytes())), (b"TSAL", b"\x01", vec![1])] {
            d.extend(tag);
            for n in [text.len() as u32, body.len() as u32, check(text)] {
                d.extend(n.to_le_bytes());
            }
            d.extend(body);
            d.extend(MAGIC);
        }
        d
    }

    #[test]
    fn what_the_player_carries_changes() {
        let d = sample("72");
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Ammo/Throwing knives").is_none());
        assert!(doc.set("/Ammo/.45 ACP", 145.into()).is_err());
        doc.set("/Player/Health", 100.into()).unwrap();
        doc.set("/Grenades/F1", 10.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_eq!(out[out.len() - 21..], d[d.len() - 21..]);
        assert!(parse(&sample("\"\"")).is_err());
        let mut bad = d.clone();
        bad[36] ^= 1;
        assert!(!looks(&bad));
    }
}
