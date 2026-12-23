//! Crash Bandicoot N. Sane Trilogy saves (`ALCHEMYXSAVE_<n>.sav` on PC, `MACK_<n>.sav` on Switch).
//!
//! The file is an Alchemy object file: a header of twelve numbers, the table the save menu shows
//! (names with their values, the lives among them), the texts, the classes and then every object.
//! Each level has a session object with its gems and its relic. There is no checksum, but the
//! totals in the first table have to agree with the sessions.
//!
//! The layout and the rules for Crash 3 follow `nsane-save-editor` by blubster (MIT).

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "Crash Bandicoot N. Sane Trilogy save";
const MAGIC: u32 = 0xFADA;
const VERSION: u32 = 0xB400_000C;
const TABLE: usize = 0x30;
const MOST: usize = 100_000;
const MOST_LIVES: i64 = 255;
const NEVER: u32 = u32::MAX;
/// The boss of the last warp room, after which the progress stops counting.
const LAST_STEP: u32 = 30;

const GEM_CLEAR: u32 = 1;
const GEM_SECOND: u32 = 8;
const GEM_BITS: u32 = 0x17E;
const BOSS: u32 = 0x800;
const CRYSTAL: u32 = 0x200;
/// The bits for a sapphire, a gold and a platinum relic.
const RELICS: [u32; 3] = [0x2000, 0x4000, 0x1000];
const TIERS: [&str; 3] = ["Sapphire", "Gold", "Platinum"];

