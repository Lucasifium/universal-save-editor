//! Dragon Quest Builders 2 (`CMNDAT.BIN`, the common data of a save slot): an `aerC` header of
//! 0x2A444 bytes followed by one zlib stream. The builder's level, experience, hit points, attack
//! and defence, the mini medals and the item slots of the pockets and the bag are edited in place.
//! The island files (`STGDAT*.BIN`) are far too large and are left alone.
//!
//! Offsets follow DQB2 (turtle-insect, GPL-3.0).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::io::{Read, Write};

pub const KIND: &str = "Dragon Quest Builders 2 common data";
const HEADER: usize = 0x2A444;
const MAX_PLAIN: u64 = 64 << 20;
const ITEM_FLAGS: usize = 0x22C5C0;
const MEDALS: usize = 0x226E40;

/// Opens the file: (the header, the plain data).
pub fn unpack(d: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if d.len() < HEADER + 8 || !d.starts_with(b"aerC") || d[HEADER] != 0x78 {
        return None;
    }
    let mut plain = Vec::new();
    ZlibDecoder::new(&d[HEADER..]).take(MAX_PLAIN).read_to_end(&mut plain).ok()?;
    looks(&plain).then(|| (d[..HEADER].to_vec(), plain))
}

/// Closes the plain data again: compresses it, records the length so far in the header and fills
/// the file with zeros up to the length the game always gives it.
pub fn pack(plain: &[u8], header: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    z.write_all(plain).map_err(|e| e.to_string())?;
    let body = z.finish().map_err(|e| e.to_string())?;
    let mut out = header.to_vec();
    out.extend_from_slice(&body);
    let n = out.len() as u32;
    out[0x10..0x14].copy_from_slice(&n.to_le_bytes());
    out.resize(out.len().max(HEADER + plain.len()), 0);
    Ok(out)
}

pub fn looks(d: &[u8]) -> bool {
    // Text (XML, JSON) of the same size is not a save: the real data is binary.
    let texty = d.iter().take(256).all(|b| matches!(b, 9 | 10 | 13 | 0x20..=0x7E)) || d.starts_with(&[0xEF, 0xBB, 0xBF]);
    d.len() > 0x55B9A0 && d.len() < 32 << 20 && !texty && (1..=99).contains(&d[0x6A9CF])
}

