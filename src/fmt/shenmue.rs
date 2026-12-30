//! Shenmue I and Shenmue II of the PC, PlayStation 4 and Xbox One release: the Dreamcast games'
//! memory card files without their packing, and Shenmue I's own memory card file, with four slots
//! where the later release uses one. Money, capsule toys, tokens and how far each move is
//! trained. Shenmue I has a checksum of the block with the values, Shenmue II none.
//! Offsets and names as worked out by the BtEtta/save-editors pages (GPL-3.0;
//! see THIRD_PARTY_NOTICES.md).

use super::bytes::le16;
use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND_1: &str = "Shenmue I save";
pub const KIND_DC: &str = "Shenmue save (Dreamcast)";
pub const KIND_2: &str = "Shenmue II save";

const SUM: usize = 0x760;
const SUMMED: std::ops::Range<usize> = 0x2000..0x3800;
/// Dreamcast: the first slot is this far before the one above, and so are its checksum and date.
const SLOT_BACK: usize = 0x1800;
const SUM_BACK: usize = 0x40;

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

/// Dreamcast: one less than the later release's.
fn slot_sum(slot: &[u8]) -> [u8; 4] {
    super::crc32_msb(u32::MAX, slot).wrapping_neg().to_le_bytes()
}

/// Dreamcast: where the slots in use start, each with its number and its checksum's place.
fn slots(d: &[u8]) -> Vec<(usize, usize, usize)> {
    if d.len() != 0xA000 || !d.starts_with(b"SHENMUE1 ") {
        return vec![];
    }
    let place = |i: usize| (i + 1, SUMMED.start - SLOT_BACK + i * SLOT_BACK, SUM - SUM_BACK + i * SUM_BACK);
    // The year opens the line about a slot, and is 0 for one never saved to.
    (0..4).map(place).filter(|(_, at, sum)| le16(d, sum - 0x20) != 0 && d[*sum..sum + 4] == slot_sum(&d[*at..at + SLOT_BACK])).collect()
}

fn fix_slots(d: &mut Vec<u8>, before: &[u8]) {
    for (_, at, sum) in slots(before) {
        let b = slot_sum(&d[at..at + SLOT_BACK]);
        d[sum..sum + 4].copy_from_slice(&b);
    }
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
    game(d).is_some() || !slots(d).is_empty()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    let slots = slots(d);
    if !slots.is_empty() {
        b.info(&["Info", "Slots in use"], slots.len());
        for (n, at, _) in slots {
            values(&mut b, d, &ONE, Some(&format!("Slot {n}")), at);
        }
        return Ok(b.finish(KIND_DC, Checksum::Against(fix_slots)));
    }
    let g = game(d).ok_or("not a Shenmue save")?;
    values(&mut b, d, g, None, SUMMED.start);
    Ok(match g.ids {
        Some(_) => b.finish(KIND_1, Checksum::Custom(fix)),
        None => b.finish(KIND_2, Checksum::None),
    })
}

/// The values of a save, or of the Dreamcast slot at `start`.
fn values(b: &mut Builder, d: &[u8], g: &Game, slot: Option<&str>, start: usize) {
    let at = |x: usize| x + start - SUMMED.start;
    let add = |b: &mut Builder, path: [&str; 2], at: usize, kind: Kind, most: i64| {
        let path: Vec<&str> = slot.into_iter().chain(path).collect();
        b.ranged(&path, at, kind, 0, most);
    };
    // The highest in public saves.
    add(b, ["Ryo", "Money"], at(g.money), Kind::U32, 999_999);
    add(b, ["Ryo", "Tokens"], at(g.tokens), Kind::U32, 186);
    for ((list, from, count), title) in g.moves.into_iter().zip(["Hand moves", "Leg moves", "Throws"]) {
        let names = names(list);
        for i in 0..usize::from(d[at(count)]).min(20 + 8 * usize::from(g.ids.is_none())) {
            let id = g.ids.map_or(i, |off| usize::from(le16(d, at(from) + off + 2 * i)));
            if let Some(name) = names.get(id).filter(|n| !n.is_empty()) {
                add(b, [title, name], at(from) + 2 * i, Kind::U16, g.most);
            }
        }
    }
    let mut seen = vec![];
    for (i, name) in names(if g.ids.is_some() { "toys 1" } else { "toys 2" }).into_iter().enumerate() {
        add(b, ["Capsule toys", &unique(&mut seen, name)], at(g.toys) + i, Kind::U8, 99);
    }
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

    /// A memory card file with two of its slots in use.
    fn card() -> Vec<u8> {
        let mut d = vec![0; 0xA000];
        d[..9].copy_from_slice(b"SHENMUE1 ");
        for (at, sum) in [(0x2000, 0x760), (0x5000, 0x7E0)] {
            (d[sum - 0x20], d[sum - 0x1F]) = (0xD1, 7);
            (d[at + 0x18], d[at + 0x82], d[at + 0x32], d[at + 0x5C]) = (77, 1, 40, 13);
            let b = slot_sum(&d[at..at + SLOT_BACK]);
            d[sum..sum + 4].copy_from_slice(&b);
        }
        d
    }

    #[test]
    fn edits_one_slot_of_a_memory_card_file() {
        let d = card();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Info"]["Slots in use"], 2);
        assert_eq!(doc.view["Slot 2"]["Ryo"]["Money"], 77);
        doc.set("/Slot 4/Ryo/Money", 50_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_eq!(out[..0x7E0], d[..0x7E0]);
        assert_eq!(out[0x800..0x5000], d[0x800..0x5000]);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        for d in samples().into_iter().chain([card()]) {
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
        for d in samples().into_iter().chain([card()]) {
            crate::edit_fuzz::edits_hold("sample", &d, 20);
        }
    }
}
