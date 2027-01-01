//! Call of Cthulhu (2018) level saves (`SaveSlot_<NN>.sav`): an Unreal header with the class
//! `CyaSaveGame`, then the running level as the engine writes it, five or six times over (one for
//! each point the game can go back to). Every object has its class by name, and the player's
//! `SkillManager_Player` lists the seven skills with their values in percent.

use super::bytes::{i32_at, size_at};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use memchr::memmem;

pub const KIND: &str = "Call of Cthulhu save (2018)";

const CLASS: &[u8] = b"\x0C\0\0\0CyaSaveGame\0";
const PLAYER: &[u8] = b".SkillManager_Player_C\0";
/// How the game's files name a skill, and what the game calls it.
const SKILLS: [(&str, &str); 7] = [
    ("Force", "Strength"),
    ("Eloquence", tx("Eloquence")),
    ("Investigation", tx("Investigation")),
    ("Medicine", "Medicine"),
    ("SpotHidden", tx("Spot Hidden")),
    ("Occultism", tx("Occultism")),
    ("Psychology", tx("Psychology")),
];
/// Between a skill's class and its value: four zeros, a place in the level, "None" for its name,
/// four zeros and another place.
const GAP: usize = 25;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && memmem::find(&d[..d.len().min(4096)], CLASS).is_some()
}

/// Where the seven values are, given the end of the manager's class.
fn skills(d: &[u8], from: usize) -> Option<[usize; 7]> {
    let mut at = from;
    let mut out = [0; 7];
    for ((name, _), place) in SKILLS.iter().zip(&mut out) {
        let class = format!(".Skill_{name}_C\0");
        // The entries are about 130 bytes each.
        let part = d.get(at..d.len().min(at + 400))?;
        at += memmem::find(part, class.as_bytes())? + class.len();
        if d.get(at + 8..at + 17)? != b"\x05\0\0\0None\0" {
            return None;
        }
        *place = at + GAP;
        if !(0..=100).contains(&i32_at(d, *place)?) {
            return None;
        }
        at += GAP + 4;
    }
    Some(out)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Call of Cthulhu save").into());
    }
    let all: Vec<[usize; 7]> = memmem::find_iter(d, PLAYER).filter_map(|at| skills(d, at + PLAYER.len())).collect();
    let first = *all.first().ok_or(problem!(Missing, "the save has no skills"))?;
    let values = |at: &[usize; 7]| at.map(|at| i32_at(d, at));
    let now = values(&first);
    let mut b = Builder::new(d);
    for (n, (_, name)) in SKILLS.iter().enumerate() {
        b.ranged(&["Skills", name], first[n], Kind::I32, 0, 100);
        // The other copies of the same moment. Those of an earlier one, or of another
        // character's part of the story, hold other values and stay.
        for copy in all[1..].iter().filter(|copy| values(copy) == now) {
            b.mirror(&["Skills", name], copy[n]);
        }
    }
    if let Some(chapter) = memmem::find(&d[..d.len().min(4096)], b"Chapter ").and_then(|at| d.get(at..at + size_at(d, at.checked_sub(4)?)?.clamp(1, 200) - 1)) {
        b.info(&["Chapter"], String::from_utf8_lossy(chapter).into_owned());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn manager(who: &str, values: [i32; 7]) -> Vec<u8> {
        let mut d = format!("/Game/{who}.SkillManager_{who}_C\0").into_bytes();
        d.extend([0; 20]);
        for ((name, _), v) in SKILLS.iter().zip(values) {
            d.extend(format!("/Game/Skills/Skill_{name}.Skill_{name}_C\0").bytes());
            d.extend([0, 0, 0, 0, 9, 9, 0, 0]);
            d.extend(b"\x05\0\0\0None\0\0\0\0\0\x0A\x09\0\0");
            d.extend(v.to_le_bytes());
            d.extend([0; 28]);
        }
        d
    }

    #[test]
    fn skills_change_in_every_copy_of_the_moment() {
        let (now, start) = ([55, 40, 100, 42, 80, 50, 99], [40, 20, 40, 10, 30, 0, 20]);
        let head = [b"GVAS\x02\0\0\0", CLASS, b"\x1D\0\0\0Chapter 14 - Alabaster Point\0"].concat();
        let d = [head, manager("Player", now), manager("Artist", [100; 7]), manager("Player", start), manager("Player", now)].concat();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Skills"], json!({"Strength": 55, "Eloquence": 40, "Investigation": 100, "Medicine": 42, "Spot Hidden": 80, "Occultism": 50, "Psychology": 99}));
        assert_eq!(doc.view["Chapter"], "Chapter 14 - Alabaster Point");
        assert!(doc.set("/Skills/Medicine", Value::from(101)).is_err());
        doc.set("/Skills/Psychology", Value::from(77)).unwrap();
        let out = doc.to_bytes().unwrap();
        let changed: Vec<usize> = (0..d.len()).filter(|i| d[*i] != out[*i]).collect();
        assert_eq!((changed.len(), changed.iter().all(|i| out[*i] == 77)), (2, true));
        crate::edit_fuzz::edits_hold("SaveSlot_00.sav", &d, 20);
    }
}
