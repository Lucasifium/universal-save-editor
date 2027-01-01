//! Castlevania on GBA (Circle of the Moon, Harmony of Dissonance, Aria of Sorrow) and Nintendo DS
//! (Dawn of Sorrow, Portrait of Ruin, Order of Ecclesia): the battery saves, and the Castlevania
//! Advance and Dominus Collection saves, which hold the same battery images packed with zlib, one
//! for each game and region.
//!
//! Every slot becomes a column: `/Status/Level/Slot 1`, `/Inventory/Potion/Slot 1`. The offsets,
//! ids and names in `data/castlevania.tsv`, the checksums and the experience formulas follow the
//! MIT-licensed save editors in RyudoSynbios/game-tools-collection (see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Choices, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{Arc, OnceLock};

pub const COTM: &str = "Castlevania: Circle of the Moon save";
pub const HOD: &str = "Castlevania: Harmony of Dissonance save";
pub const AOS: &str = "Castlevania: Aria of Sorrow save";
pub const DOS: &str = "Castlevania: Dawn of Sorrow save";
pub const POR: &str = "Castlevania: Portrait of Ruin save";
pub const OOE: &str = "Castlevania: Order of Ecclesia save";
pub const ADVANCE: &str = "Castlevania Advance Collection save";
pub const DOMINUS: &str = "Castlevania Dominus Collection save";

struct Game {
    key: &'static str,
    kind: &'static str,
    /// Its name inside a collection.
    title: &'static str,
    magic_at: usize,
    magic: &'static [u8],
    size: usize,
    slots: usize,
    /// Where a collection keeps the image of each region.
    packed: &'static [(&'static str, usize)],
}

const GAMES: [Game; 6] = [
    Game { key: "cotm", kind: COTM, title: "Circle of the Moon", magic_at: 0, magic: b"DRACULA AGB", size: 0x8000, slots: 8, packed: &[("Europe", 0x58E00), ("USA", 0x50D00), ("Japan", 0x48C00)] },
    Game { key: "hod", kind: HOD, title: "Harmony of Dissonance", magic_at: 0, magic: b"CASTLEVANIA1.00", size: 0x8000, slots: 3, packed: &[("Europe", 0x9D800), ("USA", 0x95700), ("Japan", 0x8D600)] },
    Game { key: "aos", kind: AOS, title: "Aria of Sorrow", magic_at: 0, magic: b"CASTLEVANIA2-010", size: 0x8000, slots: 3, packed: &[("Europe", 0xE2200), ("USA", 0xDA100), ("Japan", 0xD2000)] },
    Game { key: "dos", kind: DOS, title: "Dawn of Sorrow", magic_at: 0, magic: &[0xDF, 0xC0, 0xAD, 0xDE, 2], size: 0x2000, slots: 3, packed: &[("Europe", 0x68680), ("USA", 0x58580), ("Japan", 0x48480)] },
    Game { key: "por", kind: POR, title: "Portrait of Ruin", magic_at: 0, magic: &[0x64, 0x75, 0xA3, 8], size: 0xF000, slots: 6, packed: &[("Europe", 0xACAC0), ("USA", 0x9C9C0), ("Japan", 0x8C8C0)] },
    Game { key: "ooe", kind: OOE, title: "Order of Ecclesia", magic_at: 4, magic: b"JP KONAMI CV", size: 0x2000, slots: 3, packed: &[("Europe", 0xF0F00), ("USA", 0xE0E00), ("Japan", 0xD0D00), ("Korea", 0x101000)] },
];

impl Game {
    fn magic(&self, d: &[u8]) -> bool {
        d.len() >= self.size && d[self.magic_at..].starts_with(self.magic)
    }

    fn used(&self, d: &[u8], slot: usize) -> bool {
        match self.key {
            "cotm" => d[slot * 0x3D0 + 0x10] != 0,
            "hod" => d[slot * 0x3F8 + 0x10] != 0,
            "aos" => d[slot * 0x8F8 + 0x2D] != 0,
            "dos" => d[slot * 0x540 + 0x12C] != 0,
            "por" => d[slot + 8] != 0,
            _ => d[0x10] >> slot & 1 == 1,
        }
    }

    fn any_used(&self, d: &[u8]) -> bool {
        (0..self.slots).any(|s| self.used(d, s))
    }
}

struct Row {
    group: &'static str,
    name: &'static str,
    at: usize,
    step: usize,
    kind: &'static str,
    lo: i64,
    hi: i64,
    list: Option<Choices>,
    copies: Vec<(usize, usize)>,
}

