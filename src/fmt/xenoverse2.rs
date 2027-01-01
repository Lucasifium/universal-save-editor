//! Dragon Ball Xenoverse 2 (`DBXV2.sav` in the Steam `remote` folder, or `dbxv2.sav` from
//! Documents): a 32-byte header with an MD5 of the encrypted section, then an AES-256-CTR
//! block with a second key hidden in its first 128 bytes, then the `#SAV` data (722,968 bytes in
//! version 1.0). The cipher, the key, the header sums and the field offsets follow the XV2 Tools
//! by LazyBone152 (MIT); the code here is written for this editor.
//!
//! Zeni and TP medals sit in the first bytes of the data; the eight custom characters are 50,888
//! bytes apart from offset 124,976. The bag has 512 places of 8 bytes for each kind of item (id,
//! kind, count, how many are worn), filled from the front; every item ever owned has a bit from
//! offset 848. A skill is 8 bytes too: owned, id, kind, id within the kind.
//!
//! The PlayStation 4 save as decrypted by the console tools has the same header, then the data in
//! the clear. Everything in it sits 8 bytes earlier than on PC, so 8 zero bytes are put near the
//! start while it is open. Its sums and MD5 are redone when the tools encrypt it again.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use aes::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
use md5::{Digest, Md5};

pub const KIND: &str = "Dragon Ball Xenoverse 2 save";

const KEY: &[u8; 32] = b"PR]-<Q9*WxHsV8rcW!JuH7k_ug:T5ApX";
const IV: &[u8; 16] = b"_Y7]mD1ziyH#Ar=0";
const SIG: u32 = 0x4C01_8948;
/// (encrypted file size, decrypted size): versions 1.00, 1.10, 1.21 and 1.30 of the save.
const SIZES: [(usize, usize); 4] = [(504_896, 504_720), (723_136, 722_968), (914_080, 913_912), (0x12A2A0, 0x12A1F8)];
const CAC: usize = 124_976;
const CAC_SIZE: usize = 50_888;
const NAME: usize = 68;
const LEVEL: usize = 172;

fn ctr(buf: &mut [u8], key: &[u8; 32], iv: &[u8; 16]) {
    let aes = aes::Aes256::new(GenericArray::from_slice(key));
    let mut counter = *iv;
    for chunk in buf.chunks_mut(16) {
        let mut block = GenericArray::clone_from_slice(&counter);
        aes.encrypt_block(&mut block);
        for (b, k) in chunk.iter_mut().zip(block.iter()) {
            *b ^= k;
        }
        for i in (0..16).rev() {
            counter[i] = counter[i].wrapping_add(1);
            if counter[i] != 0 {
                break;
            }
        }
    }
}

/// The size of a decrypted PlayStation 4 save.
const PS4_SIZE: usize = 0x12A200;
/// Where the missing 8 bytes go: after the `#SAV` mark and version, before any value.
const PS4_GAP: std::ops::Range<usize> = 8..16;

/// The data of a decrypted PlayStation 4 save, laid out like the PC's.
fn playstation(d: &[u8]) -> Option<Vec<u8>> {
    let es = u32::from_le_bytes(d.get(8..12)?.try_into().ok()?) as usize;
    let ours = d.len() == PS4_SIZE
        && d.get(..4)? == SIG.to_le_bytes()
        && es == PS4_SIZE - 0x20
        && d.get(0x20..0x24)? == b"#SAV"
        && d.get(0xA0..0xA4)? == b"#SAV";
    if !ours {
        return None;
    }
    let mut data = d.get(0xA0..0x20 + es)?.to_vec();
    data.splice(PS4_GAP.start..PS4_GAP.start, [0; 8]);
    Some(data)
}

fn put_playstation(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(old) = playstation(outer) else { return vec![] };
    if inner.len() != old.len() || inner[PS4_GAP] != old[PS4_GAP] {
        return vec![];
    }
    let mut data = inner.to_vec();
    data.drain(PS4_GAP);
    let mut out = outer.to_vec();
    out[0xA0..0xA0 + data.len()].copy_from_slice(&data);
    out
}

