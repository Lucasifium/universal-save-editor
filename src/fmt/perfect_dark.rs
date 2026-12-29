//! Perfect Dark saves of the Nintendo 64: the cartridge's own memory (2,048 bytes) or the game's
//! note on a Controller Pak.
//!
//! Both are a row of files. A file has 16 bytes in front (two pairs of checks, its kind, how long
//! its body and the whole file are, and whether it is in use), then a body where every value takes
//! as few bits as it can, and then the start of the body once more until the file is full. The
//! layout and the check are the ones of PDSaveEditor (MIT, see THIRD_PARTY_NOTICES).

use super::bytes::le32;
use super::fields::{Builder, Checksum, Kind};
use super::mpk;
use crate::tree::TreeDoc;

pub const KIND: &str = "Perfect Dark save";

/// The cartridge's memory, and the 28 pages the game takes on a Controller Pak.
const SIZES: [usize; 2] = [2048, 28 * 256];
const HEAD: usize = 16;

fn be16(d: &[u8], at: usize) -> usize {
    usize::from(u16::from_be_bytes([d[at], d[at + 1]]))
}

/// The two checks over some bytes, the way the game makes them from its random numbers.
fn check(d: &[u8]) -> [u8; 4] {
    let mut seed: u64 = 0x8F80_9F47_3108_B3C1;
    let mut salt = 0u32;
    let mut next = |b: u8, step: u32| {
        let s = seed.wrapping_add(u64::from(b) << (salt & 15));
        salt += step;
        let s = ((s << 63 >> 31) | (s << 31 >> 32)) ^ (s << 44 >> 32);
        seed = ((s >> 20) & 0xFFF) ^ s;
        seed as u16
    };
    let a = d.iter().fold(0, |sum, b| sum ^ next(*b, 7));
    let b = d.iter().rev().fold(0, |sum, b| sum ^ next(*b, 3));
    let ([a, c], [b, e]) = (a.to_be_bytes(), b.to_be_bytes());
    [a, c, b, e]
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    Agent,
    Player,
}

/// A file that is in use: where its body is, how long that is and how much room it has.
struct File {
    what: What,
    body: usize,
    len: usize,
    room: usize,
}

fn header(d: &[u8], at: usize) -> bool {
    at + HEAD <= d.len() && d[at..at + 4] == check(&d[at + 8..at + HEAD])
}

fn files(d: &[u8]) -> Vec<File> {
    let (mut at, mut out) = (0, vec![]);
    while header(d, at) {
        let (kind, sizes) = (be16(d, at + 8) >> 7, (be16(d, at + 9), be16(d, at + 10)));
        let (len, whole) = (sizes.0 >> 4 & 0x7FF, sizes.1 & 0xFFF);
        if whole < HEAD + len || at + whole > d.len() {
            break;
        }
        let what = match (kind, len) {
            (0x80, 160) => Some(What::Agent),
            (0x20, 78) => Some(What::Player),
            _ => None,
        };
        let body = at + HEAD;
        if let Some(what) = what.filter(|_| d[at + 15] & 4 != 0 && d[at + 4..at + 8] == check(&d[body..body + len])) {
            out.push(File { what, body, len, room: whole - HEAD });
        }
        at += whole;
    }
    out
}

/// The missions, in the order of the save.
const MISSIONS: [&str; 21] = [
    "dataDyne Central: Defection",
    "dataDyne Research: Investigation",
    "dataDyne Central: Extraction",
    "Carrington Villa: Hostage One",
    "Chicago: Stealth",
    "G5 Building: Reconnaissance",
    "Area 51: Infiltration",
    "Area 51: Rescue",
    "Area 51: Escape",
    "Air Base: Espionage",
    "Air Force One: Antiterrorism",
    "Crash Site: Confrontation",
    "Pelagic II: Exploration",
    "Deep Sea: Nullify Threat",
    "Carrington Institute: Defense",
    "Attack Ship: Covert Assault",
    "Skedar Ruins: Battle Shrine",
    "Mr. Blonde's Revenge",
    "Maian SOS",
    "WAR!",
    "The Duel",
];
const LEVELS: [&str; 3] = ["Agent", "Special Agent", "Perfect Agent"];
/// The weapons of the firing range, in the order of the save.
const WEAPONS: [&str; 32] = [
    "Falcon 2",
    "Falcon 2 (scope)",
    "Falcon 2 (silencer)",
    "MagSec 4",
    "Mauler",
    "Phoenix",
    "DY357 Magnum",
    "DY357-LX",
    "CMP150",
    "Cyclone",
    "Callisto NTG",
    "RC-P120",
    "Laptop Gun",
    "Dragon",
    "K7 Avenger",
    "AR34",
    "SuperDragon",
    "Shotgun",
    "Sniper Rifle",
    "FarSight XR-20",
    "Crossbow",
    "Tranquilizer",
    "Reaper",
    "Devastator",
    "Rocket Launcher",
    "Slayer",
    "Combat Knife",
    "Laser",
    "Grenade",
    "Timed Mine",
    "Proximity Mine",
    "Remote Mine",
];

