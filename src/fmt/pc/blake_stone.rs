//! Blake Stone: Aliens of Gold saves (`SAVEGAMn.BS6`): a row of parts that each start with a
//! four-letter tag and a length. HEAD holds the state of the game and then the state of the levels,
//! each packed with LZHUF behind its length. The layout follows the game's released source.

use super::super::bytes::{le16, size16_at, size_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::{lzhuf, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Blake Stone: Aliens of Gold save";
const AHEAD: usize = 30;
const STATE: usize = 708;
const DIFFICULTY: usize = 8;
const LEVEL: usize = 10;
const SCORE: usize = 22;
const LIVES: usize = 32;
const HEALTH: usize = 34;
const AMMO: usize = 44;
/// One bit for each weapon, then the weapon in hand and the one chosen last.
const WEAPONS: usize = 48;
const GUNS: [&str; 5] = ["Auto charge pistol", "Slow fire protector", "Rapid assault weapon", "Dual neutron disruptor", "Plasma discharge unit"];

/// Where a part starts, after its tag and length, and how long it is.
fn part(d: &[u8], tag: &[u8; 4]) -> Option<(usize, usize)> {
    let mut at = 0;
    while at + 8 <= d.len() {
        let n = size_at(d, at + 4)?;
        if d[at..].starts_with(tag) {
            return (n <= d.len() - at - 8).then_some((at + 8, n));
        }
        at = at.checked_add(8)?.checked_add(n)?;
    }
    None
}

fn state(d: &[u8]) -> Option<Vec<u8>> {
    let (at, n) = part(d, b"HEAD")?;
    let packed = size16_at(d, at)?;
    // The game can leave out the last bits and reads zeros in their place.
    let full = [d.get(at + 2..at + 2 + packed).filter(|_| packed + 2 <= n)?, &[0; 8]].concat();
    let s = lzhuf::unpack(&full, AHEAD, STATE);
    let owned = |gun: u8| gun < 8 && s[WEAPONS] >> gun & 1 == 1;
    (s.len() == STATE && le16(&s, DIFFICULTY) < 4 && le16(&s, LEVEL) < 25 && le16(&s, LIVES) < 10 && le16(&s, HEALTH) <= 100 && le16(&s, AMMO) <= 100 && owned(s[WEAPONS + 1]) && owned(s[WEAPONS + 2])).then_some(s)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"INFO") && memchr::memmem::find(&d[..d.len().min(300)], b"Blake Stone: Aliens Of Gold").is_some() && state(d).is_some()
}

fn put(file: &[u8], state: &[u8]) -> Vec<u8> {
    let Some((at, n)) = part(file, b"HEAD") else { return vec![] };
    let packed = lzhuf::pack(state, AHEAD);
    let levels = &file[at + 2 + usize::from(le16(file, at))..at + n];
    let head = [&(packed.len() as u16).to_le_bytes()[..], &packed, levels].concat();
    [&file[..at - 4], &(head.len() as u32).to_le_bytes(), &head, &file[at + n..]].concat()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let s = state(d).ok_or(ODD)?;
    let mut b = Builder::new(&s);
    if let Some(name) = part(d, b"DESC").and_then(|(at, n)| super::dos_text(&d[at..at + n])) {
        b.info(&["Player", tx("Save name")], name);
    }
    b.info(&["Player", tx("Floor")], le16(&s, LEVEL));
    b.info(&["Player", "Difficulty"], le16(&s, DIFFICULTY) + 1);
    b.info(&["Player", tx("Score")], super::super::bytes::le32(&s, SCORE));
    b.ranged(&["Player", tx("Lives")], LIVES, Kind::U16, 0, 4.max(le16(&s, LIVES).into()));
    b.ranged(&["Player", tx("Health")], HEALTH, Kind::U16, 1, 100);
    b.ranged(&["Player", tx("Ammo")], AMMO, Kind::U16, 0, 100);
    for (i, gun) in (0..).zip(GUNS) {
        // The first one is never lost, and the one in hand has to stay.
        if i != 0 && s[WEAPONS + 1] != i && s[WEAPONS + 2] != i {
            b.tick(&["Weapons", gun], WEAPONS, Kind::U8, i.into());
        } else {
            b.info(&["Weapons", gun], true);
        }
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut s = vec![0; STATE];
        for (at, v) in [(DIFFICULTY, 2), (LEVEL, 9), (LIVES, 3), (HEALTH, 45), (AMMO, 70), (WEAPONS, 0x07), (WEAPONS + 1, 1), (WEAPONS + 2, 1)] {
            s[at] = v;
        }
        let packed = lzhuf::pack(&s, AHEAD);
        let part = |tag: &str, d: &[u8]| [tag.as_bytes(), &(d.len() as u32).to_le_bytes(), d].concat();
        let head = [&(packed.len() as u16).to_le_bytes()[..], &packed, b"\x02\0ab"].concat();
        [part("INFO", b"    Blake Stone: Aliens Of Gold\n"), part("DESC", b"LEVEL 9\0"), part("HEAD", &head), part("LV09", b"the level")].concat()
    }

    #[test]
    fn health_and_weapons() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Player"]["Health"], &doc.view["Player"]["Save name"]), (&45.into(), &"LEVEL 9".into()));
        assert!(!doc.editable.contains_key("/Weapons/Slow fire protector"));
        doc.set("/Player/Health", 100.into()).unwrap();
        doc.set("/Weapons/Plasma discharge unit", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap().view;
        assert_eq!((&again["Player"]["Health"], &again["Player"]["Ammo"], &again["Weapons"]["Plasma discharge unit"]), (&100.into(), &70.into(), &true.into()));
        assert!(out.ends_with(b"\x02\0abLV09\x09\0\0\0the level"));
        for n in 0..d.len() - 20 {
            assert!(!looks(&d[..n]));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVEGAM0.BS6", &sample(), 30);
    }
}
