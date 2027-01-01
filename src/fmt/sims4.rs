//! The Sims 4 saves (`Slot_0000000N.save`): a DBPF 2.1 package whose one resource of type `0x0D`
//! holds the whole save as a protobuf message, packed with RefPack.
//!
//! The package has a 96-byte header (index entry count at 36, index size at 44, index offset at
//! 64) and an index at its end: a flags word (bit 0 type, bit 1 group, bit 2 instance high,
//! bit 3 instance low shared by every entry and written once after it), then per entry the
//! key words that aren't shared, offset, size (bit 31 set), unpacked size, compression (0 none,
//! 0xFFFF RefPack) and a committed word.
//!
//! The save message (field numbers as in the game's own `.proto` files, which community tools
//! such as ts4-save-data-reader ship; read here as facts):
//! - field 5 (repeated) is a household: id (2, fixed 64-bit), name (3), funds (5).
//! - field 6 (repeated) is a Sim: household id (4), first name (5), last name (6), gender (7:
//!   4096 male, 8192 female), age (8: bit flags) and the attributes (30). In the attributes,
//!   the commodity tracker (2) holds the needs, the trait tracker (10) the trait ids (field 1,
//!   packed), the careers (12) one entry per job (career id 1, the level on its track from 0 as
//!   3, the level the game shows as 4) and
//!   the skill tracker (13) one entry per skill. A need or skill entry is a tuning id (1) and its
//!   value as a 32-bit float (2).
//!
//! - the Sim's species (60): 1 for people, other numbers for pets and horses.
//! - the Sim's gameplay data (47) keeps the satisfaction points (field 7).
//! - the save slot (2) holds the gameplay data (8) whose relationship service (13) keeps one
//!   entry (1) per pair of Sims: their ids (1, 2) and the shared data (3), whose tracks (3) are
//!   a track id (1) and value (2, a 32-bit float; friendship 16650, romance 16651).
//!
//! Tuning ids are the game's own fixed ids (the ones the Sims 4 Community Library lists).
//! Skill values are skill points; levels 2 to 10 start at 1,540, 3,700, 7,300, 12,580, 19,780,
//! 29,920, 43,360, 60,460 and 81,580 points (every premade Sim's skill sits on one of them).
//!
//! The editor shows a flat form (`S4F4`) of households, their Sims and each Sim's needs, skills,
//! traits, jobs and satisfaction points, and the relationships. On save, needs, skills and
//! relationship values are written over their 4-byte floats in place (the
//! message keeps its length and every other byte), and changed funds are put back into the
//! protobuf (every length around them is written again). The save is then stored uncompressed
//! in the package; every other resource is copied unchanged.

use super::bytes::{ReadBytes, u32_at};
use super::dbpf::qfs;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const KIND: &str = "The Sims 4 save";
const HEAD: usize = 96;
const SAVE: u32 = 0x0D;
const FLAT: &[u8; 4] = b"S4F4";
/// The relationship tracks the editor offers: friendship and romance (both -100 to 100).
const FRIENDSHIP: u64 = 16650;
const ROMANCE: u64 = 16651;
/// Highest satisfaction points the editor writes.
const MAX_POINTS: u32 = i32::MAX as u32;

/// The species (field 60) of a person; pets and horses have other numbers.
const HUMAN: u64 = 1;

/// Skill points at which levels 1 to 10 start.
const LEVELS: [f32; 10] = [0.0, 1540.0, 3700.0, 7300.0, 12580.0, 19780.0, 29920.0, 43360.0, 60460.0, 81580.0];

/// Needs the editor offers: tuning id and name. They go from -100 to 100.
pub const NEEDS: &[(u64, &str)] = &[
    (16656, tx("Hunger")),
    (16654, tx("Energy")),
    (16652, tx("Bladder")),
    (16657, tx("Hygiene")),
    (16658, tx("Social")),
    (16655, tx("Fun")),
];

/// Skills the editor offers: tuning id, the name the game shows and the highest level.
/// Only the adult skills whose tuning marks them major (10 levels) or minor (5 levels).
pub const SKILLS: &[(u64, &str, u8)] = &[
    (194727, tx("Acting"), 10),
    (174237, tx("Archaeology"), 10),
    (104198, tx("Baking"), 10),
    (16699, tx("Charisma"), 10),
    (16698, tx("Comedy"), 10),
    (16705, tx("Cooking"), 10),
    (121612, tx("DJ Mixing"), 10),
    (231908, tx("Fabrication"), 10),
    (39397, tx("Fishing"), 10),
    (16659, tx("Fitness"), 10),
    (186703, tx("Flower Arranging"), 10),
    (16700, tx("Gardening"), 10),
    (16701, tx("Gourmet Cooking"), 10),
    (16702, tx("Guitar"), 10),
    (16704, tx("Handiness"), 10),
    (101920, tx("Herbalism"), 10),
    (16706, tx("Logic"), 10),
    (16707, tx("Mischief"), 10),
    (16695, tx("Mixology"), 10),
    (16708, tx("Painting"), 10),
    (160504, tx("Parenting"), 10),
    (105774, tx("Photography"), 10),
    (16709, tx("Piano"), 10),
    (149665, tx("Pipe Organ"), 10),
    (16703, tx("Programming"), 10),
    (16710, tx("Rocket Science"), 10),
    (137811, tx("Singing"), 10),
    (161190, tx("Veterinarian"), 10),
    (16712, tx("Video Gaming"), 10),
    (16713, tx("Violin"), 10),
    (117858, tx("Wellness"), 10),
    (16714, tx("Writing"), 10),
    (128145, tx("Dancing"), 5),
    (234806, tx("Juice Fizzing"), 5),
    (174687, tx("Selvadoradian Culture"), 5),
    (192655, tx("Media Production"), 5),
];

/// Skills that are shown (level only) but not offered for editing: their highest level
/// isn't marked in their tuning id lists.
pub const OTHER_SKILLS: &[(u64, &str)] = &[
    (322708, tx("Horse Riding")),
    (239521, tx("Knitting")),
    (259758, tx("Cross-Stitch")),
    (245639, tx("Rock Climbing")),
    (245613, tx("Skiing")),
    (246054, tx("Snowboarding")),
    (217413, tx("Robotics")),
    (221014, tx("Research & Debate")),
    (274197, tx("Entrepreneur")),
    (161220, tx("Pet Training")),
    (158659, tx("Bowling")),
    (315761, tx("Nectar Making")),
];

/// Personality traits shown by name. Hidden traits (gender options, life stage, reward and
/// story traits) aren't listed.
pub const TRAITS: &[(u64, &str)] = &[
    (27419, tx("Active")),
    (252085, tx("Adventurous")),
    (16823, tx("Ambitious")),
    (257365, tx("Animal Enthusiast")),
    (27918, tx("Art Lover")),
    (27916, tx("Bookworm")),
    (16826, tx("Bro")),
    (157978, tx("Cat Lover")),
    (9322, tx("Cheerful")),
    (204492, tx("Child of the Islands")),
    (16830, tx("Childish")),
    (16832, tx("Clumsy")),
    (16850, tx("Creative")),
    (126088, tx("Dance Machine")),
    (157979, tx("Dog Lover")),
    (16848, tx("Erratic")),
    (16836, tx("Evil")),
    (16838, tx("Family-Oriented")),
    (234414, tx("Freegan")),
    (27176, tx("Foodie")),
    (16841, tx("Geek")),
    (27917, tx("Genius")),
    (9332, tx("Gloomy")),
    (16843, tx("Glutton")),
    (27915, tx("Good")),
    (9337, tx("Goofball")),
    (231699, tx("Green Fiend")),
    (16844, tx("Hates Children")),
    (272336, tx("High-Maintenance")),
    (320965, tx("Horse Lover")),
    (16845, tx("Hot-Headed")),
    (124879, tx("Jealous")),
    (131783, tx("Kleptomaniac")),
    (257367, tx("Lactose Intolerant")),
    (9599, tx("Lazy")),
    (9602, tx("Loner")),
    (27914, tx("Loves the Outdoors")),
    (311267, tx("Loyal")),
    (230745, tx("Maker")),
    (27913, tx("Materialistic")),
    (16857, tx("Mean")),
    (9604, tx("Music Lover")),
    (16858, tx("Neat")),
    (16833, tx("Noncommittal")),
    (29571, tx("Outgoing")),
    (284113, tx("Overachiever")),
    (203542, tx("Paranoid")),
    (284112, tx("Party Animal")),
    (9617, tx("Perfectionist")),
    (251970, tx("Proper")),
    (320988, tx("Rancher")),
    (232692, tx("Recycle Disciple")),
    (27454, tx("Romantic")),
    (16824, tx("Self-Assured")),
    (16860, tx("Slob")),
    (9620, tx("Snob")),
    (272629, tx("Socially Awkward")),
    (102336, tx("Squeamish")),
    (132589, tx("Unflirty")),
    (132627, tx("Vegetarian")),
];

/// Careers shown by name (the active jobs; school, part-time and town jobs aren't listed).
pub const CAREERS: &[(u64, &str)] = &[
    (189135, tx("Actor")),
    (12893, tx("Astronaut")),
    (106458, tx("Athlete")),
    (106460, tx("Business")),
    (232767, tx("Civil Designer")),
    (204960, tx("Conservationist")),
    (136115, tx("Critic")),
    (27927, tx("Criminal")),
    (9231, tx("Culinary")),
    (106132, tx("Detective")),
    (107230, tx("Doctor")),
    (219591, tx("Education")),
    (217872, tx("Engineer")),
    (27929, tx("Entertainer")),
    (186159, tx("Gardener")),
    (257934, tx("Interior Decorator")),
    (223298, tx("Law")),
    (202483, tx("Military")),
    (27930, tx("Painter")),
    (135201, tx("Politician")),
    (248315, tx("Salaryperson")),
    (107255, tx("Scientist")),
    (27931, tx("Secret Agent")),
    (135363, tx("Social Media")),
    (193202, tx("Style Influencer")),
    (27932, tx("Tech Guru")),
    (27933, tx("Writer")),
];

/// The highest job level before the career splits into two branches (10 when it has none). A
/// branch goes on from there to level 10. A career that isn't listed is shown only.
const TOP_LEVELS: &[(u64, u8)] = &[
    (189135, 10),
    (12893, 7),
    (106458, 4),
    (106460, 6),
    (204960, 6),
    (27927, 5),
    (9231, 5),
    (106132, 10),
    (107230, 10),
    (219591, 5),
    (27929, 4),
    (27930, 6),
    (248315, 4),
    (107255, 10),
    (27931, 7),
    (135363, 3),
    (193202, 5),
    (27932, 6),
    (27933, 5),
];

