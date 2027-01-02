//! Project Zomboid (Build 42): `players.db` in the save's folder. It is an SQLite file whose
//! `localPlayers` (single player and the host of co-op) and `networkPlayers` (dedicated servers)
//! tables hold one big-endian binary record per character (the `data` column), with the death
//! flag in `isDead`.
//!
//! The record layout follows the public notes of alexjthomson's project-zomboid-save-editor (no
//! licence given, so only the facts are used; the code here is new). The record is walked from
//! the front and only accepted when the walk ends exactly on its last byte, which proves the
//! layout for that file. Fixed-size values are edited in place; traits are added and taken out of
//! the record's own list.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::sqlite::Temp;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use rusqlite::{Connection, OpenFlags};
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Project Zomboid players.db";
const TABLES: [&str; 2] = ["localPlayers", "networkPlayers"];

/// The 17 body parts, in the order the game saves them.
const PARTS: [&str; 17] = [
    tx("Left hand"), tx("Right hand"), tx("Left forearm"), tx("Right forearm"), tx("Left upper arm"), tx("Right upper arm"), tx("Upper torso"), tx("Lower torso"), tx("Head"),
    tx("Neck"), tx("Groin"), tx("Left upper leg"), tx("Right upper leg"), tx("Left lower leg"), tx("Right lower leg"), tx("Left foot"), tx("Right foot"),
];

/// The 24 stats, in the order the game saves them.
const STATS: [&str; 24] = [
    "Anger", "Boredom", "Discomfort", "Endurance", "Fatigue", "Fitness", "FoodSickness", "Hunger", "Idleness", "Intoxication", "Morale",
    "NicotineWithdrawal", "Pain", "Panic", "Poison", "Sanity", "Sickness", "Stress", "Temperature", "Thirst", "Unhappiness", "Wetness",
    "ZombieFever", "ZombieInfection",
];

/// Characters whose wounds are listed, so a crowded server's file stays quick to open.
const MOST_WOUNDED: usize = 300;

/// What a wounded part holds, in the order `walk` notes the offsets: true/false marks, then times.
pub const MARKS: [&str; 10] =
    [tx("Cut"), tx("Bitten"), tx("Scratched"), tx("Bleeding"), tx("Deep wound"), tx("Zombie infection"), tx("False infection"), tx("Broken glass"), tx("Stitched"), tx("Bullet")];
pub const TIMES: [&str; 9] = ["Cut time", "Bite time", "Scratch time", "Bleeding time", "Extra pain", "Deep wound time", "Stitch time", "Fracture time", "Burn time"];
/// An infected wound's level; the game drops the infection when it reads 0.
pub const INFECTED: &str = "Wound infection";
/// Wounds that are only a time left to heal.
pub const LASTING: [(&str, &str); 3] = [(tx("Fracture"), "Fracture time"), (tx("Burn"), "Burn time"), (tx("Infected wound"), INFECTED)];

pub struct Trait {
    pub id: &'static str,
    pub name: &'static str,
    /// Costs points when the character is made (a negative trait gives points back).
    pub good: bool,
    /// Comes with a job or with the character's weight, so it isn't offered.
    pub locked: bool,
    /// The ids it can't be combined with.
    pub not_with: Vec<&'static str>,
}

/// Every trait of Build 42, by kind and name.
pub fn traits() -> &'static [Trait] {
    static ALL: OnceLock<Vec<Trait>> = OnceLock::new();
    ALL.get_or_init(|| {
        let row = |l: &'static str| {
            let f: Vec<&str> = l.split('\t').collect();
            let [id, name, kind, not_with] = f[..] else { return None };
            Some(Trait { id, name, good: kind == "good", locked: kind == "locked", not_with: not_with.split(',').filter(|x| !x.is_empty()).collect() })
        };
        include_str!("data/zomboid_traits.tsv").lines().filter_map(row).collect()
    })
}

pub struct Skill {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
}

const fn skill(id: &'static str, name: &'static str, group: &'static str) -> Skill {
    Skill { id, name, group }
}