fn rows(key: &str) -> &'static [Row] {
    static ROWS: OnceLock<HashMap<&'static str, Vec<Row>>> = OnceLock::new();
    let all = ROWS.get_or_init(|| {
        let text = crate::packed_text!("fmt/data/castlevania.tsv");
        let hex = |s: &str| usize::from_str_radix(s, 16).unwrap_or(0);
        let lists: HashMap<&str, Vec<(String, u64)>> = text
            .lines()
            .filter_map(|l| l.strip_prefix('='))
            .filter_map(|l| {
                let mut p = l.split('\t');
                Some((p.next()?, p.filter_map(|o| o.split_once(':')).filter_map(|(v, n)| Some((n.to_string(), v.parse().ok()?))).collect()))
            })
            .collect();
        let mut out: HashMap<&'static str, Vec<Row>> = HashMap::new();
        for l in text.lines().filter(|l| !l.starts_with(['=', '#'])) {
            let p: Vec<&'static str> = l.split('\t').collect();
            let [game, group, name, at, step, kind, lo, hi, list, copies] = p[..] else { continue };
            let copies = copies.split(',').filter_map(|c| c.split_once(':')).map(|(a, s)| (hex(a), hex(s))).collect();
            let list = lists.get(list).map(|o| Choices::new(o));
            out.entry(game).or_default().push(Row { group, name, at: hex(at), step: hex(step), kind, lo: lo.parse().unwrap_or(0), hi: hi.parse().unwrap_or(0), list, copies });
        }
        out
    });
    all.get(key).map_or(&[], Vec::as_slice)
}

fn word(d: &[u8], at: usize) -> i64 {
    d.get(at..at + 2).map_or(0, |b| i64::from(u16::from_le_bytes([b[0], b[1]])))
}

/// Adds one battery image, found at `base` in the builder's bytes. `top` is the game's name in a
/// collection, `region` the region there.
fn fill(b: &mut Builder, g: &Game, base: usize, top: Option<&str>, region: Option<&str>) {
    let d = b.d;
    let image = &d[base..];
    let add = |b: &mut Builder, group: &str, name: &str, column: &str, f: &mut dyn FnMut(&mut Builder, &[&str])| match top {
        Some(t) => f(b, &[t, group, name, column]),
        None => f(b, &[group, name, column]),
    };
    // The collection's Portrait of Ruin has three more bytes in each slot.
    let moved = |at: usize| base + at + if g.key == "por" && top.is_some() && at > 0x3A49 { 3 } else { 0 };
    let save_wide = region.unwrap_or("Unlocked");
    match g.key {
        "hod" => {
            let modes = [("None".to_string(), 0), ("Boss Rush Mode".into(), 1), ("Boss Rush and Sound Mode".into(), 2)];
            add(b, "Modes", "Extra modes", save_wide, &mut |b, p| {
                b.pick_bits(p, base + 0xBF8, Kind::U8, 0, 2, &modes);
            });
        }
        "ooe" => {
            let state = [("Locked".to_string(), 0), ("Unlocked".into(), 7)];
            for (name, at, bit) in [("Hard Mode, Albus Mode, Sound Test and Boss Rush Mode", 0x15, 4), ("Level 255 in Hard Mode", 0x16, 2)] {
                add(b, "Modes", name, save_wide, &mut |b, p| {
                    b.pick_bits(p, base + at, Kind::U8, bit, 3, &state);
                });
            }
        }
        _ => {}
    }
    for r in rows(g.key).iter().filter(|r| r.group == "Modes") {
        let bit = r.kind[1..].parse().unwrap_or(0);
        add(b, r.group, r.name, save_wide, &mut |b, p| {
            b.tick(p, base + r.at, Kind::U8, bit);
        });
    }
    for slot in (0..g.slots).filter(|&s| g.used(image, s)) {
        let name = format!("Slot {}", slot + 1);
        let column = region.map_or(name.clone(), |r| format!("{r}: {name}"));
        // Experience follows the level in the two later DS games, so both change together.
        let level = match g.key {
            "por" => Some((moved(0x3F51 + slot * 0x1800), moved(0x3F40 + slot * 0x1800), base + 0x22 + slot * 0x28, moved(0x3FA9 + slot * 0x1800))),
            "ooe" => Some((base + 0x354 + slot * 0x690, base + 0x83E + slot * 0x690, 0, base + 0x3B0 + slot * 0x690)),
            _ => None,
        };
        if let Some((at, most, copy, exp)) = level.filter(|l| l.3 + 4 <= d.len()) {
            let now = i64::from(d[at]);
            add(b, "Status", "Level", &column, &mut |b, p| b.count(p, now, 1, i64::from(d[most]).max(now), format!("l:{at}:{copy}:{exp}:{}", g.key)));
        }
        for r in rows(g.key).iter().filter(|r| r.group != "Modes") {
            let at = moved(r.at + slot * r.step);
            let kind = match r.kind {
                "u16" | "sp" => Kind::U16,
                "u32" => Kind::U32,
                _ => Kind::U8,
            };
            let Some(raw) = super::fields::read(d, at, kind, false).and_then(|v| v.as_i64()) else { continue };
            add(b, r.group, r.name, &column, &mut |b, p| {
                match r.kind {
                    // Points toward mastering a skill, shown for the skills the slot has.
                    "sp" => {
                        if raw >> 14 & 1 == 1 {
                            b.count(p, raw & 0xFFF, 0, r.hi.max(raw & 0xFFF), format!("s:{at}:{}", r.hi));
                        }
                    }
                    "lo" | "hi" => {
                        let shift = if r.kind == "hi" { 4 } else { 0 };
                        b.bits(p, at, Kind::U8, shift, 4, 0, r.lo, r.hi.max(raw >> shift & 15));
                    }
                    k if k.starts_with('b') => {
                        b.tick(p, at, Kind::U8, k[1..].parse().unwrap_or(0));
                    }
                    _ => match &r.list {
                        Some(list) if list.has(raw as u64) => {
                            b.pick_from(p, at, kind, list);
                        }
                        Some(_) => b.info(p, raw),
                        // The game keeps the part of these that came from upgrades as well.
                        None if g.key == "ooe" && r.name.starts_with("Max ") => {
                            let bonus = base + slot * r.step + match r.name { "Max HP" => 0x840, "Max MP" => 0x842, _ => 0x844 };
                            b.count(p, raw, r.lo, r.hi.max(raw), format!("m:{at}:{bonus}"));
                        }
                        None => {
                            b.ranged(p, at, kind, r.lo.min(raw), r.hi.max(raw));
                            for (copy, step) in &r.copies {
                                // The level on the file screen is FF while the slot plays Maxim.
                                let none = g.key == "hod" && r.name == "Level" && d.get(base + copy + slot * step) == Some(&0xFF);
                                if !none {
                                    b.mirror(p, base + copy + slot * step);
                                }
                            }
                        }
                    },
                }
            });
        }
    }
}

