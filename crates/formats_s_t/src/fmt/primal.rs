//! Primal on the PlayStation 2: the energy of Jen's four demon forms. The files `entregmain` (a
//! realm) and `entregnexus` (the Nexus) keep everything that stands in a place, and the one of the
//! place where the game was saved holds Jen herself.
//!
//! Each file is `sg09` (or `sg08`), the CRC-32/BZIP2 of the packed bytes, their length, the
//! unpacked length, and zlib data that never looks back more than 8 KB; what follows is left over.
//! Jen's record starts with `jen:jen`, and its values each follow a u32 with their number.

use super::bytes::{f32_at, le32, u32_at};
use super::fields::{Builder, Checksum, Kind};
use super::small_window;
use super::sums::crc32_bzip2;
use super::zlib;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Primal save";
const HEAD: usize = 16;
/// Zlib's own first bytes for a window of 8 KB.
const ZLIB: [u8; 2] = [0x58, 0x85];
const WINDOW_BITS: u8 = 13;
const LARGEST: usize = 4 << 20;

const JEN: &[u8] = b"\xBD\x1D\x1B\0jen:jen\0";
/// From the start of what is searched for: the number of the first form's switch (the others are
/// 8 bytes before the last), and its energy (each 16 bytes on, with the most it can be behind it).
const SWITCH: usize = 0x58;
const ENERGY: usize = 0x130;
/// In the order the game gives them, one in each realm.
const FORMS: [&str; 4] = ["Ferai", "Undine", "Wraith", "Djinn"];

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if !matches!(d.get(..4)?, b"sg08" | b"sg09") || d.get(HEAD..HEAD + 2)? != ZLIB {
        return None;
    }
    let (packed, size) = (le32(d, 8) as usize, le32(d, 12) as usize);
    let z = d.get(HEAD..HEAD.checked_add(packed)?)?;
    (size <= LARGEST && crc32_bzip2(z) == le32(d, 4)).then(|| zlib::unzlib(z, size))?
}

/// Where the numbers of Jen's record count from.
fn jen(p: &[u8]) -> Option<usize> {
    let at = memchr::memmem::find(p, JEN)?;
    (0..4).all(|i| form(p, at, i).is_some()).then_some(at)
}

/// Whether Jen has the form, and where its energy is with the most it can be.
fn form(p: &[u8], jen: usize, i: usize) -> Option<(bool, usize, f32)> {
    let (switch, energy) = (jen + SWITCH - i * 8, jen + ENERGY + i * 16);
    let tag = |at, n: usize| u32_at(p, at) == Some(n as u32);
    if !tag(switch, 4 + i) || !tag(energy, 0x0100_0004 + i) || !tag(energy + 8, 0x0100_0009 + i) {
        return None;
    }
    let (now, most) = (f32_at(p, energy + 4)?, f32_at(p, energy + 12)?);
    let known = u32_at(p, switch + 4).filter(|n| *n < 2)? == 1;
    (now >= 0.0 && now <= most && (1.0..=10_000.0).contains(&most)).then_some((known, energy + 4, most))
}

pub fn looks(d: &[u8]) -> bool {
    unpack(d).is_some_and(|p| jen(&p).is_some())
}

/// A place that no longer fits leaves the file as it is, which the check after saving reports.
fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    if unpack(outer).as_deref() == Some(inner) {
        return out;
    }
    let z = small_window::zlib(inner, WINDOW_BITS);
    if let Some(room) = out.get_mut(HEAD..HEAD + z.len()) {
        room.copy_from_slice(&z);
        for (at, n) in [(4, crc32_bzip2(&z)), (8, z.len() as u32), (12, inner.len() as u32)] {
            out[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (p, at) = unpack(d).and_then(|p| jen(&p).map(|at| (p, at))).ok_or(problem!(OtherFile, "This is not a Primal save the editor knows"))?;
    let mut b = Builder::new(&p);
    b.inside(d, put);
    for (i, name) in FORMS.into_iter().enumerate() {
        let Some((known, energy, most)) = form(&p, at, i) else { continue };
        b.info(&["Forms", name, tx("Unlocked")], known);
        b.ranged(&["Forms", name, tx("Energy")], energy, Kind::F32, 0, most as i64);
        b.info(&["Forms", name, tx("Max energy")], most as i64);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut p: Vec<u8> = (0..30_000u32).flat_map(|i| (i % 700).to_le_bytes()).collect();
        let at = 50_000;
        p[at..at + 0x180].fill(0);
        p[at..at + JEN.len()].copy_from_slice(JEN);
        let mut write = |from: usize, v: u32| p[at + from..at + from + 4].copy_from_slice(&v.to_le_bytes());
        for i in 0..4 {
            let n = i as u32;
            write(SWITCH - i * 8, 4 + n);
            write(SWITCH - i * 8 + 4, u32::from(i < 2));
            write(ENERGY + i * 16, 0x0100_0004 + n);
            write(ENERGY + i * 16 + 4, (90.5 + n as f32).to_bits());
            write(ENERGY + i * 16 + 8, 0x0100_0009 + n);
            write(ENERGY + i * 16 + 12, (200.0 + n as f32 * 100.0).to_bits());
        }
        let z = small_window::zlib(&p, WINDOW_BITS);
        let mut d = b"sg09".to_vec();
        for n in [crc32_bzip2(&z), z.len() as u32, p.len() as u32] {
            d.extend(n.to_le_bytes());
        }
        d.extend(z);
        d.resize(32_768, 7);
        d
    }

    #[test]
    fn energy_is_packed_again() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Forms"]["Undine"], serde_json::json!({"Unlocked": true, "Energy": 91.5, "Max energy": 300}));
        assert_eq!(doc.view["Forms"]["Djinn"]["Unlocked"], false);
        assert!(doc.set("/Forms/Ferai/Energy", 201.into()).is_err());
        doc.set("/Forms/Ferai/Energy", 200.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let (old, new) = (unpack(&d).unwrap(), unpack(&out).unwrap());
        assert!(old.iter().zip(&new).filter(|(a, b)| a != b).count() <= 4);
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let mut bad = d.clone();
        bad[40] ^= 1;
        assert!(!looks(&bad) && !looks(&d[..100]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("entregnexus", &sample(), 30);
    }
}
