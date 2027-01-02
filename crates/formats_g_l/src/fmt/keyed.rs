//! Games that wrap a JSON save in a way of their own, most with a fixed key.
//!
//! - Megabonk (`progression.json`, `stats.json`): base64 of AES-256-CBC (the base64 is its own
//!   layer). Key and IV as published by Megabonk-Save-Decryptor (GuardianN06), up to version
//!   1.0.17.
//! - Eiyuden Chronicle: Hundred Heroes (`UserDataN.dat`): Triple-DES-CBC, the key and IV as
//!   published by Eiyuden-Chronicle-Save-Editor (TheSparda).
//! - Suikoden I & II HD Remaster: `GR_DATA:` then base64 of a 16-byte salt and AES-256-CBC, the
//!   key and IV made from the salt and a password with SHA-256 (as SuikodenSaveDecrypter by
//!   d3xMachina, MIT, does it). The salt is kept, so an unchanged save comes back the same.
//!
//! - Dave the Diver (`GameSave_NN_GD.sav`): each character of the JSON text XORed with the
//!   repeating key `GameData`, then written as UTF-8 (so a name with non-ASCII letters keeps the
//!   key in step with characters, not bytes). Worked out from public saves.
//! - Penariums (`save.sav`): the MD5 of the JSON text in hex, then the text, all of it XORed with
//!   a repeating key of 30 bytes. Worked out from a public save.
//! - Bubble Bobble 4 Friends (`BBSaveData`): the number 8, then each byte of the JSON text XORed
//!   with a repeating key of 12 bytes and written as three digits. Worked out from a public save.
//! - Agent 64: Spies Never Die (`main.save`): base64 of AES-256-CBC, behind a byte order mark. Key and
//!   IV as published by Agent64-Save-Editor (asd9176506911298, MIT).
//! - Punch Club (`save_N.dat`): AES-256-CBC of JSON text in UTF-16. Key and IV as published by
//!   Punch-Club-Save-Editor (EduardoMCF, MIT).
//! - Paper Mario: The Origami King (`data00.bin`): not encrypted; the CRC-32 of the JSON text
//!   follows it as eight hex digits (as PaperMarioTOK by turtle-insect, GPL-3.0, checks it).
//! - Adam's Venture: Origins (`AVAutoSave`): not encrypted, but the JSON text is UTF-16 with zeros
//!   after it up to a fixed size.
//!
//! A cipher is only used when it gives back JSON, so other files are never taken for these.

use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use base64::Engine;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrap {
    Megabonk,
    Eiyuden,
    /// The salt in front of the data.
    Suikoden(Vec<u8>),
    DaveTheDiver,
    Penariums,
    BubbleBobble,
    AdamsVenture,
    Agent64,
    PunchClub,
    OrigamiKing,
}

impl Wrap {
    /// Whether the save is scrambled, and not only followed by zeros or a checksum.
    pub fn hides(&self) -> bool {
        !matches!(self, Wrap::AdamsVenture | Wrap::OrigamiKing)
    }
}

impl Wrap {
    pub fn label(&self) -> &'static str {
        match self {
            Wrap::Megabonk => "Megabonk save encryption (AES)",
            Wrap::Eiyuden => "Eiyuden Chronicle save encryption (Triple-DES)",
            Wrap::Suikoden(_) => "Suikoden I & II HD save encryption (AES)",
            Wrap::DaveTheDiver => "Dave the Diver save encryption (XOR)",
            Wrap::Penariums => "Penariums save encryption (XOR)",
            Wrap::BubbleBobble => "Bubble Bobble 4 Friends save encryption (XOR)",
            Wrap::AdamsVenture => "Adam's Venture save block (UTF-16)",
            Wrap::Agent64 => "Agent 64 save encryption (AES)",
            Wrap::PunchClub => "Punch Club save encryption (AES)",
            Wrap::OrigamiKing => "Paper Mario: The Origami King checksum (CRC-32)",
        }
    }
    pub fn game(&self) -> &'static str {
        match self {
            Wrap::Megabonk => "Megabonk",
            Wrap::Eiyuden => "Eiyuden Chronicle: Hundred Heroes",
            Wrap::Suikoden(_) => "Suikoden I & II HD Remaster",
            Wrap::DaveTheDiver => "Dave the Diver",
            Wrap::Penariums => "Penariums",
            Wrap::BubbleBobble => "Bubble Bobble 4 Friends",
            Wrap::AdamsVenture => "Adam's Venture: Origins",
            Wrap::Agent64 => "Agent 64: Spies Never Die",
            Wrap::PunchClub => "Punch Club",
            Wrap::OrigamiKing => "Paper Mario: The Origami King",
        }
    }
}

