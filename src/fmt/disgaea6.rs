//! Disgaea 6 Complete (Steam), `save.000` and up: a tree of named values in three packed blocks
//! (see `ykcmp`). `SER`, a version, the size of the tree and of the names, a count, then the tree
//! and the names. A node is its kind, where its name is, its size and its data: 0 a number, 1 text
//! or flags, 2 a group, 4 a counted list, 7 a group behind the name of its class. Most numbers are
//! groups with `min_`, `max_` and `this->value_`, up to 32 bytes wide.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ykcmp;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Disgaea 6 save";

/// The game unpacks into 30 MB.
const MOST: usize = 1 << 26;
const HEAD: usize = 20;
const NODE: usize = 9;
/// More than any name of the game has.
const LONGEST: usize = 256;

/// The eight stats, in the order of every list of them.
const STATS: [&str; 8] = ["HP", "SP", "ATK", "DEF", "INT", "RES", "HIT", "SPD"];

#[derive(Clone)]
struct Node<'a> {
    kind: u8,
    name: &'a [u8],
    at: Range<usize>,
}

#[derive(Clone, Copy)]
struct Save<'a> {
    d: &'a [u8],
    /// Where the names start.
    names: usize,
}

impl<'a> Save<'a> {
    fn node(&self, at: usize, end: usize) -> Option<Node<'a>> {
        let from = at.checked_add(NODE).filter(|v| *v <= end)?;
        let name = self.d.get(self.names.checked_add(u32_at(self.d, at + 1)? as usize)?..)?;
        let to = from.checked_add(u32_at(self.d, at + 5)? as usize).filter(|v| *v <= end)?;
        let name = &name[..name.len().min(LONGEST)];
        Some(Node { kind: self.d[at], name: &name[..memchr::memchr(0, name)?], at: from..to })
    }

    /// The nodes in a group or a list.
    fn inside(self, node: &Node) -> impl Iterator<Item = Node<'a>> + 'a {
        let skip = match node.kind {
            2 => 0,
            4 | 7 => 4,
            _ => node.at.len(),
        };
        let (mut at, end) = (node.at.start + skip, node.at.end);
        std::iter::from_fn(move || {
            let next = self.node(at, end)?;
            at = next.at.end;
            Some(next)
        })
    }

    /// The node behind these names, each inside the one before.
    fn get(&self, node: &Node, path: &[&str]) -> Option<Node<'a>> {
        path.iter().try_fold(None, |from: Option<Node>, name| Some(Some(self.inside(from.as_ref().unwrap_or(node)).find(|n| n.name == name.as_bytes())?)))?
    }

    /// A number: where it is, how it is kept and what it says. Wide ones count when they fit in
    /// the first eight bytes.
    fn number(&self, node: &Node) -> Option<(usize, Kind, i64)> {
        let all = &self.d[node.at.clone()];
        let kind = match all.len() {
            2 => Kind::I16,
            4 => Kind::I32,
            8 => Kind::I64,
            16 | 32 if all[8..].iter().all(|b| *b == 0) => Kind::I64,
            _ => return None,
        };
        let v = super::fields::read(self.d, node.at.start, kind, false)?.as_i64()?;
        (all.len() <= 8 || v >= 0).then_some((node.at.start, kind, v))
    }

    fn text(&self, node: &Node) -> Option<String> {
        let all = &self.d[node.at.clone()];
        let text = std::str::from_utf8(all.get(4..4 + u32_at(all, 0)? as usize)?).ok()?;
        // Typed names stand in a mark for the font.
        let text = text.trim_end_matches('\0');
        let text = text.strip_prefix("<font 1>").and_then(|t| t.strip_suffix("</font>")).unwrap_or(text);
        Some(text.to_string())
    }

    /// Shows a number of the game, with the most the save says it can be.
    fn put(&self, b: &mut Builder, path: &[&str], node: Option<Node>) {
        let Some(node) = node else { return };
        let Some(value) = self.get(&node, &["this->value_"]) else { return };
        let Some((at, kind, now)) = self.number(&value) else { return };
        let most = self.get(&node, &["max_"]).and_then(|n| self.number(&n)).map(|(_, _, v)| v);
        match most {
            Some(most) if most > 0 && (0..=most).contains(&now) => b.ranged(path, at, kind, 0, most),
            // A wide number is only read as long as it stays below what these eight bytes can hold.
            _ if value.at.len() > 8 => b.ranged(path, at, kind, 0, i64::MAX),
            _ => b.field(path, at, kind),
        };
    }
}

