//! Pokémon Quest (Switch) `user`: the length and then the save, each AES-128-CBC with the same key
//! and start, filled up with zeros. Unpacked it is a head with an HMAC-SHA256 of the rest, and the
//! rest a tree of objects: how long the object is, its highest field, and where each field starts
//! counted from the object. Keys and field order are from PQSE (GPL-3.0).

use super::bytes::{le16_or_0, le32_or_0};
use super::fields::{Builder, Checksum, Kind};
use super::pokemon12::tables;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use hmac::Mac;

pub const KIND: &str = "Pokémon Quest save";

const KEY: &[u8; 16] = b"C7PxX4jPfPQ2SmzB";
const START: &[u8; 16] = b"nSdhdc3ecDDEM7fA";
const SIGN: &[u8] = b"chikuwa-hanpen";
const SIZE: usize = 0x80000;
const BLOCK: usize = 16;
/// The head, and the place of the HMAC in it.
const HEAD: usize = 0x38;
const HMAC: std::ops::Range<usize> = 0x14..0x34;

const CHARACTERS: usize = 0;
const STONES: usize = 2;
const ITEMS: usize = 5;
const MISC: usize = 8;
const PLAYER: usize = 9;

/// By the number the save has for them, from 1.
const INGREDIENTS: [&str; 10] = ["Tiny Mushroom", "Big Root", "Bluk Berry", "Icy Rock", "Apricorn", "Honey", "Fossil", "Balm Mushroom", "Rainbow Matter", "Mystical Shell"];

fn decrypt(b: &[u8]) -> Option<Vec<u8>> {
    cbc::Decryptor::<aes::Aes128>::new(KEY.into(), START.into()).decrypt_padded_vec_mut::<Pkcs7>(b).ok()
}

fn encrypt(b: &[u8]) -> Vec<u8> {
    cbc::Encryptor::<aes::Aes128>::new(KEY.into(), START.into()).encrypt_padded_vec_mut::<Pkcs7>(b)
}

fn sign(plain: &[u8]) -> Vec<u8> {
    let mut m = hmac::Hmac::<sha2::Sha256>::new_from_slice(SIGN).expect("any key length");
    m.update(&plain[HEAD..]);
    m.finalize().into_bytes().to_vec()
}

fn open(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() != SIZE {
        return None;
    }
    let size = decrypt(&d[..BLOCK]).filter(|n| n.len() == 4)?;
    let end = BLOCK.checked_add(le32_or_0(&size, 0) as usize)?;
    let plain = decrypt(d.get(BLOCK..end)?)?;
    (plain.len() > HEAD && plain[HMAC] == sign(&plain)).then_some(plain)
}

fn put(outer: &[u8], plain: &[u8]) -> Vec<u8> {
    if open(outer).as_deref() == Some(plain) {
        return outer.to_vec();
    }
    let body = encrypt(plain);
    let mut out = encrypt(&(body.len() as u32).to_le_bytes());
    out.extend(body);
    out.resize(SIZE, 0);
    out
}

/// Where a field of the object at `at` starts.
fn field(d: &[u8], at: usize, n: usize) -> Option<usize> {
    let last = le32_or_0(d, at.checked_add(4)?) as usize;
    let from = le32_or_0(d, at + 8 + 4 * n) as usize;
    (n <= last && last < 64 && from > 0).then_some(())?;
    at.checked_add(from).filter(|p| *p < d.len())
}

/// Where the entries of a list start.
fn entries(d: &[u8], at: usize) -> Vec<usize> {
    let count = (le32_or_0(d, at + 4) as usize).min(d.len() / 8);
    (0..count).map(|i| at + le32_or_0(d, at + 8 + 4 * i) as usize).filter(|p| *p < d.len()).collect()
}

