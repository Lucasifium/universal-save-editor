//! Command & Conquer saves: the first game, Tiberian Sun, Red Alert, Red Alert 2, Yuri's Revenge
//! and Generals Zero Hour. All keep the game's own objects, so the money sits at a fixed place in each
//! side's record. Layouts follow the source code that Electronic Arts published under the
//! GPL-3.0 (Tiberian Dawn, Red Alert, Generals Zero Hour); Red Alert 2 and Yuri's Revenge from
//! saves.

use super::bytes::{size16_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use super::lzo1x::decompress;
use crate::tree::{Backend, TreeDoc};
use blowfish::cipher::{generic_array::GenericArray, BlockDecrypt, BlockEncrypt, KeyInit};
use blowfish::Blowfish;
use serde_json::{Map, Value};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

const MOST: i64 = i32::MAX as i64;
const NOTE: &str = "Close the game first.";

/// One side: its name, and where its credits and what it has in storage are.
struct Side<'a> {
    name: &'a str,
    yours: bool,
    credits: usize,
    stored: usize,
}

fn show(b: &mut Builder, d: &[u8], sides: &[Side]) -> Option<()> {
    if sides.iter().filter(|s| s.yours).count() != 1 {
        return None;
    }
    for s in sides {
        let path: &[&str] = if s.yours { &["Your side"] } else { &["Other sides", s.name] };
        if s.yours {
            b.info(&["Your side", "Name"], s.name);
        }
        b.ranged(&[path, &["Credits"]].concat(), s.credits, Kind::I32, -MOST, MOST)?;
        b.info(&[path, &["In storage"]].concat(), u32_at(d, s.stored)? as i32);
    }
    Some(())
}

pub const DAWN: &str = "Command & Conquer save";
const DAWN_SIDES: [&str; 10] = ["GDI", "Nod", "Neutral", "Special", "Multi 1", "Multi 2", "Multi 3", "Multi 4", "Multi 5", "Multi 6"];
const DAWN_SIZE: usize = 1795;

/// The first game: nothing is packed. Each record comes after its number and its size.
fn dawn(d: &[u8]) -> Option<TreeDoc> {
    let you = usize::from(*d.get(48)?);
    if u32_at(d, 49)? != 0x0100_1897 || you > 1 || d.len() > 4 << 20 {
        return None;
    }
    let step = DAWN_SIZE + 8;
    let is = |at: usize| (0..10).all(|i| u32_at(d, at + i * step) == Some(i as u32) && u32_at(d, at + i * step + 4) == Some(DAWN_SIZE as u32));
    let mark = [[0; 4], (DAWN_SIZE as u32).to_le_bytes()].concat();
    let mut found = memchr::memmem::find_iter(d, &mark).filter(|at| is(*at));
    let (at, None) = (found.next()?, found.next()) else { return None };
    let number = |i: usize, field: usize| at + i * step + 8 + field;
    let mut b = Builder::new(d);
    b.info(&["Mission"], u32_at(d, 44)?);
    let mut sides = vec![];
    for (i, name) in DAWN_SIDES.iter().enumerate() {
        let (stored, credits) = (number(i, 210), number(i, 214));
        if i == you || u32_at(d, credits)? != 0 {
            sides.push(Side { name, yours: i == you, credits, stored });
        }
    }
    show(&mut b, d, &sides)?;
    Some(b.finish(DAWN, Checksum::None))
}

pub const ALERT: &str = "Red Alert save";
const ALERT_SIDES: [&str; 20] = [
    "Spain", "Greece", "USSR", "England", "Ukraine", "Germany", "France", "Turkey", "GoodGuy", "BadGuy", "Neutral", "Special", "Multi 1", "Multi 2", "Multi 3",
    "Multi 4", "Multi 5", "Multi 6", "Multi 7", "Multi 8",
];
const ALERT_HEAD: usize = 73;
const ALERT_SIZE: usize = 6056;
const ALERT_TABLE: usize = 990_795;
const ALERT_BLOCK: usize = 4096;
/// The public key in the game's source, which it also uses as the key for its saves.
const ALERT_KEY: [u8; 40] = [
    0x15, 0x7F, 0x43, 0xAA, 0x3D, 0x4F, 0xFB, 0xD1, 0xE6, 0xC1, 0xB0, 0xF8, 0x6A, 0x0E, 0xDD, 0xAB, 0x4A, 0xB0, 0x82, 0x66, 0xFA, 0x54, 0xAA, 0xE8, 0xA2, 0x3F, 0x71, 0x51, 0xD6, 0x60, 0x51, 0x56,
    0xE4, 0xFC, 0x39, 0x6D, 0x08, 0xDA, 0xBC, 0x51,
];

