//! Rosters and careers of the NBA 2K games: a CRC-32 of the rest, then the players in records of
//! one size. In 2K9 to 2K12 the fields stand on whole bytes and each record points at its names;
//! 2K13 packs its fields bit by bit, biggest first. Where 2K13 keeps its fields is documented by
//! Leftos' NBA 2K13 Roster Editor (Apache 2.0).

use super::bytes::u32_at;
use super::fields::unique;
use super::sums::crc32;
use crate::i18n::tx;
use crate::tree::{Backend, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub const KIND_9: &str = "NBA 2K9 roster";
pub const KIND_10: &str = "NBA 2K10 roster";
pub const KIND_12: &str = "NBA 2K12 roster";
pub const KIND_13: &str = "NBA 2K13 roster";

/// Every rating in the order the screen shows them.
fn rating_name(r: Rating) -> &'static str {
    match r {
        Rating::Inside => tx("Inside shot"),
        Rating::Close => tx("Close shot"),
        Rating::Medium => tx("Medium shot"),
        Rating::Three => tx("Three-point shot"),
        Rating::Free => tx("Free throw"),
        Rating::Layup => tx("Layup"),
        Rating::Dunk => tx("Dunk"),
        Rating::StandingDunk => tx("Standing dunk"),
        Rating::Traffic => tx("Shot in traffic"),
        Rating::OffDribble => tx("Shot off the dribble"),
        Rating::Fadeaway => tx("Post fadeaway"),
        Rating::Hook => tx("Post hook"),
        Rating::PostOffense => tx("Low post offense"),
        Rating::Handling => tx("Ball handling"),
        Rating::OffHand => tx("Off-hand dribble"),
        Rating::Security => tx("Ball security"),
        Rating::Pass => tx("Passing"),
        Rating::PostDefense => tx("Low post defense"),
        Rating::OnBall => tx("On-ball defense"),
        Rating::Block => tx("Block"),
        Rating::Steal => tx("Steal"),
        Rating::OffRebound => tx("Offensive rebound"),
        Rating::DefRebound => tx("Defensive rebound"),
        Rating::Hands => tx("Hands"),
        Rating::Speed => "Speed",
        Rating::Quickness => tx("Quickness"),
        Rating::Vertical => tx("Vertical jump"),
        Rating::Strength => tx("Strength"),
        Rating::Stamina => tx("Stamina"),
        Rating::Durability => tx("Durability"),
        Rating::Hustle => tx("Hustle"),
        Rating::Emotion => tx("Emotion"),
        Rating::OffAwareness => tx("Offensive awareness"),
        Rating::DefAwareness => tx("Defensive awareness"),
        Rating::Consistency => tx("Consistency"),
        Rating::Potential => tx("Potential"),
        Rating::Unknown => "",
    }
}

#[derive(Clone, Copy, PartialEq, PartialOrd, Eq, Ord, Debug)]
enum Rating {
    Inside,
    Close,
    Medium,
    Three,
    Free,
    Layup,
    Dunk,
    StandingDunk,
    Traffic,
    OffDribble,
    Fadeaway,
    Hook,
    PostOffense,
    Handling,
    OffHand,
    Security,
    Pass,
    PostDefense,
    OnBall,
    Block,
    Steal,
    OffRebound,
    DefRebound,
    Hands,
    Speed,
    Quickness,
    Vertical,
    Strength,
    Stamina,
    Durability,
    Hustle,
    Emotion,
    OffAwareness,
    DefAwareness,
    Consistency,
    Potential,
    /// What it stands for is not known.
    Unknown,
}

use Rating::*;

