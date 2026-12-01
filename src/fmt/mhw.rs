//! Monster Hunter: World saves (`SAVEDATA1000`, no extension).
//!
//! The whole file is Blowfish-ECB with a fixed key, read with little-endian 32-bit halves
//! (the same as swapping the bytes of every word around a big-endian Blowfish), and signed
//! with SHA-1 of everything after the first 64 bytes, stored at bytes 12..32 with every word
//! byte-swapped. Saves from before Iceborne are 9,438,432 bytes; every save the game has
//! written since Iceborne (with or without the expansion) is 11,284,704 bytes and adds a
//! second layer: four regions (a settings block and the three hunter slots) are each
//! encrypted with AES-128 under 32 keys derived from a 512-byte checksum that follows the
//! region.
//!
//! Ported with credit: the outer Blowfish layer and the SHA-1 signature from MHW-Save-Editor
//! by AsteriskAmpersand and contributors (GPL-3.0); the Iceborne region layer, its checksum
//! and its constant tables (`data/mhw_crypto_tables.bin`) from MHW Save Guard by XiaoLan9999
//! (GPL-3.0), which credits the research of EnderHDMC and LEGENDFF. Item names are from
//! mhw-save-editor by Emanem (GPL-3.0).
//!
//! The screen edits zenny, research points and the counts in the item, ammo, material and
//! decoration boxes. Everything is patched in the decrypted bytes and encrypted again, so a
//! save written without changes is the same file.

use crate::tree::{int_in, Backend, TreeDoc};
use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use blowfish::cipher::generic_array::GenericArray;
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::sync::OnceLock;

const KEY: &[u8] = b"xieZjoe#P2134-3zmaghgpqoe0z8$3azeq";
const BASE_SIZE: usize = 9_438_432;
const IB_SIZE: usize = 11_284_704;

/// Iceborne regions: (offset, length, slot number used by the checksum).
const REGIONS: [(usize, usize, usize); 4] = [(0x70, 0xDA50, 3), (0x3010D8, 0x2098C0, 0), (0x50AB98, 0x2098C0, 1), (0x714658, 0x2098C0, 2)];
const IB_SLOT: usize = 0x3010D8;
const IB_SLOT_SIZE: usize = 0x209AC0;
const BASE_SLOT: usize = 0x3004DC;
const BASE_SLOT_SIZE: usize = 0xF6110;
const STEAM_ID: usize = 0x28;
const MAX_MONEY: i128 = 99_999_999;
const MAX_BOX: i128 = 9999;

fn bf() -> blowfish::BlowfishLE {
    blowfish::BlowfishLE::new_from_slice(KEY).expect("fixed key length is valid")
}

fn blowfish_all(d: &mut [u8], encrypt: bool) {
    let c = bf();
    for b in d.chunks_exact_mut(8) {
        let b = GenericArray::from_mut_slice(b);
        if encrypt {
            c.encrypt_block(b)
        } else {
            c.decrypt_block(b)
        }
    }
}

fn u32_at(d: &[u8], o: usize) -> u32 {
    d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn sha_field(d: &[u8]) -> [u8; 20] {
    let h = Sha1::digest(&d[64..]);
    let mut out = [0u8; 20];
    out.copy_from_slice(&h);
    for w in out.chunks_exact_mut(4) {
        w.reverse();
    }
    out
}

/// The decrypted header: version word 1, then the date stamp 2017-05-19 and the header size.
fn header_ok(d: &[u8]) -> bool {
    u32_at(d, 0) == 1 && u32_at(d, 4) == 0x2017_0519 && u32_at(d, 8) == 0x20
}

/// Right size, and the first block decrypts to the save header.
pub fn looks(d: &[u8]) -> bool {
    if d.len() != BASE_SIZE && d.len() != IB_SIZE {
        return false;
    }
    let mut head = [0u8; 16];
    head.copy_from_slice(&d[..16]);
    blowfish_all(&mut head, false);
    header_ok(&head)
}

// ---- Iceborne region layer ----

struct Tables {
    ints: Vec<u32>,
    floats: Vec<f32>,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let raw: &[u8] = include_bytes!("data/mhw_crypto_tables.bin");
        let body = &raw[8..];
        let ints = (0..4096).map(|i| u32_at(body, i * 4)).collect();
        let floats = (0..4096).map(|i| f32::from_bits(u32_at(body, 16384 + i * 4))).collect();
        Tables { ints, floats }
    })
}

