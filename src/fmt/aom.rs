//! Age of Mythology and The Titans saves (`.sav`, `.svx`): `l33t`, the unpacked size, then one
//! zlib stream. Unpacked, each player is a block tagged `BP` with its length, holding the
//! player's number and name. In it, four amounts (gold, wood, food, favor) follow a count of 4
//! and come before their total, and the same shape right after them holds each amount's limit:
//! -1 for none, and the favor limit (100, or 200 with some gods).

use super::bytes::{le32, size_at};
use super::fields::{unique, Builder, Checksum, Kind};
use super::zlib::{unzlib_up_to, zlib};
use crate::tree::TreeDoc;

pub const KIND: &str = "Age of Mythology save";

const MAGIC: &[u8] = b"l33t";
const MOST_UNPACKED: usize = 400 << 20;
/// The highest in public saves.
const MOST: i64 = 100_149;
const LONGEST_NAME: usize = 64;
/// The game has at most 12 players besides the world's own.
const MOST_PLAYERS: usize = 32;
/// The count of 4, then three amounts without a limit.
const LIMITS: [u8; 16] = [4, 0, 0, 0, 0, 0, 0x80, 0xBF, 0, 0, 0x80, 0xBF, 0, 0, 0x80, 0xBF];

pub fn looks(d: &[u8]) -> bool {
    d.len() > 100 && d.starts_with(MAGIC) && d[8] == 0x78
}

struct Player {
    name: String,
    /// Where gold is; wood, food, favor and their total follow.
    at: usize,
    favor_limit: f32,
}

fn f32_at(d: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}

/// Every player but the world's own (number 0), in file order.
fn players(d: &[u8]) -> Vec<Player> {
    let mut out = vec![];
    // Found once for the whole file, so a block only looks up the first limits inside it.
    let all_limits: Vec<usize> = memchr::memmem::find_iter(d, &LIMITS).collect();
    for tag in memchr::memmem::find_iter(d, b"BP") {
        if out.len() >= MOST_PLAYERS {
            break;
        }
        let (Some(len), Some(number), Some(chars)) = (size_at(d, tag + 2), size_at(d, tag + 10), size_at(d, tag + 14)) else { continue };
        let name_at = tag + 18;
        let Some(end) = tag.checked_add(6).and_then(|n| n.checked_add(len)).filter(|&e| e <= d.len()) else { continue };
        if number == 0 || number > 16 || !(1..=LONGEST_NAME).contains(&chars) || name_at + 2 * chars > end {
            continue;
        }
        let units: Vec<u16> = d[name_at..name_at + 2 * chars].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let Ok(name) = String::from_utf16(&units) else { continue };
        if name.chars().any(char::is_control) {
            continue;
        }
        let Some(&limits) = all_limits.get(all_limits.partition_point(|&l| l < name_at)).filter(|&&l| l + LIMITS.len() <= end) else { continue };
        let Some(at) = limits.checked_sub(20).filter(|&a| a >= name_at + 4 && le32(d, a - 4) == 4 && limits + 24 <= end) else { continue };
        let amounts: Vec<f32> = (0..5).map(|i| f32_at(d, at + 4 * i)).collect();
        let total: f32 = amounts[..4].iter().sum();
        if !amounts.iter().all(|v| v.is_finite()) || (total - amounts[4]).abs() > 0.01 + amounts[4].abs() * 1e-4 {
            continue;
        }
        out.push(Player { name, at, favor_limit: f32_at(d, limits + 16) });
    }
    out
}

/// Puts back the total after the four amounts of every player whose amounts changed.
fn totals(new: &mut Vec<u8>, old: &[u8]) {
    for p in players(old) {
        let changed = |i: usize| new[p.at + 4 * i..p.at + 4 * i + 4] != old[p.at + 4 * i..p.at + 4 * i + 4];
        if (0..4).any(changed) {
            let total: f32 = (0..4).map(|i| f32_at(new, p.at + 4 * i)).sum();
            new[p.at + 16..p.at + 20].copy_from_slice(&total.to_le_bytes());
        }
    }
}

