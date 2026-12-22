//! Monster Hunter Generations Ultimate (Switch): the `system` file, with up to three hunters.
//! No checksum. The layout, Hunter Rank steps and charm tables are ported from MHGU Save Editor
//! (GPL-3.0); item and skill names are from MHGU Database (MIT), see THIRD_PARTY_NOTICES.md.

use super::fields::{Builder, Checksum, Choices};
use crate::i18n::{trf, tx};
use crate::tree::TreeDoc;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

pub use super::mhgu_materials::MATERIALS;

pub const KIND: &str = "Monster Hunter Generations Ultimate save";
const SIZE: usize = 5_159_100;
const VERSION: usize = 0x24;
const USED: usize = 0x28;
const LAST_PLAYED: usize = 0x2B;
/// Where each hunter starts, counted from the version.
const STARTS: usize = 0x34;
const HUNTER: usize = 0x11F8C4;

// Within a hunter.
const BOX: usize = 0x278;
const SLOTS: usize = 2300;
const HR_POINTS: usize = 0x280B;
const ZENNY: usize = 0x280F;
const ACADEMY: usize = 0x2817;
const VILLAGE: usize = 0x281B;
const VILLAGE_G: usize = 0x282B;
const PROGRESS: usize = 0x2F77;
const EQUIPMENT: usize = 0x62EE;
const PIECES: usize = 2000;
const PIECE: usize = 36;
const OBTAINED: usize = 0x22497;
const PLAY_TIME: usize = 0x2248B;
const NAME: usize = 0x23B7D;
const PALICOES: usize = 0x23BB6;
const PALICO: usize = 324;
const HUB_STAR: usize = 0x2C4DC;
const CARD: usize = 0xC71BD;
/// The same values again, for the list of hunters and the Guild Card.
const TIME_COPIES: [usize; 2] = [0x20, CARD + 0x914];
const ZENNY_COPY: usize = 0x24;
const RANK_COPIES: [usize; 2] = [0x28, CARD + 0x16];

const STACK: i64 = 99;
const MAX_MONEY: i64 = 9_999_999;
const MAX_VILLAGE: i64 = 20_000;
/// 9999:59:59
const MAX_TIME: i64 = 35_999_999;
/// How many free box slots are listed for new items.
const SPARE: usize = 20;
const TALISMAN: u8 = 6;
/// Its number at +0x12 is the item it came from: Mystery, Shining, Timeworn or Enduring Charm.
const FIRST_CHARM: u16 = 353;
const EMPTY: &str = "Empty slot";
const NO_SKILL: &str = "None";

const VILLAGES: [&str; 4] = ["Bherna", "Kokoto", "Pokke", "Yukumo"];
const TALISMANS: [&str; 10] = ["Pawn", "Bishop", "Knight", "Rook", "Queen", "King", "Dragon", "Hero", "Legend", "Creator"];
const FORTES: [&str; 8] = ["Charisma", "Fighting", "Protection", "Assisting", "Healing", "Bombing", "Gathering", "Beast"];

/// Hunter Rank points for ranks 14 to 51; those below need none.
const RANK_LOW: [u32; 38] = [
    32050, 33470, 34960, 36520, 38150, 39850, 41620, 43460, 45370, 47350, 49400, 51520, 53710, 55970, 58300, 60700, 63170, 65710, 68320, 71000, 73750,
    76570, 79460, 82420, 85450, 88550, 91720, 94960, 98270, 101650, 105100, 108620, 112210, 115870, 119600, 123400, 127270, 131210,
];
/// From 52 up: the first rank, its points, and the points per rank after it.
const RANK_BANDS: [(u32, u32, u32); 10] = [
    (52, 135220, 4010),
    (102, 335790, 4080),
    (202, 743860, 4150),
    (302, 1158930, 4220),
    (402, 1581000, 4290),
    (502, 2010070, 4360),
    (602, 2446140, 4430),
    (702, 2889210, 4500),
    (802, 3339280, 4570),
    (902, 3796350, 4640),
];
const MAX_RANK: u32 = 999;

fn rank_points(rank: u32) -> u32 {
    match rank {
        0..=13 => 0,
        14..=51 => RANK_LOW[rank as usize - 14],
        _ => RANK_BANDS.iter().rev().find(|b| b.0 <= rank).map_or(0, |b| b.1 + (rank - b.0) * b.2),
    }
}

