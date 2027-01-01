//! Star Fox 64 and Lylat Wars (Nintendo 64) EEPROM saves (`.eep`, 512 or 2048 bytes, or an
//! emulator's combined `.srm`, whose EEPROM comes first): the medals of every planet, the sound
//! options and the ranking. The save is 0xFE bytes and a 16-bit check, and stands again at 0x100;
//! the game reads the second only when the first is broken.

use super::bytes::be16_or_0;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Star Fox 64 save";
const SAVE: usize = 0x100;
const SUM: usize = 0xFE;
/// In the order of the save. Venom comes twice: by way of Bolse, which has no medal, and Area 6.
const PLANETS: [&str; 16] = [
    "Meteo", "Area 6", "Bolse", "Sector Z", "Sector X", "Sector Y", "Katina", "Macbeth", "Zoness", "Corneria", "Titania", "Aquas",
    "Fortuna", "Solar", "Venom (from Bolse)", "Venom (from Area 6)",
];
const NO_MEDAL: usize = 14;
const MARKS: [(&str, u32); 5] = [("Played", 2), ("Cleared", 0), ("Medal", 1), ("Expert cleared", 3), ("Expert medal", 4)];
const RANKS: usize = 10;
const STOPS: usize = 7;

fn sum(s: &[u8]) -> u16 {
    s[..SUM].iter().fold(0u8, |c, b| (c ^ b).rotate_left(1)) as u16 | 0x9500
}

fn holds(s: &[u8]) -> bool {
    be16_or_0(s, SUM) == sum(s)
}

pub fn looks(d: &[u8]) -> bool {
    matches!(d.len(), 512 | 2048 | 296_960)
        && holds(d)
        && d[..16].iter().all(|b| b >> 5 == 0)
        && d[0x14] <= 2
        && d[0x15..0x18].iter().all(|&v| v <= 99)
        && d[0x36..0x36 + RANKS].iter().all(|&n| usize::from(n) <= STOPS)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Star Fox 64 save").into());
    }
    let mut b = Builder::new(d);
    let list = |names: &[&str]| names.iter().enumerate().map(|(i, n)| (n.to_string(), i as u64)).collect::<Vec<_>>();
    let (yes, modes) = (list(&["No", "Yes"]), list(&["Stereo", "Mono", "Headphones"]));
    for (i, planet) in PLANETS.iter().enumerate() {
        for (mark, bit) in MARKS {
            if i != NO_MEDAL || !mark.to_lowercase().contains("medal") {
                b.pick_bits(&["Planets", planet, mark], i, Kind::U8, bit, 1, &yes);
            }
        }
    }
    b.pick(&["Sound", "Mode"], 0x14, Kind::U8, &modes);
    for (i, name) in ["Music volume", "Voice volume", "Effects volume"].iter().enumerate() {
        b.ranged(&["Sound", name], 0x15 + i, Kind::U8, 0, 99);
    }
    for i in 0..RANKS {
        let row = format!("Place {}", i + 1);
        let stops = usize::from(d[0x36 + i]);
        let name: String = d[0x18 + 3 * i..][..3].iter().map(|&c| if c.is_ascii_graphic() { c as char } else { ' ' }).collect();
        // Nine bits of each planet's number are its hits.
        let hits: u32 = (0..stops).map(|k| be16_or_0(d, 0x5E + 2 * (STOPS * i + k))).map(|n| u32::from(n >> 8 | (n & 8) << 5)).sum();
        b.info(&["Ranking", &row, "Name"], name.trim());
        b.info(&["Ranking", &row, "Hits"], hits);
        b.info(&["Ranking", &row, "Planets"], stops);
        b.info(&["Ranking", &row, "Lives"], d[0x40 + i]);
    }
    Ok(b.finish(KIND, Checksum::Against(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>, old: &[u8]) {
    let n = sum(d).to_be_bytes();
    d[SUM..SAVE].copy_from_slice(&n);
    // The second copy follows when it was the same before.
    if old[..SAVE] == old[SAVE..2 * SAVE] {
        d.copy_within(..SAVE, SAVE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(len: usize) -> Vec<u8> {
        let mut d = vec![0u8; len];
        d[9] = 0x05;
        d[0x15..0x18].fill(99);
        d[0x18..0x1B].copy_from_slice(b"FOX");
        d[0x36] = 2;
        d[0x40] = 5;
        // 262 hits at the first planet, 10 at the second.
        d[0x5E..0x62].copy_from_slice(&[6, 0x9F, 10, 0x07]);
        let n = sum(&d).to_be_bytes();
        d[SUM..SAVE].copy_from_slice(&n);
        d.copy_within(..SAVE, SAVE);
        d
    }

    #[test]
    fn a_medal_is_written_to_both_copies() {
        for len in [512, 2048] {
            let d = sample(len);
            let mut doc = crate::fmt::parse_binary(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (KIND, d.clone()));
            assert_eq!((&doc.view["Planets"]["Corneria"]["Cleared"], &doc.view["Planets"]["Corneria"]["Medal"]), (&"Yes".into(), &"No".into()));
            assert_eq!((&doc.view["Ranking"]["Place 1"]["Name"], &doc.view["Ranking"]["Place 1"]["Hits"]), (&"FOX".into(), &272.into()));
            assert!(doc.view.pointer("/Planets/Venom (from Bolse)/Medal").is_none());
            doc.set("/Planets/Corneria/Medal", "Yes".into()).unwrap();
            assert!(doc.set("/Sound/Music volume", 100.into()).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!(out[9], 0x07);
            assert_eq!(out[..SAVE], out[SAVE..2 * SAVE]);
            assert!(looks(&out));
        }
    }

    #[test]
    fn a_different_second_copy_stays() {
        let mut d = sample(512);
        d[SAVE..].fill(0xAA);
        let mut doc = parse(&d).unwrap();
        doc.set("/Sound/Mode", "Mono".into()).unwrap();
        assert!(doc.to_bytes().unwrap()[SAVE..].iter().all(|&b| b == 0xAA));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Star Fox 64.eep", &sample(512), 20);
    }
}
