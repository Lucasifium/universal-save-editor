//! Sword of the Stars: The Pit saves (`*.sav`): two offsets, the state as a stream of values
//! with a u16 tag in front, then the names of the tags (a u16 count, each name with a u8 length)
//! and the names of the things. The number of a tag is its place in the names, from one. The
//! character is saved twice, once as it came to the floor and once as it is now.

use super::bytes::{le16_or_0, size_at};
use super::fields::{read, Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "Sword of the Stars: The Pit save";

const ATTRIBUTES: [&str; 4] = ["Might", "Finesse", "Brains", "PsiPower"];

/// The tags by name, and where the state ends.
fn tags(d: &[u8]) -> Option<(HashMap<&str, u16>, usize)> {
    let end = size_at(d, 0)?;
    let mut at = end.checked_add(4)?;
    if at + 2 > d.len() || size_at(d, 4)? < at {
        return None;
    }
    let n = le16_or_0(d, at);
    at += 2;
    let mut all = HashMap::new();
    for i in 1..=n {
        let len = usize::from(*d.get(at)?);
        let name = std::str::from_utf8(d.get(at + 1..at + 1 + len)?).ok()?;
        if i == 1 && name != "SaveGameHeader" {
            return None;
        }
        all.insert(name, i);
        at += 1 + len;
    }
    Some((all, end))
}

/// Where the parts of one copy of the character are.
struct Copy {
    attributes: usize,
    psi: usize,
    health: usize,
    food: usize,
    skills: Vec<(String, usize)>,
}

fn copies(d: &[u8], end: usize, tags: &HashMap<&str, u16>) -> Option<Vec<Copy>> {
    let tag = |n: &str| tags.get(n).copied();
    let is = |at: usize, t: u16| le16_or_0(d, at) == t;
    let own = [tag(ATTRIBUTES[0])?, tag(ATTRIBUTES[1])?, tag(ATTRIBUTES[2])?, tag(ATTRIBUTES[3])?];
    let growth = [tag("HealthPerLevel")?, tag("ExperienceTotal")?, tag("ExperienceLevel")?, tag("UpgradeStatsPoints")?, tag("UpgradeSkillsPoints")?];
    let (psi, points, base, food) = (tag("PsiPointsAdj")?, tag("PsiPoints2")?, tag("HealthBase")?, tag("FoodRating2")?);
    let (count, skill, level) = (tag("SkillCount")?, tag("SkillName")?, tag("SkillLevel")?);
    let run = |at: usize, all: &[u16]| all.iter().enumerate().all(|(i, t)| is(at + i * 6, *t));
    let mut found = vec![];
    for at in 8..end.saturating_sub(24) {
        if !run(at, &own) {
            continue;
        }
        // Monsters have attributes as well, but no experience nor skills.
        let near = at + 24..(at + 700).min(end);
        let Some(grow) = near.clone().find(|i| run(*i, &growth) && is(i - 12, base)) else { continue };
        let Some(psi) = near.clone().find(|i| is(*i, psi) && is(*i + 6, points)) else { continue };
        let Some(food) = (grow + 30..near.end).find(|i| is(*i, food)) else { continue };
        let Some(first) = near.clone().find(|i| is(*i, count) && is(*i + 6, skill) && d.get(i + 9..i + 15) == Some(&b"skill_"[..])) else { continue };
        let mut skills = vec![];
        let mut s = first + 6;
        for _ in 0..size_at(d, first + 2).filter(|n| *n <= 64)? {
            let len = usize::from(*d.get(s + 2)?);
            let name = std::str::from_utf8(d.get(s + 3..s + 3 + len)?).ok()?.strip_prefix("skill_")?;
            s += 3 + len;
            if !is(s, level) {
                return None;
            }
            skills.push((name.to_string(), s + 2));
            // The level, then three bytes with their tags.
            s += 6 + 9;
        }
        found.push(Copy { attributes: at + 2, psi: psi + 2, health: grow - 10, food: food + 2, skills });
    }
    Some(found)
}

/// `assault_weapon` as a label.
fn label(id: &str) -> String {
    let text = id.replace('_', " ");
    let mut c = text.chars();
    c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() < 64 || d.len() > 64 << 20 || d[8..12] != [1, 0, 6, 0] {
        return None;
    }
    let (tags, end) = tags(d)?;
    let mut copies = copies(d, end, &tags)?;
    // Companions and robots have a skill or two; the player's character has all of them.
    let most = copies.iter().map(|c| c.skills.len()).max()?;
    copies.retain(|c| c.skills.len() == most);
    let now = copies.last()?;
    let others = &copies[..copies.len() - 1];
    let mut b = Builder::new(d);
    let mut put = |path: &[&str], kind: Kind, hi: Option<i64>, place: &dyn Fn(&Copy) -> usize| {
        b.limited(path, place(now), kind, 0, hi)?;
        for c in others.iter().filter(|_| hi.is_some()) {
            b.mirror(path, place(c));
        }
        Some(())
    };
    for (i, name) in ["Might", "Finesse", "Brains", "Power"].iter().enumerate() {
        put(&["Attributes", name], Kind::I32, None, &|c| c.attributes + i * 6)?;
    }
    // The highest in public saves.
    put(&["Character", "Attribute points"], Kind::I32, Some(3), &|c| c.health + 12 + 18)?;
    put(&["Character", "Skill points"], Kind::I32, None, &|c| c.health + 12 + 24)?;
    put(&["Character", "Base health"], Kind::F32, None, &|c| c.health)?;
    put(&["Character", "Psi points"], Kind::F32, None, &|c| c.psi + 6)?;
    put(&["Character", "Food"], Kind::F32, Some(1000), &|c| c.food)?;
    for (i, (id, _)) in now.skills.iter().enumerate() {
        put(&["Skills", &label(id)], Kind::I32, Some(100), &|c| c.skills[i].1)?;
    }
    for (name, more) in [("Level", 12), ("Experience", 6)] {
        b.info(&["Character", name], read(d, now.health + 12 + more, Kind::I32, false)?);
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NAMES: [&str; 17] = [
        "SaveGameHeader", "Might", "Finesse", "Brains", "PsiPower", "PsiPointsAdj", "PsiPoints2", "HealthBase", "Gap", "HealthPerLevel", "ExperienceTotal", "ExperienceLevel",
        "UpgradeStatsPoints", "UpgradeSkillsPoints", "FoodRating2", "SkillCount", "SkillName",
    ];

    fn save() -> Vec<u8> {
        let mut names = NAMES.to_vec();
        names.extend(["SkillLevel", "A"]);
        let mut body = vec![1, 0, 6, 0, 0, 0];
        for xp in [900, 1000] {
            let tag = |n: &str| names.iter().position(|x| *x == n).unwrap() as u16 + 1;
            let mut put = |n: &str, v: [u8; 4]| {
                body.extend(tag(n).to_le_bytes());
                body.extend(v);
            };
            for (i, a) in ATTRIBUTES.iter().enumerate() {
                put(a, (60 + i as i32).to_le_bytes());
            }
            put("PsiPointsAdj", 38i32.to_le_bytes());
            put("PsiPoints2", 203f32.to_le_bytes());
            put("HealthBase", 805f32.to_le_bytes());
            put("Gap", [0; 4]);
            put("HealthPerLevel", 30f32.to_le_bytes());
            put("ExperienceTotal", i32::to_le_bytes(xp));
            put("ExperienceLevel", 20i32.to_le_bytes());
            put("UpgradeStatsPoints", [0; 4]);
            put("UpgradeSkillsPoints", [0; 4]);
            put("FoodRating2", 750f32.to_le_bytes());
            put("SkillCount", 2i32.to_le_bytes());
            for (s, level) in [("skill_lockpick", 57i32), ("skill_assault_weapon", 5)] {
                body.extend(tag("SkillName").to_le_bytes());
                body.push(s.len() as u8);
                body.extend(s.as_bytes());
                body.extend(tag("SkillLevel").to_le_bytes());
                body.extend(level.to_le_bytes());
                body.extend([0xFF, 0, 0, 0, 1, 0, 1, 1, 1]);
            }
        }
        body.extend([0; 40]);
        let end = 8 + body.len();
        let mut table = (names.len() as u16).to_le_bytes().to_vec();
        for n in &names {
            table.push(n.len() as u8);
            table.extend(n.as_bytes());
        }
        let mut d = (end as u32).to_le_bytes().to_vec();
        d.extend(((end + 4 + table.len()) as u32).to_le_bytes());
        d.extend(body);
        d.extend([b'a'; 4]);
        d.extend(table);
        d.extend([0; 8]);
        d
    }

    #[test]
    fn changes_both_copies() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Attributes"]["Power"], &doc.view["Character"]["Experience"], &doc.view["Skills"]["Assault weapon"]), (&json!(63), &json!(1000), &json!(5)));
        assert!(!doc.editable.contains_key("/Attributes/Might"));
        doc.set("/Skills/Assault weapon", json!(90)).unwrap();
        assert!(doc.set("/Skills/Lockpick", json!(101)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
    }

    #[test]
    fn leaves_other_files_alone() {
        let mut d = save();
        d[10] = 0;
        assert!(parse(&d).is_none());
        assert!(parse(&save()[..300]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
