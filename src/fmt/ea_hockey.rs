//! Rosters of NHL 06 and NHL 07 (PlayStation 2).
//!
//! A list names the tables with where each starts, counted from the end of the list, and its
//! length. A table opens with its record length in bytes, how many records it has room for and
//! how many it uses, then its fields: type, first bit, four letters and width in bits.
//! NHL 06 has the sum of all bytes in front, NHL 07 the header of EA's "MC02" container.

use super::bytes::{le16, le32, put32, size_at, u32_at};
use super::deadspace2::mc02_sum;
use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND_06: &str = "NHL 06 roster";
pub const KIND_07: &str = "NHL 07 roster";

const SIZE_06: usize = 384_440;
const SIZE_07: usize = 482_976;
const TABLE: usize = 32;
const FIELD: usize = 16;

/// Ratings are kept without the 50 that every one starts from: 0 to 49 stands for 50 to 99.
const BASE: i64 = 50;
const SKATER: [(&str, &str); 20] = [
    ("Speed", "SPEE"),
    ("Acceleration", "ACCE"),
    ("Agility", "AGIL"),
    ("Balance", "BALA"),
    ("Endurance", "ENDU"),
    ("Puck control", "PUCK"),
    ("Deking", "DEKG"),
    ("Passing", "PASS"),
    ("Slap shot power", "SPOW"),
    ("Slap shot accuracy", "SACC"),
    ("Wrist shot power", "WPOW"),
    ("Wrist shot accuracy", "WACC"),
    ("Faceoffs", "FACE"),
    ("Checking", "CHKG"),
    ("Toughness", "TOUG"),
    ("Aggression", "AGGR"),
    ("Penalties", "PENA"),
    ("Injury", "INJU"),
    ("Potential", "POTE"),
    ("Hero", "HERO"),
];
const GOALIE: [(&str, &str); 16] = [
    ("Speed", "SPEE"),
    ("Agility", "AGIL"),
    ("Endurance", "ENDU"),
    ("Glove side high", "GSH_"),
    ("Glove side low", "GSL_"),
    ("Stick side high", "SSH_"),
    ("Stick side low", "SSL_"),
    ("Five hole", "5HOL"),
    ("Breakaway", "BRKA"),
    ("Rebound control", "REBC"),
    ("Shot recovery", "SREC"),
    ("Poke check", "POKE"),
    ("Passing", "PASS"),
    ("Intelligence", "INTE"),
    ("Toughness", "TOUG"),
    ("Potential", "POTE"),
];
const POSITIONS: [&str; 5] = ["Center", "Left wing", "Right wing", "Defense", "Goalie"];

struct Table {
    records: usize,
    length: usize,
    count: usize,
    fields: HashMap<[u8; 4], (usize, usize)>,
}

impl Table {
    /// The table called `name`, with every length checked.
    fn find(d: &[u8], name: &[u8; 4]) -> Option<Table> {
        let list = list(d)?;
        let entry = |at: usize| d.get(at..at + FIELD).filter(|e| matches!(e[4], 0 | 1) && e[5..8] == *b"BD\0");
        let count = (0..64).take_while(|i| entry(list + i * FIELD).is_some()).count();
        let at = (0..count).map(|i| list + i * FIELD).find(|at| d[*at..at + 4] == *name)?;
        let from = (list + count * FIELD).checked_add(size_at(d, at + 8)?)?;
        let head = d.get(from..from.checked_add(TABLE)?)?;
        let (length, room, used, fields) = (le32(head, 12) as usize, le16(head, 20).into(), le16(head, 22).into(), usize::from(head[28]));
        let records = from + TABLE + fields * FIELD;
        if used > room || records.checked_add(length.checked_mul(room)?)? > d.len() {
            return None;
        }
        let fields = (0..fields)
            .map(|i| {
                let f = from + TABLE + i * FIELD;
                let (bit, width) = (le32(d, f + 4) as usize, le32(d, f + 12) as usize);
                let name: [u8; 4] = d[f + 8..f + 12].try_into().ok()?;
                (bit.checked_add(width)? <= length * 8).then_some((name, (bit, width)))
            })
            .collect::<Option<_>>()?;
        Some(Table { records, length, count: used, fields })
    }

