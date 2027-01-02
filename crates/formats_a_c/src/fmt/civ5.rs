//! Civilization V saves (`.Civ5Save`): "CIV5", a plain header (the game's set-up), then the
//! packed game state. This reads both from the unpacked copy the file reader makes (see `join`).
//!
//! The header's layout follows js-civ5save by bmaupin (MIT): the opening strings, the player
//! list, the turn limit, the victory conditions and the list of game options. Each is found by
//! what surrounds it instead of by counting blocks, so a value is only offered where its
//! neighbours are what they should be.
//!
//! In the game state every player's treasury starts with a version and its gold in hundredths,
//! followed by the balance and the change of every turn so far. A balance that grows by each
//! turn's change can't be anything else, and the blocks come in player order. Gold is offered
//! only when there is one block for each player.

use crate::i18n::tx;
use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Civilization V save";
/// Starts the unpacked copy: this, the header's length, the header, the game state.
const MARK: &[u8; 4] = b"cIV5";
/// Major civilizations take the first slots, city states the next ones, barbarians the last.
const MAJORS: usize = 22;
const SLOTS: usize = 64;

/// The header and the unpacked game state as one run of bytes.
pub fn join(header: &[u8], state: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + header.len() + state.len());
    out.extend_from_slice(MARK);
    out.extend_from_slice(&(header.len() as u32).to_le_bytes());
    out.extend_from_slice(header);
    out.extend_from_slice(state);
    out
}

/// The header and the game state of `join`'s bytes.
pub fn split(d: &[u8]) -> Option<(&[u8], &[u8])> {
    let n = u32_at(d, 4)? as usize;
    (d.starts_with(MARK) && n <= d.len() - 8).then(|| d[8..].split_at(n))
}

pub fn looks(d: &[u8]) -> bool {
    split(d).is_some_and(|(h, _)| h.starts_with(b"CIV5"))
}

/// A text with its length in front, and where it ends.
fn text(d: &[u8], at: usize) -> Option<(String, usize)> {
    let n = u32_at(d, at)? as usize;
    if n > 4096 {
        return None;
    }
    let end = at + 4 + n;
    Some((String::from_utf8_lossy(d.get(at + 4..end)?).into_owned(), end))
}

struct Header {
    turn: u32,
    mode: u8,
    /// Civilization, difficulty, starting era, current era, speed, map size, map file.
    words: Vec<String>,
}

fn header(h: &[u8]) -> Option<Header> {
    let mut at = 8;
    if u32_at(h, 4)? >= 7 {
        // The game's version and build.
        at = text(h, text(h, at)?.1)?.1;
    }
    let turn = u32_at(h, at)?;
    let mode = *h.get(at + 4)?;
    at += 5;
    let mut words = vec![];
    for _ in 0..7 {
        let (t, end) = text(h, at)?;
        words.push(t);
        at = end;
    }
    let starts = |i: usize, p: &str| words[i].starts_with(p);
    (turn < 100_000 && starts(0, "CIVILIZATION_") && starts(1, "HANDICAP_") && starts(4, "GAMESPEED_") && starts(5, "WORLDSIZE_")).then_some(Header { turn, mode, words })
}

/// Lists of 64 entries, one per player slot, start with that number. The first one whose
/// entries are all a player's state (1 AI, 2 out of the game, 3 human, 4 unused) and whose first
/// player is a human or the AI.
fn states(h: &[u8]) -> Option<Vec<u32>> {
    (0..h.len().saturating_sub(4 + SLOTS * 4)).filter(|&i| h[i..i + 4] == [SLOTS as u8, 0, 0, 0]).find_map(|i| {
        let v: Vec<u32> = (0..SLOTS).map_while(|k| u32_at(h, i + 4 + k * 4)).collect();
        (v.len() == SLOTS && v.iter().all(|s| (1..=4).contains(s)) && v.contains(&3)).then_some(v)
    })
}

/// Each slot's civilization ("" for an unused one); only in saves of the later versions.
fn civilizations(h: &[u8]) -> Option<Vec<String>> {
    let mut from = 0;
    while let Some(i) = super::find_bytes(&h[from..], &[SLOTS as u8, 0, 0, 0]).map(|i| from + i) {
        let mut at = i + 4;
        let mut v = vec![];
        while v.len() < SLOTS {
            match text(h, at) {
                Some((t, end)) if t.is_empty() || t.starts_with("CIVILIZATION_") => {
                    v.push(t);
                    at = end;
                }
                _ => break,
            }
        }
        if v.len() == SLOTS && v[0].starts_with("CIVILIZATION_") {
            return Some(v);
        }
        from = i + 1;
    }
    None
}

