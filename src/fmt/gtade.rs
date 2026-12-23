//! Grand Theft Auto: The Trilogy – The Definitive Edition saves (PC): `GTA3sfN.sav`,
//! `GTAVCsfN.sav` and `GTASAsfN.sav`.
//!
//! A 0x28-byte header (mark, version, 16-byte seal, version again, time, last mission key) is
//! followed by the classic games' save blocks and, new here, the mission script's variable names
//! in Unreal's zlib container. Script variables are looked up by those names, so a game patch
//! that moves them does no harm. The seal is the MD5 of the file with its first 24 bytes zero;
//! GTA III keeps it with every bit turned over.
//!
//! Layout, offsets and mission counters from the GTA DE Save Editor (MIT, GTA DE Save Editor
//! contributors).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::{Rules, TreeDoc};
use serde_json::Value;
use md5::Digest;
use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;

pub const KIND_III: &str = "GTA III - The Definitive Edition save";
pub const KIND_VC: &str = "GTA: Vice City - The Definitive Edition save";
pub const KIND_SA: &str = "GTA: San Andreas - The Definitive Edition save";

const MARK: [u8; 4] = [0, 0xFF, 0, 0xFF];
const RECORD: [u8; 4] = [0xC1, 0x83, 0x2A, 0x9E];
/// More than any save's list of names takes up.
const MOST_TEXT: usize = 32 << 20;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Game {
    Three,
    Vice,
    Andreas,
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn size_at(d: &[u8], at: usize) -> Option<usize> {
    u32_at(d, at).map(|n| n as usize)
}

fn long_at(d: &[u8], at: usize) -> Option<usize> {
    let n = u64::from_le_bytes(d.get(at..at.checked_add(8)?)?.try_into().ok()?);
    usize::try_from(n).ok().filter(|n| *n <= MOST_TEXT)
}

fn put(d: &mut [u8], at: usize, v: u32) {
    if let Some(b) = d.get_mut(at..at + 4) {
        b.copy_from_slice(&v.to_le_bytes());
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&MARK) && u32_at(d, 4) == u32_at(d, 0x18) && size_at(d, 0x24).is_some_and(|n| (1..=64).contains(&n))
}

/// The text in the container at `at`, and where the container ends.
fn unpack(d: &[u8], mut at: usize) -> Option<(Vec<u8>, usize)> {
    let mut text = vec![];
    while d.get(at..at + 4) == Some(&RECORD) {
        let (block, whole) = (long_at(d, at + 8)?, long_at(d, at + 24)?);
        if block == 0 {
            return None;
        }
        let sizes = at + 32;
        let blocks = whole.div_ceil(block);
        let mut from = sizes.checked_add(blocks.checked_mul(16)?).filter(|n| *n <= d.len())?;
        for i in 0..blocks {
            let (packed, open) = (long_at(d, sizes + 16 * i)?, long_at(d, sizes + 16 * i + 8)?);
            let to = from.checked_add(packed)?;
            let before = text.len();
            if before + open > MOST_TEXT {
                return None;
            }
            flate2::read::ZlibDecoder::new(d.get(from..to)?).take(open as u64 + 1).read_to_end(&mut text).ok()?;
            if text.len() - before != open {
                return None;
            }
            from = to;
        }
        at = from;
    }
    Some((text, at))
}

/// A block's place and length.
type Block = (usize, usize);

/// The blocks `u32 size, data` from `at` on. Those in `tags` start with their tag and size again.
fn chain(d: &[u8], mut at: usize, count: usize, tags: &[(usize, &[u8; 4])]) -> Option<Vec<Block>> {
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let size = size_at(d, at)?;
        let data = d.get(at + 4..(at + 4).checked_add(size)?)?;
        out.push(match tags.iter().find(|t| t.0 == i) {
            Some((_, tag)) if data.starts_with(*tag) && size >= 8 => (at + 12, size - 8),
            Some(_) => return None,
            None => (at + 4, size),
        });
        at += 4 + size;
    }
    Some(out)
}

/// Where everything the screen edits is.
struct Save {
    game: Game,
    simple: usize,
    people: Block,
    player: Block,
    stats: Block,
    tags: Option<Block>,
    /// Script variables: place and number of elements.
    vars: HashMap<String, (usize, usize)>,
}

impl Save {
    fn read(d: &[u8]) -> Option<Self> {
        if !looks(d) {
            return None;
        }
        let start = 0x28 + size_at(d, 0x24)?;
        [(Game::Three, 118), (Game::Vice, 156)].into_iter().find_map(|(g, simple)| Self::chained(d, g, start, simple)).or_else(|| Self::named(d, start))
    }

    fn chained(d: &[u8], game: Game, simple: usize, simple_len: usize) -> Option<Self> {
        if u32_at(d, simple)? != 0x0003_1401 {
            return None;
        }
        let at = simple + simple_len;
        let size = size_at(d, at)?;
        if d.get(at + 4..at + 8)? != RECORD {
            return None;
        }
        let (text, end) = unpack(d, at + 4)?;
        if end != (at + 4).checked_add(size)? || d.get(end..end + 4)? != b"SCR\0" {
            return None;
        }
        let script = (end + 8, size_at(d, end + 4)?);
        let next = script.0.checked_add(script.1)?;
        let (count, tags, gap, player): (_, &[(usize, &[u8; 4])], _, _) = if game == Game::Three {
            (19, &[(8, b"RST\0"), (9, b"RDR\0"), (10, b"ZNS\0"), (11, b"GNG\0"), (12, b"CGN\0"), (14, b"AUD\0"), (18, b"PTP\0")], 0, 15)
        } else {
            (22, &[(9, b"RST\0"), (10, b"RDR\0"), (11, b"ZNS\0"), (12, b"GNG\0"), (13, b"CGN\0"), (15, b"AUD\0"), (21, b"PTP\0")], 8192, 17)
        };
        // Vice City puts a short stretch without a size before its blocks.
        let blocks = (0..=gap).find_map(|skip| chain(d, next + skip, count, tags))?;
        let (player, stats) = (blocks[player], blocks[player + 1]);
        let (least_player, least_stats) = if game == Game::Three { (0x1F, 0x114) } else { (0x23, 595) };
        if player.1 < least_player || stats.1 < least_stats {
            return None;
        }
        Some(Self { game, simple, people: blocks[0], player, stats, tags: None, vars: variables(d, &text, script)? })
    }

