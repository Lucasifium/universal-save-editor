//! Battery saves of console and handheld classics whose layout is a plain table: each value of a
//! game is a row of `data/classics.tsv` (group, name, where it is, how it is kept, its limits and
//! the names of its values), and each save slot in use is a column, as in `/Levels/Coral Capers/Slot 1`.
//!
//! What a table can't say is here: how to tell a game's save, where its slots are, its checksums
//! and the counts a game keeps beside the flags they count. The offsets, names and sums follow the
//! MIT-licensed editors in RyudoSynbios/game-tools-collection (see THIRD_PARTY_NOTICES.md).

use super::bytes::{le16_or_0, le32_or_0};
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub mod more;

/// Every game here: its key in the table and the save's name.
pub const GAMES: &[(&str, &str)] = &[
    ("ll", LINKS_AWAKENING),
    ("dkc", DKC),
    ("dkc2", DKC2),
    ("dkc3", DKC3),
    ("wl3", WARIO3),
    ("wl4", WARIO4),
    ("sa1", SONIC1),
    ("sa2", SONIC2),
    ("sa3", SONIC3),
    ("kirby", KIRBY),
    ("soa", SKIES),
    ("soad", SKIES_DC),
    ("re0", RE0),
    ("wl2", WARIO2),
    ("wl1", WARIO1),
    ("ssbb", BRAWL),
    ("mp1", PARTY1),
    ("mp2", PARTY2),
    ("ptcg", PTCG),
    ("dkr", DKR),
    ("ff1", more::FF1),
    ("smk", more::KART),
    ("ps", more::PHANTASY),
    ("spo", more::PUNCH),
    ("ys", more::YOSHI),
    ("ysj", more::YOSHI),
    ("snap", more::SNAP),
    ("sr", more::RUSH),
    ("sol", more::discs::SOLATOROBO),
    ("mura", more::discs::MURAMASA),
    ("sa2m", more::discs::SONIC),
    ("sa2c", more::discs::SONIC),
    ("sf1", more::quests::FORCE),
    ("sf2", more::quests::FORCE),
    ("sf3", more::quests::FORCE),
    ("ark", more::quests::ARK),
    ("act", more::quests::ACTRAISER),
    ("gaw", more::quests::WARRIOR),
    ("cve", more::voyages::CASTLEVANIA),
    ("cvu", more::voyages::CASTLEVANIA),
    ("cvj", more::voyages::CASTLEVANIA),
    ("q64", more::voyages::QUEST),
    ("s3k", more::voyages::SONIC),
    ("soleil", more::voyages::SOLEIL),
    ("top", more::voyages::PHANTASIA),
    ("nsmb", more::library::BROS),
    ("mkw", more::library::KARTS),
    ("rc2", more::library::COMMANDO),
    ("rc3", more::library::ARSENAL),
    ("rc4", more::library::DEADLOCKED),
    ("srr", more::library::RAGE),
    ("hulk", more::library::HULK),
    ("cttr", more::library::TAG_TEAM),
    ("cvx", more::library::VERONICA),
    ("ts2", more::library::SPLITTERS_2),
    ("tsfp", more::library::FUTURE),
    ("kam", more::nintendo::MIRROR),
    ("kndl", more::nintendo::NIGHTMARE),
    ("bn5", more::nintendo::NETWORK_5),
    ("bn6", more::nintendo::NETWORK_6),
    ("nsmbu", more::nintendo::BROS_U),
    ("nsmbd", more::nintendo::BROS_DELUXE),
    ("nsmbw", more::nintendo::BROS_WII),
    ("spyro", more::playstation::SPYRO),
    ("crash2", more::playstation::CORTEX),
    ("crash3", more::playstation::WARPED),
    ("rotk", more::playstation::RETURN),
    ("tfu", more::playstation::UNLEASHED),
    ("revenge", more::playstation::REVENGE),
    ("xml2", more::brawls::LEGENDS),
    ("woc", more::brawls::CORTEX),
    ("ffny", more::brawls::FIGHT_FOR_NY),
    ("fnr3", more::brawls::ROUND_3),
];
pub const LINKS_AWAKENING: &str = "The Legend of Zelda: Link's Awakening save";
pub const DKC: &str = "Donkey Kong Country save";
pub const DKC2: &str = "Donkey Kong Country 2 save";
pub const DKC3: &str = "Donkey Kong Country 3 save";
pub const WARIO3: &str = "Wario Land 3 save";
pub const WARIO4: &str = "Wario Land 4 save";
pub const SONIC1: &str = "Sonic Advance save";
pub const SONIC2: &str = "Sonic Advance 2 save";
pub const SONIC3: &str = "Sonic Advance 3 save";
pub const KIRBY: &str = "Kirby's Adventure save";
pub const SKIES: &str = "Skies of Arcadia Legends save";
pub const SKIES_DC: &str = "Skies of Arcadia save";
pub const RE0: &str = "Resident Evil Zero save";
pub const WARIO2: &str = "Wario Land II save";
pub const WARIO1: &str = "Wario Land: Super Mario Land 3 save";
pub const BRAWL: &str = "Super Smash Bros. Brawl save";
pub const PARTY1: &str = "Mario Party save";
pub const PARTY2: &str = "Mario Party 2 save";
pub const PTCG: &str = "Pokémon Trading Card Game save";
pub const DKR: &str = "Diddy Kong Racing save";

pub struct Row {
    group: &'static str,
    name: &'static str,
    at: usize,
    /// Between one save slot and the next; for `inv`, how many entries the bag has.
    step: usize,
    kind: &'static str,
    lo: i64,
    hi: i64,
    list: Option<Choices>,
    /// The same names, as `pick_bits` takes them.
    options: &'static str,
}

struct Tables {
    rows: HashMap<&'static str, Vec<Row>>,
    lists: HashMap<&'static str, Vec<(String, u64)>>,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let text = crate::packed_text!("fmt/data/classics.tsv");
        let lists: HashMap<&str, Vec<(String, u64)>> = text
            .lines()
            .filter_map(|l| l.strip_prefix('='))
            .filter_map(|l| {
                let mut p = l.split('\t');
                Some((p.next()?, p.filter_map(|o| o.split_once(':')).filter_map(|(v, n)| Some((n.to_string(), v.parse().ok()?))).collect()))
            })
            .collect();
        let mut rows: HashMap<&'static str, Vec<Row>> = HashMap::new();
        for l in text.lines().filter(|l| !l.starts_with(['=', '#'])) {
            let p: Vec<&'static str> = l.split('\t').collect();
            let [game, group, name, at, step, kind, lo, hi, list] = p[..] else { continue };
            let hex = |n| usize::from_str_radix(n, 16).unwrap_or(0);
            let at = hex(at);
            let options = list;
            let list = lists.get(list).map(|o| Choices::new(o));
            rows.entry(game).or_default().push(Row { group, name, at, step: hex(step), kind, lo: lo.parse().unwrap_or(0), hi: super::layouts::most(hi).unwrap_or(0), list, options });
        }
        Tables { rows, lists }
    })
}

fn put(d: &mut [u8], at: usize, bytes: &[u8]) {
    if let Some(b) = d.get_mut(at..at + bytes.len()) {
        b.copy_from_slice(bytes);
    }
}

fn ones(d: &[u8], at: usize, n: usize) -> u32 {
    d.get(at..at + n).map_or(0, |b| b.iter().map(|x| x.count_ones()).sum())
}

fn has(d: &[u8], at: usize, bytes: &[u8]) -> bool {
    d.get(at..at + bytes.len()) == Some(bytes)
}

fn flag(d: &mut [u8], at: usize, bit: usize, on: bool) {
    d[at] = d[at] & !(1 << bit) | u8::from(on) << bit;
}

/// The sum and the exclusive or of the 16-bit words in `from..to`, which Rare's SNES games keep side by side.
fn sum_xor(d: &[u8], from: usize, to: usize) -> (u16, u16) {
    (from..to).step_by(2).map(|i| le16_or_0(d, i)).fold((0, 0), |(s, x), w| (s.wrapping_add(w), x ^ w))
}

fn words(d: &[u8], from: usize, to: usize) -> u32 {
    (from..to).step_by(4).fold(0, |s: u32, i| s.wrapping_add(le32_or_0(d, i)))
}

