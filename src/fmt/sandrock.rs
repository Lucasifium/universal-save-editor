//! My Time at Sandrock saves (`.save`): the file's length, then named modules with a size each.
//! `Player` holds the bag, one record per slot, with the money right
//! after it. No checksum. Counts are changed where they stand.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "My Time at Sandrock save";
const FIRST: &[u8] = b"\x22Pathea.PatheaGDCNs.PatheaGDCModule";
/// Item number, group letter, name.
static ITEMS: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| crate::packed_text!("fmt/data/sandrock_items.txt"));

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

    fn u8(&mut self) -> Option<u8> {
        self.skip(1).map(|at| self.d[at])
    }

    fn u32(&mut self) -> Option<u32> {
        let at = self.skip(4)?;
        Some(u32::from_le_bytes(self.d[at..at + 4].try_into().ok()?))
    }

    /// A short name with its length in front.
    fn name(&mut self) -> Option<&'a [u8]> {
        let len = usize::from(self.u8().filter(|n| *n < 0x80)?);
        let at = self.skip(len)?;
        Some(&self.d[at..at + len])
    }
}

/// Where the bag's counts and the money stand: (item number, count), then the money.
fn player(d: &[u8]) -> Option<(Vec<(u32, usize)>, usize)> {
    let mut r = Reader { d, at: 20 };
    let modules = r.u32()?;
    let mut found = None;
    for _ in 0..modules {
        let name = r.name()?;
        let size = r.u32()? as usize;
        let at = r.skip(size)?;
        if name.ends_with(b".Player") && found.replace(at..at + size).is_some() {
            return None;
        }
    }
    if r.at != d.len() {
        return None;
    }
    let part = found?;
    let mut r = Reader { d: &d[..part.end], at: part.start };
    if r.u32()? != 3 || r.skip(4).is_none() || r.name()? != b"Max" {
        return None;
    }
    let slots = r.u32()?;
    r.skip(4)?;
    let mut items = Vec::new();
    for _ in 0..slots {
        match r.u8()? {
            0 => continue,
            1 => {}
            _ => return None,
        }
        items.push((r.u32()?, r.at));
        r.skip(14)?;
        for _ in 0..r.u32()? {
            r.name()?;
            let size = r.u32()? as usize;
            r.skip(size)?;
        }
    }
    // Nothing here, then the money and the eight quick slots.
    if r.u32()? != 0 {
        return None;
    }
    let money = r.skip(4)?;
    (r.u32()? == 8).then_some((items, money))
}

pub fn looks(d: &[u8]) -> bool {
    d.get(24..24 + FIRST.len()) == Some(FIRST) && d[..4] == (d.len() as u32).wrapping_sub(4).to_le_bytes()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (bag, money) = player(d).ok_or("This My Time at Sandrock save is laid out in a way this editor does not know.")?;
    let names: HashMap<u32, (&str, &str)> = ITEMS
        .lines()
        .filter_map(|l| {
            let mut parts = l.split('\t');
            let id = parts.next()?.parse().ok()?;
            let group = match parts.next()? {
                "A" => "Ammo",
                "F" => "Food and ingredients",
                _ => "Materials",
            };
            Some((id, (group, parts.next()?)))
        })
        .collect();
    let mut b = Builder::new(d);
    b.ranged(&["Builder", "Gols"], money, Kind::I32, 0, 9_999_999);
    // The same item fills one slot per quality and one per full stack.
    let mut seen = HashMap::new();
    let mut items: Vec<_> = bag
        .iter()
        .filter_map(|(id, at)| {
            let (group, name) = names.get(id)?;
            let n = seen.entry((*group, *name)).or_insert(0u32);
            *n += 1;
            Some((*group, *name, *n, *at))
        })
        .collect();
    items.sort();
    for (group, name, n, at) in items {
        let shown = if n == 1 { name.to_string() } else { format!("{name} ({n})") };
        b.ranged(&[group, &shown], at, Kind::I32, 1, 999);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(s: &str) -> Vec<u8> {
        [&[s.len() as u8][..], s.as_bytes()].concat()
    }

    fn num(n: u32) -> [u8; 4] {
        n.to_le_bytes()
    }

    fn sample() -> Vec<u8> {
        let mut p = [&num(3)[..], &num(99), &name("Max"), &num(4), &num(0)].concat();
        for (id, count) in [(19112017, 40), (11000008, 1), (19112017, 7)] {
            p.push(1);
            p.extend(num(id));
            p.extend(num(count));
            p.extend([0; 10]);
            p.extend(num(1));
            p.extend(name("Pathea.SendGiftNs.GiftItemCmpt"));
            p.extend(num(4));
            p.extend([9; 4]);
        }
        p.push(0);
        for n in [0, 1234, 8] {
            p.extend(num(n));
        }
        p.extend([0; 40]);
        let mut d = [&num(0)[..], &num(9), &[7; 8], &num(0), &num(2), FIRST, &num(9), &[0; 9]].concat();
        d.extend([&name("Pathea.PlayerNs.Player")[..], &num(p.len() as u32), &p].concat());
        let size = d.len() as u32 - 4;
        d[..4].copy_from_slice(&num(size));
        d
    }

    #[test]
    fn money_and_counts() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Builder/Gols").unwrap(), 1234);
        assert_eq!(doc.view.pointer("/Materials/Manganese Steel Bar (2)").unwrap(), 7);
        assert_eq!(doc.view["Materials"].as_object().unwrap().len(), 2);
        doc.set("/Builder/Gols", 50_000.into()).unwrap();
        doc.set("/Materials/Manganese Steel Bar", 500.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn damaged_saves_never_crash() {
        let d = sample();
        for at in 0..d.len() {
            assert!(parse(&d[..at]).is_err());
            let mut bad = d.clone();
            bad[at] ^= 0xFF;
            let _ = (looks(&bad), parse(&bad));
        }
    }

    /// Checks real saves: `SANDROCK_SAVES` is a list of files, one per line.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(list) = std::env::var("SANDROCK_SAVES") else { return };
        for path in list.lines() {
            let d = std::fs::read(path).unwrap();
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            println!("{}", doc.view["Builder"]);
            assert_eq!(doc.to_bytes().unwrap(), d, "{path}");
            doc.set("/Builder/Gols", 4321.into()).unwrap();
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