    /// San Andreas gives each block a name (`u32 length, name`) and no size.
    fn named(d: &[u8], start: usize) -> Option<Self> {
        let mut at = start;
        let mut found: Vec<Block> = vec![];
        for name in [
            "SIMPLE_VARIABLES", "METADATA", "SCRIPTS", "POOLS", "GARAGES", "GAMELOGIC", "PATHS", "PICKUPS", "RESTART", "RADAR", "ZONES", "GANGS", "CARGENERATORS", "PLAYERINFO", "STATS",
            "SETPIECES", "STREAMING", "PEDTYPE", "TAGS", "IPLS",
        ] {
            let mut mark = (name.len() as u32 + 1).to_le_bytes().to_vec();
            mark.extend(name.as_bytes());
            mark.push(0);
            let here = at + d.get(at..)?.windows(mark.len()).position(|w| w == mark)?;
            if found.is_empty() && here > start + 16 {
                return None;
            }
            if let Some(last) = found.last_mut() {
                last.1 = here - last.0;
            }
            at = here + mark.len();
            found.push((at, 0));
        }
        let [simple, names, script, people] = [found[0], found[1], found[2], found[3]];
        let key = size_at(d, simple.0).filter(|n| *n <= 64)?;
        let (text, end) = unpack(d, names.0 + 4)?;
        if simple.1 < 4 + key + 0x49 || end != (names.0 + 4).checked_add(size_at(d, names.0)?)? || end > names.0 + names.1 {
            return None;
        }
        let (player, stats, tags) = (found[13], found[14], found[18]);
        if player.1 < 40 || size_at(d, player.0)? < 36 || stats.1 < 328 + 223 * 4 {
            return None;
        }
        let tags = (size_at(d, tags.0)? == TAGS && tags.1 >= 4 + TAGS).then_some((tags.0 + 4, TAGS));
        Some(Self { game: Game::Andreas, simple: simple.0 + 4 + key, people, player: (player.0 + 4, player.1 - 4), stats, tags, vars: variables(d, &text, script)? })
    }

    fn var(&self, name: &str) -> Option<usize> {
        self.vars.get(name).map(|v| v.0)
    }

    /// Where a San Andreas statistic is, by its number.
    fn stat(&self, id: usize) -> usize {
        self.stats.0 + if id < 120 { id * 4 } else { 328 + (id - 120) * 4 }
    }

    /// The first weapon slot, and the length of one.
    fn weapons(&self, d: &[u8]) -> Option<(usize, usize)> {
        let (at, each) = match self.game {
            Game::Three => return None,
            Game::Vice if self.people.1 == 1890 => (1038, 24),
            Game::Vice => return None,
            Game::Andreas => (0x2C, 28),
        };
        let slots = slots(self.game);
        let first = self.people.0 + at;
        let known = |i: usize| {
            let id = u32_at(d, first + i * each)?;
            (id == 0 || weapons(self.game).iter().any(|w| w.0 == id && w.2 == i)).then_some(())
        };
        (u32_at(d, self.people.0)? == 1 && self.people.1 >= at + slots.len() * each && (0..slots.len()).all(|i| known(i).is_some())).then_some((first, each))
    }
}

/// The places of the script's variables. A name used by one script only is known by it alone.
fn variables(d: &[u8], text: &[u8], script: Block) -> Option<HashMap<String, (usize, usize)>> {
    let (size, base) = (size_at(d, script.0)?, script.0 + 12);
    if script.1 < 12 || size > script.1 - 12 || size_at(text, 0)? != text.len() - 4 {
        return None;
    }
    let mut vars = HashMap::new();
    let mut twice = vec![];
    let mut inside = false;
    for line in text[4..].split(|c| *c == b'\n') {
        let line = String::from_utf8_lossy(line);
        let line = line.trim_end();
        if line.starts_with("//") {
            inside = line.starts_with("//Globalvariables") || inside && !line.starts_with("//End");
            continue;
        }
        let mut parts = line.split(',').map(str::trim);
        let (true, Some(_), Some(name), Some(count), Some(at)) = (inside, parts.next(), parts.next(), parts.next(), parts.next()) else { continue };
        let (Ok(count), Ok(at)) = (count.parse::<usize>(), at.parse::<usize>()) else { continue };
        if count == 0 || count.checked_mul(4).and_then(|n| n.checked_add(at)).is_none_or(|end| end > size) {
            continue;
        }
        if vars.insert(name.to_string(), (base + at, count)).is_some() {
            twice.push(name.to_string());
        }
    }
    // Three constants every script starts with show the places are right.
    for (name, v) in [("ONE_SIXTEENTH", 0.0625f32), ("ONE_THIRTYSECOND", 0.03125), ("ONE_SIXTYFOURTH", 0.015_625)] {
        if u32_at(d, vars.get(name)?.0)? != v.to_bits() {
            return None;
        }
    }
    for name in twice {
        vars.remove(&name);
    }
    Some(vars)
}

const TAGS: usize = 100;
const JUMPS: usize = 20;

