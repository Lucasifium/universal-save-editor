//! The Legend of Zelda: A Link to the Past & Four Swords (Game Boy Advance) battery save (`.sav`,
//! 8 KiB): the title "A LINK TO THE PAST & 4 SWORDS,64", then a table of blocks, each a 16-bit
//! check, its negation and the tag "S4FT" (an unused block has "INIT"). The check is 0x889B plus
//! the sum of every little-endian word of the block, each XORed with the bytes left in the block
//! from it on. The first Link to the Past file is the block of 0x480 bytes at 0x100, checked at 0x40.
//! The whole 4 KiB is kept twice, at 0 and at 0x1000. Some dumps (SharkPort and the Wii U virtual
//! console) have every group of eight bytes reversed; that is undone and redone on save.
//!
//! The values sit where the cartridge keeps them in memory from 0x02002000 on, as the published
//! CodeBreaker codes for the game give them; the meaning of each value is the SNES game's.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "A Link to the Past & Four Swords save";
const SIZE: usize = 0x2000;
const HALF: usize = 0x1000;
const MAGIC: &[u8] = b"A LINK TO THE PAST & 4 SWORDS";
const TAG: &[u8] = b"S4FT";
/// The first file: where its check is, where its block starts and how long it is.
const FILE: (usize, usize, usize) = (0x40, 0x100, 0x480);
/// A value the CodeBreaker codes put at 0x02002000 + n is at BASE + n here.
const BASE: usize = 0x200;

fn swap8(d: &[u8]) -> Vec<u8> {
    d.chunks(8).flat_map(|c| c.iter().rev().copied().collect::<Vec<u8>>()).collect()
}

fn sum(d: &[u8], from: usize, len: usize) -> u16 {
    let mut c: u16 = 0x889b;
    let mut left = len as u16;
    for i in (from..from + len).step_by(2) {
        c = c.wrapping_add(u16::from_le_bytes([d[i], d[i + 1]]) ^ left);
        left = left.wrapping_sub(2);
    }
    c
}

fn file_ok(d: &[u8]) -> bool {
    let (h, from, len) = FILE;
    let c = u16::from_le_bytes([d[h], d[h + 1]]);
    let n = u16::from_le_bytes([d[h + 2], d[h + 3]]);
    &d[h + 4..h + 8] == TAG && c == sum(d, from, len) && c.wrapping_add(n) == 0
}

/// The save in the console's own order, and whether the file had it reversed.
fn plain(d: &[u8]) -> Option<(Vec<u8>, bool)> {
    if d.len() != SIZE {
        return None;
    }
    let ok = |s: &[u8]| s.starts_with(MAGIC) && s[..HALF] == s[HALF..] && file_ok(s);
    if ok(d) {
        return Some((d.to_vec(), false));
    }
    let s = swap8(d);
    ok(&s).then_some((s, true))
}

pub fn looks(d: &[u8]) -> bool {
    plain(d).is_some()
}

fn put(_outer: &[u8], inner: &[u8]) -> Vec<u8> {
    swap8(inner)
}

const YN: &[&str] = &["No", "Yes"];

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (p, swapped) = plain(d).ok_or(problem!(OtherFile, "not an A Link to the Past & Four Swords save"))?;
    let mut b = Builder::new(&p);
    let s = "Slot 1";
    let at = |off: usize| BASE + off;
    b.ranged(&[s, "Max health (8 per heart)"], at(0x24c), Kind::U8, 8, 160);
    b.ranged(&[s, "Health (8 per heart)"], at(0x24d), Kind::U8, 0, 160);
    b.ranged(&[s, "Magic"], at(0x24e), Kind::U8, 0, 128);
    b.ranged(&[s, "Rupees"], at(0x240), Kind::U16, 0, 999);
    b.mirror(&[s, "Rupees"], at(0x242));
    b.ranged(&[s, "Bombs"], at(0x223), Kind::U8, 0, 50);
    b.ranged(&[s, "Arrows"], at(0x257), Kind::U8, 0, 70);
    let list = |b: &mut Builder, name: &str, off: usize, names: &[&str]| {
        b.named(&[s, "Items", name], at(off), Kind::U8, names);
    };
    list(&mut b, "Sword", 0x23d, &["None", "Fighter's sword", "Master sword", "Tempered sword", "Golden sword"]);
    list(&mut b, "Shield", 0x23e, &["None", "Fighter's shield", "Red shield", "Mirror shield"]);
    list(&mut b, "Tunic", 0x23f, &["Green", "Blue", "Red"]);
    list(&mut b, "Bow", 0x220, &["None", "Bow", "Bow and arrows", "Silver bow (no arrows)", "Bow and silver arrows"]);
    list(&mut b, "Boomerang", 0x221, &["None", "Boomerang", "Magical boomerang"]);
    list(&mut b, "Mushroom / magic powder", 0x224, &["None", "Mushroom", "Magic powder"]);
    list(&mut b, "Gloves", 0x238, &["None", "Power glove", "Titan's mitt"]);
    list(&mut b, "Magic mirror", 0x236, &["None", "Magic scroll", "Magic mirror"]);
    for (name, off) in [
        ("Hookshot", 0x222),
        ("Fire rod", 0x226),
        ("Ice rod", 0x227),
        ("Bombos medallion", 0x228),
        ("Ether medallion", 0x229),
        ("Quake medallion", 0x22a),
        ("Lamp", 0x22c),
        ("Magic hammer", 0x22d),
        ("Bug-catching net", 0x22f),
        ("Book of Mudora", 0x230),
        ("Cane of Somaria", 0x233),
        ("Cane of Byrna", 0x234),
        ("Magic cape", 0x235),
        ("Pegasus boots", 0x239),
        ("Zora's flippers", 0x23a),
        ("Moon pearl", 0x23b),
    ] {
        list(&mut b, name, off, YN);
    }
    list(&mut b, "Half magic use", 0x25b, YN);
    if swapped {
        b.inside(d, put);
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first. Health is in eighths of a heart, so 24 is three hearts. Only the first file is shown. The save is kept twice in the file; both copies and the file's check are written.")))
}

