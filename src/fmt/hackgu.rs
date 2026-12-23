//! .hack//G.U. Vol. 1, 2 and 3 (PlayStation 2): the save folder holds one "dataNN" file per slot,
//! always 63,752 bytes, and a small system file ("<game id>HACKGU1" to 3) with a 44-byte entry per
//! slot: in use +0, the 16-bit sum of all bytes of the slot file +2, and Haseo's level +20.
//! `system_after` keeps it in step, as for the first four games (see `dothack`).
//!
//! From 0x0C a slot has a 36-byte record per character: level, experience toward the next one
//! (0 to 999), GP, HP, SP, four attack and defense values and six elements. Their order and
//! meaning come from public cheat code lists (facts) and were checked on public saves of all three games. The
//! character Grein never plays, so his level tells which volume a save is from.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = ".hack//G.U. save";
const LEN: usize = 63_752;
const RECORDS: usize = 0x0C;
const RECORD: usize = 36;
const ENTRY: usize = 44;

const NAMES: [&str; 32] = [
    "Haseo", "Atoli", "Kuhn", "Pi", "Silabus", "Gaspard", "Piros the 3rd", "Alkaid", "Sakubo", "Endrance", "Antares", "Matsu", "Yata", "Ovan", "Zelkova", "Taihaku", "Gabi", "", "Sirius", "Iyoten",
    "Asta", "", "Bordeaux", "Sakaki", "Kaede", "Hiiragi", "Sophora", "Azure Kite", "Azure Balmung", "Azure Orca", "Negimaru", "Grein",
];

struct Volume {
    name: &'static str,
    /// Grein's level.
    mark: u16,
    /// The highest level.
    top: i64,
    /// Who joins the party.
    party: &'static [usize],
}

const VOLUMES: [Volume; 3] = [
    Volume { name: "Vol. 1: Rebirth", mark: 25, top: 50, party: &[0, 1, 2, 3, 4, 5, 6] },
    Volume { name: "Vol. 2: Reminisce", mark: 72, top: 100, party: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11] },
    Volume { name: "Vol. 3: Redemption", mark: 119, top: 150, party: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 22, 24, 27, 28, 29] },
];

fn u16_at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn volume(d: &[u8]) -> Option<&'static Volume> {
    if d.len() != LEN || d[..8] != [0xA4, 0xBA, 0x83, 0x77, 0x08, 0xF9, 0, 0] {
        return None;
    }
    let level = |who: usize| u16_at(d, RECORDS + RECORD * who);
    VOLUMES.iter().find(|v| v.mark == level(NAMES.len() - 1) && (1..=v.top).contains(&i64::from(level(0))))
}

