//! DS games that pack their values with LZ10 and put a checksum over the packed bytes. Most write
//! to several places in turn, each with a number; the highest is the one the game reads. A place
//! may be there twice, and both are changed then.
//!
//! - Mega Man Star Force: five places, listed from 0x14, each with the sum of its bytes turned
//!   over. The header has a sum of its own at 0xE.
//! - Mega Man Star Force 2: a header of 0x30 bytes for each of two places, and all of it once more
//!   at 0x20000 for the second save. Four bytes and the play time come before the packed values.
//! - Mega Man Star Force 3: two places, each behind its own header, "BANK", with two CRC-32s.
//! - Yu-Gi-Oh!: "TDGY", the number, the length and the CRC-32.
//! - Suikoden Tierkreis: a mark, the length, the number and a SHA-1.
//! - Tingle's Rosy Rupeeland: three saves, each written twice. A save starts with the MSB-first
//!   CRC-32 of the rest; its length is at 0x38 and the rupees for the menu at 0x3C.

use super::bytes::{le16, le32, put16, put32};
use super::fields::Checksum;
use super::layouts::{always, Layout, Open};
use super::lz10;
use super::sums::{bytes_sum, crc32, crc32_msb};

/// How a game keeps its values.
struct Game {
    /// Unpacked.
    size: usize,
    /// How many saves there are and how far apart.
    saves: usize,
    apart: usize,
    /// The places of a save, those with a wrong checksum left out.
    places: fn(&[u8]) -> Vec<Place>,
    /// Writes the length and the checksums of new packed values.
    seal: fn(&mut [u8], &Place, usize),
    /// Whether the values are this game's.
    fits: fn(&[u8], &[u8]) -> bool,
    /// Writes what follows from the values that were changed.
    follow: fn(&mut [u8], &[u8]),
}

struct Place {
    number: u32,
    head: usize,
    at: usize,
    len: usize,
    /// How much there is to write in.
    room: usize,
}

const PLAIN: Game = Game { size: 0, saves: 1, apart: 0, places: |_| vec![], seal: yugioh_seal, fits: |_, _| true, follow: |_, _| {} };

macro_rules! games {
    ($($game:ident $kind:ident = $name:literal, $text:expr, $rules:expr;)*) => {
        $(pub const $kind: &str = $name;
        const $game: Game = $rules;)*
        pub const LAYOUTS: &[Layout] = &[$(Layout {
            kind: $kind,
            text: $text,
            open: |d| $game.open(d),
            put: Some(|file, plain| $game.put(file, plain)),
            used: if $game.saves == 1 { always } else { |d| d[..$game.size].iter().any(|x| *x != 0) },
            checksum: Checksum::None,
            note: "",
        }),*];
    };
}