/// The levels a job can have on the track it is on, from what the save says: the level on the
/// track (from 0) and the level the game shows.
fn job_range(career: u64, on_track: u64, shown: u64) -> Option<(u8, u8)> {
    let first = shown.checked_sub(on_track)?;
    let top = match first {
        1 => TOP_LEVELS.iter().find(|t| t.0 == career)?.1,
        // The Villain branch of the Secret Agent career is the only one with an eleventh level. Which
        // branch a Sim took isn't known below it.
        2..=10 if career == 27931 && shown == 11 => 11,
        // A branch.
        2..=10 => 10,
        _ => return None,
    };
    (shown <= u64::from(top)).then_some((first as u8, top))
}

fn name_of<T: Copy>(list: &[(u64, &'static str, T)], id: u64) -> Option<(&'static str, T)> {
    list.iter().find(|x| x.0 == id).map(|x| (x.1, x.2))
}

fn name2(list: &[(u64, &'static str)], id: u64) -> Option<&'static str> {
    list.iter().find(|x| x.0 == id).map(|x| x.1)
}

/// Pairs of traits the game never gives one Sim together.
const TRAIT_CONFLICTS: &[(u64, u64)] = &[
    (27915, 16836),  // Good, Evil
    (16858, 16860),  // Neat, Slob
    (9322, 9332),    // Cheerful, Gloomy
    (27419, 9599),   // Active, Lazy
    (29571, 9602),   // Outgoing, Loner
    (16838, 16844),  // Family-Oriented, Hates Children
    (27454, 132589), // Romantic, Unflirty
];

/// A trait a Sim has already, or one that rules out another of theirs, is refused when it is picked.
#[derive(Debug)]
struct TraitsApart;

impl crate::tree::Rules for TraitsApart {
    fn derived(&self, _ptr: &str, _view: &Value) -> Vec<(String, Value)> {
        vec![]
    }
    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        let Some((all, one)) = ptr.rsplit_once('/').filter(|(all, _)| all.ends_with("/Traits")) else { return Ok(()) };
        let id = |v: &Value| v.as_str().and_then(|n| TRAITS.iter().find(|t| t.1 == n)).map(|t| t.0);
        let (Some(new), Some(all)) = (id(v), view.pointer(all).and_then(Value::as_object)) else { return Ok(()) };
        for other in all.iter().filter(|(k, _)| *k != one).filter_map(|(_, v)| id(v)) {
            if other == new {
                return Err(crate::i18n::tx("a Sim can't have the same trait twice").into());
            }
            if TRAIT_CONFLICTS.iter().any(|&(a, b)| (a, b) == (new, other) || (b, a) == (new, other)) {
                return Err(crate::i18n::tx("two of the traits rule each other out").into());
            }
        }
        Ok(())
    }
}

/// Teens, young adults, adults and elders: the ages whose personality traits can be swapped
/// (children and younger have traits of their own).
fn trait_age(age: u32) -> bool {
    matches!(age, 8 | 16 | 32 | 64)
}

/// Why a Sim's new trait list can't be saved, if it can't: every changed trait must be a
/// personality trait swapped for another, with no trait twice and no pair the game forbids.
fn trait_problem(age: u32, was: &[u64], now: &[u64]) -> Option<&'static str> {
    if was.len() != now.len() {
        return Some("traits can't be added or removed");
    }
    if !trait_age(age) {
        return Some("only a teen's or grown-up's traits can be changed");
    }
    let personal = |t: &u64| TRAITS.iter().any(|x| x.0 == *t);
    if was.iter().zip(now).any(|(a, b)| a != b && !(personal(a) && personal(b))) {
        return Some("only personality traits can be swapped");
    }
    if now.iter().enumerate().any(|(i, t)| now[..i].contains(t)) {
        return Some("a Sim can't have the same trait twice");
    }
    let new = |t: &u64| now.contains(t) && !was.contains(t);
    if TRAIT_CONFLICTS.iter().any(|(a, b)| now.contains(a) && now.contains(b) && (new(a) || new(b))) {
        return Some("two of the traits rule each other out");
    }
    None
}

/// The save message with the trait list of each Sim in `changed` (its index among the Sims,
/// its new trait ids) written again, and every length around it.
fn put_traits(body: &[u8], changed: &HashMap<usize, Vec<u64>>) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(body.len() + 64);
    let mut k = 0;
    for f in &fields(body)? {
        let sim = if f.num == 6 && f.wire == 2 { fields(f.bytes) } else { None };
        let Some(sf) = sim else {
            encode(f.num, f.wire, f.varint, f.bytes, &mut out);
            continue;
        };
        let new = changed.get(&k);
        k += 1;
        let Some(new) = new else {
            encode(f.num, f.wire, f.varint, f.bytes, &mut out);
            continue;
        };
        let mut packed = vec![];
        for &t in new {
            put_varint(&mut packed, t);
        }
        let mut sim_out = vec![];
        let mut done = false;
        for x in &sf {
            if !(x.num == 30 && x.wire == 2) {
                encode(x.num, x.wire, x.varint, x.bytes, &mut sim_out);
                continue;
            }
            let mut attrs = vec![];
            for a in &fields(x.bytes)? {
                if !(a.num == 10 && a.wire == 2) || done {
                    encode(a.num, a.wire, a.varint, a.bytes, &mut attrs);
                    continue;
                }
                let mut tracker = vec![];
                let mut put = false;
                for t in &fields(a.bytes)? {
                    if t.num != 1 {
                        encode(t.num, t.wire, t.varint, t.bytes, &mut tracker);
                    } else if !put {
                        encode(1, 2, 0, &packed, &mut tracker);
                        put = true;
                    }
                }
                if !put {
                    return None;
                }
                encode(10, 2, 0, &tracker, &mut attrs);
                done = true;
            }
            encode(30, 2, 0, &attrs, &mut sim_out);
        }
        if !done {
            return None;
        }
        encode(6, 2, 0, &sim_out, &mut out);
    }
    Some(out)
}

/// The save message with skills added to or, at level 0, taken from each Sim in `learnt` (its index
/// among the Sims, then skill ids and levels). An entry is only the id and the points, as the game
/// writes them.
fn put_skills(body: &[u8], learnt: &HashMap<usize, Vec<(u64, u8)>>) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(body.len() + 1024);
    let mut k = 0;
    for f in &fields(body)? {
        let sim = if f.num == 6 && f.wire == 2 { fields(f.bytes) } else { None };
        let new = sim.is_some().then(|| learnt.get(&k)).flatten();
        k += usize::from(sim.is_some());
        let (Some(sf), Some(new)) = (sim, new) else {
            encode(f.num, f.wire, f.varint, f.bytes, &mut out);
            continue;
        };
        let mut added = vec![];
        for &(id, level) in new.iter().filter(|n| n.1 > 0) {
            let mut e = vec![];
            encode(1, 0, id, &[], &mut e);
            encode(2, 5, 0, &LEVELS.get(usize::from(level).checked_sub(1)?)?.to_le_bytes(), &mut e);
            encode(1, 2, 0, &e, &mut added);
        }
        let mut sim_out = vec![];
        let mut done = false;
        for x in &sf {
            if x.num != 30 || x.wire != 2 || done {
                encode(x.num, x.wire, x.varint, x.bytes, &mut sim_out);
                continue;
            }
            let mut attrs = vec![];
            for a in &fields(x.bytes)? {
                // A Sim without any skill has no tracker: it goes where the field order puts it.
                if !done && a.num > 13 && !added.is_empty() {
                    encode(13, 2, 0, &added, &mut attrs);
                    done = true;
                }
                if !done && a.num == 13 && a.wire == 2 {
                    let mut kept = vec![];
                    for e in &fields(a.bytes)? {
                        let id = fields(e.bytes).and_then(|f| get(&f, 1).map(|i| i.varint));
                        if e.num != 1 || !new.iter().any(|n| n.1 == 0 && Some(n.0) == id) {
                            encode(e.num, e.wire, e.varint, e.bytes, &mut kept);
                        }
                    }
                    encode(13, 2, 0, &[kept, added.clone()].concat(), &mut attrs);
                    done = true;
                } else {
                    encode(a.num, a.wire, a.varint, a.bytes, &mut attrs);
                }
            }
            if !done {
                encode(13, 2, 0, &added, &mut attrs);
                done = true;
            }
            encode(30, 2, 0, &attrs, &mut sim_out);
        }
        if !done {
            return None;
        }
        encode(6, 2, 0, &sim_out, &mut out);
    }
    Some(out)
}

/// The level a skill is at with `points` (1 to 10).
pub fn level(points: f32) -> u8 {
    LEVELS.iter().filter(|&&t| points >= t).count().max(1) as u8
}

struct Entry {
    at: usize,
    ty: u32,
    offset: usize,
    size: usize,
    mem: usize,
    comp: u16,
}

/// The index: its entries, its offset and the length of one entry.
fn index(d: &[u8]) -> Option<(Vec<Entry>, usize, usize)> {
    if d.len() < HEAD || &d[..4] != b"DBPF" || u32_at(d, 4)? != 2 || u32_at(d, 8)? != 1 {
        return None;
    }
    let (n, size, off) = (u32_at(d, 36)? as usize, u32_at(d, 44)? as usize, u32_at(d, 64)? as usize);
    let flags = u32_at(d, off)?;
    if flags > 0xF || off.checked_add(size)? > d.len() {
        return None;
    }
    let shared = flags.count_ones() as usize;
    let own = 4 - shared;
    let per = own * 4 + 16;
    if size != 4 + shared * 4 + per.checked_mul(n)? {
        return None;
    }
    let shared_ty = if flags & 1 != 0 { Some(u32_at(d, off + 4)?) } else { None };
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let b = off + 4 + shared * 4 + per * i;
        let w = b + own * 4;
        let e = Entry {
            at: b,
            ty: match shared_ty {
                Some(t) => t,
                None => u32_at(d, b)?,
            },
            offset: u32_at(d, w)? as usize,
            size: (u32_at(d, w + 4)? & 0x7FFF_FFFF) as usize,
            mem: u32_at(d, w + 8)? as usize,
            comp: u16::from_le_bytes(d.get(w + 12..w + 14)?.try_into().ok()?),
        };
        if e.offset.checked_add(e.size)? > d.len() {
            return None;
        }
        out.push(e);
    }
    Some((out, off, per))
}

fn save_bytes(d: &[u8], e: &Entry) -> Option<Vec<u8>> {
    let raw = d.get(e.offset..e.offset.checked_add(e.size)?)?;
    match e.comp {
        0 => Some(raw.to_vec()),
        0xFFFF => qfs(raw),
        _ => None,
    }
}

// ---- protobuf helpers

fn varint(b: &[u8], p: &mut usize) -> Option<u64> {
    let (mut r, mut s) = (0u64, 0);
    loop {
        let c = *b.get(*p)?;
        *p += 1;
        r |= ((c & 0x7F) as u64).checked_shl(s)?;
        if c < 0x80 {
            return Some(r);
        }
        s += 7;
        if s > 63 {
            return None;
        }
    }
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8 & 0x7F) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