/// Every skill of Build 42 as the game's own character page lists them.
pub const SKILLS: [Skill; 35] = [
    skill("Fitness", "Fitness", "Physical"),
    skill("Strength", "Strength", "Physical"),
    skill("Sprinting", "Running", "Physical"),
    skill("Lightfoot", "Lightfooted", "Physical"),
    skill("Nimble", "Nimble", "Physical"),
    skill("Sneak", "Sneaking", "Physical"),
    skill("Axe", "Axe", "Combat"),
    skill("Blunt", "Long Blunt", "Combat"),
    skill("SmallBlunt", "Short Blunt", "Combat"),
    skill("LongBlade", "Long Blade", "Combat"),
    skill("SmallBlade", "Short Blade", "Combat"),
    skill("Spear", "Spear", "Combat"),
    skill("Maintenance", "Maintenance", "Combat"),
    skill("Aiming", "Aiming", "Combat"),
    skill("Reloading", "Reloading", "Combat"),
    skill("Woodwork", "Carpentry", "Crafting"),
    skill("Carving", "Carving", "Crafting"),
    skill("Cooking", "Cooking", "Crafting"),
    skill("Electricity", "Electrical", "Crafting"),
    skill("Glassmaking", "Glassmaking", "Crafting"),
    skill("FlintKnapping", "Knapping", "Crafting"),
    skill("Masonry", "Masonry", "Crafting"),
    skill("Blacksmith", "Blacksmithing", "Crafting"),
    skill("Mechanics", "Mechanics", "Crafting"),
    skill("Pottery", "Pottery", "Crafting"),
    skill("Tailoring", "Tailoring", "Crafting"),
    skill("MetalWelding", "Welding", "Crafting"),
    skill("Farming", "Agriculture", "Survival"),
    skill("Husbandry", "Animal Care", "Survival"),
    skill("Butchering", "Butchering", "Survival"),
    skill("Doctor", "First Aid", "Survival"),
    skill("Fishing", "Fishing", "Survival"),
    skill("PlantScavenging", "Foraging", "Survival"),
    skill("Tracking", "Tracking", "Survival"),
    skill("Trapping", "Trapping", "Survival"),
];

/// The experience a skill (shown as `name`) has when it reaches `level` (0 to 10).
pub fn xp_for(name: &str, level: usize) -> f64 {
    const MOST: [f64; 11] = [0.0, 75.0, 225.0, 525.0, 1275.0, 2775.0, 5775.0, 10275.0, 16275.0, 23775.0, 32775.0];
    const BODY: [f64; 11] = [0.0, 1500.0, 4500.0, 10500.0, 19500.0, 37500.0, 67500.0, 127500.0, 217500.0, 337500.0, 487500.0];
    let steps = if matches!(name, "Strength" | "Fitness") { BODY } else { MOST };
    steps[level.min(10)]
}

/// Can't both be on one character.
pub fn clash(a: &Trait, b: &Trait) -> bool {
    a.not_with.contains(&b.id) || b.not_with.contains(&a.id)
}

/// Names the screen shows from this file's tables, for the translation check.
pub fn labels() -> impl Iterator<Item = &'static str> {
    traits().iter().map(|t| t.name).chain(SKILLS.iter().map(|s| s.name))
}

fn known(id: &str) -> Option<&'static Trait> {
    let id = id.strip_prefix(PREFIX)?;
    traits().iter().find(|t| t.id == id)
}

const PREFIX: &str = "base:";

struct R<'a> {
    d: &'a [u8],
    at: usize,
}

impl R<'_> {
    fn skip(&mut self, n: usize) -> Option<()> {
        self.at = self.at.checked_add(n).filter(|e| *e <= self.d.len())?;
        Some(())
    }
    fn byte(&mut self) -> Option<u8> {
        let b = *self.d.get(self.at)?;
        self.at += 1;
        Some(b)
    }
    /// A one-byte true/false (0 or 1 only).
    fn flag(&mut self) -> Option<bool> {
        match self.byte()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
    fn i16(&mut self) -> Option<i16> {
        let v = i16::from_be_bytes(self.d.get(self.at..self.at + 2)?.try_into().ok()?);
        self.at += 2;
        Some(v)
    }
    fn i32(&mut self) -> Option<i32> {
        let v = i32::from_be_bytes(self.d.get(self.at..self.at + 4)?.try_into().ok()?);
        self.at += 4;
        Some(v)
    }
    /// A count that must be small enough to be believable.
    fn count(&mut self, max: i32) -> Option<usize> {
        let n = self.i32()?;
        (0..=max).contains(&n).then_some(n as usize)
    }
    /// A string: 16-bit byte length, then UTF-8.
    fn text(&mut self) -> Option<String> {
        let n = self.i16()?;
        if n < 0 {
            return None;
        }
        let s = self.d.get(self.at..self.at + n as usize)?;
        self.at += n as usize;
        String::from_utf8(s.to_vec()).ok()
    }
    fn texts(&mut self, n: usize) -> Option<()> {
        (0..n).try_for_each(|_| self.text().map(|_| ()))
    }
    fn color(&mut self) -> Option<()> {
        self.skip(3)
    }
    /// A Kahlua table: count, then (type, key) and (type, value) pairs.
    fn table(&mut self, depth: usize) -> Option<()> {
        if depth > 8 {
            return None;
        }
        for _ in 0..self.count(100_000)? {
            for is_value in [false, true] {
                match self.byte()? {
                    0 => {
                        self.text()?;
                    }
                    1 => self.skip(8)?,
                    2 if is_value => self.table(depth + 1)?,
                    3 if is_value => {
                        self.flag()?;
                    }
                    _ => return None,
                }
            }
        }
        Some(())
    }
    fn item_visual(&mut self) -> Option<()> {
        let f = self.byte()?;
        self.texts(3)?;
        if f & 1 != 0 {
            self.color()?;
        }
        for bit in [2, 4] {
            if f & bit != 0 {
                self.skip(1)?;
            }
        }
        if f & 8 != 0 {
            self.skip(4)?;
        }
        if f & 0x10 != 0 {
            self.text()?;
        }
        for _ in 0..6 {
            self.byte_array()?;
        }
        Some(())
    }
    fn byte_array(&mut self) -> Option<()> {
        let n = self.byte()?;
        self.skip(n as usize)
    }
}