fn alert_cipher() -> Option<Blowfish> {
    let mut key = [0; 56];
    key[..40].copy_from_slice(&ALERT_KEY);
    Blowfish::new_from_slice(&key).ok()
}

/// The packed blocks, still packed, and the size each has unpacked.
fn alert_blocks(plain: &[u8]) -> Option<Vec<(Range<usize>, usize)>> {
    let mut blocks = vec![];
    let mut at = 0;
    while at < plain.len() {
        let end = (at + 4).checked_add(size16_at(plain, at)?)?;
        let size = size16_at(plain, at + 2)?;
        if end > plain.len() || size > ALERT_BLOCK {
            return None;
        }
        blocks.push((at + 4..end, size));
        at = end;
    }
    Some(blocks)
}

fn alert_plain(d: &[u8]) -> Option<Vec<u8>> {
    let cipher = alert_cipher()?;
    let mut plain = d.get(ALERT_HEAD..)?.to_vec();
    // A last part shorter than a block is left as it is.
    for b in plain.chunks_exact_mut(8) {
        cipher.decrypt_block(GenericArray::from_mut_slice(b));
    }
    Some(plain)
}

fn alert_unpack(d: &[u8]) -> Option<Vec<u8>> {
    let plain = alert_plain(d)?;
    let blocks = alert_blocks(&plain)?;
    if blocks.iter().map(|b| b.1).sum::<usize>() > 8 << 20 {
        return None;
    }
    let mut inner = vec![];
    for (at, size) in blocks {
        inner.extend(decompress(&plain[at], size)?);
    }
    Some(inner)
}

/// Literal bytes only, for a whole block that can't be packed.
fn stored(d: &[u8]) -> Vec<u8> {
    let mut out = vec![0];
    let mut left = d.len().saturating_sub(18);
    while left > 255 {
        out.push(0);
        left -= 255;
    }
    out.push(left as u8);
    out.extend(d);
    out.extend([0x11, 0, 0]);
    out
}

fn alert_put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let (Some(old), Some(plain), Some(cipher)) = (alert_unpack(outer), alert_plain(outer), alert_cipher()) else { return outer.to_vec() };
    let mut new = vec![];
    let mut at = 0;
    for (packed, size) in alert_blocks(&plain).unwrap_or_default() {
        let part = &inner[at..at + size];
        let bytes = if part == &old[at..at + size] {
            plain[packed].to_vec()
        } else {
            lzokay_native::compress(part).ok().filter(|b| b.len() <= ALERT_BLOCK).unwrap_or_else(|| stored(part))
        };
        new.extend((bytes.len() as u16).to_le_bytes());
        new.extend((size as u16).to_le_bytes());
        new.extend(bytes);
        at += size;
    }
    for b in new.chunks_exact_mut(8) {
        cipher.encrypt_block(GenericArray::from_mut_slice(b));
    }
    [&outer[..ALERT_HEAD - 20], Sha1::digest(&new).as_slice(), &new].concat()
}

