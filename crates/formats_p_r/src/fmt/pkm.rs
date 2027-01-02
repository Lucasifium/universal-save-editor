//! Pokémon generations 4 to 9: shared data, the Pokémon record formats (PK4 to PK9), their
//! encryption, and the save-independent part of the editing backend.
//!
//! The record layouts, shuffling tables, checksums and string tables follow PKHeX by Kurt
//! (kwsch) and contributors (GPL-3.0). The per-save wrappers (`pkm_nds`, `pkm_3ds`, `pkm_switch`)
//! find where things sit in each kind of save file and hand the rest to this module.

pub use super::crc16_ccitt;
use super::bytes::{le16, le32};
use super::pkm_dex::{Dex, STATES};
use super::pkm_lgpe as lgpe;
use super::pkm_rules::{form_name, form_number, rules, Edition, Rules};
use crate::i18n::tx;
use crate::tree::{esc, int_in, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

pub use super::pokemon3::{exp_for, level_for, NATURES};

/// The note on every save that is exported from a console.
pub const EXPORTED: &str = tx("Checksums and the signature are redone automatically. Changing a Pokémon's level also sets its experience and stats. Use the file you export from your console (Checkpoint, JKSM, JKSV) or from an emulator.");

pub const NONE: &str = "(none)";
pub const STATS: [&str; 6] = ["HP", "Attack", "Defense", "Speed", "Sp. Atk", "Sp. Def"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gen {
    G4,
    G5,
    G6,
    G7,
    G8,
    G9,
    /// Let's Go, Pikachu! and Eevee!, with Generation 7 records but their own data and stats.
    G7b,
    /// Brilliant Diamond and Shining Pearl: Generation 8 records with their own data.
    G8b,
    /// Legends: Arceus, whose records and stats are its own.
    G8a,
}

impl Gen {
    pub fn stored(self) -> usize {
        match self {
            Gen::G4 | Gen::G5 => 136,
            Gen::G6 | Gen::G7 | Gen::G7b => 232,
            Gen::G8 | Gen::G9 | Gen::G8b => 328,
            Gen::G8a => 360,
        }
    }
    pub fn party(self) -> usize {
        match self {
            Gen::G4 => 236,
            Gen::G5 => 220,
            Gen::G6 | Gen::G7 | Gen::G7b => 260,
            Gen::G8 | Gen::G9 | Gen::G8b => 344,
            Gen::G8a => 376,
        }
    }
    fn block(self) -> usize {
        match self {
            Gen::G4 | Gen::G5 => 32,
            Gen::G6 | Gen::G7 | Gen::G7b => 56,
            Gen::G8 | Gen::G9 | Gen::G8b => 80,
            Gen::G8a => 88,
        }
    }
    fn index(self) -> usize {
        self as usize
    }
    pub fn max_species(self) -> usize {
        [493, 649, 721, 807, 898, 1025, 809, 493, 905][self.index()]
    }
}

// ------------------------------------------------------------------ crafting materials

/// The most of one crafting material a bag holds, in Scarlet and Violet and in Legends: Arceus.
pub const MATERIAL_CAP: i64 = 999;

/// What the recipes of Legends: Arceus use up, without berries, treasures and finished items.
pub const SATCHEL_MATERIALS: [&str; 30] = [
    "Apricorn", "Spoiled Apricorn", "Tumblestone", "Black Tumblestone", "Sky Tumblestone", "Iron Chunk", "Red Shard", "Blue Shard",
    "Green Shard", "Wood", "Caster Fern", "Dazzling Honey", "Hearty Grains", "Plump Beans", "Springy Mushroom", "Crunchy Salt",
    "King\u{2019}s Leaf", "Bugwort", "Pop Pod", "Sootfoot Root", "Medicinal Leek", "Vivichoke", "Pep-Up Plant", "Swordcap",
    "Iron Barktongue", "Doppel Bonnets", "Direshroom", "Sand Radish", "Candy Truffle", "Cake-Lure Base",
];

/// The item number of the first TM material that came with the DLC of Scarlet and Violet.
const FIRST_DLC_MATERIAL: usize = 2438;
/// Gimmighoul Coins sit among the TM materials but no TM uses them.
const GIMMIGHOUL_COIN: usize = 2137;

/// The TM materials of Scarlet and Violet: from the base game, and from its DLC.
pub fn tm_materials() -> &'static [HashSet<&'static str>; 2] {
    static M: OnceLock<[HashSet<&'static str>; 2]> = OnceLock::new();
    M.get_or_init(|| {
        let all = |from: usize, to: usize| names().items.iter().enumerate().take(to).skip(from).filter(|i| i.0 != GIMMIGHOUL_COIN).map(|i| i.1.as_str()).collect();
        [all(0, FIRST_DLC_MATERIAL), all(FIRST_DLC_MATERIAL, usize::MAX)]
    })
}

// ------------------------------------------------------------------ names and base stats

pub struct Names {
    pub species: Vec<String>,
    pub moves: Vec<String>,
    pub items: Vec<String>,
    pub abilities: Vec<String>,
    s9n: Vec<i32>,
    s9i: Vec<i32>,
    gen4chars: Vec<char>,
}

pub fn names() -> &'static Names {
    static N: OnceLock<Names> = OnceLock::new();
    N.get_or_init(|| {
        let src = packed_text!("fmt/data/pkm_names.txt");
        let line = |k: &str| src.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("");
        let split = |s: &str| s.split('|').map(str::to_string).collect::<Vec<_>>();
        let nums = |s: &str| s.split(',').filter_map(|x| x.parse().ok()).collect::<Vec<i32>>();
        Names {
            species: split(line("SP=")),
            moves: split(line("MV=")),
            items: split(line("IT=")),
            abilities: split(line("AB=")),
            s9n: nums(line("S9N=")),
            s9i: nums(line("S9I=")),
            gen4chars: include_str!("data/pkm_gen4chars.txt").trim_end_matches('\n').chars().collect(),
        }
    })
}

/// The name at a place of a table, or `#n` when the table has none for it.
pub fn name_of(table: &[String], i: usize) -> String {
    match table.get(i) {
        _ if i == 0 => NONE.into(),
        Some(s) if !s.is_empty() => s.clone(),
        _ => format!("#{i}"),
    }
}

/// The place of a name (case-insensitive) or `#n`.
pub fn index_of(table: &[String], name: &str) -> Option<usize> {
    let n = name.trim();
    if n.eq_ignore_ascii_case(NONE) || n.is_empty() {
        return Some(0);
    }
    if let Some(num) = n.strip_prefix('#') {
        return num.parse().ok().filter(|&i: &usize| i < 0x10000);
    }
    table.iter().position(|s| !s.is_empty() && s.eq_ignore_ascii_case(n))
}

/// One species' row of the base-stat table.
#[derive(Clone, Copy, Debug, Default)]
pub struct Base {
    /// HP, Attack, Defense, Speed, Sp. Atk, Sp. Def
    pub stats: [u16; 6],
    pub growth: u8,
    pub gender: u8,
    pub abil: [u16; 3],
    pub fidx: u16,
    pub fcount: u8,
}

fn personal(g: Gen) -> &'static Vec<Base> {
    static T: OnceLock<[Vec<Base>; 9]> = OnceLock::new();
    &T.get_or_init(|| {
        let raw: [&[u8]; 9] = [
            include_bytes!("data/pkm_pers4.bin"),
            include_bytes!("data/pkm_pers5.bin"),
            include_bytes!("data/pkm_pers6.bin"),
            include_bytes!("data/pkm_pers7.bin"),
            include_bytes!("data/pkm_pers8.bin"),
            include_bytes!("data/pkm_pers9.bin"),
            include_bytes!("data/pkm_pers7b.bin"),
            include_bytes!("data/pkm_pers8b.bin"),
            include_bytes!("data/pkm_pers8a.bin"),
        ];
        std::array::from_fn(|i| {
            raw[i]
                .chunks_exact(18)
                .map(|e| Base {
                    stats: std::array::from_fn(|k| e[k] as u16),
                    growth: e[6],
                    gender: e[7],
                    abil: [u16::from_le_bytes([e[8], e[9]]), u16::from_le_bytes([e[10], e[11]]), u16::from_le_bytes([e[12], e[13]])],
                    fidx: u16::from_le_bytes([e[14], e[15]]),
                    fcount: e[16],
                })
                .collect()
        })
    })[g.index()]
}

/// The number Scarlet and Violet store for a species.
pub fn sv_number(species: usize) -> usize {
    let shift = species.checked_sub(917).and_then(|i| names().s9n.get(i)).copied().unwrap_or(0);
    (species as i32 + shift) as usize
}

/// Base stats of a species and form in a generation's games.
pub fn base_for(g: Gen, species: usize, form: usize) -> Option<Base> {
    let t = personal(g);
    let b = *t.get(species)?;
    if form > 0 && b.fcount as usize > form && b.fidx > 0 {
        if let Some(f) = t.get(b.fidx as usize + form - 1) {
            if f.stats.iter().any(|&s| s != 0) {
                return Some(*f);
            }
        }
    }
    // A species can be in a game in another form only, such as Voltorb in Legends: Arceus, so
    // an empty first form says nothing about the others.
    b.stats.iter().any(|&s| s != 0).then_some(b)
}

pub fn abilities_of(g: Gen, species: usize, form: usize) -> Vec<String> {
    let n = names();
    let Some(b) = base_for(g, species, form) else { return vec![] };
    let mut v: Vec<String> = Vec::new();
    for (i, &a) in b.abil.iter().enumerate() {
        if i == 2 && g == Gen::G4 {
            break;
        }
        if a != 0 {
            let name = name_of(&n.abilities, a as usize);
            if !v.contains(&name) {
                v.push(name);
            }
        }
    }
    v
}

/// The stat a nature raises and the one it lowers (stored order), if they differ.
fn nature_stats(nature: usize) -> Option<(usize, usize)> {
    let (up, down) = (nature / 5 + 1, nature % 5 + 1);
    (up != down).then_some((up, down))
}

/// Stats in Legends: Arceus, where effort levels take the place of EVs.
fn calc_stats_pla(base: &Base, ivs: [u32; 6], effort: [u32; 6], level: u32, nature: usize) -> [u32; 6] {
    const EFFORT: [u32; 11] = [0, 2, 3, 4, 7, 8, 9, 14, 15, 16, 25];
    let lv = level as f32;
    std::array::from_fn(|i| {
        let b = base.stats[i] as f32;
        let steps = EFFORT[(effort[i] + effort_bonus(ivs[i])).min(10) as usize];
        let extra = (((base.stats[i] as f64).sqrt() * steps as f64) as f32 + lv) / 2.5;
        let plain = if i == 0 { ((lv / 100.0 + 1.0) * b + lv) as u32 } else { ((lv / 50.0 + 1.0) * b / 1.5) as u32 };
        let plain = match nature_stats(nature) {
            Some((up, _)) if i == up => plain * 110 / 100,
            Some((_, down)) if i == down => plain * 90 / 100,
            _ => plain,
        };
        extra.round() as u32 + plain
    })
}

/// Effort levels a Legends: Arceus stat starts with, thanks to its IV.
fn effort_bonus(iv: u32) -> u32 {
    match iv {
        31.. => 3,
        26.. => 2,
        20.. => 1,
        _ => 0,
    }
}

/// Stats from base stats, IVs, EVs, level and nature (stored order: HP, Atk, Def, Spe, SpA, SpD).
pub fn calc_stats(g: Gen, species: usize, form: usize, ivs: [u32; 6], evs: [u32; 6], level: u32, nature: usize) -> Option<[u32; 6]> {
    let base = base_for(g, species, form)?;
    if g == Gen::G8a {
        return Some(calc_stats_pla(&base, ivs, evs, level, nature));
    }
    let b = base.stats;
    let mut out = [0; 6];
    for i in 0..6 {
        let core = (2 * b[i] as u32 + ivs[i] + evs[i] / 4) * level / 100;
        out[i] = if i == 0 {
            if species == 292 { 1 } else { core + level + 10 }
        } else {
            let v = core + 5;
            match nature_stats(nature) {
                Some((up, _)) if i == up => v * 110 / 100,
                Some((_, down)) if i == down => v * 90 / 100,
                _ => v,
            }
        };
    }
    Some(out)
}

pub const BALLS: [&str; 38] = [
    "", "Master Ball", "Ultra Ball", "Great Ball", "Poké Ball", "Safari Ball", "Net Ball", "Dive Ball", "Nest Ball", "Repeat Ball", "Timer Ball",
    "Luxury Ball", "Premier Ball", "Dusk Ball", "Heal Ball", "Quick Ball", "Cherish Ball", "Fast Ball", "Level Ball", "Lure Ball", "Heavy Ball",
    "Love Ball", "Friend Ball", "Moon Ball", "Sport Ball", "Dream Ball", "Beast Ball", "Strange Ball",
    // Legends: Arceus
    "Poké Ball (Hisui)", "Great Ball (Hisui)", "Ultra Ball (Hisui)", "Feather Ball", "Wing Ball", "Jet Ball", "Heavy Ball (Hisui)", "Leaden Ball", "Gigaton Ball", "Origin Ball",
];

