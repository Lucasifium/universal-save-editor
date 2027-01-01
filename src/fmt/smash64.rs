//! Super Smash Bros. (Nintendo 64) SRAM saves (`.sra`, 32 KiB, or an emulator's combined
//! `.srm`; the words may be swapped as Project64 writes them): one block of 0x5ec bytes with
//! the unlocks, the 1P and 2P records and the options, ending in a 32-bit weighted byte sum.
//!
//! Layout after RyudoSynbios/game-tools-collection (MIT; see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Kind};
use super::n64data::{add, smash64, sram, sram_put};
use crate::tree::TreeDoc;

pub const KIND: &str = "Super Smash Bros. save";

fn sum_of(s: &[u8]) -> u32 {
    s[..0x5e8].iter().enumerate().fold(0u32, |a, (i, &b)| a.wrapping_add(u32::from(b).wrapping_mul(i as u32 + 1)))
}

fn valid(s: &[u8]) -> bool {
    let sum = sum_of(s);
    sum != 0 && s[0x5e8..0x5ec] == sum.to_be_bytes()
}

pub fn looks(d: &[u8]) -> bool {
    sram(d, valid).is_some()
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    sram_put(outer, inner, valid)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (_, inner) = sram(d, valid).ok_or(problem!(OtherFile, "not a Super Smash Bros. save"))?;
    let mut b = Builder::new(&inner);
    b.inside(d, put);
    add(&mut b, &[], 0, smash64::SLOT);
    // Only the European game has a language, one byte that moves what follows it, the
    // signature 0x029A included. In the other versions 0x5E2 holds the game's own error flags.
    if inner[0x5e6..0x5e8] == [0x02, 0x9a] {
        let languages = [("English", 0), ("French", 1), ("German", 2)].map(|(n, v)| (n.to_string(), v));
        b.pick(&["Options", "Language"], 0x5e2, Kind::U8, &languages);
    }
    Ok(b.finish(KIND, Checksum::Against(save)).with_note(crate::i18n::tx("Close the emulator first. Times are in 1/60 s (3600 is one minute).")))
}

fn fix(d: &mut Vec<u8>) {
    let sum = sum_of(d).to_be_bytes();
    d[0x5e8..0x5ec].copy_from_slice(&sum);
}

/// The game unlocks a fighter in two places: the list of fighters at 0x458 and a bit of the
/// unlocked features at 0x457. The second one follows where the two agreed.
fn save(d: &mut Vec<u8>, was: &[u8]) {
    for (bit, at, shift) in [(0, 0x459, 4), (1, 0x458, 3), (2, 0x459, 7), (3, 0x458, 2)] {
        let (old, new) = (was[at] >> shift & 1, d[at] >> shift & 1);
        if old != new && was[0x457] >> bit & 1 == old {
            d[0x457] = d[0x457] & !(1 << bit) | new << bit;
        }
    }
    fix(d);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::n64data::swap32;

    #[test]
    fn edits_a_swapped_save_and_its_sum() {
        let mut s = vec![0u8; 0x8000];
        s[0x10] = 1;
        fix(&mut s);
        assert!(valid(&s));
        let file = swap32(&s);
        assert!(looks(&file));
        let mut doc = parse(&file).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), file);
        doc.set("/2P Records/Mario/Self-destructs", 42.into()).unwrap();
        let out = swap32(&doc.to_bytes().unwrap());
        assert_eq!(u16::from_be_bytes([out[0x26], out[0x27]]), 42);
        assert!(valid(&out));
    }

    #[test]
    fn a_fighter_is_unlocked_in_both_places_and_only_europe_has_a_language() {
        let mut s = vec![0u8; 0x8000];
        s[0x5e4..0x5e6].copy_from_slice(&[0x02, 0x9a]);
        fix(&mut s);
        let mut doc = parse(&s).unwrap();
        assert!(doc.view.pointer("/Options/Language").is_none());
        doc.set("/General/Unlocked Challengers/Ness", "Yes".into()).unwrap();
        doc.set("/General/Unlocked Options/Item Switch", "Yes".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[0x457], out[0x458]), (0x42, 0x08));
        assert!(valid(&out));
        s[0x5e4..0x5e8].copy_from_slice(&[0, 0, 0x02, 0x9a]);
        fix(&mut s);
        let mut doc = parse(&s).unwrap();
        doc.set("/Options/Language", "German".into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[0x5e2], 2);
    }
}
