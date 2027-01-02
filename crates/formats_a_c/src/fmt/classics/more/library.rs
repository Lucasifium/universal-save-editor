//! New Super Mario Bros., Mario Kart Wii, three Ratchet & Clank games, The Simpsons: Road Rage,
//! Hulk: Ultimate Destruction, Crash Tag Team Racing, Code: Veronica X and two TimeSplitters games,
//! for the same table (see the parent modules).
//!
//! The parts of a Ratchet & Clank save and their check follow the GPL-3.0 save editor of
//! chaoticgd/wrench (see THIRD_PARTY_NOTICES.md).

use super::*;

pub const BROS: &str = "New Super Mario Bros. save";
pub const KARTS: &str = "Mario Kart Wii save";
pub const COMMANDO: &str = "Ratchet & Clank: Going Commando save";
pub const ARSENAL: &str = "Ratchet & Clank: Up Your Arsenal save";
pub const DEADLOCKED: &str = "Ratchet: Deadlocked save";
pub const RAGE: &str = "The Simpsons: Road Rage save";
pub const HULK: &str = "Hulk: Ultimate Destruction save";
pub const TAG_TEAM: &str = "Crash Tag Team Racing save";
pub const VERONICA: &str = "Resident Evil Code: Veronica X save";
pub const SPLITTERS_2: &str = "TimeSplitters 2 save";
pub const FUTURE: &str = "TimeSplitters: Future Perfect save";

/// Slots a game writes more than once: how long one is, where each starts, how far away the
/// copies of all of them are, and how to tell and make its check.
pub struct Copied {
    pub size: usize,
    pub starts: &'static [usize],
    pub copies: &'static [usize],
    pub good: fn(&[u8]) -> bool,
    pub seal: fn(&mut [u8]),
}

const MARIO_BROS: Copied = Copied { size: 0x252, starts: &[0x100, 0x380, 0x600], copies: &[0, 0x1000], good: bros_good, seal: bros_seal };

/// The first good copy of each slot in use.
pub fn copied_slots(d: &[u8], c: &Copied, used: impl Fn(&[u8]) -> bool) -> Vec<(String, usize)> {
    let slot = |start: usize| c.copies.iter().map(|o| start + o).find(|at| d.get(*at..at + c.size).is_some_and(c.good));
    let used = |at: &usize| used(&d[*at..at + c.size]);
    c.starts.iter().enumerate().filter_map(|(i, s)| Some((format!("Slot {}", i + 1), slot(*s).filter(used)?))).collect()
}

/// Seals each slot that changed, and brings the copies that were the same as it along.
pub fn copied_seal(d: &mut Vec<u8>, was: &[u8], c: &Copied) {
    for start in c.starts {
        let places: Vec<usize> = c.copies.iter().map(|o| start + o).filter(|at| at + c.size <= d.len()).collect();
        let Some(&at) = places.iter().find(|at| d[**at..**at + c.size] != was[**at..**at + c.size]) else { continue };
        let slot = &mut d[at..at + c.size];
        (c.seal)(slot);
        for other in places.into_iter().filter(|o| *o != at && was[*o..*o + c.size] == was[at..at + c.size]) {
            d.copy_within(at..at + c.size, other);
        }
    }
}

fn bros_sum(s: &[u8]) -> u16 {
    s[0xA..].iter().fold(654, |c, b| u16::from(*b) ^ (c << 1 & 0xFFFE) ^ (c >> 15 & 1))
}

fn bros_good(s: &[u8]) -> bool {
    has(s, 2, b"Mario2d\0") && le16_or_0(s, 0) == bros_sum(s)
}

fn bros_seal(s: &mut [u8]) {
    let sum = bros_sum(s);
    put(s, 0, &sum.to_le_bytes());
}

const LICENSE: usize = 0x8CC0;
const RKSYS: usize = 0x2B_C000;
const RKSYS_SUM: usize = 0x2_7FFC;

/// What sets one Ratchet & Clank save apart: how much there is of the game and of each planet,
/// and a part only it has. A planet's part starts with its size and check, like the game's.
/// On the PS Vita the planets take more room, checks can be left at 0, and the file is filled up
/// behind the last planet or cut off inside it.
struct Ratchet {
    planet: usize,
    vita: usize,
    planets: usize,
    own: u32,
}

