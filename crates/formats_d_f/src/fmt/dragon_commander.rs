//! Divinity: Dragon Commander saves (`.lsb`), Larian's older binary form of its XML files: a
//! 40-byte head, a list of names with their numbers, a list of regions, then one tree of nodes per
//! region. A node is its name, how many attributes and child nodes it has, and those. An attribute
//! is its name, its type and the value.
//!
//! `Commanders` holds the gold and the research points of everyone in the campaign, in the order
//! of `GameInfos`, where their names are. The numbers are changed in place.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::spans::u32_at;
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "Dragon Commander save";
const HEAD: usize = 40;
const MOST: i64 = OPEN;

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    names: HashMap<u32, &'a str>,
}

struct Attr {
    kind: u32,
    at: usize,
    end: usize,
}

struct Node<'a> {
    name: &'a str,
    attrs: HashMap<&'a str, Attr>,
    children: Vec<Node<'a>>,
}

impl<'a> Reader<'a> {
    fn u32(&mut self) -> Option<u32> {
        let v = u32_at(self.d, self.at)?;
        self.at += 4;
        Some(v)
    }

    fn skip(&mut self, n: usize) -> Option<()> {
        self.at = self.at.checked_add(n).filter(|e| *e <= self.d.len())?;
        Some(())
    }

    fn name(&mut self) -> Option<&'a str> {
        let id = self.u32()?;
        self.names.get(&id).copied()
    }

    fn value(&mut self, kind: u32) -> Option<()> {
        let size = match kind {
            1 | 19 | 27 => 1,
            2 | 3 => 2,
            4..=6 => 4,
            7 | 8 | 11 | 24 | 26 => 8,
            9 | 12 => 12,
            10 | 13 | 14 => 16,
            15 => 36,
            16 | 17 => 48,
            18 => 64,
            // Texts and raw bytes have a length in front.
            20..=23 | 25 => self.u32()? as usize,
            28 => {
                let n = self.u32()? as usize;
                self.skip(n)?;
                self.u32()? as usize
            }
            29 | 30 => (self.u32()? as usize).checked_mul(2)?,
            _ => return None,
        };
        self.skip(size)
    }

    fn node(&mut self, depth: usize) -> Option<Node<'a>> {
        let name = self.name()?;
        let (attrs, children) = (self.u32()?, self.u32()?);
        if depth > 32 {
            return None;
        }
        let mut node = Node { name, attrs: HashMap::new(), children: vec![] };
        for _ in 0..attrs {
            let name = self.name()?;
            let kind = self.u32()?;
            let at = self.at;
            self.value(kind)?;
            node.attrs.insert(name, Attr { kind, at, end: self.at });
        }
        for _ in 0..children {
            node.children.push(self.node(depth + 1)?);
        }
        Some(node)
    }

    fn region(&mut self, at: usize) -> Option<Node<'a>> {
        self.at = at;
        self.node(0)
    }
}