/// The two bytes Kirby's Adventure checks a slot with.
fn kirby_sum(d: &[u8], slot: usize) -> [u8; 2] {
    d[slot + 0x1905..slot + 0x1929].iter().fold([0, 0], |[s, x], b| [s.wrapping_add(*b), x ^ b])
}

fn byte_sum(d: &[u8], from: usize, to: usize) -> u16 {
    d[from..to].iter().fold(0, |s: u16, b| s.wrapping_add(u16::from(*b)))
}

/// Diddy Kong Racing starts counting from five.
fn racing_sum(d: &[u8], from: usize, to: usize) -> u16 {
    byte_sum(d, from, to).wrapping_add(5)
}

/// What Diddy Kong Racing works out from the races of a slot: the balloons of each world and of
/// all of them, the bosses beaten and the pieces of both amulets.
fn racing_counts(d: &mut [u8], at: usize) {
    const WORLDS: [&str; 5] = ["Dino Domain", "Sherbet Island", "Snowflake Mountain", "Dragon Forest", "Future Fun Land"];
    // The word and the bit each world's count starts at.
    const COUNTS: [(usize, u32); 5] = [(0xE, 2), (0xF, 3), (0x10, 4), (0x11, 5), (0x12, 6)];
    let rows = &tables().rows["dkr"];
    let state = |d: &[u8], r: &Row| u32::from(d[at + r.at] >> r.kind[1..2].parse::<u32>().unwrap_or(0) & 3);
    let mut all = (d[at + 0x14] & 0x5C).count_ones() + (d[at + 0x15] & 0x4C).count_ones();
    for (world, (word, shift)) in WORLDS.iter().zip(COUNTS) {
        let races = rows.iter().filter(|r| r.group == "Races" && r.name.starts_with(world));
        let n: u32 = races.map(|r| state(d, r).saturating_sub(1)).sum();
        let old = u16::from_be_bytes([d[at + word], d[at + word + 1]]);
        put(d, at + word, &(old & !(15 << shift) | (n as u16) << shift).to_be_bytes());
        all += n;
    }
    d[at + 0xE] = d[at + 0xE] & 1 | (all as u8) << 1;
    let mut pieces = [0; 2];
    for r in rows.iter().filter(|r| r.group == "Bosses and T.T.") {
        let won = state(d, r) == 2;
        let world = WORLDS.iter().position(|w| r.name.starts_with(w)).map_or(0, |w| w + 1);
        match r.name.rsplit(' ').next() {
            Some("2") => {
                pieces[0] += u8::from(won);
                if world == 1 { flag(d, at + 0xD, 7, won) } else { flag(d, at + 0xC, world - 2, won) }
            }
            Some("1" | "Wizpig") => flag(d, at + 0xD, world, won),
            _ => pieces[1] += u8::from(won),
        }
    }
    d[at + 0x13] = d[at + 0x13] & 0xC0 | pieces[1] << 3 | pieces[0];
}

/// Where Wario Land II keeps the sum of one of its six copies, and how long that copy is.
fn wario2_sum(copy: usize) -> (usize, usize) {
    let at = 1 + 2 * [0, 2, 4, 1, 3, 5][copy];
    (at, if copy == 0 || copy == 3 { 0x33 } else { 0x159 })
}

fn wario2_check(d: &[u8], copy: usize) -> [u8; 2] {
    let at = 0x404 + copy * 0x200;
    byte_sum(d, at, at + wario2_sum(copy).1).to_be_bytes()
}

/// Writes the edited one of Wario Land II's copies, and every copy that was the same as it: the
/// game keeps the newest state more than once.
fn wario2_copies(d: &mut Vec<u8>, was: &[u8]) {
    let Some(&(_, at)) = slots("wl2", was).first() else { return };
    let (from, to) = (0x400 + at, 0x600 + at);
    if d[from..to] == was[from..to] {
        return;
    }
    seal(d, "wl2", &[at]);
    let layout = |copy: usize| wario2_sum(copy).1;
    for copy in (0..6).filter(|&c| c * 0x200 != at && layout(c) == layout(at / 0x200)) {
        let other = 0x400 + copy * 0x200;
        if was.get(other..other + 0x200) == Some(&was[from..to]) {
            d.copy_within(from..to, other);
            seal(d, "wl2", &[copy * 0x200]);
        }
    }
}

/// Sonic Rush writes each state twice, one copy after the other: a twin that matched the copy
/// being edited keeps matching it.
fn rush_copies(d: &mut Vec<u8>, was: &[u8]) {
    let changed: Vec<usize> = (0..d.len()).filter(|&i| d[i] != was[i]).collect();
    let (Some(&first), Some(Checksum::Touched(seal_copy))) = (changed.first(), more::seal_of("sr")) else { return };
    seal_copy(d, &changed);
    // The first bytes of a copy are the file's name in the first one only.
    let copy = first / 0x320;
    let (from, to) = (copy * 0x320 + 0xC, (copy ^ 1) * 0x320 + 0xC);
    if was.get(to..to + 0x314) == was.get(from..from + 0x314) {
        d.copy_within(from..from + 0x314, to);
    }
}

/// Wario Land 3 keeps its block of values a second time 0x800 bytes on.
fn wario3_copy(d: &mut Vec<u8>, was: &[u8]) {
    seal_all(d);
    if was.get(0xB80..0xC00) == Some(&was[0x380..0x400]) {
        d.copy_within(0x380..0x400, 0xB80);
    }
}

/// Wario Land 4 keeps a backup of each slot's block 0x200 bytes on; one that matched the block
/// keeps matching it.
fn wario4_copy(d: &mut Vec<u8>, was: &[u8]) {
    seal_all(d);
    for at in [0x100, 0x500] {
        if was.len() >= at + 0x3E0 && was[at..at + 0x1E0] == was[at + 0x200..at + 0x3E0] {
            d.copy_within(at..at + 0x1E0, at + 0x200);
        }
    }
}

/// The newest of the copies (one every 4096 bytes) a Sonic Advance game writes in turn.
fn newest(d: &[u8], magic: &[u8], copies: usize) -> Option<usize> {
    if !(0x10000..=0x20000).contains(&d.len()) {
        return None;
    }
    let all = (0..copies).map(|i| i * 0x1000).filter(|&at| has(d, at, magic));
    if magic == b"PIRO" {
        // The first game fills them in order and starts over, erasing the one after the newest: the
        // last one of the first run counts, which starts at the second copy while the first is erased.
        let from = usize::from(!has(d, 0, magic));
        return (from..copies).map(|i| i * 0x1000).take_while(|&at| has(d, at, magic)).last();
    }
    all.max_by_key(|&at| (le32_or_0(d, at + 4), usize::MAX - at))
}

/// The slots of the second and third Donkey Kong Country. One in use has its two sums, then "R" and
/// the mode: only a contest has a second player, whose progress is `second` bytes on.
fn rare_slots(d: &[u8], step: usize, sums: usize, range: std::ops::Range<usize>, second: usize) -> Vec<(String, usize)> {
    let mut out = vec![];
    for slot in 0..3 {
        let at = slot * step;
        let (sum, xor) = sum_xor(d, at + range.start, at + range.end);
        if has(d, at + sums + 4, b"R") && le16_or_0(d, at + sums) == sum && le16_or_0(d, at + sums + 2) == xor {
            out.push((format!("Slot {}", slot + 1), at));
            if d[at + sums + 5] == 2 {
                out.push((format!("Slot {}: Player 2", slot + 1), at + second));
            }
        }
    }
    out
}

/// How far apart the slots of a Link's Awakening save are: the Game Boy Color version keeps 40
/// more bytes in each.
fn awakening_step(d: &[u8]) -> Option<usize> {
    [0x385, 0x3AD].into_iter().find(|s| d.len() > 0x460 + 2 * s && [&[1u8, 3, 5, 7, 9][..], &[1, 2, 3, 4, 5]].iter().any(|m| (0..3).all(|i| has(d, 0x100 + s * i, m))))
}

