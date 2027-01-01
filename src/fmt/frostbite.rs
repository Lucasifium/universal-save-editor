//! Profiles of the Battlefield games since Bad Company 2, and of Medal of Honor: Warfighter.
//!
//! All of them hold lists of named values, one after another: the number of values, then for
//! each its kind, the length of its name, the name, the length of its text and the text. The
//! statistics of the campaign are among them. The file is filled up with zeros to a fixed size,
//! and a CRC-32 started from 0x12345678 comes before it.
//!
//! - Battlefield 3, 4 and Warfighter (`PROF_SAVE_body`, `PROFSAVE`): the CRC, then the lists.
//! - Hardline (`PROFSAVE_CPY`): four more bytes in front.
//! - Battlefield 1 and V (`PROFSAVE`): a head of 26 bytes that starts with `FBCHUNKS`.
//! - Bad Company 2 (`GameSettings.bin`): the size of the lists in the head, and no CRC.

use super::bytes::{le32_or_0, put32, size_at};
use super::fields::{Builder, Checksum, Post};
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

pub const BAD_COMPANY_2: &str = "Battlefield: Bad Company 2 profile";
pub const BATTLEFIELD_3: &str = "Battlefield 3 profile";
pub const BATTLEFIELD_4: &str = "Battlefield 4 profile";
pub const HARDLINE: &str = "Battlefield Hardline profile";
pub const BATTLEFIELD_1: &str = "Battlefield 1 profile";
pub const BATTLEFIELD_V: &str = "Battlefield V profile";
pub const WARFIGHTER: &str = "Medal of Honor: Warfighter profile";

const CHUNKS: &[u8] = b"FBCHUNKS";
const CHUNKS_HEAD: usize = 26;
const HARDLINE_SIZE: usize = 1_024_004;
/// The head of Bad Company 2 is counted without its first 16 bytes.
const BC2_HEAD: usize = 16;
const START: u32 = 0x1234_5678;
/// The kind of a whole number, and of data that isn't text.
const NUMBER: u32 = 2;
const DATA: u32 = 5;

/// Each mission as the statistics call it, in the order of the campaign.
type Missions = &'static [(&'static str, &'static str)];
/// Each difficulty as the statistics call it.
type Levels = &'static [(&'static str, &'static str)];

const BC2_MISSIONS: Missions = &[
    ("01", "Operation Aurora"),
    ("02", "Cold War"),
    ("03", "Heart of Darkness"),
    ("03b", "Upriver"),
    ("04", "Crack the Sky"),
    ("04b", "Snowblind"),
    ("05", "Heavy Metal"),
    ("05b", "High Value Target"),
    ("06", "Sangre del Toro"),
    ("07", "No One Gets Left Behind"),
    ("08", "Zero Dark Thirty"),
    ("08b", "Force Multiplier"),
    ("09", "Airborne"),
];
const BF3_MISSIONS: Missions = &[
    ("ny", "Semper Fidelis"),
    ("eq", "Operation Swordbreaker"),
    ("e2", "Uprising"),
    ("j", "Going Hunting"),
    ("b", "Operation Guillotine"),
    ("p", "Comrades"),
    ("t", "Thunder Run"),
    ("tb", "Fear No Evil"),
    ("s", "Night Shift"),
    ("va", "Rock and a Hard Place"),
    ("vi", "Kaffarov"),
    ("f", "The Great Destroyer"),
];
const BF4_MISSIONS: Missions =
    &[("1", "Baku"), ("2", "Shanghai"), ("3", "South China Sea"), ("4", "Singapore"), ("5", "Kunlun Mountains"), ("7", "Tashgar"), ("8", "Suez")];
