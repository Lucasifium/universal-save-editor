//! Batman: Arkham Asylum (PC) saves (`Save0.sgd`): two big-endian sizes, then two parts packed
//! with LZO1X in runs of 128 KiB. The first part holds the challenge scores. The second is the story:
//! the loaded maps, thousands of flags by name, then the player. It ends with a flag for each
//! character's bio and trophy (placed by the PlayStation 3 codes in apollo-patches, GPL-3.0). Only the
//! runs that change are packed again. Games for Windows - Live puts a block in front with a hash of the
//! save, locked to the account, so such a save is only shown.

use super::bytes::{size_at, size_be_at};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Batman: Arkham Asylum save";
const TAG: [u8; 4] = [0x9e, 0x2a, 0x83, 0xc1];
const BLOCK: usize = 0x20000;
/// A run's header: the tag, the block size, and its packed and unpacked size twice.
const HEAD: usize = 24;
/// Health, upgrades bought, seconds played, experience, the experience this level started at,
/// the experience of the next one, and the level.
const PLAYER: usize = 28;
/// Each list: the name of its entries, how many there are, and how far its flags are from the end.
const FOUND: [(&str, &str, usize, usize); 2] = [("Character bios", "Bio", 42, 0x108), ("Character trophies", "Trophy", 20, 0x5C)];

/// One packed run of up to 128 KiB: its bytes in the file and its unpacked size.
type Run = (std::ops::Range<usize>, usize);

/// The runs from `at` to `end`, each behind its own header.
fn runs(d: &[u8], mut at: usize, end: usize) -> Option<Vec<Run>> {
    let mut out = vec![];
    while at < end {
        let (packed, size) = (size_be_at(d, at + 8)?, size_be_at(d, at + 12)?);
        let start = at + HEAD;
        let known = d.get(at..at + 4) == Some(&TAG[..]) && size_be_at(d, at + 4)? == BLOCK;
        // One block in each run, listed again right after the header.
        if !known || size == 0 || size > BLOCK || (size_be_at(d, at + 16)?, size_be_at(d, at + 20)?) != (packed, size) {
            return None;
        }
        at = start.checked_add(packed).filter(|&e| e <= end)?;
        // Only the last run is smaller than a full block.
        if at < end && size != BLOCK || out.len() == 64 {
            return None;
        }
        out.push((start..at, size));
    }
    (!out.is_empty()).then_some(out)
}

/// The runs of the story, and where it ends.
fn story(d: &[u8]) -> Option<(Vec<Run>, usize)> {
    let start = size_be_at(d, 0)?.checked_add(8)?;
    let end = start.checked_add(size_be_at(d, 4)?).filter(|&e| e <= d.len())?;
    runs(d, 8, start)?;
    // Some copies are filled up to a fixed size with zeros.
    let runs = runs(d, start, end)?;
    d[end..].iter().all(|&b| b == 0).then_some((runs, end))
}

fn unpack(d: &[u8], runs: &[Run]) -> Option<Vec<u8>> {
    let mut out = vec![];
    for (range, size) in runs {
        out.extend(super::lzo1x::decompress(&d[range.clone()], *size)?);
    }
    Some(out)
}

/// Steps over an Unreal string: a signed length (negative for UTF-16), then the characters.
fn text(d: &[u8], at: usize) -> Option<usize> {
    let n = size_be_at(d, at)? as u32 as i32;
    let size = n.unsigned_abs() as usize * if n < 0 { 2 } else { 1 };
    (at + 4).checked_add(size).filter(|&e| e <= d.len())
}

fn texts(d: &[u8], at: usize) -> Option<usize> {
    (0..size_be_at(d, at)?).try_fold(at + 4, |at, _| text(d, at))
}

/// Where the player's numbers stand in the story.
fn player(s: &[u8]) -> Option<usize> {
    // The position, then the maps that are loaded and shown, and the one to load next.
    let maps = texts(s, texts(s, 28)?)?;
    let flags = texts(s, text(s, maps)?)?;
    // The chapter's name, the mission and its steps.
    let mission = text(s, text(s, flags + 9)?)?;
    let at = texts(s, texts(s, mission)?)?;
    let f = |i: usize| s.get(at + i..at + i + 4).map(|b| f32::from_be_bytes(b.try_into().unwrap()));
    let (xp, from, next, level) = (f(12)?, f(16)?, f(20)?, f(24)?);
    ((1..=200).contains(&size_be_at(s, at)?) && from <= xp && from < next && (0.0..100.0).contains(&level) && xp.fract() == 0.0).then_some(at)
}