const MEGABONK_KEY: [u8; 32] = hex32("D940840D5AE7C7907B092437BC0C5B44AAF70E273E12D0FB4DA2B8C767CC911D");
const MEGABONK_IV: [u8; 16] = hex16("37864EF15C24BC0ACBC60E3978EF1F06");
const AGENT_KEY: [u8; 32] = hex32("F0A317DC89879CEB1DE871618871FA286C779C80E837BE207A14461865276569");
const AGENT_IV: [u8; 16] = hex16("7E314232633344347535463667374838");
const PUNCH_KEY: [u8; 32] = hex32("7bd94f0b1802552d72b81b702570ded1f118af90ad35c413181a11da83ec35d1");
const PUNCH_IV: [u8; 16] = hex16("9240aba102037177e779dd704f207210");
const EIYUDEN_KEY: [u8; 24] = hex24("b3ba76ead29507bad9e68bab87b6e920fe5193bdce92a870");
const EIYUDEN_IV: [u8; 8] = hex8("2f6e9693c9779505");
const SUIKODEN_PASSWORD: &[u8] = b"auDotXSC3fCBCwQk1nQ3aT7Xe1Vk3BmG";
const SUIKODEN_HEAD: &[u8] = b"GR_DATA:";

const fn nib(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        _ => c - b'A' + 10,
    }
}
const fn hexn<const N: usize>(s: &str) -> [u8; N] {
    let b = s.as_bytes();
    let mut out = [0u8; N];
    let mut i = 0;
    while i < N {
        out[i] = nib(b[i * 2]) << 4 | nib(b[i * 2 + 1]);
        i += 1;
    }
    out
}
const fn hex32(s: &str) -> [u8; 32] {
    hexn::<32>(s)
}
const fn hex24(s: &str) -> [u8; 24] {
    hexn::<24>(s)
}
const fn hex16(s: &str) -> [u8; 16] {
    hexn::<16>(s)
}
const fn hex8(s: &str) -> [u8; 8] {
    hexn::<8>(s)
}

fn looks_json(d: &[u8]) -> bool {
    let d = d.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(d);
    let t = d.iter().position(|b| !b.is_ascii_whitespace()).map(|i| &d[i..]).unwrap_or(&[]);
    (t.starts_with(b"{") || t.starts_with(b"[")) && std::str::from_utf8(d).is_ok()
}

/// Whether decrypted data beginning with the block `first` can still pass `looks_json`: false
/// once the block shows something other than `{` or `[` after any byte order mark and white
/// space. (Bytes of the padding that may follow short data are never white space, `{` or `[`,
/// so they can't turn a no into a yes.)
fn may_start_json(first: &[u8]) -> bool {
    let d = first.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(first);
    match d.iter().find(|b| !b.is_ascii_whitespace()) {
        Some(b) => matches!(b, b'{' | b'['),
        None => true,
    }
}

