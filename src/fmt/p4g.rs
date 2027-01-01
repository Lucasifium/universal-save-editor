//! Persona 4 Golden (PC) `dataNNNN.bin`. Field positions from the MIT-licensed P4G Save
//! Tool (Fennec-kun): yen at 88, the protagonist's level at 3290, total experience at
//! 3348 and the five social stats from 3336 (in the game's order: Courage, Knowledge,
//! Diligence, Understanding, Expression). The game also keeps an MD5 of each save in
//! the matching `.binslot` (bytes 0x18–0x27), which is updated when the save is written
//! (see `formats::companion_files`). The same tool gives the item counts (one byte per item id
//! from 136), the twelve Persona slots of 48 bytes from 2700 (the record of `persona`), the
//! party members' own Personas (132 bytes each from 3500), the Social Links (16 bytes each from
//! 6512: who +0, rank +2) and the compendium (a Persona record per number from 9688); names
//! come from `p4g_tables`. Everybody's record is 132 bytes from 3284, the protagonist's first:
//! who it is +2, HP +8 and SP +10 (the sample saves have each friend's usual starting values,
//! and 585 / 372 for the protagonist at level 99).

use super::fields::{Builder, Checksum, Kind};
use super::p4g_forms::FORMS;
use super::p4g_tables::{ITEMS, PERSONAS, SKILLS};
use super::persona::{self, by_id, Form, Kinds, MAX_EXP};
use crate::tree::TreeDoc;
use std::collections::HashSet;

const INVENTORY: usize = 136;
const SLOTS: usize = 2700;
pub(super) const PERSONA_SIZE: usize = 48;
pub(super) const STOCK: usize = 12;
/// The party's Personas, in the order of `PARTY`.
const PARTY_PERSONAS: usize = 3500;
const PARTY_SIZE: usize = 132;
/// Where HP is, for the protagonist and each member after them; SP follows.
const HP: usize = 3292;
pub(super) const PARTY: [&str; 7] = ["Yosuke", "Chie", "Yukiko", "Rise", "Kanji", "Naoto", "Teddie"];
const COMPENDIUM: usize = 9688;
const LINKS: usize = 6512;
const LINK_SLOTS: usize = 23;
/// Who each Social Link number is; `false` = the story raises the rank (shown, not changed).
/// The romantic and the friendly version of a link have a number each.
pub(super) const LINK_NAMES: [(u8, &str, bool); 34] = [
    (1, "Investigation Team (Fool)", false),
    (2, "Nanako (Justice)", true),
    (3, "Rise (Lovers)", true),
    (4, "Rise (Lovers, romance)", true),
    (5, "Yukiko (Priestess)", true),
    (6, "Yukiko (Priestess, romance)", true),
    (7, "Yosuke (Magician)", true),
    (8, "Dojima (Hierophant)", true),
    (9, "Sayoko (Devil)", true),
    (10, "Kanji (Emperor)", true),
    (11, "Chie (Chariot)", true),
    (12, "Chie (Chariot, romance)", true),
    (13, "Fox (Hermit)", true),
    (14, "Naoto (Fortune)", true),
    (15, "Naoto (Fortune, romance)", true),
    (16, "Kou (Strength)", true),
    (17, "Daisuke (Strength)", true),
    (18, "Naoki (Hanged Man)", true),
    (19, "Hisano (Death)", true),
    (20, "Margaret (Empress)", true),
    (21, "Ai (Moon)", true),
    (22, "Ai (Moon, romance)", true),
    (23, "Shu (Tower)", true),
    (24, "Teddie (Star)", false),
    (25, "Yumi (Sun)", true),
    (26, "Yumi (Sun, romance)", true),
    (27, "Ayane (Sun)", true),
    (28, "Ayane (Sun, romance)", true),
    (29, "Eri (Temperance)", true),
    (30, "Seekers of Truth (Judgement)", false),
    (31, "Adachi (Jester)", false),
    (32, "Adachi (Hunger)", false),
    (33, "Marie (Aeon)", true),
    (34, "Marie (Aeon, romance)", true),
];

