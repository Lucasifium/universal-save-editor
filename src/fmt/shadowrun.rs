//! Shadowrun Returns, Dragonfall and Hong Kong saves (`.sav`): one Protocol Buffers message.
//!
//! Field 2 is the campaign's title and each field 7 is a point the game can go back to, oldest
//! first: its title (1), the runner (3), the scene (4) and the nuyen (9). In the runner, field 4
//! holds the points put into attributes (1), without the 1 everyone starts with or what the
//! metatype and cyberware add. The game leaves out numbers that are 0.
//!
//! Found by comparing public saves with the table of totals the game keeps in each point.

use crate::tree::{int_in, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

pub const RETURNS: &str = "Shadowrun Returns save";
pub const DRAGONFALL: &str = "Shadowrun: Dragonfall save";
pub const HONG_KONG: &str = "Shadowrun: Hong Kong save";

const POINT: u64 = 7;
const RUNNER: u64 = 3;
const SHEET: u64 = 4;
const NUYEN: u64 = 9;
const ATTRIBUTES: [&str; 6] = ["Body", "Quickness", "Strength", "Charisma", "Intelligence", "Willpower"];
/// A human can go from 1 to 9; every other metatype reaches at least as many points.
const MOST_POINTS: i64 = 8;
const MOST_NUYEN: i64 = 999_999;

fn varint(d: &[u8], at: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *d.get(*at)?;
        *at += 1;
        v |= u64::from(b & 0x7f) << shift;
        if b < 0x80 {
            return Some(v);
        }
    }
    None
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

/// One field of a message: its number and wire type, where it starts and ends, and where its
/// contents start.
struct Field {
    number: u64,
    wire: u64,
    start: usize,
    body: usize,
    end: usize,
}

/// The fields of a message, or None when the bytes aren't one.
fn fields(d: &[u8]) -> Option<Vec<Field>> {
    let mut out = vec![];
    let mut at = 0;
    while at < d.len() {
        let start = at;
        let key = varint(d, &mut at)?;
        let (number, wire) = (key >> 3, key & 7);
        if number == 0 {
            return None;
        }
        let mut body = at;
        match wire {
            0 => {
                varint(d, &mut at)?;
            }
            1 => at += 8,
            5 => at += 4,
            2 => {
                let len = varint(d, &mut at)? as usize;
                body = at;
                at = at.checked_add(len)?;
            }
            _ => return None,
        }
        if at > d.len() {
            return None;
        }
        out.push(Field { number, wire, start, body, end: at });
    }
    Some(out)
}

fn message<'a>(d: &'a [u8], number: u64) -> Option<&'a [u8]> {
    fields(d)?.iter().find(|f| f.number == number && f.wire == 2).map(|f| &d[f.body..f.end])
}

fn number(d: &[u8], number: u64) -> Option<u64> {
    let f = fields(d)?;
    let mut at = f.iter().find(|f| f.number == number && f.wire == 0)?.body;
    varint(d, &mut at)
}

fn text(d: &[u8], number: u64) -> Option<String> {
    message(d, number).and_then(|b| std::str::from_utf8(b).ok()).map(str::to_string)
}

/// `d` with its number `number` set to `v` (put in, in order, when it was left out).
fn with_number(d: &[u8], number: u64, v: u64) -> Option<Vec<u8>> {
    let all = fields(d)?;
    let (from, to) = match all.iter().find(|f| f.number == number && f.wire == 0) {
        Some(f) => (f.start, f.end),
        None => {
            let at = all.iter().find(|f| f.number > number).map_or(d.len(), |f| f.start);
            (at, at)
        }
    };
    let mut out = d[..from].to_vec();
    put_varint(&mut out, number << 3);
    put_varint(&mut out, v);
    out.extend(&d[to..]);
    Some(out)
}

/// `d` with the contents of `f` replaced.
fn with_body(d: &[u8], f: &Field, body: &[u8]) -> Vec<u8> {
    let mut out = d[..f.start].to_vec();
    put_varint(&mut out, f.number << 3 | 2);
    put_varint(&mut out, body.len() as u64);
    out.extend(body);
    out.extend(&d[f.end..]);
    out
}

fn with_attribute(point: &[u8], attribute: u64, v: u64) -> Option<Vec<u8>> {
    let mut parts = vec![(point.to_vec(), RUNNER)];
    for next in [SHEET, 1] {
        let (d, number) = parts.last()?;
        let inner = message(d, *number)?.to_vec();
        parts.push((inner, next));
    }
    let innermost = message(&parts[2].0, 1)?;
    let mut body = with_number(innermost, attribute, v)?;
    for (d, number) in parts.iter().rev() {
        let all = fields(d)?;
        let f = all.iter().find(|f| f.number == *number && f.wire == 2)?;
        body = with_body(d, f, &body);
    }
    Some(body)
}

