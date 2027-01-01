//! Evil Genius (2004) `.lay` files: `Name=value` lines, the general ones first and then one block
//! of lines per person, room and object, with an empty line between blocks. The first line of a
//! block says what kind of thing it is.

use super::fields::unique;
use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Evil Genius save";

/// What a bar of gold in the strongroom is worth. Money below that isn't lying anywhere.
const BAR: i64 = 500;
const BARS: &str = "\nNumGoldBars=";
const STACK: i64 = 800;

const STATS: [&str; 5] = ["Health", "Loyalty", "Smarts", "Attention", "Endurance"];
/// Who can be edited: the number of the kind, its name, and how high its five values go (0: not known).
const PEOPLE: [(u32, &str, [i64; 5]); 22] = [
    (1, "Evil genius", [100; 5]), (3, "Evil genius", [100; 5]),
    (100, "Construction worker", [40; 5]), (101, "Marksman", [60, 40, 30, 50, 45]), (102, "Valet", [40, 50, 50, 60, 40]),
    (103, "Technician", [30, 50, 50, 40, 30]), (104, "Guard", [50, 35, 30, 30, 60]), (105, "Biochemist", [50, 50, 80, 90, 50]),
    (106, "Scientist", [40, 60, 60, 50, 40]), (107, "Spin doctor", [50, 60, 60, 70, 40]), (108, "Mercenary", [60, 30, 30, 30, 70]),
    (109, "Diplomat", [50, 80, 70, 80, 40]), (110, "Playboy", [60, 60, 70, 60, 50]), (111, "Martial artist", [80, 60, 30, 50, 70]),
    (112, "Quantum physicist", [50, 60, 90, 70, 40]),
    (500, "Henchman", [90, 100, 40, 50, 100]), (501, "Henchman", [80, 100, 60, 50, 70]), (502, "Henchman", [80, 0, 60, 0, 70]),
    (507, "Henchman", [80, 100, 60, 50, 70]), (509, "Henchman", [60, 0, 100, 0, 60]), (510, "Henchman", [60, 80, 100, 100, 60]),
    (511, "Henchman", [70, 70, 50, 60, 60]),
];
/// More people than any base holds, and more abilities than a henchman has.
const MOST_PEOPLE: usize = 2000;
const MOST_ABILITIES: usize = 8;
/// The five agencies, by the kind of their block.
const AGENCIES: [(u32, &str); 5] = [(1550, "P.A.T.R.I.O.T."), (1551, "S.A.B.R.E."), (1552, "H.A.M.M.E.R."), (1553, "A.N.V.I.L."), (1554, "S.M.A.S.H.")];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"// System Date:") && between(d, 0, "\nGeniusEntityID=", b'\n').is_some()
}

fn word<'a>(d: &'a [u8], at: &Range<usize>) -> &'a str {
    std::str::from_utf8(&d[at.clone()]).unwrap_or_default()
}

/// The blocks, each from the line break in front of its first line to the one behind its last.
fn blocks(d: &[u8]) -> Vec<Range<usize>> {
    let starts: Vec<usize> = memchr::memmem::find_iter(d, b"\nEntityDescriptionID=").collect();
    let end = |i: usize| {
        let last = starts.get(i + 1).copied().unwrap_or(d.len());
        memchr::memmem::find(&d[starts[i]..last], b"\n\n").map_or(last, |n| starts[i] + n + 1)
    };
    (0..starts.len()).map(|i| starts[i]..end(i)).collect()
}

/// How much of the money every stack in the strongrooms can hold together.
fn capacity(d: &[u8]) -> Option<i64> {
    let stacks = memchr::memmem::find_iter(d, BARS.as_bytes()).count() as i64;
    (stacks > 0).then(|| stacks * STACK * BAR + BAR - 1)
}

