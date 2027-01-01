//! Overcooked: Special Edition (Switch) `CampaignSave0` and the two of its expansions: a version, the
//! last level, how many levels there are, and room for 100 levels of seven bytes each: number,
//! state, best score and stars. There's no checksum.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Overcooked: Special Edition save";

const HEAD: usize = 3;
const LEVEL: usize = 7;
const LEVELS: usize = 100;
/// The best score of a level nobody finished.
const NO_SCORE: [u8; 4] = i32::MIN.to_le_bytes();

pub fn looks(d: &[u8]) -> bool {
    if d.len() != HEAD + LEVELS * LEVEL || d[0] != 1 || !(1..=LEVELS).contains(&usize::from(d[2])) {
        return false;
    }
    let (used, spare) = d[HEAD..].split_at(usize::from(d[2]) * LEVEL);
    spare.iter().all(|b| *b == 0) && used.chunks(LEVEL).enumerate().all(|(i, l)| usize::from(l[0]) == i && l[1] < 8 && l[6] < 4) && d[1..].iter().any(|b| *b > 7)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not an Overcooked: Special Edition save").into());
    }
    let mut b = Builder::new(d);
    for i in 0..usize::from(d[2]) {
        let (at, row) = (HEAD + i * LEVEL, format!("Level {}", i + 1));
        b.tick(&["Levels", &row, "Completed"], at + 1, Kind::U8, 0);
        if d[at + 2..at + 6] != NO_SCORE {
            // A score has no limit the game is known to keep to, so it is shown only.
            b.info(&["Levels", &row, "Best score"], i32::from_le_bytes([d[at + 2], d[at + 3], d[at + 4], d[at + 5]]));
        }
        b.ranged(&["Levels", &row, "Stars"], at + 6, Kind::U8, 0, 3);
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![1, 0xFF, 2, 0, 7];
        d.extend(194i32.to_le_bytes());
        d.extend([3, 1, 2]);
        d.extend(NO_SCORE);
        d.resize(HEAD + LEVELS * LEVEL, 0);
        d
    }

    #[test]
    fn a_level_gets_its_stars() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Levels"], serde_json::json!({"Level 1": {"Completed": true, "Best score": 194, "Stars": 3}, "Level 2": {"Completed": false, "Stars": 0}}));
        doc.set("/Levels/Level 2/Completed", true.into()).unwrap();
        doc.set("/Levels/Level 2/Stars", 2.into()).unwrap();
        assert!(doc.set("/Levels/Level 1/Stars", 4.into()).is_err());
        assert!(doc.view_and_editable().1.get("/Levels/Level 1/Best score").is_none());
        let new = doc.to_bytes().unwrap();
        assert_eq!(new.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        crate::edit_fuzz::edits_hold("overcooked", &d, 20);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(&[0; HEAD + LEVELS * LEVEL]));
        let mut d = sample();
        d[HEAD + LEVEL] = 5;
        assert!(!looks(&d));
    }
}
