//! Shenmue I and Shenmue II of the PC, PlayStation 4 and Xbox One release: the Dreamcast games'
//! memory card files without their packing. Money, capsule toys, tokens and how far each move is
//! trained. Shenmue I has a checksum of the block with the values, Shenmue II none.
//! Offsets and names as worked out by the BtEtta/save-editors pages (GPL-3.0;
//! see THIRD_PARTY_NOTICES.md).

use super::bytes::le16;
use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND_1: &str = "Shenmue I save";
pub const KIND_2: &str = "Shenmue II save";

const SUM: usize = 0x760;
const SUMMED: std::ops::Range<usize> = 0x2000..0x3800;

struct Game {
    money: usize,
    tokens: usize,
    /// Hand, leg and throw moves: how far each is trained, and how many there are.
    moves: [(&'static str, usize, usize); 3],
    /// How far behind the training the moves' numbers are; without it the order is fixed.
    ids: Option<usize>,
    most: i64,
    toys: usize,
}

const ONE: Game = Game { money: 0x2018, tokens: 0x201C, moves: [("hand 1", 0x2032, 0x2082), ("leg 1", 0x2084, 0x20D4), ("throw 1", 0x20D6, 0x2126)], ids: Some(0x28), most: 100, toys: 0x2350 };
const TWO: Game = Game { money: 0xEF8, tokens: 0xEFC, moves: [("hand 2", 0xF0E, 0xFAE), ("leg 2", 0xFB0, 0x1050), ("throw 2", 0x1052, 0x10F2)], ids: None, most: 200, toys: 0x15DC };

fn names(of: &str) -> Vec<&'static str> {
    let text = crate::packed_text!("fmt/data/shenmue_names.txt");
    text.lines().skip_while(|l| l.strip_prefix('#') != Some(of)).skip(1).take_while(|l| !l.starts_with('#')).collect()
}

fn sum(d: &[u8]) -> [u8; 4] {
    1u32.wrapping_sub(super::crc32_msb(u32::MAX, &d[SUMMED])).to_le_bytes()
}

fn fix(d: &mut Vec<u8>) {
    let sum = sum(d);
    d[SUM..SUM + 4].copy_from_slice(&sum);
}

fn game(d: &[u8]) -> Option<&'static Game> {
    if d.len() == 0xA000 && d[2..].starts_with(b" SHENMUE1") && d[SUM..SUM + 4] == sum(d) {
        Some(&ONE)
    } else if d.len() == 0x2C00 && d.starts_with(b"SHENMUE2") {
        Some(&TWO)
    } else {
        None
    }
}

pub fn looks(d: &[u8]) -> bool {
    game(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let g = game(d).ok_or("not a Shenmue save")?;
    let mut b = Builder::new(d);
    b.ranged(&["Ryo", "Money"], g.money, Kind::U32, 0, 999_999);
    b.ranged(&["Ryo", "Tokens"], g.tokens, Kind::U32, 0, 999_999);
    for ((list, at, count), title) in g.moves.into_iter().zip(["Hand moves", "Leg moves", "Throws"]) {
        let names = names(list);
        for i in 0..usize::from(d[count]).min(20 + 8 * usize::from(g.ids.is_none())) {
            let id = g.ids.map_or(i, |off| usize::from(le16(d, at + off + 2 * i)));
            if let Some(name) = names.get(id).filter(|n| !n.is_empty()) {
                b.ranged(&[title, name], at + 2 * i, Kind::U16, 0, g.most);
            }
        }
    }
    let mut seen = vec![];
    for (i, name) in names(if g.ids.is_some() { "toys 1" } else { "toys 2" }).into_iter().enumerate() {
        b.ranged(&["Capsule toys", &unique(&mut seen, name)], g.toys + i, Kind::U8, 0, 99);
    }
    Ok(match g.ids {
        Some(_) => b.finish(KIND_1, Checksum::Custom(fix)),
        None => b.finish(KIND_2, Checksum::None),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples() -> [Vec<u8>; 2] {
        let mut one = vec![0; 0xA000];
        one[..11].copy_from_slice(b"US SHENMUE1");
        (one[0x2018], one[0x2082], one[0x2032], one[0x2034], one[0x205C]) = (77, 2, 40, 100, 13);
        fix(&mut one);
        let mut two = vec![0; 0x2C00];
        two[..8].copy_from_slice(b"SHENMUE2");
        (two[0xEF8], two[0xFAE], two[0xF0E], two[0x15DC]) = (12, 28, 199, 3);
        [one, two]
    }

    #[test]
    fn reads_and_edits_both_games() {
        for (d, name) in samples().into_iter().zip(["Pit Blow", "Elbow Slam"]) {
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert!(doc.view["Hand moves"].get(name).is_some());
            doc.set("/Ryo/Money", 50_000.into()).unwrap();
            doc.set(&format!("/Hand moves/{name}"), 90.into()).unwrap();
            doc.set("/Capsule toys/Akira 2", 1.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, doc.view);
        }
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        for d in samples() {
            for at in (0..d.len()).step_by(37) {
                let _ = parse(&d[..at]);
                let mut d = d.clone();
                d[at] ^= 0xFF;
                let _ = parse(&d);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for d in samples() {
            crate::edit_fuzz::edits_hold("sample", &d, 20);
        }
    }
}
