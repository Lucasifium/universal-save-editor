//! SuperTux saves (`.stsg`): one Lisp-like list, `(supertux-savegame (version 1) …)`. The old
//! versions keep lives, score and distros at the top, the newer ones coins under `tux`. The
//! levels are in `levels` (old) or under the name of their world map.

use super::spans::{finish, read, Kind, Span};
use crate::i18n::tx;
use crate::tree::{child, unique_key, TreeDoc};
use serde_json::{Map, Value};
use std::ops::Range;

pub const KIND: &str = "SuperTux save";
const HEAD: &str = "(supertux-savegame";
const LEVELS: &str = tx("Levels");
const BONUS: &[&str] = &["none", "growup", "iceflower", "fireflower", "airflower", "earthflower"];
/// Newer versions write the egg by its name, and read both.
const EGG: &[&str] = &["none", "growup", "egg", "iceflower", "fireflower", "airflower", "earthflower"];
/// Key, label and most: the hundredth coin becomes a life in the old versions, and the newer
/// ones stop at 9,999 coins.
const VALUES: [(&str, &str, i64); 4] = [("lives", tx("Lives"), 999), ("score", tx("Score"), i32::MAX as i64), ("distros", tx("Coins"), 99), ("coins", tx("Coins"), 9_999)];

pub fn looks(d: &[u8]) -> bool {
    d.trim_ascii_start().starts_with(HEAD.as_bytes())
}

enum Node {
    /// Without the quotes.
    Word(Range<usize>),
    List(Vec<Node>),
}

/// The list that starts at `at` (behind its bracket), and where it ends.
fn list(d: &[u8], mut at: usize, depth: usize) -> Option<(Vec<Node>, usize)> {
    let mut out = vec![];
    loop {
        match *d.get(at)? {
            b')' => return Some((out, at + 1)),
            b'(' if depth < 32 => {
                let (inner, end) = list(d, at + 1, depth + 1)?;
                out.push(Node::List(inner));
                at = end;
            }
            b'(' => return None,
            b';' => at += d[at..].iter().position(|b| *b == b'\n')?,
            b'"' => {
                let from = at + 1;
                at = from;
                while *d.get(at)? != b'"' {
                    at += if d[at] == b'\\' { 2 } else { 1 };
                }
                out.push(Node::Word(from..at));
                at += 1;
            }
            b if b.is_ascii_whitespace() => at += 1,
            _ => {
                let from = at;
                while !matches!(*d.get(at)?, b'(' | b')' | b'"' | b';') && !d[at].is_ascii_whitespace() {
                    at += 1;
                }
                out.push(Node::Word(from..at));
            }
        }
    }
}

struct Reader<'a> {
    d: &'a [u8],
    spans: Vec<(String, Span)>,
}

