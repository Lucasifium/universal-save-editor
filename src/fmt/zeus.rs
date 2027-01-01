//! Zeus: Master of Olympus and Poseidon `.sav` files.
//!
//! The same layout as Pharaoh's: a table of contents with 300 rows, then blocks that may be packed
//! with PKWARE's "implode". A save made in a colony has the home city behind the colony, as a whole
//! save of its own; that part is left as it is.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::pharaoh::{i16_at, i32_at, read, replace, restock, restocked, u32_at, walk, Block, GRANARY_FULL, ROWS};
use crate::tree::TreeDoc;

pub const KIND: &str = "Zeus save";
/// The table of contents, after the version and the number of blocks.
const TABLE: usize = 8;

/// The blocks used here, with the row each has in the table and its size.
const CITY: (usize, usize) = (4, 19_184);
const YEAR: (usize, usize) = (5, 4);
const BUILDINGS: (usize, usize) = (35, 4000 * BUILDING_LEN);
const BUILDING_LEN: usize = 280;

const GRANARY: i16 = 57;
const STOREHOUSE: i16 = 58;
const SPACE: i16 = 59;
const PIER: i16 = 60;
/// The land side of a pier, between it and its spaces.
const PIER_LAND: i16 = 61;
const TRADING_POST: i16 = 62;
/// What one space of a storehouse holds.
const SPACE_FULL: i64 = 400;

const TREASURY: usize = 0xC;
const POPULATION: usize = 0x24;
const HEALTH: usize = 0x18;
const WAGES: usize = 0x2C08;

/// Zeus itself writes 244 to 247, with Poseidon it is 321.
fn poseidon(version: u32) -> bool {
    version > 300
}

/// How many of the goods are foods. They come first.
fn foods(version: u32) -> usize {
    if poseidon(version) { 8 } else { 7 }
}

/// The goods by number. Poseidon put oranges among the foods and two goods behind the fleece.
fn goods(version: u32) -> Vec<(String, u64)> {
    let names: &[&str] = if poseidon(version) {
        &[
            "Urchins", "Fish", "Meat", "Cheese", "Carrots", "Onions", "Wheat", "Oranges", "Wood", "Bronze", "Marble", "Grapes", "Olives", "Fleece", "",
            "Black marble", "Orichalc", "Armor", "Sculpture", "Olive oil", "Wine",
        ]
    } else {
        &[
            "Urchins", "Fish", "Meat", "Cheese", "Carrots", "Onions", "Wheat", "Wood", "Bronze", "Marble", "Grapes", "Olives", "Fleece", "", "Armor",
            "Sculpture", "Olive oil", "Wine",
        ]
    };
    names.iter().zip(1..).filter(|(n, _)| !n.is_empty()).map(|(n, i)| (n.to_string(), i)).collect()
}

/// The blocks of the city being played. Behind them the file ends or the next city's save starts.
fn blocks(d: &[u8]) -> Option<Vec<Block>> {
    let (version, count) = (u32_at(d, 0)?, u32_at(d, 4)?);
    if !(244..=321).contains(&version) {
        return None;
    }
    let (all, end) = walk(d, TABLE, count as usize)?;
    (end == d.len() || (u32_at(d, end)?, u32_at(d, end + 4)?) == (version, count)).then_some(all)
}

pub fn looks(d: &[u8]) -> bool {
    // The table lists the version, the number of blocks and the table itself first.
    let row = |i: usize| (u32_at(d, TABLE + i * 20 + 8), u32_at(d, TABLE + i * 20 + 12));
    d.len() < 16 << 20
        && (0..2).all(|i| row(i) == (Some(4), Some(1)))
        && row(2) == (Some(20), Some(ROWS as u32))
        && row(CITY.0) == (Some(CITY.1 as u32), Some(1))
        && blocks(d).is_some()
}

/// The file with its city and buildings replaced where they changed. A granary also keeps how much
/// room is left in it.
fn put_back(d: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(all) = blocks(d) else { return d.to_vec() };
    let foods = foods(u32_at(d, 0).unwrap_or(0));
    let (city, buildings) = inner.split_at(CITY.1);
    let mut buildings = buildings.to_vec();
    let old = read(d, &all, BUILDINGS).unwrap_or_default();
    for (b, was) in buildings.chunks_exact_mut(BUILDING_LEN).zip(old.chunks_exact(BUILDING_LEN)) {
        if b != was && i16_at(b, 0x10) == GRANARY {
            restock(b, 1..=foods);
        }
    }
    replace(d, &all, &[(BUILDINGS, &buildings), (CITY, city)])
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    view(d).ok_or_else(|| problem!(OtherFile, "This is not a Zeus save").into())
}

