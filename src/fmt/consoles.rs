//! Saves of Switch, 3DS, Wii U and PlayStation 2 games whose layout is a table: each value is a
//! row of `data/consoles.tsv` (where it is shown, where it is kept, how, and its limits). What a
//! table can't say is here: how to tell a game's save, its checksums, and the lists that are kept
//! as records. Sources of the layouts are in THIRD_PARTY_NOTICES.md.

use super::bytes::{le16_or_0, le32_or_0, put32};
use super::crc32;
use super::fields::{unique, Builder, Checksum, Choices, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub const CALAMITY: &str = "Hyrule Warriors: Age of Calamity save";
pub const BETWEEN: &str = "A Link Between Worlds save";
pub const ECHOES: &str = "Echoes of Wisdom save";
pub const WELL: &str = "Animal Well save";

/// Row and column names from the layout files that screens show in the chosen language.
#[allow(dead_code)]
const LAYOUT_NAMES: [&str; 56] = [tx("Magician"), tx("Wanderer"), tx("Barbarian"), tx("Temple Knight"), tx("Royalty"), tx("Special Stage {0}"), tx("Matchsticks"), tx("Gold hearts"), tx("Bubbles popped"), tx("Firecrackers collected"), tx("Prince"), tx("Champion {0}"), tx("Troop {0}"), tx("Horse {0}"), tx("Officer {0}"), tx("Clarity"), tx("Curing"), tx("Restore"), tx("Missile launcher"), tx("Item slots"), tx("Status effect damage"), tx("Mining speed"), tx("Move speed"), tx("Max HP (extra)"), tx("Gold paid to Renon"), tx("Star Coins found"), tx("Star Coins spent"), tx("Extra level"), tx("Secret level"), tx("Max spirit"), tx("Highest TP"), tx("Thief level"), tx("Great power score"), tx("Max manpower"), tx("Max sailors"), tx("League Points"), tx("Sword Level"), tx("Shield Level"), tx("Bracelet Level"), tx("All modes completed"), tx("Magician Mode unlocked"), tx("Fighter Mode unlocked"), tx("Shooter Mode unlocked"), tx("Thief Mode unlocked"), tx("Health kits"), tx("Talk to animals"), tx("Talk to humans"), tx("Hunger (3 is fed, 0 is starving)"), tx("Knocked out (time)"), tx("Life, in eighths"), tx("Highest life, in eighths"), tx("Magic, in eighths"), tx("Highest magic, in eighths"), tx("Shield health {0}"), tx("Quiver size {0}"), tx("Kunai level {0}")];
pub const SUPERSTAR: &str = "Superstar Saga (3DS) save";
pub const WORLD_3D: &str = "Super Mario 3D World save";
pub const KART: &str = "Mario Kart World save";
pub const HOUSES: &str = "Fire Emblem: Three Houses save";
pub const PARTY: &str = "Super Mario Party save";
pub const UNICORN: &str = "Unicorn Overlord save";
pub const JAK: [&str; 3] = ["Jak and Daxter save", "Jak II save", "Jak 3 save"];

pub(super) struct Game {
    pub key: &'static str,
    pub kind: &'static str,
    /// The save slots in use, with what to add to the table's offsets; a file that is one save has
    /// a single slot without a name.
    pub slots: fn(&[u8]) -> Vec<(String, usize)>,
    /// Values that aren't rows of the table.
    pub more: fn(&mut Builder, &[u8]),
    pub seal: Checksum,
}

fn games() -> &'static [Game] {
    static G: OnceLock<Vec<Game>> = OnceLock::new();
    G.get_or_init(|| {
        let game = |key, kind, slots, seal| Game { key, kind, slots, more: |_, _| {}, seal };
        let mut all = vec![
            game("aoc", CALAMITY, |d| one(d.len() == 0x10_0000 && le32_or_0(d, 0) == 0x89 && le32_or_0(d, 0x2C3A4) <= 9_999_999), Checksum::Touched(found)),
            game("albw", BETWEEN, |d| one(d.len() == 0x1604 && d[0xD60] != 0 && BLOCKS.iter().all(|b| le32_or_0(d, b.1) == crc32(&d[b.0..b.1]))), Checksum::Custom(seal_blocks)),
            game("eow", ECHOES, |d| one(d.len() == 0x9D70 && d.starts_with(&[0x53, 0x34, 1, 0]) && has(d, 0x160, b"Pl") && le32_or_0(d, 0xC) == crc32(&d[0x10..])), Checksum::Custom(|d| {
                let sum = crc32(&d[0x10..]);
                put32(d, 0xC, sum);
            })),
            Game { key: "aw", kind: WELL, slots: well_slots, more: |b, d| rows(b, d, "awh", &[(String::new(), 0)]), seal: Checksum::Custom(|d| d[0xD] ^= d.iter().fold(0, |x, b| x ^ b)) },
            game("ml1", SUPERSTAR, |d| one(superstar(d)), Checksum::None),
            Game { key: "sm3", kind: WORLD_3D, slots: world_slots, more: world_more, seal: Checksum::Custom(|d| {
                let sum = crc32(&d[4..]);
                let sum = if big(d) { sum.to_be_bytes() } else { sum.to_le_bytes() };
                d[..4].copy_from_slice(&sum);
            }) },
            Game { key: "mkw", kind: KART, slots: |d| one(kart(d)), more: drivers, seal: Checksum::None },
            Game { key: "fe", kind: HOUSES, slots: |d| one(houses(d).is_some()), more: army, seal: Checksum::Custom(|d| {
                let sum = body_sum(d);
                put32(d, 0, sum);
            }) },
            game("smp", PARTY, |d| one(d.len() == 2_307_520 && le32_or_0(d, 0) == 0 && (0x10..0x4C).step_by(4).all(|a| has(d, a, &[0, 0, 0x80, 0x3F]))), Checksum::None),
            Game { key: "uo", kind: UNICORN, slots: |d| one(has(d, 4, b"UCSD") && d.len() > 0x4D_0000 && le32_or_0(d, 0xC) as usize == d.len()), more: legion, seal: Checksum::None },
            Game { key: "jak1", kind: JAK[0], slots: |d| one(bank(d) == Some(0)), more: daxter, seal: Checksum::Custom(seal_bank) },
            Game { key: "jak2", kind: JAK[1], slots: |d| one(bank(d) == Some(1)), more: daxter, seal: Checksum::Custom(seal_bank) },
            Game { key: "jak3", kind: JAK[2], slots: |d| one(bank(d) == Some(2)), more: daxter, seal: Checksum::Custom(seal_bank) },
        ];
        all.extend(super::consoles_b::games());
        all.extend(super::consoles_c::games());
        all.extend(super::consoles_d::games());
        all
    })
}

