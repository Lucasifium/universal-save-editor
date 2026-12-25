//! Final Fantasy IX (Steam) `SavedData_ww.dat`: a header, 150 load-screen previews, the
//! autosave and 150 save slots, each encrypted on its own (AES-256-CBC; key and IV from
//! PBKDF2-SHA1 of a fixed password and salt) and stored in a fixed-size space.
//!
//! The PlayStation save is one memory card block with a CRC-16; its layout is after
//! RyudoSynbios/game-tools-collection (MIT; see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Kind};
use super::ff9_tables::{ABILITIES, ITEMS};
use super::ps1;
use std::sync::Arc;
use crate::tree::TreeDoc;
use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};

pub const FILE_LEN: usize = 320 + 150 * 1024 + 151 * 18432;
const META: (usize, usize) = (288, 320);
const PREVIEW: (usize, usize) = (965, 1024);
const SLOT: (usize, usize) = (17970, 18432);
const PLAIN_LEN: usize = META.0 + 150 * PREVIEW.0 + 151 * SLOT.0;

fn key_iv() -> ([u8; 32], [u8; 16]) {
    let mut kv = [0u8; 48];
    pbkdf2::pbkdf2_hmac::<sha1::Sha1>(b"System.Security.SecureString", &[3, 3, 1, 4, 7, 0, 9, 7], 1000, &mut kv);
    let mut k = [0u8; 32];
    let mut iv = [0u8; 16];
    k.copy_from_slice(&kv[..32]);
    iv.copy_from_slice(&kv[32..]);
    (k, iv)
}

/// The sections: (start in the file, plain size, space it takes).
fn sections() -> Vec<(usize, usize, usize)> {
    let mut out = vec![(0, META.0, META.1)];
    let mut at = META.1;
    for _ in 0..150 {
        out.push((at, PREVIEW.0, PREVIEW.1));
        at += PREVIEW.1;
    }
    for _ in 0..151 {
        out.push((at, SLOT.0, SLOT.1));
        at += SLOT.1;
    }
    out
}

fn cipher_len(n: usize) -> usize {
    n + 16 - n % 16
}

/// Decrypts every section into one buffer.
pub fn decrypt(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() != FILE_LEN {
        return None;
    }
    let (k, iv) = key_iv();
    let mut plain = Vec::with_capacity(PLAIN_LEN);
    for (at, n, space) in sections() {
        let c = cipher_len(n);
        // The rest of a section's space is always empty.
        if d[at + c..at + space].iter().any(|&b| b != 0) {
            return None;
        }
        let mut buf = d[at..at + c].to_vec();
        let p = cbc::Decryptor::<aes::Aes256>::new(&k.into(), &iv.into()).decrypt_padded_mut::<Pkcs7>(&mut buf).ok()?;
        if p.len() != n {
            return None;
        }
        plain.extend_from_slice(p);
    }
    plain[..4].iter().copied().eq(*b"SAVE").then_some(plain)
}

pub fn encrypt(plain: &[u8]) -> Result<Vec<u8>, String> {
    if plain.len() != PLAIN_LEN {
        return Err("this save's data can't change size".into());
    }
    let (k, iv) = key_iv();
    let mut out = vec![0u8; FILE_LEN];
    let mut p = 0;
    for (at, n, _) in sections() {
        let c = cbc::Encryptor::<aes::Aes256>::new(&k.into(), &iv.into()).encrypt_padded_vec_mut::<Pkcs7>(&plain[p..p + n]);
        out[at..at + c.len()].copy_from_slice(&c);
        p += n;
    }
    Ok(out)
}

/// The decrypted data, as `decrypt` makes it.
pub fn looks(plain: &[u8]) -> bool {
    plain.len() == PLAIN_LEN && plain.starts_with(b"SAVE")
}

const GIL: usize = 5235;
const FIRST_NAME: usize = 5808;
const MEMBER: usize = 244;
/// 256 inventory entries of two bytes each: the count, then the item id.
const INVENTORY: usize = 5239;
/// Pumice Piece, Pumice and Dark Matter: each brings a summon the story hides, so they aren't offered.
const HIDDEN: [usize; 3] = [210, 211, 250];
/// From a member's name: which ability list they use (0 to 7 for the main eight) and the 48
/// AP counts of that list. A learned ability holds exactly the AP it takes.
const ABILITY_LIST: isize = -15;
const AP: usize = 128;
/// 16-bit totals kept for the whole party (escapes is unsigned, the others signed).
const RECORDS: [(usize, &str); 6] =
    [(5233, "Frogs caught"), (5229, "Dragons defeated"), (5231, "Escapes"), (5227, "Card games won"), (5225, "Card games lost"), (5223, "Card games drawn")];

