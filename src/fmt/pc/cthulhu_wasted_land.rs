//! Call of Cthulhu: The Wasted Land saves (`lastTurn.data`, `levelStart.data`): the health of
//! the investigators.

use super::super::bytes::{i16_at, le32};
use super::super::fields::{unique, Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Call of Cthulhu: The Wasted Land save";
const HEAD: &[u8] = b"\x04\x02\x01\x00\x06\x00\x00\x00LEVEL\x00";
/// Three fixed numbers in the record of every character, some way behind the name, and then the
/// ten skills. Monsters have none.
const MARK: &[u8] = b"\xCD\xCC\x8C\x3F\xFC\xA9\x42\x42\x00\x00\x80\x3F\x01\x0C";
const MARK_AT: usize = 0x12;
const SKILLS: usize = 10;
const HEALTH: usize = 0x7F;

/// The names of the investigators and where each record goes on behind the name.
fn people(d: &[u8]) -> Vec<(String, usize)> {
    memchr::memmem::find_iter(d, MARK)
        .filter_map(|at| {
            let end = at.checked_sub(MARK_AT)?;
            let skills = d.get(at + MARK.len()..at + MARK.len() + SKILLS)?;
            let from = (2..40).find(|n| end >= n + 4 && le32(d, end - n - 4) as usize == *n)?;
            let name = std::str::from_utf8(&d[end - from..end]).ok()?.strip_suffix('\0')?;
            let (now, most) = (i16_at(d, end + HEALTH)?, i16_at(d, end + HEALTH + 2)?);
            let person = skills.iter().any(|s| *s != 0) && !name.chars().any(char::is_control);
            (person && now >= 0 && now <= most && (1..=999).contains(&most)).then(|| (name.to_string(), end))
        })
        .collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD) && !people(d).is_empty()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let mut seen = Vec::new();
    for (name, end) in people(d) {
        let name = unique(&mut seen, &name);
        let most = i64::from(i16_at(d, end + HEALTH + 2).unwrap_or(1));
        b.ranged(&["Investigators", &name, tx("Health")], end + HEALTH, Kind::I16, 0, most);
        b.info(&["Investigators", &name, tx("Highest health")], most);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = HEAD.to_vec();
        for (name, skill, health) in [("Sid Brown", 40u8, 30i16), ("Carl Green", 35, 45), ("Ghoul", 0, 20)] {
            d.extend((name.len() as u32 + 1).to_le_bytes());
            d.extend(name.bytes());
            d.push(0);
            let end = d.len();
            d.resize(end + MARK_AT, 0);
            d.extend(MARK);
            d.extend([skill; SKILLS]);
            d.resize(end + HEALTH, 0);
            d.extend(health.to_le_bytes());
            d.extend(50i16.to_le_bytes());
            d.extend([0; 20]);
        }
        d
    }

    #[test]
    fn health_of_investigators() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Investigators"].as_object().unwrap().len(), 2);
        doc.set("/Investigators/Carl Green/Health", 50.into()).unwrap();
        assert!(doc.set("/Investigators/Carl Green/Health", 51.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view["Investigators"]["Carl Green"]["Health"], 50);
        assert!(!looks(&vec![0; d.len()]));
        for n in 0..d.len() {
            looks(&d[..n]);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("lastTurn.data", &sample(), 30);
    }
}