#[derive(Clone, Copy, Debug)]
struct Leaf {
    point: usize,
    /// None is the nuyen, else the attribute's field number.
    attribute: Option<u64>,
}

#[derive(Clone, Debug)]
struct Back {
    data: Vec<u8>,
    leaves: Vec<Leaf>,
}

impl Backend for Back {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.data.clone());
        }
        let bad = || "this save can't be written".to_string();
        let all = fields(&self.data).ok_or_else(bad)?;
        let mut points: Vec<Vec<u8>> = all.iter().filter(|f| f.number == POINT && f.wire == 2).map(|f| self.data[f.body..f.end].to_vec()).collect();
        for (id, v) in changes {
            let leaf = self.leaves[*id];
            let v = v.as_u64().ok_or("this value must be a whole number")?;
            let point = points.get_mut(leaf.point).ok_or_else(bad)?;
            *point = match leaf.attribute {
                None => with_number(point, NUYEN, v),
                Some(a) => with_attribute(point, a, v),
            }
            .ok_or_else(bad)?;
        }
        let mut out = Vec::with_capacity(self.data.len() + 64);
        let mut next = points.iter();
        for f in &all {
            if f.number == POINT && f.wire == 2 {
                let body = next.next().ok_or_else(bad)?;
                put_varint(&mut out, POINT << 3 | 2);
                put_varint(&mut out, body.len() as u64);
                out.extend(body);
            } else {
                out.extend(&self.data[f.start..f.end]);
            }
        }
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let most = if self.leaves[leaf].attribute.is_some() { MOST_POINTS } else { MOST_NUYEN };
        int_in(v, 0, i128::from(most), "This value").map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// The campaign's title and the points, when `d` is one of these saves.
fn open(d: &[u8]) -> Option<(String, Vec<&[u8]>)> {
    // Field 1, a short text (the save's own name), then field 2, the title.
    if d.len() < 64 || d[0] != 0x0a || !(4..=80).contains(&d[1]) || *d.get(2 + d[1] as usize)? != 0x12 {
        return None;
    }
    let all = fields(d)?;
    let points: Vec<&[u8]> = all.iter().filter(|f| f.number == POINT && f.wire == 2).map(|f| &d[f.body..f.end]).collect();
    let runner = message(points.last()?, RUNNER)?;
    message(message(runner, SHEET)?, 1)?;
    text(points.last()?, 4)?;
    Some((text(d, 2)?, points))
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

fn kind_of(title: &str, points: &[&[u8]]) -> &'static str {
    if title.contains("Dragonfall") {
        return DRAGONFALL;
    }
    // A campaign made by players: the build the game wrote ends in its date.
    let year = points.last().and_then(|p| text(p, 121)).and_then(|b| b.rsplit("- ").next()?.get(..4)?.parse::<u32>().ok()).unwrap_or(0);
    if title.contains("Hong Kong") || (year >= 2015 && text(points[0], 121).is_some_and(|b| !b.contains("dfdc"))) {
        HONG_KONG
    } else if year >= 2015 {
        DRAGONFALL
    } else {
        RETURNS
    }
}