/// One protobuf field: number, wire type, the value (varint, or the fixed bytes or payload,
/// which start at `at` in the parsed buffer).
struct Field<'a> {
    num: u32,
    wire: u8,
    varint: u64,
    bytes: &'a [u8],
    at: usize,
}

fn fields(b: &[u8]) -> Option<Vec<Field<'_>>> {
    let mut p = 0;
    let mut out = vec![];
    while p < b.len() {
        let k = varint(b, &mut p)?;
        let (num, wire) = ((k >> 3) as u32, (k & 7) as u8);
        let mut f = Field { num, wire, varint: 0, bytes: &[], at: p };
        match wire {
            0 => f.varint = varint(b, &mut p)?,
            1 | 5 => {
                let n = if wire == 1 { 8 } else { 4 };
                f.bytes = b.get(p..p + n)?;
                p += n;
            }
            2 => {
                let l = varint(b, &mut p)? as usize;
                f.at = p;
                f.bytes = b.get(p..p.checked_add(l)?)?;
                p += l;
            }
            _ => return None,
        }
        out.push(f);
    }
    Some(out)
}

fn encode(num: u32, wire: u8, varint: u64, bytes: &[u8], out: &mut Vec<u8>) {
    put_varint(out, (num as u64) << 3 | wire as u64);
    match wire {
        0 => put_varint(out, varint),
        2 => {
            put_varint(out, bytes.len() as u64);
            out.extend(bytes);
        }
        _ => out.extend(bytes),
    }
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn get<'a, 'b>(fs: &'b [Field<'a>], n: u32) -> Option<&'b Field<'a>> {
    fs.iter().find(|f| f.num == n)
}

// ---- where things are in the save message

/// A float in the save message: its tuning id and where its four bytes are.
struct Spot {
    id: u64,
    at: usize,
    value: f32,
}

/// A job in the save message.
struct JobAt {
    id: u64,
    level: u32,
    /// The levels it can be set to and the offsets of the two level bytes (on the track, shown).
    range: Option<((u8, u8), [usize; 2])>,
}

#[derive(Default)]
struct SimAt {
    id: u64,
    household: [u8; 8],
    age: u32,
    gender: u32,
    first: Vec<u8>,
    last: Vec<u8>,
    needs: Vec<Spot>,
    skills: Vec<Spot>,
    traits: Vec<u64>,
    careers: Vec<JobAt>,
    /// Satisfaction points (gameplay data, field 7), when the save has them.
    points: Option<u32>,
    /// A human teen or older with an attributes message: can take skills it doesn't have yet.
    learns: bool,
}

/// The `(id, value)` entries of a tracker message (field 1 repeated), with the value's offset.
fn spots(b: &[u8], base: usize, keep: impl Fn(u64) -> bool) -> Vec<Spot> {
    spots_in(b, base, 1, keep)
}

/// Like `spots`, for entries kept in field `num`.
fn spots_in(b: &[u8], base: usize, num: u32, keep: impl Fn(u64) -> bool) -> Vec<Spot> {
    let mut out = vec![];
    let Some(list) = fields(b) else { return out };
    for e in list.iter().filter(|f| f.num == num && f.wire == 2) {
        let Some(fs) = fields(e.bytes) else { continue };
        let (Some(id), Some(v)) = (get(&fs, 1), get(&fs, 2)) else { continue };
        if id.wire != 0 || v.wire != 5 || !keep(id.varint) {
            continue;
        }
        let value = f32::from_le_bytes(v.bytes.try_into().unwrap_or([0; 4]));
        if value.is_finite() {
            out.push(Spot { id: id.varint, at: base + e.at + v.at, value });
        }
    }
    out
}

fn sim_at(b: &[u8], base: usize) -> Option<SimAt> {
    let fs = fields(b)?;
    let mut s = SimAt {
        id: get(&fs, 1).filter(|f| f.wire == 1).and_then(|f| f.bytes.try_into().ok()).map_or(0, u64::from_le_bytes),
        points: get(&fs, 47)
            .filter(|f| f.wire == 2)
            .and_then(|g| fields(g.bytes)?.iter().find(|f| f.num == 7 && f.wire == 0).map(|f| f.varint.min(u32::MAX as u64) as u32)),
        household: get(&fs, 4).and_then(|f| f.bytes.try_into().ok()).unwrap_or([0; 8]),
        age: get(&fs, 8).map_or(0, |f| f.varint as u32),
        gender: get(&fs, 7).map_or(0, |f| f.varint as u32),
        first: get(&fs, 5).map_or(vec![], |f| f.bytes.to_vec()),
        last: get(&fs, 6).map_or(vec![], |f| f.bytes.to_vec()),
        ..Default::default()
    };
    let Some(a) = fs.iter().find(|f| f.num == 30 && f.wire == 2) else { return Some(s) };
    s.learns = trait_age(s.age) && get(&fs, 60).is_some_and(|f| f.wire == 0 && f.varint == HUMAN);
    let abase = base + a.at;
    let mut seen = false;
    for t in fields(a.bytes).unwrap_or_default() {
        if t.wire != 2 {
            continue;
        }
        match t.num {
            2 => s.needs = spots(t.bytes, abase + t.at, |id| NEEDS.iter().any(|n| n.0 == id)),
            13 => {
                // Skills are added only to one list of entries that all read as skills.
                s.learns &= !std::mem::replace(&mut seen, true);
                s.skills = spots(t.bytes, abase + t.at, |_| true);
                let ids: HashSet<u64> = s.skills.iter().map(|k| k.id).collect();
                s.learns &= fields(t.bytes).is_some_and(|e| e.len() == ids.len());
            }
            10 => {
                for f in fields(t.bytes).unwrap_or_default().iter().filter(|f| f.num == 1) {
                    match f.wire {
                        2 => {
                            let mut p = 0;
                            while p < f.bytes.len() {
                                let Some(x) = varint(f.bytes, &mut p) else { break };
                                s.traits.push(x);
                            }
                        }
                        0 => s.traits.push(f.varint),
                        _ => {}
                    }
                }
            }
            12 => {
                let base = abase + t.at;
                for c in fields(t.bytes).unwrap_or_default().iter().filter(|f| f.num == 1 && f.wire == 2) {
                    let cf = fields(c.bytes).unwrap_or_default();
                    if let Some(id) = get(&cf, 1) {
                        let level = get(&cf, 4).map_or(0, |f| f.varint as u32);
                        let range = match (get(&cf, 3), get(&cf, 4)) {
                            (Some(t), Some(l)) if t.wire == 0 && l.wire == 0 && t.varint < 0x80 && l.varint < 0x80 => {
                                job_range(id.varint, t.varint, l.varint).map(|r| (r, [t.at, l.at].map(|p| base + c.at + p)))
                            }
                            _ => None,
                        };
                        s.careers.push(JobAt { id: id.varint, level, range });
                    }
                }
            }
            _ => {}
        }
    }
    Some(s)
}

fn sims_at(body: &[u8]) -> Option<Vec<SimAt>> {
    let top = fields(body)?;
    Some(top.iter().filter(|f| f.num == 6 && f.wire == 2).filter_map(|f| sim_at(f.bytes, f.at)).collect())
}

/// A relationship between two Sims: their ids and the friendship and romance values (each
/// relationship is kept once, for both Sims).
struct RelAt {
    a: u64,
    b: u64,
    friend: Option<Spot>,
    romance: Option<Spot>,
}

/// The save slot's relationships (save slot 2, gameplay data 8, relationship service 13, one
/// entry 1 each: Sim ids 1 and 2, the shared data 3 whose tracks 3 are a track id and value).
fn rels_at(body: &[u8]) -> Vec<RelAt> {
    let mut out = vec![];
    fn find(b: &[u8], n: u32) -> Option<(usize, &[u8])> {
        fields(b)?.iter().find(|f| f.num == n && f.wire == 2).map(|f| (f.at, f.bytes))
    }
    let Some((sa, slot)) = find(body, 2) else { return out };
    let Some((ga, gp)) = find(slot, 8) else { return out };
    let Some((ra, svc)) = find(gp, 13) else { return out };
    let base = sa + ga + ra;
    for r in fields(svc).unwrap_or_default().iter().filter(|f| f.num == 1 && f.wire == 2) {
        let Some(rf) = fields(r.bytes) else { continue };
        let (Some(a), Some(b)) = (get(&rf, 1).filter(|f| f.wire == 0), get(&rf, 2).filter(|f| f.wire == 0)) else { continue };
        let Some(bi) = get(&rf, 3).filter(|f| f.wire == 2) else { continue };
        let at = base + r.at + bi.at;
        let mut tracks = spots_in(bi.bytes, at, 3, |id| id == FRIENDSHIP || id == ROMANCE);
        let mut take = |id: u64| tracks.iter().position(|t| t.id == id).map(|i| tracks.remove(i));
        let (friend, romance) = (take(FRIENDSHIP), take(ROMANCE));
        if friend.is_some() || romance.is_some() {
            out.push(RelAt { a: a.varint, b: b.varint, friend, romance });
        }
    }
    out
}

/// `b` with the varint at the field path `path` set to `v`, and every length around it written
/// again; None when the path isn't there.
fn set_varint(b: &[u8], path: &[u32], v: u64) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(b.len() + 8);
    let mut done = false;
    for f in &fields(b)? {
        if !done && f.num == path[0] {
            if path.len() == 1 && f.wire == 0 {
                encode(f.num, 0, v, &[], &mut out);
                done = true;
                continue;
            }
            if path.len() > 1 && f.wire == 2 {
                encode(f.num, 2, 0, &set_varint(f.bytes, &path[1..], v)?, &mut out);
                done = true;
                continue;
            }
        }
        encode(f.num, f.wire, f.varint, f.bytes, &mut out);
    }
    done.then_some(out)
}

// ---- the flat form

pub fn looks_package(d: &[u8]) -> bool {
    index(d).is_some_and(|(es, _, _)| es.iter().any(|e| e.ty == SAVE && e.mem > 1000))
}

fn put_str(out: &mut Vec<u8>, t: &[u8]) {
    let t = &t[..t.len().min(u16::MAX as usize)];
    out.extend((t.len() as u16).to_le_bytes());
    out.extend(t);
}

fn body_of(d: &[u8]) -> Option<Vec<u8>> {
    let (es, _, _) = index(d)?;
    save_bytes(d, es.iter().find(|e| e.ty == SAVE)?)
}

pub fn flatten(d: &[u8]) -> Option<Vec<u8>> {
    flat_of(&body_of(d)?)
}

