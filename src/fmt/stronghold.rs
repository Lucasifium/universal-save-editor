//! Stronghold, Stronghold Crusader and Crusader Extreme `.sav`, `.msv` and `.map` files.
//!
//! A preview picture, a description and four short blocks stand first, then a directory of up to
//! 100 (Stronghold) or 150 (Crusader) sections. Most sections are packed with PKWARE's method
//! and carry a CRC-32 of what they unpack to. Section 1022 holds the players and 1013 the
//! buildings. A player's goods are the sum of what lies in their buildings, so a new total is
//! laid out over the stockpiles, granaries and armouries they have.
//!
//! Layout as described by sourcehold-maps (GPL-3.0) and the notes on the Definitive Edition's
//! format by Giuliano Wurster (facts only).

use super::fields::{Builder, Checksum, Kind};
use super::implode::{explode, implode};
use super::pharaoh::{i16_at, i32_at, u32_at};
use crate::tree::{Rules, TreeDoc};
use serde_json::Value;
use std::sync::Arc;

const KIND: &str = "Stronghold save";
const CRUSADER: &str = "Stronghold Crusader save";

const PLAYERS: u32 = 1022;
const BUILDINGS: u32 = 1013;
/// The player whose game it is.
const LOCAL: u32 = 1051;
const DATE: u32 = 1023;
const LORDS: u32 = 1100;

const POPULARITY: usize = 96;
const POPULATION: usize = 120;
const GOODS: usize = 1232;
const GOLD: usize = GOODS + 15 * 4;

const TYPE: usize = 210;
const OWNER: usize = 214;
const HELD: usize = 288;
const COUNT: usize = 388;
const ROOM: usize = 392;
const SHOWN: usize = 396;

const STOCKPILE: i16 = 10;
const ARMOURY: i16 = 11;
const GRANARY: i16 = 19;

/// The goods by number, with the building they lie in and how many one takes.
const STORED: [(&str, usize, i16, i32); 20] = [
    ("Wood", 2, STOCKPILE, 48), ("Hops", 3, STOCKPILE, 16), ("Stone", 4, STOCKPILE, 48), ("Iron", 6, STOCKPILE, 48), ("Pitch", 7, STOCKPILE, 16),
    ("Wheat", 9, STOCKPILE, 32), ("Ale", 14, STOCKPILE, 16), ("Flour", 16, STOCKPILE, 32), ("Bread", 10, GRANARY, 250), ("Cheese", 11, GRANARY, 250),
    ("Meat", 12, GRANARY, 250), ("Apples", 13, GRANARY, 250), ("Bows", 17, ARMOURY, 50), ("Crossbows", 18, ARMOURY, 50), ("Spears", 19, ARMOURY, 50),
    ("Pikes", 20, ARMOURY, 50), ("Maces", 21, ARMOURY, 50), ("Swords", 22, ARMOURY, 50), ("Leather armor", 23, ARMOURY, 50), ("Metal armor", 24, ARMOURY, 50),
];
const OPPONENTS: [&str; 16] = [
    "The Rat", "The Snake", "The Pig", "The Wolf", "Saladin", "The Caliph", "The Sultan", "Richard the Lionheart", "Emperor Frederick", "King Phillip",
    "The Wazir", "The Emir", "The Nizar", "The Sheriff", "The Marshal", "The Abbot",
];
const TAXES: [&str; 12] = [
    "Generous bribe", "Large bribe", "Small bribe", "No taxes", "Low taxes", "Average taxes", "High taxes", "Mean taxes", "Extortionate taxes", "Downright cruel taxes",
    "Downright cruel taxes (2)", "Downright cruel taxes (3)",
];
const RATIONS: [&str; 5] = ["No rations", "Half rations", "Full rations", "Extra rations", "Double rations"];

struct Section {
    /// Which row of the directory it has.
    row: usize,
    id: u32,
    at: usize,
    len: usize,
    unpacked: usize,
    packed: bool,
}

struct Directory {
    at: usize,
    /// How many rows each of its five columns has.
    rows: usize,
    sections: Vec<Section>,
}

