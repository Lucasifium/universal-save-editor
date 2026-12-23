//! Persona 4 (PlayStation 2): `BASLUS-21782SaveN` and its European twin, always 171,112 bytes. From
//! 0x38 the save is a list of parts, each `[u32 number][u32 size][data]`; part 0x2000 holds the sum
//! of every byte from 0x38 up to it, in one byte. The parts have the records of Persona 4 Golden
//! (see `p4g`): 2 the protagonist (level +6, HP +8, SP +10, social stats from +48, experience
//! +60), 3 the Social Links from +8, 6 the item counts, 15 the Personas carried, 16 the
//! compendium by id, 18 the yen, and per party member `n` 0x100 * n + 1 and + 5 (their Persona).
//! What the game doesn't have yet (Personas, items and skills added in Golden) was told apart by what turns
//! up in public saves, several of them finished more than once.

use super::fields::{Builder, Checksum, Kind};
use super::p4g::{persona_exp, persona_name, settle_at, u16_at, LINK_NAMES, PARTY, PERSONA_SIZE, STOCK};
use super::p4g_forms::FORMS;
use super::p4g_tables::{ITEMS, SKILLS};
use super::persona::{self, Form, Kinds, MAX_EXP};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashSet;
use std::sync::OnceLock;

pub const KIND: &str = "Persona 4 (PlayStation 2) save";
const LEN: usize = 171_112;
const FIRST: usize = 0x38;
const SUM: u32 = 0x2000;
const LINK_SLOTS: usize = 21;

/// The Personas that aren't new in Golden.
fn forms() -> &'static [Form] {
    &FORMS[..FORMS.partition_point(|f| f.id < 232)]
}

fn has_item(id: u16) -> bool {
    matches!(id, 1..=293 | 295..=419 | 433..=519 | 521..=684 | 686 | 695..=819 | 1004..=1014 | 1235..=1238 | 1259..=1533)
}

fn has_skill(id: u16) -> bool {
    matches!(
        id,
        1..=9 | 14..=21 | 26..=31 | 33..=34 | 39..=46 | 51..=53 | 55..=56 | 61..=64 | 66..=67 | 72..=75 | 77..=78 | 83..=95 | 97..=102 | 120..=166 | 168..=175 | 192..=203 | 206..=233 | 235..=244
            | 246 | 259 | 267..=271 | 274..=276 | 440..=494 | 502..=523 | 526..=539 | 541..=552 | 554..=556 | 558..=562
    )
}