struct Walk {
    name: String,
    profession: String,
    stats: usize,
    parts: Vec<Part>,
    /// When the zombie infection began and how long it takes, both -1 when there is none.
    infection: usize,
    hours: usize,
    kills: usize,
    survivor_kills: usize,
    weight: usize,
    /// Where the list of traits starts (its count).
    traits_at: usize,
    traits: Vec<String>,
    /// Where the lists of experience and levels start (their counts).
    xp_at: usize,
    levels_at: usize,
    /// (perk id, offset of its level, offset of its experience).
    perks: Vec<(String, Option<usize>, Option<usize>)>,
}

/// The offsets of one body part's values.
struct Part {
    health: usize,
    marks: [usize; MARKS.len()],
    times: [usize; TIMES.len()],
    /// How far an infected wound (not the zombie infection) has come, if there is one.
    infected: Option<usize>,
    /// The cut's time is kept twice.
    cut_again: usize,
}

/// Walks a whole record; `None` unless every byte is accounted for.
fn walk(d: &[u8], ver: i32) -> Option<Walk> {
    if !(217..=400).contains(&ver) {
        return None;
    }
    let mut r = R { d, at: 0 };
    r.skip(2 + 8 + 12 + 4)?; // two type bytes, offsets, position, direction
    if r.flag()? {
        r.table(0)?; // mod data
    }
    let (mut forename, mut surname, mut profession) = (String::new(), String::new(), String::new());
    if r.flag()? {
        r.i32()?;
        forename = r.text()?;
        surname = r.text()?;
        r.text()?; // torso model
        r.i32()?; // gender
        profession = r.text()?;
        if r.i32()? == 1 {
            let n = r.count(1000)?;
            r.texts(n)?;
        }
        for _ in 0..r.count(1000)? {
            r.text()?;
            r.i32()?;
        }
        r.text()?;
        r.skip(8)?; // voice pitch and type
    }
    // How the character looks.
    let f = r.byte()?;
    for bit in [4, 2, 8] {
        if f & bit != 0 {
            r.color()?;
        }
    }
    r.skip(3)?;
    for bit in [0x40, 0x10, 0x20] {
        if f & bit != 0 {
            r.text()?;
        }
    }
    for _ in 0..3 {
        r.byte_array()?;
    }
    for _ in 0..r.byte()? {
        r.item_visual()?;
    }
    r.text()?;
    let f2 = r.byte()?;
    for bit in [4, 2] {
        if f2 & bit != 0 {
            r.color()?;
        }
    }
    // The inventory: each item has its own length, so items are stepped over.
    r.text()?;
    r.flag()?;
    for _ in 0..r.i16().filter(|n| *n >= 0)? {
        let same = r.i32().filter(|n| *n >= 1)? as usize;
        let len = r.i32().filter(|n| *n >= 7)? as usize;
        r.skip(len)?;
        r.skip((same - 1).checked_mul(4)?)?;
    }
    r.flag()?;
    r.skip(4)?;
    r.flag()?; // asleep
    r.skip(4)?;
    let stats = r.at;
    r.skip(24 * 4)?;
    // The body.
    let mut parts = Vec::new();
    for _ in 0..PARTS.len() {
        let first = r.at;
        let mut flags = [false; 8]; // cut, bitten, scratched, bandaged, bleeding, deep, false infection, infected
        for f in &mut flags {
            *f = r.flag()?;
        }
        let health = r.at;
        r.skip(4)?;
        if flags[3] {
            r.skip(4)?; // bandage life
        }
        let mut infected = None;
        if r.flag()? {
            infected = Some(r.at);
            r.skip(4)?;
        }
        let times = r.at; // cut, bite, scratch, bleeding, alcohol, extra pain, deep wound
        r.skip(7 * 4)?;
        let glass = r.at;
        r.skip(3)?; // glass, bandage experience, stitched
        let stitch = r.at;
        r.skip(4)?;
        r.skip(2)?;
        let fracture = r.at;
        r.skip(4)?;
        if r.flag()? {
            r.skip(4)?; // splint factor
        }
        let bullet = r.at;
        r.flag()?;
        let burn = r.at;
        r.skip(4)?;
        r.flag()?;
        r.skip(4)?;
        r.texts(2)?;
        parts.push(Part {
            health,
            marks: [first, first + 1, first + 2, first + 4, first + 5, first + 7, first + 6, glass, glass + 2, bullet],
            times: [times, times + 4, times + 8, times + 12, times + 20, times + 24, stitch, fracture, burn],
            infected,
            cut_again: r.at,
        });
        r.skip(12)?;
        if ver >= 227 {
            r.skip(12)?;
        }
    }
    r.skip(4)?;
    r.flag()?;
    r.skip(4)?;
    if ver >= 222 {
        r.skip(4)?;
    }
    r.flag()?;
    let infection = r.at + 3 * 4;
    r.skip(6 * 4)?;
    if r.flag()? {
        // Body temperature.
        r.skip(2 * 4)?;
        if ver >= 243 {
            r.skip(4)?;
        }
        r.skip(5 * 4)?;
        if ver >= 249 {
            r.skip(4)?;
        }
        for _ in 0..r.count(100)? {
            r.skip(6 * 4)?;
            if ver >= 241 {
                r.skip(4)?;
            }
            if ver >= 243 {
                r.skip(12)?;
            }
        }
    }
    // Traits and skills.
    let traits_at = r.at;
    let n = r.count(1000)?;
    let mut traits = Vec::new();
    for _ in 0..n {
        traits.push(r.text()?);
    }
    r.skip(12)?; // total experience, level, last level
    let mut perks: Vec<(String, Option<usize>, Option<usize>)> = Vec::new();
    let slot = |id: String, perks: &mut Vec<(String, Option<usize>, Option<usize>)>| -> usize {
        match perks.iter().position(|p| p.0 == id) {
            Some(i) => i,
            None => {
                perks.push((id, None, None));
                perks.len() - 1
            }
        }
    };
    let xp_at = r.at;
    for _ in 0..r.count(1000)? {
        let id = r.text()?;
        let i = slot(id, &mut perks);
        perks[i].2 = Some(r.at);
        r.skip(4)?;
    }
    let levels_at = r.at;
    for _ in 0..r.count(1000)? {
        let id = r.text()?;
        let i = slot(id, &mut perks);
        perks[i].1 = Some(r.at);
        r.skip(4)?;
    }
    for _ in 0..r.count(1000)? {
        r.text()?;
        r.skip(6)?;
    }
    // The rest of the character.
    r.skip(8)?;
    r.flag()?;
    r.skip(8 * 4)?;
    for _ in 0..r.count(100_000)? {
        r.text()?;
        r.skip(4)?;
    }
    r.skip(4)?;
    let n = r.count(100_000)?;
    r.texts(n)?;
    r.skip(4 * 4)?;
    for _ in 0..6 {
        r.flag()?;
    }
    for _ in 0..[(202, 1), (217, 2)].iter().filter(|(v, _)| ver >= *v).map(|(_, n)| n).sum::<usize>() {
        r.flag()?;
    }
    r.flag()?;
    r.flag()?;
    if ver >= 230 {
        r.flag()?;
        r.flag()?;
    }
    r.flag()?;
    r.flag()?;
    for _ in 0..r.count(100_000)? {
        r.text()?;
        r.skip(4)?;
    }
    if ver >= 222 {
        let n = r.count(100_000)?;
        r.texts(n)?;
    }
    r.skip(8)?;
    if ver >= 231 {
        let n = r.count(10_000)?;
        r.skip(n)?;
    }
    let hours = r.at;
    r.skip(8)?;
    let kills = r.at;
    r.skip(4)?;
    for _ in 0..r.byte()? {
        r.text()?;
        r.skip(2)?;
    }
    r.skip(4)?;
    let survivor_kills = r.at;
    r.skip(4)?;
    let weight = r.at + 16;
    r.skip(5 * 4)?;
    r.flag()?;
    r.text()?;
    r.skip(12)?;
    r.text()?;
    r.flag()?;
    r.flag()?;
    if ver >= 239 {
        r.flag()?;
    }
    r.skip(1)?;
    if r.flag()? {
        r.skip(10)?;
    }
    for _ in 0..r.count(100_000)? {
        r.skip(16)?;
    }
    // Fitness: four lists of (name, 4 bytes), a list of names, and a list of (name, 8 bytes).
    for (named, size) in [(true, 4usize), (true, 4), (true, 4), (false, 0), (true, 8)] {
        for _ in 0..r.count(100_000)? {
            r.text()?;
            if named {
                r.skip(size)?;
            }
        }
    }
    let n = r.i16().filter(|n| *n >= 0)? as usize;
    r.skip(n.saturating_mul(2))?;
    for _ in 0..r.i16().filter(|n| *n >= 0)? {
        r.text()?;
    }
    if ver >= 203 {
        r.skip(1)?;
    }
    if ver >= 228 {
        for _ in 0..r.count(1_000_000)? {
            let chars = r.count(10_000)?;
            r.skip(chars * 2 + 12)?;
        }
    }
    (r.at == d.len()).then_some(Walk { name: format!("{forename} {surname}").trim().to_string(), profession, stats, parts, infection, hours, kills, survivor_kills, weight, traits_at, traits, xp_at, levels_at, perks })
}