// ------------------------------------------------------------------ text

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Txt {
    /// Generation 4's own character table, terminated by 0xFFFF.
    G4,
    /// UTF-16 terminated by 0xFFFF (Generation 5).
    U16F,
    /// UTF-16 terminated by 0 (Generation 6 and later).
    U16Z,
}

pub fn decode_text(k: Txt, b: &[u8]) -> Option<String> {
    let mut s = String::new();
    for w in b.chunks_exact(2) {
        let v = u16::from_le_bytes([w[0], w[1]]);
        if v == 0xFFFF || v == 0 {
            break;
        }
        match k {
            Txt::G4 => {
                let c = *names().gen4chars.get(v as usize)?;
                if c == '\u{1}' {
                    return None;
                }
                s.push(c);
            }
            _ => s.push(char::from_u32(v as u32).filter(|c| !c.is_control())?),
        }
    }
    Some(s)
}

/// `len` bytes holding `s` (at most `max` characters), terminated and zero-padded like the game does.
pub fn encode_text(k: Txt, s: &str, max: usize, len: usize) -> Result<Vec<u8>, String> {
    let chars: Vec<char> = s.chars().collect();
    if chars.is_empty() {
        return Err(problem!(Empty).into());
    }
    if chars.len() > max {
        return Err(format!("a name can have {max} letters at most"));
    }
    let mut out = vec![0u8; len];
    for (i, &c) in chars.iter().enumerate() {
        let v: u16 = match k {
            Txt::G4 => {
                let t = &names().gen4chars;
                t.iter().position(|&x| x == c && x != '\u{1}').ok_or_else(|| format!("the game can't show \u{201C}{c}\u{201D}"))? as u16
            }
            _ => {
                let mut b = [0u16; 2];
                let e = c.encode_utf16(&mut b);
                if e.len() != 1 || c.is_control() {
                    return Err(format!("the game can't show \u{201C}{c}\u{201D}"));
                }
                b[0]
            }
        };
        out[i * 2..i * 2 + 2].copy_from_slice(&v.to_le_bytes());
    }
    if chars.len() * 2 < len {
        let term: u16 = if k == Txt::U16Z { 0 } else { 0xFFFF };
        out[chars.len() * 2..chars.len() * 2 + 2].copy_from_slice(&term.to_le_bytes());
    }
    Ok(out)
}

// ------------------------------------------------------------------ record encryption

const BLOCK_POS: [u8; 96] = [
    0, 1, 2, 3, 0, 1, 3, 2, 0, 2, 1, 3, 0, 3, 1, 2, 0, 2, 3, 1, 0, 3, 2, 1, 1, 0, 2, 3, 1, 0, 3, 2, 2, 0, 1, 3, 3, 0, 1, 2, 2, 0, 3, 1, 3, 0, 2, 1, 1, 2,
    0, 3, 1, 3, 0, 2, 2, 1, 0, 3, 3, 1, 0, 2, 2, 3, 0, 1, 3, 2, 0, 1, 1, 2, 3, 0, 1, 3, 2, 0, 2, 1, 3, 0, 3, 1, 2, 0, 2, 3, 1, 0, 3, 2, 1, 0,
];

fn crypt(data: &mut [u8], mut seed: u32) {
    for w in data.chunks_exact_mut(2) {
        seed = seed.wrapping_mul(0x41C6_4E6D).wrapping_add(0x6073);
        let x = (seed >> 16) as u16;
        let v = u16::from_le_bytes([w[0], w[1]]) ^ x;
        w.copy_from_slice(&v.to_le_bytes());
    }
}

fn shuffle(g: Gen, body: &[u8], sv: usize, inverse: bool) -> Vec<u8> {
    let bs = g.block();
    let sv = sv % 24;
    let pos = &BLOCK_POS[sv * 4..sv * 4 + 4];
    let mut out = vec![0u8; body.len()];
    for i in 0..4 {
        let p = pos[i] as usize;
        if inverse {
            out[p * bs..(p + 1) * bs].copy_from_slice(&body[i * bs..(i + 1) * bs]);
        } else {
            out[i * bs..(i + 1) * bs].copy_from_slice(&body[p * bs..(p + 1) * bs]);
        }
    }
    out
}

/// Decrypted record (stored or party length).
pub fn decrypt(g: Gen, enc: &[u8]) -> Vec<u8> {
    let st = g.stored();
    let mut out = enc.to_vec();
    let pv = le32(enc, 0);
    let sv = ((pv >> 13) & 31) as usize;
    let seed = if matches!(g, Gen::G4 | Gen::G5) { le16(enc, 6) as u32 } else { pv };
    let mut body = enc[8..st].to_vec();
    crypt(&mut body, seed);
    let body = shuffle(g, &body, sv, false);
    out[8..st].copy_from_slice(&body);
    if enc.len() > st {
        crypt(&mut out[st..], pv);
    }
    out
}

/// Encrypted record from a decrypted one; the checksum must already be right.
pub fn encrypt(g: Gen, dec: &[u8]) -> Vec<u8> {
    let st = g.stored();
    let mut out = dec.to_vec();
    let pv = le32(dec, 0);
    let sv = ((pv >> 13) & 31) as usize;
    let seed = if matches!(g, Gen::G4 | Gen::G5) { le16(dec, 6) as u32 } else { pv };
    let mut body = shuffle(g, &dec[8..st], sv, true);
    crypt(&mut body, seed);
    out[8..st].copy_from_slice(&body);
    if dec.len() > st {
        crypt(&mut out[st..], pv);
    }
    out
}

pub fn record_checksum(d: &[u8], g: Gen) -> u16 {
    d[8..g.stored()].chunks_exact(2).fold(0u16, |a, w| a.wrapping_add(u16::from_le_bytes([w[0], w[1]])))
}

// ------------------------------------------------------------------ record layout

/// Where things sit inside a decrypted record.
pub struct Lay {
    pub species: usize,
    pub item: usize,
    pub tid: usize,
    pub sid: usize,
    pub exp: usize,
    pub friend: usize,
    /// From Generation 6: whether someone other than its first trainer has it, and its friendship with them.
    pub handler: Option<(usize, usize)>,
    pub ability: usize,
    pub ability_u16: bool,
    pub pid: usize,
    pub evs: usize,
    pub moves: usize,
    pub pp: usize,
    pub ppups: usize,
    pub iv: usize,
    /// Stats raised to the most by Hyper Training, one bit each
    pub hyper: Option<usize>,
    pub nick: usize,
    pub nature: Option<usize>,
    pub form: usize,
    /// byte with gender in bits 1..2
    pub gender: usize,
    pub level: usize,
    pub hp_cur: usize,
    pub hp_max: usize,
}

pub fn lay(g: Gen) -> &'static Lay {
    const L4: Lay = Lay { species: 8, item: 0xA, tid: 0xC, sid: 0xE, exp: 0x10, friend: 0x14, handler: None, ability: 0x15, ability_u16: false, pid: 0, evs: 0x18, moves: 0x28, pp: 0x30, ppups: 0x34, iv: 0x38, hyper: None, nick: 0x48, nature: None, form: 0x40, gender: 0x40, level: 0x8C, hp_cur: 0x8E, hp_max: 0x90 };
    const L5: Lay = Lay { nature: Some(0x41), ..L4 };
    const L6: Lay = Lay { species: 8, item: 0xA, tid: 0xC, sid: 0xE, exp: 0x10, friend: 0xCA, handler: Some((0x93, 0xA2)), ability: 0x14, ability_u16: false, pid: 0x18, evs: 0x1E, moves: 0x5A, pp: 0x62, ppups: 0x66, iv: 0x74, hyper: None, nick: 0x40, nature: Some(0x1C), form: 0x1D, gender: 0x1D, level: 0xEC, hp_cur: 0xF0, hp_max: 0xF2 };
    const L7: Lay = Lay { hyper: Some(0xDE), ..L6 };
    // Awakening Values sit where the later games' EVs would, after the unused EVs.
    const L7B: Lay = Lay { evs: 0x24, ..L6 };
    const L8: Lay = Lay { species: 8, item: 0xA, tid: 0xC, sid: 0xE, exp: 0x10, friend: 0x112, handler: Some((0xC4, 0xC8)), ability: 0x14, ability_u16: true, pid: 0x1C, evs: 0x26, moves: 0x72, pp: 0x7A, ppups: 0x7E, iv: 0x8C, hyper: Some(0x126), nick: 0x58, nature: Some(0x21), form: 0x24, gender: 0x22, level: 0x148, hp_cur: 0x8A, hp_max: 0x14A };
    // Effort levels in place of the EVs, which are still there at 0x26.
    const L8A: Lay = Lay { friend: 0x12A, handler: Some((0xD4, 0xD8)), evs: 0xA4, moves: 0x54, pp: 0x5C, ppups: 0x86, iv: 0x94, hyper: Some(0x13E), nick: 0x60, level: 0x168, hp_cur: 0x92, hp_max: 0x16A, ..L8 };
    match g {
        Gen::G4 => &L4,
        Gen::G5 => &L5,
        Gen::G6 => &L6,
        Gen::G7 => &L7,
        Gen::G7b => &L7B,
        Gen::G8 | Gen::G9 | Gen::G8b => &L8,
        Gen::G8a => &L8A,
    }
}

/// A decrypted Pokémon record.
#[derive(Clone)]
pub struct Pk {
    pub g: Gen,
    pub d: Vec<u8>,
}