/// The experience a level starts at.
fn experience(key: &str, level: i64) -> u32 {
    let n = if level < 2 {
        0
    } else if key == "por" && level >= 50 {
        level * (level + 1) * (level * 6 - 145)
    } else {
        level * (level + 1) * (level * 3 + 2)
    };
    n as u32
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, value) in changes {
        let p: Vec<&str> = tag.split(':').collect();
        let n = |i: usize| -> usize { p.get(i).and_then(|v| v.parse().ok()).unwrap_or(0) };
        let v: i64 = value.parse().map_err(|_| problem!(Whole))?;
        let at = n(1);
        match p[0] {
            "l" => {
                let (copy, exp) = (n(2), n(3));
                d[at] = v as u8;
                if copy != 0 {
                    d[copy] = v as u8;
                }
                d[exp..exp + 4].copy_from_slice(&experience(p[4], v).to_le_bytes());
            }
            "m" => {
                let bonus = (word(d, n(2)) + v - word(d, at)).clamp(0, 0xFFFF) as u16;
                d[at..at + 2].copy_from_slice(&(v as u16).to_le_bytes());
                d[n(2)..n(2) + 2].copy_from_slice(&bonus.to_le_bytes());
            }
            // The top bit marks a mastered skill.
            "s" => {
                let full = i64::from(v >= n(2) as i64) << 15;
                let new = (word(d, at) & 0x7000 | full | v & 0xFFF) as u16;
                d[at..at + 2].copy_from_slice(&new.to_le_bytes());
            }
            _ => {}
        }
    }
    Ok(())
}

/// The CRC-16 of the DS firmware.
fn crc(d: &[u8], start: u16) -> u16 {
    super::crc16_arc(start, d)
}

fn sha1(d: &[u8]) -> [u8; 20] {
    use sha1::Digest;
    sha1::Sha1::digest(d).into()
}