struct Opened {
    /// The 128 bytes in front of the data, decrypted.
    head: Vec<u8>,
    key2: [u8; 32],
    iv2: [u8; 16],
    data: Vec<u8>,
}

fn open(d: &[u8]) -> Option<Opened> {
    let (_, dsize) = *SIZES.iter().find(|s| s.0 == d.len())?;
    if u32::from_le_bytes(d[..4].try_into().ok()?) != SIG {
        return None;
    }
    let es = u32::from_le_bytes(d[8..12].try_into().ok()?) as usize;
    if es != dsize + 0x80 || 0x20 + es > d.len() {
        return None;
    }
    let mut copy = d[0x20..0x20 + es].to_vec();
    if Md5::digest(&copy)[..] != d[0x10..0x20] {
        return None;
    }
    ctr(&mut copy[..0x80], KEY, IV);
    if &copy[..4] != b"#SAV" {
        return None;
    }
    let at = if copy[5] & 4 != 0 { 0x4C } else { 0x1C };
    let key2: [u8; 32] = copy[at..at + 32].try_into().ok()?;
    let iv2: [u8; 16] = copy[at + 32..at + 48].try_into().ok()?;
    let head = copy[..0x80].to_vec();
    let mut data = copy[0x80..].to_vec();
    ctr(&mut data, &key2, &iv2);
    (data.starts_with(b"#SAV") && data.len() == dsize).then_some(Opened { head, key2, iv2, data })
}

pub fn looks(d: &[u8]) -> bool {
    playstation(d).is_some() || open(d).is_some()
}

fn sum_every_32(b: &[u8]) -> u8 {
    b.iter().step_by(0x20).fold(0u8, |a, &x| a.wrapping_add(x))
}

/// Encrypts edited data with the file's own keys and header; the three sums that depend on the
/// data (header bytes 0x1A, 0x1B and 0x14) and the MD5 are written again. Empty when the result
/// does not read back as the edited data.
fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(o) = open(outer) else { return vec![] };
    if inner == o.data {
        return outer.to_vec();
    }
    if inner.len() != o.data.len() || !inner.starts_with(b"#SAV") {
        return vec![];
    }
    let mut head = o.head.clone();
    head[0x1A] = sum_every_32(inner);
    let mut data = inner.to_vec();
    ctr(&mut data, &o.key2, &o.iv2);
    head[0x1B] = sum_every_32(&data);
    head[0x14] = head[5].wrapping_add(head[0x15..0x1C].iter().fold(0u8, |a, &x| a.wrapping_add(x)));
    let es = o.head.len() + data.len();
    let mut section = head;
    ctr(&mut section, KEY, IV);
    section.extend(&data);
    let mut out = outer.to_vec();
    out[0x20..0x20 + es].copy_from_slice(&section);
    let md5 = Md5::digest(&out[0x20..0x20 + es]);
    out[0x10..0x20].copy_from_slice(&md5);
    match open(&out) {
        Some(back) if back.data == inner => out,
        _ => vec![],
    }
}

/// The names by category letter and id, one `letter<TAB>id<TAB>name` a line.
fn all_names() -> &'static str {
    crate::packed_text!("fmt/xenoverse2_names.txt")
}
const PLACES: usize = 512;
/// One bit for each item id that was ever owned, 64 bytes for each kind.
const OWNED: usize = 848;
/// cap: what one place of the bag holds in the game.
pub const STACK: i64 = 99;
/// Kinds of item: name, letter in `all_names`, first place. The kind's number is its position; the
/// important items (7) are story and key items and aren't shown.
const BAG: [(&str, &str, usize); 9] = [
    ("Tops", "t", 5_136),
    ("Bottoms", "b", 9_232),
    ("Gloves", "g", 13_328),
    ("Shoes", "s", 17_424),
    ("Accessories", "a", 21_520),
    ("Super Souls", "u", 25_616),
    ("Mix items", "m", 29_712),
    ("", "", 0),
    ("Capsules", "c", 37_904),
];
/// Kinds of skill: name, letter in `all_names`, first record.
const SKILLS: [(&str, &str, usize); 4] = [("Super", "0", 46_128), ("Ultimate", "1", 54_320), ("Evasive", "2", 62_512), ("Awoken", "5", 87_088)];
const SKILL_RECORDS: usize = 1024;
/// Presents for one character in Conton City; they belong to that story.
const GIFTS: std::ops::RangeInclusive<u32> = 55..=73;

