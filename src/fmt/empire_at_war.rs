//! Star Wars: Empire at War and Forces of Corruption saves (`*.PetroglyphEaWSave`,
//! `*.PetroglyphFoCSave`): a head for the Windows game library with a picture, then chunks (a u32
//! number, a u32 size whose top bit says that there are chunks inside). The players come first in
//! chunk 0x3EA, each with its values in small records (a u8 number, a u8 size).

use super::bytes::{le32, size_at};
use super::fields::{read, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Star Wars: Empire at War save";

const PLAYERS: u32 = 0x3EA;
const PLAYER: u32 = 1;
const VALUES: u32 = 0;

/// What is in a chunk: its number, where it starts and where it ends.
fn chunk(d: &[u8], at: usize, end: usize) -> Option<(u32, usize, usize)> {
    if at.checked_add(8)? > end {
        return None;
    }
    let to = at + 8 + (le32(d, at + 4) & 0x7FFF_FFFF) as usize;
    (to <= end).then_some((le32(d, at), at + 8, to))
}

/// The small records of a player: number, place, size.
fn values(d: &[u8], mut at: usize, end: usize) -> Option<Vec<(u8, usize, usize)>> {
    let mut all = vec![];
    while at < end {
        let size = usize::from(*d.get(at + 1)?);
        all.push((d[at], at + 2, size));
        at += 2 + size;
    }
    (at == end).then_some(all)
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(b"RGMH\x01\0\0\0") || d.len() < 0x2000 {
        return None;
    }
    // The save itself is behind the head and the picture.
    let mut at = size_at(d, 8)?.checked_add(size_at(d, 0x14)?)?;
    let (_, mut p, end) = loop {
        let c = chunk(d, at, d.len())?;
        if c.0 == PLAYERS {
            break c;
        }
        if !(0x3E8..0x3F8).contains(&c.0) {
            return None;
        }
        at = c.2;
    };
    let mut b = Builder::new(d);
    let mut seen = vec![];
    while let Some((id, from, to)) = chunk(d, p, end) {
        p = to;
        if id != PLAYER {
            continue;
        }
        let (first, v, v_end) = chunk(d, from, to)?;
        if first != VALUES {
            return None;
        }
        let all = values(d, v, v_end)?;
        let find = |n: u8, size: Option<usize>| all.iter().find(|r| r.0 == n && size.is_none_or(|s| r.2 == s)).map(|r| (r.1, r.2));
        let (name, n) = find(0, None)?;
        let name: Vec<u16> = d[name..name + n].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        let (side, n) = find(6, None)?;
        let mut label = String::from_utf16_lossy(&name);
        // Sides the player never meets have no name of their own.
        if label.is_empty() || label.starts_with('[') {
            label = String::from_utf8_lossy(&d[side..side + n]).trim_end_matches('\0').to_string();
        }
        let label = super::fields::unique(&mut seen, &label);
        let (money, _) = find(7, Some(4))?;
        let (most, _) = find(0x2C, Some(4))?;
        let most = read(d, most, Kind::F32, false)?.as_f64().filter(|m| (0.0..1e9).contains(m))?;
        let now = read(d, money, Kind::F32, false)?.as_f64()?;
        if now == 0.0 && most <= 40_000.0 {
            continue;
        }
        b.ranged(&["Factions", &label, "Credits"], money, Kind::F32, 0, most as i64)?;
        b.info(&["Factions", &label, "Most credits"], most as i64);
    }
    (!b.is_empty()).then(|| b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn piece(id: u32, inside: bool, data: &[u8]) -> Vec<u8> {
        [&id.to_le_bytes()[..], &(data.len() as u32 | u32::from(inside) << 31).to_le_bytes(), data].concat()
    }

    fn save() -> Vec<u8> {
        let mut players = piece(0, false, &[1, 2, 3]);
        for (name, side, now, most) in [("Rebellion", "REBEL\0", 49.5f32, 480_000f32), ("Empire", "EMPIRE\0", 29_477.0, 1_080_000.0), ("Ewok", "EWOK\0", 0.0, 40_000.0)] {
            let mut v = vec![0, name.len() as u8 * 2 + 2];
            v.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
            v.extend([6, side.len() as u8]);
            v.extend(side.as_bytes());
            v.extend([7, 4]);
            v.extend(now.to_le_bytes());
            v.extend([0x2C, 4]);
            v.extend(most.to_le_bytes());
            players.extend(piece(1, true, &[piece(0, false, &v), piece(9, false, &[5; 6])].concat()));
        }
        let mut d = b"RGMH\x01\0\0\0".to_vec();
        d.resize(0x2028, 0);
        d[8..10].copy_from_slice(&[0x28, 0x20]);
        d[0x14] = 64;
        d.extend([0x42; 64]);
        d.extend(piece(0x3E8, false, &[7; 20]));
        d.extend(piece(PLAYERS, true, &players));
        d.extend(piece(0x3E9, true, &[]));
        d
    }

    #[test]
    fn changes_credits() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Factions"]["Rebellion"], json!({"Credits": 49.5, "Most credits": 480_000}));
        assert!(doc.view["Factions"].get("Ewok").is_none());
        doc.set("/Factions/Rebellion/Credits", json!(250_000)).unwrap();
        assert!(doc.set("/Factions/Empire/Credits", json!(2_000_000)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view["Factions"]["Rebellion"]["Credits"].as_f64(), Some(250_000.0));
    }

    #[test]
    fn leaves_other_files_alone() {
        assert!(parse(&save()[..0x2100]).is_none());
        let mut d = save();
        d[0] = 0;
        assert!(parse(&d).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