fn wide_text(d: &[u8], a: &Attr) -> Option<String> {
    let b = d.get(a.at + 4..a.end).filter(|_| a.kind == 30 || a.kind == 29)?;
    let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&units).trim().to_string()).filter(|s| !s.is_empty())
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if u32_at(d, 0)? != 0x4000_0000 || u32_at(d, 4)? as usize != d.len() || u32_at(d, 8)? != 0 {
        return None;
    }
    let mut r = Reader { d, at: HEAD, names: HashMap::new() };
    for _ in 0..r.u32()? {
        let len = r.u32()? as usize;
        let from = r.at;
        r.skip(len)?;
        let name = std::str::from_utf8(&d[from..r.at]).ok()?;
        let id = r.u32()?;
        r.names.insert(id, name);
    }
    let mut regions = HashMap::new();
    for _ in 0..r.u32()? {
        let name = r.name()?;
        regions.insert(name, r.u32()? as usize);
    }
    let (risk, infos) = (*regions.get("Risk")?, *regions.get("GameInfos")?);
    let risk = r.region(risk)?;
    let infos = r.region(infos)?;
    let mut nicknames = HashMap::new();
    for n in infos.children.iter().filter(|n| n.name == "GameInfo") {
        let Some(a) = n.attrs.get("CommanderId").filter(|a| a.kind == 27) else { continue };
        if let Some(name) = n.attrs.get("Nickname").and_then(|a| wide_text(d, a)) {
            nicknames.entry(usize::from(d[a.at])).or_insert(name);
        }
    }
    let mut b = Builder::new(d);
    let list = risk.children.iter().find(|n| n.name == "Commanders")?;
    let mut seen = std::collections::HashSet::new();
    for (i, c) in list.children.iter().filter(|n| n.name == "Commander").enumerate() {
        if i > 255 {
            return None;
        }
        let mut row = nicknames.remove(&i).unwrap_or_else(|| format!("Commander {}", i + 1));
        while !seen.insert(row.clone()) {
            row = format!("{row} ({})", i + 1);
        }
        for (key, label) in [("Gold", "Gold"), ("TechPoints", "Research points")] {
            let a = c.attrs.get(key).filter(|a| a.kind == 4)?;
            b.ranged(&["Commanders", row.as_str(), label], a.at, Kind::I32, 0, MOST)?;
        }
        b.info(&["Commanders", row.as_str(), "Cards"], c.children.iter().filter(|n| n.name == "AwardedCards").count());
    }
    (!b.is_empty()).then(|| b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NAMES: [&str; 8] = ["Commander", "Commanders", "Gold", "TechPoints", "AwardedCards", "GameInfo", "Nickname", "CommanderId"];

    fn id(name: &str) -> [u8; 4] {
        (NAMES.iter().position(|n| *n == name).unwrap_or(99) as u32 + 10).to_le_bytes()
    }

    fn node(name: &str, attrs: &[(&str, u32, Vec<u8>)], children: &[Vec<u8>]) -> Vec<u8> {
        let mut d = [id(name), (attrs.len() as u32).to_le_bytes(), (children.len() as u32).to_le_bytes()].concat();
        for (name, kind, v) in attrs {
            d.extend([&id(name)[..], &kind.to_le_bytes(), v].concat());
        }
        d.extend(children.concat());
        d
    }

    fn save() -> Vec<u8> {
        let int = |n: i32| n.to_le_bytes().to_vec();
        let someone = |gold: i32, tech: i32, cards: usize| node("Commander", &[("Gold", 4, int(gold)), ("TechPoints", 4, int(tech))], &vec![node("AwardedCards", &[], &[]); cards]);
        let player = |i: u8, name: &str| {
            let wide: Vec<u8> = name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            let text = [&(wide.len() as u32 / 2).to_le_bytes()[..], &wide].concat();
            node("GameInfo", &[("CommanderId", 27, vec![i]), ("Nickname", 30, text)], &[])
        };
        let infos = node("root", &[], &[player(1, "Karthan"), player(0, "Dragon Knight")]);
        let risk = node("root", &[], &[node("Commanders", &[], &[someone(11, 21, 2), someone(17, 7, 0)])]);
        let mut d = vec![0; HEAD];
        d[3] = 0x40;
        let names: Vec<(&str, u32)> = NAMES.iter().copied().zip(10..).chain([("root", 109), ("GameInfos", 200), ("Risk", 201)]).collect();
        d.extend((names.len() as u32).to_le_bytes());
        for (n, i) in names {
            d.extend([&(n.len() as u32).to_le_bytes()[..], n.as_bytes(), &i.to_le_bytes()].concat());
        }
        let start = d.len() as u32 + 20;
        for n in [2, 200, start, 201, start + infos.len() as u32] {
            d.extend(n.to_le_bytes());
        }
        d.extend(infos);
        d.extend(risk);
        let len = d.len() as u32;
        d[4..8].copy_from_slice(&len.to_le_bytes());
        d
    }

    #[test]
    fn changes_gold_and_research() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Commanders"]["Dragon Knight"], json!({"Gold": 11, "Research points": 21, "Cards": 2}));
        assert_eq!(doc.view["Commanders"]["Karthan"], json!({"Gold": 17, "Research points": 7, "Cards": 0}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Commanders/Dragon Knight/Gold", json!(500)).unwrap();
        assert!(doc.set("/Commanders/Dragon Knight/Gold", json!(5_000_000_000i64)).is_err());
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&back.view["Commanders"]["Dragon Knight"]["Gold"], &back.view["Commanders"]["Karthan"]["Gold"]), (&json!(500), &json!(17)));
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save();
        assert!(parse(&d[..d.len() - 1]).is_none());
        let mut short = d[..d.len() - 4].to_vec();
        let len = short.len() as u32;
        short[4..8].copy_from_slice(&len.to_le_bytes());
        assert!(parse(&short).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