struct Row {
    table: &'static str,
    id: i64,
    version: i32,
    data: Vec<u8>,
    dead: bool,
    account: String,
}

/// Every character row, local players first, each table by id.
fn rows(d: &[u8]) -> Option<Vec<Row>> {
    let tmp = Temp::new(d).ok()?;
    let conn = Connection::open_with_flags(&tmp.0, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let mut out = Vec::new();
    for table in TABLES {
        let account = if table == "networkPlayers" { "COALESCE(username, '')" } else { "''" };
        let sql = format!("SELECT id, worldversion, data, isDead, {account} FROM {table} ORDER BY id");
        let Ok(mut st) = conn.prepare(&sql) else { continue };
        let found = st
            .query_map([], |r| {
                Ok(Row {
                    table,
                    id: r.get(0)?,
                    version: r.get::<_, i64>(1)? as i32,
                    data: r.get(2)?,
                    dead: r.get::<_, i64>(3).unwrap_or(0) != 0,
                    account: r.get(4)?,
                })
            })
            .ok()?
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        out.extend(found);
    }
    drop(conn);
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"SQLite format 3\0") && parse(d).is_ok()
}

/// One character in the shown bytes: the record's length, the record, the death flag.
fn next_record(inner: &[u8], at: usize) -> Option<(std::ops::Range<usize>, bool)> {
    let len = u32::from_be_bytes(inner.get(at..at + 4)?.try_into().ok()?) as usize;
    let end = (at + 4).checked_add(len)?;
    Some((at + 4..end, *inner.get(end)? != 0))
}