/// A scene id as words, without its act and part numbers: "a3_HK_Hub" is "HK Hub",
/// "a2_WalledCity_s1" is "Walled City".
fn scene_name(id: &str) -> String {
    let number = |p: &str| p.is_ascii() && (2..4).contains(&p.len()) && p[1..].bytes().all(|b| b.is_ascii_digit());
    let mut parts: Vec<&str> = id.split('_').filter(|p| !p.is_empty()).collect();
    if parts.len() > 1 && number(parts[0]) {
        parts.remove(0);
    }
    if parts.len() > 1 && parts.last().is_some_and(|p| number(p)) {
        parts.pop();
    }
    let mut out = String::new();
    for c in parts.join(" ").chars() {
        if c.is_uppercase() && out.ends_with(char::is_lowercase) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let (title, points) = open(d)?;
    let mut leaves = vec![];
    let mut editable: HashMap<String, usize> = HashMap::new();
    let mut read = |n: usize, point: &[u8], at: &str| -> Option<Map<String, Value>> {
        let runner = message(point, RUNNER)?;
        let scene = text(point, 4)?;
        let mut row = Map::new();
        let named = text(point, 1).map(|t| t.trim().to_string()).filter(|t| !t.is_empty() && !t.contains("$("));
        row.insert("Scene".into(), named.unwrap_or_else(|| scene_name(&scene)).into());
        if let Some(name) = text(runner, 8) {
            row.insert("Runner".into(), name.into());
        }
        let mut add = |name: &str, v: u64, most: i64, attribute: Option<u64>| {
            row.insert(name.into(), v.into());
            if v <= most as u64 {
                editable.insert(format!("{at}/{name}"), leaves.len());
                leaves.push(Leaf { point: n, attribute });
            }
        };
        add("Nuyen", number(point, NUYEN).unwrap_or(0), MOST_NUYEN, None);
        if let Some(points) = message(runner, SHEET).and_then(|s| message(s, 1)) {
            for (i, name) in ATTRIBUTES.iter().enumerate() {
                let a = i as u64 + 1;
                add(name, number(points, a).unwrap_or(0), MOST_POINTS, Some(a));
            }
        }
        Some(row)
    };
    let last = points.len() - 1;
    let latest = read(last, points[last], "/Latest")?;
    let mut earlier = Map::new();
    for (n, point) in points[..last].iter().enumerate().rev() {
        let key = (n + 1).to_string();
        if let Some(row) = read(n, point, &format!("/Earlier points/{key}")) {
            earlier.insert(key, row.into());
        }
    }
    let mut root = Map::new();
    root.insert("Campaign".into(), title.clone().into());
    root.insert("Latest".into(), latest.into());
    root.insert("Earlier points".into(), earlier.into());
    let kind = kind_of(&title, &points);
    Some(TreeDoc::new(Value::Object(root), editable, kind, Box::new(Back { data: d.to_vec(), leaves })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(out: &mut Vec<u8>, number: u64, body: &[u8]) {
        put_varint(out, number << 3 | 2);
        put_varint(out, body.len() as u64);
        out.extend(body);
    }

    fn made_up(title: &str) -> Vec<u8> {
        let mut d = vec![];
        put(&mut d, 1, b"0123456789abcdef0123456789abcdef");
        put(&mut d, 2, title.as_bytes());
        for nuyen in [0u64, 1250] {
            let attributes = [8, 3, 32, 2, 72, 5]; // body 3, charisma 2, field 9 is 5
            let mut sheet = vec![];
            put(&mut sheet, 1, &attributes);
            let mut runner = vec![];
            put(&mut runner, 1, b"ElfMale");
            put(&mut runner, SHEET, &sheet);
            put(&mut runner, 8, b"Runner");
            let mut point = vec![];
            put(&mut point, 1, b"DOWN AND OUT");
            put(&mut point, RUNNER, &runner);
            put(&mut point, 4, b"c01-s1");
            if nuyen > 0 {
                point.extend([72]);
                put_varint(&mut point, nuyen);
            }
            point.extend([104, 2]);
            put(&mut point, 121, b"master1 - 20140711-1119");
            put(&mut d, POINT, &point);
        }
        d.extend([80, 1]);
        d
    }

    #[test]
    fn scene_ids_read_as_words() {
        for (id, name) in [("a3_HK_Hub", "HK Hub"), ("a2_WalledCity_s1", "Walled City"), ("Is0belTrust_s1", "Is0bel Trust"), ("c01-s1", "c01-s1")] {
            assert_eq!(scene_name(id), name);
        }
    }

    #[test]
    fn reads_and_edits_with_new_lengths() {
        let d = made_up("The Dead Man's Switch");
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, RETURNS);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Latest/Nuyen"), Some(&Value::from(1250)));
        assert_eq!(doc.view.pointer("/Latest/Body"), Some(&Value::from(3)));
        assert_eq!(doc.view.pointer("/Earlier points/1/Nuyen"), Some(&Value::from(0)));
        assert!(doc.set("/Latest/Body", Value::from(9)).is_err());
        doc.set("/Latest/Nuyen", Value::from(500_000)).unwrap();
        doc.set("/Latest/Quickness", Value::from(8)).unwrap();
        doc.set("/Latest/Body", Value::from(4)).unwrap();
        doc.set("/Earlier points/1/Nuyen", Value::from(300)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        // Putting everything back gives the same numbers again.
        let mut back = parse(&out).unwrap();
        back.set("/Latest/Nuyen", Value::from(1250)).unwrap();
        back.set("/Latest/Body", Value::from(3)).unwrap();
        assert_eq!(back.view.pointer("/Latest/Charisma"), Some(&Value::from(2)));
    }

    #[test]
    fn the_games_are_told_apart() {
        assert_eq!(parse(&made_up("Shadowrun: Hong Kong")).unwrap().kind_name, HONG_KONG);
        assert_eq!(parse(&made_up("Shadowrun: Dragonfall - Director's Cut")).unwrap().kind_name, DRAGONFALL);
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = made_up("The Dead Man's Switch");
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
        assert!(!looks(&d[..d.len() - 30]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made_up", &made_up("The Dead Man's Switch"), 30);
        crate::edit_fuzz::edits_hold("made_up", &made_up("Shadowrun: Hong Kong"), 30);
    }
}
