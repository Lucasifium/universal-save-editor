//! Heroes of Might and Magic II as played with fheroes2 (`.sav`, `.savc`, `.savh`, `.savm`).
//!
//! The header describes the map; behind it comes the whole world as one zlib stream, everything in
//! big-endian order: the map's tiles, the heroes, the castles and the kingdoms. No checksum. Records
//! have no fixed places, so all of it is walked. Layout, names and limits from the fheroes2 project
//! (GPL-2.0-or-later).

use super::fields::{unique, Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;
use std::io::{Read, Write};

pub const KIND: &str = "Heroes of Might and Magic II save (fheroes2)";
const MARK: [u8; 2] = [0xFF, 0x03];
/// The save versions of fheroes2 1.1.9 to 1.1.19.
const VERSIONS: std::ops::RangeInclusive<u16> = 10_031..=10_036;
const WORLD_MOST: usize = 64 << 20;
/// Limits of fheroes2's own editor.
pub(super) const RESOURCES_MOST: i64 = 999_999;
const ARMY_MOST: i64 = 500_000;
pub(super) const EXPERIENCE_MOST: i64 = 2_990_600;
pub(super) const SPELL_POINTS_MOST: i64 = 999;
pub(super) const SKILL_MOST: i64 = 99;

pub(super) const COLORS: [(&str, u8); 6] = [("Blue", 1), ("Green", 2), ("Red", 4), ("Yellow", 8), ("Orange", 16), ("Purple", 32)];
pub(super) const RESOURCES: [&str; 7] = ["Wood", "Mercury", "Ore", "Sulfur", "Crystal", "Gems", "Gold"];
pub(super) const SKILLS: [&str; 14] = [
    "Pathfinding", "Archery", "Logistics", "Scouting", "Diplomacy", "Navigation", "Leadership", "Wisdom", "Mysticism", "Luck", "Ballistics",
    "Eagle Eye", "Necromancy", "Estates",
];
pub(super) const LEVELS: [(&str, u64); 3] = [("Basic", 1), ("Advanced", 2), ("Expert", 3)];
/// The building that brings a castle its weakest creatures; the other five follow, a bit each.
const FIRST_DWELLING: u32 = 0x0010_0000;

struct Cursor<'a> {
    d: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn skip(&mut self, n: usize) -> Option<usize> {
        let at = self.at;
        self.at = at.checked_add(n).filter(|&e| e <= self.d.len())?;
        Some(at)
    }
    fn u8(&mut self) -> Option<u8> {
        self.skip(1).map(|at| self.d[at])
    }
    fn u16(&mut self) -> Option<u16> {
        self.skip(2).map(|at| u16::from_be_bytes([self.d[at], self.d[at + 1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        self.skip(4).map(|at| u32::from_be_bytes([self.d[at], self.d[at + 1], self.d[at + 2], self.d[at + 3]]))
    }
    /// A counted list of records of `size` bytes: how many, and where the first one is.
    fn list(&mut self, size: usize) -> Option<(usize, usize)> {
        let n = self.u32()? as usize;
        let at = self.skip(n.checked_mul(size)?)?;
        Some((n, at))
    }
    fn text(&mut self) -> Option<String> {
        let (n, at) = self.list(1)?;
        Some(String::from_utf8_lossy(&self.d[at..at + n]).into_owned())
    }
}

struct Header {
    map: String,
    day: [u32; 3],
    version: u16,
    /// Where the stream's two sizes are; the stream itself starts 12 bytes on.
    sizes: usize,
}

fn header(d: &[u8]) -> Option<Header> {
    let mut c = Cursor { d, at: 0 };
    if c.d.get(..2)? != MARK {
        return None;
    }
    c.skip(2)?;
    let named = c.text()?;
    let version = c.u16()?;
    if !VERSIONS.contains(&version) || named != version.to_string() {
        return None;
    }
    c.skip(2)?;
    c.text()?;
    let map = c.text()?;
    c.text()?;
    // Size, difficulty, sides, victory and loss conditions, time, language.
    c.skip(4 + 2 + 12 + 4 + 3 + 4 + 1 + 4 + 4 + 1 + 4)?;
    let day = [c.u32()?, c.u32()?, c.u32()?];
    c.skip(1)?;
    if version >= 10_033 {
        c.text()?;
    }
    c.skip(4)?;
    let sizes = c.at;
    let (_, packed) = (c.u32()?, c.u32()? as usize);
    c.skip(4)?;
    (c.skip(packed)? + packed == d.len()).then_some(Header { map, day, version, sizes })
}

pub fn looks(d: &[u8]) -> bool {
    header(d).is_some()
}

fn world(d: &[u8], h: &Header) -> Option<Vec<u8>> {
    let size = u32::from_be_bytes(d.get(h.sizes..h.sizes + 4)?.try_into().ok()?) as usize;
    if size > WORLD_MOST {
        return None;
    }
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(&d[h.sizes + 12..]).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size).then_some(out)
}

fn put_back(d: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(h) = header(d) else { return d.to_vec() };
    if world(d, &h).as_deref() == Some(inner) {
        return d.to_vec();
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    // Writing to memory can't fail.
    let _ = z.write_all(inner);
    let packed = z.finish().unwrap_or_default();
    let mut out = d[..h.sizes].to_vec();
    out.extend((inner.len() as u32).to_be_bytes());
    out.extend((packed.len() as u32).to_be_bytes());
    out.extend(&d[h.sizes + 8..h.sizes + 12]);
    out.extend(packed);
    out
}

struct Hero {
    /// Attack, defense, knowledge, spell power; then the hero's place, flags, spell points.
    base: usize,
    artifacts: Vec<usize>,
    name: String,
    color: u8,
    experience: usize,
    skills: (usize, usize),
    army: usize,
}

struct Castle {
    name: String,
    color: u8,
    built: u32,
    dwellings: usize,
    army: usize,
}

struct World {
    heroes: Vec<Hero>,
    castles: Vec<Castle>,
    /// Color, and where the seven resources are.
    kingdoms: Vec<(u8, usize)>,
}

/// What heroes and castle captains share: where it starts, and where the artifacts are.
fn leader(c: &mut Cursor, version: u16) -> Option<(usize, Vec<usize>)> {
    let base = c.skip(16 + 4 + 12)?;
    c.list(4)?;
    let n = c.u32()?;
    let mut artifacts = vec![];
    for _ in 0..n {
        artifacts.push(c.skip(4)?);
        if version < 10_036 {
            c.skip(4)?;
        } else {
            c.list(4)?;
        }
    }
    Some((base, artifacts))
}

/// Five troops of a creature and a count, then the formation and the owner.
fn army(c: &mut Cursor) -> Option<usize> {
    let (n, at) = c.list(8)?;
    c.skip(2)?;
    (n == 5).then_some(at)
}

fn walk(d: &[u8], version: u16) -> Option<World> {
    let mut c = Cursor { d, at: 0 };
    let (w, h) = (c.u32()?, c.u32()?);
    let tiles = c.u32()?;
    if !(1..=1024).contains(&w) || !(1..=1024).contains(&h) || w * h != tiles {
        return None;
    }
    for _ in 0..tiles {
        c.skip(19)?;
        c.list(4)?;
        c.skip(2)?;
        c.list(7)?;
        c.list(7)?;
        c.skip(1)?;
    }
    let (mut heroes, mut castles, mut kingdoms) = (vec![], vec![], vec![]);
    for _ in 0..c.u32()? {
        let (base, artifacts) = leader(&mut c, version)?;
        let name = c.text()?;
        let color = c.u8()?;
        let experience = c.skip(4)?;
        let skills = c.list(8)?;
        let army = army(&mut c)?;
        // Id, portrait, race, the ground below; then the route, the patrol and the places visited.
        c.skip(12 + 2 + 1)?;
        c.list(12)?;
        c.skip(8 + 8 + 4)?;
        c.list(6)?;
        c.skip(4)?;
        heroes.push(Hero { base, artifacts, name, color, experience, skills, army });
    }
    for _ in 0..c.u32()? {
        c.skip(4 + 4 + 4)?;
        let built = c.u32()?;
        c.skip(4)?;
        leader(&mut c, version)?;
        let color = c.u8()?;
        let name = c.text()?;
        c.list(4)?;
        c.list(4)?;
        let (n, dwellings) = c.list(4)?;
        let army = army(&mut c)?;
        if n != 6 {
            return None;
        }
        castles.push(Castle { name, color, built, dwellings, army });
    }
    for _ in 0..c.u32()? {
        c.skip(4)?;
        let color = c.u8()?;
        let resources = c.skip(28)?;
        c.skip(4)?;
        c.list(4)?;
        c.list(4)?;
        c.skip(16)?;
        c.list(6)?;
        // The puzzle, then what the puzzle window has drawn, in four counted strips.
        c.text()?;
        for _ in 0..4 {
            let n = c.u8()?;
            c.skip(usize::from(n))?;
        }
        c.skip(12)?;
        if version >= 10_034 {
            c.list(4)?;
        }
        kingdoms.push((color, resources));
    }
    Some(World { heroes, castles, kingdoms })
}

fn color(bit: u8) -> Option<&'static str> {
    COLORS.iter().find(|c| c.1 == bit).map(|c| c.0)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    view(d).ok_or_else(|| problem!(OtherFile, "This is not a Heroes of Might and Magic II (fheroes2) save").into())
}

fn view(d: &[u8]) -> Option<TreeDoc> {
    let head = header(d)?;
    let inner = world(d, &head)?;
    let w = walk(&inner, head.version)?;
    let int = |at: usize| u32::from_be_bytes([inner[at], inner[at + 1], inner[at + 2], inner[at + 3]]);
    let creatures: Vec<(String, u64)> = include_str!("data/heroes2_creatures.txt").lines().zip(1..).map(|(n, i)| (n.to_string(), i)).collect();
    let creatures = Choices::new(&creatures);
    let mut artifacts = vec![("(empty)".to_string(), 0)];
    artifacts.extend(include_str!("data/heroes2_artifacts.txt").lines().filter_map(|l| {
        let (i, n) = l.split_once('\t')?;
        Some((n.to_string(), i.parse().ok()?))
    }));
    let artifacts = Choices::new(&artifacts);
    let levels = Choices::new(&LEVELS.map(|(n, v)| (n.to_string(), v)));

    let mut b = Builder::new(&inner);
    b.big_endian = true;
    b.inside(d, put_back);
    b.info(&["Game", "Map"], head.map);
    let [day, week, month] = head.day;
    b.info(&["Game", "Date"], format!("Month {month}, week {week}, day {day}"));
    for &(bit, at) in &w.kingdoms {
        let Some(color) = color(bit) else { continue };
        for (i, name) in RESOURCES.iter().enumerate() {
            b.ranged(&["Kingdoms", color, name], at + i * 4, Kind::I32, 0, RESOURCES_MOST);
        }
    }
    let troops = |b: &mut Builder, list: &str, who: &str, at: usize| {
        for i in 0..5 {
            let at = at + i * 8;
            // A creature of 0 is an empty place.
            if creatures.has(u64::from(int(at))) && int(at + 4) > 0 {
                let slot = format!("{who}, troop {}", i + 1);
                b.pick_from(&[list, &slot, "Creature"], at, Kind::U32, &creatures);
                b.ranged(&[list, &slot, "Count"], at + 4, Kind::U32, 1, ARMY_MOST);
            }
        }
    };
    let mut seen = vec![];
    for h in &w.heroes {
        let Some(color) = color(h.color) else { continue };
        let who = unique(&mut seen, &format!("{} ({color})", h.name));
        b.ranged(&["Heroes", &who, "Experience"], h.experience, Kind::U32, 0, EXPERIENCE_MOST);
        for (i, name, lo) in [(0, "Attack", 0), (1, "Defense", 0), (3, "Spell power", 1), (2, "Knowledge", 1)] {
            b.ranged(&["Heroes", &who, name], h.base + i * 4, Kind::I32, lo, SKILL_MOST);
        }
        b.ranged(&["Heroes", &who, "Spell points"], h.base + 24, Kind::U32, 0, SPELL_POINTS_MOST);
        for i in 0..h.skills.0 {
            let at = h.skills.1 + i * 8;
            if let Some(name) = (int(at) as usize).checked_sub(1).and_then(|s| SKILLS.get(s)) {
                b.pick_from(&["Skills", &format!("{who}, {name}"), "Level"], at + 4, Kind::U32, &levels);
            }
        }
        troops(&mut b, "Armies", &who, h.army);
        for (i, &at) in h.artifacts.iter().enumerate() {
            // The magic book and spell scrolls carry more than their number and stay as they are.
            b.pick_from(&["Artifacts", &format!("{who}, place {}", i + 1), "Artifact"], at, Kind::U32, &artifacts);
        }
    }
    let mut seen = vec![];
    for c in &w.castles {
        let Some(color) = color(c.color) else { continue };
        let who = unique(&mut seen, &format!("{} ({color})", c.name));
        for i in 0..6 {
            if c.built & FIRST_DWELLING << i != 0 {
                b.ranged(&["Castles", &format!("{who}, dwelling {}", i + 1), "Creatures for hire"], c.dwellings + i * 4, Kind::U32, 0, ARMY_MOST);
            }
        }
        troops(&mut b, "Garrisons", &who, c.army);
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn put(out: &mut Vec<u8>, values: &[i32]) {
        values.iter().for_each(|v| out.extend(v.to_be_bytes()));
    }

    fn text(out: &mut Vec<u8>, s: &str) {
        put(out, &[s.len() as i32]);
        out.extend(s.as_bytes());
    }

    /// A 2 by 2 map with one hero, one castle and one kingdom.
    fn sample(version: u16) -> Vec<u8> {
        let artifacts = |w: &mut Vec<u8>, ids: &[i32]| {
            put(w, &[ids.len() as i32]);
            for &id in ids {
                put(w, &[id]);
                put(w, if version < 10_036 { &[0] } else { &[2, 0, 0] });
            }
        };
        let mut w = vec![];
        put(&mut w, &[2, 2, 4]);
        for _ in 0..4 {
            w.extend([0; 19]);
            put(&mut w, &[3, 0, 0, 0]);
            w.extend([0; 2]);
            put(&mut w, &[1]);
            w.extend([0; 7]);
            put(&mut w, &[0]);
            w.push(0);
        }
        // The hero.
        put(&mut w, &[1, 2, 1, 4, 3, 0, 0, 40, 1000, 1, 6]);
        artifacts(&mut w, &[82, 0]);
        text(&mut w, "Ector");
        w.push(1);
        put(&mut w, &[1200, 1, 7, 1, 5, 2, 30, 0, 0, 0, 0, 0, 0, 0, 0]);
        w.extend([1, 1]);
        put(&mut w, &[3, 3, 1]);
        w.extend([0; 3]);
        put(&mut w, &[0, 0, 0, 0, 0, 0, 0, 0]);
        // The castle.
        put(&mut w, &[1, 0, 0, 1, FIRST_DWELLING as i32, 0]);
        put(&mut w, &[0; 9]);
        artifacts(&mut w, &[]);
        w.push(1);
        text(&mut w, "Willow");
        put(&mut w, &[0, 0, 6, 12, 0, 0, 0, 0, 0, 5, 1, 20, 0, 0, 0, 0, 0, 0, 0, 0]);
        w.extend([1, 1]);
        // The kingdom.
        put(&mut w, &[1, 0]);
        w.push(1);
        put(&mut w, &[20, 5, 20, 5, 5, 5, 7500, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        w.extend([0; 4]);
        put(&mut w, &[0; 3]);
        if version >= 10_034 {
            put(&mut w, &[0]);
        }
        put(&mut w, &[0]);
        w.extend(MARK);

        let mut out = MARK.to_vec();
        text(&mut out, &version.to_string());
        out.extend(version.to_be_bytes());
        out.extend([0; 2]);
        ["map", "Broken Alliance", ""].iter().for_each(|s| text(&mut out, s));
        out.extend([0; 43]);
        put(&mut out, &[3, 2, 1]);
        out.push(0);
        if version >= 10_033 {
            text(&mut out, "");
        }
        put(&mut out, &[1, w.len() as i32]);
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        z.write_all(&w).unwrap();
        let z = z.finish().unwrap();
        put(&mut out, &[z.len() as i32, 0]);
        out.extend(z);
        out
    }

    #[test]
    fn values_read_and_write_back() {
        for version in VERSIONS {
            let d = sample(version);
            assert!(looks(&d), "{version}");
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            let edits = [
                ("/Kingdoms/Blue/Gold", Value::from(7500), Value::from(99_999)),
                ("/Heroes/Ector (Blue)/Spell power", Value::from(3), Value::from(9)),
                ("/Skills/Ector (Blue), Leadership/Level", Value::from("Basic"), Value::from("Expert")),
                ("/Armies/Ector (Blue), troop 1/Creature", Value::from("Archers"), Value::from("Black Dragons")),
                ("/Artifacts/Ector (Blue), place 2/Artifact", Value::from("(empty)"), Value::from("Four-Leaf Clover")),
                ("/Castles/Willow (Blue), dwelling 1/Creatures for hire", Value::from(12), Value::from(40)),
                ("/Garrisons/Willow (Blue), troop 1/Count", Value::from(20), Value::from(500)),
            ];
            for (path, was, new) in &edits {
                assert_eq!(t.view.pointer(path), Some(was), "{path}");
                t.set(path, new.clone()).unwrap();
            }
            assert_eq!(t.view.pointer("/Artifacts/Ector (Blue), place 1"), None, "the magic book is left alone");
            assert!(t.set("/Kingdoms/Blue/Wood", Value::from(-1)).is_err());
            let back = parse(&t.to_bytes().unwrap()).unwrap();
            for (path, _, new) in &edits {
                assert_eq!(back.view.pointer(path), Some(new), "{path}");
            }
            assert!(!looks(&d[..d.len() - 1]), "a cut-off save stays closed");
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(10_036), 30);
    }
}
