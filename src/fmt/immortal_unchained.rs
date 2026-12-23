//! Immortal: Unchained (`save_data_<n>`): a header with a CRC-32 of what follows it, then zlib
//! chunks of 64 KiB. Inside, every value stands in front of its name. Most of it is kept twice, as
//! it was at the last obelisk and as it is now.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use memchr::memmem;
use std::io::{Read, Write};

const MAGIC: [u8; 12] = [0xD4, 0xFD, 0x1C, 0x6B, 0x5F, 0x7B, 0x23, 0xCC, 1, 0, 0, 0];
/// The checksum, the size of the rest, the unpacked size twice and a zero follow.
const CHUNKS: usize = 36;
const CHUNK: usize = 65_536;
const MOST: usize = 32 << 20;

const ATTRIBUTES: [(&str, &str); 8] = [
    ("Strength", "strength"),
    ("Endurance", "endurance"),
    ("Agility", "agility"),
    ("Toughness", "toughness"),
    ("Finesse", "finesse"),
    ("Perception", "perception"),
    ("Insight", "insight"),
    ("Expertise", "expertise"),
];
const THINGS: [(&str, &str); 8] = [
    ("Healing Potion", "healing_potion"),
    ("Cerium Decree", "cerium_decree"),
    ("Basic Component", "basic_component"),
    ("Advanced Component", "advanced_component"),
    ("Rare Component 1", "rare_component_01"),
    ("Rare Component 2", "rare_component_02"),
    ("Rare Component 3", "rare_component_03"),
    ("Rare Component 4", "rare_component_04"),
];

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let size = u32_at(d, 20)?;
    let sound = d.starts_with(&MAGIC) && u32_at(d, 12)? == crate::fmt::borderlands::crc32(&d[16..]) as usize && u32_at(d, 16)? == d.len() - 24 && u32_at(d, 24)? == size && size <= MOST;
    if !sound {
        return None;
    }
    let (mut at, mut out) = (32, vec![]);
    while at < d.len() {
        let packed = d.get(at + 4..(at + 4).checked_add(u32_at(d, at)?)?)?;
        flate2::read::ZlibDecoder::new(packed).take(CHUNK as u64 + 1).read_to_end(&mut out).ok()?;
        if out.len() > size.next_multiple_of(CHUNK) {
            return None;
        }
        at += 4 + packed.len();
    }
    (out.len() == size.next_multiple_of(CHUNK)).then_some(out)
}

fn put(outer: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = outer[..CHUNKS - 4].to_vec();
    for chunk in data.chunks(CHUNK) {
        let mut e = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        // Writing to memory can't fail.
        let _ = e.write_all(chunk);
        let packed = e.finish().unwrap_or_default();
        out.extend((packed.len() as u32).to_le_bytes());
        out.extend(packed);
    }
    let len = (out.len() - 24) as u32;
    out[16..20].copy_from_slice(&len.to_le_bytes());
    let crc = crate::fmt::borderlands::crc32(&out[16..]);
    out[12..16].copy_from_slice(&crc.to_le_bytes());
    out
}

/// Where the numbers called `name` stand, the first in the file first.
fn numbers(d: &[u8], name: &str) -> Vec<usize> {
    let mut key = [3u32.to_le_bytes(), (name.len() as u32).to_le_bytes()].concat();
    key.extend(name.as_bytes());
    // A number starts at a multiple of eight, so there can be four empty bytes after its type.
    let typed = |i: usize| d[..i - 8].ends_with(&[9, 0, 0, 0]) || d[..i - 8].ends_with(&[9, 0, 0, 0, 0, 0, 0, 0]);
    memmem::find_iter(d, &key).filter(|&i| i >= 8 && typed(i)).map(|i| i - 8).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&MAGIC) && unpack(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "not an Immortal: Unchained save";
    let data = unpack(d).ok_or(bad)?;
    // Behind this the last chunk holds leftovers.
    let size = u32_at(d, 20).ok_or(bad)?.min(data.len());
    let mut b = Builder::new(&data);
    let mut any = false;
    let mut put_in = |path: [&str; 2], name: &str, lo: i64, hi: i64| {
        let all = numbers(&data[..size], name);
        // The last one is the game as it is now. The others follow it while they are the same.
        let Some((&last, others)) = all.split_last() else { return };
        let value = |at: usize| f64::from_le_bytes(data[at..at + 8].try_into().unwrap_or_default());
        if value(last).fract() != 0.0 {
            return;
        }
        any = true;
        b.ranged(&path, last, Kind::F64Int, lo, hi);
        for &at in others.iter().filter(|&&at| value(at) == value(last)) {
            b.mirror(&path, at);
        }
    };
    put_in(["Trooper", "Bits"], "bits", 0, 999_999_999);
    for (label, name) in ATTRIBUTES {
        put_in(["Attributes", label], name, 1, 99);
    }
    for (label, name) in THINGS {
        put_in(["Items", label], name, 0, 99);
    }
    if !any {
        return Err(bad.into());
    }
    b.inside(d, put);
    Ok(b.finish("Immortal: Unchained save", Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(name: &str, n: f64) -> Vec<u8> {
        let mut v = [9u32.to_le_bytes().as_slice(), &n.to_le_bytes(), &3u32.to_le_bytes(), &(name.len() as u32).to_le_bytes(), name.as_bytes()].concat();
        v.resize(v.len().next_multiple_of(4), 0);
        v
    }

    #[test]
    fn both_copies_follow_and_the_checksum_is_right() {
        let mut data = [vec![0; 70_000], number("bits", 40.0), number("strength", 12.0), number("bits", 55.0), number("strength", 12.0)].concat();
        let size = data.len() as u32;
        data.resize(2 * CHUNK, 0);
        let mut head = MAGIC.to_vec();
        head.extend([0; 8]);
        for n in [size, size, 0] {
            head.extend(n.to_le_bytes());
        }
        head.extend([0; 4]);
        let d = put(&head, &data);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Trooper/Bits", 1000.into()).unwrap();
        doc.set("/Attributes/Strength", 50.into()).unwrap();
        let now = unpack(&doc.to_bytes().unwrap()).unwrap();
        let read = |name: &str| numbers(&now, name).iter().map(|&at| f64::from_le_bytes(now[at..at + 8].try_into().unwrap())).collect::<Vec<_>>();
        assert_eq!((read("bits"), read("strength")), (vec![40.0, 1000.0], vec![50.0, 50.0]));
        let mut broken = d.clone();
        broken[40] ^= 1;
        assert!(!looks(&broken));
    }
}
