//! Sudeki saves (`sudeki.fish`): a fixed-size file with the party's money near the start and the
//! game's objects after it, every value with its name in front. No checksum.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Sudeki save";
const SIZE: usize = 0x28_0200;
const HEAD: &[u8] = &[0, 0, 0x28, 0, 2, 0, 0, 0];
/// The first party member's name stands here.
const TAL: usize = 548;
const MONEY: usize = 992;
const VALUE: &[u8] = b"Number Value\0";

const PARTY: [(&str, &[u8]); 7] = [
    ("Tal", b"PC_TAL.SOL\0"),
    ("Ailish", b"PC_AILISH.SOL\0"),
    ("Buki", b"PC_BUKI.SOL\0"),
    ("Elco", b"PC_ELCO.SOL\0"),
    ("Alexine", b"PC_ALEXINE.SOL\0"),
    ("Kazel", b"PC_KAZEL.SOL\0"),
    ("Nico", b"PC_NICO.SOL\0"),
];

/// The named numbers of a character's `CStats` record: name in the file, name shown, and the
/// range it can be changed in. The strongest ally the game sets up has 8,000 HP and 999 SP.
const STATS: [(&[u8], &str, Option<(i64, i64)>); 8] = [
    (b"Level\0", "Level", None),
    (b"ExperiencePointValue\0", "Experience", None),
    (b"HitPoints\0", "HP", Some((1, 8000))),
    (b"Maximum HitPoints\0", "Max HP", Some((1, 8000))),
    (b"SkillPoints\0", "SP", Some((0, 999))),
    (b"Maximum SkillPoints\0", "Max SP", Some((1, 999))),
    (b"Power\0", "Power", None),
    (b"Essence\0", "Essence", None),
];

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// Where the value called `name` stands inside a `CStats` record: a size, the name, then a
/// second size with "Number Value" and the float.
fn stat(d: &[u8], body: std::ops::Range<usize>, name: &[u8]) -> Option<usize> {
    let mut at = body.start;
    while at < body.end {
        let end = at.checked_add(u32_at(d, at)?).filter(|&e| e > at + 4 && e <= body.end)?;
        let found = d[at + 4..end].strip_prefix(name);
        if found.is_some_and(|rest| rest.len() == 21 && rest[4..].starts_with(VALUE)) {
            return Some(end - 4);
        }
        at = end;
    }
    None
}

/// The body of the first `CStats` record after `from`.
fn stats(d: &[u8], from: usize) -> Option<std::ops::Range<usize>> {
    let name = b"CStats\0";
    let at = from + memchr::memmem::find(d.get(from..(from + 128).min(d.len()))?, name)?;
    let end = (at - 4).checked_add(u32_at(d, at.checked_sub(4)?)?).filter(|&e| e <= d.len())?;
    Some(at + name.len()..end)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(HEAD) && d[TAL..].starts_with(b"PC_TAL\0")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = || "This Sudeki save is laid out in a way this editor does not know.".to_string();
    if u32_at(d, MONEY).ok_or_else(bad)? > 10_000 {
        return Err(bad());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Money"], MONEY, Kind::I32, 0, 10_000);
    let mut any = false;
    for (name, file) in PARTY {
        // Characters turn up once the story brings them in.
        let mut found = memchr::memmem::find_iter(d, file);
        let (Some(at), None) = (found.next(), found.next()) else { continue };
        let body = stats(d, at + file.len()).ok_or_else(bad)?;
        for (id, shown, range) in STATS {
            let at = stat(d, body.clone(), id).ok_or_else(bad)?;
            let value = f32::from_le_bytes(d[at..at + 4].try_into().unwrap());
            match range {
                Some((lo, hi)) if (lo as f32..=hi as f32).contains(&value) && value.fract() == 0.0 => {
                    b.ranged(&["Characters", name, shown], at, Kind::F32Int, lo, hi);
                }
                _ => b.info(&["Characters", name, shown], value as i64),
            }
        }
        any = true;
    }
    if !any {
        return Err(bad());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 2000];
        d[..8].copy_from_slice(HEAD);
        d[TAL..TAL + 6].copy_from_slice(b"PC_TAL");
        d[MONEY..MONEY + 4].copy_from_slice(&750u32.to_le_bytes());
        for (_, file) in &PARTY[..2] {
            let mut body = b"CStats\0".to_vec();
            for (i, (name, _, _)) in STATS.iter().enumerate() {
                body.extend((name.len() as u32 + 25).to_le_bytes());
                body.extend(*name);
                body.extend(0x8000_0015u32.to_le_bytes());
                body.extend(VALUE);
                body.extend((i as f32 * 10.0 + 1.0).to_le_bytes());
            }
            d.push(file.len() as u8);
            d.extend(*file);
            d.extend([0x8A, 3, 0, 0, 0x8A, 3, 0, 0]);
            d.extend(b"Group\0");
            d.extend((body.len() as u32 + 4).to_le_bytes());
            d.extend(body);
        }
        d.resize(SIZE, 0);
        d
    }

    #[test]
    fn money_and_health() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Party/Money").unwrap(), 750);
        assert_eq!(doc.view["Characters"].as_object().unwrap().len(), 2);
        doc.set("/Party/Money", 10_000.into()).unwrap();
        doc.set("/Characters/Ailish/Max HP", 3300.into()).unwrap();
        assert!(!doc.editable.contains_key("/Characters/Tal/Level"));
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn damaged_saves_never_crash() {
        let d = sample();
        for at in 990..2700 {
            let mut bad = d[..3000].to_vec();
            bad[at] ^= 0xFF;
            let _ = (parse(&bad), parse(&d[..at]));
        }
    }

    /// Checks real saves: `SUDEKI_SAVES` is a list of files, one per line.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(list) = std::env::var("SUDEKI_SAVES") else { return };
        for path in list.lines() {
            let d = std::fs::read(path).unwrap();
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            println!("{}", doc.view);
            assert_eq!(doc.to_bytes().unwrap(), d, "{path}");
            doc.set("/Party/Money", 4321.into()).unwrap();
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
