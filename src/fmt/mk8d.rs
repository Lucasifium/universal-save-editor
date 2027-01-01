//! Mario Kart 8 Deluxe (Switch): `userdata.dat`, with a CRC-32 of its body in the header.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Mario Kart 8 Deluxe save";
const SIZE: usize = 0x13B60;
const BODY: usize = 0x48;
const CRC: usize = 0x38;

const COUNTS: [(&str, usize); 6] = [
    ("Coins", 0x195C),
    ("Jump Boosts", 0x1964),
    ("Drifts", 0x1968),
    ("Mini-Turbos", 0x1970),
    ("Super Mini-Turbos", 0x1974),
    ("Ultra Mini-Turbos", 0x1978),
];

fn crc(d: &[u8]) -> [u8; 4] {
    super::crc32(&d[BODY..]).to_le_bytes()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(b"SUTC") && d[BODY..].starts_with(b"SUTC") && d[CRC..CRC + 4] == crc(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Mario Kart 8 Deluxe save").into());
    }
    let mut b = Builder::new(d);
    for (name, at) in COUNTS {
        b.ranged(&["Records", name], at, Kind::U32, 0, OPEN);
    }
    let checksum = Checksum::Custom(|d| {
        let c = crc(d);
        d[CRC..CRC + 4].copy_from_slice(&c);
    });
    Ok(b.finish(KIND, checksum).with_note(tx("Close the game or emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_checksum() {
        let mut d = vec![0u8; SIZE];
        d[..4].copy_from_slice(b"SUTC");
        d[BODY..BODY + 4].copy_from_slice(b"SUTC");
        d[0x195C] = 120;
        assert!(!looks(&d), "a wrong checksum is refused");
        let c = crc(&d);
        d[CRC..CRC + 4].copy_from_slice(&c);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Records"]["Coins"], 120);
        doc.set("/Records/Coins", 5000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        assert!(out.iter().zip(&d).filter(|(a, b)| a != b).count() <= 6);
    }

    /// The real save at `MK8D_SAVE`.
    #[test]
    #[ignore]
    fn real_save() {
        let d = std::fs::read(std::env::var("MK8D_SAVE").expect("MK8D_SAVE")).unwrap();
        let mut doc = parse(&d).unwrap();
        println!("{}", doc.view);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Records/Coins", 9999.into()).unwrap();
        assert_eq!(*parse(&doc.to_bytes().unwrap()).unwrap().view, *doc.view);
    }
}