pub fn looks(d: &[u8]) -> bool {
    ykcmp::is_nested(d)
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let bad = "This is not a Disgaea 6 save, or its party was not found";
    let d = ykcmp::open_nested(file, MOST).ok_or(bad)?;
    let size = u32_at(&d, 8).ok_or(bad)? as usize;
    if !d.starts_with(b"SER\0") {
        return Err(bad.into());
    }
    let s = Save { d: &d, names: HEAD + size };
    let root = s.node(HEAD, s.names).ok_or(bad)?;
    let characters = s.get(&root, &["charaList_"]).ok_or(bad)?;
    let mut b = Builder::new(&d);
    s.put(&mut b, &["Party", "HL"], s.get(&root, &["money_"]));
    for (label, name) in [("Experience", "exp_"), ("Mana", "mana_")] {
        s.put(&mut b, &["Juice Bar", label], s.get(&root, &["drinkBarData_", name]));
    }
    if let Some(all) = s.get(&root, &["drinkBarData_", "fragment_"]) {
        for (stat, node) in STATS.iter().zip(s.inside(&all)) {
            s.put(&mut b, &["Juice Bar", &format!("{stat} extract")], Some(node));
        }
    }
    let of = |n: &Node| s.get(n, &["->"]);
    let mut row = 0;
    for one in s.inside(&characters).filter_map(|n| of(&n)) {
        let Some(name) = s.get(&one, &["name_"]).and_then(|n| s.text(&n)) else { continue };
        row += 1;
        let row = row.to_string();
        b.info(&["Characters", &row, "Name"], name);
        if let Some(class) = s.get(&one, &["className_"]).and_then(|n| s.text(&n)) {
            b.info(&["Characters", &row, "Class"], class);
        }
        for (label, name) in [
            ("Level", "lv_"),
            ("Experience", "exp_"),
            ("Mana", "mana_"),
            ("Karma", "karmaPoint_"),
            ("Move", "move_"),
            ("Jump", "jump_"),
            ("Throw", "throw_"),
            ("Counter", "counter_"),
            ("Critical", "critical_"),
        ] {
            s.put(&mut b, &["Characters", &row, label], s.get(&one, &[name]));
        }
        for (stat, node) in s.get(&one, &["paramBase_"]).iter().flat_map(|all| STATS.iter().zip(s.inside(all))) {
            s.put(&mut b, &["Characters", &row, stat], Some(node));
        }
    }
    let mut row = 0;
    for one in s.get(&root, &["itemList_"]).iter().flat_map(|all| s.inside(all)).filter_map(|n| of(&n)) {
        let Some(name) = s.get(&one, &["name_"]).and_then(|n| s.text(&n)).filter(|n| !n.is_empty()) else { continue };
        row += 1;
        let row = row.to_string();
        b.info(&["Items", &row, "Name"], name);
        for (stat, node) in s.get(&one, &["paramBase_"]).iter().flat_map(|all| STATS.iter().zip(s.inside(all))) {
            s.put(&mut b, &["Items", &row, stat], Some(node));
        }
    }
    // What a character wears is not in that list: every character keeps its own items.
    let mut row = 0;
    for who in s.inside(&characters).filter_map(|n| of(&n)) {
        let Some(owner) = s.get(&who, &["name_"]).and_then(|n| s.text(&n)) else { continue };
        for one in s.get(&who, &["equipItemList_"]).iter().flat_map(|all| s.inside(all)).filter_map(|n| of(&n)) {
            let Some(name) = s.get(&one, &["name_"]).and_then(|n| s.text(&n)).filter(|n| !n.is_empty()) else { continue };
            row += 1;
            let row = row.to_string();
            b.info(&["Equipment", &row, "Character"], owner.as_str());
            b.info(&["Equipment", &row, "Name"], name);
            for (stat, node) in s.get(&one, &["paramBase_"]).iter().flat_map(|all| STATS.iter().zip(s.inside(all))) {
                s.put(&mut b, &["Equipment", &row, stat], Some(node));
            }
        }
    }
    if b.is_empty() {
        return Err(bad.into());
    }
    b.inside(file, |_, inner| ykcmp::pack_nested(inner).unwrap_or_default());
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Writes nodes and gathers their names.
    #[derive(Default)]
    struct Writer(Vec<u8>);

    impl Writer {
        fn node(&mut self, kind: u8, name: &str, data: &[u8]) -> Vec<u8> {
            let at = self.0.len() as u32 + 1;
            self.0.extend([&[name.len() as u8 + 1], name.as_bytes(), &[0]].concat());
            [&[kind][..], &at.to_le_bytes(), &(data.len() as u32).to_le_bytes(), data].concat()
        }

        fn number(&mut self, name: &str, v: &[u8], most: Option<&[u8]>) -> Vec<u8> {
            let most = most.map(|m| self.node(0, "max_", m)).unwrap_or_default();
            let v = self.node(0, "this->value_", v);
            self.node(2, name, &[most, v].concat())
        }

        fn text(&mut self, name: &str, v: &str) -> Vec<u8> {
            self.node(1, name, &[&(v.len() as u32 + 1).to_le_bytes()[..], v.as_bytes(), &[0]].concat())
        }

        fn stats(&mut self, name: &str, first: u64) -> Vec<u8> {
            let all: Vec<u8> = (0..8).flat_map(|i| self.number("", &wide(first + i, 16), None)).collect();
            self.node(4, name, &[&8u32.to_le_bytes()[..], &all].concat())
        }

        fn list(&mut self, name: &str, one: &[u8]) -> Vec<u8> {
            let one = self.node(2, "->", one);
            let one = self.node(7, "", &[&[0; 4][..], &one].concat());
            self.node(4, name, &[&1u32.to_le_bytes()[..], &one].concat())
        }
    }

    fn wide(v: u64, size: usize) -> Vec<u8> {
        let mut all = v.to_le_bytes().to_vec();
        all.resize(size, 0);
        all
    }

    fn save() -> Vec<u8> {
        let mut w = Writer::default();
        let money = w.number("money_", &wide(5_000, 32), None);
        let worn = [w.text("name_", "Testament"), w.stats("paramBase_", 40)].concat();
        let hero = [
            w.text("name_", "<font 1>Player</font>"),
            w.text("className_", "Thief"),
            w.number("lv_", &120i32.to_le_bytes(), Some(&99_999_999i32.to_le_bytes())),
            w.number("mana_", &[0xFF; 16], None),
            w.stats("paramBase_", 100),
            w.list("equipItemList_", &worn),
        ]
        .concat();
        let heroes = w.list("charaList_", &hero);
        let item = [w.text("name_", "Mint Gum"), w.stats("paramBase_", 10)].concat();
        let items = w.list("itemList_", &item);
        let tree = w.node(2, "SAVEDATA", &[money, heroes, items].concat());
        let sizes = [1, tree.len(), w.0.len(), 0].map(|v| (v as u32).to_le_bytes()).concat();
        let mut inner = [b"SER\0", &sizes[..], &tree, &w.0].concat();
        inner.resize(50_000, 0);
        ykcmp::pack_nested(&inner).unwrap()
    }

    #[test]
    fn reads_and_writes() {
        let d = save();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Party"], json!({"HL": 5_000}));
        assert_eq!(t.view["Characters"]["1"]["Name"], json!("Player"));
        assert_eq!(t.view["Characters"]["1"]["SPD"], json!(107));
        assert_eq!(t.view["Characters"]["1"].get("Mana"), None);
        assert_eq!(t.view["Items"]["1"]["HP"], json!(10));
        assert_eq!(t.view["Equipment"]["1"], json!({"Character": "Player", "Name": "Testament", "HP": 40, "SP": 41, "ATK": 42, "DEF": 43, "INT": 44, "RES": 45, "HIT": 46, "SPD": 47}));
        t.set("/Equipment/1/ATK", json!(900)).unwrap();
        t.set("/Party/HL", json!(9_000_000_000_000i64)).unwrap();
        t.set("/Characters/1/Level", json!(9_999)).unwrap();
        assert!(t.set("/Characters/1/Level", json!(100_000_000)).is_err());
        let again = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(*again.view, *t.view);
        for end in (0..d.len()).step_by(31) {
            let _ = parse(&d[..end]);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