/// Weapon: number, name, slot, rounds in a clip, rounds given with it (melee weapons: none).
type Weapon = (u32, &'static str, usize, u32, u32);

const VICE_SLOTS: [&str; 10] = ["Fists", "Melee", "Thrown", "Handgun", "Shotgun", "Submachine gun", "Assault rifle", "Heavy weapon", "Sniper rifle", "Camera"];
const VICE_WEAPONS: [Weapon; 33] = [
    (1, "Brass knuckles", 0, 0, 0),
    (2, "Screwdriver", 1, 0, 0),
    (3, "Golf club", 1, 0, 0),
    (4, "Nightstick", 1, 0, 0),
    (5, "Knife", 1, 0, 0),
    (6, "Baseball bat", 1, 0, 0),
    (7, "Hammer", 1, 0, 0),
    (8, "Meat cleaver", 1, 0, 0),
    (9, "Machete", 1, 0, 0),
    (10, "Katana", 1, 0, 0),
    (11, "Chainsaw", 1, 0, 0),
    (12, "Grenades", 2, 1, 30),
    (13, "Remote grenades", 2, 1, 30),
    (14, "Tear gas", 2, 1, 30),
    (15, "Molotov cocktails", 2, 1, 30),
    (17, "Pistol", 3, 17, 340),
    (18, "Colt Python", 3, 6, 240),
    (19, "Shotgun", 4, 1, 150),
    (20, "S.P.A.S. 12", 4, 7, 150),
    (21, "Stubby shotgun", 4, 1, 150),
    (22, "Tec-9", 5, 50, 500),
    (23, "Uzi", 5, 30, 500),
    (24, "Ingram Mac 10", 5, 30, 500),
    (25, "MP5", 5, 30, 500),
    (26, "M4", 6, 30, 500),
    (27, "Ruger", 6, 30, 500),
    (28, "Sniper rifle", 8, 1, 100),
    (29, ".308 sniper", 8, 7, 100),
    (30, "Rocket launcher", 7, 1, 50),
    (31, "Flamethrower", 7, 500, 1000),
    (32, "M60", 7, 100, 1000),
    (33, "Minigun", 7, 500, 1000),
    (36, "Camera", 9, 36, 36),
];

const ANDREAS_SLOTS: [&str; 13] =
    ["Fists", "Melee", "Handgun", "Shotgun", "Submachine gun", "Assault rifle", "Rifle", "Heavy weapon", "Thrown", "Special", "Gift", "Equipment", "Detonator"];
const ANDREAS_WEAPONS: [Weapon; 43] = [
    (1, "Brass knuckles", 0, 0, 0),
    (2, "Golf club", 1, 0, 0),
    (3, "Nightstick", 1, 0, 0),
    (4, "Knife", 1, 0, 0),
    (5, "Baseball bat", 1, 0, 0),
    (6, "Shovel", 1, 0, 0),
    (7, "Pool cue", 1, 0, 0),
    (8, "Katana", 1, 0, 0),
    (9, "Chainsaw", 1, 0, 0),
    (22, "9mm pistol", 2, 17, 340),
    (23, "Silenced 9mm", 2, 17, 340),
    (24, "Desert Eagle", 2, 7, 140),
    (25, "Shotgun", 3, 1, 100),
    (26, "Sawn-off shotgun", 3, 2, 100),
    (27, "Combat shotgun", 3, 7, 140),
    (28, "Micro SMG", 4, 50, 500),
    (29, "SMG", 4, 30, 500),
    (32, "Tec-9", 4, 50, 500),
    (30, "AK-47", 5, 30, 500),
    (31, "M4", 5, 50, 500),
    (33, "Rifle", 6, 1, 100),
    (34, "Sniper rifle", 6, 1, 100),
    (35, "Rocket launcher", 7, 1, 50),
    (36, "Heat-seeking RPG", 7, 1, 50),
    (37, "Flamethrower", 7, 500, 1000),
    (38, "Minigun", 7, 500, 1000),
    (16, "Grenades", 8, 1, 30),
    (17, "Tear gas", 8, 1, 30),
    (18, "Molotov cocktails", 8, 1, 30),
    (39, "Satchel charges", 8, 1, 30),
    (41, "Spray can", 9, 500, 1500),
    (42, "Fire extinguisher", 9, 500, 1500),
    (43, "Camera", 9, 36, 72),
    (10, "Purple dildo", 10, 0, 0),
    (11, "Dildo", 10, 0, 0),
    (12, "Vibrator", 10, 0, 0),
    (13, "Silver vibrator", 10, 0, 0),
    (14, "Flowers", 10, 0, 0),
    (15, "Cane", 10, 0, 0),
    (44, "Night-vision goggles", 11, 0, 0),
    (45, "Thermal goggles", 11, 0, 0),
    (46, "Parachute", 11, 0, 0),
    (40, "Detonator", 12, 0, 0),
];

fn weapons(game: Game) -> &'static [Weapon] {
    match game {
        Game::Three => &[],
        Game::Vice => &VICE_WEAPONS,
        Game::Andreas => &ANDREAS_WEAPONS,
    }
}

fn slots(game: Game) -> &'static [&'static str] {
    match game {
        Game::Three => &[],
        Game::Vice => &VICE_SLOTS,
        Game::Andreas => &ANDREAS_SLOTS,
    }
}

const WEATHER: [&str; 6] = ["Sunny", "Cloudy", "Rainy", "Foggy", "Extra sunny", "Hurricane"];
const ANDREAS_WEATHER: [&str; 20] = [
    "Extra sunny (Los Santos)",
    "Sunny (Los Santos)",
    "Extra sunny with smog (Los Santos)",
    "Sunny with smog (Los Santos)",
    "Cloudy (Los Santos)",
    "Sunny (San Fierro)",
    "Extra sunny (San Fierro)",
    "Cloudy (San Fierro)",
    "Rainy (San Fierro)",
    "Foggy (San Fierro)",
    "Sunny (Las Venturas)",
    "Extra sunny (Las Venturas)",
    "Cloudy (Las Venturas)",
    "Extra sunny (countryside)",
    "Sunny (countryside)",
    "Cloudy (countryside)",
    "Rainy (countryside)",
    "Extra sunny (desert)",
    "Sunny (desert)",
    "Sandstorm (desert)",
];

