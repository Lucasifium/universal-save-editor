//! Anno 1602 (1602 A.D.) `.gam` files.
//!
//! Named blocks one after another, each a name of 16 bytes, a size and its data. The last one,
//! `WIFF`, is the sum of all 32-bit words in the blocks before it. The layout follows the notes
//! of Open1602 (GPL-3.0).

use super::fields::{Builder, Checksum, Kind, unique, OPEN};
use super::pharaoh::u32_at;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Anno 1602 save";

/// One player in `PLAYER4`, and how many of the seven are not traders, pirates or natives.
const PLAYER: usize = 0x430;
const PLAYERS: usize = 4;
const HUMAN: u8 = 0;
const COMPUTER: u8 = 12;
const COLOURS: [&str; 4] = ["Red", "Blue", "Yellow", "White"];
const TREATY: u8 = 3;

/// One city in `STADT4`, and its goods in `KONTOR2`.
const CITY: usize = 0xA8;
const STORE: usize = 0x3EC;
/// The goods in the order of their slots, with the number each slot holds.
const GOODS: [(&str, u16); 23] = [
    ("Iron ore", 2401), ("Gold ore", 2405), ("Wool", 1505), ("Sugar cane", 1511), ("Tobacco", 1507), ("Cattle", 1513),
    ("Grain", 1503), ("Flour", 501), ("Iron", 521), ("Swords", 517), ("Muskets", 529), ("Cannons", 527), ("Food", 1075),
    ("Tobacco products", 525), ("Spices", 1501), ("Cocoa", 1509), ("Alcohol", 519), ("Cloth", 507), ("Clothes", 505),
    ("Jewelry", 533), ("Tools", 515), ("Wood", 2001), ("Bricks", 513),
];

/// The blocks, by name. `None` when they don't fill the file exactly.
fn blocks(d: &[u8]) -> Option<Vec<(&[u8], Range<usize>)>> {
    let (mut at, mut out) = (0, vec![]);
    while at < d.len() {
        let name = d.get(at..at + 16)?.split(|b| *b == 0).next()?;
        let start = at + 20;
        let end = start.checked_add(u32_at(d, at + 16)? as usize)?;
        if name.is_empty() || !name.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_') || end > d.len() {
            return None;
        }
        out.push((name, start..end));
        at = end;
    }
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"INSEL") && blocks(d).is_some_and(|b| b.iter().any(|b| b.0 == b"PLAYER4") && b.last().is_some_and(|b| b.0 == b"WIFF" && b.1.len() == 4))
}

fn sum(d: &[u8], blocks: &[Range<usize>]) -> u32 {
    let words = blocks.iter().flat_map(|r| d[r.clone()].chunks_exact(4));
    words.fold(0u32, |n, w| n.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]])))
}

fn put_sum(out: &mut Vec<u8>) {
    let Some(all) = blocks(out) else { return };
    let (total, parts): (Vec<_>, Vec<_>) = all.into_iter().partition(|b| b.0 == b"WIFF");
    let sum = sum(out, &parts.into_iter().map(|b| b.1).collect::<Vec<_>>()).to_le_bytes();
    if let [(_, total)] = &total[..] {
        let total = total.clone();
        out[total].copy_from_slice(&sum);
    }
}

