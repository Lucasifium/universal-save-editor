//! The Legend of Zelda (NES): the cartridge's 8 KB of memory as an emulator keeps it, with three
//! files. What belongs to a file isn't together: the names, the items, the map and a few single
//! bytes each have a list with one entry for each file, and a sum of all of them is kept as a
//! big-endian number.
//!
//! Facts from optroodt/legend-of-zelda-sram-editor (Unlicense).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "The Legend of Zelda (NES) save";

const SIZE: usize = 0x2000;
const FILES: usize = 3;
/// The lists a file's sum goes over: where the first file's entry is, and how long an entry is.
const NAME: (usize, usize) = (0x2, 0x8);
const ITEMS: (usize, usize) = (0x1a, 0x28);
const MAP: (usize, usize) = (0x92, 0x180);
/// Four single bytes for each file: in use, a spare one, the count by the name, and the quest.
const SINGLE: usize = 0x512;
const PLAYS: usize = 0x518;
const QUEST: usize = 0x51b;
/// Bytes the game looks for to tell that the memory was set up.
const MARKS: (usize, [u8; 6]) = (0x51e, [0x5a, 0x5a, 0x5a, 0xa5, 0xa5, 0xa5]);
const SUMS: usize = 0x524;
/// Heart containers in the high half, hearts filled in the low one, both less one.
const HEARTS: usize = 0x18;
const BLANK: u8 = 0x24;

fn own(d: &[u8], file: usize, (first, len): (usize, usize)) -> &[u8] {
    &d[first + file * len..first + (file + 1) * len]
}

fn sum(d: &[u8], file: usize) -> [u8; 2] {
    let lists = [NAME, ITEMS, MAP].into_iter().flat_map(|l| own(d, file, l));
    let single = (0..4).map(|i| &d[SINGLE + i * FILES + file]);
    lists.chain(single).fold(0u16, |s, b| s.wrapping_add(u16::from(*b))).to_be_bytes()
}

fn whole(d: &[u8], file: usize) -> bool {
    d[SUMS + file * 2..SUMS + file * 2 + 2] == sum(d, file)
}

/// The files with a name and the right sum.
fn used(d: &[u8]) -> Vec<usize> {
    if d.len() != SIZE || d[MARKS.0..SUMS] != MARKS.1 {
        return vec![];
    }
    (0..FILES).filter(|f| whole(d, *f) && own(d, *f, NAME).iter().any(|c| *c != BLANK)).collect()
}

pub fn looks(d: &[u8]) -> bool {
    !used(d).is_empty()
}

fn name(d: &[u8], file: usize) -> String {
    let letter = |c: &u8| match c {
        0..=9 => char::from(b'0' + c),
        10..=35 => char::from(b'A' + c - 10),
        0x28..=0x2f => char::from(b",!'&.\"?_"[usize::from(c - 0x28)]),
        _ => ' ',
    };
    own(d, file, NAME).iter().map(letter).collect::<String>().trim().to_string()
}