pub(super) fn one(yes: bool) -> Vec<(String, usize)> {
    if yes { vec![(String::new(), 0)] } else { vec![] }
}

pub(super) fn has(d: &[u8], at: usize, bytes: &[u8]) -> bool {
    d.get(at..at + bytes.len()) == Some(bytes)
}

struct Row {
    path: Vec<&'static str>,
    at: usize,
    kind: &'static str,
    lo: i64,
    hi: i64,
    /// Only shown: nothing says how high the game lets it go.
    shown: bool,
    list: Option<Choices>,
}

pub(super) struct Tables {
    rows: HashMap<&'static str, Vec<Row>>,
    /// The other lists, as they are written.
    pub lists: HashMap<&'static str, Vec<&'static str>>,
}

pub(super) fn choices(list: &[&'static str]) -> Vec<(String, u64)> {
    list.iter().filter_map(|o| o.split_once(':')).filter_map(|(v, n)| Some((n.to_string(), v.parse().ok()?))).collect()
}

pub(super) fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let text = crate::packed_text!("fmt/data/consoles.tsv");
        let mut t = Tables { rows: HashMap::new(), lists: HashMap::new() };
        for l in text.lines().filter(|l| !l.starts_with('#')) {
            let p: Vec<&'static str> = l.split('\t').collect();
            if let Some(name) = p[0].strip_prefix('=') {
                t.lists.insert(name, p[1..].to_vec());
            } else if let [game, path, at, kind, lo, hi, list] = p[..] {
                let list = t.lists.get(list).map(|l| Choices::new(&choices(l)));
                let number = |n: &str| n.parse().unwrap_or(0);
                t.rows.entry(game).or_default().push(Row { path: path.split('|').collect(), at: usize::from_str_radix(at, 16).unwrap_or(0), kind, lo: number(lo), hi: super::layouts::most(hi).unwrap_or(0), shown: hi == "-", list });
            }
        }
        t
    })
}