const HARDLINE_MISSIONS: Missions = &[
    ("00", "Prologue"),
    ("01", "Back to School"),
    ("02", "Checking Out"),
    ("03", "Gator Bait"),
    ("04", "Case Closed"),
    ("05", "Gauntlet"),
    ("06", "Out of Business"),
    ("07", "Glass Houses"),
    ("08", "Sovereign Land"),
    ("09", "Independence Day"),
    ("10", "Legacy"),
];
const BC2_LEVELS: Levels = &[("c", "Finished, easy"), ("n", "Finished, normal"), ("h", "Finished, hard")];
const BF3_LEVELS: Levels = &[("e", "Finished, easy"), ("m", "Finished, normal"), ("h", "Finished, hard")];
const BF4_LEVELS: Levels = &[("e", "Finished, easy"), ("n", "Finished, normal"), ("h", "Finished, hard")];
const HARDLINE_LEVELS: Levels = &[("e", "Finished, easy"), ("n", "Finished, normal"), ("h", "Finished, hard"), ("hc", "Finished, hardcore")];

/// A war story: its name, its folder and the chapters in it.
type Story = (&'static str, &'static str, &'static [&'static str]);

const BF1_STORIES: [Story; 7] = [
    ("Storm of Steel", "EP0_Prologue", &["SP_Prologue"]),
    ("Through Mud and Blood", "EP3_ThroughMudAndBlood", &["SP_TankAssault", "SP_FogOfWar", "SP_OutOfGas", "SP_SteelOnSteel"]),
    ("Friends in High Places", "EP1_FriendsInHighPlaces", &["SP_FlightSchool", "SP_TotalWar", "SP_CarryYourFriend", "SP_Blitz"]),
    ("Avanti Savoia!", "EP4_Avanti", &["SP_Arditi", "SP_SearchRescue"]),
    ("The Runner", "EP5_TheRunner", &["SP_Gallipoli", "SP_TheRunaround", "SP_SavingALife"]),
    ("Nothing Is Written", "EP2_NothingIsWritten", &["SP_HearTheDesert", "SP_HiddenInPlainSight", "SP_YoungMensWork"]),
    ("Epilogue", "EP6_Epilogue", &["SP_Epilogue"]),
];
const BFV_STORIES: [Story; 5] = [
    ("Prologue", "Prologue", &["SP_Prologue"]),
    ("Nordlys", "Nordlys", &["SP_FactorySabotage", "SP_AloneOnMountain", "SP_FjordAssault"]),
    ("Tirailleur", "Tirailleurs", &["SP_Liberte", "SP_Egalite", "SP_Fraternite"]),
    ("Under No Flag", "StrengthGuile", &["SP_CovertLanding", "SP_BehindEnemyLines", "SP_AirbaseDefend"]),
    ("The Last Tiger", "LastTiger", &["SP_CathedralDefend", "SP_RetakeCity", "SP_TigerRetreat"]),
];

/// Where the CRC is, if there is one, and where the first list starts.
fn head(d: &[u8]) -> Option<(Option<usize>, usize)> {
    let (sum, lists) = if d.starts_with(CHUNKS) {
        (Some(CHUNKS_HEAD), CHUNKS_HEAD + 4)
    } else if d.starts_with(&[8, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 13, 0, 0, 0]) && size_at(d, 12)?.checked_add(BC2_HEAD)? == d.len() {
        (None, BC2_HEAD)
    } else if d.len() == HARDLINE_SIZE {
        (Some(4), 8)
    } else if d.len() == HARDLINE_SIZE - 4 {
        (Some(0), 4)
    } else {
        return None;
    };
    let data = d.get(lists..)?;
    sum.is_none_or(|at| le32_or_0(d, at) == crc(data)).then_some((sum, lists))
}

fn crc(d: &[u8]) -> u32 {
    !super::crc32_raw(!START, d)
}

pub fn looks(d: &[u8]) -> bool {
    head(d).is_some()
}

/// A named value of the profile.
struct Entry<'a> {
    kind: u32,
    /// The list it is in, by where that list starts.
    list: usize,
    /// From its kind to its last byte.
    all: Range<usize>,
    name: &'a str,
    text: &'a str,
}

