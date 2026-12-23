//! Persona 3 and Persona 3 FES (PlayStation 2), both of FES's stories. Three sizes of name make
//! the layouts shift against each other, and two one-byte sums guard a save: one for what the
//! load screen shows, one for the rest. Layout and names after RyudoSynbios/game-tools-collection
//! (MIT; see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Choices, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Persona 3 (PlayStation 2) save";
static DATA: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| crate::packed_text!("fmt/data/p3ps2.tsv"));
const NONE: &str = "None";

const PARTY: [&str; 9] = ["Yukari", "Aigis", "Mitsuru", "Junpei", "Fuuka", "Akihiko", "Ken", "Shinjiro", "Koromaru"];
const PARTY_LEN: usize = 964;
const STATS: [&str; 5] = ["Strength", "Magic", "Endurance", "Agility", "Luck"];
const GEAR_KINDS: [&str; 4] = ["Weapon", "Body", "Feet", "Accessory"];
const PERSONA_LEN: usize = 52;
const PERSONAS: usize = 10;
const GEAR: usize = 0x5FC;
const GEAR_LEN: usize = 20;
const GEAR_SLOTS: usize = 300;
/// Empty places offered to put a new piece in.
const SPARE: usize = 10;
const DIFFICULTIES: [&str; 3] = ["Normal", "Easy", "Hard"];
const QUEST_ITEMS: u8 = 8;
const MOST_EXP: i64 = 9_999_999;

#[derive(Clone, Copy)]
struct Layout {
    /// The Japanese and Korean versions keep shorter names.
    asia: bool,
    fes: bool,
}

impl Layout {
    fn of(d: &[u8]) -> Option<Layout> {
        let (asia, fes) = match d.len() {
            36170 => (false, false),
            36182 => (false, true),
            36130 => (true, false),
            36142 => (true, true),
            _ => return None,
        };
        Some(Layout { asia, fes })
    }

    /// Where a place of the first European and American version is in this one.
    fn at(self, at: usize) -> usize {
        let names = [0x22, 0x34, 0x52, 0x64].iter().filter(|&&n| self.asia && at >= n).count();
        at - 10 * names + if self.fes && at >= 0x639D { 12 } else { 0 }
    }

    /// The two sums: where each is and what it covers.
    fn sums(self) -> [(usize, std::ops::Range<usize>); 2] {
        [(self.at(0x36), 4..self.at(0x36)), (self.at(0x8D45), self.at(0x38)..self.at(0x8D3D))]
    }
}

struct Gear {
    name: &'static str,
    kind: u16,
    class: u16,
    /// Attack, defense or evasion, and how often a weapon hits.
    power: [u16; 2],
    hit: u16,
}

struct Tables {
    skills: Choices,
    skill_names: HashMap<u16, &'static str>,
    personas: Choices,
    persona_names: HashMap<u16, &'static str>,
    effects: Choices,
    gear_menu: Choices,
    gear: HashMap<u16, Gear>,
}

/// The rows of one kind: number, second kind, name and FES's own name.
fn rows(kind: &'static str, fes: bool) -> impl Iterator<Item = (u16, &'static str, &'static str)> {
    let cells = DATA.lines().map(|l| l.split('\t').collect::<Vec<_>>());
    cells.filter(move |c| c[0] == kind && (fes || c[2].is_empty())).map(move |c| (c[1].parse().unwrap_or(0), c[3], if fes && !c[5].is_empty() { c[5] } else { c[4] }))
}