static CRC_TABLE: OnceLock<[u32; 256]> = OnceLock::new();

/// CRC-32 (reflected, 0xEDB88320) with no inversion at the start or the end.
fn crc(init: u32, data: &[u8]) -> u32 {
    let t = CRC_TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut v = i as u32;
            for _ in 0..8 {
                v = if v & 1 != 0 { (v >> 1) ^ 0xEDB8_8320 } else { v >> 1 };
            }
            *e = v;
        }
        t
    });
    data.iter().fold(init, |v, &b| (v >> 8) ^ t[((v ^ b as u32) & 0xFF) as usize])
}

fn crc_words(init: u32, w: &[u32]) -> u32 {
    let bytes: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
    crc(init, &bytes)
}

fn byte_sum(x: u32) -> u32 {
    x.to_le_bytes().iter().map(|&b| b as u32).sum()
}

/// The 512-byte checksum stored after a region, computed from the region's plain bytes.
fn region_checksum(d: &[u8], offset: usize, length: usize, slot: usize) -> [u8; 0x200] {
    const C: [u32; 4] = [0x5501_2174, 0x09FA_3690, 0x4F5A_E762, 0xA37A_55D7];
    const G: [u32; 8] = [0x2EA1_0CEB, 0x204D_E35E, 0x4BF0_CF23, 0x72B4_01FD, 0x5CDD_1F19, 0x681B_A6CF, 0x0626_B4CA, 0x7C8B_3AF0];
    let t = tables();
    let len8 = (length >> 3) as i64;
    let sc: Vec<u32> = (0..8).map(|i| G[i] ^ C[((-(slot as i64) - i as i64 - 1).rem_euclid(4)) as usize]).collect();
    let mut ends = [0i64; 8];
    for i in 0..7 {
        let ti = (sc[i].wrapping_add(t.ints[(sc[i] & 0xFFF) as usize]) & 0xFFF) as usize;
        let delta = ((t.floats[ti] - 0.5f32) * len8 as f32) as i64;
        ends[i] = delta + (i as i64 + 1) * len8;
    }
    ends[7] = length as i64;
    let mut parts = [0u32; 8];
    let mut cur = offset;
    let mut init = sc[0];
    let mut prev_end = 0i64;
    for i in 0..8 {
        let n = (ends[i] - prev_end).max(0) as usize;
        let end = (cur + n).min(d.len());
        parts[i] = crc(init, &d[cur.min(end)..end]);
        cur = end;
        prev_end = ends[i];
        if i < 7 {
            init = parts[i] ^ sc[i + 1];
        }
    }
    let mut lookup = [0u32; 8];
    for i in 0..7 {
        lookup[i] = sc[i] ^ parts[i] ^ parts[7];
    }
    lookup[7] = sc[7] ^ parts[7];
    let mut next = crc_words(crc_words(0xA37A_55D7 ^ C[3 - slot], &sc), &parts);
    let jump = byte_sum(next);
    let mut out = [0u8; 0x200];
    for w in out.chunks_exact_mut(4) {
        let ci = (next & 0xFFF) as usize;
        next = next.wrapping_add(jump + 1) & 0xFFF;
        let ic = t.ints[ci];
        let mut v = ic ^ lookup[(ic.wrapping_add(slot as u32) & 7) as usize];
        if ic & 7 == 1 {
            v ^= 0x0BD7_5F29;
        }
        w.copy_from_slice(&v.to_le_bytes());
    }
    out
}

fn salt(key_salt: u32) -> [u8; 0x200] {
    let t = tables();
    let k = key_salt ^ 0x4BF0_CF23;
    let step = byte_sum(key_salt) + 1;
    let mut pos = 0x5D7u32;
    let mut out = [0u8; 0x200];
    for w in out.chunks_exact_mut(4) {
        let mut v = t.ints[(pos & 0xFFF) as usize] ^ k;
        if v & 7 == 1 {
            v ^= 0x0BD7_5F29;
        }
        w.copy_from_slice(&v.to_le_bytes());
        pos = pos.wrapping_add(step);
    }
    out
}

