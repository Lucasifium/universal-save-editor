//! Codename: Panzers saves, Phase One and Phase Two: a header with the size, the mission, the
//! prestige and the core units as named, typed values. A save from a mission holds both a second
//! time, as they go on to the next one once it is won, and then the battlefield. No checksum.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND_ONE: &str = "Codename: Panzers Phase One save";
pub const KIND_TWO: &str = "Codename: Panzers Phase Two save";
const MAGIC: &[u8] = b"Sr\x1a\x1b\r\n\x87\n";
const ONE: &[u8] = b"SAVE";
const TWO: &[u8] = b"SAV2";
/// What comes before the size counts from here.
const HEADER: usize = 16;
const NAMES: usize = HEADER + 8;
/// The kind of game the save is from: the campaign.
const CAMPAIGN: u32 = 3;
const MOST_UNITS: u32 = 500;
/// Units carry others, and those carry nothing in turn.
const DEEPEST: u8 = 6;
/// A hundred points for each of the ten levels.
const MOST_EXPERIENCE: i64 = 1_000;
const MOST_PRESTIGE: i64 = 99_999;
const OBJECT: &[u8] = b"_mcl";

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// A text with its length in two bytes, and where it ends.
fn text(d: &[u8], at: usize) -> Option<(&[u8], usize)> {
    let n = u16::from_le_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?);
    let end = at + 2 + usize::from(n);
    Some((d.get(at + 2..end)?, end))
}

struct Unit<'a> {
    class: &'a [u8],
    experience: usize,
}

fn shown(letters: &[u8]) -> String {
    letters.iter().map(|&b| super::bethesda_cp1252(b)).collect()
}

/// Steps over a value of `kind`, adding the units found in it.
fn value<'a>(d: &'a [u8], at: usize, kind: u32, depth: u8, units: &mut Vec<Unit<'a>>) -> Option<usize> {
    let end = match kind {
        1 => at + 1,
        2 | 3 => at + 4,
        5 => text(d, at)?.1,
        6 if d.get(at..at + 4)? == OBJECT => object(d, at + 8, depth + 1, units)?,
        8 => at + 8,
        10 => {
            let (kind, count) = (u32_at(d, at)?, u32_at(d, at + 4)?);
            if count > MOST_UNITS || depth > DEEPEST {
                return None;
            }
            (0..count).try_fold(at + 8, |at, _| value(d, at, kind, depth + 1, units))?
        }
        _ => return None,
    };
    (end <= d.len()).then_some(end)
}

/// Named values up to a zero. One with a class and experience is a unit.
fn object<'a>(d: &'a [u8], mut at: usize, depth: u8, units: &mut Vec<Unit<'a>>) -> Option<usize> {
    if depth > DEEPEST || units.len() > MOST_UNITS as usize {
        return None;
    }
    let (mut class, mut experience) = (None, None);
    let mut inside = Vec::new();
    loop {
        let kind = u32_at(d, at)?;
        if kind == 0 {
            break;
        }
        let (name, from) = text(d, at + 4)?;
        match (name, kind) {
            (b"ClassName", 5) => class = Some(text(d, from)?.0),
            (b"XP", 2) => experience = Some(from),
            _ => {}
        }
        at = value(d, from, kind, depth, &mut inside)?;
    }
    if let (Some(class), Some(experience)) = (class, experience) {
        let points = f32::from_bits(u32_at(d, experience)?);
        if class.is_empty() || !(0.0..=1e6).contains(&points) {
            return None;
        }
        units.push(Unit { class, experience });
    }
    units.append(&mut inside);
    Some(at + 4)
}

/// The prestige and the units of a list that starts at `at` with how many there are.
fn list(d: &[u8], at: usize) -> Option<(Vec<Unit<'_>>, usize)> {
    let count = u32_at(d, at)?;
    let mut units = Vec::new();
    if count > MOST_UNITS {
        return None;
    }
    let end = (0..count).try_fold(at + 4, |at, _| object(d, at, 0, &mut units))?;
    Some((units, end))
}

struct Save<'a> {
    kind: &'static str,
    title: &'a [u8],
    prestige: usize,
    /// The same number again, in a save from a mission.
    again: Option<usize>,
    units: Vec<Unit<'a>>,
    /// The mission is still on: the soldiers on the battlefield count, not this list.
    fighting: bool,
}

fn walk(d: &[u8]) -> Option<Save<'_>> {
    let kind = match d.strip_prefix(MAGIC)?.get(..4)? {
        ONE => KIND_ONE,
        TWO => KIND_TWO,
        _ => return None,
    };
    if u32_at(d, 12)? as usize != d.len().checked_sub(HEADER)? {
        return None;
    }
    let (_, p) = text(d, NAMES)?;
    let (_, p) = text(d, p)?;
    let (title, p) = text(d, p)?;
    if u32_at(d, p)? != CAMPAIGN {
        return None;
    }
    let mut save = Save { kind, title, prestige: p + 8, again: None, units: Vec::new(), fighting: false };
    let (units, end) = list(d, p + 12)?;
    save.units = units;
    // Before a mission its name comes next, and there is nothing to go on with.
    let Some((later, now)) = list(d, end) else { return Some(save) };
    let named = |name: &[u8]| !name.is_empty() && name.iter().all(|b| (b' '..=b'~').contains(b));
    let Some((_, won)) = text(d, now + 4).filter(|(name, _)| named(name)) else { return Some(save) };
    match d.get(won)? {
        0 => save.fighting = true,
        1 => save.units = later,
        _ => return Some(save),
    }
    // The second game adds the reward for the mission here at once, the first one later.
    if u32_at(d, now) == u32_at(d, save.prestige) {
        save.again = Some(now);
    } else {
        save.prestige = now;
    }
    Some(save)
}

