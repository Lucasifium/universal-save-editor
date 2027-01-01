//! Kingdom Hearts III (PC): the save container.
//!
//! The save (it starts with `S@vE`, its size at 4, a CRC-32 of `0x10..0x10+size` at 0x0C) is
//! encrypted with AES-256-ECB under a key made from the owner's account id (the SteamID64, or
//! `1638` for every Epic Games Store copy), followed by `0x08` and the MD5 of `0..size+16` of
//! the plain save. The account is found from the folder the save is in. On save the CRC and the
//! MD5 are worked out again.
//!
//! Ported from kh3-save-editor (thirteenth-order), GPL-3.0.

use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use md5::{Digest, Md5};
use super::bytes::le32;
use super::crc32;

pub const MAGIC: &[u8; 4] = b"S@vE";
const TRAILER: usize = 17;
const KEY_MASK: &[u8; 32] = b"hN96q4X9f%BCURBV&pMT4kcvqTMhHYD&";
const KEY_INDEX: &[u8] = b"ABCDE!#$%&FGHIJ012345KLMNOPqrstuvwxyzQRSTUVWXYZ6789abcdefgh},.<>ijklmnop()=~|-^+*;:[]{/?_@";
/// Every Epic Games Store copy uses this account id.
pub const EPIC: &str = "1638";

/// Munny: the balance, and the earned and spent totals it must stay equal to the difference of.
pub const MUNNY: usize = 0x28;
pub const MUNNY_EARNED: usize = 0x840;
#[cfg(test)]
pub const MUNNY_SPENT: usize = 0x844;

pub fn key(account: &str) -> [u8; 32] {
    let a = account.as_bytes();
    let mut k = [0u8; 32];
    for (i, b) in k.iter_mut().enumerate() {
        *b = KEY_INDEX[((KEY_MASK[i] ^ a[(i + 1) % a.len()]) % 0x5A) as usize];
    }
    k
}

fn size(plain: &[u8]) -> usize {
    u32::from_le_bytes(plain[4..8].try_into().unwrap()) as usize
}

/// Sets the CRC at 0x0C.
pub fn reseal(plain: &mut [u8]) -> Result<(), String> {
    if plain.len() < 0x20 || &plain[..4] != MAGIC {
        return Err("the save no longer starts with S@vE".into());
    }
    let fs = size(plain);
    if fs == 0 || fs + 0x10 > plain.len() {
        return Err(problem!(WontFit, "the save's size field no longer fits it").into());
    }
    let crc = crc32(&plain[0x10..0x10 + fs]);
    plain[0x0C..0x10].copy_from_slice(&crc.to_le_bytes());
    Ok(())
}

fn crc_ok(plain: &[u8]) -> bool {
    let fs = size(plain);
    fs != 0 && fs + 0x10 <= plain.len() && crc32(&plain[0x10..0x10 + fs]).to_le_bytes() == plain[0x0C..0x10]
}

/// Does `account` open this file? (One AES block.)
pub fn key_matches(blob: &[u8], account: &str) -> bool {
    if account.is_empty() || blob.len() < TRAILER + 16 {
        return false;
    }
    let c = aes::Aes256::new(&key(account).into());
    let mut b = aes::Block::clone_from_slice(&blob[..16]);
    c.decrypt_block(&mut b);
    &b[..4] == MAGIC
}

/// Account ids to try for a save at `path`: the folder `SaveGames` sits in, then every
/// all-digit folder, innermost first, then extra ones, then the Epic id.
pub fn candidates(path: &str, extra: &[String]) -> Vec<String> {
    let parts: Vec<&str> = path.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    let mut out: Vec<String> = vec![];
    let mut add = |s: &str| {
        if !s.is_empty() && !out.iter().any(|o| o == s) {
            out.push(s.to_string());
        }
    };
    for w in parts.windows(2) {
        if w[1].eq_ignore_ascii_case("SaveGames") {
            add(w[0]);
        }
    }
    for p in parts.iter().rev() {
        if p.parse::<u64>().is_ok() {
            add(p);
        }
    }
    for e in extra {
        add(e);
    }
    add(EPIC);
    out
}