fn key_ends(key_salt: u32, length: usize) -> [usize; 32] {
    let t = tables();
    let avg = (length >> 5) as i64;
    let mut expected = avg;
    let mut ends = [0usize; 32];
    for (i, e) in ends.iter_mut().enumerate().take(31) {
        let v = t.ints[((key_salt.wrapping_add(i as u32) & 0xFFF) ^ 0x5D7) as usize];
        let var = t.floats[((v & 0xFFF) ^ 0x885) as usize] - 0.5f32;
        let delta = (var * avg as f32) as i64;
        *e = ((delta + expected + 0xF) as u64 & 0xFFFF_FFF0) as usize;
        expected += avg;
    }
    ends[31] = length;
    ends
}

/// Decrypts (or encrypts) one region in place. The checksum after the region seeds the keys.
fn region_crypt(d: &mut [u8], offset: usize, length: usize, encrypt: bool, checksum: &[u8; 0x200]) {
    const MASKS: [u32; 4] = [0x5A8B_79A9, 0x3461_6F90, 0xC4C6_38DF, 0x94FB_64E8];
    let key_salt = crc(0xA37A_55D7, checksum);
    let s = salt(key_salt);
    let ends = key_ends(key_salt, length);
    let mut pos = offset;
    let x = |d: &mut [u8], at: usize, so: usize| d[at] ^= s[so & 0x1FF];
    for (ki, &end) in ends.iter().enumerate() {
        let enc = u32_at(&s, ki * 4);
        let key: Vec<u8> = MASKS.iter().flat_map(|m| (enc ^ m ^ key_salt).to_le_bytes()).collect();
        let cipher = aes::Aes128::new_from_slice(&key).expect("16-byte key");
        let mut so = 0usize;
        while pos < offset + end && pos + 16 <= d.len() {
            let br = if s[so & 0x1FF] & 1 == 0 { 4 } else { 0 };
            let first: [(usize, usize); 8] = [(br, 0), (br + 1, 1), (br + 2, 2), (br + 3, 3), (br + 8, 4), (br + 9, 5), (br + 10, 6), (br + 11, 7)];
            let second: [(usize, usize); 8] = [(4 - br, 8), (5 - br, 9), (6 - br, 10), (7 - br, 11), (12 - br, 12), (13 - br, 13), (14 - br, 14), (15 - br, 15)];
            let (pre, post) = if encrypt { (first, second) } else { (second, first) };
            for (r, sr) in pre {
                x(d, pos + r, so + sr);
            }
            let b = GenericArray::from_mut_slice(&mut d[pos..pos + 16]);
            if encrypt {
                cipher.encrypt_block(b)
            } else {
                cipher.decrypt_block(b)
            }
            for (r, sr) in post {
                x(d, pos + r, so + sr);
            }
            so += 4;
            pos += 16;
        }
    }
}

/// The whole file decrypted (both layers), checked against its signatures.
pub fn decrypt(raw: &[u8]) -> Result<Vec<u8>, String> {
    if !looks(raw) {
        return Err("not a Monster Hunter: World save".into());
    }
    let mut d = raw.to_vec();
    blowfish_all(&mut d, false);
    if d[12..32] != sha_field(&d) {
        return Err("the save's SHA-1 signature doesn't match (damaged file?)".into());
    }
    if d.len() == IB_SIZE {
        for (off, len, slot) in REGIONS {
            let mut ck = [0u8; 0x200];
            ck.copy_from_slice(&d[off + len..off + len + 0x200]);
            region_crypt(&mut d, off, len, false, &ck);
            if region_checksum(&d, off, len, slot) != ck {
                return Err("a save region's checksum doesn't match after decrypting".into());
            }
        }
    }
    Ok(d)
}

