//! F.E.A.R. 3 (`User.profile`): 66,480 bytes with no checksum. The rank reached and the points
//! towards it stand after the name of the character class, `Assault`.

use super::bytes::le32_or_0;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "F.E.A.R. 3 profile";
const SIZE: usize = 66_480;
const CLASS: usize = 0x38;
const RANK: usize = 0x48;
const POINTS: usize = 0x4C;
const RANKS: i64 = 20;
const MOST_POINTS: i64 = 9_999_999;

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d[CLASS..].starts_with(b"Assault\0") && i64::from(d[RANK]) <= RANKS && i64::from(le32_or_0(d, POINTS)) <= MOST_POINTS
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a F.E.A.R. 3 profile".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Player", "Rank"], RANK, Kind::U8, 0, RANKS);
    b.ranged(&["Player", "Points"], POINTS, Kind::U32, 0, MOST_POINTS);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[CLASS..CLASS + 7].copy_from_slice(b"Assault");
        d[RANK] = 4;
        crate::fmt::bytes::put32(&mut d, POINTS, 110_790);
        d
    }

    #[test]
    fn rank_and_points_round_trip() {
        let mut doc = parse(&sample()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), sample());
        doc.set("/Player/Rank", 20.into()).unwrap();
        doc.set("/Player/Points", 5_185_800.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        assert!(!looks(&vec![0; SIZE]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("User.profile", &sample(), 30);
    }
}
