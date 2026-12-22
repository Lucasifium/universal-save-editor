//! X2: The Threat, X3: Reunion and X3: Albion Prelude `.sav` files (gzip outside for the two X3
//! games). They open with a text for the load menu (pilot, ship, station, money and two more,
//! with `$` between), then the whole universe in tagged big-endian values. The money is kept
//! there once (X2) or twice, as a tag of 1, the number, and the next value's tag. The number in
//! the menu text finds it, so an edit writes the menu text too. It is only offered when the
//! number is in the universe no more than twice.

use crate::tree::{int_in, Backend, Patches, TreeDoc};
use serde_json::{json, Value};
use std::collections::HashMap;

pub const X2: &str = "X2: The Threat save";
pub const REUNION: &str = "X3: Reunion save";
pub const PRELUDE: &str = "X3: Albion Prelude save";

/// A smaller number turns up in too many places to be told apart from the money.
const LEAST: i32 = 1000;

#[derive(Clone, Debug)]
struct Universe {
    raw: Vec<u8>,
    /// Where the menu text ends, and the money's own text within the file.
    menu_end: usize,
    menu_money: std::ops::Range<usize>,
    money: Vec<usize>,
}

fn written(v: &Value) -> Result<[u8; 4], String> {
    int_in(v, LEAST as i128, i32::MAX as i128, "Money").map(|n| (n as i32).to_be_bytes())
}

/// The number written as the menu text had it, with or without marks between the thousands.
fn like(old: &[u8], n: i32) -> String {
    let digits = n.to_string();
    let Some(&mark) = old.iter().find(|b| !b.is_ascii_digit()) else { return digits };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(mark as char);
        }
        out.push(c);
    }
    out
}

impl Backend for Universe {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut patches = Patches::default();
        for (_, v) in changes {
            let new = written(v)?;
            self.money.iter().for_each(|&at| patches.add(at, at + 4, new.to_vec()));
            let at = &self.menu_money;
            let shown = like(&self.raw[at.clone()], i32::from_be_bytes(new));
            let len = self.menu_end - 8 - at.len() + shown.len();
            patches.add(4, 8, (len as u32).to_be_bytes().to_vec());
            patches.add(at.start, at.end, shown.into_bytes());
        }
        patches.apply(&self.raw)
    }

    fn check(&self, _leaf: usize, v: &Value) -> Result<(), String> {
        written(v).map(|_| ())
    }

    fn linked(&self, _leaf: usize) -> usize {
        self.money.len() - 1
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"XSA3")
}

/// The text at `at` (its length in front, and a zero behind when `zero`), and where it ends.
fn text(d: &[u8], at: usize, zero: bool) -> Option<(&[u8], usize)> {
    let len = u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize;
    let end = at + 4 + len;
    (len < 4096 && (!zero || d.get(end) == Some(&0))).then_some(())?;
    Some((d.get(at + 4..end)?, end + zero as usize))
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    // The two older games end their texts with a zero.
    [true, false].into_iter().find_map(|zero| read(d, zero))
}

fn read(d: &[u8], zero: bool) -> Option<TreeDoc> {
    let (menu, sector_at) = text(d, 4, zero)?;
    let (sector, at) = text(d, sector_at, zero)?;
    let (story, at) = text(d, at, zero)?;
    let kind = match (story, zero) {
        (b"x2story", true) => X2,
        (b"x3story", true) => REUNION,
        (b"x3story", false) => PRELUDE,
        _ => return None,
    };
    let fields: Vec<&[u8]> = menu.rsplitn(6, |&b| b == b'$').collect();
    let &[last, before, shown, station, ship, name] = fields.as_slice() else { return None };
    let digits: String = shown.iter().filter(|b| b.is_ascii_digit()).map(|&b| b as char).collect();
    let money: i32 = digits.parse().ok()?;
    let end = 8 + menu.len() - last.len() - before.len() - 2;
    let menu_money = end - shown.len()..end;
    let mut tagged = vec![1];
    tagged.extend(money.to_be_bytes());
    let places: Vec<usize> = memchr::memmem::find_iter(&d[at..], &tagged)
        .map(|i| at + i + 1)
        .filter(|&i| d.get(i + 4) == Some(&1))
        .take(3)
        .collect();
    let sure = money >= LEAST && matches!(places.len(), 1 | 2) && like(shown, money).as_bytes() == shown;
    let editable = if sure { HashMap::from([("/Player/Money".to_string(), 0)]) } else { HashMap::new() };
    let show = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let view = json!({ "Player": {
        "Name": show(name), "Ship": show(ship), "Station": show(station), "Sector": show(sector), "Money": money,
    } });
    let menu_end = 8 + menu.len();
    Some(TreeDoc::new(view, editable, kind, Box::new(Universe { raw: d.to_vec(), menu_end, menu_money, money: places })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(money: i32, menu: &str, copies: usize, zero: bool) -> Vec<u8> {
        let mut d = b"XSA3".to_vec();
        for t in [format!("Player$Your Nova$Trading Station${menu}$180$5069").as_str(), "Argon Prime", "x3story"] {
            d.extend((t.len() as u32).to_be_bytes());
            d.extend(t.bytes());
            d.extend(zero.then_some(0));
        }
        d.extend([1, 2, 3, 4, 0, 0, 0, 9]);
        // Side by side, each value's tag is also the end of the one before.
        for _ in 0..copies {
            d.push(1);
            d.extend(money.to_be_bytes());
        }
        d.extend([1, 0, 0]);
        d
    }

    #[test]
    fn every_copy_of_the_money_changes() {
        for (kind, zero, old, new) in [(PRELUDE, false, "886,808", "12,000,000"), (REUNION, true, "886808", "12000000")] {
            let d = file(886_808, old, 2, zero);
            assert!(looks(&d));
            let mut t = parse(&d).unwrap();
            assert_eq!((t.kind_name.as_str(), t.to_bytes().unwrap()), (kind, d.clone()));
            t.set("/Player/Money", 12_000_000.into()).unwrap();
            assert!(t.set("/Player/Money", 999.into()).is_err());
            assert_eq!(t.to_bytes().unwrap(), file(12_000_000, new, 2, zero));
            assert!(parse(&d[..60]).is_none());
        }
        let many = parse(&file(886_808, "886808", 3, true)).unwrap();
        assert!(!many.editable.contains_key("/Player/Money"));
    }
}