impl Pk {
    pub fn read(g: Gen, raw: &[u8], off: usize, party: bool) -> Option<Self> {
        let len = if party { g.party() } else { g.stored() };
        let enc = raw.get(off..off + len)?;
        Some(Self { g, d: decrypt(g, enc) })
    }
    pub fn u8(&self, o: usize) -> u32 {
        self.d[o] as u32
    }
    pub fn u16(&self, o: usize) -> u32 {
        le16(&self.d, o) as u32
    }
    pub fn u32(&self, o: usize) -> u32 {
        le32(&self.d, o)
    }
    pub fn put(&mut self, o: usize, size: usize, v: u32) {
        self.d[o..o + size].copy_from_slice(&v.to_le_bytes()[..size]);
    }
    pub fn pid(&self) -> u32 {
        self.u32(lay(self.g).pid)
    }
    pub fn checksum_ok(&self) -> bool {
        le16(&self.d, 6) == record_checksum(&self.d, self.g)
    }
    pub fn species(&self) -> usize {
        let raw = self.u16(lay(self.g).species) as usize;
        if self.g == Gen::G9 {
            let n = names();
            if raw >= 917 {
                if let Some(&d) = n.s9i.get(raw - 917) {
                    return (raw as i32 + d) as usize;
                }
            }
        }
        raw
    }
    pub fn set_species(&mut self, nat: usize) {
        let raw = if self.g == Gen::G9 { sv_number(nat) } else { nat };
        self.put(lay(self.g).species, 2, raw as u32);
    }
    pub fn form(&self) -> usize {
        let l = lay(self.g);
        match self.g {
            Gen::G4 | Gen::G5 | Gen::G6 | Gen::G7 | Gen::G7b => (self.u8(l.form) >> 3) as usize,
            _ => self.u16(l.form) as usize,
        }
    }
    pub fn exp(&self) -> u32 {
        self.u32(lay(self.g).exp)
    }
    pub fn ivs(&self) -> [u32; 6] {
        let w = self.u32(lay(self.g).iv);
        std::array::from_fn(|i| (w >> (5 * i)) & 31)
    }
    pub fn evs(&self) -> [u32; 6] {
        let o = lay(self.g).evs;
        std::array::from_fn(|i| self.u8(o + i))
    }
    pub fn is_egg(&self) -> bool {
        self.u32(lay(self.g).iv) >> 30 & 1 == 1
    }
    pub fn nature(&self) -> usize {
        match lay(self.g).nature {
            Some(o) => (self.u8(o) as usize).min(24),
            None => (self.pid() % 25) as usize,
        }
    }
    pub fn shiny(&self) -> bool {
        let l = lay(self.g);
        let (tid, sid, pid) = (self.u16(l.tid), self.u16(l.sid), self.pid());
        shines(self.g, tid, sid, pid)
    }
    pub fn ball(&self) -> usize {
        match self.g {
            Gen::G4 => {
                let h = self.u8(0x86);
                (if h != 0 { h } else { self.u8(0x83) }) as usize
            }
            Gen::G5 => self.u8(0x83) as usize,
            Gen::G6 | Gen::G7 | Gen::G7b => self.u8(0xDC) as usize,
            Gen::G8a => self.u8(0x137) as usize,
            _ => self.u8(0x124) as usize,
        }
    }
    pub fn set_ball(&mut self, v: usize) {
        let v = v as u32;
        match self.g {
            Gen::G4 => {
                // The balls of HeartGold and SoulSilver show as Poké Balls in the other games.
                self.put(0x83, 1, if v > 16 { 4 } else { v });
                if self.u8(0x86) != 0 || v > 16 {
                    self.put(0x86, 1, v);
                }
            }
            Gen::G5 => self.put(0x83, 1, v),
            Gen::G6 | Gen::G7 | Gen::G7b => self.put(0xDC, 1, v),
            Gen::G8a => self.put(0x137, 1, v),
            _ => self.put(0x124, 1, v),
        }
    }
    /// Gender as the game stores it: 0 male, 1 female, 2 genderless.
    pub fn gender(&self) -> u32 {
        (self.u8(lay(self.g).gender) >> self.gender_bit()) & 3
    }
    /// Generation 8 has one more flag in front of the gender.
    fn gender_bit(&self) -> u32 {
        if matches!(self.g, Gen::G8 | Gen::G8b | Gen::G8a) { 2 } else { 1 }
    }
    pub fn set_gender(&mut self, v: u32) {
        let (o, bit) = (lay(self.g).gender, self.gender_bit());
        let cur = self.u8(o) & !(3 << bit);
        self.put(o, 1, cur | v << bit);
    }
    pub fn set_form(&mut self, form: usize) {
        let l = lay(self.g);
        match self.g {
            Gen::G4 | Gen::G5 | Gen::G6 | Gen::G7 | Gen::G7b => {
                let rest = self.u8(l.form) & 7;
                self.put(l.form, 1, rest | (form as u32) << 3);
            }
            _ => self.put(l.form, 2, form as u32),
        }
    }
    /// Where the friendship with whoever has it now is.
    pub fn friendship_at(&self) -> usize {
        let l = lay(self.g);
        match l.handler {
            Some((other, at)) if self.u8(other) != 0 => at,
            _ => l.friend,
        }
    }
    /// Which stats Hyper Training raised.
    pub fn hyper(&self) -> [bool; 6] {
        let bits = lay(self.g).hyper.map_or(0, |o| self.u8(o));
        HYPER_BITS.map(|b| bits >> b & 1 == 1)
    }
    /// Which of the species' abilities it has: 0, 1, or 2 for the hidden one.
    fn ability_slot(&self) -> usize {
        let number = match self.g {
            Gen::G4 | Gen::G5 => 0,
            Gen::G6 | Gen::G7 | Gen::G7b => self.u8(0x15) & 7,
            _ => self.u8(0x16) & 7,
        };
        match number {
            1 => 0,
            2 => 1,
            4 => 2,
            _ => base_for(self.g, self.species(), self.form()).and_then(|b| b.abil.iter().position(|&a| a as usize == self.ability_id())).unwrap_or(0),
        }
    }
    /// Notes which of the species' abilities it has (the games from Generation 5 keep that too).
    fn note_ability_slot(&mut self) {
        let Some(b) = base_for(self.g, self.species(), self.form()) else { return };
        let (mut id, was) = (self.ability_id(), self.ability_slot());
        // Two abilities can share a name, such as the As One of each Calyrex: then it's the one this Pokémon has.
        let name = |i: usize| name_of(&names().abilities, i);
        if !b.abil.iter().any(|&a| a as usize == id) {
            if let Some(&same) = b.abil.iter().find(|&&a| a != 0 && name(a as usize) == name(id)) {
                id = same as usize;
                let l = lay(self.g);
                self.put(l.ability, if l.ability_u16 { 2 } else { 1 }, same as u32);
            }
        }
        let slot = if b.abil[was] as usize == id { was } else { b.abil.iter().position(|&a| a as usize == id).unwrap_or(0) };
        match self.g {
            Gen::G4 | Gen::G7b => {}
            Gen::G5 => {
                let cur = self.u8(0x42) & !1;
                self.put(0x42, 1, cur | u32::from(slot == 2));
            }
            Gen::G6 | Gen::G7 => self.put(0x15, 1, 1 << slot),
            Gen::G8 | Gen::G9 | Gen::G8b | Gen::G8a => {
                let cur = self.u8(0x16) & !7;
                self.put(0x16, 1, cur | 1 << slot);
            }
        }
    }
    /// Legends: Arceus keeps the height and weight that follow from the species and its size.
    fn resize(&mut self) {
        let (species, form) = (self.species(), self.form());
        let Some(b) = base_for(self.g, species, form) else { return };
        let row = if form > 0 && b.fidx > 0 { b.fidx as usize + form - 1 } else { species };
        let sizes = include_bytes!("data/pkm_size8a.bin");
        let average = |o: usize| sizes.get(row * 4 + o..row * 4 + o + 2).map_or(0.0, |s| u16::from_le_bytes([s[0], s[1]]) as f32);
        let scale = |v: u32| v as f32 / 255.0 * 0.400_000_04 + 0.8;
        let (tall, heavy) = (scale(self.u8(0x50)), scale(self.u8(0x51)));
        self.put(0xAC, 4, (tall * average(0)).to_bits());
        self.put(0xB0, 4, (average(2) * (tall * heavy)).to_bits());
    }
    /// Index of the ability among all of them.
    pub fn ability_id(&self) -> usize {
        let l = lay(self.g);
        if l.ability_u16 { self.u16(l.ability) as usize } else { self.u8(l.ability) as usize }
    }
    pub fn seal(&mut self) {
        let sum = record_checksum(&self.d, self.g);
        self.d[6..8].copy_from_slice(&sum.to_le_bytes());
    }
    pub fn encrypted(&mut self) -> Vec<u8> {
        self.seal();
        encrypt(self.g, &self.d)
    }
    /// The language of the game it was caught in.
    fn language(&self) -> u8 {
        self.d[match self.g {
            Gen::G4 | Gen::G5 => 0x17,
            Gen::G6 | Gen::G7 | Gen::G7b => 0xE3,
            Gen::G8 | Gen::G8b => 0xE2,
            Gen::G8a => 0xF2,
            Gen::G9 => 0xD5,
        }]
    }
    pub fn text(&self, o: usize, len: usize) -> Option<String> {
        decode_text(txt_kind(self.g), &self.d[o..o + len])
    }
}

/// Hyper Training bits in the order the stats are kept here.
const HYPER_BITS: [u32; 6] = [0, 1, 2, 5, 3, 4];

/// The gender that goes with a personality value, which decides it in Generations 4 and 5.
fn gender_by_pid(g: Gen, species: usize, pid: u32) -> u32 {
    match base_for(g, species, 0).map(|b| b.gender) {
        Some(255) => 2,
        Some(254) => 1,
        Some(r) if r > 0 && pid & 0xFF < r as u32 => 1,
        _ => 0,
    }
}

/// The gender a Pokémon that was `was` has as another species: the same where there is a choice.
pub fn gender_as(g: Gen, species: usize, was: u32) -> u32 {
    match base_for(g, species, 0).map(|b| b.gender) {
        _ if form_is_gender(species) => was & 1,
        Some(255) => 2,
        Some(254) => 1,
        Some(0) => 0,
        _ if was == 2 => 0,
        _ => was,
    }
}

fn gender_name(v: u32) -> &'static str {
    ["Male", "Female"].get(v as usize).copied().unwrap_or(tx("Genderless"))
}

pub fn txt_kind(g: Gen) -> Txt {
    match g {
        Gen::G4 => Txt::G4,
        Gen::G5 => Txt::U16F,
        _ => Txt::U16Z,
    }
}

/// Are the species called what they are in English in this language (as the games number them)?
/// They are in Italian and Spanish, but not in Japanese, French, German, Korean and Chinese.
pub fn english_species(language: u8) -> bool {
    !matches!(language, 1 | 3 | 5 | 8 | 9 | 10)
}

/// Bytes of a Pokémon nickname / trainer name field.
pub fn nick_len(g: Gen) -> (usize, usize) {
    // (bytes, characters)
    match g {
        Gen::G4 | Gen::G5 => (22, 10),
        Gen::G6 | Gen::G7 | Gen::G7b => (26, 12),
        Gen::G8 | Gen::G9 | Gen::G8b | Gen::G8a => (26, 12),
    }
}

// ------------------------------------------------------------------ backend

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Species,
    /// Normal or Alolan (Let's Go)
    Form,
    Nickname,
    HeldItem,
    Experience,
    Friendship,
    Move(usize),
    Pp(usize),
    PpUp(usize),
    Ev(usize),
    Iv(usize),
    Ability,
    Nature,
    Shiny,
    Ball,
    Level,
    CurrentHp,
    Stat(usize),
    /// Combat Points (Let's Go)
    Cp,
    Gender,
    /// A stat raised by Hyper Training (from Generation 7)
    Hyper(usize),
    /// Sword and Shield
    DynamaxLevel,
    Gigantamax,
    /// Scarlet and Violet
    Tera,
}

/// How an item slot is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// u16 item id, u16 quantity
    Pair,
    /// u32: item id in the low 10 bits, quantity in the next 10, then flags (Generation 7)
    Packed7,
    /// u32: item id in the low 11 bits, quantity in the 10 bits from bit 15, then flags (Sword / Shield)
    Swsh,
    /// 16-byte record whose item id is its position: pouch, quantity (u32 at +4), flags (Scarlet / Violet).
    /// Here is the pouch that goes with it.
    Sv(u8),
    /// 16-byte record whose item id is its position: quantity, seen, favourite, place in the pocket (Brilliant Diamond / Shining Pearl)
    Bdsp,
}

/// A bag pocket with a list of slots: where it is and which of the game's pockets.
#[derive(Clone, Debug)]
pub struct SlotPocket {
    pub kind: usize,
    pub off: usize,
    pub slots: usize,
    pub slot: Slot,
}


#[derive(Clone, Debug)]
pub enum Field {
    /// Unsigned integer of `size` bytes at a file offset.
    Int { off: usize, size: usize, max: u32 },
    Text { off: usize, bytes: usize, chars: usize, kind: Txt },
    /// Boy / Girl trainer byte (0 / 1).
    Gender { off: usize },
    Bit { off: usize, bit: u8 },
    ItemId { off: usize, slot: Slot },
    /// `id` is the item, where each has a place of its own (0 otherwise).
    ItemQty { off: usize, slot: Slot, max: u32, id: usize },
    Mon { mon: usize, part: Part },
    /// How far a species is in the Pokédex
    Dex { species: usize },
}

#[derive(Clone, Debug)]
pub struct Mon {
    pub off: usize,
    pub party: bool,
    pub ptr: String,
}

/// How the edited bytes become a file again (checksums, re-encryption).
#[derive(Clone, Debug)]
pub struct Finish(pub fn(&mut Vec<u8>, &[usize]) -> Result<Vec<u8>, String>, pub Vec<usize>);

#[derive(Clone, Debug)]
pub struct PkBackend {
    pub gen: Gen,
    pub raw: Vec<u8>,
    pub fields: Vec<Field>,
    pub mons: Vec<Mon>,
    /// What the game has; `None` for Let's Go, whose rules are in `pkm_lgpe`.
    pub rules: Option<&'static Rules>,
    pub pockets: Vec<SlotPocket>,
    pub dex: Option<Dex>,
    pub finish: Finish,
}

fn as_str(v: &Value) -> Result<&str, String> {
    v.as_str().ok_or_else(|| problem!(Text).into())
}

fn num_at(view: &Value, ptr: &str) -> u32 {
    view.pointer(ptr).and_then(Value::as_u64).unwrap_or(0) as u32
}

fn slot_get(raw: &[u8], off: usize, slot: Slot) -> (usize, u32) {
    match slot {
        Slot::Pair => (le16(raw, off) as usize, le16(raw, off + 2) as u32),
        Slot::Packed7 => {
            let v = le32(raw, off);
            ((v & 0x3FF) as usize, (v >> 10) & 0x3FF)
        }
        Slot::Swsh => {
            let v = le32(raw, off);
            ((v & 0x7FF) as usize, (v >> 15) & 0x3FF)
        }
        Slot::Sv(_) => (0, le32(raw, off + 4)),
        Slot::Bdsp => (0, le32(raw, off)),
    }
}

