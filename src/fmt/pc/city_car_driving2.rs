//! City Car Driving 2.0 (`save_<n>.sav`): the player's money. The file is an Unreal save whose
//! objects lie inside each other, so the values are found by the object they stand in.

use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "City Car Driving 2.0 save";
const CLASS: &[u8] = b"/Game/CCD2/Gameplay/SaveGame/SG_SaveGame.SG_SaveGame_C\0";
const ECONOMY: &[u8] = b"/Game/CCD2/Gameplay/EconomySystem/SG_Economy.SG_Economy_C\0";
/// The highest in public saves.
const MOST: i64 = 1_999_958_595;

/// A property at `at`: its name, type, size and number in a list, then a flag and the value.
/// Returns where the value stands and where the property ends.
fn property(d: &[u8], at: usize, name: &str, kind: &str) -> Option<(usize, usize)> {
    let text = |s: &str| [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat();
    let yes_no = kind == "BoolProperty";
    let size = if yes_no { 0u32 } else { 4 };
    let head = [text(name), text(kind), size.to_le_bytes().to_vec(), vec![0; 4]].concat();
    d.get(at..)?.starts_with(&head).then_some(())?;
    // A yes or no comes before the flag, a number behind it.
    let value = at + head.len() + usize::from(!yes_no);
    let end = at + head.len() + 1 + if yes_no { 1 } else { 4 };
    let flag = if yes_no { end - 1 } else { value - 1 };
    (d.len() >= end && d[flag] == 0 && (!yes_no || d[value] <= 1)).then_some((value, end))
}

/// The money and the box for unlimited money.
fn purse(d: &[u8]) -> Option<(usize, usize)> {
    let from = memchr::memmem::find(d, ECONOMY)? + ECONOMY.len();
    let (money, end) = property(d, from, "Money", "IntProperty")?;
    Some((money, property(d, end, "UnlimitedMoney", "BoolProperty")?.0))
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && memchr::memmem::find(&d[..d.len().min(8_192)], CLASS).is_some() && purse(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let (money, unlimited) = purse(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.ranged(&["Economy", tx("Money")], money, Kind::I32, 0, MOST);
    b.field(&["Economy", tx("Unlimited money")], unlimited, Kind::B8);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"GVAS\x03\0\0\0".to_vec();
        d.extend([0; 40]);
        d.extend(CLASS);
        d.extend([0; 60]);
        d.extend(ECONOMY);
        d.extend(b"\x06\0\0\0Money\0\x0C\0\0\0IntProperty\0\x04\0\0\0\0\0\0\0\0");
        d.extend(5_000i32.to_le_bytes());
        d.extend(b"\x0F\0\0\0UnlimitedMoney\0\x0D\0\0\0BoolProperty\0\0\0\0\0\0\0\0\0\0\0");
        d.extend([7; 40]);
        d
    }

    #[test]
    fn money() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Economy"], serde_json::json!({"Money": 5_000, "Unlimited money": false}));
        doc.set("/Economy/Money", MOST.into()).unwrap();
        doc.set("/Economy/Unlimited money", true.into()).unwrap();
        assert!(doc.set("/Economy/Money", (MOST + 1).into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view["Economy"], serde_json::json!({"Money": MOST, "Unlimited money": true}));
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 5);
        assert!(!looks(&vec![0; d.len()]));
        for n in 0..d.len() {
            looks(&d[..n]);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save_2.sav", &sample(), 30);
    }
}
