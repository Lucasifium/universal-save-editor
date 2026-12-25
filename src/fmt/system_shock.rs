//! System Shock (1994 and Enhanced Edition) saves (`SAVGAM##.DAT`): an "LG Res File" with one
//! entry per map part and one, 0x0FA1, that is the player's record. An entry is stored as it is or
//! packed with 14-bit LZW, marked by a flag; where one starts follows from the sizes before it.
//! The layout is from the game's source (GPL-3.0-or-later).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "System Shock save";
const MAGIC: &[u8] = b"LG Res File v2\r\n";
const PLAYER_ID: u16 = 0x0FA1;
/// The record comes in two lengths. The places below are for the longer one; in the shorter one
/// everything after the first game variables sits 0x20 bytes earlier.
const RECORDS: [usize; 2] = [0x595, 0x575];
/// How long each of the seven kinds of explosive waits, in tenths of a second.
const TIMERS: usize = 0x4FF;
const LONGEST_TIMER: usize = 6000;
const RECORD_VERSION: u8 = 6;
const LZW: u8 = 1;

/// Counts are one byte each. Room is left for what is picked up later. Ammunition is counted in
/// full clips; the rounds left in an opened clip are kept apart and are not shown.
const MOST: i64 = 250;
const AMMO: [&str; 15] = [
    "Standard rounds (ML-41)", "Teflon rounds (ML-41)", "Needle darts (SV-23)", "Tranq darts (SV-23)", "Hollow-tip rounds (2100)", "Heavy slugs (2100)", "Rubber slugs (DC-05)", "Magnesium-tip shells (Mark III)",
    "Penetrator shells (Mark III)", "Hornet clips (AM-27)", "Splinter clips (AM-27)", "Slag clips (RF-07)", "Large slag clips (RF-07)", "Magpulse cartridges (SB-20)", "Rail clips (MM-76)",
];
const PATCHES: [&str; 7] = ["Staminup", "Sight", "Berserk", "Medipatch", "Reflex", "Genius", "Detox"];
const EXPLOSIVES: [&str; 7] = ["Fragmentation grenades", "EMP grenades", "Gas grenades", "Concussion bombs", "Land mines", "Nitropacks", "Earth Shakers"];
const HARDWARE: [&str; 15] = [
    "Infrared night vision", "Target identifier", "Sensaround", "Aim enhancement", "HUD", "Biomonitor", "Navigation unit", "Shield", "Data reader", "Lantern", "View control", "Enviro-suit", "Booster", "Jump jet boots", "System status",
];

/// Where the player's record sits.
struct Place {
    /// The directory, and in it the player's entry.
    dir: usize,
    entry: usize,
    start: usize,
    end: usize,
    size: usize,
    packed: bool,
}

fn number(d: &[u8], at: usize, len: usize) -> Option<usize> {
    Some(d.get(at..at.checked_add(len)?)?.iter().rev().fold(0, |n, &b| n << 8 | usize::from(b)))
}

fn find(d: &[u8]) -> Option<Place> {
    let dir = d.starts_with(MAGIC).then(|| number(d, 0x7C, 4))??;
    let (count, mut start) = (number(d, dir, 2)?, number(d, dir.checked_add(2)?, 4)?);
    for entry in (0..count).map(|i| dir + 6 + i * 10) {
        let end = start.checked_add(number(d, entry + 6, 3)?).filter(|&e| e <= dir)?;
        if number(d, entry, 2)? == usize::from(PLAYER_ID) {
            let flags = *d.get(entry + 5)?;
            let size = number(d, entry + 2, 3)?;
            return (RECORDS.contains(&size) && flags & !LZW == 0).then_some(Place { dir, entry, start, end, size, packed: flags & LZW != 0 });
        }
        start = end.next_multiple_of(4);
    }
    None
}

fn record(d: &[u8], p: &Place) -> Option<Vec<u8>> {
    let raw = d.get(p.start..p.end)?;
    let out = if p.packed { unpack(raw, p.size)? } else { raw.to_vec() };
    (out.len() == p.size && out[0x76] == RECORD_VERSION).then_some(out).filter(|r| (0..7).all(|i| number(r, TIMERS - earlier(r) + 2 * i, 2).is_some_and(|t| (1..=LONGEST_TIMER).contains(&t))))
}

