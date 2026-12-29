//! GameCube saves of the games Heavy Iron made (.gci). Behind the picture and the names is "GDAT"
//! with its length and an MSB-first CRC-32 of the rest: blocks with a name, the room they take and
//! how much of it is used. The player's block, "PLYR", is written bit by bit behind one flag, so
//! every byte sits one bit further on; here it is moved back first.
//!
//! - SpongeBob SquarePants: Battle for Bikini Bottom: the same values as on the PlayStation 2 (see
//!   `disc_games`), and the golden spatulas once more for the save menu.
//! - The SpongeBob SquarePants Movie and The Incredibles: Rise of the Underminer.

use super::bytes::be32;
use super::disc_games::BATTLE_FOR_BIKINI_BOTTOM;
use super::fields::Checksum;
use super::layouts::{always, Layout, Open};
use super::sums::crc32_msb;

pub const SPONGEBOB_MOVIE: &str = "The SpongeBob SquarePants Movie (GameCube) save";
pub const UNDERMINER: &str = "The Incredibles: Rise of the Underminer save";

/// Where GDAT starts, by how much room the picture and the names take.
const STARTS: [usize; 2] = [0x4040, 0x6040];
const PLAYER: usize = 0x148;
/// The golden spatulas in the block that the save menu reads.
const MENU: usize = 0x5C;

fn put_be32(d: &mut [u8], at: usize, n: u32) {
    d[at..at + 4].copy_from_slice(&n.to_be_bytes());
}

macro_rules! layout {
    ($kind:ident, $file:literal, $id:literal, $put:expr) => {
        Layout { kind: $kind, text: include_str!(concat!("layouts/", $file, ".txt")), open: |d| open(d, $id), put: Some($put), used: always, checksum: Checksum::None, note: "" }
    };
}

pub const LAYOUTS: &[Layout] = &[
    layout!(BATTLE_FOR_BIKINI_BOTTOM, "battle_for_bikini_bottom_gc", b"GQP", |file, plain| {
        let mut out = file.to_vec();
        if let Some((start, _)) = place(file) {
            put_be32(&mut out, start + MENU, be32(plain, 12));
        }
        put(&out, plain)
    }),
    layout!(SPONGEBOB_MOVIE, "spongebob_movie_gc", b"GGV", put),
    layout!(UNDERMINER, "underminer", b"GIQ", put),
];

/// Where GDAT and the player's values are.
fn place(d: &[u8]) -> Option<(usize, usize)> {
    let start = STARTS.into_iter().find(|s| d.get(*s..s + 16).is_some_and(|h| h.starts_with(b"GDAT\0\0\0\x01")))?;
    let end = start.checked_add(be32(d, start + 8) as usize).filter(|e| *e <= d.len())?;
    let mut at = start + 16;
    while at + 12 <= end {
        let len = be32(d, at + 4) as usize;
        if d[at..].starts_with(b"PLYR") {
            return (len == PLAYER && at + 12 + len <= end).then_some((start, at + 12));
        }
        at = at.checked_add(12)?.checked_add(len)?;
    }
    None
}

fn sum(d: &[u8], start: usize) -> Option<u32> {
    let end = start.checked_add(be32(d, start + 8) as usize)?;
    Some(crc32_msb(!0, d.get(start + 16..end)?))
}

/// The block with every byte where it belongs; the flag goes to the last bit.
fn plain(b: &[u8]) -> Vec<u8> {
    let words: Vec<u32> = b.chunks_exact(4).map(|w| be32(w, 0)).collect();
    (0..words.len()).flat_map(|i| (words[i] >> 1 | words[(i + 1) % words.len()] << 31).to_le_bytes()).collect()
}

fn packed(plain: &[u8]) -> Vec<u8> {
    let words: Vec<u32> = plain.chunks_exact(4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]])).collect();
    (0..words.len()).flat_map(|i| (words[i] << 1 | words[(i + words.len() - 1) % words.len()] >> 31).to_be_bytes()).collect()
}

fn open<'a>(d: &'a [u8], id: &[u8]) -> Option<Open<'a>> {
    let (start, at) = place(d).filter(|_| d.starts_with(id))?;
    (sum(d, start)? == be32(d, start + 12)).then(|| Open { data: plain(&d[at..at + PLAYER]).into(), base: 0, big_endian: true, without: &[] })
}

fn put(file: &[u8], plain: &[u8]) -> Vec<u8> {
    let mut out = file.to_vec();
    if let Some((start, at)) = place(file) {
        out[at..at + PLAYER].copy_from_slice(&packed(plain));
        if let Some(n) = sum(&out, start) {
            put_be32(&mut out, start + 12, n);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank(id: &[u8; 3], start: usize) -> Vec<u8> {
        let mut d = vec![0; start + 0x4000];
        d[..3].copy_from_slice(id);
        d[start..start + 12].copy_from_slice(b"GDAT\0\0\0\x01\0\0\x30\0");
        d[start + 16..start + 28].copy_from_slice(b"LEDR\0\0\x01\0\0\0\0\x6E");
        d[start + 28 + 0x100..][..12].copy_from_slice(b"PLYR\0\0\x01\x48\0\0\x01\x48");
        let new = plain(&[0; PLAYER]);
        put(&d, &new)
    }

    #[test]
    fn saves_read_and_edit() {
        for (l, (id, start, edits)) in LAYOUTS.iter().zip([
            (b"GQP", 0x6040, [("/General/Shiny objects", 26_830), ("/General/Golden spatulas", 91)]),
            (b"GGV", 0x4040, [("/SpongeBob/Upgrade 4", 3), ("/General/Manliness points", 40_000)]),
            (b"GIQ", 0x6040, [("/Hero 1/Experience", 27_500), ("/Hero 2/Super moves", 3)]),
        ]) {
            let d = blank(id, start);
            assert!(l.looks(&d) && !l.looks(&d[1..]) && !l.looks(&vec![0; d.len()]), "{}", l.kind);
            assert_eq!(LAYOUTS.iter().filter(|o| o.looks(&d)).count(), 1);
            let mut doc = l.parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            for (path, n) in edits {
                doc.set(path, n.into()).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            assert!(out != d && l.looks(&out));
            let again = l.parse(&out).unwrap();
            for (path, n) in edits {
                assert_eq!(again.view.pointer(path), Some(&n.into()), "{} {path}", l.kind);
            }
            if id == b"GQP" {
                assert_eq!(be32(&out, start + MENU), 91);
            }
            for end in (0..d.len()).step_by(97).chain(STARTS.into_iter().flat_map(|s| s..s + 40)) {
                let _ = l.looks(&d[..end.min(d.len())]);
                let _ = l.parse(&d[..end.min(d.len())]);
            }
        }
    }

    #[test]
    fn the_player_is_packed_as_the_game_does_it() {
        // Six health points, 769 shiny objects and 91 golden spatulas.
        let words = [0x0C00_0001u32, 0, 0x0206_0000, 0xB600_0000, 0x0000_0202, 0x0000_0800];
        let file: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();
        let p = plain(&file);
        assert_eq!([be32(&p, 0), be32(&p, 8), be32(&p, 12), be32(&p, 0x12)], [6, 769, 91, 4]);
        assert_eq!(packed(&p), file);
    }
}
