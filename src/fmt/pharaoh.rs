//! Pharaoh and Cleopatra `.sav` files.
//!
//! A save starts with its own table of contents: 300 rows that give the size of each block and
//! whether it is packed with PKWARE's "implode". A packed block has a 32-bit packed size first, or
//! `0x80000000` and the block as it is, or 0 when it is all zeros. The city's values are in one
//! block and its buildings, with what they store, in another. An edited block goes back unpacked.
//!
//! Block and field places as described by the Tutankhamun project (MIT).

use super::fields::{Builder, Checksum, Choices, Kind};
use super::implode::explode;
use crate::tree::TreeDoc;
use serde_json::Value;

pub const KIND: &str = "Pharaoh save";
pub(super) const RAW: u32 = 0x8000_0000;
/// The table of contents, after four single bytes, the version and the number of blocks.
const TABLE: usize = 12;
pub(super) const ROWS: usize = 300;

/// The blocks used here, with the row each has in the table and its size.
const CITY: (usize, usize) = (28, 2 * CITY_LEN);
const PLAYER: (usize, usize) = (31, 4);
const BUILDINGS: (usize, usize) = (32, 4000 * BUILDING_LEN);
const YEAR: (usize, usize) = (37, 4);
const SCENARIO: (usize, usize) = (75, 1592);
/// One city record; the first of the two belongs to nobody.
const CITY_LEN: usize = 18_904;
const BUILDING_LEN: usize = 264;

const GRANARY: i16 = 71;
const YARD: i16 = 72;
const ROOM: i16 = 73;
/// What a granary and one room of a storage yard hold.
pub(super) const GRANARY_FULL: i64 = 3200;
const ROOM_FULL: i64 = 400;

pub(super) struct Block {
    at: usize,
    stored: usize,
    size: usize,
    packed: bool,
}

pub(super) fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

pub(super) fn i32_at(d: &[u8], at: usize) -> i32 {
    u32_at(d, at).unwrap_or(0) as i32
}

pub(super) fn i16_at(d: &[u8], at: usize) -> i16 {
    d.get(at..at + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]))
}

/// Where each block's data is (its size field left out). The blocks must end with the file.
fn blocks(d: &[u8]) -> Option<Vec<Block>> {
    let (all, end) = walk(d, TABLE, u32_at(d, 8)? as usize)?;
    (end == d.len()).then_some(all)
}

/// The `count` blocks of the table at `table`, and where the last one ends. The table is one of them.
pub(super) fn walk(d: &[u8], table: usize, count: usize) -> Option<(Vec<Block>, usize)> {
    if d.len() < table + ROWS * 20 || !(100..=ROWS).contains(&count) {
        return None;
    }
    let mut at = 0usize;
    let mut out = Vec::with_capacity(count);
    for row in 0..count {
        let r = table + row * 20;
        let (packed, each, times) = (u32_at(d, r)?, u32_at(d, r + 8)? as usize, u32_at(d, r + 12)? as usize);
        let size = each.checked_mul(times).filter(|&s| s <= 4 << 20)?;
        let mut stored = size;
        if packed != 0 {
            let n = u32_at(d, at)?;
            at += 4;
            if n != RAW {
                stored = n as usize;
            }
        }
        out.push(Block { at, stored, size, packed: packed != 0 });
        at = at.checked_add(stored).filter(|&e| e <= d.len())?;
    }
    Some((out, at))
}

pub fn looks(d: &[u8]) -> bool {
    // The table lists the header first: five small values and the table itself.
    let row = |i: usize| (u32_at(d, TABLE + i * 20 + 8), u32_at(d, TABLE + i * 20 + 12));
    d.len() < 16 << 20
        && (0..4).all(|i| row(i) == (Some(1), Some(1)))
        && (4..6).all(|i| row(i) == (Some(4), Some(1)))
        && row(6) == (Some(20), Some(ROWS as u32))
        && blocks(d).is_some()
}

pub(super) fn read(d: &[u8], all: &[Block], (row, size): (usize, usize)) -> Option<Vec<u8>> {
    let b = all.get(row).filter(|b| b.size == size)?;
    let stored = &d[b.at..b.at + b.stored];
    let whole = if !b.packed || b.stored == size {
        stored.to_vec()
    } else if b.stored == 0 {
        vec![0; size]
    } else {
        explode(stored, size)?
    };
    (whole.len() == size).then_some(whole)
}