/// Adds the rows of one game. A value that is already past the usual limit may stay.
fn rows(b: &mut Builder, d: &[u8], key: &str, slots: &[(String, usize)]) {
    for r in tables().rows.get(key).into_iter().flatten() {
        for (slot, base) in slots {
            let mut path = r.path.clone();
            if key == "ww" {
                path.insert(1, slot);
            } else {
                path.extend(Some(slot.as_str()).filter(|s| !s.is_empty()));
            }
            let at = base + r.at;
            let Some(&byte) = d.get(at) else { continue };
            let kind = match r.kind {
                "u16" => Kind::U16,
                "u32" | "tick" => Kind::U32,
                _ => Kind::U8,
            };
            match r.kind {
                // One less than the game shows.
                "less8" => {
                    b.bits(&path, at, kind, 0, 8, 1, r.lo, r.hi.max(i64::from(byte) + 1));
                }
                // Kept in quarters, shown whole.
                "q8" => {
                    b.count(&path, i64::from(byte / 4), r.lo, r.hi.max(i64::from(byte / 4)), format!("q:{at}"));
                }
                // A cup that was opened holds a 2.
                "cup" => b.choose_at(&path, byte != 0, format!("cup:{at}")),
                "tick" => {
                    b.tick(&path, at, kind, 0);
                }
                k if k.starts_with('b') => {
                    b.tick(&path, at, kind, k[1..].parse().unwrap_or(0));
                }
                _ => {
                    let Some(raw) = super::fields::read(d, at, kind, b.big_endian).and_then(|v| v.as_i64()) else { continue };
                    match &r.list {
                        Some(list) if list.has(raw as u64) => {
                            b.pick_from(&path, at, kind, list);
                        }
                        Some(_) => b.info(&path, raw),
                        None if r.shown => b.info(&path, raw),
                        None => {
                            b.ranged(&path, at, kind, r.lo.min(raw), r.hi.max(raw));
                        }
                    }
                }
            }
        }
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let (game, slots) = games().iter().map(|g| (g, (g.slots)(d))).find(|(_, s)| !s.is_empty())?;
    let mut b = Builder::new(d);
    b.big_endian = game.key == "spl" || game.key == "sm3" && big(d) || super::consoles_c::big(game.key, d) || super::consoles_d::big(game.key, d);
    rows(&mut b, d, game.key, &slots);
    (game.more)(&mut b, d);
    let doc = b.finish_with(game.kind, game.seal.clone(), Some(post));
    // Animal Well is the one PC game here.
    Some(if game.key == "aw" { doc } else { doc.with_note(tx("Close the emulator first.")) })
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, value) in changes {
        let (kind, rest) = tag.split_once(':').unwrap_or((tag, ""));
        if kind == "bag" {
            super::consoles_b::put_in_bag(d, rest, value).ok_or(problem!(NoRoom, "the bag has no room for this"))?;
            continue;
        }
        let number: usize = rest.parse().map_err(|_| problem!(Lost, "this place is unknown"))?;
        match kind {
            "q" => d[number] = value.parse::<u8>().ok().and_then(|n| n.checked_mul(4)).ok_or(problem!(Whole))?,
            "stamps" | "wool" => super::consoles_d::find_all(d, kind, number, value == "true"),
            "cup" => put32(d, number, if value == "true" { 2 } else { 0 }),
            "lv" => {
                let level: usize = value.parse().map_err(|_| problem!(Whole))?;
                put32(d, number, *EXPERIENCE.get(level.wrapping_sub(1)).ok_or(problem!(NotInGame, "there is no such level"))?);
                d[number + 4] = level as u8;
            }
            _ => own_driver(d, number as u32, value == "true"),
        }
    }
    Ok(())
}

/// Age of Calamity shows a material once a flag says that it was found.
fn found(d: &mut Vec<u8>, at: &[usize]) {
    for i in at.iter().filter(|a| (0x2C14E..0x2C2AC).contains(*a)).map(|a| (a - 0x2C14E) / 2) {
        if le16_or_0(d, 0x2C14E + i * 2) > 0 {
            d[0x2C2DD + i] = 1;
        }
    }
}

/// The three parts of a slot of A Link Between Worlds, each with its sum behind it.
const BLOCKS: [(usize, usize); 3] = [(0, 0xDFC), (0xE00, 0x13FC), (0x1400, 0x15FC)];

