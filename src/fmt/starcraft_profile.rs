//! StarCraft player files (`Characters\<name>.spc`), with how far the player got in each campaign.
//! Like a saved game it is made of sections, packed one block at a time; StarCraft: Remastered
//! packs them with zlib and adds a second section with the name.

use super::bytes::{size_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use super::implode::{explode, implode};
use super::zlib::{unzlib, zlib};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "StarCraft profile";
pub const KIND_REMASTERED: &str = "StarCraft: Remastered profile";

const SIZE: usize = 112;
const START: usize = 12;
const LARGEST: usize = 1024;
const MAGIC: u32 = 0x0011_2233;
/// The last mission of every campaign, counted through all of them.
const CAMPAIGNS: [(&str, usize, u32); 6] = [
    ("Terran (StarCraft)", 0x2C, 12),
    ("Zerg (StarCraft)", 0x28, 22),
    ("Protoss (StarCraft)", 0x30, 32),
    ("Protoss (Brood War)", 0x3C, 40),
    ("Terran (Brood War)", 0x38, 49),
    ("Zerg (Brood War)", 0x34, 65),
];

/// A CRC-32 without the last step.
fn sum(d: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(d);
    !c.sum()
}

pub fn looks(d: &[u8]) -> bool {
    (START + 8..=LARGEST).contains(&d.len()) && u32_at(d, 4) == Some(1) && size_at(d, 8).is_some_and(|n| n < SIZE && START + n <= d.len())
}

/// The unpacked player, whether zlib was used, and where the section ends.
fn player(d: &[u8]) -> Option<(Vec<u8>, bool, usize)> {
    let end = START + size_at(d, 8)?;
    let packed = d.get(START..end)?;
    let remastered = packed.first() == Some(&0x78);
    let out = if remastered { unzlib(packed, SIZE)? } else { explode(packed, SIZE).filter(|b| b.len() == SIZE)? };
    (u32_at(d, 0)? == sum(&out) && u32_at(&out, 0)? == MAGIC).then_some((out, remastered, end))
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some((_, remastered, end)) = player(outer) else { return vec![] };
    let packed = if remastered { zlib(inner, 6) } else { implode(inner) };
    [&sum(inner).to_le_bytes()[..], &outer[4..8], &(packed.len() as u32).to_le_bytes(), &packed, &outer[end..]].concat()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (inner, remastered, _) = player(d).ok_or(problem!(OtherFile, "not a player file"))?;
    let mut b = Builder::new(&inner);
    for (name, at, last) in CAMPAIGNS {
        let now = u32_at(&inner, at).unwrap_or(0);
        let mut steps = vec![(tx("Not started").to_owned(), 0), (tx("Every mission").to_owned(), u64::from(last))];
        if now != 0 && now != last {
            steps.insert(1, (tx("Partway").to_owned(), now.into()));
        }
        b.pick(&["Campaigns", name], at, Kind::U32, &steps);
    }
    b.inside(d, put);
    let kind = if remastered { KIND_REMASTERED } else { KIND };
    Ok(b.finish(kind, Checksum::None).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save(remastered: bool, reached: [u32; 6]) -> Vec<u8> {
        let mut inner = MAGIC.to_le_bytes().to_vec();
        inner.resize(SIZE, 0);
        inner[12..18].copy_from_slice(b"Player");
        for ((_, at, _), n) in CAMPAIGNS.into_iter().zip(reached) {
            inner[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        let packed = if remastered { zlib(&inner, 6) } else { implode(&inner) };
        let mut d = [&sum(&inner).to_le_bytes()[..], &1u32.to_le_bytes(), &(packed.len() as u32).to_le_bytes(), &packed].concat();
        if remastered {
            d.extend([5; 31]);
        }
        d
    }

    #[test]
    fn opens_campaigns() {
        for (remastered, kind) in [(false, KIND), (true, KIND_REMASTERED)] {
            let d = save(remastered, [8, 0, 0, 40, 0, 0]);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, kind);
            assert_eq!(doc.to_bytes().unwrap(), d);
            crate::edit_fuzz::edits_hold("sample", &d, 30);
            assert_eq!(doc.view["Campaigns"]["Terran (StarCraft)"], json!("Partway"));
            assert_eq!(doc.view["Campaigns"]["Protoss (Brood War)"], json!("Every mission"));
            assert_eq!(doc.view["Campaigns"]["Zerg (Brood War)"], json!("Not started"));
            for (name, ..) in CAMPAIGNS {
                doc.set(&format!("/Campaigns/{name}"), json!("Every mission")).unwrap();
            }
            assert_eq!(doc.to_bytes().unwrap(), save(remastered, CAMPAIGNS.map(|c| c.2)));
        }
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save(false, [8, 0, 0, 40, 0, 0]);
        for n in 0..d.len() {
            assert!(!looks(&d[..n]) || parse(&d[..n]).is_err(), "{n}");
        }
        let mut bad = d;
        bad[1] ^= 1;
        assert!(parse(&bad).is_err());
    }
}