fn tables(fes: bool) -> &'static Tables {
    static T: [OnceLock<Tables>; 2] = [const { OnceLock::new() }; 2];
    T[usize::from(fes)].get_or_init(|| {
        let menu = |kind| {
            let list = rows(kind, fes).map(|(id, _, name)| (name.to_string(), id.into()));
            Choices::new(&std::iter::once((NONE.to_string(), 0)).chain(list).collect::<Vec<_>>())
        };
        let names = |kind| rows(kind, fes).map(|(id, _, name)| (id, name)).collect();
        let gear = rows("gear", fes).filter_map(|(id, v, name)| {
            let v: Vec<u16> = v.split(',').filter_map(|n| n.parse().ok()).collect();
            let &[kind, class, first, second, hit] = &v[..] else { return None };
            Some((id, Gear { name, kind, class, power: [first, second], hit }))
        });
        Tables {
            skills: menu("skill"),
            skill_names: names("skill"),
            personas: Choices::new(&rows("persona", fes).map(|(id, _, name)| (name.to_string(), id.into())).collect::<Vec<_>>()),
            persona_names: names("persona"),
            effects: menu("effect"),
            gear_menu: menu("gear"),
            gear: gear.collect(),
        }
    })
}

fn u16_at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

fn sum(d: &[u8], over: std::ops::Range<usize>) -> u8 {
    d[over].iter().fold(0, |s, b| s.wrapping_add(*b))
}

pub fn looks(d: &[u8]) -> bool {
    Layout::of(d).is_some_and(|l| d.starts_with(&[3, 0, 0, 0]) && l.sums().into_iter().all(|(at, over)| d[at] == sum(d, over)))
}

fn seal(d: &mut Vec<u8>) {
    let Some(l) = Layout::of(d) else { return };
    for (at, over) in l.sums() {
        d[at] = sum(d, over);
    }
}

/// The experience a level starts at, for the protagonist and for the party.
fn exp_of(level: u8) -> u32 {
    let l = u32::from(level);
    if l < 2 { 0 } else { l * l * l * 14 / 10 + 10 }
}

fn level_of(exp: u32) -> u8 {
    (2..=99).take_while(|&l| exp_of(l) <= exp).last().unwrap_or(1)
}

/// A name of the Western and Korean versions, two bytes a letter from "!" at 0x8081.
fn name(b: &[u8]) -> String {
    b.chunks_exact(2).take_while(|c| c[0] != 0).map(|c| if c[0] == 0x80 && (0x80..0xDF).contains(&c[1]) { char::from(c[1] - 0x60) } else { '?' }).collect()
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let Some(l) = Layout::of(d) else { return Ok(()) };
    let t = tables(l.fes);
    let of = |k: &'static str| {
        changes.iter().filter_map(move |(tag, v)| {
            let mut places = tag.strip_prefix(k)?.split(':').map(|n| n.parse::<usize>().unwrap_or(0));
            Some((places.next()?, places.next().unwrap_or(0), v))
        })
    };
    const NUMBER: &str = "this must be a whole number";
    for (level, exp, v) in of("exp:") {
        let v: u32 = v.parse().map_err(|_| NUMBER)?;
        d[exp..exp + 4].copy_from_slice(&v.to_le_bytes());
        d[level] = level_of(v);
    }
    for (level, exp, v) in of("level:") {
        d[level] = v.parse().map_err(|_| NUMBER)?;
        if level_of(u32_at(d, exp)) != d[level] {
            let start = exp_of(d[level]);
            d[exp..exp + 4].copy_from_slice(&start.to_le_bytes());
        }
    }
    d[0x0C] = d[l.at(0x72)];
    for (at, _, v) in of("difficulty:") {
        d[at] = d[at] & !2 | u8::from(v == "Easy") << 1;
        d[at + 1] = d[at + 1] & !2 | u8::from(v == "Hard") << 1;
        d[0x0D] = DIFFICULTIES.iter().position(|n| n == v).unwrap_or(0) as u8;
    }
    for (at, _, v) in of("gear:") {
        let Some((id, g)) = t.gear.iter().find(|(_, g)| g.name == v) else { continue };
        let power = g.power[usize::from(l.fes)];
        let part = |kind, n| if g.kind == kind { n } else { 0 };
        let words = [*id, 0, g.class, if g.kind == 3 { 4 } else { g.kind }, 0, part(0, power), part(0, g.hit), part(1, power), part(2, power), 0];
        for (i, w) in words.into_iter().enumerate() {
            d[at + 2 * i..at + 2 * i + 2].copy_from_slice(&w.to_le_bytes());
        }
    }
    seal(d);
    Ok(())
}