fn flat_of(body: &[u8]) -> Option<Vec<u8>> {
    let top = fields(body)?;
    let mut out = FLAT.to_vec();
    let hh: Vec<Vec<Field>> = top.iter().filter(|f| f.num == 5 && f.wire == 2).filter_map(|f| fields(f.bytes)).collect();
    out.extend((hh.len() as u32).to_le_bytes());
    for h in &hh {
        out.extend((get(h, 5).map_or(0, |f| f.varint).min(u32::MAX as u64) as u32).to_le_bytes());
        out.extend(get(h, 2).filter(|f| f.bytes.len() == 8).map_or(&[0u8; 8][..], |f| f.bytes));
        put_str(&mut out, get(h, 3).map_or(&[][..], |f| f.bytes));
    }
    let sims = sims_at(body)?;
    out.extend((sims.len() as u32).to_le_bytes());
    for s in &sims {
        out.extend(s.household);
        out.extend(s.age.to_le_bytes());
        out.extend(s.gender.to_le_bytes());
        put_str(&mut out, &s.first);
        put_str(&mut out, &s.last);
        out.extend((s.needs.len() as u16).to_le_bytes());
        for n in &s.needs {
            out.extend(n.id.to_le_bytes());
            out.extend(n.value.to_le_bytes());
        }
        // After the skills the Sim has, those it could learn, at level 0.
        let new: Vec<u64> = SKILLS.iter().map(|k| k.0).filter(|id| s.learns && s.skills.iter().all(|k| k.id != *id)).collect();
        out.extend(((s.skills.len() + new.len()) as u16).to_le_bytes());
        for k in &s.skills {
            out.extend(k.id.to_le_bytes());
            out.extend(k.value.to_le_bytes());
            out.push(level(k.value));
        }
        for id in new {
            out.extend(id.to_le_bytes());
            out.extend([0; 5]);
        }
        out.extend((s.traits.len() as u16).to_le_bytes());
        for t in &s.traits {
            out.extend(t.to_le_bytes());
        }
        out.extend((s.careers.len() as u16).to_le_bytes());
        for c in &s.careers {
            out.extend(c.id.to_le_bytes());
            out.extend(c.level.to_le_bytes());
            let (lo, hi) = c.range.map_or((0, 0), |r| r.0);
            out.extend([lo, hi]);
        }
        out.extend(s.id.to_le_bytes());
        out.push(s.points.is_some() as u8);
        out.extend(s.points.unwrap_or(0).to_le_bytes());
    }
    let rels = rels_at(body);
    out.extend((rels.len() as u32).to_le_bytes());
    for r in &rels {
        out.extend(r.a.to_le_bytes());
        out.extend(r.b.to_le_bytes());
        for t in [&r.friend, &r.romance] {
            out.push(t.is_some() as u8);
            out.extend(t.as_ref().map_or(0.0, |t| t.value).to_le_bytes());
        }
    }
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(FLAT) && d.len() >= 12
}

/// The flat form read back: offsets of each editable value.
struct FlatHouse {
    money_at: usize,
    id: u64,
    name: String,
}

struct FlatSim {
    household: u64,
    age: u32,
    gender: u32,
    first: String,
    last: String,
    /// (id, offset of the f32 value)
    needs: Vec<(u64, usize)>,
    /// (id, offset of the f32 points, offset of the u8 level)
    skills: Vec<(u64, usize, usize)>,
    /// (id, offset of the u64 id)
    traits: Vec<(u64, usize)>,
    careers: Vec<FlatJob>,
    id: u64,
    /// Offset of the u32 satisfaction points, when the save has them.
    points: Option<usize>,
}

struct FlatJob {
    id: u64,
    /// Offset of the u32 level.
    level_at: usize,
    level: u32,
    /// The levels it can be set to (0 to 0: shown only).
    range: (u8, u8),
}

struct FlatRel {
    a: u64,
    b: u64,
    /// Offsets of the f32 friendship and romance values the save has.
    friend: Option<usize>,
    romance: Option<usize>,
}

struct Reader<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> ReadBytes<'a> for Reader<'a> {
    fn place(&mut self) -> (&'a [u8], &mut usize) {
        (self.d, &mut self.p)
    }
}

impl Reader<'_> {
    fn u16(&mut self) -> Option<usize> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?) as usize)
    }
    fn str(&mut self) -> Option<String> {
        let n = self.u16()?;
        Some(text(self.take(n)?))
    }
}

fn read_flat(d: &[u8]) -> Option<(Vec<FlatHouse>, Vec<FlatSim>, Vec<FlatRel>)> {
    if !looks(d) {
        return None;
    }
    let mut r = Reader { d, p: 4 };
    let nh = r.u32()? as usize;
    let mut hs = Vec::with_capacity(nh.min(1 << 16));
    for _ in 0..nh {
        let money_at = r.p;
        r.u32()?;
        let id = r.u64()?;
        hs.push(FlatHouse { money_at, id, name: r.str()? });
    }
    let ns = r.u32()? as usize;
    let mut ss = Vec::with_capacity(ns.min(1 << 16));
    for _ in 0..ns {
        let household = r.u64()?;
        let (age, gender) = (r.u32()?, r.u32()?);
        let (first, last) = (r.str()?, r.str()?);
        let mut s = FlatSim { household, age, gender, first, last, needs: vec![], skills: vec![], traits: vec![], careers: vec![], id: 0, points: None };
        for _ in 0..r.u16()? {
            let id = r.u64()?;
            s.needs.push((id, r.p));
            r.u32()?;
        }
        for _ in 0..r.u16()? {
            let id = r.u64()?;
            let at = r.p;
            r.u32()?;
            s.skills.push((id, at, r.p));
            r.take(1)?;
        }
        for _ in 0..r.u16()? {
            let at = r.p;
            s.traits.push((r.u64()?, at));
        }
        for _ in 0..r.u16()? {
            let (id, level_at) = (r.u64()?, r.p);
            let level = r.u32()?;
            let ends = r.take(2)?;
            s.careers.push(FlatJob { id, level_at, level, range: (ends[0], ends[1]) });
        }
        s.id = r.u64()?;
        let has = r.take(1)?[0] != 0;
        s.points = has.then_some(r.p);
        r.u32()?;
        ss.push(s);
    }
    let nr = r.u32()? as usize;
    let mut rs = Vec::with_capacity(nr.min(1 << 16));
    for _ in 0..nr {
        let (a, b) = (r.u64()?, r.u64()?);
        let mut track = || -> Option<Option<usize>> {
            let has = r.take(1)?[0] != 0;
            let at = r.p;
            r.u32()?;
            Some(has.then_some(at))
        };
        let (friend, romance) = (track()?, track()?);
        rs.push(FlatRel { a, b, friend, romance });
    }
    (r.p == d.len()).then_some((hs, ss, rs))
}

fn age(v: u32) -> &'static str {
    match v {
        1 => tx("Baby"),
        2 => tx("Toddler"),
        4 => tx("Child"),
        8 => tx("Teen"),
        16 => tx("Young adult"),
        32 => tx("Adult"),
        64 => tx("Elder"),
        128 => tx("Infant"),
        _ => tx("Unknown age"),
    }
}

/// Labels made unique by adding a number to repeats.
fn unique(used: &mut HashSet<String>, label: String, n: usize) -> String {
    if used.insert(label.clone()) {
        return label;
    }
    let mut n = n;
    loop {
        let l = format!("{label} ({n})");
        if used.insert(l.clone()) {
            return l;
        }
        n += 1;
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (hs, ss, rs) = read_flat(d).ok_or(problem!(Damaged, "damaged Sims 4 data"))?;
    let f32_at = |o: usize| f32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    let mut by_house: HashMap<u64, Vec<&FlatSim>> = HashMap::new();
    for s in &ss {
        by_house.entry(s.household).or_default().push(s);
    }
    let mut b = Builder::new(d);
    let mut used = HashSet::new();
    let mut trait_options: Vec<(String, u64)> = TRAITS.iter().map(|&(id, n)| (n.to_string(), id)).collect();
    trait_options.sort();
    // Every listed Sim's place in the tree (household and Sim labels), by Sim id.
    let mut shown: Vec<(String, Vec<(String, &FlatSim)>, usize)> = vec![];
    for (i, h) in hs.iter().enumerate() {
        let label = unique(&mut used, if h.name.is_empty() { format!("Household {}", i + 1) } else { h.name.clone() }, i + 1);
        let mut names = HashSet::new();
        let sims = by_house.get(&h.id).map_or(&[][..], |v| v.as_slice()).iter().enumerate().map(|(n, s)| {
            let who = format!("{} {}", s.first, s.last).trim().to_string();
            (unique(&mut names, if who.is_empty() { format!("Sim {}", n + 1) } else { who }, n + 1), *s)
        });
        shown.push((label, sims.collect(), h.money_at));
    }
    let place: HashMap<u64, (&str, &str)> =
        shown.iter().flat_map(|(h, sims, _)| sims.iter().filter(|(_, s)| s.id != 0).map(move |(n, s)| (s.id, (h.as_str(), n.as_str())))).collect();
    let full_name: HashMap<u64, String> = ss.iter().map(|s| (s.id, format!("{} {}", s.first, s.last).trim().to_string())).collect();
    for (label, sims, money_at) in &shown {
        b.ranged(&["Households", label, "Funds"], *money_at, Kind::U32, 0, OPEN);
        for (who, s) in sims {
            let base = ["Households", label.as_str(), "Sims", who.as_str()];
            fn at<'a>(base: &[&'a str], k: &'a str) -> Vec<&'a str> {
                base.iter().copied().chain([k]).collect()
            }
            b.info(&at(&base, "Age"), age(s.age));
            match s.gender {
                4096 => b.info(&at(&base, "Gender"), tx("Male")),
                8192 => b.info(&at(&base, "Gender"), tx("Female")),
                _ => {}
            }
            if trait_age(s.age) {
                let mut n = 0;
                for &(t, o) in &s.traits {
                    if name2(TRAITS, t).is_some() {
                        n += 1;
                        let k = format!("Trait {n}");
                        b.pick(&[&base[..], &["Traits", &k]].concat(), o, Kind::U64, &trait_options);
                    }
                }
            } else {
                let traits: Vec<&str> = s.traits.iter().filter_map(|&(t, _)| name2(TRAITS, t)).collect();
                if !traits.is_empty() {
                    b.info(&at(&base, "Traits"), traits.join(", "));
                }
            }
            let mut jobs = vec![];
            for c in &s.careers {
                match (name2(CAREERS, c.id), c.range) {
                    (Some(n), (0, 0)) => jobs.push(format!("{n}|{}", c.level)),
                    (Some(n), (lo, hi)) => {
                        b.ranged(&[&base[..], &["Job level", n]].concat(), c.level_at, Kind::U32, lo.into(), hi.into());
                    }
                    (None, _) => {}
                }
            }
            if !jobs.is_empty() {
                b.info(&at(&base, "Careers"), jobs.join(", "));
            }
            for &(id, o) in &s.needs {
                if let Some(name) = name2(NEEDS, id) {
                    b.ranged(&[&base[..], &["Needs", name]].concat(), o, Kind::F32Int, -100, 100);
                }
            }
            let mut other = vec![];
            // A Sim that can learn has every skill in its list, those it doesn't have at level 0.
            let learns = SKILLS.iter().all(|k| s.skills.iter().any(|x| x.0 == k.0));
            for &(id, p, l) in &s.skills {
                if let Some((name, max)) = name_of(SKILLS, id) {
                    b.ranged(&[&base[..], &["Skills", name]].concat(), l, Kind::U8, i64::from(!learns), max.into());
                } else if let Some(name) = name2(OTHER_SKILLS, id) {
                    other.push(format!("{name}|{}", level(f32_at(p))));
                }
            }
            if !other.is_empty() {
                b.info(&at(&base, "Other skills"), other.join(", "));
            }
            if let Some(o) = s.points {
                b.ranged(&at(&base, "Satisfaction points"), o, Kind::U32, 0, MAX_POINTS as i64);
            }
        }
    }
    // Relationships, under both Sims: one value shown twice, so a change under one shows under both.
    let mut rel_names: HashMap<u64, HashSet<String>> = HashMap::new();
    for r in &rs {
        let mut first: Option<Vec<String>> = None;
        for (me, other) in [(r.a, r.b), (r.b, r.a)] {
            let Some(&(h, who)) = place.get(&me) else { continue };
            let name = full_name.get(&other).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| tx("Unknown Sim").to_string());
            let names = rel_names.entry(me).or_default();
            let n = names.len() + 1;
            let name = unique(names, name, n);
            let here: Vec<String> = ["Households", h, "Sims", who, "Relationships", &name].iter().map(|s| s.to_string()).collect();
            for (t, track) in [(r.friend, "Friendship"), (r.romance, "Romance")] {
                let Some(o) = t else { continue };
                let to: Vec<&str> = here.iter().map(String::as_str).chain([track]).collect();
                match &first {
                    Some(f) => {
                        let from: Vec<&str> = f.iter().map(String::as_str).chain([track]).collect();
                        b.alias(&from, &to);
                    }
                    None => {
                        b.ranged(&to, o, Kind::F32Int, -100, 100);
                    }
                }
            }
            first.get_or_insert(here);
        }
    }
    let mut doc = b.finish(KIND, Checksum::None);
    doc.rule(Arc::new(TraitsApart));
    Ok(doc.with_note(tx("Household funds, needs and skill levels are saved back into the game data, which is stored uncompressed in the package (it gets bigger). Close the game first. A teen's or grown-up's personality traits can be swapped for others (pick only traits from packs you have). Satisfaction points and each pair's friendship and romance are saved back too.")))
}