fn slot_put(raw: &mut [u8], off: usize, slot: Slot, id: Option<usize>, count: Option<u32>) {
    match slot {
        Slot::Pair => {
            if let Some(i) = id {
                raw[off..off + 2].copy_from_slice(&(i as u16).to_le_bytes());
            }
            if let Some(c) = count {
                raw[off + 2..off + 4].copy_from_slice(&(c as u16).to_le_bytes());
            }
        }
        Slot::Swsh => {
            let mut v = le32(raw, off);
            if let Some(i) = id {
                v = v & !0x7FF | (i as u32 & 0x7FF);
            }
            if let Some(c) = count {
                v = v & !(0x3FF << 15) | ((c & 0x3FF) << 15);
            }
            raw[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }
        Slot::Sv(pouch) => {
            if let Some(c) = count {
                raw[off + 4..off + 8].copy_from_slice(&c.to_le_bytes());
                let flags = le32(raw, off + 8);
                // An item you never had is new, and goes in its pouch now.
                if c > 0 && flags & 4 == 0 {
                    raw[off..off + 4].copy_from_slice(&(pouch as u32).to_le_bytes());
                    raw[off + 8..off + 12].copy_from_slice(&(flags | 5).to_le_bytes());
                }
            }
        }
        Slot::Bdsp => {
            if let Some(c) = count {
                raw[off..off + 4].copy_from_slice(&c.to_le_bytes());
            }
        }
        Slot::Packed7 => {
            let mut v = le32(raw, off);
            if let Some(i) = id {
                v = v & !0x3FF | (i as u32 & 0x3FF);
            }
            if let Some(c) = count {
                v = v & !(0x3FF << 10) | ((c & 0x3FF) << 10);
            }
            raw[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }
    }
}

/// Do this generation's records have the gender in a place of its own?
fn keeps_gender(g: Gen) -> bool {
    !matches!(g, Gen::G4 | Gen::G5)
}

impl PkBackend {
    fn p(&self, mon: usize, key: &str) -> String {
        format!("{}/{}", self.mons[mon].ptr, key)
    }
    /// Stats and CP after a change to a Let's Go Pokémon that is now at `level`.
    fn lgpe_stats(&self, mon: usize, view: &Value, species: usize, form: usize, level: u32) -> Vec<(String, Value)> {
        let p = |k: &str| self.p(mon, k);
        let six = |group: &str| std::array::from_fn(|i| num_at(view, &p(&format!("{group}/{}", STATS[i]))));
        let nature = view.pointer(&p("Nature")).and_then(Value::as_str).and_then(|n| NATURES.iter().position(|x| *x == n)).unwrap_or(0);
        let now = lgpe::Mon { species, form, ivs: six("IVs"), avs: six("AVs"), level, nature, friendship: num_at(view, &p("Friendship")) };
        let Some((stats, cp)) = self.stored(mon).and_then(|pk| lgpe::stats(&pk, &now)) else { return vec![] };
        let (most, hp) = (num_at(view, &p("Stats/Max HP")), num_at(view, &p("Stats/Current HP")));
        // Damage stays, but a Pokémon that could still fight doesn't faint over an edit.
        let hp = if hp == 0 { 0 } else { stats[0].saturating_sub(most.saturating_sub(hp)).max(1) };
        let mut out = vec![(p("Stats/Max HP"), Value::from(stats[0])), (p("Stats/Current HP"), Value::from(hp)), (p("Stats/CP"), Value::from(cp))];
        out.extend((1..6).map(|i| (p(&format!("Stats/{}", STATS[i])), Value::from(stats[i]))));
        out
    }
    /// The slot at `off`, and the pocket it is in.
    fn slot_at(&self, off: usize) -> Option<(&SlotPocket, usize, &'static Rules)> {
        let p = self.pockets.iter().find(|p| (p.off..p.off + p.slots * 4).contains(&off))?;
        Some((p, (off - p.off) / 4, self.rules?))
    }
    fn slot_ptr(r: &Rules, p: &SlotPocket, slot: usize, what: &str) -> String {
        format!("/Bag/{}/Slot {}/{what}", esc(r.pockets[p.kind].title), slot + 1)
    }
    fn item_in(r: &Rules, p: &SlotPocket, slot: usize, view: &Value) -> usize {
        view.pointer(&Self::slot_ptr(r, p, slot, "Item")).and_then(Value::as_str).and_then(|n| r.item_id(n)).unwrap_or(0)
    }
    /// The ability a Pokémon has once it is another species or form: the same one if it can, or the one in the same place.
    fn ability_after(&self, mon: usize, species: usize, form: usize, view: &Value) -> Option<String> {
        let now = view.pointer(&self.p(mon, "Ability"))?.as_str()?;
        let b = base_for(self.gen, species, form)?;
        let name = |a: u16| name_of(&names().abilities, a as usize);
        if b.abil.iter().any(|&a| a != 0 && name(a) == now) {
            return None;
        }
        let slot = self.stored(mon).map_or(0, |pk| pk.ability_slot());
        let same = b.abil[slot];
        Some(name(if same == 0 || slot == 2 && self.gen == Gen::G4 { b.abil[0] } else { same }))
    }
    /// A Pokémon without a nickname of its own is called what its species is. One from a game in a
    /// language whose names aren't here keeps the name it has.
    fn nickname_after(&self, mon: usize, species: usize, view: &Value) -> Option<String> {
        let now = view.pointer(&self.p(mon, "Nickname"))?.as_str()?;
        if view.pointer(&self.p(mon, "Egg")).is_some() || !names().species[1..].iter().any(|s| s.eq_ignore_ascii_case(now)) {
            return None;
        }
        if !self.stored(mon).is_some_and(|pk| english_species(pk.language())) {
            return None;
        }
        let name = &names().species[species];
        Some(if self.gen == Gen::G4 { name.to_uppercase() } else { name.clone() })
    }
    fn species_in(&self, mon: usize, view: &Value) -> usize {
        view.pointer(&self.p(mon, "Species")).and_then(Value::as_str).and_then(|s| index_of(&names().species, s)).unwrap_or(0)
    }
    /// The Pokémon as it is in the file.
    fn stored(&self, mon: usize) -> Option<Pk> {
        let m = self.mons.get(mon)?;
        Pk::read(self.gen, &self.raw, m.off, m.party)
    }
    fn form_in(&self, mon: usize, view: &Value) -> usize {
        if self.gen == Gen::G7b {
            let name = view.pointer(&self.p(mon, "Form")).and_then(Value::as_str).unwrap_or_default();
            return lgpe::form_number(self.species_in(mon, view), name);
        }
        view.pointer(&self.p(mon, "Form")).and_then(Value::as_str).and_then(|f| form_number(self.species_in(mon, view), f)).unwrap_or(0)
    }
    /// Stats a Pokémon has at `level` with everything else as shown.
    fn stats_in(&self, mon: usize, view: &Value, species: usize, form: usize, level: u32, efforts: [u32; 6]) -> Option<[u32; 6]> {
        let at = |group: &str, i: usize| view.pointer(&self.p(mon, &format!("{group}/{}", STATS[i])));
        let mut ivs: [u32; 6] = std::array::from_fn(|i| at("IVs", i).and_then(Value::as_u64).unwrap_or(0) as u32);
        for (i, iv) in ivs.iter_mut().enumerate() {
            if at("Hyper Training", i) == Some(&Value::Bool(true)) {
                *iv = 31;
            }
        }
        let nature = view.pointer(&self.p(mon, "Nature")).and_then(Value::as_str).and_then(|n| NATURES.iter().position(|x| *x == n)).unwrap_or(0);
        calc_stats(self.gen, species, form, ivs, efforts, level, nature)
    }
    fn move_in(&self, mon: usize, i: usize, view: &Value) -> usize {
        view.pointer(&self.p(mon, &format!("Moves/Move {}", i + 1))).and_then(Value::as_str).and_then(|s| index_of(&names().moves, s)).unwrap_or(0)
    }
    fn full_pp(&self, mon: usize, i: usize, view: &Value) -> u32 {
        let ups = num_at(view, &self.p(mon, &format!("Moves/PP Ups {}", i + 1)));
        let id = self.move_in(mon, i, view);
        self.rules.map_or_else(|| lgpe::full_pp(id, ups), |r| r.full_pp(id, ups))
    }

    fn check_bag(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        let (Field::ItemId { off, .. } | Field::ItemQty { off, .. }) = &self.fields[leaf] else { return Ok(()) };
        let is_item = matches!(self.fields[leaf], Field::ItemId { .. });
        if self.gen == Gen::G7b {
            return if is_item { lgpe::check_item_with(*off, as_str(v)?, view) } else { lgpe::check_quantity(*off, v.as_i64().unwrap_or(-1), view) };
        }
        let Some((p, slot, r)) = self.slot_at(*off) else { return Ok(()) };
        if !is_item {
            return match Self::item_in(r, p, slot, view) {
                0 => int_in(v, 0, 0, "Quantity"),
                id => int_in(v, 1, r.most_of(p.kind, id) as i128, "Quantity"),
            }
            .map(|_| ());
        }
        let id = r.item_id(as_str(v)?).unwrap_or(0);
        if id != 0 && (0..p.slots).any(|s| s != slot && Self::item_in(r, p, s, view) == id) {
            return Err(problem!(AlreadyThere, fmt "\u{201C}{}\u{201D} is already in this pocket", as_str(v)?));
        }
        if id != 0 && slot > 0 && !r.has_gaps() && Self::item_in(r, p, slot - 1, view) == 0 {
            return Err("fill the free slot before this one first".into());
        }
        Ok(())
    }
    /// What else changes in a pocket after picking an item for the slot at `off`: a new item comes with a
    /// quantity, and the ones after a slot that was emptied move up.
    fn pocket_after(&self, off: usize, view: &Value) -> Vec<(String, Value)> {
        let Some((p, slot, r)) = self.slot_at(off) else { return vec![] };
        let quantity = |s: usize| num_at(view, &Self::slot_ptr(r, p, s, "Quantity"));
        let id = Self::item_in(r, p, slot, view);
        if id != 0 {
            return vec![(Self::slot_ptr(r, p, slot, "Quantity"), Value::from(quantity(slot).clamp(1, r.most_of(p.kind, id))))];
        }
        if r.has_gaps() {
            return vec![(Self::slot_ptr(r, p, slot, "Quantity"), Value::from(0))];
        }
        let after: Vec<(String, u32)> = (slot + 1..p.slots).map(|s| (Self::item_in(r, p, s, view), s)).take_while(|i| i.0 != 0).map(|(id, s)| (r.item_name(id), quantity(s))).collect();
        let last = slot + after.len();
        let moved = after.into_iter().chain([(NONE.to_string(), 0)]).enumerate();
        debug_assert!(last < p.slots);
        moved.flat_map(|(i, (item, n))| [(Self::slot_ptr(r, p, slot + i, "Item"), Value::from(item)), (Self::slot_ptr(r, p, slot + i, "Quantity"), Value::from(n))]).collect()
    }
    /// The games keep a pocket's items together. Undoing one of several new items can leave a gap.
    fn check_gaps(&self, out: &[u8]) -> Result<(), String> {
        for p in &self.pockets {
            let Some(r) = self.rules.filter(|r| !r.has_gaps()) else { continue };
            let gap = |d: &[u8]| (1..p.slots).find(|&s| slot_get(d, p.off + s * 4, p.slot).0 != 0 && slot_get(d, p.off + (s - 1) * 4, p.slot).0 == 0);
            if let (Some(s), None) = (gap(out), gap(&self.raw)) {
                return Err(format!("In the pocket \u{201C}{}\u{201D}, slot {s} is empty but the one after it isn't. Pick an item for it first.", r.pockets[p.kind].title));
            }
        }
        Ok(())
    }
}

/// The most EVs a Pokémon can have in all.
const MOST_EVS: u64 = 510;

/// Can this species be either gender?
fn both_genders(g: Gen, species: usize) -> bool {
    form_is_gender(species) || base_for(g, species, 0).is_some_and(|b| !matches!(b.gender, 0 | 254 | 255))
}
/// Meowstic, Indeedee, Basculegion and Oinkologne, whose two forms are the two genders.
fn form_is_gender(species: usize) -> bool {
    matches!(species, 678 | 876 | 902 | 916)
}

/// Legends: Arceus has effort levels and Let's Go has Awakening Values.
fn ev_title(g: Gen) -> &'static str {
    match g {
        Gen::G8a => tx("Effort levels"),
        Gen::G7b => "AVs",
        _ => "EVs",
    }
}

/// The most a stat's EVs, or effort levels, can be.
fn most_effort(g: Gen, iv: u32) -> u32 {
    match g {
        Gen::G8a => 10 - effort_bonus(iv),
        Gen::G4 | Gen::G5 => 255,
        _ => 252,
    }
}

/// Species that can have the Gigantamax factor.
fn can_gigantamax(species: usize, form: usize) -> bool {
    let listed = matches!(species, 3 | 6 | 9 | 12 | 25 | 52 | 68 | 94 | 99 | 131 | 133 | 143 | 569 | 809 | 812 | 815 | 818 | 823 | 826 | 834 | 839 | 841 | 842 | 844 | 849 | 851 | 858 | 861 | 869 | 879 | 884 | 892);
    listed && (form == 0 || !matches!(species, 25 | 52))
}

const TYPES: [&str; 18] = ["Normal", "Fighting", "Flying", "Poison", "Ground", "Rock", "Bug", "Ghost", "Steel", "Fire", "Water", "Grass", "Electric", "Psychic", "Ice", "Dragon", "Dark", "Fairy"];

/// Tera Types by the number in the save. Stellar came last and got one of its own.
fn tera_types() -> impl Iterator<Item = (u32, &'static str)> {
    TYPES.into_iter().enumerate().map(|(i, t)| (i as u32, t)).chain([(STELLAR, "Stellar")])
}
/// The type that Terastallizing gives, from the one it was caught with and the one it was changed to.
fn tera_type(pk: &Pk) -> Option<&'static str> {
    tera_name(pk.u8(0x94), pk.u8(0x95))
}
const TERA_AS_CAUGHT: u32 = 19;
const STELLAR: u32 = 99;

