//! Persona 5 Royal (PC) `DATA.DAT` / `SYSTEM.DAT`. Container facts from fiber-saveutil
//! (ciferkey): "DATA", a CRC-32 (polynomial 0x04C11DB7, start 0xFFFFFFFF, not reflected,
//! no final XOR) of everything after it, a timestamp, flags (the top bit = encrypted) and
//! a 16-byte IV. From 0x20 the rest is AES-256-CBC: the sizes (header, packed header,
//! data, packed data), the save's flags (1 = header zlib, 2 = data zlib) and a CRC of the
//! unpacked data, then the load-screen header and the game data, each padded to 16 bytes.

use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit};

const KEY: [u8; 32] = [
    0xde, 0x53, 0x99, 0x4b, 0x49, 0x18, 0x4a, 0x83, 0x8e, 0xb6, 0x40, 0xb8, 0x73, 0xb2, 0x03, 0x7e, 0xf3, 0x57, 0x9f, 0x12, 0x29,
    0xad, 0x43, 0xd3, 0x95, 0x41, 0x95, 0x0b, 0x7c, 0x81, 0x24, 0x5d,
];

pub fn crc(d: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut c = (i as u32) << 24;
            for _ in 0..8 {
                c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
            }
            *e = c;
        }
        t
    });
    d.iter().fold(0xFFFF_FFFF, |c, &b| (c << 8) ^ t[((c >> 24) as u8 ^ b) as usize])
}

fn u32_at(d: &[u8], o: usize) -> usize {
    u32::from_le_bytes(d[o..o + 4].try_into().unwrap()) as usize
}
fn u16_at(d: &[u8], o: usize) -> usize {
    u16::from_le_bytes(d[o..o + 2].try_into().unwrap()) as usize
}
fn align(v: usize) -> usize {
    (v + 15) & !15
}

fn iv(d: &[u8]) -> [u8; 16] {
    d[0x10..0x20].try_into().unwrap()
}

/// The file with its encrypted part decrypted (the flags are left as they are).
fn plain(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() < 0x40 || &d[..4] != b"DATA" || (d.len() - 0x20) % 16 != 0 {
        return None;
    }
    if crc(&d[8..]) != u32_at(d, 4) as u32 {
        return None;
    }
    let mut out = d.to_vec();
    if u32_at(d, 12) >> 31 == 1 {
        let mut c = cbc::Decryptor::<aes::Aes256>::new(&KEY.into(), &iv(d).into());
        for b in out[0x20..].chunks_exact_mut(16) {
            c.decrypt_block_mut(b.into());
        }
    }
    Some(out)
}

/// What stays the same when the game data changes (the file up to the data), and the
/// unpacked game data.
pub fn unpack(d: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let p = plain(d)?;
    let (hs, hsc, ds, dsc, flags) = (u16_at(&p, 0x20), u16_at(&p, 0x22), u32_at(&p, 0x24), u32_at(&p, 0x28), u32_at(&p, 0x2C));
    let at = align(if flags & 1 != 0 { hsc } else { hs });
    if at < 0x40 || at > p.len() {
        return None;
    }
    let data = if flags & 2 != 0 {
        let raw = p.get(at..at + dsc)?;
        let mut out = Vec::new();
        // One byte more than it says is enough to tell that it's wrong.
        std::io::Read::read_to_end(&mut std::io::Read::take(flate2::read::ZlibDecoder::new(raw), ds as u64 + 1), &mut out).ok()?;
        out
    } else {
        p.get(at..at + ds)?.to_vec()
    };
    if data.len() != ds || crc(&data) != u32_at(&p, 0x30) as u32 {
        return None;
    }
    Some((p[..at].to_vec(), data))
}

/// The load screen's own copy of the protagonist's level (a byte at +9 and "PLV:nn" in its
/// text), brought in line with the game data. `None` when it already is.
fn with_level(head: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let level = match super::p5r_console::shown_level(data) {
        Some(shown) => shown,
        None => looks(data).then(|| level(data))?,
    };
    let flags = u32_at(head, 0x2C);
    let mut screen = if flags & 1 != 0 {
        let mut out = vec![];
        std::io::Read::read_to_end(&mut flate2::read::ZlibDecoder::new(head.get(0x40..u16_at(head, 0x22))?), &mut out).ok()?;
        out
    } else {
        head.get(0x40..u16_at(head, 0x20))?.to_vec()
    };
    let old = usize::from(*screen.get(9)?);
    if screen.len() != SCREEN_LEN || old == level || !(1..=99).contains(&level) {
        return None;
    }
    screen[9] = level as u8;
    let end = screen[SCREEN_TEXT..].iter().position(|&b| b == 0).map_or(screen.len(), |n| SCREEN_TEXT + n);
    let mut text = screen[SCREEN_TEXT..end].to_vec();
    let was = format!("PLV:{old} ").into_bytes();
    if let Some(at) = text.windows(was.len()).position(|w| w == was) {
        text.splice(at..at + was.len(), format!("PLV:{level} ").into_bytes());
        // One byte stays free for the end of the text.
        if SCREEN_TEXT + text.len() < screen.len() {
            screen[SCREEN_TEXT..].fill(0);
            screen[SCREEN_TEXT..SCREEN_TEXT + text.len()].copy_from_slice(&text);
        }
    }
    let mut out = head[..0x40].to_vec();
    if flags & 1 != 0 {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        std::io::Write::write_all(&mut z, &screen).ok()?;
        let z = z.finish().ok()?;
        out[0x22..0x24].copy_from_slice(&u16::try_from(0x40 + z.len()).ok()?.to_le_bytes());
        out.extend(z);
    } else {
        out.extend(screen);
    }
    out.resize(align(out.len()), 0);
    Some(out)
}

