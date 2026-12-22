//! Dragon Quest Builders 2 (`CMNDAT.BIN`, the common data of a save slot): an `aerC` header of
//! 0x2A444 bytes followed by one zlib stream; the file keeps the size of the header and the plain
//! data, whatever the stream needs. The builder's level, experience, hit points, attack and defence,
//! the mini medals, the equipment and the items of the pockets and the bag are edited in place.
//! The island files (`STGDAT*.BIN`) are far too large and are left alone.
//!
//! An item slot is a number and a count (u16 each), all zeros when it is free. For every item there is a
//! byte of flags, in the order of the numbers: bit 0 for a known recipe or material, bit 4 for one that
//! never runs out. Saves of the first game version have the flags and the mini medals 0xE400 earlier.
//!
//! Offsets follow DQB2 (turtle-insect, GPL-3.0).

use super::dqb2_items::{ARMOUR, HAMMERS, ITEMS, SHIELDS, WEAPONS};
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::sync::Arc;

pub const KIND: &str = "Dragon Quest Builders 2 common data";
const HEADER: usize = 0x2A444;
const MAX_PLAIN: u64 = 64 << 20;

const POCKETS: usize = 0x55_B28D;
const POCKET_LEN: usize = 15;
const BAG: usize = 0x55_B2C9;
const BAG_LEN: usize = 420;
/// The most a slot holds.
pub const STACK: i64 = 999;

const FLAGS: usize = 0x22_C5C0;
const FLAGS_LEN: usize = 4000;
const MEDALS: usize = 0x22_6E40;
const OLDER: usize = 0xE400;
/// The materials that never run out once the list of their island is complete.
const ENDLESS: [u16; 18] = [404, 407, 410, 425, 426, 427, 452, 461, 584, 1001, 1010, 1084, 1157, 1177, 1324, 1766, 1918, 1994];

/// Opens the file: (the whole file, the plain data).
pub fn unpack(d: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if d.len() < HEADER + 8 || !d.starts_with(b"aerC") || d[HEADER] != 0x78 {
        return None;
    }
    let plain = inflate(d)?;
    looks(&plain).then(|| (d.to_vec(), plain))
}

fn inflate(file: &[u8]) -> Option<Vec<u8>> {
    let mut plain = Vec::new();
    ZlibDecoder::new(file.get(HEADER..)?).take(MAX_PLAIN).read_to_end(&mut plain).ok()?;
    Some(plain)
}

/// Puts the plain data back into `file` and records the length in use in the header. The file keeps
/// its size, or gets back the full size if it had been cut short.
pub fn pack(plain: &[u8], file: &[u8]) -> Result<Vec<u8>, String> {
    if inflate(file).is_some_and(|p| p == plain) {
        return Ok(file.to_vec());
    }
    let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
    z.write_all(plain).map_err(|e| e.to_string())?;
    let body = z.finish().map_err(|e| e.to_string())?;
    let used = HEADER + body.len();
    let mut out = file.to_vec();
    out.resize(out.len().max(used).max(HEADER + plain.len()), 0);
    out[HEADER..used].copy_from_slice(&body);
    out[0x10..0x14].copy_from_slice(&(used as u32).to_le_bytes());
    Ok(out)
}

pub fn looks(d: &[u8]) -> bool {
    // Text (XML, JSON) of the same size is not a save: the real data is binary.
    let texty = d.iter().take(256).all(|b| matches!(b, 9 | 10 | 13 | 0x20..=0x7E)) || d.starts_with(&[0xEF, 0xBB, 0xBF]);
    d.len() > 0x55B9A0 && d.len() < 32 << 20 && !texty && (1..=99).contains(&d[0x6A9CF])
}

fn u16_at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

/// How much earlier than usual the item flags and the mini medals are in this save.
fn shift(d: &[u8]) -> Option<usize> {
    [0, OLDER].into_iter().find(|s| {
        let flags = &d[FLAGS - s..][..FLAGS_LEN];
        flags.iter().all(|b| b & 0xE0 == 0) && flags.iter().filter(|b| *b & 1 != 0).count() >= 50
    })
}