/// `(where the sum is, where its starting value is, the bytes it covers)` of the CRC-16 sums.
fn sums(d: &[u8], key: &str) -> Vec<(usize, usize, std::ops::Range<usize>)> {
    let slots = 0..3;
    match key {
        "dos" => std::iter::once((0x80, 0x90, 0..0x70)).chain(slots.filter(|s| d[0x12C + s * 0x540] != 0).map(|s| (0x82 + 2 * s, 0x94 + 4 * s, 0x100 + 0x540 * s..0x5C4 + 0x540 * s))).collect(),
        "ooe" => std::iter::once((0x1CA, 0x1C8, 0x10..0x1C4)).chain(slots.filter(|s| d[0x10] >> s & 1 == 1).map(|s| (0x1D2 + 4 * s, 0x1D0 + 4 * s, 0x1E8 + 0x690 * s..0x878 + 0x690 * s))).collect(),
        _ => vec![],
    }
}

fn seal(d: &mut Vec<u8>) {
    let Some(g) = GAMES.iter().find(|g| g.magic(d)) else { return };
    match g.key {
        "cotm" => {
            for s in (0..8).filter(|&s| g.used(d, s)).collect::<Vec<_>>() {
                let b = &d[s * 0x3D0 + 0x10..s * 0x3D0 + 0x3E0];
                let sum = b.iter().fold(0u8, |a, x| a.wrapping_add(*x)).wrapping_sub(b[9]);
                d[s * 0x3D0 + 0x19] = sum;
            }
        }
        "por" => {
            for s in (0..6).filter(|&s| d[8 + s] != 0).collect::<Vec<_>>() {
                let sum = sha1(&d[0x3800 + s * 0x1800..0x3800 + s * 0x1800 + 3305]);
                d[0xE020 + 32 * s..0xE034 + 32 * s].copy_from_slice(&sum);
            }
            let sum = sha1(&d[..732]);
            d[0xE000..0xE014].copy_from_slice(&sum);
        }
        _ => {
            for (at, start, range) in sums(d, g.key) {
                let sum = crc(&d[range], word(d, start) as u16);
                d[at..at + 2].copy_from_slice(&sum.to_le_bytes());
            }
        }
    }
}

/// The room a packed image has in a collection.
fn room(g: &Game) -> usize {
    if matches!(g.key, "cotm" | "hod" | "aos") { 0x8000 } else { 0x10000 }
}

/// Every image packed in a collection: the game, the region, where it is and its bytes.
fn unpack(d: &[u8]) -> Vec<(&'static Game, &'static str, usize, Vec<u8>)> {
    const MAGIC: &[u8] = b"STATRAM0";
    if !(0x100000..0x1000000).contains(&d.len()) {
        return vec![];
    }
    // Some copies start with eight bytes of their own (the size).
    let extra = if d.starts_with(&[0x12, 0, 1, 0]) { 0 } else { 8 };
    let mut out = vec![];
    for g in &GAMES {
        for (region, at) in g.packed {
            let at = at + extra;
            if !d.get(at..).is_some_and(|x| x.starts_with(MAGIC)) {
                continue;
            }
            let Some(n) = d.get(at + 12..at + 16).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize) else { continue };
            let Some(z) = d.get(at + 0x100..).and_then(|x| x.get(..n)).filter(|_| n <= room(g)) else { continue };
            let mut image = vec![];
            if flate2::read::ZlibDecoder::new(z).take(0x100000).read_to_end(&mut image).is_ok() && g.magic(&image) {
                out.push((g, *region, at, image));
            }
        }
    }
    out
}