games! {
    STAR_FORCE STAR_FORCE_KIND = "Mega Man Star Force save", "General>Zenny|5724|u32|0..999999\n",
        Game { size: 0xAF8C, places: star_force_places, seal: star_force_seal, fits: |_, v| zenny_fits(v, 0x5724, 0xAD18), follow: |new, old| zenny_again(new, old, 0x5724, 0xAD18), ..PLAIN };
    STAR_FORCE_2 STAR_FORCE_2_KIND = "Mega Man Star Force 2 save", "#Slot|a824|2\nGeneral>Zenny|5b18|u32|0..999999\n",
        Game { size: 0xA824, saves: 2, apart: 0x20000, places: star_force_2_places, seal: star_force_2_seal, fits: |_, v| zenny_fits(v, 0x5B18, 0x9944), follow: |new, old| zenny_again(new, old, 0x5B18, 0x9944) };
    STAR_FORCE_3 STAR_FORCE_3_KIND = "Mega Man Star Force 3 save", include_str!("layouts/star_force_3.txt"),
        Game { size: 0x7564, places: star_force_3_places, seal: star_force_3_seal, fits: |_, v| zenny_fits(v, 0x6D4, 0x6D8), follow: |new, old| zenny_again(new, old, 0x6D4, 0x6D8), ..PLAIN };
    SPIRIT_CALLER SPIRIT_CALLER_KIND = "Yu-Gi-Oh! GX Spirit Caller save", "General>Duel points|a60|u32|0..9999999\n",
        Game { size: 0x1B0C, places: |d| yugioh_places(d, b"YuGiOhSS", 0x20000, 0x4000, 8), ..PLAIN };
    CHAMPIONSHIP_2007 CHAMPIONSHIP_2007_KIND = "Yu-Gi-Oh! World Championship 2007 save", "General>Duel points|24|u32|0..99999999\n",
        Game { size: 0x1750, places: |d| yugioh_places(d, b"YuGiWC07", 0x28000, 0x1800, 8), ..PLAIN };
    CHAMPIONSHIP_2008 CHAMPIONSHIP_2008_KIND = "Yu-Gi-Oh! World Championship 2008 save", "General>Duel points|24|u32|0..9999999\n",
        Game { size: 0x26F0, places: |d| yugioh_places(d, b"YuGiWC08", 0x28000, 0x2B00, 8), ..PLAIN };
    CHAMPIONSHIP_2009 CHAMPIONSHIP_2009_KIND = "Yu-Gi-Oh! 5D's World Championship 2009 save", "General>Duel points|24|u32|0..999999999\n",
        Game { size: 0x2550, places: |d| yugioh_places(d, b"YuGiWC08", 0xB51C, 0x2570, 2), ..PLAIN };
    CHAMPIONSHIP_2010 CHAMPIONSHIP_2010_KIND = "Yu-Gi-Oh! 5D's World Championship 2010 save", "General>Duel points|24|u32|0..999999999\n",
        Game { size: 0x32DC, places: |d| yugioh_places(d, b"YUGIWC10", 0x99FC, 0x32FC, 2), ..PLAIN };
    TIERKREIS TIERKREIS_KIND = "Suikoden Tierkreis save", "General>Money|1ff8|u32|0..99999999\n",
        // The money for the menu is with the name.
        Game { size: 0x3C00, places: tierkreis_places, seal: tierkreis_seal, fits: |_, v| v[0x848..0x84C] == v[0x1FF8..0x1FFC], follow: |new, _| new.copy_within(0x1FF8..0x1FFC, 0x848), ..PLAIN };
    TINGLE TINGLE_KIND = "Freshly-Picked: Tingle's Rosy Rupeeland save", "#Slot|5ed4|3\nGeneral>Rupees|0|u32|0..9999999\n",
        Game { size: 0x5ED4, saves: 3, apart: 0xAA00, places: tingle_places, seal: tingle_seal, fits: |d, v| tingle_places(d).iter().any(|p| part(d, p.head + 0x3C, 4) == Some(&v[..4])), ..PLAIN };
}

impl Game {
    /// The places the game reads in one save, and the values there.
    fn newest(&self, d: &[u8]) -> Option<(Vec<Place>, Vec<u8>)> {
        let mut places = (self.places)(d);
        let last = places.iter().map(|p| p.number).max()?;
        places.retain(|p| p.number == last);
        let packed = part(d, places[0].at, places[0].len)?;
        let values = lz10::unpack(packed, self.size).filter(|v| (self.fits)(d, v))?;
        places.retain(|p| part(d, p.at, p.len) == Some(packed));
        Some((places, values))
    }

