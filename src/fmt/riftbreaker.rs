//! The Riftbreaker saves (`.cs`): the text `CSS0001`, then Zstandard data that holds one
//! `BINSER` document. Its first list is what the player has in stock: for each resource a small
//! record of two fields, the amount and the resource's name. A field is the hash of its name (two
//! bytes) and its type; numbers are big-endian. The hashes are taken from the list itself.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::io::Read;

pub const KIND: &str = "The Riftbreaker save";

const HEAD: &[u8] = b"CSS0001";
const DOCUMENT: &[u8] = b"BINSERv";
const MOST_DATA: u64 = 512 << 20;
/// The most of a building material in public saves.
const MOST: i64 = 8200;
/// Bytes of a record before the name: the number of fields, then a hash and type 9 (a decimal
/// number) with its value, a hash and type 14 (a record) with one field, a hash and type 11 (a
/// text) with its length.
const RECORD: usize = 27;

/// The names the game shows for the building materials.
const MATERIALS: [(&str, &str); 14] = [
    ("carbonium", "Carbonium"),
    ("steel", "Ironium"),
    ("cobalt", "Cobalt"),
    ("palladium", "Palladium"),
    ("titanium", "Titanium"),
    ("uranium", "Uranium"),
    ("uranium_ore", "Uranium Ore"),
    ("biomass_plant", "Plant Biomass"),
    ("biomass_animal", "Animal Biomass"),
    ("rhodonite", "Rhodonite"),
    ("tanzanite", "Tanzanite"),
    ("hazenite", "Hazenite"),
    ("ferdonite", "Ferdonite"),
    ("morphium", "Morphium"),
];

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![];
    zstd::Decoder::new(d.strip_prefix(HEAD)?).ok()?.take(MOST_DATA + 1).read_to_end(&mut out).ok()?;
    (out.len() as u64 <= MOST_DATA && out.starts_with(DOCUMENT)).then_some(out)
}

fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    if unpack(outer).is_some_and(|old| old == inner) {
        return outer.to_vec();
    }
    zstd::encode_all(inner, 3).map(|z| [HEAD, &z].concat()).unwrap_or_default()
}

/// A stock record: where its amount is, the resource's name and where the record ends.
fn record(d: &[u8], at: usize) -> Option<(usize, &str, usize)> {
    let r = d.get(at..at + RECORD)?;
    let ok = r[..2] == [0, 2] && r[4] == 9 && r[11..13] == [14, 0] && r[13] == 1 && r[9..11] == r[14..16] && r[16] == 11 && r[17..24].iter().all(|b| *b == 0);
    let from = at + 25;
    let name = d.get(from..from + usize::from(r[24])).filter(|_| ok)?;
    let name = std::str::from_utf8(name).ok().filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'))?;
    Some((at + 5, name, from + name.len()))
}

/// The first list of at least five records on end.
fn stock(d: &[u8]) -> Vec<(usize, &str)> {
    let mut at = 0;
    while at + RECORD < d.len() {
        let (mut out, mut end) = (vec![], at);
        while let Some((amount, name, next)) = record(d, end) {
            out.push((amount, name));
            end = next;
        }
        if out.len() >= 5 {
            return out;
        }
        at += 1;
    }
    vec![]
}

fn group(id: &str) -> (&'static str, String) {
    if let Some((_, name)) = MATERIALS.iter().find(|m| m.0 == id) {
        return ("Materials", name.to_string());
    }
    let (group, id) = match (id.strip_prefix("specimen_"), id.strip_prefix("ammo_")) {
        (Some(rest), _) => ("Specimens", rest),
        (_, Some(rest)) => ("Ammunition", rest),
        _ => ("Other", id),
    };
    let mut name = id.replace('_', " ");
    if let Some(first) = name.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    (group, name)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = unpack(d).ok_or("Not a Riftbreaker save, or not all of it")?;
    let mut b = Builder::new(&inner);
    b.big_endian = true;
    for (at, id) in stock(&inner) {
        let (group, name) = group(id);
        let now = f32::from_be_bytes(inner[at..at + 4].try_into().unwrap());
        // Specimens count towards research, and nothing says how much ammunition there can be.
        if group == "Materials" && (0.0..=MOST as f32).contains(&now) {
            b.ranged(&[group, &name], at, Kind::F32Int, 0, MOST);
        } else {
            b.info(&[group, &name], now as i64);
        }
    }
    if b.is_empty() {
        return Err("This Riftbreaker save holds no stock".into());
    }
    b.inside(d, put_back);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut inner = [DOCUMENT, b"0012e002\0\x0f\x01Z\x0b\0\0"].concat();
        for (name, n) in [("carbonium", 8200.0f32), ("steel", 750.5), ("ammo_mech_liquid", 1500.0), ("specimen_kermon", 1.0), ("ai", 28.0), ("tanzanite", 220.0)] {
            inner.extend([&[0, 2, 0x91, 0x94, 9][..], &n.to_be_bytes(), &[0xA0, 0x79, 14, 0, 1, 0xA0, 0x79, 11, 0, 0, 0, 0, 0, 0, 0, name.len() as u8], name.as_bytes()].concat());
        }
        inner.extend([0xD4; 40]);
        [HEAD, &zstd::encode_all(&inner[..], 19).unwrap()].concat()
    }

    #[test]
    fn the_stock_opens_and_saves() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Materials"]["Ironium"], 750);
        assert_eq!(doc.view["Ammunition"]["Mech liquid"], 1500);
        assert_eq!(doc.view["Specimens"]["Kermon"], 1);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Materials/Carbonium", 8_000.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &sample(), 30);
    }
}