/// Decrypts and checks a PC save. Returns the account id used and the plain save.
pub fn open(blob: &[u8], accounts: &[String]) -> Option<(String, Vec<u8>)> {
    if blob.len() <= TRAILER || (blob.len() - TRAILER) % 16 != 0 || blob[blob.len() - TRAILER] != 0x08 {
        return None;
    }
    let account = accounts.iter().find(|a| key_matches(blob, a))?.clone();
    let c = aes::Aes256::new(&key(&account).into());
    let mut plain = blob[..blob.len() - TRAILER].to_vec();
    for chunk in plain.chunks_exact_mut(16) {
        c.decrypt_block(aes::Block::from_mut_slice(chunk));
    }
    let fs = size(&plain);
    if fs == 0 || fs + 24 > plain.len() {
        return None;
    }
    let sum = Md5::digest(&plain[..fs + 16]);
    (sum[..] == blob[blob.len() - 16..] && crc_ok(&plain)).then_some((account, plain))
}

/// Encrypts a plain save again, with a fresh CRC and MD5.
pub fn close(account: &str, plain: &[u8]) -> Result<Vec<u8>, String> {
    if plain.len() % 16 != 0 {
        return Err(problem!(SameSize, "the save's length must stay a multiple of 16").into());
    }
    let mut out = plain.to_vec();
    reseal(&mut out)?;
    let fs = size(&out);
    let sum = Md5::digest(&out[..fs + 16]);
    let c = aes::Aes256::new(&key(account).into());
    for chunk in out.chunks_exact_mut(16) {
        c.encrypt_block(aes::Block::from_mut_slice(chunk));
    }
    out.push(0x08);
    out.extend_from_slice(&sum);
    Ok(out)
}


pub const KIND: &str = "Kingdom Hearts III save";
const CHARS: [&str; 15] = ["Sora", "Donald", "Goofy", "Hercules", "Woody", "Buzz", "Rapunzel", "Flynn", "Sulley", "Mike", "Marshmallow", "Baymax", "Jack", "Riku", "Mickey"];
const CHAR_BASE: usize = 0x1880;
const CHAR_SIZE: usize = 0x9C0;
const INVENTORY: usize = 0x8F4;
/// Runs of inventory ids that may be added from nothing: consumables, the boosts and the
/// ingredients Little Chef cooks with, then Keyblades, staves and shields (without the ones that
/// came with a preorder and without the upgraded forms), then armor and accessories.
const CONSUMABLES: [(u16, u16); 3] = [(1, 11), (17, 21), (589, 647)];
const WEAPONS: [(u16, u16); 1] = [(25, 39)];
const PARTY_WEAPONS: [u16; 14] = [45, 47, 49, 51, 53, 55, 57, 65, 67, 69, 71, 73, 75, 77];
const EQUIPMENT: [(u16, u16); 3] = [(125, 173), (175, 177), (225, 274)];
/// Key items, Keyblade forms and Secret Reports, which are only shown.
const KEY_ITEMS: [(u16, u16); 3] = [(654, 665), (681, 703), (814, 826)];
/// The ability words of one character, and what one looks like when it isn't there and when it is
/// learned but not turned on.
const ABILITIES: usize = 0x160;
const ABSENT: u32 = 0x444;
const LEARNED: u32 = 0x449;
const DIFFICULTY: usize = 0x14;
const CRITICAL: u8 = 3;
/// The three abilities only Critical Mode gives.
const CRITICAL_ABILITIES: [usize; 3] = [0x68, 0x69, 0x6A];
/// An item's flags when the game has just given it (obtained + new), and the obtained bit.
const ITEM_FRESH: u8 = 0x03;
const ITEM_OBTAINED: u8 = 0x01;
const MATERIAL: usize = 0x165E;
/// The game's own cap is unstated; 99 is what its menus show for a full stack.
pub const MATERIAL_CAP: i64 = 99;

fn within(runs: &[(u16, u16)], id: u16) -> bool {
    runs.iter().any(|&(a, b)| (a..=b).contains(&id))
}

fn weapon(id: u16) -> bool {
    within(&WEAPONS, id) || PARTY_WEAPONS.contains(&id)
}

fn addable(id: u16) -> bool {
    within(&CONSUMABLES, id) || weapon(id) || within(&EQUIPMENT, id)
}

/// The size field of saves from before version 1.09 (PlayStation 4), whose munny totals and
/// characters sit a little earlier. Items and abilities have other numbers there.
const OLD_SIZE: usize = 0x94_E8E0;
const OLD_MUNNY_EARNED: usize = 0x838;
const OLD_CHAR_BASE: usize = 0x17F8;

