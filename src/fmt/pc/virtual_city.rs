//! Virtual City's `ProfileInfo_0.nut`: a compiled Squirrel script that builds the tables of the
//! save when it runs. The steps that put them together are followed here, so that every number is
//! known by its name and changed in the step that holds it.

use super::super::fields::{Builder, Checksum, Kind};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Virtual City profiles";
/// The highest in public saves.
const MOST_MONEY: i64 = 39_015_654;
const STEP: usize = 8;

#[derive(Clone, Copy)]
enum Val<'a> {
    Text(&'a str),
    /// A whole number and where it is.
    Whole(i32, usize),
    /// A table or a list: its place among all of them.
    Group(usize),
    Other,
}

struct Script<'a> {
    /// What the script names: texts and numbers.
    names: Vec<Val<'a>>,
    /// Where its steps are and how many.
    steps: usize,
    count: usize,
}

fn part(w: &mut Walk) -> Option<()> {
    (w.take(4)? == b"TRAP").then_some(())
}

fn object<'a>(w: &mut Walk<'a>) -> Option<Val<'a>> {
    Some(match w.u32()? {
        0x0800_0010 => {
            let n = w.u32()? as usize;
            // Names cut in the middle of a letter are only shown.
            Val::Text(std::str::from_utf8(w.take(n)?).unwrap_or("?"))
        }
        0x0100_0001 => Val::Other,
        _ => {
            w.take(4)?;
            Val::Other
        }
    })
}

fn script(d: &[u8]) -> Option<Script<'_>> {
    let mut w = Walk { d, at: 10 };
    part(&mut w)?;
    object(&mut w)?;
    object(&mut w)?;
    part(&mut w)?;
    let mut n = [0; 8];
    for n in &mut n {
        *n = w.u32()? as usize;
    }
    let [names, params, outers, locals, lines, defaults, count, functions] = n;
    // One function without anything of its own, as the game writes it.
    (params == 1 && outers == 0 && locals <= 1 && defaults == 0 && functions == 0).then_some(())?;
    part(&mut w)?;
    let names = (0..names).map(|_| object(&mut w)).collect::<Option<Vec<_>>>()?;
    part(&mut w)?;
    object(&mut w)?;
    part(&mut w)?;
    part(&mut w)?;
    for _ in 0..locals {
        object(&mut w)?;
        w.take(12)?;
    }
    part(&mut w)?;
    w.take(8 * lines)?;
    part(&mut w)?;
    part(&mut w)?;
    let steps = w.at;
    w.take(STEP.checked_mul(count)?)?;
    part(&mut w)?;
    Some(Script { names, steps, count })
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"\xFA\xFARIQS") && d.get(10..14) == Some(b"TRAP") && super::super::find_bytes(&d[..d.len().min(0x400)], b"HighScoresInfo").is_some()
}

/// Every table and list, with its values under their names (a list has none).
type Groups<'a> = Vec<Vec<(&'a str, Val<'a>)>>;

fn run<'a>(d: &'a [u8], s: &Script<'a>) -> Option<(Groups<'a>, usize)> {
    let mut slots = [Val::Other; 256];
    let mut groups: Groups = vec![];
    for i in 0..s.count {
        let at = s.steps + STEP * i;
        let b: [u8; STEP] = d.get(at..at + STEP)?.try_into().ok()?;
        let n = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let (what, to, second, third) = (b[4], b[5] as usize, b[6] as usize, b[7] as usize);
        let name = |n: usize| s.names.get(n).copied().unwrap_or(Val::Other);
        match what {
            1 => slots[to] = name(n as usize),
            2 => slots[to] = Val::Whole(n, at),
            // Two names at once.
            4 => {
                slots[to] = name(n as usize);
                slots[second] = name(third);
            }
            30 | 31 => {
                slots[to] = Val::Group(groups.len());
                groups.push(vec![]);
            }
            32 => {
                if let Val::Group(list) = slots[to] {
                    // A number can stand in the step itself; only what comes out of a slot matters here.
                    let value = usize::try_from(n).ok().and_then(|n| slots.get(n).copied());
                    groups[list].push(("", value.unwrap_or(Val::Other)));
                }
            }
            60 => {
                if let (Val::Group(table), Val::Text(name)) = (*slots.get(usize::try_from(n).ok()?)?, slots[second]) {
                    groups[table].push((name, slots[third]));
                }
            }
            // The end: the outermost table.
            19 => {
                return match *slots.get(usize::try_from(n).ok()?)? {
                    Val::Group(all) => Some((groups, all)),
                    _ => None,
                }
            }
            _ => slots[to] = Val::Other,
        }
    }
    None
}