fn ratchet(key: &str) -> Option<Ratchet> {
    Some(match key {
        "rc2" => Ratchet { planet: 0xCD0, vita: 0x84D0, planets: 28, own: 42 },
        "rc3" => Ratchet { planet: 0xCC0, vita: 0x84C0, planets: 37, own: 7002 },
        "rc4" => Ratchet { planet: 0x31C, vita: 0, planets: 0, own: 7008 },
        _ => return None,
    })
}

/// The check of the saves of Ratchet & Clank.
fn ratchet_sum(b: &[u8]) -> u32 {
    let mut n = 0xEDB8_8320u32;
    for x in b {
        n ^= u32::from(*x) << 8;
        for _ in 0..8 {
            n = if n & 0x8000 != 0 { n << 1 ^ 0x1F45 } else { n << 1 };
        }
    }
    n & 0xFFFF
}

/// Where the sections of a save are: each has its size, its check and then its parts.
fn ratchet_sections(d: &[u8]) -> Vec<std::ops::Range<usize>> {
    let (game, planet) = (le32_or_0(d, 0) as usize, le32_or_0(d, 4) as usize);
    let mut out = vec![];
    let mut at = 8;
    while planet > 8 && at < d.len() {
        let size = le32_or_0(d, at) as usize;
        let room = if out.is_empty() { game } else { planet };
        if size == 0 || size.saturating_add(8) != room || room > d.len() - at {
            // What fills up a file of the PS Vita, or its cut off last planet.
            return if planet > 0x8000 && out.len() > 20 { out } else { vec![] };
        }
        out.push(at + 8..at + 8 + size);
        at += room;
    }
    out
}

/// Where a part of a section starts, by its number.
fn ratchet_part(d: &[u8], section: &std::ops::Range<usize>, id: u32) -> Option<usize> {
    let mut at = section.start;
    while at + 8 <= section.end {
        let size = le32_or_0(d, at + 4) as usize;
        if le32_or_0(d, at) == id {
            return (size <= section.end - at - 8).then_some(at + 8);
        }
        at = at.checked_add(8)?.checked_add(size.checked_add(3)? & !3)?;
    }
    None
}

fn is_ratchet(key: &str, d: &[u8]) -> bool {
    let Some(kind) = ratchet(key) else { return false };
    let vita = kind.vita > 0 && le32_or_0(d, 4) as usize == kind.vita;
    let (sizes, planets) = if vita { (0xE_0000..0x20_0001, kind.planets - 1) } else { (0x8000..0x4_0000, kind.planets) };
    if !sizes.contains(&d.len()) || (!vita && le32_or_0(d, 4) as usize != kind.planet) || !has(d, 0x10, &[0, 0, 0, 0, 4, 0, 0, 0]) {
        return false;
    }
    let sections = ratchet_sections(d);
    let good = |s: &std::ops::Range<usize>| {
        let sum = le32_or_0(d, s.start - 4);
        sum == ratchet_sum(&d[s.clone()]) || (vita && sum == 0)
    };
    // A slot nobody plays in has no planet yet.
    let Some(game) = sections.first() else { return false };
    sections.len() > planets && le32_or_0(d, 0x18) != u32::MAX && good(game) && ratchet_part(d, game, 39).is_some() && ratchet_part(d, game, kind.own).is_some()
}

/// The part of a Ratchet & Clank save a group of rows counts from.
fn ratchet_base(group: &str, d: &[u8]) -> Option<usize> {
    let sections = ratchet_sections(d);
    let bolts = group.ends_with(" Bolts");
    let id = match group {
        "Status" | "Medals" => 39,
        "Weapons owned" | "Gadgets" => 11,
        "Weapon experience" => 40,
        "Skill points" => 8,
        "Ship" => 44,
        _ if bolts => 3003,
        _ => 7008,
    };
    ratchet_part(d, sections.get(usize::from(bolts))?, id)
}

/// Where a row of the table is in this save: the table goes by the room a planet takes on the PlayStation 2.
pub fn planet_offset(key: &str, at: usize, d: &[u8]) -> usize {
    match ratchet(key) {
        Some(r) if r.vita > 0 && le32_or_0(d, 4) as usize == r.vita => at / r.planet * r.vita + at % r.planet,
        _ => at,
    }
}

