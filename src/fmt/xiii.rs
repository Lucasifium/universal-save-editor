//! XIII (`<profile>.pro`): ten saves of 2,048 bytes each, then the profile's settings. A save has
//! its title, when it was made and a zlib stream with its length before it. Inside is the map and
//! the player with everything carried, written out as text: a class and a name, then its values
//! between braces.

use super::fields::{Builder, Checksum};
use super::zlib::{unzlib, zlib};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "XIII profile";
const SLOTS: usize = 10;
const SLOT: usize = 0x800;
const LEN: usize = 25_600;
/// Months, days and the time after the title.
const DATE: usize = 8;

/// The class, the value, its name on the screen and the most of it.
const VALUES: [(&str, &str, &str, i64); 19] = [
    ("XIII.XIIIPlayerPawn", "Health", "Health", 150),
    ("XIII.GiletMk1", "Charge", "Armor", 100),
    ("XIII.Casque", "Charge", "Helmet", 100),
    ("XIII.MedKit", "Charge", "Medkits", 20),
    ("XIII.FullMedKit", "Charge", tx("Full medkits"), 20),
    ("XIII.c9mmAmmo", "AmmoAmount", tx("9 mm rounds"), 200),
    ("XIII.c44Ammo", "AmmoAmount", tx(".44 rounds"), 45),
    ("XIII.PompeAmmo", "AmmoAmount", "Shotgun shells", 45),
    ("XIII.MiniUziAmmo", "AmmoAmount", tx("Uzi rounds"), 250),
    ("XIII.KalashAmmo", "AmmoAmount", tx("Kalash rounds"), 250),
    ("XIII.M16Ammo", "AmmoAmount", tx("M16 rounds"), 250),
    ("XIII.M16GrenadAmmo", "AmmoAmount", tx("M16 grenades"), 15),
    ("XIII.M60Ammo", "AmmoAmount", tx("M60 rounds"), 350),
    ("XIII.bmg50Ammo", "AmmoAmount", tx("Sniper rounds"), 35),
    ("XIII.BoltAmmo", "AmmoAmount", tx("Crossbow bolts"), 45),
    ("XIII.BazookAmmo", "AmmoAmount", "Rockets", 10),
    ("XIII.GrenadAmmo", "AmmoAmount", "Grenades", 15),
    ("XIII.TKnifeAmmo", "AmmoAmount", "Throwing knives", 40),
    ("XIII.XIIIThingsToSave", "Health", "", 150),
];

struct Save {
    title: String,
    /// Where the packed length stands.
    head: usize,
    /// Where the packed stream starts and ends.
    packed: Range<usize>,
    data: Vec<u8>,
    /// Where the length of the text stands, and the text itself.
    text_len: usize,
    text: Range<usize>,
}

/// A number in the engine's short form, and where it ends. (Two bytes are enough for these files.)
fn index(d: &[u8], at: usize) -> Option<(usize, usize)> {
    let first = *d.get(at)? as usize;
    if first & 0x40 == 0 {
        return Some((first & 0x3F, at + 1));
    }
    let second = *d.get(at + 1)? as usize;
    (second < 0x80).then_some((first & 0x3F | second << 6, at + 2))
}

fn short(n: usize) -> Vec<u8> {
    if n < 0x40 { vec![n as u8] } else { vec![(n & 0x3F | 0x40) as u8, (n >> 6) as u8] }
}

/// The save in this place, when there is one.
fn save(d: &[u8], slot: usize) -> Option<Save> {
    let start = slot * SLOT;
    let d = d.get(..start + SLOT)?;
    if d[start] != 1 {
        return None;
    }
    let (len, at) = index(d, start + 2)?;
    let title = String::from_utf8_lossy(d.get(at..at + len)?.strip_suffix(&[0])?).trim().to_owned();
    let head = at + len + DATE;
    let (len, at) = index(d, head)?;
    let packed = at + 4..at + len;
    let size = super::bytes::le32_or_0(d, at) as usize;
    let data = unzlib(d.get(packed.clone())?, size.min(0x10000))?;
    // The map, the place in it, one kind of player and its class before the text.
    let class = data.windows(5).position(|w| w == b"XIII\0")?;
    let text_len = class + 5;
    let (len, at) = index(&data, text_len)?;
    data.get(at..at + len)?.starts_with(b"Class=").then_some(())?;
    Some(Save { title, head, packed, text: at..at + len, text_len, data })
}

