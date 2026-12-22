//! ASTLIBRA Revision `SAVE_<n>.DAT`: a 0x74xx-byte file that starts with "ALBR_SAV" and keeps
//! its values at fixed places. The last eight bytes are two CRC-32s: one of everything before
//! the final 400 bytes of data (the part the load screen shows), one of those 400 bytes.
//!
//! Offsets as published by qazmlpok's astlibra-save-editor (MIT): level 0x7370, experience
//! towards the next level 0x7390, gold 0x7394, the six force pools from 0x73B4 (fire, earth,
//! water, darkness, wind, holy). See THIRD_PARTY_NOTICES.md.
//!
//! Older game versions write `SAVE_<n>.DAT` as 0x735C bytes with no checksums and no 400-byte
//! block at the end: that block (the record holding level, gold, experience and force, laid out
//! the same way, so the offsets above are 0x735C plus the record offsets below) lives in
//! `SAVE_SYSTEM_<m>.DAT` instead, 1200 bytes holding the records of `SAVE_<m>00` to
//! `SAVE_<m>02` one after another, also without a checksum. Worked out from public saves of
//! such a version: their `SAVE_<n>.DAT` files hold none of these values. Those files are read
//! by `looks_older` / `parse_older` only when every record is either empty or plausible.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "ASTLIBRA Revision save";
const MAGIC: &[u8] = b"ALBR_SAV";
const MIN: usize = 0x73D0;
const TAIL: usize = 400;

/// Where the 400-byte record starts in a current save, and the values' places inside a record.
const RECORD_AT: usize = 0x735C;
const LEVEL: usize = 0x14;
const EXP: usize = 0x34;
const GOLD: usize = 0x38;
const FORCE_AT: usize = 0x58;
/// Gold and experience.
const MAX_AMOUNT: i64 = 99_999_999;
const MAX_FORCE: i64 = 99_999;

/// The file of older game versions that holds the records of three saves.
pub const KIND_OLDER: &str = "ASTLIBRA Revision SAVE_SYSTEM file (older version)";
const OLDER_LEN: usize = 3 * TAIL;
/// Bytes of a record that were zero in every public save; a file with data there is refused.
const RECORD_USED: usize = 0x100;

const FORCE: [(&str, usize); 6] = [("Fire", 0), ("Earth", 1), ("Water", 2), ("Darkness", 3), ("Wind", 4), ("Holy", 5)];

fn crc32(d: &[u8]) -> u32 {
    !super::crc32_raw(!0, d)
}

fn sums(d: &[u8]) -> Option<(u32, u32)> {
    let body = d.len().checked_sub(8)?;
    let left = body.checked_sub(TAIL)?;
    Some((crc32(&d[..left]), crc32(&d[left..body])))
}

/// The magic, a plausible size and both checksums matching: a loose "ALBR_SAV" prefix alone
/// is not enough.
pub fn looks(d: &[u8]) -> bool {
    if d.len() < MIN || !d.starts_with(MAGIC) {
        return false;
    }
    let n = d.len();
    sums(d).is_some_and(|(l, r)| d[n - 8..n - 4] == l.to_le_bytes() && d[n - 4..] == r.to_le_bytes())
}

fn fix(d: &mut Vec<u8>) {
    if let Some((l, r)) = sums(d) {
        let n = d.len();
        d[n - 8..n - 4].copy_from_slice(&l.to_le_bytes());
        d[n - 4..].copy_from_slice(&r.to_le_bytes());
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not an ASTLIBRA Revision save".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Hero", "Level"], RECORD_AT + LEVEL, Kind::I32, 1, 999);
    b.ranged(&["Hero", "Experience towards next level"], RECORD_AT + EXP, Kind::I32, 0, MAX_AMOUNT);
    b.ranged(&["Hero", "Gold"], RECORD_AT + GOLD, Kind::I32, 0, MAX_AMOUNT);
    for (name, i) in FORCE {
        b.ranged(&["Force", name], RECORD_AT + FORCE_AT + 4 * i, Kind::I32, 0, MAX_FORCE);
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx(
        "Close the game first. Level only changes the number the game shows; the stat points a level gives are not added.",
    )))
}

fn i32_at(d: &[u8], at: usize) -> i64 {
    i32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]) as i64
}

