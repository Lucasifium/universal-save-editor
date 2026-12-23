//! Warhammer 40,000: Dawn of War II and Chaos Rising (`.sav`): the size of what follows and the
//! version, the wargear, then the squads, each named by its place in the game's data. After the
//! name: the experience, whether the squad has joined, its four traits, in Chaos Rising its
//! corruption, and the number of wargear slots.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

const FIRST: u32 = 9;
const CHAOS_RISING: u32 = 18;
const SLOTS: u32 = 7;
const SQUAD: &[u8] = b"sbps\\campaign\\playable\\race_marine\\";
const NAMES: [(&str, &str); 9] = [
    ("sm_force_commander", "Force Commander"),
    ("sm_tactical_marine_tarkus", "Tarkus"),
    ("sm_devastator_marine_lucanus", "Avitus"),
    ("sm_devastator_marine_avitus", "Avitus"),
    ("sm_scout_marine_cyrus", "Cyrus"),
    ("sm_assault_marine_thaddeus", "Thaddeus"),
    ("sm_dreadnought_davian", "Davian Thule"),
    ("sm_librarian_jonah", "Jonah Orion"),
    ("sm_techmarine_martellus", "Martellus"),
];
const TRAITS: [&str; 4] = ["Stamina", "Strength", "Ranged", "Will"];

fn number(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// Which of the two games wrote the save. Each leaves a tail of its own size out of the count.
fn version(d: &[u8]) -> Option<u32> {
    let rest = d.len().checked_sub(number(d, 0)? as usize)?;
    let version = number(d, 4)?;
    matches!((version, rest), (FIRST, 368) | (CHAOS_RISING, 12)).then_some(version)
}

pub fn looks(d: &[u8]) -> bool {
    version(d).is_some() && !squads(d).is_empty()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let version = version(d).ok_or("not a Dawn of War II save")?;
    let mut b = Builder::new(d);
    // The level stops at 20 in the first game and at 30 in Chaos Rising.
    let (experience, traits) = if version == FIRST { (20_000, 20) } else { (30_000, 30) };
    for (name, at) in squads(d) {
        b.ranged(&["Squads", name, "Experience"], at, Kind::F32Int, 0, experience);
        for (i, t) in TRAITS.iter().enumerate() {
            b.ranged(&["Squads", name, t], at + 5 + i * 4, Kind::U32, 0, traits);
        }
        if version == CHAOS_RISING {
            // The last corruption trait comes at 24.
            b.ranged(&["Squads", name, "Corruption"], at + 21, Kind::U32, 0, 24);
        }
    }
    if b.is_empty() {
        return Err("no squads in this save".into());
    }
    let kind = if version == FIRST { "Dawn of War II save" } else { "Chaos Rising save" };
    Ok(b.finish(kind, Checksum::None))
}

/// Every squad that has joined, with the place of its experience.
fn squads(d: &[u8]) -> Vec<(&'static str, usize)> {
    let mut out: Vec<(&str, usize)> = vec![];
    for start in memchr::memmem::find_iter(d, SQUAD) {
        let Some(len) = start.checked_sub(4).and_then(|at| number(d, at)) else { continue };
        if len > 200 {
            continue;
        }
        let at = start + len as usize;
        let Some(path) = d.get(start..at) else { continue };
        let last = path.rsplit(|c| *c == b'\\').next().unwrap_or(path);
        let Some((_, name)) = NAMES.iter().find(|x| x.0.as_bytes() == last) else { continue };
        if out.iter().all(|x| x.0 != *name) && squad(d, at).is_some() {
            out.push((name, at));
        }
    }
    out
}

fn squad(d: &[u8], at: usize) -> Option<()> {
    let experience = f32::from_bits(number(d, at)?);
    let slots = at + if version(d)? == FIRST { 21 } else { 25 };
    let small = (0..4).all(|i| number(d, at + 5 + i * 4).is_some_and(|n| n <= 100));
    let ok = (0.0..1e6).contains(&experience) && *d.get(at + 4)? == 1 && small && number(d, slots)? == SLOTS;
    ok.then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(version: u32) -> Vec<u8> {
        let mut d = vec![0; 4];
        d.extend(version.to_le_bytes());
        d.extend([0; 8]);
        for (squad, experience) in [("troops\\sm_force_commander", 9966.5f32), ("vehicles\\sm_dreadnought_davian", 0.0)] {
            let name = [SQUAD, squad.as_bytes()].concat();
            d.extend((name.len() as u32).to_le_bytes());
            d.extend(name);
            d.extend(experience.to_le_bytes());
            d.push(1);
            let corruption: &[u32] = if version == FIRST { &[] } else { &[8] };
            for n in [&[3, 20, 8, 0], corruption, &[SLOTS, 1]].concat() {
                d.extend(n.to_le_bytes());
            }
        }
        let tail = if version == FIRST { 368 } else { 12 };
        let size = d.len() as u32;
        d.resize(d.len() + tail, 0);
        d[..4].copy_from_slice(&size.to_le_bytes());
        d
    }

    #[test]
    fn traits_change_in_place() {
        let d = save(CHAOS_RISING);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Squads/Force Commander/Strength").unwrap(), 20);
        assert_eq!(doc.view.pointer("/Squads/Force Commander/Corruption").unwrap(), 8);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Squads/Force Commander/Corruption", 0.into()).unwrap();
        doc.set("/Squads/Davian Thule/Will", 9.into()).unwrap();
        assert!(doc.set("/Squads/Davian Thule/Will", 31.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        assert_eq!(parse(&out).unwrap().view.pointer("/Squads/Davian Thule/Will").unwrap(), 9);
    }

    #[test]
    fn the_first_game_has_no_corruption() {
        let doc = parse(&save(FIRST)).unwrap();
        assert!(doc.view.pointer("/Squads/Force Commander/Corruption").is_none());
        assert_eq!(doc.view.pointer("/Squads/Davian Thule/Experience").unwrap(), 0);
    }

    #[test]
    fn cut_files_are_refused() {
        let d = save(FIRST);
        for n in 0..d.len() {
            assert!(!looks(&d[..n]));
            let _ = parse(&d[..n]);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(FIRST), 30);
    }
}
