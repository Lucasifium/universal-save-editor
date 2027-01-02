//! Ruined King: A League of Legends Story saves (`Save01`, `Autosave1`): a plain .NET stream in a
//! file of a fixed size. The bag is a list of records, each a name, a rarity and a count. The
//! last byte is the sum of all the others.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Ruined King save";
const SIZE: usize = 0x18_0000;
const VERSION: usize = 0x76;
const RARITIES: [&str; 5] = ["common", "uncommon", "rare", "epic", "legendary"];

/// Reads the stream front to back. Every step is `None` past the end.
struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn skip(&mut self, n: usize) -> Option<usize> {
        let at = self.at;
        self.at = at.checked_add(n).filter(|&e| e <= self.d.len())?;
        Some(at)
    }

    fn u32(&mut self) -> Option<usize> {
        let at = self.skip(4)?;
        Some(u32::from_le_bytes(self.d[at..at + 4].try_into().ok()?) as usize)
    }

    /// A string with its length in front, seven bits to a byte.
    fn text(&mut self) -> Option<&'a str> {
        let mut len = 0;
        for shift in [0, 7, 14] {
            let b = self.d[self.skip(1)?];
            len |= usize::from(b & 0x7F) << shift;
            if b & 0x80 == 0 {
                let at = self.skip(len)?;
                return std::str::from_utf8(&self.d[at..at + len]).ok();
            }
        }
        None
    }

    /// Steps over a list of names with a number each.
    fn counters(&mut self) -> Option<()> {
        for _ in 0..self.u32()? {
            self.text()?;
            self.skip(4)?;
        }
        Some(())
    }
}

struct Item<'a> {
    id: &'a str,
    rarity: usize,
    count: usize,
}

struct Save<'a> {
    area: &'a str,
    heroes: Vec<(&'a str, u64)>,
    gold: usize,
    coins: usize,
    items: Vec<Item<'a>>,
}

fn read(d: &[u8]) -> Option<Save<'_>> {
    let mut r = Reader { d, at: 8 };
    let area = r.text()?;
    let names = r.text()?;
    let levels = r.text()?;
    r.text()?;
    r.skip(14)?;
    r.text()?;
    r.skip(9)?;
    // What the player has done so far, then how far each quest step is.
    r.counters()?;
    r.counters()?;
    r.text()?;
    r.skip(16)?;
    r.text()?;
    r.skip(4)?;
    let (gold, coins) = (r.at, r.at + 4);
    r.skip(8)?;
    let mut items = Vec::new();
    for _ in 0..r.u32()? {
        let id = r.text()?;
        let rarity = r.u32()?;
        let count = r.at;
        r.skip(12)?;
        // Three names for what was put on the item, and that enchantment's own level.
        for _ in 0..3 {
            r.text()?;
        }
        r.skip(9)?;
        items.push(Item { id, rarity, count });
    }
    let heroes = names.split(',').zip(levels.split(',')).map(|(n, l)| Some((n, l.parse().ok()?))).collect::<Option<_>>()?;
    Some(Save { area, heroes, gold, coins, items })
}

/// The group an item is listed under. Gear and quest items are left out.
fn group(id: &str) -> Option<&'static str> {
    match id.split('-').next()? {
        "mat" => Some("Materials"),
        "flask" | "food" | "meal" | "drink" => Some("Consumables"),
        "fish" => Some("Fish"),
        _ => None,
    }
}

/// `mat-leather-scraps-a-t2` of rarity 1: "Leather Scraps A, tier 2 (uncommon)". The number of an
/// item's variant is shown from the second on, and a flask for the whole party says so.
fn label(id: &str, rarity: usize) -> Option<String> {
    let rarity = RARITIES.get(rarity)?;
    let id = id.strip_prefix("mat-").unwrap_or(id);
    let (mut words, mut tier, mut group) = (vec![], None, false);
    for w in id.split('-') {
        match w {
            "" | "01" => {}
            "group" => group = true,
            _ if w == *rarity => {}
            _ if w.strip_prefix('t').is_some_and(|n| n.parse::<u8>().is_ok()) => tier = w.strip_prefix('t'),
            _ => words.push(w.trim_start_matches('0').chars().take(1).flat_map(char::to_uppercase).chain(w.trim_start_matches('0').chars().skip(1)).collect::<String>()),
        }
    }
    let tier = tier.map(|t| format!(", tier {t}")).unwrap_or_default();
    let group = if group { ", whole party" } else { "" };
    Some(format!("{}{tier}{group} ({rarity})", words.join(" ")))
}

fn hero(id: &str) -> &str {
    match id {
        "braum" => "Braum",
        "ahri" => "Ahri",
        "missFortune" => "Miss Fortune",
        "illaoi" => "Illaoi",
        "yasuo" => "Yasuo",
        "pyke" => "Pyke",
        other => other,
    }
}

