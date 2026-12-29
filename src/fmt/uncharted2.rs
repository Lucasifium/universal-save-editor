//! Uncharted 2: Among Thieves (PlayStation 3): the profile and the save slots, once the console's
//! own layer is off (as RPCS3 keeps them).
//!
//! The body is Blowfish with an HMAC-SHA1 at the end and a CRC-32 of the first part inside. The
//! keys and the places are from apollo-patches (bucanero).

use super::bytes::{be32_or_0, u32_be_at};
use super::crc32;
use super::fields::{Builder, Checksum, Kind};
use crate::apollo::crypt::{blowfish_ecb, Mode};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Uncharted 2 save";
const PROFILE: usize = 0x15AC;
const SLOT: usize = 0x235AC;
const START: [u8; 4] = [0, 0, 0x0A, 0x29];
const KEY: &[u8] = b"(SH[@2>r62%5+QKpy|g6";
const HMAC_KEY: &[u8] = b"xM;6X%/p^L/:}-5QoA+K8:F*M!~sb(WK<E%6sW_un0a[7Gm6,()kHoXY+yI/s;Ba";
const CRC: usize = 0x588;
const EARNED: usize = 0xA68;
const SPENT: usize = 0xA70;
const DIFFICULTY: usize = 0xA78;
/// Every difficulty is open.
const CRUSHING: u32 = 0x1F;
/// What is held, by the word that names it, with its ammo behind it.
const HELD: [(&str, usize, i64); 3] = [("Ammo of the weapon on the left", 0x48CC, 999), ("Ammo of the weapon on the right", 0x48D8, 999), ("Grenades", 0x48F0, 9)];

fn turn(d: &[u8], mode: Mode) -> Option<Vec<u8>> {
    let len = u32_be_at(d, d.len().checked_sub(4)?)? as usize & !7;
    let mut out = d.to_vec();
    // The HMAC is part of the body.
    blowfish_ecb(mode, out.get_mut(8..len.checked_add(8)?).filter(|b| b.len() + 0x28 >= d.len() - 0x20)?, KEY);
    Some(out)
}

fn hmac(d: &[u8]) -> [u8; 20] {
    use hmac::{Hmac, Mac};
    let mut m = <Hmac<sha1::Sha1> as Mac>::new_from_slice(HMAC_KEY).expect("any length will do");
    m.update(&d[8..d.len() - 0x20]);
    m.finalize().into_bytes().into()
}

fn crc(d: &[u8]) -> Option<u32> {
    let len = u32_be_at(d, CRC + 4)? as usize;
    Some(crc32(d.get(CRC + 4..CRC.checked_add(len)?)?))
}

fn open(d: &[u8]) -> Option<Vec<u8>> {
    if !d.starts_with(&START) || !matches!(d.len(), PROFILE | SLOT) {
        return None;
    }
    let p = turn(d, Mode::Decrypt)?;
    let end = p.len() - 0x20;
    (hmac(&p) == p[end..end + 20] && crc(&p)? == be32_or_0(&p, CRC)).then_some(p)
}

fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut p = inner.to_vec();
    let Some(new) = crc(&p) else { return outer.to_vec() };
    p[CRC..CRC + 4].copy_from_slice(&new.to_be_bytes());
    let (new, end) = (hmac(&p), p.len() - 0x20);
    p[end..end + 20].copy_from_slice(&new);
    turn(&p, Mode::Encrypt).unwrap_or_else(|| outer.to_vec())
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let p = open(d)?;
    let mut b = Builder::new(&p);
    b.big_endian = true;
    b.inside(d, put_back);
    if d.len() == PROFILE {
        let earned = i64::from(be32_or_0(&p, EARNED));
        b.info(&["Profile", "Money earned"], earned);
        b.ranged(&["Profile", "Money spent"], SPENT, Kind::U32, 0, earned);
        if be32_or_0(&p, DIFFICULTY) & CRUSHING == CRUSHING {
            b.info(&["Profile", "Crushing difficulty"], true);
        } else {
            b.choose(&["Profile", "Crushing difficulty"], String::new());
        }
    } else {
        for (name, at, most) in HELD.iter().filter(|h| be32_or_0(&p, h.1) != 0) {
            b.ranged(&["Weapons", name], at + 4, Kind::U32, 0, *most);
        }
        if b.is_empty() {
            b.info(&["Weapons", "In hand"], "None");
        }
    }
    Some(b.finish_with(KIND, Checksum::None, Some(apply)).with_note(tx("Close the emulator first.")))
}

fn apply(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    if chosen.iter().any(|c| c.1 == "true") {
        let all = be32_or_0(d, DIFFICULTY) | CRUSHING;
        d[DIFFICULTY..DIFFICULTY + 4].copy_from_slice(&all.to_be_bytes());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(size: usize) -> Vec<u8> {
        let mut p = vec![0; size];
        p[..4].copy_from_slice(&START);
        let mut put = |at: usize, v: u32| p[at..at + 4].copy_from_slice(&v.to_be_bytes());
        put(size - 4, size as u32 - 0x14);
        put(CRC + 4, 0x600);
        if size == PROFILE {
            put(EARNED, 5000);
            put(SPENT, 1200);
            put(DIFFICULTY, 0xF);
        } else {
            for (_, at, _) in &HELD[1..] {
                put(*at, 0x58D2_0069);
                put(at + 4, 5);
            }
        }
        put_back(&[], &p)
    }

    #[test]
    fn both_files_change() {
        let d = sample(PROFILE);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Profile/Money spent", 0.into()).unwrap();
        assert!(doc.set("/Profile/Money spent", 5001.into()).is_err());
        doc.set("/Profile/Crushing difficulty", true.into()).unwrap();
        let p = open(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((be32_or_0(&p, SPENT), be32_or_0(&p, DIFFICULTY)), (0, CRUSHING));
        let d = sample(SLOT);
        let mut doc = parse(&d).unwrap();
        assert!(doc.view["Weapons"].get(HELD[0].0).is_none());
        doc.set("/Weapons/Grenades", 9.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Weapons"]["Grenades"], 9);
    }

    #[test]
    fn a_wrong_sum_is_not_opened() {
        let mut d = sample(PROFILE);
        d[0x800] ^= 1;
        assert!(parse(&d).is_none() && parse(&d[4..]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("uncharted2", &sample(PROFILE), 10);
        crate::edit_fuzz::edits_hold("uncharted2", &sample(SLOT), 10);
    }
}