/// Suikoden's key and IV: SHA-256 blocks of (previous block, password, salt), as OpenSSL's
/// EVP_BytesToKey makes them.
fn suikoden_key(salt: &[u8]) -> ([u8; 32], [u8; 16]) {
    let mut out = Vec::with_capacity(64);
    let mut prev: Vec<u8> = vec![];
    while out.len() < 48 {
        let h = Sha256::new().chain_update(&prev).chain_update(SUIKODEN_PASSWORD).chain_update(salt).finalize();
        prev = h.to_vec();
        out.extend_from_slice(&h);
    }
    (out[..32].try_into().unwrap(), out[32..48].try_into().unwrap())
}

fn aes256_dec(key: &[u8; 32], iv: &[u8; 16], d: &[u8]) -> Option<Vec<u8>> {
    cbc::Decryptor::<aes::Aes256>::new(key.into(), iv.into()).decrypt_padded_vec_mut::<Pkcs7>(d).ok()
}
fn aes256_enc(key: &[u8; 32], iv: &[u8; 16], d: &[u8]) -> Vec<u8> {
    cbc::Encryptor::<aes::Aes256>::new(key.into(), iv.into()).encrypt_padded_vec_mut::<Pkcs7>(d)
}

const DAVE_KEY: &[u8; 8] = b"GameData";

/// XORs each character with the key (the same both ways).
fn dave_xor(text: &str) -> String {
    text.chars().enumerate().map(|(i, c)| char::from_u32(c as u32 ^ DAVE_KEY[i % 8] as u32).unwrap_or(c)).collect()
}

const PENARIUMS_KEY: &[u8; 30] = b";niD,cNh[]s48yh<>FUC5ziY$1~N+W";
const BUBBLE_KEY: &[u8; 12] = b"CmPTkM3F9tiF";
const BUBBLE_HEAD: [u8; 4] = [8, 0, 0, 0];
const ADAM_SIZE: usize = 65_536;

fn xor(d: &[u8], key: &[u8]) -> Vec<u8> {
    d.iter().zip(key.iter().cycle()).map(|(b, k)| b ^ k).collect()
}

fn md5_hex(d: &[u8]) -> String {
    md5::Md5::digest(d).iter().map(|b| format!("{b:02x}")).collect()
}

fn open_penariums(d: &[u8]) -> Option<Vec<u8>> {
    if d.get(32)? ^ PENARIUMS_KEY[2] != b'{' {
        return None;
    }
    let mut plain = xor(d, PENARIUMS_KEY);
    let text = plain.split_off(32);
    (md5_hex(&text).as_bytes() == plain && looks_json(&text)).then_some(text)
}

fn open_bubble(d: &[u8]) -> Option<Vec<u8>> {
    let digits = d.strip_prefix(&BUBBLE_HEAD)?;
    if digits.is_empty() || digits.len() % 3 != 0 || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let bytes: Option<Vec<u8>> = digits.chunks(3).map(|c| std::str::from_utf8(c).ok()?.parse().ok()).collect();
    Some(xor(&bytes?, BUBBLE_KEY)).filter(|p| looks_json(p))
}

fn open_agent(text: &[u8]) -> Option<Vec<u8>> {
    // 24 letters hold the first block and two bytes more, enough to see the brace.
    if text.len() < 24 || text.len() % 4 != 0 || !text[..24].iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/')) {
        return None;
    }
    let head = base64::engine::general_purpose::STANDARD.decode(&text[..24]).ok()?;
    if first_block(&AGENT_KEY, &AGENT_IV, &head)?[0] != b'{' {
        return None;
    }
    aes256_dec(&AGENT_KEY, &AGENT_IV, &base64::engine::general_purpose::STANDARD.decode(text).ok()?).filter(|p| looks_json(p))
}

fn open_punch(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() < 32 || d.len() % 16 != 0 || !first_block(&PUNCH_KEY, &PUNCH_IV, d)?.starts_with(b"{\0\"\0") {
        return None;
    }
    let raw = aes256_dec(&PUNCH_KEY, &PUNCH_IV, d)?;
    let units: Vec<u16> = raw.chunks(2).map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect();
    let text = String::from_utf16(&units).ok()?.into_bytes();
    (raw.len() % 2 == 0 && looks_json(&text)).then_some(text)
}

