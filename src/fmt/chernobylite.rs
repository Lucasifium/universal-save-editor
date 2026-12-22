//! Chernobylite `Day<N>.sav` and `SaveGameFile.sav`: an Unreal save that keeps each of the game's
//! own values as a list of bytes, a property `Data` inside a property with the value's name.
//!
//! The item boxes (`InventoryItems`, `StorageItems`) are Unreal lists written into such bytes:
//! per stack its item, a second text with the fitted parts, the amount, the place and the parts.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use serde_json::Value;

const KIND: &str = "Chernobylite save";
const DATA: &[u8] = b"\0\x05\0\0\0Data\0\x0E\0\0\0ArrayProperty\0";
const BYTES: &[u8] = b"\x0D\0\0\0ByteProperty\0\0";

/// Items that stack, with the size of a full stack.
const STACKS: &[(&str, i64)] = &[
    ("Adrenaline", 2),
    ("Alcohol", 3),
    ("Ammo3", 10),
    ("Ammo5", 10),
    ("Ammo7", 20),
    ("AmmoBlaster", 3),
    ("AntiRad", 3),
    ("CeramicPlate", 5),
    ("Chemicals", 30),
    ("ElectronicalParts", 30),
    ("Flammable", 30),
    ("Flare", 3),
    ("GasMaskFilter", 10),
    ("Herbs", 30),
    ("Lockpick", 5),
    ("MechanicalParts", 30),
    ("medicine", 3),
    ("MetalPlate", 5),
    ("Mushrooms", 30),
    ("WeakAntirad", 3),
    ("WeakMedicine", 3),
    ("WeakPsycho", 3),
];

fn i32_at(d: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// The bytes kept under this name: where they start and how many there are.
fn bytes_of(d: &[u8], name: &str) -> Option<(usize, usize)> {
    let head = [&(name.len() as i32 + 1).to_le_bytes(), name.as_bytes(), DATA].concat();
    let at = memchr::memmem::find(d, &head)? + head.len() + 8;
    d.get(at..)?.strip_prefix(BYTES)?;
    let at = at + BYTES.len();
    let n = usize::try_from(i32_at(d, at)?).ok()?;
    d.get(at + 4..(at + 4).checked_add(n)?)?;
    Some((at + 4, n))
}

fn number(d: &[u8], name: &str) -> Option<usize> {
    bytes_of(d, name).filter(|b| b.1 == 4).map(|b| b.0)
}

/// A text with its length and closing NUL in front of `at`, which moves behind it. Texts with
/// other letters are UTF-16 and never name an item of the game.
fn text<'a>(d: &'a [u8], at: &mut usize) -> Option<&'a str> {
    let n = i32_at(d, *at)?;
    let bytes = usize::try_from(n.unsigned_abs()).ok()?.checked_mul(if n < 0 { 2 } else { 1 })?;
    let raw = d.get(*at + 4..(*at + 4).checked_add(bytes)?)?;
    *at += 4 + bytes;
    if n < 0 {
        return Some("");
    }
    std::str::from_utf8(raw.strip_suffix(&[0]).unwrap_or(raw)).ok()
}

