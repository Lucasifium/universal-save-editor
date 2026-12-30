//! The team files of Worms 2 (`W2TEAM.st1`), Worms Armageddon (`WG.WGT`) and Worms World Party
//! (`WG.WWP`). The first is a plain list of 412-byte teams. The other two have a short header, and
//! a team is longer when its gravestone is a picture of its own.
//!
//! The layouts are from Syroot.Worms by Syroot (MIT).

use super::super::bytes::{le32_or_0, put32, u32_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::tree::TreeDoc;

const KIND_2: &str = "Worms 2 teams";
const KIND_ARMAGEDDON: &str = "Worms Armageddon teams";
const KIND_PARTY: &str = "Worms World Party teams";

const TEAM_2: usize = 412;
const MOST_TEAMS_2: usize = 500;
const LEVEL_2: usize = 0x180;
const LOST_2: usize = 0x168;
const WON_2: usize = 0x16C;
const KILLS_2: usize = 0x178;
const DEATHS_2: usize = 0x17C;
const DIFFERENCE_2: usize = 0x190;
const PLAYED_2: usize = 0x194;
const POINTS_2: usize = 0x198;

const NAME: usize = 17;
/// The names of the team and its eight worms, the computer's level, the voice and the fanfare
/// stand in front of the number of the gravestone.
const GRAVE: usize = 9 * NAME + 1 + 33 + 33;
/// The name, colours and points of a gravestone of the team's own.
const GRAVE_PICTURE: usize = 32 + 1024 + 24 * 32;
/// From the special weapon to the missions.
const RESULTS: usize = 1 + 10 * 4;
/// The name, colours and points of the flag.
const FLAG: usize = 32 + 1024 + 20 * 17;
const SPECIALS: [&str; 8] = ["Flame Thrower", "Mole Bomb", "Old Woman", "Homing Pigeon", "Sheep Launcher", "Mad Cow", "Holy Hand Grenade", "Super Sheep"];
const ROWS: [&str; 10] = ["Games lost", "Deathmatches lost", "Games won", "Deathmatches won", "Games drawn", "Deathmatches drawn", "Kills", "Deathmatch kills", "Deaths", "Deathmatch deaths"];
const UNLOCKS: [(&str, u32); 14] = [
    ("Laser Sight", 0),
    ("Fast Walk", 1),
    ("Invisibility", 2),
    ("Low Gravity", 3),
    ("Jet Pack", 4),
    ("Grenade upgrade", 8),
    ("Shotgun upgrade", 9),
    ("Cluster upgrade", 10),
    ("Longbow upgrade", 11),
    ("Aqua Sheep", 12),
    ("God Worms", 16),
    ("Blood", 17),
    ("Sheep Heaven", 18),
    ("Indestructible landscape and The Full Wormage", 24),
];

/// The game, by its mark: where the teams start and how long the rest of one is after the results.
fn header(d: &[u8]) -> Option<(&'static str, usize, usize)> {
    let missions = |many: usize| many * 8;
    if d.starts_with(b"WGT\0") {
        Some((KIND_ARMAGEDDON, 11, missions(33) + FLAG + 1 + 6 * 4 + 10 * 4 + 6 + 10 + 7 * 4 + 1))
    } else if d.starts_with(b"WWP\0") {
        Some((KIND_PARTY, 848, missions(45) + FLAG + 2 + 35 * 4 + 46 + 1 + 7 * 4))
    } else {
        None
    }
}

/// Where each team starts and where its results are. The file ends with the last team.
fn teams(d: &[u8]) -> Option<Vec<(usize, usize)>> {
    let (_, mut at, rest) = header(d)?;
    let mut out = Vec::new();
    for _ in 0..*d.get(5)? {
        let picture = if *d.get(at + GRAVE)? as i8 >= 0 { 0 } else { GRAVE_PICTURE };
        let results = at + GRAVE + 1 + picture;
        out.push((at, results));
        at = results + RESULTS + rest;
    }
    (at == d.len()).then_some(out)
}

fn text(d: &[u8]) -> String {
    d.iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect()
}

fn is_name(d: &[u8]) -> bool {
    let end = d.iter().position(|c| *c == 0).unwrap_or(d.len());
    end > 0 && d[..end].iter().all(|c| *c >= b' ') && d[end..].iter().all(|c| *c == 0)
}

fn teams_2(d: &[u8]) -> bool {
    !d.is_empty()
        && d.len() % TEAM_2 == 0
        && d.len() / TEAM_2 <= MOST_TEAMS_2
        && d.chunks(TEAM_2).all(|t| {
            let n = |at| le32_or_0(t, at) as i32;
            is_name(&t[2..68]) && t[104..124].contains(&0) && (0..=100).contains(&n(LEVEL_2)) && n(DIFFERENCE_2) == n(KILLS_2).wrapping_sub(n(DEATHS_2)) && n(PLAYED_2) >= 0
        })
}

pub fn looks(d: &[u8]) -> bool {
    teams(d).is_some() || teams_2(d)
}

/// Worms 2 keeps kills less deaths, and the games played.
fn fix_2(d: &mut Vec<u8>, before: &[u8]) {
    for at in (0..d.len()).step_by(TEAM_2) {
        let was = |i: usize| le32_or_0(before, at + i) as i32;
        let now = |d: &[u8], i: usize| le32_or_0(d, at + i) as i32;
        let difference = now(d, KILLS_2).wrapping_sub(now(d, DEATHS_2));
        put32(d, at + DIFFERENCE_2, difference as u32);
        let more = i64::from(now(d, WON_2)) - i64::from(was(WON_2)) + i64::from(now(d, LOST_2)) - i64::from(was(LOST_2));
        let played = (i64::from(was(PLAYED_2)) + more).clamp(0, i32::MAX.into());
        put32(d, at + PLAYED_2, played as u32);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    let most = i64::from(i32::MAX);
    if let Some(teams) = teams(d) {
        let (kind, ..) = header(d).ok_or(ODD)?;
        if kind == KIND_ARMAGEDDON {
            for (name, bit) in UNLOCKS {
                b.tick(&["Unlocks", name], 6, Kind::U32, bit);
            }
        }
        for (i, (at, results)) in teams.into_iter().enumerate() {
            let row = format!("{:02}", i + 1);
            b.info(&["Teams", &row, "Team"], text(&d[at..at + NAME]));
            b.named(&["Teams", &row, "Special weapon"], results, Kind::U8, &SPECIALS);
            for (k, what) in ROWS.into_iter().enumerate() {
                b.ranged(&["Teams", &row, what], results + 1 + 4 * k, Kind::I32, 0, most);
            }
        }
        return if b.is_empty() { Err(ODD.into()) } else { Ok(b.finish(kind, Checksum::None)) };
    }
    if !teams_2(d) {
        return Err(ODD.into());
    }
    for (i, at) in (0..d.len()).step_by(TEAM_2).enumerate() {
        let row = format!("{:02}", i + 1);
        b.info(&["Teams", &row, "Team"], text(&d[at + 2..at + 68]));
        // The highest in public saves.
        let results = [("Games won", WON_2, 1), ("Games lost", LOST_2, 1), ("Kills", KILLS_2, 15), ("Deaths", DEATHS_2, 16), ("Points", POINTS_2, 69), ("Computer level", LEVEL_2, 100)];
        for (what, place, most) in results {
            let low = if place == POINTS_2 { i32::MIN.into() } else { 0 };
            b.ranged(&["Teams", &row, what], at + place, Kind::I32, low, most);
        }
        b.info(&["Teams", &row, "Games played"], u32_at(d, at + PLAYED_2).ok_or(ODD)?);
        for what in ["Games won", "Games lost"] {
            b.moves(&["Teams", &row, what]);
        }
    }
    Ok(b.finish(KIND_2, Checksum::Against(fix_2)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(d: &mut [u8], at: usize, text: &str) {
        d[at..at + text.len()].copy_from_slice(text.as_bytes());
    }

    /// Two teams, the second with a gravestone of its own.
    fn a_file(mark: &str) -> Vec<u8> {
        let mut d = mark.as_bytes().to_vec();
        d.extend([0, 4, 2]);
        let (_, first, rest) = header(&d).unwrap();
        d.resize(first, 0);
        d[6] = 3;
        for (name, picture) in [("Diggers", 0), ("Borers", GRAVE_PICTURE)] {
            let at = d.len();
            d.resize(at + GRAVE + 1 + picture + RESULTS + rest, 0);
            put(&mut d, at, name);
            d[at + GRAVE] = if picture == 0 { 4 } else { 0xFF };
            let results = at + GRAVE + 1 + picture;
            d[results] = 7;
            put32(&mut d, results + 9, 12);
        }
        d
    }

    #[test]
    fn unlocks_and_results_change() {
        for mark in ["WGT", "WWP"] {
            let d = a_file(mark);
            assert!(looks(&d) && !looks(&d[..d.len() - 1]));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.view["Unlocks"]["Fast Walk"].as_bool(), (mark == "WGT").then_some(true));
            assert_eq!(doc.view["Teams"]["02"]["Team"], "Borers");
            assert_eq!(doc.view["Teams"]["02"]["Special weapon"], "Super Sheep");
            assert_eq!(doc.view["Teams"]["02"]["Games won"], 12);
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Teams/02/Kills", 99.into()).unwrap();
            let again = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!((&again.view["Teams"]["02"]["Kills"], &again.view["Teams"]["01"]["Kills"]), (&99.into(), &0.into()));
            crate::edit_fuzz::edits_hold(mark, &d, 30);
        }
    }

    #[test]
    fn worms_2_counts_games_and_the_difference() {
        let mut d = vec![0; 2 * TEAM_2];
        put(&mut d, 2, "Diggers");
        put(&mut d, TEAM_2 + 2, "Borers");
        for (at, v) in [(WON_2, 3), (LOST_2, 1), (KILLS_2, 10), (DEATHS_2, 4), (DIFFERENCE_2, 6), (PLAYED_2, 4), (POINTS_2, 69)] {
            put32(&mut d, at, v);
        }
        assert!(looks(&d) && !looks(&d[1..]) && !looks(&vec![0; TEAM_2]));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Teams/01/Games won", 1.into()).unwrap();
        doc.set("/Teams/01/Deaths", 12.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((le32_or_0(&out, PLAYED_2), le32_or_0(&out, DIFFERENCE_2) as i32), (2, -2));
        crate::edit_fuzz::edits_hold(KIND_2, &d, 30);
    }
}