fn text(d: &[u8]) -> String {
    let s = d.split(|b| *b == 0).next().unwrap_or(d);
    encoding_rs::WINDOWS_1252.decode(s).0.trim().to_string()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = blocks(d).ok_or(problem!(Damaged, "This Anno 1602 save is damaged"))?;
    let find = |name: &str| all.iter().find(|b| b.0 == name.as_bytes()).map(|b| b.1.clone()).unwrap_or(0..0);
    let (players, cities, stores, total) = (find("PLAYER4"), find("STADT4"), find("KONTOR2"), find("WIFF"));
    if players.len() < PLAYERS * PLAYER || total.len() != 4 || d[players.start + 4] != HUMAN {
        return Err(problem!(NoPlayer, "This Anno 1602 save has no player").into());
    }
    let player = |n: usize| players.start + n * PLAYER;
    let mut b = Builder::new(d);
    let name = text(&d[player(0) + 0x3C0..player(0) + 0x400]);
    b.info(&["Player", "Name"], name);
    b.ranged(&["Player", "Money"], player(0), Kind::I32, 0, OPEN);

    let (mut people, mut seen) = (0, vec![]);
    for (n, city) in d[cities].chunks_exact(CITY).enumerate().filter(|(_, c)| c[2] == 0) {
        let store = stores.start + n * STORE;
        // The store names the island and the city it belongs to.
        if store + STORE > stores.end || d[store] != city[0] || d[store + 3] & 15 != city[1] {
            return Err(problem!(Layout, "This Anno 1602 save is laid out in a way this program doesn't know").into());
        }
        let name = unique(&mut seen, &text(&city[0x87..]));
        let living: u32 = (0..5).filter_map(|i| u32_at(city, 0x5C + 4 * i)).fold(0, u32::saturating_add);
        people += u64::from(living);
        b.info(&["Cities", &name, "Inhabitants"], living);
        for (i, (good, id)) in GOODS.iter().enumerate() {
            let slot = store + 0x2C + 20 * i;
            // The stock is 16 bits, and the two bytes after it are always 0.
            if u16::from_le_bytes([d[slot + 16], d[slot + 17]]) == *id && d[slot + 14..slot + 16] == [0, 0] {
                b.ranged(&["Cities", &name, good], slot + 12, Kind::PartsU16(32), 0, OPEN);
            }
        }
    }
    b.info(&["Player", "Inhabitants"], people);
    b.info(&["Player", "Cities"], seen.len());

    for n in 1..PLAYERS {
        let at = player(n);
        let kind = match d[at + 4] {
            HUMAN => "Player",
            COMPUTER => "Computer",
            _ => continue,
        };
        let name = format!("Player {}", n + 1);
        b.info(&["Rivals", &name, "Played by"], kind);
        b.info(&["Rivals", &name, "Color"], COLOURS.get(d[at + 7] as usize).copied().unwrap_or("Unknown"));
        b.ranged(&["Rivals", &name, "Money"], at, Kind::I32, 0, OPEN);
        // Both players keep the treaty.
        for (label, from) in [("Peace with you", 0xC0), ("Trade with you", 0x140)] {
            let (theirs, yours) = (at + from, player(0) + from + 8 * n);
            if d[theirs] == d[yours] && [0, TREATY].contains(&d[theirs]) {
                b.pick(&["Rivals", &name, label], theirs, Kind::U8, &[("No treaty".into(), 0), ("Treaty".into(), u64::from(TREATY))]);
                b.mirror(&["Rivals", &name, label], yours);
            } else {
                b.info(&["Rivals", &name, label], "Offered");
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(put_sum)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(name: &[u8], data: &[u8]) -> Vec<u8> {
        let mut out = name.to_vec();
        // What follows the name is left over from other data.
        out.extend(&[0, 0x34, 0xA0, 0x40, 0, 0, 0, 0, 9, 9, 9, 9, 9, 9, 9, 9][..16 - name.len()]);
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    fn sample() -> Vec<u8> {
        let mut players = vec![0u8; 7 * PLAYER];
        for (n, kind) in [0, COMPUTER, 9, COMPUTER, 13, 14, 11].into_iter().enumerate() {
            players[n * PLAYER..][..4].copy_from_slice(&(15_000 + n as i32).to_le_bytes());
            players[n * PLAYER + 4] = kind;
            players[n * PLAYER + 7] = n as u8;
        }
        players[0x3C0..0x3C6].copy_from_slice(b"Player");
        players[0xC0 + 8] = TREATY;
        players[PLAYER + 0xC0] = TREATY;
        players[0x140 + 8] = 1;
        players[PLAYER + 0x140] = 2;
        let (mut cities, mut stores) = (vec![], vec![]);
        for (island, owner, name) in [(3u8, 1u8, "Barlin"), (4, 0, "Lemonhall"), (6, 0, "Lemonhall")] {
            let mut c = vec![0u8; CITY];
            (c[0], c[1], c[2]) = (island, 1, owner);
            c[0x5C..0x60].copy_from_slice(&120u32.to_le_bytes());
            c[0x87..0x87 + name.len()].copy_from_slice(name.as_bytes());
            cities.extend(c);
            let mut s = vec![0u8; STORE];
            (s[0], s[3]) = (island, 1);
            for (i, (_, id)) in GOODS.iter().enumerate() {
                s[0x2C + 20 * i + 12..][..2].copy_from_slice(&(817u16 + i as u16).to_le_bytes());
                s[0x2C + 20 * i + 16..][..2].copy_from_slice(&id.to_le_bytes());
            }
            stores.extend(s);
        }
        let parts: [(&[u8], &[u8]); 4] = [(b"INSEL5", &[1; 116]), (b"STADT4", &cities), (b"KONTOR2", &stores), (b"PLAYER4", &players)];
        let total = parts.iter().fold(0, |n, p| sum(p.1, &[0..p.1.len()]).wrapping_add(n));
        let mut out: Vec<u8> = parts.iter().flat_map(|p| block(p.0, p.1)).collect();
        out.extend(block(b"WIFF", &total.to_le_bytes()));
        out
    }

    #[test]
    fn money_goods_and_treaties_open_and_save() {
        let d = sample();
        assert!(looks(&d) && !looks(&d[..d.len() - 1]));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Player"]["Money"], 15_000);
        assert_eq!(t.view["Player"]["Inhabitants"], 240);
        assert_eq!(t.view["Cities"].as_object().unwrap().len(), 2);
        assert_eq!(t.view["Cities"]["Lemonhall"]["Iron ore"], 25.53);
        assert_eq!(t.view["Rivals"].as_object().unwrap().len(), 2);
        assert_eq!(t.view["Rivals"]["Player 2"]["Trade with you"], "Offered");
        t.set("/Player/Money", 500_000.into()).unwrap();
        t.set("/Cities/Lemonhall/Bricks", 100.into()).unwrap();
        t.set("/Rivals/Player 4/Peace with you", "Treaty".into()).unwrap();
        let out = t.to_bytes().unwrap();
        let parts: Vec<_> = blocks(&out).unwrap().into_iter().map(|b| b.1).collect();
        assert_eq!(u32_at(&out, parts[4].start), Some(sum(&out, &parts[..4])));
        assert_eq!(out[parts[3].start + 0xC0 + 24], TREATY);
        let t = parse(&out).unwrap();
        assert_eq!(t.view["Cities"]["Lemonhall"]["Bricks"], 100.0);
        assert_eq!(t.view["Rivals"]["Player 4"]["Peace with you"], "Treaty");
    }

    #[test]
    fn a_damaged_file_does_not_open() {
        let mut d = sample();
        d[16] = 0xFF;
        assert!(!looks(&d) && parse(&d).is_err());
        crate::edit_fuzz::edits_hold("sample", &sample(), 10);
    }
}
