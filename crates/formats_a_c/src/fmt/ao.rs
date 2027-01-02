//! Trails from Zero and Trails to Azure (NISA, PC), and Zero and Ao no Kiseki KAI (Clouded Leopard, PC) saves.
//!
//! The NISA file is one zstd frame holding a 0x2643C-byte save (or that save as it is); the
//! last eight bytes are two 32-bit checksums. The KAI file is one AES-128-CBC stream (PKCS7)
//! over a length and a 0x27448-byte payload; it is converted to the NISA layout in memory
//! and back on save, keeping the bytes only KAI has from the original file.
//!
//! Offsets and the checksum follow the BZH Ao no Kiseki save editor by 424778940z (GPL-3.0),
//! in the form adapted for these two releases by lmaple0's ao-save-editor (facts only).
//!
//! Trails from Zero keeps the same things in the same two containers. Its KAI payload is opened as it is: what the
//! game's own release has at one place is 4 bytes earlier there for the party and 0x1008 later for the rest. The
//! positions follow the notes of Trails Save Editor (Kolendi, MIT).
//!
//! The detective points are followed, 8 bytes on, by the rank they give, which is written with them.
//!
//! The bag is one list of item numbers and counts in the order they were found, ended by a 0. What a character
//! wears is not in it.

use super::ao_items::ITEMS;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use sha2::{Digest, Sha256};
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Trails to Azure save";
pub const ZERO: &str = "Trails from Zero save";
/// The highest level of Trails to Azure, and the largest stack of one item.
const MAX_LEVEL: i64 = 150;
pub const STACK: i64 = 99;
const BAG: Range<usize> = 0xE2C..0x194C;

pub const SIZE: usize = 0x2643C;
pub const CLE_SIZE: usize = 0x27448;
const ZERO_SIZE: usize = 0x25FE8;
const ZERO_KAI: usize = 0x26FF0;
/// The Switch release of Zero no Kiseki KAI has 0x678 more bytes in front and isn't encrypted.
const ZERO_SWITCH: usize = ZERO_KAI + SWITCH_FRONT;
const SWITCH_FRONT: usize = 0x678;
/// The highest level in Trails from Zero and the experience it takes.
const ZERO_LEVEL: i64 = 50;
const ZERO_EXPERIENCE: i64 = 36_190;
const SCENE: (usize, usize) = (0x4B64, 0x4B68);
const ACTORS: (usize, usize) = (0x4C04, 0x4C10);
const ACTOR_SIZE: (usize, usize) = (0x2A0, 0x2C0);
const THREAD_SIZE: (usize, usize) = (0xA0, 0xA8);
const TAIL: (usize, usize) = (0x19C04, 0x1AC10);
/// Where the detective points are (Zero no Kiseki KAI has them later than the NISA release).
const POINTS: usize = 0x19C1C;
const ZERO_POINTS: usize = 0x19BA8;
const ZERO_LATER: usize = 0x1008;
/// The points each detective rank starts at, from the 15th class to the 1st.
const RANKS: [u32; 15] = [0, 15, 35, 55, 75, 95, 120, 145, 170, 200, 230, 260, 290, 330, 380];
const ZERO_RANKS: [u32; 15] = [0, 16, 41, 56, 70, 89, 110, 130, 150, 197, 224, 269, 294, 324, 376];

fn sums(d: &[u8]) -> (u32, u32) {
    let n = (d.len() - 8) / 4;
    let total = d[..n * 4].chunks_exact(4).fold(0u32, |a, w| a.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]])));
    (total, 0u32.wrapping_sub(n as u32).wrapping_sub(total))
}

pub fn fix_sums(d: &mut Vec<u8>) {
    if [SIZE, ZERO_SIZE, ZERO_SWITCH].contains(&d.len()) {
        let (a, b) = sums(d);
        let n = d.len();
        d[n - 8..n - 4].copy_from_slice(&a.to_le_bytes());
        d[n - 4..].copy_from_slice(&b.to_le_bytes());
    }
}