/// The stacks of an item box: item and where its amount is.
fn stacks<'a>(d: &'a [u8], name: &str) -> Option<Vec<(&'a str, usize)>> {
    let (start, n) = bytes_of(d, name)?;
    let d = &d[..start + n];
    let count = usize::try_from(i32_at(d, start)?).ok()?;
    let mut at = start + 4;
    if (text(d, &mut at)?, text(d, &mut at)?) != (name, "StructProperty") {
        return None;
    }
    at += 8;
    if text(d, &mut at)? != "InventoryEntry" {
        return None;
    }
    at += 17;
    let mut out = vec![];
    for _ in 0..count {
        let item = text(d, &mut at)?;
        text(d, &mut at)?;
        out.push((item, at));
        at += 16;
        let parts = i32_at(d, at)?;
        at += 4;
        for _ in 0..parts {
            text(d, &mut at)?;
        }
    }
    (at == d.len()).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && memchr::memmem::find(d, b"CGGameInstance_C_").is_some() && bytes_of(d, "InventoryItems").is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    if let Some(at) = number(d, "SkillPoints") {
        b.ranged(&["Skill points"], at, Kind::I32, 0, 999);
    }
    let boxes = [("Backpack", "InventoryItems"), ("Storage", "StorageItems")];
    for (label, name) in boxes {
        let found = stacks(d, name).ok_or("the items can't be read")?;
        let mut i = 0;
        for (item, at) in found {
            let Some((_, most)) = STACKS.iter().find(|s| s.0 == item) else { continue };
            let n = i.to_string();
            b.info(&[label, &n, "Item"], item);
            b.ranged(&[label, &n, "Amount"], at, Kind::F32, 0, *most);
            i += 1;
        }
    }
    if b.is_empty() {
        return Err("no items in this save yet".into());
    }
    let mut doc = b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first."));
    for (label, _) in boxes {
        // The stacks are numbered from 0, so a list is reached by the same names.
        if let Some(Value::Object(m)) = doc.view.get_mut(label).map(Value::take) {
            doc.view[label] = Value::Array(m.into_iter().map(|e| e.1).collect());
        }
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(s: &str) -> Vec<u8> {
        [&(s.len() as i32 + 1).to_le_bytes(), s.as_bytes(), &[0]].concat()
    }

    fn property(name: &str, bytes: &[u8]) -> Vec<u8> {
        let size = (bytes.len() as u64 + 4).to_le_bytes();
        let head = [&(name.len() as i32 + 1).to_le_bytes(), name.as_bytes(), DATA].concat();
        [&head, &size[..], BYTES, &(bytes.len() as i32).to_le_bytes(), bytes].concat()
    }

    fn items(name: &str, all: &[(&str, f32, &[&str])]) -> Vec<u8> {
        let mut out = (all.len() as i32).to_le_bytes().to_vec();
        out.extend([string(name), string("StructProperty"), vec![0; 8], string("InventoryEntry"), vec![0; 17]].concat());
        for (item, n, parts) in all {
            out.extend([string(item), string(item), n.to_le_bytes().to_vec(), vec![0; 12]].concat());
            out.extend((parts.len() as i32).to_le_bytes());
            out.extend(parts.iter().flat_map(|p| string(p)));
        }
        property(name, &out)
    }

    fn made() -> Vec<u8> {
        let head = [b"GVAS".to_vec(), string("CGGameInstance_C_0"), property("SkillPoints", &39i32.to_le_bytes())].concat();
        let bag = items("InventoryItems", &[("AK47", 1.0, &["scope", "drum"]), ("Herbs", 21.5, &[]), ("Ammo5", 10.0, &[])]);
        [head, bag, items("StorageItems", &[("Herbs", 30.0, &[])]), b"rest".to_vec()].concat()
    }

    #[test]
    fn edits_points_and_stacks() {
        let d = made();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Backpack"], serde_json::json!([{"Item": "Herbs", "Amount": 21.5}, {"Item": "Ammo5", "Amount": 10.0}]));
        doc.set("/Backpack/0/Amount", 30.into()).unwrap();
        doc.set("/Skill points", 50.into()).unwrap();
        assert!(doc.set("/Backpack/1/Amount", 11.into()).is_err());
        let new = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(new.view["Backpack"][0]["Amount"].as_f64(), Some(30.0));
        assert_eq!(new.view["Skill points"], 50);
        assert_eq!(new.view["Storage"], doc.view["Storage"]);
    }

    #[test]
    fn damage_is_refused() {
        let d = made();
        for i in 0..d.len() {
            let _ = looks(&d[..i]) && parse(&d[..i]).is_ok();
            for b in [0, 0x7F, 0xFF] {
                let mut bad = d.clone();
                bad[i] = b;
                let _ = parse(&bad);
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(), 30);
    }
}
