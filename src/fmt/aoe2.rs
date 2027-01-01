//! Age of Empires II saves (`.gam`, `.gax`, `.aoe2spgame`): the whole file is one deflate stream.
//! Unpacked, each player is a name followed by a long list of numbers that starts with food, wood,
//! stone and gold. The layout comes from aoc-mgz (MIT, by happyleavesaoc).

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind, unique, OPEN};
use super::zlib::{deflate, inflate_up_to};
use crate::tree::TreeDoc;

pub const KIND: &str = "Age of Empires II save";
pub const KIND_DE: &str = "Age of Empires II: Definitive Edition save";

/// The Age of Kings, then The Conquerors and everything after it.
const VERSIONS: [&[u8]; 2] = [b"VER 9.3\0", b"VER 9.4\0"];
const MOST_UNPACKED: usize = 400 << 20;
const MOST: i64 = OPEN;
/// How many numbers a player has: 189 in The Age of Kings, 198 in The Conquerors, more later.
const NUMBERS: std::ops::RangeInclusive<u32> = 189..=2000;
const CLASSIC: u32 = 198;
const LONGEST_NAME: usize = 64;
const RESOURCES: [&str; 4] = ["Food", "Wood", "Stone", "Gold"];

pub fn looks(d: &[u8]) -> bool {
    let mut start = [0; 8];
    d.len() > 1000 && std::io::Read::read_exact(&mut flate2::read::DeflateDecoder::new(d), &mut start).is_ok() && VERSIONS.contains(&&start[..])
}

struct Player {
    name: String,
    at: usize,
    numbers: u32,
}

/// Every player, the world's own (Gaia) first.
fn players(d: &[u8]) -> Vec<Player> {
    let mut out: Vec<Player> = vec![];
    // The end of the name, a mark, how many numbers there are and a second mark.
    for at in memchr::memmem::find_iter(d, b"\0\x16") {
        let Some(numbers) = u32_at(d, at + 2).filter(|n| NUMBERS.contains(n) && d.get(at + 6) == Some(&0x21)) else { continue };
        if out.first().is_some_and(|p| p.numbers != numbers) || d.len() < at + 7 + 4 * numbers as usize {
            continue;
        }
        let name = (1..=LONGEST_NAME).find_map(|n| {
            let from = at.checked_sub(n)?;
            let len = u16::from_le_bytes(d.get(from.checked_sub(2)?..from)?.try_into().ok()?);
            (usize::from(len) == n + 1).then(|| &d[from..at])
        });
        let Some(name) = name.filter(|n| n.iter().all(|c| *c >= b' ')) else { continue };
        let name = std::str::from_utf8(name).map_or_else(|_| name.iter().map(|c| char::from(*c)).collect(), str::to_owned);
        out.push(Player { name, at: at + 7, numbers });
    }
    out
}

fn put(_: &[u8], inner: &[u8]) -> Vec<u8> {
    deflate(inner, 6)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = inflate_up_to(d, MOST_UNPACKED).ok_or(problem!(Damaged))?;
    let players = players(&inner);
    if !players.first().is_some_and(|p| p.name.eq_ignore_ascii_case("gaia")) {
        return Err(problem!(NoPlayer, "no players").into());
    }
    let kind = if players[0].numbers > CLASSIC { KIND_DE } else { KIND };
    let mut b = Builder::new(&inner);
    let mut seen = vec![];
    for p in &players[1..] {
        let row = unique(&mut seen, &p.name);
        for (i, name) in RESOURCES.iter().enumerate() {
            b.ranged(&["Players", &row, name], p.at + 4 * i, Kind::F32, 0, MOST);
        }
    }
    if b.is_empty() {
        return Err(problem!(NoPlayer, "no players").into());
    }
    b.inside(d, put);
    Ok(b.finish(kind, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn player(name: &str, numbers: u32, first: [f32; 5]) -> Vec<u8> {
        let mut d = (name.len() as u16 + 1).to_le_bytes().to_vec();
        d.extend(name.as_bytes());
        d.extend(b"\0\x16");
        d.extend(numbers.to_le_bytes());
        d.push(0x21);
        d.extend(first.iter().flat_map(|n| n.to_le_bytes()));
        d.resize(d.len() + 4 * (numbers as usize - 5), 0);
        d
    }

    fn save(numbers: u32) -> Vec<u8> {
        let noise: Vec<u8> = (0..3000u32).map(|i| (i.wrapping_mul(i) >> 5) as u8 | 0x80).collect();
        let body = [
            b"VER 9.4\0".to_vec(),
            noise.clone(),
            player("Gaia", numbers, [0.0; 5]),
            noise.clone(),
            player("Player", numbers, [200.5, 400.0, 0.0, 100.0, 12.0]),
            noise,
            player("Player", numbers, [1000.0, 2000.0, 300.0, 4000.0, 75.0]),
        ]
        .concat();
        deflate(&body, 6)
    }

    #[test]
    fn changes_resources() {
        for (numbers, kind) in [(198, KIND), (601, KIND_DE)] {
            let d = save(numbers);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, kind);
            assert_eq!(doc.to_bytes().unwrap(), d);
            crate::edit_fuzz::edits_hold("sample", &d, 30);
            assert_eq!(doc.view["Players"]["Player"], json!({"Food": 200.5, "Wood": 400.0, "Stone": 0.0, "Gold": 100.0}));
            doc.set("/Players/Player/Gold", json!(5000)).unwrap();
            assert!(doc.set("/Players/Player/Gold", json!(-5)).is_err());
            let new = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(new.view["Players"]["Player"]["Gold"], json!(5000.0));
            assert_eq!(new.view["Players"]["Player (2)"]["Gold"], json!(4000.0));
        }
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save(301);
        assert!(!looks(b"VER 9.4\0"));
        for n in (0..d.len()).step_by(53) {
            assert!(!looks(&d[..n]) || parse(&d[..n]).is_err());
        }
        assert!(parse(&deflate(b"VER 9.4\0 and nothing else", 6)).is_err());
    }
}
