//! Devastation `<level> <n>.dsc`: the running map as an Unreal package (see `unreal_package`),
//! packed in pieces of 32 KB, each after its packed and its unpacked size. The player keeps the
//! rounds of every kind in `AmmoCount`, and in `SavedAmmo` what can be carried of each. A kind the
//! player has none of is not in the file.

use super::bytes::{i32_at, size_at};
use super::fields::{Builder, Checksum, Kind};
use super::unreal_package::{int, Pkg, Prop, MAGIC};
use super::zlib::zlib;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::io::Read;

const KIND: &str = "Devastation save";
const PIECE: usize = 0x8000;
/// Unpacked saves are 4 to 10 megabytes.
const LARGEST: usize = 128 << 20;

/// The kinds of ammunition in the game's order.
const AMMO: [&str; 17] = [
    "9mm",
    ".45",
    tx("Shotgun shells"),
    "M16",
    "Viper",
    "M60",
    tx("Laser cartridges"),
    tx("Frag grenades"),
    tx("Flash grenades"),
    tx("Smoke grenades"),
    tx("Gas grenades"),
    "Bolta",
    tx("Nails"),
    tx(".300 rifle rounds"),
    tx("Rat drones"),
    tx("Bottles"),
    tx("Knives"),
];

/// Where the packed bytes of the piece at `at` end, and how long it is unpacked.
fn piece(d: &[u8], at: usize) -> Option<(usize, usize)> {
    let end = at.checked_add(8)?.checked_add(size_at(d, at)?)?;
    let size = size_at(d, at + 4)?;
    (end <= d.len() && (1..=PIECE).contains(&size)).then_some((end, size))
}

fn unpack_piece(d: &[u8], at: usize, out: &mut Vec<u8>) -> Option<usize> {
    let ((end, size), before) = (piece(d, at)?, out.len());
    flate2::read::ZlibDecoder::new(&d[at + 8..end]).take(size as u64 + 1).read_to_end(out).ok()?;
    (out.len() == before + size).then_some(end)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let (mut out, mut at) = (vec![], 0);
    while at < d.len() {
        at = unpack_piece(d, at, &mut out).filter(|_| out.len() < LARGEST)?;
    }
    Some(out)
}