struct Level {
    name: &'static str,
    zone: &'static str,
    /// Its place in the story, 0 in the secret warp room.
    step: u32,
    second: bool,
    /// The bit of its coloured gem and the variable that opens the path.
    colour: Option<(u32, &'static str)>,
}

const fn level(name: &'static str, zone: &'static str, step: u32, second: bool, colour: Option<(u32, &'static str)>) -> Level {
    Level { name, zone, step, second, colour }
}

const LEVELS: [Level; 31] = [
    level("Toad Village", "l301_toadvillage", 1, false, None),
    level("Under Pressure", "l302_underpressure", 2, false, None),
    level("Orient Express", "l303_orientexpress", 3, false, None),
    level("Bone Yard", "l304_boneyard", 4, true, None),
    level("Makin' Waves", "l305_makinwaves", 5, false, None),
    level("Gee Wiz", "l306_geewiz", 7, false, None),
    level("Hang'em High", "l307_hangemhigh", 8, false, Some((6, "Gem_Yellow"))),
    level("Hog Ride", "l308_hogride", 9, false, None),
    level("Tomb Time", "l309_tombtime", 10, true, None),
    level("Midnight Run", "l310_midnightrun", 11, false, None),
    level("Dino Might!", "l311_dinomight", 13, true, None),
    level("Deep Trouble", "l312_deeptrouble", 14, false, Some((5, "Gem_Red"))),
    level("High Time", "l313_hightime", 15, false, Some((4, "Gem_Purple"))),
    level("Road Crash", "l314_roadcrash", 16, false, None),
    level("Double Header", "l315_doubleheader", 17, false, None),
    level("Sphynxinator", "l316_sphynxinator", 19, true, None),
    level("Bye Bye Blimps", "l317_byebyeblimps", 20, false, None),
    level("Tell No Tales", "l318_tellnotales", 21, false, None),
    level("Future Frenzy", "l319_futurefrenzy", 22, true, None),
    level("Tomb Wader", "l320_tombwader", 23, false, Some((2, "Gem_Blue"))),
    level("Gone Tomorrow", "l321_gonetomorrow", 25, true, None),
    level("Orange Asphalt", "l322_orangeasphalt", 26, false, None),
    level("Flaming Passion", "l323_flamingpassion", 27, false, Some((3, "Gem_Green"))),
    level("Mad Bombers", "l324_madbombers", 28, false, None),
    level("Bug Lite", "l325_buglite", 29, true, None),
    level("Ski Crazed", "l326_skicrazed", 0, false, None),
    level("Area 51?", "l328_area51", 0, true, None),
    level("Rings of Power", "l330_ringsofpower", 0, true, None),
    level("Hot Coco", "l331_hotcoco", 0, false, None),
    level("Eggipus Rex", "l332_eggipusrex", 0, false, None),
    level("Future Tense", "l333_futuretense", 0, true, None),
];

const POWERS: [(&str, &str); 5] = [
    (tx("Super Charged Body Slam"), "Upgrade_SuperChargedBodySlam"),
    (tx("Double Jump"), "Upgrade_DoubleJump"),
    (tx("Death Tornado Spin"), "Upgrade_DeathTornadoSpin"),
    (tx("Fruit Bazooka"), "Upgrade_FruitBazooka"),
    (tx("Speed Shoes"), "Upgrade_SpeedShoes"),
];

/// Where the fields of a level's session are.
#[derive(Clone, Copy)]
struct Session {
    state: usize,
    visits: usize,
    relic: usize,
    crystal: usize,
    found: usize,
}

struct Save {
    /// The numbers of the save menu.
    menu: HashMap<String, usize>,
    /// Crash 3 sessions, by the last part of the level's path.
    sessions: HashMap<String, Session>,
    /// The game's variables that are on or off.
    switches: HashMap<String, usize>,
    /// The gem for finishing everything else has been picked up.
    bonus: bool,
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn u32(&mut self) -> Option<u32> {
        let v = u32_at(self.d, self.at)?;
        self.at += 4;
        Some(v)
    }

    fn size(&mut self) -> Option<usize> {
        Some(self.u32()? as usize)
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let part = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(part)
    }

    /// A part of the file that has to end where its size says.
    fn ends(&self, start: usize, size: u32) -> Option<()> {
        (self.at - start == size as usize).then_some(())
    }
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn word(d: &[u8], at: usize) -> u32 {
    u32_at(d, at).unwrap_or(0)
}

fn put(d: &mut [u8], at: usize, v: u32) {
    if let Some(slot) = d.get_mut(at..at + 4) {
        slot.copy_from_slice(&v.to_le_bytes());
    }
}

/// The text up to its closing zero.
fn text(d: &[u8]) -> String {
    d.iter().take_while(|&&b| b != 0).map(|&b| b as char).collect()
}

fn walk(d: &[u8]) -> Option<Save> {
    if u32_at(d, 40)? != MAGIC || u32_at(d, 44)? != VERSION || u32_at(d, TABLE)? != 3 {
        return None;
    }
    let head: Vec<u32> = (0..12).map(|i| word(d, i * 4)).collect();
    let counts = [1, 3, 5, 9].map(|i| head[i] as usize);
    if counts.iter().any(|&n| n > MOST) {
        return None;
    }
    let [entries, classes, objects, types] = counts;
    let mut r = Reader { d, at: TABLE + 4 };

    let size = r.size()?;
    let table = r.take(size)?;
    let size = r.size()?;
    let names = r.take(size)?;
    let size = r.size()?;
    let values = r.at;
    r.take(size)?;
    let mut menu = HashMap::new();
    for row in table.chunks_exact(12) {
        let (kind, name, value) = (word(row, 0), word(row, 4) as usize, word(row, 8) as usize);
        if kind < 2 {
            if value.checked_add(4)? > size {
                return None;
            }
            // The names are short; a cut keeps a damaged table from taking minutes.
            let name = names.get(name..)?;
            menu.insert(text(&name[..name.len().min(64)]), values + value);
        }
    }

    let start = r.at;
    let (size, count) = (r.u32()?, r.size()?);
    let mut texts = Vec::new();
    for _ in 0..count {
        let n = r.size()?;
        texts.push(r.take(n)?);
    }
    r.ends(start, size)?;

    let start = r.at;
    let lengths: Vec<usize> = r.take(types * 12)?.chunks_exact(12).map(|row| word(row, 0) as usize).collect();
    let mut wide = Vec::new();
    for n in lengths {
        let name = text(r.take(n)?);
        wide.push(matches!(name.as_str(), "igHandleMetaField" | "igVectorMetaField"));
    }
    r.ends(start, head[8])?;

    let start = r.at;
    let rows: Vec<(usize, usize)> = r.take(classes * 24)?.chunks_exact(24).map(|row| (word(row, 0) as usize, word(row, 12) as usize)).collect();
    // Of every class: its name, where each field starts after the object's head, and the length.
    let mut shapes: Vec<(String, Vec<usize>, usize)> = Vec::new();
    for (name, fields) in rows {
        let name = text(r.take(name)?);
        let (mut starts, mut length) = (Vec::new(), 8);
        for field in r.take(fields.checked_mul(6)?)?.chunks_exact(6) {
            starts.push(length);
            let kind = usize::from(u16::from_le_bytes([field[0], field[1]]));
            length += if *wide.get(kind)? { 8 } else { 4 };
        }
        shapes.push((name, starts, length));
    }
    r.ends(start, head[2])?;

    let start = r.at;
    let (size, _, count) = (r.u32()?, r.u32()?, r.size()?);
    let hashes = r.take(count.checked_mul(4)?)?;
    let mut handles = HashMap::new();
    for hash in hashes.chunks_exact(4) {
        let name = text(d.get(r.at..)?);
        r.take(name.chars().count() + 1)?;
        handles.insert(word(hash, 0), name);
    }
    r.ends(start, size)?;

    // Two lists of memory pools, which start with their own size.
    for _ in 0..2 {
        let size = u32_at(d, r.at)? as usize;
        r.take(size.max(4))?;
    }

    let start = r.at;
    let mut is_object = Vec::new();
    for _ in 0..entries {
        let (class, size) = (r.size()?, r.size()?);
        r.take(size.checked_sub(8)?)?;
        is_object.push(shapes.get(class)?.0 == "igObjectDirEntry");
    }
    r.ends(start, head[0])?;

    let (size, count) = (r.size()?, r.size()?);
    let order = r.take(size.checked_sub(8)?)?.get(..count.checked_mul(2)?)?;
    r.u32()?;

    let start = r.at;
    let mut found: HashMap<u32, (&str, usize, &[usize])> = HashMap::new();
    for (id, entry) in order.chunks_exact(2).enumerate() {
        if *is_object.get(usize::from(u16::from_le_bytes([entry[0], entry[1]])))? {
            let at = r.at;
            let (class, size) = (r.size()?, r.size()?);
            let (name, starts, length) = shapes.get(class)?;
            if size != *length {
                return None;
            }
            r.take(size - 8)?;
            found.insert(id as u32, (name, at, starts));
        }
    }
    r.ends(start, head[4])?;
    if found.len() != objects {
        return None;
    }

    let mut save = Save { menu, sessions: HashMap::new(), switches: HashMap::new(), bonus: texts.contains(&&b"LastGemRewarded\0"[..]) };
    for &(class, at, starts) in found.values() {
        match (class, starts) {
            ("CZoneInfoSave", &[name, session]) => {
                let path = text(texts.get(word(d, at + name) as usize)?);
                let Some(path) = path.strip_prefix("crash3/") else { continue };
                let &(class, at, starts) = found.get(&word(d, at + session))?;
                if class != "CZoneInfoUserSession" || starts.len() != 15 {
                    return None;
                }
                let field = |i: usize| at + starts[i];
                let session = Session { state: field(2), visits: field(3), relic: field(11), crystal: field(12), found: field(13) };
                save.sessions.insert(path.rsplit('/').next().unwrap_or(path).to_string(), session);
            }
            ("CGameVariableValueSavedBool", &[value, name]) => {
                if let Some(name) = handles.get(&word(d, at + name)) {
                    save.switches.insert(name.clone(), at + value);
                }
            }
            _ => {}
        }
    }
    Some(save)
}

/// The totals of Crash 3 as the levels have them: gems, and relics from sapphire to platinum.
fn totals(d: &[u8], save: &Save) -> (u32, [u32; 3]) {
    let mut gems = u32::from(save.bonus);
    let mut relics = [0; 3];
    for level in &LEVELS {
        if let Some(s) = save.sessions.get(level.zone) {
            gems += (word(d, s.found) & GEM_BITS).count_ones();
            if let Some(n) = (word(d, s.relic) as usize).checked_sub(1).and_then(|i| relics.get_mut(i)) {
                *n += 1;
            }
        }
    }
    (gems, relics)
}

const RELIC_TOTALS: [&str; 3] = ["sapphire_count", "gold_count", "platinum_count"];

/// The save belongs to Crash 3, and everything stored twice in it agrees.
fn warped(d: &[u8], save: &Save) -> bool {
    let menu = |name: &str| save.menu.get(name).map(|&at| word(d, at));
    let (gems, relics) = totals(d, save);
    let sessions = || save.sessions.values();
    let count = |bit: u32| sessions().filter(|s| word(d, s.found) & bit != 0).count() as u32;
    let percent = gems + relics.iter().sum::<u32>() + count(CRYSTAL) + count(BOSS);
    LEVELS.iter().all(|level| {
        save.sessions.get(level.zone).is_some_and(|s| {
            let (found, relic) = (word(d, s.found), word(d, s.relic));
            let bits: Vec<usize> = (0..3).filter(|&i| found & RELICS[i] != 0).collect();
            let entered = word(d, s.state) != NEVER || found == 0;
            let gem = level.colour.is_none_or(|(bit, name)| save.switches.get(name).is_some_and(|&at| u32::from(d[at]) == found >> bit & 1));
            let relic = if relic == 0 { bits.is_empty() } else { bits == [relic as usize - 1] };
            entered && gem && relic && (found & CRYSTAL != 0) == (d[s.crystal] != 0)
        })
    }) && sessions().any(|s| word(d, s.state) != NEVER)
        && menu("gem_count") == Some(gems)
        && menu("crystal_count") == Some(count(CRYSTAL))
        && (0..3).all(|i| menu(RELIC_TOTALS[i]) == Some(relics[i]))
        && menu("percent_complete") == Some((percent as f32).to_bits())
        && menu("farthest_progression_index").is_some()
}

/// Puts everything that follows from the gems and relics of the levels in line with them.
fn agree(d: &mut Vec<u8>) {
    let Some(save) = walk(d) else { return };
    let menu = |name: &str| save.menu.get(name).copied().unwrap_or(usize::MAX - 4);
    let farthest = menu("farthest_progression_index");
    for level in &LEVELS {
        let Some(s) = save.sessions.get(level.zone) else { continue };
        let relic = word(d, s.relic) as usize;
        if (1..=3).contains(&relic) {
            let others = word(d, s.found) & !RELICS.iter().sum::<u32>();
            put(d, s.found, others | RELICS[relic - 1]);
        }
        let found = word(d, s.found);
        if let Some(&at) = level.colour.and_then(|(_, name)| save.switches.get(name)) {
            d[at] = level.colour.map_or(0, |(bit, _)| (found >> bit & 1) as u8);
        }
        // A gem from a level nobody has been to: the game marks the first visit like this.
        if found & GEM_BITS != 0 && word(d, s.state) == NEVER {
            put(d, s.state, 1);
            put(d, s.visits, 1);
            if level.step > 0 {
                let step = (level.step + 1).min(LAST_STEP);
                let now = word(d, farthest);
                put(d, farthest, now.max(step));
            }
        }
    }
    let (gems, relics) = totals(d, &save);
    let before = word(d, menu("gem_count"));
    let percent = f32::from_bits(word(d, menu("percent_complete")));
    put(d, menu("gem_count"), gems);
    put(d, menu("percent_complete"), (percent + gems as f32 - before as f32).to_bits());
    for (name, n) in RELIC_TOTALS.iter().zip(relics) {
        put(d, menu(name), n);
    }
}

pub fn looks(d: &[u8]) -> bool {
    walk(d).is_some_and(|save| save.menu.contains_key("life_count"))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let save = walk(d).ok_or("Not a complete Crash Bandicoot N. Sane Trilogy save.")?;
    let mut b = Builder::new(d);
    let lives = *save.menu.get("life_count").ok_or("This save has no lives in it.")?;
    b.ranged(&["Player", "Lives"], lives, Kind::I32, 0, MOST_LIVES);
    for (name, key) in [(tx("Gems"), "gem_count"), (tx("Crystals"), "crystal_count"), (tx("Sapphire relics"), "sapphire_count"), (tx("Gold relics"), "gold_count"), (tx("Platinum relics"), "platinum_count")] {
        if let Some(&at) = save.menu.get(key) {
            b.info(&["Player", name], word(d, at));
        }
    }
    if let Some(&at) = save.menu.get("percent_complete") {
        b.info(&["Player", "Completion"], format!("{:.0}%", f32::from_bits(word(d, at))));
    }
    if !warped(d, &save) {
        return Ok(b.finish(KIND, Checksum::None));
    }
    for (name, key) in POWERS {
        if let Some(&at) = save.switches.get(key).filter(|&&at| d[at] < 2) {
            b.tick(&["Super powers", name], at, Kind::U8, 0);
        }
    }
    let tiers: Vec<(String, u64)> = (1..).zip(TIERS).map(|(i, name)| (tx(name).to_string(), i)).collect();
    for (i, level) in LEVELS.iter().enumerate() {
        let s = save.sessions[level.zone];
        let row = (i + 1).to_string();
        b.info(&["Levels", &row, "Name"], level.name);
        b.tick(&["Levels", &row, "Clear gem"], s.found, Kind::U32, GEM_CLEAR);
        if level.second {
            b.tick(&["Levels", &row, "Second gem"], s.found, Kind::U32, GEM_SECOND);
        }
        if let Some((bit, _)) = level.colour {
            b.tick(&["Levels", &row, "Colored gem"], s.found, Kind::U32, bit);
        }
        // A first relic also needs a new entry in the game's list of flags, so only better ones.
        if word(d, s.relic) > 0 {
            b.pick(&["Levels", &row, "Relic"], s.relic, Kind::U32, &tiers);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(agree)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn numbers(values: &[u32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    /// Joins `part` after its size, which counts itself.
    fn sized(part: &[u8]) -> Vec<u8> {
        [&(part.len() as u32 + 4).to_le_bytes(), part].concat()
    }

    /// A save with every Crash 3 level, of which the first has a clear gem and a sapphire relic.
    fn sample(entered: bool) -> Vec<u8> {
        let int = |v: i32| v as u32;
        let menu = [
            ("life_count", 0, 17),
            ("gem_count", 0, u32::from(entered)),
            ("crystal_count", 0, 0),
            ("sapphire_count", 0, u32::from(entered)),
            ("gold_count", 0, 0),
            ("platinum_count", 0, 0),
            ("percent_complete", 1, if entered { 2f32.to_bits() } else { 0 }),
            ("farthest_progression_index", 0, 2),
        ];
        let (mut table, mut names, mut values) = (vec![], vec![], vec![]);
        for (name, kind, value) in menu {
            table.extend(numbers(&[kind, names.len() as u32, values.len() as u32]));
            names.extend(name.bytes().chain([0]));
            values.extend(numbers(&[value]));
        }
        let mut summary = numbers(&[3]);
        for part in [table, names, values] {
            summary.extend(numbers(&[part.len() as u32]));
            summary.extend(part);
        }

        let mut texts = numbers(&[LEVELS.len() as u32 + 1, 0]);
        for level in &LEVELS {
            let path = format!("crash3/{0}/{0}\0", level.zone);
            texts.extend(numbers(&[path.len() as u32]));
            texts.extend(path.bytes());
        }

        let kinds = ["igIntMetaField\0", "igHandleMetaField\0"];
        let mut types: Vec<u8> = kinds.iter().flat_map(|k| numbers(&[k.len() as u32, 0, 0])).collect();
        types.extend(kinds.concat().bytes());

        let shapes: [(&str, &[u16]); 5] = [
            ("igObjectDirEntry\0", &[]),
            ("igMemoryDirEntry\0", &[]),
            ("CZoneInfoSave\0", &[0, 0]),
            ("CZoneInfoUserSession\0", &[0; 15]),
            ("CGameVariableValueSavedBool\0", &[0, 1]),
        ];
        let mut classes: Vec<u8> = shapes.iter().flat_map(|(n, f)| numbers(&[n.len() as u32, 0, 0, f.len() as u32, 0, 0])).collect();
        for (name, fields) in shapes {
            classes.extend(name.bytes());
            fields.iter().for_each(|f| classes.extend([*f as u8, 0, 0, 0, 4, 0]));
        }

        let switches: Vec<&str> = POWERS.iter().map(|p| p.1).chain(LEVELS.iter().filter_map(|l| l.colour.map(|c| c.1))).collect();
        let mut handles = numbers(&[1, switches.len() as u32]);
        handles.extend(numbers(&(1..=switches.len() as u32).collect::<Vec<_>>()));
        switches.iter().for_each(|s| handles.extend(s.bytes().chain([0])));

        let directory = numbers(&[0, 20, 0, 0, 0]);
        let mut objects = vec![];
        for (i, _) in LEVELS.iter().enumerate() {
            let on = entered && i == 0;
            let state = if on { 1 } else { int(-1) };
            let found = if on { 0x2002 } else { 0 };
            objects.extend(numbers(&[2, 16, i as u32 + 1, i as u32 * 2 + 1]));
            objects.extend(numbers(&[3, 68, 0, 0, state, u32::from(on), 0, 0, 0, 0, 0, 0, 0, u32::from(on), 0xAB00, found, 0]));
        }
        for i in 0..switches.len() {
            objects.extend(numbers(&[4, 20, 0xCD00, i as u32 + 1, 0]));
        }
        let count = LEVELS.len() * 2 + switches.len();
        let mut order = numbers(&[count as u32]);
        order.extend(vec![0; count * 2]);

        let head = [directory.len(), 1, classes.len(), shapes.len(), objects.len(), count, 0, 0, types.len(), kinds.len()].map(|n| n as u32);
        let mut d = numbers(&head);
        d.extend(numbers(&[MAGIC, VERSION]));
        d.extend(summary);
        for part in [sized(&texts), types, classes, sized(&handles), sized(&[]), sized(&[]), directory, sized(&order), vec![0; 4], objects] {
            d.extend(part);
        }
        d
    }

    #[test]
    fn a_gem_brings_the_totals_and_its_path_along() {
        let d = sample(true);
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Player"]["Lives"], 17);
        assert_eq!(doc.view["Levels"]["1"]["Relic"], "Sapphire");
        assert!(!doc.editable.contains_key("/Levels/2/Relic"));
        doc.set("/Levels/7/Colored gem", json!(true)).unwrap();
        doc.set("/Levels/1/Relic", json!("Platinum")).unwrap();
        doc.set("/Super powers/Double Jump", json!(true)).unwrap();
        doc.set("/Player/Lives", json!(99)).unwrap();
        assert!(doc.set("/Player/Lives", json!(256)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let save = walk(&out).unwrap();
        assert!(warped(&out, &save));
        let menu = |name: &str| word(&out, save.menu[name]);
        assert_eq!((menu("gem_count"), menu("sapphire_count"), menu("platinum_count")), (2, 0, 1));
        assert_eq!(f32::from_bits(menu("percent_complete")), 3.0);
        assert_eq!(menu("farthest_progression_index"), 9);
        assert_eq!(word(&out, save.switches["Gem_Yellow"]), 0xCD01);
        assert_eq!(word(&out, save.sessions["l307_hangemhigh"].state), 1);
        assert_eq!(word(&out, save.sessions["l301_toadvillage"].found), 0x1002);
    }

    #[test]
    fn a_save_of_another_crash_game_only_has_lives() {
        let doc = crate::fmt::parse_binary(&sample(false)).unwrap();
        assert!(doc.view.get("Levels").is_none());
        assert_eq!(doc.editable.len(), 1);
    }

    #[test]
    fn a_save_cut_short_is_refused() {
        let d = sample(true);
        for n in (0..d.len()).step_by(37) {
            assert!(!looks(&d[..n]));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("ALCHEMYXSAVE_8.sav", &sample(true), 20);
        crate::edit_fuzz::edits_hold("ALCHEMYXSAVE_0.sav", &sample(false), 20);
    }
}