/// San Andreas' story, contact by contact: the counter that says how far it is, and each
/// mission with the count that starts it.
const STORY: [(&str, &str, &[(u32, &str)]); 24] = [
    ("Introduction", "FLAG_INTRO_MISSION_COUNTER", &[(0, "Big Smoke"), (1, "Ryder")]),
    (
        "Sweet",
        "FLAG_SWEET_MISSION_COUNTER",
        &[(0, "Tagging Up Turf"), (1, "Cleaning the Hood"), (2, "Drive-Thru"), (3, "Nines and AK's"), (4, "Drive-By"), (5, "Sweet's Girl"), (6, "Cesar Vialpando"), (7, "Doberman"), (8, "Los Sepulcros")],
    ),
    ("Ryder", "FLAG_RYDER_MISSION_COUNTER", &[(0, "Home Invasion"), (1, "Catalyst"), (2, "Robbing Uncle Sam")]),
    ("Big Smoke", "FLAG_SMOKE_MISSION_COUNTER", &[(0, "OG Loc"), (1, "Running Dog"), (2, "Wrong Side of the Tracks"), (3, "Just Business")]),
    ("OG Loc", "FLAG_STRAP_MISSION_COUNTER", &[(0, "Life's a Beach"), (1, "Madd Dogg's Rhymes"), (2, "Management Issues"), (3, "House Party"), (4, "House Party (second part)")]),
    ("CRASH (Los Santos)", "FLAG_CRASH_MISSION_COUNTER", &[(0, "Burning Desire"), (1, "Gray Imports")]),
    ("Cesar Vialpando", "FLAG_CESAR_MISSION_COUNTER", &[(0, "High Stakes, Low-Rider")]),
    ("Los Santos finale", "FLAG_LA1FIN1_MISSION_COUNTER", &[(0, "Reuniting the Families"), (1, "The Green Sabre")]),
    ("CRASH (Badlands)", "FLAG_BCRASH_MISSION_COUNTER", &[(0, "Badlands")]),
    ("The Truth", "FLAG_TRUTH_MISSION_COUNTER", &[(0, "Body Harvest"), (1, "Are You Going to San Fierro?")]),
    ("San Fierro garage", "FLAG_GARAGE_MISSION_COUNTER", &[(0, "Wear Flowers in Your Hair"), (1, "Deconstruction")]),
    ("CRASH (San Fierro)", "FLAG_SCRASH_MISSION_COUNTER", &[(0, "555 We Tip"), (1, "Snail Trail")]),
    ("Woozie", "FLAG_WUZI_MISSION_COUNTER", &[(0, "Mountain Cloud Boys"), (1, "Ran Fa Li"), (2, "Lure"), (3, "Amphibious Assault"), (4, "The Da Nang Thang")]),
    ("Wang Cars", "FLAG_STEAL_MISSION_COUNTER", &[(0, "Zeroing In"), (1, "Test Drive"), (2, "Customs Fast Track"), (3, "Puncture Wounds")]),
    ("Zero", "FLAG_ZERO_MISSION_COUNTER", &[(0, "Air Raid"), (1, "Supply Lines..."), (2, "New Model Army")]),
    (
        "Loco Syndicate",
        "FLAG_SYND_MISSION_COUNTER",
        &[
            (0, "Photo Opportunity"),
            (1, "Jizzy (meeting)"),
            (2, "Jizzy"),
            (3, "T-Bone Mendez"),
            (4, "Mike Toreno"),
            (5, "Outrider"),
            (6, "Ice Cold Killa"),
            (7, "Pier 69"),
            (8, "Toreno's Last Flight"),
            (9, "Yay Ka-Boom-Boom"),
        ],
    ),
    (
        "Toreno and the airstrip",
        "FLAG_DESERT_MISSION_COUNTER",
        &[(0, "Monster"), (1, "Highjack"), (2, "Interdiction"), (3, "Verdant Meadows"), (4, "Learning to Fly"), (5, "N.O.E."), (6, "Stowaway"), (7, "Black Project"), (8, "Green Goo")],
    ),
    (
        "Four Dragons Casino",
        "FLAG_CASINO_MISSION_COUNTER",
        &[
            (0, "Fender Ketchup"),
            (1, "Explosive Situation"),
            (2, "You've Had Your Chips"),
            (3, "Don Peyote"),
            (4, "Intensive Care"),
            (5, "The Meat Business"),
            (6, "Fish in a Barrel"),
            (7, "Freefall"),
            (8, "Saint Mark's Bistro"),
        ],
    ),
    ("CRASH (Las Venturas)", "FLAG_VCRASH_MISSION_COUNTER", &[(0, "Misappropriation"), (1, "High Noon")]),
    ("Madd Dogg", "FLAG_DOC_MISSION_COUNTER", &[(0, "Madd Dogg")]),
    (
        "Caligula's heist",
        "FLAG_HEIST_MISSION_COUNTER",
        &[(0, "Architectural Espionage"), (1, "Key to Her Heart"), (2, "Dam and Blast"), (3, "Cop Wheels"), (4, "Up, Up and Away!"), (5, "Breaking the Bank at Caligula's")],
    ),
    ("Madd Dogg's mansion", "FLAG_MANSION_MISSION_COUNTER", &[(0, "A Home in the Hills"), (1, "Vertical Bird"), (2, "Home Coming"), (3, "Cut Throat Business")]),
    ("Grove Street", "FLAG_GROVE_MISSION_COUNTER", &[(0, "Beat Down on B Dup"), (1, "Grove 4 Life")]),
    ("Riots", "FLAG_RIOT_MISSION_COUNTER", &[(0, "Riot"), (1, "Los Desperados"), (2, "End of the Line"), (3, "End of the Line (second part)"), (4, "End of the Line (third part)")]),
];

/// San Andreas collectibles: name, statistic, statistic of the total, and the script's record of
/// having given the reward.
const COLLECTIBLES: [(&str, usize, usize, &str); 3] =
    [("Snapshots taken", 231, 232, "RETURNED_SNAPSHOTS"), ("Horseshoes collected", 241, 242, "RETURNED_SHOEHORSES"), ("Oysters collected", 243, 244, "RETURNED_OYSTERS")];

/// The jumps passed in GTA III.
fn jumps(d: &[u8], s: &Save) -> usize {
    (1..=JUMPS).filter(|n| s.var(&format!("FLAG_USJ{n}_PASSED")).and_then(|at| u32_at(d, at)).is_some_and(|v| v != 0)).count()
}

/// The rounds beside each weapon, as `settle` writes them.
#[derive(Debug)]
struct Rounds(Game);

impl Rules for Rounds {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let Some(place) = ptr.strip_prefix("/Weapons/").and_then(|p| p.strip_suffix("/Weapon")) else { return vec![] };
        let ammo = format!("/Weapons/{place}/Ammo");
        let Some(now) = view.pointer(&ammo).and_then(Value::as_i64) else { return vec![] };
        let name = view.pointer(ptr).and_then(Value::as_str);
        let rounds = match weapons(self.0).iter().find(|w| Some(w.1) == name && slots(self.0).get(w.2) == Some(&place)) {
            None => 0,
            Some(w) if w.4 == 0 => 1,
            Some(w) if now <= 1 => i64::from(w.4),
            Some(_) => now,
        };
        vec![(ammo, rounds.into())]
    }

    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        let none = ptr.strip_suffix("/Ammo").and_then(|p| view.pointer(&format!("{p}/Weapon"))).is_some_and(|w| w == "None");
        if none && ptr.starts_with("/Weapons/") && v != &Value::from(0) { Err("choose a weapon for this slot first".into()) } else { Ok(()) }
    }
}