/// How Deadlocked fills each weapon that is handed out.
const DEADLOCKED_AMMO: [(usize, u16); 10] = [(2, 200), (3, 25), (4, 8), (5, 8), (6, 12), (7, 6), (8, 8), (9, 8), (10, 3), (15, 20)];
const WEAPONS_AT: usize = 0xA30;
const WEAPON_SIZE: usize = 68;

fn rage_sum(d: &[u8]) -> u32 {
    d[4..].iter().fold(0, |s: u32, b| s.wrapping_add_signed(i32::from(*b as i8)))
}

const HULK_SIZE: usize = 17172;
const HULK_VERSION: [u8; 4] = [13, 0, 0, 0];
const TAG_TEAM_SIZE: usize = 5681;
/// Both games of Radical put a check at the end of every block of this size, and of what is left.
const BLOCK: usize = 0x400;
const VERONICA_SIZE: usize = 2104;

/// A block's check: CRC-32/BZIP2 without the last step.
fn block_sum(block: &[u8]) -> [u8; 4] {
    (!crate::fmt::crc32_bzip2(&block[..block.len() - 4])).to_le_bytes()
}

fn blocks_good(d: &[u8]) -> bool {
    d.chunks(BLOCK).all(|c| c.len() > 4 && c.ends_with(&block_sum(c)))
}

fn veronica_sum(d: &[u8]) -> u32 {
    d[..VERONICA_SIZE - 4].iter().map(|b| u32::from(*b)).sum()
}

/// Where the Dreamcast game keeps the same data, behind the header and the icon.
const VERONICA_DC_AT: usize = 0x800;

fn veronica_dreamcast(d: &[u8]) -> bool {
    d.len() == 0x1200 && ["RECV", "BIO_"].iter().any(|t| d.starts_with(t.as_bytes())) && has(d, 6, b"_GAMEDATA") && d[VERONICA_DC_AT] == 10
}

/// How long a TimeSplitters save and one profile in it are.
struct Splitters {
    size: usize,
    profile: usize,
}

fn splitters(key: &str) -> Option<Splitters> {
    Some(match key {
        "ts2" => Splitters { size: 0x2_0F54, profile: 0x20D4 },
        "tsfp" => Splitters { size: 0x2_11D4, profile: 0x2100 },
        _ => return None,
    })
}

fn splitters_sum(d: &[u8]) -> u32 {
    crate::fmt::crc32(&d[4..d.len() - 4])
}

pub fn slots(key: &str, d: &[u8]) -> Vec<(String, usize)> {
    let one = |yes: bool| if yes { vec![("Value".to_string(), 0)] } else { vec![] };
    let cartridge = (0x2000..=0x8_0000).contains(&d.len());
    match key {
        // A slot never played in has no lives.
        "nsmb" if cartridge && has(d, 2, b"Mario2d\0") => copied_slots(d, &MARIO_BROS, |s| (1..=99).contains(&le32_or_0(s, 0x16))),
        "mkw" if d.len() == RKSYS && d.starts_with(b"RKSD") && has(d, RKSYS_SUM, &crate::fmt::crc32(&d[..RKSYS_SUM]).to_be_bytes()) => {
            (0..4).map(|s| (s, 8 + s * LICENSE)).filter(|&(_, at)| has(d, at, b"RKPD")).map(|(s, at)| (format!("Slot {}", s + 1), at)).collect()
        }
        "rc2" | "rc3" | "rc4" => one(is_ratchet(key, d)),
        "srr" if d.len() == 0x200 => {
            let word = |i: usize| le32_or_0(d, i * 4);
            // The scores to beat go up.
            let rows = (0x18..0x27).all(|i| word(i) < word(i + 1));
            one(rows && word(1) <= 1_000_000 && word(0) == rage_sum(d))
        }
        "hulk" => one(d.len() == HULK_SIZE && d[..4] == HULK_VERSION && blocks_good(d)),
        "cttr" => one(d.len() == TAG_TEAM_SIZE && blocks_good(d)),
        "cvx" if veronica_dreamcast(d) => vec![("Value".to_string(), VERONICA_DC_AT)],
        "cvx" => one(d.len() == VERONICA_SIZE && d.starts_with(&[10, 0, 0, 0]) && veronica_sum(d) > 10 && has(d, VERONICA_SIZE - 4, &veronica_sum(d).to_le_bytes())),
        "ts2" | "tsfp" => match splitters(key) {
            // Up to four profiles, their names in front.
            Some(t) if d.len() == t.size && d.starts_with(b"TS2!") && splitters_sum(d) == le32_or_0(d, t.size - 4) => (0..usize::from(d[4]).min(4)).map(|i| (format!("Slot {}", i + 1), i * t.profile)).collect(),
            _ => vec![],
        },
        _ => super::nintendo::slots(key, d),
    }
}