fn sum(d: &[u8]) -> u8 {
    d.iter().fold(0, |s, b| s.wrapping_add(*b))
}

fn reseal(d: &mut Vec<u8>) {
    if let Some((last, rest)) = d.split_last_mut() {
        *last = sum(rest);
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(&(VERSION as u32).to_le_bytes()) && {
        let mut r = Reader { d, at: 8 };
        r.text().is_some_and(|s| s.contains('_')) && r.text().is_some_and(|s| s.contains("illaoi"))
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let save = read(d).ok_or(problem!(Layout, "This Ruined King save is laid out in a way this editor does not know"))?;
    if d.last().copied() != Some(sum(&d[..d.len() - 1])) {
        return Err(problem!(Checksum, "This Ruined King save is damaged: its checksum does not match").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Gold"], save.gold, Kind::I32, 0, OPEN);
    b.ranged(&["Party", "Shadow coins"], save.coins, Kind::I32, 0, OPEN);
    b.info(&["Party", "Area"], save.area);
    for (id, level) in save.heroes {
        b.info(&["Heroes", hero(id)], level);
    }
    let mut items: Vec<_> = save.items.iter().filter_map(|i| Some((group(i.id)?, label(i.id, i.rarity)?, i.count))).collect();
    items.sort();
    let mut before: Option<(&str, String)> = None;
    let mut copies = 1;
    for (group, name, at) in items {
        // The same item can fill more than one place in the bag.
        copies = if before.as_ref().is_some_and(|(g, n)| *g == group && *n == name) { copies + 1 } else { 1 };
        let shown = if copies == 1 { name.clone() } else { format!("{name} {copies}") };
        b.ranged(&[group, &shown], at, Kind::I32, 1, OPEN);
        before = Some((group, name));
    }
    Ok(b.finish(KIND, Checksum::Custom(reseal)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(out: &mut Vec<u8>, s: &str) {
        assert!(s.len() < 0x80);
        out.push(s.len() as u8);
        out.extend(s.as_bytes());
    }

    fn sample() -> Vec<u8> {
        let mut d = Vec::new();
        let num = |d: &mut Vec<u8>, n: u32| d.extend(n.to_le_bytes());
        num(&mut d, VERSION as u32);
        num(&mut d, 1234);
        for s in ["district_docks", "braum,illaoi", "30,12", "1,0"] {
            text(&mut d, s);
        }
        d.extend([0; 14]);
        text(&mut d, "objective");
        d.extend([0; 9]);
        for list in [["|goldCollected", "|goldSpent"], ["obj-1", "obj-2"]] {
            num(&mut d, 2);
            for name in list {
                text(&mut d, name);
                num(&mut d, 2);
            }
        }
        text(&mut d, "obj-1");
        d.extend([0; 16]);
        text(&mut d, "Pev_Room");
        for n in [7, 5000, 120, 4] {
            num(&mut d, n);
        }
        for (id, rarity, count, enchant) in [("mat-parts-t1", 0, 40, ""), ("mat-parts-t1", 0, 3, ""), ("wep-braum-poro", 3, 1, "enchant-rampage"), ("flask-mana-t2-01", 1, 8, "")] {
            text(&mut d, id);
            num(&mut d, rarity);
            num(&mut d, count);
            d.extend([0; 8]);
            text(&mut d, "");
            text(&mut d, "");
            text(&mut d, enchant);
            d.extend([0; 9]);
        }
        d.resize(SIZE, 0);
        reseal(&mut d);
        d
    }

    #[test]
    fn money_and_items() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Heroes/Illaoi").unwrap(), 12);
        assert_eq!(doc.view.pointer("/Materials/Parts, tier 1 (common) 2").unwrap().as_u64().unwrap() + doc.view.pointer("/Materials/Parts, tier 1 (common)").unwrap().as_u64().unwrap(), 43);
        doc.set("/Party/Gold", 77_777.into()).unwrap();
        doc.set("/Party/Shadow coins", 900.into()).unwrap();
        doc.set("/Consumables/Flask Mana, tier 2 (uncommon)", 50.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.last().copied().unwrap(), sum(&out[..SIZE - 1]));
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = sample();
        let used = d.iter().rposition(|&b| b != 0 && b != d[SIZE - 1]).unwrap();
        for at in (0..used).step_by(5) {
            let mut bad = d.clone();
            bad[at] ^= 0xFF;
            assert!(parse(&bad).is_err());
            let _ = read(&d[..at]);
        }
    }

    /// Checks real saves: `RUINED_KING_SAVES` is a list of files, one per line.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(list) = std::env::var("RUINED_KING_SAVES") else { return };
        for path in list.lines() {
            let d = std::fs::read(path).unwrap();
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            println!("{}", doc.view);
            assert_eq!(doc.to_bytes().unwrap(), d, "{path}");
            doc.set("/Party/Gold", 4321.into()).unwrap();
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
