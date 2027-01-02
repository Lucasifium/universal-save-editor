//! Rosters, franchises, dynasties and own teams of the football games EA made for the PlayStation 2:
//! Madden NFL 2005 to 09, NCAA Football 06 and 07. The file is a small database. Its header lists
//! the tables, each table names its fields with four letters and gives the bit every one starts at,
//! then come the records. A sum of each part stands right behind it.

use super::bytes::{le16_or_0, le32_or_0, put32, u32_at};
use super::fields::{unique, Builder, Checksum, Kind};
use super::sums::crc32_msb;
use crate::tree::TreeDoc;

pub const MADDEN: &str = "Madden NFL save (PlayStation 2)";
pub const COLLEGE: &str = "NCAA Football save (PlayStation 2)";

const MAGIC: &[u8] = b"DB\0\x08";
/// The list of tables follows the header, the header's sum in its last four bytes.
const LIST: usize = 0x18;
/// A table: 40 bytes, 16 for each field, the records.
const TABLE: usize = 40;
const FIELD: usize = 16;

/// Franchises have a number in front of the database.
fn start(d: &[u8]) -> usize {
    if d.get(4..8) == Some(MAGIC) { 4 } else { 0 }
}

fn sum(b: &[u8]) -> u32 {
    crc32_msb(u32::MAX, b)
}

struct Table {
    name: [u8; 4],
    at: usize,
    /// Where the sum of its fields and records is.
    end: usize,
}

/// The tables of a database whose header and list have the right sums.
fn tables(d: &[u8]) -> Option<Vec<Table>> {
    let start = start(d);
    let d = d.get(start..)?;
    if !d.starts_with(MAGIC) || sum(d.get(..LIST - 4)?) != u32_at(d, LIST - 4)? {
        return None;
    }
    let (size, count) = (le32_or_0(d, 8) as usize, le32_or_0(d, 16) as usize);
    let first = LIST.checked_add(count.checked_mul(8)?)?;
    let last = size.checked_sub(4)?;
    if count == 0 || size > d.len() || sum(d.get(LIST..first)?) != u32_at(d, first)? {
        return None;
    }
    let ats: Option<Vec<usize>> = (0..count).map(|i| first.checked_add(le32_or_0(d, LIST + i * 8 + 4) as usize)).collect();
    let ats = ats?;
    (0..count)
        .map(|i| {
            let (at, end) = (ats[i], ats.get(i + 1).copied().unwrap_or(last));
            let name = d.get(LIST + i * 8..LIST + i * 8 + 4)?.try_into().ok()?;
            (at.checked_add(TABLE)? <= end && end <= last).then_some(Table { name, at: start + at, end: start + end })
        })
        .collect()
}

/// A field of a record: its first bit and how many it has.
#[derive(Clone, Copy)]
struct Field {
    bit: usize,
    width: usize,
}

/// A table with its records laid out one after another.
struct Records<'a> {
    d: &'a [u8],
    at: usize,
    size: usize,
    count: usize,
    fields: Vec<([u8; 4], Field)>,
}

impl<'a> Records<'a> {
    fn of(d: &'a [u8], tables: &[Table], name: &[u8; 4]) -> Option<Self> {
        let t = tables.iter().find(|t| &t.name == name)?;
        let (size, room, used) = (le32_or_0(d, t.at + 8) as usize, le16_or_0(d, t.at + 20) as usize, le16_or_0(d, t.at + 22) as usize);
        let fields = usize::from(*d.get(t.at + 28)?);
        let at = t.at + TABLE + fields * FIELD;
        // Other tables keep room for fewer records than they say.
        if used > room || at.checked_add(size.checked_mul(room)?)? != t.end {
            return None;
        }
        let fields = (0..fields)
            .map(|i| {
                let f = t.at + TABLE + i * FIELD;
                let (bit, width) = (le32_or_0(d, f + 4) as usize, le32_or_0(d, f + 12) as usize);
                (bit.checked_add(width)? <= size * 8).then_some((d.get(f + 8..f + 12)?.try_into().ok()?, Field { bit, width }))
            })
            .collect::<Option<_>>()?;
        Some(Records { d, at, size, count: used, fields })
    }