pub fn columns(key: &str, group: &str, d: &[u8]) -> Option<Vec<(String, usize)>> {
    ratchet(key)?;
    Some(ratchet_base(group, d).map(|at| ("Value".to_string(), at)).into_iter().collect())
}

/// Where a value of these games is shown, when not under its row and column.
pub fn place<'a>(key: &str, group: &'a str, name: &'a str) -> Option<[&'a str; 3]> {
    if key == "cvx" {
        return ["Item", "Amount"].into_iter().zip([" items", " amounts"]).find_map(|(column, end)| Some([group.strip_suffix(end)?, name, column]));
    }
    if ratchet(key).is_none() {
        return super::playstation::place(key, group, name);
    }
    match group {
        "Weapons owned" => Some(["Weapons", name, "Owned"]),
        "Weapon experience" => Some(["Weapons", name, "Experience"]),
        _ => None,
    }
}

/// Shows a value kept in a way of its own; false when the row's kind is a common one.
pub fn value(b: &mut Builder, r: &Row, path: &[&str], at: usize, d: &[u8]) -> bool {
    match r.kind {
        "info32" => b.info(path, le32_or_0(d, at)),
        // No more than were found.
        "nsmbspent" => {
            let spent = i64::from(le32_or_0(d, at));
            b.ranged(path, at, Kind::U32, r.lo, i64::from(le32_or_0(d, at - 4)).min(r.hi).max(spent));
        }
        // One less than the game shows, and nothing at all below that.
        "dlw" => {
            let level = i64::from(le16_or_0(d, at).wrapping_add(1));
            b.count(path, level, r.lo, r.hi.max(level), format!("dlw:{at}"));
        }
        _ => return super::nintendo::value(b, r, path, at, d),
    }
    true
}

/// Writes what isn't a plain number (see `value`).
pub fn change(d: &mut [u8], kind: &str, at: usize, value: &str) -> Option<Result<(), String>> {
    if kind != "dlw" {
        return super::nintendo::change(d, kind, at, value);
    }
    let Ok(level) = value.parse::<u16>() else { return Some(Err(problem!(Whole).to_string())) };
    let had = le16_or_0(d, at) != u16::MAX;
    put(d, at, &level.wrapping_sub(1).to_le_bytes());
    if !had && level > 0 {
        let weapons = ratchet_base("Weapon levels", d).map_or(at, |p| p + WEAPONS_AT);
        let ammo = DEADLOCKED_AMMO.iter().find(|a| weapons + a.0 * WEAPON_SIZE == at).map_or(0, |a| a.1);
        put(d, at + 2, &ammo.to_le_bytes());
    }
    ratchet_seal(d);
    Some(Ok(()))
}

fn ratchet_seal(d: &mut [u8]) {
    for s in ratchet_sections(d) {
        if le32_or_0(d, 4) > 0x8000 && le32_or_0(d, s.start - 4) == 0 {
            // The PS Vita leaves these out.
            continue;
        }
        let sum = ratchet_sum(&d[s.clone()]);
        put(d, s.start - 4, &sum.to_le_bytes());
    }
}