/// A text kept as the number of its characters and then those, two bytes each.
fn wide(d: &[u8], at: usize) -> String {
    let count = (le32_or_0(d, at) as usize).min(32);
    (0..count).map(|i| le16_or_0(d, at + 4 + 2 * i)).take_while(|c| *c != 0).map(|c| char::from_u32(c.into()).unwrap_or('?')).collect()
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let plain = open(d).ok_or(problem!(OtherFile, "not a Pokémon Quest save"))?;
    let mut b = Builder::new(&plain);
    b.inside(d, put);
    let root = |n: usize| field(&plain, HEAD, n);
    if let Some(at) = root(PLAYER).and_then(|p| field(&plain, p, 0)) {
        let size = (le32_or_0(&plain, at) as usize).min(64);
        b.info(&["Player", tx("Name")], plain.get(at + 4..at + 4 + size).map(String::from_utf8_lossy).unwrap_or_default());
    }
    if let Some(misc) = root(MISC) {
        for (n, name) in [(1, tx("PM Tickets")), (2, tx("Battery"))] {
            if let Some(at) = field(&plain, misc, n) {
                b.info(&["Player", name], le32_or_0(&plain, at));
            }
        }
    }
    for (n, name) in [(CHARACTERS, tx("Room for Pokémon")), (STONES, tx("Room for Power Stones"))] {
        if let Some(at) = root(n).and_then(|p| field(&plain, p, 1)) {
            b.info(&["Player", name], le32_or_0(&plain, at));
        }
    }
    let items = root(ITEMS).and_then(|p| field(&plain, p, 0)).map(|p| entries(&plain, p)).unwrap_or_default();
    for (id, count) in items.iter().filter_map(|p| Some((field(&plain, *p, 0)?, field(&plain, *p, 1)?))) {
        if let Some(name) = (le32_or_0(&plain, id) as usize).checked_sub(1).and_then(|i| INGREDIENTS.get(i)) {
            // No source gives the most of one the game keeps, so the counts are shown only.
            b.info(&["Ingredients", name], le16_or_0(&plain, count) as i16);
        }
    }
    // Pokémon are in a table by their number: how many, its lists, and the entries behind them.
    if let Some(table) = root(CHARACTERS).and_then(|p| field(&plain, p, 0)) {
        let list = table + 12 + 4 * (le32_or_0(&plain, table + 8) as usize).min(plain.len());
        for (i, entry) in entries(&plain, list).into_iter().enumerate() {
            // The number, the next entry and a mark, then the Pokémon with what it was trained with.
            let Some(own) = field(&plain, entry + 12, 0) else { continue };
            let at = |n: usize| field(&plain, own, n);
            let (Some(species), Some(level), Some(hp), Some(attack), Some(name)) = (at(1), at(3), at(4), at(5), at(6)) else { continue };
            let species = usize::from(le16_or_0(&plain, species));
            let Some(kind) = tables().g2_names.get(species).filter(|_| (1..152).contains(&species)) else { continue };
            let row = format!("{}. {kind}", i + 1);
            b.info(&["Pokémon", &row, "Name"], wide(&plain, name));
            b.ranged(&["Pokémon", &row, "Level"], level, Kind::U16, 1, 100);
            b.info(&["Pokémon", &row, "HP"], le32_or_0(&plain, hp));
            b.info(&["Pokémon", &row, "Attack"], le32_or_0(&plain, attack));
        }
    }
    let fix = |d: &mut Vec<u8>| {
        let sum = sign(d);
        d[HMAC].copy_from_slice(&sum);
    };
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(fields: &[Vec<u8>]) -> Vec<u8> {
        let mut at = 8 + 4 * fields.len();
        let mut out = (fields.len() as i32 - 1).to_le_bytes().to_vec();
        for f in fields {
            out.extend((at as u32).to_le_bytes());
            at += f.len();
        }
        out.extend(fields.concat());
        [(at as u32).to_le_bytes().to_vec(), out].concat()
    }

    fn list(entries: &[Vec<u8>]) -> Vec<u8> {
        let mut v = object(entries);
        v[4..8].copy_from_slice(&(entries.len() as u32).to_le_bytes());
        v
    }

    fn sample() -> Vec<u8> {
        let int = |n: u32| n.to_le_bytes().to_vec();
        let own = object(&[int(0), vec![25, 0], vec![0], vec![5, 0], int(70), int(130), [int(2), vec![b'P', 0, 0, 0]].concat()]);
        let entry = [int(0), int(u32::MAX), int(0), object(&[own])].concat();
        let table = [int(9), int(1), int(1), int(0), list(&[entry])].concat();
        let items: Vec<_> = (1..11).map(|n| object(&[int(n), vec![5, 0], vec![1]])).collect();
        let mut root = vec![int(0); 13];
        root[CHARACTERS] = object(&[table, int(20)]);
        root[STONES] = object(&[int(0), int(40)]);
        root[ITEMS] = object(&[list(&items)]);
        root[MISC] = object(&[vec![1], int(200), int(2)]);
        root[PLAYER] = object(&[[int(6), b"Player".to_vec()].concat()]);
        let mut plain = vec![0; HEAD];
        plain.extend(object(&root));
        let sum = sign(&plain);
        plain[HMAC].copy_from_slice(&sum);
        put(&[], &plain)
    }

    #[test]
    fn levels_change_with_the_signature() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Player"], serde_json::json!({"Name": "Player", "PM Tickets": 200, "Battery": 2, "Room for Pokémon": 20, "Room for Power Stones": 40}));
        assert_eq!(doc.view["Pokémon"]["1. Pikachu"], serde_json::json!({"Name": "P", "Level": 5, "HP": 70, "Attack": 130}));
        doc.set("/Pokémon/1. Pikachu/Level", 100.into()).unwrap();
        assert!(doc.set("/Pokémon/1. Pikachu/Level", 101.into()).is_err());
        assert!(doc.view_and_editable().1.get("/Ingredients/Honey").is_none());
        let new = doc.to_bytes().unwrap();
        assert_eq!(parse(&new).unwrap().view, doc.view);
        assert_eq!(new.len(), SIZE);
        crate::edit_fuzz::edits_hold("pokemon quest", &d, 10);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(&vec![0; SIZE]));
        let mut d = sample();
        d[40] ^= 1;
        assert!(!looks(&d));
    }
}
