//! Tomodachi Life: Living the Dream (Switch) saves, `Player.sav` and `Mii.sav`: the magic
//! 0x01020304, a version, where the table ends, then from 0x20 pairs of a variable's hash
//! (MurmurHash3 of its name) and its value. A pair with the hash 0 starts the variables of the
//! next type. Lists and texts are kept after the table and their value is their position.
//!
//! Names of the variables, items and limits from the facts in alexislours/ltd-save-editor,
//! checked against a public save.

use super::bytes::{u32_at, utf16_text};
use super::fields::{unique, Builder, Checksum, Kind};
use super::ree::murmur3;
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "Tomodachi Life: Living the Dream save";

const TABLE: usize = 0x20;
/// The foods in the order the game counts them, an empty line, then the treasures with their
/// names in the save.
const ITEMS: &str = include_str!("data/tomodachi.txt");
const GOODS: &str = "Player.GoodsInfo2";
/// Money is counted in hundredths.
const MONEY: i64 = 99_999_999;
const NAME: usize = 32;

fn hash(name: &str) -> u32 {
    murmur3(name.as_bytes(), 0)
}

/// Where the value of each variable is.
struct Table<'a> {
    d: &'a [u8],
    at: HashMap<u32, usize>,
}

impl<'a> Table<'a> {
    fn new(d: &'a [u8]) -> Option<Self> {
        let end = u32_at(d, 8)? as usize;
        if !d.starts_with(&[4, 3, 2, 1]) || u32_at(d, 4)? != 1 || end <= TABLE || end > d.len() || end % 8 != 0 {
            return None;
        }
        let at = (TABLE..end).step_by(8).filter_map(|p| Some((u32_at(d, p)?, p + 4))).filter(|(h, _)| *h != 0).collect();
        let table = Table { d, at };
        (table.value("Player.Money").is_some() && table.list("Player.FoodInfo.OwnNum", 4).is_some() || table.list("Mii.Name.Name", 2 * NAME).is_some()).then_some(table)
    }

    fn value(&self, name: &str) -> Option<usize> {
        self.at.get(&hash(name)).copied()
    }

    /// Where a list's first entry is and how many it has.
    fn list(&self, name: &str, size: usize) -> Option<(usize, usize)> {
        let at = u32_at(self.d, self.value(name)?)? as usize;
        let n = u32_at(self.d, at)? as usize;
        (n <= 20_000 && at + 4 + n * size <= self.d.len()).then_some((at + 4, n))
    }

    /// Where the count of each food and treasure is, with its state.
    fn items(&self) -> Vec<(bool, &'static str, usize, usize)> {
        let (foods, goods) = ITEMS.split_once("\n\n").unwrap_or_default();
        let mut all = vec![];
        if let (Some((count, n)), Some((state, m))) = (self.list("Player.FoodInfo.OwnNum", 4), self.list("Player.FoodInfo.State", 4)) {
            all.extend(foods.lines().take(n.min(m)).enumerate().map(|(i, name)| (true, name, count + i * 4, state + i * 4)));
        }
        all.extend(goods.lines().filter_map(|l| {
            let (key, name) = l.split_once('|')?;
            Some((false, name, self.value(&format!("{GOODS}.{key}.OwnNum"))?, self.value(&format!("{GOODS}.{key}.State"))?))
        }));
        all
    }
}

pub fn looks(d: &[u8]) -> bool {
    Table::new(d).is_some()
}