/// Brings the totals the game keeps next to the changed values in line with them.
fn settle(d: &mut [u8], touched: &[usize]) {
    let Some(s) = Save::read(d) else { return };
    let hit = |at: usize| touched.contains(&at);
    let forced = s.simple + if s.game == Game::Andreas { 0x43 } else { 0x44 };
    if hit(forced) && d[forced..forced + 2] != [0xFF, 0xFF] {
        d.copy_within(forced..forced + 2, forced - 2);
        d.copy_within(forced..forced + 2, forced - 4);
        put(d, forced + 2, 0);
    }
    if let Some((first, each)) = s.weapons(d) {
        for slot in 0..slots(s.game).len() {
            let at = first + slot * each;
            let (id, ammo) = (u32_at(d, at).unwrap_or(0), u32_at(d, at + 12).unwrap_or(0));
            let Some(w) = weapons(s.game).iter().find(|w| w.0 == id) else {
                if hit(at) {
                    d[at..at + 20].fill(0);
                }
                continue;
            };
            if hit(at) {
                let ammo = if w.4 == 0 { 1 } else if ammo > 1 || hit(at + 12) { ammo } else { w.4 };
                // A melee weapon has one round in Vice City's clip and none in San Andreas'.
                let clip = if w.4 > 0 { w.3.min(ammo) } else { u32::from(s.game == Game::Vice) };
                put(d, at + 4, 0);
                put(d, at + 8, clip);
                put(d, at + 12, ammo);
                put(d, at + 16, 0);
            } else if hit(at + 12) {
                let clip = u32_at(d, at + 8).unwrap_or(0).min(ammo);
                put(d, at + 8, clip);
            }
        }
    }
    match s.game {
        Game::Three => {
            if (1..=JUMPS).any(|n| s.var(&format!("FLAG_USJ{n}_PASSED")).is_some_and(hit)) {
                let (now, was) = (jumps(d, &s) as u32, u32_at(d, s.stats.0 + 0xB0).unwrap_or(0));
                put(d, s.stats.0 + 0xB0, now);
                // Each jump is one point of the completion figure.
                let points = u32_at(d, s.stats.0 + 0x70).unwrap_or(0);
                if !hit(s.stats.0 + 0x70) {
                    put(d, s.stats.0 + 0x70, points.saturating_add(now).saturating_sub(was));
                }
                for (name, v) in [("TOTAL_COMPLETED_USJ", now), ("CASH_REWARD_USJ", (now + 1) * 5000)] {
                    if let Some(at) = s.var(name) {
                        put(d, at, v);
                    }
                }
            }
        }
        Game::Vice => {
            if let (true, Some(at)) = (hit(s.player.0 + 0x13), s.var("NUMBER_OF_PACKAGES_COLLECTED")) {
                d.copy_within(s.player.0 + 0x13..s.player.0 + 0x17, at);
            }
        }
        Game::Andreas => {
            for (_, id, total, given) in COLLECTIBLES {
                let at = s.stat(id);
                if hit(at) && u32_at(d, at) == u32_at(d, s.stat(total)) {
                    if let (Some(given), Some(all)) = (s.var(given), u32_at(d, at)) {
                        put(d, given, all);
                    }
                }
            }
            if let (true, Some(at)) = (CATALINA.iter().any(|c| s.var(c.1).is_some_and(hit)), s.var("CAT_COUNTER")) {
                let set = |name: &str, least: u32| s.var(name).and_then(|at| u32_at(d, at)).is_some_and(|v| v >= least);
                let done = CATALINA.iter().filter(|c| set(c.1, 1)).count();
                // One more once King in Exile has played.
                let exile = done == CATALINA.len() && set("FLAG_TRIGGER_TRAILOR_CUT", 2);
                put(d, at, (done + usize::from(exile)) as u32);
            }
        }
    }
}

/// Catalina's robberies, which can be done in any order.
const CATALINA: [(&str, &str); 4] = [
    ("Local Liquor Store", "FLAG_CAT_MISSION1_PASSED"),
    ("Small Town Bank", "FLAG_CAT_MISSION2_PASSED"),
    ("Tanker Commander", "FLAG_CAT_MISSION3_PASSED"),
    ("Against All Odds", "FLAG_CAT_MISSION4_PASSED"),
];

fn seal(d: &[u8]) -> [u8; 16] {
    let mut sum = md5::Md5::new();
    sum.update([0u8; 24]);
    sum.update(&d[24..]);
    sum.finalize().into()
}

fn close(d: &mut Vec<u8>, touched: &[usize]) {
    settle(d, touched);
    let sum = seal(d);
    d[8..24].copy_from_slice(&sum);
}