/// What the screen shows of a file: the place, the first bit in the body, how many bits, the
/// highest number.
struct Bits {
    path: [String; 3],
    at: usize,
    width: usize,
    most: u32,
}

fn all_bits(width: usize) -> u32 {
    u32::MAX >> (32 - width)
}

fn agent() -> Vec<Bits> {
    let mut out = vec![];
    let mut one = |group: &str, name: String, col: &str, at: usize, width: usize, most: u32| {
        out.push(Bits { path: [group.into(), name, col.into()], at, width, most });
    };
    one("General", "Play time (seconds)".into(), "", 85, 32, u32::MAX);
    one("General", "Sound volume".into(), "", 124, 6, 40);
    one("General", "Music volume".into(), "", 130, 6, 40);
    for (i, m) in MISSIONS.iter().enumerate() {
        for (j, l) in LEVELS.iter().enumerate() {
            one("Best times", m.to_string(), l, 240 + 12 * (3 * i + j), 12, 0xFFF);
            // The last mission is the first bit.
            one("Co-operative missions", m.to_string(), l, 1116 + 21 * j + 20 - i, 1, 1);
        }
    }
    for i in 0..30 {
        for p in 0..4 {
            one("Challenges", format!("Challenge {}", i + 1), &format!("{} players", p + 1).replace("1 players", "1 player"), 996 + 4 * i + p, 1, 1);
        }
    }
    for (i, w) in WEAPONS.iter().enumerate() {
        // Four medals to a byte and eight weapons to a byte, the first one in the lowest bits.
        one("Weapons", w.to_string(), "Medal", 1179 + (i / 4) * 8 + 6 - 2 * (i % 4), 2, 3);
        one("Weapons", w.to_string(), "Found", 1245 + (i / 8) * 8 + 7 - i % 8, 1, 1);
    }
    out
}

fn player() -> Vec<Bits> {
    let mut out = vec![];
    let mut at = 80;
    for (name, width) in [
        ("Play time (seconds)", 28),
        ("", 7 + 7 + 20 + 8),
        ("Kills", 20),
        ("Deaths", 20),
        ("Games played", 19),
        ("Games won", 19),
        ("Games lost", 19),
        ("", 25 + 10 + 26 + 26),
        ("Headshots", 20),
        ("Ammo used", 30),
        ("Accuracy medals", 18),
        ("Headshot medals", 18),
        ("KillMaster medals", 18),
        ("Survivor medals", 16),
    ] {
        if !name.is_empty() {
            out.push(Bits { path: [name.into(), String::new(), String::new()], at, width, most: all_bits(width) });
        }
        at += width;
    }
    out
}

fn shown(what: What) -> Vec<Bits> {
    match what {
        What::Agent => agent(),
        What::Player => player(),
    }
}

fn get(body: &[u8], b: &Bits) -> u32 {
    (b.at..b.at + b.width).fold(0, |n, i| n << 1 | u32::from(body[i / 8] >> (7 - i % 8) & 1))
}

fn set(body: &mut [u8], b: &Bits, n: u32) {
    for (k, i) in (b.at..b.at + b.width).enumerate() {
        let on = n >> (b.width - 1 - k) & 1;
        body[i / 8] = body[i / 8] & !(0x80 >> (i % 8)) | (on as u8) << (7 - i % 8);
    }
}

/// Every value shown, four bytes each.
fn numbers(d: &[u8], files: &[File]) -> Vec<u8> {
    let of = |f: &File| shown(f.what).iter().flat_map(|b| get(&d[f.body..f.body + f.len], b).to_le_bytes()).collect::<Vec<_>>();
    files.iter().flat_map(of).collect()
}

fn put(file: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = file.to_vec();
    let mut new = new.chunks_exact(4).map(|n| le32(n, 0));
    for f in files(file) {
        let mut body = file[f.body..f.body + f.len].to_vec();
        for b in shown(f.what) {
            set(&mut body, &b, new.next().unwrap_or_default());
        }
        if body == file[f.body..f.body + f.len] {
            continue;
        }
        for i in 0..f.room {
            out[f.body + i] = body[i % f.len];
        }
        let head = f.body - HEAD;
        let sum = check(&body);
        out[head + 4..head + 8].copy_from_slice(&sum);
        let sum = check(&out[head + 8..head + HEAD]);
        out[head..head + 4].copy_from_slice(&sum);
    }
    out
}

fn is_dark(code: &[u8; 4]) -> bool {
    code.starts_with(b"NPD")
}