/// A NISA-layout save with its checksums right, or the payload of a Zero no Kiseki KAI save.
pub fn looks(d: &[u8]) -> bool {
    let n = d.len();
    if n == ZERO_KAI {
        return (0..4).all(|i| (1..=ZERO_LEVEL).contains(&d[0x94 + i * 52 + 8].into()) && d[0x94 + i * 52 + 9] == 0);
    }
    [SIZE, ZERO_SIZE, ZERO_SWITCH].contains(&n) && {
        let (a, b) = sums(d);
        d[n - 8..n - 4] == a.to_le_bytes() && d[n - 4..] == b.to_le_bytes()
    }
}

fn digest() -> [u8; 32] {
    let mut d = b"5e84w@ypz p@kgpg te".to_vec();
    for _ in 0..3 {
        d = Sha256::digest(&d).to_vec();
    }
    d.try_into().unwrap()
}

fn threads() -> impl Iterator<Item = (usize, usize)> {
    std::iter::once(SCENE).chain((0..128).flat_map(|a| {
        (0..4).map(move |t| (ACTORS.0 + a * ACTOR_SIZE.0 + 0x20 + t * THREAD_SIZE.0, ACTORS.1 + a * ACTOR_SIZE.1 + 0x20 + t * THREAD_SIZE.1))
    }))
}

fn cle_to_nisa(p: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; SIZE];
    r[..SCENE.0].copy_from_slice(&p[..SCENE.0]);
    for a in 0..128 {
        let (n, c) = (ACTORS.0 + a * ACTOR_SIZE.0, ACTORS.1 + a * ACTOR_SIZE.1);
        r[n..n + 0x20].copy_from_slice(&p[c..c + 0x20]);
    }
    for (n, c) in threads() {
        r[n..n + 0x3C].copy_from_slice(&p[c..c + 0x3C]);
        r[n + 0x3C..n + 0x96].copy_from_slice(&p[c + 0x40..c + 0x9A]);
    }
    r[TAIL.0..SIZE - 8].copy_from_slice(&p[TAIL.1..CLE_SIZE - 8]);
    fix_sums(&mut r);
    r
}

fn nisa_to_cle(d: &[u8], original: &[u8]) -> Vec<u8> {
    let mut r = original.to_vec();
    r[..SCENE.0].copy_from_slice(&d[..SCENE.0]);
    for a in 0..128 {
        let (n, c) = (ACTORS.0 + a * ACTOR_SIZE.0, ACTORS.1 + a * ACTOR_SIZE.1);
        r[c..c + 0x20].copy_from_slice(&d[n..n + 0x20]);
    }
    for (n, c) in threads() {
        r[c..c + 0x3C].copy_from_slice(&d[n..n + 0x3C]);
        r[c + 0x40..c + 0x9A].copy_from_slice(&d[n + 0x3C..n + 0x96]);
    }
    r[TAIL.1..CLE_SIZE - 8].copy_from_slice(&d[TAIL.0..SIZE - 8]);
    r
}

/// Opens a NISA zstd file: (plain save).
pub fn unzstd(d: &[u8]) -> Option<Vec<u8>> {
    if d.get(..4)? != [0x28, 0xB5, 0x2F, 0xFD] {
        return None;
    }
    let plain = zstd::stream::decode_all(d).ok()?;
    looks(&plain).then_some(plain)
}

pub fn zstd_pack(plain: &[u8]) -> Result<Vec<u8>, String> {
    let mut p = plain.to_vec();
    fix_sums(&mut p);
    base::fmt::zlib::zstd_frame(&p)
}

/// Opens a KAI file: (plain save, in the NISA layout for Azure, and the original payload).
pub fn uncle(d: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let size = [CLE_SIZE, ZERO_KAI].into_iter().find(|s| d.len() == ((s + 4) / 16 + 1) * 16)?;
    let dg = digest();
    let plain = cbc::Decryptor::<aes::Aes128>::new((&dg[..16]).into(), (&dg[16..]).into()).decrypt_padded_vec_mut::<Pkcs7>(d).ok()?;
    let declared = u32::from_le_bytes(plain.get(..4)?.try_into().ok()?) as usize;
    if declared != size || plain.len() != size + 4 {
        return None;
    }
    let payload = plain[4..].to_vec();
    if size == ZERO_KAI {
        return looks(&payload).then(|| (payload.clone(), payload));
    }
    Some((cle_to_nisa(&payload), payload))
}

