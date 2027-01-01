//! Syndicate (2012) profile (`_profile`): plain text, a `*KEY value` on every line, with blocks in
//! braces. Settings, the difficulty, the best result of every mission and some running totals.

use super::text_spots::{number, put_text, Screen, What};
use crate::tree::{esc, unique_key, TreeDoc};
use serde_json::{Map, Value};
use std::ops::Range;

pub const KIND: &str = "Syndicate profile";
const START: &[u8] = b"*SND_PROFILE ";
const STATS: &[u8] = b"*SP_STATS_ROOT";
const MISSION: &str = "STATS_CONTAINER";
const MOST_SCORE: i64 = i32::MAX as i64;
const MOST_TOTAL: i64 = i32::MAX as i64;
const BEST_RANK: i64 = 3;
const DIFFICULTY: [(&str, &str); 3] = [("1", "Easy"), ("2", "Normal"), ("3", "Hard")];
const DIFFICULTIES: [(&str, &str); 2] = [("GAME_DIFFICULTY_SP", "Campaign"), ("GAME_DIFFICULTY_CS", "Co-op")];
const TOTALS: [(&str, &str); 4] = [
    ("RAMPAGE_KILLS", "Rampage kills"),
    ("EXECUTION", "Executions"),
    ("GRENADES_BREACHED", "Grenades breached"),
    ("PENETRATION_KILLS", "Penetration kills"),
];
const MISSIONS: [(&str, &str); 23] = [
    ("s00_tutorial1", "Tutorial 1"),
    ("s00_tutorial2", "Tutorial 2"),
    ("s00_tutorial3", "Tutorial 3"),
    ("s01_wakeupcall", "Wakeup Call"),
    ("s03_execsearch", "Executive Search 1"),
    ("s04_execsearch_a", "Executive Search 2"),
    ("s04_execsearch_b", "Executive Search 3"),
    ("s04_execsearch_c", "Executive Search 4"),
    ("s05_lilydrawl", "Lily Drawl"),
    ("s06_surveylily01", "Survey Lily 1"),
    ("s06_surveylily02", "Survey Lily 2"),
    ("s07_laballena_intro", "La Ballena 1"),
    ("s07_laballena", "La Ballena 2"),
    ("s08_laballena", "La Ballena 3"),
    ("s09_downzone01", "Downzone 1"),
    ("s09_downzone02", "Downzone 2"),
    ("s11_downzone01", "Downzone 3"),
    ("s11_downzone02", "Downzone 4"),
    ("s13_humanresources", "Human Resources"),
    ("s15_risingforce01", "Rising Force 1"),
    ("s15_risingforce02", "Rising Force 2"),
    ("s16_risingforce", "Rising Force 3"),
    ("s16_datacore", "Datacore"),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(START) && memchr::memmem::find(d, STATS).is_some()
}

/// Every key with the place of its value, in order.
fn lines(d: &[u8]) -> impl Iterator<Item = (&str, Range<usize>)> {
    let mut at = 0;
    d.split_inclusive(|c| *c == b'\n').filter_map(move |line| {
        let from = at;
        at += line.len();
        let star = line.iter().position(|c| !c.is_ascii_whitespace()).filter(|i| line[*i] == b'*')?;
        let end = line.len() - line.iter().rev().take_while(|c| c.is_ascii_whitespace()).count();
        let key = star + 1..(star + 1..end).find(|i| line[*i] == b' ').unwrap_or(end);
        let value = (key.end + 1).min(end)..end;
        Some((std::str::from_utf8(&line[key]).ok()?, from + value.start..from + value.end))
    })
}