fn names(letter: &'static str) -> impl Iterator<Item = (u32, &'static str)> {
    all_names().lines().filter_map(move |l| {
        let mut p = l.splitn(3, '\t');
        (p.next()? == letter).then_some(())?;
        Some((p.next()?.parse().ok()?, p.next()?))
    })
}

fn item_id(d: &[u8], at: usize) -> Option<u32> {
    let id = u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?);
    (id != u32::MAX && *d.get(at + 4)? != 255).then_some(id)
}

fn bag(b: &mut Builder, d: &[u8]) {
    for (kind, (title, letter, first)) in BAG.iter().enumerate().filter(|(_, k)| !k.0.is_empty()) {
        let have: Vec<(u32, usize)> = (0..PLACES).filter_map(|i| Some((item_id(d, first + 8 * i)?, first + 8 * i))).collect();
        // A damaged list, or a save laid out another way.
        if have.iter().any(|h| usize::from(d[h.1 + 4]) != kind) {
            continue;
        }
        // The owned marks have room for 512 ids of a kind.
        // Ids grow with every update of the game, so one above all those owned may be unknown to it.
        let newest = have.iter().map(|h| h.0).max().unwrap_or(0);
        for (id, name) in names(letter) {
            let path = [*title, name];
            if let Some(&(_, at)) = have.iter().find(|h| h.0 == id) {
                b.ranged(&path, at + 5, Kind::U8, 1, STACK);
            } else if id <= newest && (id as usize) < PLACES && !(*letter == "m" && GIFTS.contains(&id)) {
                b.missing(&path, Kind::U8, STACK, format!("{kind}|{id}"));
            }
        }
    }
}

fn skills(b: &mut Builder, d: &[u8]) {
    for (title, letter, first) in SKILLS {
        let names: std::collections::HashMap<u32, &str> = names(letter).collect();
        for at in (0..SKILL_RECORDS).map(|i| first + 8 * i) {
            let Some(r) = d.get(at..at + 8) else { return };
            let known = names.get(&u32::from(u16::from_le_bytes([r[6], r[7]])));
            if let (Some(name), 0 | 1, 0, true) = (known, r[0], r[1], letter.parse() == Ok(r[4])) {
                b.tick(&["Skills", title, name], at, Kind::U16, 0);
            }
        }
    }
}