/// Reads the lists up to the first bytes that aren't one: some games keep more after them.
fn entries(d: &[u8], mut at: usize) -> Vec<Entry<'_>> {
    let mut found = Vec::new();
    while let Some(count) = size_at(d, at).filter(|n| *n <= 20_000) {
        let list = at;
        at += 4;
        for _ in 0..count {
            let Some((entry, end)) = entry(d, list, at) else { return found };
            found.push(entry);
            at = end;
        }
    }
    found
}

fn entry(d: &[u8], list: usize, start: usize) -> Option<(Entry<'_>, usize)> {
    let kind = le32_or_0(d, start);
    let (name, at) = sized(d, start + 4)?;
    let (text, end) = sized(d, at)?;
    let name = std::str::from_utf8(name.strip_suffix(b"\0")?).ok()?;
    let text = if kind == DATA { "" } else { std::str::from_utf8(text.strip_suffix(b"\0")?).unwrap_or_default() };
    ((1..=DATA).contains(&kind) && !name.is_empty()).then_some((Entry { kind, list, all: start..end, name, text }, end))
}

fn sized(d: &[u8], at: usize) -> Option<(&[u8], usize)> {
    let end = (at + 4).checked_add(size_at(d, at)?)?;
    Some((d.get(at + 4..end)?, end))
}

fn find<'a, 'b>(all: &'b [Entry<'a>], name: &str) -> Option<&'b Entry<'a>> {
    all.iter().find(|e| e.name == name)
}

/// Every statistic is kept as a decimal with six places, even one that only counts.
fn number(all: &[Entry], name: &str) -> Option<i64> {
    find(all, name)?.text.parse::<f64>().ok().filter(|v| (0.0..1e9).contains(v)).map(|v| v as i64)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (_, lists) = head(d).ok_or(problem!(OtherFile, "not a Battlefield profile"))?;
    let all = &entries(d, lists)[..];
    let mut b = Builder::new(d);
    let has = |name| find(all, name).is_some();
    let kind = if has("sp01h_00") {
        missions(&mut b, all, BC2_MISSIONS, BC2_LEVELS, |level, mission| format!("sp{mission}{level}_00"));
        statistics(&mut b, all, &[("Kills", "kills"), ("Deaths", "deaths"), ("Score", "sc_general")]);
        BAD_COMPANY_2
    } else if has("lcsphspny_00") {
        difficulty(&mut b, all);
        missions(&mut b, all, BF3_MISSIONS, BF3_LEVELS, |level, mission| format!("lcsp{level}sp{mission}_00"));
        statistics(&mut b, all, &[("Kills", "c___k_g"), ("Score", "sc_sp")]);
        BATTLEFIELD_3
    } else if has("lcsphsp1_00") {
        difficulty(&mut b, all);
        missions(&mut b, all, BF4_MISSIONS, BF4_LEVELS, |level, mission| format!("lcsp{level}sp{mission}_00"));
        statistics(&mut b, all, &[("Score", "sc_sp")]);
        BATTLEFIELD_4
    } else if has("lcsphsp01_00") {
        missions(&mut b, all, HARDLINE_MISSIONS, HARDLINE_LEVELS, |level, mission| format!("lcsp{level}sp{mission}_00"));
        HARDLINE
    } else if has("DoorBreachSaveVersion") {
        statistics(&mut b, all, &[("Kills", "c___k_g"), ("Headshots", "c___hsh_g"), ("Market stalls smashed", "MarketStallsSmashed")]);
        if let Some(on) = number(all, "DoorBreachSaveAllUnlocked") {
            b.choose_at(&["Campaign", "All door breaching tools"], on != 0, "=DoorBreachSaveAllUnlocked".into());
        }
        WARFIGHTER
    } else if has("CDURMSP_Gallipoli") {
        stories(&mut b, all, &BF1_STORIES);
        manuals(&mut b, all);
        BATTLEFIELD_1
    } else if has("CDURMSP_Liberte") {
        stories(&mut b, all, &BFV_STORIES);
        BATTLEFIELD_V
    } else {
        return Err(problem!(Missing, "This profile has no campaign in it").into());
    };
    if b.is_empty() {
        return Err(problem!(Missing, "This profile has no campaign in it").into());
    }
    Ok(b.finish_with(kind, Checksum::None, Some(write as Post)))
}