struct Item {
    name: &'static str,
    /// The game keeps it in the box, so it can be put there.
    boxed: bool,
}

/// What a charm of one kind can give: the points of each skill, and the most slots.
#[derive(Default)]
struct Charm {
    skills: [HashMap<u8, (i64, i64)>; 2],
    slots: i64,
    choices: [Option<Choices>; 2],
}

struct Tables {
    items: HashMap<u16, Item>,
    ids: HashMap<&'static str, u16>,
    choices: Choices,
    skills: HashMap<u8, &'static str>,
    skill_ids: HashMap<&'static str, u8>,
    charms: [Charm; 4],
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut items = HashMap::new();
        let mut skills = HashMap::new();
        let mut charms: [Charm; 4] = Default::default();
        for l in include_str!("data/mhgu.tsv").lines() {
            let c: Vec<&'static str> = l.split('\t').collect();
            let n = |i: usize| c.get(i).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
            match (c[0], c.len()) {
                ("I", 4) => drop(items.insert(n(1) as u16, Item { name: c[2], boxed: c[3] != "-" })),
                ("S", 3) => drop(skills.insert(n(1) as u8, c[2])),
                (kind, 5) => {
                    let Some(charm) = charms.get_mut(n(1) as usize) else { continue };
                    match kind {
                        "A" => drop(charm.skills[0].insert(n(2) as u8, (n(3), n(4)))),
                        "B" => drop(charm.skills[1].insert(n(2) as u8, (n(3), n(4)))),
                        _ => charm.slots = n(4),
                    }
                }
                _ => {}
            }
        }
        for charm in &mut charms {
            for i in 0..2 {
                let mut names: Vec<(String, u64)> = charm.skills[i].keys().filter_map(|t| Some((skills.get(t)?.to_string(), u64::from(*t)))).collect();
                names.sort();
                if i == 1 {
                    names.insert(0, (NO_SKILL.into(), 0));
                }
                charm.choices[i] = Some(Choices::new(&names));
            }
        }
        let mut names: Vec<(String, u64)> = items.iter().filter(|(_, i)| i.boxed).map(|(id, i)| (i.name.to_string(), u64::from(*id))).collect();
        names.sort();
        names.insert(0, (EMPTY.into(), 0));
        Tables {
            ids: items.iter().map(|(id, i)| (i.name, *id)).collect(),
            choices: Choices::new(&names),
            skill_ids: skills.iter().map(|(id, n)| (*n, *id)).collect(),
            items,
            skills,
            charms,
        }
    })
}

fn u16_at(d: &[u8], at: usize) -> u16 {
    d.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn put32(d: &mut [u8], at: usize, v: u32) {
    if let Some(b) = d.get_mut(at..at + 4) {
        b.copy_from_slice(&v.to_le_bytes());
    }
}

fn text(d: &[u8], at: usize) -> String {
    let b = d.get(at..at + 32).unwrap_or_default();
    String::from_utf8_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]).into_owned()
}

/// The hunters in use: their number and where they start.
fn hunters(d: &[u8]) -> Vec<(usize, usize)> {
    (0..3).filter(|&i| d[USED + i] == 1).map(|i| (i, VERSION + u32_at(d, STARTS + 4 * i) as usize)).collect()
}

/// Item number (12 bits) and count (7 bits) of a box slot; the slots follow each other bit by bit.
fn stack(d: &[u8], hunter: usize, slot: usize) -> (u16, u8) {
    let v = u32_at(d, hunter + BOX + slot * 19 / 8) >> (slot * 19 % 8);
    ((v & 0xFFF) as u16, (v >> 12 & 0x7F) as u8)
}

fn put_stack(d: &mut [u8], hunter: usize, slot: usize, id: u16, count: u8) {
    let (at, shift) = (hunter + BOX + slot * 19 / 8, slot * 19 % 8);
    let new = u32::from(id & 0xFFF) | u32::from(count & 0x7F) << 12;
    let v = u32_at(d, at) & !(0x7_FFFF << shift) | new << shift;
    put32(d, at, v);
}

/// The rank is worked out from points once the game has lifted the limit at the end of its story.
fn rank(d: &[u8], hunter: usize) -> (u32, bool) {
    let star = u32::from(u16_at(d, hunter + HUB_STAR));
    if star == 0 || d[hunter + PROGRESS + 2] & 0x10 == 0 {
        return (star.min(12), false);
    }
    let points = u32_at(d, hunter + HR_POINTS);
    ((13..=MAX_RANK).rev().find(|&n| points >= rank_points(n)).unwrap_or(13), true)
}