fn add(s: &mut Screen, to: &mut Map<String, Value>, ptr: &str, label: &str, d: &[u8], at: Range<usize>, most: i64) {
    if let Some(n) = number(&d[at.clone()]).filter(|n| *n >= 0) {
        to.insert(label.into(), n.into());
        s.spot(format!("{ptr}/{}", esc(label)), vec![at], What::Number(0, most));
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut s = Screen::default();
    let (mut difficulty, mut missions, mut totals) = (Map::new(), Map::new(), Map::new());
    // The mission the lines belong to, once its name was read.
    let mut mission: Option<String> = None;
    for (key, at) in lines(d) {
        let text = &d[at.clone()];
        if let Some((_, label)) = DIFFICULTIES.iter().find(|x| x.0 == key) {
            if let Some((_, now)) = DIFFICULTY.iter().find(|x| x.0.as_bytes() == text) {
                difficulty.insert((*label).into(), (*now).into());
                let all = DIFFICULTY.iter().map(|(n, name)| ((*n).to_owned(), *name)).collect();
                s.spot(format!("/Difficulty/{}", esc(label)), vec![at], What::Choice(all));
            }
        } else if key == MISSION {
            mission = None;
        } else if key == "MAP_NAME" {
            let Ok(name) = std::str::from_utf8(text) else { continue };
            let known = MISSIONS.iter().find(|m| m.0.eq_ignore_ascii_case(name)).map_or(name, |m| m.1);
            let row = unique_key(&missions, known);
            missions.insert(row.clone(), Value::Object(Map::new()));
            mission = Some(row);
        } else if let (Some(row), "SYNDAQ_HIGH_SCORE" | "SYNDAQ_HIGHEST_RANK") = (&mission, key) {
            let (label, most) = if key == "SYNDAQ_HIGH_SCORE" { ("High score", MOST_SCORE) } else { ("Best rank", BEST_RANK) };
            if let Some(Value::Object(to)) = missions.get_mut(row) {
                add(&mut s, to, &format!("/Missions/{}", esc(row)), label, d, at, most);
            }
        } else if let Some((_, label)) = TOTALS.iter().find(|x| x.0 == key) {
            add(&mut s, &mut totals, "/Totals", label, d, at, MOST_TOTAL);
        }
    }
    if missions.is_empty() {
        return Err(problem!(Missing, "no mission was played yet").into());
    }
    for (name, group) in [("Difficulty", difficulty), ("Missions", missions), ("Totals", totals)] {
        if !group.is_empty() {
            s.root.insert(name.into(), group.into());
        }
    }
    Ok(s.finish(KIND, d, d.to_vec(), put_text, |d| d).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SAVE: &str = "*SND_PROFILE 2\r\n*GAME_DIFFICULTY_SP 3\r\n*SP_STATS_ROOT \r\n{\r\n\t*INFO_STATS \"1,2\"\r\n\t*STATS_CONTAINER \r\n\t{\r\n\t\t*MAP_NAME S01_WAKEUPCALL\r\n\t\t*SYNDAQ_HIGH_SCORE 217422\r\n\t\t*SYNDAQ_HIGHEST_RANK 2\r\n\t}\r\n\t*STATS_CONTAINER \r\n\t{\r\n\t\t*MAP_NAME S99_New\r\n\t\t*SYNDAQ_HIGH_SCORE 5\r\n\t}\r\n}\r\n*SHARED_STATS_ROOT \r\n{\r\n\t*RAMPAGE_KILLS 201\r\n}\r\n*GAME_DIFFICULTY_CS 2\r\n";

    #[test]
    fn changes_scores_and_difficulty() {
        let d = SAVE.as_bytes();
        assert!(looks(d));
        let mut doc = parse(d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        crate::edit_fuzz::edits_hold("sample", d, 30);
        assert_eq!(
            doc.view,
            json!({
                "Difficulty": {"Campaign": "Hard", "Co-op": "Normal"},
                "Missions": {"Wakeup Call": {"High score": 217_422, "Best rank": 2}, "S99_New": {"High score": 5}},
                "Totals": {"Rampage kills": 201},
            })
        );
        doc.set("/Difficulty/Campaign", json!("Easy")).unwrap();
        doc.set("/Missions/Wakeup Call/High score", json!(9)).unwrap();
        doc.set("/Missions/S99_New/High score", json!(300_000)).unwrap();
        assert!(doc.set("/Missions/Wakeup Call/Best rank", json!(4)).is_err());
        let want = SAVE.replace("SP 3", "SP 1").replace("217422", "9").replace("SCORE 5", "SCORE 300000");
        assert_eq!(String::from_utf8(doc.to_bytes().unwrap()).unwrap(), want);
    }

    #[test]
    fn leaves_other_files_alone() {
        assert!(!looks(b"*SND_PROFILE 2\r\n"));
        assert!(parse(b"*SND_PROFILE 2\r\n*SP_STATS_ROOT \r\n{\r\n}\r\n").is_err());
        for n in 0..SAVE.len() {
            let _ = parse(&SAVE.as_bytes()[..n]);
        }
    }
}