fn directory(d: &[u8]) -> Option<Directory> {
    if d.get(..4)? != [0xFF; 4] {
        return None;
    }
    let past = |at: usize| at.checked_add(4)?.checked_add(u32_at(d, at)? as usize);
    // The preview, the description and four short blocks.
    let at = (0..6).try_fold(4, |at, _| past(at))?.checked_add(4)?;
    let rows = match u32_at(d, at)? {
        2036 => 100,
        3036 => 150,
        _ => return None,
    };
    let count = u32_at(d, at + 8)? as usize;
    let cell = |column: usize, row: usize| u32_at(d, at + 32 + (column * rows + row) * 4);
    let start = at + 36 + 20 * rows;
    let mut sections = vec![];
    for row in 0..count.min(rows) {
        let (len, from) = (cell(1, row)? as usize, start.checked_add(cell(4, row)? as usize)?);
        if from.checked_add(len)? > d.len() {
            return None;
        }
        sections.push(Section { row, id: cell(2, row)?, at: from, len, unpacked: cell(0, row)? as usize, packed: cell(3, row)? == 1 });
    }
    let mut spans: Vec<_> = sections.iter().map(|s| (s.at, s.at + s.len)).collect();
    spans.sort_unstable();
    if spans.windows(2).any(|w| w[0].1 > w[1].0) {
        return None;
    }
    Some(Directory { at, rows, sections })
}

fn read(d: &[u8], dir: &Directory, id: u32) -> Option<Vec<u8>> {
    let s = dir.sections.iter().find(|s| s.id == id)?;
    let raw = &d[s.at..s.at + s.len];
    if !s.packed {
        return Some(raw.to_vec());
    }
    // A thousandth of this would do for the largest section read here.
    if s.unpacked > 1 << 24 {
        return None;
    }
    explode(raw.get(12..)?, s.unpacked).filter(|out| out.len() == s.unpacked)
}

pub fn looks(d: &[u8]) -> bool {
    directory(d).is_some_and(|dir| [PLAYERS, BUILDINGS].iter().all(|id| dir.sections.iter().any(|s| s.id == *id)))
}

/// Where Stronghold and Crusader differ.
#[derive(Clone, Copy)]
struct Sizes {
    crusader: bool,
    player: usize,
    building: usize,
    tax: usize,
}

fn sizes(players: usize) -> Option<Sizes> {
    match players {
        53_784 => Some(Sizes { crusader: false, player: 5976, building: 712, tax: 5544 }),
        133_524 => Some(Sizes { crusader: true, player: 14_836, building: 812, tax: 8584 }),
        _ => None,
    }
}

/// One storage building, or one of the four pieces of a stockpile.
#[derive(Clone, Debug)]
struct Store {
    at: usize,
    kind: i16,
    held: [i32; 25],
}

impl Store {
    fn count(&self) -> i32 {
        self.held[1..].iter().sum()
    }

    /// How many more of a good it can take.
    fn room(&self, good: usize, kind: i16, most: i32) -> i32 {
        let other = kind == STOCKPILE && self.held.iter().enumerate().any(|(i, &n)| i != good && n > 0);
        if self.kind != kind || other { 0 } else { (most - self.count()).max(0) }
    }
}

/// What a player stores, or `None` when a building holds something it shouldn't.
fn stores(buildings: &[u8], size: usize, player: usize) -> Option<Vec<Store>> {
    let mut all = vec![];
    for (i, b) in buildings.chunks_exact(size).enumerate() {
        let kind = i16_at(b, TYPE);
        if usize::try_from(i16_at(b, OWNER)) != Ok(player) || ![STOCKPILE, ARMOURY, GRANARY].contains(&kind) {
            continue;
        }
        let held: [i32; 25] = std::array::from_fn(|g| i32_at(b, HELD + g * 4));
        let most = |g: usize| STORED.iter().find(|s| s.1 == g && s.2 == kind).map_or(0, |s| s.3);
        let goods = held.iter().enumerate().skip(1).filter(|(_, n)| **n != 0).count();
        if held.iter().enumerate().skip(1).any(|(g, &n)| !(0..=most(g)).contains(&n)) || (kind == STOCKPILE && goods > 1) {
            return None;
        }
        let store = Store { at: i * size, kind, held };
        if store.count() != i32_at(b, COUNT) || store.count() > 250 {
            return None;
        }
        all.push(store);
    }
    Some(all)
}

