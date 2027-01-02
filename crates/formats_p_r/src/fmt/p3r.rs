//! Persona 3 Reload (and Episode Aigis' shared container). A Steam `SaveDataNNN.sav` is an
//! Unreal GVAS file run through a fixed XOR key and a bit permutation (layer in
//! `formats.rs`, `steam_decrypt` below). Inside, the game state is one long run of
//! `SaveDataArea` UInt32 properties, each carrying its own array index, in rising order;
//! zeros have no record. The run is read into one block of 32-bit words, edited there and
//! written back the same way, so a value can also go from or to zero. Index positions are from
//! the MIT-licensed P3R Save Lab (Luckyseer/p3r-save-editor) and, for the decryption,
//! P3R-Save-EnDecryptor (illusion0001, MIT); both are credited in THIRD_PARTY_NOTICES.md.

use super::fields::{Builder, Checksum, Kind};
use super::p3r_forms::{AIGIS_FORMS, FORMS};
use super::p3r_tables::{AIGIS_ITEMS, ITEMS, NAVIGATOR_SKILLS, SKILLS};
use super::persona::{self, by_id, Curve, Form, Kinds, MAX_EXP};
use crate::tree::TreeDoc;
use std::collections::{HashMap, HashSet};

const KEY: &[u8] = b"ae5zeitaix1joowooNgie3fahP5Ohph";
pub const STEAM_MAGIC: [u8; 4] = [0x15, 0x00, 0x65, 0x0b];
const CLASS: &[u8] = b"/Script/xrd777.XRD777SaveGame\0";
/// Episode Aigis: the same container, with Aigis and Metis in blocks of their own.
const AIGIS_CLASS: &[u8] = b"/Script/xrd777.AstreaSaveGame\0";

fn permute(v: u8) -> u8 {
    ((v >> 4) & 0x03) | ((v & 0x03) << 4) | (v & 0xcc)
}

/// Steam file -> GVAS bytes (None when it isn't one).
pub fn steam_decrypt(data: &[u8]) -> Option<Vec<u8>> {
    if !data.starts_with(&STEAM_MAGIC) {
        return None;
    }
    let plain: Vec<u8> = data.iter().enumerate().map(|(i, b)| permute(b ^ KEY[i % KEY.len()])).collect();
    plain.starts_with(b"GVAS").then_some(plain)
}

pub fn steam_encrypt(plain: &[u8]) -> Vec<u8> {
    plain.iter().enumerate().map(|(i, b)| permute(*b) ^ KEY[i % KEY.len()]).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && (has(d, CLASS) || has(d, AIGIS_CLASS))
}

fn find(d: &[u8], what: &[u8]) -> Option<usize> {
    crate::fmt::find_bytes(d, what)
}

fn has(d: &[u8], what: &[u8]) -> bool {
    find(d, what).is_some()
}

fn prefix() -> Vec<u8> {
    let s = |t: &str| {
        let mut v = (t.len() as u32 + 1).to_le_bytes().to_vec();
        v.extend_from_slice(t.as_bytes());
        v.push(0);
        v
    };
    let mut p = s("SaveDataArea");
    p.extend(s("UInt32Property"));
    p.extend(4u32.to_le_bytes());
    p
}

/// The run of records: where it is in the file and its (index, value) pairs. `None` unless it
/// is one unbroken run in rising order without zeros, as the game writes it.
fn area(d: &[u8]) -> Option<(std::ops::Range<usize>, Vec<(usize, u32)>)> {
    let p = prefix();
    let start = find(d, &p)?;
    let (mut at, mut out) = (start, vec![]);
    while d[at..].starts_with(&p) {
        let r = d.get(at + p.len()..at + p.len() + 9)?;
        let (index, value) = (u32::from_le_bytes(r[..4].try_into().unwrap()) as usize, u32::from_le_bytes(r[5..].try_into().unwrap()));
        if r[4] != 0 || value == 0 || index > MAX_INDEX || out.last().is_some_and(|l: &(usize, u32)| l.0 >= index) {
            return None;
        }
        out.push((index, value));
        at += p.len() + 9;
    }
    find(&d[at..], &p).is_none().then_some((start..at, out))
}

/// More words than any save has; the block always has room for `WORDS` of them.
const MAX_INDEX: usize = 1 << 18;
const WORDS: usize = 19_000;

