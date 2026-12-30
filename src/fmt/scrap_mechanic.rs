//! Scrap Mechanic worlds (`*.db`, an SQLite database). Every inventory, chest and machine is a row of `Container`:
//! `04 00 01`, the row's id, the number of slots, the most a slot takes, the slots, and what the container accepts.
//! A slot is the item's id with its bytes reversed, the id of the tool it is (-1 for none) and how many there are.
//! All numbers are big-endian. A player is an LZ4 block in `GenericData` that names their inventory.
//!
//! The layouts follow adamvirtualspace-lab/scrapmechanicSavEdit and the item names Namelessys/SMSurvivalCustom (both
//! MIT; see THIRD_PARTY_NOTICES.md).

use super::bytes::{size16_be_at, u32_be_at};
use super::sqlite::Temp;
use crate::tree::{int_in, Backend, TreeDoc};
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub const KIND: &str = "Scrap Mechanic world";

const START: usize = 11;
const SLOT: usize = 22;
const NO_LIMIT: u16 = u16::MAX;

/// The most of an item a slot takes in Survival, by the stack sizes scrapmechanic.online lists. Any other
/// item only shows its count.
fn stack(item: &str) -> Option<u16> {
    Some(match item {
        "Scrap Wood" => 512,
        "Gasoline" => 50,
        "Component Kit" | "Circuit Board" => 25,
        "Banana" | "Blueberry" | "Broccoli" | "Carrot" | "Orange" | "Pineapple" | "Redbeet" | "Tomato" => 25,
        _ if item.ends_with(" Seed") => 50,
        _ if item.ends_with(" Block") || item.contains(" Block Level ") => 512,
        _ => return None,
    })
}

fn item_name(id: &str) -> Option<&'static str> {
    static NAMES: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    NAMES.get_or_init(|| crate::packed_text!("fmt/data/scrap_mechanic_items.tsv").lines().filter_map(|l| l.split_once('\t')).collect()).get(id).copied()
}

#[derive(Clone, Debug)]
struct Leaf {
    container: i64,
    /// Where the number is in the row's data.
    at: usize,
    most: u16,
}

#[derive(Clone, Debug)]
struct World {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
}

impl Backend for World {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.clone());
        }
        let tmp = Temp::new(&self.raw)?;
        {
            let err = |e: rusqlite::Error| e.to_string();
            let conn = Connection::open(&tmp.0).map_err(err)?;
            conn.execute_batch("BEGIN").map_err(err)?;
            for (leaf, v) in changes {
                let l = &self.leaves[*leaf];
                let n = int_in(v, 1, l.most.into(), "This number")? as u16;
                let mut data: Vec<u8> = conn.query_row("SELECT data FROM Container WHERE id = ?1", [l.container], |r| r.get(0)).map_err(err)?;
                data.get_mut(l.at..l.at + 2).ok_or("a container could not be read back")?.copy_from_slice(&n.to_be_bytes());
                conn.execute("UPDATE Container SET data = ?1 WHERE id = ?2", rusqlite::params![data, l.container]).map_err(err)?;
            }
            conn.execute_batch("COMMIT").map_err(err)?;
        }
        std::fs::read(&tmp.0).map_err(|e| e.to_string())
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        int_in(v, 1, self.leaves[leaf].most.into(), "This number").map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// The items of a container: their id, how many, and where that number is.
fn slots(id: i64, d: &[u8]) -> Option<Vec<(String, u16, usize)>> {
    let n = size16_be_at(d, 7)?;
    let end = START + n * SLOT;
    if !d.starts_with(&[4, 0, 1]) || i64::from(u32_be_at(d, 3)?) != id || d.len() != end + 2 + 16 * size16_be_at(d, end)? {
        return None;
    }
    let mut out = vec![];
    for (i, slot) in d[START..end].chunks_exact(SLOT).enumerate() {
        let count = u16::from_be_bytes([slot[20], slot[21]]);
        // Tools have a row of their own and never stack.
        if count == 0 || slot[..16] == [0; 16] || slot[16..20] != [0xff; 4] {
            continue;
        }
        let hex: String = slot[..16].iter().rev().map(|b| format!("{b:02x}")).collect();
        let uuid = [&hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]].join("-");
        out.push((uuid, count, START + i * SLOT + 20));
    }
    Some(out)
}

