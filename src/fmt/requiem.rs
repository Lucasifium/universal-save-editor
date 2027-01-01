//! Requiem: Avenging Angel (`RWOTFnnn.sav`): the title, one block for each map visited, then the
//! angel. The most health stands before a fixed number a little after the health; the ammunition
//! carried stands before the most of each kind, which is the same in every save.

use super::bytes::{le16_or_0, le32_or_0};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Requiem: Avenging Angel save";
const HEALTH: usize = 0x20;
/// 6.0, after the most health.
const AFTER_MOST: [u8; 4] = [0, 0, 0xC0, 0x40];
const MOST_AMMO: [u16; 5] = [400, 100, 100, 50, 15];
const AMMO: [&str; 5] = [tx("Ammo, type 1"), tx("Ammo, type 2"), tx("Ammo, type 3"), tx("Ammo, type 4"), tx("Ammo, type 5")];

/// The title and where the angel's part starts.
fn angel(d: &[u8]) -> Option<(String, usize)> {
    let (maps, len) = (le32_or_0(d, 4), le32_or_0(d, 12) as usize);
    if le32_or_0(d, 0) != 0x54 || !(1..=64).contains(&maps) || !(1..=64).contains(&len) {
        return None;
    }
    let title = d.get(16..16 + len)?.strip_suffix(&[0])?;
    let mut at = 16 + len;
    for _ in 0..maps {
        if !matches!(d.get(at + 4..at + 9)?, b"maps\\" | b"maps/") {
            return None;
        }
        at = at.checked_add(4 + le32_or_0(d, at) as usize)?;
    }
    (d.len().checked_sub(at)? > 0x200).then(|| (String::from_utf8_lossy(title).into_owned(), at))
}

pub fn looks(d: &[u8]) -> bool {
    angel(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (title, start) = angel(d).ok_or(problem!(OtherFile, "not a Requiem: Avenging Angel save"))?;
    let mut b = Builder::new(d);
    b.info(&["Title"], title);
    let health = le32_or_0(d, start + HEALTH);
    let most = (start + 0xE0..start + 0x140).find(|&at| d[at + 4..at + 8] == AFTER_MOST && (health.max(1)..=400).contains(&le32_or_0(d, at)));
    if let Some(at) = most {
        let most_health = i64::from(le32_or_0(d, at));
        b.ranged(&["Angel", "Health"], start + HEALTH, Kind::U32, 1, most_health);
        // The essence, then the most of it.
        let essence = at + 0x2A;
        if le16_or_0(d, essence + 2) == 200 && le16_or_0(d, essence) <= 200 {
            b.ranged(&["Angel", tx("Essence")], essence, Kind::U16, 0, 200);
        }
    }
    let limits: Vec<u8> = MOST_AMMO.iter().flat_map(|v| v.to_le_bytes()).collect();
    if let Some(at) = d[start..].windows(limits.len()).rposition(|w| w == limits).filter(|at| *at >= 0x200).map(|at| start + at - 20) {
        let carried = MOST_AMMO.iter().enumerate().all(|(i, most)| le16_or_0(d, at + i * 2) <= *most);
        for (i, (name, most)) in AMMO.iter().zip(MOST_AMMO).enumerate().filter(|_| carried) {
            b.ranged(&["Ammunition", name], at + i * 2, Kind::U16, 0, most.into());
        }
    }
    if b.is_empty() {
        return Err(problem!(Layout, "the angel's health isn't where it should be in this save").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fmt::bytes::{put16, put32};

    pub fn sample() -> Vec<u8> {
        let mut d = [0x54u32, 1, 0, 6].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        d.extend(b"START\0");
        d.extend(20u32.to_le_bytes());
        d.extend(b"maps\\manu1.jam\0\0\0\0\0\0");
        let start = d.len();
        d.resize(start + 626, 0);
        put32(&mut d, start + HEALTH, 82);
        put32(&mut d, start + 0x101, 150);
        d[start + 0x105..][..4].copy_from_slice(&AFTER_MOST);
        put16(&mut d, start + 0x12B, 40);
        put16(&mut d, start + 0x12D, 200);
        put16(&mut d, start + 0x20C, 365);
        for (i, most) in MOST_AMMO.iter().enumerate() {
            put16(&mut d, start + 0x220 + i * 2, *most);
        }
        d
    }

    #[test]
    fn health_essence_and_ammo_are_filled() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Angel/Health", 151.into()).is_err());
        for (path, v) in [("/Angel/Health", 150), ("/Angel/Essence", 200), ("/Ammunition/Ammo, type 1", 400), ("/Ammunition/Ammo, type 5", 15)] {
            doc.set(path, v.into()).unwrap();
        }
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