pub fn looks(d: &[u8]) -> bool {
    volume(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let v = volume(d).ok_or("not a .hack//G.U. slot")?;
    let mut b = Builder::new(d);
    b.info(&["General", "Game"], v.name);
    for &who in v.party {
        let at = RECORDS + RECORD * who;
        let mut set = |k: &str, o: usize, kind: Kind, lo: i64, hi: i64| {
            b.ranged(&["Party", NAMES[who], k], at + o, kind, lo, hi);
        };
        set("Level", 0, Kind::U16, 1, v.top);
        set("Experience", 2, Kind::U16, 0, 999);
        set("GP", 4, Kind::U32, 0, 99_999_999);
        set("HP", 8, Kind::U32, 1, 99_999);
        set("SP", 12, Kind::U32, 1, 99_999);
        for (i, k) in ["Physical attack", "Physical defense", "Magic attack", "Magic defense", "Fire", "Water", "Wind", "Earth", "Light", "Dark"].into_iter().enumerate() {
            set(k, 16 + 2 * i, Kind::U16, 0, 9999);
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(tx("Close the emulator first. The checksum and preview kept for this slot in the save's system file are written again when you save.")))
}

/// The number of a slot file, from its name in the save folder.
pub fn slot_number(name: &str) -> Option<usize> {
    let (folder, file) = name.rsplit_once('/')?;
    let k: usize = file.strip_prefix("data")?.parse().ok()?;
    (folder.contains("HACKGU") && (1..=7).contains(&k)).then_some(k)
}

pub fn is_system(name: &str) -> bool {
    name.rsplit('/').next().and_then(|n| n.split_once("HACKGU")).is_some_and(|(_, n)| ["1", "2", "3"].contains(&n))
}

pub fn system_after(k: usize, sys: &[u8], slot: &[u8]) -> Option<Vec<u8>> {
    let e = (k - 1) * ENTRY;
    if sys.len() < 7 * ENTRY || slot.len() != LEN {
        return None;
    }
    let mut out = sys.to_vec();
    if out[e] != 0 && looks(slot) {
        let sum = slot.iter().fold(0u16, |a, b| a.wrapping_add(u16::from(*b)));
        out[e + 2..e + 4].copy_from_slice(&sum.to_le_bytes());
        out[e + 20..e + 24].copy_from_slice(&u32::from(u16_at(slot, RECORDS)).to_le_bytes());
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(v: &Volume) -> Vec<u8> {
        let mut d = vec![0u8; LEN];
        d[..8].copy_from_slice(&[0xA4, 0xBA, 0x83, 0x77, 0x08, 0xF9, 0, 0]);
        d[RECORDS] = 9;
        d[RECORDS + 8..RECORDS + 10].copy_from_slice(&2380u16.to_le_bytes());
        d[RECORDS + 31 * RECORD..RECORDS + 31 * RECORD + 2].copy_from_slice(&v.mark.to_le_bytes());
        d
    }

    #[test]
    fn every_volume_and_its_system_file() {
        for v in &VOLUMES {
            let d = slot(v);
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            assert_eq!(t.view["Party"].as_object().unwrap().len(), v.party.len());
            t.set("/Party/Haseo/Level", v.top.into()).unwrap();
            assert!(t.set("/Party/Haseo/Level", (v.top + 1).into()).is_err());
            let out = t.to_bytes().unwrap();
            let mut sys = vec![0u8; 7 * ENTRY];
            assert_eq!(system_after(2, &sys, &out).unwrap(), sys);
            sys[ENTRY] = 1;
            let new = system_after(2, &sys, &out).unwrap();
            assert_eq!(i64::from(new[ENTRY + 20]), v.top);
            assert_eq!(u32::from(u16_at(&new, ENTRY + 2)), out.iter().map(|&b| u32::from(b)).sum::<u32>() & 0xFFFF);
        }
        assert!(!looks(&[0; LEN]));
        assert_eq!((slot_number("BASLUS-21258HACKGU1/data03"), slot_number("BASLUS-21258HACKGU1/data08"), slot_number("X/data01")), (Some(3), None, None));
        assert!(is_system("BASLUS-21258HACKGU1/BASLUS-21258HACKGU1") && !is_system("BASLUS-21258HACKGU1/data01"));
    }

    /// Public saves (USE_GU_SAVES, comma-separated single-save files): the system file
    /// already holds the sum of each slot in use, and still does after an edit.
    #[test]
    #[ignore]
    fn real_saves() {
        let mut slots = 0;
        for path in std::env::var("USE_GU_SAVES").unwrap().split(',') {
            let d = std::fs::read(path).unwrap();
            let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
            let Some((_, files)) = crate::fmt::pssave::open(&d, &ext) else { continue };
            let Some(sys) = files.iter().find(|f| is_system(&f.name)) else { continue };
            for f in &files {
                let Some(k) = slot_number(&f.name).filter(|_| looks(&f.data)) else { continue };
                if sys.data[(k - 1) * ENTRY] != 0 {
                    assert_eq!(system_after(k, &sys.data, &f.data).unwrap(), sys.data, "{path} {}", f.name);
                    slots += 1;
                }
            }
        }
        println!("{slots} slots agree");
    }
}
