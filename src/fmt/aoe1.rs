//! Age of Empires and The Rise of Rome saves (`.gam`, `.gmx`): the whole file is one deflate
//! stream, as in Age of Empires II. Unpacked, each player is a name with its length in front, a
//! count of numbers (56, or 58 in The Rise of Rome), then the numbers, which start with food,
//! wood, stone and gold.

use super::fields::{unique, Builder, Checksum, Kind};
use super::zlib::{deflate, inflate_up_to};
use crate::tree::TreeDoc;

pub const KIND: &str = "Age of Empires save";

const VERSION: &[u8] = b"VER 8.6\0";
const MOST_UNPACKED: usize = 200 << 20;
const MOST: i64 = 999_999;
const COUNTS: [u16; 2] = [56, 58];
const LONGEST_NAME: usize = 64;
/// The world's own and eight players; a save with far more is damaged.
const MOST_PLAYERS: usize = 32;
const RESOURCES: [&str; 4] = ["Food", "Wood", "Stone", "Gold"];

pub fn looks(d: &[u8]) -> bool {
    let mut start = [0; 8];
    d.len() > 1000 && std::io::Read::read_exact(&mut flate2::read::DeflateDecoder::new(d), &mut start).is_ok() && start == VERSION
}

struct Player {
    name: String,
    at: usize,
}

/// Every player, the world's own (Gaia) first. All of a save's players have the same count.
fn players(d: &[u8]) -> Vec<Player> {
    let mut out = vec![];
    let mut count = None;
    for at in memchr::memchr_iter(0, d) {
        if out.len() >= MOST_PLAYERS {
            break;
        }
        let Some(n) = d.get(at + 1..at + 3).map(|b| u16::from_le_bytes([b[0], b[1]])).filter(|n| COUNTS.contains(n)) else { continue };
        if count.is_some_and(|c| c != n) || d.len() < at + 3 + 4 * usize::from(n) {
            continue;
        }
        let name = (1..=LONGEST_NAME).find_map(|len| {
            let from = at.checked_sub(len)?;
            let stored = u16::from_le_bytes(d.get(from.checked_sub(2)?..from)?.try_into().ok()?);
            (usize::from(stored) == len + 1).then(|| &d[from..at])
        });
        let Some(name) = name.filter(|n| n.iter().all(|c| *c >= b' ' && *c != 0x7F)) else { continue };
        if !(0..4).all(|i| (0.0..=1e7).contains(&f32::from_le_bytes(d[at + 3 + 4 * i..at + 7 + 4 * i].try_into().unwrap()))) {
            continue;
        }
        if out.is_empty() && !name.eq_ignore_ascii_case(b"gaia") {
            continue;
        }
        count = Some(n);
        // The game writes names in the Windows code page; its letters past ASCII are Latin-1's.
        out.push(Player { name: name.iter().map(|c| char::from(*c)).collect(), at: at + 3 });
    }
    out
}

fn put(_: &[u8], inner: &[u8]) -> Vec<u8> {
    deflate(inner, 6)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = inflate_up_to(d, MOST_UNPACKED).ok_or(problem!(Damaged))?;
    if !inner.starts_with(VERSION) {
        return Err(problem!(OtherFile, "not an Age of Empires save").into());
    }
    let players = players(&inner);
    if players.len() < 2 {
        return Err(problem!(NoPlayer, "no players").into());
    }
    let mut b = Builder::new(&inner);
    let mut seen = vec![];
    for p in &players[1..] {
        let row = unique(&mut seen, &p.name);
        for (i, name) in RESOURCES.iter().enumerate() {
            b.ranged(&["Players", &row, name], p.at + 4 * i, Kind::F32, 0, MOST);
        }
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn player(name: &[u8], count: u16, first: [f32; 4]) -> Vec<u8> {
        let mut d = (name.len() as u16 + 1).to_le_bytes().to_vec();
        d.extend(name);
        d.push(0);
        d.extend(count.to_le_bytes());
        d.extend(first.iter().flat_map(|n| n.to_le_bytes()));
        d.resize(d.len() + 4 * (usize::from(count) - 4), 0);
        d
    }

    fn save(count: u16) -> Vec<u8> {
        let noise: Vec<u8> = (0..3000u32).map(|i| (i.wrapping_mul(i) >> 5) as u8 | 0x80).collect();
        let body = [
            VERSION.to_vec(),
            noise.clone(),
            player(b"GAIA", count, [0.0; 4]),
            noise.clone(),
            player(b"Player", count, [200.5, 400.0, 0.0, 100.0]),
            noise,
            player(b"Pomp\xe9e", count, [1000.0, 2000.0, 300.0, 4000.0]),
        ]
        .concat();
        deflate(&body, 6)
    }

    #[test]
    fn changes_resources() {
        for count in COUNTS {
            let d = save(count);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Players"]["Player"], json!({"Food": 200.5, "Wood": 400.0, "Stone": 0.0, "Gold": 100.0}));
            doc.set("/Players/Pompée/Gold", json!(5000)).unwrap();
            assert!(doc.set("/Players/Player/Gold", json!(-5)).is_err());
            let new = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(new.view["Players"]["Pompée"]["Gold"], json!(5000.0));
            assert_eq!(new.view["Players"]["Player"]["Gold"], json!(100.0));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &save(58), 30);
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save(56);
        assert!(!looks(VERSION));
        for n in (0..d.len()).step_by(53) {
            assert!(!looks(&d[..n]) || parse(&d[..n]).is_err());
        }
        assert!(parse(&deflate(b"VER 8.6\0 and nothing else", 6)).is_err());
        assert!(parse(&deflate(b"VER 9.4\0\x05\0GAIA\0\x38\0", 6)).is_err());
    }
}