fn earlier(record: &[u8]) -> usize {
    RECORDS[0] - record.len()
}

/// Fixed 14-bit codes, the high bit first: 0x3FFF ends the data and 0x3FFE clears the list.
fn unpack(d: &[u8], most: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = vec![];
    // Every code past the bytes repeats a stretch of what was already written.
    let mut list: Vec<(usize, usize)> = vec![];
    let mut last: Option<(usize, usize)> = None;
    for bit in (0..).step_by(14) {
        let word = (0..3).fold(0u32, |n, i| n << 8 | u32::from(d.get(bit / 8 + i).copied().unwrap_or(0)));
        if bit / 8 + 1 >= d.len() {
            return None;
        }
        let code = (word >> (10 - bit % 8)) as usize & 0x3FFF;
        if code == 0x3FFF {
            return Some(out);
        }
        if code == 0x3FFE {
            list.clear();
            last = None;
            continue;
        }
        let at = out.len();
        if let Some((from, len)) = last.filter(|_| list.len() < 0x3FFE - 256) {
            // What came last and the byte that comes now, which are next to each other.
            list.push((from, len + 1));
        }
        let len = if code < 256 {
            out.push(code as u8);
            1
        } else {
            let &(from, len) = list.get(code - 256)?;
            if at + len > most {
                return None;
            }
            for i in from..from + len {
                out.push(*out.get(i)?);
            }
            len
        };
        if out.len() > most {
            return None;
        }
        last = Some((at, len));
    }
    None
}

/// The save with a new record, stored the way the game stores what does not get smaller.
fn put(d: &[u8], new: &[u8]) -> Vec<u8> {
    let Some(p) = find(d) else { return vec![] };
    let pad = |v: &mut Vec<u8>| v.resize(v.len().next_multiple_of(4), 0);
    let mut out = d[..p.start].to_vec();
    out.extend(new);
    pad(&mut out);
    out.extend(&d[p.end.next_multiple_of(4).min(p.dir)..p.dir]);
    pad(&mut out);
    let dir = out.len();
    out.extend(&d[p.dir..]);
    let entry = dir + p.entry - p.dir;
    out[entry + 5] &= !LZW;
    out[entry + 6..entry + 9].copy_from_slice(&(new.len() as u32).to_le_bytes()[..3]);
    out[0x7C..0x80].copy_from_slice(&(dir as u32).to_le_bytes());
    out
}