/// Ogerpon's and Terapagos's Tera Types go with their forms: the types they are caught with and changed to.
fn fixed_tera(species: usize, form: usize) -> Option<(u32, u32)> {
    let of = |name: &str| TYPES.iter().position(|t| *t == name).unwrap_or(0) as u32;
    match (species, form % 4) {
        (1017, 0) => Some((of("Grass"), TERA_AS_CAUGHT)),
        (1017, f) => Some((of("Grass"), of(["Water", "Fire", "Rock"][f - 1]))),
        (1024, _) => Some((STELLAR, TERA_AS_CAUGHT)),
        _ => None,
    }
}
fn tera_name(first: u32, now: u32) -> Option<&'static str> {
    let n = if now == TERA_AS_CAUGHT { first } else { now };
    tera_types().find(|t| t.0 == n).map(|t| t.1)
}

/// Balls a Pokémon can be in, without the ones that only come with an event Pokémon.
fn balls(g: Gen, r: &Rules) -> impl Iterator<Item = usize> {
    let all = match g {
        Gen::G4 if r.is(Edition::HeartGoldSoulSilver) => 1..=24,
        Gen::G4 => 1..=16,
        Gen::G5 | Gen::G6 => 1..=25,
        Gen::G8b => 1..=24,
        Gen::G8a => 28..=36,
        _ => 1..=26,
    };
    // Sport Balls never came to Brilliant Diamond and Shining Pearl.
    all.filter(move |b| *b != 16 && !(g == Gen::G8b && *b == 24))
}

/// Is a Pokémon of this trainer with this personality value shiny?
fn shines(g: Gen, tid: u32, sid: u32, pid: u32) -> bool {
    let odds = if matches!(g, Gen::G4 | Gen::G5) { 8 } else { 16 };
    tid ^ sid ^ (pid >> 16) ^ (pid & 0xFFFF) < odds
}

/// Makes a Pokémon shiny or not. The gender, and what else its personality value decides, stays.
fn set_shiny(pk: &mut Pk, on: bool) -> Result<(), String> {
    if pk.shiny() == on {
        return Ok(());
    }
    let nature = pk.nature() as u32;
    let pid = find_pid(pk, on, nature).ok_or(problem!(Lost, "couldn't find a shiny personality value that keeps this Pokémon's nature and gender"))?;
    pk.put(lay(pk.g).pid, 4, pid);
    Ok(())
}

/// The personality value closest to the one it has that is shiny or not and, in Generation 4, has this nature.
fn find_pid(pk: &Pk, shiny: bool, nature: u32) -> Option<u32> {
    let (g, l, pid) = (pk.g, lay(pk.g), pk.pid());
    let (tid, sid) = (pk.u16(l.tid), pk.u16(l.sid));
    let fits = |p: u32| {
        shines(g, tid, sid, p) == shiny
            && match g {
                // The low byte has the gender and the ability, and is never changed below.
                Gen::G4 => p % 25 == nature,
                Gen::G5 => p >> 16 & 1 == pid >> 16 & 1,
                _ => true,
            }
    };
    if !shiny {
        // From Generation 5 one flipped high bit does; in Generation 4 a few more steps get the nature right.
        return [pid ^ 0x8000_0000, pid ^ 0x4000_0000].into_iter().find(|&p| fits(p)).or_else(|| (1..=0xFFFF).map(|n| pid.wrapping_add(n << 8)).find(|&p| fits(p)));
    }
    let fixed = !matches!(g, Gen::G4 | Gen::G5);
    let low = (0..256u32).map(|mid| if fixed { pid & 0xFFFF } else { (pid & 0xFF) | (pid & 0xFF00) ^ mid << 8 });
    low.flat_map(|lo| (0..if fixed { 16 } else { 8 }).map(move |k| (lo ^ tid ^ sid ^ k) << 16 | lo)).find(|&p| fits(p))
}