/// Skill level of `max` for the skill `name` (an English name from `SKILLS`).
pub fn skill_max(name: &str) -> u8 {
    SKILLS.iter().find(|s| s.1 == name).map_or(10, |s| s.2)
}

pub fn rebuild(original: &[u8], flat: &[u8]) -> Result<Vec<u8>, String> {
    let (es, ioff, per) = index(original).ok_or("the package changed")?;
    let e = es.iter().find(|e| e.ty == SAVE).ok_or(problem!(Missing, "the save data is missing"))?;
    let mut body = save_bytes(original, e).ok_or(problem!(Damaged, "the save data can't be read"))?;
    let old = flat_of(&body).ok_or(problem!(Damaged, "the save data can't be read"))?;
    if old == flat {
        return Ok(original.to_vec());
    }
    let damaged = || "the save data is damaged".to_string();
    let (oh, os, or) = read_flat(&old).ok_or_else(damaged)?;
    let (nh, ns, nr) = read_flat(flat).ok_or_else(damaged)?;
    if oh.len() != nh.len() || os.len() != ns.len() || or.len() != nr.len() {
        return Err(problem!(CantAdd, "households and Sims can't be added or removed").into());
    }
    let sims = sims_at(&body).ok_or_else(damaged)?;
    let u32_of = |d: &[u8], o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    // Needs and skills: the four bytes of each changed value, in place.
    for ((a, b), at) in os.iter().zip(&ns).zip(&sims) {
        if a.needs.len() != b.needs.len() || a.skills.len() != b.skills.len() || a.needs.len() != at.needs.len() || a.skills.len() < at.skills.len() {
            return Err(damaged());
        }
        for ((x, y), spot) in a.needs.iter().zip(&b.needs).zip(&at.needs) {
            let v = u32_of(flat, y.1);
            if v != u32_of(&old, x.1) {
                let f = f32::from_bits(v);
                if !f.is_finite() {
                    return Err(damaged());
                }
                body[spot.at..spot.at + 4].copy_from_slice(&f.clamp(-100.0, 100.0).to_le_bytes());
            }
        }
        for ((x, y), spot) in a.skills.iter().zip(&b.skills).zip(&at.skills) {
            let (was, now) = (old[x.2], flat[y.2]);
            if was != now && (1..=10).contains(&now) {
                body[spot.at..spot.at + 4].copy_from_slice(&LEVELS[now as usize - 1].to_le_bytes());
            }
        }
    }
    // Jobs: the level on the track and the level shown, a byte each, move together.
    for ((a, b), at) in os.iter().zip(&ns).zip(&sims) {
        if a.careers.len() != b.careers.len() || a.careers.len() != at.careers.len() {
            return Err(damaged());
        }
        for ((x, y), job) in a.careers.iter().zip(&b.careers).zip(&at.careers) {
            if x.level == y.level {
                continue;
            }
            let ((lo, hi), [track, shown]) = job.range.ok_or_else(damaged)?;
            let now = u8::try_from(y.level).ok().filter(|l| (lo..=hi).contains(l)).ok_or_else(damaged)?;
            body[track] = now - lo;
            body[shown] = now;
        }
    }
    // Relationships: the four bytes of each changed friendship or romance value, in place.
    let rels = rels_at(&body);
    if rels.len() != or.len() {
        return Err(damaged());
    }
    let rel_value = |d: &[u8], o: Option<usize>| o.map(|o| u32_of(d, o));
    let mut rel_want = vec![];
    for ((x, y), at) in or.iter().zip(&nr).zip(&rels) {
        if (x.a, x.b) != (y.a, y.b) || (x.a, x.b) != (at.a, at.b) || x.friend.is_some() != at.friend.is_some() || x.romance.is_some() != at.romance.is_some() {
            return Err(damaged());
        }
        let mut want = [None, None];
        for (i, (a, b, spot)) in [(x.friend, y.friend, &at.friend), (x.romance, y.romance, &at.romance)].into_iter().enumerate() {
            let (was, now) = (rel_value(&old, a), rel_value(flat, b));
            if was.is_some() != now.is_some() {
                return Err(damaged());
            }
            let (Some(was), Some(now), Some(spot)) = (was, now, spot) else { continue };
            if was == now {
                want[i] = Some(was);
                continue;
            }
            let f = f32::from_bits(now);
            if !f.is_finite() {
                return Err(damaged());
            }
            let f = f.clamp(-100.0, 100.0);
            body[spot.at..spot.at + 4].copy_from_slice(&f.to_le_bytes());
            want[i] = Some(f.to_bits());
        }
        rel_want.push(want);
    }
    // Traits: the trait list of each Sim whose traits changed is written again.
    let ids = |v: &[(u64, usize)]| -> Vec<u64> { v.iter().map(|t| t.0).collect() };
    let mut changed = HashMap::new();
    for (i, (a, b)) in os.iter().zip(&ns).enumerate() {
        let (was, now) = (ids(&a.traits), ids(&b.traits));
        if was != now {
            if let Some(why) = trait_problem(a.age, &was, &now) {
                return Err(format!("{} {}: {why}", b.first, b.last).trim_start().to_string());
            }
            changed.insert(i, now);
        }
    }
    if !changed.is_empty() {
        body = put_traits(&body, &changed).ok_or_else(damaged)?;
    }
    // Skills the Sim didn't have or no longer has: added to or taken from its skill tracker.
    let mut learnt = HashMap::new();
    for (i, ((a, b), at)) in os.iter().zip(&ns).zip(&sims).enumerate() {
        let had = at.skills.len();
        let mut new: Vec<(u64, u8)> = a.skills.iter().zip(&b.skills).take(had).filter(|(_, y)| flat[y.2] == 0).map(|(x, _)| (x.0, 0)).collect();
        if !new.is_empty() && !at.learns {
            return Err(damaged());
        }
        for (x, y) in a.skills.iter().zip(&b.skills).skip(had) {
            let to = flat[y.2];
            if x.0 != y.0 || to > name_of(SKILLS, x.0).ok_or_else(damaged)?.1 {
                return Err(damaged());
            }
            if to > 0 {
                new.push((x.0, to));
            }
        }
        if !new.is_empty() {
            learnt.insert(i, new);
        }
    }
    if !learnt.is_empty() {
        body = put_skills(&body, &learnt).ok_or_else(damaged)?;
    }
    // Satisfaction points: each Sim whose points changed is written again.
    let mut points = HashMap::new();
    for (i, (a, b)) in os.iter().zip(&ns).enumerate() {
        match (a.points, b.points) {
            (Some(x), Some(y)) => {
                let now = u32_of(flat, y);
                if now != u32_of(&old, x) {
                    points.insert(i, now.min(MAX_POINTS));
                }
            }
            (None, None) => {}
            _ => return Err(damaged()),
        }
    }
    if !points.is_empty() {
        let mut out = Vec::with_capacity(body.len() + 64);
        let mut k = 0;
        for f in &fields(&body).ok_or_else(damaged)? {
            if f.num == 6 && f.wire == 2 && fields(f.bytes).is_some() {
                let now = points.get(&k);
                k += 1;
                if let Some(&now) = now {
                    encode(6, 2, 0, &set_varint(f.bytes, &[47, 7], now as u64).ok_or_else(damaged)?, &mut out);
                    continue;
                }
            }
            encode(f.num, f.wire, f.varint, f.bytes, &mut out);
        }
        body = out;
    }
    // Funds: the household messages whose funds changed are written again.
    let money: Vec<(u32, u32)> = oh.iter().zip(&nh).map(|(a, b)| (u32_of(&old, a.money_at), u32_of(flat, b.money_at))).collect();
    if money.iter().any(|(a, b)| a != b) {
        let top = fields(&body).ok_or_else(damaged)?;
        let mut out = Vec::with_capacity(body.len() + 64);
        let mut k = 0;
        for f in &top {
            let hf = if f.num == 5 && f.wire == 2 { fields(f.bytes) } else { None };
            match hf {
                Some(hf) => {
                    let (was, now) = *money.get(k).ok_or_else(damaged)?;
                    k += 1;
                    if was == now {
                        encode(f.num, f.wire, f.varint, f.bytes, &mut out);
                        continue;
                    }
                    let mut inner = vec![];
                    for x in &hf {
                        let v = if x.num == 5 && x.wire == 0 { now as u64 } else { x.varint };
                        encode(x.num, x.wire, v, x.bytes, &mut inner);
                    }
                    encode(5, 2, 0, &inner, &mut out);
                }
                None => encode(f.num, f.wire, f.varint, f.bytes, &mut out),
            }
        }
        body = out;
    }
    // Read back: what the new save shows must be what was asked for.
    let back = flat_of(&body).ok_or(problem!(Reread, "the edited save can't be read back"))?;
    let (bh, bs, br) = read_flat(&back).ok_or(problem!(Reread, "the edited save can't be read back"))?;
    let same_money = bh.iter().zip(&nh).all(|(a, b)| u32_of(&back, a.money_at) == u32_of(flat, b.money_at));
    // By id: a skill just learnt sits with the others now.
    let levels = |d: &[u8], s: &FlatSim| -> Vec<(u64, u8)> {
        let mut all: Vec<(u64, u8)> = s.skills.iter().map(|k| (k.0, d[k.2])).collect();
        all.sort_unstable();
        all
    };
    let same_sims = bs.iter().zip(&ns).zip(&os).all(|((a, b), o)| {
        a.needs.iter().zip(&b.needs).zip(&o.needs).all(|((x, y), z)| {
            let (now, was) = (u32_of(flat, y.1), u32_of(&old, z.1));
            let want = if now == was { was } else { f32::from_bits(now).clamp(-100.0, 100.0).to_bits() };
            u32_of(&back, x.1) == want
        }) && levels(&back, a) == levels(flat, b)
            && a.careers.iter().map(|c| (c.id, c.level)).eq(b.careers.iter().map(|c| (c.id, c.level)))
            && ids(&a.traits) == ids(&b.traits)
            && match (a.points, b.points, o.points) {
                (Some(x), Some(y), Some(z)) => {
                    let (now, was) = (u32_of(flat, y), u32_of(&old, z));
                    u32_of(&back, x) == if now == was { was } else { now.min(MAX_POINTS) }
                }
                (None, None, None) => true,
                _ => false,
            }
    });
    let same_rels = br.len() == rel_want.len()
        && br.iter().zip(&rel_want).all(|(r, want)| [r.friend, r.romance].iter().zip(want).all(|(o, w)| o.map(|o| u32_of(&back, o)) == *w));
    if bh.len() != nh.len() || bs.len() != ns.len() || !same_money || !same_sims || !same_rels {
        return Err(problem!(Reread, "the edited save didn't read back as expected; nothing was written").into());
    }
    // The package: the header, every resource in order (the save stored uncompressed), the index.
    let first = es.first().map_or(ioff, |e| e.at);
    let mut out = original[..HEAD].to_vec();
    let mut idx = original[ioff..first].to_vec();
    for x in &es {
        let (slice, mem, comp): (&[u8], usize, u16) =
            if x.at == e.at { (&body, body.len(), 0) } else { (&original[x.offset..x.offset + x.size], x.mem, x.comp) };
        let off = out.len();
        out.extend_from_slice(slice);
        let mut ent = original[x.at..x.at + per].to_vec();
        let w = per - 16;
        ent[w..w + 4].copy_from_slice(&(off as u32).to_le_bytes());
        ent[w + 4..w + 8].copy_from_slice(&(slice.len() as u32 | 0x8000_0000).to_le_bytes());
        ent[w + 8..w + 12].copy_from_slice(&(mem as u32).to_le_bytes());
        ent[w + 12..w + 14].copy_from_slice(&comp.to_le_bytes());
        idx.extend(ent);
    }
    let at = out.len();
    out.extend(idx);
    if out.len() > u32::MAX as usize {
        return Err(problem!(WontFit).into());
    }
    out[64..68].copy_from_slice(&(at as u32).to_le_bytes());
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn fld(num: u32, wire: u8, v: u64, bytes: &[u8]) -> Vec<u8> {
        let mut o = vec![];
        encode(num, wire, v, bytes, &mut o);
        o
    }

    fn stat(id: u64, v: f32) -> Vec<u8> {
        let mut e = fld(1, 0, id, &[]);
        e.extend(fld(2, 5, 0, &v.to_le_bytes()));
        fld(1, 2, 0, &e)
    }

    /// A package with one household (Goth, 20,000) and Bella, who has two needs, two skills
    /// (Painting 7,300 points: level 4; Knitting), two traits and a job. `flags` picks the
    /// index layout (2: the group is written once for every entry).
    pub(crate) fn package_with(flags: u32) -> Vec<u8> {
        let mut hh = fld(2, 1, 0, &7u64.to_le_bytes());
        hh.extend(fld(3, 2, 0, b"Goth"));
        hh.extend(fld(5, 0, 20_000, &[]));
        let mut needs = stat(16656, 54.5);
        needs.extend(stat(16654, -20.0));
        needs.extend(stat(99, 1.0));
        let mut skills = stat(16708, 7300.0);
        skills.extend(stat(239521, 12_580.0));
        let mut traits = vec![];
        for t in [9322u64, 27917, 1] {
            put_varint(&mut traits, t);
        }
        let mut job = fld(1, 0, 9231, &[]);
        job.extend(fld(2, 0, 9233, &[]));
        job.extend(fld(3, 0, 2, &[]));
        job.extend(fld(4, 0, 3, &[]));
        let mut attrs = fld(2, 2, 0, &needs);
        attrs.extend(fld(10, 2, 0, &fld(1, 2, 0, &traits)));
        attrs.extend(fld(12, 2, 0, &fld(1, 2, 0, &job)));
        attrs.extend(fld(13, 2, 0, &skills));
        let mut sim = fld(1, 1, 0, &9u64.to_le_bytes());
        sim.extend(fld(4, 1, 0, &7u64.to_le_bytes()));
        sim.extend(fld(5, 2, 0, b"Bella"));
        sim.extend(fld(6, 2, 0, b"Goth"));
        sim.extend(fld(7, 0, 8192, &[]));
        sim.extend(fld(8, 0, 16, &[]));
        sim.extend(fld(30, 2, 0, &attrs));
        sim.extend(fld(47, 2, 0, &fld(7, 0, 120, &[])));
        sim.extend(fld(60, 0, HUMAN, &[]));
        // Mortimer, in the same household, and their relationship (friendship 40, romance 80).
        let mut mort = fld(1, 1, 0, &10u64.to_le_bytes());
        mort.extend(fld(4, 1, 0, &7u64.to_le_bytes()));
        mort.extend(fld(5, 2, 0, b"Mortimer"));
        mort.extend(fld(6, 2, 0, b"Goth"));
        mort.extend(fld(8, 0, 32, &[]));
        let track = |id: u64, v: f32| {
            let mut t = fld(1, 0, id, &[]);
            t.extend(fld(2, 5, 0, &v.to_le_bytes()));
            t.extend(fld(3, 0, 1, &[]));
            fld(3, 2, 0, &t)
        };
        let mut shared = fld(1, 2, 0, &[0x88, 0x01]);
        shared.extend(track(FRIENDSHIP, 40.0));
        shared.extend(track(ROMANCE, 80.0));
        let mut rel = fld(1, 0, 9, &[]);
        rel.extend(fld(2, 0, 10, &[]));
        rel.extend(fld(3, 2, 0, &shared));
        let slot = fld(8, 2, 0, &fld(13, 2, 0, &fld(1, 2, 0, &rel)));
        let mut valid = fld(2, 2, 0, &slot);
        valid.extend(fld(5, 2, 0, &hh));
        valid.extend(fld(6, 2, 0, &sim));
        valid.extend(fld(6, 2, 0, &mort));
        for _ in 0..400 {
            valid.extend(fld(99, 0, 1, &[]));
        }
        let mut d = b"DBPF".to_vec();
        d.extend([2, 0, 0, 0, 1, 0, 0, 0]);
        d.resize(HEAD, 0);
        let other = b"another resource".to_vec();
        let resources = [(0x0Du32, valid.clone()), (0x1234u32, other)];
        let mut at = vec![];
        for (_, r) in &resources {
            at.push(d.len());
            d.extend(r);
        }
        let ioff = d.len();
        d.extend(flags.to_le_bytes());
        if flags & 2 != 0 {
            d.extend(0u32.to_le_bytes());
        }
        for (i, (ty, r)) in resources.iter().enumerate() {
            d.extend(ty.to_le_bytes());
            if flags & 2 == 0 {
                d.extend(0u32.to_le_bytes());
            }
            d.extend(0u32.to_le_bytes());
            d.extend((i as u32).to_le_bytes());
            d.extend((at[i] as u32).to_le_bytes());
            d.extend((r.len() as u32 | 0x8000_0000).to_le_bytes());
            d.extend((r.len() as u32).to_le_bytes());
            d.extend(0u16.to_le_bytes());
            d.extend(1u16.to_le_bytes());
        }
        let size = d.len() - ioff;
        d[36..40].copy_from_slice(&(resources.len() as u32).to_le_bytes());
        d[44..48].copy_from_slice(&(size as u32).to_le_bytes());
        d[64..68].copy_from_slice(&(ioff as u32).to_le_bytes());
        d
    }

    pub(crate) fn package() -> Vec<u8> {
        package_with(0)
    }

    const BELLA: &str = "/Households/Goth/Sims/Bella Goth";

    #[test]
    fn reads_edits_and_rebuilds() {
        for flags in [0, 2] {
            let d = package_with(flags);
            assert!(looks_package(&d));
            let f = flatten(&d).unwrap();
            let mut doc = parse(&f).unwrap();
            let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned();
            assert_eq!(v(&doc, "/Households/Goth/Funds"), Some(Value::from(20_000)));
            assert_eq!(v(&doc, &format!("{BELLA}/Age")), Some(Value::from("Young adult")));
            assert_eq!(v(&doc, &format!("{BELLA}/Needs/Hunger")), Some(Value::from(54)));
            assert_eq!(v(&doc, &format!("{BELLA}/Needs/Energy")), Some(Value::from(-20)));
            assert_eq!(v(&doc, &format!("{BELLA}/Skills/Painting")), Some(Value::from(4)));
            assert_eq!(v(&doc, &format!("{BELLA}/Other skills")), Some(Value::from("Knitting|5")));
            assert_eq!(v(&doc, &format!("{BELLA}/Traits/Trait 1")), Some(Value::from("Cheerful")));
            assert_eq!(v(&doc, &format!("{BELLA}/Traits/Trait 2")), Some(Value::from("Genius")));
            assert_eq!(v(&doc, &format!("{BELLA}/Job level/Culinary")), Some(Value::from(3)));
            assert_eq!(rebuild(&d, &doc.to_bytes().unwrap()).unwrap(), d);

            doc.set(&format!("{BELLA}/Needs/Energy"), Value::from(100)).unwrap();
            doc.set(&format!("{BELLA}/Skills/Painting"), Value::from(10)).unwrap();
            let out = rebuild(&d, &doc.to_bytes().unwrap()).unwrap();
            // In-place edits: same length, only the two floats differ inside the save.
            let (a, b) = (body_of(&d).unwrap(), body_of(&out).unwrap());
            assert_eq!(a.len(), b.len());
            assert_eq!(a.iter().zip(&b).filter(|(x, y)| x != y).count() <= 8, true);
            let again = parse(&flatten(&out).unwrap()).unwrap();
            assert_eq!(v(&again, &format!("{BELLA}/Needs/Energy")), Some(Value::from(100)));
            assert_eq!(v(&again, &format!("{BELLA}/Needs/Hunger")), Some(Value::from(54)));
            // The unchanged need keeps its exact value.
            assert_eq!(&b[a.windows(4).position(|w| w == 54.5f32.to_le_bytes()).unwrap()..][..4], &54.5f32.to_le_bytes());
            assert_eq!(v(&again, &format!("{BELLA}/Skills/Painting")), Some(Value::from(10)));

            doc.set("/Households/Goth/Funds", Value::from(99_999_999)).unwrap();
            let out = rebuild(&d, &doc.to_bytes().unwrap()).unwrap();
            let again = parse(&flatten(&out).unwrap()).unwrap();
            assert_eq!(v(&again, "/Households/Goth/Funds"), Some(Value::from(99_999_999)));
            assert_eq!(v(&again, &format!("{BELLA}/Skills/Painting")), Some(Value::from(10)));
            assert_eq!(v(&again, &format!("{BELLA}/Traits/Trait 2")), Some(Value::from("Genius")));
            // The other resource is copied unchanged.
            let (x, _, _) = index(&out).unwrap();
            assert_eq!(&out[x[1].offset..x[1].offset + x[1].size], b"another resource");
        }
    }

    #[test]
    fn a_job_level_moves_on_its_track() {
        let d = package();
        let mut doc = parse(&flatten(&d).unwrap()).unwrap();
        let p = format!("{BELLA}/Job level/Culinary");
        // Culinary splits after level 5.
        assert!(doc.set(&p, Value::from(6)).is_err());
        assert!(doc.set(&p, Value::from(0)).is_err());
        doc.set(&p, Value::from(5)).unwrap();
        doc.set(&format!("{BELLA}/Traits/Trait 1"), Value::from("Bookworm")).unwrap();
        let out = rebuild(&d, &doc.to_bytes().unwrap()).unwrap();
        assert_eq!(parse(&flatten(&out).unwrap()).unwrap().view.pointer(&p), Some(&Value::from(5)));
        let body = body_of(&out).unwrap();
        let sims = sims_at(&body).unwrap();
        let (_, [track, shown]) = sims[0].careers[0].range.unwrap();
        assert_eq!((body[track], body[shown]), (4, 5));
        // A branch starts where the first track ends and goes to 10.
        assert_eq!(job_range(9231, 4, 10), Some((6, 10)));
        assert_eq!(job_range(107230, 7, 8), Some((1, 10)));
        assert_eq!((job_range(27931, 3, 11), job_range(9231, 5, 11)), (Some((8, 11)), None), "a Triple Agent");
        assert_eq!(job_range(9231, 5, 6), None, "above the first track's end");
        assert_eq!(job_range(186513, 0, 1), None, "a career without known levels");
        assert_eq!(job_range(135363, 0, 0), None);
    }

    #[test]
    fn a_new_skill_is_learnt() {
        let d = package();
        let mut doc = parse(&flatten(&d).unwrap()).unwrap();
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned();
        let skill = |n: &str| format!("{BELLA}/Skills/{n}");
        assert_eq!(v(&doc, &skill("Piano")), Some(Value::from(0)));
        assert!(doc.set(&skill("Dancing"), Value::from(6)).is_err(), "a minor skill has five levels");
        // Mortimer's species isn't known.
        assert_eq!(v(&doc, "/Households/Goth/Sims/Mortimer Goth/Skills"), None);
        doc.set(&skill("Piano"), Value::from(3)).unwrap();
        doc.set(&skill("Dancing"), Value::from(5)).unwrap();
        doc.set(&skill("Painting"), Value::from(7)).unwrap();
        doc.set(&format!("{BELLA}/Satisfaction points"), Value::from(5000)).unwrap();
        let out = rebuild(&d, &doc.to_bytes().unwrap()).unwrap();
        let again = parse(&flatten(&out).unwrap()).unwrap();
        assert_eq!(*again.view, *doc.view);
        let sims = sims_at(&body_of(&out).unwrap()).unwrap();
        let points: Vec<(u64, f32)> = sims[0].skills.iter().map(|s| (s.id, s.value)).collect();
        assert_eq!(points, [(16708, 29_920.0), (239521, 12_580.0), (16709, 3700.0), (128145, 12_580.0)]);
        // Set back to 0 after saving, the way undo does, the skills go again.
        let mut undone = parse(&flatten(&out).unwrap()).unwrap();
        undone.set(&skill("Piano"), Value::from(0)).unwrap();
        undone.set(&skill("Dancing"), Value::from(0)).unwrap();
        let gone = rebuild(&out, &undone.to_bytes().unwrap()).unwrap();
        assert_eq!(*parse(&flatten(&gone).unwrap()).unwrap().view, *undone.view);
        let sims = sims_at(&body_of(&gone).unwrap()).unwrap();
        assert_eq!(sims[0].skills.iter().map(|s| s.id).collect::<Vec<_>>(), [16708, 239521]);
        // An entry without points isn't offered again as a new skill.
        let sim = |t: &[u8]| [fld(8, 0, 16, &[]), fld(30, 2, 0, &fld(13, 2, 0, t)), fld(60, 0, HUMAN, &[])].concat();
        assert!(sim_at(&sim(&stat(16709, 0.0)), 0).unwrap().learns);
        assert!(!sim_at(&sim(&fld(1, 2, 0, &fld(1, 0, 16709, &[]))), 0).unwrap().learns);
        // A Sim with no skill tracker gets one, before the fields that come after it.
        let attrs = [fld(12, 2, 0, b""), fld(14, 2, 0, b"x")].concat();
        let body = [fld(6, 2, 0, &fld(30, 2, 0, &attrs)), fld(5, 2, 0, b"")].concat();
        let got = put_skills(&body, &HashMap::from([(0, vec![(16709, 1)])])).unwrap();
        let want = [fld(12, 2, 0, b""), fld(13, 2, 0, &stat(16709, 0.0)), fld(14, 2, 0, b"x")].concat();
        assert_eq!(got, [fld(6, 2, 0, &fld(30, 2, 0, &want)), fld(5, 2, 0, b"")].concat());
    }

    #[test]
    fn a_trait_is_swapped_for_another() {
        let d = package();
        let mut doc = parse(&flatten(&d).unwrap()).unwrap();
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned();
        // Cheerful (two bytes) becomes Bookworm (three bytes): every length around it grows.
        doc.set(&format!("{BELLA}/Traits/Trait 1"), Value::from("Bookworm")).unwrap();
        doc.set("/Households/Goth/Funds", Value::from(30_000)).unwrap();
        doc.set(&format!("{BELLA}/Skills/Painting"), Value::from(6)).unwrap();
        let out = rebuild(&d, &doc.to_bytes().unwrap()).unwrap();
        let again = parse(&flatten(&out).unwrap()).unwrap();
        assert_eq!(v(&again, &format!("{BELLA}/Traits/Trait 1")), Some(Value::from("Bookworm")));
        assert_eq!(v(&again, &format!("{BELLA}/Traits/Trait 2")), Some(Value::from("Genius")));
        assert_eq!(v(&again, "/Households/Goth/Funds"), Some(Value::from(30_000)));
        assert_eq!(v(&again, &format!("{BELLA}/Skills/Painting")), Some(Value::from(6)));
        assert_eq!(v(&again, &format!("{BELLA}/Job level/Culinary")), Some(Value::from(3)));
        assert_eq!(v(&again, &format!("{BELLA}/Needs/Hunger")), Some(Value::from(54)));
        // The hidden trait (id 1) stays where it was.
        let sims = sims_at(&body_of(&out).unwrap()).unwrap();
        assert_eq!(sims[0].traits, [27916, 27917, 1]);
        assert_eq!(body_of(&out).unwrap().len(), body_of(&d).unwrap().len() + 1);

        // Gloomy next to Cheerful, or the same trait twice, is refused.
        for (k, t) in [("Trait 2", "Gloomy"), ("Trait 2", "Cheerful")] {
            let mut doc = parse(&flatten(&d).unwrap()).unwrap();
            assert!(doc.set(&format!("{BELLA}/Traits/{k}"), Value::from(t)).is_err(), "{t}");
        }
        assert_eq!(trait_problem(4, &[9322], &[27916]), Some("only a teen's or grown-up's traits can be changed"));
        assert_eq!(trait_problem(16, &[1], &[27916]), Some("only personality traits can be swapped"));
        assert_eq!(trait_problem(16, &[9322, 1], &[27916, 1]), None);
    }

    #[test]
    fn satisfaction_points_and_relationships() {
        let d = package();
        let mut doc = parse(&flatten(&d).unwrap()).unwrap();
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned();
        const MORT: &str = "/Households/Goth/Sims/Mortimer Goth";
        assert_eq!(v(&doc, &format!("{BELLA}/Satisfaction points")), Some(Value::from(120)));
        assert_eq!(v(&doc, &format!("{MORT}/Satisfaction points")), None);
        assert_eq!(v(&doc, &format!("{BELLA}/Relationships/Mortimer Goth/Friendship")), Some(Value::from(40)));
        assert_eq!(v(&doc, &format!("{BELLA}/Relationships/Mortimer Goth/Romance")), Some(Value::from(80)));
        assert_eq!(v(&doc, &format!("{MORT}/Relationships/Bella Goth/Romance")), Some(Value::from(80)));
        assert_eq!(rebuild(&d, &doc.to_bytes().unwrap()).unwrap(), d);

        // A relationship value is written in place, the same for both Sims.
        doc.set(&format!("{MORT}/Relationships/Bella Goth/Friendship"), Value::from(-35)).unwrap();
        let out = rebuild(&d, &doc.to_bytes().unwrap()).unwrap();
        let (a, b) = (body_of(&d).unwrap(), body_of(&out).unwrap());
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(&b).filter(|(x, y)| x != y).count() <= 4);
        let again = parse(&flatten(&out).unwrap()).unwrap();
        assert_eq!(v(&again, &format!("{BELLA}/Relationships/Mortimer Goth/Friendship")), Some(Value::from(-35)));
        assert_eq!(v(&again, &format!("{BELLA}/Relationships/Mortimer Goth/Romance")), Some(Value::from(80)));

        // Satisfaction points grow the varint (120 is one byte, 250,000 three).
        doc.set(&format!("{BELLA}/Satisfaction points"), Value::from(250_000)).unwrap();
        doc.set(&format!("{BELLA}/Traits/Trait 1"), Value::from("Bookworm")).unwrap();
        doc.set("/Households/Goth/Funds", Value::from(30_000)).unwrap();
        let out = rebuild(&d, &doc.to_bytes().unwrap()).unwrap();
        let again = parse(&flatten(&out).unwrap()).unwrap();
        assert_eq!(v(&again, &format!("{BELLA}/Satisfaction points")), Some(Value::from(250_000)));
        assert_eq!(v(&again, &format!("{BELLA}/Traits/Trait 1")), Some(Value::from("Bookworm")));
        assert_eq!(v(&again, "/Households/Goth/Funds"), Some(Value::from(30_000)));
        assert_eq!(v(&again, &format!("{MORT}/Relationships/Bella Goth/Friendship")), Some(Value::from(-35)));
        assert_eq!(again.view, doc.view);
        assert_eq!(body_of(&out).unwrap().len(), body_of(&d).unwrap().len() + 3);
        assert_eq!(rebuild(&out, &flatten(&out).unwrap()).unwrap(), out);
        // Out-of-range values are refused when typed.
        assert!(doc.set(&format!("{BELLA}/Relationships/Mortimer Goth/Romance"), Value::from(101)).is_err());
        assert!(doc.set(&format!("{BELLA}/Satisfaction points"), Value::from(MAX_POINTS as i64 + 1)).is_err());
    }

    #[test]
    fn levels_follow_the_points() {
        assert_eq!(level(0.0), 1);
        assert_eq!(level(1539.9), 1);
        assert_eq!(level(1540.0), 2);
        assert_eq!(level(7300.0), 4);
        assert_eq!(level(81_580.0), 10);
        assert_eq!(level(1e9), 10);
        for (i, t) in LEVELS.iter().enumerate() {
            assert_eq!(level(*t) as usize, i + 1);
        }
    }

    #[test]
    fn a_damaged_flat_form_is_refused() {
        let d = package();
        let mut f = flatten(&d).unwrap();
        f.truncate(f.len() - 3);
        assert!(parse(&f).is_err());
        assert!(rebuild(&d, &f).is_err());
    }

    /// Research aid: SAVE_EDITOR_SIMS4 = `.save` files separated by `|`.
    #[test]
    #[ignore]
    fn real_files() {
        for path in std::env::var("SAVE_EDITOR_SIMS4").unwrap().split('|').filter(|s| !s.is_empty()) {
            let d = std::fs::read(path).unwrap();
            assert!(looks_package(&d), "{path}");
            let f = flatten(&d).unwrap();
            let mut doc = parse(&f).unwrap();
            let houses = doc.view["Households"].as_object().unwrap().clone();
            let (mut sims, mut skills, mut needs) = (0, 0, 0);
            for h in houses.values() {
                for s in h.get("Sims").and_then(|s| s.as_object()).into_iter().flat_map(|m| m.values()) {
                    sims += 1;
                    skills += s.get("Skills").and_then(|k| k.as_object()).map_or(0, |m| m.len());
                    needs += s.get("Needs").and_then(|k| k.as_object()).map_or(0, |m| m.len());
                }
            }
            // Every job that can change goes to its top level and reads back.
            let mut jobs = doc.clone();
            let mut n = 0;
            for (h, hv) in &houses {
                for (who, sv) in hv.get("Sims").and_then(|s| s.as_object()).into_iter().flatten() {
                    for name in sv.get("Job level").and_then(|j| j.as_object()).into_iter().flat_map(|m| m.keys()) {
                        let p = ["Households", h, "Sims", who, "Job level", name].iter().map(|k| format!("/{}", crate::json_view::pointer_escape(k))).collect::<String>();
                        let top = (1..=10).rev().find(|l| jobs.set(&p, Value::from(*l)).is_ok()).unwrap();
                        assert!(top > 2, "{p}");
                        n += 1;
                    }
                }
            }
            rebuild(&d, &jobs.to_bytes().unwrap()).unwrap();
            println!("{n} jobs");
            // Every skill a Sim doesn't have is learnt at its highest level and reads back.
            let mut taught = doc.clone();
            let mut n = 0;
            for (h, hv) in &houses {
                for (who, sv) in hv.get("Sims").and_then(|s| s.as_object()).into_iter().flatten() {
                    for (name, l) in sv.get("Skills").and_then(|j| j.as_object()).into_iter().flatten() {
                        if l == &Value::from(0) {
                            let p = ["Households", h, "Sims", who, "Skills", name].iter().map(|k| format!("/{}", crate::json_view::pointer_escape(k))).collect::<String>();
                            taught.set(&p, Value::from(skill_max(name))).unwrap();
                            n += 1;
                        }
                    }
                }
            }
            let out = rebuild(&d, &taught.to_bytes().unwrap()).unwrap();
            assert_eq!(parse(&flatten(&out).unwrap()).unwrap().view, taught.view);
            if let Ok(dir) = std::env::var("SAVE_EDITOR_OUT") {
                std::fs::write(std::path::Path::new(&dir).join(std::path::Path::new(path).file_name().unwrap()), &out).unwrap();
            }
            println!("{n} skills learnt");
            println!("{path}: {} households, {sims} Sims, {skills} editable skills, {needs} needs", houses.len());
            assert_eq!(rebuild(&d, &doc.to_bytes().unwrap()).unwrap(), d);
            // A household with a Sim who has a skill and needs.
            let (house, sim) = houses
                .iter()
                .find_map(|(h, v)| {
                    v.get("Sims")?.as_object()?.iter().find(|(_, s)| s.get("Skills").is_some() && s.get("Needs").is_some()).map(|(n, _)| (h.clone(), n.clone()))
                })
                .expect("a Sim with skills and needs");
            let esc = crate::json_view::pointer_escape;
            let base = format!("/Households/{}/Sims/{}", esc(&house), esc(&sim));
            let skill = doc.view.pointer(&format!("{base}/Skills")).unwrap().as_object().unwrap().keys().next().unwrap().clone();
            let need = doc.view.pointer(&format!("{base}/Needs")).unwrap().as_object().unwrap().keys().next().unwrap().clone();
            doc.set(&format!("{base}/Skills/{}", esc(&skill)), Value::from(skill_max(&skill))).unwrap();
            doc.set(&format!("{base}/Needs/{}", esc(&need)), Value::from(100)).unwrap();
            let b0 = body_of(&d).unwrap();
            let out = rebuild(&d, &doc.to_bytes().unwrap()).unwrap();
            let b1 = body_of(&out).unwrap();
            assert_eq!(b0.len(), b1.len());
            let diff = b0.iter().zip(&b1).filter(|(x, y)| x != y).count();
            assert!(diff <= 8, "{diff} bytes changed");
            let again = parse(&flatten(&out).unwrap()).unwrap();
            assert_eq!(again.view.pointer(&format!("{base}/Skills/{}", esc(&skill))), Some(&Value::from(skill_max(&skill))));
            assert_eq!(again.view.pointer(&format!("{base}/Needs/{}", esc(&need))), Some(&Value::from(100)));
            doc.set(&format!("/Households/{}/Funds", esc(&house)), Value::from(1_234_567)).unwrap();
            let out = rebuild(&d, &doc.to_bytes().unwrap()).unwrap();
            let again = parse(&flatten(&out).unwrap()).unwrap();
            assert_eq!(again.view["Households"][&house]["Funds"], Value::from(1_234_567));
            assert_eq!(again.view.pointer(&format!("{base}/Skills/{}", esc(&skill))), Some(&Value::from(skill_max(&skill))));
            // Every other resource is unchanged.
            let (a, _, _) = index(&d).unwrap();
            let (b, _, _) = index(&out).unwrap();
            assert_eq!(a.len(), b.len());
            for (x, y) in a.iter().zip(&b) {
                if x.ty != SAVE {
                    assert_eq!(&d[x.offset..x.offset + x.size], &out[y.offset..y.offset + y.size]);
                }
            }
            println!("rewritten: {} -> {} bytes ({skill}, {need} in {sim})", d.len(), out.len());
            // A teen's or grown-up's first trait swapped for one they don't have.
            let mut doc = parse(&f).unwrap();
            let mut swapped = 0;
            for (h, hv) in &houses {
                for (n, sv) in hv.get("Sims").and_then(|s| s.as_object()).into_iter().flat_map(|m| m.iter()) {
                    let Some(ts) = sv.get("Traits").and_then(|t| t.as_object()) else { continue };
                    let have: Vec<&str> = ts.values().filter_map(|t| t.as_str()).collect();
                    let new = ["Bookworm", "Foodie", "Geek", "Music Lover"].into_iter().find(|t| !have.contains(t)).unwrap();
                    let p = format!("/Households/{}/Sims/{}/Traits/Trait 1", esc(h), esc(n));
                    if doc.set(&p, Value::from(new)).is_ok() && swapped < 50 {
                        swapped += 1;
                    } else {
                        doc.set(&p, Value::from(have[0])).unwrap();
                    }
                }
            }
            let out = rebuild(&d, &doc.to_bytes().unwrap()).unwrap();
            let again = parse(&flatten(&out).unwrap()).unwrap();
            assert_eq!(again.view, doc.view);
            assert_eq!(rebuild(&out, &flatten(&out).unwrap()).unwrap(), out);
            println!("{swapped} Sims got a new first trait: {} -> {} bytes", d.len(), out.len());
            // Satisfaction points and every relationship value of the first Sim that has both.
            let mut doc = parse(&f).unwrap();
            let (rels, points) = (rels_at(&body_of(&d).unwrap()).len(), sims_at(&body_of(&d).unwrap()).unwrap().iter().filter(|s| s.points.is_some()).count());
            let (h, n, sv) = houses
                .iter()
                .flat_map(|(h, hv)| hv["Sims"].as_object().into_iter().flat_map(move |m| m.iter().map(move |(n, s)| (h, n, s))))
                .find(|(_, _, s)| s.get("Satisfaction points").is_some() && s.get("Relationships").is_some())
                .expect("a Sim with points and relationships");
            let base = format!("/Households/{}/Sims/{}", esc(h), esc(n));
            doc.set(&format!("{base}/Satisfaction points"), Value::from(123_456)).unwrap();
            let mut edited = 0;
            for (other, tracks) in sv["Relationships"].as_object().unwrap() {
                for t in tracks.as_object().unwrap().keys() {
                    doc.set(&format!("{base}/Relationships/{}/{t}", esc(other)), Value::from(77)).unwrap();
                    edited += 1;
                }
            }
            let out = rebuild(&d, &doc.to_bytes().unwrap()).unwrap();
            let again = parse(&flatten(&out).unwrap()).unwrap();
            assert_eq!(again.view, doc.view);
            assert_eq!(rebuild(&out, &flatten(&out).unwrap()).unwrap(), out);
            println!("{rels} relationships, {points} Sims with satisfaction points; {n}: points and {edited} relationship values set: {} -> {} bytes", d.len(), out.len());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("package", &package(), 30);
    }
}