/// Encrypts plain save bytes again: region checksums, regions, SHA-1, Blowfish.
pub fn encrypt(plain: &[u8]) -> Result<Vec<u8>, String> {
    if (plain.len() != BASE_SIZE && plain.len() != IB_SIZE) || !header_ok(plain) {
        return Err("not a decrypted Monster Hunter: World save".into());
    }
    let mut d = plain.to_vec();
    if d.len() == IB_SIZE {
        for (off, len, slot) in REGIONS {
            let ck = region_checksum(&d, off, len, slot);
            d[off + len..off + len + 0x200].copy_from_slice(&ck);
            region_crypt(&mut d, off, len, true, &ck);
        }
    }
    let sig = sha_field(&d);
    d[12..32].copy_from_slice(&sig);
    blowfish_all(&mut d, true);
    Ok(d)
}

// ---- tree ----

fn names() -> &'static HashMap<u32, &'static str> {
    static N: OnceLock<HashMap<u32, &'static str>> = OnceLock::new();
    N.get_or_init(|| {
        include_str!("data/mhw_items.tsv")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let (id, name) = l.split_once('\t')?;
                Some((id.parse().ok()?, name))
            })
            .collect()
    })
}

#[derive(Clone, Copy, Debug)]
enum Field {
    Money,
    Count,
}

#[derive(Clone, Debug)]
struct MhwBackend {
    raw: Vec<u8>,
    plain: Vec<u8>,
    leaves: Vec<(usize, Field)>,
}

impl Backend for MhwBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.clone());
        }
        let mut d = self.plain.clone();
        for (id, v) in changes {
            self.check(*id, v)?;
            let (off, f) = *self.leaves.get(*id).ok_or("couldn't locate an edited value")?;
            let (lo, hi) = range(f);
            let n = int_in(v, lo, hi, "this number")? as u32;
            d[off..off + 4].copy_from_slice(&n.to_le_bytes());
        }
        encrypt(&d)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let (_, f) = *self.leaves.get(leaf).ok_or("missing value")?;
        let (lo, hi) = range(f);
        int_in(v, lo, hi, "this number").map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn range(f: Field) -> (i128, i128) {
    match f {
        Field::Money => (0, MAX_MONEY),
        // A stack the box holds; 0 would leave an id with nothing, so the least is 1.
        Field::Count => (1, MAX_BOX),
    }
}

struct Build<'a> {
    d: &'a [u8],
    editable: HashMap<String, usize>,
    leaves: Vec<(usize, Field)>,
}

impl Build<'_> {
    fn num(&mut self, o: &mut Map<String, Value>, ptr: &str, key: &str, off: usize, edit: Option<Field>) {
        o.insert(key.into(), json!(u32_at(self.d, off)));
        if let Some(f) = edit {
            self.editable.insert(crate::tree::child(ptr, key), self.leaves.len());
            self.leaves.push((off, f));
        }
    }

    /// `count` (id, amount) pairs at `off`; only the filled ones are listed.
    fn items(&mut self, o: &mut Map<String, Value>, ptr: &str, key: &str, off: usize, count: usize, edit: bool) {
        let mut arr = vec![];
        let base = crate::tree::child(ptr, key);
        for i in 0..count {
            let at = off + i * 8;
            let (id, n) = (u32_at(self.d, at), u32_at(self.d, at + 4));
            if id == 0 || n == 0 {
                continue;
            }
            let item = names().get(&id).map_or_else(|| json!(id.to_string()), |s| json!(s));
            if edit {
                self.editable.insert(format!("{base}/{}/Count", arr.len()), self.leaves.len());
                self.leaves.push((at + 4, Field::Count));
            }
            arr.push(json!({"Item": item, "Id": id, "Count": n}));
        }
        if !arr.is_empty() {
            o.insert(key.into(), Value::Array(arr));
        }
    }
}

fn name_at(d: &[u8], off: usize) -> String {
    let b = &d[off..off + 64];
    let end = b.iter().position(|&c| c == 0).unwrap_or(64);
    String::from_utf8_lossy(&b[..end]).into_owned()
}