fn view(d: &[u8]) -> Option<TreeDoc> {
    let all = blocks(d)?;
    let version = u32_at(d, 0)?;
    let year = i32_at(&read(d, &all, YEAR)?, 0);
    let mut inner = read(d, &all, CITY)?;
    let buildings = read(d, &all, BUILDINGS)?;
    inner.extend(&buildings);
    let int = |o: usize| i32_at(&inner, o);
    // Percentages say whether this is the block it should be.
    if !(0..=100).contains(&int(HEALTH)) || !(0..=100).contains(&int(WAGES)) || int(POPULATION) < 0 {
        return None;
    }
    let mut b = Builder::new(&inner);
    b.inside(d, put_back);
    b.becomes(restocked);
    b.info(&["City", "Game"], if poseidon(version) { "Poseidon" } else { "Zeus" });
    b.info(&["City", "Year"], if year < 0 { format!("{} BC", -i64::from(year)) } else { format!("{year} AD") });
    b.info(&["City", "Population"], int(POPULATION));
    b.info(&["City", "City health"], int(HEALTH));
    b.field(&["City", "Treasury"], TREASURY, Kind::I32);

    let names = goods(version);
    let foods = foods(version);
    let goods = Choices::new(&names);
    let (mut granaries, mut stores, mut piers, mut posts) = (0, 0, 0, 0);
    let building = |id: usize| buildings.get(id * BUILDING_LEN..(id + 1) * BUILDING_LEN);
    for (id, r) in buildings.chunks_exact(BUILDING_LEN).enumerate() {
        let at = CITY.1 + id * BUILDING_LEN;
        if r[0] != 1 {
            continue;
        }
        let name = match i16_at(r, 0x10) {
            GRANARY => {
                let stored: Vec<i64> = (0..9).map(|i| i64::from(i16_at(r, 0x56 + i * 2))).collect();
                if stored.iter().any(|&n| n < 0) || stored[..=foods].iter().sum::<i64>() != GRANARY_FULL || stored[foods + 1..].iter().any(|&n| n != 0) {
                    continue;
                }
                granaries += 1;
                let name = format!("Granary {granaries}");
                for (food, i) in &names[..foods] {
                    let i = *i as usize;
                    b.ranged(&["Granaries", &name, food], at + 0x56 + i * 2, Kind::I16, 0, stored[0] + stored[i]);
                }
                continue;
            }
            STOREHOUSE => {
                stores += 1;
                format!("Storehouse {stores}")
            }
            PIER => {
                piers += 1;
                format!("Pier {piers}")
            }
            TRADING_POST => {
                posts += 1;
                format!("Trading post {posts}")
            }
            _ => continue,
        };
        // The spaces hang on the building as a chain of building numbers.
        let mut next = i16_at(r, 0x3A);
        let mut space = 0;
        for _ in 0..16 {
            let Some(id) = usize::try_from(next).ok().filter(|&n| n > 0) else { break };
            let Some(part) = building(id).filter(|p| p[0] == 1) else { break };
            next = i16_at(part, 0x3A);
            match i16_at(part, 0x10) {
                PIER_LAND if space == 0 => continue,
                SPACE => space += 1,
                _ => break,
            }
            let (at, held) = (CITY.1 + id * BUILDING_LEN, i64::from(i16_at(part, 0x3C)));
            if (1..=SPACE_FULL).contains(&held) && goods.has(i16_at(part, 0x12) as u64) {
                let row = format!("{name}, space {space}");
                b.pick_from(&["Storehouses", &row, "Goods"], at + 0x12, Kind::U16, &goods);
                b.ranged(&["Storehouses", &row, "Amount"], at + 0x3C, Kind::I16, 1, SPACE_FULL);
            }
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::super::pharaoh::RAW;
    use super::*;
    use serde_json::Value;

    /// A save with a granary, a storehouse and a pier. Packed blocks are stored as they are.
    fn sample(version: u32) -> Vec<u8> {
        let mut rows = vec![(0u32, 4usize, 1usize), (0, 4, 1), (0, 20, ROWS), (0, 1, 1)];
        rows.resize(138, (0, 4, 1));
        rows[CITY.0] = (1, CITY.1, 1);
        rows[7] = (1, 572, 22);
        rows[BUILDINGS.0] = (1, BUILDING_LEN, 4000);
        let mut out = version.to_le_bytes().to_vec();
        out.extend(138u32.to_le_bytes());
        let mut table = vec![0; ROWS * 20];
        for (r, &(packed, each, times)) in table.chunks_exact_mut(20).zip(&rows) {
            for (at, v) in [(0, packed), (8, each as u32), (12, times as u32)] {
                r[at..at + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        out.extend(table);
        for (i, &(packed, each, times)) in rows.iter().enumerate().skip(3) {
            let mut block = vec![0u8; each * times];
            let mut put = |at: usize, v: i32| block[at..at + 4].copy_from_slice(&v.to_le_bytes());
            match i {
                7 => {
                    // All zeros: only a size of 0 is written.
                    out.extend(0u32.to_le_bytes());
                    continue;
                }
                _ if i == YEAR.0 => put(0, -560),
                _ if i == CITY.0 => {
                    for (at, v) in [(TREASURY, 8000), (POPULATION, 1500), (HEALTH, 90), (WAGES, 40)] {
                        put(at, v);
                    }
                }
                _ if i == BUILDINGS.0 => {
                    let chain = [(1, GRANARY, 0), (2, STOREHOUSE, 3), (3, SPACE, 4), (4, SPACE, 0), (5, PIER, 6), (6, PIER_LAND, 7), (7, SPACE, 0)];
                    for (id, kind, next) in chain {
                        let mut put16 = |at: usize, v: i16| {
                            let at = id * BUILDING_LEN + at;
                            block[at..at + 2].copy_from_slice(&v.to_le_bytes());
                        };
                        put16(0, 1);
                        put16(0x10, kind);
                        put16(0x3A, next);
                        match id {
                            1 => {
                                put16(0x56, 2700);
                                put16(0x5E, 500);
                            }
                            4 => {
                                put16(0x12, 13);
                                put16(0x3C, 300);
                            }
                            7 => {
                                put16(0x12, 18);
                                put16(0x3C, 100);
                            }
                            _ => {}
                        }
                    }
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

    fn at<'a>(t: &'a TreeDoc, path: &str) -> &'a Value {
        t.view.pointer(path).unwrap_or(&Value::Null)
    }

    #[test]
    fn city_values_read_and_write_back() {
        let (zeus, poseidon) = (sample(247), sample(321));
        for (d, held, shipped) in [(&zeus, "Fleece", "Wine"), (&poseidon, "Olives", "Armor")] {
            assert!(looks(d) && !super::super::pharaoh::looks(d));
            let t = parse(d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), *d);
            assert_eq!(at(&t, "/Storehouses/Storehouse 1, space 2/Goods"), held);
            assert_eq!(at(&t, "/Storehouses/Pier 1, space 1/Goods"), shipped);
            assert_eq!(at(&t, "/City/Year"), "560 BC");
        }
        assert!(at(&parse(&zeus).unwrap(), "/Granaries/Granary 1/Oranges").is_null());

        // The home city behind a colony stays as it is.
        let d = [poseidon.clone(), poseidon.clone()].concat();
        let mut t = parse(&d).unwrap();
        let edits = [
            ("/City/Treasury", Value::from(90_000)),
            ("/Granaries/Granary 1/Oranges", Value::from(1000)),
            ("/Storehouses/Storehouse 1, space 2/Goods", Value::from("Orichalc")),
            ("/Storehouses/Storehouse 1, space 2/Amount", Value::from(400)),
        ];
        for (path, v) in &edits {
            t.set(path, v.clone()).unwrap();
        }
        assert!(t.set("/Granaries/Granary 1/Fish", Value::from(2701)).is_err());
        let out = t.to_bytes().unwrap();
        assert!(out.ends_with(&poseidon));
        let back = parse(&out).unwrap();
        for (path, v) in &edits {
            assert_eq!(at(&back, path), v, "{path}");
        }
        let buildings = read(&out, &blocks(&out).unwrap(), BUILDINGS).unwrap();
        assert_eq!(i16_at(&buildings, BUILDING_LEN + 0x56), 1700, "the room left in the granary follows");
        assert!(!looks(&d[..d.len() - 1 - poseidon.len()]), "a cut-off save stays closed");

        // A pier whose land side hangs on itself.
        let mut d = zeus.clone();
        // 102 blocks of 4 bytes stand behind the buildings.
        let land = d.len() - 102 * 4 - (4000 - 6) * BUILDING_LEN;
        assert_eq!(i16_at(&d[land..], 0x10), PIER_LAND);
        d[land + 0x3A] = 6;
        assert!(at(&parse(&d).unwrap(), "/Storehouses/Pier 1, space 1/Goods").is_null());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(321), 20);
    }
}