fn seal_blocks(d: &mut Vec<u8>) {
    for (from, to) in BLOCKS {
        let sum = crc32(&d[from..to]);
        put32(d, to, sum);
    }
}

fn well_slots(d: &[u8]) -> Vec<(String, usize)> {
    if d.len() != 479_360 || le32_or_0(d, 0) != 9 || d.iter().fold(0, |x, b| x ^ b) != 0 {
        return vec![];
    }
    // A slot starts with the time it was made.
    (0..3).map(|s| (format!("Slot {}", s + 1), 0x18 + s * 0x27010)).filter(|&(_, at)| le16_or_0(d, at) != 0).collect()
}

/// Nothing marks the 3DS version of Superstar Saga, so everything of the two brothers and the bag
/// has to be in its limits.
fn superstar(d: &[u8]) -> bool {
    let word = |at| le16_or_0(d, at);
    d.len() == 75_024
        && le32_or_0(d, 0x50) <= 999_999
        && [0, 0x28].iter().any(|&m| word(m) > 0)
        && [0, 0x28].iter().all(|&m| [0, 2, 6, 10, 14, 18, 22, 26].iter().all(|v| word(m + v) <= 999) && le32_or_0(d, m + 0x1C) <= 9_999_999)
        && d[0x54..0xF6].iter().all(|n| *n <= 99)
}

/// The Wii U keeps its numbers the other way round.
fn big(d: &[u8]) -> bool {
    d.len() == 0x800C
}

/// The length of the file, then the number of the game: Captain Toad: Treasure Tracker shares the
/// rest of the layout.
fn world_slots(d: &[u8]) -> Vec<(String, usize)> {
    let sum = |b: [u8; 4]| has(d, 0, &b);
    let good = match d.len() {
        0x800C => has(d, 8, &[0, 0, 0x80, 0xC, 0, 0, 0, 8]) && sum(crc32(&d[4..]).to_be_bytes()),
        0x1_000C => has(d, 8, &[0xC, 0, 1, 0, 0x15, 0, 0, 0]) && sum(crc32(&d[4..]).to_le_bytes()),
        _ => false,
    };
    if good { vec![(String::new(), if big(d) { 0xD8 } else { 0xE0 })] } else { vec![] }
}

fn world_more(b: &mut Builder, d: &[u8]) {
    if big(d) {
        rows(b, d, "sm3w", &[(String::new(), 0)]);
    }
}

/// Where Mario Kart World keeps the characters and costumes owned, how each was shown, and one bit
/// for each: every list has its length in front.
const DRIVERS: usize = 0x29800;
const SEEN: usize = 0x683C;
const MASK: usize = 0x6A8;
const PLACES: usize = 1000;

fn kart(d: &[u8]) -> bool {
    d.len() == 850_928 && d.starts_with(&[4, 3, 2, 1]) && [DRIVERS, SEEN, MASK].iter().all(|l| le32_or_0(d, l - 4) == PLACES as u32)
}

fn owned(d: &[u8]) -> Vec<u32> {
    (0..PLACES).map(|i| le32_or_0(d, DRIVERS + i * 4)).take_while(|id| *id != 0).collect()
}

fn drivers(b: &mut Builder, d: &[u8]) {
    let now = owned(d);
    for (name, id) in choices(&tables().lists["drivers"]) {
        let (group, name) = if name.contains(": ") { ("Costumes", name.as_str()) } else { ("Characters", name.as_str()) };
        b.choose_at(&[group, name, "Owned"], now.contains(&(id as u32)), format!("driver:{id}"));
    }
}

/// Adds one at the end of the list, or takes it out and closes the gap.
fn own_driver(d: &mut [u8], id: u32, on: bool) {
    let mut now: Vec<(u32, u32)> = owned(d).into_iter().enumerate().map(|(i, v)| (v, le32_or_0(d, SEEN + i * 4))).collect();
    let before = now.len();
    if !on {
        now.retain(|o| o.0 != id);
    } else if now.iter().all(|o| o.0 != id) && before < PLACES {
        now.push((id, 3));
    }
    for i in 0..before.max(now.len()) {
        let (id, seen) = now.get(i).copied().unwrap_or((0, 0));
        put32(d, DRIVERS + i * 4, id);
        put32(d, SEEN + i * 4, seen);
        let (word, bit) = (MASK + i / 32 * 4, 1 << (i % 32));
        let mask = le32_or_0(d, word);
        put32(d, word, if id == 0 { mask & !bit } else { mask | bit });
    }
}