    /// Four bytes with the whole field in them, how far up it starts there and its width.
    fn place(&self, row: usize, name: &str) -> Option<(usize, u32, u32)> {
        let (bit, width) = *self.fields.get(name.as_bytes())?;
        let byte = (bit / 8).min(self.length.checked_sub(4)?);
        let shift = bit - byte * 8;
        (shift + width <= 32 && width < 32).then_some((self.records + row * self.length + byte, shift as u32, width as u32))
    }

    fn number(&self, d: &[u8], row: usize, name: &str) -> Option<u32> {
        let (at, shift, width) = self.place(row, name)?;
        Some(u32_at(d, at)? >> shift & ((1 << width) - 1))
    }

    fn text(&self, d: &[u8], row: usize, name: &str) -> Option<String> {
        let (bit, width) = *self.fields.get(name.as_bytes())?;
        let at = self.records + row * self.length + bit / 8;
        Some(d.get(at..at + width / 8)?.iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect())
    }
}

/// Where the list of tables starts, for a file of the right size.
fn list(d: &[u8]) -> Option<usize> {
    match d.len() {
        SIZE_06 => Some(4),
        SIZE_07 if d.starts_with(b"20CM") => Some(0x24),
        _ => None,
    }
}

fn fix(d: &mut Vec<u8>) {
    if d.len() == SIZE_06 {
        let sum = d[4..].iter().fold(0u32, |n, b| n.wrapping_add(u32::from(*b)));
        return put32(d, 0, sum);
    }
    let body = mc02_sum(&d[28..]);
    put32(d, 20, body);
    let head = mc02_sum(&d[..24]);
    put32(d, 24, head);
}

fn summed(d: &[u8]) -> bool {
    let mut again = d.to_vec();
    fix(&mut again);
    again == d
}

