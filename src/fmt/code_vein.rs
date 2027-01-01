//! Code Vein (`GameData_Slot<N>v<NNN>.sav`): an Unreal save whose one byte array, `__buffer`, is
//! XORed with a 39-byte key that starts again every 39 bytes (worked out from public saves, whose
//! arrays are mostly zeros). Under it are objects: a name, a count of values, the values (each a
//! name, a type byte and the data) and five more bytes. The `Player` object holds the character;
//! the items are an array of their own inside it. The PlayStation 4 version writes the same.

use super::bytes::{i32_at, size_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Code Vein save";

const KEY: [u8; 39] = [
    0xAA, 0x8F, 0x8E, 0xC8, 0xB1, 0xC6, 0x98, 0x9A, 0xB2, 0x9A, 0xA7, 0x85, 0xBC, 0xB1, 0xC9, 0xB7, 0xB5, 0xAA, 0x9B, 0xCA, 0xCB, 0x8F, 0x8F, 0x96, 0x8C, 0xD4, 0x99, 0x9B, 0x9E, 0x8E, 0x8A, 0x88,
    0xA7, 0xB9, 0x89, 0x8E, 0x9C, 0xB2, 0x95,
];
/// How every game slot starts.
const FIRST: &[u8] = b"\x06\0\0\0Radar\0\x03\0\0\0\x05\0\0\0None\0";
/// The type name of the array, a switch, and then its length.
const ARRAY: &[u8] = b"\x09\0\0\0__buffer\0\x0E\0\0\0ArrayProperty\0";
const BYTES: &[u8] = b"\x0D\0\0\0ByteProperty\0\0";

/// The highest level, and the most Haze a public save holds.
const TOP_LEVEL: i64 = 300;
const MOST_HAZE: i64 = 99_999_999;

fn xor(d: &[u8]) -> Vec<u8> {
    d.iter().zip(KEY.iter().cycle()).map(|(b, k)| b ^ k).collect()
}

/// Where the scrambled bytes are in the file.
fn buffer(d: &[u8]) -> Option<Range<usize>> {
    if !d.starts_with(b"GVAS") {
        return None;
    }
    // The header and its table of versions are a few KB.
    let at = memchr::memmem::find(d.get(..d.len().min(1 << 14))?, ARRAY)?;
    let at = at + ARRAY.len() + 8;
    d.get(at..)?.starts_with(BYTES).then_some(())?;
    let from = at + BYTES.len() + 4;
    let to = from.checked_add(size_at(d, from - 4)?)?;
    (to <= d.len()).then_some(from..to)
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let plain = xor(d.get(buffer(d)?)?);
    looks(&plain).then_some(plain)
}

pub fn pack(old: &[u8], d: &[u8]) -> Result<Vec<u8>, String> {
    let at = buffer(old).filter(|at| at.len() == d.len()).ok_or(problem!(WontFit, "The save no longer fits in its file"))?;
    let mut out = old.to_vec();
    out[at].copy_from_slice(&xor(d));
    Ok(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(FIRST)
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    depth: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let part = self.d.get(self.at..end)?;
        self.at = end;
        Some(part)
    }

    fn u32(&mut self) -> Option<usize> {
        self.take(4).and_then(|b| size_at(b, 0))
    }

    /// A text with its closing zero; a negative length counts 16-bit characters.
    fn text(&mut self) -> Option<&'a [u8]> {
        let n = self.take(4).and_then(|b| i32_at(b, 0))?;
        if n < 0 {
            self.take(usize::try_from(-i64::from(n)).ok()?.checked_mul(2)?)?;
            return Some(b"");
        }
        let text = self.take(n as usize)?;
        Some(text.strip_suffix(&[0]).unwrap_or(text))
    }

    /// Steps over a value and gives where its data is.
    fn value(&mut self, kind: u8) -> Option<Range<usize>> {
        let from = self.at;
        match kind {
            // Numbers, switches and decimals.
            0..=2 => drop(self.take(4)?),
            3 | 5 => drop(self.text()?),
            4 => {
                self.depth += 1;
                if self.depth > 20 {
                    return None;
                }
                self.object(|_, _, _| ())?;
                self.depth -= 1;
            }
            // Text for the player: flags, then its history, which is empty or three texts.
            6 => match self.take(5)?[4] {
                0xFF => {}
                0 => {
                    for _ in 0..3 {
                        self.text()?;
                    }
                }
                _ => return None,
            },
            // Places and directions.
            7 | 9 => drop(self.take(12)?),
            0x0B | 0x14 => {
                let n = self.u32()?;
                self.take(n)?;
            }
            0x0D..=0x0F => {
                for _ in 0..self.u32()? {
                    self.text()?;
                }
            }
            0x11 => {
                let n = self.u32()?.checked_mul(12)?;
                self.take(n)?;
            }
            _ => return None,
        }
        Some(from..self.at)
    }

    /// Reads one object, handing over each value's name, type and place. Gives the object's name.
    fn object(&mut self, mut each: impl FnMut(&'a [u8], u8, Range<usize>)) -> Option<&'a [u8]> {
        let name = self.text()?;
        for _ in 0..self.u32()? {
            let key = self.text()?;
            let kind = self.take(1)?[0];
            let at = self.value(kind)?;
            each(key, kind, at);
        }
        self.take(5)?;
        Some(name)
    }
}

/// The most of one item, for the kinds whose limit public saves show: materials, valuables and
/// Haze items stack to 99, and five of each supply are carried.
fn most(id: &str) -> Option<i64> {
    let is = |start: &str| id.starts_with(start);
    if ["BuildUp_EnhanceBc_", "BuildUp_EnhanceWeapon_", "Expendables_NonEssential_", "Expendables_ReplaceNonEssential_", "Expendables_ReplaceExp_"].iter().any(|s| is(s)) {
        Some(99)
    } else if is("Expendables_Support_") {
        Some(5)
    } else {
        None
    }
}

/// The items carried: how many entries, then for each its id, two bytes, the count and eight bytes.
fn items(b: &mut Builder, d: &[u8], at: Range<usize>) -> Option<()> {
    let mut r = Reader { d: d.get(..at.end)?, at: at.start + 4, depth: 0 };
    let mut found = vec![];
    for _ in 0..r.u32()? {
        let id = r.text()?;
        let count = r.at + 2;
        r.take(14)?;
        let id = std::str::from_utf8(id).ok()?.trim_start_matches("DA_Item_").trim_end_matches("_NAME");
        if let Some(most) = most(id) {
            found.push((id.replace('_', " "), count, most));
        }
    }
    (r.at == at.end).then_some(())?;
    for (name, count, most) in found {
        b.ranged(&["Items", &name], count, Kind::I32, 0, most);
    }
    Some(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Code Vein save").into());
    }
    let (mut haze, mut level, mut shown, mut bag) = (None, None, None, None);
    let mut r = Reader { d, at: 0, depth: 0 };
    // The objects of the levels follow these; they are left as they are.
    while r.at < d.len() && shown.is_none() {
        let start = r.at;
        let read = r.object(|key, kind, at| match (key, kind) {
            (b"HumanContext::Exp", 0) => haze = Some(at.start),
            (b"CharacterContext::Level", 0) => level = Some(at.start),
            (b"ItemComponent::InventoryBuffer", 0x14) => bag = Some(at),
            (b"PlayerLevel", 0) => shown = Some(at.start),
            _ => {}
        });
        read.ok_or_else(|| problem!(Damaged, fmt "the object at {start} can't be read"))?;
    }
    let (Some(haze), Some(level)) = (haze, level) else {
        return Err(problem!(NoPlayer, "the save has no character").into());
    };
    let mut b = Builder::new(d);
    b.ranged(&["Player", "Haze"], haze, Kind::I32, 0, MOST_HAZE);
    b.ranged(&["Player", "Level"], level, Kind::I32, 1, TOP_LEVEL);
    if let Some(at) = shown.filter(|at| u32_at(d, *at) == u32_at(d, level)) {
        b.mirror(&["Player", "Level"], at);
    }
    if let Some(at) = bag {
        items(&mut b, d, at).ok_or(problem!(Damaged, "the items can't be read"))?;
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn fs(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat()
    }

    fn prop(name: &str, kind: u8, data: &[u8]) -> Vec<u8> {
        [&fs(name)[..], &[kind], data].concat()
    }

    fn object(name: &str, of: &[Vec<u8>]) -> Vec<u8> {
        [&fs(name)[..], &(of.len() as u32).to_le_bytes(), &of.concat(), &[0; 5]].concat()
    }

    fn sample() -> Vec<u8> {
        let none = || prop("None", 0, &[0; 4]);
        let number = |name: &str, v: i32| prop(name, 0, &v.to_le_bytes());
        let item = |id: &str, n: i32| [&fs(&format!("DA_Item_{id}_NAME"))[..], &[8, 16], &n.to_le_bytes(), &[0; 8]].concat();
        let items = [&3u32.to_le_bytes()[..], &item("Expendables_ReplaceExp_1", 7), &item("Important_Key_3", 1), &item("BuildUp_EnhanceWeapon_2", 40)].concat();
        let radar = object("Radar", &[none(), prop("Radar_AreaOpened", 0x0D, &[&2u32.to_le_bytes()[..], &fs("a"), &fs("True")].concat()), prop("Radar_Footprints", 0x11, &[&1u32.to_le_bytes()[..], &[1; 12]].concat())]);
        let player = object("Player", &[
            none(),
            prop("CharacterContext::CharacterName", 6, &[&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0][..], &fs("Player")].concat()),
            prop("ItemComponent::InventoryBuffer", 0x14, &[&(items.len() as u32).to_le_bytes()[..], &items].concat()),
            number("CharacterContext::Level", 12),
            number("HumanContext::Exp", 3400),
        ]);
        let signature = object("GameDataSignature", &[none(), number("PlayerLevel", 12)]);
        let plain = [radar, player, signature, b"levels".to_vec()].concat();
        let array = [&(plain.len() as u32).to_le_bytes()[..], &xor(&plain)].concat();
        [b"GVAS header", ARRAY, &(array.len() as u64).to_le_bytes(), BYTES, &array, &fs("None"), &[0; 4]].concat()
    }

    #[test]
    fn haze_level_and_items() {
        let d = sample();
        let plain = open(&d).unwrap();
        assert_eq!(pack(&d, &plain).unwrap(), d);
        let mut doc = parse(&plain).unwrap();
        assert_eq!(doc.view["Player"], serde_json::json!({"Haze": 3400, "Level": 12}));
        assert_eq!(doc.view["Items"], serde_json::json!({"Expendables ReplaceExp 1": 7, "BuildUp EnhanceWeapon 2": 40}));
        assert!(doc.set("/Player/Level", Value::from(301)).is_err());
        assert!(doc.set("/Items/Expendables ReplaceExp 1", Value::from(100)).is_err());
        doc.set("/Player/Level", Value::from(300)).unwrap();
        doc.set("/Player/Haze", Value::from(99_999_999)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(plain.windows(4).filter(|w| *w == 12u32.to_le_bytes()).count(), 2 + out.windows(4).filter(|w| *w == 12u32.to_le_bytes()).count());
        assert_eq!(parse(&open(&pack(&d, &out).unwrap()).unwrap()).unwrap().view, doc.view);
        crate::edit_fuzz::edits_hold("GameData_Slot0v011.sav", &d, 20);
    }

    #[test]
    fn a_cut_save_is_refused() {
        let plain = open(&sample()).unwrap();
        // Up to the end of the `Player` object: what follows it may be missing.
        let end = memchr::memmem::find(&plain, b"GameDataSignature").unwrap() - 5;
        for n in 0..end {
            assert!(parse(&plain[..n]).is_err(), "{n}");
        }
    }
}