fn close_turned(d: &mut Vec<u8>, touched: &[usize]) {
    settle(d, touched);
    let sum = seal(d).map(|b| !b);
    d[8..24].copy_from_slice(&sum);
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let s = Save::read(d)?;
    let mut b = Builder::new(d);
    let (kind, health) = match s.game {
        Game::Three => (KIND_III, None),
        Game::Vice => (KIND_VC, Some(858)),
        Game::Andreas => (KIND_SA, Some(0x24)),
    };
    let p = s.player.0;
    let andreas = s.game == Game::Andreas;
    let options = |list: &[(String, u64)]| list.to_vec();

    b.ranged(&["Player", "Money"], p, Kind::I32, -999_999_999, 999_999_999);
    // The amount on screen counts up to the other one.
    b.mirror(&["Player", "Money"], p + if andreas { 12 } else { 0x0F });
    if let (Some(health), Some(_)) = (health, s.weapons(d)) {
        let at = s.people.0 + health;
        b.ranged(&["Player", "Health"], at, Kind::F32Int, 1, 1000);
        b.ranged(&["Player", "Armor"], at + 4, Kind::F32Int, 0, 255);
    }
    let perks: &[(&str, usize, bool)] = match s.game {
        Game::Three => &[("Infinite sprint", 0x1B, true), ("Fast reload", 0x1C, true), ("Free release once busted", 0x1D, true), ("Free release once wasted", 0x1E, true)],
        Game::Vice => &[
            ("Maximum health", 0x1E, false),
            ("Maximum armor", 0x1F, false),
            ("Infinite sprint", 0x1B, true),
            ("Fast reload", 0x1C, true),
            ("Fireproof", 0x1D, true),
            ("Free release once busted", 0x20, true),
            ("Free release once wasted", 0x21, true),
            ("Drive-by shooting", 0x22, true),
        ],
        Game::Andreas => &[
            ("Maximum armor", 32, false),
            ("Infinite sprint", 28, true),
            ("Fast reload", 29, true),
            ("Fireproof", 30, true),
            ("Free release once busted", 33, true),
            ("Free release once wasted", 34, true),
            ("Drive-by shooting", 35, true),
        ],
    };
    for (name, at, tick) in perks {
        if *tick {
            b.field(&["Player", name], p + at, Kind::B8);
        } else {
            b.ranged(&["Player", name], p + at, Kind::U8, 1, 255);
        }
    }
    if !andreas {
        b.ranged(&["Player", "Hidden packages collected"], p + 0x13, Kind::I32, 0, 100);
    }

    let clock = s.simple + if andreas { 0x1F } else { 0x1C };
    b.ranged(&["World", "Hour"], clock, Kind::U8, 0, 23);
    b.ranged(&["World", "Minute"], clock + 1, Kind::U8, 0, 59);
    let skies: &[&str] = match s.game {
        Game::Three => &WEATHER[..4],
        Game::Vice => &WEATHER,
        Game::Andreas => &ANDREAS_WEATHER,
    };
    let mut held = vec![("Changes on its own".to_string(), 0xFFFF)];
    held.extend(skies.iter().zip(0..).map(|(n, i)| (n.to_string(), i)));
    b.pick(&["World", "Weather"], s.simple + if andreas { 0x43 } else { 0x44 }, Kind::U16, &options(&held));

    if let Some((first, each)) = s.weapons(d) {
        for (i, slot) in slots(s.game).iter().enumerate() {
            let at = first + i * each;
            let mut choices = vec![("None".to_string(), 0)];
            choices.extend(weapons(s.game).iter().filter(|w| w.2 == i).map(|w| (w.1.to_string(), u64::from(w.0))));
            b.pick(&["Weapons", slot, "Weapon"], at, Kind::U32, &choices);
            b.moves(&["Weapons", slot, "Weapon"]);
            if weapons(s.game).iter().any(|w| w.2 == i && w.4 > 0) {
                b.ranged(&["Weapons", slot, "Ammo"], at + 12, Kind::I32, 0, 99_999);
                b.follows(&["Weapons", slot, "Ammo"]);
            }
        }
    }

    let st = s.stats.0;
    match s.game {
        Game::Three => {
            for (name, at, hi) in [
                ("Progress made", 0x70, 154),
                ("Missions passed", 0xBC, 9999),
                ("Missions given", 0xB8, 9999),
                ("Days passed", 0x94, 99_999),
                ("Times busted", 0x8C, 999_999),
                ("Times wasted", 0x90, 999_999),
                ("People killed by the player", 0x00, 9_999_999),
                ("Cars exploded", 0x08, 9_999_999),
                ("Helicopters destroyed", 0x6C, 9_999_999),
                ("Rounds fired", 0x0C, 99_999_999),
                ("Taxi fares", 0xC0, 999_999),
                ("Lives saved", 0xF0, 999_999),
                ("Highest Paramedic level", 0xF8, 12),
                ("Criminals killed", 0xF4, 999_999),
                ("Fires extinguished", 0xFC, 999_999),
            ] {
                b.ranged(&["Statistics", name], st + at, Kind::I32, 0, hi);
            }
            b.follows(&["Statistics", "Progress made"]);
            let rampages = (1..=20).filter(|n| s.var(&format!("RAMPAGE_{n:02}_FLAG")).and_then(|at| u32_at(d, at)).is_some_and(|v| v != 0)).count();
            b.info(&["Statistics", "Rampages passed"], format!("{rampages} / 20"));
            for n in 1..=JUMPS {
                if let Some(at) = s.var(&format!("FLAG_USJ{n}_PASSED")) {
                    b.field(&["Jumps", &format!("Jump {n}"), "Done"], at, Kind::B32);
                    b.moves(&["Jumps", &format!("Jump {n}"), "Done"]);
                }
            }
            // The cranes' lists: a car once delivered stays ticked.
            for (place, list) in EXPORTS {
                for (n, car) in list.iter().enumerate() {
                    if let Some(v) = s.var(&format!("{place}_SLOT{}", n + 1)).and_then(|at| u32_at(d, at)) {
                        let side = if place == "INDUSTRIAL" { "Portland" } else { "Shoreside Vale" };
                        b.info(&["Exports", car, "Crane"], side);
                        b.info(&["Exports", car, "Delivered"], v != 0);
                    }
                }
            }
        }
        Game::Vice => {
            for (name, at, hi) in [
                ("Progress made", 120, 154),
                ("Property owned", 388, 15),
                ("Unique stunt jumps found", 188, 36),
                ("Rampages passed", 284, 35),
            ] {
                let v = u32_at(d, st + at)?;
                let v = if at == 120 { f32::from_bits(v) as u32 } else { v };
                b.info(&["Statistics", name], format!("{v} / {hi}"));
            }
            for (name, at, kind) in [
                ("Days passed", 156, Kind::I32),
                ("Safehouse visits", 160, Kind::I32),
                ("Times busted", 148, Kind::I32),
                ("Times wasted", 152, Kind::I32),
                ("Times cheated", 551, Kind::I32),
                ("Wanted stars attained", 140, Kind::I32),
                ("Wanted stars evaded", 144, Kind::I32),
                ("People killed by the player", 0, Kind::I32),
                ("Headshots", 136, Kind::I32),
                ("Rounds fired", 20, Kind::I32),
                ("Bullets that hit", 132, Kind::I32),
                ("Cars exploded", 8, Kind::I32),
                ("Boats exploded", 12, Kind::I32),
                ("Helicopters destroyed", 116, Kind::I32),
                ("Property destroyed ($)", 384, Kind::I32),
                ("Spent on weapons ($)", 308, Kind::F32Int),
                ("Spent on clothes ($)", 312, Kind::F32Int),
                ("Taxi fares", 200, Kind::I32),
                ("Lives saved", 256, Kind::I32),
                ("Highest Paramedic level", 272, Kind::I32),
                ("Criminals killed", 260, Kind::I32),
                ("Highest Vigilante level", 268, Kind::I32),
                ("Fires extinguished", 264, Kind::I32),
                ("Highest Firefighter level", 276, Kind::I32),
                ("Pizzas delivered", 332, Kind::F32Int),
                ("Ice cream sold", 340, Kind::F32Int),
                ("Photos taken", 280, Kind::I32),
            ] {
                b.ranged(&["Statistics", name], st + at, kind, 0, 99_999_999);
            }
        }
        Game::Andreas => {
            for (name, id, hi) in [
                ("Maximum health", 24, 1000),
                ("Respect", 68, 2000),
                ("Fat", 21, 1000),
                ("Stamina", 22, 1000),
                ("Muscle", 23, 1000),
                ("Sex appeal", 25, 1000),
                ("Lung capacity", 225, 1000),
                ("Luck", 233, 1000),
            ] {
                b.ranged(&["Body", name], s.stat(id), if id < 120 { Kind::F32Int } else { Kind::I32 }, 0, hi);
            }
            for (name, id) in [
                ("Driving skill", 160),
                ("Flying skill", 223),
                ("Bike skill", 229),
                ("Cycling skill", 230),
                ("Gambling", 81),
                ("Pistol", 69),
                ("Silenced pistol", 70),
                ("Desert Eagle", 71),
                ("Shotgun", 72),
                ("Sawn-off shotgun", 73),
                ("Combat shotgun", 74),
                ("Machine pistol", 75),
                ("SMG", 76),
                ("AK-47", 77),
                ("M4", 78),
                ("Rifle", 79),
            ] {
                b.ranged(&["Skills", name], s.stat(id), if id < 120 { Kind::F32Int } else { Kind::I32 }, 0, 1000);
            }
            for (name, id) in [("Denise", 252), ("Michelle", 253), ("Helena", 254), ("Barbara", 255), ("Katie", 256), ("Millie", 257)] {
                b.ranged(&["Girlfriends", name], s.stat(id), Kind::I32, 0, 100);
            }
            for (name, id, hi) in [
                ("Progress made", 0, 187),
                ("Missions passed", 147, 9999),
                ("Days passed", 134, 99_999),
                ("Territories held", 236, 999),
                ("Times busted", 133, 999_999),
                ("Times wasted", 135, 999_999),
                ("Times cheated", 137, 999_999),
                ("People killed by the player", 121, 9_999_999),
                ("Cars exploded", 122, 9_999_999),
                ("Boats exploded", 123, 9_999_999),
                ("Rounds fired", 126, 99_999_999),
                ("Highest Vigilante level", 157, 12),
                ("Highest Paramedic level", 158, 12),
                ("Highest Firefighter level", 159, 12),
            ] {
                b.ranged(&["Statistics", name], s.stat(id), if id < 120 { Kind::F32Int } else { Kind::I32 }, 0, hi);
            }
            for (name, id, _, _) in COLLECTIBLES {
                b.ranged(&["Collectibles", name], s.stat(id), Kind::I32, 0, 50);
            }
            if let Some((from, len)) = s.tags {
                b.info(&["Collectibles", "Gang tags sprayed"], format!("{} / {len}", d[from..from + len].iter().filter(|t| **t == 0xFF).count()));
            }
            let (done, all) = (u32_at(d, s.stat(145))?, u32_at(d, s.stat(144))?);
            b.info(&["Collectibles", "Unique jumps found"], all.to_string());
            b.info(&["Collectibles", "Unique jumps done"], done.to_string());
            for (who, counter, missions) in STORY {
                let Some((at, now)) = s.var(counter).and_then(|at| Some((at, u32_at(d, at)?))) else { continue };
                let last = missions.last().map_or(0, |m| m.0 + 1);
                let mut next: Vec<(String, u64)> = missions.iter().map(|m| (m.1.to_string(), u64::from(m.0))).collect();
                next.push(("All done".into(), u64::from(now.max(last))));
                b.pick(&["Story", who, "Next mission"], at, Kind::U32, &next);
                b.moves(&["Story", who, "Next mission"]);
                let part = missions.iter().position(|m| m.0 >= now).unwrap_or(missions.len());
                b.info(&["Story", who, "Passed"], format!("{part} / {}", missions.len()));
            }
            for (name, flag) in CATALINA {
                if let Some(at) = s.var(flag) {
                    b.field(&["Robberies", name, "Done"], at, Kind::B32);
                }
            }
        }
    }
    // The seal says which way it is kept; one that is wrong already gets the game's usual way.
    let sum = seal(d);
    let turned = d[8..24] == sum.map(|b| !b) || d[8..24] != sum && s.game == Game::Three;
    let mut doc = b.finish(kind, Checksum::Touched(if turned { close_turned } else { close }));
    doc.rule(Arc::new(Rounds(s.game)));
    Some(doc)
}