/// "Level_05_03" gives "Level 5-3", "LevelSandbox_04" gives "Sandbox 4".
fn city_name(id: &str) -> String {
    let numbers: Vec<String> = id.split('_').filter_map(|p| p.parse::<u32>().ok()).map(|n| n.to_string()).collect();
    let kind = if id.starts_with("LevelSandbox") { "Sandbox" } else { "Level" };
    format!("{kind} {}", numbers.join("-"))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| ODD.into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let s = script(d)?;
    let (groups, all) = run(d, &s)?;
    let find = |table: usize, name: &str| groups[table].iter().find(|(n, _)| *n == name).map(|(_, v)| *v);
    let group = |v: Option<Val>| match v {
        Some(Val::Group(i)) => Some(i),
        _ => None,
    };
    let mut b = Builder::new(d);
    let profiles = &groups[group(find(all, "Profiles"))?];
    let mut seen = std::collections::HashSet::new();
    for (i, (_, profile)) in profiles.iter().enumerate() {
        // Each list of cities once, however often a broken file names it.
        let Some(levels) = group(group(Some(*profile)).and_then(|p| find(p, "LevelStates"))).filter(|l| seen.insert(*l)) else { continue };
        let mut rows: Vec<(String, usize)> = groups[levels].iter().filter_map(|(id, v)| Some((city_name(id), group(Some(*v))?))).collect();
        rows.sort();
        for (name, level) in rows {
            let name = if profiles.len() > 1 { format!("{}: {name}", i + 1) } else { name };
            if let Some(Val::Whole(now, at)) = find(level, "Money") {
                b.ranged(&["Cities", &name, tx("Money")], at, Kind::I32, 0, MOST_MONEY.max(now.into()));
            }
            for (from, label) in [("Population", tx("Population")), ("Income", tx("Income"))] {
                if let Some(Val::Whole(now, _)) = group(find(level, from)).and_then(|t| find(t, "Value")) {
                    b.info(&["Cities", &name, label], now);
                }
            }
        }
    }
    (!b.is_empty()).then(|| b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        [&0x0800_0010u32.to_le_bytes(), &(s.len() as u32).to_le_bytes(), s.as_bytes()].concat()
    }

    /// `{Profiles = [{LevelStates = {Level_01_02 = {Money = 500, Population = {Value = 7}}}}], HighScoresInfo = 0}`
    fn sample() -> Vec<u8> {
        let names = ["Profiles", "LevelStates", "Level_01_02", "Money", "Population", "Value", "HighScoresInfo"];
        let steps: [(i32, [u8; 4]); 22] = [
            (3, [30, 1, 0, 0]),
            (0, [1, 2, 0, 0]),
            (1, [31, 3, 0, 0]),
            (1, [30, 4, 0, 0]),
            (1, [1, 5, 0, 0]),
            (1, [30, 6, 0, 0]),
            (2, [1, 7, 0, 0]),
            (2, [30, 8, 0, 0]),
            (3, [1, 9, 0, 0]),
            (500, [2, 10, 0, 0]),
            (8, [60, 0, 9, 10]),
            (4, [1, 9, 0, 0]),
            (1, [30, 10, 0, 0]),
            (5, [1, 11, 0, 0]),
            (7, [2, 12, 0, 0]),
            (10, [60, 0, 11, 12]),
            (8, [60, 0, 9, 10]),
            (6, [60, 0, 7, 8]),
            (4, [60, 0, 5, 6]),
            (4, [32, 3, 0, 0]),
            (1, [60, 0, 2, 3]),
            (1, [19, 1, 0, 0]),
        ];
        let mut d = b"\xFA\xFARIQS\x01\0\0\0TRAP".to_vec();
        d.extend([text("unnamedbuffer"), text("main"), b"TRAP".to_vec()].concat());
        for n in [names.len() as u32, 1, 0, 1, 2, 0, steps.len() as u32, 0] {
            d.extend(n.to_le_bytes());
        }
        d.extend(b"TRAP");
        d.extend(names.iter().flat_map(|n| text(n)));
        d.extend([b"TRAP".to_vec(), text("this"), b"TRAPTRAP".to_vec(), text("this"), vec![0; 12], b"TRAP".to_vec(), vec![0; 16], b"TRAPTRAP".to_vec()].concat());
        for (n, rest) in steps {
            d.extend(n.to_le_bytes());
            d.extend(rest);
        }
        d.extend(b"TRAP\x13\0\0\0\0\0LIAT");
        d
    }

    #[test]
    fn money_by_city() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let city = &doc.view["Cities"]["Level 1-2"];
        assert_eq!((&city["Money"], &city["Population"]), (&500.into(), &7.into()));
        doc.set("/Cities/Level 1-2/Money", MOST_MONEY.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Cities"]["Level 1-2"]["Money"], MOST_MONEY);
        assert!(parse(&d[..d.len() - 30]).is_err());
        assert_eq!((city_name("LevelSandbox_04"), city_name("Level_05_03")), ("Sandbox 4".into(), "Level 5-3".into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("ProfileInfo_0.nut", &sample(), 30);
    }
}