    /// The values of every save, one after the other; zeros for one that isn't there.
    fn open(&self, d: &[u8]) -> Option<Open<'_>> {
        let mut data = vec![0; self.saves * self.size];
        let mut any = false;
        for (i, plain) in data.chunks_exact_mut(self.size).enumerate() {
            if let Some((_, values)) = d.get(i * self.apart..).and_then(|d| self.newest(d)) {
                plain.copy_from_slice(&values);
                any = true;
            }
        }
        any.then(|| Open { data: data.into(), base: 0, big_endian: false, without: &[] })
    }

    fn put(&self, file: &[u8], plain: &[u8]) -> Vec<u8> {
        let mut out = file.to_vec();
        for (i, plain) in plain.chunks_exact(self.size).enumerate() {
            let Some(d) = out.get_mut(i * self.apart..) else { continue };
            let Some((places, values)) = self.newest(d).filter(|(_, values)| values != plain) else { continue };
            let mut new = plain.to_vec();
            (self.follow)(&mut new, &values);
            let packed = lz10::pack(&new);
            for p in places.iter().filter(|p| packed.len() <= p.room) {
                if let Some(to) = d.get_mut(p.at..p.at + packed.len()) {
                    to.copy_from_slice(&packed);
                    (self.seal)(d, p, packed.len());
                }
            }
        }
        out
    }
}

fn number(d: &[u8], at: usize) -> usize {
    le32(d, at) as usize
}

/// The `len` bytes at `at`, when the file has them.
fn part(d: &[u8], at: usize, len: usize) -> Option<&[u8]> {
    d.get(at..at.checked_add(len)?)
}

/// The sum of the bytes with every bit turned over.
fn turned(parts: &[&[u8]]) -> u16 {
    !parts.iter().fold(0u16, |n, p| n.wrapping_add(bytes_sum(p) as u16))
}

/// The zenny is kept twice, the second time mixed with this. It is the same in all three games.
const MIX: u32 = 0x0231_2890;
const ZENNY_MOST: u32 = 999_999;

fn zenny_fits(v: &[u8], at: usize, again: usize) -> bool {
    // A cheat that gives the most zenny leaves the second number alone.
    let zenny = le32(v, at);
    zenny == ZENNY_MOST || zenny < ZENNY_MOST && zenny ^ MIX == le32(v, again)
}

fn zenny_again(new: &mut [u8], old: &[u8], at: usize, again: usize) {
    let zenny = le32(new, at);
    if zenny != le32(old, at) {
        put32(new, again, zenny ^ MIX);
    }
}

const STAR_FORCE_HEAD: usize = 0x64;

fn star_force_sum(d: &[u8]) -> u16 {
    turned(&[&d[..14], &d[16..STAR_FORCE_HEAD]])
}

fn star_force_places(d: &[u8]) -> Vec<Place> {
    if d.len() < STAR_FORCE_HEAD || !d.starts_with(b"rr1_") || star_force_sum(d) != le16(d, 14) {
        return vec![];
    }
    let one = |i: usize| {
        let head = 0x14 + 16 * i;
        let p = Place { number: le32(d, head + 8), head, at: number(d, head), len: number(d, head + 4), room: 0xC000 };
        (u32::from(turned(&[part(d, p.at, p.len)?])) == le32(d, head + 12)).then_some(p)
    };
    (0..5).filter_map(one).collect()
}

fn star_force_seal(d: &mut [u8], p: &Place, len: usize) {
    put32(d, p.head + 4, len as u32);
    let sum = turned(&[&d[p.at..p.at + len]]);
    put32(d, p.head + 12, sum.into());
    let sum = star_force_sum(d);
    put16(d, 14, sum);
}

const STAR_FORCE_2_HEAD: usize = 0x30;

fn star_force_2_sum(head: &[u8]) -> u16 {
    turned(&[&head[..18], &head[20..STAR_FORCE_2_HEAD]])
}

fn star_force_2_places(d: &[u8]) -> Vec<Place> {
    let one = |i: usize| {
        let head = STAR_FORCE_2_HEAD * i;
        let h = part(d, head, STAR_FORCE_2_HEAD)?;
        let (at, len) = (number(h, 28), number(h, 32));
        // At 22 is the sum of a few more bytes, whose place and length come after these two.
        let good = len > 8 && h.starts_with(b"ms2_") && star_force_2_sum(h) == le16(h, 18) && turned(&[part(d, at, len)?]) == le16(h, 20);
        good.then(|| Place { number: le32(h, 24), head, at: at + 8, len: len - 8, room: 0xC000 - 8 })
    };
    (0..2).filter_map(one).collect()
}