pub fn looks(d: &[u8]) -> bool {
    list(d).is_some() && [b"SPBT", b"SPAI", b"SGAI"].iter().all(|t| Table::find(d, t).is_some_and(|t| t.count > 0)) && summed(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let find = |name| Table::find(d, name).ok_or(problem!(OtherFile, "not a roster of NHL 06 or NHL 07"));
    let people = find(b"SPBT")?;
    let mut b = Builder::new(d);
    b.info(&["Info", "Players"], people.count);
    let rows: HashMap<u32, usize> = (0..people.count).filter_map(|i| Some((people.number(d, i, "INDX")?, i))).collect();
    for (group, ratings, columns) in [("Skaters", find(b"SPAI")?, &SKATER[..]), ("Goalies", find(b"SGAI")?, &GOALIE[..])] {
        let mut seen = vec![];
        for i in 0..ratings.count {
            let Some(&who) = ratings.number(d, i, "INDX").and_then(|n| rows.get(&n)) else { continue };
            let names = ["FNME", "LNME"].map(|n| people.text(d, who, n).unwrap_or_default());
            let name = unique(&mut seen, names.join(" ").trim());
            let position = people.number(d, who, "POS_").and_then(|p| POSITIONS.get(p as usize)).unwrap_or(&"-");
            b.info(&[group, &name, "Position"], *position);
            let of_player = [("Jersey number", "JERS", 0, 0, 99), ("Height (inches)", "HEIG", 54, 60, 85), ("Weight (lb)", "WEIG", 150, 150, 405)];
            let rated = columns.iter().map(|(label, field)| (&ratings, i, (*label, *field, BASE, BASE, 99)));
            for (t, row, (label, field, bias, lo, hi)) in of_player.map(|c| (&people, who, c)).into_iter().chain(rated) {
                let (at, shift, width) = t.place(row, field).ok_or(problem!(Layout, "an unknown player layout"))?;
                b.bits(&[group, &name, label], at, Kind::U32, shift, width, bias, lo, hi);
            }
        }
    }
    let kind = if d.len() == SIZE_06 { KIND_06 } else { KIND_07 };
    Ok(b.finish(kind, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up roster with one skater and one goalie.
#[cfg(test)]
pub(crate) fn sample(size: usize) -> Vec<u8> {
    let put_table = |fields: Vec<(&str, usize)>, rows: usize| {
        let bits = fields.iter().map(|f| f.1).sum::<usize>();
        let length = bits.div_ceil(32) * 4;
        let mut t = vec![0; TABLE];
        put32(&mut t, 12, length as u32);
        t[20] = rows as u8;
        t[22] = rows as u8;
        t[28] = fields.len() as u8;
        let mut bit = 0;
        for (name, width) in fields {
            let kind = if width > 32 { 0u32 } else { 3 };
            t.extend([kind.to_le_bytes(), (bit as u32).to_le_bytes()].concat());
            t.extend(name.bytes());
            t.extend((width as u32).to_le_bytes());
            bit += width;
        }
        let at = t.len();
        t.resize(at + rows * length, 0);
        (t, at, length)
    };
    let (mut people, at, length) = put_table(vec![("FNME", 160), ("LNME", 160), ("INDX", 13), ("JERS", 7), ("HEIG", 5), ("POS_", 3), ("WEIG", 8)], 2);
    for i in 0..2 {
        let row = at + i * length;
        people[row] = b'A' + i as u8;
        put32(&mut people, row + 40, i as u32 | 20 << 20 | (i as u32 * 4) << 25);
    }
    let rated = |columns: &[(&'static str, &'static str)], who: u32| {
        let (mut t, at, _) = put_table([("INDX", 13)].into_iter().chain(columns.iter().map(|c| (c.1, 6))).collect(), 1);
        put32(&mut t, at, who);
        t
    };
    let tables = [("SPBT", people), ("SPAI", rated(&SKATER, 0)), ("SGAI", rated(&GOALIE, 1))];
    let mut d = vec![0; if size == SIZE_06 { 4 } else { 0x24 }];
    if size == SIZE_07 {
        d[..4].copy_from_slice(b"20CM");
        put32(&mut d, 4, size as u32);
        put32(&mut d, 12, size as u32 - 28);
    }
    let mut from = 0;
    for (name, t) in &tables {
        d.extend(name.bytes());
        d.extend(b"\x01BD\0");
        d.extend([(from as u32).to_le_bytes(), (t.len() as u32).to_le_bytes()].concat());
        from += t.len();
    }
    d.extend(tables.into_iter().flat_map(|t| t.1));
    d.resize(size, 0);
    fix(&mut d);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_edits_both_years() {
        for size in [SIZE_06, SIZE_07] {
            let d = sample(size);
            assert!(looks(&d) && !looks(&d[1..]));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Goalies"]["B"]["Position"], "Goalie");
            assert_eq!(doc.view["Skaters"]["A"]["Height (inches)"], 74);
            doc.set("/Goalies/B/Five hole", 99.into()).unwrap();
            assert!(doc.set("/Goalies/B/Five hole", 100.into()).is_err());
            let new = doc.to_bytes().unwrap();
            let again = parse(&new).unwrap();
            assert!(looks(&new));
            assert_eq!((&again.view["Goalies"]["B"]["Five hole"], &again.view["Goalies"]["B"]["Breakaway"]), (&99.into(), &50.into()));
        }
    }

    #[test]
    fn damaged_files_do_no_harm() {
        let d = sample(SIZE_06);
        for i in 0..1200 {
            let mut bad = d.clone();
            bad[i] = 0xff;
            let _ = parse(&bad);
        }
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("NHL 06", &sample(SIZE_06), 20);
    }
}