/// The file with its city and buildings replaced where they changed. A granary also keeps how much
/// room is left in it.
fn put_back(d: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(all) = blocks(d) else { return d.to_vec() };
    let (city, buildings) = inner.split_at(CITY.1);
    let mut buildings = buildings.to_vec();
    let old = read(d, &all, BUILDINGS).unwrap_or_default();
    for (b, was) in buildings.chunks_exact_mut(BUILDING_LEN).zip(old.chunks_exact(BUILDING_LEN)) {
        if b != was && i16_at(b, 0x10) == GRANARY {
            restock(b, FOODS.iter().map(|&(_, i)| i));
        }
    }
    // The later block first, so that the place of the other one stays right.
    replace(d, &all, &[(BUILDINGS, &buildings), (CITY, city)])
}

/// Takes away what a granary can't hold, from the last food back.
fn fit(foods: &mut [i64]) {
    let mut over = foods.iter().sum::<i64>() - GRANARY_FULL;
    for n in foods.iter_mut().rev() {
        let off = over.clamp(0, (*n).max(0));
        *n -= off;
        over -= off;
    }
}

/// Fits an edited granary's food, and writes down the room that is left.
pub(super) fn restock(granary: &mut [u8], foods: impl Iterator<Item = usize>) {
    let places: Vec<usize> = foods.map(|i| 0x56 + i * 2).collect();
    let mut held: Vec<i64> = places.iter().map(|&p| i64::from(i16_at(granary, p))).collect();
    fit(&mut held);
    let room = GRANARY_FULL - held.iter().sum::<i64>();
    for (p, n) in places.into_iter().zip(held).chain([(0x56, room)]) {
        granary[p..p + 2].copy_from_slice(&(n as i16).to_le_bytes());
    }
}

/// The same for the values on the screen.
pub(super) fn restocked(view: &Value) -> Value {
    let mut out = view.clone();
    for granary in out.get_mut("Granaries").and_then(Value::as_object_mut).into_iter().flat_map(|g| g.values_mut()) {
        let Some(granary) = granary.as_object_mut() else { continue };
        let mut held: Vec<i64> = granary.values().map(|v| v.as_i64().unwrap_or(0)).collect();
        fit(&mut held);
        for (v, n) in granary.values_mut().zip(held) {
            *v = n.into();
        }
    }
    out
}

/// The file with the blocks that changed put in unpacked. The later ones come first in `new`.
pub(super) fn replace(d: &[u8], all: &[Block], new: &[((usize, usize), &[u8])]) -> Vec<u8> {
    let mut out = d.to_vec();
    for &(which, new) in new {
        if read(d, all, which).as_deref() == Some(new) {
            continue;
        }
        let b = &all[which.0];
        let mut block = if b.packed { RAW.to_le_bytes().to_vec() } else { vec![] };
        block.extend(new);
        out.splice(b.at - if b.packed { 4 } else { 0 }..b.at + b.stored, block);
    }
    out
}

const GODS: [&str; 5] = ["Osiris", "Ra", "Ptah", "Seth", "Bast"];
const FOODS: [(&str, usize); 8] =
    [("Grain", 1), ("Meat", 2), ("Lettuce", 3), ("Chickpeas", 4), ("Pomegranates", 5), ("Figs", 6), ("Fish", 7), ("Game meat", 8)];
const GOODS: [(&str, u64); 20] = [
    ("Straw", 9), ("Weapons", 10), ("Clay", 11), ("Bricks", 12), ("Pottery", 13), ("Barley", 14), ("Beer", 15), ("Flax", 16),
    ("Linen", 17), ("Gems", 18), ("Luxury goods", 19), ("Wood", 20), ("Reeds", 22), ("Papyrus", 23), ("Plain stone", 24), ("Limestone", 25),
    ("Granite", 26), ("Chariots", 28), ("Copper", 29), ("Sandstone", 30),
];
/// Goods that came with Cleopatra.
const CLEOPATRA: [(&str, u64); 5] = [("Oil", 31), ("Henna", 32), ("Paint", 33), ("Lamps", 34), ("White marble", 35)];

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    view(d).ok_or_else(|| "This is not a Pharaoh save.".into())
}

