//! Abyss Odyssey `Profile.bin`: a SHA-1 of the rest, the unpacked size and an Unreal Engine 3
//! profile packed with LZO1X. The profile is a list of numbered settings with gaps between its
//! groups, each a mark, the number, the type and the value (big-endian). Which number is what
//! is known from the public patches for the PlayStation 3 game, whose profile is the same.

use super::super::bytes::u32_be_at;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::tree::TreeDoc;
use sha1::{Digest, Sha1};

const KIND: &str = "Abyss Odyssey profile";
const SUM: usize = 20;
const HEAD: usize = SUM + 4;
const SIZE: usize = 3362;
/// Where each value stands, and the number of its setting.
const MONEY: (usize, u32) = (0x34B, 0x6B);
const FIGHTERS: [(&str, (usize, u32), (usize, u32)); 3] =
    [("Katrien", (0xA7E, 0x12C), (0x744, 0xD6)), ("Ghost Monk", (0xAEC, 0x136), (0x791, 0xDD)), ("Pincoya", (0xB5A, 0x140), (0x7DE, 0xE4))];

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() > 2 * SIZE || u32_be_at(d, SUM)? as usize != SIZE || d[..SUM] != Sha1::digest(&d[SUM..])[..] {
        return None;
    }
    let out = super::super::lzo1x::decompress(&d[HEAD..], SIZE).filter(|out| out.len() == SIZE)?;
    let all = FIGHTERS.iter().flat_map(|f| [f.1, f.2]).chain([MONEY]);
    // In front of a whole number stand the mark, the number of the setting and its type.
    all.into_iter().all(|(at, id)| out[at - 6] == 2 && u32_be_at(&out, at - 5) == Some(id) && out[at - 1] == 1).then_some(out)
}

fn pack(_: &[u8], d: &[u8]) -> Vec<u8> {
    let packed = lzokay_native::compress(d).unwrap_or_default();
    if super::super::lzo1x::decompress(&packed, d.len()).as_deref() != Some(d) {
        return vec![];
    }
    let body = [&(d.len() as u32).to_be_bytes()[..], &packed].concat();
    [&Sha1::digest(&body)[..], &body].concat()
}

pub fn looks(d: &[u8]) -> bool {
    unpack(d).is_some()
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let d = unpack(file).ok_or(ODD)?;
    let mut b = Builder::new(&d);
    b.big_endian = true;
    // The limits are the highest values in public saves.
    b.ranged(&["Player", "Money"], MONEY.0, Kind::U32, 0, 998_552_719);
    for (name, xp, points) in FIGHTERS {
        b.ranged(&["Characters", name, "Experience"], xp.0, Kind::U32, 0, 255_999_744);
        b.ranged(&["Characters", name, "Skill points"], points.0, Kind::U32, 0, 993);
    }
    b.inside(file, pack);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_opens_and_saves() {
        let mut d = vec![0; SIZE];
        for (n, (at, id)) in FIGHTERS.iter().flat_map(|f| [f.1, f.2]).chain([MONEY]).enumerate() {
            d[at - 6] = 2;
            d[at - 5..at - 1].copy_from_slice(&id.to_be_bytes());
            d[at - 1] = 1;
            d[at + 3] = n as u8 + 1;
        }
        let file = pack(&[], &d);
        assert!(looks(&file) && !looks(&d) && !looks(&file[..file.len() - 1]));
        let mut doc = parse(&file).unwrap();
        assert_eq!(doc.view["Player"]["Money"], 7);
        assert_eq!(doc.view["Characters"]["Pincoya"]["Skill points"], 6);
        assert_eq!(doc.to_bytes().unwrap(), file);
        doc.set("/Characters/Katrien/Experience", 142_316.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Characters"]["Katrien"]["Experience"], 142_316);
        crate::edit_fuzz::edits_hold(KIND, &file, 30);
    }
}