/// A plain (decrypted) save, which the game screen reads.
pub fn looks(d: &[u8]) -> bool {
    d.len() >= CHAR_BASE + 16 * CHAR_SIZE && &d[..4] == MAGIC && crc_ok(d)
}

/// The game screen's values. Munny is kept equal to earned minus spent, as the game checks.
pub fn parse(d: &[u8]) -> Result<crate::tree::TreeDoc, String> {
    use super::fields::{Builder, Checksum, Kind};
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Kingdom Hearts III save").into());
    }
    let mut b = Builder::new(d);
    let old = size(d) == OLD_SIZE;
    b.ranged(&["Sora", "Munny"], MUNNY, Kind::U32, 0, 9_999_999);
    b.ranged(&["Sora", "Level"], 0x2C, Kind::U8, 1, 99);
    b.field(&["Sora", "Total EXP"], 0x24, Kind::U32);
    b.field(&["Sora", "Play time (seconds)"], 0x20, Kind::U32);
    if old {
        for (i, name) in CHARS.iter().enumerate().take(3) {
            let base = OLD_CHAR_BASE + i * CHAR_SIZE;
            b.field(&["Characters", name, "HP"], base + 0x984, Kind::I32);
            b.field(&["Characters", name, "MP"], base + 0x988, Kind::I32);
        }
        return Ok(b.finish(KIND, Checksum::Touched(keep_ledger)));
    }
    b.field(&["Sora", "Enemies defeated"], 0x70, Kind::U32);
    // The game keeps this count twice.
    if le32(d, 0x504) == le32(d, 0x70) {
        b.mirror(&["Sora", "Enemies defeated"], 0x504);
    }
    b.field(&["Sora", "Crabs collected"], 0x17EC, Kind::I32);
    for (k, at) in [("Bonus HP", 0xB49C), ("Bonus MP", 0xB4A0), ("Bonus strength", 0xB4A4), ("Bonus magic", 0xB4A8), ("Bonus defense", 0xB4AC)] {
        b.field(&["Sora", k], at, Kind::I32);
    }
    let diff = ["Beginner", "Standard", "Proud", "Critical"];
    match d[DIFFICULTY] {
        // Critical Mode also halves the HP and MP of the whole party, so it can only be left.
        0..=2 => b.named(&["Save", "Difficulty"], DIFFICULTY, Kind::U8, &diff[..3]),
        _ => b.named(&["Save", "Difficulty"], DIFFICULTY, Kind::U8, &diff),
    };
    for (i, name) in CHARS.iter().enumerate() {
        let base = CHAR_BASE + i * CHAR_SIZE;
        b.field(&["Characters", name, "HP"], base + 0x984, Kind::I32);
        b.field(&["Characters", name, "MP"], base + 0x988, Kind::I32);
        b.field(&["Characters", name, "Focus"], base + 0x98C, Kind::I32);
        b.field(&["Characters", name, "Strength boosts"], base + 0x980, Kind::U8);
        b.field(&["Characters", name, "Magic boosts"], base + 0x981, Kind::U8);
        b.field(&["Characters", name, "Defense boosts"], base + 0x982, Kind::U8);
        b.field(&["Characters", name, "AP boosts"], base + 0x983, Kind::U8);
    }
    for (i, name) in super::kh3_tables::MATERIALS.iter().enumerate() {
        b.ranged(&["Synthesis materials", name], MATERIAL + i * 2, Kind::U16, 0, 999);
    }
    for (n, name) in super::kh3_tables::SORA_ABILITIES {
        let at = CHAR_BASE + ABILITIES + n * 4;
        if le32(d, at) == ABSENT {
            b.tick(&["Abilities", name], at, Kind::U8, 0);
        } else {
            b.info(&["Abilities", name], le32(d, at) & 1 == 1);
        }
    }
    // What the save already holds (its "obtained" flag is set) by name, and at 0 what can be
    // added: setting one above 0 marks it obtained, as kh3-save-editor does.
    let mut seen = std::collections::HashSet::new();
    for &(id, name) in super::kh3_tables::ITEMS {
        let at = INVENTORY + id as usize * 2;
        if d[at + 1] & ITEM_OBTAINED == 0 && !addable(id) {
            continue;
        }
        let key = if seen.insert(name) { name.to_string() } else { format!("{name} ({id})") };
        let have = i64::from(d[at]);
        if within(&KEY_ITEMS, id) {
            b.info(&["Key items", &key], have);
            continue;
        }
        // A piece of gear counts as held while someone wears it, so it can't be taken away here.
        let (group, lo, hi) = match id {
            25..=102 => ("Weapons", have.min(1), 1),
            125..=336 => ("Armor and accessories", have.min(1), 99),
            _ if addable(id) => ("Items", 0, 99),
            _ => ("Items", have.min(1), 99),
        };
        b.ranged(&[group, &key], at, Kind::U8, lo, hi.max(have));
    }
    Ok(b.finish(KIND, Checksum::Touched(keep_ledger)).with_note(
        crate::i18n::tx("Close the game first. Weapons, gear and abilities added here still have to be equipped in the game's menu."),
    ))
}