const BODY: usize = 12;
const STATS: [&str; 9] = ["Strength", "Magic", "Dexterity", "Speed", "Luck", "Defense", "Resistance", "Movement", "Charm"];
const SKILLS: [&str; 11] = ["Sword", "Lance", "Axe", "Bow", "Brawling", "Reason", "Faith", "Authority", "Heavy Armor", "Riding", "Flying"];

fn body_sum(d: &[u8]) -> u32 {
    d[BODY..].iter().fold(0, |s: u32, b| s.wrapping_add(u32::from(*b)))
}

/// How long a unit's record is and where the player's own block starts, by the version of the save.
fn houses(d: &[u8]) -> Option<(usize, usize)> {
    let version = le32_or_0(d, 4);
    let at = match (version, d.len()) {
        (23, 0x25B2C) => (0x24C, 0x231D9),
        (13, 0x25B2C | 0x2540C) => (0x230, 0x22AB9),
        _ => return None,
    };
    (le32_or_0(d, 8) as usize == d.len() && le32_or_0(d, 0) == body_sum(d)).then_some((at.0, BODY + at.1))
}

struct Person {
    name: &'static str,
    hp: i64,
    most: Vec<i64>,
}

fn people() -> &'static HashMap<u16, Person> {
    static P: OnceLock<HashMap<u16, Person>> = OnceLock::new();
    P.get_or_init(|| {
        let of = |(key, l): (&&str, &Vec<&'static str>)| Some((key.strip_prefix("fe.c")?.parse().ok()?, Person { name: l[0], hp: l[1].parse().ok()?, most: l[2].split(',').filter_map(|n| n.parse().ok()).collect() }));
        tables().lists.iter().filter_map(of).collect()
    })
}

