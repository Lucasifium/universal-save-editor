//! Thief (2014) checkpoints (`Thief<slot>C.sav` and the like). The file is a row of pages, each on
//! a multiple of eight: a header of 40 bytes and a zlib stream of up to 65,504 bytes. The header
//! holds its own check value, four stray bytes, a 6, the check value of the unpacked bytes, the
//! next page of the same part (-1 for the last), the size of the page in memory, the size used, the
//! check value of the packed bytes and their number. All three are the CRC-32 of `SEED`.
//!
//! The first page lists the levels; the part after it has the state shared by them, with
//! Garrett's belongings: named items with how many there are, followed by the most he can carry
//! of each arrow and potion.

use std::io::{Read, Write};
use std::ops::Range;

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Thief (2014) save";
const HEADER: usize = 40;
const VERSION: u32 = 6;
/// What the check values start from.
const SEED: u32 = 0x2152_4110;
/// The bytes a page can hold; its size in memory counts 32 more.
const PAGE: usize = 65_504;
const IN_MEMORY: usize = 32;
const LAST: u32 = u32::MAX;
const CAPS: &[u8] = b"Prog_GP_InventoryItemDatabase.";
const MOST_GOLD: i64 = 999_999;
const MOST_FOCUS: i64 = 99;

const NAMES: &[(&str, &str)] = &[
    ("BroadHeadArrow", tx("Broadhead arrows")),
    ("SawtoothArrow", tx("Sawtooth arrows")),
    ("ShatterArrow", tx("Blunt arrows")),
    ("DryIceArrow", tx("Water arrows")),
    ("PhosphorusArrow", tx("Fire arrows")),
    ("ExplosiveArrow", tx("Blast arrows")),
    ("RopeArrow", tx("Rope arrows")),
    ("ChokeArrow", tx("Choke arrows")),
    ("MagnesiumFlare", tx("Flash bombs")),
    ("Health", tx("Food")),
    ("Focus", tx("Poppies")),
];

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn crc(d: &[u8]) -> u32 {
    static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| std::array::from_fn(|i| (0..8).fold((i as u32) << 24, |c, _| if c >> 31 == 1 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 })));
    !d.iter().fold(SEED, |c, &b| (c << 8) ^ t[((c >> 24) as u8 ^ b) as usize])
}

/// A page's header at `at`, once it matches its check value.
fn header(d: &[u8], at: usize) -> Option<&[u8]> {
    let h = d.get(at..at.checked_add(HEADER)?)?;
    (u32_at(h, 8)? == VERSION && u32_at(h, 0)? == crc(&h[8..])).then_some(h)
}

/// Real saves unpack to about 3 MB.
const MAX_PLAIN: usize = 64 << 20;

struct Page {
    /// The packed bytes in the file.
    packed: Range<usize>,
    /// Where the next page starts.
    end: usize,
    last: bool,
    plain: Vec<u8>,
}

fn page(d: &[u8], at: usize) -> Option<Page> {
    let h = header(d, at)?;
    let (used, size) = (u32_at(h, 24)? as usize, u32_at(h, 32)? as usize);
    let packed = at + HEADER..(at + HEADER).checked_add(size)?;
    let bytes = d.get(packed.clone())?;
    if u32_at(h, 36)? != 0 || crc(bytes) != u32_at(h, 28)? || used > PAGE + IN_MEMORY {
        return None;
    }
    let mut plain = Vec::new();
    flate2::read::ZlibDecoder::new(bytes).take(PAGE as u64 + 1).read_to_end(&mut plain).ok()?;
    if plain.len() + IN_MEMORY != used || crc(&plain) != u32_at(h, 12)? {
        return None;
    }
    Some(Page { end: packed.end.next_multiple_of(8), last: u32_at(h, 16)? == LAST, packed, plain })
}

/// The pages of the part after the first page.
fn shared(d: &[u8]) -> Option<Vec<Page>> {
    let mut at = page(d, 0)?.end;
    let (mut pages, mut total) = (Vec::new(), 0);
    loop {
        let p = page(d, at)?;
        total += p.plain.len();
        if total > MAX_PLAIN {
            return None;
        }
        let last = p.last;
        at = p.end;
        pages.push(p);
        if last {
            return Some(pages);
        }
    }
}

