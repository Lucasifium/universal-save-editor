//! River City Ransom: Underground's `savegame<n>.sav`, unpacked: the player in use, where they
//! are, then every character that can be played or met. The money is one amount, kept with each
//! character that has been played.

use super::super::fields::{unique, Builder, Checksum, Kind};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "River City Ransom: Underground save";
const VERSION: u32 = 9;
/// The highest of both in public saves.
const MOST_MONEY: i64 = 14_274;
const MOST_XP: i64 = 967_789;
const MOST_PEOPLE: u32 = 200;

struct Person<'a> {
    name: &'a str,
    health: u16,
    xp: (usize, u32),
    money: (usize, u32),
}

fn person<'a>(w: &mut Walk<'a>) -> Option<Person<'a>> {
    if w.u8()? != 1 {
        return None;
    }
    let name = w.net_text()?;
    w.u8()?;
    let moves = w.u32()? as usize;
    // The moves, four bytes of marks and seven stats.
    w.take(moves.checked_add(11)?)?;
    let health = u16::from_le_bytes(w.take(2)?.try_into().ok()?);
    w.take(3)?;
    let xp = (w.at, w.u32()?);
    let money = (w.at, w.u32()?);
    let items = w.u32()? as usize;
    w.take(items.checked_mul(3)?)?;
    w.u32()?;
    Some(Person { name, health, xp, money })
}

fn people(d: &[u8]) -> Option<Vec<Person<'_>>> {
    let mut w = Walk::new(d);
    w.u32().filter(|v| *v == VERSION)?;
    let mut out = vec![person(&mut w)?];
    // The place, a number and the name of the file.
    w.u8()?;
    w.net_text()?;
    w.u8()?;
    w.net_text().filter(|n| n.ends_with(".sav"))?;
    w.u8()?;
    for _ in 0..w.u32().filter(|n| *n <= MOST_PEOPLE)? {
        out.push(person(&mut w)?);
    }
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&[9, 0, 0, 0, 1]) && people(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = people(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let (at, money) = all[0].money;
    let path = ["Player", tx("Money")];
    b.info(&["Player", tx("Name")], all[0].name);
    b.ranged(&path, at, Kind::U32, 0, MOST_MONEY.max(money.into()));
    for other in all[1..].iter().filter(|p| p.xp.1 > 0 && p.money.1 == money) {
        b.mirror(&path, other.money.0);
    }
    let mut seen = vec![];
    for p in all.iter().filter(|p| p.xp.1 > 0) {
        // Without experience a character has not been played, so it stays at one or more.
        let name = unique(&mut seen, p.name);
        b.ranged(&["Characters", &name, tx("Experience")], p.xp.0, Kind::U32, 1, MOST_XP.max(p.xp.1.into()));
        b.info(&["Characters", &name, tx("Max health")], p.health);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(name: &str, xp: u32, money: u32, items: &[u8]) -> Vec<u8> {
        let mut d = vec![1, name.len() as u8];
        d.extend(name.as_bytes());
        d.extend(b"\0\x02\0\0\0\x4a\x4b\xff\xff\x1f\0\x32\x27\x27\x1b\x27\x3f\x20\x20\x01\x3d\0\x2a");
        for n in [xp, money, items.len() as u32 / 3] {
            d.extend(n.to_le_bytes());
        }
        d.extend(items);
        d.extend(288u32.to_le_bytes());
        d
    }

    fn sample() -> Vec<u8> {
        let mut d = VERSION.to_le_bytes().to_vec();
        d.extend(one("Rudy", 853_939, 14_274, b""));
        d.extend(b"\x01\x04High\x49\x0dsavegame1.sav\0\x03\0\0\0");
        d.extend([one("Ivan", 0, 0, b""), one("Glen", 967_789, 14_274, b"\0\x01\x14\0\x01\x14"), one("Rudy", 853_939, 14_274, b"")].concat());
        d.extend(b"\x01rest");
        d
    }

    #[test]
    fn money_is_shared() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Characters"].as_object().unwrap().keys().collect::<Vec<_>>(), ["Rudy", "Glen", "Rudy (2)"]);
        doc.set("/Player/Money", 14_000.into()).unwrap();
        doc.set("/Characters/Glen/Experience", 900_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let all = people(&out).unwrap();
        assert_eq!(all.iter().map(|p| p.money.1).collect::<Vec<_>>(), [14_000, 0, 14_000, 14_000]);
        assert_eq!(all[2].xp.1, 900_000);
        assert!(!looks(&d[..60]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("savegame1.sav", &sample(), 30);
    }
}