pub fn parse(plain: &[u8]) -> Result<TreeDoc, String> {
    if !looks(plain) {
        return Err("not Final Fantasy IX data".into());
    }
    let mut b = Builder::new(plain);
    let slots_at = META.0 + 150 * PREVIEW.0;
    let mut used = 0;
    for i in 0..151 {
        let s = slots_at + i * SLOT.0;
        if &plain[s..s + 4] != b"SAVE" {
            continue;
        }
        used += 1;
        let slot = if i == 0 { "Autosave".to_string() } else { format!("Slot {}", (i - 1) / 15 + 1) + &format!(" file {}", (i - 1) % 15 + 1) };
        let sl = slot.as_str();
        b.ranged(&[sl, "Gil"], s + GIL, Kind::U32, 0, 9_999_999);
        for (at, label) in RECORDS {
            let kind = if label == "Escapes" { Kind::U16 } else { Kind::I16 };
            b.ranged(&[sl, "Records", label], s + at, kind, 0, 9999);
        }
        let mut seen = std::collections::HashSet::new();
        for k in 0..256 {
            let at = s + INVENTORY + 2 * k;
            let (count, id) = (plain[at], plain[at + 1] as usize);
            if count == 0 || id >= ITEMS.len() {
                continue;
            }
            let name = if seen.insert(id) { ITEMS[id].to_string() } else { format!("{} ({})", ITEMS[id], k + 1) };
            b.ranged(&[sl, "Items", &name], at, Kind::U8, 1, 99);
        }
        // What isn't carried yet, as long as there is room for one of each.
        let missing = |id: &usize| !seen.contains(id) && !HIDDEN.contains(id);
        if (0..256).filter(|k| plain[s + INVENTORY + 2 * k] == 0).count() >= (0..ITEMS.len()).filter(missing).count() {
            for id in (0..ITEMS.len()).filter(missing) {
                b.count(&[sl, "Items", ITEMS[id]], 0, 0, 99, format!("{s}|{id}"));
            }
        }
        for m in 0..9 {
            let r = s + FIRST_NAME + m * MEMBER;
            let name: String = plain[r..r + 12].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
            if name.is_empty() {
                continue;
            }
            let who = name.as_str();
            let mut f = |k: &str, off: isize, kind: Kind, lo: i64, hi: i64| {
                b.ranged(&[sl, "Party", who, k], (r as isize + off) as usize, kind, lo, hi);
            };
            f("Level", -9, Kind::U8, 1, 99);
            f("Experience", -19, Kind::U32, 0, 9_999_999);
            f("HP", -36, Kind::U16, 0, 9999);
            f("Max HP", -4, Kind::U16, 1, 9999);
            f("MP", -34, Kind::U16, 0, 999);
            f("Max MP", -2, Kind::U16, 0, 999);
            f("Speed", -57, Kind::U8, 1, 50);
            f("Strength", -51, Kind::U8, 1, 99);
            f("Magic", -52, Kind::U8, 1, 99);
            f("Spirit", -50, Kind::U8, 1, 50);
            // The maximum before abilities such as HP+10% stands 52 bytes earlier, and the game
            // builds the maximum from it. Without such an ability the two are equal and stay so.
            for (k, at) in [("Max HP", r - 4), ("Max MP", r - 2)] {
                if plain[at..at + 2] == plain[at - 52..at - 50] {
                    b.mirror(&[sl, "Party", who, k], at - 52);
                }
            }
            let list = ABILITIES.get(plain[(r as isize + ABILITY_LIST) as usize] as usize).copied().unwrap_or(&[]);
            for (i, (cost, name)) in list.iter().enumerate() {
                let at = r + AP + i;
                b.ranged(&[sl, "Abilities", who, name], at, Kind::U8, 0, i64::from(plain[at].max(*cost)));
            }
        }
    }
    if used == 0 {
        return Err("no saved games in this file".into());
    }
    Ok(b.finish_with("Final Fantasy IX save", Checksum::None, Some(add_items)).with_note(
        crate::i18n::tx("Gil, items, party records and each character's level, experience, HP/MP, base stats and abilities, for every saved game in the file. The load screen keeps its own summary, which updates the next time you save in the game."),
    ))
}