pub fn parse(raw: &[u8]) -> Result<TreeDoc, String> {
    let d = decrypt(raw)?;
    let ib = d.len() == IB_SIZE;
    let mut b = Build { d: &d, editable: HashMap::new(), leaves: vec![] };
    let mut hunters = vec![];
    for n in 0..3 {
        let ptr = format!("/Hunters/{n}");
        let mut o = Map::new();
        o.insert("Slot".into(), json!(n + 1));
        // (name, hunter rank, master rank, zenny, research points, HR points, MR points, play time)
        let (s, f): (usize, [Option<usize>; 8]) = if ib {
            let s = IB_SLOT + n * IB_SLOT_SIZE;
            (s, [Some(4), Some(68), Some(72), Some(76), Some(80), Some(84), Some(88), Some(92)])
        } else {
            let s = BASE_SLOT + n * BASE_SLOT_SIZE;
            (s, [Some(0), Some(64), None, Some(68), Some(72), Some(76), None, Some(80)])
        };
        let name = name_at(&d, s + f[0].unwrap_or(0));
        let empty = name.is_empty() && u32_at(&d, s + f[1].unwrap_or(0)) == 0;
        if empty {
            // An unused slot: only its number, so the screen leaves its panels out.
            hunters.push(Value::Object(o));
            continue;
        }
        o.insert("Name".into(), json!(name));
        let rows: [(&str, Option<usize>, Option<Field>); 7] = [
            ("Hunter rank", f[1], None),
            ("Master rank", f[2], None),
            ("Zenny", f[3], Some(Field::Money)),
            ("Research points", f[4], Some(Field::Money)),
            ("HR points", f[5], None),
            ("MR points", f[6], None),
            ("Play time (seconds)", f[7], None),
        ];
        for (k, off, edit) in rows {
            if let Some(off) = off {
                b.num(&mut o, &ptr, k, s + off, edit);
            }
        }
        // (pouch, ammo pouch, item box, ammo box, material box, decoration box): offset, slots
        let lists: [(&str, usize, usize, bool); 6] = if ib {
            let p = s + 0x116098;
            let st = s + 0x116300;
            [
                ("Item pouch", p, 24, false),
                ("Ammo pouch", p + 24 * 8, 16, false),
                ("Item box", st, 200, true),
                ("Ammo box", st + 200 * 8, 200, true),
                ("Material box", st + 400 * 8, 1250, true),
                ("Decoration box", st + 1650 * 8, 500, true),
            ]
        } else {
            [
                ("Item pouch", s + 0xa2c79, 24, false),
                ("Ammo pouch", s + 0xa2d39, 16, false),
                ("Item box", s + 0xa2ed9, 200, true),
                ("Ammo box", s + 0xa3519, 200, true),
                ("Material box", s + 0xa3b59, 800, true),
                ("Decoration box", s + 0xa5459, 200, true),
            ]
        };
        for (k, off, count, edit) in lists {
            b.items(&mut o, &ptr, k, off, count, edit);
        }
        hunters.push(Value::Object(o));
    }
    let mut root = Map::new();
    root.insert("Format".into(), json!(if ib { "Iceborne (since 2019)" } else { "Before Iceborne" }));
    root.insert("Steam ID".into(), json!(u64::from_le_bytes(d[STEAM_ID..STEAM_ID + 8].try_into().unwrap_or([0; 8])).to_string()));
    root.insert("Hunters".into(), Value::Array(hunters));
    let Build { editable, leaves, .. } = b;
    let backend = MhwBackend { raw: raw.to_vec(), plain: d, leaves };
    Ok(TreeDoc::new(Value::Object(root), editable, "Monster Hunter: World save", Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up plain save: header, a hunter in slot 1 with a few stacks, signatures added
    /// by `encrypt`.
    fn plain(size: usize) -> Vec<u8> {
        let mut d = vec![0u8; size];
        d[0..4].copy_from_slice(&1u32.to_le_bytes());
        d[4..8].copy_from_slice(&0x2017_0519u32.to_le_bytes());
        d[8..12].copy_from_slice(&0x20u32.to_le_bytes());
        d[STEAM_ID..STEAM_ID + 8].copy_from_slice(&76561190000000001u64.to_le_bytes());
        let (name, hr, zenny, rp, items) = if size == IB_SIZE {
            let s = IB_SLOT;
            (s + 4, s + 68, s + 76, s + 80, s + 0x116300)
        } else {
            let s = BASE_SLOT;
            (s, s + 64, s + 68, s + 72, s + 0xa2ed9)
        };
        d[name..name + 6].copy_from_slice(b"Player");
        d[hr..hr + 4].copy_from_slice(&49u32.to_le_bytes());
        d[zenny..zenny + 4].copy_from_slice(&123_456u32.to_le_bytes());
        d[rp..rp + 4].copy_from_slice(&7_890u32.to_le_bytes());
        // Potion x10, then an unknown id x3
        d[items..items + 4].copy_from_slice(&1u32.to_le_bytes());
        d[items + 4..items + 8].copy_from_slice(&10u32.to_le_bytes());
        d[items + 8..items + 12].copy_from_slice(&5000u32.to_le_bytes());
        d[items + 12..items + 16].copy_from_slice(&3u32.to_le_bytes());
        d
    }

    fn check(size: usize) {
        let enc = encrypt(&plain(size)).unwrap();
        assert!(looks(&enc));
        let mut doc = parse(&enc).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), enc);
        let v = &doc.view;
        assert_eq!(v.pointer("/Hunters/0/Name").unwrap(), "Player");
        assert_eq!(v.pointer("/Hunters/0/Zenny").unwrap(), 123_456);
        assert_eq!(v.pointer("/Hunters/0/Item box/0/Item").unwrap(), "Potion");
        assert_eq!(v.pointer("/Hunters/0/Item box/1/Item").unwrap(), "5000");
        assert!(v.pointer("/Hunters/1/Zenny").is_none());
        assert!(!doc.editable.contains_key("/Hunters/0/Hunter rank") && !doc.editable.contains_key("/Hunters/0/Item pouch/0/Count"));
        assert!(doc.set("/Hunters/0/Zenny", json!(100_000_000)).is_err());
        assert!(doc.set("/Hunters/0/Item box/0/Count", json!(0)).is_err());
        doc.set("/Hunters/0/Zenny", json!(99_999_999)).unwrap();
        doc.set("/Hunters/0/Research points", json!(1)).unwrap();
        doc.set("/Hunters/0/Item box/0/Count", json!(9999)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), size);
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Hunters/0/Zenny").unwrap(), 99_999_999);
        assert_eq!(back.view.pointer("/Hunters/0/Research points").unwrap(), 1);
        assert_eq!(back.view.pointer("/Hunters/0/Item box/0/Count").unwrap(), 9999);
        assert_eq!(back.view.pointer("/Hunters/0/Item box/1/Count").unwrap(), 3);
    }

    #[test]
    fn iceborne_round_trip_and_edit() {
        check(IB_SIZE);
    }

    #[test]
    fn base_game_round_trip_and_edit() {
        check(BASE_SIZE);
    }

    #[test]
    fn damaged_or_other_files_are_refused() {
        let mut enc = encrypt(&plain(BASE_SIZE)).unwrap();
        enc[5000] ^= 1;
        assert!(parse(&enc).is_err());
        assert!(!looks(&vec![0u8; BASE_SIZE]));
        assert!(!looks(b"short"));
    }

    #[test]
    fn region_layer_is_reversible() {
        let mut d = plain(IB_SIZE);
        let (off, len, slot) = REGIONS[1];
        let before = d.clone();
        let ck = region_checksum(&d, off, len, slot);
        region_crypt(&mut d, off, len, true, &ck);
        assert_ne!(d[off..off + 64], before[off..off + 64]);
        region_crypt(&mut d, off, len, false, &ck);
        assert_eq!(d, before);
    }

    /// Checks a real save: `MHW_SAVE=<path> cargo test --lib mhw::tests::real_save -- --ignored`.
    #[test]
    #[ignore]
    fn real_save() {
        let Ok(p) = std::env::var("MHW_SAVE") else { return };
        let raw = std::fs::read(p).unwrap();
        let plain = decrypt(&raw).unwrap();
        assert_eq!(encrypt(&plain).unwrap(), raw, "full re-encryption differs");
        let mut doc = parse(&raw).unwrap();
        println!("{}", serde_json::to_string(&doc.view).unwrap().chars().take(3000).collect::<String>());
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Hunters/0/Zenny", json!(4321)).unwrap();
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Hunters/0/Zenny").unwrap(), 4321);
    }
}
