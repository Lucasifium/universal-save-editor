//! Delta Force and the NovaLogic shooters after it: the missions each player has finished.
//!
//! - Delta Force (`playerNN.ply`): one player, a 32-bit yes or no for each mission of five campaigns.
//! - Land Warrior and Task Force Dagger (`dflwplyr.sav`, `plyr.sav`): five players of a fixed size,
//!   a 32-bit yes or no for each mission of the campaign.
//! - Black Hawk Down (`dfvplr.sav`): five players, 64 bytes for each mission played (campaign,
//!   mission, tries, failures, then the best result).
//! - Xtreme and Xtreme 2 (`player.sav`): five players, one byte for each mission.

use super::bytes::le32_or_0;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const FIRST: &str = "Delta Force save";
pub const LAND_WARRIOR: &str = "Delta Force: Land Warrior save";
pub const TASK_FORCE_DAGGER: &str = "Delta Force: Task Force Dagger save";
pub const BLACK_HAWK_DOWN: &str = "Delta Force: Black Hawk Down save";
pub const XTREME: &str = "Delta Force: Xtreme save";
pub const XTREME_2: &str = "Delta Force: Xtreme 2 save";

/// Where each campaign of the first game starts, and how many missions it has.
const CAMPAIGNS: [(usize, usize); 5] = [(0x74, 6), (0xB8, 6), (0xFC, 8), (0x140, 10), (0x184, 10)];
/// The missions of Black Hawk Down and of the two campaigns of Team Sabre.
const HAWK: [usize; 3] = [16, 5, 6];
const HAWK_RECORD: usize = 0x40;
const PLAYERS: [&str; 5] = ["Player 1", "Player 2", "Player 3", "Player 4", "Player 5"];

fn kind(d: &[u8]) -> Option<&'static str> {
    let fpbc = d.starts_with(b"FPBC");
    match (d.len(), le32_or_0(d, 4)) {
        (2704, _) if d.starts_with(b"PLY\x1b") => Some(FIRST),
        (10336, 10) if fpbc => Some(LAND_WARRIOR),
        (10556, 11) if fpbc => Some(TASK_FORCE_DAGGER),
        (129_764, _) if d.starts_with(b"FPBC0133") => Some(BLACK_HAWK_DOWN),
        (77_000..=78_000, _) if d.starts_with(b"XXFD") && players(d, XTREME_PLAYER).is_some() => Some(XTREME),
        (77_000..=78_000, _) if d.starts_with(b"2XFD") && players(d, XTREME_PLAYER).is_some() => Some(XTREME_2),
        _ => None,
    }
}

/// The part of a player that holds the missions, up to the last one.
const XTREME_PLAYER: usize = 0x40 + 3 * 0x20;
const HAWK_PLAYER: usize = 0xD4 + (HAWK[0] + HAWK[1] + HAWK[2]) * HAWK_RECORD;

/// Where the five players start: each with the version in the file's head.
fn players(d: &[u8], record: usize) -> Option<[usize; 5]> {
    let version = d.get(4..8).filter(|v| v.iter().all(u8::is_ascii_digit))?;
    let second = d.get(0x14..d.len() / 4)?.windows(4).position(|w| w == version)? + 0x14;
    let starts = std::array::from_fn(|i| 0x10 + i * (second - 0x10));
    let whole = starts[4] + record <= d.len();
    (whole && starts.iter().all(|&s| d.get(s..s + 4) == Some(version))).then_some(starts)
}

