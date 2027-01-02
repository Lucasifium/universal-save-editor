//! Silverfall character files (`<name>.plr`): a tree of named properties. Every number is written the
//! same way: its name, a type (`f32`), some fixed bytes and the value. Points to spend are stored a
//! hundred times over.

use super::fields::{open_to, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Silverfall character";

/// After a number's name, up to its value: the type, flags (four bytes that vary), and an offset.
const TYPE: &[u8] = b"\x01\x01\0\0\0\0\x04\0\0\0f32\0";
const MARKS: &[u8] = &[0xbe, 0xbe, 0xbe, 0xbe, 1, 0xbe, 0xbe, 0xbe, 0xbe, 0];
const LEN: &[u8] = &[9, 0, 0, 0];

/// The label, the name in the file, how many times over it is stored, and the lowest and highest value.
const FIELDS: [(&str, &str, f32, i64, i64); 9] = [
    ("Gold", "Gold", 1.0, 0, open_to(1 << 24)),
    ("Skill points to spend", "SkillPointsToSpend", 100.0, 0, open_to(167_000)),
    ("Attribute points to spend", "AttributesPointsToSpend", 100.0, 0, open_to(167_000)),
    ("Experience", "CurrentXP", 1.0, 0, 0),
    ("Power", "CurrentPower", 1.0, 0, 0),
    ("Strength", "Strength", 1.0, 1, open_to(1 << 24)),
    ("Agility", "Agility", 1.0, 1, open_to(1 << 24)),
    ("Constitution", "constitution", 1.0, 1, open_to(1 << 24)),
    ("Intelligence", "Intellect", 1.0, 1, open_to(1 << 24)),
];

/// Where the number called `name` stands. The character's own numbers come before any item's.
fn find(d: &[u8], name: &str) -> Option<usize> {
    let key = [&(name.len() as u32 + 1).to_le_bytes()[..], name.as_bytes(), b"\0", TYPE].concat();
    let at = memchr::memmem::find(d, &key)? + key.len() + 4;
    let value = at + MARKS.len() + 4 + LEN.len();
    let known = d.get(at..at + MARKS.len()) == Some(MARKS) && d.get(value - LEN.len()..value) == Some(LEN);
    (known && d.len() >= value + 4).then_some(value)
}

fn number(d: &[u8], name: &str) -> Option<f32> {
    let at = find(d, name)?;
    Some(f32::from_le_bytes(d[at..at + 4].try_into().unwrap())).filter(|v| v.is_finite())
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&[0xaa, 0xaa, 0xff, 0xff]) && number(d, "NeededXP").is_some() && number(d, "SkillPointsToSpend").is_some()
}

/// The numbers the screen shows, whole and in a row.
fn gather(d: &[u8]) -> Vec<u8> {
    FIELDS.iter().flat_map(|f| ((number(d, f.1).unwrap_or(0.0) / f.2).round() as i32).to_le_bytes()).collect()
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let (old, mut out) = (gather(outer), outer.to_vec());
    for ((field, a), b) in FIELDS.iter().zip(old.chunks(4)).zip(inner.chunks(4)) {
        if let Some(at) = find(outer, field.1).filter(|_| a != b) {
            let new = i32::from_le_bytes(b.try_into().unwrap()) as f32 * field.2;
            out[at..at + 4].copy_from_slice(&new.to_le_bytes());
        }
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Silverfall character").into());
    }
    let inner = gather(d);
    let mut b = Builder::new(&inner);
    b.inside(d, put);
    let whole = |name: &str| number(d, name).unwrap_or(0.0).floor() as i64;
    b.info(&["Character", "Level"], whole("Level"));
    b.info(&["Character", "Experience for the next level"], whole("NeededXP"));
    for (i, (label, name, _, low, high)) in FIELDS.iter().enumerate() {
        if number(d, name).is_none() {
            continue;
        }
        let high = match *name {
            // The game counts the level up itself.
            "CurrentXP" => whole("NeededXP"),
            "CurrentPower" => whole("MaxPower"),
            _ => *high,
        };
        let now = i32::from_le_bytes(inner[4 * i..4 * i + 4].try_into().unwrap()) as i64;
        b.ranged(&["Character", label], 4 * i, Kind::I32, (*low).min(now), high.max(now));
    }
    // The file keeps decimal numbers, which hold the biggest amounts only roughly.
    b.becomes(|view| {
        let mut out = view.clone();
        for (label, _, scale, _, _) in FIELDS {
            if let Some(v) = out.pointer_mut(&format!("/Character/{label}")) {
                *v = v.as_i64().map_or_else(|| v.clone(), |n| ((n as f32 * scale / scale).round() as i64).into());
            }
        }
        out
    });
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number_called(name: &str, v: f32) -> Vec<u8> {
        [&(name.len() as u32 + 1).to_le_bytes()[..], name.as_bytes(), b"\0", TYPE, &[0x30, 0, 0, 0], MARKS, &[1, 2, 0, 0], LEN, &v.to_le_bytes(), &[0xed; 4]].concat()
    }

    fn sample() -> Vec<u8> {
        let mut d = vec![0xaa, 0xaa, 0xff, 0xff, 2, 3];
        for (name, v) in [("Level", 4.0), ("CurrentXP", 6.32), ("NeededXP", 536.8), ("SkillPointsToSpend", 1200.0), ("Gold", 30.0), ("Strength", 10.0), ("Strength", 3.0)] {
            d.extend(number_called(name, v));
        }
        d
    }

    #[test]
    fn numbers_are_found_by_name() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Character/Skill points to spend").unwrap(), 12);
        assert!(doc.view.pointer("/Character/Agility").is_none());
        assert!(doc.set("/Character/Experience", 537.into()).is_err());
        doc.set("/Character/Skill points to spend", 20.into()).unwrap();
        doc.set("/Character/Strength", 15.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        // Experience keeps its fraction, and the item's own strength is left alone.
        assert_eq!((number(&out, "SkillPointsToSpend"), number(&out, "CurrentXP")), (Some(2000.0), Some(6.32)));
        assert_eq!(out[out.len() - 8..], d[d.len() - 8..]);
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
    }

    /// Checks real saves: `SILVERFALL_SAVES` is a folder of them.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(dir) = std::env::var("SILVERFALL_SAVES") else { return };
        for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "plr")) {
            let d = std::fs::read(f.path()).unwrap();
            let mut doc = parse(&d).unwrap();
            println!("{}", doc.view);
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Character/Gold", 1234.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, doc.view);
            assert!(out.iter().zip(&d).filter(|(a, b)| a != b).count() <= 4);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