/// The slots in use of a save of this game: the column's name and what to add to the table's offsets.
fn slots(key: &str, d: &[u8]) -> Vec<(String, usize)> {
    let name = |s: usize| format!("Slot {}", s + 1);
    // Rare's games keep two players in a slot.
    let pair = |s: usize, p: usize| if p == 0 { name(s) } else { format!("Slot {}: Player 2", s + 1) };
    let one = |at: Option<usize>| at.map(|at| ("Value".to_string(), at)).into_iter().collect();
    let small = (0x800..=0x8000).contains(&d.len());
    match key {
        "ll" => {
            // Some emulators add a clock at the end, which the game doesn't have.
            let step = awakening_step(d).filter(|_| (0x800..=0x8100).contains(&d.len()));
            step.map_or(vec![], |step| (0..3).filter(|s| d[0x45F + s * step] != 0 && d[0x460 + s * step] <= 20).map(|s| (name(s), s * step)).collect())
        }
        "dkc" if small => (0..6).filter(|s| has(d, s * 0x154 + 0xC, b"ARER")).map(|s| (pair(s / 2, s % 2), s * 0x154)).collect(),
        "dkc2" if small => rare_slots(d, 0x2A8, 8, 0xE..0x2B0, 0x14E),
        "dkc3" if small && has(d, 0xA, b"iRAR") => rare_slots(d, 0x28A, 0x62, 0x68..0x2EB, 0x142),
        "wl3" => one((small && has(d, 0x380, b"war3") && d.len() > 0x795).then_some(0)),
        "wl4" if d.len() >= 0x8000 && d.len() <= 0x20000 && (has(d, 0xC, b"AGBWarioLand") || has(d, 0xC, b"WARIOLANDNIPPON")) => (0..2).filter(|s| d[s * 0x400 + 0x100] != 0).map(|s| (name(s), s * 0x400)).collect(),
        "soa" => one((has(d, 0, b"GEA") && has(d, 4, b"8P") && d.len() == 0x6040).then_some(0)),
        // Behind the header and the icon of a Dreamcast save.
        "soad" => one((has(d, SKIES_DC_AT, b"ARES VER.") && d.len() >= SKIES_DC_AT + 0x3200).then_some(SKIES_DC_AT)),
        "re0" => one([(b"GBZP08", 0), (b"GBZE08", 4), (b"GBZJ08", 0x204)].into_iter().find(|r| has(d, 0, r.0) && d.len() == 0x12040).map(|r| 0usize.wrapping_sub(r.1))),
        "ssbb" => one((d.len() == 0xC680 && has(d, 4, &[0, 0, 0xC6, 0x60]) && has(d, 0xC67C, &super::crc32(&d[..0xC67C]).to_be_bytes())).then_some(0)),
        "dkr" if [0x200, 0x800, 0x48800].contains(&d.len()) => {
            // What was never written is all FF, and everything else has a sum.
            let state = |from: usize, to: usize| {
                let used = d[from..to].iter().any(|b| *b != 0xFF);
                (used, !used || has(d, from, &racing_sum(d, from + 2, to).to_be_bytes()))
            };
            let used: Vec<_> = (0..3).map(|s| s * 0x28).map(|at| state(at, at + 0x28)).collect();
            let good = used.iter().chain(&[state(0x80, 0x140), state(0x140, 0x200)]).all(|s| s.1);
            (0..3).filter(|&s| good && used[s].0).map(|s| (name(s), s * 0x28)).collect()
        }
        "ptcg" => one((d.len() == 0x8000 && has(d, 0, &[4, 0x21, 5]) && has(d, 0x5800, &[8, 0, 0xB3, 0]) && le16_or_0(d, 0x5804) == byte_sum(d, 0x5806, 0x58BB)).then_some(0)),
        "mp1" | "mp2" => {
            let version = if key == "mp1" { 0x12 } else { 5 };
            // Alone (512 or 2048 bytes), or at the start of an emulator's file for all of a cartridge's memory.
            let good = [0x200, 0x800, 0x48800].contains(&d.len()) && has(d, 0, b"HUDSON\0\0") && d[8] == version;
            one((good && has(d, 0x1F8, &byte_sum(d, 8, 0x1F8).to_be_bytes())).then_some(0))
        }
        "wl2" => {
            // Six copies, each with a counter; the first and the fourth hold a finished level.
            let marked = [[25, 100, 5, 7], [26, 101, 6, 8], [5, 7, 5, 18]].iter().any(|m| has(d, 0x400, m));
            let count = |i: usize| Some(le32_or_0(d, 0x404 + i * 0x200).swap_bytes()).filter(|n| *n != u32::MAX).unwrap_or(0);
            let copy = (0..6).fold(0, |best, i| if count(i) > count(best) { i } else { best });
            one((small && marked && d.len() >= 0x1000 && has(d, wario2_sum(copy).0, &wario2_check(d, copy))).then_some(copy * 0x200))
        }
        "wl1" if small => {
            let made = (0..3).all(|s| has(d, s * 0x40, &[0x19, 0x64, 0x39, 0x57]) && d[0xC0 + s] == byte_sum(d, s * 0x40, s * 0x40 + 0x20) as u8);
            (0..3).filter(|_| made).map(|s| (name(s), s * 0x40)).collect()
        }
        "sa1" => one(newest(d, b"PIRO", 10)),
        "sa2" => one(newest(d, b"MGGE", 10)),
        "sa3" => one(newest(d, b"LNTG", 16)),
        "kirby" if d.len() == 0x2000 => {
            // Nothing marks the file, so every slot in use must check out, and hold more than its count
            // of doors: in a block of another console's card 01 01 01 passes for one. Later releases
            // start 18 bytes on.
            let used = |shift: usize| (0..3).map(move |s| (s, shift + s * 0x4C)).filter(|&(_, at)| d[at + 0x1905] != 0).collect::<Vec<_>>();
            let good = |at: usize| has(d, at + 0x1903, &kirby_sum(d, at)) && d[at + 0x1906..at + 0x1929].iter().any(|b| *b != 0);
            [0, 0x12].map(used).into_iter().find(|u| !u.is_empty() && u.iter().all(|&(_, at)| good(at))).unwrap_or_default().into_iter().map(|(s, at)| (name(s), at)).collect()
        }
        _ => more::slots(key, d),
    }
}

/// Where the values of a Dreamcast save of Skies of Arcadia start. They lie as in Legends from
/// 0x1480 on, with the numbers in little-endian order.
const SKIES_DC_AT: usize = 0x280;

/// Both games keep their party one after the other, 92 bytes each.
const CREW: &[&str] = &["Vyse", "Aika", "Fina", "Drachma", "Enrique", "Gilder"];

/// The columns of a group: the save slots, or the party where the values are a character's.
fn columns(key: &str, group: &str, d: &[u8], slots: &[(String, usize)]) -> Vec<(String, usize)> {
    if matches!(key, "soa" | "soad") && ["Characters", "Magic", "Equipment"].contains(&group) {
        return CREW.iter().enumerate().map(|(i, name)| (name.to_string(), slots[0].1 + i * 0x5C)).collect();
    }
    if key == "dkr" && group == "Unlocks" {
        return vec![("Value".to_string(), 0)];
    }
    if key == "mp2" && group == "Wins" {
        return ["Mario", "Luigi", "Peach", "Yoshi", "Wario", "DK"].iter().enumerate().map(|(i, name)| (name.to_string(), i)).collect();
    }
    more::columns(key, group, d, slots).unwrap_or_else(|| slots.to_vec())
}

/// Where an item lies in a bag of Skies of Arcadia (id and count, then a spare byte; an empty
/// place has the id 0xFFFF), or the first empty place when `id` is 0xFFFF.
fn in_bag(d: &[u8], at: usize, places: usize, id: [u8; 2]) -> Option<usize> {
    (0..places).map(|i| at + i * 4).find(|&p| has(d, p, &id))
}

/// An item's id as the bag has it: `invl` rows are the Dreamcast's.
fn bag_id(id: u16, little: bool) -> [u8; 2] {
    if little { id.to_le_bytes() } else { id.to_be_bytes() }
}

/// The game a save belongs to, with its name and its slots in use.
#[allow(clippy::type_complexity)]
fn game(d: &[u8]) -> Option<(&'static str, &'static str, Vec<(String, usize)>)> {
    GAMES.iter().find_map(|&(key, kind)| Some((key, kind, slots(key, d))).filter(|g| !g.2.is_empty()))
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    match more::inner(d) {
        Some((inner, put)) => read_save(&inner, Some((d, put))),
        None => read_save(d, None),
    }
}

