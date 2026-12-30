//! The King of Fighters XIII `PROGRESS.BIN`: a table of named numbers, each a 20-byte name and its
//! value, XORed with a short repeating key.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "The King of Fighters XIII progress";
const KEY: &[u8; 8] = b"dgrswfb!";
const LEN: usize = 77_824;
const ROW: usize = 24;
const NAME: usize = 20;
/// The highest in public saves.
const MOST: i64 = 4_595_300;

/// Totals, by the name the save uses.
const TOTALS: [(&str, &str); 14] = [
    ("PerfectWin", "Perfect wins"),
    ("StraightWin", "Straight wins"),
    ("SkillHit", "Special move hits"),
    ("SuperSkillHit", "Desperation move hits"),
    ("SuperSkillFinish", "Desperation move finishes"),
    ("EXSkillHit", "EX special move hits"),
    ("EXSuperSkillHit", "EX desperation move hits"),
    ("NEOMAXHit", "NEOMAX hits"),
    ("NEOMAXFinish", "NEOMAX finishes"),
    ("DriveCancel", "Drive cancels"),
    ("SuperCancel", "Super cancels"),
    ("HDCancel", "HD cancels"),
    ("MAXCancel", "MAX cancels"),
    ("SuccessTargetAction", "Target actions done"),
];

fn xor(d: &[u8]) -> Vec<u8> {
    d.iter().zip(KEY.iter().cycle()).map(|(b, k)| b ^ k).collect()
}

/// Where the value called `name` is.
fn find(d: &[u8], name: &str) -> Option<usize> {
    let row = d.chunks_exact(ROW).position(|r| r[..NAME].strip_prefix(name.as_bytes()).is_some_and(|rest| rest.iter().all(|b| *b == 0)))?;
    Some(row * ROW + NAME)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && xor(&d[..ROW * 2]).starts_with(b"CreateCustomize_") && {
        let d = xor(d);
        find(&d, "UnlockChar").is_some() && find(&d, "PerfectWin").is_some()
    }
}

pub fn parse(outer: &[u8]) -> Result<TreeDoc, String> {
    looks(outer).then_some(()).ok_or(ODD)?;
    let d = xor(outer);
    let mut b = Builder::new(&d);
    if let Some(at) = find(&d, "UnlockChar").filter(|at| le32(&d, *at) < 4) {
        b.tick(&["Hidden characters", "Billy Kane", tx("Unlocked")], at, Kind::U32, 0);
        b.tick(&["Hidden characters", "Saiki", tx("Unlocked")], at, Kind::U32, 1);
    }
    for (code, name) in TOTALS {
        if let Some(at) = find(&d, code) {
            b.ranged(&["Records", tx(name)], at, Kind::U32, 0, MOST.max(le32(&d, at).into()));
        }
    }
    for i in 0..10 {
        if let Some(at) = find(&d, &format!("ScoreRankScore_{i}")) {
            b.ranged(&["Best scores", &(i + 1).to_string(), tx("Score")], at, Kind::U32, 0, MOST.max(le32(&d, at).into()));
        }
    }
    b.inside(outer, |_, d| xor(d));
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![];
        for (name, v) in [("CreateCustomize_0", 0u32), ("PerfectWin", 393), ("UnlockChar", 1), ("ScoreRankScore_0", 4_595_300), ("ScoreRankScore_1", 9)] {
            let mut row = name.as_bytes().to_vec();
            row.resize(NAME, 0);
            row.extend(v.to_le_bytes());
            d.extend(row);
        }
        d.resize(LEN, 0);
        xor(&d)
    }

    #[test]
    fn values_by_name() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Records"]["Perfect wins"], 393);
        assert_eq!(doc.view["Hidden characters"], serde_json::json!({"Billy Kane": {"Unlocked": true}, "Saiki": {"Unlocked": false}}));
        doc.set("/Hidden characters/Saiki/Unlocked", true.into()).unwrap();
        doc.set("/Best scores/2/Score", MOST.into()).unwrap();
        assert!(doc.set("/Best scores/2/Score", (MOST + 1).into()).is_err());
        let out = xor(&doc.to_bytes().unwrap());
        assert_eq!(le32(&out, find(&out, "UnlockChar").unwrap()), 3);
        assert_eq!(le32(&out, find(&out, "ScoreRankScore_1").unwrap()), MOST as u32);
        assert!(!looks(&vec![0; LEN]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("PROGRESS.BIN", &sample(), 30);
    }
}