/// After munny is changed, earned = munny + spent (spent is lowered when that won't fit);
/// then the CRC (for a save that was already decrypted; an encrypted one gets it again anyway).
fn keep_ledger(d: &mut Vec<u8>, touched: &[usize]) {
    if touched.contains(&MUNNY) {
        ledger(d);
    }
    if size(d) == OLD_SIZE {
        let _ = reseal(d);
        return;
    }
    // An added item gets the flags of a newly found one; one set to 0 loses them, so the menu
    // doesn't list it at x0.
    for &(id, _) in super::kh3_tables::ITEMS.iter().filter(|(id, _)| addable(*id)) {
        let at = INVENTORY + id as usize * 2;
        if touched.contains(&at) {
            if d[at] == 0 {
                d[at + 1] = 0;
            } else if d[at + 1] & ITEM_OBTAINED == 0 {
                d[at + 1] = ITEM_FRESH;
            }
        }
    }
    for (n, _) in super::kh3_tables::SORA_ABILITIES {
        let at = CHAR_BASE + ABILITIES + n * 4;
        if touched.contains(&at) && le32(d, at) == ABSENT | 1 {
            d[at..at + 4].copy_from_slice(&LEARNED.to_le_bytes());
        }
    }
    // Leaving Critical Mode takes back the abilities it gave (not those a Keyblade gives).
    if touched.contains(&DIFFICULTY) && d[DIFFICULTY] != CRITICAL {
        for n in CRITICAL_ABILITIES {
            let at = CHAR_BASE + ABILITIES + n * 4;
            let w = le32(d, at);
            if w & 9 == 9 && w >> 12 == 0 {
                d[at..at + 4].copy_from_slice(&ABSENT.to_le_bytes());
            }
        }
    }
    let _ = reseal(d);
}