/// The experience a carried Persona's level starts at: the sample saves' compendium has 111
/// Personas still at the level they start with, from 2 to 69, and all agree.
pub(super) fn persona_exp(level: i64) -> i64 {
    if level < 2 { 0 } else { level * level * level * (51_800 - 266 * level) / 10_000 + 10 }
}

/// The same for the party (their seven records in the sample saves agree) and the protagonist.
fn party_exp(level: i64) -> i64 {
    if level < 2 { 0 } else { level * level * level * 196 / 100 + 14 }
}

pub(super) use super::bytes::le16_or_0 as u16_at;

pub(super) fn persona_name(id: u16) -> Option<&'static str> {
    PERSONAS.get(usize::from(id)).copied().filter(|n| !n.is_empty())
}

pub fn looks(d: &[u8]) -> bool {
    if d.len() <= 10_000 {
        return false;
    }
    // The protagonist's surname from 16: the game's own text, each letter two bytes (0x80, then
    // the letter), ending with two zero bytes within 24 bytes.
    let mut n = 0;
    while n < 12 && d.get(16 + 2 * n) == Some(&0x80) && d.get(17 + 2 * n).is_some_and(|c| *c >= 0x80) {
        n += 1;
    }
    let ends = d.get(16 + 2 * n..18 + 2 * n) == Some(&[0, 0]);
    // The protagonist's level, and the first Persona slot in use with a known Persona.
    let level = d[3290];
    n > 0 && ends && (1..=99).contains(&level) && d[SLOTS] == 1 && (1..=PERSONAS.len() as u16).contains(&u16_at(d, SLOTS + 2))
}

fn settle(d: &mut Vec<u8>, touched: &[usize]) {
    settle_at(d, touched, SLOTS, COMPENDIUM - PERSONA_SIZE, FORMS);
}

/// Completes the Personas that were added (`touched`: where values were written): a slot is
/// marked as in use, and a new compendium entry (one per Persona id from `compendium`) gets its data.
pub(super) fn settle_at(d: &mut [u8], touched: &[usize], slots: usize, compendium: usize, forms: &'static [Form]) {
    for slot in 0..STOCK {
        let at = slots + PERSONA_SIZE * slot;
        if touched.contains(&(at + 2)) && u16_at(d, at + 2) != 0 {
            d[at] |= 1;
        }
    }
    for f in forms {
        let at = compendium + PERSONA_SIZE * usize::from(f.id);
        if touched.contains(&at) && d[at] & 1 == 1 && u16_at(d, at + 2) == 0 {
            persona::write_form(&mut d[at..at + PERSONA_SIZE], f, persona_exp);
        }
    }
}