/// `outer` is the whole file and how the save goes back into it, where the save is a part of one.
fn read_save(d: &[u8], outer: Option<(&[u8], super::fields::Wrap)>) -> Option<TreeDoc> {
    let (key, kind, slots) = game(d)?;
    let mut b = Builder::new(d);
    if let Some((outer, put)) = outer {
        b.inside(outer, put);
    }
    if key == "spo" {
        b.agree_by(more::same_career);
    }
    // The original Game Boy game has no tunic and no photos.
    let original = key == "ll" && awakening_step(d) == Some(0x385);
    for r in tables().rows.get(key)? {
        if original && (r.group == "Photos" || r.name == "Tunic") {
            continue;
        }
        if key == "dkr" && r.group == "Unlocks" && d[0x78] == 0xFF {
            // The options were never written.
            continue;
        }
        let mut shown = columns(key, r.group, d, &slots);
        if key == "wl4" && r.name == "Super Hard Mode" {
            // It is in the header of the file, one for both slots.
            shown = vec![("Value".to_string(), 0)];
        }
        for (column, base) in &shown {
            // Resident Evil Zero's items and their amounts share a list.
            let path = match (key, r.group) {
                ("re0", "Items") => [r.group, r.name, "Item"],
                ("re0", "Amounts") => ["Items", r.name, "Amount"],
                // So do the times and the drivers of Super Mario Kart.
                ("smk", "Records") => ["Records", r.name, "Time"],
                ("smk", "Drivers") => ["Records", r.name, "Driver"],
                _ => more::discs::place(key, r.group, r.name, column).unwrap_or([r.group, r.name, column.as_str()]),
            };
            // The base is behind the file's start where a region's save begins earlier.
            let at = base.wrapping_add(more::discs::offset(key, r.at, d));
            if let "inv" | "invl" = r.kind {
                let little = r.kind == "invl";
                let n = in_bag(d, at, r.step, bag_id(r.lo as u16, little)).map_or(0, |p| i64::from(d[p + 2]));
                b.count(&path, n, 0, r.hi.max(n), format!("{}:{at}:{}:{}", if little { "bagl" } else { "bag" }, r.step, r.lo));
                continue;
            }
            if more::value(&mut b, r, &path, at, *base, d) {
                continue;
            }
            let kind = match r.kind.trim_start_matches(|c: char| c == 'x' || c.is_ascii_digit()) {
                "u16" | "U16" => Kind::U16,
                "i16" | "I16" => Kind::I16,
                "u24" | "U24" => Kind::U24,
                "u32" | "U32" => Kind::U32,
                "i32" | "I32" => Kind::I32,
                "c16" | "C16" => Kind::Bcd16,
                "c8" => Kind::Bcd8,
                _ => Kind::U8,
            };
            b.big_endian = r.kind.contains(['U', 'I', 'C']) && !more::discs::little(key, d);
            let Some(raw) = super::fields::read(d, at, kind, b.big_endian).and_then(|v| v.as_i64()) else { continue };
            match r.kind {
                // Ten of these make a coin.
                "coins" => {
                    let n = i64::from(le32_or_0(d, at).swap_bytes() / 10);
                    b.count(&path, n, r.lo, r.hi.max(n), format!("c:{at}"));
                }
                // A number the game shows times ten.
                k if k.starts_with("x10") => b.count(&path, raw * 10, r.lo, r.hi.max(raw * 10), format!("t:{at}")),
                // Who finished a level first: the lowest and the highest bit.
                "dkc" => {
                    let names: Vec<String> = ["Not finished", "Donkey Kong", "Diddy Kong"].map(String::from).into();
                    let now = match raw & 0x81 {
                        0x81 => 2,
                        1 => 1,
                        _ => 0,
                    };
                    b.option_at(&path, names, now, format!("d:{at}"));
                }
                // How many of a trophy or sticker, in the low ten bits.
                "n10" => {
                    b.big_endian = true;
                    b.bits(&path, at, Kind::U16, 0, 10, 0, r.lo, r.hi);
                }
                k if k.starts_with('n') => {
                    let (shift, width) = k[1..].split_once('.').and_then(|(s, w)| Some((s.parse().ok()?, w.parse().ok()?))).unwrap_or((0, 8));
                    match tables().lists.get(r.options) {
                        Some(options) => {
                            b.pick_bits(&path, at, Kind::U8, shift, width, options);
                        }
                        None => {
                            b.bits(&path, at, Kind::U8, shift, width, 0, r.lo, r.hi);
                        }
                    }
                }
                k if k.starts_with('b') && k != "bool" => {
                    b.tick(&path, at, Kind::U8, k[1..].parse().unwrap_or(0));
                }
                "bool" => {
                    b.tick(&path, at, Kind::U8, 0);
                }
                _ => match &r.list {
                    Some(list) if list.has(raw as u64) => {
                        b.pick_from(&path, at, kind, list);
                    }
                    Some(_) => b.info(&path, raw),
                    None => {
                        b.ranged(&path, at, kind, r.lo.min(raw), r.hi.max(raw));
                    }
                },
            }
        }
    }
    b.big_endian = false;
    let sums = match key {
        "dkc2" => Checksum::Touched(|d, at| seal_slots(d, "dkc2", at, 0, 0x2A8)),
        "dkc3" => Checksum::Touched(|d, at| seal_slots(d, "dkc3", at, 0, 0x28A)),
        "kirby" if slots[0].1 % 0x4C == 0 => Checksum::Touched(|d, at| seal_slots(d, "kirby", at, 0, 0x4C)),
        "kirby" => Checksum::Touched(|d, at| seal_slots(d, "kirby", at, 0x12, 0x4C)),
        "wl1" => Checksum::Touched(|d, at| seal_slots(d, "wl1", at, 0, 0x40)),
        "wl2" => Checksum::Against(wario2_copies),
        "wl3" => Checksum::Against(wario3_copy),
        "wl4" => Checksum::Against(wario4_copy),
        "sr" => Checksum::Against(rush_copies),
        "re0" => Checksum::Touched(|d, at| {
            // Someone whose item in hand was swapped holds nothing.
            let first = self::slots("re0", d).first().map_or(0, |s| s.1.wrapping_add(0x114B8));
            for bag in [first, first + 0x20] {
                if at.iter().any(|&t| t == bag + usize::from(d[bag + 0x1E]) * 4) {
                    d[bag + 0x1E] = 0xFF;
                }
            }
            seal_all(d);
        }),
        "ssbb" => Checksum::Touched(|d, at| {
            // The highest bit of a trophy's or sticker's count says that it was ever owned.
            for &t in at.iter().filter(|t| (0x84A..0x12D8).contains(*t)) {
                let owned = u16::from_be_bytes([d[t], d[t + 1]]) & 0x3FF != 0;
                d[t] = d[t] & 0x7F | u8::from(owned) << 7;
            }
            seal(d, "ssbb", &[0]);
        }),
        "dkr" => Checksum::Touched(|d, at| {
            for slot in (0..3).map(|s| s * 0x28).filter(|s| at.iter().any(|t| (*s..s + 0x28).contains(t))) {
                racing_counts(d, slot);
                seal(d, "dkr", &[slot]);
            }
            if at.iter().any(|t| (0x79..0x80).contains(t)) {
                if at.contains(&0x7D) {
                    // T.T. comes with a beaten time on every track.
                    let on = d[0x7D] & 1 == 1;
                    d[0x7D..0x7F].fill(if on { 0xFF } else { 0 });
                    d[0x7F] = d[0x7F] & 15 | if on { 0xF0 } else { 0 };
                }
                d[0x78] = d[0x79..0x80].iter().fold(5, |s: u8, b| s.wrapping_add((b >> 4) + (b & 15)));
            }
        }),
        "ptcg" => Checksum::Touched(|d, at| {
            // The highest bit is for a card that was never owned; the others make the album's count.
            for &t in at.iter().filter(|t| (0x4101..0x41E5).contains(*t)) {
                let never = d[t] == 0x80;
                flag(d, t, 7, never);
            }
            d[0x58FE] = d[0x4101..0x41E5].iter().filter(|n| **n < 0x80).count() as u8;
            d[0x5808] = d[0x587B].count_ones() as u8;
            seal(d, "ptcg", &[0]);
        }),
        "mp1" => Checksum::Touched(|d, at| {
            for board in (0..8).filter(|b| at.contains(&(0x28 + b * 4))) {
                // Each board has a flag for having been played.
                let played = d[0x28 + board * 4] & 0x7F != 0 || d[0x29 + board * 4] != 0;
                flag(d, 0x52 + (board + 1) / 8, (board + 1) % 8, played);
            }
            // A mini-game that was bought has been played.
            for t in (0x21..0x28).filter(|t| at.contains(t)) {
                d[t - 7] |= d[t];
            }
            seal(d, "mp1", &[0]);
        }),
        "mp2" => Checksum::Touched(|d, at| {
            for board in (0..6).filter(|b| at.iter().any(|t| (0x38 + b * 8..0x3E + b * 8).contains(t))) {
                // The wins on a board are also kept as a total, and each board has a flag for having been played.
                let wins = byte_sum(d, 0x38 + board * 8, 0x3E + board * 8);
                put(d, 0x36 + board * 8, &wins.to_be_bytes());
                flag(d, 0x80 + (board + 5) / 8, (board + 5) % 8, wins > 0);
            }
            let bought = (0x2D..0x34).chain([0x35]).filter(|t| at.contains(t)).collect::<Vec<_>>();
            for &t in &bought {
                d[t - 9] |= d[t];
            }
            if !bought.is_empty() {
                // Two flags say that the 50 of the first seven bytes are all owned.
                let many = ones(d, 0x2D, 7) >= 50;
                flag(d, 0x2B, 0, many);
                flag(d, 0x34, 0, many);
            }
            seal(d, "mp2", &[0]);
        }),
        _ => more::seal_of(key).unwrap_or(Checksum::Custom(seal_all)),
    };
    let mut doc = b.finish_with(kind, sums, Some(post));
    if matches!(key, "sa2c") {
        doc.rule(Arc::new(more::discs::Coats));
    }
    Some(doc.with_note(crate::i18n::tx("Close the emulator first.")))
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, value) in changes {
        let mut parts = tag.split(':');
        let kind = parts.next().unwrap_or_default();
        let mut number = || parts.next().and_then(|n| n.parse::<usize>().ok());
        let Some(at) = number() else { continue };
        if let Some(done) = more::change(d, kind, at, tag.rsplit(':').next().and_then(|n| n.parse().ok()), value) {
            done?;
            continue;
        }
        match kind {
            "bag" | "bagl" => {
                let (Some(places), Some(id)) = (number(), number()) else { continue };
                let n: u8 = value.parse().map_err(|_| "this must be a whole number")?;
                let id = bag_id(id as u16, kind == "bagl");
                match (in_bag(d, at, places, id), n) {
                    (None, 0) => {}
                    // The items after it move up, as the game keeps no gaps.
                    (Some(p), 0) => {
                        let end = at + places * 4;
                        d.copy_within(p + 4..end, p);
                        put(d, end - 4, &[0xFF; 4]);
                    }
                    (Some(p), n) => d[p + 2] = n,
                    (None, n) => {
                        let p = in_bag(d, at, places, [0xFF; 2]).ok_or("There is no room left in this bag.")?;
                        put(d, p, &[id[0], id[1], n, 0xFF]);
                    }
                }
            }
            "c" => put(d, at, &(value.parse::<u32>().map_err(|_| "this must be a whole number")? * 10).to_be_bytes()),
            "t" => {
                let n: u32 = value.parse().map_err(|_| "this must be a whole number")?;
                if n % 10 != 0 {
                    return Err(crate::i18n::tr("This amount has to be a multiple of 10.").into());
                }
                put(d, at, &(n / 10).to_le_bytes());
            }
            _ => {
                let bits = match value.as_str() {
                    "Donkey Kong" => 1,
                    "Diddy Kong" => 0x81,
                    _ => 0,
                };
                d[at] = d[at] & 0x7E | bits;
            }
        }
    }
    Ok(())
}