impl Backend for PkBackend {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let g = self.gen;
        let n = names();
        let mut out = self.raw.clone();
        if changes.is_empty() {
            return (self.finish.0)(&mut out, &self.finish.1);
        }
        let mut mons: HashMap<usize, Pk> = HashMap::new();
        let mut new_shape: HashSet<usize> = HashSet::new();
        for (leaf, v) in changes {
            match &self.fields[*leaf] {
                Field::Int { off, size, max } => {
                    let x = int_in(v, 0, *max as i128, "This value")? as u32;
                    out[*off..*off + size].copy_from_slice(&x.to_le_bytes()[..*size]);
                }
                Field::Text { off, bytes, chars, kind } => {
                    let e = encode_text(*kind, as_str(v)?, *chars, *bytes)?;
                    out[*off..*off + bytes].copy_from_slice(&e);
                }
                Field::Gender { off } => out[*off] = u8::from(as_str(v)? == "Girl"),
                Field::Bit { off, bit } => {
                    let on = v.as_bool().ok_or(problem!(OnOff))?;
                    out[*off] = if on { out[*off] | 1 << bit } else { out[*off] & !(1 << bit) };
                }
                Field::Dex { species } => {
                    if let (Some(dex), Some(state)) = (self.dex, STATES.iter().position(|s| s == v)) {
                        dex.raise(&mut out, *species, state);
                    }
                }
                Field::ItemId { off, slot } => {
                    let s = as_str(v)?;
                    let id = self.rules.map_or_else(|| index_of(&n.items, s), |r| r.item_id(s)).ok_or(problem!(NotInGame))?;
                    slot_put(&mut out, *off, *slot, Some(id), None);
                    // A slot that gets an item with no quantity yet starts at one.
                    if id != 0 && slot_get(&out, *off, *slot).1 == 0 {
                        slot_put(&mut out, *off, *slot, None, Some(1));
                    }
                    if id == 0 {
                        slot_put(&mut out, *off, *slot, None, Some(0));
                    }
                }
                Field::ItemQty { off, slot, max, id } => {
                    let c = int_in(v, 0, *max as i128, "This value")? as u32;
                    slot_put(&mut out, *off, *slot, None, Some(c));
                    if let (Slot::Bdsp, Some(r), true) = (*slot, self.rules, c > 0 && le16(&out, *off + 12) == 0) {
                        // An item you never had goes last in its pocket.
                        let start = *off - *id * 16;
                        let pocket = r.pockets.iter().find(|p| p.items.has(*id)).ok_or(problem!(NotInGame))?;
                        let last = pocket.items.iter().map(|i| le16(&out, start + i * 16 + 12)).max().unwrap_or(0);
                        out[*off + 12..*off + 14].copy_from_slice(&last.saturating_add(1).to_le_bytes());
                    }
                }
                Field::Mon { mon, part } => {
                    let m = &self.mons[*mon];
                    let pk = mons.entry(*mon).or_insert_with(|| Pk::read(g, &self.raw, m.off, m.party).expect("record in range"));
                    let l = lay(g);
                    let int = |max: i128| int_in(v, 0, max, "This value").map(|x| x as u32);
                    match *part {
                        Part::Species => {
                            let sp = index_of(&n.species, as_str(v)?).ok_or(problem!(NotInGame))?;
                            pk.set_species(sp);
                            // The view has the form and gender it got with the species.
                            if g != Gen::G7b {
                                pk.set_form(self.form_in(*mon, view));
                            }
                            let shown = view.pointer(&self.p(*mon, "Gender")).and_then(Value::as_str).and_then(|v| ["Male", "Female"].iter().position(|x| *x == v));
                            let was = if keeps_gender(g) { gender_as(g, sp, shown.map_or(pk.gender(), |v| v as u32)) } else { gender_by_pid(g, sp, pk.pid()) };
                            pk.set_gender(was);
                            new_shape.insert(*mon);
                            if g == Gen::G7b {
                                lgpe::refit(pk);
                            }
                        }
                        Part::Form => {
                            let form = if g == Gen::G7b { lgpe::form_number(pk.species(), as_str(v)?) } else { form_number(pk.species(), as_str(v)?).ok_or(problem!(NotInGame, "unknown form"))? };
                            pk.set_form(form);
                            new_shape.insert(*mon);
                            if g == Gen::G7b {
                                lgpe::refit(pk);
                            }
                        }
                        Part::Friendship => {
                            let at = pk.friendship_at();
                            pk.put(at, 1, int(255)?);
                        }
                        Part::Gender => {
                            // It follows the species, which can have none.
                            let v = ["Male", "Female", "Genderless"].iter().position(|x| Some(*x) == v.as_str()).ok_or("choose Male or Female")?;
                            pk.set_gender(v as u32);
                        }
                        Part::Hyper(i) => {
                            if let Some(o) = l.hyper {
                                let bit = 1 << HYPER_BITS[i];
                                let on = v.as_bool().ok_or(problem!(OnOff))?;
                                let cur = pk.u8(o);
                                pk.put(o, 1, if on { cur | bit } else { cur & !bit });
                            }
                        }
                        Part::DynamaxLevel => pk.put(0x90, 1, int(10)?),
                        Part::Gigantamax => {
                            let cur = pk.u8(0x16) & !16;
                            pk.put(0x16, 1, cur | u32::from(v.as_bool().ok_or(problem!(OnOff))?) << 4);
                        }
                        Part::Tera => {
                            let want = as_str(v)?;
                            let t = tera_types().find(|t| t.1 == want).ok_or(problem!(NotInGame, "unknown type"))?.0;
                            let as_caught = t == pk.u8(0x94);
                            pk.put(0x95, 1, if as_caught { TERA_AS_CAUGHT } else { t });
                        }
                        Part::Cp => pk.put(0xFE, 2, int(lgpe::MAX_CP as i128)?),
                        Part::Nickname => {
                            let (bytes, chars) = nick_len(g);
                            let e = encode_text(txt_kind(g), as_str(v)?, chars, bytes)?;
                            pk.d[l.nick..l.nick + bytes].copy_from_slice(&e);
                            // Naming it marks it as nicknamed, unless it's the name of its species.
                            let own = !names().species[pk.species()].eq_ignore_ascii_case(as_str(v)?);
                            let w = pk.u32(l.iv) & !0x8000_0000 | u32::from(own) << 31;
                            pk.put(l.iv, 4, w);
                        }
                        Part::HeldItem => {
                            let s = as_str(v)?;
                            let id = self.rules.map_or_else(|| index_of(&n.items, s), |r| r.item_id(s)).ok_or(problem!(NotInGame))?;
                            pk.put(l.item, 2, id as u32);
                        }
                        Part::Experience => pk.put(l.exp, 4, int(u32::MAX as i128)?),
                        Part::Move(i) => pk.put(l.moves + i * 2, 2, index_of(&n.moves, as_str(v)?).ok_or(problem!(NotInGame))? as u32),
                        Part::Pp(i) => pk.put(l.pp + i, 1, int(255)?),
                        Part::PpUp(i) => pk.put(l.ppups + i, 1, int(3)?),
                        Part::Ev(i) => pk.put(l.evs + i, 1, int(255)?),
                        Part::Iv(i) => {
                            let w = pk.u32(l.iv) & !(31 << (5 * i));
                            pk.put(l.iv, 4, w | (int(31)? << (5 * i)));
                        }
                        Part::Ability => {
                            let want = as_str(v)?;
                            let id = index_of(&n.abilities, want).ok_or(problem!(NotInGame))?;
                            if l.ability_u16 {
                                pk.put(l.ability, 2, id as u32);
                            } else {
                                pk.put(l.ability, 1, id as u32);
                            }
                            pk.note_ability_slot();
                        }
                        Part::Nature => {
                            let want = as_str(v)?;
                            let nat = NATURES.iter().position(|x| x.eq_ignore_ascii_case(want)).ok_or(problem!(NotInGame))?;
                            match l.nature {
                                Some(o) => {
                                    pk.put(o, 1, nat as u32);
                                    // Generations 8 and 9 keep the nature it was born with separately.
                                    if matches!(g, Gen::G8 | Gen::G9 | Gen::G8b | Gen::G8a) {
                                        pk.put(0x20, 1, nat as u32);
                                    }
                                }
                                // In Generation 4 the nature comes from the personality value.
                                None if pk.nature() != nat => {
                                    let pid = find_pid(pk, pk.shiny(), nat as u32).ok_or(problem!(Lost, "couldn't find a personality value with this nature that keeps the rest of this Pokémon"))?;
                                    pk.put(l.pid, 4, pid);
                                }
                                None => {}
                            }
                        }
                        Part::Shiny => set_shiny(pk, v.as_bool().ok_or(problem!(OnOff))?)?,
                        Part::Ball => {
                            let want = as_str(v)?;
                            let ball = BALLS.iter().position(|b| !b.is_empty() && *b == want).ok_or(problem!(NotInGame))?;
                            pk.set_ball(ball);
                        }
                        Part::Level if m.party => pk.put(l.level, 1, int(100)?),
                        Part::Level => {}
                        Part::CurrentHp if m.party => pk.put(l.hp_cur, 2, int(0xFFFF)?),
                        Part::Stat(i) if m.party => pk.put(l.hp_max + i * 2, 2, int(0xFFFF)?),
                        Part::CurrentHp | Part::Stat(_) => {}
                    }
                }
            }
        }
        for (mon, mut pk) in mons {
            if new_shape.contains(&mon) {
                pk.note_ability_slot();
                let (species, form) = (pk.species(), pk.form());
                if g != Gen::G7b && form_is_gender(species) {
                    pk.set_gender(form as u32 & 1);
                }
                if g == Gen::G9 {
                    // Nothing else is caught with the Stellar type.
                    let plain = (pk.u8(0x94) == STELLAR).then_some((0, TERA_AS_CAUGHT));
                    if let Some((first, now)) = fixed_tera(species, form).or(plain) {
                        pk.put(0x94, 1, first);
                        pk.put(0x95, 1, now);
                    }
                }
            }
            if g == Gen::G8a {
                if new_shape.contains(&mon) {
                    pk.resize();
                }
                // Only the party has stats, but the current HP is kept in the boxes too.
                if !self.mons[mon].party {
                    let (species, form) = (pk.species(), pk.form());
                    let level = base_for(g, species, form).map_or(1, |b| level_for(b.growth as u16, pk.exp()));
                    let mut ivs = pk.ivs();
                    ivs.iter_mut().zip(pk.hyper()).filter(|h| h.1).for_each(|(iv, _)| *iv = 31);
                    if let Some(stats) = calc_stats(g, species, form, ivs, pk.evs(), level, pk.nature()) {
                        pk.put(lay(g).hp_cur, 2, stats[0]);
                    }
                }
            }
            let enc = pk.encrypted();
            let off = self.mons[mon].off;
            out[off..off + enc.len()].copy_from_slice(&enc);
        }
        if g == Gen::G7b {
            lgpe::check_gaps(&self.raw, &out)?;
        }
        self.check_gaps(&out)?;
        (self.finish.0)(&mut out, &self.finish.1)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let g = self.gen;
        let n = names();
        let known = |table: &[String], what: &str| -> Result<(), String> {
            let s = as_str(v)?;
            index_of(table, s).map(|_| ()).ok_or_else(|| problem!(NotInGame, fmt "there's no {what} called \u{201C}{s}\u{201D}"))
        };
        if g == Gen::G7b {
            match &self.fields[leaf] {
                Field::ItemId { off, .. } => return lgpe::check_item(*off, as_str(v)?),
                Field::Mon { part: Part::Species, .. } if !index_of(&n.species, as_str(v)?).is_some_and(lgpe::has_species) => return Err("this game doesn't have that Pokémon".into()),
                Field::Mon { part: Part::Move(_), .. } if !index_of(&n.moves, as_str(v)?).is_some_and(lgpe::has_move) => return Err("this game doesn't have that move".into()),
                Field::Mon { part: Part::Ball, .. } if !lgpe::BALLS.iter().any(|&b| BALLS[b] == v) => return Err("this game doesn't have that ball".into()),
                Field::Mon { part: Part::Ev(_), .. } => return int_in(v, 0, lgpe::MAX_AV as i128, "AVs").map(|_| ()),
                _ => {}
            }
        }
        if let Some(r) = self.rules {
            match &self.fields[leaf] {
                Field::ItemId { off, .. } => {
                    let s = as_str(v)?;
                    let (p, _, r) = self.slot_at(*off).ok_or("not a bag slot")?;
                    let id = r.item_id(s).ok_or_else(|| problem!(NotInGame, fmt "there's no item called \u{201C}{s}\u{201D}"))?;
                    return (id == 0 || r.pockets[p.kind].items.has(id)).then_some(()).ok_or_else(|| problem!(WrongPlace, fmt "\u{201C}{s}\u{201D} doesn't go in this pocket"));
                }
                Field::Mon { part, .. } => match part {
                    Part::Species if !index_of(&n.species, as_str(v)?).is_some_and(|i| r.has_species(i)) => return Err("this game doesn't have that Pokémon".into()),
                    Part::Move(_) if !index_of(&n.moves, as_str(v)?).is_some_and(|i| r.has_move(i)) => return Err("this game doesn't have that move".into()),
                    Part::HeldItem => {
                        let s = as_str(v)?;
                        return r.item_id(s).is_some_and(|i| r.can_hold(i)).then_some(()).ok_or_else(|| problem!(WrongPlace, fmt "\u{201C}{s}\u{201D} can't be held in this game"));
                    }
                    Part::Ball if !balls(g, r).any(|b| BALLS[b] == v) => return Err("this game doesn't have that ball".into()),
                    _ => {}
                },
                _ => {}
            }
        }
        match &self.fields[leaf] {
            Field::Int { max, .. } | Field::ItemQty { max, .. } => int_in(v, 0, *max as i128, "This value").map(|_| ()),
            Field::Text { chars, kind, bytes, .. } => encode_text(*kind, as_str(v)?, *chars, *bytes).map(|_| ()),
            Field::Gender { .. } => matches!(as_str(v)?, "Boy" | "Girl").then_some(()).ok_or_else(|| "choose Boy or Girl".into()),
            Field::Dex { .. } => STATES.iter().any(|s| s == v).then_some(()).ok_or_else(|| problem!(NotInGame).into()),
            Field::Bit { .. } => v.as_bool().map(|_| ()).ok_or_else(|| problem!(OnOff).into()),
            Field::ItemId { .. } => known(&n.items, "item"),
            Field::Mon { part, .. } => match part {
                Part::Species => known(&n.species, "Pokémon"),
                Part::Nickname => {
                    let (bytes, chars) = nick_len(g);
                    encode_text(txt_kind(g), as_str(v)?, chars, bytes).map(|_| ())
                }
                Part::HeldItem => known(&n.items, "item"),
                Part::Move(_) => known(&n.moves, "move"),
                Part::Ability => known(&n.abilities, "ability"),
                Part::Nature => {
                    let s = as_str(v)?;
                    NATURES.iter().any(|x| x.eq_ignore_ascii_case(s)).then_some(()).ok_or_else(|| problem!(NotInGame).into())
                }
                Part::Gender => matches!(as_str(v)?, "Male" | "Female").then_some(()).ok_or_else(|| "choose Male or Female".into()),
                Part::DynamaxLevel => int_in(v, 0, 10, "Dynamax Level").map(|_| ()),
                Part::Tera => {
                    let s = as_str(v)?;
                    tera_types().any(|t| t.1 == s).then_some(()).ok_or_else(|| problem!(NotInGame, "unknown type").into())
                }
                Part::Shiny | Part::Hyper(_) | Part::Gigantamax => v.as_bool().map(|_| ()).ok_or_else(|| problem!(OnOff).into()),
                Part::Form if g == Gen::G7b => lgpe::FORMS.iter().any(|f| *f == v).then_some(()).ok_or_else(|| problem!(NotInGame, "unknown form").into()),
                Part::Form => as_str(v).map(|_| ()),
                Part::Cp => int_in(v, 0, lgpe::MAX_CP as i128, "CP").map(|_| ()),
                Part::Ball => Ok(()),
                Part::Iv(_) => int_in(v, 0, 31, "IVs").map(|_| ()),
                Part::Level => int_in(v, 1, 100, "Level").map(|_| ()),
                Part::Experience => int_in(v, 0, 2_000_000, "Experience").map(|_| ()),
                Part::PpUp(_) => int_in(v, 0, 3, "PP Ups").map(|_| ()),
                Part::Ev(_) => int_in(v, 0, most_effort(g, 0) as i128, ev_title(g)).map(|_| ()),
                Part::Pp(_) => int_in(v, 0, lgpe::MAX_PP as i128, "PP").map(|_| ()),
                Part::Friendship => int_in(v, 0, 255, "This value").map(|_| ()),
                Part::CurrentHp | Part::Stat(_) => int_in(v, 0, 999, "Stats").map(|_| ()),
            },
        }
    }

    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        self.check(leaf, v)?;
        let g = self.gen;
        if let Field::Dex { species } = &self.fields[leaf] {
            let known = self.dex.map_or(0, |d| d.state(&self.raw, *species));
            return STATES[known..].iter().any(|s| s == v).then_some(()).ok_or_else(|| "the Pokédex doesn't forget a Pokémon".into());
        }
        let Field::Mon { mon, part } = &self.fields[leaf] else { return self.check_bag(leaf, v, view) };
        let (mon, species) = (*mon, self.species_in(*mon, view));
        let at = |k: &str| view.pointer(&self.p(mon, k));
        match part {
            Part::Form => {
                let form = as_str(v)?;
                let fits = match self.rules {
                    None => form == "Normal" || form == "Alolan" && lgpe::has_alolan(species),
                    Some(r) => form_number(species, form).is_some_and(|f| r.forms(species).contains(&f)),
                };
                fits.then_some(()).ok_or_else(|| "this Pokémon doesn't have that form".into())
            }
            Part::Move(i) => {
                let known = |k: usize| at(&format!("Moves/Move {}", k + 1));
                if v != NONE && (0..4).any(|k| k != *i && known(k) == Some(v)) {
                    return Err(problem!(AlreadyThere, "this Pokémon already knows that move").into());
                }
                let free = |k: usize| known(k).is_none_or(|m| m == NONE);
                if v == NONE && (*i == 0 || !(i + 1..4).all(free)) || v != NONE && (0..*i).any(free) {
                    return Err("a Pokémon's moves have no gaps between them".into());
                }
                Ok(())
            }
            Part::Pp(i) => int_in(v, 0, self.full_pp(mon, *i, view) as i128, "PP").map(|_| ()),
            Part::PpUp(i) if self.move_in(mon, *i, view) == 0 => int_in(v, 0, 0, "PP Ups").map(|_| ()),
            _ if g == Gen::G7b => Ok(()),
            Part::Ability => {
                let s = as_str(v)?;
                let has = abilities_of(g, species, self.form_in(mon, view)).iter().any(|a| a == s);
                has.then_some(()).ok_or_else(|| format!("this Pokémon can't have the ability \u{201C}{s}\u{201D}"))
            }
            Part::Ev(i) => {
                let iv = num_at(view, &self.p(mon, &format!("IVs/{}", STATS[*i])));
                int_in(v, 0, most_effort(g, iv) as i128, ev_title(g))?;
                let others: u32 = (0..6).filter(|k| k != i).map(|k| num_at(view, &self.p(mon, &format!("EVs/{}", STATS[k])))).sum();
                if g != Gen::G8a && others as u64 + v.as_u64().unwrap_or(0) > MOST_EVS {
                    return Err(format!("a Pokémon's EVs can add up to {MOST_EVS} at most"));
                }
                Ok(())
            }
            Part::Hyper(_) if v == true => {
                let level = if g == Gen::G9 { 50 } else { 100 };
                (num_at(view, &self.p(mon, "Level")) >= level).then_some(()).ok_or_else(|| format!("Hyper Training needs level {level}"))
            }
            Part::Gigantamax if v == true => can_gigantamax(species, self.form_in(mon, view)).then_some(()).ok_or_else(|| "this Pokémon can't Gigantamax".into()),
            Part::Tera if fixed_tera(species, 0).is_some() => (at("Tera Type") == Some(v)).then_some(()).ok_or_else(|| "this Pokémon's Tera Type goes with its form".into()),
            Part::Gender => both_genders(g, species).then_some(()).ok_or_else(|| "this Pokémon has one gender only".into()),
            Part::CurrentHp => int_in(v, 0, num_at(view, &self.p(mon, "Stats/Max HP")) as i128, "Current HP").map(|_| ()),
            _ => Ok(()),
        }
    }

    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let Field::Mon { mon, part } = &self.fields[leaf] else {
            return match &self.fields[leaf] {
                Field::ItemId { off, .. } if self.gen == Gen::G7b => lgpe::quantity_after(*off, view).into_iter().collect(),
                Field::ItemId { off, .. } => self.pocket_after(*off, view),
                _ => vec![],
            };
        };
        let (mon, part) = (*mon, *part);
        let g = self.gen;
        let p = |k: &str| self.p(mon, k);
        let species = self.species_in(mon, view);
        let mut form = self.form_in(mon, view);
        let mut out = Vec::new();
        if let (Some(r), Part::Species) = (self.rules, part) {
            // Another species has forms of its own.
            form = r.forms(species)[0];
        }
        let gender = view.pointer(&p("Gender")).and_then(Value::as_str);
        if self.rules.is_some() && form_is_gender(species) {
            match part {
                Part::Form => out.push((p("Gender"), Value::from(gender_name(form as u32 & 1)))),
                Part::Gender | Part::Species => form = form & !1 | usize::from(gender == Some("Female")),
                _ => {}
            }
        }
        let Some(b) = base_for(g, species, form) else { return vec![] };
        let growth = b.growth as u16;
        if let Part::Move(i) | Part::PpUp(i) = part {
            out.push((p(&format!("Moves/PP {}", i + 1)), Value::from(self.full_pp(mon, i, view))));
            if self.move_in(mon, i, view) == 0 {
                out.push((p(&format!("Moves/PP Ups {}", i + 1)), Value::from(0)));
            }
            return out;
        }
        let mut level = num_at(view, &p("Level"));
        match part {
            Part::Level => out.push((p("Experience"), Value::from(exp_for(growth, level)))),
            Part::Experience | Part::Species => {
                level = level_for(growth, num_at(view, &p("Experience")));
                out.push((p("Level"), Value::from(level)));
            }
            Part::Iv(_) | Part::Ev(_) | Part::Nature => {}
            Part::Form | Part::Hyper(_) => {}
            Part::Friendship if g == Gen::G7b => {}
            Part::Gender if form_is_gender(species) => {}
            _ => return vec![],
        }
        if let (Part::Species, Some(pk)) = (part, self.stored(mon)) {
            let gender = match () {
                _ if !keeps_gender(g) => gender_by_pid(g, species, pk.pid()),
                _ if pk.species() == species => pk.gender(),
                _ => gender_as(g, species, pk.gender()),
            };
            out.push((p("Gender"), Value::from(gender_name(gender))));
        }
        if g == Gen::G7b {
            if part == Part::Species {
                out.push((p("Form"), Value::from(lgpe::form_name(species, form))));
            }
            out.extend(self.lgpe_stats(mon, view, species, form, level));
            return out;
        }
        if matches!(part, Part::Species | Part::Gender) {
            out.push((p("Form"), Value::from(form_name(species, form))));
        }
        if matches!(part, Part::Species | Part::Form | Part::Gender) {
            out.extend(self.ability_after(mon, species, form, view).map(|a| (p("Ability"), Value::from(a))));
            if g == Gen::G9 && view.pointer(&p("Tera Type")).is_some() {
                let plain = self.stored(mon).is_some_and(|pk| pk.u8(0x94) == STELLAR).then_some((0, TERA_AS_CAUGHT));
                let tera = fixed_tera(species, form).or(plain).and_then(|t| tera_name(t.0, t.1));
                out.extend(tera.map(|t| (p("Tera Type"), Value::from(t))));
            }
            if view.pointer(&p("Gigantamax")) == Some(&Value::Bool(true)) && !can_gigantamax(species, form) {
                out.push((p("Gigantamax"), Value::Bool(false)));
            }
        }
        if part == Part::Species {
            out.extend(self.nickname_after(mon, species, view).map(|n| (p("Nickname"), Value::from(n))));
        }
        let mut efforts: [u32; 6] = std::array::from_fn(|i| num_at(view, &p(&format!("{}/{}", ev_title(g), STATS[i]))));
        if let (Gen::G8a, Part::Iv(i)) = (g, part) {
            // A good IV leaves fewer effort levels to gain.
            let most = most_effort(g, num_at(view, &p(&format!("IVs/{}", STATS[i]))));
            if efforts[i] > most {
                efforts[i] = most;
                out.push((p(&format!("Effort levels/{}", STATS[i])), Value::from(most)));
            }
        }
        if !self.mons[mon].party {
            return out;
        }
        if let Some(stats) = self.stats_in(mon, view, species, form, level, efforts) {
            let old_max = num_at(view, &p("Stats/Max HP"));
            let cur = num_at(view, &p("Stats/Current HP"));
            // Damage stays, but a Pokémon that could still fight doesn't faint over an edit.
            let new_cur = if cur == 0 { 0 } else { stats[0].saturating_sub(old_max.saturating_sub(cur)).max(1) };
            out.push((p("Stats/Max HP"), Value::from(stats[0])));
            out.push((p("Stats/Current HP"), Value::from(new_cur)));
            for i in 1..6 {
                out.push((p(&format!("Stats/{}", STATS[i])), Value::from(stats[i])));
            }
        }
        out
    }

    fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        let g = self.gen;
        if g == Gen::G7b {
            match &self.fields[leaf] {
                Field::ItemId { off, .. } => return Some(lgpe::item_choices(*off, view)),
                Field::Mon { part: Part::Species, .. } => return Some(lgpe::species_list()),
                Field::Mon { part: Part::Move(_), .. } => return Some(lgpe::move_list()),
                Field::Mon { part: Part::Ball, .. } => return Some(Arc::new(lgpe::BALLS.map(|b| BALLS[b].to_string()).to_vec())),
                Field::Mon { mon, part: Part::Form } => {
                    let forms = if lgpe::has_alolan(self.species_in(*mon, view)) { 2 } else { 1 };
                    return Some(Arc::new(lgpe::FORMS[..forms].iter().map(|s| s.to_string()).collect()));
                }
                _ => {}
            }
        }
        match &self.fields[leaf] {
            Field::Dex { species } => {
                let known = self.dex.map_or(0, |d| d.state(&self.raw, *species));
                Some(Arc::new(STATES[known..].iter().map(|s| s.to_string()).collect()))
            }
            Field::Gender { .. } => Some(Arc::new(vec!["Boy".into(), "Girl".into()])),
            Field::ItemId { off, .. } => {
                let (p, slot, r) = self.slot_at(*off)?;
                let held: HashSet<usize> = (0..p.slots).filter(|&s| s != slot).map(|s| Self::item_in(r, p, s, view)).collect();
                let free = r.pockets[p.kind].items.iter().filter(|i| !held.contains(i)).map(|i| r.item_name(i));
                Some(Arc::new(std::iter::once(NONE.to_string()).chain(free).collect()))
            }
            Field::Mon { mon, part } => match part {
                Part::Species => Some(self.rules?.species_list()),
                Part::HeldItem => Some(self.rules?.held_list()),
                Part::Move(_) => Some(self.rules?.move_list()),
                Part::Nature => Some(Arc::new(NATURES.iter().map(|s| s.to_string()).collect())),
                Part::Ball => Some(Arc::new(balls(g, self.rules?).map(|b| BALLS[b].to_string()).collect())),
                Part::Form => {
                    let species = self.species_in(*mon, view);
                    Some(Arc::new(self.rules?.forms(species).iter().map(|&f| form_name(species, f)).collect()))
                }
                Part::Gender => Some(Arc::new(vec!["Male".into(), "Female".into()])),
                Part::Tera => Some(Arc::new(tera_types().map(|t| t.1.to_string()).collect())),
                Part::Ability => {
                    let l = abilities_of(g, self.species_in(*mon, view), self.form_in(*mon, view));
                    (!l.is_empty()).then(|| Arc::new(l))
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

// ------------------------------------------------------------------ view building

#[derive(Default)]
pub struct Builder {
    pub fields: Vec<Field>,
    pub mons: Vec<Mon>,
    pub editable: HashMap<String, usize>,
    pub rules: Option<&'static Rules>,
    pub pockets: Vec<SlotPocket>,
    pub dex: Option<Dex>,
}

impl Builder {
    pub fn new(edition: Edition) -> Self {
        Self { rules: Some(rules(edition)), ..Self::default() }
    }

    pub fn add(&mut self, map: &mut Map<String, Value>, base: &str, key: &str, v: Value, f: Option<Field>) {
        if let Some(f) = f {
            self.editable.insert(format!("{base}/{}", esc(key)), self.fields.len());
            self.fields.push(f);
        }
        map.insert(key.to_string(), v);
    }

    /// An integer at a file offset (little endian).
    pub fn int(&mut self, map: &mut Map<String, Value>, base: &str, key: &str, raw: &[u8], off: usize, size: usize, max: u32) {
        let mut b = [0u8; 4];
        b[..size].copy_from_slice(&raw[off..off + size]);
        self.add(map, base, key, Value::from(u32::from_le_bytes(b)), Some(Field::Int { off, size, max }));
    }

    pub fn text(&mut self, map: &mut Map<String, Value>, base: &str, key: &str, raw: &[u8], off: usize, bytes: usize, chars: usize, kind: Txt) {
        match decode_text(kind, &raw[off..off + bytes]) {
            Some(s) => self.add(map, base, key, Value::from(s), Some(Field::Text { off, bytes, chars, kind })),
            None => self.add(map, base, key, Value::from("?"), None),
        }
    }

    /// The game's pocket number `kind`: `slots` slots of 4 bytes, each with an item and a quantity.
    pub fn pocket(&mut self, bag: &mut Map<String, Value>, kind: usize, raw: &[u8], off: usize, slots: usize, slot: Slot) {
        let Some((r, p)) = self.rules.and_then(|r| Some((r, r.pockets.get(kind)?))) else { return };
        let mut pocket = Map::new();
        self.pockets.push(SlotPocket { kind, off, slots, slot });
        for i in 0..slots {
            let at = off + i * 4;
            let (id, qty) = slot_get(raw, at, slot);
            let mut s = Map::new();
            let key = format!("Slot {}", i + 1);
            let sp = format!("/Bag/{}/{key}", esc(p.title));
            self.add(&mut s, &sp, "Item", Value::from(r.item_name(id)), Some(Field::ItemId { off: at, slot }));
            self.add(&mut s, &sp, "Quantity", Value::from(qty), Some(Field::ItemQty { off: at, slot, max: p.most, id: 0 }));
            pocket.insert(key, Value::Object(s));
        }
        bag.insert(p.title.into(), Value::Object(pocket));
    }

    /// The game's pocket number `kind`, where each item has a 16-byte record of its own: every item that goes in it, with
    /// its quantity.
    pub fn flat_pocket(&mut self, bag: &mut Map<String, Value>, kind: usize, raw: &[u8], off: usize, slot: Slot) {
        let Some((r, p)) = self.rules.and_then(|r| Some((r, r.pockets.get(kind)?))) else { return };
        let mut pocket = Map::new();
        let base = format!("/Bag/{}", esc(p.title));
        for id in p.items.iter() {
            let at = off + id * 16;
            if raw.len() < at + 16 {
                break;
            }
            let field = Field::ItemQty { off: at, slot, max: r.most_of(kind, id), id };
            self.add(&mut pocket, &base, &r.item_name(id), Value::from(slot_get(raw, at, slot).1), Some(field));
        }
        bag.insert(p.title.into(), Value::Object(pocket));
    }

    /// Every species of the game with how far it is in the Pokédex.
    pub fn pokedex(&mut self, root: &mut Map<String, Value>, raw: &[u8], dex: Dex) {
        let Some(r) = self.rules else { return };
        let mut m = Map::new();
        for species in r.species().filter(|&s| dex.lists(s)) {
            self.add(&mut m, "/Pokédex", &names().species[species], STATES[dex.state(raw, species)].into(), Some(Field::Dex { species }));
        }
        root.insert("Pokédex".into(), Value::Object(m));
        self.dex = Some(dex);
    }

    /// One Pokémon at `off`, or `None` for an empty or damaged slot.
    pub fn mon(&mut self, g: Gen, raw: &[u8], off: usize, party: bool, ptr: &str) -> Option<Value> {
        let t = names();
        let l = lay(g);
        let pk = Pk::read(g, raw, off, party)?;
        let species = pk.species();
        if species == 0 || species > g.max_species() || (pk.u32(0) == 0 && pk.u32(4) == 0) {
            return None;
        }
        let ok = pk.checksum_ok();
        let mon = self.mons.len();
        let mf = |part| ok.then_some(Field::Mon { mon, part });
        self.mons.push(Mon { off, party, ptr: ptr.to_string() });
        let form = pk.form();
        let base = base_for(g, species, form);
        let egg = pk.is_egg();
        let mut m = Map::new();
        if !ok {
            m.insert("Note".into(), Value::from("This Pokémon's data is damaged (a \u{201C}Bad Egg\u{201D}); it's shown read-only."));
        }
        let lets_go = g == Gen::G7b;
        let partner = lets_go && lgpe::form_name(species, form) == "Partner";
        self.add(&mut m, ptr, "Species", Value::from(name_of(&t.species, species)), mf(Part::Species).filter(|_| !partner));
        if lets_go {
            self.add(&mut m, ptr, "Form", Value::from(lgpe::form_name(species, form)), mf(Part::Form).filter(|_| !partner));
        } else {
            let forms = self.rules.map_or(&[][..], |r| r.forms(species));
            self.add(&mut m, ptr, "Form", Value::from(form_name(species, form)), mf(Part::Form).filter(|_| forms.contains(&form)));
        }
        let (nb, _) = nick_len(g);
        let nick = pk.text(l.nick, nb);
        let nf = if nick.is_some() && !egg { mf(Part::Nickname) } else { None };
        self.add(&mut m, ptr, "Nickname", Value::from(nick.unwrap_or_else(|| "?".into())), nf);
        let exp = pk.exp();
        let level = if party { pk.u8(l.level) } else { base.map_or(1, |b| level_for(b.growth as u16, exp)) };
        self.add(&mut m, ptr, "Level", Value::from(level), mf(Part::Level));
        self.add(&mut m, ptr, "Experience", Value::from(exp), mf(Part::Experience));
        self.add(&mut m, ptr, "Nature", Value::from(NATURES[pk.nature()]), mf(Part::Nature).filter(|_| g != Gen::G7b || l.nature.is_some()));
        self.add(&mut m, ptr, "Shiny", Value::Bool(pk.shiny()), mf(Part::Shiny));
        if egg {
            m.insert("Egg".into(), Value::Bool(true));
        }
        if pk.gender() < 2 || keeps_gender(g) || !lets_go {
            // Up to Generation 5 it follows from the personality value.
            let edit = keeps_gender(g) && !lets_go && both_genders(g, species);
            self.add(&mut m, ptr, "Gender", Value::from(gender_name(pk.gender())), mf(Part::Gender).filter(|_| edit));
        }
        let abil = name_of(&t.abilities, pk.ability_id());
        let has_opts = !abilities_of(g, species, form).is_empty();
        // Let's Go has neither Abilities nor held items.
        if !lets_go {
            self.add(&mut m, ptr, "Ability", Value::from(abil), mf(Part::Ability).filter(|_| has_opts));
        }
        if let Some(r) = self.rules.filter(|r| r.holds_items()) {
            self.add(&mut m, ptr, "Held item", Value::from(r.item_name(pk.u16(l.item) as usize)), mf(Part::HeldItem));
        }
        self.add(&mut m, ptr, "Friendship", Value::from(pk.u8(pk.friendship_at())), mf(Part::Friendship));
        let ball = pk.ball();
        if (1..BALLS.len()).contains(&ball) {
            self.add(&mut m, ptr, "Poké Ball", Value::from(BALLS[ball]), mf(Part::Ball));
        }
        if g == Gen::G8 {
            self.add(&mut m, ptr, tx("Dynamax Level"), Value::from(pk.u8(0x90)), mf(Part::DynamaxLevel));
            self.add(&mut m, ptr, tx("Gigantamax"), Value::Bool(pk.u8(0x16) & 16 != 0), mf(Part::Gigantamax));
        }
        if let Some(tera) = (g == Gen::G9).then(|| tera_type(&pk)).flatten() {
            // Ogerpon's and Terapagos's go with their forms.
            self.add(&mut m, ptr, tx("Tera Type"), Value::from(tera), mf(Part::Tera).filter(|_| fixed_tera(species, form).is_none()));
        }
        if g == Gen::G8a && pk.u8(0x16) & 32 != 0 {
            m.insert(tx("Alpha").into(), Value::Bool(true));
        }
        let mut moves = Map::new();
        let mptr = format!("{ptr}/Moves");
        for i in 0..4 {
            self.add(&mut moves, &mptr, &format!("Move {}", i + 1), Value::from(name_of(&t.moves, pk.u16(l.moves + i * 2) as usize)), mf(Part::Move(i)));
            self.add(&mut moves, &mptr, &format!("PP {}", i + 1), Value::from(pk.u8(l.pp + i)), mf(Part::Pp(i)));
            if g != Gen::G8a {
                self.add(&mut moves, &mptr, &format!("PP Ups {}", i + 1), Value::from(pk.u8(l.ppups + i)), mf(Part::PpUp(i)));
            }
        }
        m.insert("Moves".into(), Value::Object(moves));
        for (title, vals, part) in [("IVs", pk.ivs(), Part::Iv as fn(usize) -> Part), (ev_title(g), pk.evs(), Part::Ev as fn(usize) -> Part)] {
            let mut s = Map::new();
            let sp = format!("{ptr}/{title}");
            for i in 0..6 {
                self.add(&mut s, &sp, STATS[i], Value::from(vals[i]), mf(part(i)));
            }
            m.insert(title.into(), Value::Object(s));
        }
        if !lets_go && l.hyper.is_some() && (g != Gen::G8a || pk.hyper().contains(&true)) {
            let mut s = Map::new();
            let sp = format!("{ptr}/Hyper Training");
            for (i, on) in pk.hyper().into_iter().enumerate() {
                self.add(&mut s, &sp, STATS[i], Value::Bool(on), mf(Part::Hyper(i)));
            }
            m.insert(tx("Hyper Training").into(), Value::Object(s));
        }
        if party {
            let mut s = Map::new();
            let sp = format!("{ptr}/Stats");
            self.add(&mut s, &sp, "Current HP", Value::from(pk.u16(l.hp_cur)), mf(Part::CurrentHp));
            self.add(&mut s, &sp, "Max HP", Value::from(pk.u16(l.hp_max)), mf(Part::Stat(0)));
            for i in 1..6 {
                self.add(&mut s, &sp, STATS[i], Value::from(pk.u16(l.hp_max + i * 2)), mf(Part::Stat(i)));
            }
            if lets_go {
                self.add(&mut s, &sp, "CP", Value::from(pk.u16(0xFE)), mf(Part::Cp));
            }
            m.insert("Stats".into(), Value::Object(s));
        }
        Some(Value::Object(m))
    }

    pub fn finish(self, gen: Gen, raw: Vec<u8>, root: Map<String, Value>, kind: &str, finish: Finish, note: &str) -> TreeDoc {
        let backend = PkBackend { gen, raw, fields: self.fields, mons: self.mons, rules: self.rules, pockets: self.pockets, dex: self.dex, finish };
        TreeDoc::new(Value::Object(root), self.editable, kind, Box::new(backend)).with_note(note)
    }
}

#[cfg(any(test, feature = "testing"))]
pub fn verify_party_stats(view: &Value, g: Gen) {
    let Some(Value::Object(party)) = view.get("Party") else { return };
    for (k, v) in party {
        let n = |p: &str| v.pointer(p).and_then(Value::as_u64).unwrap_or(0) as u32;
        let sp = v["Species"].as_str().and_then(|s| index_of(&names().species, s)).unwrap_or(0);
        let trained = |i: usize| v.pointer(&format!("/Hyper Training/{}", STATS[i])) == Some(&Value::Bool(true));
        let ivs = std::array::from_fn(|i| if trained(i) { 31 } else { n(&format!("/IVs/{}", STATS[i])) });
        let evs = std::array::from_fn(|i| n(&format!("/{}/{}", ev_title(g), STATS[i])));
        let nat = NATURES.iter().position(|x| Some(*x) == v["Nature"].as_str()).unwrap_or(0);
        let form = v["Form"].as_str().and_then(|f| form_number(sp, f)).unwrap_or(0);
        let Some(calc) = calc_stats(g, sp, form, ivs, evs, n("/Level"), nat) else { continue };
        let stored: Vec<u32> = (0..6).map(|i| n(&format!("/Stats/{}", if i == 0 { "Max HP" } else { STATS[i] }))).collect();
        println!("  {k}: stored {stored:?} calc {calc:?}");
        assert!(stored.iter().zip(calc).all(|(a, b)| a.abs_diff(b) <= 3), "{k}: stats don't match");
    }
}

/// Opens every save of a kind in the folder `PKM_SAMPLES`, writes it back unchanged, and edits a Pokémon and the bag.
#[cfg(any(test, feature = "testing"))]
pub fn check_real_saves(looks: fn(&[u8]) -> bool, parse: fn(&[u8]) -> Result<TreeDoc, String>, gen: fn(&str) -> Gen) {
    let dir = std::env::var("PKM_SAMPLES").expect("PKM_SAMPLES");
    let mut seen = 0;
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let d = std::fs::read(e.path()).unwrap();
        if !looks(&d) {
            continue;
        }
        seen += 1;
        let mut doc = parse(&d).unwrap();
        println!("{} -> {} {}", e.path().display(), doc.kind_name, doc.view["Trainer"]);
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        if let Some(Value::Object(p)) = doc.view.get("Party") {
            for (k, v) in p {
                println!("  {k}: {} ({}) lv{} {} {} {} shiny {} {} {}", v["Species"], v["Form"], v["Level"], v["Nickname"], v["Nature"], v["Ability"], v["Shiny"], v["Poké Ball"], v["Moves"]);
            }
        }
        let g = gen(&doc.kind_name);
        verify_party_stats(&doc.view, g);
        assert!(doc.to_bytes().unwrap() == d, "unchanged save must be written back identically");
        // What the game wrote has to pass our own rules. A cheated save may not, so this only tells.
        let leaves: Vec<String> = doc.editable.iter().map(|(p, _)| p).collect();
        let mut odd = 0;
        for p in &leaves {
            let v = doc.view.pointer(p).unwrap();
            if let Err(e) = doc.check(p, v) {
                odd += 1;
                if odd <= 12 {
                    println!("  odd: {p} = {v}: {e}");
                }
            }
        }
        println!("  {odd} of {} values are ones we wouldn't take", leaves.len());
        if let Some(Value::Object(dex)) = doc.view.get("Pokédex") {
            let count = |s: &str| dex.values().filter(|v| *v == s).count();
            println!("  Pokédex: {} caught, {} seen of {}", count("Caught"), count("Seen"), dex.len());
            // Every other one ends up caught, the rest at least seen.
            for (i, name) in dex.keys().cloned().collect::<Vec<_>>().into_iter().enumerate() {
                let to = if i % 2 == 0 { "Caught" } else { "Seen" };
                if doc.check(&format!("/Pokédex/{}", esc(&name)), &to.into()).is_ok() {
                    doc.set(&format!("/Pokédex/{}", esc(&name)), to.into()).unwrap();
                }
            }
        }
        doc.set("/Trainer/Money", Value::from(1234)).unwrap();
        let mon = "/Party/Pokémon 1";
        if doc.view.pointer(mon).is_some_and(|m| m.get("Egg").is_none() && m.get("Note").is_none()) {
            let set = |doc: &mut TreeDoc, k: &str, v: Value| doc.set(&format!("{mon}/{k}"), v).map(|_| ()).unwrap_or_else(|e| panic!("{k}: {e}"));
            // The ones whose form decides more than the looks.
            let known = doc.choices(&format!("{mon}/Species")).unwrap_or_default();
            for name in ["Meowstic", "Indeedee", "Calyrex", "Basculegion", "Oinkologne", "Ogerpon", "Terapagos", "Rotom"].iter().filter(|s| known.contains(&s.to_string())) {
                set(&mut doc, "Species", (*name).into());
                for form in doc.choices(&format!("{mon}/Form")).unwrap_or_default().iter() {
                    set(&mut doc, "Form", form.as_str().into());
                    let again = parse(&doc.to_bytes().unwrap()).unwrap();
                    assert_eq!(again.view.pointer(mon), doc.view.pointer(mon), "{name} {form}");
                }
            }
            set(&mut doc, "Species", "Lucario".into());
            set(&mut doc, "Level", 60.into());
            set(&mut doc, "Nature", "Jolly".into());
            set(&mut doc, "Shiny", true.into());
            for k in 1..4 {
                set(&mut doc, &format!("EVs/{}", STATS[k]).replace("EVs", ev_title(g)), 0.into());
            }
            set(&mut doc, "IVs/Speed", 31.into());
        }
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        for (p, _) in doc.editable.iter() {
            assert_eq!(again.view.pointer(&p), doc.view.pointer(&p), "{p}");
        }
        verify_party_stats(&again.view, g);
        println!("  edits ok; first now {} {}", text(&again.view["Party"]["Pokémon 1"]["Species"]), again.view["Party"]["Pokémon 1"]["Stats"]);
    }
    assert!(seen > 0, "no save of this kind in the folder");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_line_up() {
        let n = names();
        assert_eq!(n.species[1], "Bulbasaur");
        assert_eq!(n.species[493], "Arceus");
        assert_eq!(n.species[1025], "Pecharunt");
        assert_eq!(n.moves[1], "Pound");
        assert_eq!(n.abilities[26], "Levitate");
        assert_eq!(n.items[4], "Poké Ball");
        assert_eq!(n.gen4chars[0x121], '0');
        let b = base_for(Gen::G4, 1, 0).unwrap();
        assert_eq!(b.stats, [45, 49, 49, 45, 65, 65]);
        assert_eq!(base_for(Gen::G9, 25, 0).unwrap().stats[..3], [35, 55, 40]);
        // Hisuian Voltorb: Legends: Arceus has no plain Voltorb, but the form has its own row.
        assert!(base_for(Gen::G8a, 100, 0).is_none());
        let v = base_for(Gen::G8a, 100, 1).unwrap();
        assert_eq!(level_for(v.growth as u16, 68_921), 41);
    }

    #[test]
    fn crypto_round_trip() {
        for g in [Gen::G4, Gen::G5, Gen::G6, Gen::G7, Gen::G8, Gen::G9, Gen::G7b, Gen::G8b, Gen::G8a] {
            let mut d = vec![0u8; g.party()];
            for (i, b) in d.iter_mut().enumerate() {
                *b = (i * 31 + 7) as u8;
            }
            d[0..4].copy_from_slice(&0x1234_5678u32.to_le_bytes());
            let sum = record_checksum(&d, g);
            d[6..8].copy_from_slice(&sum.to_le_bytes());
            let e = encrypt(g, &d);
            assert_ne!(e, d);
            assert_eq!(decrypt(g, &e), d, "{g:?}");
        }
    }

    #[test]
    fn crc_known_value() {
        // CRC-16/CCITT-FALSE check value
        assert_eq!(crc16_ccitt(0xFFFF, b"123456789"), 0x29B1);
    }

    #[test]
    fn text_round_trip() {
        for k in [Txt::G4, Txt::U16F, Txt::U16Z] {
            let e = encode_text(k, "Ash", 7, 16).unwrap();
            assert_eq!(decode_text(k, &e).unwrap(), "Ash");
        }
        assert!(encode_text(Txt::U16Z, "Ashketchum", 7, 16).is_err());
    }
}