fn put(_: &[u8], inner: &[u8]) -> Vec<u8> {
    [MAGIC, &(inner.len() as u32).to_le_bytes(), &zlib(inner, 6)].concat()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not an Age of Mythology save".into());
    }
    let inner = unzlib_up_to(&d[8..], MOST_UNPACKED).ok_or("the save is damaged")?;
    let players = players(&inner);
    if players.is_empty() {
        return Err("no players".into());
    }
    let mut b = Builder::new(&inner);
    let mut seen = vec![];
    for p in &players {
        let row = unique(&mut seen, &p.name);
        b.ranged(&["Players", &row, "Food"], p.at + 8, Kind::F32, 0, MOST);
        b.ranged(&["Players", &row, "Wood"], p.at + 4, Kind::F32, 0, MOST);
        b.ranged(&["Players", &row, "Gold"], p.at, Kind::F32, 0, MOST);
        if (1.0..=10_000.0).contains(&p.favor_limit) {
            b.ranged(&["Players", &row, "Favor"], p.at + 12, Kind::F32, 0, p.favor_limit as i64);
        }
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::Against(totals)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn player(number: u32, name: &str, amounts: [f32; 4], favor_limit: f32) -> Vec<u8> {
        let units: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut body = [0x3Fu32.to_le_bytes(), number.to_le_bytes(), (units.len() as u32 / 2).to_le_bytes()].concat();
        body.extend(&units);
        body.extend([7u8; 40]);
        body.extend(4u32.to_le_bytes());
        body.extend(amounts.iter().chain([&amounts.iter().sum::<f32>()]).flat_map(|v| v.to_le_bytes()));
        body.extend(4u32.to_le_bytes());
        body.extend([-1f32, -1.0, -1.0, favor_limit, favor_limit - 3.0].iter().flat_map(|v| v.to_le_bytes()));
        body.extend([9u8; 30]);
        [&b"BP"[..], &(body.len() as u32).to_le_bytes(), &body].concat()
    }

    fn save() -> Vec<u8> {
        let inner = [
            b"BG\0\0".to_vec(),
            player(0, "Mother Nature", [100.0, 300.0, 250.0, 0.0], 100.0),
            player(1, "Arkantos", [860.0, 810.0, 905.0, 25.5], 100.0),
            player(2, "Pirates", [200.0, 0.0, 200.0, 0.0], 200.0),
        ]
        .concat();
        put(&[], &inner)
    }

    #[test]
    fn changes_resources_and_their_total() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Players"]["Arkantos"], json!({"Food": 905.0, "Wood": 810.0, "Gold": 860.0, "Favor": 25.5}));
        assert!(doc.view["Players"].get("Mother Nature").is_none());
        doc.set("/Players/Arkantos/Gold", json!(5000)).unwrap();
        assert!(doc.set("/Players/Arkantos/Favor", json!(150)).is_err());
        doc.set("/Players/Pirates/Favor", json!(150)).unwrap();
        let out = doc.to_bytes().unwrap();
        let new = parse(&out).unwrap();
        assert_eq!(new.view["Players"]["Arkantos"]["Gold"], json!(5000.0));
        assert_eq!(new.view["Players"]["Pirates"]["Favor"], json!(150.0));
        let inner = unzlib_up_to(&out[8..], MOST_UNPACKED).unwrap();
        assert_eq!(players(&inner).iter().map(|p| f32_at(&inner, p.at + 16)).collect::<Vec<_>>(), [6740.5, 550.0]);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &save(), 30);
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save();
        for n in (0..d.len()).step_by(17) {
            assert!(parse(&d[..n]).is_err());
        }
        assert!(parse(&put(&[], b"BG and nothing else")).is_err());
    }
}