/// Level, stats and skills of the Persona at `at`.
fn persona(b: &mut Builder, t: &'static Tables, table: &str, row: &str, at: usize) {
    for (i, stat) in STATS.into_iter().enumerate() {
        let most = b.d[at + 0x1C + i].max(99);
        b.ranged(&[table, row, stat], at + 0x1C + i, Kind::U8, 1, most.into());
    }
    let skills = if table == "Party" { "Party skills" } else { "Persona skills" };
    for i in 0..8 {
        let (path, at) = ([skills, row, &format!("Skill {}", i + 1)], at + 0x0C + 2 * i);
        let id = u16_at(b.d, at);
        if id == 0 || t.skill_names.contains_key(&id) {
            b.pick_from(&path, at, Kind::U16, &t.skills);
        } else {
            b.info(&path, "Unknown");
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let l = Layout::of(d).filter(|_| looks(d)).ok_or("not a Persona 3 save")?;
    let t = tables(l.fes);
    // The Answer begins with Aigis at level 25, and its days count on from The Journey's.
    let answer = l.fes && u16_at(d, 4) >= 0x168;
    let mut b = Builder::new(d);
    let at = |place| l.at(place);

    let hero = "Protagonist";
    let story = if answer { "The Answer" } else if l.fes { "The Journey" } else { "Persona 3" };
    b.info(&[hero, "Story"], story);
    if !answer && !(l.asia && d[at(0x40)] != 0x80) {
        let (last, first) = (name(&d[at(0x40)..at(0x52)]), name(&d[at(0x52)..at(0x64)]));
        b.info(&[hero, "Name"], format!("{first} {last}"));
    }
    b.ranged(&[hero, "Yen"], at(0x5D60), Kind::U32, 0, 9_999_999);
    level(&mut b, hero, "", at(0x72), at(0xB0));
    b.ranged(&[hero, "HP"], at(0x74), Kind::U16, 1, 999);
    b.ranged(&[hero, "SP"], at(0x76), Kind::U16, 0, 999);
    if !answer {
        for (i, stat) in ["Academics", "Charm", "Courage"].into_iter().enumerate() {
            b.ranged(&[hero, stat], at(0xA8) + 2 * i, Kind::U16, 0, 999);
        }
        let hard = at(0x5CFA);
        let now = if d[hard + 1] & 2 != 0 { 2 } else { usize::from(d[hard] & 2 != 0) };
        b.option_at(&[hero, "Difficulty"], DIFFICULTIES.map(String::from).to_vec(), now, format!("difficulty:{hard}"));
    }

    for (i, who) in PARTY.into_iter().enumerate().filter(|(i, _)| !(answer && *i == 1)) {
        let who = if answer && i == 7 { "Metis" } else { who };
        let (person, own) = (at(0x63B1) + i * PARTY_LEN, at(0x64A9) + i * PARTY_LEN);
        b.info(&["Party", who, "Persona"], t.persona_names.get(&u16_at(d, own + 2)).copied().unwrap_or(NONE));
        level(&mut b, "Party", who, own + 4, own + 8);
        b.ranged(&["Party", who, "HP"], person + 8, Kind::U16, 1, 999);
        b.ranged(&["Party", who, "SP"], person + 10, Kind::U16, 0, 999);
        persona(&mut b, t, "Party", who, own);
        for (k, kind) in GEAR_KINDS.into_iter().enumerate() {
            let worn = at(0x6419) + i * PARTY_LEN + k * GEAR_LEN;
            b.info(&["Party equipment", who, kind], t.gear.get(&u16_at(d, worn)).map_or(NONE, |g| g.name));
            effect(&mut b, t, &["Party equipment", who, &format!("{kind} effect")], worn);
        }
    }

    for i in 0..PERSONAS {
        let at = at(0x2418) + i * PERSONA_LEN;
        if u16_at(d, at + 2) == 0 {
            continue;
        }
        let row = format!("Slot {}", i + 1);
        b.pick_from(&["Personas", &row, "Persona"], at + 2, Kind::U16, &t.personas);
        b.ranged(&["Personas", &row, "Level"], at + 4, Kind::U8, 1, 99);
        b.ranged(&["Personas", &row, "Experience"], at + 8, Kind::U32, 0, MOST_EXP);
        persona(&mut b, t, "Personas", &row, at);
    }

    let gear = |i: usize| at(GEAR) + i * GEAR_LEN;
    let used = (0..GEAR_SLOTS).rev().find(|&i| u16_at(d, gear(i)) != 0).map_or(0, |i| i + 1);
    for i in 0..(used + SPARE).min(GEAR_SLOTS) {
        let (at, row) = (gear(i), format!("{:03}", i + 1));
        match u16_at(d, at) {
            0 => b.option_from(&["Equipment", &row, "Item"], &t.gear_menu, NONE, format!("gear:{at}")),
            id => {
                b.info(&["Equipment", &row, "Item"], t.gear.get(&id).map_or("Unknown", |g| g.name));
                effect(&mut b, t, &["Equipment", &row, "Effect"], at);
            }
        }
    }

    for (id, kind, name) in rows("item", l.fes) {
        let at = at(0x1D74) + 2 * usize::from(id);
        let held = u16_at(d, at);
        if kind.parse() == Ok(QUEST_ITEMS) {
            if held > 0 {
                b.info(&["Quest items", name], held);
            }
        } else {
            b.ranged(&["Items", name], at, Kind::U16, 0, held.max(99).into());
        }
    }
    if !answer {
        for (id, _, name) in rows("link", l.fes) {
            let id = usize::from(id);
            if d[at(0xC6) + id] > 0 {
                let state = at(0x5BB8) + id / 8;
                b.ranged(&["Social Links", name, "Rank"], at(0xC6) + id, Kind::U8, 1, 10);
                b.tick(&["Social Links", name, "Reversed"], state, Kind::U8, id as u32 % 8);
                b.tick(&["Social Links", name, "Broken"], state + 8, Kind::U8, id as u32 % 8);
            }
        }
    }
    Ok(b.finish_with(KIND, Checksum::Custom(seal), Some(post)).with_note(tx("Close the emulator first.")))
}

/// A level and the experience it goes with, which move together.
fn level(b: &mut Builder, table: &str, row: &str, level: usize, exp: usize) {
    let path = |field| [table, row, field].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>();
    let (now, has) = (b.d[level], u32_at(b.d, exp));
    b.count(&path("Level"), now.into(), 1, 99, format!("level:{level}:{exp}"));
    b.count(&path("Experience"), has.into(), 0, MOST_EXP, format!("exp:{level}:{exp}"));
}

fn effect(b: &mut Builder, t: &'static Tables, path: &[&str], gear: usize) {
    if t.gear.contains_key(&u16_at(b.d, gear)) && t.effects.has(b.d[gear + 9].into()) {
        b.pick_from(path, gear + 9, Kind::U8, &t.effects);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(len: usize) -> Vec<u8> {
        let mut d = vec![0u8; len];
        d[0] = 3;
        let l = Layout::of(&d).unwrap();
        for (i, c) in [0x80, 0xA1, 0x80, 0xC2].into_iter().enumerate() {
            d[l.at(0x40) + i] = c;
        }
        d[l.at(0x72)] = 1;
        d[l.at(0x74)] = 60;
        let p = l.at(0x2418);
        d[p] = 1;
        d[p + 2] = 1;
        d[p + 4] = 1;
        d[p + 0x1C..p + 0x21].fill(2);
        d[l.at(0xC6)] = 1;
        seal(&mut d);
        d
    }

    #[test]
    fn every_version_is_edited_and_sealed() {
        for len in [36130, 36142, 36170, 36182] {
            let d = image(len);
            let l = Layout::of(&d).unwrap();
            assert!(looks(&d), "{len}");
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            for (p, v) in [("/Protagonist/Yen", 500), ("/Protagonist/Level", 50), ("/Items/Soma", 9), ("/Social Links/Fool/Rank", 10), ("/Party/Junpei/Experience", 22000)] {
                doc.set(p, v.into()).unwrap();
            }
            assert_eq!(doc.set("/Equipment/001/Item", "Orgilabeus".into()).is_ok(), l.fes);
            doc.set("/Equipment/002/Item", "Juzumaru".into()).unwrap();
            doc.set("/Protagonist/Difficulty", "Hard".into()).unwrap();
            doc.set("/Personas/Slot 1/Persona", "Loki".into()).unwrap();
            assert!(doc.set("/Personas/Slot 1/Persona", NONE.into()).is_err());
            doc.set("/Persona skills/Slot 1/Skill 2", "Agidyne".into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(looks(&out));
            assert_eq!((out[l.at(0x72)], u32_at(&out, l.at(0xB0)), out[0x0C]), (50, 175_010, 50));
            assert_eq!(out[l.at(0x64A9) + 3 * PARTY_LEN + 4], 25);
            assert_eq!((out[l.at(0x5CFB)], out[0x0D]), (2, 2));
            let second = l.at(GEAR) + GEAR_LEN;
            assert_eq!([0, 4, 6, 10, 12].map(|o| u16_at(&out, second + o)), [6, 1, 0, 42, 91]);
            assert_eq!(u16_at(&out, l.at(0x2418) + 14), 3);
            let again = parse(&out).unwrap();
            assert!(doc.view == again.view || doc.reshaped() && doc.agrees_with(&again));
        }
    }

    #[test]
    fn a_wrong_sum_or_size_is_refused() {
        let mut d = image(36170);
        d[0x5000] ^= 1;
        assert!(!looks(&d));
        assert!(!looks(&vec![0; 36171]));
    }

    #[test]
    fn levels_follow_experience() {
        assert_eq!([1, 2, 3, 25, 99].map(exp_of), [0, 21, 47, 21885, 1_358_428]);
        assert_eq!([0, 20, 21, 21884, 21885, 9_999_999].map(level_of), [1, 1, 2, 24, 25, 99]);
    }

    /// `P3_SAVES=<dir of the bare save files> [P3_OUT=<dir>] cargo test --lib p3ps2 -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_saves() {
        for f in std::fs::read_dir(std::env::var("P3_SAVES").expect("P3_SAVES")).unwrap().flatten() {
            let d = std::fs::read(f.path()).unwrap();
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let fields: Vec<String> = doc.editable.iter().map(|(p, _)| p.to_string()).collect();
            let mut n = 0;
            for p in &fields {
                let new = match doc.view.pointer(p).unwrap().clone() {
                    serde_json::Value::Bool(v) => (!v).into(),
                    serde_json::Value::String(_) => {
                        let kinds = [("effect", "+30 HP"), ("Effect", "+30 HP"), ("Skill ", "Agidyne"), ("/Item", "Juzumaru"), ("Difficulty", "Hard"), ("/Persona", "Loki")];
                        kinds.iter().find(|k| p.contains(k.0)).unwrap().1.into()
                    }
                    v => serde_json::Value::from(v.as_i64().unwrap() + 1),
                };
                match doc.set(p, new) {
                    Ok(_) => n += 1,
                    Err(e) => println!("{p}: {e}"),
                }
            }
            let out = doc.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert!(doc.view == again.view || doc.reshaped() && doc.agrees_with(&again));
            println!("{:?}: {n} of {} edited", f.file_name(), fields.len());
            if let Ok(to) = std::env::var("P3_OUT") {
                std::fs::write(std::path::Path::new(&to).join(f.file_name()), out).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("image", &image(36170), 30);
    }
}