pub fn looks(d: &[u8]) -> bool {
    walk(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let save = walk(d).ok_or("Not a complete Codename: Panzers campaign save.")?;
    let mut b = Builder::new(d);
    b.info(&["Player", "Mission"], shown(save.title));
    b.ranged(&["Player", "Prestige"], save.prestige, Kind::U32, 0, MOST_PRESTIGE);
    if let Some(at) = save.again {
        b.mirror(&["Player", "Prestige"], at);
    }
    for (i, unit) in save.units.iter().enumerate() {
        let row = (i + 1).to_string();
        b.info(&["Units", &row, "Name"], shown(unit.class));
        if save.fighting {
            b.info(&["Units", &row, "Experience"], f32::from_bits(u32_at(d, unit.experience).unwrap_or(0)));
        } else {
            b.ranged(&["Units", &row, "Experience"], unit.experience, Kind::F32, 0, MOST_EXPERIENCE);
        }
    }
    Ok(b.finish(save.kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put(d: &mut Vec<u8>, numbers: &[u32]) {
        numbers.iter().for_each(|v| d.extend(v.to_le_bytes()));
    }

    fn put_text(d: &mut Vec<u8>, s: &str) {
        d.extend((s.len() as u16).to_le_bytes());
        d.extend(s.as_bytes());
    }

    fn put_unit(d: &mut Vec<u8>, class: &str, points: f32, carried: &[&str]) {
        put(d, &[5]);
        put_text(d, "ClassName");
        put_text(d, class);
        put(d, &[2]);
        put_text(d, "XP");
        d.extend(points.to_le_bytes());
        put(d, &[8]);
        put_text(d, "Pos");
        put(d, &[0, 0, 10]);
        put_text(d, "StoredUnits");
        put(d, &[6, carried.len() as u32]);
        for class in carried {
            d.extend(OBJECT);
            put(d, &[0x223]);
            put_unit(d, class, points, &[]);
        }
        put(d, &[1]);
        put_text(d, "FirstKill");
        d.push(1);
        put(d, &[0]);
    }

    fn sample(won: Option<bool>) -> Vec<u8> {
        let mut d = MAGIC.to_vec();
        d.extend(if won.is_some() { ONE } else { TWO });
        put(&mut d, &[0]);
        d.extend(b"v3pa\x01\0\0\0");
        for s in ["maps/ger-03.map", "G-03", "End - The siege"] {
            put_text(&mut d, s);
        }
        put(&mut d, &[CAMPAIGN, 0, 300, 2]);
        put_unit(&mut d, "Ge Medic Squad", 200.0, &[]);
        put_unit(&mut d, "Ge Krupp", 100.0, &["Ge AT Squad"]);
        if won.is_some() {
            put(&mut d, &[2]);
            put_unit(&mut d, "Ge Medic Squad", 300.0, &[]);
            put_unit(&mut d, "Ge Krupp", 300.0, &["Ge AT Squad"]);
            put(&mut d, &[300]);
        }
        put_text(&mut d, "German 3");
        d.push(u8::from(won == Some(true)));
        put(&mut d, &[2, 0, 0, 7, 7, 7]);
        let size = (d.len() - HEADER) as u32;
        d[12..16].copy_from_slice(&size.to_le_bytes());
        d
    }

    #[test]
    fn a_save_from_a_mission_shows_the_units_that_go_on() {
        let d = sample(Some(true));
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_ONE);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Units"]["1"]["Experience"], 300.0);
        assert_eq!(doc.view["Units"]["3"]["Name"], "Ge AT Squad");
        doc.set("/Player/Prestige", json!(5_000)).unwrap();
        doc.set("/Units/1/Experience", json!(1_000)).unwrap();
        let out = doc.to_bytes().unwrap();
        let save = walk(&out).unwrap();
        assert_eq!((u32_at(&out, save.prestige), u32_at(&out, save.again.unwrap())), (Some(5_000), Some(5_000)));
        assert_eq!(f32::from_bits(u32_at(&out, save.units[0].experience).unwrap()), 1_000.0);
    }

    #[test]
    fn units_in_a_mission_still_on_are_only_shown() {
        let d = sample(Some(false));
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.view["Units"]["1"]["Experience"], 200.0);
        assert!(!doc.editable.contains_key("/Units/1/Experience"));
        doc.set("/Player/Prestige", json!(900)).unwrap();
    }

    #[test]
    fn a_save_from_before_a_mission_has_one_list() {
        let d = sample(None);
        let doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_TWO);
        assert_eq!(doc.view["Units"].as_object().unwrap().len(), 3);
        assert_eq!(doc.view["Units"]["1"]["Experience"], 200.0);
        assert!(!looks(&d[..d.len() - 1]));
    }

    #[test]
    fn lists_in_lists_without_end_are_refused() {
        let mut d = vec![];
        put(&mut d, &[10, 1].repeat(300_000));
        assert!(value(&d, 0, 10, 0, &mut Vec::new()).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("G-03-End.save", &sample(Some(true)), 20);
        crate::edit_fuzz::edits_hold("ax-05-Before.save", &sample(None), 20);
    }
}