fn ledger(d: &mut [u8]) {
    let rd = |d: &[u8], at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap());
    let at = if size(d) == OLD_SIZE { OLD_MUNNY_EARNED } else { MUNNY_EARNED };
    let munny = rd(d, MUNNY);
    // The spent total follows the earned one.
    let mut spent = rd(d, at + 4);
    let earned = match munny.checked_add(spent) {
        Some(e) => e,
        None => {
            spent = u32::MAX - munny;
            u32::MAX
        }
    };
    d[at..at + 4].copy_from_slice(&earned.to_le_bytes());
    d[at + 4..at + 8].copy_from_slice(&spent.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::Sha256;

    /// kh3-save-editor's frozen synthetic fixture (internal/fixture: no real save is used).
    fn fixture(difficulty: u8, level: u8) -> Vec<u8> {
        let mut p = vec![0u8; 0x20000];
        let fs: u32 = 0x20000 - 24;
        p[..4].copy_from_slice(MAGIC);
        p[4..8].copy_from_slice(&fs.to_le_bytes());
        p[8..10].copy_from_slice(&5u16.to_le_bytes());
        p[10..12].copy_from_slice(&2u16.to_le_bytes());
        p[0x14] = difficulty;
        p[0x18] = 4;
        p[0x20..0x24].copy_from_slice(&5896u32.to_le_bytes());
        p[0x24..0x28].copy_from_slice(&1896u32.to_le_bytes());
        p[0x28..0x2C].copy_from_slice(&583u32.to_le_bytes());
        p[0x2C] = level;
        p[0x54] = 67;
        p[0x70..0x74].copy_from_slice(&276u32.to_le_bytes());
        p[0x5B8..0x5BA].copy_from_slice(&7u16.to_le_bytes());
        let set = |p: &mut Vec<u8>, ci: usize, off: usize, v: u32| {
            let o = 0x1880 + ci * 0x9C0 + off;
            p[o..o + 4].copy_from_slice(&v.to_le_bytes());
        };
        for ci in 0..16 {
            for aid in 0..512 {
                set(&mut p, ci, 0x160 + aid * 4, 0x444);
            }
            set(&mut p, ci, 0x160 + 0x003 * 4, 0x44B);
            set(&mut p, ci, 0x160 + 0x01A * 4, 0x449);
            set(&mut p, ci, 0x160 + 0x01C * 4, 0x8443);
            set(&mut p, ci, 0x984, 145);
            set(&mut p, ci, 0x988, 115);
            set(&mut p, ci, 0x98C, 100);
        }
        if difficulty == 3 {
            for aid in [0x68, 0x69, 0x6A] {
                set(&mut p, 0, 0x160 + aid * 4, 0x44B);
            }
        }
        for (id, n, f) in [(1usize, 5u8, 3u8), (21, 2, 3), (227, 1, 0x0D)] {
            p[0x8F4 + id * 2] = n;
            p[0x8F4 + id * 2 + 1] = f;
        }
        let s1 = b"/Game/Levels/he/he_02/he_02";
        p[0xBBA0..0xBBA0 + s1.len()].copy_from_slice(s1);
        let s2 = b"he_02_Lv_Save_02";
        p[0xBCA0..0xBCA0 + s2.len()].copy_from_slice(s2);
        reseal(&mut p).unwrap();
        p
    }

    fn sha(b: &[u8]) -> String {
        Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect()
    }

    /// The golden vectors kh3-save-editor froze from an independent implementation.
    #[test]
    fn golden_vectors() {
        let acc = "76561190000000000";
        let p0 = fixture(1, 6);
        assert_eq!(sha(&p0), "9f55ebdec9c15a967f6c332ecbc421736b68f7caee5a789adbc66acb06cf5d63");
        assert_eq!(sha(&fixture(3, 7)), "8a9f5946a47a6ce389214b98d629f56df019610f18bb53e9745c39ad3b9058be");
        let blob = close(acc, &p0).unwrap();
        assert_eq!(sha(&blob), "e36102abb1681d4c7f140aa439d84be77433957b12c0a5eaccb75da67a6fd9a7");
        let rekeyed = close("76561190000000009", &p0).unwrap();
        assert_eq!(sha(&rekeyed), "79760f204c62a17f6aaeebdf56b6459a41e9618f4a2ce44deee70f9f02299154");
        // Opened from its Steam folder, and back the same.
        let path = format!("C:/Users/x/Documents/My Games/KINGDOM HEARTS III/Steam/{acc}/SaveGames/slot0.sav");
        let (a, plain) = open(&blob, &candidates(&path, &[])).unwrap();
        assert_eq!((a.as_str(), &plain), (acc, &p0));
        assert_eq!(close(&a, &plain).unwrap(), blob);
        assert!(open(&blob, &candidates("slot0.sav", &[])).is_none());
    }

    #[test]
    fn the_older_layout_has_its_own_places() {
        let mut p = vec![0u8; OLD_SIZE + 16];
        p[..4].copy_from_slice(MAGIC);
        p[4..8].copy_from_slice(&(OLD_SIZE as u32).to_le_bytes());
        for (at, v) in [(MUNNY, 77u32), (OLD_MUNNY_EARNED, 80), (OLD_MUNNY_EARNED + 4, 3), (0x2C, 1), (OLD_CHAR_BASE + 0x984, 100)] {
            p[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        reseal(&mut p).unwrap();
        let mut doc = parse(&p).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), p);
        assert_eq!((&doc.view["Sora"]["Munny"], &doc.view["Characters"]["Sora"]["HP"]), (&77.into(), &100.into()));
        assert!(doc.view.get("Abilities").is_none() && doc.view.get("Items").is_none());
        doc.set("/Sora/Munny", 5000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((le32(&out, MUNNY), le32(&out, OLD_MUNNY_EARNED), le32(&out, OLD_MUNNY_EARNED + 4)), (5000, 5003, 3));
        assert!(crc_ok(&out));
    }

    #[test]
    fn screen_values_and_ledger() {
        let mut p = vec![0u8; CHAR_BASE + 16 * CHAR_SIZE];
        p[..4].copy_from_slice(MAGIC);
        let fs = (p.len() - 16) as u32;
        p[4..8].copy_from_slice(&fs.to_le_bytes());
        p[MUNNY..MUNNY + 4].copy_from_slice(&583u32.to_le_bytes());
        p[MUNNY_EARNED..MUNNY_EARNED + 4].copy_from_slice(&1183u32.to_le_bytes());
        p[MUNNY_SPENT..MUNNY_SPENT + 4].copy_from_slice(&600u32.to_le_bytes());
        p[INVENTORY + 2] = 5;
        p[INVENTORY + 3] = 3;
        reseal(&mut p).unwrap();
        let mut doc = parse(&p).unwrap();
        assert_eq!(doc.view.pointer("/Items/Potion"), Some(&serde_json::Value::from(5)));
        assert!(doc.view.pointer("/Items/Kingdom Key").is_none());
        assert_eq!(doc.view.pointer("/Items/Ether"), Some(&serde_json::Value::from(0)));
        doc.set("/Sora/Munny", serde_json::Value::from(9000)).unwrap();
        doc.set("/Items/Ether", serde_json::Value::from(7)).unwrap();
        doc.set("/Items/Potion", serde_json::Value::from(0)).unwrap();
        doc.set("/Synthesis materials/Blazing Shard", serde_json::Value::from(99)).unwrap();
        let out = doc.to_bytes().unwrap();
        let rd = |at: usize| u32::from_le_bytes(out[at..at + 4].try_into().unwrap());
        assert_eq!((rd(MUNNY), rd(MUNNY_EARNED), rd(MUNNY_SPENT)), (9000, 9600, 600));
        assert_eq!(u16::from_le_bytes([out[MATERIAL], out[MATERIAL + 1]]), 99);
        // The added Ether is obtained and new, the emptied Potion has no flags left.
        assert_eq!((out[INVENTORY + 8], out[INVENTORY + 9]), (7, ITEM_FRESH));
        assert_eq!((out[INVENTORY + 2], out[INVENTORY + 3]), (0, 0));
        // The saved file must read back as the edited view, or the save is refused as unverified.
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn opens_on_the_game_screen_from_its_folder() {
        let acc = "76561190000000000";
        let blob = close(acc, &fixture(1, 6)).unwrap();
        let path = format!("/home/x/Documents/KINGDOM HEARTS III/Steam/{acc}/SaveGames/kh3sv2/data/KHIII_slot0.bin");
        let d = crate::formats::decode_with(&blob, &crate::formats::Options::for_path(std::path::Path::new(&path)));
        assert_eq!(d.layers, vec![crate::formats::Layer::Kh3 { account: acc.into() }]);
        let crate::formats::Content::Tree(t) = &d.content else { panic!("{:?}", d.hint) };
        assert_eq!(t.kind_name, KIND);
        assert_eq!(t.view.pointer("/Sora/Munny"), Some(&serde_json::Value::from(583)));
        assert_eq!(t.view.pointer("/Items/Potion"), Some(&serde_json::Value::from(5)));
        assert_eq!(crate::formats::encode(&d.layers, &d.content).unwrap(), blob);
    }

    #[test]
    fn adds_gear_and_abilities_and_leaves_critical() {
        use crate::formats::{verified, Content};
        let mut p = fixture(3, 7);
        for id in [78, 654] {
            p[INVENTORY + id * 2] = 1;
            p[INVENTORY + id * 2 + 1] = 0x0D;
        }
        reseal(&mut p).unwrap();
        let mut doc = parse(&p).unwrap();
        doc.set("/Save/Difficulty", "Proud".into()).unwrap();
        doc.set("/Weapons/Ultima Weapon", 1.into()).unwrap();
        assert!(doc.set("/Weapons/Oblivion", 2.into()).is_err());
        doc.set("/Armor and accessories/Ribbon", 3.into()).unwrap();
        assert!(doc.set("/Armor and accessories/Ability Ring", 0.into()).is_err(), "it may be worn");
        assert!(doc.view.pointer("/Weapons/Midnight Blue").is_none());
        doc.set("/Items/Black Truffle", 9.into()).unwrap();
        assert!(doc.set("/Weapons/Ultima Weapon", 0.into()).is_ok(), "it wasn't held before");
        doc.set("/Weapons/Ultima Weapon", 1.into()).unwrap();
        assert!(doc.set("/Weapons/Save the King+", 0.into()).is_err(), "it may be worn");
        assert_eq!(doc.view.pointer("/Key items/Gummiphone"), Some(&1.into()));
        assert!(!doc.editable.contains_key("/Key items/Gummiphone"));
        doc.set("/Abilities/Glide", true.into()).unwrap();
        assert!(!doc.editable.contains_key("/Abilities/Block"), "already learned");
        let out = doc.to_bytes().unwrap();
        assert!(verified(&Content::Tree(Box::new(parse(&out).unwrap())), &Content::Tree(Box::new(doc.clone()))));
        let ability = |n: usize| le32(&out, CHAR_BASE + ABILITIES + n * 4);
        assert_eq!((ability(20), ability(0x68), ability(0x6A)), (LEARNED, ABSENT, ABSENT));
        assert_eq!((out[DIFFICULTY], out[INVENTORY + 78], out[INVENTORY + 79]), (2, 1, ITEM_FRESH));
        assert!(parse(&out).unwrap().set("/Save/Difficulty", "Critical".into()).is_err());
    }

    /// KH3_SAMPLE: a real Steam save (in its Steam/<id>/SaveGames folder) shows its consumables;
    /// one emptied and given again reads as newly found, and the save closes and opens again.
    #[test]
    #[ignore]
    fn public_sample_adds_a_consumable() {
        let Ok(path) = std::env::var("KH3_SAMPLE") else { return };
        let blob = std::fs::read(&path).unwrap();
        let (acc, plain) = open(&blob, &candidates(&path, &[])).unwrap();
        for id in (0..700).filter(|&i| within(&CONSUMABLES, i)) {
            let at = INVENTORY + id as usize * 2;
            println!("{id}: x{} flags {:#04x}", plain[at], plain[at + 1]);
        }
        let mut doc = parse(&plain).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), plain);
        // Emptied, the Potion loses its flags; given again, it reads as newly found.
        doc.set("/Items/Potion", serde_json::Value::from(0)).unwrap();
        let empty = doc.to_bytes().unwrap();
        assert_eq!((empty[INVENTORY + 2], empty[INVENTORY + 3]), (0, 0));
        let mut doc = parse(&empty).unwrap();
        assert_eq!(doc.view.pointer("/Items/Potion"), Some(&serde_json::Value::from(0)));
        doc.set("/Items/Potion", serde_json::Value::from(4)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[INVENTORY + 2], out[INVENTORY + 3]), (4, ITEM_FRESH));
        assert!(looks(&out));
        let back = close(&acc, &out).unwrap();
        assert_eq!(open(&back, &candidates(&path, &[])).unwrap().1, out);
        // Everything the screen can add or lower at once: only those bytes and the CRC move.
        let mut doc = parse(&plain).unwrap();
        let mut allowed = vec![DIFFICULTY..DIFFICULTY + 1, 0x0C..0x10];
        allowed.extend(CRITICAL_ABILITIES.map(|n| CHAR_BASE + ABILITIES + n * 4).map(|at| at..at + 4));
        if plain[DIFFICULTY] == CRITICAL {
            doc.set("/Save/Difficulty", "Standard".into()).unwrap();
        }
        for &(id, name) in super::super::kh3_tables::ITEMS {
            let at = INVENTORY + id as usize * 2;
            for group in ["Weapons", "Armor and accessories"] {
                let ptr = format!("/{group}/{}", crate::json_view::pointer_escape(name));
                if addable(id) && plain[at] == 0 && doc.set(&ptr, 1.into()).is_ok() {
                    allowed.push(at..at + 2);
                }
            }
        }
        for (n, name) in super::super::kh3_tables::SORA_ABILITIES {
            let at = CHAR_BASE + ABILITIES + n * 4;
            if le32(&plain, at) == ABSENT && doc.set(&format!("/Abilities/{}", crate::json_view::pointer_escape(name)), true.into()).is_ok() {
                allowed.push(at..at + 4);
            }
        }
        let out = doc.to_bytes().unwrap();
        let moved: Vec<usize> = (0..plain.len()).filter(|&i| plain[i] != out[i]).collect();
        println!("{} bytes moved", moved.len());
        assert!(moved.iter().all(|i| allowed.iter().any(|r| r.contains(i))));
        assert!(crate::formats::verified(&crate::formats::Content::Tree(Box::new(parse(&out).unwrap())), &crate::formats::Content::Tree(Box::new(doc))));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("fixture", &fixture(1, 6), 30);
        crate::edit_fuzz::edits_hold("fixture", &fixture(3, 7), 30);
    }
}