/// Packs the changed images again. An image that is as it was stays packed as it was.
/// Gives nothing back when one no longer fits, which fails the save.
fn repack(original: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = original.to_vec();
    let mut from = 0;
    for (g, _, at, image) in unpack(original) {
        let Some(new) = inner.get(from..from + image.len()) else { break };
        from += image.len();
        if new == image {
            continue;
        }
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        // The collection keeps the sum of this game and leaves the DS ones at zero.
        let mut new = new.to_vec();
        if g.key == "cotm" {
            seal(&mut new);
        }
        let Ok(packed) = z.write_all(&new).and_then(|()| z.finish()) else { return vec![] };
        let old = u32::from_le_bytes([out[at + 12], out[at + 13], out[at + 14], out[at + 15]]) as usize;
        let start = at + 0x100;
        if start + packed.len() > out.len() || packed.len() > room(g) {
            return vec![];
        }
        out[start..start + old].fill(0);
        out[start..start + packed.len()].copy_from_slice(&packed);
        for o in [0x0C, 0x48, 0x88, 0xC8] {
            out[at + o..at + o + 4].copy_from_slice(&(packed.len() as u32).to_le_bytes());
        }
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.len() <= 0x100000 && GAMES.iter().any(|g| g.magic(d) && (g.key != "por" || d.len() >= 0x10000) && g.any_used(d))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let g = GAMES.iter().find(|g| looks(d) && g.magic(d)).ok_or(problem!(OtherFile, "not a Castlevania save"))?;
    let mut b = Builder::new(d);
    fill(&mut b, g, 0, None, None);
    let checksum = if matches!(g.key, "hod" | "aos") { Checksum::None } else { Checksum::Custom(seal) };
    Ok(b.finish_with(g.kind, checksum, Some(post)).with_note(tx("Close the emulator first.")))
}

pub fn looks_collection(d: &[u8]) -> bool {
    d.len() >= 0x100000 && [0, 8].iter().any(|x| GAMES.iter().any(|g| g.packed.iter().any(|(_, at)| d.get(at + x..).is_some_and(|s| s.starts_with(b"STATRAM0")))))
}

pub fn parse_collection(d: &[u8]) -> Result<TreeDoc, String> {
    let images: Vec<_> = unpack(d);
    if !images.iter().any(|(g, _, _, i)| g.any_used(i)) {
        return Err(problem!(Nothing, "no saved game in this Castlevania collection").into());
    }
    let kind = if images.iter().any(|(g, ..)| matches!(g.key, "dos" | "por" | "ooe")) { DOMINUS } else { ADVANCE };
    let inner: Vec<u8> = images.iter().flat_map(|(_, _, _, i)| i.iter().copied()).collect();
    let mut b = Builder::new(&inner);
    let mut from = 0;
    for (g, region, _, image) in &images {
        if g.any_used(image) {
            fill(&mut b, g, from, Some(g.title), Some(region));
        }
        from += image.len();
    }
    b.inside(d, repack);
    Ok(b.finish_with(kind, Checksum::None, Some(post)).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::zlib::zlib;

    /// A battery save with its first slot in use.
    fn image(key: &str) -> Vec<u8> {
        let g = GAMES.iter().find(|g| g.key == key).unwrap();
        let mut d = vec![0u8; if key == "por" { 0x10000 } else { g.size }];
        d[g.magic_at..g.magic_at + g.magic.len()].copy_from_slice(g.magic);
        match key {
            "cotm" | "hod" => d[0x10] = 1,
            "aos" => d[0x2D] = 5,
            "dos" => d[0x12C] = 1,
            "por" => {
                d[8] = 1;
                d[0x3F40] = 50;
                d[0x3F51] = 3;
                d[0x3CB2] = 0x40;
            }
            _ => {
                d[0x10] = 1;
                d[0x354] = 2;
                d[0x83E] = 50;
            }
        }
        d
    }

    #[test]
    fn every_game_opens_and_keeps_its_bytes() {
        for g in &GAMES {
            let d = image(g.key);
            let doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, g.kind);
            assert_eq!(doc.to_bytes().unwrap(), d, "{}", g.key);
            assert!(doc.view["Inventory"].as_object().unwrap().len() > 50);
            assert!(parse(&d[..0x1000]).is_err());
        }
    }

    #[test]
    fn edits_reach_the_copies_and_sums() {
        let mut doc = parse(&image("aos")).unwrap();
        doc.set("/Status/Level/Slot 1", 50.into()).unwrap();
        doc.set("/Status/Gold/Slot 1", 12345.into()).unwrap();
        assert!(doc.set("/Souls/Bat/Slot 1", 10.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[0x2D], out[0x1AC], word(&out, 0x1B4)), (50, 50, 12345));

        let mut doc = parse(&image("dos")).unwrap();
        doc.set("/Souls/Bat/Slot 1", 9.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(word(&out, 0x82) as u16, crc(&out[0x100..0x5C4], word(&out, 0x94) as u16));

        let mut doc = parse(&image("por")).unwrap();
        doc.set("/Status/Level/Slot 1", 50.into()).unwrap();
        doc.set("/Skill points/Knife/Slot 1", 300.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[0x3F51], out[0x22]), (50, 50));
        assert_eq!(out[0x3FA9..0x3FAD], (50 * 51 * 155u32).to_le_bytes());
        assert_eq!(word(&out, 0x3CB1), 0xC000 | 300);
        assert_eq!(out[0xE000..0xE014], sha1(&out[..732]));
    }

    #[test]
    fn a_harmony_of_dissonance_level_reaches_the_file_screen_unless_maxim_is_played() {
        for (before, after) in [(1u8, 50u8), (0xFF, 0xFF)] {
            let mut d = image("hod");
            d[0x1C] = 1;
            d[0x12D] = before;
            let mut doc = parse(&d).unwrap();
            doc.set("/Status/Level/Slot 1", 50.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!((out[0x1C], out[0x12D]), (50, after));
        }
    }

    #[test]
    fn collection_images_are_packed_again() {
        let mut d = vec![0u8; 0x110000];
        for (key, at) in [("dos", 0x58588), ("por", 0x9C9C8)] {
            let z = zlib(&image(key), 6);
            d[at..at + 8].copy_from_slice(b"STATRAM0");
            d[at + 12..at + 16].copy_from_slice(&(z.len() as u32).to_le_bytes());
            d[at + 0x100..at + 0x100 + z.len()].copy_from_slice(&z);
        }
        assert!(looks_collection(&d));
        let mut doc = parse_collection(&d).unwrap();
        assert_eq!(doc.kind_name, DOMINUS);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Dawn of Sorrow/Status/Gold/USA: Slot 1", 777.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x9C9C8..], d[0x9C9C8..]);
        assert_eq!(parse_collection(&out).unwrap().view, doc.view);

        // A length that runs into the next image is not a packed image.
        d[0x58588 + 12..0x58588 + 16].copy_from_slice(&0x10001u32.to_le_bytes());
        assert!(unpack(&d).iter().all(|(g, ..)| g.key == "por"));
    }

    #[test]
    fn circle_of_the_moon_is_sealed_in_a_collection() {
        let z = zlib(&image("cotm"), 6);
        let (mut d, at) = (vec![0u8; 0x110000], 0x50D08);
        d[at..at + 8].copy_from_slice(b"STATRAM0");
        d[at + 12..at + 16].copy_from_slice(&(z.len() as u32).to_le_bytes());
        d[at + 0x100..at + 0x100 + z.len()].copy_from_slice(&z);
        let mut doc = parse_collection(&d).unwrap();
        doc.set("/Circle of the Moon/Inventory/Potion/USA: Slot 1", 7.into()).unwrap();
        let image = unpack(&doc.to_bytes().unwrap()).remove(0).3;
        let sum = image[0x10..0x3E0].iter().fold(0u8, |a, x| a.wrapping_add(*x)).wrapping_sub(image[0x19]);
        assert_eq!((image[0x19], sum != 0), (sum, true));
    }

    #[test]
    #[ignore = "needs CASTLEVANIA_SAVES, a folder of saves"]
    fn real_saves() {
        fn files(p: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(p).unwrap().flatten() {
                if e.path().is_dir() { files(&e.path(), out) } else { out.push(e.path()) }
            }
        }
        let mut all = vec![];
        files(std::env::var("CASTLEVANIA_SAVES").expect("CASTLEVANIA_SAVES").as_ref(), &mut all);
        all.sort();
        for f in all {
            let d = std::fs::read(&f).unwrap();
            let d = &d[..super::super::memcard::dsv_split(&d).unwrap_or(d.len())];
            let open = |d: &[u8]| if looks_collection(d) { parse_collection(d) } else { parse(d) };
            let Ok(mut doc) = open(d) else { println!("no: {f:?}"); continue };
            assert_eq!(doc.to_bytes().unwrap(), d, "{f:?}");
            let fields: Vec<String> = doc.editable.iter().map(|(p, _)| p.to_string()).collect();
            let mut n = 0;
            for p in &fields {
                let now = doc.view.pointer(p).unwrap().clone();
                let new = if let Some(v) = now.as_i64() { serde_json::Value::from(v + 1) } else if let Some(v) = now.as_bool() { (!v).into() } else { continue };
                n += usize::from(doc.set(p, new).is_ok());
            }
            let out = doc.to_bytes().unwrap();
            let again = open(&out).unwrap();
            assert!(doc.view == again.view || doc.reshaped() && doc.agrees_with(&again), "{f:?}");
            println!("{} {f:?}: {n} of {} changed", doc.kind_name, fields.len());
            if let Ok(o) = std::env::var("CASTLEVANIA_OUT") {
                std::fs::write(format!("{o}/{}", f.to_string_lossy().replace('/', "_")), out).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("image", &image("aos"), 30);
        crate::edit_fuzz::edits_hold("image", &image("dos"), 30);
    }
}
