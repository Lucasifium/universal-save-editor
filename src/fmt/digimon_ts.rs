//! Digimon Story: Time Stranger, `0000.bin` and the other numbered saves of the PC version.
//!
//! 3,098,176 bytes under AES-128 in ECB mode, with no checksum. The key is the one published in
//! digimon-story-time-stranger-save-converter (MIT). The plain file starts with a line of text
//! about the save; the Digimon records follow it, 0x150 bytes each, and the item slots and the
//! agent's money and points sit at fixed places.

use super::fields::{unique, Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use aes::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
use aes::Aes128;
use std::collections::HashMap;
use std::sync::LazyLock;

pub const KIND: &str = "Digimon Story: Time Stranger save";
const SIZE: usize = 3_098_176;
const KEY: &[u8; 16] = b"3962776754555883";
/// The first line: the layout's number and the size of the data.
const START: &[u8] = b"5, 3097152, ";

const PARTY: usize = 0x12C4;
const PARTY_SLOTS: usize = 6;
const DIGIMON: usize = 0x150;
/// The Digimon at the farm start here, in records of another length.
const FARM: usize = 0x53000;
const ITEMS: usize = 0x6E300;
const ITEM: usize = 24;
const ITEM_SLOTS: usize = 1500;
const AGENT: usize = 0xFDE80;

#[rustfmt::skip]
const PERSONALITIES: [&str; 16] = [
    "Brave", "Zealous", "Daring", "Reckless", "Adoring", "Devoted", "Tolerant", "Overprotective",
    "Compassionate", "Sociable", "Friendly", "Opportunistic", "Astute", "Strategic", "Enlightened", "Sly",
];

/// `D` or `I`, the number and the name of a Digimon or an item. The items listed are the ones
/// used up: medicine, food, gems and farm materials.
fn name(list: &'static str, id: u32) -> Option<&'static str> {
    static NAMES: LazyLock<HashMap<(&str, u32), &str>> = LazyLock::new(|| {
        let row = |l: &'static str| {
            let mut c = l.split('\t');
            Some(((c.next()?, c.next()?.parse().ok()?), c.next()?))
        };
        crate::packed_text!("fmt/data/digimon_ts.tsv").lines().filter_map(row).collect()
    });
    NAMES.get(&(list, id)).copied()
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}

fn encrypt(d: &mut Vec<u8>) {
    let cipher = Aes128::new(KEY.into());
    for b in d.chunks_exact_mut(16) {
        cipher.encrypt_block(GenericArray::from_mut_slice(b));
    }
}

fn text(d: &[u8]) -> String {
    let end = d.iter().position(|b| *b == 0).unwrap_or(d.len());
    String::from_utf8_lossy(&d[..end]).trim().to_string()
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() != SIZE {
        return None;
    }
    let cipher = Aes128::new(KEY.into());
    let mut first = d[..16].to_vec();
    super::crypto::decrypt_blocks(&cipher, &mut first);
    if !first.starts_with(START) {
        return None;
    }
    let mut p = d.to_vec();
    super::crypto::decrypt_blocks(&cipher, &mut p);

    let mut b = Builder::new(&p);
    b.info(&["Agent", "Name"], text(&p[AGENT + 0x10..AGENT + 0x50]));
    b.ranged(&["Agent", "Yen"], AGENT + 0x58, Kind::U32, 0, 9_999_999);
    b.ranged(&["Agent", "Anomaly Points"], AGENT + 0x5C, Kind::U32, 0, 9_999);
    b.info(&["Agent", "Agent rank"], u32_at(&p, AGENT + 0x64));

    let personalities: Vec<(String, u64)> = PERSONALITIES.iter().zip(1..).map(|(n, v)| (n.to_string(), v)).collect();
    let mut seen = vec![];
    for i in 0..(FARM - PARTY) / DIGIMON {
        let at = PARTY + i * DIGIMON;
        let id = u32_at(&p, at);
        // The record repeats the number of the Digimon further on.
        let at = at + 4;
        if id == 0 || u32_at(&p, at + 0x104) != id {
            continue;
        }
        let species = name("D", id).map_or_else(|| format!("No. {id}"), str::to_string);
        let own = Some(text(&p[at..at + 32])).filter(|n| !n.is_empty()).unwrap_or_else(|| species.clone());
        let group = if i < PARTY_SLOTS { "Party" } else { "Box" };
        let row = unique(&mut seen, &format!("{own}, {}", if i < PARTY_SLOTS { i + 1 } else { i + 1 - PARTY_SLOTS }));
        let row = row.as_str();
        b.info(&[group, row, "Digimon"], species);
        b.info(&[group, row, "Level"], u32_at(&p, at + 0x60));
        // In thousandths; it decides how far the level can go.
        if u32_at(&p, at + 0x100) <= 100_000 {
            b.ranged(&[group, row, "Talent"], at + 0x100, Kind::PartsI32(1000), 0, 100);
        }
        b.ranged(&[group, row, "Bond (%)"], at + 0x13C, Kind::CentsF32, 0, 100);
        b.pick(&[group, row, "Personality"], at + 0xEE, Kind::U8, &personalities);
    }

    let mut seen = vec![];
    for at in (0..ITEM_SLOTS).map(|i| ITEMS + i * ITEM) {
        let Some(item) = name("I", u32_at(&p, at + 4)) else { continue };
        if u32_at(&p, at + 8) > 0 {
            b.ranged(&["Items", &unique(&mut seen, item)], at + 8, Kind::U32, 1, 999);
        }
    }
    Some(b.finish(KIND, Checksum::Repack(encrypt)).with_note(tx("Close the game and turn off Steam cloud saves first. The save's encryption is handled.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut p = vec![0u8; SIZE];
        p[..START.len()].copy_from_slice(START);
        let mut put = |at: usize, b: &[u8]| p[at..at + b.len()].copy_from_slice(b);
        put(AGENT + 0x10, b"Player");
        put(AGENT + 0x58, &5000u32.to_le_bytes());
        put(AGENT + 0x5C, &12u32.to_le_bytes());
        put(AGENT + 0x64, &3u32.to_le_bytes());
        for (slot, id, name) in [(0, 843u32, "Gabumon"), (2, 385, ""), (PARTY_SLOTS, 842, "Pal")] {
            let at = PARTY + slot * DIGIMON;
            put(at, &id.to_le_bytes());
            put(at + 4, name.as_bytes());
            put(at + 4 + 0x104, &id.to_le_bytes());
            put(at + 4 + 0x60, &15u32.to_le_bytes());
            put(at + 4 + 0x100, &15_050u32.to_le_bytes());
            put(at + 4 + 0x13C, &2_500f32.to_le_bytes());
            put(at + 4 + 0xEE, &[4]);
        }
        for (slot, id, n) in [(0, 1u32, 5u32), (1, 800, 1), (3, 301, 7), (4, 2, 0)] {
            let at = ITEMS + slot * ITEM;
            put(at + 4, &id.to_le_bytes());
            put(at + 8, &n.to_le_bytes());
        }
        encrypt(&mut p);
        p
    }

    #[test]
    fn money_digimon_and_items() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert!(doc.to_bytes().unwrap() == d);
        assert_eq!(doc.view["Agent"], json!({"Name": "Player", "Yen": 5000, "Anomaly Points": 12, "Agent rank": 3}));
        assert_eq!(doc.view["Party"]["Gabumon, 1"], json!({"Digimon": "Gabumon", "Level": 15, "Talent": 15.05, "Bond (%)": 25.0, "Personality": "Reckless"}));
        assert_eq!(doc.view["Party"]["Machinedramon, 3"]["Digimon"], "Machinedramon");
        assert_eq!(doc.view["Box"]["Pal, 1"]["Digimon"], "Agumon");
        assert_eq!(doc.view["Items"], json!({"HP Capsule I": 5, "Gravel Dataset": 7}));
        doc.set("/Agent/Yen", 9_999_999.into()).unwrap();
        doc.set("/Party/Gabumon, 1/Talent", 100.into()).unwrap();
        doc.set("/Box/Pal, 1/Bond (%)", 100.into()).unwrap();
        doc.set("/Box/Pal, 1/Personality", "Sly".into()).unwrap();
        doc.set("/Items/Gravel Dataset", 999.into()).unwrap();
        for (p, v) in [("/Agent/Yen", 10_000_000), ("/Party/Gabumon, 1/Talent", 101), ("/Items/Gravel Dataset", 1000)] {
            assert!(doc.set(p, v.into()).is_err(), "{p}");
        }
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_ne!(&out[AGENT..AGENT + 0x100], &d[AGENT..AGENT + 0x100]);
        assert_eq!(&out[AGENT + 0x100..], &d[AGENT + 0x100..]);
    }

    #[test]
    fn other_files_are_left_alone() {
        assert!(parse(&vec![0; SIZE]).is_none());
        assert!(parse(&sample()[16..]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("0000.bin", &sample(), 8);
    }
}