/// The cars the two import and export cranes ask for, in the order of the script's slots.
const EXPORTS: [(&str, [&str; 16]); 2] = [
    (
        "INDUSTRIAL",
        ["Securicar", "Moonbeam", "Coach", "Flatbed", "Linerunner", "Trashmaster", "Patriot", "Mr Whoopee", "Blista", "Mule", "Yankee", "Bobcat", "Dodo", "Bus", "Rumpo", "Pony"],
    ),
    (
        "SUBURBAN",
        ["Sentinel", "Cheetah", "Banshee", "Idaho", "Infernus", "Taxi", "Kuruma", "Stretch", "Perennial", "Stinger", "Manana", "Landstalker", "Stallion", "BF Injection", "Cabbie", "Esperanto"],
    ),
];

/// The words of drop-downs and rows that screens show translated.
#[allow(dead_code)]
fn texts() -> [&'static str; 33] {
    use crate::i18n::tr;
    [
        tr("Fists"), tr("Thrown"), tr("Camera"), tr("Gift"),
        tr("Detonator"), tr("Changes on its own"), tr("All done"), tr("Sunny"),
        tr("Cloudy"), tr("Rainy"), tr("Foggy"), tr("Extra sunny"),
        tr("Hurricane"), tr("Extra sunny (Los Santos)"), tr("Sunny (Los Santos)"), tr("Extra sunny with smog (Los Santos)"),
        tr("Sunny with smog (Los Santos)"), tr("Cloudy (Los Santos)"), tr("Sunny (San Fierro)"), tr("Extra sunny (San Fierro)"),
        tr("Cloudy (San Fierro)"), tr("Rainy (San Fierro)"), tr("Foggy (San Fierro)"), tr("Sunny (Las Venturas)"),
        tr("Extra sunny (Las Venturas)"), tr("Cloudy (Las Venturas)"), tr("Extra sunny (countryside)"), tr("Sunny (countryside)"),
        tr("Cloudy (countryside)"), tr("Rainy (countryside)"), tr("Extra sunny (desert)"), tr("Sunny (desert)"),
        tr("Sandstorm (desert)"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// A GTA III save with every block, three variables' worth of names and one jump.
    fn sample() -> Vec<u8> {
        let text = "//Globalvariables V2 5\r\n//MissionName, VariableName, ArrayCount, Index, Used, Type\r\nMAIN,ONE_SIXTEENTH,1,0,3,1\r\nMAIN,ONE_THIRTYSECOND,1,4,3,1\r\nMAIN,ONE_SIXTYFOURTH,1,8,3,1\r\nUSJ,FLAG_USJ1_PASSED,1,12,3,0\r\nUSJ,TOTAL_COMPLETED_USJ,1,16,3,0\r\n//EndGlobalvariables\r\n";
        let mut open = (text.len() as u32).to_le_bytes().to_vec();
        open.extend(text.as_bytes());
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        std::io::Write::write_all(&mut z, &open).unwrap();
        let z = z.finish().unwrap();
        let mut d = MARK.to_vec();
        d.extend(16u32.to_le_bytes());
        d.extend([0; 16]);
        d.extend(16u32.to_le_bytes());
        d.extend([0; 8]);
        d.extend(4u32.to_le_bytes());
        d.extend(b"LM3\0");
        let mut simple = vec![0u8; 118];
        simple[..4].copy_from_slice(&0x0003_1401u32.to_le_bytes());
        simple[0x44..0x46].fill(0xFF);
        d.extend(simple);
        d.extend((48 + z.len() as u32).to_le_bytes());
        d.extend(RECORD);
        d.extend([0; 4]);
        for n in [131_072, z.len() as u64, open.len() as u64, z.len() as u64, open.len() as u64] {
            d.extend(n.to_le_bytes());
        }
        d.extend(z);
        d.extend(b"SCR\0");
        d.extend(32u32.to_le_bytes());
        d.extend(20u32.to_le_bytes());
        d.extend([0; 8]);
        for f in [0.0625f32, 0.03125, 0.015_625] {
            d.extend(f.to_le_bytes());
        }
        d.extend([0; 8]);
        for i in 0..19u32 {
            let tag: &[u8] = match i {
                8 => b"RST\0",
                9 => b"RDR\0",
                10 => b"ZNS\0",
                11 => b"GNG\0",
                12 => b"CGN\0",
                14 => b"AUD\0",
                18 => b"PTP\0",
                _ => b"",
            };
            let len = match i {
                15 => 376,
                16 => 468,
                _ => 16,
            };
            d.extend((len as u32).to_le_bytes());
            d.extend(tag);
            d.extend(vec![0; len - tag.len()]);
        }
        let sum = seal(&d).map(|b| !b);
        d[8..24].copy_from_slice(&sum);
        d
    }

    #[test]
    fn a_jump_moves_its_totals_and_the_seal() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_III);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Jumps/Jump 1/Done", Value::from(true)).unwrap();
        doc.set("/Player/Money", Value::from(1234)).unwrap();
        doc.set("/World/Weather", Value::from("Rainy")).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[8..24], seal(&out).map(|b| !b));
        let s = Save::read(&out).unwrap();
        assert_eq!(u32_at(&out, s.var("TOTAL_COMPLETED_USJ").unwrap()), Some(1));
        assert_eq!((u32_at(&out, s.stats.0 + 0xB0), u32_at(&out, s.stats.0 + 0x70)), (Some(1), Some(1)));
        assert_eq!(out[s.simple + 0x40..s.simple + 0x46], [2, 0, 2, 0, 2, 0]);
        assert_eq!(u32_at(&out, s.player.0 + 0x0F), Some(1234));
        // The progress counted along with the jump is no reason to refuse the save.
        assert!(doc.agrees_with(&parse(&out).unwrap()));
        doc.set("/Statistics/Progress made", Value::from(40)).unwrap();
        assert!(!doc.agrees_with(&parse(&out).unwrap()));
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = sample();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
        for i in 0..d.len().min(700) {
            let mut bad = d.clone();
            bad[i] ^= 0xFF;
            let _ = parse(&bad).map(|doc| doc.to_bytes());
        }
    }

    /// `GTADE_SAVES="a.sav|b.sav" cargo test --lib gtade_real_saves -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gtade_real_saves() {
        for path in std::env::var("GTADE_SAVES").unwrap().split('|') {
            let d = std::fs::read(path).unwrap();
            let mut doc = parse(&d).unwrap();
            println!("{path}\n{}", doc.view);
            assert!(doc.to_bytes().unwrap() == d);
            let sum = seal(&d);
            assert!(d[8..24] == sum || d[8..24] == sum.map(|b| !b));
            let turned = d[8..24] != sum;
            let mut want: Vec<(&str, Value)> = vec![("/Player/Money", 7_654_321.into()), ("/World/Hour", 5.into()), ("/World/Weather", "Changes on its own".into())];
            match doc.kind_name.as_str() {
                KIND_III => want.push(("/Jumps/Jump 20/Done", Value::from(doc.view["Jumps"]["Jump 20"]["Done"] == Value::from(false)))),
                KIND_VC => want.extend([("/Weapons/Melee/Weapon", "Katana".into()), ("/Weapons/Assault rifle/Weapon", "Ruger".into()), ("/Weapons/Heavy weapon/Weapon", "None".into()), ("/Player/Hidden packages collected", 42.into())]),
                _ => want.extend([
                    ("/Weapons/Heavy weapon/Weapon", "Minigun".into()),
                    ("/Weapons/Gift/Weapon", "Cane".into()),
                    ("/Story/Sweet/Next mission", "Doberman".into()),
                    ("/Robberies/Small Town Bank/Done", false.into()),
                    ("/Collectibles/Oysters collected", 12.into()),
                    ("/Skills/Driving skill", 1000.into()),
                ]),
            }
            for (p, v) in &want {
                doc.set(p, v.clone()).unwrap_or_else(|e| panic!("{p}: {e}"));
            }
            let out = doc.to_bytes().unwrap();
            let sum = seal(&out);
            assert!(out[8..24] == if turned { sum.map(|b| !b) } else { sum });
            assert_eq!(out.len(), d.len());
            let mut again = parse(&out).unwrap();
            for (p, v) in &want {
                assert_eq!(again.view.pointer(p), Some(v), "{p}");
            }
            assert!(again.to_bytes().unwrap() == out);
            println!("changed: {}", again.view["Weapons"]);
            let _ = again.set("/Player/Money", 1.into());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