/// Red Alert: 4 KB blocks packed with LZO, then Blowfish, with the SHA-1 of that in front.
fn alert(d: &[u8]) -> Option<TreeDoc> {
    let you = usize::from(*d.get(48)?);
    if u32_at(d, 49)? != 0x0100_618B || you >= 12 || d.len() < ALERT_HEAD || d.len() > 16 << 20 {
        return None;
    }
    if Sha1::digest(&d[ALERT_HEAD..]).as_slice() != &d[ALERT_HEAD - 20..ALERT_HEAD] {
        return None;
    }
    let inner = alert_unpack(d)?;
    let step = ALERT_SIZE + 4;
    if u32_at(&inner, ALERT_TABLE - 4)? != 20 || (0..20).any(|i| u32_at(&inner, ALERT_TABLE + i * step) != Some(i as u32)) {
        return None;
    }
    let mut b = Builder::new(&inner);
    b.info(&["Mission"], u32_at(d, 44)?);
    let mut sides = vec![];
    for (i, name) in ALERT_SIDES.iter().enumerate() {
        let at = ALERT_TABLE + i * step + 4;
        if i == you || u32_at(&inner, at + 407)? != 0 {
            sides.push(Side { name, yours: i == you, credits: at + 407, stored: at + 403 });
        }
    }
    show(&mut b, &inner, &sides)?;
    b.inside(d, alert_put);
    Some(b.finish(ALERT, Checksum::None))
}

pub const YURI: &str = "Yuri's Revenge save";
pub const RED_ALERT_2: &str = "Red Alert 2 save";
/// The class id the game writes in front of every side.
const YURI_SIDE: [u8; 16] = [0x10, 0xA9, 0xD4, 0xD9, 0xC6, 0x87, 0xD1, 0x11, 0xB7, 0x07, 0x00, 0xA0, 0x24, 0xDD, 0xAF, 0xD1];
const YURI_BLOCK: usize = 0x1_0000;

/// A stream of a compound file: its size field, its size, and the sectors it is in.
struct Stream {
    size_at: usize,
    size: usize,
    sectors: Vec<usize>,
}

/// The large streams of a compound file with 512-byte sectors.
fn streams(d: &[u8]) -> Option<HashMap<String, Stream>> {
    if !d.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) || size16_at(d, 30)? != 9 || d.len() > 64 << 20 {
        return None;
    }
    let mut fat_sectors: Vec<u32> = (0..109).filter_map(|i| u32_at(d, 76 + 4 * i)).collect();
    let mut more = u32_at(d, 68)?;
    let mut left = d.len() / 512;
    while more < 0xFFFF_FFFA {
        left = left.checked_sub(1)?;
        let at = (more as usize + 1) * 512;
        for i in 0..127 {
            fat_sectors.push(u32_at(d, at + 4 * i)?);
        }
        more = u32_at(d, at + 508)?;
    }
    let mut fat = vec![];
    for s in fat_sectors.into_iter().filter(|s| *s < 0xFFFF_FFFA) {
        if fat.len() > d.len() {
            return None;
        }
        let at = (s as usize + 1) * 512;
        for i in 0..128 {
            fat.push(u32_at(d, at + 4 * i)?);
        }
    }
    // The start of every sector in a chain.
    let chain = |mut s: u32| -> Option<Vec<usize>> {
        let mut out = vec![];
        while s < 0xFFFF_FFFA {
            let at = (s as usize + 1) * 512;
            // The game leaves out the unused end of the last sector.
            if at >= d.len() || out.len() > d.len() / 512 {
                return None;
            }
            out.push(at);
            s = *fat.get(s as usize)?;
        }
        Some(out)
    };
    let small = u32_at(d, 56)? as usize;
    let mut found = HashMap::new();
    for sector in chain(u32_at(d, 48)?)? {
        for at in (sector..sector + 512).step_by(128).filter(|at| at + 128 <= d.len()) {
            let (letters, size) = (size16_at(d, at + 64)? / 2, u32_at(d, at + 120)? as usize);
            if d[at + 66] != 2 || size < small || !(1..=32).contains(&letters) {
                continue;
            }
            let name: Vec<u16> = (0..letters - 1).filter_map(|i| size16_at(d, at + 2 * i)).map(|c| c as u16).collect();
            let sectors = chain(u32_at(d, at + 116)?)?;
            if size > sectors.iter().map(|s| d.len().min(s + 512) - s).sum() {
                return None;
            }
            if found.insert(String::from_utf16(&name).ok()?, Stream { size_at: at + 120, size, sectors }).is_some() || found.len() > 64 {
                return None;
            }
        }
    }
    Some(found)
}