/// The ratings in the order of the record.
const RATINGS_9: &[Rating] = &[
    Close, Medium, Three, Free, Layup, Dunk, StandingDunk, Traffic, OffDribble, Hustle, Handling, Pass, Unknown, Unknown, PostOffense, PostDefense, Block, Hands, Steal, Speed, Stamina, Emotion, Vertical, OffRebound, DefRebound, Durability,
    DefAwareness, OffAwareness, Consistency, Unknown, OnBall, Quickness, Potential, Strength,
];
const RATINGS_10: &[Rating] = &[
    Unknown, Close, Medium, Three, Free, Unknown, Layup, Dunk, StandingDunk, Traffic, OffDribble, Hustle, Handling, OffHand, Security, Pass, Unknown, Unknown, Unknown, PostDefense, Block, Hands, Steal, Speed, Stamina, Emotion, Vertical,
    OffRebound, DefRebound, Durability, DefAwareness, OffAwareness, Consistency, Unknown, OnBall, Quickness, Unknown, Strength,
];
const RATINGS_12: &[Rating] = &[
    Inside, Close, Medium, Three, Free, Unknown, Layup, Dunk, StandingDunk, Traffic, OffDribble, Hustle, OffHand, Security, Pass, Unknown, Unknown, PostDefense, Block, Hands, Steal, Speed, Stamina, Emotion, Vertical, OffRebound, DefRebound,
    Durability, DefAwareness, OffAwareness, Consistency, OnBall, Quickness, Potential, Strength,
];
const RATINGS_13: &[Rating] = &[
    Inside, Close, Medium, Handling, Three, Free, Unknown, Layup, Dunk, StandingDunk, Traffic, OffDribble, Hustle, OffHand, Security, Pass, PostDefense, PostOffense, Block, Hands, Steal, Speed, Stamina, Emotion, Vertical, OffRebound,
    DefRebound, Durability, DefAwareness, OffAwareness, Consistency, OnBall, Quickness, Potential, Strength, Fadeaway, Hook,
];

struct Whole {
    kind: &'static str,
    record: usize,
    /// Where the height and the weight stand.
    height: usize,
    weight: usize,
    first: usize,
    ratings: &'static [Rating],
    /// 2K9 keeps the rating itself, later games three steps for each point above 25.
    plain: bool,
}

const WHOLE: [Whole; 3] = [
    Whole { kind: KIND_9, record: 500, height: 0x28, weight: 0x24, first: 0x1B4, ratings: RATINGS_9, plain: true },
    Whole { kind: KIND_10, record: 572, height: 0xC, weight: 0x10, first: 0x1B4, ratings: RATINGS_10, plain: false },
    Whole { kind: KIND_12, record: 464, height: 0xC, weight: 0x10, first: 0x148, ratings: RATINGS_12, plain: false },
];

/// 2K13's record in bits, and its fields from the portrait's number on.
const RECORD_13: usize = 477 * 8 + 5;
const FIRST_13: usize = 40616 * 8;
const LAST_NAME: usize = 223;
const FIRST_NAME: usize = 191;
const HEIGHT: usize = 128;
const WEIGHT: usize = 96;
const NUMBER: usize = 5 * 8 + 4;
const POSITION: usize = 25 * 8;
const SKILLS: usize = 300 * 8 + 2;
const RATINGS: usize = SKILLS + 14 * 8 + 3;
/// The pointer of the first name in a roster, and where that name is.
const NAME_POINTER: i64 = 39_452_672;
const NAME_AT: i64 = 2_260_892 * 8 + 1;
/// How far the players and the names of a career lie behind those of a roster.
const CAREER: usize = 2_190_248 * 8;
const CAREER_NAMES: i64 = 2_194_548 * 8 + 2;

const POSITIONS: [&str; 6] = ["PG", "SG", "SF", "PF", "C", "None"];

fn skills() -> &'static Arc<Vec<String>> {
    static LIST: OnceLock<Arc<Vec<String>>> = OnceLock::new();
    LIST.get_or_init(|| {
        let names = [
            "None", "Posterizer", "Highlight Film", "Finisher", "Acrobat", "Spot-Up Shooter", "Shot Creator", "Deadeye", "Corner Specialist", "Post Proficiency", "Ankle Breaker", "Post Playmaker", "Dimer", "Break Starter", "Alley-Ooper", "Brick Wall",
            "Lockdown Defender", "Charge Card", "Interceptor", "Pick Pocket", "Active Hands", "Eraser", "Chasedown Artist", "Bruiser", "Hustle Points", "Scrapper", "Anti-Freeze", "Microwave", "Heat Retention", "Closer", "Floor General", "Defensive Anchor",
            "Gatorade Prime Pack", "On-Court Coach",
        ];
        Arc::new(names.map(String::from).to_vec())
    })
}