/// HP and SP of party member `n` (0 = the protagonist), where both read like the game's.
fn health(b: &mut Builder, d: &[u8], path: &[&str], n: usize) {
    let at = HP + PARTY_SIZE * n;
    if usize::from(u16_at(d, at - 6)) == n + 1 && [at, at + 2].iter().all(|&o| (1..=999).contains(&u16_at(d, o))) {
        b.ranged(&[path, &["HP"]].concat(), at, Kind::U16, 1, 999);
        b.ranged(&[path, &["SP"]].concat(), at + 2, Kind::U16, 1, 999);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Persona 4 Golden save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Protagonist", "Yen"], 88, Kind::U32, 0, 9_999_999);
    b.ranged(&["Protagonist", "Level"], 3290, Kind::U8, 1, 99);
    b.ranged(&["Protagonist", "Experience"], 3348, Kind::U32, 0, MAX_EXP);
    health(&mut b, d, &["Protagonist"], 0);
    for (i, s) in ["Courage", "Knowledge", "Diligence", "Understanding", "Expression"].iter().enumerate() {
        b.ranged(&["Social stats", s], 3336 + 2 * i, Kind::U16, 0, 999);
    }
    for (i, who) in PARTY.into_iter().enumerate() {
        let at = PARTY_PERSONAS + PARTY_SIZE * i;
        let Some(name) = persona_name(u16_at(d, at + 2)).filter(|_| d[at] == 1) else { continue };
        b.info(&["Party", who, "Persona"], name);
        health(&mut b, d, &["Party", who], i + 1);
        persona::record(&mut b, &["Party", who], at, None, &Kinds { personas: &[], traits: &[], skills: SKILLS, more_skills: &[] });
    }
    for i in 0..STOCK {
        let at = SLOTS + i * PERSONA_SIZE;
        let id = u16_at(d, at + 2);
        // Any Persona of the compendium, or the one that's there.
        let mut list: Vec<(u16, &str)> = FORMS.iter().map(|f| (f.id, f.name)).collect();
        if by_id(FORMS, id).is_none() {
            list.extend(persona_name(id).map(|n| (id, n)));
        }
        persona::record(&mut b, &["Personas", &format!("Persona {:02}", i + 1)], at, None, &Kinds { personas: &list, traits: &[], skills: SKILLS, more_skills: &[] });
    }
    for f in FORMS {
        let at = COMPENDIUM + PERSONA_SIZE * (usize::from(f.id) - 1);
        let Some(rec) = d.get(at..at + PERSONA_SIZE) else { break };
        let path = ["Compendium", f.name];
        if rec.iter().all(|&x| x == 0) {
            b.field(&path, at, Kind::B8);
        } else {
            b.info(&path, rec[0] & 1 == 1);
        }
    }
    let mut met = HashSet::new();
    for slot in 0..LINK_SLOTS {
        let at = LINKS + 16 * slot;
        let (who, rank) = (d[at], d[at + 2]);
        let Some(&(_, name, editable)) = LINK_NAMES.iter().find(|l| l.0 == who) else { continue };
        // A number seen twice (damaged data) keeps its first slot only.
        if !met.insert(who) {
            continue;
        }
        if editable && (1..=10).contains(&rank) {
            b.ranged(&["Social links", name], at + 2, Kind::U8, 1, 10);
        } else {
            b.info(&["Social links", name], u64::from(rank));
        }
    }
    let mut seen = HashSet::new();
    for (id, cat, name) in ITEMS {
        let at = INVENTORY + *id as usize;
        if at >= SLOTS {
            continue;
        }
        let label = if seen.insert((*cat, *name)) { name.to_string() } else { format!("{name} (#{id})") };
        b.ranged(&["Items", cat, &label], at, Kind::U8, 0, 99);
    }
    let mut doc = b.finish("Persona 4 Golden save", Checksum::Touched(settle)).with_note(crate::i18n::tx("Yen, level, social stats, Social Link ranks, items, Personas and the compendium, and the party's levels, stats and skills. Keep the .binslot file beside it, as saving updates both."));
    let mut levels: Vec<(String, persona::Curve)> = vec![("/Protagonist".into(), party_exp)];
    levels.extend(PARTY.iter().map(|n| (format!("/Party/{n}"), party_exp as persona::Curve)));
    persona::link(
        &mut doc,
        persona::Links {
            forms: FORMS,
            exp_key: "Experience",
            slots: (1..=STOCK).map(|n| format!("/Personas/Persona {n:02}")).collect(),
            curve: persona_exp,
            levels,
            skills: persona::names(SKILLS),
            traits: Default::default(),
            original: Default::default(),
            fixed: Default::default(),
        },
    );
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; 12_000];
        d[16..20].copy_from_slice(&[0x80, 0xb2, 0, 0]);
        d[3290] = 12;
        d[SLOTS] = 1;
        d[SLOTS + 2] = 1; // Izanagi
        d[SLOTS + 4] = 7;
        d[SLOTS + 12..SLOTS + 14].copy_from_slice(&1u16.to_le_bytes()); // Agi
        d[SLOTS + 28..SLOTS + 33].copy_from_slice(&[5, 6, 7, 8, 9]);
        d[INVENTORY + 769] = 4;
        d
    }

    #[test]
    fn social_stats_start_with_courage() {
        let mut d = sample();
        d[3336] = 7;
        d[3338] = 9;
        let t = parse(&d).unwrap();
        assert_eq!(t.view["Social stats"]["Courage"], 7);
        assert_eq!(t.view["Social stats"]["Knowledge"], 9);
    }

    #[test]
    fn reads_and_edits_personas_and_items() {
        let d = sample();
        let mut t = parse(&d).unwrap();
        let s = serde_json::to_string(t.view_and_editable().0).unwrap();
        assert!(s.contains("Izanagi") && s.contains("\"Agi\""));
        let item = ITEMS.iter().find(|(id, _, _)| *id == 769).unwrap();
        t.set(&format!("/Items/{}/{}", item.1, item.2), serde_json::json!(40)).unwrap();
        t.set("/Personas/Persona 01/Level", serde_json::json!(30)).unwrap();
        t.set("/Personas/Persona 01/Skill 2", serde_json::json!("Agilao")).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out[INVENTORY + 769], 40);
        assert_eq!(out[SLOTS + 4], 30);
        assert_eq!(&out[SLOTS + 8..SLOTS + 12], &118_324u32.to_le_bytes());
        assert_eq!(&out[SLOTS + 14..SLOTS + 16], &2u16.to_le_bytes());
        assert_eq!(out.len(), d.len());
    }

    #[test]
    fn real_save_layout_is_found_without_a_marker_at_8() {
        let mut d = sample();
        d[8..10].copy_from_slice(&[0xc6, 0xc9]);
        assert!(looks(&d));
        // Not a save: no name, no level, no Persona.
        assert!(!looks(&vec![0u8; 12_000]));
        let mut e = d.clone();
        e[3290] = 0;
        assert!(!looks(&e));
        let mut e = d.clone();
        e[SLOTS] = 0;
        assert!(!looks(&e));
    }

    /// A new Persona arrives as it starts out, in use and registered; the slot can be emptied
    /// again. Everybody's level brings its experience, and only links that are started show.
    #[test]
    fn a_new_persona_starts_out_complete() {
        let mut d = sample();
        d.resize(COMPENDIUM + PERSONA_SIZE * 256, 0);
        let yosuke = PARTY_PERSONAS;
        d[yosuke..yosuke + 5].copy_from_slice(&[1, 0, 192, 0, 3]);
        d[LINKS..LINKS + 3].copy_from_slice(&[7, 0, 1]);
        {
            // Yosuke's 92 HP and 63 SP.
            let mut d = d.clone();
            let at = HP + PARTY_SIZE;
            (d[at - 6], d[at], d[at + 2]) = (2, 92, 63);
            let mut t = parse(&d).unwrap();
            assert_eq!((&t.view["Party"]["Yosuke"]["HP"], &t.view["Party"]["Yosuke"]["SP"]), (&92.into(), &63.into()));
            t.set("/Party/Yosuke/SP", 400.into()).unwrap();
            assert!(t.set("/Party/Yosuke/HP", 1000.into()).is_err());
            assert_eq!(u16_at(&t.to_bytes().unwrap(), at + 2), 400);
        }
        d[LINKS + 16..LINKS + 19].copy_from_slice(&[1, 0, 2]);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Party"]["Yosuke"]["Persona"], "Jiraiya");
        assert!(t.view["Party"].get("Chie").is_none());
        assert!(t.view["Protagonist"].get("HP").is_none() && t.view["Party"]["Yosuke"].get("HP").is_none());
        assert_eq!(t.view["Social links"].as_object().unwrap().len(), 2);
        assert!(!t.editable.contains_key("/Social links/Investigation Team (Fool)"));
        assert!(t.set("/Personas/Persona 02/Level", 5.into()).is_err());
        {
            // A compendium entry with data that isn't registered is left alone.
            let mut d = d.clone();
            d[COMPENDIUM + PERSONA_SIZE * 11 + 4] = 9;
            let name = by_id(FORMS, 12).unwrap().name;
            let mut t = parse(&d).unwrap();
            t.set("/Personas/Persona 02/Persona", name.into()).unwrap();
            let out = t.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, t.view);
        }
        assert!(t.set("/Personas/Persona 02/Persona", "Izanagi".into()).is_err());
        t.set("/Personas/Persona 02/Persona", "Pixie".into()).unwrap();
        assert_eq!(t.view["Compendium"]["Pixie"], true);
        let empty = {
            let mut t = t.clone();
            t.set("/Personas/Persona 02/Persona", "None".into()).unwrap();
            t.set("/Compendium/Pixie", false.into()).unwrap();
            t.to_bytes().unwrap()
        };
        assert_eq!(empty, d);
        t.set("/Party/Yosuke/Level", 55.into()).unwrap();
        t.set("/Protagonist/Level", 34.into()).unwrap();
        t.set("/Social links/Yosuke (Magician)", 10.into()).unwrap();
        let out = t.to_bytes().unwrap();
        let pixie = by_id(FORMS, FORMS.iter().find(|f| f.name == "Pixie").unwrap().id).unwrap();
        let mut rec = [0u8; PERSONA_SIZE];
        rec[0] = 1;
        persona::write_form(&mut rec, pixie, persona_exp);
        assert_eq!(rec[8], 51);
        assert_eq!(out[SLOTS + PERSONA_SIZE..SLOTS + 2 * PERSONA_SIZE], rec);
        let at = COMPENDIUM + PERSONA_SIZE * (usize::from(pixie.id) - 1);
        assert_eq!(out[at..at + PERSONA_SIZE], rec);
        assert_eq!(&out[yosuke + 8..yosuke + 12], &326_109u32.to_le_bytes());
        assert_eq!(&out[3348..3352], &77_049u32.to_le_bytes());
        assert_eq!(out[LINKS + 2], 10);
        assert_eq!(parse(&out).unwrap().view, t.view);
    }

    #[test]
    fn tables_agree() {
        assert_eq!([2, 20, 46, 69].map(persona_exp), [51, 37_194, 385_110, 1_098_741]);
        assert_eq!([3, 15, 25, 55].map(party_exp), [66, 6_629, 30_639, 326_109]);
        assert!(FORMS.windows(2).all(|w| w[0].id < w[1].id));
        for f in FORMS {
            assert_eq!(persona_name(f.id), Some(f.name));
            assert!(f.skills.len() <= 8 && f.skills.iter().all(|s| SKILLS.iter().any(|e| e.0 == *s)), "{}", f.name);
        }
        let names: HashSet<_> = FORMS.iter().map(|f| f.name).collect();
        assert_eq!(names.len(), FORMS.len());
    }

    #[test]
    fn unchanged_save_round_trips() {
        let d = sample();
        assert_eq!(parse(&d).unwrap().to_bytes().unwrap(), d);
    }

    #[test]
    fn binslot_checksum_follows_the_save() {
        use md5::Digest;
        let dir = std::env::temp_dir().join(format!("p4g_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let save = dir.join("data0001.bin");
        let mut slot = b"SAVE0001".to_vec();
        slot.resize(884, 0);
        std::fs::write(dir.join("data0001.binslot"), &slot).unwrap();
        let data = vec![7u8; 1000];
        let out = crate::formats::companion_files(&save, &data);
        assert_eq!(out.len(), 1);
        assert_eq!(&out[0].1[0x18..0x28], &md5::Md5::digest(&data)[..]);
        assert_eq!(out[0].1.len(), 884);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    #[ignore]
    fn real_saves() {
        for f in std::env::var("P4G_SAVES").unwrap().split(',') {
            let d = std::fs::read(f).unwrap();
            assert!(looks(&d), "{f}");
            let mut t = parse(&d).unwrap();
            println!("{}", serde_json::to_string(t.view_and_editable().0).unwrap().chars().take(900).collect::<String>());
            assert_eq!(t.to_bytes().unwrap(), d);
            // The whole compendium, a Persona for the first empty slot and new levels.
            for f in FORMS {
                let _ = t.set(&format!("/Compendium/{}", f.name), true.into());
            }
            t.set("/Personas/Persona 02/Persona", "Yoshitsune".into()).unwrap();
            t.set("/Protagonist/Level", 50.into()).unwrap();
            t.set("/Party/Naoto/Level", 60.into()).unwrap();
            t.set("/Party/Yosuke/Skill 8", "Garudyne".into()).unwrap();
            let out = t.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, t.view);
            if let Ok(to) = std::env::var("P4G_OUT") {
                std::fs::write(std::path::Path::new(&to).join(std::path::Path::new(f).file_name().unwrap()), out).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
