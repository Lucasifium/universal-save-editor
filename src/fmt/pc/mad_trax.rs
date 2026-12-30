//! Mad Trax leagues (`League\<name>.lea`): the points of the eight drivers.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Mad Trax league";
const LEN: usize = 1_072;
const DRIVERS: usize = 8;
const FIRST: usize = 4;
const RECORD: usize = 0x58;
/// The driver's name, then the vehicle.
const TEXT: usize = 32;
const NUMBER: usize = 0x40;
const POINTS: usize = 0x44;
/// The highest in public saves.
const MOST_POINTS: i64 = 219;

fn text(d: &[u8], at: usize) -> Option<&str> {
    let t = &d[at..at + TEXT];
    let end = t.iter().position(|b| *b == 0).filter(|n| *n > 0)?;
    (t[..end].iter().all(|b| (b' '..=b'~').contains(b))).then(|| std::str::from_utf8(&t[..end]).ok())?
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN
        && le32(d, 0) as usize == DRIVERS
        && (0..DRIVERS).all(|i| {
            let at = FIRST + i * RECORD;
            le32(d, at + NUMBER) as usize == i && text(d, at).is_some() && text(d, at + TEXT).is_some() && le32(d, at + POINTS) < 1_000_000
        })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    for i in 0..DRIVERS {
        let at = FIRST + i * RECORD;
        let row = (i + 1).to_string();
        b.info(&["Drivers", &row, tx("Name")], text(d, at).unwrap_or(""));
        let now = i64::from(le32(d, at + POINTS));
        b.ranged(&["Drivers", &row, tx("Points")], at + POINTS, Kind::U32, 0, MOST_POINTS.max(now));
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        d[0] = DRIVERS as u8;
        for i in 0..DRIVERS {
            let at = FIRST + i * RECORD;
            d[at..at + 6].copy_from_slice(b"Driver");
            d[at + TEXT..at + TEXT + 4].copy_from_slice(b"zz10");
            d[at + NUMBER] = i as u8;
            d[at + POINTS] = 100 + i as u8;
        }
        d
    }

    #[test]
    fn points() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Drivers"]["1"]["Name"], &doc.view["Drivers"]["8"]["Points"]), (&"Driver".into(), &107.into()));
        doc.set("/Drivers/8/Points", 200.into()).unwrap();
        assert!(doc.set("/Drivers/8/Points", (MOST_POINTS + 1).into()).is_err());
        assert_eq!(le32(&doc.to_bytes().unwrap(), FIRST + 7 * RECORD + POINTS), 200);
        assert!(!looks(&vec![0; LEN]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Player.lea", &sample(), 30);
    }
}
