//! Half-Life (PlayStation 2): the engine's own save container, packed with zlib behind a header
//! that names the chapter. The state of each map in it (`.HL4`) is packed once more.
//!
//! A map's state holds only what is different from the map as it was made: a 1 or 3, the number
//! of the field's name, a length and the value; a 2 and the name for a value of zero; a 4 for the
//! start of the next group of fields, or for one with a name of its own; a 5 at the end. Names are
//! numbered by the engine's token hash, so most of them are not written out.
//!
//! The order of the ammo and how much of each can be carried are facts from the Half-Life SDK.

use super::bytes::{put32, u16_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use super::half_life::container;
use super::zlib::{unzlib, zlib_small};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Half-Life save (PlayStation 2)";
const CHAPTER: usize = 0x0C;
const SIZE: usize = 0x5C;
const PACKED: usize = 0x60;
/// Far more than a save or a map needs.
const LARGEST: usize = 0x80_0000;
/// The model record every player starts with.
const PLAYER: &[u8] = b"\x01\x6C\x0A\x12\0models/player.dol\0";
const TOKENS: u32 = 4095;
const HEALTH: u16 = 0x7D1;
const ARMOR: u16 = 0x5;
const FLASHLIGHT: u16 = 0xDB1;
const AMMO: u16 = 0x17A;
const CARRIED: [(&str, i64); 12] = [
    ("Buckshot", 125),
    ("9mm", 250),
    ("AR grenades", 10),
    (".357", 36),
    ("Uranium", 100),
    ("Rockets", 5),
    ("Crossbow bolts", 50),
    ("Tripmines", 5),
    ("Satchel charges", 5),
    ("Hand grenades", 10),
    ("Snarks", 15),
    ("Hornets", 8),
];

/// A save, unpacked: the container, where the current map's state is in it, and that state.
struct Save {
    whole: Vec<u8>,
    at: usize,
    len: usize,
    map: Vec<u8>,
}

fn unpack(z: &[u8], size: u32) -> Option<Vec<u8>> {
    unzlib(z, usize::try_from(size).ok().filter(|n| *n <= LARGEST)?)
}

fn open(d: &[u8]) -> Option<Save> {
    if d.get(PACKED..PACKED + 2)? != [0x78, 0xDA] {
        return None;
    }
    let whole = unpack(&d[PACKED..], u32_at(d, SIZE)?)?;
    let c = container(&whole).filter(|c| c.version == 0x71)?;
    let name = format!("/{}.hl4", c.map(&whole)?.to_ascii_lowercase());
    let &(_, at, len) = c.files.iter().find(|f| f.0.to_ascii_lowercase().ends_with(&name))?;
    let map = unpack(whole.get(at + 4..at + len)?, u32_at(&whole, at)?)?;
    (u32_at(&map, 8)? == TOKENS).then_some(Save { whole, at, len, map })
}

fn put_back(outer: &[u8], map: &[u8]) -> Vec<u8> {
    let Some(old) = open(outer) else { return vec![] };
    if old.map == map {
        return outer.to_vec();
    }
    let packed = zlib_small(map);
    let mut whole = old.whole[..old.at - 4].to_vec();
    whole.extend((packed.len() as u32 + 4).to_le_bytes());
    whole.extend((map.len() as u32).to_le_bytes());
    whole.extend(packed);
    whole.extend(&old.whole[old.at + old.len..]);
    let mut out = outer[..PACKED].to_vec();
    put32(&mut out, SIZE, whole.len() as u32);
    out.extend(zlib_small(&whole));
    // A file on a memory card keeps its length; what follows the packed part is not read.
    if out.len() < outer.len() {
        out.resize(outer.len(), 0);
    }
    out
}

/// Where the player's values are: health, armor and flashlight, and the ammo.
fn player(map: &[u8]) -> Option<([Option<usize>; 3], Option<usize>)> {
    let mut at = map.windows(PLAYER.len()).position(|w| w == PLAYER)? + PLAYER.len();
    let (mut own, mut ammo) = ([None; 3], None);
    let mut groups = 0;
    // The player's own fields are in the first of its groups and in the seventh.
    while groups < 7 && ammo.is_none() {
        let name = u16_at(map, at + 1)?;
        match map[at] {
            1 | 3 => {
                let len = usize::from(u16_at(map, at + 3)?);
                let value = at + 5;
                map.get(value..value + len)?;
                match (name, len) {
                    (HEALTH, 4) if groups == 0 => own[0] = Some(value),
                    (ARMOR, 4) if groups == 0 => own[1] = Some(value),
                    (FLASHLIGHT, 4) if groups == 6 => own[2] = Some(value),
                    (AMMO, 128) if groups == 6 => ammo = Some(value),
                    _ => {}
                }
                at = value + len;
            }
            2 => at += 3,
            4 => {
                groups += 1;
                at += if name == u16::MAX { 5 } else { 3 };
            }
            _ => return None,
        }
    }
    Some((own, ammo))
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let Save { map, .. } = open(d)?;
    let (own, ammo) = player(&map)?;
    if ammo.is_none() && own.iter().all(Option::is_none) {
        return None;
    }
    let mut b = Builder::new(&map);
    b.inside(d, put_back);
    let chapter: String = d[CHAPTER..SIZE].iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect();
    if !chapter.is_empty() && chapter.bytes().all(|c| c == b' ' || c.is_ascii_graphic()) {
        b.info(&["Save", "Chapter"], chapter);
    }
    for ((name, kind, low), at) in [("Health", Kind::F32, 1), ("Armor", Kind::F32, 0), ("Flashlight", Kind::I32, 0)].into_iter().zip(own) {
        if let Some(at) = at {
            b.ranged(&["Player", name], at, kind, low, 100);
        }
    }
    for (i, (name, most)) in CARRIED.into_iter().enumerate() {
        if let Some(at) = ammo {
            b.ranged(&["Ammo", name], at + 4 * (i + 1), Kind::I32, 0, most);
        }
    }
    Some(b.finish(KIND, Checksum::None).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn field(o: &mut Vec<u8>, name: u16, v: &[u8]) {
        o.push(1);
        o.extend(name.to_le_bytes());
        o.extend((v.len() as u16).to_le_bytes());
        o.extend(v);
    }

    fn sample() -> Vec<u8> {
        let mut map = vec![0; 8];
        map.extend(TOKENS.to_le_bytes());
        map.extend([0; 30]);
        map.extend(PLAYER);
        field(&mut map, HEALTH, &75f32.to_le_bytes());
        map.extend([2, ARMOR as u8, 0]);
        for i in 0..5 {
            map.extend([4, i, 0]);
        }
        map.extend([4, 0xFF, 0xFF, 0xF3, 5]);
        let ammo: Vec<u8> = (0..32i32).map(|i| if i < 13 { i } else { 0 }).flat_map(i32::to_le_bytes).collect();
        field(&mut map, AMMO, &ammo);
        // The next one's health is not the player's.
        map.extend([4, 9, 0]);
        field(&mut map, HEALTH, &30f32.to_le_bytes());
        map.push(5);
        let names = b"\0mapName\0";
        let mut whole = b"JSAV".to_vec();
        [0x71, 12, 2, names.len() as u32].iter().for_each(|x| whole.extend(x.to_le_bytes()));
        whole.extend(names);
        whole.extend([8, 0, 1, 0]);
        whole.extend(b"c1a1\0\0\0\0");
        for (name, state) in [("c1a0", &map[..20]), ("c1a1", &map[..])] {
            let mut file = format!("/valve/SAVE/{name}.HL4").into_bytes();
            file.resize(260, 0);
            let z = super::super::zlib::zlib(state, 9);
            file.extend((z.len() as u32 + 4).to_le_bytes());
            file.extend((state.len() as u32).to_le_bytes());
            whole.extend(file);
            whole.extend(z);
        }
        let mut d = vec![0; PACKED];
        d[CHAPTER..CHAPTER + 9].copy_from_slice(b"Blast Pit");
        put32(&mut d, SIZE, whole.len() as u32);
        d.extend(super::super::zlib::zlib(&whole, 9));
        d
    }

    #[test]
    fn health_and_ammo_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Player"]["Health"], &doc.view["Save"]["Chapter"]), (&75.0.into(), &"Blast Pit".into()));
        // No armor is not stored.
        assert!(doc.view["Player"].get("Armor").is_none());
        assert_eq!((&doc.view["Ammo"]["Buckshot"], &doc.view["Ammo"]["Hornets"]), (&1.into(), &12.into()));
        doc.set("/Player/Health", 100.0.into()).unwrap();
        doc.set("/Ammo/9mm", 250.into()).unwrap();
        assert!(doc.set("/Ammo/Rockets", 6.into()).is_err());
        let out = doc.to_bytes().unwrap();
        let (old, new) = (open(&d).unwrap(), open(&out).unwrap());
        assert_eq!(old.map.iter().zip(&new.map).filter(|(a, b)| a != b).count(), 2);
        assert_eq!((old.map.len(), &old.whole[..old.at - 4]), (new.map.len(), &new.whole[..new.at - 4]));
        let again = parse(&out).unwrap();
        assert_eq!((&again.view["Player"]["Health"], &again.view["Ammo"]["9mm"]), (&100.0.into(), &250.into()));
        crate::edit_fuzz::edits_hold(KIND, &d, 20);
    }

    #[test]
    fn a_broken_save_is_not_opened() {
        let d = sample();
        for cut in [0, 0x50, PACKED + 1, d.len() - 40] {
            assert!(parse(&d[..cut]).is_none(), "{cut}");
        }
        let mut other = d.clone();
        put32(&mut other, SIZE, u32::MAX);
        assert!(parse(&other).is_none());
    }
}