fn total(stores: &[Store], good: usize) -> i32 {
    stores.iter().map(|s| s.held[good]).sum()
}

/// Lays the wanted totals out over the stores, as far as they have room.
fn lay_out(stores: &mut [Store], wanted: &[i32; 25]) {
    // What shrinks makes room for what grows.
    for &(_, good, ..) in &STORED {
        let mut off = (total(stores, good) - wanted[good].max(0)).max(0);
        for s in stores.iter_mut().rev() {
            let n = off.min(s.held[good]);
            s.held[good] -= n;
            off -= n;
        }
    }
    for &(_, good, kind, most) in &STORED {
        let mut more = (wanted[good] - total(stores, good)).max(0);
        // Stores that hold some already come before empty ones.
        for started in [true, false] {
            for s in stores.iter_mut().filter(|s| (s.held[good] > 0) == started) {
                let n = more.min(s.room(good, kind, most));
                s.held[good] += n;
                more -= n;
            }
        }
    }
}

fn goods_of(players: &[u8], sizes: Sizes, player: usize) -> [i32; 25] {
    std::array::from_fn(|g| i32_at(players, player * sizes.player + GOODS + g * 4))
}

/// `new` is the players followed by the buildings.
fn put_back(d: &[u8], new: &[u8]) -> Vec<u8> {
    write(d, new).unwrap_or_default()
}

fn write(d: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let dir = directory(d)?;
    let old = read(d, &dir, PLAYERS)?;
    let sizes = sizes(old.len())?;
    let (mut players, mut buildings) = (new.get(..old.len())?.to_vec(), new[old.len()..].to_vec());
    for p in 1..9 {
        let (wanted, before) = (goods_of(&players, sizes, p), goods_of(&old, sizes, p));
        // Gold is among the goods but lies in no building.
        if STORED.iter().all(|s| wanted[s.1] == before[s.1]) {
            continue;
        }
        let was = stores(&buildings, sizes.building, p)?;
        let mut now = was.clone();
        lay_out(&mut now, &wanted);
        for (was, now) in was.iter().zip(&now).filter(|(a, b)| a.held != b.held) {
            let mut put = |at: usize, bytes: &[u8]| buildings[now.at + at..now.at + at + bytes.len()].copy_from_slice(bytes);
            for (g, n) in now.held.iter().enumerate() {
                put(HELD + g * 4, &n.to_le_bytes());
            }
            put(COUNT, &now.count().to_le_bytes());
            let shown = STORED.iter().find(|s| now.held[s.1] > 0);
            // An empty store has no room written down, and keeps the picture of what it last held.
            put(ROOM, &shown.map_or(0, |s| s.3).to_le_bytes());
            if let Some(shown) = shown.filter(|_| was.count() == 0 || now.kind == STOCKPILE) {
                put(SHOWN, &(shown.1 as i16).to_le_bytes());
            }
        }
        for &(_, good, ..) in &STORED {
            let at = p * sizes.player + GOODS + good * 4;
            players[at..at + 4].copy_from_slice(&total(&now, good).to_le_bytes());
        }
    }
    let mut out = d.to_vec();
    for (id, new) in [(PLAYERS, players), (BUILDINGS, buildings)] {
        if read(&out, &directory(&out)?, id)? != new {
            replace(&mut out, id, &new)?;
        }
    }
    Some(out)
}