fn first_block(key: &[u8; 32], iv: &[u8; 16], d: &[u8]) -> Option<[u8; 16]> {
    let mut first: [u8; 16] = d.get(..16)?.try_into().ok()?;
    cbc::Decryptor::<aes::Aes256>::new(key.into(), iv.into()).decrypt_block_mut((&mut first).into());
    Some(first)
}

fn open_origami(d: &[u8]) -> Option<Vec<u8>> {
    if !d.starts_with(b"{") {
        return None;
    }
    let (text, sum) = d.split_at(d.len().checked_sub(8)?);
    (text.ends_with(b"}") && sum == format!("{:08x}", super::crc32(text)).as_bytes() && looks_json(text)).then(|| text.to_vec())
}

fn open_adam(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() != ADAM_SIZE || !d.starts_with(b"{\0\"\0") {
        return None;
    }
    let units: Vec<u16> = d.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let end = units.iter().position(|u| *u == 0)?;
    if units[end..].iter().any(|u| *u != 0) {
        return None;
    }
    let text = String::from_utf16(&units[..end]).ok()?.into_bytes();
    serde_json::from_slice::<serde_json::Value>(&text).is_ok().then_some(text)
}

pub fn open(d: &[u8]) -> Option<(Wrap, Vec<u8>)> {
    for (w, plain) in [(Wrap::Penariums, open_penariums(d)), (Wrap::BubbleBobble, open_bubble(d)), (Wrap::AdamsVenture, open_adam(d)), (Wrap::Agent64, open_agent(d)), (Wrap::PunchClub, open_punch(d)), (Wrap::OrigamiKing, open_origami(d))] {
        if let Some(plain) = plain {
            return Some((w, plain));
        }
    }
    if d.len() > 2 && d[0] ^ DAVE_KEY[0] == b'{' && d[1] ^ DAVE_KEY[1] == b'"' {
        let text = std::str::from_utf8(d).ok()?;
        let plain = dave_xor(text).into_bytes();
        if looks_json(&plain) && serde_json::from_slice::<serde_json::Value>(&plain).is_ok() {
            return Some((Wrap::DaveTheDiver, plain));
        }
    }
    if let Some(rest) = d.strip_prefix(SUIKODEN_HEAD) {
        let text: Vec<u8> = rest.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
        let raw = base64::engine::general_purpose::STANDARD.decode(text).ok()?;
        if raw.len() < 32 || (raw.len() - 16) % 16 != 0 {
            return None;
        }
        let (key, iv) = suikoden_key(&raw[..16]);
        let plain = aes256_dec(&key, &iv, &raw[16..])?;
        return looks_json(&plain).then(|| (Wrap::Suikoden(raw[..16].to_vec()), plain));
    }
    // The first block alone tells whether the text can start like JSON, before the whole file
    // is decrypted (these two are tried on every file of a fitting size).
    if d.len() >= 16 && d.len() % 16 == 0 {
        let mut first = [0u8; 16];
        first.copy_from_slice(&d[..16]);
        cbc::Decryptor::<aes::Aes256>::new(&MEGABONK_KEY.into(), &MEGABONK_IV.into()).decrypt_block_mut((&mut first).into());
        if may_start_json(&first) {
            if let Some(p) = aes256_dec(&MEGABONK_KEY, &MEGABONK_IV, d).filter(|p| looks_json(p)) {
                return Some((Wrap::Megabonk, p));
            }
        }
    }
    if d.len() >= 8 && d.len() % 8 == 0 {
        let mut first = [0u8; 8];
        first.copy_from_slice(&d[..8]);
        cbc::Decryptor::<des::TdesEde3>::new(&EIYUDEN_KEY.into(), &EIYUDEN_IV.into()).decrypt_block_mut((&mut first).into());
        if may_start_json(&first) {
            let p = cbc::Decryptor::<des::TdesEde3>::new(&EIYUDEN_KEY.into(), &EIYUDEN_IV.into()).decrypt_padded_vec_mut::<Pkcs7>(d).ok();
            if let Some(p) = p.filter(|p| looks_json(p)) {
                return Some((Wrap::Eiyuden, p));
            }
        }
    }
    None
}