/// The inventory and the hands of the player this row is for.
fn player(row: &[u8]) -> Option<(i64, i64)> {
    // Newer versions have a longer key in front of the block.
    let raw = [12, 29].into_iter().find_map(|head| {
        let block = row.get(head..)?;
        (u32_be_at(row, head - 4)? as usize == block.len()).then(|| lz4_flex::block::decompress(block, 4096).ok()).flatten()
    })?;
    let at = raw.len().checked_sub(20).filter(|_| raw.len() >= 54)?;
    (u32_be_at(&raw, at)? == 0x0110_0001).then_some((u32_be_at(&raw, at + 8)?.into(), u32_be_at(&raw, at + 12)?.into()))
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(b"SQLite format 3\0") {
        return None;
    }
    let tmp = Temp::new(d).ok()?;
    let conn = Connection::open_with_flags(&tmp.0, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    conn.query_row("SELECT savegameversion, seed, gametick FROM Game", [], |_| Ok(())).ok()?;
    conn.query_row("SELECT count(*) FROM ChildShape", [], |_| Ok(())).ok()?;
    let mut st = conn.prepare("SELECT id, data FROM Container ORDER BY id").ok()?;
    let rows: Vec<(i64, Vec<u8>)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).ok()?.collect::<Result<_, _>>().ok()?;
    let mut players: Vec<(i64, i64)> = conn
        .prepare("SELECT data FROM GenericData ORDER BY rowid")
        .and_then(|mut st| st.query_map([], |r| r.get::<_, Vec<u8>>(0))?.collect::<Result<Vec<_>, _>>())
        .unwrap_or_default()
        .iter()
        .filter_map(|b| player(b))
        .collect();
    let mut seen = HashSet::new();
    players.retain(|p| seen.insert(p.0));

    let (mut items, mut leaves, mut editable) = (vec![], vec![], HashMap::new());
    let mut place = |id: i64, what: String, data: &[u8]| {
        let holds = size16_be_at(data, 9).and_then(|n| u16::try_from(n).ok()).unwrap_or(NO_LIMIT);
        for (item, count, at) in slots(id, data).unwrap_or_default() {
            let item = item_name(&item).unwrap_or(&item);
            // A container can take less of everything than the item allows.
            if let Some(most) = stack(item).map(|m| m.min(holds)) {
                editable.insert(format!("/Items/{}/Count", items.len()), leaves.len());
                leaves.push(Leaf { container: id, at, most: most.max(count) });
            }
            items.push(json!({"Container": what, "Item": item, "Count": count}));
        }
    };
    let own: Vec<i64> = players.iter().flat_map(|p| [p.0, p.1]).collect();
    for (i, (bag, _)) in players.iter().enumerate() {
        if let Some((id, data)) = rows.iter().find(|r| r.0 == *bag) {
            place(*id, format!("Player {}", i + 1), data);
        }
    }
    for (i, (id, data)) in rows.iter().filter(|r| !own.contains(&r.0)).enumerate() {
        place(*id, format!("Container {}", i + 1), data);
    }
    drop(st);
    drop(conn);
    let mut root = Map::new();
    root.insert("World".into(), json!({"Players": players.len(), "Containers": rows.len()}));
    root.insert("Items".into(), Value::Array(items));
    Some(TreeDoc::new(Value::Object(root), editable, KIND, Box::new(World { raw: d.to_vec(), leaves })))
}

#[cfg(test)]
mod tests {
    use super::*;

    const COTTON: [u8; 16] = [0xad, 0xe7, 0x1f, 0x1e, 0xc4, 0xb7, 0x03, 0xaa, 0x73, 0x44, 0x62, 0xd3, 0x0b, 0x44, 0x40, 0x34];
    const CARROT: [u8; 16] = [0xda, 0xa0, 0xce, 0x9f, 0x60, 0x4f, 0x18, 0xb6, 0x8a, 0x4e, 0xca, 0xbf, 0x5a, 0xe7, 0xec, 0x47];

    fn container(id: u32, slots: &[([u8; 16], i32, u16)]) -> Vec<u8> {
        let mut d = vec![4, 0, 1];
        d.extend(id.to_be_bytes());
        d.extend((slots.len() as u16).to_be_bytes());
        d.extend([0xff, 0xff]);
        for (item, tool, count) in slots {
            d.extend(item);
            d.extend(tool.to_be_bytes());
            d.extend(count.to_be_bytes());
        }
        d.extend([0, 0]);
        d
    }

    fn sample() -> Vec<u8> {
        let tmp = Temp::new(&[]).unwrap();
        let conn = Connection::open(&tmp.0).unwrap();
        conn.execute_batch(
            "CREATE TABLE Game(savegameversion INTEGER, flags INTEGER, seed INTEGER, gametick INTEGER, mods BLOB);
             CREATE TABLE ChildShape(id INTEGER PRIMARY KEY, bodyId INTEGER, data BLOB);
             CREATE TABLE Container(id INTEGER PRIMARY KEY, data BLOB);
             CREATE TABLE GenericData(id INTEGER, channel INTEGER, worldId INTEGER, flags INTEGER DEFAULT 7, data BLOB, PRIMARY KEY (id, channel));
             INSERT INTO Game VALUES (26, 14, 1, 2, NULL);",
        )
        .unwrap();
        let mut raw = vec![0; 34];
        raw.extend(0x0110_0001_0000_0001u64.to_be_bytes());
        raw.extend([0, 0, 0, 2, 0, 0, 0, 3, 1, 2, 3, 4]);
        let block = lz4_flex::block::compress(&raw);
        let row = [&[0, 0, 0, 1, 0xff, 0xfe, 4, 3][..], &(block.len() as u32).to_be_bytes(), &block].concat();
        conn.execute("INSERT INTO GenericData VALUES (1, 4, 65534, 3, ?1)", [row]).unwrap();
        let rows = [container(1, &[([0; 16], -1, 0), (COTTON, -1, 20)]), container(2, &[(CARROT, -1, 5), ([9; 16], 12, 1)]), container(3, &[([0; 16], -1, 0)])];
        for (i, c) in rows.iter().enumerate() {
            conn.execute("INSERT INTO Container VALUES (?1, ?2)", rusqlite::params![i as i64 + 1, c]).unwrap();
        }
        drop(conn);
        std::fs::read(&tmp.0).unwrap()
    }

    #[test]
    fn a_world_opens_and_changes() {
        let d = sample();
        let mut doc = parse(&d).expect("the world");
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Items"], json!([{"Container": "Player 1", "Item": "Carrot", "Count": 5}, {"Container": "Container 1", "Item": "Cotton", "Count": 20}]));
        doc.set("/Items/0/Count", 25.into()).unwrap();
        assert!(doc.set("/Items/0/Count", 26.into()).is_err() && doc.set("/Items/0/Count", 0.into()).is_err());
        assert!(!doc.editable.contains_key("/Items/1/Count"));
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample.db", &sample(), 30);
    }
}
