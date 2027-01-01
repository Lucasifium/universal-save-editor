//! Kingdom Hearts: Chain of Memories (GBA) battery saves (`.sav`, 32 KiB, `KHCOM_BACKUP_VER` at 0x10):
//! a 0x50-byte header with the save previews and four game slots (Riku 1 and 2, then Sora 1 and 2;
//! the last one sits 0x15f8 bytes further on). A slot's check, at 0x1ed8 of the slot, is the
//! complement of the sum (modulo 0xffff) of the 16-bit words of its data with the check itself
//! counted as zero: 0x418 bytes for Riku, 0xf14 for Sora. The header has the same kind of check
//! at 0x28 over 0..0x50. A slot's level is repeated in its preview in the header (the previews
//! are in reverse order of the slots). Every slot's data is followed by a second copy with a check
//! of its own, and the header stands again 0x40 bytes on (its check over 0x50..0x90); values that
//! the two copies agree on are written to both.
//!
//! Offsets follow the MIT-licensed save editor in RyudoSynbios/game-tools-collection (see
//! THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Kingdom Hearts: Chain of Memories save";
const NAMES: [&str; 4] = ["Riku 1", "Riku 2", "Sora 1", "Sora 2"];

fn shift(n: usize) -> usize {
    n * 0x830 + if n == 3 { 0x15f8 } else { 0 }
}

fn len(n: usize) -> usize {
    if n >= 2 { 0xf14 } else { 0x418 }
}

fn words(d: &[u8], from: usize, to: usize, zero: usize) -> u16 {
    let mut s = 0u32;
    for at in (from..to).step_by(2) {
        let v = if at == zero { 0 } else { u32::from(u16::from_le_bytes([d[at], d[at + 1]])) };
        s = (s + v) % 0xffff;
    }
    (s as u16) ^ 0xffff
}

fn slot_sum(d: &[u8], n: usize) -> u16 {
    let s = shift(n) + 0x1ec0;
    words(d, s, s + len(n), shift(n) + 0x1ed8)
}

/// Whether a second header follows the first, with the same words.
fn second_header(d: &[u8]) -> bool {
    d[0x50..0x60] == d[0x10..0x20]
}

fn used(d: &[u8], n: usize) -> bool {
    let s = shift(n);
    (1..=99).contains(&d[s + 0x1ef0]) && u16::from_le_bytes([d[s + 0x1ed8], d[s + 0x1ed9]]) == slot_sum(d, n)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == 0x8000 && &d[0x10..0x20] == b"KHCOM_BACKUP_VER" && (0..4).any(|n| used(d, n))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Kingdom Hearts: Chain of Memories save").into());
    }
    let mut b = Builder::new(d);
    let mut found = 0;
    for n in 0..4 {
        if !used(d, n) {
            continue;
        }
        found += 1;
        let s = shift(n);
        let slot = NAMES[n];
        let data = s + 0x1ec0;
        let twice = d[data..data + len(n)] == d[data + len(n)..data + 2 * len(n)];
        let mut value = |name: &str, at: usize, kind: Kind, lo: i64, hi: i64| {
            b.ranged(&[slot, name], at, kind, lo, hi);
            if twice {
                b.mirror(&[slot, name], at + len(n));
            }
        };
        value("Level", s + 0x1ef0, Kind::U8, 1, 99);
        value("Experience", s + 0x1ee8, Kind::U32, 0, 999_999);
        value("HP", s + 0x1f6a, Kind::U16, 1, 999);
        value("Max HP", s + 0x1ee0, Kind::U16, 1, 999);
        if n >= 2 {
            value("Max CP", s + 0x1ee2, Kind::U16, 0, 9999);
            value("Moogle Points", s + 0x1f5c, Kind::U32, 0, 99_999);
        } else {
            value("Attack Points", s + 0x1ee6, Kind::U16, 0, 99);
            value("Dark Points", s + 0x1ee4, Kind::U16, 0, 999);
        }
        let preview = 0x32 + 8 * ((n + 2) % 4);
        b.mirror(&[slot, "Level"], preview);
        if second_header(d) && d[preview + 0x40] == d[preview] {
            b.mirror(&[slot, "Level"], preview + 0x40);
        }
    }
    b.info(&["Info", "Slots in use"], found);
    Ok(b.finish(KIND, Checksum::Touched(fix)).with_note(crate::i18n::tx("Close the emulator first. Any sum or check the game keeps is made again when you save; whatever this screen does not show is left as it is.")))
}

fn fix(d: &mut Vec<u8>, touched: &[usize]) {
    for n in 0..4 {
        let data = shift(n) + 0x1ec0;
        for from in [data, data + len(n)] {
            if touched.iter().any(|&t| (from..from + len(n)).contains(&t)) {
                let c = words(d, from, from + len(n), from + 0x18);
                d[from + 0x18..from + 0x1a].copy_from_slice(&c.to_le_bytes());
            }
        }
    }
    let c = words(d, 0, 0x50, 0x28);
    d[0x28..0x2a].copy_from_slice(&c.to_le_bytes());
    if second_header(d) {
        let c = words(d, 0x50, 0x90, 0x68);
        d[0x68..0x6a].copy_from_slice(&c.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0xffu8; 0x8000];
        d[0x10..0x20].copy_from_slice(b"KHCOM_BACKUP_VER");
        let s = shift(3);
        d[s + 0x1ec0..s + 0x1ec0 + 0xf14].fill(0);
        d[s + 0x1ef0] = 7;
        d[s + 0x1ee0..s + 0x1ee2].copy_from_slice(&275u16.to_le_bytes());
        let all = [shift(3) + 0x1ec0];
        fix(&mut d, &all);
        d
    }

    #[test]
    fn edits_a_slot_and_remakes_both_checks() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Riku 1").is_none());
        assert_eq!(doc.view.pointer("/Sora 2/Level").unwrap(), 7);
        assert!(doc.set("/Sora 2/Level", 100.into()).is_err());
        doc.set("/Sora 2/Level", 50.into()).unwrap();
        doc.set("/Sora 2/Moogle Points", 99_999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[shift(3) + 0x1ef0], 50);
        assert_eq!(out[0x32 + 8 * ((3 + 2) % 4)], 50, "the level in the header preview");
        assert!(used(&out, 3));
        assert_eq!(u16::from_le_bytes([out[0x28], out[0x29]]), words(&out, 0, 0x50, 0x28));
    }

    #[test]
    fn both_copies_of_a_slot_and_the_header_change() {
        let mut d = sample();
        let (s, l) = (shift(3) + 0x1ec0, len(3));
        d.copy_within(s..s + l, s + l);
        d.copy_within(0x10..0x20, 0x50);
        d[0x32 + 8] = 7;
        d[0x72 + 8] = 7;
        fix(&mut d, &[]);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Sora 2/Level", 50.into()).unwrap();
        doc.set("/Sora 2/Moogle Points", 99_999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[s..s + l], out[s + l..s + 2 * l]);
        assert_eq!((out[s + l + 0x30], out[0x72 + 8]), (50, 50));
        assert_eq!(u16::from_le_bytes([out[0x68], out[0x69]]), words(&out, 0x50, 0x90, 0x68));
        assert!(used(&out, 3));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
