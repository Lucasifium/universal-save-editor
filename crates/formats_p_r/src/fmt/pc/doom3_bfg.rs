//! Doom 3: BFG Edition `gamedata.save` (Doom 3, Resurrection of Evil and The Lost Mission). A
//! sum of the file, the game's name, the map and its settings, then one raw deflate stream cut
//! into blocks of 128 KiB that each end in a sum of their own. Inside, numbers are big-endian.
//!
//! The layout, the sums and the order of the inventory are as in the game's published source
//! (id Software, GPL-3.0). The inventory's place differs in every save, so it is looked for by
//! what has to be true of it.

use super::super::bytes::{be32, le32, u32_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::super::idtech4::DOOM3_AMMO;
use super::super::zlib::{deflate, inflate_up_to};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use md5::{Digest, Md5};

const KIND: &str = "Doom 3: BFG Edition save";
const NAME: &[u8] = b"\x13\0\0\0DOOM 3: BFG Edition";
const BLOCK: usize = 0x2_0000;
const LIMIT: usize = 64 << 20;
const MOST_ARMOR: i64 = 125;
/// Ammunition starts this far into the inventory; 16 kinds of it, then what is loaded in each
/// of 32 weapons.
const AMMO: usize = 40;
const LOADED: usize = AMMO + 64;
const INVENTORY: usize = LOADED + 128;

const WEAPONS: [(u32, &str); 9] = [
    (2, tx("Pistol")),
    (3, tx("Shotgun")),
    (4, tx("Double-barreled shotgun")),
    (5, tx("Machine gun")),
    (6, tx("Chaingun")),
    (7, tx("Grenades")),
    (8, tx("Plasma gun")),
    (9, tx("Rocket launcher")),
    (10, tx("BFG 9000")),
];

/// The four words of the MD5, folded into one.
fn sum(d: &[u8]) -> u32 {
    Md5::digest(d).chunks_exact(4).fold(0, |a, w| a ^ le32(w, 0))
}

/// The map's name and where the packed data starts.
fn head(d: &[u8]) -> Option<(String, usize)> {
    let at = 4 + NAME.len();
    if d.get(4..at)? != NAME {
        return None;
    }
    let text = at + 4;
    let end = text.checked_add(u32_at(d, at)? as usize).filter(|e| e - text < 256)?;
    let map = std::str::from_utf8(d.get(text..end)?).ok()?;
    // Whether the console was used, then settings: a name and a value each.
    let texts = 2 * u32_at(d, end + 1).filter(|n| *n < 256)? as usize;
    let mut from = end + 5;
    for _ in 0..texts {
        from += memchr::memchr(0, d.get(from..)?.get(..1024.min(d.len() - from))?)? + 1;
    }
    Some((map.trim_start_matches("game/").to_string(), from))
}

fn unpack(d: &[u8]) -> Option<(String, Vec<u8>)> {
    let (map, from) = head(d)?;
    if be32(d, 0) != sum(&d[4..]) {
        return None;
    }
    let mut stream = Vec::with_capacity(d.len());
    for block in d[from..].chunks(BLOCK) {
        let (data, end) = block.split_at_checked(block.len().checked_sub(4)?)?;
        if le32(end, 0) != sum(data) {
            return None;
        }
        stream.extend(data);
    }
    Some((map, inflate_up_to(&stream, LIMIT)?))
}

fn pack(file: &[u8], plain: &[u8]) -> Vec<u8> {
    let Some((_, from)) = head(file) else { return file.to_vec() };
    let mut out = file[..from].to_vec();
    // The game packs at the fastest level.
    for data in deflate(plain, 1).chunks(BLOCK - 4) {
        out.extend(data);
        out.extend(sum(data).to_le_bytes());
    }
    let all = sum(&out[4..]).to_be_bytes();
    out[..4].copy_from_slice(&all);
    out
}

/// The one place where an inventory can be, or none if there is no such place or more than one.
fn inventory(d: &[u8]) -> Option<usize> {
    // How much armor there can be, two zeroes, how fast it wears off (2.0) and by how much.
    const MARK: [u8; 20] = [0, 0, 0, 125, 0, 0, 0, 0, 0, 0, 0, 0, 0x40, 0, 0, 0, 0, 0, 0, 1];
    let mut found = memchr::memmem::find_iter(d, &MARK).filter_map(|m| m.checked_sub(16)).filter(|&at| {
        let word = |i: usize| i64::from(be32(d, at + 4 * i) as i32);
        d.len() - at >= INVENTORY
            && word(0) == 100
            && (0..=MOST_ARMOR).contains(&word(3))
            && DOOM3_AMMO.iter().all(|(i, _, most)| (0..=*most).contains(&word(AMMO / 4 + i)))
            && (0..32).all(|i| (-1..1000).contains(&word(LOADED / 4 + i)))
    });
    let at = found.next()?;
    found.next().is_none().then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    unpack(d).is_some_and(|(_, plain)| inventory(&plain).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (map, plain) = unpack(d).ok_or(ODD)?;
    let at = inventory(&plain).ok_or(problem!(Missing, "The player's inventory was not found in this save"))?;
    let mut b = Builder::new(&plain);
    b.big_endian = true;
    b.inside(d, pack);
    b.info(&["Save", "Map"], map);
    b.ranged(&["Player", "Armor"], at + 12, Kind::U32, 0, MOST_ARMOR);
    for (i, name, most) in DOOM3_AMMO {
        b.ranged(&["Ammo", name], at + AMMO + 4 * i, Kind::U32, 0, *most);
    }
    for (bit, name) in WEAPONS {
        b.tick(&["Weapons", name, "Owned"], at + 4, Kind::U32, bit);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Vec<u8> {
        let mut d: Vec<u8> = (0..300_000u32).flat_map(|i| (i.wrapping_mul(0x9E37_79B1) >> 7).to_be_bytes()).collect();
        let mut put = |v: &[i32]| d.extend(v.iter().flat_map(|n| n.to_be_bytes()));
        put(&[100, 262_189, 0, 51, 125, 0, 0, 0x4000_0000, 1, 0]);
        put(&[13, 132, 282, 0, 0, 0, 0, 0, 600, 0, 0, 0, 0, 0, 0, 0]);
        put(&[-1; 32]);
        put(&[0; 20]);
        d
    }

    fn sample(plain: &[u8]) -> Vec<u8> {
        let mut head = vec![0; 4];
        head.extend(NAME);
        head.extend(b"\x0a\0\0\0game/mars1\0\x01\0\0\0si_map\0-1\0");
        pack(&head, plain)
    }

    #[test]
    fn the_inventory_changes_and_the_sums_follow() {
        let was = plain();
        let d = sample(&was);
        assert!(d.len() > 2 * BLOCK, "more than one block");
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!((&t.view["Save"]["Map"], &t.view["Ammo"]["Shells"]), (&"mars1".into(), &132.into()));
        t.set("/Ammo/Shells", 320.into()).unwrap();
        assert!(t.set("/Ammo/Shells", 321.into()).is_err());
        t.set("/Player/Armor", 125.into()).unwrap();
        t.set("/Weapons/BFG 9000/Owned", true.into()).unwrap();
        let after = unpack(&t.to_bytes().unwrap()).unwrap().1;
        let at = was.len() - 80 - INVENTORY;
        let changed: Vec<usize> = (0..after.len()).filter(|&i| after[i] != was[i]).map(|i| i - at).collect();
        assert_eq!(changed, [6, 15, 46, 47]);
    }

    #[test]
    fn damaged_files_are_refused() {
        let mut d = sample(&plain());
        let at = d.len() / 2;
        d[at] ^= 1;
        assert!(!looks(&d));
        assert!(!looks(&d[..40]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(&plain()[1_199_000..]), 30);
    }
}