/// The save behind the block that Games for Windows - Live puts in front: its own size without the
/// first 12 bytes comes after its mark.
fn live(d: &[u8]) -> Option<&[u8]> {
    let size = size_at(d, 8)?;
    (d.get(..8)? == b"\x80\x01\x01\0lvs3" && size < 0x1000).then(|| d.get(12 + size..)).flatten()
}

pub fn looks(d: &[u8]) -> bool {
    let d = live(d).unwrap_or(d);
    story(d).is_some_and(|(s, _)| unpack(d, &s).is_some_and(|s| player(&s).is_some()))
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    repack(outer, inner).unwrap_or_else(|| outer.to_vec())
}

fn repack(outer: &[u8], inner: &[u8]) -> Option<Vec<u8>> {
    let (runs, end) = story(outer)?;
    let old = unpack(outer, &runs)?;
    let start = runs[0].0.start - HEAD;
    let mut out = outer[..start].to_vec();
    for ((range, _), (a, b)) in runs.iter().zip(old.chunks(BLOCK).zip(inner.chunks(BLOCK))) {
        if a == b {
            out.extend(&outer[range.start - HEAD..range.end]);
            continue;
        }
        let packed = lzokay_native::compress(b).ok()?;
        let sizes = [(packed.len() as u32).to_be_bytes(), (b.len() as u32).to_be_bytes()].concat();
        out.extend([&outer[range.start - HEAD..range.start - HEAD + 8], &sizes, &sizes, &packed].concat());
    }
    let size = (out.len() - start) as u32;
    out[4..8].copy_from_slice(&size.to_be_bytes());
    if outer.len() > end {
        out.resize(outer.len().max(out.len()), 0);
    }
    Some(out)
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let d = live(file).unwrap_or(file);
    let bad = "This Batman: Arkham Asylum save is laid out in a way this editor does not know.";
    let (runs, _) = story(d).ok_or(bad)?;
    let story = unpack(d, &runs).ok_or(bad)?;
    let at = player(&story).ok_or(bad)?;
    let me = &story[at..at + PLAYER];
    let whole = |i: usize| f32::from_be_bytes(me[i..i + 4].try_into().unwrap()) as i64;
    let mut b = Builder::new(&story);
    b.big_endian = true;
    b.inside(file, put);
    b.ranged(&["Batman", "Health"], at, Kind::U32, 1, 200);
    // Never below what the level already took.
    b.ranged(&["Batman", "Experience"], at + 12, Kind::F32Int, whole(16), OPEN);
    b.info(&["Batman", "Experience for the next level"], whole(20));
    b.info(&["Batman", "Level"], whole(24));
    b.info(&["Batman", "Minutes played"], whole(8) / 60);
    for (list, entry, many, from_end) in FOUND {
        let Some(first) = story.len().checked_sub(from_end).filter(|&f| f >= at + PLAYER + 4) else { continue };
        let flags = || (0..many).map(|i| first + 4 * i);
        // How many flags there are stands in front of them.
        if size_be_at(&story, first - 4) == Some(many) && flags().all(|f| size_be_at(&story, f).is_some_and(|n| n < 2)) {
            for (i, f) in flags().enumerate() {
                b.ranged(&[list, &format!("{entry} {}", i + 1)], f, Kind::U32, 0, 1);
            }
        }
    }
    if d.len() != file.len() {
        b.lock();
        b.inside(file, |file, _| file.to_vec());
        b.info(&["Batman", "Locked to an account"], true);
        return Ok(b.finish(KIND, Checksum::None).with_note(super::LOCKED_TO_ACCOUNT));
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn num(n: u32) -> [u8; 4] {
        n.to_be_bytes()
    }

    fn string(s: &str) -> Vec<u8> {
        [&num(s.len() as u32 + 1)[..], s.as_bytes(), b"\0"].concat()
    }

    fn pack(data: &[u8]) -> Vec<u8> {
        let mut out = vec![];
        for block in data.chunks(BLOCK) {
            let packed = lzokay_native::compress(block).unwrap();
            let sizes = [num(packed.len() as u32), num(block.len() as u32)].concat();
            out.extend([&TAG[..], &num(BLOCK as u32), &sizes, &sizes, &packed].concat());
        }
        out
    }

    fn sample() -> Vec<u8> {
        let mut s = vec![0; 28];
        s.extend([&num(2)[..], &string("Cell"), &string("Cell_B2"), &num(1), &string("Cell_B2"), &num(0)].concat());
        s.extend(num(6000));
        (0..6000).for_each(|i| s.extend(string(&format!("Global.Room_{i}_Visited_Flag"))));
        s.extend([&num(1)[..], &num(1), &[0], &num(-3i32 as u32), &[0; 6], &num(0), &num(0), &num(1), &string("None")].concat());
        s.extend([num(162), num(2)].concat());
        [3461.25f32, 4695.0, 4000.0, 6500.0, 2.0].iter().for_each(|v| s.extend(v.to_be_bytes()));
        s.extend([7; 900]);
        for many in [42, 20] {
            s.extend(num(many));
            (0..many).for_each(|i| s.extend(num(u32::from(i % 3 == 0))));
        }
        s.extend([0; 12]);
        let (scores, story) = (pack(&[5; 1880]), pack(&s));
        [&num(scores.len() as u32)[..], &num(story.len() as u32), &scores, &story].concat()
    }

    #[test]
    fn health_and_experience() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Batman/Level").unwrap(), 2);
        assert_eq!(doc.view["Character bios"].as_object().unwrap().len(), 42);
        assert_eq!((&doc.view["Character trophies"]["Trophy 1"], &doc.view["Character trophies"]["Trophy 20"]), (&1.into(), &0.into()));
        doc.set("/Character trophies/Trophy 20", 1.into()).unwrap();
        doc.set("/Batman/Health", 200.into()).unwrap();
        doc.set("/Batman/Experience", 6400.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(parse(&out).unwrap().view, doc.view);
        // The first block was not touched, so its bytes are the same.
        let (a, b) = (story(&d).unwrap().0, story(&out).unwrap().0);
        assert_eq!(d[a[0].0.clone()], out[b[0].0.clone()]);
        // A copy filled up to a fixed size keeps that size.
        let padded = [&d[..], &[0; 500]].concat();
        let mut doc = parse(&padded).unwrap();
        doc.set("/Batman/Health", 5.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap().len(), padded.len());
    }

    #[test]
    fn a_save_locked_to_an_account_is_only_shown() {
        let d = [&b"\x80\x01\x01\0lvs3"[..], &376u32.to_le_bytes(), &[3; 376], &sample()].concat();
        assert!(looks(&d));
        let doc = parse(&d).unwrap();
        assert_eq!((&doc.view["Batman"]["Health"], &doc.view["Batman"]["Locked to an account"]), (&162.into(), &true.into()));
        assert!(doc.editable.is_empty());
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn damaged_saves_never_crash() {
        let d = sample();
        for at in (0..d.len()).step_by(97).chain(0..60) {
            let mut bad = d.clone();
            bad[at] ^= 0xFF;
            let _ = (parse(&bad), parse(&d[..at]));
        }
    }

    /// Checks real saves: `ARKHAM_ASYLUM_SAVES` is a list of files, one per line.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(list) = std::env::var("ARKHAM_ASYLUM_SAVES") else { return };
        for path in list.lines() {
            let d = std::fs::read(path).unwrap();
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            println!("{}", doc.view);
            assert_eq!(doc.to_bytes().unwrap(), d, "{path}");
            doc.set("/Batman/Experience", 98_765.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            let (a, b) = (story(&d).unwrap().0, story(&out).unwrap().0);
            let (mut a, b) = (unpack(&d, &a).unwrap(), unpack(&out, &b).unwrap());
            let at = player(&a).unwrap() + 12;
            a[at..at + 4].copy_from_slice(&98_765f32.to_be_bytes());
            assert!(a == b, "only the experience changed");
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