/// Puts new items in the first free places of their kind and notes them as owned.
fn add_items(d: &mut Vec<u8>, chosen: &[(std::sync::Arc<str>, String)]) -> Result<(), String> {
    for (tag, count) in chosen {
        let (kind, id) = tag.split_once('|').ok_or(problem!(NotInGame))?;
        let (kind, id): (usize, u32) = (kind.parse().map_err(|_| problem!(NotInGame))?, id.parse().map_err(|_| problem!(NotInGame))?);
        let count: u8 = count.parse().map_err(|_| "not a count")?;
        if count == 0 {
            continue;
        }
        let first = BAG[kind].2;
        let at = (0..PLACES).map(|i| first + 8 * i).find(|&at| item_id(d, at).is_none()).ok_or(problem!(NoRoom, "The bag has no free place for this kind of item"))?;
        d[at..at + 4].copy_from_slice(&id.to_le_bytes());
        d[at + 4..at + 8].copy_from_slice(&[kind as u8, count, 0, 0]);
        d[OWNED + 64 * kind + id as usize / 8] |= 1 << (id % 8);
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let console = playstation(d);
    let ps4 = console.is_some();
    let data = match console {
        Some(data) => data,
        None => open(d).ok_or(problem!(OtherFile, "not a Dragon Ball Xenoverse 2 save"))?.data,
    };
    let mut b = Builder::new(&data);
    b.ranged(&["Account", "Zeni"], 44, Kind::U32, 0, OPEN);
    b.ranged(&["Account", "TP medals"], 48, Kind::U32, 0, OPEN);
    for i in 0..8 {
        let at = CAC + i * CAC_SIZE;
        let Some(raw) = data.get(at + NAME..at + NAME + 64) else { break };
        let end = raw.iter().position(|c| *c == 0).unwrap_or(raw.len());
        if end == 0 || !raw[..end].iter().all(|c| (32..127).contains(c)) {
            continue;
        }
        let slot = format!("Slot {} - {}", i + 1, String::from_utf8_lossy(&raw[..end]));
        b.ranged(&["Characters", &slot, "Level"], at + LEVEL, Kind::I32, 1, 99);
        b.ranged(&["Characters", &slot, "Experience"], at + LEVEL + 4, Kind::I32, 0, 171_324_100);
        b.ranged(&["Characters", &slot, "Attribute points"], at + LEVEL + 8, Kind::I32, 0, OPEN);
        for (k, s) in ["Health", "Ki", "Basic attack", "Strike supers", "Ki blast supers", "Stamina"].iter().enumerate() {
            b.ranged(&["Characters", &slot, s], at + LEVEL + 12 + 4 * k, Kind::I32, 0, 125);
        }
    }
    bag(&mut b, &data);
    skills(&mut b, &data);
    b.inside(d, if ps4 { put_playstation } else { put });
    let note = if ps4 { crate::i18n::tx("Close the game first.") } else { crate::i18n::tx("Close the game first and edit offline only: the online modes check your account. The encryption and the header sums are redone for you.") };
    Ok(b.finish_with(KIND, Checksum::None, Some(add_items)).with_note(note))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up save of the 1.00 size: the real encryption around zeroed data with two characters.
    fn made(zeni: u32) -> Vec<u8> {
        let (esize, dsize) = SIZES[1];
        let mut data = vec![0u8; dsize];
        data[..4].copy_from_slice(b"#SAV");
        data[5] = 10;
        data[44..48].copy_from_slice(&zeni.to_le_bytes());
        data[48..52].copy_from_slice(&5u32.to_le_bytes());
        for (i, name) in ["Player", "Second"].iter().enumerate() {
            let at = CAC + i * CAC_SIZE;
            data[at + NAME..at + NAME + name.len()].copy_from_slice(name.as_bytes());
            data[at + LEVEL..at + LEVEL + 4].copy_from_slice(&40i32.to_le_bytes());
            data[at + LEVEL + 12..at + LEVEL + 16].copy_from_slice(&80i32.to_le_bytes());
        }
        for (_, _, first) in BAG.iter().filter(|k| !k.0.is_empty()) {
            for i in 0..PLACES {
                data[first + 8 * i..first + 8 * i + 8].copy_from_slice(&[255, 255, 255, 255, 255, 0, 0, 0]);
            }
        }
        // Three regen shards, and Kamehameha not learned yet.
        data[29_712..29_720].copy_from_slice(&[8, 0, 0, 0, 6, 3, 0, 0]);
        for (_, _, first) in SKILLS {
            data[first..first + 8 * SKILL_RECORDS].fill(255);
        }
        data[46_128..46_136].fill(0);
        let mut head: Vec<u8> = (0..0x80u32).map(|i| (i * 37 + 11) as u8).collect();
        head[..4].copy_from_slice(b"#SAV");
        head[5] = 0xE2;
        let key2: [u8; 32] = head[0x1C..0x3C].try_into().unwrap();
        let iv2: [u8; 16] = head[0x3C..0x4C].try_into().unwrap();
        head[0x1A] = sum_every_32(&data);
        ctr(&mut data, &key2, &iv2);
        head[0x1B] = sum_every_32(&data);
        head[0x14] = head[5].wrapping_add(head[0x15..0x1C].iter().fold(0u8, |a, &x| a.wrapping_add(x)));
        ctr(&mut head, KEY, IV);
        let mut out = vec![0u8; esize];
        out[..4].copy_from_slice(&SIG.to_le_bytes());
        out[4..8].copy_from_slice(&(esize as u32).to_le_bytes());
        out[8..12].copy_from_slice(&((dsize + 0x80) as u32).to_le_bytes());
        out[0x20..0xA0].copy_from_slice(&head);
        out[0xA0..0xA0 + dsize].copy_from_slice(&data);
        let md5 = Md5::digest(&out[0x20..0x20 + dsize + 0x80]);
        out[0x10..0x20].copy_from_slice(&md5);
        out
    }

    #[test]
    fn opens_and_edits() {
        let f = made(1234);
        assert!(looks(&f));
        let mut doc = parse(&f).unwrap();
        assert_eq!(doc.view.pointer("/Account/Zeni").unwrap(), 1234);
        assert_eq!(doc.view.pointer("/Characters/Slot 2 - Second/Level").unwrap(), 40);
        assert_eq!(doc.to_bytes().unwrap(), f);
        doc.set("/Account/Zeni", serde_json::Value::from(999_999_999)).unwrap();
        doc.set("/Characters/Slot 1 - Player/Level", serde_json::Value::from(99)).unwrap();
        assert!(doc.set("/Characters/Slot 1 - Player/Ki", serde_json::Value::from(126)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), f.len());
        assert!(looks(&out));
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Account/Zeni").unwrap(), 999_999_999);
        assert_eq!(back.view.pointer("/Characters/Slot 1 - Player/Level").unwrap(), 99);
        assert_eq!(back.view.pointer("/Characters/Slot 2 - Second/Level").unwrap(), 40);
        // The header sums match what the game writes for those bytes.
        let o = open(&out).unwrap();
        assert_eq!(o.head[0x1A], sum_every_32(&o.data));
    }

    #[test]
    fn items_and_skills() {
        let mut doc = parse(&made(1)).unwrap();
        assert_eq!(doc.view.pointer("/Mix items/Regen Shard").unwrap(), 3);
        assert_eq!(doc.view.pointer("/Mix items/Energy Shard").unwrap(), 0);
        assert!(doc.view.pointer("/Mix items/Sushi").is_none(), "newer than the save");
        assert!(doc.set("/Mix items/Regen Shard", serde_json::Value::from(0)).is_err());
        doc.set("/Mix items/Regen Shard", serde_json::Value::from(99)).unwrap();
        doc.set("/Mix items/Energy Shard", serde_json::Value::from(7)).unwrap();
        doc.set("/Skills/Super/Kamehameha", serde_json::Value::Bool(true)).unwrap();
        let out = open(&doc.to_bytes().unwrap()).unwrap().data;
        assert_eq!(out[29_712..29_728], [8, 0, 0, 0, 6, 99, 0, 0, 4, 0, 0, 0, 6, 7, 0, 0]);
        assert_eq!(out[OWNED + 64 * 6], 1 << 4);
        assert_eq!(out[46_128], 1);
        let mut full: Vec<(u32, &str)> = names("t").collect();
        full.dedup_by_key(|n| n.0);
        assert!(full.len() > 400);
    }

    #[test]
    fn damaged_files_are_not_taken() {
        let mut f = made(5);
        f[0x40] ^= 1;
        assert!(!looks(&f));
        assert!(!looks(&[0u8; 723_136]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(100), 30);
    }

    #[test]
    fn a_decrypted_playstation_save_reads_like_the_pc_one() {
        let pc = open(&made(321)).unwrap().data;
        let mut data = pc;
        data.drain(PS4_GAP);
        data.resize(1_220_960, 0);
        let mut f = vec![0u8; PS4_SIZE];
        f[..4].copy_from_slice(&SIG.to_le_bytes());
        f[8..12].copy_from_slice(&(data.len() as u32 + 0x80).to_le_bytes());
        f[0x20..0x24].copy_from_slice(b"#SAV");
        f[0xA0..0xA0 + data.len()].copy_from_slice(&data);
        let mut doc = parse(&f).unwrap();
        assert_eq!(doc.view.pointer("/Account/Zeni").unwrap(), 321);
        assert_eq!(doc.to_bytes().unwrap(), f);
        doc.set("/Account/Zeni", serde_json::Value::from(500)).unwrap();
        doc.set("/Mix items/Regen Shard", serde_json::Value::from(9)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), f.len());
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

}