/// `outer` with the shared part replaced by `inner`; pages that stay the same keep their bytes.
fn pack(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(pages) = shared(outer) else { return outer.to_vec() };
    let mut out = Vec::with_capacity(outer.len());
    let (mut copied, mut from) = (0, 0);
    for p in pages {
        let to = from + p.plain.len();
        let Some(plain) = inner.get(from..to) else { return outer.to_vec() };
        from = to;
        if plain == p.plain {
            continue;
        }
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
        let Ok(packed) = z.write_all(plain).and_then(|()| z.finish()) else { return outer.to_vec() };
        let start = p.packed.start - HEADER;
        out.extend_from_slice(&outer[copied..start]);
        let mut h = outer[start..p.packed.start].to_vec();
        h[12..16].copy_from_slice(&crc(plain).to_le_bytes());
        h[28..32].copy_from_slice(&crc(&packed).to_le_bytes());
        h[32..36].copy_from_slice(&(packed.len() as u32).to_le_bytes());
        let own = crc(&h[8..]);
        h[..4].copy_from_slice(&own.to_le_bytes());
        out.extend(h);
        out.extend(packed);
        // The last page of the file isn't filled up.
        if p.end <= outer.len() {
            out.resize(out.len().next_multiple_of(8), 0);
        }
        copied = p.end.min(outer.len());
    }
    out.extend_from_slice(&outer[copied..]);
    out
}

struct Item<'a> {
    name: &'a str,
    count: usize,
}

/// An item at `at` and where it ends: a mark, its name, how many there are, and where each was
/// picked up, for some.
fn item(d: &[u8], at: usize) -> Option<(Item<'_>, usize)> {
    let len = u32_at(d, at + 4)? as usize;
    let name = d.get(at + 8..at + 8 + len.min(100))?;
    if len < 3 || len > 99 || !name.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_') {
        return None;
    }
    let count = at + 8 + len;
    let mut end = count + 4;
    while u32_at(d, end)? >> 16 == 0xEFF0 {
        end += 12;
    }
    Some((Item { name: std::str::from_utf8(name).ok()?, count }, end))
}

/// The most of each thing that can be carried, and where that list starts.
fn caps(d: &[u8]) -> Option<(usize, Vec<(&str, u32)>)> {
    let start = memchr::memmem::find(d, CAPS)?.checked_sub(8)?;
    let mut at = start + 4;
    let mut list = Vec::new();
    for _ in 0..u32_at(d, start)?.min(64) {
        let end = (at + 4).checked_add(u32_at(d, at)? as usize)?;
        let (0, path) = d.get(at + 4..end)?.split_last()? else { return None };
        let name = std::str::from_utf8(path.strip_prefix(CAPS)?).ok()?.rsplit('.').next()?;
        list.push((name, u32_at(d, end)?));
        at = end + 4;
    }
    Some((start, list))
}

/// The items listed right before `end`.
fn items(d: &[u8], end: usize) -> Vec<Item<'_>> {
    // From the back: every place an unbroken run of items up to `end` can start from.
    let mut next = std::collections::HashMap::from([(end, end)]);
    let mut first = end;
    for at in (end.saturating_sub(200_000)..end).rev() {
        // No item is longer than a hundred letters and a few places.
        if first - at > 4096 {
            break;
        }
        if let Some((_, to)) = item(d, at).filter(|(_, to)| next.contains_key(to)) {
            next.insert(at, to);
            first = at;
        }
    }
    let mut list = Vec::new();
    while first < end {
        let Some((it, to)) = item(d, first) else { break };
        list.push(it);
        first = to;
    }
    list
}