/// Packs the pieces with a change again and keeps the others as they are.
fn put(file: &[u8], inner: &[u8]) -> Vec<u8> {
    let (mut out, mut at, mut from) = (Vec::with_capacity(file.len()), 0, 0);
    while let Some((end, size)) = piece(file, at) {
        let (new, mut old) = (&inner[from..from + size], vec![]);
        unpack_piece(file, at, &mut old);
        if new == old {
            out.extend(&file[at..end]);
        } else {
            let z = zlib(new, 6);
            out.extend((z.len() as u32).to_le_bytes());
            out.extend((size as u32).to_le_bytes());
            out.extend(z);
        }
        (at, from) = (end, from + size);
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    let mut first = vec![];
    size_at(d, 4) == Some(PIECE) && d.get(8) == Some(&0x78) && unpack_piece(d, 0, &mut first).is_some() && first.starts_with(&MAGIC.to_le_bytes())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let refused = "This is not a Devastation save, or a part of it is damaged.";
    let u = if looks(d) { unpack(d).ok_or(refused)? } else { return Err(refused.into()) };
    let pkg = Pkg::open(&u).ok_or(refused)?;
    let missing = "The player is missing from this save.";
    let player = pkg.exports.iter().position(|e| e.size > 0 && pkg.class(e) == "DGamePlayer").and_then(|i| pkg.props(i)).ok_or(missing)?;
    let at = |name: &str, i: usize| player.iter().find(|p| p.index as usize == i && p.name == name);
    let number = |p: &Prop| i32_at(&u, p.at).unwrap_or(0);
    let mut b = Builder::new(&u);
    for (i, label) in AMMO.into_iter().enumerate() {
        let Some(now) = int(at("AmmoCount", i)) else { continue };
        let kind = at("SavedAmmo", i).filter(|p| p.ty == 10).and_then(|p| pkg.list(p.at, p.at + p.size));
        let most = kind.as_ref().and_then(|(k, _)| int(k.iter().find(|p| p.name == "MaxAmmoCount"))).map(number);
        let Some(most) = most.filter(|m| (1..10_000).contains(m)) else { continue };
        b.ranged(&["Ammo", label], now.at, Kind::I32, 0, i64::from(most.max(number(now))));
        // The count from when the level was entered, while it is the same.
        if let Some(copy) = int(at("SavedAmmoCount", i)).filter(|c| number(c) == number(now)) {
            b.mirror(&["Ammo", label], copy.at);
        }
    }
    if b.is_empty() {
        return Err(missing.into());
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NAMES: [&str; 7] = ["None", "DGamePlayer", "AmmoCount", "SavedAmmo", "SavedAmmoCount", "MaxAmmoCount", "SAmmo"];

    /// An Unreal package with the player alone: 200 rounds of the first kind at most, 30 held.
    fn plain() -> Vec<u8> {
        let mut own = vec![];
        for (name, count) in [(2u8, 30i32), (4, 30)] {
            own.extend([name, 0x22]);
            own.extend(count.to_le_bytes());
        }
        // The second kind, with another count from the start of the level.
        for (name, count) in [(2u8, 5i32), (4, 9)] {
            own.extend([name, 0xA2, 1]);
            own.extend(count.to_le_bytes());
        }
        for (i, most) in [(0u8, 200i32), (1, 50)] {
            let mut kind = vec![5, 0x22];
            kind.extend(most.to_le_bytes());
            kind.push(0);
            own.extend([3, if i == 0 { 0x5A } else { 0xDA }, 6, kind.len() as u8]);
            own.extend(&[i][..usize::from(i > 0)]);
            own.extend(kind);
        }
        own.push(0);
        let mut d = vec![0; 64];
        let names = d.len();
        for n in NAMES {
            d.push(n.len() as u8 + 1);
            d.extend(n.as_bytes());
            d.extend([0; 5]);
        }
        let imports = d.len();
        d.extend([0, 0, 0, 0, 0, 0, 1]);
        let object = d.len();
        d.extend(&own);
        let exports = d.len();
        // Class (the first import), parent, package, name, flags, size and place.
        d.extend([0x81, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0]);
        for v in [own.len(), object] {
            d.extend([(v & 0x3F) as u8 | 0x40, (v >> 6) as u8]);
        }
        d.resize(PIECE + 500, 0);
        let head = [MAGIC, 120 | 8 << 16, 0, NAMES.len() as u32, names as u32, 1, exports as u32, 1, imports as u32];
        head.iter().enumerate().for_each(|(i, v)| crate::fmt::bytes::put32(&mut d, i * 4, *v));
        d
    }

    fn sample() -> Vec<u8> {
        plain().chunks(PIECE).flat_map(|c| {
            let z = zlib(c, 9);
            [&(z.len() as u32).to_le_bytes()[..], &(c.len() as u32).to_le_bytes(), &z].concat()
        }).collect()
    }

    #[test]
    fn ammunition_changes_with_its_copy() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (KIND, raw.clone()));
        assert_eq!(doc.view, json!({"Ammo": {"9mm": 30, ".45": 5}}));
        doc.set("/Ammo/9mm", json!(200)).unwrap();
        doc.set("/Ammo/.45", json!(50)).unwrap();
        assert!(doc.set("/Ammo/9mm", json!(201)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let (old, new) = (unpack(&raw).unwrap(), unpack(&out).unwrap());
        // Both counts of the first kind and one of the second.
        assert_eq!(old.iter().zip(&new).filter(|(a, b)| a != b).count(), 3);
        // The piece without a change is the same.
        let last = raw.len() - piece(&raw, 0).unwrap().0;
        assert_eq!(raw[raw.len() - last..], out[out.len() - last..]);
    }

    #[test]
    fn a_damaged_piece_is_refused() {
        let mut d = sample();
        d.truncate(d.len() - 3);
        assert!(parse(&d).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