fn fix(d: &mut Vec<u8>) {
    if d.len() != SIZE {
        return;
    }
    // As on the SNES, the game runs and swims by two bits of the ability byte, which it sets
    // when it hands over the boots and the flippers; they follow the two items here.
    for (item, bit) in [(0x239, 0x04u8), (0x23a, 0x02)] {
        if d[BASE + item] != 0 {
            d[BASE + 0x259] |= bit;
        } else {
            d[BASE + 0x259] &= !bit;
        }
    }
    let (h, from, len) = FILE;
    let c = sum(d, from, len);
    d[h..h + 2].copy_from_slice(&c.to_le_bytes());
    d[h + 2..h + 4].copy_from_slice(&c.wrapping_neg().to_le_bytes());
    let (a, b) = d.split_at_mut(HALF);
    b.copy_from_slice(a);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank() -> Vec<u8> {
        let mut d = vec![0xffu8; SIZE];
        d[..MAGIC.len()].copy_from_slice(MAGIC);
        d[FILE.0 + 4..FILE.0 + 8].copy_from_slice(TAG);
        for x in &mut d[FILE.1..FILE.1 + FILE.2] {
            *x = 0;
        }
        d[BASE + 0x24c] = 24;
        d[BASE + 0x24d] = 24;
        fix(&mut d);
        d
    }

    #[test]
    fn edits_the_file_and_both_copies() {
        let d = blank();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Slot 1/Rupees", 500.into()).unwrap();
        doc.set("/Slot 1/Items/Sword", "Golden sword".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(u16::from_le_bytes([out[BASE + 0x240], out[BASE + 0x241]]), 500);
        assert_eq!(u16::from_le_bytes([out[BASE + 0x242], out[BASE + 0x243]]), 500);
        assert_eq!(out[BASE + 0x23d], 4);
        assert!(file_ok(&out));
        assert_eq!(out[..HALF], out[HALF..]);
    }

    #[test]
    fn reads_the_reversed_dump_and_writes_it_back_reversed() {
        let d = swap8(&blank());
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Slot 1/Bombs", 30.into()).unwrap();
        let p = swap8(&doc.to_bytes().unwrap());
        assert_eq!(p[BASE + 0x223], 30);
        assert!(file_ok(&p));
    }

    #[test]
    fn boots_and_flippers_set_the_ability_bits() {
        let mut doc = parse(&blank()).unwrap();
        doc.set("/Slot 1/Items/Pegasus boots", "Yes".into()).unwrap();
        doc.set("/Slot 1/Items/Zora's flippers", "Yes".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[BASE + 0x259] & 0x06, 0x06);
        let mut doc = parse(&out).unwrap();
        doc.set("/Slot 1/Items/Pegasus boots", "No".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[BASE + 0x259] & 0x06, 0x02);
        assert!(file_ok(&out));
    }

    #[test]
    fn a_minish_cap_or_snes_save_is_not_taken() {
        let mut d = blank();
        d[0x20] ^= 1;
        d[FILE.1] ^= 1;
        assert!(!looks(&d));
        assert!(!looks(&vec![0u8; SIZE]));
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("blank", &blank(), 30);
    }

    /// The public saves in SAVE_EDITOR_LTTP_GBA (a folder) open, save back unchanged, and take an edit.
    #[test]
    #[ignore]
    fn real_saves() {
        let dir = std::env::var("SAVE_EDITOR_LTTP_GBA").expect("SAVE_EDITOR_LTTP_GBA");
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let d = std::fs::read(&p).unwrap();
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d, "{p:?}");
            doc.set("/Slot 1/Rupees", 123.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(looks(&out));
            assert_eq!(parse(&out).unwrap().view.pointer("/Slot 1/Rupees").unwrap(), 123);
            println!("{p:?}: {}", parse(&d).unwrap().view);
        }
    }
}
