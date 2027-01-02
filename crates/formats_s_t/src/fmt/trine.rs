//! Trine (2009) saves (`save_slot_<number>.dhs`): the same kind of script as in Shadowgrounds:
//! Survivor. A list with a value for each character has six places, the characters are 1 to 3.
//! A list of levels has sixteen, from 0 on.

use super::fields::OPEN;
use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Trine save";

const EACH: [(&str, &str); 5] = [
    ("Health", "player_hp"),
    ("Max health", "player_max_hp"),
    ("Energy", "player_energy"),
    ("Max energy", "player_max_energy"),
    ("Skill points", "player_unassigned_skill_points"),
];

fn number(d: &[u8], name: &str) -> Option<Range<usize>> {
    between(d, 0, &format!("permanentGlobal int,{name}; setValue "), b';')
}

/// Where every value of a list stands.
fn list(d: &[u8], name: &str) -> Vec<Range<usize>> {
    let Some(all) = between(d, 0, &format!("setArrayVariableValues {name},"), b'\n') else { return vec![] };
    let mut at = all.start;
    d[all]
        .split(|c| *c == b',')
        .map(|v| {
            let value = at..at + v.len();
            at = value.end + 1;
            value
        })
        .collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"#!dhs") && number(d, "experience_shard_amount").is_some() && list(d, "player_max_energy").len() == 6
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Trine save").into());
    }
    let mut t = TextValues::new(d);
    if let Some(when) = between(d, 0, "savegameTime \"", b'"') {
        t.show(&["Party", "Saved"], String::from_utf8_lossy(&d[when]).into_owned());
    }
    t.whole(&["Party", "Experience"], number(d, "experience_shard_amount"), 0, OPEN);
    t.tick(&["Party", "Very hard difficulty unlocked"], number(d, "very_hard_difficulty_unlocked"));
    for (name, id) in EACH {
        for (n, at) in list(d, id).into_iter().enumerate().skip(1).take(3) {
            t.whole(&["Characters", &n.to_string(), name], Some(at), i32::MIN.into(), OPEN);
        }
    }
    for (n, at) in list(d, "mission_unlocked").into_iter().enumerate().take(15) {
        t.tick(&["Levels", &format!("{:02}", n + 1), "Unlocked"], Some(at));
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &str = "#!dhs -nopp\nsavegameTime \"2010/10/16 - 21:43\"\n\
        permanentGlobal int,experience_shard_amount; setValue 25; setVariable experience_shard_amount\n\
        permanentGlobal int[16],mission_unlocked; setArrayVariableValues mission_unlocked,1,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0\n\
        permanentGlobal int[6],player_hp; setArrayVariableValues player_hp,0,140,107,-7,0,0\n\
        permanentGlobal int[6],player_max_energy; setArrayVariableValues player_max_energy,0,260,200,210,0,0\n\
        permanentGlobal int[6],player_max_energy_original; setArrayVariableValues player_max_energy_original,0,200,200,200,0,0\n";

    #[test]
    fn values_change_in_their_own_place() {
        let mut doc = parse(SAVE.as_bytes()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAVE.as_bytes());
        assert_eq!(doc.view["Characters"]["3"]["Health"], -7);
        doc.set("/Characters/3/Health", 200.into()).unwrap();
        doc.set("/Party/Experience", 49.into()).unwrap();
        doc.set("/Levels/03/Unlocked", true.into()).unwrap();
        let want = SAVE.replace("-7", "200").replace("setValue 25", "setValue 49").replace("unlocked,1,1,0", "unlocked,1,1,1");
        assert_eq!(String::from_utf8(doc.to_bytes().unwrap()).unwrap(), want);
        crate::edit_fuzz::edits_hold("SAVE", SAVE.as_bytes(), 30);
    }
}