fn yuri_packed(d: &[u8], s: &Stream) -> Vec<u8> {
    let mut packed: Vec<u8> = s.sectors.iter().flat_map(|at| &d[*at..d.len().min(at + 512)]).copied().collect();
    packed.truncate(s.size);
    packed
}

/// The blocks of the stream, still packed. The size said for the last one is too large.
fn yuri_blocks(packed: &[u8]) -> Option<Vec<Range<usize>>> {
    let mut blocks = vec![];
    let mut at = 0;
    while at < packed.len() {
        let end = (at + 8).checked_add(u32_at(packed, at)? as usize)?;
        if u32_at(packed, at + 4)? as usize != YURI_BLOCK || end > packed.len() || blocks.len() > 4096 {
            return None;
        }
        blocks.push(at + 8..end);
        at = end;
    }
    blocks.pop();
    Some(blocks)
}

fn yuri_unpack(packed: &[u8]) -> Option<Vec<u8>> {
    let mut inner = vec![];
    for b in yuri_blocks(packed)? {
        inner.extend(decompress(&packed[b], YURI_BLOCK)?);
    }
    Some(inner)
}

#[derive(Clone, Debug)]
struct Yuri {
    file: Arc<Vec<u8>>,
    at: Vec<usize>,
}

impl Yuri {
    fn put(&self, changes: &[(usize, Value)]) -> Option<Vec<u8>> {
        let mut out = (*self.file).clone();
        let all = streams(&out)?;
        let s = all.get("CONTENTS")?;
        let packed = yuri_packed(&out, s);
        let blocks = yuri_blocks(&packed)?;
        let mut inner = yuri_unpack(&packed)?;
        let mut touched = HashSet::new();
        for (i, v) in changes {
            let n = i32::try_from(v.as_i64()?).ok()?;
            let at = self.at[*i];
            inner.get_mut(at..at + 4)?.copy_from_slice(&n.to_le_bytes());
            touched.extend([at / YURI_BLOCK, (at + 3) / YURI_BLOCK]);
        }
        let mut new = vec![];
        for (i, b) in blocks.iter().enumerate() {
            let bytes = match touched.contains(&i) {
                true => lzokay_native::compress(&inner[i * YURI_BLOCK..(i + 1) * YURI_BLOCK]).ok()?,
                false => packed[b.clone()].to_vec(),
            };
            new.extend((bytes.len() as u32).to_le_bytes());
            new.extend((YURI_BLOCK as u32).to_le_bytes());
            new.extend(bytes);
        }
        new.extend(&packed[blocks.last()?.end..]);
        // The stream stays in the sectors it has, so it can only get a little longer.
        if new.len() > s.sectors.len() * 512 {
            return None;
        }
        out[s.size_at..s.size_at + 4].copy_from_slice(&(new.len() as u32).to_le_bytes());
        new.resize(s.sectors.len() * 512, 0);
        for (at, part) in s.sectors.iter().zip(new.chunks(512)) {
            if out.len() < at + 512 {
                out.resize(at + 512, 0);
            }
            out[*at..at + 512].copy_from_slice(part);
        }
        Some(out)
    }
}

