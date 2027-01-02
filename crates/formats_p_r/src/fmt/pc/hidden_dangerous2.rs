//! Hidden & Dangerous 2 and Sabre Squadron saves (`CAM_*.sav`, `CAR_*.sav`, `LOW_*.sav`): the
//! skills of the soldiers. The file is a tree of parts, each a tag of two bytes and its whole
//! length in four.

use super::super::bytes::{f32_at, le16, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Hidden & Dangerous 2 save";
const ROOT: u16 = 0x3E8;
const TEAM: u16 = 0x3EA;
const SOLDIER: u16 = 0x2328;
const FIRST_NAME: u16 = 0x2396;
const LAST_NAME: u16 = 0x23A0;
/// A number, a second one, then eight values. All but the fifth are skills, about 0 to 100, which
/// grow over the campaign.
const STATE: u16 = 0x26AD;
const STATE_LEN: usize = 40;
const SKILLS: [(&str, usize); 7] =
    [("Skill 1", 8), ("Skill 2", 12), ("Skill 3", 16), ("Skill 4", 20), ("Skill 5", 28), ("Skill 6", 32), ("Skill 7", 36)];

/// The parts from `at` to `end`: tag, where its content starts and where it ends.
fn parts(d: &[u8], mut at: usize, end: usize) -> Option<Vec<(u16, usize, usize)>> {
    let mut out = Vec::new();
    while at < end {
        let size = (at + 6 <= end).then(|| le32(d, at + 2) as usize)?;
        let next = at.checked_add(size).filter(|n| size >= 6 && *n <= end)?;
        out.push((le16(d, at), at + 6, next));
        at = next;
    }
    Some(out)
}

fn text(d: &[u8], own: &[(u16, usize, usize)], tag: u16) -> String {
    let part = own.iter().find(|p| p.0 == tag).map_or(&[][..], |p| &d[p.1..p.2]);
    part.iter().take_while(|b| **b != 0).map(|b| char::from(*b)).collect()
}

struct Soldier {
    name: String,
    skills: usize,
}

fn soldiers(d: &[u8]) -> Option<Vec<Soldier>> {
    (d.len() > 12 && le16(d, 0) == ROOT && le32(d, 2) as usize == d.len()).then_some(())?;
    let all = parts(d, 6, d.len())?;
    let team = all.iter().find(|p| p.0 == TEAM)?;
    let mut out = Vec::new();
    for (_, from, to) in parts(d, team.1, team.2)?.into_iter().filter(|p| p.0 == SOLDIER) {
        let own = parts(d, from, to)?;
        let skills = own.iter().find(|p| p.0 == STATE && p.2 - p.1 == STATE_LEN)?.1;
        SKILLS.iter().all(|(_, o)| f32_at(d, skills + o).is_some_and(|v| (0.0..=200.0).contains(&v))).then_some(())?;
        let name = format!("{} {}", text(d, &own, FIRST_NAME).trim(), text(d, &own, LAST_NAME).trim());
        out.push(Soldier { name: name.trim().to_string(), skills });
    }
    (!out.is_empty()).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    soldiers(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    for (i, s) in soldiers(d).ok_or(ODD)?.into_iter().enumerate() {
        let row = (i + 1).to_string();
        b.info(&["Soldiers", &row, tx("Name")], s.name);
        for (label, o) in SKILLS {
            // The game lets a skill grow a little past 100.
            let now = f32_at(d, s.skills + o).unwrap_or(0.0).ceil() as i64;
            b.ranged(&["Soldiers", &row, label], s.skills + o, Kind::F32, 0, now.max(100));
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

/// The labels that only stand in the table above.
#[allow(dead_code)]
fn labels() -> [&'static str; 7] {
    [tx("Skill 1"), tx("Skill 2"), tx("Skill 3"), tx("Skill 4"), tx("Skill 5"), tx("Skill 6"), tx("Skill 7")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(tag: u16, content: &[u8]) -> Vec<u8> {
        let mut d = tag.to_le_bytes().to_vec();
        d.extend((content.len() as u32 + 6).to_le_bytes());
        d.extend(content);
        d
    }

    fn sample() -> Vec<u8> {
        let mut team = Vec::new();
        for (first, last, skill) in [("John", "Miller", 100.0f32), ("Peter", "Hughes", 42.5)] {
            let mut state = 7u32.to_le_bytes().to_vec();
            state.extend(2048f32.to_le_bytes());
            for v in [25.0, 60.0, skill, 70.0, 80.0, 48.0, 10.0, 18.0f32] {
                state.extend(v.to_le_bytes());
            }
            let own = [part(FIRST_NAME, format!("{first}\0").as_bytes()), part(LAST_NAME, format!("{last}\0").as_bytes()), part(STATE, &state)];
            team.extend(part(SOLDIER, &own.concat()));
        }
        part(ROOT, &[part(0x3E9, b"map\0"), part(TEAM, &team)].concat())
    }

    #[test]
    fn soldiers_skills() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Soldiers"]["2"]["Name"], &doc.view["Soldiers"]["2"]["Skill 3"]), (&"Peter Hughes".into(), &42.5.into()));
        doc.set("/Soldiers/2/Skill 3", 100.into()).unwrap();
        assert!(doc.set("/Soldiers/2/Skill 3", 101.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view["Soldiers"]["2"]["Skill 3"], 100.0);
        assert!(!looks(&vec![0; d.len()]));
        for n in 0..d.len() {
            assert!(!looks(&d[..n]));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("CAM_01.sav", &sample(), 30);
    }
}