fn star_force_2_seal(d: &mut [u8], p: &Place, len: usize) {
    put32(d, p.head + 32, len as u32 + 8);
    let sum = turned(&[&d[p.at - 8..p.at + len]]);
    put16(d, p.head + 20, sum);
    let sum = star_force_2_sum(&d[p.head..]);
    put16(d, p.head + 18, sum);
}

/// Both checksums count as zero.
fn bank_sum(head: &[u8]) -> u32 {
    let mut h = [0; 28];
    h.copy_from_slice(&head[..28]);
    h[12..20].fill(0);
    crc32(&h)
}

fn star_force_3_places(d: &[u8]) -> Vec<Place> {
    let one = |head: usize| {
        let h = part(d, head, 28)?;
        let p = Place { number: le32(h, 8), head, at: head + 0x100, len: number(h, 20), room: 0x7600 };
        (h.starts_with(b"BANK") && bank_sum(h) == le32(h, 12) && crc32(part(d, p.at, p.len)?) == le32(h, 16)).then_some(p)
    };
    if d.starts_with(b"rr3_") { [0x100, 0x7800].into_iter().filter_map(one).collect() } else { vec![] }
}

fn star_force_3_seal(d: &mut [u8], p: &Place, len: usize) {
    put32(d, p.head + 20, len as u32);
    let sum = crc32(&d[p.at..p.at + len]);
    put32(d, p.head + 16, sum);
    let sum = bank_sum(&d[p.head..]);
    put32(d, p.head + 12, sum);
}

/// `step`: from one place to the next, `times` of them.
fn yugioh_places(d: &[u8], name: &[u8], first: usize, step: usize, times: usize) -> Vec<Place> {
    let one = |i: usize| {
        let head = first + step * i;
        let h = part(d, head, 16)?;
        let p = Place { number: le32(h, 4), head, at: head + 16, len: number(h, 8), room: step - 16 };
        (h.starts_with(b"TDGY") && crc32(part(d, p.at, p.len)?) == le32(h, 12)).then_some(p)
    };
    if d.starts_with(name) { (0..times).filter_map(one).collect() } else { vec![] }
}

fn yugioh_seal(d: &mut [u8], p: &Place, len: usize) {
    put32(d, p.head + 8, len as u32);
    let sum = crc32(&d[p.at..p.at + len]);
    put32(d, p.head + 12, sum);
}

fn tierkreis_places(d: &[u8]) -> Vec<Place> {
    const APART: usize = 0x7840;
    let one = |head: usize| {
        let h = part(d, head, 32)?;
        let p = Place { number: le16(h, 8).into(), head, at: head + 32, len: number(h, 4), room: APART - 32 };
        (h.starts_with(b"cP\x82\x80") && sha1(part(d, p.at, p.len)?) == h[12..]).then_some(p)
    };
    [0, APART].into_iter().filter_map(one).collect()
}

fn tierkreis_seal(d: &mut [u8], p: &Place, len: usize) {
    put32(d, p.head + 4, len as u32);
    let sum = sha1(&d[p.at..p.at + len]);
    d[p.head + 12..p.at].copy_from_slice(&sum);
}

fn tingle_places(d: &[u8]) -> Vec<Place> {
    const HEAD: usize = 0x40;
    let one = |head: usize| {
        let len = number(part(d, head, HEAD)?, 0x38);
        let whole = part(d, head, len)?;
        // One that was never used is a header and nothing else.
        let good = len > HEAD && whole[4..].starts_with(&[0x8A, 0xA6, 0xE8, 0x13, 0x3D]) && !crc32_msb(!0, &whole[4..]) == le32(whole, 0);
        good.then(|| Place { number: 0, head, at: head + HEAD, len: len - HEAD, room: 0xAA00 - HEAD })
    };
    [0, 0x1FE00].into_iter().filter_map(one).collect()
}

