//! Dynasty Warriors 7: Xtreme Legends Definitive Edition (`save.dat`, exactly 470,307 bytes): a
//! little-endian 16-bit word checksum and 16-bit seed, then the payload run through a DWORD XOR
//! stream (the state advances twice per word: state = state * 0x5B1A7851 + 0xCE4E) with a
//! separate byte stream for the last odd bytes. The checksum is the word sum of the payload
//! without its final byte. Envelope and field offsets follow the Universal Koei Tecmo Save
//! Editor by Sanrenan (MIT).
//!
//! The 2012 Japanese PC release (Shin Sangokumusou 6 with Moushouden) writes the same file with
//! the state advancing once per word and once per tail byte; everything else is the same.

use super::bytes::le16;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Dynasty Warriors 7: Xtreme Legends save";
const SIZE: usize = 0x72D23;
const P: usize = 4; // payload start in the file
const MAGIC: [u8; 4] = [0x00, 0x02, 0x08, 0x11];
/// How far behind the gold and behind an officer the second copy of each is.
const ARMY_COPY: usize = 0xDD7B;
const OFFICERS_COPY: usize = 0xDCBE;

/// How many times the stream state advances per word: twice in the Definitive Edition, once in
/// the 2012 release.
const STEPS: [u32; 2] = [2, 1];

fn stream(payload: &mut [u8], seed: u32, steps: u32) {
    let end = payload.len() - payload.len() % 4;
    let mut st = seed;
    for c in payload[..end].chunks_exact_mut(4) {
        for _ in 0..steps {
            st = st.wrapping_mul(0x5B1A_7851).wrapping_add(0xCE4E);
        }
        let w = u32::from_le_bytes([c[0], c[1], c[2], c[3]]) ^ st;
        c.copy_from_slice(&w.to_le_bytes());
    }
    let mut t = seed & 0xFF;
    for b in &mut payload[end..] {
        for _ in 0..steps {
            t = t.wrapping_mul(0x51).wrapping_add(0x4E) & 0xFF;
        }
        *b ^= t as u8;
    }
}

fn word_sum(p: &[u8]) -> u16 {
    p[..p.len() - 1].chunks_exact(2).fold(0u16, |a, c| a.wrapping_add(u16::from_le_bytes([c[0], c[1]])))
}

/// The plain file and the number of steps its stream uses.
fn unpack(d: &[u8]) -> Option<(Vec<u8>, u32)> {
    if d.len() != SIZE {
        return None;
    }
    STEPS.iter().find_map(|&steps| {
        let mut p = d.to_vec();
        stream(&mut p[P..], u32::from(le16(d, 2)), steps);
        (word_sum(&p[P..]) == le16(d, 0) && p[P..P + 4] == MAGIC).then_some((p, steps))
    })
}

fn pack_with(p: &mut [u8], steps: u32) {
    if p.len() != SIZE {
        return;
    }
    let ck = word_sum(&p[P..]);
    p[..2].copy_from_slice(&ck.to_le_bytes());
    let seed = u32::from(le16(p, 2));
    stream(&mut p[P..], seed, steps);
}

fn pack(p: &mut Vec<u8>) {
    pack_with(p, 2);
}

fn pack_2012(p: &mut Vec<u8>) {
    pack_with(p, 1);
}

