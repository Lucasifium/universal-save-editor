//! DOS and early Windows games whose save is one short table: the values are listed in
//! `layouts/`, and the checks here tell each table from any other small file.

use super::bytes::{le16, le32};
use super::classic_pc::CLOSE;
use super::fields::Checksum;
use super::layouts::{always, plain, Layout, Open};

const BIO_MENACE: &str = "Bio Menace save";
const CATACOMB: &str = "Curse of the Catacombs save";
const KILOBLASTER: &str = "Kiloblaster save";
const PRINCE: &str = "Prince of Persia save";
const SIM_TOWER: &str = "SimTower tower";

const fn table(kind: &'static str, text: &'static str, open: fn(&[u8]) -> Option<Open>) -> Layout {
    Layout { kind, text, open, put: None, used: always, checksum: Checksum::None, note: CLOSE }
}

pub const LAYOUTS: &[Layout] = &[
    table(BIO_MENACE, include_str!("layouts/bio_menace.txt"), bio_menace),
    table(CATACOMB, include_str!("layouts/catacomb_curse.txt"), catacomb),
    table(KILOBLASTER, include_str!("layouts/kiloblaster.txt"), kiloblaster),
    table(PRINCE, include_str!("layouts/prince_of_persia.txt"), prince),
    table(SIM_TOWER, include_str!("layouts/simtower.txt"), sim_tower),
];

fn open(d: &[u8], ok: bool) -> Option<Open<'_>> {
    ok.then(|| plain(d, 0, false))?
}

/// The words from `at` on.
fn words(d: &[u8], at: usize, n: usize) -> impl Iterator<Item = u16> + '_ {
    (0..n).map(move |i| le16(d, at + 2 * i))
}

fn bio_menace(d: &[u8]) -> Option<Open<'_>> {
    open(d, d.len() == 131 && d.starts_with(b"BM") && matches!(d[2], b'1'..=b'3') && d[3] == 0)
}

fn catacomb(d: &[u8]) -> Option<Open<'_>> {
    open(d, d.len() > 0x57 && d.starts_with(b"THE CURSE OF THE CATACOMB\x000.01\0"))
}

/// Score, level and what is carried, then nothing but zeros up to the next goal, a round score.
fn kiloblaster(d: &[u8]) -> Option<Open<'_>> {
    let ok = d.len() == 94
        && le32(d, 0) < 10_000_000
        && (1..=30).contains(&le16(d, 4))
        && words(d, 6, 29).all(|w| w <= 10)
        && d[0x40..0x5A].iter().all(|b| *b == 0)
        && le32(d, 0x5A) != 0
        && le32(d, 0x5A) % 10_000 == 0;
    open(d, ok)
}

/// Four words, with nothing to mark them. The second one counts a minute down in twelfths of a
/// second, so it is nearly always too high for the small numbers other short files hold.
fn prince(d: &[u8]) -> Option<Open<'_>> {
    open(d, d.len() == 8 && (1..=60).contains(&le16(d, 0)) && (15..720).contains(&le16(d, 2)) && (1..=14).contains(&le16(d, 4)) && (3..=10).contains(&le16(d, 6)))
}

fn sim_tower(d: &[u8]) -> Option<Open<'_>> {
    open(d, d.len() > 70_000 && d.starts_with(&[0, 0x24]) && (1..=6).contains(&le16(d, 2)) && le32(d, 4) < 1 << 28 && (0..100_000).contains(&le32(d, 0x16)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank(kind: &str) -> Vec<u8> {
        let mut d;
        match kind {
            BIO_MENACE => {
                d = vec![0; 131];
                d[..12].copy_from_slice(b"BM2\0\0\0\0\0Cave");
                (d[0x4F], d[0x50]) = (3, 12);
            }
            CATACOMB => {
                d = b"THE CURSE OF THE CATACOMB\x000.01\0".to_vec();
                d.resize(4_000, 0);
                (d[0x27], d[0x29], d[0x55]) = (2, 5, 100);
            }
            KILOBLASTER => {
                d = vec![0; 94];
                (d[1], d[4], d[6]) = (0x20, 3, 1);
                d[0x5A..].copy_from_slice(&60_000u32.to_le_bytes());
            }
            PRINCE => d = vec![41, 0, 0x20, 1, 5, 0, 4, 0],
            _ => {
                d = vec![0; 80_000];
                (d[1], d[2], d[4], d[0x16]) = (0x24, 2, 200, 9);
            }
        }
        d
    }

    #[test]
    fn every_layout_reads_and_edits() {
        let edits = ["/Game/Gems", "/Game/Nukes", "/Game/Score", "/Game/Minutes left", "/Tower/Money (hundreds)"];
        for (l, path) in LAYOUTS.iter().zip(edits) {
            let d = blank(l.kind);
            assert!(l.looks(&d) && !l.looks(&d[1..]) && !l.looks(&vec![0; d.len()]), "{}", l.kind);
            assert_eq!(LAYOUTS.iter().filter(|o| o.looks(&d)).count(), 1, "{}", l.kind);
            let mut doc = l.parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (l.kind, d.clone()));
            doc.set(path, 7.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(out != d && l.looks(&out), "{}", l.kind);
            assert_eq!(l.parse(&out).unwrap().view.pointer(path), Some(&7.into()), "{}", l.kind);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for l in LAYOUTS {
            crate::edit_fuzz::edits_hold("sample", &blank(l.kind), 10);
        }
    }
}