pub fn looks(d: &[u8]) -> bool {
    find(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let old = find(d).and_then(|p| record(d, &p)).ok_or("this save could not be read")?;
    let less = earlier(&old);
    let mut b = Builder::new(&old);
    let name: String = old[..20].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
    b.info(&["Hacker", "Name"], name);
    b.ranged(&["Hacker", "Health"], 0x9C, Kind::U8, 1, 255);
    b.ranged(&["Hacker", "Energy"], 0xAC, Kind::U8, 0, 255);
    b.ranged(&["Hacker", "Cyberspace integrity"], 0x9D, Kind::U8, 0, 255);
    for (i, kind) in ["Combat", "Mission", "Puzzles", "Cyberspace"].into_iter().enumerate() {
        // Mission level 3 puts a time limit on the whole game, so it is neither set nor lifted.
        if i == 1 && old[0x16] > 2 || old[0x15 + i] > 3 {
            b.info(&["Difficulty", kind], old[0x15 + i]);
        } else {
            b.ranged(&["Difficulty", kind], 0x15 + i, Kind::U8, 0, if i == 1 { 2 } else { 3 });
        }
    }
    for (group, names, at) in [("Ammo clips", &AMMO[..], 0x32B), ("Patches", &PATCHES[..], 0x349), ("Explosives", &EXPLOSIVES[..], 0x350)] {
        let at = at - less;
        for (i, name) in names.iter().enumerate() {
            if i64::from(old[at + i]) <= MOST {
                b.ranged(&[group, name], at + i, Kind::U8, 0, MOST);
            } else {
                b.info(&[group, name], old[at + i]);
            }
        }
    }
    for (i, name) in HARDWARE.iter().enumerate() {
        let version = old[0x309 - less + i];
        if version > 0 {
            b.info(&["Hardware", name], version);
        }
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(d: &[u8]) -> Vec<u8> {
        let mut words: Vec<u32> = d.iter().map(|&b| u32::from(b)).collect();
        words.push(0x3FFF);
        let mut out = vec![0; (words.len() * 14).div_ceil(8)];
        for (i, bit) in words.iter().enumerate().flat_map(|(i, w)| (0..14).map(move |k| (i * 14 + k, w >> (13 - k) & 1))) {
            out[i / 8] |= (bit as u8) << (7 - i % 8);
        }
        out
    }

    fn save(packed: bool, size: usize) -> Vec<u8> {
        let mut r = vec![0; size];
        let less = RECORDS[0] - size;
        r[..6].copy_from_slice(b"Player");
        r[0x15..0x19].copy_from_slice(&[2, 2, 1, 3]);
        r[0x39] = 4;
        r[0x76] = 6;
        r[0x9C] = 159;
        r[0xAC] = 200;
        r[0x32B - less] = 12;
        r[0x34C - less] = 3;
        r[0x309 - less] = 1;
        for i in 0..7 {
            r[TIMERS - less + 2 * i] = 70;
        }
        let parts = [(0x0FA0u16, 0u8, 30, vec![7; 30]), (PLAYER_ID, u8::from(packed), size, if packed { pack(&r) } else { r }), (0x0FA2, 0, 5, vec![9; 5])];
        let mut d = MAGIC.to_vec();
        d.push(0x1A);
        d.resize(0x80, 0);
        let mut dir = vec![3, 0, 0x80, 0, 0, 0];
        for (id, flags, size, body) in &parts {
            dir.extend(id.to_le_bytes());
            dir.extend(&(*size as u32).to_le_bytes()[..3]);
            dir.push(*flags);
            dir.extend(&(body.len() as u32).to_le_bytes()[..3]);
            dir.push(0x30);
            d.extend(body);
            d.resize(d.len().next_multiple_of(4), 0);
        }
        let at = d.len() as u32;
        d[0x7C..0x80].copy_from_slice(&at.to_le_bytes());
        d.extend(dir);
        d
    }

    #[test]
    fn edits_the_hacker() {
        for (packed, size) in [(true, RECORDS[0]), (false, RECORDS[0]), (true, RECORDS[1]), (false, RECORDS[1])] {
            let d = save(packed, size);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Hacker"]["Health"], 159);
            assert_eq!(doc.view["Ammo clips"]["Standard rounds (ML-41)"], 12);
            assert_eq!(doc.view["Patches"]["Medipatch"], 3);
            assert!(doc.set("/Difficulty/Mission", 3.into()).is_err());
            assert!(doc.set("/Ammo clips/Rail clips (MM-76)", 251.into()).is_err());
            for (path, n) in [("/Hacker/Health", 255), ("/Difficulty/Combat", 0), ("/Ammo clips/Rail clips (MM-76)", 40), ("/Explosives/Earth Shakers", 1)] {
                doc.set(path, n.into()).unwrap();
            }
            let new = doc.to_bytes().unwrap();
            assert_eq!(parse(&new).unwrap().view, doc.view);
            // The entry after the player's is still found where the sizes put it.
            let dir = number(&new, 0x7C, 4).unwrap();
            assert_eq!(new[dir - 8..dir], [9, 9, 9, 9, 9, 0, 0, 0]);
        }
    }

    #[test]
    fn unpacks_repeats() {
        let words = [65u32, 66, 256, 258, 0x3FFE, 67, 256, 0x3FFF];
        let mut out = vec![0u8; 15];
        for (i, bit) in words.iter().enumerate().flat_map(|(i, w)| (0..14).map(move |k| (i * 14 + k, w >> (13 - k) & 1))) {
            out[i / 8] |= (bit as u8) << (7 - i % 8);
        }
        assert_eq!(unpack(&out, 100).unwrap(), b"ABABABACCC");
        assert_eq!(unpack(&out, 9), None);
        assert_eq!(unpack(&out[..12], 100), None);
    }

    #[test]
    fn damaged_saves_never_crash() {
        let d = save(true, RECORDS[1]);
        for i in 0..d.len() {
            let mut bad = d.clone();
            bad[i] ^= 0xFF;
            for d in [&bad[..], &d[..i]] {
                if let Ok(mut doc) = parse(d) {
                    let _ = doc.set("/Hacker/Energy", 1.into());
                    let _ = doc.to_bytes();
                }
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(true, RECORDS[1]), 30);
    }
}