/// The game's files: the save itself, or its note on a Controller Pak.
fn open(d: &[u8]) -> Option<Vec<u8>> {
    let row = if SIZES.contains(&d.len()) { d.to_vec() } else { mpk::take(d, is_dark, false)?.1 };
    (row.len() >= HEAD && header(&row, 0) && !files(&row).is_empty()).then_some(row)
}

fn put_back(outer: &[u8], new: &[u8]) -> Vec<u8> {
    match open(outer) {
        Some(row) if row.len() == outer.len() => put(&row, new),
        Some(row) => mpk::put(outer, &put(&row, new), is_dark, false),
        None => vec![],
    }
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

pub fn parse(save: &[u8]) -> Result<TreeDoc, String> {
    let d = &open(save).ok_or("not a Perfect Dark save with an agent")?;
    let files = files(d);
    let inner = numbers(d, &files);
    let mut b = Builder::new(&inner);
    b.inside(save, put_back);
    let (mut at, mut agents, mut players) = (0, 0, 0);
    for f in &files {
        let name: String = d[f.body..f.body + 10].iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect();
        // An agent is a slot of its own, and the players are the rows of one table.
        let place = match f.what {
            What::Agent => {
                agents += 1;
                vec![format!("Slot {agents}")]
            }
            What::Player => {
                players += 1;
                vec!["Combat Simulator players".to_string(), format!("Player {players}")]
            }
        };
        let place: Vec<&str> = place.iter().map(String::as_str).collect();
        let general = (f.what == What::Agent).then_some("General");
        b.info(&place.iter().copied().chain(general).chain(["Name"]).collect::<Vec<_>>(), name);
        for v in shown(f.what) {
            let mut path = place.clone();
            path.extend(v.path.iter().map(String::as_str).filter(|p| !p.is_empty()));
            if v.width == 1 {
                b.field(&path, at, Kind::B32);
            } else {
                b.ranged(&path, at, Kind::U32, 0, i64::from(v.most));
            }
            at += 4;
        }
    }
    b.info(&["Info", "Files in use"], files.len());
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up note with one agent and one player, and a file that was deleted before them.
#[cfg(test)]
pub(crate) fn sample() -> Vec<u8> {
    let mut d = vec![0; SIZES[1]];
    let mut at = 0;
    for (kind, len, whole, used, name) in [(0x20u32, 78u32, 96u32, 0u8, ""), (0x80, 160, 192, 4, "Player"), (0x20, 78, 96, 4, "Player")] {
        d[at + 16..at + 16 + name.len()].copy_from_slice(name.as_bytes());
        d.copy_within(at + 16..at + whole as usize - len as usize, at + 16 + len as usize);
        let bits = kind << 23 | len << 12 | whole;
        d[at + 8..at + 12].copy_from_slice(&bits.to_be_bytes());
        d[at + 15] = used;
        let sum = check(&d[at + 16..at + 16 + len as usize]);
        d[at + 4..at + 8].copy_from_slice(&sum);
        let sum = check(&d[at + 8..at + 16]);
        d[at..at + 4].copy_from_slice(&sum);
        at += whole as usize;
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_moves_no_other_bit() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        for (path, v) in [
            ("/Slot 1/Best times/The Duel/Perfect Agent", 4095.into()),
            ("/Slot 1/Co-operative missions/WAR!/Agent", true.into()),
            ("/Slot 1/Weapons/Remote Mine/Medal", 3.into()),
            ("/Slot 1/Weapons/Remote Mine/Found", true.into()),
            ("/Combat Simulator players/Player 1/Survivor medals", 407.into()),
        ] {
            doc.set(path, v).unwrap();
        }
        let new = doc.to_bytes().unwrap();
        let on = |a: usize, b: usize| new[a..b].iter().map(|x| x.count_ones()).sum::<u32>();
        let agent = 96 + 16;
        assert_eq!((on(agent + 10, agent + 160), on(304 + 10, 304 + 78)), (12 + 1 + 2 + 1, 407u32.count_ones()));
        let again = parse(&new).unwrap();
        assert_eq!(again.view["Slot 1"]["Weapons"]["Remote Mine"]["Medal"], 3);
        assert_eq!(again.view["Slot 1"]["Best times"]["The Duel"]["Perfect Agent"], 4095);
        let mut bad = new;
        bad[96 + 20] ^= 1;
        assert_eq!(files(&bad).len(), 1);
    }

    #[test]
    fn a_pak_keeps_its_other_notes() {
        let pak = mpk::build(&[(*b"NSFE", vec![7; 256]), (*b"NPDE", sample())]);
        let mut doc = parse(&pak).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), pak);
        doc.set("/Slot 1/Best times/The Duel/Agent", 77.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(mpk::take(&new, |c| c == b"NSFE", false), mpk::take(&pak, |c| c == b"NSFE", false));
        assert_eq!(parse(&new).unwrap().view["Slot 1"]["Best times"]["The Duel"]["Agent"], 77);
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Perfect Dark", &sample(), 40);
    }
}