/// Puts a section in anew and moves those behind it along.
fn replace(d: &mut Vec<u8>, id: u32, new: &[u8]) -> Option<()> {
    let dir = directory(d)?;
    let s = dir.sections.iter().find(|s| s.id == id)?;
    let mut raw = new.to_vec();
    if s.packed {
        let packed = implode(new);
        let mut crc = flate2::Crc::new();
        crc.update(new);
        raw = [new.len() as u32, packed.len() as u32, crc.sum()].iter().flat_map(|n| n.to_le_bytes()).collect();
        raw.extend(packed);
    }
    let mut put = |at: usize, n: usize| d[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
    let start = dir.at + 36 + 20 * dir.rows;
    let mut size = 0;
    for other in &dir.sections {
        let len = if other.row == s.row { raw.len() } else { other.len };
        size += len;
        if other.at > s.at {
            put(dir.at + 32 + (4 * dir.rows + other.row) * 4, other.at - start + raw.len() - s.len);
        }
    }
    put(dir.at + 32 + (dir.rows + s.row) * 4, raw.len());
    put(dir.at + 4, size);
    d.splice(s.at..s.at + s.len, raw);
    Some(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    view(d).ok_or_else(|| problem!(Layout, "This Stronghold save is damaged or laid out in a way this program doesn't know").into())
}

fn view(d: &[u8]) -> Option<TreeDoc> {
    let dir = directory(d)?;
    let (players, buildings, date) = (read(d, &dir, PLAYERS)?, read(d, &dir, BUILDINGS)?, read(d, &dir, DATE)?);
    let sizes = sizes(players.len())?;
    let local = i32_at(&read(d, &dir, LOCAL)?, 0);
    let lords = read(d, &dir, LORDS).unwrap_or_default();
    let inner = [players.as_slice(), &buildings].concat();
    let mut b = Builder::new(&inner);
    b.inside(d, put_back);

    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    if let Some(month) = usize::try_from(i32_at(&date, 808)).ok().and_then(|m| MONTHS.get(m)) {
        b.info(&["Game", "Date"], format!("{month} {}", i32_at(&date, 812)));
    }
    let mut kept: Vec<(String, Vec<Store>)> = vec![];
    for p in 1..9 {
        let at = p * sizes.player;
        let lord = usize::try_from(i32_at(&lords, p * 4)).ok().filter(|_| lords.len() >= 36).and_then(|l| OPPONENTS.get(l.wrapping_sub(1)));
        let goods = goods_of(&players, sizes, p);
        let name = match lord {
            _ if local == p as i32 => "You".to_string(),
            Some(lord) => format!("{lord} (player {p})"),
            None => format!("Player {p}"),
        };
        if local != p as i32 && lord.is_none() && i32_at(&players, at + POPULATION) == 0 && STORED.iter().all(|s| goods[s.1] == 0) {
            continue;
        }
        b.field(&["Players", &name, "Gold"], at + GOLD, Kind::I32);
        b.ranged(&["Players", &name, "Popularity"], at + POPULARITY, Kind::CentsI32, 0, 100);
        b.named(&["Players", &name, "Taxes"], at + sizes.tax, Kind::I32, &TAXES[..if sizes.crusader { 12 } else { 10 }]);
        b.named(&["Players", &name, "Rations"], at + sizes.tax + 4, Kind::I32, &RATIONS);
        b.info(&["Players", &name, "Population"], i32_at(&players, at + POPULATION));

        let stores = stores(&buildings, sizes.building, p).filter(|all| STORED.iter().all(|s| total(all, s.1) == goods[s.1]));
        for &(good, g, kind, most) in &STORED {
            let group = group_of(kind);
            let room = stores.iter().flatten().map(|s| s.room(g, kind, most)).sum::<i32>();
            if stores.is_some() && goods[g] + room > 0 {
                b.ranged(&[group, &name, good], at + GOODS + g * 4, Kind::I32, 0, (goods[g] + room).into());
            } else {
                b.info(&[group, &name, good], goods[g]);
            }
        }
        kept.extend(stores.map(|s| (name, s)));
    }
    let mut t = b.finish(if sizes.crusader { CRUSADER } else { KIND }, Checksum::None);
    t.rule(Arc::new(Room(kept)));
    Some(t)
}

/// The stores of each player by the name on the screen. Goods share them, so what one good can
/// come to depends on the others.
#[derive(Debug)]
struct Room(Vec<(String, Vec<Store>)>);

impl Rules for Room {
    fn derived(&self, _: &str, _: &Value) -> Vec<(String, Value)> {
        vec![]
    }
    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        let Some((name, stores)) = self.0.iter().find(|(name, _)| ptr.split('/').nth(2) == Some(name)) else { return Ok(()) };
        let group = ptr.split('/').nth(1).unwrap_or_default();
        let Some(&(_, changed, ..)) = STORED.iter().find(|s| group == group_of(s.2) && ptr.rsplit('/').next() == Some(s.0)) else { return Ok(()) };
        let mut wanted: [i32; 25] = std::array::from_fn(|g| {
            let on_screen = |&(good, _, kind, _): &(&str, usize, i16, i32)| view.get(group_of(kind))?.get(name)?.get(good)?.as_i64();
            if g == changed { v.as_i64() } else { STORED.iter().find(|s| s.1 == g).and_then(on_screen) }.unwrap_or(0) as i32
        });
        // Every good has to find its place, not only the one that changes.
        let mut fits = |n: i32| {
            wanted[changed] = n;
            let mut stores = stores.clone();
            lay_out(&mut stores, &wanted);
            STORED.iter().all(|s| total(&stores, s.1) >= wanted[s.1])
        };
        let n = v.as_i64().unwrap_or(0) as i32;
        if fits(n) {
            return Ok(());
        }
        let (mut most, mut over) = (0, n);
        while over - most > 1 {
            let middle = most + (over - most) / 2;
            if fits(middle) { most = middle } else { over = middle }
        }
        Err(format!("this must be a number from 0 to {most}"))
    }
}

fn group_of(kind: i16) -> &'static str {
    match kind {
        STOCKPILE => "Stockpile",
        GRANARY => "Granary",
        _ => "Armoury",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// You with two stockpile pieces, an empty one, a granary and an armoury, and one opponent.
    fn sample(crusader: bool) -> Vec<u8> {
        let (rows, len) = if crusader { (150, 133_524) } else { (100, 53_784) };
        let s = sizes(len).unwrap();
        let mut players = vec![0u8; len];
        let mut put = |at: usize, n: i32| players[at..at + 4].copy_from_slice(&n.to_le_bytes());
        for (p, pop, gold) in [(1, 122, 931), (2, 50, 734)] {
            let at = p * s.player;
            for (o, n) in [(POPULARITY, 9125), (POPULATION, pop), (GOLD, gold), (s.tax, 3), (s.tax + 4, 2)] {
                put(at + o, n);
            }
        }
        let mut buildings = vec![0u8; s.building * 10];
        let mut put_goods = |i: usize, kind: i16, held: &[(usize, i32)]| {
            let at = i * s.building;
            buildings[at + TYPE..at + TYPE + 2].copy_from_slice(&kind.to_le_bytes());
            buildings[at + OWNER] = 1;
            for &(g, n) in held {
                buildings[at + HELD + g * 4] = n as u8;
                put(s.player + GOODS + g * 4, n + if i == 2 { 40 } else { 0 });
            }
            buildings[at + COUNT] = held.iter().map(|h| h.1).sum::<i32>() as u8;
            buildings[at + ROOM] = held.first().map_or(0, |h| STORED.iter().find(|s| s.1 == h.0).unwrap().3) as u8;
            buildings[at + SHOWN] = held.first().map_or(0, |h| h.0) as u8;
        };
        put_goods(1, STOCKPILE, &[(2, 40)]);
        put_goods(2, STOCKPILE, &[(2, 16)]);
        put_goods(3, STOCKPILE, &[]);
        put_goods(4, GRANARY, &[(10, 101), (13, 7)]);
        put_goods(5, ARMOURY, &[(17, 10)]);
        let mut date = vec![0u8; 900];
        date[808] = 8;
        date[812..814].copy_from_slice(&1190u16.to_le_bytes());
        let mut lords = vec![0u8; 36];
        lords[8] = 1;
        let mut sections = vec![(PLAYERS, players), (BUILDINGS, buildings), (DATE, date), (LOCAL, vec![1, 0, 0, 0])];
        if crusader {
            sections.push((LORDS, lords));
        }

        let mut d = vec![0xFF; 4];
        for block in 0..6u32 {
            d.extend((block * 4).to_le_bytes());
            d.extend(vec![7; block as usize * 4]);
        }
        d.extend([0; 4]);
        let mut columns = vec![0u32; rows * 5];
        let mut body: Vec<u8> = vec![];
        for (i, (id, data)) in sections.iter().enumerate() {
            let from = body.len();
            let packed = data.len() > 100;
            if packed {
                let mut crc = flate2::Crc::new();
                crc.update(data);
                let z = implode(data);
                body.extend([data.len() as u32, z.len() as u32, crc.sum()].iter().flat_map(|n| n.to_le_bytes()));
                body.extend(z);
            } else {
                body.extend(data);
            }
            for (column, n) in [data.len(), body.len() - from, *id as usize, packed.into(), from].into_iter().enumerate() {
                columns[column * rows + i] = n as u32;
            }
        }
        d.extend([36 + 20 * rows as u32, body.len() as u32, sections.len() as u32, 155, 0, 0, 0, 0].iter().flat_map(|n| n.to_le_bytes()));
        d.extend(columns.iter().flat_map(|n| n.to_le_bytes()));
        d.extend([0; 4]);
        d.extend(body);
        d
    }

    #[test]
    fn goods_are_laid_out_over_the_buildings() {
        for crusader in [false, true] {
            let d = sample(crusader);
            assert!(looks(&d));
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            assert_eq!(t.view["Game"]["Date"], "September 1190");
            assert_eq!(t.view["Players"]["You"]["Gold"], 931);
            assert_eq!(t.view["Stockpile"]["You"]["Wood"], 56);
            assert!(t.view["Players"].get(if crusader { "The Rat (player 2)" } else { "Player 2" }).is_some());
            // Three pieces hold 144 of wood; the hops can't come in as well.
            assert!(t.set("/Stockpile/You/Wood", 145.into()).is_err());
            t.set("/Stockpile/You/Wood", 144.into()).unwrap();
            assert!(t.set("/Stockpile/You/Hops", 16.into()).is_err());
            t.set("/Granary/You/Bread", 0.into()).unwrap();
            t.set("/Granary/You/Cheese", 142.into()).unwrap();
            t.set("/Armoury/You/Swords", 40.into()).unwrap();
            t.set("/Players/You/Taxes", "Low taxes".into()).unwrap();
            t.set("/Players/You/Popularity", 100.into()).unwrap();
            let new = t.to_bytes().unwrap();
            let back = parse(&new).unwrap();
            assert_eq!(back.view["Stockpile"]["You"]["Wood"], 144);
            assert_eq!(back.view["Stockpile"]["You"]["Hops"], 0);
            assert_eq!(back.view["Granary"]["You"]["Bread"], 0);
            assert_eq!(back.view["Granary"]["You"]["Cheese"], 142);
            assert_eq!(back.view["Armoury"]["You"]["Swords"], 40);
            assert_eq!(back.view["Players"]["You"]["Taxes"], "Low taxes");
            let dir = directory(&new).unwrap();
            let (s, buildings) = (sizes(read(&new, &dir, PLAYERS).unwrap().len()).unwrap(), read(&new, &dir, BUILDINGS).unwrap());
            let third = &buildings[3 * s.building..];
            assert_eq!((i32_at(third, COUNT), i32_at(third, ROOM), i16_at(third, SHOWN)), (48, 48, 2));
        }
        let d = sample(true);
        assert!(parse(&d[..d.len() - 100]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        for crusader in [false, true] {
            crate::edit_fuzz::edits_hold("sample", &sample(crusader), 10);
        }
    }
}
