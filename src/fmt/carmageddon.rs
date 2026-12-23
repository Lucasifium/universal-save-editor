//! Carmageddon saves (`SAVE0` to `SAVE7`, also the Splat Pack): one fixed table. The races and
//! opponents stand low byte first, everything after them high byte first, and the sum at the end
//! is taken, and kept, as if all of it stood low byte first. Layout and sum from dethrace.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Carmageddon save";

const SIZE: usize = 948;
const TURNED: usize = 652;
const SUM: usize = SIZE - 4;
const VERSION: u32 = 6;
/// The counter in the game has six figures.
const MOST_CREDITS: i64 = 999_999;
const RACES: usize = 100;

fn turned(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn sum(d: &[u8]) -> u32 {
    let tail = d[TURNED..SUM].chunks_exact(4).flat_map(|c| c.iter().rev());
    d[..TURNED].iter().chain(tail).fold(0, |sum, x| {
        let next = u32::from(x ^ 0xbd).wrapping_add(sum);
        sum ^ next << 25 ^ next >> 7
    })
}

fn seal(d: &mut Vec<u8>) {
    let sum = sum(d);
    d[SUM..].copy_from_slice(&sum.to_le_bytes());
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && turned(d, SUM - 4) == Some(VERSION) && d[SUM..] == sum(d).to_le_bytes()
}

fn text(d: &[u8]) -> String {
    d.split(|c| *c == 0).next().unwrap_or_default().iter().map(|c| *c as char).collect()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| "This save has a layout that is not known yet.".into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let mut b = Builder::new(d);
    b.big_endian = true;
    b.info(&["Career", tx("Save")], text(&d[..16]));
    let who = if turned(d, 924)? == 0 { 32 } else { 46 };
    b.info(&["Career", tx("Driver")], text(&d[who..who + 14]));
    b.ranged(&["Career", tx("Credits")], 652, Kind::U32, 0, MOST_CREDITS);
    b.ranged(&["Career", tx("Rank")], 656, Kind::U32, 1, 99);
    b.info(&["Career", tx("Cars owned")], turned(d, 668)?);
    let done = d[60..60 + RACES * 4].chunks_exact(4).filter(|c| c.iter().any(|x| *x != 0)).count();
    b.info(&["Career", tx("Races finished")], done);
    for (i, label) in [tx("Armor"), tx("Power"), tx("Offensive")].into_iter().enumerate() {
        b.ranged(&["Upgrades", label], 928 + i * 4, Kind::U32, 0, 5);
    }
    (!b.is_empty()).then(|| b.finish(KIND, Checksum::Custom(seal)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_rank_and_upgrades_change_and_the_sum_follows() {
        let mut d = vec![0; SIZE];
        d[..4].copy_from_slice(b"FIRE");
        d[32..35].copy_from_slice(b"MAX");
        d[60] = 1;
        for (at, n) in [(652, 5_000u32), (656, 80), (668, 1), (SUM - 4, VERSION)] {
            d[at..at + 4].copy_from_slice(&n.to_be_bytes());
        }
        assert!(!looks(&d));
        seal(&mut d);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Career"]["Driver"], "MAX");
        doc.set("/Career/Credits", 750_000.into()).unwrap();
        doc.set("/Career/Rank", 1.into()).unwrap();
        doc.set("/Upgrades/Armor", 5.into()).unwrap();
        assert!(doc.set("/Upgrades/Power", 6.into()).is_err());
        assert!(doc.set("/Career/Rank", 0.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(turned(&out, 652), Some(750_000));
        assert_eq!(parse(&out).unwrap().view["Upgrades"]["Armor"], 5);
    }
}