pub fn cle_pack(plain: &[u8], original: &[u8]) -> Result<Vec<u8>, String> {
    let payload = match (plain.len(), original.len()) {
        (SIZE, CLE_SIZE) => nisa_to_cle(plain, original),
        (ZERO_KAI, ZERO_KAI) => plain.to_vec(),
        _ => return Err(problem!(SameSize, "a save of Trails from Zero or to Azure keeps its size").into()),
    };
    let mut buf = (payload.len() as u32).to_le_bytes().to_vec();
    buf.extend_from_slice(&payload);
    let dg = digest();
    Ok(cbc::Encryptor::<aes::Aes128>::new((&dg[..16]).into(), (&dg[16..]).into()).encrypt_padded_vec_mut::<Pkcs7>(&buf))
}

const CHARACTERS: [(&str, usize); 11] = [
    ("Lloyd", 0x94),
    ("Elie", 0xC8),
    ("Tio", 0xFC),
    ("Randy", 0x130),
    ("Wazy", 0x164),
    ("Rixia", 0x198),
    ("Zeit", 0x1CC),
    ("Arios", 0x200),
    ("Noel", 0x234),
    ("Dudley", 0x268),
    ("Garcia", 0x29C),
];

/// The items in the bag with their counts, in its order.
fn bag(d: &[u8]) -> Vec<(u16, u16)> {
    let two = |w: &[u8]| u16::from_le_bytes([w[0], w[1]]);
    d[BAG].chunks_exact(4).map(|e| (two(e), two(&e[2..]))).take_while(|e| e.0 != 0).collect()
}

fn rank(ranks: &[u32], points: u32) -> u32 {
    ranks.iter().rposition(|&from| points >= from).unwrap_or(0) as u32
}

/// Writes the detective points, and the rank with them when it was the one the old points give.
fn put_points(d: &mut [u8], n: &str) -> Result<(), String> {
    let (at, ranks) = match d.len() {
        SIZE => (POINTS, &RANKS),
        ZERO_KAI => (ZERO_POINTS + ZERO_LATER, &ZERO_RANKS),
        ZERO_SWITCH => (ZERO_POINTS + ZERO_LATER + SWITCH_FRONT, &ZERO_RANKS),
        _ => (ZERO_POINTS, &ZERO_RANKS),
    };
    let n: u32 = n.parse().map_err(|_| problem!(OutOfRange))?;
    let word = |d: &[u8], at: usize| u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]);
    if word(d, at + 8) == rank(ranks, word(d, at)) {
        d[at + 8..at + 12].copy_from_slice(&rank(ranks, n).to_le_bytes());
    }
    d[at..at + 4].copy_from_slice(&n.to_le_bytes());
    Ok(())
}

/// Writes the detective points and the changed counts: an item set to 0 leaves the list and a new one goes to its end.
fn put(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (_, n) in chosen.iter().filter(|c| &*c.0 == "points") {
        put_points(d, n)?;
    }
    let chosen: Vec<_> = chosen.iter().filter(|c| &*c.0 != "points").collect();
    if chosen.is_empty() {
        return Ok(());
    }
    let mut held = bag(d);
    let was = held.len();
    for (id, n) in chosen.iter().map(|c| (&c.0, &c.1)) {
        let (Ok(id), Ok(n)) = (id.parse::<u16>(), n.parse::<u16>()) else { return Err(problem!(OutOfRange).into()) };
        match held.iter_mut().find(|e| e.0 == id) {
            Some(e) => e.1 = n,
            None => held.push((id, n)),
        }
    }
    held.retain(|e| e.1 > 0 || !chosen.iter().any(|c| c.0.parse() == Ok(e.0)));
    if held.len() > BAG.len() / 4 {
        return Err(problem!(NoRoom, "There is no room left in the bag").into());
    }
    // A 0 after the last item ends the list.
    held.resize((held.len() + 1).max(was).min(BAG.len() / 4), (0, 0));
    for (e, (id, n)) in d[BAG].chunks_exact_mut(4).zip(held) {
        e[..2].copy_from_slice(&id.to_le_bytes());
        e[2..].copy_from_slice(&n.to_le_bytes());
    }
    Ok(())
}

pub fn group(kind: u8) -> &'static str {
    match kind {
        b'S' => "Supplies",
        b'M' => "Upgrade materials",
        b'I' => "Ingredients",
        b'F' => "Food and drinks",
        b'W' => "Weapons",
        b'A' => "Clothing",
        b'B' => "Shoes",
        b'C' => "Accessories",
        b'Q' => "Quartz",
        _ => "Fish and bait",
    }
}