/// Puts the edited records back into the database.
/// Returns nothing when that fails, so a failed save is reported and never looks like a saved one.
fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let go = || -> Option<Vec<u8>> {
        let found = rows(outer)?;
        let tmp = Temp::new(outer).ok()?;
        {
            let conn = Connection::open(&tmp.0).ok()?;
            conn.execute_batch("BEGIN").ok()?;
            let mut at = 0;
            for r in &found {
                let (place, dead) = next_record(inner, at)?;
                at = place.end + 1;
                let new = &inner[place];
                if new != r.data || dead != r.dead {
                    let n = conn.execute(&format!("UPDATE {} SET data = ?1, isDead = ?2 WHERE id = ?3", r.table), rusqlite::params![new, dead, r.id]).ok()?;
                    if n != 1 {
                        return None;
                    }
                }
            }
            conn.execute_batch("COMMIT").ok()?;
        }
        std::fs::read(&tmp.0).ok()
    };
    // An empty answer tells the caller the edits could not be written (never the unchanged file).
    go().unwrap_or_default()
}

/// Adds or takes out the traits that were ticked and adds the skills the record didn't have. A tag
/// holds the character's row and version, what changes, and its id.
fn change_lists(buf: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    type Change<'a> = (&'a str, &'a str, &'a str);
    let mut per_row: std::collections::BTreeMap<usize, (i32, Vec<Change>)> = Default::default();
    for (tag, v) in chosen {
        let mut f = tag.splitn(4, '/');
        let (row, ver, what, id) = (|| Some((f.next()?.parse().ok()?, f.next()?.parse().ok()?, f.next()?, f.next()?)))().ok_or(problem!(NotInGame))?;
        per_row.entry(row).or_insert((ver, vec![])).1.push((what, id, v));
    }
    let broken = "The character's record could not be read back";
    let mut out = Vec::with_capacity(buf.len() + 256);
    let (mut at, mut row) = (0, 0);
    while at < buf.len() {
        let (place, _) = next_record(buf, at).ok_or(broken)?;
        let mut record = buf[place.clone()].to_vec();
        if let Some((ver, wanted)) = per_row.get(&row) {
            let w = walk(&record, *ver).ok_or(broken)?;
            // From the back, so the places before stay as they were read.
            for (what, list) in [("Level", w.levels_at), ("XP", w.xp_at)] {
                for (_, id, v) in wanted.iter().filter(|c| c.0 == what) {
                    let n: f32 = v.parse().map_err(|_| problem!(Number))?;
                    let value = if what == "XP" { n.to_be_bytes() } else { (n as i32).to_be_bytes() };
                    let count = i32::from_be_bytes(record[list..list + 4].try_into().map_err(|_| broken)?) + 1;
                    record[list..list + 4].copy_from_slice(&count.to_be_bytes());
                    record.splice(list + 4..list + 4, text(id).into_iter().chain(value));
                }
            }
            let list = with_traits(&w.traits, wanted.iter().filter(|c| c.0 == "Trait").map(|c| (c.1, c.2 == "true")))?;
            let old: usize = 4 + w.traits.iter().map(|t| 2 + t.len()).sum::<usize>();
            let new: Vec<u8> = (list.len() as i32).to_be_bytes().into_iter().chain(list.iter().flat_map(|t| text(t))).collect();
            record.splice(w.traits_at..w.traits_at + old, new);
        }
        out.extend((record.len() as u32).to_be_bytes());
        out.extend(record);
        out.push(buf[place.end]);
        at = place.end + 1;
        row += 1;
    }
    *buf = out;
    Ok(())
}

/// A string as the game writes it.
fn text(s: &str) -> Vec<u8> {
    [&(s.len() as i16).to_be_bytes()[..], s.as_bytes()].concat()
}