/// Which charm it is, both skills, both points and the slots.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Talisman {
    charm: usize,
    skills: [u8; 2],
    points: [i64; 2],
    slots: i64,
}

impl Talisman {
    fn read(p: &[u8]) -> Option<Self> {
        let charm = u16_at(p, 0x12).checked_sub(FIRST_CHARM).filter(|&c| c < 4)?;
        Some(Talisman { charm: charm.into(), skills: [p[0x0C], p[0x0D]], points: [i64::from(p[0x0E] as i8), i64::from(p[0x0F] as i8)], slots: p[0x10].into() })
    }

    fn write(&self, p: &mut [u8]) {
        p[0x0C..0x11].copy_from_slice(&[self.skills[0], self.skills[1], self.points[0] as i8 as u8, self.points[1] as i8 as u8, self.slots as u8]);
    }

    /// Whether the game could have given it.
    fn check(&self) -> Result<(), String> {
        let t = tables();
        let charm = &t.charms[self.charm];
        for i in 0..2 {
            let (id, n) = (self.skills[i], self.points[i]);
            if i == 1 && id == 0 {
                if n != 0 {
                    return Err(tx("Choose the talisman's second skill before its points").to_string());
                }
                continue;
            }
            let (lo, hi) = *charm.skills[i].get(&id).ok_or("pick a skill from the list")?;
            if !(lo..=hi).contains(&n) || n == 0 {
                return Err(trf("{0} takes {1} to {2} points on this talisman", &[&t.skills.get(&id).unwrap_or(&""), &lo, &hi]));
            }
        }
        if self.skills[0] == self.skills[1] {
            return Err(tx("The two skills of a talisman must differ").to_string());
        }
        (0..=charm.slots).contains(&self.slots).then_some(()).ok_or_else(|| "this talisman can't have so many slots".to_string())
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && u32_at(d, VERSION) == 198 && d[USED..=LAST_PLAYED].iter().all(|&b| b < 3) && {
        let h = hunters(d);
        !h.is_empty() && h.iter().all(|&(_, at)| at >= 0x100 && at + HUNTER <= SIZE)
    }
}

fn read_hunter(b: &mut Builder, d: &[u8], number: usize, at: usize, materials: bool) {
    let t = tables();
    let key = format!("Hunter {}", number + 1);
    let name = text(d, at + NAME);
    let path = |k: &'static str| ["Hunters".to_string(), key.clone(), k.to_string()];
    let count = |b: &mut Builder, p: [String; 3], n: i64, lo: i64, hi: i64, tag: String| b.count(&[&p[0], &p[1], &p[2]], n, lo.min(n), hi.max(n), tag);
    b.info(&["Hunters", &key, "Name"], name.as_str());
    let (hr, free) = rank(d, at);
    if free {
        count(b, path("Hunter Rank"), hr.into(), 13, MAX_RANK.into(), format!("h{at}"));
    } else {
        b.info(&["Hunters", &key, "Hunter Rank"], hr);
    }
    let value = |o: usize| i64::from(u32_at(d, at + o));
    count(b, path("Zenny"), value(ZENNY), 0, MAX_MONEY, format!("z{at}"));
    count(b, path("Wycademy points"), value(ACADEMY), 0, MAX_MONEY, format!("v{}", at + ACADEMY));
    count(b, path("Play time (seconds)"), value(PLAY_TIME), 0, MAX_TIME, format!("p{at}"));
    for (i, village) in VILLAGES.iter().enumerate() {
        let row = format!("{}-{}", number + 1, i + 1);
        b.info(&["Village points", &row, "Village"], *village);
        b.info(&["Village points", &row, "Hunter"], name.as_str());
        for (column, o) in [("Points", VILLAGE), ("G Rank points", VILLAGE_G)] {
            count(b, ["Village points".into(), row.clone(), column.into()], value(o + 4 * i), 0, MAX_VILLAGE, format!("v{}", at + o + 4 * i));
        }
    }
    let mut free = 0;
    let mut seen = HashSet::new();
    for i in 0..SLOTS {
        let (id, n) = stack(d, at, i);
        free += usize::from(id == 0);
        if id == 0 && free > SPARE {
            continue;
        }
        let row = format!("{}-{:04}", number + 1, i + 1);
        let item = t.items.get(&id);
        let shown = if id == 0 { EMPTY.to_string() } else { item.map_or_else(|| format!("Item {id}"), |i| i.name.to_string()) };
        if id != 0 && !item.is_some_and(|i| i.boxed) {
            b.info(&["Item box", &row, "Item"], shown.as_str());
            b.info(&["Item box", &row, "Count"], n);
        } else {
            b.option_from(&["Item box", &row, "Item"], &t.choices, &shown, format!("i{at}:{i}"));
            count(b, ["Item box".into(), row.clone(), "Count".into()], n.into(), i64::from(id != 0), STACK, format!("n{at}:{i}"));
        }
        b.info(&["Item box", &row, "Hunter"], name.as_str());
        if materials && MATERIALS.contains(&shown.as_str()) && seen.insert(id) {
            b.count(&["Crafting materials", &shown], n.into(), 1, STACK.max(n.into()), format!("c{at}:{i}:{id}"));
        }
    }
    for i in 0..PIECES {
        let p = at + EQUIPMENT + i * PIECE;
        if d[p] & 0x1F != TALISMAN {
            continue;
        }
        let Some(now) = Talisman::read(&d[p..p + PIECE]) else { continue };
        let row = format!("{}-{:04}", number + 1, i + 1);
        let kind = usize::from(u16_at(d, p + 2)).checked_sub(1).and_then(|k| TALISMANS.get(k)).unwrap_or(&"?");
        b.info(&["Talismans", &row, "Talisman"], *kind);
        b.info(&["Talismans", &row, "Hunter"], name.as_str());
        let skill = |i: usize| if now.skills[i] == 0 { NO_SKILL } else { t.skills.get(&now.skills[i]).copied().unwrap_or("?") };
        let charm = &t.charms[now.charm];
        let known = now.check().is_ok();
        for (i, [s, n]) in [["Skill 1", "Points 1"], ["Skill 2", "Points 2"]].into_iter().enumerate() {
            match &charm.choices[i] {
                Some(choices) if known && !charm.skills[i].is_empty() => {
                    b.option_from(&["Talismans", &row, s], choices, skill(i), format!("t{p}:s{i}"));
                    b.count(&["Talismans", &row, n], now.points[i], -10, 13, format!("t{p}:p{i}"));
                }
                _ => {
                    b.info(&["Talismans", &row, s], skill(i));
                    b.info(&["Talismans", &row, n], now.points[i]);
                }
            }
        }
        if known {
            b.count(&["Talismans", &row, "Slots"], now.slots, 0, charm.slots, format!("t{p}:l"));
        } else {
            b.info(&["Talismans", &row, "Slots"], now.slots);
        }
    }
    for i in 0..84 {
        let p = at + PALICOES + i * PALICO;
        if d[p] == 0 {
            continue;
        }
        let row = format!("{}-{:02}", number + 1, i + 1);
        let level = i64::from(d[p + 0x24]) + 1;
        b.info(&["Palicoes", &row, "Name"], text(d, p));
        b.info(&["Palicoes", &row, "Hunter"], name.as_str());
        b.info(&["Palicoes", &row, "Forte"], *FORTES.get(usize::from(d[p + 0x25])).unwrap_or(&"?"));
        // Skills are limited by level, so it's only raised.
        b.count(&["Palicoes", &row, "Level"], level, level, level.max(99), format!("l{p}"));
    }
}

fn apply(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let t = tables();
    let part = |s: &str, i: usize| -> usize { s[1..].split(':').nth(i).and_then(|n| n.parse().ok()).unwrap_or(0) };
    // Items first, so a count is checked against the item that is there in the end.
    for (tag, name) in chosen.iter().filter(|(t, _)| t.starts_with('i')) {
        let (at, slot) = (part(tag, 0), part(tag, 1));
        if name == EMPTY {
            put_stack(d, at, slot, 0, 0);
            continue;
        }
        let id = *t.ids.get(name.as_str()).ok_or("pick an item from the list")?;
        let n = stack(d, at, slot).1.max(1);
        put_stack(d, at, slot, id, n);
        // The game notes every item that was ever owned; the Smithy lists by that.
        if let Some(b) = d.get_mut(at + OBTAINED + usize::from(id / 8)) {
            *b |= 1 << (id % 8);
        }
    }
    let mut talismans: Vec<(usize, Talisman)> = vec![];
    for (tag, value) in chosen {
        let kind = tag.as_bytes().first().copied().unwrap_or(0);
        let number = || value.parse::<i64>().map_err(|_| "this must be a whole number");
        let at = part(tag, 0);
        match kind {
            b'v' => put32(d, at, number()? as u32),
            b'z' => [ZENNY, ZENNY_COPY].iter().try_for_each(|o| Ok::<(), &str>(put32(d, at + o, number()? as u32)))?,
            b'p' => [PLAY_TIME, TIME_COPIES[0], TIME_COPIES[1]].iter().try_for_each(|o| Ok::<(), &str>(put32(d, at + o, number()? as u32)))?,
            b'h' => {
                let n = number()?.clamp(13, MAX_RANK.into()) as u32;
                put32(d, at + HR_POINTS, rank_points(n));
                for o in RANK_COPIES {
                    d[at + o..at + o + 2].copy_from_slice(&(n as u16).to_le_bytes());
                }
            }
            b'l' => d[at + 0x24] = (number()?.clamp(1, 99) - 1) as u8,
            b'n' | b'c' => {
                let slot = part(tag, 1);
                let id = stack(d, at, slot).0;
                // A material's own row counts only while the material is still in that slot.
                if kind == b'c' && usize::from(id) != part(tag, 2) {
                    continue;
                }
                let n = number()?.clamp(0, STACK) as u8;
                if id == 0 && n > 0 {
                    return Err(tx("Choose an item for this slot before its count").to_string());
                }
                put_stack(d, at, slot, if n == 0 { 0 } else { id }, n);
            }
            b't' => {
                let i = match talismans.iter().position(|(p, _)| *p == at) {
                    Some(i) => i,
                    None => {
                        talismans.push((at, Talisman::read(&d[at..at + PIECE]).ok_or("the talisman can't be read back")?));
                        talismans.len() - 1
                    }
                };
                let new = &mut talismans[i].1;
                let skill = || if value == NO_SKILL { Some(0) } else { t.skill_ids.get(value.as_str()).copied() }.ok_or("pick a skill from the list");
                match tag.split(':').nth(1) {
                    Some("s0") => new.skills[0] = skill()?,
                    Some("s1") => {
                        new.skills[1] = skill()?;
                        if new.skills[1] == 0 {
                            new.points[1] = 0;
                        }
                    }
                    Some("p0") => new.points[0] = number()?,
                    Some("p1") => new.points[1] = number()?,
                    _ => new.slots = number()?,
                }
            }
            _ => {}
        }
    }
    for (at, new) in talismans {
        new.check()?;
        new.write(&mut d[at..at + PIECE]);
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Monster Hunter Generations Ultimate save".into());
    }
    let mut b = Builder::new(d);
    let all = hunters(d);
    let last = all.iter().map(|h| h.0).find(|&i| i == usize::from(d[LAST_PLAYED])).unwrap_or(all[0].0);
    for (number, at) in all {
        read_hunter(&mut b, d, number, at, number == last);
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(apply)).with_note(tx("Close the game or emulator first. Names show in English.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// One hunter with two items, a talisman and a Palico.
    fn small() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        let at = 0x18CC9C;
        put32(&mut d, VERSION, 198);
        d[USED] = 1;
        for i in 0..3 {
            put32(&mut d, STARTS + i * 4, (at - VERSION + i * HUNTER) as u32);
        }
        d[at + NAME..at + NAME + 6].copy_from_slice(b"Player");
        d[at + HUB_STAR] = 13;
        d[at + PROGRESS + 2] = 0x10;
        put32(&mut d, at + HR_POINTS, 33470);
        put32(&mut d, at + ZENNY, 188_637);
        put_stack(&mut d, at, 0, 9, 17);
        put_stack(&mut d, at, 2, tables().ids["Iron Ore"], 5);
        let p = at + EQUIPMENT + PIECE;
        d[p] = TALISMAN;
        d[p + 2] = 1;
        Talisman { charm: 0, skills: [114, 0], points: [4, 0], slots: 1 }.write(&mut d[p..p + PIECE]);
        d[p + 0x12..p + 0x14].copy_from_slice(&FIRST_CHARM.to_le_bytes());
        d[at + PALICOES..at + PALICOES + 3].copy_from_slice(b"Cat");
        d[at + PALICOES + 0x24] = 9;
        d
    }

    #[test]
    fn tables_read() {
        let t = tables();
        assert_eq!((t.items.len(), t.ids.len(), t.skills.len()), (2990, 2990, 205));
        assert!(MATERIALS.iter().all(|m| t.items[&t.ids[m]].boxed));
        assert_eq!([13, 14, 51, 52, 101, 102, 999].map(rank_points), [0, 32050, 131210, 135220, 331710, 335790, 4246430]);
        assert_eq!(t.charms.each_ref().map(|c| (c.skills[0].len(), c.skills[1].len(), c.slots)), [(59, 0, 1), (71, 74, 2), (56, 105, 3), (62, 94, 3)]);
    }

    #[test]
    fn hunters_edit() {
        let d = small();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Hunters"]["Hunter 1"]["Hunter Rank"], 15);
        assert_eq!(doc.view["Item box"]["1-0001"]["Item"], "Potion");
        let skill = tables().skills[&tables().charms[0].skills[0].keys().copied().max().unwrap()];
        let most = tables().charms[0].skills[0][&tables().skill_ids[skill]].1;
        for (p, v) in [
            ("/Hunters/Hunter 1/Hunter Rank", Value::from(500)),
            ("/Hunters/Hunter 1/Zenny", 9_999_999.into()),
            ("/Village points/1-2/Points", 777.into()),
            ("/Item box/1-0001/Item", EMPTY.into()),
            ("/Item box/1-0002/Item", "Mega Potion".into()),
            ("/Item box/1-0002/Count", 10.into()),
            ("/Crafting materials/Iron Ore", 99.into()),
            ("/Talismans/1-0002/Skill 1", skill.into()),
            ("/Talismans/1-0002/Points 1", most.into()),
            ("/Talismans/1-0002/Slots", 0.into()),
            ("/Palicoes/1-01/Level", 99.into()),
        ] {
            doc.set(p, v).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert!(*doc.view == *again.view || doc.reshaped() && doc.agrees_with(&again));
        let v = &again.view;
        assert_eq!(v["Hunters"]["Hunter 1"]["Hunter Rank"], 500);
        assert_eq!(v["Item box"]["1-0001"]["Item"], EMPTY);
        assert_eq!((v["Item box"]["1-0002"]["Item"].as_str(), v["Item box"]["1-0002"]["Count"].as_u64()), (Some("Mega Potion"), Some(10)));
        assert_eq!(v["Item box"]["1-0003"]["Count"], 99);
        assert_eq!(v["Talismans"]["1-0002"]["Skill 1"], skill);
        assert_eq!(v["Palicoes"]["1-01"]["Level"], 99);
        let bit = 0x18CC9C + OBTAINED + usize::from(tables().ids["Mega Potion"] / 8);
        assert_ne!(out[bit], d[bit]);
    }

    #[test]
    fn impossible_talismans_are_refused() {
        let mut doc = parse(&small()).unwrap();
        doc.set("/Talismans/1-0002/Points 1", 13.into()).unwrap();
        assert!(doc.to_bytes().is_err());
        assert!(!looks(&small()[1..]));
    }

    /// The real save at `MHGU_SAVE`: it reads, stays the same, and every kind of edit reads back.
    #[test]
    #[ignore]
    fn real_save() {
        let d = std::fs::read(std::env::var("MHGU_SAVE").expect("MHGU_SAVE")).unwrap();
        let mut doc = parse(&d).unwrap();
        println!("{}\n{}\n{}\n{} materials", doc.view["Hunters"], doc.view["Talismans"], doc.view["Palicoes"], doc.view["Crafting materials"].as_object().unwrap().len());
        assert_eq!(doc.to_bytes().unwrap(), d);
        let fields: Vec<String> = doc.editable.iter().map(|(p, _)| p.to_string()).collect();
        for p in fields {
            let now = doc.view.pointer(&p).unwrap().clone();
            if p.starts_with("/Talismans") || !now.is_number() || p.starts_with("/Item box") && now == 0 {
                continue;
            }
            doc.set(&p, (now.as_i64().unwrap() + 1).clamp(1, if p.contains("/Item box") || p.contains("materials") || p.contains("Level") { 99 } else { 9999 }).into()).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert!(*doc.view == *again.view || doc.reshaped() && doc.agrees_with(&again));
        if let Ok(to) = std::env::var("MHGU_OUT") {
            std::fs::write(to, out).unwrap();
        }
    }
}
