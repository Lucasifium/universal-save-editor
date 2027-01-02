//! Sudden Strike 4's `profile.savegame`: the fields of the profile by name and type, then the
//! values. The missions come last, one record of nine fields each.

use super::super::fields::{Builder, Checksum, Kind};
use super::super::find_bytes;
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Sudden Strike 4 profile";
/// The list of missions before what it holds is described: its type, one dimension, how many
/// there are and the type of a mission.
const LIST: usize = 16;
const MISSION: &[u8] = b"\x57MissionProgress, Assembly-CSharp";
/// The last field of a mission, and its type.
const LAST: &[u8] = b"\x04star\x03\0\0\0";
/// The type, best general, best score, four ticks, a list, the silver star and the stars.
const RECORD: usize = 28;
const SCORE: usize = 8;
const STARS: usize = 24;
const MOST_STARS: i64 = 3;
const MOST_MISSIONS: u32 = 200;

pub fn looks(d: &[u8]) -> bool {
    d.get(8..35) == Some(b"\x62PlayerProfile+ProfileState")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| ODD.into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let about = find_bytes(d, MISSION)?;
    let mut w = Walk { d, at: about.checked_sub(LIST)? };
    w.take(8)?;
    let n = w.u32().filter(|n| *n <= MOST_MISSIONS)?;
    let kind = w.u32()?;
    w.at = about + find_bytes(&d[about..], LAST)? + LAST.len();
    w.take(n as usize * 4)?;
    // The other lists of the profile stand before the missions.
    let mut next = w.u32()?;
    while next != kind {
        let (one, len) = (w.u32()?, w.u32()?);
        w.u32()?;
        w.take((one == 1).then_some(len as usize)?.checked_mul(4)?)?;
        next = w.u32()?;
    }
    w.at -= 4;
    let mut b = Builder::new(d);
    for i in 1..=n {
        let at = w.at;
        let mut record = Walk::new(w.take(RECORD)?);
        if record.u32()? != kind {
            return None;
        }
        record.at = SCORE;
        let score = record.u32()?;
        record.at = STARS;
        let stars = i64::from(record.u32()?);
        let name = format!("{i:02}");
        b.ranged(&["Missions", &name, tx("Stars")], at + STARS, Kind::I32, 0, MOST_STARS.max(stars));
        b.info(&["Missions", &name, tx("Best score")], score);
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let ints = |all: &[u32]| all.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let mut d = [&[0; 8][..], b"\x62PlayerProfile+ProfileState, Assembly-CSharp\0"].concat();
        d.extend(ints(&[7, 1, 2, 11]));
        d.extend([MISSION, b", Version=0.0.0.0", LAST].concat());
        d.extend(ints(&[5, 6, 9, 1, 3, 5, 0, 0, 0, 1, 1, 2, 3, 1, 0]));
        for (score, stars) in [(12_954, 2), (0, 0)] {
            d.extend(ints(&[11, 0, score, 0x0100_0000, 38, 0, stars]));
        }
        d.extend(ints(&[12, 1, 3, 4]));
        d.extend([1, 0, 0]);
        d
    }

    #[test]
    fn stars_of_each_mission() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Missions"]["01"]["Best score"], &doc.view["Missions"]["02"]["Stars"]), (&12_954.into(), &0.into()));
        doc.set("/Missions/01/Stars", 3.into()).unwrap();
        assert!(doc.set("/Missions/02/Stars", 4.into()).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Missions"]["01"]["Stars"], 3);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("profile.savegame", &sample(), 30);
    }
}