/// How much earlier than usual the mini medals are: 0xE400 in saves of the first game version.
/// Told by the list of known recipes and materials before them, a byte of flags for every item.
fn earlier(d: &[u8]) -> Option<usize> {
    [0, 0xE400].into_iter().find(|n| {
        let flags = &d[ITEM_FLAGS - n..][..4000];
        flags.iter().all(|b| b & 0xE0 == 0) && flags.iter().filter(|b| *b & 1 != 0).count() >= 50
    })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not Dragon Quest Builders 2 common data".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Builder", "Level"], 0x6A9CF, Kind::U8, 1, 99);
    b.ranged(&["Builder", "Experience"], 0x6A9D1, Kind::U32, 0, 9_999_999);
    b.ranged(&["Builder", "Hit points"], 0x6A890, Kind::U16, 1, 999);
    b.ranged(&["Builder", "Hit points bonus"], 0x6A892, Kind::U16, 0, 999);
    b.ranged(&["Builder", "Attack"], 0x6A898, Kind::U16, 1, 9_999);
    b.ranged(&["Builder", "Defence"], 0x6A89A, Kind::U16, 1, 9_999);
    if let Some(earlier) = earlier(d) {
        b.ranged(&["Mini medals", "Held"], MEDALS - earlier, Kind::U8, 0, 90);
        b.ranged(&["Mini medals", "Deposited"], MEDALS - earlier + 4, Kind::U8, 0, 90);
    }
    for (name, at) in [("Weapon", 0x55B959), ("Hammer", 0x55B95D), ("Shield", 0x55B985), ("Armour", 0x55B989)] {
        b.ranged(&["Equipment", name, "Item id"], at, Kind::U16, 0, 9_999);
    }
    let slot = |b: &mut Builder, group: &str, i: usize, at: usize| {
        let id = u16::from_le_bytes([d[at], d[at + 1]]);
        if id == 0 {
            return;
        }
        let label = format!("Slot {}", i + 1);
        // An empty slot (id 0) isn't listed.
        b.ranged(&[group, &label, "Item id"], at, Kind::U16, 1, 9_999);
        b.ranged(&[group, &label, "Quantity"], at + 2, Kind::U16, 0, 999);
    };
    for i in 0..15 {
        slot(&mut b, "Pockets", i, 0x55B28D + i * 4);
    }
    for i in 0..420 {
        slot(&mut b, "Bag", i, 0x55B2C9 + i * 4);
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tr("Builder level, experience and stats, mini medals, equipment and the item slots of the pockets and the bag (item ids only; no name list is available). The island files are not opened.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_of_the_same_size_is_not_dqb2() {
        let mut xml = b"<?xml version=\"1.0\"?>\n<universe>".to_vec();
        xml.resize(0x56_0000, b' ');
        // A space (0x20) at the level offset is inside 1..=99, as in the real X Rebirth file.
        assert!(!looks(&xml));
        let mut binary = vec![0u8; 0x56_0000];
        binary[0x6A9CF] = 5;
        assert!(looks(&binary));
    }

    #[test]
    fn a_changed_item_keeps_its_place_and_the_file_its_length() {
        let mut d = vec![0u8; 0x55DD3A];
        d[0x6A9CF] = 5;
        d[0x55B28D..0x55B291].copy_from_slice(&[7, 0, 3, 0]);
        let mut doc = parse(&d).unwrap();
        doc.set("/Pockets/Slot 1/Item id", 900.into()).unwrap();
        let file = pack(&doc.to_bytes().unwrap(), &vec![0; HEADER]).unwrap();
        assert_eq!(file.len(), 5_800_318);
        let used = u32::from_le_bytes(file[0x10..0x14].try_into().unwrap()) as usize;
        assert!(file[used..].iter().all(|b| *b == 0) && used < file.len());
        let mut whole = file;
        whole[..4].copy_from_slice(b"aerC");
        assert_eq!(parse(&unpack(&whole).unwrap().1).unwrap().view, doc.view);
    }

    #[test]
    fn mini_medals_are_found_in_both_versions() {
        for n in [0, 0xE400] {
            let mut d = vec![0u8; 0x55C000];
            d[0x6A9CF] = 5;
            assert!(parse(&d).unwrap().view.get("Mini medals").is_none(), "nothing tells the version");
            d[ITEM_FLAGS - n..][..60].fill(1);
            d[MEDALS - n] = 5;
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.view["Mini medals"]["Held"], 5);
            doc.set("/Mini medals/Held", 90.into()).unwrap();
            d[MEDALS - n] = 90;
            assert_eq!(doc.to_bytes().unwrap(), d);
        }
    }

    /// Only what comes out of the game's own `aerC` file is read as its data: other games'
    /// saves of a fitting size (which have a small number at the level's place often enough)
    /// are not.
    #[test]
    fn only_data_from_its_own_file_is_dqb2() {
        use crate::formats::{decode_with, Content, Options};
        let mut plain = vec![0u8; 0x55C000];
        plain[0x6A9CF] = 5;
        let kind = |raw: &[u8]| match decode_with(raw, &Options::default()).content {
            Content::Tree(t) => t.kind_name.clone(),
            _ => String::new(),
        };
        assert_ne!(kind(&plain), KIND, "bare data of the right size");
        let mut file = b"aerC".to_vec();
        file.resize(HEADER, 0);
        assert_eq!(kind(&pack(&plain, &file).unwrap()), KIND, "the game's own file");
    }

    #[test]
    fn round_trips_with_the_new_length() {
        let mut plain = vec![0u8; 0x55C000];
        plain[0x6A9CF] = 5;
        let mut file = b"aerC".to_vec();
        file.resize(HEADER, 0);
        let packed = pack(&plain, &file).unwrap();
        let used = u32::from_le_bytes(packed[0x10..0x14].try_into().unwrap()) as usize;
        assert!(unpack(&packed[..used]).is_some() && unpack(&packed[..used - 8]).is_none());
        let (h, p) = unpack(&packed).unwrap();
        assert_eq!(p, plain);
        assert_eq!(pack(&p, &h).unwrap(), packed);
    }
}
