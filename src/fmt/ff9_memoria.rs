//! Final Fantasy IX with the Memoria engine mod (`SavedData_ww_Memoria_<slot>_<file>.dat`): the
//! saved game as a plain tree of named values, without encryption or checksum. Each value starts
//! with its type as a 32-bit number. The layout follows the Memoria engine's writer
//! (SimpleJSON's binary form, MIT licence).

use super::fields::{Builder, Checksum, Kind};
use super::ff9_tables::ITEMS;
use crate::tree::TreeDoc;

const MOST_DEPTH: usize = 16;
const MOST_GIL: i64 = 9_999_999;

/// A value of the file; numbers remember where they are.
enum Node {
    Map(Vec<(String, Node)>),
    List(Vec<Node>),
    Int(usize),
    Text(String),
    Other,
}

impl Node {
    fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Map(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn list(&self) -> &[Node] {
        match self {
            Node::List(l) => l,
            _ => &[],
        }
    }

    fn at(&self) -> Option<usize> {
        match self {
            Node::Int(at) => Some(*at),
            _ => None,
        }
    }
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let b = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(b)
    }

    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    /// Text with its length ahead of it, seven bits to a byte.
    fn text(&mut self) -> Option<String> {
        let mut n = 0usize;
        for shift in (0..28).step_by(7) {
            let b = self.take(1)?[0];
            n |= usize::from(b & 127) << shift;
            if b < 128 {
                return String::from_utf8(self.take(n)?.to_vec()).ok();
            }
        }
        None
    }

    fn node(&mut self, depth: usize) -> Option<Node> {
        if depth > MOST_DEPTH {
            return None;
        }
        Some(match self.number()? {
            1 => {
                let n = self.number()?;
                Node::List((0..n).map(|_| self.node(depth + 1)).collect::<Option<_>>()?)
            }
            2 => {
                let n = self.number()?;
                Node::Map((0..n).map(|_| Some((self.text()?, self.node(depth + 1)?))).collect::<Option<_>>()?)
            }
            3 => Node::Text(self.text()?),
            4 => {
                let at = self.at;
                self.take(4)?;
                Node::Int(at)
            }
            5 => self.take(8).map(|_| Node::Other)?,
            6 => self.take(1).map(|_| Node::Other)?,
            7 => self.take(4).map(|_| Node::Other)?,
            _ => return None,
        })
    }
}

fn read(d: &[u8]) -> Option<Node> {
    if !d.starts_with(&[2, 0, 0, 0]) {
        return None;
    }
    let mut r = Reader { d, at: 0 };
    let root = r.node(0)?;
    (r.at == d.len()).then_some(root)
}