/// `Some(true)` for a record in use, `Some(false)` for an empty (all-zero) one, `None` for one
/// that does not look like the game's: the first word 1, play time set, every value inside the
/// ranges the screen allows, and nothing past the part the public saves use.
fn older_record(r: &[u8]) -> Option<bool> {
    if r.iter().all(|&b| b == 0) {
        return Some(false);
    }
    let ok = i32_at(r, 0) == 1
        && i32_at(r, 4) > 0
        && (1..=999).contains(&i32_at(r, LEVEL))
        && (0..=MAX_AMOUNT).contains(&i32_at(r, EXP))
        && (0..=MAX_AMOUNT).contains(&i32_at(r, GOLD))
        && (0..6).all(|i| (0..=MAX_FORCE).contains(&i32_at(r, FORCE_AT + 4 * i)))
        && r[RECORD_USED..].iter().all(|&b| b == 0);
    ok.then_some(true)
}

/// An older version's `SAVE_SYSTEM_<n>.DAT`: exactly 1200 bytes, every record empty or
/// plausible, at least one in use. It has no magic or checksum, so anything else is refused.
pub fn looks_older(d: &[u8]) -> bool {
    if d.len() != OLDER_LEN {
        return false;
    }
    let mut used = false;
    for r in d.chunks(TAIL) {
        match older_record(r) {
            Some(u) => used |= u,
            None => return false,
        }
    }
    used
}