const DIFFICULTIES: [&str; 3] = ["Easy", "Normal", "Hard"];

fn difficulty(b: &mut Builder, all: &[Entry]) {
    let now = number(all, "CampaignDifficulty").and_then(|n| usize::try_from(n).ok());
    if let Some(now) = now.filter(|n| *n < DIFFICULTIES.len()) {
        b.option_at(&["Campaign", "Difficulty"], DIFFICULTIES.map(String::from).to_vec(), now, "#CampaignDifficulty".into());
    }
}

/// How often each mission was finished on each difficulty.
fn missions(b: &mut Builder, all: &[Entry], missions: Missions, levels: Levels, stat: impl Fn(&str, &str) -> String) {
    for (i, (id, title)) in missions.iter().enumerate() {
        let row = (i + 1).to_string();
        b.info(&["Missions", &row, "Title"], *title);
        for (level, label) in levels {
            let name = stat(level, id);
            if let Some(n) = number(all, &name) {
                b.count(&["Missions", &row, label], n, 0, 99.max(n), format!("={name}"));
            }
        }
    }
}

fn statistics(b: &mut Builder, all: &[Entry], wanted: &[(&str, &str)]) {
    for (label, name) in wanted {
        if let Some(n) = number(all, name) {
            b.count(&["Statistics", label], n, 0, 9_999_999.max(n), format!("={name}"));
        }
    }
}

/// A finished chapter has a value of its own, which is missing for the others.
fn stories(b: &mut Builder, all: &[Entry], stories: &[Story]) {
    for (story, folder, chapters) in stories {
        for chapter in *chapters {
            let name = format!("Levels/SP/{folder}/{chapter}/{chapter}_completed");
            let done = number(all, &name).is_some_and(|n| n != 0);
            b.choose_at(&["War stories", &format!("{story}: {}", spaced(chapter)), "Finished"], done, format!("+{name}"));
        }
    }
}

/// "SP_FogOfWar" as "Fog of War".
fn spaced(chapter: &str) -> String {
    let mut out = String::new();
    for c in chapter.trim_start_matches("SP_").chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.push(c);
    }
    let out = [" Of ", " On ", " The ", " In ", " A "].iter().fold(out, |t, w| t.replace(w, &w.to_lowercase()));
    [("Mens", "Men's"), ("Search Rescue", "Search and Rescue"), ("on Mountain", "on the Mountain"), ("Liberte", "Liberté"), ("Egalite", "Égalité"), ("Fraternite", "Fraternité")]
        .iter()
        .fold(out, |t, (from, to)| t.replace(from, to))
}

/// The field manuals: `ct_col_ep3b_02` is the second one of the second chapter of the third story.
fn manuals(b: &mut Builder, all: &[Entry]) {
    let mut found: Vec<_> = all
        .iter()
        .filter_map(|e| {
            let id = e.name.strip_prefix("ct_col_ep")?.as_bytes();
            let [story @ b'1'..=b'5', chapter @ b'a'..=b'd', b'_', b'0', n @ b'1'..=b'9'] = id else { return None };
            let folder = format!("EP{}_", *story as char);
            let story = BF1_STORIES.iter().find(|s| s.1.starts_with(&folder))?.0;
            Some((story, format!("chapter {}, manual {}", chapter - b'a' + 1, *n as char), e))
        })
        .collect();
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    for (story, title, e) in found {
        b.choose_at(&["Field manuals", &format!("{story}: {title}"), "Found"], !e.text.starts_with('0'), format!("={}", e.name));
    }
}