pub fn close(w: &Wrap, plain: &[u8]) -> Vec<u8> {
    match w {
        Wrap::DaveTheDiver => dave_xor(&String::from_utf8_lossy(plain)).into_bytes(),
        Wrap::Penariums => xor(&[md5_hex(plain).as_bytes(), plain].concat(), PENARIUMS_KEY),
        Wrap::BubbleBobble => {
            let digits: String = xor(plain, BUBBLE_KEY).iter().map(|b| format!("{b:03}")).collect();
            [&BUBBLE_HEAD[..], digits.as_bytes()].concat()
        }
        Wrap::AdamsVenture => {
            let mut out: Vec<u8> = String::from_utf8_lossy(plain).encode_utf16().flat_map(u16::to_le_bytes).collect();
            out.resize(out.len().max(ADAM_SIZE), 0);
            out
        }
        Wrap::Agent64 => base64::engine::general_purpose::STANDARD.encode(aes256_enc(&AGENT_KEY, &AGENT_IV, plain)).into_bytes(),
        Wrap::PunchClub => {
            let units: Vec<u8> = String::from_utf8_lossy(plain).encode_utf16().flat_map(u16::to_le_bytes).collect();
            aes256_enc(&PUNCH_KEY, &PUNCH_IV, &units)
        }
        Wrap::OrigamiKing => [plain, format!("{:08x}", super::crc32(plain)).as_bytes()].concat(),
        Wrap::Megabonk => aes256_enc(&MEGABONK_KEY, &MEGABONK_IV, plain),
        Wrap::Eiyuden => cbc::Encryptor::<des::TdesEde3>::new(&EIYUDEN_KEY.into(), &EIYUDEN_IV.into()).encrypt_padded_vec_mut::<Pkcs7>(plain),
        Wrap::Suikoden(salt) => {
            let (key, iv) = suikoden_key(salt);
            let mut raw = salt.clone();
            raw.extend(aes256_enc(&key, &iv, plain));
            [SUIKODEN_HEAD, base64::engine::general_purpose::STANDARD.encode(raw).as_bytes()].concat()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let json = br#"{"gold": 123, "name": "x"}"#;
        for w in [Wrap::Megabonk, Wrap::Eiyuden, Wrap::Suikoden(vec![7; 16]), Wrap::DaveTheDiver, Wrap::Penariums, Wrap::BubbleBobble, Wrap::AdamsVenture, Wrap::Agent64, Wrap::PunchClub, Wrap::OrigamiKing] {
            let enc = close(&w, json);
            let (w2, plain) = open(&enc).unwrap();
            assert_eq!(w2, w);
            assert_eq!(plain, json);
            assert_eq!(close(&w2, &plain), enc);
        }
        assert!(open(&[0u8; 64]).is_none());
    }

    #[test]
    fn suikoden_key_matches_openssl_layout() {
        // D1 = SHA-256(password || salt); the key is D1, the IV the first half of D2.
        let salt = [1u8; 16];
        let d1 = Sha256::new().chain_update(SUIKODEN_PASSWORD).chain_update(salt).finalize();
        let d2 = Sha256::new().chain_update(d1).chain_update(SUIKODEN_PASSWORD).chain_update(salt).finalize();
        let (k, iv) = suikoden_key(&salt);
        assert_eq!(&k[..], &d1[..]);
        assert_eq!(&iv[..], &d2[..16]);
    }
}
