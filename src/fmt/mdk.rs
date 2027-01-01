//! MDK (`<name>.SAV`): the file's length, the sum of all bytes after it, then `SAVE` and parts
//! with a four-letter name, hidden under a running key. A save made during a level has a `PLAY`
//! part, which repeats the player's health.

use super::bytes::{le32, le32_or_0, put32};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "MDK save";
const SUMMED: usize = 8;
/// The key's first value and its step; what follows is hidden.
const KEY: usize = 16;
const HIDDEN: usize = 18;
const MOST_HEALTH: i64 = 150;
/// Within the `GAME` part. The state is 6 when the next level is one of the middle ones.
const BETWEEN: u32 = 6;
const LEVEL: usize = 4;
const HEALTH: usize = 12;

pub fn looks(d: &[u8]) -> bool {
    d.len() > HIDDEN + 8 && d[8..16] == *b"SAVE\x02\0\0\0" && le32(d, 0) as usize == d.len()
}

/// Hides or uncovers the parts.
fn turn(d: &mut [u8]) {
    let (first, step) = (d[KEY], d[KEY + 1]);
    for (i, b) in d[HIDDEN..].iter_mut().enumerate() {
        *b ^= first.wrapping_add(step.wrapping_mul(i as u8));
    }
}

fn sum(d: &[u8]) -> u32 {
    d[SUMMED..].iter().fold(0, |n, &b| n.wrapping_add(b.into()))
}

fn pack(d: &mut Vec<u8>) {
    turn(d);
    let n = sum(d);
    put32(d, 4, n);
}

/// Where the data of the part `name` starts, if it holds `size` bytes.
fn part(d: &[u8], name: &[u8; 4], size: usize) -> Option<usize> {
    let mut at = HIDDEN;
    while at + 8 <= d.len() {
        let (tag, len) = (&d[at..at + 4], le32_or_0(d, at + 4) as usize);
        at += 8;
        if len > d.len() - at {
            return None;
        }
        if tag == name {
            return (len >= size).then_some(at);
        }
        at += len;
    }
    None
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    if !looks(file) {
        return Err(problem!(OtherFile, "not an MDK save").into());
    }
    if le32(file, 4) != sum(file) {
        return Err(problem!(Checksum, "the checksum of this save is wrong; it may be damaged").into());
    }
    let mut d = file.to_vec();
    turn(&mut d);
    let game = part(&d, b"GAME", 24).ok_or(problem!(NoPlayer, "the player is missing from this save"))?;
    let mut b = Builder::new(&d);
    b.ranged(&["Player", "Health"], game + HEALTH, Kind::I32, 1, MOST_HEALTH);
    if let Some(running) = part(&d, b"PLAY", 4) {
        b.mirror(&["Player", "Health"], running);
        b.info(&["Player", "Level"], u64::from(le32(&d, game + LEVEL)) + 1);
    } else if le32(&d, game) == BETWEEN {
        b.bits(&["Player", tx("Next level")], game + LEVEL, Kind::U8, 0, 8, 1, 2, 5);
    }
    Ok(b.finish(KIND, Checksum::Repack(pack)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn save(playing: bool) -> Vec<u8> {
        let mut d = b"\0\0\0\0\0\0\0\0SAVE\x02\0\0\0\x35\x0b".to_vec();
        let mut add = |name: &[u8], data: &[u32]| {
            d.extend(name);
            d.extend((data.len() as u32 * 4).to_le_bytes());
            d.extend(data.iter().flat_map(|v| v.to_le_bytes()));
        };
        add(b"THMB", &[0; 40]);
        add(b"GAME", &[BETWEEN, 2, 0x0055_0000, 84, 0, 0]);
        if playing {
            add(b"PLAY", &[84, 7]);
        }
        add(b"SEND", &[]);
        let len = d.len() as u32;
        put32(&mut d, 0, len);
        pack(&mut d);
        d
    }

    pub fn sample() -> Vec<u8> {
        save(false)
    }

    #[test]
    fn health_and_the_next_level_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Player/Next level"), Some(&3.into()));
        doc.set("/Player/Next level", 5.into()).unwrap();
        doc.set("/Player/Health", 150.into()).unwrap();
        let new = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(new.view, doc.view);
    }

    #[test]
    fn both_copies_of_the_health_change() {
        let d = save(true);
        let mut doc = parse(&d).unwrap();
        doc.set("/Player/Health", 100.into()).unwrap();
        let mut out = doc.to_bytes().unwrap();
        assert_eq!(le32(&out, 4), sum(&out));
        turn(&mut out);
        assert_eq!(le32(&out, part(&out, b"PLAY", 4).unwrap()), 100);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
