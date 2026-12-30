//! Soulmask worlds (`world.db`): an SQLite file with a row for everything in the world. A row's
//! data is the number 2, the plain size and one LZ4 block of Unreal Engine's tagged values. What a
//! player knows is in the row of class `HPlayerState`, their body in one of class `BP_PlayerBase_C`.

use super::bytes::{i32_at, le32, le32_or_0, size_at};
use super::fields::{Builder, Checksum, Kind};
use super::sqlite::Temp;
use crate::tree::TreeDoc;
use rusqlite::{Connection, OpenFlags};
use std::collections::HashMap;
use std::ops::Range;

pub const KIND: &str = "Soulmask world";

const STATES: &str = "/Script/WS.HPlayerState";
const BODIES: &str = "/Game/Blueprints/Player/BP_PlayerBase.BP_PlayerBase_C";
/// Players of a crowded server whose values are read, so its file stays quick to open.
const MOST_PLAYERS: usize = 200;
/// The highest in public saves.
const MOST_POINTS: i64 = 10_341;

/// A player's rows, in the order they are read: their number, whether it is a body, and the plain
/// data.
struct Row {
    serial: i64,
    body: bool,
    plain: Vec<u8>,
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if le32_or_0(d, 0) != 2 {
        return None;
    }
    super::lz4_block(d.get(8..)?, size_at(d, 4)?)
}

fn pack(plain: &[u8]) -> Vec<u8> {
    let mut out = [2u32.to_le_bytes(), (plain.len() as u32).to_le_bytes()].concat();
    out.extend(lz4_flex::block::compress(plain));
    out
}

fn rows(conn: &Connection) -> Result<Vec<Row>, String> {
    let err = |e: rusqlite::Error| e.to_string();
    let mut all = vec![];
    for (class, body) in [(STATES, false), (BODIES, true)] {
        let mut st = conn.prepare("SELECT actor_serial, actor_data FROM actor_table WHERE actor_script = ?1 ORDER BY actor_serial LIMIT ?2").map_err(err)?;
        let found = st.query_map(rusqlite::params![class, MOST_PLAYERS as i64], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<Vec<u8>>>(1)?))).map_err(err)?;
        for (serial, data) in found.flatten() {
            if let Some(plain) = data.and_then(|d| unpack(&d)) {
                all.push(Row { serial, body, plain });
            }
        }
    }
    Ok(all)
}

fn write(outer: &[u8], inner: &[u8]) -> Result<Vec<u8>, String> {
    let tmp = Temp::new(outer)?;
    let err = |e: rusqlite::Error| e.to_string();
    {
        let mut conn = Connection::open(&tmp.0).map_err(err)?;
        let old = rows(&conn)?;
        let all = conn.transaction().map_err(err)?;
        let mut at = 0;
        for row in old {
            let new = inner.get(at..at + row.plain.len()).ok_or("the size changed")?;
            at += new.len();
            if new != row.plain {
                all.execute("UPDATE actor_table SET actor_data = ?1 WHERE actor_serial = ?2", rusqlite::params![pack(new), row.serial]).map_err(err)?;
            }
        }
        all.commit().map_err(err)?;
    }
    std::fs::read(&tmp.0).map_err(|e| e.to_string())
}

fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    write(outer, inner).unwrap_or_default()
}

