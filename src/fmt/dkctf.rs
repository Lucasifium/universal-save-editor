//! Donkey Kong Country: Tropical Freeze (Switch): `save.bin`, big-endian, with a checksum of
//! everything after it at the start.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Donkey Kong Country: Tropical Freeze save";
const SIZE: usize = 0x40000;
const GAME: usize = 0x860;
/// What the inventory holds, as the number of its place there. The first one is the coins.
const ITEMS: [(&str, usize); 10] = [
    ("Red Balloon", 1),
    ("Squawks", 10),
    ("Crash Guard", 11),
    ("Heart Boost", 12),
    ("Blue Balloon", 13),
    ("Green Balloon", 14),
    ("Banana Juice", 15),
    ("Diddy Kong Barrel", 16),
    ("Dixie Kong Barrel", 17),
    ("Cranky Kong Barrel", 18),
];

/// The usual CRC-32 without its last step of flipping every bit.
fn crc(d: &[u8]) -> [u8; 4] {
    (!super::crc32(&d[4..])).to_be_bytes()
}

pub fn looks(d: &[u8]) -> bool {
    // The game data starts with its version and the number of inventory places.
    d.len() == SIZE && d[GAME..].starts_with(b"GMST\0\0\0\x01\0\0\0\x16") && d[..4] == crc(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Donkey Kong Country: Tropical Freeze save").into());
    }
    let mut b = Builder::new(d);
    b.big_endian = true;
    let at = |n: usize| GAME + 12 + n * 4;
    b.ranged(&["Items", "Banana Coins"], at(0), Kind::U32, 0, OPEN);
    for (name, n) in ITEMS {
        b.ranged(&["Items", name], at(n), Kind::U32, 0, OPEN);
    }
    let checksum = Checksum::Custom(|d| {
        let c = crc(d);
        d[..4].copy_from_slice(&c);
    });
    Ok(b.finish(KIND, checksum).with_note(tx("Close the game or emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_and_checksum() {
        let mut d = vec![0u8; SIZE];
        d[GAME..GAME + 12].copy_from_slice(b"GMST\0\0\0\x01\0\0\0\x16");
        d[0x86F] = 8;
        d[0x873] = 3;
        d[0x8B7] = 7;
        assert!(!looks(&d), "a wrong checksum is refused");
        let c = crc(&d);
        d[..4].copy_from_slice(&c);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let items = &doc.view["Items"];
        assert_eq!((items["Banana Coins"].as_u64(), items["Red Balloon"].as_u64(), items["Cranky Kong Barrel"].as_u64()), (Some(8), Some(3), Some(7)));
        doc.set("/Items/Banana Coins", 999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x86C..0x870], [0, 0, 3, 0xE7]);
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
    }

    /// The real save at `DKCTF_SAVE`.
    #[test]
    #[ignore]
    fn real_save() {
        let d = std::fs::read(std::env::var("DKCTF_SAVE").expect("DKCTF_SAVE")).unwrap();
        let mut doc = parse(&d).unwrap();
        println!("{}", doc.view);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Items/Banana Coins", 999.into()).unwrap();
        doc.set("/Items/Squawks", 9.into()).unwrap();
        assert_eq!(*parse(&doc.to_bytes().unwrap()).unwrap().view, *doc.view);
    }
}
