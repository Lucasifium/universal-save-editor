//! Saves of Beyond Good & Evil (2003) on PC, slot0.sav to slot4.sav. A record of 15,992 bytes
//! comes first, then every photo Jade has taken as a JPEG picture. The end of the record says
//! where each picture ends, so the last one gives the length of the file. There is no checksum.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Beyond Good & Evil save";

const RECORD: usize = 0x3e78;
/// Seconds played, as a decimal. The same number stands in sally.idx for the list of saves.
const PLAYED: usize = 0xd4c;
const UNITS: usize = 0x380c;
const LAST_PHOTO: usize = 0x3e70;
/// Numbers that are the same in every save.
const FIXED: [(usize, u32); 6] = [(4, 12), (8, 8), (0x31c, 12), (0x350, 12), (0x390, 12), (0x3e4, 12)];

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() >= RECORD && FIXED.iter().all(|(at, v)| u32_at(d, *at) == Some(*v)) && u32_at(d, LAST_PHOTO).map(|n| n as usize) == Some(d.len() - RECORD)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("This is not a Beyond Good & Evil save.".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Player", tx("Units")], UNITS, Kind::I32, 0, 999_999);
    let played = u32_at(d, PLAYED).map(f32::from_bits).filter(|s| (0.0..36_000_000.0).contains(s));
    if let Some(seconds) = played {
        b.info(&["Player", tx("Hours played")], (f64::from(seconds) / 360.0).round() / 10.0);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; RECORD];
        for (at, v) in FIXED.into_iter().chain([(0, 3), (PLAYED, 4500f32.to_bits()), (UNITS, 3400), (LAST_PHOTO, 6)]) {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        d.extend([0xff, 0xd8, 0xff, 0xe0, 0xff, 0xd9]);
        d
    }

    #[test]
    fn units_change_alone() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Player"], serde_json::json!({ "Units": 3400, "Hours played": 1.3 }));
        doc.set("/Player/Units", 50_000.into()).unwrap();
        let mut want = d;
        want[UNITS..UNITS + 4].copy_from_slice(&50_000u32.to_le_bytes());
        assert_eq!(doc.to_bytes().unwrap(), want);
    }

    #[test]
    fn a_save_with_a_photo_cut_short_is_left_alone() {
        let d = sample();
        assert!(!looks(&d[..d.len() - 1]) && !looks(&d[..RECORD]) && !looks(&[]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("slot0.sav", &sample(), 20);
    }
}