/// The items by id: how often one can be used (100 for one that never wears out), and the name.
fn goods() -> &'static HashMap<u16, (i64, &'static str)> {
    static I: OnceLock<HashMap<u16, (i64, &'static str)>> = OnceLock::new();
    I.get_or_init(|| tables().lists["fe.items"].iter().filter_map(|i| i.splitn(3, ':').collect::<Vec<_>>().try_into().ok()).filter_map(|[id, uses, name]: [&str; 3]| Some((id.parse().ok()?, (uses.parse().ok()?, name)))).collect())
}

fn army(b: &mut Builder, d: &[u8]) {
    let Some((size, player)) = houses(d) else { return };
    b.ranged(&["Status", "Gold"], player + 0x1074, Kind::U32, 0, 9_999_999);
    let ranks = Choices::new(&choices(&tables().lists["fe.rank"]));
    let mut seen = vec![];
    for at in (0..60).map(|i| BODY + 0x644 + i * size) {
        let Some(who) = people().get(&le16_or_0(d, at + 0x24)) else { continue };
        let name = unique(&mut seen, who.name);
        let byte = |at: usize| i64::from(d[at]);
        let mut limit = |group: &str, what: &str, at: usize, lo: i64, hi: i64| {
            b.ranged(&[group, &name, what], at, Kind::U8, lo.min(byte(at)), hi.max(byte(at)));
        };
        limit("Characters", "Level", at + 0x4A, 1, 99);
        limit("Characters", "HP", at + 0x4C, 1, who.hp);
        for (i, (what, most)) in STATS.iter().zip(&who.most).enumerate() {
            limit("Characters", what, at + 0x4E + i, 0, *most);
        }
        limit("Characters", "Motivation", at + 0xC4, 0, 100);
        for (i, what) in SKILLS.iter().enumerate() {
            b.pick_from(&["Skill levels", &name, what], at + 0x88 + i, Kind::U8, &ranks);
        }
    }
    let mut seen = vec![];
    for at in (0..400).map(|i| BODY + i * 4) {
        let Some(&(uses, name)) = goods().get(&le16_or_0(d, at)) else { continue };
        let name = unique(&mut seen, name);
        if uses < 100 {
            b.ranged(&["Convoy", &name, "Uses left"], at + 2, Kind::U8, 1, uses.max(i64::from(d[at + 2])));
        }
        b.ranged(&["Convoy", &name, "Amount"], at + 3, Kind::U8, 1, 99.max(i64::from(d[at + 3])));
    }
}

/// The experience each level of Unicorn Overlord starts at, from level 1.
const EXPERIENCE: [u32; 50] = [
    0, 100, 300, 600, 1000, 1500, 2100, 2800, 3650, 4650, 5800, 7100, 8600, 10350, 12350, 14700, 17400, 20500, 24000, 28000, 32500, 37500, 43100, 49400, 56400, 64200, 72900, 82500, 93200, 105_300,
    118_800, 133_900, 150_600, 169_300, 190_000, 213_100, 238_800, 267_300, 299_000, 334_300, 373_600, 417_500, 466_200, 520_500, 581_000, 648_500, 723_500, 807_000, 900_000, 1_000_000,
];
const BONUS: [&str; 10] = ["HP", "Physical attack", "Physical defense", "Magic attack", "Magic defense", "Accuracy", "Evasion", "Critical rate", "Guard rate", "Initiative"];

/// Everyone who has joined, and the items that are carried.
fn legion(b: &mut Builder, d: &[u8]) {
    let names = |list: &str| choices(&tables().lists[list]).into_iter().map(|(n, id)| (id as u32, n)).collect::<HashMap<u32, String>>();
    let (who, what) = (names("uo.people"), names("uo.items"));
    let mut seen = vec![];
    for at in (0..500).map(|i| 0x2AF40 + i * 464).take_while(|at| le32_or_0(d, *at) != u32::MAX) {
        let id = le32_or_0(d, at);
        let name = unique(&mut seen, &who.get(&id).cloned().unwrap_or_else(|| format!("Unit {id}")));
        let level = i64::from(le16_or_0(d, at + 60));
        if !(1..=50).contains(&level) {
            continue;
        }
        b.count(&["Characters", &name, "Level"], level, 1, 50, format!("lv:{}", at + 56));
        for (i, stat) in BONUS.iter().enumerate() {
            b.open(&["Characters", &name, stat], at + 64 + i, Kind::U8);
        }
    }
    let mut seen = vec![];
    for at in (0..3800).map(|i| 0xA0 + i * 20).take_while(|at| le32_or_0(d, at + 4) != 0) {
        let Some(name) = what.get(&le32_or_0(d, at)).filter(|_| d[at + 10] == 0) else { continue };
        let name = unique(&mut seen, name);
        b.ranged(&["Items", &name], at + 8, Kind::U16, 1, OPEN);
    }
}

/// Which of the three Jak and Daxter games a `bank` file is from. One that was never saved to has
/// no mark.
fn bank(d: &[u8]) -> Option<usize> {
    let game = BANKS.iter().position(|n| [n.0, n.0 + n.1].contains(&d.len()))?;
    let sum = le32_or_0(d, 4);
    (le32_or_0(d, 0) != 0 && le32_or_0(d, 8) == MARK && sum == bank_sum(d) && has(d, footer(d), &d[..12])).then_some(game)
}

const MARK: u32 = 0x1234_5678;
/// How long a bank of each game is, and how many bytes the PS Vita puts after it.
const BANKS: [(usize, usize); 3] = [(0x1_1800, 12), (0x2_1800, 12), (0x1_F800, 4)];

/// The header is there once more behind the data, then 0x1000 unused bytes.
fn footer(d: &[u8]) -> usize {
    d.len() / 0x800 * 0x800 - 0x1400
}

fn bank_sum(d: &[u8]) -> u32 {
    let words = d[0x400..footer(d)].chunks_exact(4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]));
    words.fold(0u32, |r, w| r << 1 ^ (r as i32 >> 31) as u32 ^ w ^ MARK) ^ 0xEDD1_E666
}

fn seal_bank(d: &mut Vec<u8>) {
    let sum = bank_sum(d);
    put32(d, 4, sum);
    let at = footer(d);
    d.copy_within(..0x400, at);
}

/// The parts of a bank: what each is, where its value is and how many numbers its list holds.
fn parts(d: &[u8]) -> HashMap<u16, (usize, usize)> {
    let mut out = HashMap::new();
    let mut at = 0x450;
    while at + 16 <= footer(d) {
        let (count, size) = (le32_or_0(d, at + 8) as usize, usize::from(le16_or_0(d, at + 12)));
        let long = count.saturating_mul(size);
        if long > d.len() {
            break;
        }
        out.entry(le16_or_0(d, at + 14)).or_insert((at, if size == 4 { count } else { 0 }));
        at += 16 + long.next_multiple_of(16);
    }
    out
}