/// The step that makes a game's own checks again after an edit.
pub fn seal_of(key: &str) -> Option<Checksum> {
    Some(match key {
        "nsmb" => Checksum::Against(|d, was| copied_seal(d, was, &MARIO_BROS)),
        "mkw" => Checksum::Touched(|d, _| {
            let sum = crate::fmt::crc32(&d[..RKSYS_SUM]);
            put(d, RKSYS_SUM, &sum.to_be_bytes());
        }),
        "rc2" => Checksum::Touched(|d, touched| {
            // Everything owned can be sold by the vendors too.
            let (have, known) = (ratchet_base("Gadgets", d), ratchet_sections(d).first().and_then(|s| ratchet_part(d, s, 10)));
            if let (Some(have), Some(known)) = (have, known) {
                for t in touched.iter().filter(|t| (have..have + 56).contains(*t) && d[**t] == 1).copied().collect::<Vec<_>>() {
                    d[known + t - have] = 1;
                }
            }
            ratchet_seal(d);
        }),
        "rc3" | "rc4" => Checksum::Touched(|d, _| ratchet_seal(d)),
        "srr" => Checksum::Touched(|d, _| {
            let sum = rage_sum(d);
            put(d, 0, &sum.to_le_bytes());
        }),
        "hulk" | "cttr" => Checksum::Touched(|d, _| {
            for c in d.chunks_mut(BLOCK).filter(|c| c.len() > 4) {
                let (sum, at) = (block_sum(c), c.len() - 4);
                put(c, at, &sum);
            }
        }),
        // The Dreamcast's own check of the file is made again when it is closed.
        "cvx" => Checksum::Touched(|d, _| if !veronica_dreamcast(d) {
            let sum = veronica_sum(d);
            put(d, VERONICA_SIZE - 4, &sum.to_le_bytes());
        }),
        "ts2" | "tsfp" => Checksum::Touched(|d, _| {
            let (sum, at) = (splitters_sum(d), d.len() - 4);
            put(d, at, &sum.to_le_bytes());
        }),
        _ => return super::nintendo::seal_of(key),
    })
}

/// A small save of a game with one slot in use, for the tests of the parent modules.
#[cfg(any(test, feature = "testing"))]
pub fn sample(key: &str) -> Vec<u8> {
    if super::nintendo::seal_of(key).is_some() {
        return super::nintendo::sample(key);
    }
    let mut d = match key {
        "nsmb" => {
            let mut d = vec![0; 0x2000];
            put(&mut d, 2, b"Mario2d");
            for (i, start) in MARIO_BROS.starts.iter().enumerate() {
                let slot = &mut d[*start..start + MARIO_BROS.size];
                put(slot, 2, b"Mario2d");
                put(slot, 0x16, if i == 0 { &[5, 0, 0, 0, 3, 0, 0, 0, 200, 0, 0, 0, 7, 0, 0, 0, 1] } else { &[] });
                bros_seal(slot);
                d.copy_within(*start..start + MARIO_BROS.size, start + MARIO_BROS.copies[1]);
            }
            return d;
        }
        "mkw" => {
            let mut d = vec![0; RKSYS];
            put(&mut d, 0, b"RKSD0006RKPD");
            put(&mut d, 0xB8, &[0x13, 0x88, 0x13, 0x88]);
            d
        }
        "srr" => {
            let mut d = vec![0; 0x200];
            put(&mut d, 4, &[0xF0, 0x55]);
            for i in 0..16 {
                put(&mut d, 0x60 + i * 4, &(i as u32 * 1000 + 1).to_le_bytes());
            }
            for i in 0..10 {
                put(&mut d, 0xC8 + i * 4, &((10 - i as u32) * 5000).to_le_bytes());
            }
            d
        }
        "hulk" | "cttr" => {
            let mut d = vec![0; if key == "hulk" { HULK_SIZE } else { TAG_TEAM_SIZE }];
            if key == "hulk" {
                put(&mut d, 0, &HULK_VERSION);
            }
            put(&mut d, if key == "hulk" { 0x30 } else { 0x58 }, &[0x10, 0x27]);
            d
        }
        "cvx" => {
            let mut d = vec![0; VERONICA_SIZE];
            put(&mut d, 0, &[10, 0, 0, 0, 8]);
            // A lighter and ink ribbons for Claire, everybody's energy.
            put(&mut d, 0x1F8, &[1, 0, 0x37, 0, 4, 0, 0x1F, 0]);
            put(&mut d, 0x818, &[160, 0, 160, 0, 160, 0, 160, 0]);
            d
        }
        "ts2" | "tsfp" => {
            let t = splitters(key).unwrap();
            let mut d = vec![0; t.size];
            put(&mut d, 0, b"TS2!\x02Player");
            put(&mut d, 0x24, b"Friend");
            let (medals, step, count) = if key == "ts2" { (0x13C4, 20, 67) } else { (0x1940, 24, 48) };
            for i in 0..count {
                d[medals + i * step] = 3;
            }
            d
        }
        _ => ratchet_sample(key),
    };
    if let Some(Checksum::Touched(f)) = seal_of(key) {
        f(&mut d, &[]);
    }
    d
}