/// Each edit names a value behind a sign: `=` sets it, `#` sets it to the place of the choice in
/// the list of difficulties, and `+` adds or removes it.
fn write(d: &mut Vec<u8>, edits: &[(Arc<str>, String)]) -> Result<(), String> {
    let damaged = "This profile is damaged.";
    let (sum, lists) = head(d).ok_or(damaged)?;
    let size = d.len();
    for (tag, value) in edits {
        let (sign, name) = tag.split_at_checked(1).ok_or(damaged)?;
        let all = entries(d, lists);
        let now = find(&all, name);
        let value = match (value.as_str(), sign) {
            ("true", _) => 1,
            ("false", _) => 0,
            (choice, "#") => DIFFICULTIES.iter().position(|n| *n == choice).ok_or(damaged)? as i64,
            (n, _) => n.parse::<f64>().map_err(|_| damaged)? as i64,
        };
        match (sign, now) {
            ("+", None) if value == 0 => {}
            ("+", None) => {
                // Next to the difficulty, where the game keeps them.
                let near = find(&all, "SpDifficulty").or_else(|| all.last()).ok_or(damaged)?;
                let (list, at) = (near.list, near.all.end);
                let count = le32_or_0(d, list) + 1;
                put32(d, list, count);
                d.splice(at..at, build(NUMBER, name, "1"));
            }
            ("+", Some(e)) if value == 0 => {
                let (list, all) = (e.list, e.all.clone());
                let count = le32_or_0(d, list) - 1;
                put32(d, list, count);
                d.drain(all);
            }
            (_, Some(e)) => {
                let text = if e.text.contains('.') { format!("{value}.000000") } else { value.to_string() };
                let (all, new) = (e.all.clone(), build(e.kind, name, &text));
                d.splice(all, new);
            }
            _ => return Err(damaged.into()),
        }
    }
    let Some(sum) = sum else {
        let size = (d.len() - BC2_HEAD) as u32;
        put32(d, 12, size);
        return Ok(());
    };
    if d.len() > size && d[size..].iter().any(|b| *b != 0) {
        return Err(problem!(NoRoom, "There is no room left in this profile").into());
    }
    d.resize(size, 0);
    let crc = crc(&d[lists..]);
    put32(d, sum, crc);
    Ok(())
}