fn seal_all(d: &mut Vec<u8>) {
    if let Some((key, _, slots)) = game(d) {
        seal(d, key, &slots.iter().map(|s| s.1).collect::<Vec<_>>());
    }
}

/// Seals the slots that were written, in games told by their sums (which an edit has just broken).
fn seal_slots(d: &mut Vec<u8>, key: &str, touched: &[usize], first: usize, step: usize) {
    let start = first + match key {
        "dkc3" => 0x62,
        "kirby" => 0x1903,
        "wl1" => 0,
        "wl2" => 0x400,
        _ => 8,
    };
    let bases: std::collections::BTreeSet<usize> = touched.iter().filter_map(|t| Some(first + t.checked_sub(start)? / step * step)).collect();
    seal(d, key, &bases.into_iter().collect::<Vec<_>>());
}

/// Counts again what a game counts for itself, then makes its checks.
fn seal(d: &mut [u8], key: &str, bases: &[usize]) {
    for &at in bases {
        match key {
            "dkc" => {
                // Some levels are kept twice.
                for (level, on) in [(96, 10), (226, 12), (227, 12), (228, 6), (229, 4), (230, 2), (231, 4)] {
                    d[at + 0x16 + level + on] = d[at + 0x16 + level] & 0x81;
                }
                let done = (1..0xE2).filter(|&i| i != 0x6A).map(|i| (d[at + 0x16 + i] & 0x7F).count_ones()).sum::<u32>();
                d[at + 0x16] = done as u8;
                let (sum, xor) = sum_xor(d, at + 0xC, at + 0x11E);
                put(d, at + 8, &xor.to_le_bytes());
                put(d, at + 10, &sum.to_le_bytes());
            }
            "dkc2" => {
                for player in [at, at + 0x14E].into_iter().take(if d[at + 0xD] == 2 { 2 } else { 1 }) {
                    d[player + 0x12] = dkc2_done(d, player).min(255) as u8;
                    d[player + 0x14] = ones(d, player + 0x7B, 20) as u8;
                }
                let (sum, xor) = sum_xor(d, at + 0xE, at + 0x2B0);
                put(d, at + 8, &sum.to_le_bytes());
                put(d, at + 10, &xor.to_le_bytes());
            }
            "dkc3" => {
                let (sum, xor) = sum_xor(d, at + 0x68, at + 0x2EB);
                put(d, at + 0x62, &sum.to_le_bytes());
                put(d, at + 0x64, &xor.to_le_bytes());
            }
            "wl3" => {
                let flags: std::collections::HashSet<(usize, &str)> = tables().rows["wl3"].iter().filter(|r| r.group == "Treasures").map(|r| (r.at, r.kind)).collect();
                let n = flags.iter().filter(|(at, bit)| d[*at] >> bit[1..].parse::<u32>().unwrap_or(0) & 1 == 1).count();
                put(d, 0x3BD, &[(n / 100) as u8, (n / 10 % 10 << 4 | n % 10) as u8]);
                let sum = (d[0x384..0x3F0].iter().map(|&b| u32::from(b)).sum::<u32>() as u16).to_be_bytes();
                put(d, 0x791, &sum);
                put(d, 0x793, &sum);
            }
            "wl4" => {
                // The words before a slot only hold something in the first one.
                for (to, from, end) in [(0, 8, 0x40), (0x110, 0x100, 0x2E0)] {
                    if d[at + to..at + to + 8] == [0; 8] && d[at + from..at + end].iter().all(|b| *b == 0) {
                        continue;
                    }
                    // The two words of the check itself are left out.
                    let own = if from == 8 { 0 } else { words(d, at + to, at + to + 8) };
                    let sum = words(d, at + from, at + end).wrapping_sub(own).wrapping_sub(1);
                    put(d, at + to, &sum.to_le_bytes());
                    put(d, at + to + 4, &(!sum).to_le_bytes());
                }
            }
            "sa1" | "sa2" | "sa3" => {
                let end = match key {
                    "sa1" => {
                        d[at + 0x424] = d[at + 0x424] & 0xFE | u8::from(le16_or_0(d, at + 8) == 0xF);
                        0x42C
                    }
                    "sa2" => {
                        for c in at + 0x24..at + 0x29 {
                            d[c] = d[c] & 0x7F | u8::from(d[c] & 0x7F == 0x7F) << 7;
                        }
                        0x374
                    }
                    _ => 0x368,
                };
                let sum = words(d, at, at + end);
                put(d, at + end, &sum.to_le_bytes());
            }
            "soa" => {
                let sum = (0x1480..0x467C).step_by(4).fold(0, |x, i| x ^ le32_or_0(d, i));
                put(d, 0x467C, &sum.to_le_bytes());
            }
            "soad" => d[at + 0x31FC] = d[at..at + 0x31FC].iter().fold(0, |x, b| x ^ b),
            "re0" => {
                // The list of saves shows the difficulty from a copy in the header.
                d[0x47] = d[at.wrapping_add(0x16AF)];
                let sum = super::crc32_bzip2(&d[0x40..0x1203C]);
                put(d, 0x1203C, &sum.to_be_bytes());
            }
            "ssbb" => {
                let sum = super::crc32(&d[..0xC67C]);
                put(d, 0xC67C, &sum.to_be_bytes());
            }
            "dkr" => {
                let sum = racing_sum(d, at + 2, at + 0x28).to_be_bytes();
                put(d, at, &sum);
            }
            "ptcg" => {
                let sum = byte_sum(d, 0x5806, 0x58BB).to_le_bytes();
                put(d, 0x5804, &sum);
            }
            "mp1" | "mp2" => {
                let sum = byte_sum(d, 8, 0x1F8).to_be_bytes();
                put(d, 0x1F8, &sum);
            }
            "wl2" => {
                let sum = wario2_check(d, at / 0x200);
                put(d, wario2_sum(at / 0x200).0, &sum);
            }
            "wl1" => {
                // A course with a second exit counts once.
                let exits = [(0, 0b1100), (1, 0b110), (5, 0b11000), (8, 0b110), (8, 0b11000)];
                let all = [0, 1, 5, 6, 7, 8, 9].iter().map(|i| d[at + 0xB + i].count_ones()).sum::<u32>();
                let twice = exits.iter().filter(|(i, both)| d[at + 0xB + i] & both == *both).count();
                let n = (all as usize - twice) as u8;
                d[at + 0xD] = n / 10 << 4 | n % 10;
                d[0xC0 + at / 0x40] = byte_sum(d, at, at + 0x20) as u8;
            }
            "kirby" => {
                let mut n = ones(d, at + 0x1907, 0x17);
                let mut level = d[at + 0x1906];
                if level & 8 != 0 {
                    // The last level is finished, which counts as a door too.
                    level = 8;
                    n += 1;
                } else {
                    level = (0x11..0x17).find(|&i| d[at + 0x1907 + i] != 0).map_or(0, |i| 0x17 - i as u8);
                }
                // A slot with no door at all would read as an empty one.
                put(d, at + 0x1905, &[n.max(1) as u8, if n == 63 { 9 } else { level }]);
                let sum = kirby_sum(d, at);
                put(d, at + 0x1903, &sum);
            }
            _ => {}
        }
    }
}