/// Where the number of this class stands in the text.
fn find(text: &str, class: &str, value: &str) -> Option<Range<usize>> {
    let from = text.find(&format!("Class={class} "))?;
    let end = from + text[from..].find("\r\n}")?;
    let key = format!("\r\n{value}=");
    let at = from + text[from..end].find(&key)? + key.len();
    let end = at + text[at..].find("\r\n")?;
    text[at..end].bytes().all(|b| b.is_ascii_digit()).then_some(at..end)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && (0..SLOTS).any(|i| save(d, i).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    for (i, s) in (0..SLOTS).filter_map(|i| Some((i, save(d, i)?))) {
        let Ok(text) = std::str::from_utf8(&s.data[s.text.clone()]) else { continue };
        let key = format!("{}", i + 1);
        b.info(&["Saves", &key, "Title"], s.title);
        for (n, (class, value, label, most)) in VALUES.iter().enumerate().filter(|v| !v.1.2.is_empty()) {
            let now = find(text, class, value).and_then(|at| text[at].parse::<i64>().ok());
            if n == 0 && now.is_none() {
                // Left out at full health.
                b.info(&["Saves", &key, label], *most);
            } else if let Some(now) = now {
                b.count(&["Saves", &key, label], now, i64::from(n == 0), *most, format!("{i} {n}"));
            }
        }
    }
    if b.is_empty() {
        return Err(problem!(Nothing, "this profile holds no saves").into());
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(store)))
}

fn store(d: &mut Vec<u8>, edits: &[(Arc<str>, String)]) -> Result<(), String> {
    const DAMAGED: &str = "a save in this profile is damaged";
    const NO_ROOM: &str = "the save no longer fits in its place in the profile";
    let mut slots: BTreeMap<usize, Vec<(usize, &str)>> = BTreeMap::new();
    for (tag, value) in edits {
        let (slot, n) = tag.split_once(' ').ok_or(DAMAGED)?;
        let n: usize = n.parse().map_err(|_| DAMAGED)?;
        let changes = slots.entry(slot.parse().map_err(|_| DAMAGED)?).or_default();
        changes.push((n, value));
        // The health is kept once more with the state of the map.
        if n == 0 {
            changes.push((VALUES.len() - 1, value));
        }
    }
    for (slot, changes) in slots {
        let s = save(d, slot).ok_or(DAMAGED)?;
        let mut text = std::str::from_utf8(&s.data[s.text.clone()]).map_err(|_| DAMAGED)?.to_owned();
        for (n, value) in changes {
            let (class, name, ..) = VALUES.get(n).ok_or(DAMAGED)?;
            if let Some(at) = find(&text, class, name) {
                text.replace_range(at, value);
            }
        }
        if text.len() >= 0x2000 {
            return Err(NO_ROOM.into());
        }
        let data = [&s.data[..s.text_len], &short(text.len()), text.as_bytes(), &s.data[s.text.end..]].concat();
        let packed = zlib(&data, 9);
        let new = [short(packed.len() + 4), (data.len() as u32).to_le_bytes().to_vec(), packed].concat();
        let end = (slot + 1) * SLOT;
        if s.head + new.len() > end {
            return Err(NO_ROOM.into());
        }
        d[s.head..s.packed.end].fill(0);
        d[s.head..s.head + new.len()].copy_from_slice(&new);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let text = "Class=XIII.XIIIPlayerPawn Name=XIIIPlayerPawn3\r\n{\r\nHealth=58\r\n}\r\nClass=XIII.c9mmAmmo Name=c9mmAmmo2\r\n{\r\nAmmoAmount=26\r\n}\r\nClass=XIII.XIIIThingsToSave Name=XIIIThingsToSave0\r\n{\r\nHealth=58\r\n}\r\n";
        let data = [&b"\x0bmap01a.unr\0\x05Spot\0\0\x01\x05XIII\0"[..], &short(text.len()), text.as_bytes(), b"\x05Song\0"].concat();
        let packed = zlib(&data, 9);
        let title = b"Quay 33\0";
        let mut d = [&[1, 3, title.len() as u8][..], title, &[0; DATE], &short(packed.len() + 4), &(data.len() as u32).to_le_bytes(), &packed].concat();
        d.resize(LEN, 0);
        d
    }

    #[test]
    fn a_save_is_changed_in_its_place() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Saves/1/Health", 150.into()).unwrap();
        doc.set("/Saves/1/9 mm rounds", 5.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), LEN);
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let s = save(&out, 0).unwrap();
        assert_eq!(String::from_utf8_lossy(&s.data[s.text.clone()]).matches("Health=150").count(), 2);
        assert!(s.data.ends_with(b"\x05Song\0"));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