/// The turn limit: the map's file is named three times, and the last one is followed by a zero,
/// the limit and a small number, then the next list of slots.
fn turn_limit(h: &[u8], map: &str) -> Option<usize> {
    let mut named = (map.len() as u32).to_le_bytes().to_vec();
    named.extend_from_slice(map.as_bytes());
    let mut last = None;
    let mut from = 0;
    while let Some(i) = super::find_bytes(&h[from..], &named) {
        last = Some(from + i + named.len());
        from += i + 1;
    }
    let at = last?;
    (u32_at(h, at)? == 0 && u32_at(h, at + 12)? == SLOTS as u32).then_some(at + 4)
}

const VICTORIES: [&str; 5] = [tx("Time"), tx("Science"), tx("Domination"), tx("Cultural"), tx("Diplomatic")];

/// The victory conditions: a count of five and a flag each, 21 bytes after the turn timer's
/// three texts, followed by the next list of slots.
fn victories(h: &[u8]) -> Option<usize> {
    let i = super::find_bytes(h, b"TURNTIMER_")?.checked_sub(4)?;
    let end = text(h, text(h, text(h, i)?.1)?.1)?.1;
    let at = end + 21;
    (u32_at(h, at)? == 5 && h.get(at + 4..at + 9)?.iter().all(|b| *b <= 1) && u32_at(h, at + 9)? == SLOTS as u32).then_some(at + 4)
}

struct GameOption {
    id: String,
    at: usize,
}

/// The game options: a count, then each option's id and whether it is on. Returns where the
/// count is, the options and where the list ends.
fn options(h: &[u8]) -> Option<(usize, Vec<GameOption>, usize)> {
    let first = super::find_bytes(h, b"GAMEOPTION_")?;
    let start = first.checked_sub(8)?;
    let count = u32_at(h, start)?;
    if count > 1000 {
        return None;
    }
    let mut at = start + 4;
    let mut v = vec![];
    for _ in 0..count {
        let (id, end) = text(h, at)?;
        let on = u32_at(h, end)?;
        if !id.starts_with("GAMEOPTION_") || on > 1 {
            return None;
        }
        v.push(GameOption { id, at: end });
        at = end + 4;
    }
    Some((start, v, at))
}

/// Options a save can be given even where it doesn't list them, with the names the game's
/// set-up screen uses. The second list needs an expansion.
const OPTIONS: [(&str, &str); 21] = [
    ("GAMEOPTION_QUICK_COMBAT", tx("Quick combat")),
    ("GAMEOPTION_QUICK_MOVEMENT", tx("Quick movement")),
    ("GAMEOPTION_NO_BARBARIANS", tx("No barbarians")),
    ("GAMEOPTION_RAGING_BARBARIANS", tx("Raging barbarians")),
    ("GAMEOPTION_NO_GOODY_HUTS", tx("No ancient ruins")),
    ("GAMEOPTION_NO_CITY_RAZING", tx("No city razing")),
    ("GAMEOPTION_ONE_CITY_CHALLENGE", tx("One-city challenge")),
    ("GAMEOPTION_POLICY_SAVING", tx("Allow policy saving")),
    ("GAMEOPTION_PROMOTION_SAVING", tx("Allow promotion saving")),
    ("GAMEOPTION_COMPLETE_KILLS", tx("Complete kills")),
    ("GAMEOPTION_ALWAYS_WAR", tx("Always war")),
    ("GAMEOPTION_ALWAYS_PEACE", tx("Always peace")),
    ("GAMEOPTION_NO_CHANGING_WAR_PEACE", tx("No changing war or peace")),
    ("GAMEOPTION_NEW_RANDOM_SEED", tx("New random seed")),
    ("GAMEOPTION_RANDOM_PERSONALITIES", tx("Random personalities")),
    ("GAMEOPTION_NO_SCIENCE", tx("No science")),
    ("GAMEOPTION_NO_POLICIES", tx("No policies")),
    ("GAMEOPTION_NO_HAPPINESS", tx("No happiness")),
    ("GAMEOPTION_NO_RELIGION", tx("No religion")),
    ("GAMEOPTION_NO_ESPIONAGE", tx("No espionage")),
    ("GAMEOPTION_NO_LEAGUES", tx("No World Congress")),
];
/// Names for options that are only shown where the save lists them.
const OTHER: [(&str, &str); 8] = [
    ("GAMEOPTION_SIMULTANEOUS_TURNS", tx("Simultaneous turns")),
    ("GAMEOPTION_DYNAMIC_TURNS", tx("Dynamic turns")),
    ("GAMEOPTION_PITBOSS", tx("Pitboss server")),
    ("GAMEOPTION_DISABLE_START_BIAS", tx("No start bias")),
    ("GAMEOPTION_END_TURN_TIMER_ENABLED", tx("Turn timer")),
    ("GAMEOPTION_NO_TUTORIAL", tx("No tutorial")),
    ("GAMEOPTION_NO_CULTURE_OVERVIEW_UI", tx("Culture overview hidden")),
    ("GAMEOPTION_LOCK_MODS", tx("Lock mods")),
];
/// Which of `OPTIONS` only mean something with an expansion.
const EXPANSION: usize = 18;