impl Backend for Yuri {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok((*self.file).clone());
        }
        self.put(changes).ok_or_else(|| problem!(WontFit, "the changed save does not fit in the file").to_string())
    }

    fn check(&self, _leaf: usize, v: &Value) -> Result<(), String> {
        match v.as_i64() {
            Some(n) if (0..=MOST).contains(&n) => Ok(()),
            _ => Err(format!("this must be a whole number from 0 to {MOST}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub const TIBERIAN_SUN: &str = "Tiberian Sun save";
/// The class id in front of every kind of side in Tiberian Sun.
const SUN_TYPE: [u8; 16] = [0x28, 0x39, 0xD4, 0x1D, 0x6B, 0x04, 0xD2, 0x11, 0xAC, 0xA4, 0x00, 0x60, 0x08, 0x05, 0x5B, 0xB5];

/// Where a side keeps its number, its name, whether it is the player's, and its credits.
#[derive(Clone, Copy)]
struct SideLayout {
    kind: &'static str,
    number: usize,
    name: SideName,
    yours: usize,
    credits: usize,
}

#[derive(Clone, Copy)]
enum SideName {
    Own(usize),
    /// In the record of its kind, found by the address both keep: here in the side, and the name
    /// in the other record, which starts with that address.
    Kind(usize, usize),
}

/// Red Alert 2 1.006, Yuri's Revenge 1.001 and Tiberian Sun 2.03. The last follows TS++
/// (GPL-3.0; see THIRD_PARTY_NOTICES.md).
const SIDE_LAYOUTS: [SideLayout; 3] = [
    SideLayout { kind: RED_ALERT_2, number: 0x34, name: SideName::Own(89_828), yours: 0x138, credits: 0x250 },
    SideLayout { kind: YURI, number: 0x34, name: SideName::Own(90_104), yours: 0x1F0, credits: 0x310 },
    SideLayout { kind: TIBERIAN_SUN, number: 0x24, name: SideName::Kind(0x28, 0x18), yours: 0xC8, credits: 0x1A8 },
];

/// The place of a side's name.
fn side_name(inner: &[u8], side: usize, name: SideName) -> Option<usize> {
    match name {
        SideName::Own(at) => Some(side + at),
        SideName::Kind(address, at) => {
            let mark = [&SUN_TYPE[..], inner.get(side + address..side + address + 4)?].concat();
            memchr::memmem::find(inner, &mark).map(|n| n + SUN_TYPE.len() + at)
        }
    }
}

/// Red Alert 2, Yuri's Revenge and Tiberian Sun: a compound file whose CONTENTS stream is packed
/// with LZO.
fn yuri(d: &[u8]) -> Option<TreeDoc> {
    let all = streams(d)?;
    let inner = yuri_unpack(&yuri_packed(d, all.get("CONTENTS")?))?;
    SIDE_LAYOUTS.into_iter().find_map(|l| sides(d, &inner, l))
}

fn sides(d: &[u8], inner: &[u8], l: SideLayout) -> Option<TreeDoc> {
    let mut at = vec![];
    let mut editable = HashMap::new();
    let mut yours = None;
    let mut others = Map::new();
    let mut names = HashSet::new();
    for (i, side) in memchr::memmem::find_iter(inner, &YURI_SIDE).map(|n| n + 16).enumerate() {
        let name_at = side_name(inner, side, l.name)?;
        let name = inner.get(name_at..name_at + 21)?;
        let name = std::str::from_utf8(&name[..memchr::memchr(0, name)?]).ok().filter(|n| !n.is_empty() && n.chars().all(|c| !c.is_control()))?;
        if u32_at(inner, side + l.number)? as usize != i || *inner.get(side + l.yours)? > 1 || i > 255 {
            return None;
        }
        let credits = i64::from(u32_at(inner, side + l.credits)? as i32);
        let row = Map::from_iter([("Name".to_string(), name.into()), ("Credits".to_string(), credits.into())]);
        let path = if inner[side + l.yours] == 1 {
            if yours.replace(row).is_some() {
                return None;
            }
            "/Your side/Credits".to_string()
        } else if credits != 0 {
            let mut key = name.to_string();
            while !names.insert(key.clone()) {
                key = format!("{key} ({})", i + 1);
            }
            let path = format!("/Other sides/{}/Credits", crate::tree::esc(&key));
            others.insert(key, serde_json::json!({ "Credits": credits }));
            path
        } else {
            continue;
        };
        editable.insert(path, at.len());
        at.push(side + l.credits);
    }
    let view = Map::from_iter([("Your side".to_string(), Value::Object(yours?)), ("Other sides".to_string(), Value::Object(others))]);
    let backend = Yuri { file: Arc::new(d.to_vec()), at };
    Some(TreeDoc::new(Value::Object(view), editable, l.kind, Box::new(backend)).with_note(crate::i18n::tx(NOTE)))
}

pub const GENERALS: &str = "Generals Zero Hour save";

/// The chunk with this name: a short name, the length, then the data.
fn chunk<'a>(d: &'a [u8], name: &str) -> Option<(usize, &'a [u8])> {
    let mut at = 0;
    while at < d.len() {
        let from = at + 5 + usize::from(d[at]);
        let end = from.checked_add(u32_at(d, from - 4)? as usize)?;
        let data = d.get(from..end)?;
        if &d[at + 1..from - 4] == name.as_bytes() {
            return Some((from, data));
        }
        at = end;
    }
    None
}

/// Where the list of a general's sciences ends, if there is one here.
fn sciences(d: &[u8], at: usize) -> Option<usize> {
    let mut end = at + 3;
    let n = size16_at(d, at + 1).filter(|n| d[at] == 1 && (1..=200).contains(n))?;
    for _ in 0..n {
        let len = usize::from(*d.get(end)?);
        if !d.get(end + 1..end + 1 + len)?.starts_with(b"SCIENCE_") {
            return None;
        }
        end += 1 + len;
    }
    Some(end)
}

/// Generals Zero Hour: nothing is packed. Money comes first in each player's record.
fn generals(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(b"\x0fCHUNK_GameState") || d.len() > 64 << 20 {
        return None;
    }
    let (base, p) = chunk(d, "CHUNK_Players")?;
    let players = u32_at(p, 1).filter(|n| p[0] == 1 && (2..=16).contains(n))? as usize;
    // Version 8 of a player, version 1 of the money, the amount, the upgrades, not bought early.
    let start = |at: usize| {
        let lists_empty = p.get(at + 9..at + 15) == Some(&[1, 0, 0, 1, 0, 0]);
        (p[at..].starts_with(&[8, 1]) && size16_at(p, at + 6)? < 200 && p.get(at + 8)? < &2 && lists_empty).then_some(at)
    };
    let starts: Vec<usize> = (5..p.len()).filter_map(start).take(17).collect();
    if starts.len() != players || starts[0] != 5 {
        return None;
    }
    let mut b = Builder::new(d);
    // The first player is always the neutral one, which nobody plays.
    for (i, at) in starts.iter().enumerate().skip(1) {
        let to = starts.get(i + 1).copied().unwrap_or(p.len());
        let name = format!("Player {}", i + 1);
        let row = |label: &'static str| ["Players".to_string(), name.clone(), label.to_string()];
        let put = |b: &mut Builder, label: &'static str, at: usize, most: i64| {
            let path = row(label);
            b.ranged(&path.each_ref().map(String::as_str), base + at, Kind::I32, 0, most)
        };
        put(&mut b, "Money", at + 2, MOST)?;
        let Some(end) = (*at..to).find_map(|n| sciences(p, n)) else { continue };
        let (rank, points) = (u32_at(p, end)?, u32_at(p, end + 8)?);
        if !(1..=10).contains(&rank) || points > 99 {
            return None;
        }
        b.info(&["Players", &name, "Rank"], rank);
        put(&mut b, "General's points", end + 8, 99)?;
    }
    Some(b.finish(GENERALS, Checksum::None))
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.starts_with(&[0xD0, 0xCF]) {
        return yuri(d);
    }
    dawn(d).or_else(|| alert(d)).or_else(|| generals(d)).map(|t| t.with_note(crate::i18n::tx(NOTE)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put(d: &mut [u8], at: usize, n: i32) {
        d[at..at + 4].copy_from_slice(&n.to_le_bytes());
    }

    fn dawn_save() -> Vec<u8> {
        let mut d = vec![0; 60 + 10 * (DAWN_SIZE + 8)];
        put(&mut d, 44, 7);
        put(&mut d, 49, 0x0100_1897);
        for i in 0..10 {
            let at = 60 + i * (DAWN_SIZE + 8);
            put(&mut d, at, i as i32);
            put(&mut d, at + 4, DAWN_SIZE as i32);
            put(&mut d, at + 8 + 214, [5000, 300, 0, 0, 0, 0, 0, 0, 0, 0][i]);
        }
        d
    }

    #[test]
    fn the_first_game() {
        let d = dawn_save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(
            doc.view,
            json!({"Mission": 7, "Your side": {"Name": "GDI", "Credits": 5000, "In storage": 0}, "Other sides": {"Nod": {"Credits": 300, "In storage": 0}}})
        );
        doc.set("/Your side/Credits", json!(9000)).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(d.iter().zip(&new).filter(|(a, b)| a != b).count(), 2);
        assert_eq!(parse(&new).unwrap().view["Your side"]["Credits"], json!(9000));
        assert!(parse(&d[..d.len() - 1]).is_some());
        assert!(parse(&d[..d.len() - DAWN_SIZE - 4]).is_none());
    }

    fn alert_save() -> Vec<u8> {
        let mut inner: Vec<u8> = (0..ALERT_TABLE + 20 * (ALERT_SIZE + 4) + 500).map(|i| (i * i / 7) as u8).collect();
        put(&mut inner, ALERT_TABLE - 4, 20);
        for i in 0..20 {
            let at = ALERT_TABLE + i * (ALERT_SIZE + 4);
            put(&mut inner, at, i as i32);
            put(&mut inner, at + 4 + 403, 0);
            put(&mut inner, at + 4 + 407, [0, 2500, -100][i.min(3) % 3]);
        }
        let mut plain = vec![];
        for part in inner.chunks(ALERT_BLOCK) {
            let bytes = if plain.is_empty() { stored(part) } else { lzokay_native::compress(part).unwrap() };
            plain.extend((bytes.len() as u16).to_le_bytes());
            plain.extend((part.len() as u16).to_le_bytes());
            plain.extend(bytes);
        }
        let cipher = alert_cipher().unwrap();
        plain.chunks_exact_mut(8).for_each(|b| cipher.encrypt_block(GenericArray::from_mut_slice(b)));
        let mut d = vec![0; ALERT_HEAD - 20];
        d[48] = 1;
        put(&mut d, 49, 0x0100_618B);
        d.extend(Sha1::digest(&plain));
        d.extend(plain);
        d
    }

    #[test]
    fn red_alert() {
        let d = alert_save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Your side"], json!({"Name": "Greece", "Credits": 2500, "In storage": 0}));
        assert_eq!(doc.view["Other sides"], json!({"USSR": {"Credits": -100, "In storage": 0}}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Your side/Credits", json!(123_456)).unwrap();
        doc.set("/Other sides/USSR/Credits", json!(1)).unwrap();
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&back.view["Your side"]["Credits"], &back.view["Other sides"]["USSR"]["Credits"]), (&json!(123_456), &json!(1)));
        let mut bad = d.clone();
        bad[5000] ^= 1;
        assert!(parse(&bad).is_none());
    }

    fn yuri_save(l: SideLayout) -> Vec<u8> {
        let mut inner = vec![0u8; 4 * YURI_BLOCK];
        for (i, (name, you, credits)) in [("Americans", 1, 10_000), ("Alliance", 0, 0)].into_iter().enumerate() {
            let at = 1000 + i * 91_000;
            inner[at..at + 16].copy_from_slice(&YURI_SIDE);
            put(&mut inner, at + 16 + l.number, i as i32);
            inner[at + 16 + l.yours] = you;
            put(&mut inner, at + 16 + l.credits, credits);
            if let SideName::Kind(address, _) = l.name {
                put(&mut inner, at + 16 + address, 0x451_0000 + i as i32);
                inner[100 + 300 * i..116 + 300 * i].copy_from_slice(&SUN_TYPE);
                put(&mut inner, 116 + 300 * i, 0x451_0000 + i as i32);
            }
            let name_at = side_name(&inner, at + 16, l.name).unwrap();
            inner[name_at..][..name.len()].copy_from_slice(name.as_bytes());
        }
        let mut stream = vec![];
        for part in inner.chunks(YURI_BLOCK) {
            let bytes = lzokay_native::compress(part).unwrap();
            stream.extend((bytes.len() as u32).to_le_bytes());
            stream.extend((YURI_BLOCK as u32).to_le_bytes());
            stream.extend(bytes);
        }
        let size = stream.len();
        stream.resize(size.div_ceil(512) * 512, 0);
        let sectors = stream.len() / 512;
        let mut d = vec![0xFF; 512 * 3];
        d[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
        d[30..32].copy_from_slice(&9u16.to_le_bytes());
        put(&mut d, 48, 1);
        put(&mut d, 56, 0);
        put(&mut d, 76, 0);
        // Sector 0 holds the chains, sector 1 the names, the stream comes after.
        put(&mut d, 512, -3);
        put(&mut d, 516, -2);
        for i in 0..sectors {
            put(&mut d, 512 + 8 + 4 * i, if i + 1 == sectors { -2 } else { i as i32 + 3 });
        }
        d[1024..1536].fill(0);
        for (i, c) in "CONTENTS".encode_utf16().enumerate() {
            d[1024 + 2 * i..1026 + 2 * i].copy_from_slice(&c.to_le_bytes());
        }
        d[1024 + 64] = 18;
        d[1024 + 66] = 2;
        put(&mut d, 1024 + 116, 2);
        put(&mut d, 1024 + 120, size as i32);
        d.extend(&stream[..size]);
        d
    }

    #[test]
    fn red_alert_2_yuris_revenge_and_tiberian_sun() {
        for layout in SIDE_LAYOUTS {
            let d = yuri_save(layout);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, layout.kind);
            assert_eq!(doc.view, json!({"Your side": {"Name": "Americans", "Credits": 10_000}, "Other sides": {}}));
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Your side/Credits", json!(77_777)).unwrap();
            let new = doc.to_bytes().unwrap();
            assert_eq!(new.len(), d.len().next_multiple_of(512));
            assert_eq!(parse(&new).unwrap().view["Your side"]["Credits"], json!(77_777));
            for n in 0..d.len().min(3000) {
                let _ = parse(&d[..n]);
            }
            // A chain that goes round in a circle.
            let mut bad = d.clone();
            put(&mut bad, 512 + 8, 2);
            assert!(parse(&bad).is_none());
        }
    }

    fn generals_save() -> Vec<u8> {
        let mut p = vec![1, 3, 0, 0, 0];
        for (money, points) in [(0u32, 1u32), (500, 3), (10_000, 1)] {
            p.extend([8, 1]);
            p.extend(money.to_le_bytes());
            p.extend([0, 0, 0, 1, 0, 0, 1, 0, 0, 9, 9, 9]);
            p.extend(b"\x01\x02\x00\x0dSCIENCE_Rank1\x0fSCIENCE_AMERICA");
            p.extend([1u32, 0, points, 800, 0].iter().flat_map(|n| n.to_le_bytes()));
        }
        let mut d = b"\x0fCHUNK_GameState\x02\0\0\0ab\x0dCHUNK_Players".to_vec();
        d.extend((p.len() as u32).to_le_bytes());
        d.extend(p);
        d
    }

    #[test]
    fn zero_hour() {
        let d = generals_save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Players"]["Player 2"], json!({"Money": 500, "Rank": 1, "General's points": 3}));
        doc.set("/Players/Player 2/Money", json!(50_000)).unwrap();
        assert!(doc.view["Players"].get("Player 1").is_none());
        assert!(crate::game_ui::detect(&doc.kind_name, &doc.view).is_some());
        doc.set("/Players/Player 3/General's points", json!(9)).unwrap();
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&back.view["Players"]["Player 2"]["Money"], &back.view["Players"]["Player 3"]["General's points"]), (&json!(50_000), &json!(9)));
        for n in 0..d.len() {
            assert!(parse(&d[..n]).is_none());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("dawn_save", &dawn_save(), 30);
        crate::edit_fuzz::edits_hold("alert_save", &alert_save(), 30);
        crate::edit_fuzz::edits_hold("generals_save", &generals_save(), 30);
    }
}