/// An item that was not owned before counts as found from now on.
fn found(d: &mut Vec<u8>, old: &[u8]) {
    let Some(items) = Table::new(old).map(|t| t.items()) else { return };
    let obtained = hash("Obtained").to_le_bytes();
    for (_, _, count, state) in items {
        if u32_at(old, count) == Some(0) && u32_at(d, count) != Some(0) {
            d[state..state + 4].copy_from_slice(&obtained);
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let t = Table::new(d).ok_or(problem!(OtherFile, "not a Tomodachi Life: Living the Dream save"))?;
    let mut b = Builder::new(d);
    if let Some(money) = t.value("Player.Money") {
        b.info(&["Info", "File"], "Player.sav");
        if let Some(at) = t.value("Player.IslandName").and_then(|p| u32_at(d, p)).map(|at| at as usize).filter(|at| d.len().checked_sub(2 * NAME).is_some_and(|last| *at <= last)) {
            b.info(&["Island", "Name"], utf16_text(d, at, NAME));
        }
        b.ranged(&["Island", "Money (hundredths)"], money, Kind::U32, 0, MONEY);
        for (label, name) in [("Fountain level", "FountainLevel"), ("Wishes", "LiberateRightStock"), ("Wishes come true", "ComeTrueCount")] {
            if let Some(n) = t.value(&format!("Liberation.{name}")).and_then(|p| u32_at(d, p)) {
                b.info(&["Island", label], n);
            }
        }
    } else {
        b.info(&["Info", "File"], "Mii.sav");
    }
    let mut seen = [vec![], vec![]];
    for (food, name, count, _) in t.items() {
        let name = unique(&mut seen[usize::from(food)], name);
        b.ranged(&[if food { "Food" } else { "Treasures" }, &name], count, Kind::I32, 0, 99);
    }
    if let Some((names, n)) = t.list("Mii.Name.Name", 2 * NAME) {
        let mut seen = vec![];
        let level = t.list("Mii.MiiMisc.SatisfyInfo.Level", 4).filter(|l| l.1 == n);
        for i in 0..n {
            let name = utf16_text(d, names + i * 2 * NAME, NAME);
            if name.is_empty() {
                continue;
            }
            let who = unique(&mut seen, &name);
            if let Some((at, _)) = level {
                b.info(&["Miis", &who, "Level"], u32_at(d, at + i * 4).unwrap_or(0).saturating_add(1));
            }
            for (label, key, lo, hi) in [
                ("Level progress (%)", "MiiMisc.SatisfyInfo.Meter", 0, 100),
                ("Bond", "MiiMisc.BondInfo.Meter", 0, 100),
                ("Fullness", "MiiMisc.EatInfo.EatFullness", 0, 100),
                ("Activeness", "CharacterParam.Activeness", 1, 8),
                ("Audaciousness", "CharacterParam.Audaciousness", 1, 8),
                ("Gaiety", "CharacterParam.Gaiety", 1, 8),
                ("Sociability", "CharacterParam.Sociability", 1, 8),
                ("Common sense", "CharacterParam.Commonsense", 1, 8),
            ] {
                if let Some((at, _)) = t.list(&format!("Mii.{key}"), 4).filter(|l| l.1 == n) {
                    b.ranged(&["Miis", &who, label], at + i * 4, Kind::I32, lo, hi);
                }
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Against(found)))
}

/// A made up `Player.sav`, or a `Mii.sav` with one resident.
#[cfg(any(test, feature = "testing"))]
pub fn sample(miis: bool) -> Vec<u8> {
    let mut d = vec![4, 3, 2, 1, 1, 0, 0, 0];
    d.resize(TABLE, 0);
    let mut heap: Vec<(u32, Vec<u8>)> = vec![];
    let put = |d: &mut Vec<u8>, name: &str, n: u32| d.extend([hash(name).to_le_bytes(), n.to_le_bytes()].concat());
    let list = |n: u32, one: &[u8]| [&n.to_le_bytes()[..], &one.repeat(n as usize)].concat();
    let mut later = |name: &str, data: Vec<u8>| heap.push((hash(name), data));
    if miis {
        let mut name = vec![0; 2 * NAME];
        name[0] = b'A';
        later("Mii.Name.Name", list(1, &name));
        for (key, n) in [("MiiMisc.SatisfyInfo.Level", 4u32), ("MiiMisc.SatisfyInfo.Meter", 50), ("CharacterParam.Gaiety", 8)] {
            later(&format!("Mii.{key}"), list(1, &n.to_le_bytes()));
        }
    } else {
        put(&mut d, "Player.Money", 12_345);
        put(&mut d, "Player.GoodsInfo2.Cat.OwnNum", 0);
        put(&mut d, "Player.GoodsInfo2.Cat.State", hash("Lock"));
        later("Player.FoodInfo.OwnNum", list(3, &0u32.to_le_bytes()));
        later("Player.FoodInfo.State", list(3, &hash("Arrived").to_le_bytes()));
    }
    let mut at = d.len() + heap.len() * 8;
    d[8..12].copy_from_slice(&(at as u32).to_le_bytes());
    for (h, data) in &heap {
        d.extend([h.to_le_bytes(), (at as u32).to_le_bytes()].concat());
        at += data.len();
    }
    heap.into_iter().for_each(|(_, data)| d.extend(data));
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_food_counts_as_found() {
        let d = sample(false);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Island"]["Money (hundredths)"], 12_345);
        let first = ITEMS.lines().next().unwrap();
        assert_eq!(doc.view["Food"][first], 0);
        doc.set(&format!("/Food/{first}"), 9.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        let state = Table::new(&new).unwrap().list("Player.FoodInfo.State", 4).unwrap().0;
        assert_eq!(u32_at(&new, state), Some(hash("Obtained")));
        assert_eq!(u32_at(&new, state + 4), Some(hash("Arrived")));
    }

    #[test]
    fn residents_are_named() {
        let doc = parse(&sample(true)).unwrap();
        assert_eq!(doc.view["Miis"]["A"]["Level"], 5);
        assert_eq!(doc.view["Miis"]["A"]["Gaiety"], 8);
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Tomodachi player", &sample(false), 40);
        crate::edit_fuzz::edits_hold("Tomodachi Miis", &sample(true), 40);
    }
}