impl<'a> Reader<'a> {
    fn word(&self, n: &Node) -> Option<&'a str> {
        match n {
            Node::Word(at) => std::str::from_utf8(&self.d[at.clone()]).ok(),
            Node::List(_) => None,
        }
    }

    /// The first word of a list, and the list.
    fn named<'n>(&self, n: &'n Node) -> Option<(&'a str, &'n [Node])> {
        let Node::List(all) = n else { return None };
        Some((self.word(all.first()?)?, &all[1..]))
    }

    fn put(&mut self, to: &mut Map<String, Value>, group: &str, label: &str, at: Range<usize>, kind: Kind) {
        let Some(v) = read(&self.d[at.clone()], kind) else { return };
        let label = unique_key(to, label);
        to.insert(label.clone(), v.clone());
        let kind = match (kind, v.as_i64()) {
            (Kind::Number(lo, hi), Some(n)) => Kind::Number(lo.min(n), hi.max(n)),
            _ => kind,
        };
        self.spans.push((child(&child("", group), &label), Span { at: vec![at], lengths: vec![], kind }));
    }

    fn player(&mut self, to: &mut Map<String, Value>, nodes: &[Node]) {
        for n in nodes {
            let Some((key, [Node::Word(at), ..])) = self.named(n) else { continue };
            if key == "bonus" {
                self.put(to, "Tux", tx("Bonus"), at.clone(), Kind::Word(if self.d[at.clone()] == *b"egg" { EGG } else { BONUS }));
            } else if let Some((_, label, most)) = VALUES.iter().find(|v| v.0 == key) {
                self.put(to, "Tux", label, at.clone(), Kind::Number(0, *most));
            }
        }
    }

    fn levels(&mut self, to: &mut Map<String, Value>, nodes: &[Node], depth: usize) {
        for n in nodes {
            let Some((head, inner)) = self.named(n) else { continue };
            let head = head.to_string();
            let (mut name, mut solved) = ((head != "level").then_some(head), None);
            for i in inner {
                match self.named(i) {
                    Some(("name", [w, ..])) => name = self.word(w).map(str::to_string),
                    Some(("solved", [Node::Word(at), ..])) if self.d[at.start] == b'#' => solved = Some(at.start + 1..at.end),
                    _ => {}
                }
            }
            match (name, solved) {
                (Some(name), Some(at)) => self.put(to, LEVELS, name.trim_end_matches(".stl"), at, Kind::Letter),
                _ if depth < 6 => self.levels(to, inner, depth + 1),
                _ => {}
            }
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    tree(d).ok_or_else(|| problem!(OtherFile, "not a whole SuperTux save").into())
}

fn tree(d: &[u8]) -> Option<TreeDoc> {
    let start = d.iter().position(|b| *b == b'(')?;
    let (all, _) = list(d, start + 1, 0)?;
    let mut r = Reader { d, spans: vec![] };
    let (mut tux, mut levels) = (Map::new(), Map::new());
    r.player(&mut tux, &all[1..]);
    for n in &all[1..] {
        match r.named(n) {
            Some(("tux", inner)) => r.player(&mut tux, inner),
            Some(_) => r.levels(&mut levels, std::slice::from_ref(n), 0),
            None => {}
        }
    }
    let mut view = Map::new();
    for n in &all[1..] {
        if let Some(("title", [w, ..])) = r.named(n) {
            view.insert("Title".into(), r.word(w)?.into());
        }
    }
    view.insert("Tux".into(), Value::Object(tux));
    if !levels.is_empty() {
        view.insert(LEVELS.into(), Value::Object(levels));
    }
    (!r.spans.is_empty()).then(|| finish(d, Value::Object(view), r.spans, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const OLD: &str = "(supertux-savegame\n  (version 1)\n  (title  \"Icyisland - 2/26\")\n  (lives   4)\n  (score   1200)\n  (distros 13)\n  (tux (x 4) (y 6)\n       (back \"south\")\n       (bonus \"growup\"))\n  (levels\n     (level (name \"world1/level1.stl\")\n            (solved #t))\n     (level (name \"world1/level2.stl\")\n            (solved #f))\n   )\n )\n\n;; EOF ;;\n";
    const NEW: &str = "(supertux-savegame (version 1) (tux (coins 150) (bonus \"none\")) (state (worlds (\"world1/worldmap.stwm\" (tux (x 1.5)) (levels (\"intro.stl\" (perfect #f) (solved #t)))))))";

    #[test]
    fn both_versions_are_edited_in_place() {
        let mut t = parse(OLD.as_bytes()).unwrap();
        assert_eq!(t.view["Tux"], json!({"Lives": 4, "Score": 1200, "Coins": 13, "Bonus": "growup"}));
        assert_eq!(t.view[LEVELS], json!({"world1/level1": true, "world1/level2": false}));
        t.set("/Tux/Lives", 99.into()).unwrap();
        t.set("/Tux/Bonus", "fireflower".into()).unwrap();
        t.set("/Levels/world1~1level2", true.into()).unwrap();
        assert!(t.set("/Tux/Coins", 100.into()).is_err());
        let want = OLD.replace("(lives   4)", "(lives   99)").replace("growup", "fireflower").replace("#f", "#t");
        assert_eq!(String::from_utf8(t.to_bytes().unwrap()).unwrap(), want);
        let t = parse(NEW.as_bytes()).unwrap();
        assert_eq!((&t.view["Tux"]["Coins"], &t.view[LEVELS]), (&json!(150), &json!({"intro": true})));
        for end in 0..NEW.len() {
            assert!(parse(&NEW.as_bytes()[..end]).is_err());
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("slot1.stsg", OLD.as_bytes(), 200);
    }
}
