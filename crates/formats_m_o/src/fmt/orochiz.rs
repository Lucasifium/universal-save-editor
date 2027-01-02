//! Warriors Orochi Z (PC) saves (`save.dat`): 96 officers in records of 220 bytes, each with eight
//! weapons, and a byte sum near the end. The places come from the
//! universal-koei-tecmo-save-editor project (MIT, see THIRD_PARTY_NOTICES).

use super::bytes::{put32, u16_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Warriors Orochi Z save";
const SIZE: usize = 0x25F48;
const SUM: usize = 0x25F24;
const OFFICERS: usize = 0xC;
const OFFICER: usize = 0xDC;
const COUNT: usize = 96;
const WEAPON: usize = 0x18;
/// A weapon slot without a weapon.
const NO_WEAPON: u16 = 414;
const GROWTH_POINTS: usize = 0x5E30;

fn sum(d: &[u8]) -> u32 {
    d[..SUM].iter().fold(0, |s: u32, &b| s.wrapping_add(u32::from(b)))
}

fn fix(d: &mut Vec<u8>) {
    if d.len() == SIZE {
        let s = sum(d);
        put32(d, SUM, s);
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && u16_at(d, 4) == Some(2) && u32_at(d, 8) == Some(3000) && u32_at(d, SUM) == Some(sum(d))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Warriors Orochi Z save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Army", tx("Growth points")], GROWTH_POINTS, Kind::U32, 0, 99_999);
    for i in 0..COUNT {
        let at = OFFICERS + i * OFFICER;
        let name = super::dw4h::NAMES.get(i).map_or_else(|| format!("Officer {}", i + 1), |n| n.to_string());
        b.bits(&["Officers", &name, "Level"], at, Kind::U8, 0, 8, 1, 1, 99);
        b.ranged(&["Officers", &name, "Experience"], at + 16, Kind::U32, 0, 220_000);
        for (stat, k, hi) in [("Life", 4, 480), ("Musou", 6, 240), ("Attack", 8, 480), ("Defense", 10, 480), ("Speed", 12, 240)] {
            b.ranged(&["Officers", &name, stat], at + k, Kind::U16, 1, hi);
        }
        for w in 0..8 {
            let p = at + 0x14 + w * WEAPON;
            if u16_at(d, p).is_some_and(|id| id < NO_WEAPON) {
                b.ranged(&["Weapons", &format!("{name} {}", w + 1), tx("Attack bonus")], p + 7, Kind::U8, 0, 20);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put16;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        put16(&mut d, 4, 2);
        put32(&mut d, 8, 3000);
        put32(&mut d, GROWTH_POINTS, 1200);
        for i in 0..COUNT {
            let at = OFFICERS + i * OFFICER;
            d[at] = 6;
            for (k, v) in [136, 106, 107, 115, 118].into_iter().enumerate() {
                put16(&mut d, at + 4 + 2 * k, v);
            }
            put32(&mut d, at + 16, 6301);
            for w in 0..8 {
                put16(&mut d, at + 0x14 + w * WEAPON, if w < 2 { w as u16 } else { NO_WEAPON });
            }
        }
        fix(&mut d);
        d
    }

    #[test]
    fn officers_open_and_the_sum_follows() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Officers"]["Zhao Yun"], json!({"Level": 7, "Experience": 6301, "Life": 136, "Musou": 106, "Attack": 107, "Defense": 115, "Speed": 118}));
        assert_eq!(doc.view["Weapons"].as_object().unwrap().len(), 192);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Officers/Officer 96/Attack", json!(480)).unwrap();
        doc.set("/Weapons/Zhao Yun 1/Attack bonus", json!(20)).unwrap();
        assert!(looks(&doc.to_bytes().unwrap()));
    }

    #[test]
    fn a_wrong_sum_is_refused() {
        let mut d = sample();
        d[0x100] ^= 1;
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.dat", &sample(), 20);
    }
}