const PS_SUM: usize = 0x13FE;
const PS_ITEMS: usize = 0xF20;
const PS_PARTY: usize = 0x9D0;
const PS_MEMBER: usize = 0x90;
const PS_ROSTER: [&str; 12] = ["Zidane", "Vivi", "Garnet", "Steiner", "Freya", "Quina", "Eiko", "Amarant", "Cinna", "Marcus", "Blank", "Beatrix"];
const PS_RECORDS: [(usize, &str); 6] =
    [(0xEEC, "Frogs caught"), (0xEEE, "Successful steals"), (0xEF0, "Dragons defeated"), (0x1178, "Card games won"), (0x117A, "Card games lost"), (0x117C, "Card games drawn")];

fn ps_sum(d: &[u8]) -> u16 {
    d[..PS_SUM].iter().fold(0xFFFF, |c, b| (0..8).fold(c ^ u16::from(*b), |c, _| if c & 1 == 1 { c >> 1 ^ 0x8408 } else { c >> 1 }))
}

fn ps_seal(d: &mut Vec<u8>) {
    let sum = ps_sum(d);
    d[PS_SUM..PS_SUM + 2].copy_from_slice(&sum.to_le_bytes());
}

pub fn looks_ps(d: &[u8]) -> bool {
    ps1::is_save(d, 1) && ps1::title(d).starts_with("FF9") && d[PS_SUM..PS_SUM + 2] == ps_sum(d).to_le_bytes()
}

/// A name in the game's alphabet, if it is all Latin letters.
fn ps_name(b: &[u8]) -> Option<String> {
    let letters = b.iter().take_while(|&&c| c != 0xFF).map(|&c| match c {
        0x0F => Some(' '),
        0x10..=0x29 => Some((b'A' + c - 0x10) as char),
        0x30..=0x49 => Some((b'a' + c - 0x30) as char),
        _ => None,
    });
    let name = letters.collect::<Option<String>>()?;
    Some(name.trim_end().to_string()).filter(|n| !n.is_empty())
}