/// A text with its length in front, and where it ends. Negative lengths are UTF-16.
fn text(d: &[u8], at: usize) -> Option<(String, usize)> {
    let n = i32_at(d, at)?;
    let size = usize::try_from(n.unsigned_abs()).ok()?.checked_mul(if n < 0 { 2 } else { 1 })?;
    let b = d.get(at + 4..(at + 4).checked_add(size)?)?;
    let text = match n {
        0 => String::new(),
        1.. => String::from_utf8_lossy(&b[..size - 1]).into_owned(),
        _ => String::from_utf16_lossy(&b[..size - 2].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
    };
    Some((text, at + 4 + size))
}

/// The tagged values from `at` on: the name, the type and the place of each.
fn values(d: &[u8], mut at: usize) -> Vec<(String, String, Range<usize>)> {
    let mut out = vec![];
    let mut next = || {
        let (name, at_type) = text(d, at)?;
        let (ty, mut p) = text(d, at_type)?;
        let size = size_at(d, p).filter(|_| ty.ends_with("Property"))?;
        p += 8;
        match ty.as_str() {
            "StructProperty" => p = text(d, p)?.1 + 16,
            "ArrayProperty" | "SetProperty" | "EnumProperty" | "ByteProperty" => p = text(d, p)?.1,
            "MapProperty" => p = text(d, text(d, p)?.1)?.1,
            "BoolProperty" => p += 1,
            _ => {}
        }
        let place = p + 1..(p + 1).checked_add(size).filter(|end| *end <= d.len())?;
        at = place.end;
        Some((name, ty, place))
    };
    while let Some(v) = next() {
        out.push(v);
    }
    out
}

struct Values(Vec<(String, String, Range<usize>)>);

impl Values {
    fn get(&self, name: &str, ty: &str) -> Option<Range<usize>> {
        self.0.iter().find(|v| v.0 == name && v.1 == ty).map(|v| v.2.clone())
    }

    fn int(&self, d: &[u8], name: &str) -> Option<(usize, i64)> {
        let at = self.get(name, "IntProperty").filter(|r| r.len() == 4)?.start;
        Some((at, i64::from(le32(d, at) as i32)))
    }
}

/// The values of a body's part: its own class and path come first.
fn part(d: &[u8], within: &Range<usize>) -> Option<Values> {
    let (_, class) = text(d, within.start + 1)?;
    let (_, from) = text(d, class)?;
    // Some builds keep a few more bytes in front of the values.
    (from..(from + 16).min(within.end)).map(|at| Values(values(&d[..within.end], at))).find(|v| !v.0.is_empty())
}

fn is_ours(conn: &Connection) -> bool {
    conn.prepare("SELECT actor_serial, actor_script, actor_data FROM actor_table LIMIT 0").is_ok()
}

fn open(d: &[u8]) -> Result<(Temp, Connection), String> {
    let tmp = Temp::new(d)?;
    let conn = Connection::open_with_flags(&tmp.0, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e| e.to_string())?;
    Ok((tmp, conn))
}

pub fn looks(d: &[u8]) -> bool {
    super::find_bytes(&d[..d.len().min(4096)], b"actor_table").is_some() && open(d).is_ok_and(|(_tmp, conn)| is_ours(&conn))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (tmp, conn) = open(d)?;
    if !is_ours(&conn) {
        return Err("Not a Soulmask world".into());
    }
    let rows = rows(&conn)?;
    drop(conn);
    drop(tmp);
    let inner: Vec<u8> = rows.iter().flat_map(|r| r.plain.iter().copied()).collect();
    let mut b = Builder::new(&inner);
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut from = 0;
    for row in &rows {
        let all = Values(values(&inner[..from + row.plain.len()], from + 4));
        from += row.plain.len();
        let name = all.get(if row.body { "OwnerPlayerName" } else { "PlayerName" }, "StrProperty").and_then(|at| text(&inner, at.start)).map(|t| t.0).filter(|n| !n.trim().is_empty());
        let Some(name) = name else { continue };
        let group = if row.body { "Bodies" } else { "Players" };
        let n = seen.entry(format!("{group} {name}")).or_default();
        *n += 1;
        let name = if *n > 1 { format!("{name} ({n})") } else { name };
        let all = if row.body {
            let Some(growth) = all.get("ChengZhangComponent", "ObjectProperty").and_then(|at| part(&inner, &at)) else { continue };
            growth
        } else {
            all
        };
        if let Some((_, level)) = all.int(&inner, "Level") {
            b.info(&[group, &name, "Level"], level);
        }
        let (label, key, least) = if row.body {
            ("Unspent attribute points", "AClassAttrUnassignedDian", 0)
        } else {
            let spent = all.int(&inner, "ConsumedKeJiPoints").map_or(0, |v| v.1);
            b.info(&[group, &name, "Technology points spent"], spent);
            ("Technology points earned", "TotalKeJiPoints", spent.max(0))
        };
        if let Some((at, now)) = all.int(&inner, key) {
            if (least..=MOST_POINTS).contains(&now) {
                b.ranged(&[group, &name, label], at, Kind::I32, least, MOST_POINTS);
            } else {
                b.info(&[group, &name, label], now);
            }
        }
    }
    if b.is_empty() {
        return Err("No player has joined this Soulmask world yet".into());
    }
    b.inside(d, put_back);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put32;

    fn string(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat()
    }

    fn value(name: &str, ty: &str, body: &[u8]) -> Vec<u8> {
        let mut head = [0u8; 9];
        put32(&mut head, 0, body.len() as u32);
        [string(name), string(ty), head.to_vec(), body.to_vec()].concat()
    }

    fn int(name: &str, v: i32) -> Vec<u8> {
        value(name, "IntProperty", &v.to_le_bytes())
    }

    fn sample() -> Vec<u8> {
        let head = 2u32.to_le_bytes().to_vec();
        let growth = [vec![3], string("Main.Body.Growth"), string("/Script/WS.HChengZhangComponent"), vec![0; 4], int("Level", 12), int("AClassAttrUnassignedDian", 5)].concat();
        let state = [head.clone(), int("Level", 20), int("TotalKeJiPoints", 640), int("ConsumedKeJiPoints", 597), value("PlayerName", "StrProperty", &string("Player"))].concat();
        let body = [head, value("OwnerPlayerName", "StrProperty", &string("Player")), value("ChengZhangComponent", "ObjectProperty", &growth)].concat();
        let tmp = Temp::new(&[]).unwrap();
        let conn = Connection::open(&tmp.0).unwrap();
        conn.execute_batch("CREATE TABLE `actor_table` (`actor_serial` INTEGER PRIMARY KEY AUTOINCREMENT, `actor_name` TEXT, `actor_script` TEXT NOT NULL, `actor_data` BLOB)").unwrap();
        for (class, plain) in [(BODIES, &body), (STATES, &state), ("/Game/Other", &state)] {
            conn.execute("INSERT INTO actor_table (actor_name, actor_script, actor_data) VALUES ('x', ?1, ?2)", rusqlite::params![class, pack(plain)]).unwrap();
        }
        drop(conn);
        std::fs::read(&tmp.0).unwrap()
    }

    #[test]
    fn points_open_and_save() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Players"]["Player"]["Technology points earned"], 640);
        assert_eq!(doc.view["Bodies"]["Player"]["Level"], 12);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Players/Player/Technology points earned", 500.into()).is_err());
        doc.set("/Players/Player/Technology points earned", 9_000.into()).unwrap();
        doc.set("/Bodies/Player/Unspent attribute points", 60.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &sample(), 30);
    }
}