pub fn looks(d: &[u8]) -> bool {
    header(d, 0).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner: Vec<u8> = shared(d).ok_or("Not a complete Thief save.")?.into_iter().flat_map(|p| p.plain).collect();
    let (end, caps) = caps(&inner).ok_or("This file has no items: open a checkpoint of the slot instead.")?;
    let mut b = Builder::new(&inner);
    for it in items(&inner, end) {
        match it.name {
            "Core_Gold" => drop(b.ranged(&["Garrett", "Gold"], it.count, Kind::U32, 0, MOST_GOLD)),
            "Core_FocusPoint" => drop(b.ranged(&["Garrett", "Focus points"], it.count, Kind::U32, 0, MOST_FOCUS)),
            name => {
                let Some(cap) = caps.iter().find(|c| c.0 == name).map(|c| c.1).filter(|c| (1..=99).contains(c)) else { continue };
                let short = name.strip_prefix("Consumables_").unwrap_or(name);
                if let Some((_, shown)) = NAMES.iter().find(|n| n.0 == short) {
                    // A larger quiver holds more than the list says.
                    let most = cap.max(u32_at(&inner, it.count).filter(|n| *n < 100).unwrap_or(0));
                    b.ranged(&["Supplies", shown], it.count, Kind::U32, 0, most.into());
                }
            }
        }
    }
    if b.is_empty() {
        return Err("This file has no items: open a checkpoint of the slot instead.".into());
    }
    b.inside(d, pack);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put_page(out: &mut Vec<u8>, plain: &[u8], next: u32) {
        out.resize(out.len().next_multiple_of(8), 0);
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
        z.write_all(plain).unwrap();
        let packed = z.finish().unwrap();
        let mut h = vec![0; 8];
        for v in [VERSION, crc(plain), next, 0x10000, (plain.len() + IN_MEMORY) as u32, crc(&packed), packed.len() as u32, 0] {
            h.extend(v.to_le_bytes());
        }
        let own = crc(&h[8..]);
        h[..4].copy_from_slice(&own.to_le_bytes());
        h[4] = 0xAB;
        out.extend(h);
        out.extend(packed);
    }

    fn put_item(d: &mut Vec<u8>, name: &str, n: u32, places: usize) {
        d.extend(1u32.to_le_bytes());
        d.extend((name.len() as u32).to_le_bytes());
        d.extend(name.as_bytes());
        d.extend(n.to_le_bytes());
        for i in 0..places {
            d.extend([0x2a, 0, 0xf0, 0xef, i as u8, 7, 9, 0, 2, 0, 0, 0]);
        }
    }

    /// The gold's number starts two bytes before the end of a page.
    fn sample() -> Vec<u8> {
        let mut d = vec![0x5A; PAGE - 2 - 17 - 30 - 4];
        d.extend(9u32.to_le_bytes());
        put_item(&mut d, "Upgrades_Blackjack", 1, 0);
        put_item(&mut d, "Core_Gold", 5238, 0);
        assert_eq!(d.len(), PAGE + 2);
        put_item(&mut d, "CommonLoots_Hairbrush_Avg", 7, 2);
        put_item(&mut d, "Consumables_DryIceArrow", 3, 0);
        put_item(&mut d, "Consumables_Focus", 4, 0);
        put_item(&mut d, "Core_FocusPoint", 6, 0);
        d.extend(2u32.to_le_bytes());
        for (name, cap) in [("Consumables_DryIceArrow", 10u32), ("Consumables_Focus", 5)] {
            let path = format!("Prog_GP_InventoryItemDatabase.Consumables.{name}\0");
            d.extend((path.len() as u32).to_le_bytes());
            d.extend(path.as_bytes());
            d.extend(cap.to_le_bytes());
        }
        d.extend([0; 200]);
        let mut out = Vec::new();
        put_page(&mut out, b"081_A_Persistent", 4);
        put_page(&mut out, &d[..PAGE], 1);
        put_page(&mut out, &d[PAGE..], LAST);
        put_page(&mut out, b"the level itself", LAST);
        out
    }

    #[test]
    fn counts_change_across_pages() {
        let raw = sample();
        let mut doc = crate::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert_eq!(doc.view["Garrett"], json!({"Gold": 5238, "Focus points": 6}));
        assert_eq!(doc.view["Supplies"], json!({"Water arrows": 3, "Poppies": 4}));
        doc.set("/Garrett/Gold", json!(70_000)).unwrap();
        doc.set("/Supplies/Water arrows", json!(10)).unwrap();
        assert!(doc.set("/Supplies/Water arrows", json!(11)).is_err());
        let out = doc.to_bytes().unwrap();
        let again = crate::fmt::parse_binary(&out).unwrap();
        assert_eq!(again.view["Garrett"]["Gold"], json!(70_000));
        assert_eq!(again.view["Supplies"], json!({"Water arrows": 10, "Poppies": 4}));
        // The other parts keep their bytes, stray ones included.
        let level = |d: &[u8]| shared(d).unwrap().last().unwrap().end;
        assert_eq!(out[level(&out)..], raw[level(&raw)..]);
        assert_eq!(out[..page(&raw, 0).unwrap().end], raw[..page(&raw, 0).unwrap().end]);
    }

    #[test]
    fn a_changed_byte_is_noticed() {
        let raw = sample();
        for at in [0, 9, 20, HEADER + 3, page(&raw, 0).unwrap().end + HEADER + 9] {
            let mut d = raw.clone();
            d[at] ^= 1;
            assert!(parse(&d).is_err(), "{at}");
        }
        assert!((0..raw.len()).step_by(37).all(|n| n > raw.len() - 60 || parse(&raw[..n]).is_err()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Thief0C.sav", &sample(), 20);
    }
}