pub fn parse_ps(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_ps(d) {
        return Err("not a Final Fantasy IX save".into());
    }
    let mut b = Builder::new(d);
    let sl = "Slot 1";
    b.ranged(&[sl, "Gil"], 0xEE8, Kind::U32, 0, 9_999_999);
    b.mirror(&[sl, "Gil"], 0x130);
    for (at, label) in PS_RECORDS {
        b.ranged(&[sl, "Records", label], at, Kind::I16, 0, 9999);
    }
    let mut seen = std::collections::HashSet::new();
    for k in 0..256 {
        let at = PS_ITEMS + 2 * k;
        let (id, count) = (d[at] as usize, d[at + 1]);
        if count == 0 || id >= ITEMS.len() {
            continue;
        }
        let name = if seen.insert(id) { ITEMS[id].to_string() } else { format!("{} ({})", ITEMS[id], k + 1) };
        b.ranged(&[sl, "Items", &name], at + 1, Kind::U8, 1, 99);
    }
    for id in (0..ITEMS.len()).filter(|id| !seen.contains(id) && !HIDDEN.contains(id)) {
        b.count(&[sl, "Items", ITEMS[id]], 0, 0, 99, id.to_string());
    }
    let mut names = std::collections::HashSet::new();
    for (m, r) in (0..9).map(|m| (m, PS_PARTY + m * PS_MEMBER)) {
        let id = usize::from(d[r + 0x34] & 15);
        let own = ps_name(&d[r..r + 7]).unwrap_or_else(|| PS_ROSTER.get(id).copied().unwrap_or("Character").to_string());
        let who = if names.insert(own.clone()) { own } else { format!("{own} ({})", m + 1) };
        let stats = [("Level", 0x0B, Kind::U8, 1, 99), ("Experience", 0x0C, Kind::U32, 0, 9_999_999), ("HP", 0x10, Kind::U16, 0, 9999), ("Max HP", 0x18, Kind::U16, 1, 9999)];
        let more = [("MP", 0x12, Kind::U16, 0, 999), ("Max MP", 0x1A, Kind::U16, 0, 999), ("Speed", 0x30, Kind::U8, 1, 50), ("Strength", 0x31, Kind::U8, 1, 99), ("Magic", 0x32, Kind::U8, 1, 99), ("Spirit", 0x33, Kind::U8, 1, 50)];
        for (k, at, kind, lo, hi) in stats.into_iter().chain(more) {
            b.ranged(&[sl, "Party", &who, k], r + at, kind, lo, hi);
        }
        for (i, (cost, name)) in ABILITIES.get(id).copied().unwrap_or(&[]).iter().enumerate() {
            let at = r + 0x58 + i;
            b.ranged(&[sl, "Abilities", &who, name], at, Kind::U8, 0, i64::from(d[at].max(*cost)));
        }
    }
    Ok(b.finish_with("Final Fantasy IX save", Checksum::Custom(ps_seal), Some(add_ps_items)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn add_ps_items(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (id, value) in chosen {
        let id: u8 = id.parse().map_err(|_| "unknown item")?;
        let n: u8 = value.parse().map_err(|_| "not a number")?;
        if n > 0 {
            let at = (0..256).map(|k| PS_ITEMS + 2 * k).find(|at| d[at + 1] == 0).ok_or("The inventory is full.")?;
            d[at..at + 2].copy_from_slice(&[id, n]);
        }
    }
    ps_seal(d);
    Ok(())
}

/// Puts each new item in the first empty place of its saved game's inventory.
fn add_items(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, value) in chosen {
        let (s, id) = tag.split_once('|').and_then(|(s, id)| Some((s.parse::<usize>().ok()?, id.parse::<u8>().ok()?))).ok_or("unknown item")?;
        let n: u8 = value.parse().map_err(|_| "not a number")?;
        if n > 0 {
            let at = (0..256).map(|k| s + INVENTORY + 2 * k).find(|at| d[*at] == 0).ok_or("The inventory is full.")?;
            d[at..at + 2].copy_from_slice(&[n, id]);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encryption_round_trips() {
        // A file made of empty slots ("NONE") with one used slot, written and read back.
        let mut plain = vec![0u8; PLAIN_LEN];
        plain[..4].copy_from_slice(b"SAVE");
        let slots_at = META.0 + 150 * PREVIEW.0;
        for i in 0..151 {
            plain[slots_at + i * SLOT.0..slots_at + i * SLOT.0 + 4].copy_from_slice(b"NONE");
        }
        let s = slots_at + 2 * SLOT.0;
        plain[s..s + 4].copy_from_slice(b"SAVE");
        plain[s + GIL..s + GIL + 4].copy_from_slice(&1234u32.to_le_bytes());
        plain[s + FIRST_NAME..s + FIRST_NAME + 6].copy_from_slice(b"Zidane");
        plain[s + FIRST_NAME - 9] = 12;
        plain[s + INVENTORY..s + INVENTORY + 4].copy_from_slice(&[12, 237, 3, 255]);
        let file = encrypt(&plain).unwrap();
        assert_eq!(file.len(), FILE_LEN);
        assert_eq!(decrypt(&file).unwrap(), plain);
        let mut doc = parse(&plain).unwrap();
        assert_eq!(doc.view.pointer("/Slot 1 file 2/Gil").unwrap(), 1234);
        assert_eq!(doc.view.pointer("/Slot 1 file 2/Party/Zidane/Level").unwrap(), 12);
        let items = doc.view.pointer("/Slot 1 file 2/Items").unwrap().as_object().unwrap();
        assert_eq!(items.values().filter(|v| **v != 0).count(), 1, "the empty-slot id is not an item");
        assert!(!items.contains_key("Dark Matter"));
        assert_eq!(items[ITEMS[237]], 12);
        doc.set("/Slot 1 file 2/Gil", serde_json::Value::from(99999)).unwrap();
        doc.set(&format!("/Slot 1 file 2/Items/{}", ITEMS[237]), serde_json::Value::from(50)).unwrap();
        doc.set("/Slot 1 file 2/Records/Frogs caught", serde_json::Value::from(99)).unwrap();
        doc.set("/Slot 1 file 2/Items/Ribbon", serde_json::Value::from(2)).unwrap();
        doc.set("/Slot 1 file 2/Items/Ore", serde_json::Value::from(3)).unwrap();
        assert!(doc.set("/Slot 1 file 2/Abilities/Zidane/Flee", serde_json::Value::from(41)).is_err());
        doc.set("/Slot 1 file 2/Abilities/Zidane/Bandit", serde_json::Value::from(40)).unwrap();
        doc.set("/Slot 1 file 2/Party/Zidane/Max MP", serde_json::Value::from(300)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[s + INVENTORY + 4..s + INVENTORY + 8], [2, 221, 3, 254]);
        assert_eq!(out[s + FIRST_NAME + AP + 47], 40);
        // Max MP and the copy before abilities, which was equal.
        assert_eq!((&out[s + FIRST_NAME - 2..s + FIRST_NAME], &out[s + FIRST_NAME - 54..s + FIRST_NAME - 52]), (&[44u8, 1][..], &[44u8, 1][..]));
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        assert_eq!(u32::from_le_bytes(out[s + GIL..s + GIL + 4].try_into().unwrap()), 99999);
        assert_eq!(out[s + INVENTORY..s + INVENTORY + 4], [50, 237, 3, 255]);
        assert_eq!(i16::from_le_bytes([out[s + 5233], out[s + 5234]]), 99);
    }

    #[test]
    fn a_playstation_save_is_edited_and_sealed() {
        let mut d = vec![0u8; 0x2000];
        d[..2].copy_from_slice(b"SC");
        d[4..10].copy_from_slice(&[0x82, 0x65, 0x82, 0x65, 0x82, 0x58]);
        d[PS_ITEMS..PS_ITEMS + 2].copy_from_slice(&[236, 7]);
        for m in 0..9 {
            let r = PS_PARTY + m * PS_MEMBER;
            d[r] = 0xFF;
            d[r + 0x34] = m as u8;
        }
        d[PS_PARTY + PS_MEMBER..PS_PARTY + PS_MEMBER + 4].copy_from_slice(&[0x13, 0x30, 0x36, 0xFF]);
        ps_seal(&mut d);
        assert!(looks_ps(&d));
        let mut doc = parse_ps(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Slot 1/Items/Ribbon", 2.into()).unwrap();
        doc.set("/Slot 1/Party/Dag/Level", 99.into()).unwrap();
        doc.set("/Slot 1/Abilities/Zidane/Flee", 40.into()).unwrap();
        doc.set("/Slot 1/Gil", 9000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_ps(&out));
        assert_eq!(out[PS_ITEMS..PS_ITEMS + 4], [236, 7, 221, 2]);
        assert_eq!((out[PS_PARTY + PS_MEMBER + 0x0B], out[PS_PARTY + 0x58]), (99, 40));
        assert_eq!(out[0x130..0x134], out[0xEE8..0xEEC]);
    }

    /// Research aid: SAVE_EDITOR_FF9 = a SavedData_ww.dat.
    #[test]
    #[ignore]
    fn real_file() {
        let d = std::fs::read(std::env::var("SAVE_EDITOR_FF9").unwrap()).unwrap();
        let plain = decrypt(&d).expect("decrypt");
        assert_eq!(encrypt(&plain).unwrap(), d, "re-encrypting changes nothing");
        let mut doc = parse(&plain).unwrap();
        for (slot, v) in doc.view.as_object().unwrap().clone() {
            for name in v["Items"].as_object().unwrap().keys() {
                doc.set(&format!("/{slot}/Items/{name}"), 99.into()).unwrap();
            }
            let (mut n, mut full, mut over) = (0, 0, 0);
            for (who, list) in v["Abilities"].as_object().unwrap() {
                for (name, ap) in list.as_object().unwrap() {
                    let cost = ABILITIES.iter().flat_map(|l| l.iter()).any(|a| a.1 == name && ap.as_u64() == Some(a.0.into()));
                    let p = format!("/{slot}/Abilities/{who}/{}", crate::json_view::pointer_escape(name));
                    let top = doc.range(&p).unwrap().1.as_u64().unwrap();
                    n += 1;
                    full += usize::from(ap.as_u64() == Some(top));
                    over += usize::from(ap.as_u64() == Some(top) && !cost);
                    doc.set(&p, top.into()).unwrap();
                }
            }
            println!("{slot}: {n} abilities, {full} learned, {over} over the cost");
        }
        let out = doc.to_bytes().unwrap();
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        if let Ok(to) = std::env::var("USE_FF9_OUT") {
            std::fs::write(to, encrypt(&out).unwrap()).unwrap();
        }
        // Every place of the file used: how long a full one takes to open.
        let mut every = plain.clone();
        let slots_at = META.0 + 150 * PREVIEW.0;
        for i in 1..151 {
            every.copy_within(slots_at..slots_at + SLOT.0, slots_at + i * SLOT.0);
        }
        let t = std::time::Instant::now();
        parse(&every).unwrap();
        println!("a full file opens in {:?}", t.elapsed());
        println!("{}", serde_json::to_string_pretty(&doc.view).unwrap().chars().take(1500).collect::<String>());
    }
}