/// Party money, difficulty, play time and sepith; `at` is where the detective points are.
fn party(b: &mut Builder, d: &[u8], at: usize, difficulty: usize, most_points: i64) {
    b.ranged(&["Party", "Mira"], at + 0x10, Kind::U32, 0, OPEN);
    let points = u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]);
    b.count(&["Party", "Detective points (DP)"], points.into(), 0, most_points.max(points.into()), "points".into());
    b.ranged(&["Party", "Medals"], at + 0x18, Kind::U32, 0, OPEN);
    b.named(&["Party", "Difficulty"], difficulty, Kind::U8, &["Normal", "Hard", "Nightmare", "Easy"]);
    b.ranged(&["Party", "Play time (seconds)"], at + 0x68, Kind::U32, 0, u32::MAX as i64);
    for (i, s) in ["Earth", "Water", "Fire", "Wind", "Time", "Space", "Mirage"].iter().enumerate() {
        b.ranged(&["Sepith", s], at + 0x20 + 4 * i, Kind::U32, 0, 9_999);
    }
}

fn character(b: &mut Builder, name: &str, at: usize, level: i64, experience: i64) {
    b.ranged(&["Characters", name, "Level"], at + 0x08, Kind::U16, 1, level);
    b.ranged(&["Characters", name, "Max HP"], at, Kind::U32, 1, OPEN);
    b.ranged(&["Characters", name, "HP"], at + 0x04, Kind::U32, 0, OPEN);
    b.ranged(&["Characters", name, "Max EP"], at + 0x0A, Kind::U16, 0, 9_999);
    b.ranged(&["Characters", name, "EP"], at + 0x0C, Kind::U16, 0, 9_999);
    b.ranged(&["Characters", name, "CP"], at + 0x0E, Kind::U16, 0, 200);
    b.ranged(&["Characters", name, "Experience"], at + 0x10, Kind::U32, 0, experience);
    for (k, s) in ["Strength", "Defence", "Arts strength", "Arts defence"].iter().enumerate() {
        b.ranged(&["Characters", name, s], at + 0x14 + 2 * k, Kind::U16, 0, 9_999);
    }
}