/// What Donkey Kong Country 2 counts toward its completion rate: levels finished (bosses count
/// more), levels with every bonus room found, and four kinds of places visited.
fn dkc2_done(d: &[u8], at: usize) -> u32 {
    let bit = |from: usize, n: u64| u32::from(d[at + from + n as usize / 8] >> (n % 8) & 1);
    let levels: u32 = tables().lists.get("dkc2.finished").map_or(0, |l| l.iter().map(|(worth, n)| bit(0x9B, *n) * worth.parse::<u32>().unwrap_or(0)).sum());
    let mut rooms: HashMap<&str, bool> = HashMap::new();
    for r in tables().rows["dkc2"].iter().filter(|r| r.group == "Bonus rooms") {
        let found = d[at + r.at] >> r.kind[1..].parse::<u32>().unwrap_or(0) & 1 == 1;
        let all = rooms.entry(r.name.rsplit_once(':').map_or(r.name, |n| n.0)).or_insert(true);
        *all &= found;
    }
    levels + rooms.values().filter(|&&all| all).count() as u32 + (d[at + 0xEB] & 15).count_ones()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_ones_are_not_a_kirby_file() {
        let mut d = vec![0; 0x2000];
        let at = 0x12;
        put(&mut d, at + 0x1903, &[1, 1, 1]);
        assert!(slots("kirby", &d).is_empty(), "a block of another console's card");
        d[at + 0x190D] = 1;
        let sum = kirby_sum(&d, at);
        put(&mut d, at + 0x1903, &sum);
        assert_eq!(slots("kirby", &d).len(), 1);
    }

    #[test]
    fn the_twin_of_a_sonic_rush_copy_changes_with_it() {
        let mut d = vec![0; 0x2000];
        put(&mut d, 0, b"sonic_rush_");
        for copy in [0, 0x320] {
            d[copy + 0x10] = 1;
            let sum = crate::fmt::crc32(&d[copy + 0x10..copy + 0x320]);
            put(&mut d, copy + 0xC, &sum.to_le_bytes());
        }
        let mut doc = parse(&d).unwrap();
        doc.set("/Characters/Lives: Sonic/Value", 9.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[0x1A], out[0x33A]), (9, 9));
        assert_eq!(out[0xC..0x320], out[0x32C..0x640]);
    }

    /// A small save of a game with one slot in use, sealed.
    fn sample(key: &str) -> Vec<u8> {
        if more::seal_of(key).is_some() {
            return more::sample(key);
        }
        let mut d = vec![0; if key == "wl4" { 0x8000 } else if key.starts_with("sa") { 0x10000 } else { 0x2000 }];
        match key {
            "ll" => {
                for s in 0..3 {
                    put(&mut d, 0x100 + s * 0x385, &[1, 3, 5, 7, 9]);
                }
                put(&mut d, 0x45F, &[24, 3]);
            }
            "dkc" => put(&mut d, 0xC, b"ARER"),
            "dkc2" => put(&mut d, 0xC, b"R\x02"),
            "dkc3" => {
                put(&mut d, 0xA, b"iRAR");
                put(&mut d, 0x66, b"R\x02");
            }
            "wl3" => put(&mut d, 0x380, b"war3"),
            "wl4" => {
                put(&mut d, 0xC, b"AGBWarioLand");
                d[0x100] = 1;
            }
            "sa1" => put(&mut d, 0, b"PIRO"),
            "sa2" => put(&mut d, 0, b"MGGE"),
            "sa3" => put(&mut d, 0, b"LNTG"),
            "soa" => {
                d.resize(0x6040, 0);
                put(&mut d, 0, b"GEAE8P");
                d[0x17E4..0x1FDC].fill(0xFF);
            }
            "soad" => {
                d.resize(SKIES_DC_AT + 0x3380, 0);
                put(&mut d, SKIES_DC_AT, b"ARES VER.  1.00");
                d[SKIES_DC_AT + 0x364..SKIES_DC_AT + 0xB5C].fill(0xFF);
            }
            "re0" => {
                d.resize(0x12040, 0);
                put(&mut d, 0, b"GBZE08");
            }
            "ssbb" => {
                d.resize(0xC680, 0);
                put(&mut d, 4, &[0, 0, 0xC6, 0x60]);
                let sum = crate::fmt::crc32(&d[..0xC67C]);
                put(&mut d, 0xC67C, &sum.to_be_bytes());
            }
            "dkr" => {
                d.resize(0x800, 0);
                d[..0x200].fill(0xFF);
                d[0x28..0x50].fill(0);
                d[0x29] = 5;
                put(&mut d, 0x78, &[8, 0, 0, 0, 3, 0, 0, 0]);
            }
            "ptcg" => {
                d.resize(0x8000, 0x80);
                d[0x2000..0x5808].fill(0x80);
                put(&mut d, 0, &[4, 0x21, 5]);
                d[0x5806..0x58BB].fill(0);
                put(&mut d, 0x5800, &[8, 0, 0xB3, 0, 0, 0]);
            }
            "mp1" | "mp2" => {
                d.resize(0x800, 0);
                put(&mut d, 0, b"HUDSON\0\0");
                d[8] = if key == "mp1" { 0x12 } else { 5 };
                d[0x1F9] = d[8];
            }
            "wl2" => {
                put(&mut d, 0x400, &[26, 101, 6, 8]);
                d[0x607] = 1;
                put(&mut d, 5, &[0, 1]);
            }
            "wl1" => {
                for s in 0..3 {
                    put(&mut d, s * 0x40, &[0x19, 0x64, 0x39, 0x57]);
                }
                d[0xB] = 1;
                put(&mut d, 0xC0, &[0x0E, 0x0D, 0x0D]);
            }
            _ => {
                // Every slot of a real file has these six bytes.
                put(&mut d, 0x1922, &[2, 0x66, 0, 0, 2, 0x66]);
                put(&mut d, 0x1903, &[0xD1, 1, 1]);
            }
        }
        if key == "dkc2" || key == "dkc3" {
            let (sum, from, to) = if key == "dkc2" { (8, 0xE, 0x2B0) } else { (0x62, 0x68, 0x2EB) };
            let (s, x) = sum_xor(&d, from, to);
            put(&mut d, sum, &s.to_le_bytes());
            put(&mut d, sum + 2, &x.to_le_bytes());
        }
        d
    }

    /// Every value of a save is changed, alone and all at once, and reads back.
    fn edits(d: &[u8], what: &str) {
        let doc = parse(d).unwrap_or_else(|| panic!("{what} doesn't open"));
        let same = doc.to_bytes().unwrap();
        assert!(parse(&same).is_some(), "{what}");
        let mut paths = vec![];
        for (group, rows) in doc.view.as_object().unwrap() {
            for (row, cols) in rows.as_object().unwrap() {
                for (col, v) in cols.as_object().unwrap() {
                    paths.push((format!("/{group}/{}/{col}", row.replace('/', "~1")), v.clone()));
                }
            }
        }
        assert!(!paths.is_empty(), "{what}");
        let other = |p: &str, v: &serde_json::Value| -> Option<serde_json::Value> {
            Some(match v {
                serde_json::Value::Bool(b) => (!b).into(),
                serde_json::Value::Number(_) => {
                    let (lo, hi) = doc.range(p)?;
                    if v == &hi { lo } else { hi }
                }
                _ => doc.choices(p)?.iter().find(|o| Some(o.as_str()) != v.as_str())?.clone().into(),
            })
        };
        let mut all = parse(d).unwrap();
        let (mut want, mut skipped) = (vec![], 0);
        let step = paths.len() / 60 + 1;
        for (i, (p, v)) in paths.iter().enumerate() {
            // A career with nobody beaten has no wins to change.
            skipped += usize::from(doc.kind_name == more::PUNCH && p.contains("/Wins/") && doc.range(p).is_none());
            // Everything worn, and what the game works out again, is only shown.
            let shown = [more::quests::FORCE, more::quests::ARK, more::quests::ACTRAISER, more::voyages::SONIC, more::voyages::PHANTASIA, more::PHANTASY, more::library::BROS].contains(&doc.kind_name.as_str()) && !doc.editable.contains_key(p);
            skipped += usize::from(shown);
            let Some(new) = other(p, v) else { continue };
            // The items of Phantasy Star share the room of one bag, a career starts over with nobody beaten, and a Chao with a color is no jewel.
            let shared = doc.kind_name == more::PHANTASY && p.contains("tems/") || doc.kind_name == more::voyages::QUEST && p.starts_with("/Items/") || doc.kind_name == more::PUNCH && p.contains("/Last opponent beaten/") || p.starts_with("/Looks/") && p.ends_with("/Jewel");
            if !shared {
                all.set(p, new.clone()).unwrap();
                want.push((p, new.clone()));
            }
            skipped += usize::from(shared);
            if i % step > 0 {
                continue;
            }
            let mut one = parse(d).unwrap();
            one.set(p, new.clone()).unwrap();
            let back = parse(&one.to_bytes().unwrap()).unwrap_or_else(|| panic!("{what} {p}"));
            assert_eq!(back.view.pointer(p), Some(&new), "{what} {p}");
            assert!(one.agrees_with(&back), "{what} {p}");
        }
        assert!((want.len() + skipped) * 10 > paths.len() * 9, "{what}: {} of {}", want.len(), paths.len());
        let back = parse(&all.to_bytes().unwrap()).unwrap();
        assert!(all.agrees_with(&back), "{what} all");
        for (p, new) in want {
            assert_eq!(back.view.pointer(p), Some(&new), "{what} all, {p}");
        }
    }

    #[test]
    fn wario_land_2_and_3_write_their_other_copies_too() {
        let mut d = sample("wl2");
        d.copy_within(0x600..0x800, 0x800);
        let at = wario2_sum(2).0;
        let sum = wario2_check(&d, 2);
        put(&mut d, at, &sum);
        let out = changed(&d, "/Status/Stage coins/Value");
        assert_ne!(&out[0x600..0x800], &d[0x600..0x800]);
        assert_eq!(&out[0x800..0xA00], &out[0x600..0x800]);
        // A copy that was different stays as it was.
        assert_eq!(&out[0xC00..0xE00], &d[0xC00..0xE00]);
        assert!(has(&out, at, &wario2_check(&out, 2)));

        let mut d = sample("wl3");
        d.copy_within(0x380..0x400, 0xB80);
        let out = changed(&d, "/Status/Coins/Value");
        assert_ne!(&out[0x380..0x400], &d[0x380..0x400]);
        assert_eq!(&out[0xB80..0xC00], &out[0x380..0x400]);

        let mut d = sample("wl4");
        d.copy_within(0x100..0x2E0, 0x300);
        let out = changed(&d, "/Status/Money/Slot 1");
        assert_ne!(&out[0x100..0x2E0], &d[0x100..0x2E0]);
        assert_eq!(&out[0x300..0x4E0], &out[0x100..0x2E0]);

        // Super Hard Mode is in the header, once for both slots.
        d[0x500] = 1;
        let mut doc = parse(&d).unwrap();
        assert!(doc.view.pointer("/Status/Super Hard Mode/Slot 2").is_none());
        doc.set("/Status/Super Hard Mode/Value", true.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[0xA], d[0xA] | 1);

        // Beating Golden Diva sets bit 4 of her stage's flags.
        let mut doc = parse(&d).unwrap();
        doc.set("/Levels/Golden Diva: Defeated/Slot 1", true.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[0x1AC], d[0x1AC] | 0x10);
    }

    /// The save with one amount raised.
    fn changed(d: &[u8], path: &str) -> Vec<u8> {
        let mut doc = parse(d).unwrap();
        let now = doc.view.pointer(path).and_then(serde_json::Value::as_i64).unwrap();
        doc.set(path, (now + 10).into()).unwrap();
        doc.to_bytes().unwrap()
    }

    #[test]
    fn sonic_advance_opens_with_its_first_copy_erased() {
        let mut d = vec![0; 0x10000];
        for copy in 1..10 {
            put(&mut d, copy * 0x1000, b"PIRO");
        }
        assert_eq!(newest(&d, b"PIRO", 10), Some(0x9000));
        d[0x2000] = 0;
        assert_eq!(newest(&d, b"PIRO", 10), Some(0x1000));
    }

    #[test]
    fn a_chao_has_a_color_or_a_jewel() {
        let d = sample("sa2c");
        let mut doc = parse(&d).unwrap();
        let groups = doc.view.as_object().unwrap().iter();
        let chao = groups.flat_map(|(g, rows)| rows.as_object().unwrap().iter().map(move |(r, cols)| (g, r, cols)));
        let color = chao.filter(|(_, _, cols)| cols.get("Color").is_some()).map(|(g, r, _)| format!("/{g}/{r}/Color")).next().unwrap();
        let jewel = color.replace("/Color", "/Jewel");
        let at = |b: &[u8]| [b[0x3BBC - 0x40], b[0x3BBD - 0x40], b[0x3BBE - 0x40]];
        for (p, other, want) in [(&color, &jewel, [true, true, false]), (&jewel, &color, [false, false, true]), (&color, &jewel, [true, true, false])] {
            let some = doc.choices(p).unwrap().iter().find(|c| *c != "Normal").unwrap().clone();
            doc.set(p, some.into()).unwrap();
            assert_eq!(doc.view.pointer(other), Some(&"Normal".into()));
            assert_eq!(at(&doc.to_bytes().unwrap()).map(|b| b != 0), want, "{p}");
        }
    }

    #[test]
    fn sonic_adventure_2_on_pc_keeps_some_values_elsewhere() {
        // A main save: everything is 0x40 earlier than on the GameCube.
        let mut d = vec![0; 0x6000];
        d[0x289C - 0x40] = 91;
        if let Some(Checksum::Touched(f)) = more::seal_of("sa2m") {
            f(&mut d, &[]);
        }
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Status/Lives/Value"), Some(&91.into()));
        doc.set("/Status/Hero story/Value", "Finished".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        // The story, its ending's flag and the one emblem that gives.
        assert_eq!((out[0x288B - 0x40], out[0x5D13 - 0x40], out[0x288E - 0x40], out[0x288D - 0x40]), (45, 1, 1, 0));

        let mut doc = parse(&sample("sa2c")).unwrap();
        doc.set("/Places/Hero Garden/Value", true.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[0x308C - 0x40], 1 << 4);
    }

    #[test]
    fn every_value_reads_back() {
        for (key, kind) in GAMES {
            let d = sample(key);
            assert_eq!(game(&d).map(|g| g.1), Some(*kind), "{key}");
            edits(&d, key);
        }
    }

    /// A row of a common kind is always there, whatever its value.
    #[test]
    fn no_row_goes_missing() {
        // The DX version of Link's Awakening keeps its slots further apart. This one has an emulator's clock at the end.
        let mut dx = vec![0; 0x8030];
        for s in 0..3 {
            put(&mut dx, 0x100 + s * 0x3AD, &[1, 3, 5, 7, 9]);
        }
        put(&mut dx, 0x45F, &[24, 3]);
        for (key, d, original) in GAMES.iter().map(|&(key, _)| (key, sample(key), key == "ll")).chain([("ll", dx, false)]) {
            let doc = parse(&d).unwrap();
            let shown: std::collections::HashSet<&str> = doc.view.as_object().unwrap().values().filter_map(|g| g.as_object()).flat_map(|g| g.iter().flat_map(|(row, cols)| std::iter::once(row.as_str()).chain(cols.as_object().into_iter().flatten().map(|c| c.0.as_str())))).collect();
            let plain = |k: &str| ["u", "U", "i", "I", "b", "c", "C", "n", "shown"].iter().any(|p| k.strip_prefix(p).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit() || b == b'.')));
            let gone: Vec<&str> = tables().rows[key].iter().filter(|r| plain(r.kind) && !(original && (r.group == "Photos" || r.name == "Tunic")) && !shown.contains(r.name)).map(|r| r.name).collect();
            assert!(gone.is_empty(), "{key}: {gone:?}");
        }
    }

    #[test]
    fn diddy_kong_racing_counts_its_balloons() {
        let mut doc = parse(&sample("dkr")).unwrap();
        for (p, v) in [
            ("Races/Dino Domain: Ancient Lake", "Silver coins too"),
            ("Races/Future Fun Land: Star City", "Won"),
            ("Bosses and T.T./Sherbet Island: Boss race 2", "Won"),
            ("Bosses and T.T./Dino Domain: Fire Mountain", "Won"),
        ] {
            doc.set(&format!("/{p}/Slot 2"), v.into()).unwrap();
        }
        let d = doc.to_bytes().unwrap();
        let s = &d[0x28..0x50];
        // Three balloons, two in the first world and one in the last, and a piece of each amulet.
        assert_eq!((s[0xE], s[0xF], s[0x13] & 0x3F), (3 << 1, 2 << 2, 1 << 3 | 1));
        assert_eq!(u16::from_be_bytes([s[0x12], s[0x13]]) >> 6 & 15, 1);
        assert_eq!((s[0xC] & 7, s[0xD]), (1, 0));
    }

    #[test]
    fn a_shorter_boxing_career_drops_what_came_after() {
        let d = sample("spo");
        let row = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned();
        let mut doc = parse(&d).unwrap();
        doc.set("/Best times/Bald Bull/Slot 1", 4321.into()).unwrap();
        doc.set("/Career/Last opponent beaten/Slot 1", "Gabby Jay".into()).unwrap();
        doc.set("/Career/Wins/Slot 1", 5.into()).unwrap();
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert!(doc.agrees_with(&back));
        assert_eq!((row(&back, "/Career/Wins/Slot 1"), row(&back, "/Best times/Bald Bull/Slot 1")), (Some(5.into()), None));
        let mut doc = parse(&d).unwrap();
        doc.set("/Career/Last opponent beaten/Slot 1", "Nobody yet".into()).unwrap();
        let new = doc.to_bytes().unwrap();
        let back = parse(&new).unwrap();
        assert!(doc.agrees_with(&back) && !back.editable.contains_key("/Career/Wins/Slot 1"));
        assert_eq!(new[0x118], 0xFF);
        let mut doc = parse(&new).unwrap();
        doc.set("/Career/Last opponent beaten/Slot 1", "Bear Hugger".into()).unwrap();
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert!(doc.agrees_with(&back));
        assert_eq!(row(&back, "/Career/Wins/Slot 1"), Some(2.into()));
    }

    #[test]
    fn the_original_awakening_has_no_tunic_or_photos() {
        let doc = parse(&sample("ll")).unwrap();
        assert!(doc.editable.contains_key("/Items/Button A/Slot 1"));
        assert!(!doc.editable.contains_key("/Items/Tunic/Slot 1"));
        assert!(!doc.editable.contains_key("/Photos/Photo 1/Slot 1"));
        // The four dungeon keys follow the byte after the seashells' neighbour, one each.
        let mut doc = doc;
        doc.set("/Key items/Tail Key/Slot 1", true.into()).unwrap();
        doc.set("/Key items/Bird Key/Slot 1", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x415..0x41A], [0, 1, 0, 0, 1]);
    }

    /// A file that ends right after the marks of a game's slots.
    #[test]
    fn cut_off_files_dont_crash() {
        for &(key, _) in GAMES {
            let d = sample(key);
            for n in (0..d.len().min(0x2000)).step_by(0x3B) {
                parse(&d[..n]);
            }
        }
        for step in [0x385, 0x3AD] {
            let mut d = vec![0; 0x103 + 2 * step + 8];
            for s in 0..3 {
                put(&mut d, 0x100 + s * step, &[1, 3, 5, 7, 9]);
            }
            assert!(parse(&d).is_none());
        }
    }

    #[test]
    fn other_files_are_left_alone() {
        for n in [0x200, 0x800, 0x2000, 0x8000, 0x10000] {
            assert!(parse(&vec![0; n]).is_none());
            assert!(parse(&vec![0xFF; n]).is_none());
            assert!(parse(&(0..n).map(|i| (i * 7 + i / 256) as u8).collect::<Vec<_>>()).is_none());
        }
    }

    /// Reads real saves from the folder CLASSICS_SAVES and changes everything in them.
    #[test]
    #[ignore]
    fn real_saves() {
        let mut dirs = vec![std::path::PathBuf::from(std::env::var("CLASSICS_SAVES").expect("CLASSICS_SAVES"))];
        let mut seen = std::collections::BTreeMap::new();
        while let Some(dir) = dirs.pop() {
            for f in std::fs::read_dir(dir).unwrap().flatten() {
                if f.path().is_dir() {
                    dirs.push(f.path());
                    continue;
                }
                let d = std::fs::read(f.path()).unwrap();
                let inner = more::inner(&d).map_or_else(|| d.clone(), |i| i.0);
                let Some((key, kind, slots)) = game(&inner) else { continue };
                let name = f.path().display().to_string();
                let out = parse(&d).unwrap().to_bytes().unwrap();
                if out != d {
                    println!("{name}: an unchanged save differs in {} bytes", out.iter().zip(&d).filter(|(a, b)| a != b).count());
                }
                let mut sealed = inner.clone();
                let step = [("dkc2", 0x2A8), ("dkc3", 0x28A)].into_iter().find(|s| s.0 == key).map_or(1, |s| s.1);
                seal(&mut sealed, key, &slots.iter().map(|s| s.1 / step * step).collect::<Vec<_>>());
                let n = sealed.iter().zip(&inner).filter(|(a, b)| a != b).count();
                if n > 0 {
                    println!("{name}: {n} counts or sums differ");
                }
                edits(&d, &name);
                seen.entry(kind).or_insert_with(Vec::new).push(name.rsplit('/').take(3).collect::<Vec<_>>().join(" "));
            }
        }
        for (k, v) in seen {
            println!("{k}: {} {v:?}", v.len());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        for (key, _) in GAMES {
            crate::edit_fuzz::edits_hold(key, &sample(key), 12);
        }
    }
}