/// The traits after the changes. Refuses a pair the game doesn't allow together.
fn with_traits<'a>(now: &[String], wanted: impl Iterator<Item = (&'a str, bool)>) -> Result<Vec<String>, String> {
    let mut list = now.to_vec();
    let mut added = vec![];
    for (id, on) in wanted {
        let full = format!("{PREFIX}{id}");
        list.retain(|t| *t != full);
        if on {
            added.extend(known(&full));
            list.push(full);
        }
    }
    for new in added {
        if let Some(other) = list.iter().filter_map(|t| known(t)).find(|t| clash(t, new)) {
            return Err(format!("{} and {} can't be combined", new.name, other.name));
        }
    }
    Ok(list)
}

/// A skill id such as `base:woodwork` as a name to show.
fn skill_name(id: &str) -> String {
    let id = id.rsplit(':').next().unwrap_or(id).replace('_', " ");
    let mut c = id.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    build(d).ok_or_else(|| problem!(OtherFile, "not a Project Zomboid players.db this editor can read").to_string())
}

fn build(d: &[u8]) -> Option<TreeDoc> {
    let found = rows(d).filter(|r| !r.is_empty())?;
    let mut walks = Vec::new();
    for r in &found {
        walks.push(walk(&r.data, r.version)?);
    }
    // The records and their death flags, one after another.
    let mut buf = Vec::new();
    let mut base = Vec::new();
    for r in &found {
        buf.extend((r.data.len() as u32).to_be_bytes());
        base.push(buf.len());
        buf.extend(&r.data);
        buf.push(u8::from(r.dead));
    }
    let mut b = Builder::new(&buf);
    b.big_endian = true;
    b.inside(d, put);
    let many = found.len() > 1;
    b.info(&["About", "Characters"], found.len());
    b.info(&["About", "World version"], found[0].version);
    for (i, (w, r)) in walks.iter().zip(&found).enumerate() {
        let o = base[i];
        let who = if many { format!("{} - {}", i + 1, w.name) } else { w.name.clone() };
        let who = if who.is_empty() { format!("Character {}", i + 1) } else { who };
        if !w.profession.is_empty() {
            b.info(&["Characters", &who, "Job"], w.profession.trim_start_matches("base:").to_string());
        }
        if !r.account.is_empty() {
            b.info(&["Characters", &who, "Account"], r.account.clone());
        }
        // The traits the player picks are ticks; those of the job, the weight or a mod are named.
        let ours = w.profession.starts_with(PREFIX) && w.traits.iter().all(|t| t.contains(':'));
        let fixed: Vec<String> = w.traits.iter().filter(|t| !ours || known(t).is_none_or(|k| k.locked)).map(|t| known(t).map_or_else(|| skill_name(t), |k| k.name.to_string())).collect();
        b.info(&["Characters", &who, "Other traits"], fixed.join(", "));
        if ours {
            let locked: Vec<&Trait> = w.traits.iter().filter_map(|t| known(t)).filter(|k| k.locked).collect();
            for t in traits().iter().filter(|t| !t.locked) {
                let now = w.traits.iter().any(|x| x.strip_prefix(PREFIX) == Some(t.id));
                if now || !locked.iter().any(|l| clash(l, t)) {
                    b.choose_at(&["Traits", &who, t.name], now, format!("{i}/{}/Trait/{}", r.version, t.id));
                }
            }
        }
        b.ranged(&["Characters", &who, "Hours survived"], o + w.hours, Kind::F64Int, 0, OPEN)?;
        b.ranged(&["Characters", &who, "Zombie kills"], o + w.kills, Kind::I32, 0, OPEN)?;
        b.ranged(&["Characters", &who, "Survivor kills"], o + w.survivor_kills, Kind::I32, 0, OPEN)?;
        b.ranged(&["Characters", &who, "Weight (kg)"], o + w.weight, Kind::F32, 30, 150)?;
        b.field(&["Characters", &who, "Dead"], o + r.data.len(), Kind::B8);
        let stat = |name: &str| STATS.iter().position(|s| *s == name).map(|n| o + w.stats + n * 4);
        for (group, list) in [
            ("Needs", &[("Hunger", 0, 1), ("Thirst", 0, 1), ("Fatigue", 0, 1), ("Endurance", 0, 1), ("Stress", 0, 1), ("Morale", 0, 1), ("Sanity", 0, 1), ("Boredom", 0, 100), ("Unhappiness", 0, 100)][..]),
            ("Condition", &[("Pain", 0, 100), ("Panic", 0, 100), ("Sickness", 0, 1), ("FoodSickness", 0, 100), ("Poison", 0, 100), ("Intoxication", 0, 100), ("Wetness", 0, 100), ("Temperature", 20, 40), ("ZombieInfection", 0, 100), ("ZombieFever", 0, 100)][..]),
        ] {
            for &(name, lo, hi) in list {
                let label = if name == "FoodSickness" { "Food sickness" } else if name == "ZombieInfection" { "Zombie infection" } else if name == "ZombieFever" { "Zombie fever" } else { name };
                if let Some(at) = stat(name) {
                    b.ranged(&[group, &who, label], at, Kind::F32, lo, hi)?;
                }
            }
        }
        for (n, part) in PARTS.iter().enumerate() {
            b.ranged(&["Body health", &who, part], o + w.parts[n].health, Kind::F32, 0, 100)?;
        }
        for (n, part) in PARTS.iter().enumerate().filter(|_| found.len() <= MOST_WOUNDED) {
            let p = &w.parts[n];
            for (name, at) in MARKS.iter().zip(p.marks) {
                b.field(&["Wounds", &who, part, name], o + at, Kind::B8);
            }
            for (name, at) in TIMES.iter().zip(p.times) {
                b.ranged(&["Wounds", &who, part, name], o + at, Kind::F32, 0, OPEN)?;
            }
            b.mirror(&["Wounds", &who, part, TIMES[0]], o + p.cut_again);
            if let Some(at) = p.infected {
                b.ranged(&["Wounds", &who, part, INFECTED], o + at, Kind::F32, 0, OPEN)?;
            }
        }
        b.ranged(&["Infection", &who, "Began at (hours, -1 for never)"], o + w.infection, Kind::F32, -1, OPEN)?;
        b.ranged(&["Infection", &who, "Lasts (hours, -1 for never)"], o + w.infection + 4, Kind::F32, -1, OPEN)?;
        let mut perks: Vec<(&str, Option<usize>, Option<usize>)> = w.perks.iter().map(|(id, l, x)| (id.as_str(), *l, *x)).collect();
        if ours {
            // Skills the character hasn't used yet are not in the record.
            perks.extend(SKILLS.iter().filter(|s| !w.perks.iter().any(|p| p.0 == s.id)).map(|s| (s.id, None, None)));
        }
        for (id, level, xp) in perks {
            // A mod's skill named like one of the game's is shown by its whole id.
            let own = skill_name(id);
            let taken = SKILLS.iter().any(|s| s.name == own || s.id == own) || w.perks.iter().filter(|p| skill_name(&p.0) == own).count() > 1;
            let name = SKILLS.iter().find(|s| s.id == id).map_or_else(|| if taken { id.to_string() } else { own }, |s| s.name.to_string());
            for (what, at, kind, most) in [("Level", level, Kind::I32, 10), ("XP", xp, Kind::F32, 999_999)] {
                let path = ["Skills", who.as_str(), name.as_str(), what];
                match at {
                    Some(at) => drop(b.ranged(&path, o + at, kind, 0, most)?),
                    None if ours => b.missing(&path, kind, most, format!("{i}/{}/{what}/{id}", r.version)),
                    None => {}
                }
            }
        }
    }
    Some(b.finish_with(KIND, Checksum::None, Some(change_lists)))
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    use super::*;
    use serde_json::json;

    /// A Build 42 database with one made-up character: a bitten hand and three traits.
    pub fn sample() -> Vec<u8> {
        let text = |b: &mut Vec<u8>, s: &str| {
            b.extend((s.len() as i16).to_be_bytes());
            b.extend(s.as_bytes());
        };
        let mut b = vec![0u8; 26];
        b.extend([0, 1]); // no mod data; described
        b.extend([0; 4]);
        text(&mut b, "Sam");
        text(&mut b, "Sample");
        text(&mut b, "Kate");
        b.extend([0; 4]);
        text(&mut b, "base:burglar");
        b.extend([0; 8]);
        text(&mut b, "");
        b.extend([0; 8]);
        b.extend([0; 1 + 3 + 3 + 1 + 2 + 1]); // looks
        text(&mut b, "inventorymale");
        b.extend([0; 1 + 2 + 1 + 4 + 1 + 4]);
        for s in 0..STATS.len() {
            b.extend((if s == 7 { 0.75f32 } else { 0.0 }).to_be_bytes());
        }
        for p in 0..PARTS.len() {
            let bite = p == 0;
            b.extend([0, u8::from(bite), 0, 0, 0, 0, 0, u8::from(bite)]);
            b.extend((if bite { 40f32 } else { 100.0 }).to_be_bytes());
            b.push(0);
            b.extend(0f32.to_be_bytes());
            b.extend((if bite { 30f32 } else { 0.0 }).to_be_bytes());
            b.extend([0; 5 * 4 + 3 + 4 + 2 + 4 + 1 + 1 + 4 + 1 + 4 + 4 + 12 + 12]);
        }
        b.extend([0; 4 + 1 + 4 + 4 + 1 + 12]);
        b.extend(12.5f32.to_be_bytes());
        b.extend(48f32.to_be_bytes());
        b.extend([0; 4 + 1]);
        b.extend(3i32.to_be_bytes());
        for t in ["base:burglar", "base:brave", "base:smoker"] {
            text(&mut b, t);
        }
        b.extend([0; 12]);
        for v in [100f32.to_be_bytes(), 2i32.to_be_bytes()] {
            b.extend(1i32.to_be_bytes());
            text(&mut b, "Woodwork");
            b.extend(v);
        }
        b.extend([0; 4]);
        b.extend([0; 8 + 1 + 32 + 4 + 4 + 4 + 16 + 6 + 3 + 2 + 2 + 2 + 4 + 4 + 8 + 4]);
        b.extend(36f64.to_be_bytes());
        b.extend(12i32.to_be_bytes());
        b.extend([0; 1 + 4 + 4 + 16]);
        b.extend(80f32.to_be_bytes());
        b.extend([0; 1 + 2 + 12 + 2 + 3 + 1 + 1 + 4 + 5 * 4 + 2 + 2 + 1 + 4]);
        assert!(walk(&b, 249).is_some(), "the made-up record is whole");
        let tmp = Temp::new(&[]).unwrap();
        let conn = Connection::open(&tmp.0).unwrap();
        conn.execute_batch("CREATE TABLE localPlayers (id INTEGER PRIMARY KEY, name TEXT, worldversion INTEGER, data BLOB, isDead BOOLEAN);").unwrap();
        conn.execute("INSERT INTO localPlayers VALUES (1, 'Sam', 249, ?1, 0)", [&b]).unwrap();
        drop(conn);
        std::fs::read(&tmp.0).unwrap()
    }

    #[test]
    fn traits_and_wounds_change_and_read_back() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Characters"]["Sam Sample"]["Other traits"], "Burglar");
        assert_eq!(t.view["Traits"]["Sam Sample"]["Brave"], true);
        t.set("/Traits/Sam Sample/Athletic", json!(true)).unwrap();
        assert!(t.to_bytes().is_err(), "a smoker can't be athletic");
        t.set("/Traits/Sam Sample/Smoker", json!(false)).unwrap();
        t.set("/Wounds/Sam Sample/Left hand/Bitten", json!(false)).unwrap();
        t.set("/Skills/Sam Sample/Carpentry/Level", json!(7)).unwrap();
        t.set("/Skills/Sam Sample/Short Blade/Level", json!(3)).unwrap();
        t.set("/Skills/Sam Sample/Short Blade/XP", json!(525)).unwrap();
        t.set("/Skills/Sam Sample/Axe/XP", json!(10)).unwrap();
        let out = t.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view, t.view);
        assert_eq!(walk(&rows(&out).unwrap()[0].data, 249).unwrap().traits, ["base:burglar", "base:brave", "base:athletic"]);
    }

    /// The table is whole, and every pair is known on at least one side.
    #[test]
    fn traits_are_listed_once_each() {
        assert_eq!(traits().len(), 97);
        for t in traits() {
            assert!(t.not_with.iter().all(|x| traits().iter().any(|o| o.id == *x)), "{}", t.id);
            assert!(t.locked || traits().iter().filter(|o| !o.locked && o.name == t.name).count() == 1, "{}", t.name);
        }
    }

    /// A real players.db: `ZOMBOID_DB=path cargo test --profile tests --lib zomboid_real -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn zomboid_real() {
        let d = std::fs::read(std::env::var("ZOMBOID_DB").unwrap()).unwrap();
        assert!(looks(&d));
        let t = parse(&d).unwrap();
        println!("{}", serde_json::to_string_pretty(&t.view).unwrap());
        assert_eq!(t.to_bytes().unwrap(), d);
        // Edits land in the right character's record and nothing else moves.
        let mut t = t;
        let who = "/Needs/2 - Olin Parrott/Hunger";
        t.set(who, serde_json::json!(0.5)).unwrap();
        t.set("/Characters/2 - Olin Parrott/Zombie kills", serde_json::json!(999)).unwrap();
        t.set("/Characters/2 - Olin Parrott/Dead", serde_json::json!(true)).unwrap();
        assert!(t.set("/Needs/2 - Olin Parrott/Thirst", serde_json::json!(2)).is_err());
        t.set("/Traits/2 - Olin Parrott/Organized", json!(true)).unwrap();
        t.set("/Skills/2 - Olin Parrott/Short Blade/Level", json!(4)).unwrap();
        t.set("/Traits/3 - Leon Kennedy/Speed Demon", json!(true)).unwrap();
        let out = t.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view, t.view);
        assert_eq!(back.view.pointer(who).unwrap(), 0.5);
        assert_eq!(back.view.pointer("/Characters/2 - Olin Parrott/Zombie kills").unwrap(), 999);
        assert_eq!(back.view.pointer("/Characters/2 - Olin Parrott/Dead").unwrap(), true);
        assert_eq!(back.view.pointer("/Characters/1 - Alex Thomson/Zombie kills").unwrap(), 2602);
        assert_eq!(rows(&out).unwrap().iter().map(|r| r.dead).collect::<Vec<_>>(), [false, true, false]);
    }

    #[test]
    fn rejects_other_files() {
        assert!(!looks(&[0u8; 400]));
        assert!(parse(&[]).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
