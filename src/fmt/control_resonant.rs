//! CONTROL Resonant saves (`slot-N_…-persi-global`): `RMDB`, version 2 twice and a CRC-32 of the
//! rest. Then a list of numbers, each under a hashed name, a list of flags, and more that is not
//! read here. The layout and the names are from control-resonant-save-editor (MIT).

use super::bytes::{le32, le32_or_0, put32, size_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "CONTROL Resonant save";

const NUMBERS: usize = 24;
const MOST: i64 = 999_999;
/// Source, the money of the game, runs higher.
const MOST_SOURCE: i64 = 99_999_999;
const SOURCE: u64 = 0x1E32_CDB1_862A_A913;

const ITEMS: [(&str, &str, u64); 28] = [
    ("Upgrades", "Living Shard", 0xF3E7_08BD_9390_6554),
    ("Upgrades", "Power Upgrade Point", 0xE695_B0BE_9FE3_A3BE),
    ("Upgrades", "Reset Item", 0x69CB_479D_A32F_0045),
    ("Upgrades", "Health Upgrade Point", 0x5C1A_7E52_2995_AFA1),
    ("Upgrades", "Resonant Token", 0xC987_0F3D_E2B2_0F9C),
    ("Materials", "Corrupted Element", 0xA7C7_16A1_6536_93E1),
    ("Materials", "Distorted Form", 0x9F6E_42F5_CD97_D449),
    ("Materials", "Warped Resonance", 0x828C_9CBD_9A6E_8D11),
    ("Materials", "Edible Glob", 0x2B54_CF77_BDED_2E8F),
    ("Materials", "Fungal Growth", 0x673E_857A_B638_5207),
    ("Materials", "Thriving Spore", 0xB076_1420_D9A3_0847),
    ("Materials", "Ordered Image", 0x5478_9FF7_96E3_D42F),
    ("Materials", "Patterned Thought", 0x05A3_CB2A_7990_8E9D),
    ("Materials", "Undefined Reading", 0x9010_DE74_F749_4E28),
    ("Rare materials", "Aberrant Slivers", 0xFF4A_8966_1846_975B),
    ("Rare materials", "Aberrant Splinter", 0x509A_35E4_0F88_054B),
    ("Rare materials", "Aberrant Fragment", 0xA046_08C2_5B3F_DBA7),
    ("Rare materials", "Aberrant Shard", 0xFFCE_72E1_D6BF_389E),
    ("Rare materials", "Aberrant Cuts", 0xC4BD_725F_3F62_78E5),
    ("Rare materials", "Aberrant Remnant", 0xB05D_A09E_8543_F38A),
    ("Charm parts", "Nostalgic Echo", 0x9FDD_CFA0_5D61_8794),
    ("Charm parts", "Quiet Echo", 0xE35C_E2C3_B106_3120),
    ("Charm parts", "Violent Echo", 0x5CB3_F179_5376_4F0E),
    ("Charm parts", "Mourning Echo", 0x70E4_C94E_4460_1B52),
    ("Charm parts", "Panicked Echo", 0x3484_AEA8_A081_E812),
    ("Charm parts", "Odd Echo", 0x120D_84BF_C002_6E94),
    ("Upgrades", "Source", 0x1E32_CDB1_862A_A913),
    ("Upgrades", "Talent Point", 0x4A29_A12B_B3EB_C356),
];

fn number_at(d: &[u8], at: usize) -> Option<(u64, f64)> {
    let b = d.get(at..at + 16)?;
    Some((u64::from_le_bytes(b[..8].try_into().ok()?), f64::from_le_bytes(b[8..].try_into().ok()?)))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 32 && d.starts_with(b"RMDB\x02\0\0\0\x02\0\0\0") && le32(d, 16) == 23 && le32(d, 20) == 4 && size_at(d, NUMBERS).is_some_and(|n| n <= d.len() / 16)
}

fn sign(d: &mut Vec<u8>) {
    let sum = super::sums::crc32(&d[16..]);
    put32(d, 12, sum);
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("Not a CONTROL Resonant save".into());
    }
    if le32_or_0(d, 12) != super::sums::crc32(&d[16..]) {
        return Err("This CONTROL Resonant save is damaged (its checksum is wrong)".into());
    }
    let mut b = Builder::new(d);
    let start = NUMBERS + 4;
    let count = size_at(d, NUMBERS).unwrap_or(0);
    for (group, name, id) in ITEMS {
        let Some(at) = (0..count).map(|i| start + 16 * i).find(|at| number_at(d, *at).is_some_and(|n| n.0 == id)) else { continue };
        let now = number_at(d, at).map_or(-1.0, |n| n.1);
        let most = if id == SOURCE { MOST_SOURCE } else { MOST };
        if now.fract() == 0.0 && (0.0..=most as f64).contains(&now) {
            b.ranged(&[group, name], at + 8, Kind::F64Int, 0, most);
        }
    }
    if b.is_empty() {
        return Err("This CONTROL Resonant save holds nothing to edit yet".into());
    }
    let rest = start + 16 * count;
    b.info(&["Upgrades", "World level"], size_at(d, rest).and_then(|n| size_at(d, rest + 4 + 9 * n)).unwrap_or(0));
    Ok(b.finish(KIND, Checksum::Custom(sign)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"RMDB\x02\0\0\0\x02\0\0\0\0\0\0\0".to_vec();
        for n in [23u32, 4, 3] {
            d.extend(n.to_le_bytes());
        }
        for (id, n) in [(5u64, 1.5f64), (SOURCE, 120.0), (0xA7C7_16A1_6536_93E1, 7.0)] {
            d.extend(id.to_le_bytes());
            d.extend(n.to_le_bytes());
        }
        d.extend(1u32.to_le_bytes());
        d.extend([1; 9]);
        d.extend(8u32.to_le_bytes());
        d.extend([3; 40]);
        sign(&mut d);
        d
    }

    #[test]
    fn money_and_materials_are_changed() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Upgrades"]["Source"], 120);
        assert_eq!(doc.view["Upgrades"]["World level"], 8);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Materials/Corrupted Element", 1_000_000.into()).is_err());
        doc.set("/Materials/Corrupted Element", 99.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[16..64], d[16..64]);
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn a_damaged_save_is_refused() {
        let d = sample();
        for at in 0..d.len() {
            let _ = parse(&d[..at]);
            let mut bad = d.clone();
            bad[at] ^= 0xFF;
            assert!(parse(&bad).is_err());
            sign(&mut bad);
            let _ = parse(&bad);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &sample(), 30);
    }
}