fn skills() -> &'static [(u16, &'static str)] {
    static LIST: OnceLock<Vec<(u16, &'static str)>> = OnceLock::new();
    LIST.get_or_init(|| SKILLS.iter().copied().filter(|s| has_skill(s.0)).collect())
}

/// The experience the protagonist's and the party's levels start at.
fn party_exp(level: i64) -> i64 {
    if level < 2 { 0 } else { level * level * level * 14 / 10 + 10 }
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

/// Where each part's data starts, by number and size.
struct Parts(Vec<(u32, usize, usize)>);

impl Parts {
    fn of(d: &[u8]) -> Option<Parts> {
        let mut list = Vec::new();
        let mut at = FIRST;
        while d.len() == LEN {
            let (id, n) = (u32_at(d, at)?, u32_at(d, at + 4)? as usize);
            let next = n.checked_add(8).and_then(|s| at.checked_add(s)).filter(|&e| n > 0 && e <= LEN)?;
            list.push((id, at + 8, n));
            if id == SUM {
                let parts = Parts(list);
                let whole = [(2, 72), (3, 344), (6, 1536), (15, 576), (16, 12_288), (18, 4)];
                return whole.iter().all(|&(id, n)| parts.get(id, n).is_some()).then_some(parts);
            }
            at = next;
        }
        None
    }

    fn get(&self, id: u32, size: usize) -> Option<usize> {
        self.0.iter().find(|p| p.0 == id && p.2 == size).map(|p| p.1)
    }

    /// Where the sum is.
    fn sum(&self) -> usize {
        self.0[self.0.len() - 1].1
    }
}

fn sum(d: &[u8], at: usize) -> u8 {
    d[FIRST..at - 8].iter().fold(0, |a, b| a.wrapping_add(*b))
}

pub fn looks(d: &[u8]) -> bool {
    Parts::of(d).is_some_and(|p| sum(d, p.sum()) == d[p.sum()])
}

fn settle(d: &mut Vec<u8>, touched: &[usize]) {
    let Some(p) = Parts::of(d) else { return };
    if let (Some(slots), Some(compendium)) = (p.get(15, 576), p.get(16, 12_288)) {
        settle_at(d, touched, slots, compendium, forms());
    }
    d[p.sum()] = sum(d, p.sum());
}

/// HP and SP, where both read like the game's.
fn health(b: &mut Builder, path: &[&str], at: usize) {
    if [8, 10].iter().all(|&o| (1..=999).contains(&u16_at(b.d, at + o))) {
        b.ranged(&[path, &["HP"]].concat(), at + 8, Kind::U16, 1, 999);
        b.ranged(&[path, &["SP"]].concat(), at + 10, Kind::U16, 1, 999);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = || "not a Persona 4 save".to_string();
    let parts = Parts::of(d).filter(|_| looks(d)).ok_or_else(bad)?;
    let part = |id, size| parts.get(id, size).ok_or_else(bad);
    let (me, links, items, slots, compendium) = (part(2, 72)?, part(3, 344)? + 8, part(6, 1536)?, part(15, 576)?, part(16, 12_288)?);
    let mut b = Builder::new(d);
    b.ranged(&["Protagonist", "Yen"], part(18, 4)?, Kind::U32, 0, 9_999_999);
    b.ranged(&["Protagonist", "Level"], me + 6, Kind::U8, 1, 99);
    b.ranged(&["Protagonist", "Experience"], me + 60, Kind::U32, 0, MAX_EXP);
    health(&mut b, &["Protagonist"], me);
    for (i, s) in ["Knowledge", "Courage", "Diligence", "Understanding", "Expression"].iter().enumerate() {
        b.ranged(&["Social stats", s], me + 48 + 2 * i, Kind::U16, 0, 999);
    }
    for (n, who) in (1..).zip(PARTY) {
        let (Some(body), Some(at)) = (parts.get(0x100 * n + 1, 72), parts.get(0x100 * n + 5, 48)) else { continue };
        let Some(name) = persona_name(u16_at(d, at + 2)).filter(|_| d[at] == 1) else { continue };
        b.info(&["Party", who, "Persona"], name);
        health(&mut b, &["Party", who], body);
        persona::record(&mut b, &["Party", who], at, None, &Kinds { personas: &[], traits: &[], skills: skills(), more_skills: &[] });
    }
    for i in 0..STOCK {
        let at = slots + i * PERSONA_SIZE;
        let id = u16_at(d, at + 2);
        let mut list: Vec<(u16, &str)> = forms().iter().map(|f| (f.id, f.name)).collect();
        if persona::by_id(forms(), id).is_none() {
            list.extend(persona_name(id).map(|n| (id, n)));
        }
        persona::record(&mut b, &["Personas", &format!("Persona {:02}", i + 1)], at, None, &Kinds { personas: &list, traits: &[], skills: skills(), more_skills: &[] });
    }
    for f in forms() {
        let at = compendium + PERSONA_SIZE * usize::from(f.id);
        let path = ["Compendium", f.name];
        if d[at..at + PERSONA_SIZE].iter().all(|&x| x == 0) {
            b.field(&path, at, Kind::B8);
        } else {
            b.info(&path, d[at] & 1 == 1);
        }
    }
    let mut met = HashSet::new();
    for at in (0..LINK_SLOTS).map(|slot| links + 16 * slot) {
        let rank = d[at + 2];
        let Some(&(who, name, editable)) = LINK_NAMES.iter().find(|l| l.0 == d[at]) else { continue };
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
        let at = items + usize::from(*id);
        if usize::from(*id) >= 1536 || !(has_item(*id) || d[at] != 0) {
            continue;
        }
        let label = if seen.insert((*cat, *name)) { name.to_string() } else { format!("{name} (#{id})") };
        b.ranged(&["Items", cat, &label], at, Kind::U8, 0, 99);
    }
    let mut doc = b.finish(KIND, Checksum::Touched(settle)).with_note(tx("Close the emulator first."));
    let mut levels: Vec<(String, persona::Curve)> = vec![("/Protagonist".into(), party_exp)];
    levels.extend(PARTY.iter().map(|n| (format!("/Party/{n}"), party_exp as persona::Curve)));
    persona::link(
        &mut doc,
        persona::Links {
            forms: forms(),
            exp_key: "Experience",
            slots: (1..=STOCK).map(|n| format!("/Personas/Persona {n:02}")).collect(),
            curve: persona_exp,
            levels,
            skills: persona::names(skills()),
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
        let mut d = vec![0u8; FIRST];
        let mut part = |id: u32, n: usize| {
            d.extend_from_slice(&id.to_le_bytes());
            d.extend_from_slice(&(n as u32).to_le_bytes());
            d.resize(d.len() + n, 0);
            d.len() - n
        };
        let at = [part(2, 72), part(3, 344), part(6, 1536), part(15, 576), part(16, 12_288), part(18, 4), part(0x101, 72), part(0x105, 48)];
        let rest = LEN - 4 - 9 - 8 - part(18, 4) - 4;
        part(39, rest);
        part(SUM, 1);
        d.resize(LEN, 0xFF);
        (d[at[0] + 6], d[at[0] + 8], d[at[0] + 10]) = (12, 90, 60);
        d[at[1] + 8..at[1] + 11].copy_from_slice(&[7, 0, 3]);
        d[at[3]..at[3] + 5].copy_from_slice(&[1, 0, 1, 0, 9]);
        (d[at[6] + 8], d[at[6] + 10]) = (92, 63);
        d[at[7]..at[7] + 5].copy_from_slice(&[1, 0, 192, 0, 3]);
        let end = Parts::of(&d).unwrap().sum();
        d[end] = sum(&d, end);
        d
    }

    #[test]
    fn reads_edits_and_sums() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!((&t.view["Party"]["Yosuke"]["Persona"], &t.view["Party"]["Yosuke"]["HP"]), (&"Jiraiya".into(), &92.into()));
        assert!(t.view["Compendium"].get("Kaguya").is_none() && t.view["Items"].get("Bugs").is_none());
        t.set("/Protagonist/Level", 58.into()).unwrap();
        t.set("/Social links/Yosuke (Magician)", 10.into()).unwrap();
        t.set("/Items/Consumables/Peach Seed", 40.into()).unwrap();
        t.set("/Personas/Persona 02/Persona", "Yoshitsune".into()).unwrap();
        t.set("/Compendium/Ishtar", true.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert!(looks(&out));
        let p = Parts::of(&out).unwrap();
        assert_eq!(u32_at(&out, p.get(2, 72).unwrap() + 60), Some(273_166));
        assert_eq!(out[p.get(6, 1536).unwrap() + 769], 40);
        assert_eq!(out[p.get(15, 576).unwrap() + 48], 1);
        assert_eq!(u16_at(&out, p.get(16, 12_288).unwrap() + 5 * 48 + 2), 5);
        assert_eq!(parse(&out).unwrap().view, t.view);
        let mut wrong = d;
        wrong[LEN / 2] ^= 1;
        assert!(!looks(&wrong));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 20);
    }
}
