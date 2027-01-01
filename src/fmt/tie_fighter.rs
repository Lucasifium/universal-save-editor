//! Star Wars: TIE Fighter pilots (`.TFR`): the pilot's record, 1,928 bytes, then the copy from
//! before the last mission. Places as described by the TIE Fighter Pilot Editor project.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "TIE Fighter pilot";
const SIZE: usize = 2 * 1928;
/// Training of craft the game does not fly, set to the same step in every pilot.
const TRAINING: usize = 97;
/// Eight places for each craft, of which the game uses four.
const SIMULATOR: usize = 520;
const BATTLES: usize = 617;
const MISSIONS: usize = 637;
const KILLS: usize = 1632;

const STATUS: [&str; 3] = ["Alive", "Captured", "Killed"];
const RANKS: [&str; 6] = ["Cadet", "Officer", "Lieutenant", "Captain", "Commander", "General"];
const LEVELS: [&str; 3] = ["Easy", "Medium", "Hard"];
const ORDERS: [&str; 10] = [
    "None", "First Initiate", "Second Circle", "Third Circle", "Fourth Circle", "Inner Circle", "Emperor's Hand", "Emperor's Eyes", "Emperor's Voice",
    "Emperor's Reach",
];
const PROGRESS: [&str; 4] = ["Closed", "Active", "Pending", "Done"];
const TOURS: [&str; 13] = [
    "Battle 1", "Battle 2", "Battle 3", "Battle 4", "Battle 5", "Battle 6", "Battle 7", "Battle 8", "Battle 9", "Battle 10", "Battle 11", "Battle 12", "Battle 13",
];
const CRAFT: [&str; 7] = ["TIE Fighter", "TIE Interceptor", "TIE Bomber", "TIE Advanced", "Assault Gunboat", "TIE Defender", "Missile Boat"];
/// The craft the record counts kills of, by place.
const TARGETS: [(usize, &str); 46] = [
    (0, "X-Wing"), (1, "Y-Wing"), (2, "A-Wing"), (3, "B-Wing"), (4, "TIE Fighter"), (5, "TIE Interceptor"), (6, "TIE Bomber"), (7, "TIE Advanced"),
    (8, "TIE Defender"), (11, "Missile Boat"), (12, "T-Wing"), (13, "Z-95 Headhunter"), (14, "R-41 Starchaser"), (15, "Assault Gunboat"), (16, "Shuttle"),
    (17, "Escort Shuttle"), (18, "System Patrol Craft"), (19, "Scout Craft"), (20, "Transport"), (21, "Assault Transport"), (22, "Escort Transport"),
    (23, "Tug"), (24, "Combat Utility Vehicle"), (29, "Heavy Lifter"), (31, "Freighter"), (32, "Cargo Ferry"), (33, "Modular Conveyor"),
    (34, "Container Transport"), (36, "Murrian Transport"), (37, "Corellian Transport"), (39, "Corvette"), (40, "Modified Corvette"),
    (41, "Nebulon-B Frigate"), (42, "Modified Frigate"), (43, "C-3 Passenger Liner"), (44, "Carrack Cruiser"), (45, "Strike Cruiser"),
    (46, "Escort Carrier"), (47, "Dreadnaught"), (48, "Calamari Cruiser"), (49, "Light Calamari Cruiser"), (50, "Interdictor Cruiser"),
    (51, "Victory-class Star Destroyer"), (52, "Imperial Star Destroyer"), (53, "Super Star Destroyer"), (65, "Research Facility"),
];

const RECORD: [(&str, usize); 7] =
    [("Kills", 1626), ("Captures", 1628), ("Lasers fired", 1908), ("Lasers hit", 1912), ("Warheads fired", 1920), ("Warheads hit", 1922), ("Craft lost", 1926)];

const SCORE_MOST: i64 = OPEN;

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE
        && [0, SIZE / 2].iter().all(|&half| {
            let d = &d[half..];
            d[0] == 0
                && d[1] < 3
                && d[2] < 6
                && d[3] < 3
                && d[10] < 10
                && d[BATTLES..BATTLES + 13].iter().all(|&s| s < 4)
                && d[MISSIONS..MISSIONS + 13].iter().all(|&m| m <= 8)
                && d[SIMULATOR..SIMULATOR + 56].iter().all(|&m| m <= 1)
                && d[7] < 0x80
                && (1..8).contains(&d[TRAINING])
                && d[TRAINING..TRAINING + 5].iter().all(|&t| t == d[TRAINING])
        })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a TIE Fighter pilot").into());
    }
    let mut b = Builder::new(d);
    b.named(&["Pilot", "Status"], 1, Kind::U8, &STATUS);
    b.named(&["Pilot", "Rank"], 2, Kind::U8, &RANKS);
    b.named(&["Pilot", "Secret Order"], 10, Kind::U8, &ORDERS);
    b.named(&["Pilot", "Difficulty"], 3, Kind::U8, &LEVELS);
    let score = i32::from_le_bytes(d[4..8].try_into().expect("four bytes"));
    b.ranged(&["Pilot", "Score"], 4, Kind::I32, 0, SCORE_MOST.max(score.into()));
    for (i, name) in TOURS.iter().enumerate() {
        b.named(&["Tour", name, "Progress"], BATTLES + i, Kind::U8, &PROGRESS);
        b.ranged(&["Tour", name, "Missions flown"], MISSIONS + i, Kind::U8, 0, 8);
    }
    for (i, craft) in CRAFT.iter().enumerate() {
        for (m, mission) in ["Mission 1", "Mission 2", "Mission 3", "Mission 4"].iter().enumerate() {
            b.tick(&["Simulator", craft, mission], SIMULATOR + 8 * i + m, Kind::U8, 0);
        }
    }
    for (name, at) in RECORD {
        b.field(&["Record", name], at, Kind::U16);
    }
    for (i, name) in TARGETS {
        b.field(&["Kills", name], KILLS + 2 * i, Kind::U16);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        for half in [0, SIZE / 2] {
            d[half + TRAINING..half + TRAINING + 5].fill(2);
        }
        d[2] = 2;
        d[3] = 1;
        d[4..8].copy_from_slice(&85_021u32.to_le_bytes());
        d[BATTLES] = 3;
        d[BATTLES + 1] = 1;
        d[MISSIONS] = 6;
        d[KILLS] = 12;
        d
    }

    #[test]
    fn rank_battles_and_kills_change() {
        let mut d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Pilot/Rank").unwrap(), "Lieutenant");
        assert_eq!(doc.view.pointer("/Tour/Battle 1/Progress").unwrap(), "Done");
        assert_eq!(doc.view.pointer("/Kills/X-Wing").unwrap(), 12);
        assert!(doc.set("/Tour/Battle 2/Missions flown", 9.into()).is_err());
        doc.set("/Pilot/Rank", "General".into()).unwrap();
        doc.set("/Pilot/Secret Order", "Emperor's Hand".into()).unwrap();
        doc.set("/Tour/Battle 13/Progress", "Active".into()).unwrap();
        doc.set("/Simulator/Missile Boat/Mission 4", true.into()).unwrap();
        d[2] = 5;
        d[10] = 6;
        d[BATTLES + 12] = 1;
        d[SIMULATOR + 51] = 1;
        assert_eq!(doc.to_bytes().unwrap(), d);
        d[BATTLES] = 4;
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
