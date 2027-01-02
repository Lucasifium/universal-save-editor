//! Hot Wheels Bash Arena tournaments (`tournament.cfg`): one `{name} = {value}` a line, where a
//! name such as `Vehicles.Ambulance.locked` says which car or arena the value belongs to.

use super::spans::{finish, read, Kind, Span};
use crate::tree::TreeDoc;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::ops::Range;

pub const KIND: &str = "Hot Wheels Bash Arena tournament";

const MOST: i64 = i32::MAX as i64;
const CAR: [(&str, &str, Kind); 4] = [
    ("locked", "Locked", Kind::Truth),
    ("pointsEarned", "Points earned", Kind::Number(0, MOST)),
    ("numCarsDestroyed", "Cars destroyed", Kind::Number(0, MOST)),
    ("timesPlayed", "Times played", Kind::Number(0, MOST)),
];
const ARENA: [(&str, &str, Kind); 5] = [
    ("locked", "Locked", Kind::Truth),
    ("completed", "Completed", Kind::Truth),
    ("gotGoldCups", "Gold cups", Kind::Truth),
    ("gotSilverCups", "Silver cups", Kind::Truth),
    ("bestScore", "Best score", Kind::Number(0, MOST)),
];

/// The name on this line and where its value is.
fn line(text: &str, at: usize) -> Option<(&str, Range<usize>)> {
    let (name, value) = text.strip_prefix('{')?.split_once("} = {")?;
    let start = at + text.len() - value.len();
    Some((name, start..start + value.strip_suffix('}')?.len()))
}

/// `LavaPit2` as `Lava Pit 2`.
fn spaced(name: &str) -> String {
    let mut out = String::new();
    let mut last = 'A';
    for c in name.chars() {
        if (c.is_ascii_uppercase() && last.is_ascii_lowercase()) || (c.is_ascii_digit() && last.is_ascii_alphabetic()) {
            out.push(' ');
        }
        out.push(c);
        last = c;
    }
    out
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() > 1 << 20 || !d.starts_with(b"{") {
        return None;
    }
    let text = std::str::from_utf8(d).ok()?;
    let mut lines = vec![];
    let mut at = 0;
    for l in text.split_inclusive('\n') {
        let row = l.trim_end_matches(['\r', '\n']);
        if !row.is_empty() {
            lines.push(line(row, at)?);
        }
        at += l.len();
    }
    let places: HashMap<&str, Range<usize>> = lines.iter().cloned().collect();
    // A name given twice would make two values share one place.
    (places.len() == lines.len()).then_some(())?;
    let mut spans = vec![];
    let mut add = |path: String, name: &str, kind: Kind| {
        let at = places.get(name)?.clone();
        let v = read(&d[at.clone()], kind)?;
        spans.push((path, Span { at: vec![at], lengths: vec![], kind }));
        Some(v)
    };
    let mut view = Map::new();
    view.insert("Points".into(), add("/Points".into(), "Tournament.pointsAvail", Kind::Number(0, MOST))?);
    for (list, group, one, values) in [("Cars", "Vehicles.", "Car", &CAR[..]), ("Arenas", "Missions.", "Arena", &ARENA[..])] {
        let mut rows = vec![];
        for (name, _) in &lines {
            let Some(id) = name.strip_prefix(group).and_then(|n| n.strip_suffix(".locked")) else { continue };
            let mut row = Map::from_iter([(one.to_string(), Value::from(spaced(id)))]);
            for (key, label, kind) in values {
                if let Some(v) = add(format!("/{list}/{}/{label}", rows.len()), &format!("{group}{id}.{key}"), *kind) {
                    row.insert(label.to_string(), v);
                }
            }
            rows.push(Value::Object(row));
        }
        view.insert(list.into(), rows.into());
    }
    Some(finish(d, view.into(), spans, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SAVE: &str = "{Missions.JunkYard.bestScore} = {40}\r\n{Missions.JunkYard.completed} = {false}\r\n{Missions.JunkYard.fastestCar} = {}\r\n{Missions.JunkYard.locked} = {false}\r\n{Tournament.playerName} = {A}\r\n{Tournament.pointsAvail} = {1200}\r\n{Vehicles.Krazy8S.locked} = {true}\r\n{Vehicles.Krazy8S.pointsEarned} = {7}\r\n";

    #[test]
    fn changes_points_cars_and_arenas() {
        let mut doc = parse(SAVE.as_bytes()).unwrap();
        assert_eq!(doc.view["Cars"], json!([{"Car": "Krazy 8S", "Locked": true, "Points earned": 7}]));
        assert_eq!(doc.view["Arenas"], json!([{"Arena": "Junk Yard", "Locked": false, "Completed": false, "Best score": 40}]));
        assert_eq!(doc.to_bytes().unwrap(), SAVE.as_bytes());
        doc.set("/Points", json!(50_000)).unwrap();
        doc.set("/Cars/0/Locked", json!(false)).unwrap();
        doc.set("/Arenas/0/Completed", json!(true)).unwrap();
        assert!(doc.set("/Points", json!(-1)).is_err());
        let new = SAVE.replace("{1200}", "{50000}").replace("8S.locked} = {true}", "8S.locked} = {false}").replace("completed} = {false}", "completed} = {true}");
        assert_eq!(doc.to_bytes().unwrap(), new.as_bytes());
    }

    #[test]
    fn leaves_other_files_alone() {
        assert!(parse(b"{\"a\": 1}").is_none());
        assert!(parse(b"{a.b} = {1}\r\n").is_none());
        assert!(parse(format!("{SAVE}{{Vehicles.Krazy8S.locked}} = {{true}}\r\n").as_bytes()).is_none());
        assert!(parse(&SAVE.as_bytes()[..40]).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE", SAVE.as_bytes(), 30);
    }
}