fn tingle_seal(d: &mut [u8], p: &Place, len: usize) {
    put32(d, p.head + 0x38, (p.at - p.head + len) as u32);
    // The first item is never a copy, so the rupees stand there as they are.
    let rupees = le32(&lz10::unpack(&d[p.at..p.at + len], TINGLE.size).unwrap_or_else(|| vec![0; 4]), 0);
    put32(d, p.head + 0x3C, rupees);
    let sum = !crc32_msb(!0, &d[p.head + 4..p.at + len]);
    put32(d, p.head, sum);
}

fn sha1(d: &[u8]) -> [u8; 20] {
    use sha1::Digest;
    sha1::Sha1::digest(d).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of `size` zeros with each of `parts` at its place.
    fn file(size: usize, parts: &[(usize, &[u8])]) -> Vec<u8> {
        let mut d = vec![0; size];
        for (at, part) in parts {
            d[*at..at + part.len()].copy_from_slice(part);
        }
        d
    }

    /// Fills the places from the unpacked values.
    fn fill(game: &Game, d: &mut [u8], values: &[u8], places: &[Place]) {
        let packed = lz10::pack(values);
        for p in places {
            d[p.at..p.at + packed.len()].copy_from_slice(&packed);
            (game.seal)(d, p, packed.len());
        }
    }

    fn place(number: u32, head: usize, at: usize) -> Place {
        Place { number, head, at, len: 0, room: 0 }
    }

    /// Changes `path` in the save and says where the file is different.
    fn edited(d: &[u8], kind: &str, path: &str, was: u32) -> Vec<u8> {
        let mut doc = reader::fmt::parse_binary(d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.view.pointer(path)), (kind, Some(&was.into())));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set(path, 77.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(reader::fmt::parse_binary(&out).unwrap().view.pointer(path), Some(&77.into()));
        crate::edit_fuzz::edits_hold("game.sav", d, 5);
        out
    }

    /// The zenny as the Star Force games keep it.
    fn zenny(game: &Game, n: u32, at: usize, again: usize) -> Vec<u8> {
        file(game.size, &[(at, &n.to_le_bytes()), (again, &(n ^ MIX).to_le_bytes())])
    }

    #[test]
    fn star_force_changes_the_newest_place() {
        let mut d = file(0x40000, &[(0, b"rr1_")]);
        let places = [place(4, 0x14, 0x1000), place(5, 0x24, 0xD000)];
        for p in &places {
            put32(&mut d, p.head, p.at as u32);
            put32(&mut d, p.head + 8, p.number);
            fill(&STAR_FORCE, &mut d, &zenny(&STAR_FORCE, 100 * p.number, 0x5724, 0xAD18), std::slice::from_ref(p));
        }
        let out = edited(&d, STAR_FORCE_KIND, "/General/Zenny", 500);
        assert_eq!(out[0x1000..0xD000], d[0x1000..0xD000]);
        d[0x1010] ^= 1;
        d[0xD010] ^= 1;
        assert!(STAR_FORCE.open(&d).is_none());
    }

    #[test]
    fn star_force_2_has_two_saves() {
        let mut d = vec![0; 0x40000];
        for (save, zenny_now) in [(0, 300), (0x20000, 4000)] {
            let d = &mut d[save..];
            let p = place(1, 0, 0x108);
            d[..4].copy_from_slice(b"ms2_");
            put32(d, 24, 1);
            put32(d, 28, 0x100);
            fill(&STAR_FORCE_2, d, &zenny(&STAR_FORCE_2, zenny_now, 0x5B18, 0x9944), &[p]);
        }
        let out = edited(&d, STAR_FORCE_2_KIND, "/Slot 2/General/Zenny", 4000);
        assert_eq!(out[..0x20000], d[..0x20000]);
    }

    #[test]
    fn star_force_3_checks_both_sums() {
        let mut d = file(0x10000, &[(0, b"rr3_"), (0x100, b"BANK"), (0x7800, b"BANK"), (0x7808, &[9])]);
        let places = [place(0, 0x100, 0x200), place(9, 0x7800, 0x7900)];
        fill(&STAR_FORCE_3, &mut d, &zenny(&STAR_FORCE_3, 1234, 0x6D4, 0x6D8), &places);
        let out = edited(&d, STAR_FORCE_3_KIND, "/General/Zenny", 1234);
        assert_eq!(out[..0x7800], d[..0x7800]);
        d[0x7809] ^= 1;
        assert_eq!(star_force_3_places(&d).len(), 1);
    }

    #[test]
    fn yugioh_writes_both_copies() {
        for (game, kind, name, heads, points) in [
            (&SPIRIT_CALLER, SPIRIT_CALLER_KIND, b"YuGiOhSS", [0x20000, 0x24000], 0xA60),
            (&CHAMPIONSHIP_2007, CHAMPIONSHIP_2007_KIND, b"YuGiWC07", [0x28000, 0x29800], 0x24),
            (&CHAMPIONSHIP_2008, CHAMPIONSHIP_2008_KIND, b"YuGiWC08", [0x28000, 0x2AB00], 0x24),
            (&CHAMPIONSHIP_2009, CHAMPIONSHIP_2009_KIND, b"YuGiWC08", [0xB51C, 0xDA8C], 0x24),
            (&CHAMPIONSHIP_2010, CHAMPIONSHIP_2010_KIND, b"YUGIWC10", [0x99FC, 0xCCF8], 0x24),
        ] {
            let mut d = file(0x40000, &[(0, name)]);
            for head in heads {
                d[head..head + 8].copy_from_slice(b"TDGY\x07\xCA\x9A\x3B");
            }
            fill(game, &mut d, &file(game.size, &[(points, &5000u32.to_le_bytes())]), &heads.map(|head| place(0, head, head + 16)));
            let out = edited(&d, kind, "/General/Duel points", 5000);
            assert_eq!(out[heads[0]..heads[0] + 0x200], out[heads[1]..heads[1] + 0x200]);
            assert_eq!((game.places)(&out).len(), 2);
        }
    }

    #[test]
    fn tierkreis_keeps_the_menu_money() {
        let mut d = vec![0xFF; 0x10000];
        let money = 90_000u32.to_le_bytes();
        for (number, head) in [(2, 0), (3, 0x7840)] {
            d[head..head + 4].copy_from_slice(b"cP\x82\x80");
            put32(&mut d, head + 8, number | 6 << 16);
            fill(&TIERKREIS, &mut d, &file(TIERKREIS.size, &[(0x848, &money), (0x1FF8, &money)]), &[place(0, head, head + 32)]);
        }
        let out = edited(&d, TIERKREIS_KIND, "/General/Money", 90_000);
        assert_eq!(out[..0x7840], d[..0x7840]);
        let (_, values) = TIERKREIS.newest(&out).unwrap();
        assert_eq!((le32(&values, 0x848), le32(&values, 0x1FF8)), (77, 77));
    }

    #[test]
    fn tingle_writes_the_menu_rupees() {
        let mut d = vec![0; 0x40000];
        for head in [0, 0x1FE00] {
            d[head + 4..head + 9].copy_from_slice(&[0x8A, 0xA6, 0xE8, 0x13, 0x3D]);
        }
        fill(&TINGLE, &mut d, &file(TINGLE.size, &[(0, &600u32.to_le_bytes()), (0x100, &[1])]), &[0, 0x1FE00].map(|head| place(0, head, head + 0x40)));
        let out = edited(&d, TINGLE_KIND, "/Slot 1/General/Rupees", 600);
        assert_eq!((le32(&out, 0x3C), le32(&out, 0x1FE3C)), (77, 77));
    }
}