pub fn looks(d: &[u8]) -> bool {
    kind(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let kind = kind(d).ok_or(problem!(OtherFile, "not a Delta Force save"))?;
    let mut b = Builder::new(d);
    match kind {
        FIRST => {
            b.info(&["Players", "Player 1", "Name"], text(&d[4..0x14]));
            for (c, &(at, missions)) in CAMPAIGNS.iter().enumerate() {
                for m in 0..missions {
                    b.tick(&["Missions", &title(c, m), "Finished"], at + m * 4, Kind::U32, 0);
                }
            }
        }
        LAND_WARRIOR | TASK_FORCE_DAGGER => {
            let (size, missions) = if kind == LAND_WARRIOR { (0x810, 19) } else { (0x83C, 25) };
            for (i, player) in PLAYERS.iter().enumerate() {
                let at = 8 + i * size;
                if named(&mut b, player, &d[at + 4..at + 0x14]) {
                    for m in 0..missions {
                        b.tick(&["Missions", &row(player, format!("Mission {}", m + 1)), "Finished"], at + 0x34 + m * 4, Kind::U32, 0);
                    }
                }
            }
        }
        BLACK_HAWK_DOWN => {
            for (player, at) in PLAYERS.iter().zip(players(d, HAWK_PLAYER).ok_or(problem!(Damaged))?) {
                if named(&mut b, player, &d[at + 4..at + 0x14]) {
                    black_hawk_down(&mut b, d, player, at + 0xD4);
                }
            }
        }
        _ => {
            for (player, at) in PLAYERS.iter().zip(players(d, XTREME_PLAYER).ok_or(problem!(Damaged))?) {
                if named(&mut b, player, &d[at + 4..at + 0x14]) {
                    let known = if kind == XTREME { [7, 5, 8] } else { [5, 5, 0] };
                    for (c, known) in known.into_iter().enumerate() {
                        let first = at + 0x40 + c * 0x20;
                        for m in 0..known {
                            b.tick(&["Missions", &row(player, title(c, m)), "Finished"], first + m, Kind::U8, 0);
                        }
                    }
                }
            }
        }
    }
    if b.is_empty() {
        return Err(problem!(NoPlayer, "no player in this save").into());
    }
    let post = (kind == BLACK_HAWK_DOWN).then_some(set_records as super::fields::Post);
    Ok(b.finish_with(kind, Checksum::None, post))
}

fn text(d: &[u8]) -> String {
    String::from_utf8_lossy(d.split(|c| *c == 0).next().unwrap_or_default()).into_owned()
}

/// The other players of a file have their number in front of their missions.
fn row(player: &str, mission: String) -> String {
    if player == PLAYERS[0] {
        mission
    } else {
        format!("{player}: {mission}")
    }
}

fn title(campaign: usize, mission: usize) -> String {
    format!("Campaign {}, mission {}", campaign + 1, mission + 1)
}

/// Shows the player's name; false for a place that isn't used.
fn named(b: &mut Builder, player: &str, name: &[u8]) -> bool {
    let name = text(name);
    let used = !name.is_empty() && name != "(Empty)";
    if used {
        b.info(&["Players", player, "Name"], name);
    }
    used
}

/// A mission that was finished has a record, with fewer failures than tries. The campaigns of
/// Team Sabre are listed once one of their missions has been played.
fn black_hawk_down(b: &mut Builder, d: &[u8], player: &str, start: usize) {
    let mut at = start;
    for (c, missions) in HAWK.into_iter().enumerate() {
        let records: Vec<usize> = (0..missions).map(|m| at + m * HAWK_RECORD).collect();
        at += missions * HAWK_RECORD;
        if c > 0 && records.iter().all(|&r| d[r] == 0) {
            continue;
        }
        for (m, r) in records.into_iter().enumerate() {
            b.choose_at(&["Missions", &row(player, title(c, m)), "Finished"], d[r] != 0 && d[r + 2] > d[r + 3], format!("{r} {} {}", c + 1, m + 1));
        }
    }
}

/// Adds the record of a finished mission, or empties it.
fn set_records(d: &mut Vec<u8>, edits: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, value) in edits {
        let mut parts = tag.split(' ').filter_map(|p| p.parse::<usize>().ok());
        let (Some(at), Some(campaign), Some(mission)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let record = d.get_mut(at..at + HAWK_RECORD).ok_or(problem!(Damaged))?;
        if value == "true" {
            // Tries stay above failures.
            let failures = record[3].min(u8::MAX - 1);
            record[..4].copy_from_slice(&[campaign as u8, mission as u8, failures + 1, failures]);
        } else {
            // Tried, and never finished.
            record[2] = record[3];
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fmt::bytes::put32;

    pub fn first() -> Vec<u8> {
        let mut d = vec![0; 2704];
        d[..4].copy_from_slice(b"PLY\x1b");
        d[4..10].copy_from_slice(b"Player");
        d[0x74] = 1;
        d
    }

    pub fn dagger() -> Vec<u8> {
        let mut d = vec![0; 10556];
        d[..4].copy_from_slice(b"FPBC");
        d[4] = 11;
        d[12..18].copy_from_slice(b"Player");
        put32(&mut d, 8 + 0x34, 1);
        d
    }

    /// Five players of this size after the version, the first with a name.
    fn five(head: &[u8; 8], len: usize, size: usize) -> Vec<u8> {
        let mut d = vec![0; len];
        d[..8].copy_from_slice(head);
        for i in 0..5 {
            d[0x10 + i * size..][..4].copy_from_slice(&head[4..]);
            d[0x14 + i * size..][..7].copy_from_slice(if i == 0 { b"Player\0" } else { b"(Empty)" });
        }
        d
    }

    pub fn hawk() -> Vec<u8> {
        let mut d = five(b"FPBC0133", 129_764, 0x655C);
        d[0xE4..0xE8].copy_from_slice(&[1, 1, 4, 0]);
        d
    }

    pub fn xtreme(two: bool) -> Vec<u8> {
        let mut d = five(if two { b"2XFD0208" } else { b"XXFD0198" }, 77_424, 0x3C78);
        d[0x50] = 1;
        d
    }

    fn finish(d: &[u8], kind: &str, mission: &str) -> Vec<u8> {
        let mut doc = parse(d).unwrap();
        assert_eq!(doc.kind_name, kind);
        assert_eq!(doc.to_bytes().unwrap(), d);
        let path = format!("/Missions/{mission}/Finished");
        assert_eq!(doc.view.pointer(&path), Some(&false.into()));
        doc.set(&path, true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        out
    }

    #[test]
    fn missions_are_finished_in_every_game() {
        assert_eq!(finish(&first(), FIRST, "Campaign 5, mission 10")[0x184 + 36], 1);
        assert_eq!(finish(&dagger(), TASK_FORCE_DAGGER, "Mission 25")[8 + 0x34 + 96], 1);
        assert_eq!(finish(&hawk(), BLACK_HAWK_DOWN, "Campaign 1, mission 16")[0xE4 + 15 * 64..][..4], [1, 16, 1, 0]);
        assert_eq!(finish(&xtreme(false), XTREME, "Campaign 3, mission 8")[0x97], 1);
        assert_eq!(finish(&xtreme(true), XTREME_2, "Campaign 2, mission 5")[0x74], 1);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &hawk(), 30);
    }
}