fn positions() -> &'static Arc<Vec<String>> {
    static LIST: OnceLock<Arc<Vec<String>>> = OnceLock::new();
    LIST.get_or_init(|| Arc::new(POSITIONS.map(String::from).to_vec()))
}

/// `n` bits from bit `at`, the biggest first.
fn bits(d: &[u8], at: usize, n: usize) -> Option<u32> {
    let bytes = d.get(at / 8..(at + n).div_ceil(8))?;
    let all = bytes.iter().fold(0u64, |x, &b| x << 8 | u64::from(b));
    Some((all >> (bytes.len() * 8 - at % 8 - n) & ((1 << n) - 1)) as u32)
}

fn put_bits(d: &mut [u8], at: usize, n: usize, v: u32) {
    for i in 0..n {
        let bit = (v >> (n - 1 - i) & 1) as u8;
        let (byte, shift) = ((at + i) / 8, 7 - (at + i) % 8);
        d[byte] = d[byte] & !(1 << shift) | bit << shift;
    }
}

#[derive(Clone, Copy, Debug)]
enum Shape {
    /// Centimetres, shown in inches.
    Height,
    Weight,
    /// Three steps a point above 25.
    Rating,
    Plain(i64, i64),
    Skill,
    Position,
}

#[derive(Clone, Copy, Debug)]
struct Place {
    /// In bits, from the start of the file.
    at: usize,
    len: usize,
    shape: Shape,
}

impl Place {
    fn show(&self, raw: u32) -> Value {
        let list = |l: &[String]| l.get(raw as usize).map_or_else(|| Value::from(raw), |s| Value::from(s.as_str()));
        match self.shape {
            Shape::Height => ((f32::from_bits(raw) / 2.54).round() as i64).into(),
            Shape::Weight => (f32::from_bits(raw).round() as i64).into(),
            Shape::Rating => (raw / 3 + 25).into(),
            Shape::Plain(..) => raw.into(),
            Shape::Skill => list(skills()),
            Shape::Position => list(positions()),
        }
    }

    fn choices(&self) -> Option<&'static Arc<Vec<String>>> {
        match self.shape {
            Shape::Skill => Some(skills()),
            Shape::Position => Some(positions()),
            _ => None,
        }
    }

    fn range(&self) -> (i64, i64) {
        match self.shape {
            Shape::Height => (60, 96),
            Shape::Weight => (100, 400),
            Shape::Rating => (25, 99),
            Shape::Plain(least, most) => (least, most),
            Shape::Skill | Shape::Position => (0, 0),
        }
    }

    /// The bits for a shown value, when it may go here.
    fn raw(&self, v: &Value) -> Option<u32> {
        if let Some(list) = self.choices() {
            return list.iter().position(|s| Some(s.as_str()) == v.as_str()).map(|i| i as u32);
        }
        let (least, most) = self.range();
        let n = v.as_i64().filter(|n| (least..=most).contains(n))?;
        Some(match self.shape {
            Shape::Height => (n as f32 * 2.54).to_bits(),
            Shape::Weight => (n as f32).to_bits(),
            Shape::Rating => (n as u32 - 25) * 3,
            _ => n as u32,
        })
    }
}

#[derive(Clone, Debug)]
struct Roster {
    save: Arc<Vec<u8>>,
    /// 2K13 keeps its numbers the other way round.
    packed: bool,
    places: Vec<Place>,
}

fn read_place(d: &[u8], p: &Place, packed: bool) -> Option<u32> {
    let raw = bits(d, p.at, p.len)?;
    Some(if p.len == 32 && !packed { raw.swap_bytes() } else { raw })
}