pub fn looks(d: &[u8]) -> bool {
    read(d).is_some_and(|r| r.get("40000_Common").is_some_and(|c| c.get("players").is_some() && c.get("gil").and_then(Node::at).is_some()))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let root = read(d).filter(|_| looks(d)).ok_or(problem!(OtherFile, "not a Final Fantasy IX save"))?;
    let common = root.get("40000_Common").ok_or(problem!(OtherFile, "not a Final Fantasy IX save"))?;
    let int = |at: usize| i64::from(i32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]));
    let mut b = Builder::new(d);
    let sl = "Saved game";
    // A number the file holds, shown with these limits, or wider ones if it is already past them.
    let field = |b: &mut Builder, path: &[&str], node: Option<&Node>, lo: i64, hi: i64| {
        if let Some(at) = node.and_then(Node::at) {
            b.ranged(path, at, Kind::I32, lo.min(int(at)), hi.max(int(at)));
        }
    };
    field(&mut b, &[sl, "Gil"], common.get("gil"), 0, MOST_GIL);
    let games = root.get("30000_MiniGame");
    for (label, node) in [
        ("Frogs caught", common.get("frog_no")),
        ("Successful steals", common.get("steal_no")),
        ("Dragons defeated", common.get("dragon_no")),
        ("Escapes", common.get("escape_no")),
        ("Card games won", games.and_then(|g| g.get("sWin"))),
        ("Card games lost", games.and_then(|g| g.get("sLose"))),
        ("Card games drawn", games.and_then(|g| g.get("sDraw"))),
    ] {
        field(&mut b, &[sl, "Records", label], node, 0, 9999);
    }
    let mut seen = std::collections::HashSet::new();
    for item in common.get("items").map_or(&[][..], Node::list) {
        let Some(id) = item.get("id").and_then(Node::at).and_then(|at| usize::try_from(int(at)).ok()).filter(|&id| id < ITEMS.len()) else { continue };
        if seen.insert(id) {
            field(&mut b, &[sl, "Items", ITEMS[id]], item.get("count"), 1, 99);
        }
    }
    let mut names = std::collections::HashSet::new();
    for (i, p) in common.get("players").map_or(&[][..], Node::list).iter().enumerate() {
        let own = match p.get("name") {
            Some(Node::Text(s)) if !s.trim().is_empty() => s.trim().replace('/', " "),
            _ => "Character".to_string(),
        };
        let who = if names.insert(own.clone()) { own } else { format!("{own} ({})", i + 1) };
        let path = |k| [sl, "Party", who.as_str(), k];
        let part = |group: &str, key: &str| p.get(group).and_then(|g| g.get(key));
        field(&mut b, &path("Level"), p.get("level"), 1, 99);
        field(&mut b, &path("Experience"), p.get("exp"), 0, 9_999_999);
        for (label, group, key, lo, hi) in [("HP", "cur", "hp", 0, 9999), ("Max HP", "max", "hp", 1, 9999), ("MP", "cur", "mp", 0, 999), ("Max MP", "max", "mp", 0, 999)] {
            field(&mut b, &path(label), part(group, key), lo, hi);
        }
        for (label, key, hi) in [("Strength", "str", 99), ("Magic", "mgc", 99), ("Spirit", "wpr", 50), ("Speed", "dex", 50)] {
            field(&mut b, &path(label), part("basis", key), 1, hi);
        }
        // The game keeps the maximums and the four attributes a second time, with what
        // equipment and abilities add. Where the two are equal they stay so.
        for (label, group, key, copy) in [
            ("Max HP", "max", "hp", part("basis", "max_hp")),
            ("Max MP", "max", "mp", part("basis", "max_mp")),
            ("Strength", "basis", "str", part("elem", "str")),
            ("Magic", "basis", "mgc", part("elem", "mgc")),
            ("Spirit", "basis", "wpr", part("elem", "wpr")),
            ("Speed", "basis", "dex", part("elem", "dex")),
        ] {
            if let (Some(a), Some(c)) = (part(group, key).and_then(Node::at), copy.and_then(Node::at)) {
                if int(a) == int(c) {
                    b.mirror(&path(label), c);
                }
            }
        }
    }
    Ok(b.finish("Final Fantasy IX save", Checksum::None).with_note(crate::i18n::tx("Close the game first. The save has no checksum.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str, out: &mut Vec<u8>) {
        out.push(s.len() as u8);
        out.extend(s.as_bytes());
    }

    fn map(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut out = [2u32.to_le_bytes(), (entries.len() as u32).to_le_bytes()].concat();
        for (k, v) in entries {
            text(k, &mut out);
            out.extend(v);
        }
        out
    }

    fn list(entries: &[Vec<u8>]) -> Vec<u8> {
        [1u32.to_le_bytes().to_vec(), (entries.len() as u32).to_le_bytes().to_vec(), entries.concat()].concat()
    }

    fn int(v: i32) -> Vec<u8> {
        [4u32.to_le_bytes(), v.to_le_bytes()].concat()
    }

    fn word(s: &str) -> Vec<u8> {
        let mut out = 3u32.to_le_bytes().to_vec();
        text(s, &mut out);
        out
    }

    fn sample() -> Vec<u8> {
        let stats = |n: i32| map(&[("dex", int(n)), ("str", int(21)), ("mgc", int(18)), ("wpr", int(23))]);
        let player = map(&[
            ("name", word("Zidane")),
            ("level", int(1)),
            ("exp", int(0)),
            ("cur", map(&[("hp", int(105)), ("mp", int(36))])),
            ("max", map(&[("hp", int(105)), ("mp", int(36))])),
            ("basis", map(&[("max_hp", int(105)), ("max_mp", int(36)), ("dex", int(23)), ("str", int(21)), ("mgc", int(18)), ("wpr", int(23))])),
            ("elem", stats(23)),
        ]);
        let item = map(&[("id", int(236)), ("count", int(7))]);
        map(&[("40000_Common", map(&[("players", list(&[player])), ("gil", int(500)), ("frog_no", int(0)), ("items", list(&[item]))]))])
    }

    #[test]
    fn gil_items_and_characters() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Saved game/Gil").unwrap(), 500);
        assert_eq!(doc.view.pointer("/Saved game/Party/Zidane/Level").unwrap(), 1);
        assert_eq!(doc.view.pointer(&format!("/Saved game/Items/{}", ITEMS[236])).unwrap(), 7);
        doc.set("/Saved game/Gil", 9_999_999.into()).unwrap();
        doc.set("/Saved game/Party/Zidane/Max HP", 9999.into()).unwrap();
        assert!(doc.set("/Saved game/Party/Zidane/Level", 100.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let again = parse(&out).unwrap();
        assert_eq!(*again.view, *doc.view);
        // The second copy of the maximum follows.
        let root = read(&out).unwrap();
        let p = &root.get("40000_Common").unwrap().get("players").unwrap().list()[0];
        let at = p.get("basis").unwrap().get("max_hp").unwrap().at().unwrap();
        assert_eq!(out[at..at + 4], 9999i32.to_le_bytes());
    }

    #[test]
    fn cut_and_foreign_files_are_refused() {
        let d = sample();
        for n in 0..d.len() {
            assert!(!looks(&d[..n]));
        }
        assert!(!looks(&[d.clone(), vec![0]].concat()));
        assert!(!looks(&map(&[("a", int(1))])));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