    fn field(&self, name: &str) -> Option<Field> {
        self.fields.iter().find(|f| f.0 == name.as_bytes()).map(|f| f.1)
    }

    /// Four bytes with the whole field in them, and its first bit there.
    fn place(&self, i: usize, f: Field) -> Option<(usize, u32)> {
        let byte = (f.bit / 8).min(self.size.checked_sub(4)?);
        let shift = f.bit - byte * 8;
        (shift + f.width <= 32 && f.width < 32).then_some((self.at + i * self.size + byte, shift as u32))
    }

    fn number(&self, i: usize, name: &str) -> Option<u32> {
        let f = self.field(name)?;
        let (at, shift) = self.place(i, f)?;
        Some(le32_or_0(self.d, at) >> shift & ((1 << f.width) - 1))
    }

    fn text(&self, i: usize, name: &str) -> Option<String> {
        let f = self.field(name)?;
        let at = self.at + i * self.size + f.bit / 8;
        let s = self.d.get(at..at + f.width / 8)?;
        Some(s.iter().take(64).take_while(|c| **c != 0).map(|c| *c as char).filter(|c| !c.is_control()).collect())
    }
}

const POSITIONS: [&str; 21] = ["QB", "HB", "FB", "WR", "TE", "LT", "LG", "C", "RG", "RT", "LE", "RE", "DT", "LOLB", "MLB", "ROLB", "CB", "FS", "SS", "K", "P"];

/// A list of players, up to which position it goes, and what they have besides `COMMON`.
type Group = (&'static str, u32, &'static [(&'static str, &'static str)]);
const GROUPS: [Group; 8] = [
    ("Quarterbacks", 0, &[("Throw power", "PTHP"), ("Throw accuracy", "PTHA"), ("Break tackle", "PBTK"), ("Carrying", "PCAR")]),
    ("Running backs", 2, &[("Carrying", "PCAR"), ("Break tackle", "PBTK"), ("Catching", "PCTH"), ("Pass block", "PPBK"), ("Run block", "PRBK"), ("Kick return", "PKRT")]),
    ("Receivers", 4, &[("Catching", "PCTH"), ("Carrying", "PCAR"), ("Break tackle", "PBTK"), ("Run block", "PRBK"), ("Kick return", "PKRT")]),
    ("Offensive line", 9, &[("Pass block", "PPBK"), ("Run block", "PRBK")]),
    ("Defensive line", 12, &[("Tackle", "PTAK")]),
    ("Linebackers", 15, &[("Tackle", "PTAK"), ("Catching", "PCTH")]),
    ("Defensive backs", 18, &[("Tackle", "PTAK"), ("Catching", "PCTH"), ("Kick return", "PKRT")]),
    ("Kickers and punters", 20, &[("Kick power", "PKPR"), ("Kick accuracy", "PKAC")]),
];
const COMMON: [(&str, &str); 10] = [
    ("Overall", "POVR"),
    ("Speed", "PSPD"),
    ("Acceleration", "PACC"),
    ("Agility", "PAGI"),
    ("Strength", "PSTR"),
    ("Awareness", "PAWR"),
    ("Jumping", "PJMP"),
    ("Stamina", "PSTA"),
    ("Injury", "PINJ"),
    ("Toughness", "PTGH"),
];
/// What a player has besides ratings: the name, the field, what the game adds, the lowest and the
/// highest number.
const PERSON: [(&str, &str, i64, i64, i64); 5] =
    [("Age", "PAGE", 0, 18, 50), ("Years pro", "PYRP", 0, 0, 30), ("Jersey number", "PJEN", 0, 0, 99), ("Height (inches)", "PHGT", 0, 60, 90), ("Weight (lb)", "PWGT", 160, 160, 415)];
const YEARS: [&str; 4] = ["Freshman", "Sophomore", "Junior", "Senior"];