impl Backend for Roster {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut out = (*self.save).clone();
        for (leaf, v) in changes {
            self.check(*leaf, v)?;
            let place = &self.places[*leaf];
            let raw = place.raw(v).ok_or("not a value that fits here")?;
            put_bits(&mut out, place.at, place.len, if place.len == 32 && !self.packed { raw.swap_bytes() } else { raw });
        }
        if !changes.is_empty() {
            let sum = crc32(&out[4..]);
            out[..4].copy_from_slice(&if self.packed { sum.to_be_bytes() } else { sum.to_le_bytes() });
        }
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let place = &self.places[leaf];
        if place.raw(v).is_some() {
            return Ok(());
        }
        let (least, most) = place.range();
        Err(if place.choices().is_some() { "pick one from the list".into() } else { format!("this must be a whole number from {least} to {most}") })
    }

    fn choices(&self, leaf: usize, _view: &Value) -> Option<Arc<Vec<String>>> {
        self.places[leaf].choices().cloned()
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

struct Player {
    name: String,
    fields: Vec<(&'static str, Place)>,
}

fn sized(cm: f32, pounds: f32) -> bool {
    (150.0..245.0).contains(&cm) && (100.0..=400.0).contains(&pounds)
}

fn full_name(first: &str, last: &str) -> Option<String> {
    let name = format!("{first} {last}").trim().to_string();
    // Free places in the list are named "****************".
    (!name.is_empty() && !name.contains("***")).then_some(name)
}

/// The ratings in the order of the screen.
fn in_order(ratings: &[Rating], place: impl Fn(usize) -> Place) -> Vec<(&'static str, Place)> {
    let mut all: Vec<(Rating, usize)> = ratings.iter().enumerate().filter(|(_, r)| **r != Unknown).map(|(i, r)| (*r, i)).collect();
    all.sort_unstable();
    all.into_iter().map(|(r, i)| (rating_name(r), place(i))).collect()
}

fn whole_name(d: &[u8], at: usize) -> Option<String> {
    let mut from = at.checked_add(u32_at(d, at)? as usize)?.checked_sub(1)?;
    let mut out = String::new();
    while out.len() < 64 {
        let c = u16::from_le_bytes(d.get(from..from + 2)?.try_into().ok()?);
        if c == 0 {
            return Some(out);
        }
        out.push(char::from_u32(c.into()).filter(|c| !c.is_control() && *c < '\u{250}')?);
        from += 2;
    }
    None
}

/// The players, and how many stand right behind another.
fn whole_players(d: &[u8], game: &Whole) -> (Vec<Player>, usize) {
    let float = |at: usize| f32::from_bits(u32_at(d, at).unwrap_or(0));
    let rated = |b: u8| if game.plain { (25..=99).contains(&b) } else { b <= 222 };
    let (mut out, mut at, mut end, mut close) = (vec![], 8, 0, 0);
    while at + game.record <= d.len() {
        let read = || {
            sized(float(at + game.height), float(at + game.weight)).then_some(())?;
            d[at + game.first..at + game.first + game.ratings.len()].iter().all(|&b| rated(b)).then_some(())?;
            full_name(&whole_name(d, at + 4)?, &whole_name(d, at)?)
        };
        let Some(name) = read() else {
            at += 4;
            continue;
        };
        let mut fields = vec![(tx("Height (inches)"), Place { at: (at + game.height) * 8, len: 32, shape: Shape::Height }), (tx("Weight (pounds)"), Place { at: (at + game.weight) * 8, len: 32, shape: Shape::Weight })];
        fields.extend(in_order(game.ratings, |i| Place { at: (at + game.first + i) * 8, len: 8, shape: if game.plain { Shape::Plain(25, 99) } else { Shape::Rating } }));
        out.push(Player { name, fields });
        close += usize::from(at == end);
        at += game.record;
        end = at;
    }
    (out, close)
}

fn packed_name(d: &[u8], pointer: u32, names: i64) -> Option<String> {
    let mut at = usize::try_from(NAME_AT + names + (i64::from(pointer) - NAME_POINTER) * 8).ok()?;
    let mut out = String::new();
    while out.len() < 64 {
        let c = bits(d, at, 16)?;
        if c == 0 {
            return Some(out);
        }
        out.push(char::from_u32(c).filter(|c| !c.is_control() && *c < '\u{250}')?);
        at += 16;
    }
    None
}

fn packed_players(d: &[u8]) -> Vec<Player> {
    let float = |at: usize| f32::from_bits(bits(d, at, 32).unwrap_or(0));
    for (start, names) in [(0, 0), (CAREER, CAREER_NAMES)] {
        let mut out = vec![];
        for i in 0.. {
            let at = FIRST_13 + start + i * RECORD_13;
            if at + RECORD_13 > d.len() * 8 || !sized(float(at - HEIGHT), float(at - WEIGHT)) {
                break;
            }
            let name = |back: usize| packed_name(d, bits(d, at - back, 32)?, names);
            let (Some(first), Some(last)) = (name(FIRST_NAME), name(LAST_NAME)) else { continue };
            let Some(name) = full_name(&first, &last) else { continue };
            let place = |field: usize, len, shape| Place { at: at + field, len, shape };
            let mut fields = vec![
                (tx("Number"), place(NUMBER, 8, Shape::Plain(0, 99))),
                (tx("Position"), place(POSITION, 3, Shape::Position)),
                (tx("Second position"), place(POSITION + 3, 3, Shape::Position)),
                (tx("Height (inches)"), Place { at: at - HEIGHT, len: 32, shape: Shape::Height }),
                (tx("Weight (pounds)"), Place { at: at - WEIGHT, len: 32, shape: Shape::Weight }),
            ];
            for (label, field) in [(tx("Signature skill 1"), 0), (tx("Signature skill 2"), 6), (tx("Signature skill 3"), 26), (tx("Signature skill 4"), 32), (tx("Signature skill 5"), 38)] {
                fields.push((label, place(SKILLS + field, 6, Shape::Skill)));
            }
            fields.extend(in_order(RATINGS_13, |i| place(RATINGS + 8 * i, 8, Shape::Rating)));
            out.push(Player { name, fields });
        }
        if out.len() >= 8 {
            return out;
        }
    }
    vec![]
}

fn read(d: &[u8]) -> Option<(&'static str, Vec<Player>)> {
    if !(0x4000..0x100_0000).contains(&d.len()) {
        return None;
    }
    if u32_at(d, 4) == Some(1) && u32_at(d, 0) == Some(crc32(&d[4..])) {
        return WHOLE.iter().map(|g| (g.kind, whole_players(d, g))).max_by_key(|g| g.1 .1).map(|(kind, (players, _))| (kind, players)).filter(|g| g.1.len() >= 8);
    }
    if d.len() * 8 > NAME_AT as usize && d[..4] == crc32(&d[4..]).to_be_bytes() {
        return Some((KIND_13, packed_players(d))).filter(|g| !g.1.is_empty());
    }
    None
}

pub fn looks(d: &[u8]) -> bool {
    read(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (kind, players) = read(d).ok_or(problem!(OtherFile, "Not an NBA 2K roster"))?;
    let packed = kind == KIND_13;
    let (mut view, mut editable, mut places, mut names) = (Map::new(), HashMap::new(), vec![], vec![]);
    for player in players {
        let row = unique(&mut names, &player.name);
        let key = row.replace('~', "~0").replace('/', "~1");
        let mut fields = Map::new();
        for (label, place) in player.fields {
            let Some(shown) = read_place(d, &place, packed).map(|raw| place.show(raw)) else { continue };
            if place.raw(&shown).is_some() {
                editable.insert(format!("/Players/{key}/{label}"), places.len());
                places.push(place);
            }
            fields.insert(label.into(), shown);
        }
        view.insert(row, fields.into());
    }
    let backend = Roster { save: Arc::new(d.to_vec()), packed, places };
    Ok(TreeDoc::new(json!({"Players": view}), editable, kind, Box::new(backend)).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put32;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    fn whole(game: &Whole) -> Vec<u8> {
        let (start, pool) = (0x100, 0x100 + 10 * game.record);
        let mut d = vec![0; pool + 0x4000];
        put32(&mut d, 4, 1);
        let mut end = pool;
        for i in 0..10 {
            let at = start + i * game.record;
            for (k, name) in [format!("Last{i}"), format!("First{i}")].iter().enumerate() {
                put32(&mut d, at + 4 * k, (end - at - 4 * k + 1) as u32);
                for c in wide(name) {
                    d[end..end + 2].copy_from_slice(&c.to_le_bytes());
                    end += 2;
                }
            }
            put32(&mut d, at + game.height, 203.2f32.to_bits());
            put32(&mut d, at + game.weight, 250f32.to_bits());
            for k in 0..game.ratings.len() {
                d[at + game.first + k] = 60 + k as u8;
            }
        }
        let sum = crc32(&d[4..]);
        put32(&mut d, 0, sum);
        d
    }

    fn packed(career: bool) -> Vec<u8> {
        let (start, names) = if career { (CAREER, CAREER_NAMES) } else { (0, 0) };
        let mut d = vec![0; if career { 4_500_000 } else { 2_300_000 }];
        let mut pointer = NAME_POINTER as u32;
        for i in 0..10 {
            let at = FIRST_13 + start + i * RECORD_13;
            for (back, name) in [(LAST_NAME, format!("Last{i}")), (FIRST_NAME, format!("First{i}"))] {
                put_bits(&mut d, at - back, 32, pointer);
                for c in wide(&name) {
                    let to = (NAME_AT + names + (i64::from(pointer) - NAME_POINTER) * 8) as usize;
                    put_bits(&mut d, to, 16, c.into());
                    pointer += 2;
                }
            }
            put_bits(&mut d, at - HEIGHT, 32, 193.04f32.to_bits());
            put_bits(&mut d, at - WEIGHT, 32, 180f32.to_bits());
            put_bits(&mut d, at + NUMBER, 8, 11);
            put_bits(&mut d, at + POSITION, 6, 0b000_001);
            put_bits(&mut d, at + SKILLS + 26, 6, 12);
            for k in 0..RATINGS_13.len() {
                put_bits(&mut d, at + RATINGS + 8 * k, 8, 100 + 3 * k as u32);
            }
        }
        let sum = crc32(&d[4..]);
        d[..4].copy_from_slice(&sum.to_be_bytes());
        d
    }

    fn changed(raw: &[u8], kind: &str, edits: &[(&str, Value)]) -> Value {
        let mut doc = crate::fmt::parse_binary(raw).unwrap();
        assert_eq!(doc.kind_name, kind);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        for (at, v) in edits {
            doc.set(at, v.clone()).unwrap();
        }
        let again = crate::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
        again.view["Players"]["First3 Last3"].clone()
    }

    #[test]
    fn rosters_open_and_change() {
        for game in &WHOLE {
            let raw = whole(game);
            let player = changed(&raw, game.kind, &[("/Players/First3 Last3/Speed", json!(99)), ("/Players/First3 Last3/Height (inches)", json!(81))]);
            assert_eq!((&player["Speed"], &player["Height (inches)"], &player["Weight (pounds)"]), (&json!(99), &json!(81), &json!(250)));
            assert_eq!(player["Close shot"], if game.plain { 60 } else { 25 + 61 / 3 });
        }
    }

    #[test]
    fn packed_rosters_open_and_change() {
        for career in [false, true] {
            let raw = packed(career);
            let player = changed(&raw, KIND_13, &[("/Players/First3 Last3/Speed", json!(99)), ("/Players/First3 Last3/Signature skill 1", json!("Deadeye")), ("/Players/First3 Last3/Position", json!("C"))]);
            for (label, v) in [("Speed", json!(99)), ("Signature skill 1", json!("Deadeye")), ("Signature skill 3", json!("Dimer")), ("Position", json!("C")), ("Second position", json!("SG")), ("Number", json!(11)), ("Height (inches)", json!(76)), ("Inside shot", json!(58))] {
                assert_eq!(player[label], v, "{label}");
            }
        }
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = whole(&WHOLE[0]);
        d[0x200] ^= 1;
        assert!(!looks(&d));
        let mut empty = vec![0; 0x5000];
        empty[4] = 1;
        let sum = crc32(&empty[4..]);
        put32(&mut empty, 0, sum);
        assert!(!looks(&empty));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Roster.ROS", &whole(&WHOLE[2]), 20);
        crate::edit_fuzz::edits_hold("Career.CMG", &packed(false), 3);
    }
}
