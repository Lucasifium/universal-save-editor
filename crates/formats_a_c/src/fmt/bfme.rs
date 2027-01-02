//! The Lord of the Rings: The Battle for Middle-earth campaign saves: `ALAE1STR` chunks. The first
//! chunk, the living world, holds a copy of the state from before the last mission and then the
//! current one, with the units that march from mission to mission in every army.

use super::bytes::u32_at;
use super::fields::{open_to, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "The Battle for Middle-earth save";
const MAGIC: &[u8] = b"ALAE1STR\0\0\0\0\x16CHUNK_LivingWorldLogicKOLB";
/// After the name: where the chunk ends, a version, and the size of the earlier state, twice.
const VERSION: u8 = 3;
const HEADER: usize = MAGIC.len() + 4 + 1 + 4 + 4;
/// The name each army's own script goes by.
const SCRIPT: &[u8] = b"LWA:";
/// Between an army's names and its script.
const COLORS: usize = 29;
const UNIT: u8 = 8;
const MOST_UNITS: u32 = 1_000;
const MOST_UPGRADES: u16 = 64;
/// The highest level seen in play is a hero's 20.
const MOST_LEVEL: i64 = 20;
const MOST: i64 = open_to(9_999_999);
const SIDES: [&str; 4] = ["Rohan", "Gondor", "Isengard", "Mordor"];

/// A text with its length in a byte, and where it ends.
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let end = at + 1 + usize::from(*d.get(at)?);
    let text = std::str::from_utf8(d.get(at + 1..end)?).ok()?;
    text.bytes().all(|b| (b' '..=b'~').contains(&b)).then_some((text, end))
}

struct Unit<'a> {
    template: &'a str,
    experience: usize,
    level: usize,
    kills: usize,
    /// The whole record, from the byte that starts it.
    record: &'a [u8],
}

struct Army<'a> {
    name: &'a str,
    units: Vec<Unit<'a>>,
}

fn unit(d: &[u8], at: usize) -> Option<(Unit<'_>, usize)> {
    let experience = at + 1;
    let level = at + 10;
    let points = f32::from_bits(u32_at(d, experience)?);
    if d[at] != UNIT || !(0.0..1e7).contains(&points) || u32_at(d, level)? > 1_000 {
        return None;
    }
    let (template, p) = text(d, at + 14)?;
    let upgrades = u16::from_le_bytes(d.get(p + 12..p + 14)?.try_into().ok()?);
    if template.is_empty() || upgrades > MOST_UPGRADES {
        return None;
    }
    let mut p = p + 14;
    for _ in 0..upgrades {
        p = text(d, p)?.1;
    }
    // Four flags, a zero, the kills of the last mission, all kills, a zero.
    let kills = p + 12;
    if u32_at(d, p + 4)? != 0 || u32_at(d, p + 8)? > u32_at(d, kills)? || u32_at(d, p + 16)? != 0 {
        return None;
    }
    // The region it joined in, then a number and a flag.
    let end = text(d, p + 20)?.1 + 5;
    (end <= d.len()).then(|| (Unit { template, experience, level, kills, record: &d[at..end] }, end))
}

/// The army whose script name starts at `at` (its length byte).
fn army(d: &[u8], at: usize) -> Option<Army<'_>> {
    let names_end = at.checked_sub(COLORS)?;
    let name = (names_end.saturating_sub(160)..names_end).find_map(|p| {
        let (_, next) = text(d, p)?;
        let (name, next) = text(d, next)?;
        let (_, next) = text(d, next)?;
        (next == names_end && d[p] > 1 && name.len() > 1).then_some(name)
    })?;
    let (_, p) = text(d, at)?;
    // What it costs to replenish, from which army, and where it stands on the map.
    let (_, p) = text(d, p + 4)?;
    let count = u32_at(d, p + 8)?;
    if count > MOST_UNITS {
        return None;
    }
    let mut p = p + 12;
    let mut units = Vec::new();
    for _ in 0..count {
        let (one, next) = unit(d, p)?;
        units.push(one);
        p = next;
    }
    Some(Army { name, units })
}