/// The gold in the strongroom follows the money. The stacks are filled in the order of the file.
fn put_back(old: &[u8], new: &[u8]) -> Vec<u8> {
    let cash = |d: &[u8]| between(d, 0, "\nCash=", b'\n').and_then(|at| word(d, &at).parse::<i64>().ok());
    let (Some(now), true) = (cash(new), cash(new) != cash(old)) else { return new.to_vec() };
    let (mut left, mut from, mut out) = ((now / BAR).max(0), 0, vec![]);
    while let Some(at) = between(new, from, BARS, b'\n') {
        let bars = left.min(STACK);
        left -= bars;
        out.extend_from_slice(&new[from..at.start]);
        out.extend_from_slice(bars.to_string().as_bytes());
        from = at.end;
    }
    out.extend_from_slice(&new[from..]);
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let blocks = blocks(d);
    let head = &d[..blocks.first().map_or(d.len(), |b| b.start)];
    let general = |name: &str| between(head, 0, &format!("\n{name}="), b'\n');
    let named = |name: &str, names: [&'static str; 3]| general(name).and_then(|at| names.get(word(d, &at).parse::<usize>().ok()?).copied());
    let cash = general("Cash").ok_or(problem!(Missing, "This Evil Genius save has no money in it"))?;
    let now = word(d, &cash).parse::<i64>().unwrap_or_default();

    let mut t = TextValues::new(d);
    t.whole(&["Base", "Money"], Some(cash), 0, capacity(d).unwrap_or(now).max(now));
    if let Some(alert) = named("AlertStatus", ["Green", "Yellow", "Red"]) {
        t.show(&["Base", "Alert"], alert);
    }
    if let Some(difficulty) = named("DifficultyLevel", ["Easy", "Medium", "Hard"]) {
        t.show(&["Base", "Difficulty"], difficulty);
    }

    let mut seen = vec![];
    let mut minions = 0;
    let mut agencies = vec![];
    for block in blocks {
        let get = |name: &str| between(&d[..block.end], block.start, &format!("\n{name}="), b'\n');
        let Some(id) = get("EntityDescriptionID").and_then(|at| word(d, &at).parse::<u32>().ok()) else { continue };
        if let Some((_, agency)) = AGENCIES.iter().find(|a| a.0 == id && !agencies.contains(&id)) {
            agencies.push(id);
            t.whole(&["Agencies", agency, "Notoriety"], get("NotorietyLevel"), 0, 100);
            t.whole(&["Agencies", agency, "Heat level"], get("HeatLevel"), 0, 100);
            if let Some(at) = get("SuperAgentDefeated") {
                t.show(&["Agencies", agency, "Super agent defeated"], word(d, &at) == "true");
            }
        }
        let Some((_, kind, most)) = PEOPLE.iter().find(|p| p.0 == id) else { continue };
        let lines = &d[block.clone()];
        let has = |line: &str| memchr::memmem::find(lines, line.as_bytes()).is_some();
        // Prisoners and the enemy's people belong to other players. The dead and those who left stay in the file.
        let Some(name) = get("Name").filter(|_| has("\nPlayerID=1\n") && !has("\nDestroyed\n") && !has("\nNotInGame\n")) else { continue };
        if seen.len() == MOST_PEOPLE {
            break;
        }
        let name = unique(&mut seen, &String::from_utf8_lossy(&d[name.start..name.end.min(name.start + 64)]).split_whitespace().collect::<Vec<_>>().join(" ").replace('/', "-"));
        let group = match id {
            0..100 => "Evil genius",
            100..500 => "Minions",
            _ => "Henchmen",
        };
        if group == "Minions" {
            t.show(&[group, &name, "Type"], *kind);
            minions += 1;
        }
        for (stat, most) in STATS.iter().zip(most) {
            let mark = |kind: &str| between(&d[..block.end], block.start, &format!("\n{kind}={stat},"), b'\n');
            let more = mark("MaxScaleMod").and_then(|at| word(d, &at).parse::<f64>().ok()).filter(|n| n.is_finite()).unwrap_or_default();
            let Some(at) = mark("Scale") else { continue };
            let now = word(d, &at).parse::<f64>().unwrap_or_default();
            let top = if *most > 0 { (*most as f64 + more.max(0.0)).max(now) } else { now };
            t.decimal(&[group, &name, stat], Some(at), 0.0, top, 6);
        }
        if group == "Henchmen" {
            t.whole(&[group, &name, "Lives"], get("NumLives"), 1, 3);
            const ABILITY: &str = "\nSpecialAbility=";
            let starts: Vec<usize> = memchr::memmem::find_iter(lines, ABILITY.as_bytes()).take(MOST_ABILITIES).map(|n| block.start + n).collect();
            for (i, &at) in starts.iter().enumerate() {
                let own = &d[..starts.get(i + 1).copied().unwrap_or(block.end)];
                if let Some(ability) = between(own, at, ABILITY, b'\n').filter(|a| a.len() <= 64) {
                    let learned = between(own, ability.end, "\nTrainingComplete=", b'\n');
                    t.flag(&["Special abilities", &format!("{name}: {}", word(d, &ability)), "Learned"], learned);
                }
            }
        }
    }
    t.show(&["Base", "Minions"], minions);
    t.inside(d, put_back);
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn person(id: u32, player: u32, name: &str, more: &str) -> String {
        let stats: String = STATS.iter().map(|s| format!("Scale={s},20.000000\n")).collect();
        let mods: String = STATS.iter().map(|s| format!("MaxScaleMod={s},{}.000000\n", if *s == "Attention" { 8 } else { 0 })).collect();
        format!("EntityDescriptionID={id}\nEntityID=1\nPlayerID={player}\n---\n{stats}---\nName={name}\n{mods}-----\n{more}\n")
    }

    fn sample() -> Vec<u8> {
        let ability = |name: &str, done: bool| format!("HenchmanSpecialAbility\nSpecialAbility={name}\nTrainingComplete={done}\nTimeUntilNextUse=-0.02\n");
        let stack = |n: u32| format!("EntityDescriptionID=13103\nEntityID=2\nPlayerID=1\n---\nNumGoldBars={n}\n-----\n\n");
        [
            "// System Date: 3:21 on 6/6/2020\n\nPlayer=1\nPlayerName=Alex\nGeniusEntityID=1481301\nCash=454205\nAlertStatus=1\nDifficultyLevel=1\n\n".to_string(),
            person(1, 1, "Maximilian", ""),
            person(100, 1, "Dave  Ortega", ""),
            person(100, 1, "Dave Ortega", ""),
            person(102, 1001, "Prisoner", ""),
            person(104, 1, "Gone", "Destroyed\n"),
            person(501, 1, "Jubei", &(ability("Gather Retinue", true) + &ability("Wind Walk", false) + "EvilPoints=865.000000\nNumLives=2\n")),
            stack(108),
            stack(800),
            "EntityDescriptionID=1551\nEntityID=3\nPlayerID=1001\n---\nRegion=1\nNotorietyLevel=11\nHeatLevel=4\nSuperAgentDefeated=false\n---\n\nRaining=true\n".into(),
        ]
        .concat()
        .into_bytes()
    }

    #[test]
    fn money_people_and_agencies() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Minions"].as_object().unwrap().len(), 2);
        assert_eq!(t.view["Minions"]["Dave Ortega (2)"]["Type"], "Construction worker");
        assert_eq!(t.view["Base"]["Alert"], "Yellow");
        // Two stacks of 800 bars.
        assert!(t.set("/Base/Money", 800_500.into()).is_err());
        assert!(t.set("/Minions/Dave Ortega/Attention", 49.into()).is_err());
        assert!(t.set("/Minions/Dave Ortega/Health", 41.into()).is_err());
        let edits = [
            ("/Base/Money", Value::from(600_010)),
            ("/Minions/Dave Ortega/Attention", 48.into()),
            ("/Henchmen/Jubei/Lives", 3.into()),
            ("/Special abilities/Jubei: Wind Walk/Learned", true.into()),
            ("/Agencies/S.A.B.R.E./Heat level", 0.into()),
        ];
        for (path, v) in &edits {
            t.set(path, v.clone()).unwrap();
        }
        let new = t.to_bytes().unwrap();
        let back = parse(&new).unwrap();
        for (path, v) in &edits {
            assert_eq!(back.view.pointer(path).and_then(Value::as_f64), v.as_f64(), "{path}");
        }
        let text = String::from_utf8(new).unwrap();
        assert!(text.contains("NumGoldBars=800\n") && text.contains("NumGoldBars=400\n"));
        assert!(text.contains("Scale=Attention,48.000000\n") && text.contains("SpecialAbility=Wind Walk\nTrainingComplete=true\n"));
        assert!(text.ends_with("Raining=true\n"));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 10);
    }
}