pub fn pack(head: &[u8], data: &[u8]) -> Vec<u8> {
    let head = &with_level(head, data).unwrap_or_else(|| head.to_vec())[..];
    let mut out = head.to_vec();
    let flags = u32_at(head, 0x2C);
    out[0x24..0x28].copy_from_slice(&(data.len() as u32).to_le_bytes());
    out[0x30..0x34].copy_from_slice(&crc(data).to_le_bytes());
    let body = if flags & 2 != 0 {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        std::io::Write::write_all(&mut z, data).unwrap();
        let z = z.finish().unwrap();
        out[0x28..0x2C].copy_from_slice(&(z.len() as u32).to_le_bytes());
        z
    } else {
        data.to_vec()
    };
    out.extend(&body);
    out.resize(align(out.len()), 0);
    if u32_at(head, 12) >> 31 == 1 {
        let mut c = cbc::Encryptor::<aes::Aes256>::new(&KEY.into(), &iv(head).into());
        for b in out[0x20..].chunks_exact_mut(16) {
            c.encrypt_block_mut(b.into());
        }
    }
    let sum = crc(&out[8..]);
    out[4..8].copy_from_slice(&sum.to_le_bytes());
    out
}

// ------------------------------------------------------------------ the game data
//
// Worked out from sample PC saves (data version 0x31): ten party records of 0x2B0 bytes
// from 0x18 — the character's number at +0x10, HP +0x14, SP +0x18, the protagonist's own
// level +0x20 and experience +0x24, then 12 Persona slots of 0x30 bytes from +0x4C (flags
// +0, 1 = in use; the
// Persona layout as documented for the PS4 saves: id +2, level +4, experience +8, eight
// skills, then strength, magic, endurance, agility and luck from +0x1C). The party's
// levels are their Persona's. A second copy of the table sits at 0x18528. Money is the
// u32 at 0x35C0.

use super::fields::{Builder, Checksum, Kind};
use super::p5r_forms::FORMS;
use super::p5r_items::ITEMS;
use super::p5r_tables::{OTHER_SKILLS, PERSONAS, SKILLS, TRAITS};
use super::persona::{self, by_id, Kinds, MAX_EXP};
use crate::tree::TreeDoc;

pub const DATA_LEN: usize = 0x30720;
const TABLE: usize = 0x18;
const COPY: usize = 0x18528;
const REC: usize = 0x2B0;
const MONEY: usize = 0x35C0;
/// The compendium: a Persona record per Persona id, from 1 (flag 1 = registered).
const COMPENDIUM: usize = 0x4270;
const PERSONA: usize = 0x30;
const STOCK: usize = 12;
/// The load screen's data and where its text starts.
const SCREEN_LEN: usize = 0x190;
const SCREEN_TEXT: usize = 0x90;
/// Item counts: one byte per item, by category (title, first byte, how many, the item
/// number of the first, what can be changed). A second copy of each list sits 0x18510 bytes
/// further on and is written too while it matches.
const ITEM_LISTS: [(&str, usize, usize, u16, Items); 9] = [
    ("Melee weapons", 0x1B30, 296, 0x1000, Items::Count),
    ("Guns", 0x3430, 256, 0x7000, Items::Count),
    ("Armour", 0x1F30, 301, 0x5000, Items::Count),
    ("Accessories", 0x2330, 512, 0x3000, Items::Count),
    ("Consumables", 0x2530, 696, 0x2000, Items::Count),
    ("Skill cards", 0x2E30, 401, 0x4000, Items::Count),
    ("Materials and treasures", 0x2A30, 256, 0x8000, Items::Count),
    ("Outfits", 0x3230, 286, 0xA000, Items::Owned),
    ("Key items", 0x2930, 256, 0x9000, Items::Shown),
];
pub const ITEM_COPY: usize = 0x18510;
/// The most of one item the game lets you carry.
pub const MAX_ITEM: i64 = 99;

/// What infiltration tools are made of.
pub const TOOL_MATERIALS: [&str; 11] = [
    "Silk Yarn", "Thick Parchment", "Tin Clasp", "Plant Balm", "Cork Bark", "Iron Sand", "Condenser Lens", "Aluminum Sheet",
    "Tanned Leather", "Red Phosphorus", "Liquid Mercury",
];

#[derive(Clone, Copy, PartialEq)]
enum Items {
    Count,
    /// Owned or not (0 or 1).
    Owned,
    /// Story items: listed when held, not changed.
    Shown,
}