fn view(d: &[u8]) -> Option<TreeDoc> {
    let all = blocks(d)?;
    let player = i32_at(&read(d, &all, PLAYER)?, 0);
    let year = i32_at(&read(d, &all, YEAR)?, 0);
    let mut inner = read(d, &all, CITY)?;
    let buildings = read(d, &all, BUILDINGS)?;
    inner.extend(&buildings);
    let half = usize::try_from(player).ok().filter(|&p| p < 2)? * CITY_LEN;
    let int = |o: usize| i32_at(&inner, half + o);
    // Percentages say whether this is the block it should be.
    if !(0..=25).contains(&int(0x8)) || !(0..=100).contains(&int(0x2C08)) || [0x42CC, 0x42D0, 0x42D4, 0x42D8].iter().any(|&o| !(0..=100).contains(&int(o))) {
        return None;
    }
    let mut b = Builder::new(&inner);
    b.inside(d, put_back);
    b.becomes(restocked);
    b.info(&["City", "Year"], if year < 0 { format!("{} BC", -i64::from(year)) } else { format!("{year} AD") });
    b.info(&["City", "Population"], int(0x24));
    b.field(&["City", "Treasury"], half + 0xC, Kind::I32);
    b.field(&["City", "Personal savings"], half + 0x4450, Kind::I32);
    b.ranged(&["City", "Tax rate"], half + 0x8, Kind::I32, 0, 25);
    b.ranged(&["City", "Wages"], half + 0x2C08, Kind::I32, 0, 100);
    b.info(&["City", "Wages paid by the kingdom"], int(0x2C0C));
    b.info(&["City", "City sentiment"], int(0x10));
    b.info(&["City", "City health"], int(0x18));
    b.ranged(&["Ratings", "Prosperity"], half + 0x42D0, Kind::I32, 0, 100);
    b.ranged(&["Ratings", "Kingdom"], half + 0x42D8, Kind::I32, 0, 100);
    b.info(&["Ratings", "Culture"], int(0x42CC));
    b.info(&["Ratings", "Monument"], int(0x42D4));
    // Only the gods this city worships; 0 is unknown here, 1 local and 2 the patron.
    let worship = read(d, &all, SCENARIO)?;
    for (i, god) in GODS.iter().enumerate().filter(|&(i, _)| i16_at(&worship, 0xA + i * 2) != 0) {
        b.ranged(&["Gods", god], half + 0x439A + i, Kind::U8, 0, 100);
    }

    let more: &[(&str, u64)] = if u32_at(d, 4)? >= 160 { &CLEOPATRA } else { &[] };
    let goods: Vec<(String, u64)> = GOODS.iter().chain(more).map(|&(n, v)| (n.to_string(), v)).collect();
    let foods = FOODS.iter().map(|&(n, v)| (n.to_string(), v as u64));
    let goods = Choices::new(&goods.into_iter().chain(foods).collect::<Vec<_>>());
    let (mut granaries, mut yards) = (0, 0);
    for (id, r) in buildings.chunks_exact(BUILDING_LEN).enumerate() {
        let at = CITY.1 + id * BUILDING_LEN;
        if r[0] != 1 {
            continue;
        }
        match i16_at(r, 0x10) {
            GRANARY => {
                let stored: Vec<i64> = (0..36).map(|i| i64::from(i16_at(r, 0x56 + i * 2))).collect();
                let food: i64 = FOODS.iter().map(|&(_, i)| stored[i]).sum();
                if stored.iter().any(|&n| n < 0) || stored[1..].iter().sum::<i64>() != food || food > GRANARY_FULL {
                    continue;
                }
                granaries += 1;
                let name = format!("Granary {granaries}");
                for (food, i) in FOODS {
                    // Food can fill the room that is left.
                    let most = (stored[i] + stored[0]).min(GRANARY_FULL);
                    b.ranged(&["Granaries", &name, food], at + 0x56 + i * 2, Kind::I16, 0, most);
                }
            }
            YARD => {
                yards += 1;
                let name = format!("Yard {yards}");
                // The rooms hang on the yard as a chain of building numbers.
                let mut next = i16_at(r, 0x3A);
                for room in 1..=8 {
                    let Some(id) = usize::try_from(next).ok().filter(|&n| n > 0) else { break };
                    let Some(part) = buildings.get(id * BUILDING_LEN..(id + 1) * BUILDING_LEN) else { break };
                    if part[0] != 1 || i16_at(part, 0x10) != ROOM {
                        break;
                    }
                    let (at, held) = (CITY.1 + id * BUILDING_LEN, i64::from(i16_at(part, 0x3C)));
                    let kind = i16_at(part, 0x12) as u64;
                    if (1..=ROOM_FULL).contains(&held) && goods.has(kind) {
                        let room = format!("{name}, room {room}");
                        b.pick_from(&["Storage yards", &room, "Goods"], at + 0x12, Kind::U16, &goods);
                        b.ranged(&["Storage yards", &room, "Amount"], at + 0x3C, Kind::I16, 1, ROOM_FULL);
                    }
                    next = i16_at(part, 0x3A);
                }
            }
            _ => {}
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A save with a table of 175 blocks, a granary and a storage yard. Packed blocks are stored as they are.
    fn sample() -> Vec<u8> {
        let mut rows = vec![(0u32, 1usize, 1usize); 4];
        rows.extend([(0, 4, 1), (0, 4, 1), (0, 20, ROWS)]);
        rows.resize(175, (0, 4, 1));
        rows[21] = (1, 388, 20);
        rows[SCENARIO.0] = (0, SCENARIO.1, 1);
        rows[CITY.0] = (1, CITY_LEN, 2);
        rows[BUILDINGS.0] = (1, BUILDING_LEN, 4000);
        let mut table = vec![0; ROWS * 20];
        for (r, &(packed, each, times)) in table.chunks_exact_mut(20).zip(&rows) {
            r[..4].copy_from_slice(&packed.to_le_bytes());
            r[8..12].copy_from_slice(&(each as u32).to_le_bytes());
            r[12..16].copy_from_slice(&(times as u32).to_le_bytes());
        }
        let mut out = vec![0; 4];
        out.extend(160u32.to_le_bytes());
        out.extend(175u32.to_le_bytes());
        out.extend(table);
        for (i, &(packed, each, times)) in rows.iter().enumerate().skip(7) {
            let mut block = vec![0; each * times];
            let put = |block: &mut Vec<u8>, at: usize, v: i32| block[at..at + 4].copy_from_slice(&v.to_le_bytes());
            let put16 = |block: &mut Vec<u8>, at: usize, v: i16| block[at..at + 2].copy_from_slice(&v.to_le_bytes());
            match i {
                21 => {
                    // All zeros: only a size of 0 is written.
                    out.extend(0u32.to_le_bytes());
                    continue;
                }
                _ if i == PLAYER.0 => put(&mut block, 0, 1),
                _ if i == SCENARIO.0 => put16(&mut block, 0xA + 3 * 2, 2),
                _ if i == YEAR.0 => put(&mut block, 0, -1237),
                _ if i == CITY.0 => {
                    for (o, v) in [(0x8, 10), (0xC, 5000), (0x24, 1200), (0x2C08, 30), (0x42D0, 40), (0x42D8, 60), (0x4450, 700)] {
                        put(&mut block, CITY_LEN + o, v);
                    }
                    block[CITY_LEN + 0x439A..CITY_LEN + 0x439F].fill(50);
                }
                _ if i == BUILDINGS.0 => {
                    let at = |id: usize, o: usize| id * BUILDING_LEN + o;
                    for (id, kind, next) in [(1, GRANARY, 0), (2, YARD, 3), (3, ROOM, 4), (4, ROOM, 0)] {
                        block[at(id, 0)] = 1;
                        put16(&mut block, at(id, 0x10), kind);
                        put16(&mut block, at(id, 0x3A), next);
                    }
                    put16(&mut block, at(1, 0x56), 2700);
                    put16(&mut block, at(1, 0x58), 500);
                    put16(&mut block, at(4, 0x12), 13);
                    put16(&mut block, at(4, 0x3C), 100);
                }
                _ => {}
            }
            if packed != 0 {
                out.extend(RAW.to_le_bytes());
            }
            out.extend(block);
        }
        out
    }

    #[test]
    fn city_values_read_and_write_back() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view.pointer("/City/Year"), Some(&Value::from("1237 BC")));
        assert_eq!(t.view.pointer("/City/Treasury"), Some(&Value::from(5000)));
        assert_eq!(t.view.pointer("/Storage yards/Yard 1, room 2/Goods"), Some(&Value::from("Pottery")));
        t.set("/City/Treasury", Value::from(90_000)).unwrap();
        t.set("/Gods/Seth", Value::from(100)).unwrap();
        t.set("/Storage yards/Yard 1, room 2/Goods", Value::from("Beer")).unwrap();
        t.set("/Storage yards/Yard 1, room 2/Amount", Value::from(400)).unwrap();
        t.set("/Granaries/Granary 1/Figs", Value::from(1000)).unwrap();
        assert!(t.set("/Granaries/Granary 1/Fish", Value::from(2701)).is_err());
        let out = t.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        for (path, v) in [
            ("/City/Treasury", Value::from(90_000)),
            ("/Gods/Seth", Value::from(100)),
            ("/Storage yards/Yard 1, room 2/Goods", Value::from("Beer")),
            ("/Storage yards/Yard 1, room 2/Amount", Value::from(400)),
            ("/Granaries/Granary 1/Figs", Value::from(1000)),
        ] {
            assert_eq!(back.view.pointer(path), Some(&v), "{path}");
        }
        let buildings = read(&out, &blocks(&out).unwrap(), BUILDINGS).unwrap();
        assert_eq!(i16_at(&buildings, BUILDING_LEN + 0x56), 1700, "the room left in the granary follows");
        assert!(!looks(&d[..d.len() - 1]), "a cut-off save stays closed");
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 20);
    }
}