fn fix(d: &mut Vec<u8>, old: &[u8]) {
    for file in used(old) {
        let hearts = &mut d[ITEMS.0 + file * ITEMS.1 + HEARTS];
        if *hearts & 15 > *hearts >> 4 {
            *hearts = (*hearts & 0xf0) | *hearts >> 4;
        }
        let new = sum(d, file);
        d[SUMS + file * 2..SUMS + file * 2 + 2].copy_from_slice(&new);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let files = used(d);
    if files.is_empty() {
        return Err(problem!(OtherFile, "not a Legend of Zelda save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Slots in use"], files.len());
    for file in files {
        let slot = format!("Slot {}", file + 1);
        let slot = slot.as_str();
        let at = ITEMS.0 + file * ITEMS.1;
        b.info(&[slot, "Name"], name(d, file));
        b.field(&[slot, "Rupees"], at + 22, Kind::U8);
        b.field(&[slot, "Keys"], at + 23, Kind::U8);
        b.ranged(&[slot, "Bombs"], at + 1, Kind::U8, 0, 16);
        b.ranged(&[slot, "Bomb capacity"], at + 0x25, Kind::U8, 0, 16);
        b.bits(&[slot, "Heart containers"], at + HEARTS, Kind::U8, 4, 4, 1, 1, 16);
        b.named(&[slot, "Quest"], QUEST + file, Kind::U8, &["First", "Second"]);
        b.field(&[slot, "Play count"], PLAYS + file, Kind::U8);
        for (place, what, kinds) in [
            (0, "Sword", &["-", "Wooden Sword", "White Sword", "Magical Sword"][..]),
            (11, "Ring", &["-", "Blue Ring", "Red Ring"]),
            (2, "Arrows", &["-", "Wooden Arrows", "Silver Arrows"]),
            (4, "Candle", &["-", "Blue Candle", "Red Candle"]),
            (7, "Potion", &["-", "Blue Potion", "Red Potion"]),
            (15, "Letter", &["-", "Owned", "Shown to the old woman"]),
        ] {
            b.named(&[slot, "Equipment", what], at + place, Kind::U8, kinds);
        }
        for (place, what) in [
            (3, "Bow"),
            (0x1d, "Boomerang"),
            (0x1e, "Magical Boomerang"),
            (0x1f, "Magical Shield"),
            (5, "Recorder"),
            (6, "Food"),
            (8, "Magical Rod"),
            (10, "Book of Magic"),
            (9, "Raft"),
            (12, "Stepladder"),
            (13, "Magical Key"),
            (14, "Power Bracelet"),
        ] {
            b.tick(&[slot, "Equipment", what], at + place, Kind::U8, 0);
        }
        for level in 1..=9u32 {
            let dungeon = format!("Level {level}");
            // The ninth level has its own bytes, and no piece of the Triforce to collect.
            let (map, compass, bit) = if level == 9 { (19, 18, 0) } else { (17, 16, level - 1) };
            b.tick(&[slot, "Levels", &dungeon, "Map"], at + map, Kind::U8, bit);
            b.tick(&[slot, "Levels", &dungeon, "Compass"], at + compass, Kind::U8, bit);
            if level < 9 {
                b.tick(&[slot, "Levels", &dungeon, "Triforce piece"], at + 26, Kind::U8, bit);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Against(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up save with the first file in use.
#[cfg(test)]
pub(crate) fn sample() -> Vec<u8> {
    let mut d = vec![0; SIZE];
    d[NAME.0..ITEMS.0].fill(BLANK);
    d[NAME.0..NAME.0 + 6].copy_from_slice(&[25, 21, 10, 34, 14, 27]);
    d[MARKS.0..SUMS].copy_from_slice(&MARKS.1);
    d[ITEMS.0 + HEARTS] = 0x22;
    d[ITEMS.0 + 0x25] = 8;
    d[SINGLE] = 1;
    for file in 0..FILES {
        let new = sum(&d, file);
        d[SUMS + file * 2..SUMS + file * 2 + 2].copy_from_slice(&new);
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_opens_and_keeps_its_sum() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Slot 1"]["Name"], &doc.view["Slot 1"]["Heart containers"]), (&"PLAYER".into(), &3.into()));
        assert!(doc.view.pointer("/Slot 2").is_none());
        doc.set("/Slot 1/Rupees", 255.into()).unwrap();
        doc.set("/Slot 1/Equipment/Sword", "Magical Sword".into()).unwrap();
        doc.set("/Slot 1/Levels/Level 8/Triforce piece", true.into()).unwrap();
        doc.set("/Slot 1/Heart containers", 2.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!((new[0x1a], new[0x30], new[0x32], new[0x34]), (3, 255, 0x11, 0x80));
        assert!(looks(&new));
        assert_eq!(new[SUMS + 2..SUMS + 6], d[SUMS + 2..SUMS + 6]);
    }

    #[test]
    fn a_wrong_sum_or_another_file_is_refused() {
        let mut d = sample();
        d[0x100] ^= 1;
        assert!(!looks(&d) && !looks(&d[1..]) && !looks(&[]) && !looks(&vec![0; SIZE]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("zelda", &sample(), 30);
    }
}