/// The five social stats: points, u16 each.
const SOCIAL: usize = 0x139E0;
const SOCIAL_NAMES: [&str; 5] = ["Knowledge", "Charm", "Proficiency", "Guts", "Kindness"];
/// Confidants: 23 slots of 16 bytes, the Confidant's number at +6, rank +8, points +10.
const CONFIDANTS: usize = 0x136A0;
/// Confidant numbers, their arcana and who they are; `false` = the story raises the rank
/// (shown, not changed).
const CONFIDANT_NAMES: [(u16, &str, bool); 24] = [
    (1, "Fool (Igor)", false),
    (2, "Magician (Morgana)", false),
    (3, "Priestess (Makoto)", true),
    (4, "Empress (Haru)", true),
    (5, "Emperor (Yusuke)", true),
    (6, "Hierophant (Sojiro)", true),
    (7, "Lovers (Ann)", true),
    (8, "Chariot (Ryuji)", true),
    (9, "Justice (Akechi)", true),
    (10, "Hermit (Futaba)", true),
    (11, "Fortune (Chihaya)", true),
    (12, "Strength (Caroline and Justine)", false),
    (13, "Hanged Man (Iwai)", true),
    (14, "Death (Takemi)", true),
    (15, "Temperance (Kawakami)", true),
    (16, "Devil (Ohya)", true),
    (17, "Tower (Shinya)", true),
    (18, "Star (Hifumi)", true),
    (19, "Moon (Mishima)", false),
    (20, "Sun (Yoshida)", false),
    (21, "Judgement (Sae)", false),
    (33, "Faith (Kasumi)", true),
    (35, "Councillor (Maruki)", true),
    (36, "Faith (Sumire)", true),
];

fn item_name(id: u16) -> Option<&'static str> {
    ITEMS.binary_search_by_key(&id, |e| e.0).ok().map(|i| ITEMS[i].1)
}

const NAMES: [&str; 10] = ["Joker", "Ryuji", "Morgana", "Ann", "Yusuke", "Makoto", "Haru", "Futaba", "Akechi", "Kasumi"];

fn id(d: &[u8], c: usize) -> usize {
    u32_at(d, TABLE + REC * c + 0x10)
}

/// The protagonist's level.
pub fn level(d: &[u8]) -> usize {
    u32_at(d, TABLE + 0x20)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == DATA_LEN && (0..10).all(|c| id(d, c) == c + 1)
}

/// The experience a carried Persona's level starts at (the same sum as the game, in 32-bit
/// floats; every compendium entry of the sample saves agrees).
fn persona_exp(level: i64) -> i64 {
    if level < 2 {
        return 0;
    }
    let l = level as f32;
    ((l * l * l) * (3.7f32 - 0.019f32 * l)).floor() as i64 + 10
}

/// The same for the protagonist and the party.
fn party_exp(level: i64) -> i64 {
    if level < 2 { 0 } else { level * level * level * 7 / 5 + 10 }
}