/// The armies as they stand now. `None` where one doesn't read.
fn armies(d: &[u8]) -> Option<Vec<Army<'_>>> {
    let at = MAGIC.len();
    let end = u32_at(d, at)? as usize;
    let earlier = u32_at(d, at + 5)?;
    if !d.starts_with(MAGIC) || d[at + 4] != VERSION || u32_at(d, at + 9)? != earlier {
        return None;
    }
    let start = HEADER.checked_add(earlier as usize)?;
    let world = d.get(..end)?;
    let mut found = Vec::new();
    let mut from = start;
    while let Some(n) = world.get(from..)?.windows(SCRIPT.len()).position(|w| w == SCRIPT) {
        found.push(army(world, from + n - 1)?);
        from += n + SCRIPT.len();
    }
    (!found.is_empty()).then_some(found)
}

/// "IsengardUrukCrossbowHorde" as "Uruk Crossbow".
fn plain(template: &str) -> String {
    let name = SIDES.iter().find_map(|s| template.strip_prefix(s)).filter(|n| !n.is_empty()).unwrap_or(template);
    let name = name.strip_suffix("Horde").filter(|n| !n.is_empty()).unwrap_or(name);
    spaced(name)
}

fn spaced(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() && out.ends_with(|l: char| l.is_ascii_lowercase()) {
            out.push(' ');
        }
        out.push(if c == '_' { ' ' } else { c });
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && armies(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let armies = armies(d).ok_or(problem!(OtherFile, "Not a The Battle for Middle-earth campaign save"))?;
    let mut b = Builder::new(d);
    let mut row = 0;
    // The rows so far: their army, the unit and the places of its three numbers.
    let mut listed: Vec<(usize, &[u8], String, [usize; 3])> = Vec::new();
    for (side, army) in armies.iter().enumerate() {
        // Units that never fought for the player have neither level nor experience.
        for unit in army.units.iter().filter(|u| f32::from_bits(u32_at(d, u.experience).unwrap_or(0)) > 0.0) {
            row += 1;
            let key = row.to_string();
            b.info(&["Units", &key, "Name"], plain(unit.template));
            b.info(&["Units", &key, "Army"], spaced(army.name));
            b.ranged(&["Units", &key, "Level"], unit.level, Kind::U32, 1, MOST_LEVEL);
            b.ranged(&["Units", &key, "Experience"], unit.experience, Kind::F32, 1, MOST);
            b.ranged(&["Units", &key, "Kills"], unit.kills, Kind::U32, i64::from(u32_at(d, unit.kills - 4).unwrap_or(0)), MOST);
            listed.push((side, unit.record, key, [unit.level, unit.experience, unit.kills]));
        }
    }
    // A unit that has fought can stand in two armies (a side army shares heroes and hordes with
    // the main one), with the same record in both. An edit of either goes to both.
    let fought = |record: &[u8], kills: usize| u32_at(d, kills).is_some_and(|k| k > 0) && !record.is_empty();
    for (side, record, key, at) in &listed {
        for (_, _, _, other) in listed.iter().filter(|o| o.0 != *side && o.1 == *record && fought(record, at[2])) {
            for (field, to) in ["Level", "Experience", "Kills"].into_iter().zip(other) {
                b.mirror(&["Units", key, field], *to);
            }
        }
    }
    if row == 0 {
        return Err("No unit of this campaign has fought yet. Open a save from after a mission.".into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put_text(d: &mut Vec<u8>, s: &str) {
        d.push(s.len() as u8);
        d.extend(s.as_bytes());
    }

    fn put(d: &mut Vec<u8>, numbers: &[u32]) {
        numbers.iter().for_each(|v| d.extend(v.to_le_bytes()));
    }

    fn state(saruman: f32) -> Vec<u8> {
        let mut d = vec![0; 40];
        for (name, script, replenish, units) in [
            ("Eomer", "LWA:Rohan", "RohanReplenish", vec![("RohanRohirrimHorde", 0.0)]),
            ("Saruman", "LWA:Isengard_City", "", vec![("IsengardSaruman", saruman), ("IsengardUrukCrossbowHorde", 101.5)]),
        ] {
            put_text(&mut d, &format!("Evil_{name}PlayerArmy"));
            put_text(&mut d, name);
            put_text(&mut d, "BannerIsengard");
            d.extend([0; COLORS]);
            put_text(&mut d, script);
            put(&mut d, &[20]);
            put_text(&mut d, replenish);
            put(&mut d, &[0, 0, units.len() as u32]);
            for (template, points) in units {
                let kills = if points > 0.0 { 12 } else { 0 };
                d.push(UNIT);
                d.extend(points.to_le_bytes());
                put(&mut d, &[1]);
                d.push(0);
                put(&mut d, &[u32::from(points > 0.0)]);
                put_text(&mut d, template);
                d.extend([0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 1, 0]);
                put_text(&mut d, "Upgrade_IsengardHeavyArmor");
                d.extend([1, 0, 0, 1]);
                put(&mut d, &[0, 4.min(kills), kills, 0]);
                put_text(&mut d, "Moria");
                d.extend([2, 0, 0, 0, 1]);
            }
        }
        d.extend([0; 30]);
        d
    }

    fn sample() -> Vec<u8> {
        let earlier = state(205.5);
        let mut d = MAGIC.to_vec();
        put(&mut d, &[0]);
        d.push(VERSION);
        put(&mut d, &[earlier.len() as u32; 2]);
        d.extend(&earlier);
        d.extend(state(318.0));
        let end = d.len() as u32;
        d[MAGIC.len()..MAGIC.len() + 4].copy_from_slice(&end.to_le_bytes());
        d.extend(b"\x0bCHUNK_Audio");
        d
    }

    #[test]
    fn the_current_armies_are_read_and_written() {
        let d = sample();
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Units"].as_object().unwrap().len(), 2);
        assert_eq!(doc.view["Units"]["1"]["Name"], "Saruman");
        assert_eq!(doc.view["Units"]["1"]["Experience"], 318.0);
        assert_eq!(doc.view["Units"]["2"]["Name"], "Uruk Crossbow");
        doc.set("/Units/2/Level", json!(10)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 1);
        assert_eq!(reader::fmt::parse_binary(&out).unwrap().view["Units"]["2"]["Level"], 10);
    }

    #[test]
    fn a_unit_in_two_armies_is_written_in_both() {
        let mut d = sample();
        // Give Eomer's army a copy of Saruman, record and all.
        let start = HEADER + state(205.5).len();
        let (hero, from, len) = {
            let found = armies(&d).unwrap();
            let other = found[0].units[0].record;
            (found[1].units[0].record.to_vec(), other.as_ptr() as usize - d.as_ptr() as usize, other.len())
        };
        assert!(from > start);
        d.splice(from..from + len, hero.iter().copied());
        let end = d.len() - b"\x0bCHUNK_Audio".len();
        d[MAGIC.len()..MAGIC.len() + 4].copy_from_slice(&(end as u32).to_le_bytes());
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Units"]["1"], {
            let mut twin = doc.view["Units"]["2"].clone();
            twin["Army"] = "Eomer".into();
            twin
        });
        doc.set("/Units/2/Level", json!(10)).unwrap();
        assert_eq!(doc.view["Units"]["1"]["Level"], 10);
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view["Units"]["1"]["Level"], 10);
    }

    #[test]
    fn a_unit_that_does_not_read_is_refused() {
        let d = sample();
        let at = armies(&d).unwrap()[1].units[1].kills;
        let mut bad = d.clone();
        bad[at + 4] = 7;
        assert!(!looks(&bad) && parse(&bad).is_err());
        assert!(!looks(&d[..d.len() / 2]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("00000001.sav", &sample(), 20);
    }
}