/// The letters of a college player's name.
fn letters(p: &Records, i: usize, part: &str) -> String {
    let letter = |n: u32| match n {
        1..=26 => Some((b'a' + n as u8 - 1) as char),
        27..=52 => Some((b'A' + n as u8 - 27) as char),
        53 => Some('-'),
        54 => Some('\''),
        55 => Some('.'),
        56 => Some(' '),
        _ => None,
    };
    (1..=12).map_while(|n| p.number(i, &format!("{part}{n:02}"))).map_while(letter).collect()
}

/// The teams of the college games by number, from 1.
fn college_team(n: u32) -> Option<&'static str> {
    include_str!("data/college_teams.txt").lines().filter(|l| !l.starts_with('#')).nth((n as usize).checked_sub(1)?).filter(|l| !l.is_empty())
}

pub fn looks(d: &[u8]) -> bool {
    tables(d).is_some_and(|t| Records::of(d, &t, b"PLAY").is_some_and(|p| p.count > 0 && ["PPOS", "POVR", "PSPD"].iter().all(|f| p.field(f).is_some()) && (p.field("PLNA").is_some() || p.field("PL01").is_some())))
}

/// Makes the sums of all the tables again. Each covers the fields and the records.
fn seal(d: &mut Vec<u8>) {
    for t in tables(d).unwrap_or_default() {
        let sum = sum(&d[t.at + TABLE..t.end]);
        put32(d, t.end, sum);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = tables(d).ok_or(problem!(OtherFile, "not one of these saves"))?;
    let p = Records::of(d, &all, b"PLAY").ok_or(problem!(Missing, "this save has no list of players"))?;
    let college = p.field("PLNA").is_none();
    let team_list = Records::of(d, &all, b"TEAM");
    let teams: std::collections::HashMap<u32, String> = team_list.iter().flat_map(|t| (0..t.count).filter_map(|i| Some((t.number(i, "TGID")?, t.text(i, "TDNA")?)))).collect();
    // The college games give a player the number of the team times 70.
    let team = |i: usize| -> Option<String> {
        if college {
            let n = p.number(i, "PGID")? / 70;
            return teams.get(&n).cloned().or_else(|| college_team(n).map(String::from));
        }
        Some(teams.get(&p.number(i, "TGID")?).map_or("Free agents", |t| t).to_string())
    };
    let mut players: Vec<(usize, u32, u32)> = (0..p.count).filter_map(|i| Some((i, p.number(i, "PPOS")?, p.number(i, "POVR")?))).collect();
    // Players who share a name are numbered in the order of the save, which no edit changes.
    let mut seen: [Vec<_>; GROUPS.len()] = Default::default();
    let names: Vec<(String, bool)> = players
        .iter()
        .map(|&(i, position, _)| {
            let name = if college { [letters(&p, i, "PF"), letters(&p, i, "PL")] } else { ["PFNA", "PLNA"].map(|f| p.text(i, f).unwrap_or_default()) }.join(" ");
            let group = GROUPS.iter().position(|g| position <= g.1);
            let (name, named) = match name.trim() {
                // College players come without names.
                "" => (format!("{} #{}", POSITIONS.get(position as usize).unwrap_or(&"?"), p.number(i, "PJEN").unwrap_or(0)), false),
                name => (name.to_string(), true),
            };
            (group.map_or(name.clone(), |g| unique(&mut seen[g], &name)), named)
        })
        .collect();
    let names: std::collections::HashMap<usize, (String, bool)> = players.iter().map(|q| q.0).zip(names).collect();
    // The best first.
    players.sort_by_key(|&(i, _, overall)| (std::cmp::Reverse(overall), i));
    let mut b = Builder::new(d);
    let years: Vec<(String, u64)> = (0..).zip(YEARS).map(|(n, y)| (y.to_string(), n)).collect();
    let mut lowest = 0;
    for (group, highest, own) in GROUPS {
        for &(i, position, _) in players.iter().filter(|q| (lowest..=highest).contains(&q.1)) {
            let short = POSITIONS[position as usize];
            let (name, named) = &names[&i];
            b.info(&[group, name, "Position"], short);
            if let Some(team) = team(i) {
                b.info(&[group, name, "Team"], team);
            }
            let mut number = |label: &str, field: &str, bias: i64, lo: i64, hi: i64| {
                let Some(f) = p.field(field) else { return };
                let Some((at, shift)) = p.place(i, f) else { return };
                let now = i64::from(le32_or_0(d, at) >> shift & ((1 << f.width) - 1)) + bias;
                b.bits(&[group, name, label], at, Kind::U32, shift, f.width as u32, bias, lo.min(now), hi.max(now));
            };
            for (label, field) in COMMON.iter().chain(own) {
                number(label, field, 0, 0, if college { 31 } else { 99 });
            }
            for (label, field, bias, lo, hi) in PERSON {
                if field == "PJEN" && !named {
                    continue;
                }
                number(label, field, bias, lo, hi);
            }
            // The number is part of the name of a player who has none, so it stays.
            if let (false, Some(n)) = (named, p.number(i, "PJEN")) {
                b.info(&[group, name, "Jersey number"], n);
            }
            if let Some((at, shift)) = p.field("PYER").and_then(|f| p.place(i, f)) {
                let width = p.field("PYER").map_or(0, |f| f.width as u32);
                b.pick_bits(&[group, name, "Year"], at, Kind::U32, shift, width, &years);
            }
        }
        lowest = highest + 1;
    }
    if b.is_empty() {
        return Err(problem!(NoPlayer, "no players in this save").into());
    }
    Ok(b.finish(if college { COLLEGE } else { MADDEN }, Checksum::Custom(seal)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fields as (letters, bits); a name takes whole bytes.
    fn table(fields: &[(&str, u32)], size: usize, records: &[Vec<u32>], text: &[(usize, &str)]) -> Vec<u8> {
        let room = records.len() + 1;
        let mut t = vec![0; TABLE];
        t[4] = 6;
        put32(&mut t, 8, size as u32);
        put32(&mut t, 12, size as u32 * 8 - 1);
        t[20..22].copy_from_slice(&(room as u16).to_le_bytes());
        t[22..24].copy_from_slice(&(records.len() as u16).to_le_bytes());
        t[28] = fields.len() as u8;
        let s = sum(&t[4..36]);
        put32(&mut t, 36, s);
        let mut bit = 0;
        for (name, width) in fields {
            t.extend([&(if *width < 32 { 3u32 } else { 0 }).to_le_bytes()[..], &(bit as u32).to_le_bytes(), name.as_bytes(), &width.to_le_bytes()].concat());
            bit += *width as usize;
        }
        for (i, r) in records.iter().enumerate() {
            let mut rec = vec![0u8; size];
            let mut bit = 0;
            for ((_, width), v) in fields.iter().zip(r) {
                for k in 0..(*width as usize).min(32) {
                    rec[(bit + k) / 8] |= ((v >> k & 1) as u8) << ((bit + k) % 8);
                }
                bit += *width as usize;
            }
            if let Some((at, name)) = text.get(i) {
                rec[*at..at + name.len()].copy_from_slice(name.as_bytes());
            }
            t.extend(rec);
        }
        t.extend(vec![0; size]);
        t
    }

    fn sample(college: bool, franchise: bool) -> Vec<u8> {
        let ratings = COMMON.iter().map(|c| c.1).chain(["PCTH", "PCAR", "PTAK", "PKPR", "PJEN", "PWGT", "PHGT"]);
        let play = if college {
            let mut fields: Vec<(&str, u32)> = vec![("PF01", 6), ("PF02", 6), ("PL01", 6), ("PL02", 6), ("PGID", 16), ("PPOS", 5), ("PYER", 3)];
            fields.extend(ratings.map(|f| (f, if f == "PJEN" || f == "PWGT" || f == "PHGT" { 8 } else { 5 })));
            let player = |name: [u32; 4], id: u32, position: u32| [&name[..], &[id, position, 2], &(0..10).map(|n| n + position).collect::<Vec<_>>(), &[9, 9, 9, 9, 12, 40, 72]].concat();
            table(&fields, 40, &[player([27, 0, 41, 9], 211, 0), player([0; 4], 5 * 70 + 1, 16)], &[])
        } else {
            let mut fields: Vec<(&str, u32)> = vec![("PLNA", 64), ("PFNA", 40), ("TGID", 10), ("PPOS", 5), ("PAGE", 6)];
            fields.extend(ratings.map(|f| (f, if f == "PWGT" { 8 } else { 7 })));
            let player = |team: u32, position: u32, overall: u32| [&[0, 0, team, position, 25, overall], &[70 + position; 9][..], &[60, 61, 62, 63, 12, 40, 72]].concat();
            table(&fields, 48, &[player(3, 16, 80), player(1009, 16, 90), player(3, 19, 70)], &[(0, "Smith"), (0, "Smith"), (0, "Brown")])
        };
        let mut tables = vec![(b"PLAY", play)];
        if !college {
            tables.push((b"TEAM", table(&[("TDNA", 64), ("TGID", 10)], 12, &[vec![0, 3]], &[(0, "Bears")])));
        }
        let mut d = MAGIC.to_vec();
        d.extend([0; LIST - 4]);
        let mut at = 0u32;
        for (name, t) in &tables {
            d.extend([&name[..], &at.to_le_bytes()].concat());
            at += t.len() as u32;
        }
        let first = d.len();
        for (_, t) in &tables {
            d.extend(t);
        }
        d.extend([0; 4]);
        let size = d.len() as u32;
        put32(&mut d, 8, size);
        put32(&mut d, 16, tables.len() as u32);
        let head = sum(&d[..LIST - 4]);
        put32(&mut d, LIST - 4, head);
        let list = sum(&d[LIST..first]);
        put32(&mut d, first, list);
        d.resize(d.len() + 60, 0);
        if franchise {
            d.splice(0..0, [2, 0, 0, 0]);
        }
        seal(&mut d);
        d
    }

    #[test]
    fn a_rating_changes_with_the_sum_of_its_table() {
        for franchise in [false, true] {
            let d = sample(false, franchise);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let backs: Vec<&String> = doc.view["Defensive backs"].as_object().unwrap().keys().collect();
            assert_eq!(backs, ["Smith (2)", "Smith"]);
            assert_eq!(doc.view.pointer("/Defensive backs/Smith (2)/Team"), Some(&"Free agents".into()));
            assert_eq!(doc.view.pointer("/Defensive backs/Smith/Team"), Some(&"Bears".into()));
            assert_eq!(doc.view.pointer("/Kickers and punters/Brown/Kick power"), Some(&63.into()));
            assert_eq!(doc.view.pointer("/Kickers and punters/Brown/Weight (lb)"), Some(&200.into()));
            doc.set("/Defensive backs/Smith/Speed", 99.into()).unwrap();
            let new = doc.to_bytes().unwrap();
            assert!(looks(&new));
            assert_eq!(parse(&new).unwrap().view, doc.view);
            // One byte or two of the player and the four of the sum.
            assert!(d.iter().zip(&new).filter(|(a, b)| a != b).count() <= 6);
        }
    }

    #[test]
    fn college_players_have_a_year_and_a_team() {
        let d = sample(true, false);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, COLLEGE);
        assert_eq!(doc.view.pointer("/Quarterbacks/A Oi/Team"), Some(&"Alabama".into()));
        assert_eq!(doc.view.pointer("/Defensive backs/CB #12/Team"), Some(&"Arizona State".into()));
        doc.set("/Quarterbacks/A Oi/Year", "Freshman".into()).unwrap();
        doc.set("/Quarterbacks/A Oi/Speed", 31.into()).unwrap();
        assert!(doc.set("/Quarterbacks/A Oi/Speed", 32.into()).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn cut_or_damaged_saves_do_no_harm() {
        let d = sample(false, false);
        for end in 0..d.len() - 60 {
            assert!(!looks(&d[..end]));
            let _ = parse(&d[..end]);
        }
        for at in 0..d.len() {
            for v in [0, 0x7F, 0xFF] {
                let mut d = d.clone();
                d[at] = v;
                let _ = parse(&d);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("madden ps2", &sample(false, false), 30);
        crate::edit_fuzz::edits_hold("madden ps2 franchise", &sample(false, true), 30);
        crate::edit_fuzz::edits_hold("ncaa football", &sample(true, false), 30);
    }
}
