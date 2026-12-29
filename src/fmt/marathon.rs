//! Marathon, Marathon 2 and Marathon Infinity saves of Aleph One (`<number>.sgaA`): a big-endian
//! WAD (a head of 128 bytes, entries of chunks with a name, the place of the next one and a
//! length), the player in the chunk `plyr`. Layout from the Aleph One source.

use super::bytes::{be32, size_be_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Marathon save (Aleph One)";

const HEAD: usize = 128;
const PLAYER: usize = 930;
const HEALTH: usize = 0x40;
const OXYGEN: usize = 0x42;
/// How many of each item the player holds, an i16 each; -1 for none.
const ITEMS: usize = 0x5E;

/// Items by number and the most of each that a player holds on the normal levels.
const ITEM: [(usize, &str, &str, i64); 16] = [
    (1, "Weapons", ".44 Magnum Mega Class", 2),
    (3, "Weapons", "Zeus-Class Fusion Pistol", 1),
    (5, "Weapons", "MA-75B Assault Rifle", 1),
    (8, "Weapons", "SPNKR-XP SSM Launcher", 1),
    (13, "Weapons", "Alien weapon", 1),
    (15, "Weapons", "TOZT-7 Napalm Unit", 1),
    (22, "Weapons", "WSTE-M5 Combat Shotgun", 2),
    (34, "Weapons", "KKV-7 SMG", 1),
    (2, "Ammunition", ".44 clips", 50),
    (4, "Ammunition", "Fusion batteries", 25),
    (6, "Ammunition", "Assault rifle clips", 15),
    (7, "Ammunition", "Grenade magazines", 8),
    (9, "Ammunition", "Missile packs", 4),
    (16, "Ammunition", "Napalm canisters", 3),
    (23, "Ammunition", "Shotgun shell boxes", 80),
    (35, "Ammunition", "SMG clips", 8),
];

/// Where the player's record starts.
fn player(d: &[u8]) -> Option<usize> {
    if d.len() < HEAD + 16 || d.len() > 64 << 20 || d[..4] != [0, 4, 0, 2] || be32(d, 0x44) != 0 {
        return None;
    }
    let end = size_be_at(d, 0x48).filter(|e| *e <= d.len())?;
    let mut at = HEAD;
    // The chunks of the first level, up to the one with no next.
    for _ in 0..200 {
        let head = d.get(at..)?.get(..16).filter(|_| at < end)?;
        let (next, len) = (size_be_at(head, 4)?, size_be_at(head, 8)?);
        if head[..4] == *b"plyr" {
            return (len == PLAYER && at + 16 + len <= end).then_some(at + 16);
        }
        if next == 0 {
            return None;
        }
        // The next chunk is told from the start of the level.
        let to = HEAD.checked_add(next)?;
        if to <= at {
            return None;
        }
        at = to;
    }
    None
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let p = player(d)?;
    let mut b = Builder::new(d);
    b.big_endian = true;
    // One bar is 150, and there are three.
    b.ranged(&["Health"], p + HEALTH, Kind::I16, 1, 450)?;
    b.ranged(&["Oxygen"], p + OXYGEN, Kind::I16, 0, 10_800)?;
    for (i, group, name, most) in ITEM {
        b.ranged(&[group, name], p + ITEMS + i * 2, Kind::I16, -1, most)?;
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut p = vec![0u8; PLAYER];
        p[ITEMS..ITEMS + 80].fill(0xFF);
        p[HEALTH..HEALTH + 4].copy_from_slice(&[0, 150, 0x2A, 0x30]);
        p[ITEMS + 2..ITEMS + 6].copy_from_slice(&[0, 1, 0, 4]);
        let mut d = vec![0u8; HEAD];
        d[..4].copy_from_slice(&[0, 4, 0, 2]);
        let first = [&b"EPNT"[..], &24u32.to_be_bytes(), &8u32.to_be_bytes(), &[0; 4], &[7; 8]].concat();
        d.extend(first);
        d.extend([&b"plyr"[..], &0u32.to_be_bytes(), &(PLAYER as u32).to_be_bytes(), &[0; 4]].concat());
        d.extend(p);
        let end = d.len() as u32;
        d[0x48..0x4C].copy_from_slice(&end.to_be_bytes());
        d.extend([0; 16]);
        d
    }

    #[test]
    fn changes_health_and_ammunition() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Health"], &doc.view["Oxygen"], &doc.view["Ammunition"][".44 clips"]), (&json!(150), &json!(10_800), &json!(4)));
        doc.set("/Health", json!(450)).unwrap();
        doc.set("/Ammunition/.44 clips", json!(50)).unwrap();
        let out = doc.to_bytes().unwrap();
        let p = HEAD + 24 + 16;
        assert_eq!((&out[p + HEALTH..p + HEALTH + 2], out[p + ITEMS + 5]), (&[1, 0xC2][..], 50));
    }

    #[test]
    fn leaves_other_files_alone() {
        let mut d = save();
        d[1] = 5;
        assert!(parse(&d).is_none());
        assert!(parse(&save()[..400]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