/// Puts items (by number) into free slots of the bag.
fn add_items(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (id, n) in chosen {
        let id: u16 = id.parse().map_err(|_| "This item isn't in the save")?;
        let n: u16 = n.parse().map_err(|_| "This value is out of range")?;
        if n == 0 {
            continue;
        }
        let at = (0..BAG_LEN).map(|i| BAG + i * 4).find(|&at| u16_at(d, at) == 0).ok_or("The bag is full")?;
        d[at..at + 2].copy_from_slice(&id.to_le_bytes());
        d[at + 2..at + 4].copy_from_slice(&n.to_le_bytes());
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not Dragon Quest Builders 2 common data".into());
    }
    let items: HashMap<u16, (&str, u8)> = ITEMS.iter().map(|&(id, name, kind)| (id, (name, kind))).collect();
    let name = |id: u16| items.get(&id).map_or_else(|| format!("Item {id}"), |x| x.0.to_string());
    let mut b = Builder::new(d);
    b.ranged(&["Builder", "Level"], 0x6A9CF, Kind::U8, 1, 99);
    b.ranged(&["Builder", "Experience"], 0x6A9D1, Kind::U32, 0, 9_999_999);
    b.ranged(&["Builder", "Hit points"], 0x6A890, Kind::U16, 1, 999);
    b.ranged(&["Builder", "Hit points bonus"], 0x6A892, Kind::U16, 0, 999);
    b.ranged(&["Builder", "Attack"], 0x6A898, Kind::U16, 1, 9_999);
    b.ranged(&["Builder", "Defence"], 0x6A89A, Kind::U16, 1, 9_999);
    let shift = shift(d);
    if let Some(s) = shift {
        b.ranged(&["Mini medals", "Held"], MEDALS - s, Kind::U8, 0, 90);
        b.ranged(&["Mini medals", "Deposited"], MEDALS - s + 4, Kind::U8, 0, 90);
    }
    for (place, at, list) in [("Weapon", 0x55B959, WEAPONS), ("Hammer", 0x55B95D, HAMMERS), ("Shield", 0x55B985, SHIELDS), ("Armour", 0x55B989, ARMOUR)] {
        let now = u16_at(d, at);
        if now == 0 {
            continue;
        }
        let mut ids = list.to_vec();
        if !ids.contains(&now) {
            ids.push(now);
        }
        let options: Vec<(String, u64)> = ids.iter().map(|&id| (name(id), u64::from(id))).collect();
        b.pick_from(&["Equipment", place], at, Kind::U16, &Choices::new(&options));
    }
    let kind = |id: u16| match items.get(&id).map_or(b'o', |x| x.1.to_ascii_lowercase()) {
        b'm' => "Materials",
        b'f' => "Food and medicine",
        b's' => "Seeds and plants",
        b'b' => "Building blocks",
        b'u' => "Furniture",
        b'g' => "Gear",
        _ => "Other items",
    };
    let mut names: HashMap<(&str, String), usize> = HashMap::new();
    let mut in_bag = HashSet::new();
    for i in 0..POCKET_LEN + BAG_LEN {
        let at = POCKETS + i * 4;
        let id = u16_at(d, at);
        if id == 0 {
            continue;
        }
        let group = if i < POCKET_LEN { "Pockets" } else { kind(id) };
        // Full slots go on in another one, and some items come in several colours.
        let n = names.entry((group, name(id))).or_default();
        *n += 1;
        let label = if *n > 1 { format!("{} #{n}", name(id)) } else { name(id) };
        if i < POCKET_LEN {
            b.ranged(&["Pockets", &label], at + 2, Kind::U16, 1, STACK);
        } else {
            in_bag.insert(id);
            b.ranged(&["Bag", group, &label], at + 2, Kind::U16, 1, STACK);
        }
    }
    for &(id, name, _) in ITEMS.iter().filter(|x| x.2.is_ascii_uppercase()) {
        if !in_bag.contains(&id) && !names.contains_key(&(kind(id), name.to_string())) {
            b.count(&["Bag", kind(id), name], 0, 0, STACK, id.to_string());
        }
    }
    if let Some(s) = shift {
        for id in ENDLESS {
            let at = FLAGS - s + usize::from(id);
            // Only what the builder has found.
            if d[at] & 1 != 0 {
                b.tick(&["Never run out", &name(id)], at, Kind::U8, 4);
            }
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(add_items)).with_note(crate::i18n::tx("Close the game first.")))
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
    fn mini_medals_are_found_in_both_versions() {
        for n in [0, OLDER] {
            let mut d = vec![0u8; 0x55C000];
            d[0x6A9CF] = 5;
            assert!(parse(&d).unwrap().view.get("Mini medals").is_none(), "nothing tells the version");
            d[FLAGS - n..][..60].fill(1);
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
    fn the_file_keeps_its_size() {
        let mut plain = vec![0u8; 0x55C000];
        plain[0x6A9CF] = 5;
        let mut file = b"aerC".to_vec();
        file.resize(HEADER + plain.len(), 0);
        let packed = pack(&plain, &file).unwrap();
        assert_eq!(packed.len(), file.len());
        let (f, mut p) = unpack(&packed).unwrap();
        assert_eq!(p, plain);
        assert_eq!(pack(&p, &f).unwrap(), packed);
        p[0x6A9CF] = 6;
        let changed = pack(&p, &f).unwrap();
        assert_eq!(changed.len(), file.len());
        assert_eq!(unpack(&changed).unwrap().1, p);
        let used = u32::from_le_bytes(changed[0x10..0x14].try_into().unwrap()) as usize;
        assert!(changed[used..].iter().all(|b| *b == 0) && unpack(&changed[..used - 8]).is_none());
        assert_eq!(pack(&plain, &changed[..used]).unwrap(), pack(&plain, &file).unwrap(), "a shortened file");
    }

    /// A bag with wheat twice, the free slot between them, and the flags of either game version.
    fn sample(shift: usize) -> Vec<u8> {
        let mut d = vec![0u8; 0x55DD3A];
        d[0x6A9CF] = 5;
        d[0x6A890] = 20;
        d[0x6A898] = 1;
        d[0x6A89A] = 1;
        let mut slot = |at: usize, id: u16, n: u16| {
            d[at..at + 2].copy_from_slice(&id.to_le_bytes());
            d[at + 2..at + 4].copy_from_slice(&n.to_le_bytes());
        };
        slot(POCKETS, 2, 7);
        slot(BAG, 1862, 999);
        slot(BAG + 8, 1862, 3);
        slot(BAG + 12, 3999, 1);
        slot(0x55B959, 310, 1);
        for i in 400..470 {
            d[FLAGS - shift + i] = 1;
        }
        d[FLAGS - shift + 407] = 0x15;
        d[MEDALS - shift] = 4;
        d
    }

    #[test]
    fn items_and_flags_are_set() {
        use serde_json::Value;
        for shift in [0, OLDER] {
            let d = sample(shift);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Pockets"], serde_json::json!({"Medicinal Herb": 7}));
            assert_eq!(doc.view["Bag"]["Materials"]["Wheat #2"], 3);
            assert_eq!(doc.view["Bag"]["Other items"], serde_json::json!({"Item 3999": 1, "Monster Munchies": 0}));
            assert_eq!(doc.view["Never run out"]["Wood"], true);
            assert_eq!(doc.view["Never run out"]["Cord"], false);
            assert!(doc.view["Never run out"].get("Earth").is_none(), "not found yet");
            for (p, v) in [("/Bag/Materials/Wheat #2", Value::from(5)), ("/Bag/Materials/Iron", 60.into()), ("/Never run out/Cord", true.into()), ("/Mini medals/Held", 9.into()), ("/Equipment/Weapon", "Falcon Blade".into())] {
                doc.set(p, v).unwrap();
            }
            assert!(doc.set("/Bag/Materials/Wheat", Value::from(1000)).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!(out[BAG + 4..BAG + 8], [0xAB, 1, 60, 0]);
            assert_eq!((out[BAG + 10], out[FLAGS - shift + 410], out[MEDALS - shift]), (5, 0x11, 9));
            assert_eq!(u16_at(&out, 0x55B959), 2058);
            assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 8);
            assert_eq!(*parse(&out).unwrap().view, *doc.view);
        }
        let mut d = sample(0);
        d[FLAGS + 3] = b'S';
        let doc = parse(&d).unwrap();
        assert!(doc.view.get("Mini medals").is_none() && doc.view.get("Never run out").is_none(), "another layout");
    }

    #[test]
    fn every_name_can_be_told_apart() {
        let add: Vec<&str> = ITEMS.iter().filter(|x| x.2.is_ascii_uppercase()).map(|x| x.1).collect();
        assert_eq!(add.iter().collect::<HashSet<_>>().len(), add.len());
        assert!(ITEMS.is_sorted_by_key(|x| x.0));
        for list in [WEAPONS, HAMMERS, SHIELDS, ARMOUR] {
            assert!(list.iter().all(|id| ITEMS.binary_search_by_key(id, |x| x.0).is_ok()));
        }
    }

    /// DQB2_SAMPLE = a CMNDAT.BIN.
    #[test]
    fn public_sample_if_given() {
        let Ok(path) = std::env::var("DQB2_SAMPLE") else { return };
        let file = std::fs::read(path).unwrap();
        let (kept, plain) = unpack(&file).unwrap();
        assert_eq!(pack(&plain, &kept).unwrap(), file);
        let mut doc = parse(&plain).unwrap();
        for p in doc.editable.iter().map(|(p, _)| p.to_string()).collect::<Vec<_>>() {
            if p.starts_with("/Bag/") && doc.view.pointer(&p).is_some_and(|v| *v != 0) {
                doc.set(&p, 7.into()).unwrap();
            }
        }
        for (p, v) in [("/Bag/Materials/Orichalcum", 50), ("/Bag/Food and medicine/Sushi", 5), ("/Mini medals/Held", 9)] {
            doc.set(p, v.into()).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        if let Ok(to) = std::env::var("DQB2_OUT") {
            std::fs::write(to, pack(&out, &kept).unwrap()).unwrap();
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(0), 30);
    }
}
