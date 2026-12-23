//! StarCraft and Brood War saves (`.sng`, `.snx`): a page of text, then sections. A section is a
//! checksum, a number of blocks and the blocks, each packed on its own, or as it is when that is
//! no shorter. The first section says what the game was, the second who plays, and the third is
//! the state of the game, which starts with everyone's minerals and gas.

use super::fields::{Builder, Checksum, Kind};
use super::implode::{explode, implode};
use crate::tree::TreeDoc;

pub const KIND: &str = "StarCraft save";

const BLOCK: usize = 8192;
const PLAYERS: usize = 12 * 36;
const STATE: usize = 96_000;
const MOST: i64 = 1_000_000;
const RACES: [&str; 3] = ["Zerg", "Terran", "Protoss"];

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// The checksum here is a CRC-32 without the last step, which turns all its bits over.
fn sum(d: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(d);
    !c.sum()
}

/// The section at `at`, which holds `size` bytes, and where it ends.
fn section(d: &[u8], at: usize, size: usize) -> Option<(Vec<u8>, usize)> {
    if u32_at(d, at + 4)? != size.div_ceil(BLOCK) {
        return None;
    }
    let mut out = vec![];
    let mut from = at + 8;
    while out.len() < size {
        let whole = (size - out.len()).min(BLOCK);
        let len = u32_at(d, from)?;
        let block = d.get(from + 4..(from + 4).checked_add(len)?)?;
        if len == whole {
            out.extend(block);
        } else {
            out.extend(explode(block, whole).filter(|b| b.len() == whole)?);
        }
        from += 4 + len;
    }
    (u32_at(d, at)? == sum(&out) as usize).then_some((out, from))
}

/// What the save says about the players, the state, and where the state is in the file.
fn sections(d: &[u8]) -> Option<(Vec<u8>, Vec<u8>, usize, usize)> {
    let page = d.get(..1024.min(d.len()))?;
    if !page.starts_with(b"********") || super::find_bytes(page, b"** Starcraft v").is_none() {
        return None;
    }
    let first = memchr::memchr(0x1A, page)? + 5;
    let (_, second) = section(d, first, 181)?;
    let (players, third) = section(d, second, PLAYERS)?;
    let (state, end) = section(d, third, STATE)?;
    Some((players, state, third, end))
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some((_, _, at, end)) = sections(outer) else { return outer.to_vec() };
    let mut new = sum(inner).to_le_bytes().to_vec();
    new.extend((STATE.div_ceil(BLOCK) as u32).to_le_bytes());
    for part in inner.chunks(BLOCK) {
        let packed = implode(part);
        let bytes = if packed.len() < part.len() { &packed[..] } else { part };
        new.extend((bytes.len() as u32).to_le_bytes());
        new.extend(bytes);
    }
    [&outer[..at], &new, &outer[end..]].concat()
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let (players, state, ..) = sections(d)?;
    let mut b = Builder::new(&state);
    for i in 0..8 {
        let p = &players[36 * i..36 * (i + 1)];
        // 1 is the computer, 2 a person, 3 someone to rescue.
        if !(1..=3).contains(&p[8]) {
            continue;
        }
        let row = format!("Player {}", i + 1);
        let name: String = p[11..].iter().take_while(|c| **c != 0).map(|c| char::from(*c)).filter(|c| !c.is_control()).collect();
        b.info(&["Players", &row, "Name"], name);
        b.info(&["Players", &row, "Race"], RACES.get(usize::from(p[9])).copied().unwrap_or(""));
        for (label, at) in [("Minerals", 4 * i), ("Gas", 48 + 4 * i)] {
            b.ranged(&["Players", &row, label], at, Kind::I32, 0, MOST)?;
        }
    }
    if b.is_empty() {
        return None;
    }
    b.inside(d, put);
    Some(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pack(d: &[u8]) -> Vec<u8> {
        let mut out = [sum(d).to_le_bytes(), (d.len().div_ceil(BLOCK) as u32).to_le_bytes()].concat();
        for part in d.chunks(BLOCK) {
            let packed = implode(part);
            let bytes = if packed.len() < part.len() { &packed[..] } else { part };
            out.extend((bytes.len() as u32).to_le_bytes());
            out.extend(bytes);
        }
        out
    }

    fn save() -> Vec<u8> {
        let mut players = vec![0; PLAYERS];
        for (i, (kind, race, name)) in [(2, 1, "Player"), (0, 0, ""), (1, 0, "Tiamat Brood")].into_iter().enumerate() {
            players[36 * i + 8] = kind;
            players[36 * i + 9] = race;
            players[36 * i + 11..][..name.len()].copy_from_slice(name.as_bytes());
        }
        let mut state: Vec<u8> = (0..STATE as u32).map(|i| (i.wrapping_mul(i) >> 9) as u8).collect();
        for (at, n) in [(0, 66u32), (8, 5000), (48, 7), (56, 80)] {
            state[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        let page = b"****************\r\n** Starcraft v1.00\r\n** Single Player Save Format ver 105.0 \r\n\x1A\0\0\x69\0";
        [&page[..], &pack(&[1; 181]), &pack(&players), &pack(&state), &[0, 0, 0, 0, 9, 9, 9]].concat()
    }

    #[test]
    fn changes_minerals_and_gas() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(
            doc.view["Players"],
            json!({"Player 1": {"Name": "Player", "Race": "Terran", "Minerals": 66, "Gas": 7}, "Player 3": {"Name": "Tiamat Brood", "Race": "Zerg", "Minerals": 5000, "Gas": 80}})
        );
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Players/Player 1/Minerals", json!(9000)).unwrap();
        assert!(doc.set("/Players/Player 1/Gas", json!(-1)).is_err());
        let new = doc.to_bytes().unwrap();
        let back = parse(&new).unwrap();
        assert_eq!(back.view["Players"]["Player 1"]["Minerals"], json!(9000));
        assert_eq!(&new[new.len() - 7..], &d[d.len() - 7..]);
    }

    #[test]
    fn leaves_damaged_files_alone() {
        let d = save();
        let mut bad = d.clone();
        let at = d.len() - 2000;
        bad[at] ^= 0x10;
        assert!(parse(&bad).is_none());
        for n in (0..d.len()).step_by(97) {
            assert!(n + 7 >= d.len() || parse(&d[..n]).is_none());
        }
    }
}