fn option_name(id: &str) -> String {
    match OPTIONS.iter().chain(&OTHER).find(|o| o.0 == id) {
        Some(o) => o.1.to_string(),
        None => {
            let w: Vec<String> = id.trim_start_matches("GAMEOPTION_").split('_').map(|w| if w == "AI" { w.into() } else { w.to_lowercase() }).collect();
            let w = w.join(" ");
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}

struct Treasury {
    at: usize,
    turns: u32,
}

/// Every treasury block in the game state, in order, with the number of turns it covers.
fn treasuries(s: &[u8], turn: u32) -> Vec<Treasury> {
    let mut out = vec![];
    // The slowest game speed ends after 1,500 turns.
    if turn > 5_000 {
        return out;
    }
    let mut from = 0;
    let mut wrong = 0;
    // Before the two histories stand the block's version and nine numbers, gold first.
    while from + 48 <= s.len() {
        let Some(i) = s[from..].windows(4).position(|w| (w[0] == 1 || w[0] == 2) && w[1..] == [0, 0, 0]) else { break };
        let at = from + i;
        from = at + 1;
        let Some(n) = u32_at(s, at + 40).filter(|n| *n >= 3 && *n <= turn && *n + 1 >= turn) else { continue };
        let (balance, change) = (at + 44, at + 48 + n as usize * 4);
        if u32_at(s, change - 4) != Some(n) || change + n as usize * 4 > s.len() {
            continue;
        }
        let v = |base: usize, k: usize| u32_at(s, base + k * 4).unwrap_or(0) as i32;
        let grows = (1..n as usize).filter(|&k| v(balance, k).wrapping_sub(v(balance, k - 1)) == v(change, k)).count();
        if grows * 4 >= n as usize - 1 {
            out.push(Treasury { at: at + 4, turns: n });
            from = change + n as usize * 4;
        } else {
            // Real saves have a handful of look-alikes; many more mean a damaged or made-up file.
            wrong += 1;
            if wrong > 10_000 {
                return vec![];
            }
        }
    }
    out
}

/// Where each major civilization's gold is, by slot.
fn golds(state: &[u8], turn: u32, slots: &[u32], civs: Option<&[String]>) -> Vec<(usize, usize)> {
    let blocks = treasuries(state, turn);
    let named = |i: usize| civs.is_none_or(|c| !c[i].is_empty());
    let living = (0..SLOTS - 1).filter(|&i| matches!(slots[i], 1 | 3)).count();
    let fallen = (0..SLOTS - 1).filter(|&i| slots[i] == 2 && civs.is_some() && named(i)).count();
    // One each, and one for the barbarians. Players out of the game either all keep a history
    // of full length or none does; any other count leaves doubt about whose gold is whose.
    if blocks.len() != living + fallen + 1 && blocks.len() != living + 1 {
        return vec![];
    }
    let with_fallen = blocks.len() == living + fallen + 1;
    let majors = (0..MAJORS).filter(|&i| matches!(slots[i], 1 | 3) || (with_fallen && slots[i] == 2 && civs.is_some() && named(i)));
    majors.zip(&blocks).filter(|(_, b)| b.turns >= 3).map(|(i, b)| (i, b.at)).collect()
}

fn pretty(id: &str) -> String {
    super::civ6::pretty(id.split_once('_').map_or(id, |x| x.1), "")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (h, state) = split(d).ok_or(problem!(OtherFile, "not a Civilization V save"))?;
    let Header { turn, mode, words } = header(h).ok_or(problem!(Damaged, "this Civilization V save's settings could not be read"))?;
    let mut b = Builder::new(d);
    b.info(&["Game", "Turn"], turn);
    for (k, i) in [("Civilization", 0), ("Difficulty", 1), ("Current era", 3), ("Speed", 4), ("Map size", 5)] {
        b.info(&["Game", k], pretty(&words[i]));
    }
    let map = words[6].rsplit(['/', '\\']).next().unwrap_or("");
    b.info(&["Game", "Map"], map.rsplit_once('.').map_or(map, |x| x.0).replace('_', " "));
    if let Some(m) = u32_at(h, 4).filter(|v| *v >= 7).and([tx("Single player"), tx("Multiplayer"), tx("Hotseat")].get(mode as usize)) {
        b.info(&["Game", "Mode"], *m);
    }
    if let Some(at) = turn_limit(h, &words[6]) {
        b.ranged(&["Game", "Last turn"], 8 + at, Kind::U32, 0, i64::from(i32::MAX));
    }
    if let Some(at) = victories(h) {
        for (i, v) in VICTORIES.iter().enumerate() {
            b.field(&["Victory conditions", v], 8 + at + i, Kind::B8);
        }
    }
    if let Some((_, list, _)) = options(h) {
        let off_on = [("Off".to_string(), 0u64), ("On".to_string(), 1)];
        for o in &list {
            b.pick(&["Game options", &option_name(&o.id)], 8 + o.at, Kind::U32, &off_on);
        }
        let expansion = super::find_bytes(h, b"Expansion - ").is_some();
        let congress = super::find_bytes(h, b"Expansion - Brave New World").is_some();
        for (i, (id, name)) in OPTIONS.iter().enumerate() {
            let fits = i < EXPANSION || if *id == "GAMEOPTION_NO_LEAGUES" { congress } else { expansion };
            if fits && !list.iter().any(|o| o.id == *id) {
                b.option(&["Game options", name], vec!["Off".into(), "On".into()], id.to_string());
            }
        }
    }
    if let Some(slots) = states(h) {
        let civs = civilizations(h);
        let golds = golds(state, turn, &slots, civs.as_deref());
        for i in 0..MAJORS {
            let civ = match &civs {
                Some(c) => c[i].as_str(),
                // Older saves only name the first player's civilization.
                None if i == 0 => words[0].as_str(),
                None => "",
            };
            let gold = golds.iter().find(|g| g.0 == i);
            if slots[i] == 4 || (civ.is_empty() && gold.is_none()) {
                continue;
            }
            let name = if civ.is_empty() { format!("Player {}", i + 1) } else { pretty(civ) };
            let key = format!("{:02} {name}", i + 1);
            b.info(&["Civilizations", &key, "Civilization"], name);
            b.info(&["Civilizations", &key, "Played by"], ["", "AI", "Defeated", "Human"][slots[i] as usize]);
            if let Some((_, at)) = gold {
                b.ranged(&["Civilizations", &key, "Gold"], 8 + h.len() + at, Kind::CentsI32, 0, OPEN);
            }
        }
    }
    if b.is_empty() {
        return Err(problem!(Nothing, "nothing to edit was found in this Civilization V save").into());
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(add_options)))
}

/// Adds the options that were turned on and weren't in the save's list.
fn add_options(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (id, _) in chosen.iter().filter(|c| c.1 == "On") {
        let (h, _) = split(d).ok_or(problem!(Lost, "the save's settings could not be found again"))?;
        let (start, list, end) = options(h).ok_or(problem!(Lost, "the save's game options could not be found again"))?;
        let header_len = h.len() as u32;
        if list.iter().any(|o| o.id == **id) {
            continue;
        }
        let mut entry = (id.len() as u32).to_le_bytes().to_vec();
        entry.extend_from_slice(id.as_bytes());
        entry.extend_from_slice(&1u32.to_le_bytes());
        d[4..8].copy_from_slice(&(header_len + entry.len() as u32).to_le_bytes());
        d[8 + start..12 + start].copy_from_slice(&(list.len() as u32 + 1).to_le_bytes());
        d.splice(8 + end..8 + end, entry);
    }
    Ok(())
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn put(out: &mut Vec<u8>, v: u32) {
        out.extend_from_slice(&v.to_le_bytes());
    }

    fn put_text(out: &mut Vec<u8>, t: &str) {
        put(out, t.len() as u32);
        out.extend_from_slice(t.as_bytes());
    }

    /// A made-up header: three majors (a human, one AI, one out of the game) and a city state.
    fn sample_header(options: &[(&str, u32)]) -> Vec<u8> {
        let map = "Assets\\Maps\\Pangaea.lua";
        let mut h = b"CIV5".to_vec();
        put(&mut h, 8);
        put_text(&mut h, "1.0.3.279 (403694)");
        put_text(&mut h, "403694");
        put(&mut h, 6);
        h.push(0);
        for t in ["CIVILIZATION_GREECE", "HANDICAP_PRINCE", "ERA_ANCIENT", "ERA_CLASSICAL", "GAMESPEED_STANDARD", "WORLDSIZE_SMALL", map, "Expansion - Brave New World"] {
            put_text(&mut h, t);
        }
        put(&mut h, SLOTS as u32);
        for i in 0..SLOTS {
            put(&mut h, [3, 1, 2].get(i).copied().unwrap_or(if i == MAJORS || i == SLOTS - 1 { 1 } else { 4 }));
        }
        put(&mut h, SLOTS as u32);
        for i in 0..SLOTS {
            put_text(&mut h, ["CIVILIZATION_GREECE", "CIVILIZATION_AZTEC", "CIVILIZATION_ROME"].get(i).copied().unwrap_or(match i {
                MAJORS => "CIVILIZATION_MINOR",
                63 => "CIVILIZATION_BARBARIAN",
                _ => "",
            }));
        }
        put_text(&mut h, map);
        for v in [0, 500, 12, SLOTS as u32] {
            put(&mut h, v);
        }
        for t in ["TURNTIMER_MEDIUM", "TXT_KEY_TURNTIMER_MEDIUM", "Medium"] {
            put_text(&mut h, t);
        }
        h.extend([0; 21]);
        put(&mut h, 5);
        h.extend([1, 1, 0, 1, 1]);
        put(&mut h, SLOTS as u32);
        put(&mut h, options.len() as u32);
        for (id, on) in options {
            put_text(&mut h, id);
            put(&mut h, *on);
        }
        put(&mut h, SLOTS as u32);
        h
    }

    /// Five treasuries: the three majors', the city state's and the barbarians'.
    fn sample_state(blocks: usize) -> Vec<u8> {
        let mut s = vec![0xAB; 2000];
        for k in 0..blocks as u32 {
            put(&mut s, 1);
            put(&mut s, 500 * (k + 1) + 50);
            for v in [0, 2, 0, 0, 0, 0, 1, 0] {
                put(&mut s, v);
            }
            put(&mut s, 5);
            for t in 1..=5 {
                put(&mut s, 100 * (k + 1) * t);
            }
            put(&mut s, 5);
            for _ in 0..5 {
                put(&mut s, 100 * (k + 1));
            }
            s.extend([0xCD; 333]);
        }
        s
    }

    pub fn sample() -> Vec<u8> {
        use std::io::Write;
        let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(&sample_state(5)).unwrap();
        e.flush().unwrap();
        let z = e.get_ref();
        let mut out = sample_header(&[("GAMEOPTION_QUICK_COMBAT", 1), ("GAMEOPTION_MADE_UP", 0)]);
        put(&mut out, z.len() as u32);
        out.extend_from_slice(z);
        out
    }

    #[test]
    fn gold_turns_victories_and_options_are_edited() {
        let h = sample_header(&[("GAMEOPTION_QUICK_COMBAT", 1), ("GAMEOPTION_MADE_UP", 0)]);
        let d = join(&h, &sample_state(5));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Game"]["Last turn"], 500);
        assert_eq!(doc.view["Civilizations"]["01 Greece"], json!({"Civilization": "Greece", "Played by": "Human", "Gold": 5.5}));
        assert_eq!(doc.view["Civilizations"]["03 Rome"]["Gold"], 15.5);
        assert_eq!(doc.view["Civilizations"].as_object().unwrap().len(), 3);
        assert_eq!(doc.view["Victory conditions"]["Domination"], false);
        assert_eq!(doc.view["Game options"]["Made up"], "Off");
        doc.set("/Civilizations/02 Aztec/Gold", json!(1234)).unwrap();
        doc.set("/Game/Last turn", json!(700)).unwrap();
        doc.set("/Victory conditions/Domination", json!(true)).unwrap();
        doc.set("/Game options/Quick combat", json!("Off")).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert!(out.iter().zip(&d).filter(|(a, b)| a != b).count() <= 9);
        let back = parse(&out).unwrap();
        assert_eq!(*back.view, *doc.view);
    }

    #[test]
    fn an_option_the_save_does_not_list_is_added() {
        let h = sample_header(&[("GAMEOPTION_QUICK_COMBAT", 1)]);
        let d = join(&h, &sample_state(5));
        let mut doc = parse(&d).unwrap();
        doc.set("/Game options/No barbarians", json!("On")).unwrap();
        doc.set("/Game options/No espionage", json!("On")).unwrap();
        let out = doc.to_bytes().unwrap();
        let (h2, s2) = split(&out).unwrap();
        assert_eq!(s2, sample_state(5).as_slice());
        let want = sample_header(&[("GAMEOPTION_QUICK_COMBAT", 1), ("GAMEOPTION_NO_BARBARIANS", 1), ("GAMEOPTION_NO_ESPIONAGE", 1)]);
        let same = |other: &[(&str, u32)]| sample_header(other) == h2;
        assert!(h2 == want || same(&[("GAMEOPTION_QUICK_COMBAT", 1), ("GAMEOPTION_NO_ESPIONAGE", 1), ("GAMEOPTION_NO_BARBARIANS", 1)]));
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
    }

    #[test]
    fn gold_is_left_out_when_the_treasuries_do_not_add_up() {
        for blocks in [0, 2, 3, 6] {
            let d = join(&sample_header(&[]), &sample_state(blocks));
            let doc = parse(&d).unwrap();
            assert!(doc.view["Civilizations"]["01 Greece"].get("Gold").is_none(), "{blocks}");
        }
    }

    #[test]
    fn cut_off_files_are_refused_or_read() {
        let h = sample_header(&[("GAMEOPTION_QUICK_COMBAT", 1)]);
        for n in 0..h.len() {
            let _ = parse(&join(&h[..n], &sample_state(5)));
        }
        assert!(!looks(b"cIV5\xff\xff\xff\xff"));
    }

    /// Checking aid: opens each save of CIV5_SAVES (separated by `|`), edits it and checks the
    /// written file reads back with the edits and nothing else changed.
    #[test]
    #[ignore]
    fn real_saves() {
        use crate::formats::{decode_with, encode, Content, Options};
        for path in std::env::var("CIV5_SAVES").expect("CIV5_SAVES").split('|').map(std::path::PathBuf::from) {
            let raw = std::fs::read(&path).unwrap();
            let t = std::time::Instant::now();
            let mut d = decode_with(&raw, &Options::for_path(&path));
            let Content::Tree(doc) = &mut d.content else {
                println!("{path:?}: not a tree");
                continue;
            };
            println!("{path:?} {:?} {}", t.elapsed(), serde_json::to_string(&*doc.view).unwrap());
            let all: Vec<String> = doc.editable.iter().map(|(p, _)| p).collect();
            for p in &all {
                let now = doc.view.pointer(p).unwrap().clone();
                let new = match &now {
                    Value::Bool(b) => json!(!b),
                    Value::String(s) => json!(if s == "On" { "Off" } else { "On" }),
                    _ => json!(777),
                };
                doc.set(p, new).unwrap();
            }
            let want = doc.view.clone();
            let out = encode(&d.layers, &d.content).unwrap();
            let back = decode_with(&out, &Options::for_path(&path));
            let Content::Tree(back) = &back.content else { panic!("{path:?}: not a tree again") };
            assert_eq!(*back.view, *want, "{path:?}");
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