fn parse_zero(d: &[u8]) -> TreeDoc {
    let (first, later) = match d.len() {
        ZERO_KAI => (0x94, ZERO_LATER),
        ZERO_SWITCH => (0x94 + SWITCH_FRONT, ZERO_LATER + SWITCH_FRONT),
        _ => (0x98, 0),
    };
    let mut b = Builder::new(d);
    // 384 is what a game with every request done has.
    party(&mut b, d, ZERO_POINTS + later, 0x1EF91 + later, 384);
    for (i, name) in ["Lloyd", "Elie", "Tio", "Randy"].into_iter().enumerate() {
        character(&mut b, name, first + i * 52, ZERO_LEVEL, ZERO_EXPERIENCE);
    }
    for (i, name) in ["Elie", "Tio", "Randy"].into_iter().enumerate() {
        // Five to a heart and thirteen hearts; the points go on after that.
        let at = 0x1AF59 + later + i;
        b.ranged(&["Bonding", name], at, Kind::U8, 0, i64::from(d[at]).max(65));
    }
    b.finish_with(ZERO, Checksum::Custom(fix_sums), Some(put))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a save of Trails from Zero or to Azure").into());
    }
    if d.len() != SIZE {
        return Ok(parse_zero(d));
    }
    let mut b = Builder::new(d);
    party(&mut b, d, POINTS, 0x1F36D, 9_999_999);
    for (name, at) in CHARACTERS {
        character(&mut b, name, at, MAX_LEVEL, 99_999_999);
    }
    for (i, n) in ["KeA", "Elie", "Tio", "Randy", "Noel", "Wazy", "Rixia", "Dudley", "Ilia", "Cecile", "Fran", "Sully"].iter().enumerate() {
        b.ranged(&["Bonding", n], 0x1B334 + i, Kind::U8, 0, 255);
    }
    let held = bag(d);
    let once = |id: u16| held.iter().filter(|e| e.0 == id).count() < 2;
    for &(id, kind, name) in ITEMS.iter().filter(|x| once(x.0)) {
        let n = held.iter().find(|e| e.0 == id).map_or(0, |e| e.1);
        // The game hands out only a few of the ores and cloths for the last weapons, so new ones aren't offered.
        if n == 0 && (916..=918).contains(&id) {
            continue;
        }
        b.count(&["Items", group(kind), name], n.into(), 0, STACK, id.to_string());
    }
    Ok(b.finish_with(KIND, Checksum::Custom(fix_sums), Some(put)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nisa() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        d[0x19C2C..0x19C30].copy_from_slice(&1234u32.to_le_bytes());
        d[0x94 + 8] = 30;
        fix_sums(&mut d);
        d
    }

    #[test]
    fn items_are_counted_added_and_removed() {
        let mut d = nisa();
        for (i, (id, n)) in [(500u16, 5u16), (700, 1), (300, 9), (910, 2)].into_iter().enumerate() {
            d[BAG.start + i * 4..][..2].copy_from_slice(&id.to_le_bytes());
            d[BAG.start + i * 4 + 2..][..2].copy_from_slice(&n.to_le_bytes());
        }
        fix_sums(&mut d);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Items"]["Supplies"]["Tear Balm"], 5);
        assert!(t.view["Items"]["Upgrade materials"].get("Divine Cloth").is_none());
        t.set("/Items/Supplies/Tear Balm", 0.into()).unwrap();
        t.set("/Items/Upgrade materials/U-Material", 99.into()).unwrap();
        t.set("/Items/Quartz/Action 3", 4.into()).unwrap();
        assert!(t.set("/Items/Quartz/Action 3", 100.into()).is_err());
        let out = t.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(bag(&out), [(700, 1), (300, 9), (910, 99), (138, 4)]);
        assert_eq!(out[BAG.end..SIZE - 8], d[BAG.end..SIZE - 8]);
        assert_eq!(*parse(&out).unwrap().view, *t.view);
        t.set("/Items/Quartz/Action 3", 0.into()).unwrap();
        assert_eq!(bag(&t.to_bytes().unwrap()), [(700, 1), (300, 9), (910, 99)]);
    }

    #[test]
    fn a_full_bag_takes_no_new_item() {
        let mut d = nisa();
        for (i, e) in d[BAG].chunks_exact_mut(4).enumerate() {
            e.copy_from_slice(&[(i % 200) as u8, 0x20 + (i / 200) as u8, 1, 0]);
        }
        d[BAG.start] = 201;
        fix_sums(&mut d);
        let mut t = parse(&d).unwrap();
        t.set("/Items/Quartz/Action 3", 4.into()).unwrap();
        assert!(t.to_bytes().is_err());
    }

    #[test]
    fn every_item_has_its_own_name() {
        assert!(ITEMS.is_sorted_by_key(|x| x.0));
        let mut names: Vec<_> = ITEMS.iter().map(|x| (group(x.1), x.2)).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), ITEMS.len());
    }

    /// AZURE_SAMPLE = a savedata.dat.
    #[test]
    fn public_sample_if_given() {
        use crate::formats::{decode_with, encode, Content, Options};
        let Ok(path) = std::env::var("AZURE_SAMPLE") else { return };
        let mut opened = decode_with(&std::fs::read(path).unwrap(), &Options::default());
        let Content::Tree(doc) = &mut opened.content else { panic!("not opened") };
        doc.set("/Party/Mira", 1_234_567.into()).unwrap();
        doc.set("/Characters/Lloyd/Level", 123.into()).unwrap();
        doc.set("/Items/Supplies/Tear Balm", 0.into()).unwrap();
        doc.set("/Items/Supplies/Teara Balm", 98.into()).unwrap();
        doc.set("/Items/Clothing/Kagemaru Haori", 2.into()).unwrap();
        let out = encode(&opened.layers, &opened.content).unwrap();
        if let Ok(to) = std::env::var("AZURE_OUT") {
            std::fs::write(to, out).unwrap();
        }
    }

    #[test]
    fn zero_in_both_releases() {
        for (size, first, later) in [(ZERO_SIZE, 0x98, 0), (ZERO_KAI, 0x94, 0x1008), (ZERO_SWITCH, SWITCH_FRONT + 0x94, SWITCH_FRONT + 0x1008)] {
            let mut d = vec![0u8; size];
            for i in 0..4 {
                d[first + i * 52 + 8] = 12;
            }
            d[0x1AF59 + later] = 70;
            d[size - 1] = 9;
            fix_sums(&mut d);
            let file = match size {
                ZERO_KAI => cle_pack(&d, &d).unwrap(),
                ZERO_SIZE => zstd_pack(&d).unwrap(),
                _ => d.clone(),
            };
            let opened = crate::formats::decode_with(&file, &crate::formats::Options::default());
            let crate::formats::Content::Tree(mut t) = opened.content else { panic!("not opened") };
            assert_eq!((t.kind_name.as_str(), t.view["Bonding"]["Elie"].as_u64()), (ZERO, Some(70)));
            assert_eq!(t.to_bytes().unwrap(), d);
            t.set("/Party/Mira", 77.into()).unwrap();
            t.set("/Characters/Randy/Level", 50.into()).unwrap();
            assert!(t.set("/Characters/Randy/Level", 51.into()).is_err());
            let out = t.to_bytes().unwrap();
            assert_eq!((out[0x19BB8 + later], out[first + 3 * 52 + 8], out[size - 1] == 9), (77, 50, size == ZERO_KAI));
            assert!(looks(&out));
            d[first + 8] = 0;
            assert!(!looks(&d));
        }
    }

    /// ZERO_SAMPLE = a NNN_save.bin or savedata.dat.
    #[test]
    fn public_zero_sample_if_given() {
        use crate::formats::{decode_with, encode, Content, Options};
        let Ok(path) = std::env::var("ZERO_SAMPLE") else { return };
        let file = std::fs::read(path).unwrap();
        let mut opened = decode_with(&file, &Options::default());
        assert!(encode(&opened.layers, &opened.content).unwrap() == file, "unchanged");
        let Content::Tree(doc) = &mut opened.content else { panic!("not opened") };
        doc.set("/Party/Mira", 1_234_567.into()).unwrap();
        doc.set("/Party/Difficulty", "Easy".into()).unwrap();
        doc.set("/Characters/Tio/Arts strength", 555.into()).unwrap();
        doc.set("/Bonding/Randy", 64.into()).unwrap();
        if let Ok(to) = std::env::var("ZERO_OUT") {
            std::fs::write(to, encode(&opened.layers, &opened.content).unwrap()).unwrap();
        }
    }

    #[test]
    fn the_detective_rank_follows_the_points() {
        let mut d = nisa();
        d[POINTS..POINTS + 4].copy_from_slice(&355u32.to_le_bytes());
        d[POINTS + 8] = 13;
        fix_sums(&mut d);
        let mut t = parse(&d).unwrap();
        t.set("/Party/Detective points (DP)", 405.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!((out[POINTS], out[POINTS + 1], out[POINTS + 8]), (149, 1, 14));
        assert!(looks(&out));
        // A rank that doesn't go with the points is left alone.
        d[POINTS + 8] = 2;
        fix_sums(&mut d);
        let mut t = parse(&d).unwrap();
        t.set("/Party/Detective points (DP)", 405.into()).unwrap();
        assert_eq!(t.to_bytes().unwrap()[POINTS + 8], 2);
    }

    #[test]
    fn zstd_round_trip() {
        let d = nisa();
        let z = zstd_pack(&d).unwrap();
        assert_eq!(unzstd(&z).unwrap(), d);
        let mut t = parse(&d).unwrap();
        t.set("/Party/Mira", serde_json::json!(5)).unwrap();
        let out = t.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(&out[0x19C2C..0x19C30], &5u32.to_le_bytes());
    }

    #[test]
    fn kai_round_trip_keeps_its_own_bytes() {
        let mut orig = vec![0u8; CLE_SIZE];
        orig[0x10] = 7;
        orig[ACTORS.1 + 0x20 + 0x3C] = 0xAB; // a byte only KAI has
        let plain = cle_to_nisa(&orig);
        let packed = cle_pack(&plain, &orig).unwrap();
        let (again, payload) = uncle(&packed).unwrap();
        assert_eq!(again, plain);
        assert_eq!(payload[ACTORS.1 + 0x20 + 0x3C], 0xAB);
        assert_eq!(payload[0x10], 7);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("nisa", &nisa(), 30);
    }
}