fn build(kind: u32, name: &str, text: &str) -> Vec<u8> {
    let mut out = kind.to_le_bytes().to_vec();
    for part in [name, text] {
        out.extend((part.len() as u32 + 1).to_le_bytes());
        out.extend(part.as_bytes());
        out.push(0);
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const ZERO: &str = "0.000000";

    fn lists(campaign: &[(u32, &str, &str)]) -> Vec<u8> {
        let mut out = vec![0; 16];
        for list in [&[(2, "AimAssist", "1")][..], campaign, &[(5, "body", "level data")]] {
            out.extend((list.len() as u32).to_le_bytes());
            out.extend(list.iter().flat_map(|(kind, name, text)| build(*kind, name, text)));
        }
        out
    }

    fn sealed(head: &[u8], size: usize, lists: &[u8]) -> Vec<u8> {
        let mut data = lists.to_vec();
        data.resize(size - head.len() - 4, 0);
        [head, &crc(&data).to_le_bytes(), &data].concat()
    }

    pub fn battlefield_3() -> Vec<u8> {
        sealed(&[], HARDLINE_SIZE - 4, &lists(&[(4, "CampaignDifficulty", "2"), (4, "lcsphspny_00", "1.000000"), (4, "lcspespny_00", ZERO), (4, "c___k_g", "622.000000")]))
    }

    pub fn battlefield_4() -> Vec<u8> {
        sealed(&[], HARDLINE_SIZE - 4, &lists(&[(2, "CampaignDifficulty", "1"), (1, "lcsphsp1_00", ZERO), (1, "sc_sp", "98475.000000")]))
    }

    pub fn hardline() -> Vec<u8> {
        sealed(&[0x1A, 0x96, 14, 16], HARDLINE_SIZE, &lists(&[(1, "lcsphsp01_00", ZERO), (1, "lcsphcsp01_00", ZERO)]))
    }

    pub fn warfighter() -> Vec<u8> {
        sealed(&[], HARDLINE_SIZE - 4, &lists(&[(4, "DoorBreachSaveVersion", "0"), (4, "DoorBreachSaveAllUnlocked", "0"), (4, "c___k_g", "46.000000"), (4, "MarketStallsSmashed", "4.000000")]))
    }

    fn chunks(campaign: &[(u32, &str, &str)]) -> Vec<u8> {
        sealed(&[CHUNKS, &[1, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x16, 0, 0, 0]].concat(), 60_000, &lists(campaign))
    }

    pub fn battlefield_1() -> Vec<u8> {
        chunks(&[
            (2, "SpDifficulty", "1"),
            (2, "Levels/SP/EP3_ThroughMudAndBlood/SP_FogOfWar/SP_FogOfWar_completed", "1"),
            (1, "CDURMSP_Gallipoli", ZERO),
            (1, "ct_col_ep3b_02", ZERO),
        ])
    }

    pub fn battlefield_v() -> Vec<u8> {
        chunks(&[(2, "SpDifficulty", "1"), (1, "CDURMSP_Liberte", ZERO)])
    }

    pub fn bad_company_2() -> Vec<u8> {
        let lists = lists(&[(3, "sp01h_00", "1.000000"), (3, "sp08bc_00", ZERO), (3, "kills", "983.000000")]);
        [&[8, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 13, 0, 0, 0][..], &(lists.len() as u32).to_le_bytes(), &lists].concat()
    }

    fn change(d: &[u8], kind: &str, edits: &[(&str, serde_json::Value)]) -> Vec<u8> {
        let mut doc = parse(d).unwrap();
        assert_eq!(doc.kind_name, kind);
        assert_eq!(doc.to_bytes().unwrap(), d);
        for (path, value) in edits {
            assert_ne!(doc.view.pointer(path), Some(value), "{path}");
            doc.set(path, value.clone()).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        out
    }

    #[test]
    fn missions_are_finished_in_every_game() {
        let out = change(&battlefield_3(), BATTLEFIELD_3, &[("/Campaign/Difficulty", "Easy".into()), ("/Missions/1/Finished, easy", 12.into()), ("/Statistics/Kills", 5000.into())]);
        assert_eq!(out.len(), battlefield_3().len());
        change(&battlefield_4(), BATTLEFIELD_4, &[("/Missions/1/Finished, hard", 1.into()), ("/Statistics/Score", 5.into())]);
        change(&hardline(), HARDLINE, &[("/Missions/2/Finished, hardcore", 1.into())]);
        change(&warfighter(), WARFIGHTER, &[("/Campaign/All door breaching tools", true.into()), ("/Statistics/Market stalls smashed", 100.into())]);
        let out = change(&bad_company_2(), BAD_COMPANY_2, &[("/Missions/12/Finished, easy", 10.into()), ("/Statistics/Kills", 9.into())]);
        assert_eq!(out.len(), bad_company_2().len() - 1);
    }

    #[test]
    fn war_stories_are_added_and_removed() {
        let edits = [("/War stories/Through Mud and Blood: Steel on Steel/Finished", true.into()), ("/War stories/Through Mud and Blood: Fog of War/Finished", false.into()), ("/Field manuals/Through Mud and Blood: chapter 2, manual 2/Found", true.into())];
        let out = change(&battlefield_1(), BATTLEFIELD_1, &edits);
        assert_eq!(change(&out, BATTLEFIELD_1, &[(edits[0].0, false.into()), (edits[1].0, true.into()), (edits[2].0, false.into())]), battlefield_1());
        change(&battlefield_v(), BATTLEFIELD_V, &[("/War stories/Nordlys: Fjord Assault/Finished", true.into())]);
    }

    #[test]
    fn damaged_profiles_are_refused() {
        let mut d = battlefield_3();
        d[40] ^= 1;
        assert!(!looks(&d));
        assert!(parse(&chunks(&[(2, "SpDifficulty", "1")])).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("PROFSAVE", &battlefield_1(), 30);
        crate::edit_fuzz::edits_hold("GameSettings.bin", &bad_company_2(), 30);
    }
}