pub fn parse_older(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_older(d) {
        return Err("not an older ASTLIBRA Revision SAVE_SYSTEM file".into());
    }
    let mut b = Builder::new(d);
    for (k, r) in d.chunks(TAIL).enumerate() {
        if older_record(r) != Some(true) {
            continue;
        }
        let slot = format!("Slot {}", k + 1);
        let at = k * TAIL;
        b.ranged(&["Slots", &slot, "Level"], at + LEVEL, Kind::I32, 1, 999);
        b.ranged(&["Slots", &slot, "Gold"], at + GOLD, Kind::I32, 0, MAX_AMOUNT);
        b.ranged(&["Slots", &slot, "Experience towards next level"], at + EXP, Kind::I32, 0, MAX_AMOUNT);
        for (name, i) in FORCE {
            b.ranged(&["Slots", &slot, name], at + FORCE_AT + 4 * i, Kind::I32, 0, MAX_FORCE);
        }
    }
    let note = crate::i18n::tx("Close the game first. This file of an older game version has no checksum; slots 1 to 3 belong to the saves SAVE_<n>00 to SAVE_<n>02. Level only changes the number the game shows; the stat points a level gives are not added.");
    Ok(b.finish(KIND_OLDER, Checksum::None).with_note(note))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn save() -> Vec<u8> {
        let mut d = vec![0u8; 0x7500];
        d[..8].copy_from_slice(MAGIC);
        d[0x7370..0x7374].copy_from_slice(&41i32.to_le_bytes());
        d[0x7394..0x7398].copy_from_slice(&20325i32.to_le_bytes());
        d[0x73B8..0x73BC].copy_from_slice(&3175i32.to_le_bytes());
        let n = d.len();
        let (l, r) = sums(&d).unwrap();
        d[n - 8..n - 4].copy_from_slice(&l.to_le_bytes());
        d[n - 4..].copy_from_slice(&r.to_le_bytes());
        d
    }

    #[test]
    fn reads_edits_and_fixes_both_checksums() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Hero/Gold"), Some(&Value::from(20325)));
        assert_eq!(doc.view.pointer("/Force/Earth"), Some(&Value::from(3175)));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Hero/Gold", Value::from(99999)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(&out[0x7394..0x7398], &99999i32.to_le_bytes());
        assert!(looks(&out), "checksums rewritten");
        assert_ne!(out, d);
    }

    /// `ASTLIBRA_SAVE=<SAVE_n.DAT> cargo test --release --lib astlibra -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_save_is_recognised() {
        let Ok(p) = std::env::var("ASTLIBRA_SAVE") else { return };
        let d = std::fs::read(p).unwrap();
        assert!(looks(&d));
        let doc = parse(&d).unwrap();
        println!("{}", doc.view);
    }

    #[test]
    fn a_wrong_checksum_is_not_this_game() {
        let mut d = save();
        d[0x100] ^= 1;
        assert!(!looks(&d));
    }

    /// A made-up older-version SAVE_SYSTEM file (synthetic values; real files are checked by
    /// `older_real_files_round_trip`): slot 2 empty.
    fn older() -> Vec<u8> {
        let mut d = vec![0u8; OLDER_LEN];
        for k in [0usize, 2] {
            let at = k * TAIL;
            let put = |d: &mut Vec<u8>, o: usize, v: i32| d[at + o..at + o + 4].copy_from_slice(&v.to_le_bytes());
            put(&mut d, 0, 1);
            put(&mut d, 4, 5000 + k as i32);
            put(&mut d, LEVEL, 12 + k as i32);
            put(&mut d, EXP, 300);
            put(&mut d, GOLD, 4321 + k as i32);
            put(&mut d, FORCE_AT + 8, 77);
        }
        d
    }

    #[test]
    fn older_system_file_reads_and_edits_one_value() {
        let d = older();
        assert!(looks_older(&d) && !looks(&d));
        let mut doc = parse_older(&d).unwrap();
        assert_eq!(doc.view.pointer("/Slots/Slot 1/Gold"), Some(&Value::from(4321)));
        assert_eq!(doc.view.pointer("/Slots/Slot 3/Level"), Some(&Value::from(14)));
        assert_eq!(doc.view.pointer("/Slots/Slot 3/Water"), Some(&Value::from(77)));
        assert!(doc.view.pointer("/Slots/Slot 2").is_none(), "an empty record is left out");
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Slots/Slot 3/Gold", Value::from(99_999)).unwrap();
        let out = doc.to_bytes().unwrap();
        let mut want = d.clone();
        want[2 * TAIL + GOLD..2 * TAIL + GOLD + 4].copy_from_slice(&99_999i32.to_le_bytes());
        assert_eq!(out, want, "only that value changes");
        assert!(doc.set("/Slots/Slot 1/Level", Value::from(5000)).is_err());
    }

    #[test]
    fn older_system_file_is_refused_when_anything_is_off() {
        let d = older();
        assert!(!looks_older(&d[..OLDER_LEN - 1]));
        assert!(!looks_older(&vec![0u8; OLDER_LEN]), "no record in use");
        let mut bad = d.clone();
        bad[0] = 2;
        assert!(!looks_older(&bad), "first word not 1");
        let mut bad = d.clone();
        bad[LEVEL..LEVEL + 4].copy_from_slice(&0i32.to_le_bytes());
        assert!(!looks_older(&bad), "level 0");
        let mut bad = d.clone();
        bad[TAIL + RECORD_USED] = 1;
        assert!(!looks_older(&bad), "a half-filled record");
        let mut bad = d.clone();
        bad[2 * TAIL + FORCE_AT..2 * TAIL + FORCE_AT + 4].copy_from_slice(&(-1i32).to_le_bytes());
        assert!(!looks_older(&bad), "a negative force");
        assert!(parse_older(&bad).is_err());
    }

    /// `ASTLIBRA_DIR=<SAVE folder of an older version> cargo test --lib astlibra -- --ignored --nocapture`:
    /// every SAVE_SYSTEM file opens, writes back unchanged, and an edit of each value changes
    /// only its four bytes; the 0x735C-byte SAVE_<n>.DAT files are not taken for current saves.
    #[test]
    #[ignore]
    fn older_real_files_round_trip() {
        let Ok(dir) = std::env::var("ASTLIBRA_DIR") else { return };
        let mut opened = 0;
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let d = std::fs::read(e.path()).unwrap();
            if name.starts_with("SAVE_0") {
                assert_eq!(d.len(), RECORD_AT, "{name}");
                assert!(!looks(&d) && !looks_older(&d), "{name}");
                continue;
            }
            if !name.starts_with("SAVE_SYSTEM_") || d.iter().all(|&b| b == 0) {
                continue;
            }
            assert!(looks_older(&d), "{name}");
            let doc = parse_older(&d).unwrap();
            println!("{name}: {}", doc.view);
            assert_eq!(doc.to_bytes().unwrap(), d, "{name} unchanged");
            for (slot, vals) in doc.view["Slots"].as_object().unwrap() {
                for (field, v) in vals.as_object().unwrap() {
                    let mut doc = parse_older(&d).unwrap();
                    let new = if v.as_i64() == Some(1) { 2 } else { 1 };
                    doc.set(&format!("/Slots/{slot}/{field}"), Value::from(new)).unwrap();
                    let out = doc.to_bytes().unwrap();
                    let diff: Vec<usize> = (0..d.len()).filter(|&i| out[i] != d[i]).collect();
                    assert!(!diff.is_empty() && diff.len() <= 4 && diff[diff.len() - 1] - diff[0] < 4, "{name} {slot}/{field}: {diff:?}");
                    assert_eq!(parse_older(&out).unwrap().view["Slots"][slot.as_str()][field.as_str()], Value::from(new));
                }
            }
            opened += 1;
        }
        assert!(opened > 0);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
        crate::edit_fuzz::edits_hold("older", &older(), 30);
    }
}