fn daxter(b: &mut Builder, d: &[u8]) {
    let Some(game) = bank(d) else { return };
    let parts = parts(d);
    let mut amount = |path: &[&str], id: u16, place: usize, hi: i64, copies: &[usize]| {
        let Some(&(part, count)) = parts.get(&id) else { return };
        if place > count {
            return;
        }
        // Place 0 is the part's own number; its list follows the 16-byte header.
        let at = if place == 0 { part } else { part + 12 + place * 4 };
        let now = super::fields::read(d, at, Kind::F32Int, false).and_then(|v| v.as_f64()).unwrap_or(0.0);
        b.ranged(path, at, Kind::F32Int, 0, hi.max(now as i64));
        for &c in copies {
            b.mirror(path, c);
        }
    };
    if game == 0 {
        amount(&["Status", "Precursor Orbs"], 202, 0, 2000, &[]);
        return;
    }
    amount(&["Status", "Precursor Orbs"], 208, 0, if game == 1 { 286 } else { 600 }, &[0x14, 0x414]);
    amount(&["Status", "Skull Gems"], 218, 0, OPEN, &[0x10, 0x410]);
    amount(&["Status", "Dark Eco"], 211, 0, 100, &[]);
    if game == 2 {
        amount(&["Status", "Light Eco"], 223, 0, 100, &[]);
        return;
    }
    // With the upgrade the game sells, the gun holds twice as much.
    for (i, (gun, most)) in [("Blaster", 200), ("Scatter Gun", 100), ("Vulcan Fury", 200), ("Peace Maker", 10)].into_iter().enumerate() {
        amount(&["Ammo", gun], 216, i + 1, most, &[]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn put(d: &mut [u8], at: usize, bytes: &[u8]) {
        d[at..at + bytes.len()].copy_from_slice(bytes);
    }

    /// A small save of a game, sealed.
    fn sample(key: &str) -> Vec<u8> {
        if super::super::consoles_b::games().iter().any(|g| g.key == key) {
            return super::super::consoles_b::sample(key);
        }
        if super::super::consoles_c::games().iter().any(|g| g.key == key) {
            return super::super::consoles_c::sample(key);
        }
        if super::super::consoles_d::games().iter().any(|g| g.key == key) {
            return super::super::consoles_d::sample(key);
        }
        let mut d = match key {
            "aoc" => vec![0; 0x10_0000],
            "albw" => vec![0; 0x1604],
            "eow" => vec![0; 0x9D70],
            "aw" => vec![0; 479_360],
            "ml1" => vec![0; 75_024],
            "sm3" => vec![0; 0x800C],
            "mkw" => vec![0; 850_928],
            "fe" => vec![0; 0x25B2C],
            "smp" => vec![0; 2_307_520],
            "uo" => vec![0; 0x4E_2410],
            _ => vec![0; [0x1_1800, 0x2_1800, 0x1_F800][usize::from(key.as_bytes()[3] - b'1')]],
        };
        match key {
            "aoc" => d[0] = 0x89,
            "albw" => d[0xD60] = 1,
            "eow" => {
                put(&mut d, 0, &[0x53, 0x34, 1]);
                put(&mut d, 0x160, b"Pl");
            }
            "aw" => put(&mut d, 0, &[&[9][..], &[0; 23], &[0xE8, 7]].concat()),
            "ml1" => d[0] = 10,
            "sm3" => put(&mut d, 8, &[0, 0, 0x80, 0xC, 0, 0, 0, 8]),
            "mkw" => {
                put(&mut d, 0, &[4, 3, 2, 1]);
                for list in [DRIVERS, SEEN, MASK] {
                    put32(&mut d, list - 4, PLACES as u32);
                }
            }
            "smp" => (0x10..0x4C).step_by(4).for_each(|a| put(&mut d, a, &[0, 0, 0x80, 0x3F])),
            "uo" => {
                put(&mut d, 4, b"UCSD");
                put32(&mut d, 0xC, 0x4E_2410);
                put(&mut d, 0xA0, &[8, 0, 0, 0, 1, 0, 0, 0, 5]);
                put(&mut d, 0x2AF40, &[2]);
                put(&mut d, 0x2AF40 + 60, &[1]);
                put32(&mut d, 0x2AF40 + 464, u32::MAX);
            }
            "fe" => {
                put32(&mut d, 4, 23);
                put32(&mut d, 8, 0x25B2C);
                let id = *people().keys().min().unwrap();
                for (i, id) in [id, id].into_iter().enumerate() {
                    put(&mut d, BODY + 0x644 + i * 0x24C + 0x24, &id.to_le_bytes());
                }
                let item = *goods().iter().find(|g| (3..100).contains(&g.1.0)).unwrap().0;
                put(&mut d, BODY, &[&item.to_le_bytes()[..], &[3, 1]].concat());
            }
            _ => {
                d[0] = 1;
                put32(&mut d, 8, MARK);
                let mut at = 0x450;
                for (id, count) in [(202, 0), (208, 0), (218, 0), (211, 0), (223, 0), (216, 4)] {
                    put(&mut d, at + 8, &[count, 0, 0, 0, 4, 0, id, 0]);
                    at += 16 + usize::from(count) * 4;
                }
            }
        }
        let game = games().iter().find(|g| g.key == key).unwrap();
        if let Checksum::Custom(seal) = game.seal {
            seal(&mut d);
        }
        d
    }

    #[test]
    fn every_value_of_every_game_can_be_changed() {
        for game in games() {
            let d = sample(game.key);
            let doc = parse(&d).unwrap_or_else(|| panic!("{}: its sample doesn't open", game.key));
            assert_eq!(doc.kind_name, game.kind, "{}", game.key);
            assert!(doc.to_bytes().unwrap() == d, "{}: an unchanged save", game.key);
            let mut new = doc.clone();
            for (ptr, _) in doc.editable.iter() {
                let value = match doc.view.pointer(&ptr).unwrap() {
                    Value::Bool(b) => Value::Bool(!b),
                    Value::String(now) => doc.choices(&ptr).unwrap().iter().find(|c| *c != now).unwrap().clone().into(),
                    v => (if v.as_f64() == Some(1.0) { 2 } else { 1 }).into(),
                };
                if new.set(&ptr, value).is_err() {
                    new.set(&ptr, 3.into()).or_else(|_| new.set(&ptr, 6.into())).unwrap_or_else(|e| panic!("{} {ptr}: {e}", game.key));
                }
            }
            let again = parse(&new.to_bytes().unwrap()).unwrap_or_else(|| panic!("{}: doesn't open again", game.key));
            for (ptr, _) in doc.editable.iter() {
                let of = |d: &TreeDoc| d.view.pointer(&ptr).map(|v| (v.as_f64(), v.as_str().map(str::to_string), v.as_bool()));
                assert_eq!(of(&again), of(&new), "{} {ptr}", game.key);
                assert_ne!(of(&again), of(&doc), "{} {ptr}", game.key);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for game in games() {
            crate::edit_fuzz::edits_hold(game.key, &sample(game.key), 10);
        }
    }

    #[test]
    fn a_racer_joins_the_end_of_the_list_and_leaves_no_gap() {
        let mut d = sample("mkw");
        for id in [11, 12, 13] {
            own_driver(&mut d, id, true);
        }
        let before = d.clone();
        own_driver(&mut d, 12, false);
        assert_eq!(owned(&d), [11, 13]);
        assert_eq!((d[MASK], d[SEEN + 8]), (3, 0));
        own_driver(&mut d, 13, false);
        own_driver(&mut d, 12, true);
        own_driver(&mut d, 13, true);
        assert!(d == before);
    }

    #[test]
    fn a_new_level_of_unicorn_overlord_brings_its_experience() {
        let mut doc = parse(&sample("uo")).unwrap();
        doc.set("/Characters/Alain/Level", 20.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((le32_or_0(&out, 0x2AF40 + 56), out[0x2AF40 + 60]), (28_000, 20));
    }

    #[test]
    fn a_found_material_of_age_of_calamity_is_shown() {
        let mut d = sample("aoc");
        d[0x2C14E + 10] = 4;
        found(&mut d, &[0x2C14E + 10]);
        assert_eq!((d[0x2C2DD + 5], d[0x2C2DD + 4]), (1, 0));
    }
}