/// Offset of the value of the load screen's own `name` property of type `kind`.
fn header(d: &[u8], name: &str, kind: &str) -> Option<usize> {
    let text = |t: &str| [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), &[0]].concat();
    let p = [text(name), text(kind)].concat();
    // Size, array index and a zero byte come before the value.
    find(d, &p).map(|i| i + p.len() + 9)
}

fn word(block: &[u8], i: usize) -> u32 {
    block.get(4 * i..4 * i + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
}

/// Writes the edited block back as records, and the load screen's level and difficulty with it.
fn put(d: &[u8], block: &[u8]) -> Vec<u8> {
    let Some((range, records)) = area(d) else { return vec![] };
    let was: HashMap<usize, u32> = records.into_iter().collect();
    let mut out = d[..range.start].to_vec();
    let p = prefix();
    for i in 0..block.len() / 4 {
        let v = word(block, i);
        if v != 0 {
            out.extend(&p);
            out.extend((i as u32).to_le_bytes());
            out.push(0);
            out.extend(v.to_le_bytes());
        }
    }
    let end = out.len();
    out.extend(&d[range.end..]);
    let before = |i: usize| was.get(&i).copied().unwrap_or(0);
    let Some(s) = shift(block) else { return vec![] };
    let mut follow = |name: &str, kind: &str, value: &[u8]| {
        if let Some(at) = header(&out, name, kind).filter(|at| (*at < range.start || *at >= end) && at + value.len() <= out.len()) {
            out[at..at + value.len()].copy_from_slice(value);
        }
    };
    let leader = s + if has(d, AIGIS_CLASS) { AIGIS_HP + 4 } else { HERO_HP + 4 };
    if word(block, leader) != before(leader) {
        follow("PlayerLevel", "UInt32Property", &(word(block, leader) & 0xFFFF).to_le_bytes());
    }
    if word(block, DIFFICULTY) != before(DIFFICULTY) {
        let bit = (word(block, DIFFICULTY) >> DIFFICULTY_SHIFT & 0x1F).trailing_zeros() as u16;
        follow("Difficulty", "UInt16Property", &bit.to_le_bytes());
    }
    out
}

const HERO_HP: usize = 13070;
const HERO_STOCK: usize = 13086;
const AIGIS_HP: usize = 18702;
const AIGIS_STOCK: usize = 18718;
const METIS_HP: usize = 18526;
/// The party after the protagonist, in the order of their blocks.
const PARTY: [&str; 9] = ["Yukari", "Junpei", "Akihiko", "Mitsuru", "Fuuka", "Aigis", "Ken", "Koromaru", "Shinjiro"];
const PARTY_HP: usize = 13246;
const PARTY_STEP: usize = 176;
/// Party Personas by number, from 1 (a member's own; never carried by the protagonist).
const PARTY_PERSONAS: [&str; 17] = [
    "Io", "Isis", "Hermes", "Trismegistus", "Polydeuces", "Caesar", "Penthesilea", "Artemisia", "Lucia", "Juno", "Palladion", "Athena", "Nemesis",
    "Kala-Nemi", "Castor", "Cerberus", "Psyche",
];
/// The compendium: a Persona record for every number (flag 1 = registered).
const COMPENDIUM: usize = 7261;
/// A Persona record in words.
const PERSONA: usize = 12;
const STOCK: usize = 12;
/// One bit per difficulty from bit 13. This word comes before the ones an update moved.
const DIFFICULTY: usize = 384;
const DIFFICULTY_SHIFT: u32 = 13;
const DIFFICULTIES: [&str; 5] = ["Peaceful", "Easy", "Normal", "Hard", "Merciless"];
/// The bag: one byte per item, by category (title, first byte, how many, the most of one).
const BAG: usize = 5368;
const ITEM_LISTS: [(&str, usize, usize, i64); 9] = [
    ("Weapons", 0, 1024, 99),
    ("Armour", 0x400, 1024, 99),
    ("Footwear", 0x800, 1024, 99),
    ("Accessories", 0xC00, 512, 99),
    ("Consumables", 0xE00, 1024, 99),
    ("Event items", 0x1200, 256, 0),
    ("Materials", 0x1300, 1024, 99),
    ("Skill cards", 0x1700, 1024, 99),
    ("Costumes", 0x1B00, 512, 1),
];
const LINKS: [(&str, &str); 22] = [
    ("Fool", "SEES"), ("Magician", "Kenji Tomochika"), ("Priestess", "Fuuka Yamagishi"), ("Empress", "Mitsuru Kirijo"),
    ("Emperor", "Hidetoshi Odagiri"), ("Hierophant", "Bunkichi & Mitsuko"), ("Lovers", "Yukari Takeba"),
    ("Chariot", "Kazushi Miyamoto"), ("Justice", "Chihiro Fushimi"), ("Hermit", "Maya"), ("Fortune", "Keisuke Hiraga"),
    ("Strength", "Yuko Nishiwaki"), ("Hanged Man", "Maiko Oohashi"), ("Death", "Pharos"), ("Temperance", "Bebe"),
    ("Devil", "President Tanaka"), ("Tower", "Mutatsu"), ("Star", "Mamoru Hayase"), ("Moon", "Nozomi Suemitsu"),
    ("Sun", "Akinari Kamiki"), ("Judgement", "Nyx Annihilation Team"), ("Aeon", "Aigis"),
];

/// The protagonist's HP word is at 13070 (13074 for the later save layout). The block's
/// own tag words confirm which one this file uses.
fn shift(block: &[u8]) -> Option<usize> {
    [0, 4].into_iter().find(|s| {
        let hp = HERO_HP + s;
        word(block, hp - 6) == 0x10100 && word(block, hp - 5) == 3 && word(block, hp - 4) == 0x2b4
    })
}

/// The experience a carried Persona's level starts at (the compendium's untouched entries agree).
fn persona_exp(level: i64) -> i64 {
    if level < 2 {
        return 0;
    }
    let l = level as f64;
    (l * l * l * (4.34 - 0.0266 * l)).floor() as i64 + 10
}

/// The same for the party.
fn party_exp(level: i64) -> i64 {
    if level < 2 { 0 } else { (level * level * level * 14 + 5) / 10 + 10 }
}

/// Completes the Personas that were added (`touched`: where values were written): a slot is
/// marked as in use, and a new compendium entry gets its data.
fn settle(block: &mut Vec<u8>, touched: &[usize], stock: usize, forms: &'static [Form]) {
    let touched: HashSet<usize> = touched.iter().copied().collect();
    let Some(s) = shift(block) else { return };
    for slot in 0..STOCK {
        let at = 4 * (s + stock + PERSONA * slot);
        if touched.contains(&(at + 2)) && block[at + 2..at + 4] != [0, 0] {
            block[at] |= 1;
        }
    }
    for f in forms {
        let at = 4 * (s + COMPENDIUM + PERSONA * usize::from(f.id));
        let rec = &mut block[at..at + 4 * PERSONA];
        if touched.contains(&at) && rec[0] & 1 == 1 && rec[2..4] == [0, 0] {
            persona::write_form(rec, f, persona_exp);
        }
    }
}

fn settle_journey(block: &mut Vec<u8>, touched: &[usize]) {
    settle(block, touched, HERO_STOCK, FORMS);
}

fn settle_aigis(block: &mut Vec<u8>, touched: &[usize]) {
    settle(block, touched, AIGIS_STOCK, AIGIS_FORMS);
}

fn item_name(aigis: bool, id: u16) -> Option<&'static str> {
    let find = |t: &[(u16, &'static str)]| t.binary_search_by_key(&id, |e| e.0).ok().map(|i| t[i].1);
    find(if aigis { AIGIS_ITEMS } else { &[] }).or_else(|| find(ITEMS))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Persona 3 Reload save").into());
    }
    const ODD: &str = "this Persona 3 Reload save layout is not recognised";
    let (_, records) = area(d).ok_or(ODD)?;
    let mut block = vec![0u8; 4 * WORDS.max(records.last().map_or(0, |r| r.0 + 1))];
    for (i, v) in records {
        block[4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes());
    }
    let block = &block[..];
    let s = shift(block).ok_or(ODD)?;
    let aigis = has(d, AIGIS_CLASS);
    let (leader, stock, forms) = if aigis { ("Aigis", AIGIS_STOCK, AIGIS_FORMS) } else { ("Protagonist", HERO_STOCK, FORMS) };
    let at = |i: usize| 4 * (i + s);
    let get = |i: usize| word(block, i + s);
    let mut b = Builder::new(block);
    b.inside(d, put);
    b.ranged(&[leader, "Yen"], at(7257), Kind::U32, 0, 9_999_999);
    // The leader has a level of their own; the others have their Persona's.
    let hp = if aigis { AIGIS_HP } else { HERO_HP };
    b.ranged(&["Party", leader, "HP"], at(hp), Kind::U32, 0, 999);
    b.ranged(&["Party", leader, "SP"], at(hp + 1), Kind::U32, 0, 999);
    b.ranged(&["Party", leader, "Level"], at(hp + 4), Kind::U16, 1, 99);
    b.ranged(&["Party", leader, "Experience"], at(hp + 5), Kind::U32, 0, MAX_EXP);
    let mut levels: Vec<(String, Curve)> = vec![(format!("/Party/{leader}"), party_exp)];
    let mut party: Vec<(&str, usize)> = PARTY.iter().enumerate().map(|(i, n)| (*n, PARTY_HP + PARTY_STEP * i)).collect();
    if aigis {
        party.retain(|m| !["Aigis", "Shinjiro"].contains(&m.0));
        party.insert(0, ("Metis", METIS_HP));
    }
    for (name, hp) in party {
        let own = hp + 16;
        if get(own + 1) & 0xFF == 0 {
            continue;
        }
        b.ranged(&["Party", name, "HP"], at(hp), Kind::U32, 0, 999);
        b.ranged(&["Party", name, "SP"], at(hp + 1), Kind::U32, 0, 999);
        let id = (get(own) >> 16) as usize;
        b.info(&["Party", name, "Persona"], PARTY_PERSONAS.get(id.wrapping_sub(1)).map_or_else(|| format!("#{id}"), |n| n.to_string()));
        persona::record(&mut b, &["Party", name], at(own), None, &Kinds { personas: &[], traits: &[], skills: SKILLS, more_skills: NAVIGATOR_SKILLS });
        levels.push((format!("/Party/{name}"), party_exp));
    }
    let registered = |f: &Form| get(COMPENDIUM + PERSONA * usize::from(f.id)) & 1 == 1;
    let mut slots = vec![];
    for slot in 0..STOCK {
        let from = stock + PERSONA * slot;
        let id = (get(from) >> 16) as u16;
        let label = format!("Persona {:02}", slot + 1);
        let path = ["Personas", &label];
        let mut kinds = Kinds { personas: &[], traits: &[], skills: SKILLS, more_skills: NAVIGATOR_SKILLS };
        // Personas of paid add-ons are offered only once the save has them.
        let mut list: Vec<(u16, &str)> = forms.iter().filter(|f| !f.dlc || f.id == id || registered(f)).map(|f| (f.id, f.name)).collect();
        if id == 0 || by_id(forms, id).is_some() {
            list.sort_by_key(|e| e.1);
            kinds.personas = &list;
            slots.push(format!("/Personas/{label}"));
        } else {
            // Aigis's own Persona sits in her stock and stays there.
            b.info(&["Personas", &label, "Persona"], PARTY_PERSONAS.get(usize::from(id) - 1).map_or_else(|| format!("#{id}"), |n| n.to_string()));
            levels.push((format!("/Personas/{label}"), party_exp));
        }
        persona::record(&mut b, &path, at(from), None, &kinds);
    }
    for f in forms {
        let from = at(COMPENDIUM + PERSONA * usize::from(f.id));
        let path = ["Compendium", f.name];
        if registered(f) {
            b.info(&path, true);
        } else if !f.dlc && block[from] == 0 {
            b.field(&path, from, Kind::B8);
        }
    }
    let one_of: Vec<(String, u64)> = DIFFICULTIES.iter().enumerate().map(|(i, n)| (n.to_string(), 1 << i)).collect();
    b.pick_bits(&["Difficulty"], 4 * DIFFICULTY, Kind::U32, DIFFICULTY_SHIFT, 5, &one_of);
    if !aigis {
        for (i, name) in ["Academics", "Charm", "Courage"].iter().enumerate() {
            b.ranged(&["Social stats", name], at(5352 + 2 * i), Kind::U32, 0, 999);
        }
        for (i, (arcana, who)) in LINKS.iter().enumerate() {
            // Links the player hasn't started have nothing here yet.
            if get(5300 + 2 * i) != 0 {
                b.ranged(&["Social links", &format!("{arcana} ({who}) rank")], at(5300 + 2 * i), Kind::U8, 0, 10);
            }
        }
    }
    for (c, (title, start, count, most)) in ITEM_LISTS.into_iter().enumerate() {
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for k in 0..count {
            let from = at(BAG) + start + k;
            let held = block[from];
            let id = (c << 12 | k) as u16;
            let label = match item_name(aigis, id) {
                Some(name) => {
                    let n = seen.entry(name).or_default();
                    *n += 1;
                    if *n > 1 { format!("{name} ({n})") } else { name.to_string() }
                }
                None if held != 0 => format!("Item {id:04X}"),
                None => continue,
            };
            let path = ["Items", title, &label];
            if i64::from(held) > most {
                b.info(&path, held);
            } else if most > 0 {
                b.ranged(&path, from, Kind::U8, 0, most);
            }
        }
    }
    let mut doc = b.finish("Persona 3 Reload save", Checksum::Touched(if aigis { settle_aigis } else { settle_journey })).with_note(crate::i18n::tx("Yen, difficulty, items, Personas and the compendium, party levels, stats and skills, social stats and Social Link ranks."));
    persona::link(
        &mut doc,
        persona::Links { forms, exp_key: "Experience", slots, curve: persona_exp, levels, skills: persona::names(SKILLS), traits: HashMap::new(), original: HashMap::new(), fixed: Default::default() },
    );
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(out: &mut Vec<u8>, idx: u32, val: u32) {
        out.extend(prefix());
        out.extend(idx.to_le_bytes());
        out.push(0);
        out.extend(val.to_le_bytes());
    }

    fn synthetic(shift: u32) -> Vec<u8> {
        let mut d = b"GVAS\x02\0\0\0".to_vec();
        d.extend_from_slice(CLASS);
        let hp = 13070 + shift;
        record(&mut d, 7257 + shift, 5000);
        for (i, v) in [(hp - 6, 0x10100), (hp - 5, 3), (hp - 4, 0x2b4), (hp, 700), (hp + 1, 400), (hp + 4, 50), (hp + 5, 1234)] {
            record(&mut d, i, v);
        }
        d.extend(b"\x05\0\0\0None\0");
        d
    }

    #[test]
    fn steam_layer_round_trips() {
        let plain = synthetic(0);
        let enc = steam_encrypt(&plain);
        assert!(enc.starts_with(&STEAM_MAGIC));
        assert_eq!(steam_decrypt(&enc).unwrap(), plain);
    }

    #[test]
    fn reads_both_layouts() {
        for shift in [0, 4] {
            let t = parse(&synthetic(shift)).expect("parses");
            assert_eq!(t.view["Protagonist"]["Yen"], 5000, "yen at shift {shift}");
            assert_eq!(t.view["Party"]["Protagonist"]["Level"], 50);
            assert_eq!(t.view["Party"]["Protagonist"]["HP"], 700);
        }
        assert!(parse(b"GVAS").is_err());
    }

    /// Records appear for values raised from zero and go again when they are put back.
    #[test]
    fn zeros_can_be_edited_and_put_back() {
        let d = synthetic(4);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let was = doc.view.clone();
        doc.set("/Items/Materials/Ruby", 5.into()).unwrap();
        doc.set("/Personas/Persona 01/Persona", "Jack Frost".into()).unwrap();
        doc.set("/Party/Protagonist/Level", 60.into()).unwrap();
        assert_eq!(doc.view["Party"]["Protagonist"]["Experience"], 302_410);
        assert_eq!(doc.view["Compendium"]["Jack Frost"], true);
        assert!(doc.set("/Personas/Persona 02/Persona", "Arsene".into()).is_err(), "an add-on the save doesn't have");
        let out = doc.to_bytes().unwrap();
        let (_, records) = area(&out).expect("still one run in order");
        let get = |i: usize| records.iter().find(|r| r.0 == i + 4).map_or(0, |r| r.1);
        let frost = FORMS.iter().find(|f| f.name == "Jack Frost").unwrap();
        for own in [HERO_STOCK, COMPENDIUM + PERSONA * usize::from(frost.id)] {
            assert_eq!(get(own), u32::from(frost.id) << 16 | 1);
            assert_eq!(get(own + 1), u32::from(frost.level));
            assert_eq!(i64::from(get(own + 2)), persona_exp(frost.level.into()));
        }
        assert_eq!(parse(&out).unwrap().view, doc.view);
        for (k, v) in [("/Items/Materials/Ruby", 0.into()), ("/Personas/Persona 01/Persona", persona::NONE.into()), ("/Compendium/Jack Frost", false.into()), ("/Party/Protagonist/Level", 50.into())] {
            let v: serde_json::Value = v;
            doc.set(k, v).unwrap();
        }
        assert_eq!(doc.view, was);
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    /// A block that isn't one clean run of records is refused rather than rewritten.
    #[test]
    fn an_odd_run_is_refused() {
        let mut d = synthetic(0);
        record(&mut d, 5, 1);
        assert!(area(&d).is_none() && parse(&d).is_err());
        let mut d = b"GVAS".to_vec();
        for (i, v) in [(4, 1), (4, 2)] {
            record(&mut d, i, v);
        }
        assert!(area(&d).is_none(), "the same place twice");
    }

    #[test]
    fn tables_agree() {
        assert_eq!([25, 80, 99].map(party_exp), [21_885, 716_810, 1_358_429]);
        for forms in [FORMS, AIGIS_FORMS] {
            assert!(forms.windows(2).all(|w| w[0].id < w[1].id) && forms.iter().all(|f| f.id < 464));
            assert!(forms.iter().all(|f| f.skills.len() <= 8 && f.skills.iter().all(|s| SKILLS.iter().any(|e| e.0 == *s))));
        }
        for t in [ITEMS, AIGIS_ITEMS, SKILLS] {
            assert!(t.windows(2).all(|w| w[0].0 < w[1].0));
        }
        assert_eq!((item_name(false, 0x31), item_name(true, 0x31), item_name(true, 0x3001)), (Some("Heavenly Windbow"), Some("Longbow of Sorrow"), item_name(false, 0x3001)));
    }

    /// SAVE_EDITOR_P3R_DIR = a folder of folders of SaveData*.sav: every one is written back as
    /// it was, takes a round of edits and reads back the same. SAVE_EDITOR_P3R_OUT keeps them.
    #[test]
    #[ignore]
    fn real_folder() {
        let dir = std::env::var("SAVE_EDITOR_P3R_DIR").unwrap();
        let files = std::fs::read_dir(dir).unwrap().flat_map(|e| std::fs::read_dir(e.unwrap().path()).into_iter().flatten()).map(|e| e.unwrap().path());
        let mut n = 0;
        for path in files.filter(|p| p.extension().is_some_and(|e| e == "sav")) {
            let file = std::fs::read(&path).unwrap();
            let Some(d) = steam_decrypt(&file).filter(|d| has(d, b"SaveDataArea\0")) else { continue };
            let mut doc = parse(&d).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert_eq!(put(&d, &{
                let (_, r) = area(&d).unwrap();
                let mut block = vec![0u8; 4 * WORDS.max(r.last().unwrap().0 + 1)];
                r.iter().for_each(|(i, v)| block[4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes()));
                block
            }), d);
            let leader = if has(&d, AIGIS_CLASS) { "Aigis" } else { "Protagonist" };
            let mut edits = vec![(format!("/{leader}/Yen"), 1234.into()), (format!("/Party/{leader}/Level"), 77.into()), ("/Items/Consumables/Medicine".into(), 0.into()), ("/Items/Materials/Ruby".into(), 42.into())];
            edits.extend(doc.view["Compendium"].as_object().unwrap().iter().filter(|(_, v)| **v == false).map(|(k, _)| (format!("/Compendium/{k}"), true.into())));
            if !doc.view["Difficulty"].is_null() {
                edits.push(("/Difficulty".into(), "Easy".into()));
            }
            if let Some(i) = (1..=STOCK).find(|i| doc.view["Personas"][format!("Persona {i:02}")]["Persona"] == persona::NONE) {
                edits.push((format!("/Personas/Persona {i:02}/Persona"), "Jack Frost".into()));
            }
            for (k, v) in edits {
                let v: serde_json::Value = v;
                if let Err(e) = doc.set(&k, v) {
                    println!("{}: {k}: {e}", path.display());
                }
            }
            let out = doc.to_bytes().unwrap();
            assert!(parse(&out).unwrap().view == doc.view, "{}", path.display());
            if let Ok(to) = std::env::var("SAVE_EDITOR_P3R_OUT") {
                let name = format!("{}-{}", path.parent().and_then(|p| p.file_name()).unwrap().to_string_lossy(), path.file_name().unwrap().to_string_lossy());
                std::fs::write(std::path::Path::new(&to).join(name), steam_encrypt(&out)).unwrap();
            }
            n += 1;
        }
        println!("{n} saves");
        assert!(n > 0);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(0), 30);
    }
}
