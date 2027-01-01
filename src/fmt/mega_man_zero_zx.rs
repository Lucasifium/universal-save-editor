//! Mega Man Zero/ZX Legacy Collection (`data.bin`). The file opens with a list of u64 offsets, whose
//! length in bytes is a u64 at 8. Each leads to a named entry: a u32 hash of its name, a u32
//! kind, a u64 length and the data. The data of a cartridge is a CRC-32 with its bits turned over,
//! of everything after itself, a u32, and the cartridge's memory.
//!
//! In that memory a saved mission is what the Game Boy Advance games write: INTI, a u16 sum of
//! its bytes, a u32 length, and the bytes themselves from 16 on. The collection also keeps whole
//! copies of the console's memory for its save points; those have old blocks in them that are
//! left as they are.

use super::fields::{Builder, Checksum, Kind};
use super::sums::crc32;
use crate::tree::TreeDoc;

pub const KIND: &str = "Mega Man Zero/ZX Legacy Collection save";

struct Game {
    name: &'static str,
    hash: u32,
    /// The length of a mission, and where the crystals are, counted from its INTI.
    len: usize,
    crystals: usize,
}

const GAMES: [Game; 3] = [
    Game { name: "Mega Man Zero", hash: 0x777B_38B0, len: 0x170, crystals: 0x12A },
    Game { name: "Mega Man Zero 3", hash: 0x9975_599C, len: 0x250, crystals: 0x21A },
    Game { name: "Mega Man Zero 4", hash: 0x0711_CC3F, len: 0x14C, crystals: 0x102 },
];
/// What is before the bytes of a mission, and what missions are lined up to.
const HEAD: usize = 16;
const STEP: usize = 0x100;

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

fn sum(d: &[u8], at: usize, len: usize) -> u16 {
    d[at + HEAD..at + HEAD + len].iter().fold(0, |s, b| s.wrapping_add(u16::from(*b)))
}

fn stored(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at + 4], d[at + 5]])
}

/// Where the data of each cartridge starts and ends, and the missions in it.
fn cartridges(d: &[u8]) -> Vec<(&'static Game, usize, usize, Vec<usize>)> {
    let read = || {
        let list = u32_at(d, 8).filter(|n| u32_at(d, 0) == Some(0) && (8..=0x400).contains(n) && n % 8 == 0)?;
        let mut out = vec![];
        for i in 0..list / 8 {
            let at = u32_at(d, 16 + i * 8)?;
            let (hash, kind) = (u32_at(d, at)?, u32_at(d, at.checked_add(4)?)?);
            let Some(game) = GAMES.iter().find(|g| g.hash as usize == hash && kind == 12) else { continue };
            let (from, len) = (at + 16, u32_at(d, at + 8)?);
            let end = from.checked_add(len).filter(|e| *e <= d.len() && len > 8)?;
            if u32_at(d, from)? != !crc32(&d[from + 4..end]) as usize {
                return None;
            }
            let fits = |m: &usize| {
                d[*m..].starts_with(b"INTI") && u32_at(d, m + 8) == Some(game.len) && m + HEAD + game.len <= end && sum(d, *m, game.len) == stored(d, *m)
            };
            out.push((game, from, end, (from + 8..end).step_by(STEP).filter(fits).collect()));
        }
        Some(out)
    };
    read().unwrap_or_default()
}

pub fn looks(d: &[u8]) -> bool {
    cartridges(d).iter().any(|c| !c.3.is_empty())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let found = cartridges(d);
    if found.iter().all(|c| c.3.is_empty()) {
        return Err(problem!(OtherFile, "not a Mega Man Zero/ZX Legacy Collection save").into());
    }
    let mut b = Builder::new(d);
    for (game, _, _, missions) in found {
        for (i, at) in missions.iter().enumerate() {
            b.ranged(&[game.name, &format!("Save {}", i + 1), "Energy Crystals"], at + game.crystals, Kind::U16, 0, 9_999);
        }
    }
    Ok(b.finish(KIND, Checksum::Against(fix)))
}

fn fix(d: &mut Vec<u8>, old: &[u8]) {
    for (game, from, end, missions) in cartridges(old) {
        if d[from..end] == old[from..end] {
            continue;
        }
        for at in missions {
            let v = sum(d, at, game.len);
            d[at + 4..at + 6].copy_from_slice(&v.to_le_bytes());
        }
        let crc = !crc32(&d[from + 4..end]);
        d[from..from + 4].copy_from_slice(&crc.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One cartridge of each game, with a mission in its third block.
    fn made() -> Vec<u8> {
        let mut d = vec![0u8; 16 + 8 * GAMES.len()];
        d[4] = 1;
        d[8] = 8 * GAMES.len() as u8;
        for (i, g) in GAMES.iter().enumerate() {
            let at = d.len();
            d[16 + i * 8..20 + i * 8].copy_from_slice(&(at as u32).to_le_bytes());
            let mut data = vec![0u8; 0x1008];
            let m = 8 + 2 * STEP;
            data[m..m + 4].copy_from_slice(b"INTI");
            data[m + 8..m + 12].copy_from_slice(&(g.len as u32).to_le_bytes());
            data[m + g.crystals] = 80;
            data[m + 4] = 80;
            let crc = !crc32(&data[4..]);
            data[..4].copy_from_slice(&crc.to_le_bytes());
            for x in [g.hash, 12, data.len() as u32, 0] {
                d.extend(x.to_le_bytes());
            }
            d.extend(data);
        }
        d
    }

    #[test]
    fn crystals_and_checksums() {
        let d = made();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        for g in &GAMES {
            let v = doc.view.pointer_mut(&format!("/{}/Save 1/Energy Crystals", g.name)).unwrap();
            assert_eq!(*v, 80);
            *v = 9_999.into();
        }
        let new = doc.to_bytes().unwrap();
        assert!(cartridges(&new).iter().filter(|c| c.3.len() == 1).count() == 3);
        assert_eq!(new.iter().zip(&d).filter(|(a, b)| a != b).count(), 3 * 7);
        crate::edit_fuzz::edits_hold(KIND, &d, 30);
    }

    #[test]
    fn damaged_saves_are_left_alone() {
        let d = made();
        for at in [0, 8, 0x30, 0x100, 0x1000] {
            let mut bad = d.clone();
            bad[at] ^= 0x55;
            assert!(!looks(&bad), "{at:#x}");
        }
        assert!(!looks(&d[..0x300]) && !looks(&[]));
    }
}