pub fn looks(d: &[u8]) -> bool {
    unpack(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (p, steps) = unpack(d).ok_or(problem!(OtherFile, "not a Dynasty Warriors 7 save"))?;
    let mut b = Builder::new(&p);
    // The file holds the army and the officers a second time further on. Where that copy has
    // the same number, it is written too, so the two stay in step.
    let mut twin = |path: &[&str], at: usize, kind: Kind, lo: i64, hi: i64, copy: usize| {
        b.ranged(path, at, kind, lo, hi);
        let n = kind.size();
        if p.get(at + copy..at + copy + n) == Some(&p[at..at + n]) {
            b.mirror(path, at + copy);
        }
    };
    twin(&["Army", "Gold"], P + 0xC7C, Kind::U32, 0, 999_999, ARMY_COPY);
    for i in 0..65usize {
        let at = P + 0x2039 + i * 0x80;
        if le16(&p, at + 6) == 0 {
            continue;
        }
        let n = format!("Officer {:02}", i + 1);
        twin(&["Officers", &n, "Health"], at + 6, Kind::U16, 1, 1000, OFFICERS_COPY);
        twin(&["Officers", &n, "Attack"], at + 8, Kind::U16, 1, 1400, OFFICERS_COPY);
        twin(&["Officers", &n, "Defense"], at + 10, Kind::U16, 1, 1400, OFFICERS_COPY);
        twin(&["Officers", &n, "Power"], at + 12, Kind::U16, 0, 100, OFFICERS_COPY);
        twin(&["Officers", &n, "Speed"], at + 14, Kind::U16, 0, 100, OFFICERS_COPY);
        twin(&["Officers", &n, "Skill points"], at + 26, Kind::U16, 0, 9999, OFFICERS_COPY);
    }
    let repack: fn(&mut Vec<u8>) = if steps == 1 { pack_2012 } else { pack };
    Ok(b.finish(KIND, Checksum::Repack(repack)).with_note(crate::i18n::tx("Close the game first. The stream cipher and the word checksum are written again. Officers are shown by their number in the save, not by name.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_edits() {
        let mut p = vec![0u8; SIZE];
        p[2..4].copy_from_slice(&0x1234u16.to_le_bytes());
        p[P..P + 4].copy_from_slice(&MAGIC);
        p[P + 0xC7C..P + 0xC80].copy_from_slice(&1234u32.to_le_bytes());
        let o = P + 0x2039;
        p[o + 6..o + 8].copy_from_slice(&300u16.to_le_bytes());
        // The second copy holds the same health, and an older amount of gold.
        p[o + OFFICERS_COPY + 6..][..2].copy_from_slice(&300u16.to_le_bytes());
        p[P + 0xC7C + ARMY_COPY..][..4].copy_from_slice(&900u32.to_le_bytes());
        pack(&mut p);
        let d = p;
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Army/Gold", 999_999.into()).unwrap();
        doc.set("/Officers/Officer 01/Attack", 1400.into()).unwrap();
        assert!(doc.set("/Officers/Officer 01/Power", 500.into()).is_err());
        // No health is how an unused place looks.
        assert!(doc.set("/Officers/Officer 01/Health", 0.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(unpack(&out).is_some());
        doc.set("/Officers/Officer 01/Health", 750.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view.pointer("/Army/Gold").unwrap(), 999_999);
        let (plain, _) = unpack(&out).unwrap();
        assert_eq!(le16(&plain, o + OFFICERS_COPY + 6), 750);
        assert_eq!(plain[P + 0xC7C + ARMY_COPY..][..4], 900u32.to_le_bytes());
    }

    #[test]
    fn the_2012_release_opens_and_keeps_its_stream() {
        let mut p = vec![0u8; SIZE];
        p[2..4].copy_from_slice(&0x0BEEu16.to_le_bytes());
        p[P..P + 4].copy_from_slice(&MAGIC);
        p[P + 0xC7C..P + 0xC80].copy_from_slice(&5000u32.to_le_bytes());
        p[SIZE - 2] = 7;
        pack_2012(&mut p);
        let d = p;
        assert_eq!(unpack(&d).map(|(_, s)| s), Some(1));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Army/Gold", 777.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let (plain, steps) = unpack(&out).unwrap();
        assert_eq!(steps, 1);
        assert_eq!(plain[P + 0xC7C..][..4], 777u32.to_le_bytes());
        assert_eq!(plain[SIZE - 2], 7);
    }

    #[test]
    fn runs_of_edits_hold() {
        let mut p = vec![0u8; SIZE];
        p[2..4].copy_from_slice(&0x0BEEu16.to_le_bytes());
        p[P..P + 4].copy_from_slice(&MAGIC);
        p[P + 0xC7C..P + 0xC80].copy_from_slice(&5000u32.to_le_bytes());
        let o = P + 0x2039;
        p[o + 6..o + 8].copy_from_slice(&300u16.to_le_bytes());
        pack_2012(&mut p);
        crate::edit_fuzz::edits_hold("dw7 2012", &p, 30);
    }
}