#[cfg(any(test, feature = "testing"))]
fn ratchet_sample(key: &str) -> Vec<u8> {
    let planet = ratchet(key).unwrap().planet;
    ratchet_sample_of(key, planet)
}

#[cfg(any(test, feature = "testing"))]
fn ratchet_sample_of(key: &str, planet: usize) -> Vec<u8> {
    let kind = ratchet(key).unwrap();
    let part = |id: u32, data: &[u8]| [&id.to_le_bytes(), &(data.len() as u32).to_le_bytes(), data].concat();
    let section = |parts: &[u8], room: usize| {
        let mut s = [&(room as u32 - 8).to_le_bytes()[..], &[0; 4], parts].concat();
        // What is left over has a number no part uses.
        let left = room - s.len();
        s.extend(part(9999, &vec![0; left - 8]));
        s
    };
    let room = if key == "rc4" { 0x9000 } else { 0x3000 };
    let mut game = [part(0, &[1, 0, 0, 0]), part(39, &[5; 0x40]), part(8, &[0; 0x40])].concat();
    game.extend(match key {
        "rc2" => [part(11, &[1; 56]), part(10, &[1; 56]), part(40, &[0; 224]), part(44, &[0; 4]), part(kind.own, &[0; 56])].concat(),
        "rc3" => [part(11, &[1; 156]), part(40, &[0; 624]), part(kind.own, &[0; 32])].concat(),
        _ => part(kind.own, &[0; 4784]),
    });
    let mut d = [(room as u32).to_le_bytes(), (planet as u32).to_le_bytes()].concat();
    d.extend(section(&game, room));
    for _ in 0..kind.planets.max(1) {
        d.extend(section(&part(3003, &[1, 0, 0, 0, 0, 0, 0, 0]), planet));
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::classics::parse;

    #[test]
    fn a_weapon_handed_out_in_deadlocked_comes_loaded() {
        let mut d = sample("rc4");
        let at = ratchet_base("Weapon levels", &d).unwrap() + WEAPONS_AT + 3 * WEAPON_SIZE;
        put(&mut d, at, &[0xFF, 0xFF]);
        ratchet_seal(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Weapon levels/Magma Cannon/Value"), Some(&0.into()));
        doc.set("/Weapon levels/Magma Cannon/Value", 10.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[at..at + 4], [9, 0, 25, 0]);
    }

    #[test]
    fn ratchet_and_clank_saves_of_the_vita_open() {
        for (key, bolt) in [("rc2", "/Platinum Bolts/Maktar Nebula/Value"), ("rc3", "/Titanium Bolts/Tyhrranosis, 2/Value")] {
            let mut d = ratchet_sample_of(key, ratchet(key).unwrap().vita);
            let whole = d.len();
            // Cut off in the last planet, as the second game's, or filled up.
            if key == "rc2" { d.truncate(whole - 0x7000) } else { d.extend(vec![0xF; 0x5000]) }
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d, "{key}");
            assert_eq!(doc.view.pointer(bolt), Some(&false.into()), "{key}");
            doc.set(bolt, true.into()).unwrap();
            let new = doc.to_bytes().unwrap();
            let changed: Vec<usize> = (0..d.len()).filter(|i| d[*i] != new[*i]).collect();
            let (planet, at) = if key == "rc2" { (2, 1) } else { (9, 2) };
            assert_eq!(changed, [ratchet_part(&d, &ratchet_sections(&d)[planet + 1], 3003).unwrap() + at], "{key}");
            crate::edit_fuzz::edits_hold(key, &d, 5);
        }
    }

    #[test]
    fn a_save_of_ratchet_and_clank_with_a_wrong_check_is_not_opened() {
        for key in ["rc2", "rc3", "rc4"] {
            let mut d = sample(key);
            assert_eq!(slots(key, &d).len(), 1, "{key}");
            d[0x40] ^= 1;
            assert!(slots(key, &d).is_empty(), "{key}");
        }
    }
}