/// Completes the Personas that were added (`touched`: where values were written): a slot is
/// marked as in use, and a new compendium entry gets its data.
fn settle(d: &mut Vec<u8>, touched: &[usize]) {
    let touched: std::collections::HashSet<usize> = touched.iter().copied().collect();
    for base in [0, ITEM_COPY] {
        for slot in 0..STOCK {
            let at = base + TABLE + 0x4C + PERSONA * slot;
            if touched.contains(&(at + 2)) && d[at + 2..at + 4] != [0, 0] {
                d[at] |= 1;
            }
        }
        for f in FORMS {
            let at = base + COMPENDIUM + PERSONA * (usize::from(f.id) - 1);
            let rec = &mut d[at..at + PERSONA];
            if touched.contains(&at) && rec[0] & 1 == 1 && rec[2..4] == [0, 0] {
                persona::write_form(rec, f, persona_exp);
            }
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not Persona 5 Royal game data".into());
    }
    let mut b = Builder::new(d);
    for (c, who) in NAMES.into_iter().enumerate() {
        let r = TABLE + REC * c;
        let twin = COPY + REC * c;
        let same = |o: usize, n: usize| d.get(twin + o..twin + o + n) == d.get(r + o..r + o + n);
        let mut f = |k: &str, o: usize, kind: Kind, lo: i64, hi: i64, n: usize| {
            b.ranged(&[who, k], r + o, kind, lo, hi);
            if same(o, n) {
                b.mirror(&[who, k], twin + o);
            }
        };
        f("HP", 0x14, Kind::I32, 0, 999, 4);
        f("SP", 0x18, Kind::I32, 0, 999, 4);
        if c == 0 {
            f("Level", 0x20, Kind::I32, 1, 99, 4);
            f("Experience", 0x24, Kind::I32, 0, MAX_EXP, 4);
        }
        for slot in 0..if c == 0 { STOCK } else { 1 } {
            let p = 0x4C + 0x30 * slot;
            let pid = u16::from_le_bytes([d[r + p + 2], d[r + p + 3]]);
            if pid == 0 && c != 0 {
                continue;
            }
            // The second copy can hold another Persona here: written only when it's the same.
            let same = d.get(twin + p..twin + p + PERSONA) == d.get(r + p..r + p + PERSONA);
            let label = if c == 0 { format!("Persona {:02}", slot + 1) } else { "Persona".to_string() };
            let mut list: Vec<(u16, &str)> = vec![];
            if c == 0 {
                // Any Persona of the compendium, or the one that's there.
                list.extend(FORMS.iter().map(|f| (f.id, f.name)));
                list.extend(PERSONAS.iter().filter(|e| e.0 == pid && by_id(FORMS, pid).is_none()));
            }
            let kinds = Kinds { personas: if c == 0 { &list } else { PERSONAS }, traits: TRAITS, skills: SKILLS, more_skills: OTHER_SKILLS };
            persona::record(&mut b, &[who, &label], r + p, same.then_some(twin + p), &kinds);
        }
    }
    for f in FORMS {
        let at = COMPENDIUM + PERSONA * (usize::from(f.id) - 1);
        let path = ["Compendium", f.name];
        match d[at] {
            0 => {
                b.field(&path, at, Kind::B8);
                if d.get(at + ITEM_COPY..at + ITEM_COPY + PERSONA) == Some(&d[at..at + PERSONA]) {
                    b.mirror(&path, at + ITEM_COPY);
                }
            }
            flag => b.info(&path, flag & 1 == 1),
        }
    }
    // Money: after the item counts (found by comparing saves from different days).
    if u32_at(d, MONEY) <= 9_999_999 {
        b.ranged(&["Joker", "Money"], MONEY, Kind::U32, 0, 9_999_999);
    }
    for (i, name) in SOCIAL_NAMES.into_iter().enumerate() {
        let at = SOCIAL + 2 * i;
        if u16_at(d, at) <= 999 {
            b.ranged(&["Social stats", name], at, Kind::U16, 0, 999);
        } else {
            b.info(&["Social stats", name], u16_at(d, at) as u64);
        }
    }
    let mut met = Vec::new();
    for slot in 0..23 {
        let at = CONFIDANTS + 16 * slot;
        let who = u16_at(d, at + 6) as u16;
        // A number seen twice (damaged data) keeps its first slot only.
        if who == 0 || met.contains(&who) {
            continue;
        }
        met.push(who);
        let (name, editable) = match CONFIDANT_NAMES.iter().find(|c| c.0 == who) {
            Some(&(_, n, e)) => (n.to_string(), e),
            None => (format!("Confidant {who}"), false),
        };
        let rank = u16_at(d, at + 8);
        if editable && rank <= 10 {
            b.ranged(&["Confidants", &name, "Rank"], at + 8, Kind::U16, 0, 10);
        } else {
            b.info(&["Confidants", &name, "Rank"], rank as u64);
        }
        b.info(&["Confidants", &name, "Points"], u16_at(d, at + 10) as u64);
    }
    for (title, start, count, first, how) in ITEM_LISTS {
        let mut seen: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for k in 0..count {
            let at = start + k;
            let held = d[at];
            let id = first + k as u16;
            let Some(base) = item_name(id).map(str::to_string).or_else(|| (held != 0).then(|| format!("Item {id:04X}"))) else { continue };
            if how == Items::Shown && held == 0 {
                continue;
            }
            let label = match item_name(id) {
                Some(name) => {
                    let n = seen.entry(name).or_default();
                    *n += 1;
                    if *n > 1 { format!("{base} ({n})") } else { base }
                }
                None => base,
            };
            let path = ["Items", title, &label];
            let cap = if how == Items::Owned { 1 } else { MAX_ITEM };
            if how == Items::Shown || i64::from(held) > cap {
                b.info(&path, held as u64);
                continue;
            }
            b.ranged(&path, at, Kind::U8, 0, cap);
            if d.get(at + ITEM_COPY) == Some(&held) {
                b.mirror(&path, at + ITEM_COPY);
            }
        }
    }
    let mut doc = b.finish("Persona 5 Royal save", Checksum::Touched(settle)).with_note(crate::i18n::tx("Money, social stats, Confidant ranks, items, Joker's Personas and the compendium, and the level, stats and skills of every Phantom Thief."));
    let mut levels: Vec<(String, persona::Curve)> = vec![("/Joker".into(), party_exp)];
    levels.extend(NAMES[1..].iter().map(|n| (format!("/{n}/Persona"), party_exp as persona::Curve)));
    persona::link(
        &mut doc,
        persona::Links {
            forms: FORMS,
            exp_key: "Experience",
            slots: (1..=STOCK).map(|n| format!("/Joker/Persona {n:02}")).collect(),
            curve: persona_exp,
            levels,
            skills: persona::names(SKILLS),
            traits: persona::names(TRAITS),
            original: Default::default(),
            fixed: Default::default(),
        },
    );
    Ok(doc)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::fmt::persona::NONE;

    #[test]
    fn crc_check_value() {
        // CRC-32/MPEG-2 check value.
        assert_eq!(crc(b"123456789"), 0x0376_E6E7);
    }

    #[test]
    fn round_trip() {
        let mut head = vec![0u8; 0x40];
        head[..4].copy_from_slice(b"DATA");
        head[12..16].copy_from_slice(&0x8000_0000u32.to_le_bytes());
        head[0x10..0x20].copy_from_slice(&[9; 16]);
        head[0x20..0x22].copy_from_slice(&0x40u16.to_le_bytes());
        head[0x2C..0x30].copy_from_slice(&2u32.to_le_bytes());
        let data: Vec<u8> = (0..5000u32).map(|i| (i % 7) as u8).collect();
        let file = pack(&head, &data);
        let (h, d) = unpack(&file).unwrap();
        assert_eq!(d, data);
        assert_eq!(pack(&h, &d), file);
    }

    /// Persona, trait and skill ids show as names, can be changed to another name, and
    /// both copies of the table are written.
    #[test]
    fn names_for_personas_traits_and_skills() {
        let mut d = vec![0u8; DATA_LEN];
        for c in 0..10 {
            d[TABLE + REC * c + 0x10] = c as u8 + 1;
        }
        let slot = TABLE + 0x4C;
        let put = |d: &mut Vec<u8>, o: usize, v: u16| d[o..o + 2].copy_from_slice(&v.to_le_bytes());
        put(&mut d, slot + 2, 81);
        d[slot + 4] = 14;
        put(&mut d, slot + 6, 78);
        put(&mut d, slot + 0x0C, 82);
        put(&mut d, slot + 0x0E, 9999);
        put(&mut d, slot + 0x1A, 442);
        let (a, b) = (COPY..COPY + REC * 10, TABLE..TABLE + REC * 10);
        let table = d[b.clone()].to_vec();
        d[a].copy_from_slice(&table);
        let mut doc = parse(&d).unwrap();
        let get = |doc: &TreeDoc, k: &str| doc.view.pointer(&format!("/Joker/Persona 01/{k}")).cloned();
        assert_eq!(get(&doc, "Persona"), Some("Inugami".into()));
        assert_eq!(get(&doc, "Trait"), Some("Foul Odor".into()));
        assert_eq!(get(&doc, "Skill 1"), Some("Pulinpa".into()));
        assert_eq!(get(&doc, "Skill 2"), Some("#9999".into()));
        assert_eq!(get(&doc, "Skill 3"), Some("None".into()));
        assert_eq!(get(&doc, "Skill 8"), Some("Analysis (#442)".into()), "a navigator's skill has a name but isn't offered");
        assert!(doc.choices("/Joker/Persona 01/Skill 1").is_some_and(|c| !c.contains(&"Analysis (#442)".to_string())));
        doc.set("/Joker/Persona 01/Skill 3", "Pulinpa".into()).unwrap();
        assert_eq!(get(&doc, "Skill 1"), Some("None".into()), "a skill is known once");
        doc.set("/Joker/Persona 01/Skill 1", "Pulinpa".into()).unwrap();
        doc.set("/Joker/Persona 01/Skill 3", "Agi".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        for base in [slot, slot - TABLE + COPY] {
            assert_eq!(u16::from_le_bytes([out[base + 2], out[base + 3]]), 81);
            assert_eq!(u16::from_le_bytes([out[base + 0x10], out[base + 0x11]]), 10);
            assert_eq!(u16::from_le_bytes([out[base + 0x0E], out[base + 0x0F]]), 9999);
        }
        // Names are unique, so every one maps back to a single id.
        for t in [vec![PERSONAS], vec![SKILLS, OTHER_SKILLS], vec![TRAITS]] {
            let t = t.concat();
            let mut n: Vec<&str> = t.iter().map(|e| e.1).collect();
            n.sort();
            n.dedup();
            assert_eq!(n.len(), t.len());
        }
    }

    pub fn blank() -> Vec<u8> {
        let mut d = vec![0u8; DATA_LEN];
        for c in 0..10 {
            for base in [TABLE, COPY] {
                d[base + REC * c + 0x10] = c as u8 + 1;
            }
        }
        d
    }

    /// A Persona picked for an empty slot arrives as it starts out, in use and registered;
    /// putting the slot back leaves the file as it was.
    #[test]
    fn a_new_persona_starts_out_complete() {
        let mut d = blank();
        // The second copy already holds something else in slot 2.
        d[COPY + 0x4C + PERSONA] = 1;
        d[COPY + 0x4C + PERSONA + 2] = 9;
        let mut doc = parse(&d).unwrap();
        assert!(doc.set("/Joker/Persona 01/Level", 5.into()).is_err(), "nothing there yet");
        doc.set("/Joker/Persona 01/Persona", "Jack Frost".into()).unwrap();
        assert!(doc.set("/Joker/Persona 02/Persona", "Jack Frost".into()).is_err(), "one of each");
        doc.set("/Joker/Persona 02/Persona", "Metatron".into()).unwrap();
        assert_eq!(doc.view["Compendium"]["Jack Frost"], true);
        let out = doc.to_bytes().unwrap();
        let first = TABLE + 0x4C;
        let rec = &out[first..first + PERSONA];
        assert_eq!((rec[0], rec[2], rec[4]), (1, 5, 11));
        assert_eq!(u32_at(rec, 8), persona_exp(11) as usize);
        assert_eq!((u16_at(rec, 0x0C), u16_at(rec, 0x0E), u16_at(rec, 0x10), u16_at(rec, 0x12)), (20, 386, 329, 0));
        assert_eq!(rec[0x1C..0x21], [8, 9, 7, 9, 7]);
        assert_eq!(&out[first + ITEM_COPY..first + ITEM_COPY + PERSONA], rec);
        assert_eq!(&out[COMPENDIUM + 4 * PERSONA..COMPENDIUM + 5 * PERSONA], rec);
        assert_eq!(&out[COMPENDIUM + ITEM_COPY + 4 * PERSONA..COMPENDIUM + ITEM_COPY + 5 * PERSONA], rec);
        assert_eq!(out[first + PERSONA + 2], 1);
        assert_eq!(&out[COPY + 0x4C + PERSONA..COPY + 0x4C + 2 * PERSONA], &d[COPY + 0x4C + PERSONA..COPY + 0x4C + 2 * PERSONA]);
        assert_eq!(parse(&out).unwrap().view, doc.view);
        doc.set("/Joker/Persona 01/Level", 12.into()).unwrap();
        assert_eq!(doc.view["Joker"]["Persona 01"]["Experience"], persona_exp(12));
        for (k, v) in [("/Joker/Persona 01/Persona", NONE.into()), ("/Joker/Persona 02/Persona", NONE.into()), ("/Compendium/Jack Frost", false.into()), ("/Compendium/Metatron", false.into())] {
            let v: serde_json::Value = v;
            doc.set(k, v).unwrap();
        }
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    /// Reverting puts back the file's own Persona, in whatever order the values come.
    #[test]
    fn a_carried_persona_comes_back_as_it_was() {
        let mut d = blank();
        let at = TABLE + 0x4C;
        persona::write_form(&mut d[at..at + PERSONA], by_id(FORMS, 5).unwrap(), persona_exp);
        d[at] = 1;
        (d[at + 4], d[at + 8], d[at + 0x20]) = (20, 77, 50);
        let mut doc = parse(&d).unwrap();
        let (was, values) = (doc.view.clone(), doc.view["Joker"]["Persona 01"].clone());
        doc.set("/Joker/Persona 01/Persona", "Metatron".into()).unwrap();
        assert_eq!(doc.view["Joker"]["Persona 01"]["Luck"], 42);
        doc.set("/Compendium/Metatron", false.into()).unwrap();
        for back in [false, true] {
            let mut keys: Vec<_> = values.as_object().unwrap().iter().collect();
            if back {
                keys.reverse();
            }
            let mut doc = doc.clone();
            for (k, v) in keys {
                doc.set(&format!("/Joker/Persona 01/{k}"), v.clone()).unwrap();
            }
            assert_eq!(doc.view, was);
            assert_eq!(doc.to_bytes().unwrap(), d);
        }
    }

    #[test]
    fn a_persona_fits_in_one_slot() {
        let mut d = blank();
        let at = TABLE + 0x4C;
        persona::write_form(&mut d[at..at + PERSONA], by_id(FORMS, 5).unwrap(), persona_exp);
        d[at] = 1;
        let mut doc = parse(&d).unwrap();
        doc.set("/Joker/Persona 01/Persona", "Pixie".into()).unwrap();
        doc.set("/Joker/Persona 02/Persona", "Jack Frost".into()).unwrap();
        // Not even back where the file had it, while another slot holds it.
        assert!(doc.set("/Joker/Persona 01/Persona", "Jack Frost".into()).is_err());
        // Twice in the file: that can be put back.
        d.copy_within(at..at + PERSONA, at + PERSONA);
        let mut doc = parse(&d).unwrap();
        doc.set("/Joker/Persona 01/Persona", "Pixie".into()).unwrap();
        doc.set("/Joker/Persona 01/Persona", "Jack Frost".into()).unwrap();
        assert_eq!(doc.view["Joker"]["Persona 01"], doc.view["Joker"]["Persona 02"]);
    }

    #[test]
    fn levels_bring_their_experience() {
        assert_eq!([4, 5, 15, 30, 36, 45, 60].map(party_exp), [99, 185, 4735, 37810, 65328, 127585, 302410]);
        assert_eq!((persona_exp(1), persona_exp(98), persona_exp(99)), (0, 1_729_921, 1_764_984));
        assert!(FORMS.windows(2).all(|w| w[0].id < w[1].id));
        for f in FORMS {
            assert!(f.skills.iter().all(|s| SKILLS.iter().any(|e| e.0 == *s)) && f.skills.len() <= 8, "{}", f.name);
            assert!(TRAITS.iter().any(|e| e.0 == f.trait_id), "{}", f.name);
        }
        let mut names: Vec<&str> = FORMS.iter().map(|f| f.name).collect();
        names.sort_unstable();
        assert!(names.windows(2).all(|w| w[0] != w[1]));
    }

    /// The load screen shows the protagonist's level from its own copy.
    #[test]
    fn load_screen_level_follows() {
        for flags in [0u32, 3] {
            let mut screen = vec![0u8; SCREEN_LEN];
            screen[9] = 9;
            let text = b"4/24(Sun) Evening,Leblanc\nPLV:9 Player\nPLAY TIME:1h 2m\n";
            screen[SCREEN_TEXT..SCREEN_TEXT + text.len()].copy_from_slice(text);
            let mut head = vec![0u8; 0x40];
            head[..4].copy_from_slice(b"DATA");
            head[0x20..0x22].copy_from_slice(&(0x40 + SCREEN_LEN as u16).to_le_bytes());
            head[0x2C..0x30].copy_from_slice(&flags.to_le_bytes());
            if flags & 1 == 1 {
                let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
                std::io::Write::write_all(&mut z, &screen).unwrap();
                screen = z.finish().unwrap();
                head[0x22..0x24].copy_from_slice(&(0x40 + screen.len() as u16).to_le_bytes());
            }
            head.extend(screen);
            head.resize(align(head.len()), 0);
            let mut d = blank();
            d[TABLE + 0x20] = 9;
            assert!(with_level(&head, &d).is_none(), "nothing to change");
            d[TABLE + 0x20] = 42;
            let (h, back) = unpack(&pack(&head, &d)).unwrap();
            assert_eq!(back, d);
            let raw = if flags & 1 == 1 {
                let mut out = vec![];
                std::io::Read::read_to_end(&mut flate2::read::ZlibDecoder::new(&h[0x40..u16_at(&h, 0x22)]), &mut out).unwrap();
                out
            } else {
                h[0x40..0x40 + SCREEN_LEN].to_vec()
            };
            assert_eq!(raw[9], 42);
            assert!(raw[SCREEN_TEXT..].starts_with(b"4/24(Sun) Evening,Leblanc\nPLV:42 Player\nPLAY TIME:1h 2m\n\0"));
        }
    }

    #[test]
    fn items_confidants_and_social_stats() {
        let mut d = vec![0u8; DATA_LEN];
        for c in 0..10 {
            d[TABLE + REC * c + 0x10] = c as u8 + 1;
        }
        let put = |d: &mut Vec<u8>, o: usize, v: u16| d[o..o + 2].copy_from_slice(&v.to_le_bytes());
        put(&mut d, SOCIAL + 2, 52);
        put(&mut d, SOCIAL + 8, 1200);
        // Ryuji (rank 4) and Igor (story rank 5).
        put(&mut d, CONFIDANTS + 6, 8);
        put(&mut d, CONFIDANTS + 8, 4);
        put(&mut d, CONFIDANTS + 10, 55);
        put(&mut d, CONFIDANTS + 16 + 6, 1);
        put(&mut d, CONFIDANTS + 16 + 8, 5);
        // Consumable 0x2001 (named), 3 held, both copies; an unnamed key item held.
        let medicine = 0x2530 + 1;
        d[medicine] = 3;
        d[medicine + ITEM_COPY] = 3;
        d[0x2930 + 200] = 1;
        let mut doc = parse(&d).unwrap();
        let name = item_name(0x2001).unwrap();
        let ptr = format!("/Items/Consumables/{name}");
        assert_eq!(doc.view.pointer(&ptr).unwrap(), 3);
        assert_eq!(doc.view.pointer("/Social stats/Charm").unwrap(), 52);
        assert!(!doc.editable.contains_key("/Social stats/Kindness"), "out of range: shown only");
        assert_eq!(doc.view.pointer("/Confidants/Chariot (Ryuji)/Rank").unwrap(), 4);
        assert!(doc.editable.contains_key("/Confidants/Chariot (Ryuji)/Rank"));
        assert!(!doc.editable.contains_key("/Confidants/Fool (Igor)/Rank"), "the story sets this one");
        assert_eq!(doc.view.pointer("/Items/Key items/Item 90C8").unwrap(), 1);
        assert!(!doc.editable.contains_key("/Items/Key items/Item 90C8"));
        assert!(doc.view.pointer("/Items/Key items").unwrap().as_object().unwrap().len() == 1, "only held key items");
        assert!(doc.set(&ptr, MAX_ITEM.into()).is_ok());
        assert!(doc.set(&ptr, (MAX_ITEM + 1).into()).is_err());
        doc.set("/Confidants/Chariot (Ryuji)/Rank", 10.into()).unwrap();
        doc.set("/Social stats/Charm", 999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[medicine], 99);
        assert_eq!(out[medicine + ITEM_COPY], 99);
        assert_eq!(u16_at(&out, CONFIDANTS + 8), 10);
        assert_eq!(u16_at(&out, SOCIAL + 2), 999);
        let changed = out.iter().zip(&d).filter(|(a, b)| a != b).count();
        assert_eq!(changed, 5);
        assert_eq!(parse(&out).unwrap().view.pointer(&ptr).unwrap(), 99);
    }

    /// Numbers taken from the sample saves: what new characters start with, and the first card.
    #[test]
    fn item_names_match_the_bag() {
        for (id, name) in [(0x1025, "Normal Rod"), (0x106C, "Leather Whip"), (0x10AD, "Brass Knuckles"), (0x701F, "Model Gun"), (0x7040, "Slingshot"), (0x3001, "Hip Glasses"), (0x9066, "Castle Map"), (0x4001, "Agi")] {
            assert_eq!(item_name(id), Some(name));
        }
        let skill = |id: u16| SKILLS.iter().find(|e| e.0 == id).map(|e| e.1);
        assert_eq!((skill(800), skill(906), skill(987)), (Some("Counter"), Some("Hama Boost"), Some("Almighty Amp")));
    }

    #[test]
    fn item_names_are_sorted() {
        assert!(ITEMS.windows(2).all(|w| w[0].0 < w[1].0));
    }

    /// SAVE_EDITOR_P5R_DIR = a folder of DATAnn/DATA.DAT: every save opens, edits one item,
    /// a Confidant and a social stat, packs and reads back.
    #[test]
    #[ignore]
    fn real_folder() {
        let dir = std::env::var("SAVE_EDITOR_P5R_DIR").unwrap();
        let mut n = 0;
        let mut paths: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path().join("DATA.DAT")).filter(|p| p.exists()).collect();
        paths.sort();
        for path in paths {
            let file = std::fs::read(&path).unwrap();
            let (h, data) = unpack(&file).unwrap();
            let mut doc = parse(&data).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), data);
            let held = |doc: &TreeDoc, g: &str| doc.view.pointer(&format!("/Items/{g}")).and_then(|v| v.as_object().map(|m| m.values().filter(|x| x.as_u64() != Some(0)).count())).unwrap_or(0);
            let conf: Vec<String> = doc.view.pointer("/Confidants").and_then(|v| v.as_object()).map(|m| m.iter().map(|(k, v)| format!("{k} {}", v["Rank"])).collect()).unwrap_or_default();
            println!("{}: social {} | {} | consumables held {} materials {} key {}", path.display(), doc.view["Social stats"], conf.join(", "), held(&doc, "Consumables"), held(&doc, "Materials and treasures"), held(&doc, "Key items"));
            let mut edits = vec![("/Social stats/Guts".to_string(), 77)];
            if let Some(k) = doc.editable.keys().find(|k| k.starts_with("/Items/Consumables/")) {
                edits.push((k.clone(), 42));
            }
            if let Some(k) = doc.editable.keys().find(|k| k.starts_with("/Confidants/")) {
                edits.push((k.clone(), 9));
            }
            for (k, v) in &edits {
                doc.set(k, (*v).into()).unwrap();
            }
            let again = unpack(&pack(&h, &doc.to_bytes().unwrap())).unwrap().1;
            let back = parse(&again).unwrap();
            for (k, v) in &edits {
                assert_eq!(back.view.pointer(k).unwrap(), *v, "{k}");
            }
            assert_eq!(back.view, doc.view);
            // A Persona for the first empty slot, the whole compendium and a new level.
            let mut doc = parse(&data).unwrap();
            doc.set("/Joker/Level", 77.into()).unwrap();
            for f in FORMS {
                let _ = doc.set(&format!("/Compendium/{}", f.name), true.into());
            }
            if let Some(i) = (1..=STOCK).find(|i| doc.view["Joker"][format!("Persona {i:02}")]["Persona"] == NONE) {
                doc.set(&format!("/Joker/Persona {i:02}/Persona"), "Yoshitsune".into()).unwrap();
            }
            let file = pack(&h, &doc.to_bytes().unwrap());
            if let Ok(out) = std::env::var("SAVE_EDITOR_P5R_OUT") {
                let name = path.parent().and_then(|p| p.file_name()).unwrap().to_string_lossy().into_owned();
                std::fs::write(std::path::Path::new(&out).join(name + ".DAT"), &file).unwrap();
            }
            let back = parse(&unpack(&file).unwrap().1).unwrap();
            assert_eq!(back.view, doc.view);
            n += 1;
        }
        assert!(n > 0);
    }

    /// Research aid: SAVE_EDITOR_P5R = a DATA.DAT; writes the data next to it as .plain.
    #[test]
    #[ignore]
    fn real_file() {
        let path = std::env::var("SAVE_EDITOR_P5R").unwrap();
        let d = std::fs::read(&path).unwrap();
        let (h, data) = unpack(&d).expect("unpack");
        println!("head {} data {} flags {:x}", h.len(), data.len(), u32_at(&h, 0x2C));
        let again = pack(&h, &data);
        assert_eq!(unpack(&again).unwrap().1, data);
        let doc = parse(&data).unwrap();
        for k in ["Persona", "Trait", "Skill 1", "Skill 8"] {
            println!("{k}: {:?}", doc.view.pointer(&format!("/Joker/Persona 01/{k}")));
        }
        println!("{:?}", doc.view.pointer("/Ryuji/Persona"));
        std::fs::write(format!("{path}.plain"), &data).unwrap();
        std::fs::write(format!("{path}.head"), &h).unwrap();
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("blank", &blank(), 30);
    }
}
