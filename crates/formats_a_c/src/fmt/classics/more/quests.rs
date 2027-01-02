//! Role-playing saves of the Saturn, SNES and Master System for the same table (see the parent modules).

use super::*;

pub const FORCE: &str = "Shining Force III save";
pub const ARK: &str = "Shining the Holy Ark save";
pub const ACTRAISER: &str = "ActRaiser save";
pub const WARRIOR: &str = "Golden Axe Warrior save";

/// The table counts from the header of a save on the Saturn, which isn't part of its data.
const SATURN: usize = 0x20;

pub fn slots(key: &str, d: &[u8]) -> Vec<(String, usize)> {
    let one = |yes: bool, at: usize| if yes { vec![("Value".to_string(), at)] } else { vec![] };
    let saturn = 0usize.wrapping_sub(SATURN);
    match key {
        "sf1" | "sf2" | "sf3" => one(d.len() == [0x3268, 0x3F78, 0x5F18][scenario(key) - 1] && !has(d, 4, &[0; 4]) && has(d, 4, &sum(d, 8, d.len())), saturn),
        "ark" => one(d.len() == 0x1000 && d[0] != 0 && has(d, 0xBB8, &sum(d, 0, 0xBB8)), saturn),
        "act" => one(d.len() == 0x2000 && has(d, 0x1FEC, &actraiser_sum(d)) && actraiser_shift(d).is_some(), 0),
        "gaw" if (0x1FFF..=0x8000).contains(&d.len()) && has(d, 0x10, b"Golden Axe Warrior") => {
            (0..3).filter(|s| d[0x400 + s * 0x400] != 0 && d[0x42A + s * 0x400] != 0).map(|s| (format!("Slot {}", s + 1), s * 0x400)).collect()
        }
        _ => voyages::slots(key, d),
    }
}

fn scenario(key: &str) -> usize {
    key[2..].parse().unwrap_or(1)
}

fn sum(d: &[u8], from: usize, to: usize) -> [u8; 4] {
    d[from..to].iter().map(|b| u32::from(*b)).sum::<u32>().to_be_bytes()
}

fn actraiser_sum(d: &[u8]) -> [u8; 4] {
    let (sum, xor) = sum_xor(d, 0, 0x1FEC);
    (u32::from(xor) << 16 | u32::from(sum)).to_le_bytes()
}

/// How much earlier the American (2) and Japanese (3) ActRaiser keep what the European one has at
/// 0x13B7 to 0x14B0. The level tells: what the next one takes has to fit it.
fn actraiser_shift(d: &[u8]) -> Option<usize> {
    let fits = |s: &usize| {
        let level = usize::from(d[0x1444 - s]);
        level == 17 || (1..17).contains(&level) && le16_or_0(d, 0x144A - s) == next_level(*s == 3, level)
    };
    let mut good = [0, 2, 3].into_iter().filter(fits);
    good.next().filter(|_| good.next().is_none())
}

/// The experience the level after this one starts at; none comes after the last.
fn next_level(japan: bool, level: usize) -> u16 {
    ACTRAISER_LEVELS[usize::from(japan)].get(level).copied().unwrap_or(0)
}

/// The experience each level of ActRaiser starts at, outside Japan and there.
const ACTRAISER_LEVELS: [[u16; 17]; 2] = [
    [0, 80, 200, 400, 700, 950, 1200, 1500, 1700, 1900, 2200, 2500, 2900, 3300, 3700, 4100, 4600],
    [0, 80, 200, 400, 550, 650, 750, 1050, 1400, 1600, 1800, 1900, 2000, 2200, 2400, 2600, 3000],
];

/// The games here whose lists of things are bags (see `bag`).
const KEYS: [&str; 5] = ["sf1", "sf2", "sf3", "ark", "act"];

const HEROES: &[&str] = &["Arthur", "Melody", "Rodi", "Basso", "Akane", "Forte", "Doyle", "Lisa"];

pub fn columns(key: &str, group: &str, d: &[u8], slots: &[(String, usize)]) -> Option<Vec<(String, usize)>> {
    let base = slots.first()?.1;
    Some(match (key, group) {
        ("sf1" | "sf2" | "sf3", "Party" | "Careers" | "Gear" | "Spells") => {
            let first = base.wrapping_add(if key == "sf3" { 0x11E0 } else { 0 });
            tables().lists[format!("{key}.who").as_str()].iter().enumerate().map(|(i, (name, _))| (name.clone(), first.wrapping_add(i * 0xB0))).collect()
        }
        ("ark", "Party" | "Bags" | "Spells") => HEROES.iter().enumerate().map(|(i, name)| (name.to_string(), base.wrapping_add(i * 0xCC))).collect(),
        ("act", "Status" | "Magic and items" | "Scores") => vec![("Value".to_string(), 0usize.wrapping_sub(actraiser_shift(d)?))],
        _ => return voyages::columns(key, group, d, slots),
    })
}

/// Where a value of these games is shown, when not under its row and column.
pub fn place<'a>(key: &str, group: &'a str, name: &'a str, column: &'a str) -> Option<[&'a str; 3]> {
    match (key, group) {
        // The army is larger than what there is to know about each.
        ("sf1" | "sf2" | "sf3", "Party" | "Careers" | "Gear" | "Spells") => Some([group, column, name]),
        ("act", "Fixed") => Some(["Status", name, column]),
        _ => voyages::place(key, group, name, column),
    }
}

/// A list of things carried or known: how far apart two are, the bits of the code, and the code of
/// an empty place. Whatever comes after the first empty place isn't shown.
fn bag(kind: &str) -> Option<(usize, u16, u16)> {
    let size = ["item", "spell", "free", "learn", "worn"].iter().find_map(|k| kind.strip_prefix(k))?;
    Some(match size {
        "14" => (2, 0x3FFF, 0),
        "12" => (2, 0xFFF, 0xFFF),
        "7" => (1, 0x7F, 0),
        "8" => (1, 0xFF, 0),
        // The spells of Shining Force III have their level behind them, those of the Holy Ark have not.
        "2" => (2, 0xFF, 0),
        "1" => (1, 0xFF, 0xFF),
        _ => return None,
    })
}

fn code(d: &[u8], kind: &str, at: usize) -> u16 {
    if kind.ends_with("14") || kind.ends_with("12") { u16::from_be_bytes([d[at], d[at + 1]]) } else { u16::from(d[at]) }
}

/// Shows a value kept in a way of its own; false when the row's kind is a common one.
pub fn value(b: &mut Builder, r: &Row, path: &[&str], at: usize, d: &[u8]) -> bool {
    let Some(&raw) = d.get(at) else { return true };
    let name = |n: u16| r.list.as_ref().and_then(|l| l.name(u64::from(n))).map_or_else(|| Value::from(n), Value::from);
    let word = u16::from_be_bytes([raw, d.get(at + 1).copied().unwrap_or(0)]);
    if let (Some((step, mask, none)), Some(list)) = (bag(r.kind), &r.list) {
        let now = code(d, r.kind, at);
        let empty = now & mask == none;
        let game = KEYS.iter().position(|k| r.options.starts_with(k)).unwrap_or(0);
        let tag = format!("{}:{at}:{game}", r.kind);
        match r.kind.trim_end_matches(|c: char| c.is_ascii_digit()) {
            "worn" => b.info(path, name(now & mask)),
            "item" | "spell" if !empty => match list.name(u64::from(now & mask)) {
                // What is worn can only be taken off in the game, which works out its effect.
                Some(n) if now & !mask == 0 || mask == 0x7F => b.option_from(path, list, n, tag),
                _ => b.info(path, name(now & mask)),
            },
            "free" | "learn" if empty && (0..r.lo as usize).all(|i| code(d, r.kind, at - (i + 1) * step) & mask != none) => {
                if let Some(n) = list.name(u64::from(none)) {
                    b.option_from(path, list, n, tag);
                }
            }
            _ => {}
        }
        return true;
    }
    match r.kind {
        "shown8" => b.info(path, name(u16::from(raw))),
        "shown16" => b.info(path, name(word)),
        "splevel" => {
            if d[at - 1] != 0 {
                b.ranged(path, at, Kind::U8, r.lo, r.hi.max(i64::from(raw)));
            }
        }
        "arkspell" => {
            if d[at - 8] != 0xFF {
                b.bits(path, at, Kind::U8, 0, 8, 1, r.lo, r.hi.max(i64::from(raw) + 1));
            }
        }
        // The Shining games keep these stats bare, and once more with what the gear adds: the
        // second follows the first, with the gear's share kept.
        "sfstat" | "arkstat" => {
            let ark = r.kind == "arkstat";
            let (now, to) = if ark { (i64::from(word), at + 0x74) } else { (i64::from(raw), at + 0x71) };
            let with = match d.get(to..to + 2) {
                Some(w) if ark => i64::from(u16::from_be_bytes([w[0], w[1]])),
                Some(w) => i64::from(w[0]),
                None => now,
            };
            let more = with - now;
            let was = std::mem::replace(&mut b.big_endian, ark);
            b.ranged(path, at, if ark { Kind::U16 } else { Kind::U8 }, r.lo.max(-more).min(now), (r.hi - more.max(0)).max(now));
            b.mirror_less(path, to, -more);
            b.big_endian = was;
        }
        // The range of a move is the one in use; the bare one is 0x71 before it.
        "sfmove" => {
            let now = i64::from(raw);
            let more = at.checked_sub(0x71).and_then(|p| d.get(p)).map_or(0, |bare| now - i64::from(*bare));
            b.ranged(path, at, Kind::U8, r.lo.max(more).min(now), r.hi.max(now));
            if at >= 0x71 {
                b.mirror_less(path, at - 0x71, more);
            }
        }
        "arklevel" => b.count(path, i64::from(word), r.lo, r.hi.max(i64::from(word)), format!("arklevel:{at}")),
        "arkexp" => {
            let (exp, next) = (big(d, at), big(d, at - 8));
            b.count(path, i64::from(exp), 0, (i64::from(exp) + i64::from(next) - 1).max(i64::from(exp)), format!("arkexp:{at}"));
        }
        "actlevel" => {
            b.count(path, i64::from(raw), r.lo, r.hi, format!("actlevel:{at}"));
            b.moves(path);
        }
        "score" => {
            let n = i64::from(raw >> 4) * 10 + i64::from(raw & 15) + 100 * (i64::from(d[at + 1] >> 4) * 10 + i64::from(d[at + 1] & 15));
            b.count(path, n * 10, r.lo, r.hi, format!("score:{at}"));
        }
        // The Japanese game counts the life under way.
        "actlives" if actraiser_shift(d) != Some(3) => {
            b.bits(path, at, Kind::U8, 0, 8, 1, r.lo, r.hi.max(i64::from(raw) + 1));
        }
        "actlives" => {
            b.ranged(path, at, Kind::U8, r.lo.min(i64::from(raw)), r.hi.max(i64::from(raw)));
        }
        // Only the European game lets the player choose.
        "actdiff" => match &r.list {
            Some(list) if actraiser_shift(d) == Some(0) && list.has(u64::from(raw)) => {
                b.pick_from(path, at, Kind::U8, list);
            }
            _ => {}
        },
        "actpro" if actraiser_shift(d) != Some(0) => {
            let names = tables().lists[r.options].iter().map(|(n, _)| n.clone()).collect();
            b.option_at(path, names, usize::from(has(d, at, b"ACT")), format!("actpro:{at}"));
        }
        "actpro" => {}
        // Acts done, and whether the monsters' lairs were reached; the towns depend on both.
        "actarea" => b.info(path, name(u16::from(raw) * 2 + u16::from(d[at + 0x1B8 - actraiser_shift(d).unwrap_or(0)] & 1))),
        "actheim" => b.info(path, name(u16::from(raw) + u16::from(d[at + 0x34] & 1))),
        _ => return voyages::value(b, r, path, at, d),
    }
    true
}

fn big(d: &[u8], at: usize) -> u32 {
    le32_or_0(d, at).swap_bytes()
}

/// Writes what isn't a plain number (see `value`).
pub fn change(d: &mut [u8], kind: &str, at: usize, id: Option<usize>, value: &str) -> Option<Result<(), String>> {
    let number = || value.parse::<usize>().map_err(|_| problem!(Whole).to_string());
    if let Some((_, mask, none)) = bag(kind) {
        let key = KEYS[id.unwrap_or(0).min(KEYS.len() - 1)];
        let list = match kind.trim_end_matches(|c: char| c.is_ascii_digit()) {
            "spell" | "learn" => "learn",
            _ if kind.ends_with('7') => "learn",
            _ => "bag",
        };
        let Some((_, id)) = tables().lists.get(format!("{key}.{list}").as_str()).and_then(|l| l.iter().find(|(n, _)| n == value)) else {
            return Some(Err("this name isn't in the game".into()));
        };
        let id = *id as u16;
        if mask == 0xFFF {
            // An empty place is all FF.
            put(d, at, &(if id == none { 0xFFFF } else { id }).to_be_bytes());
        } else if mask == 0x3FFF {
            put(d, at, &id.to_be_bytes());
        } else {
            d[at] = d[at] & !(mask as u8) | id as u8;
        }
        if kind == "learn2" {
            d[at + 1] = if id == none { 0 } else { d[at + 1].max(1) };
        }
        return Some(Ok(()));
    }
    Some(match kind {
        "arklevel" => number().map(|n| {
            // The levels from before a promotion are counted on.
            let word = |d: &[u8], at: usize| u16::from_be_bytes([d[at], d[at + 1]]);
            let all = word(d, at - 0x74).wrapping_add(n as u16).wrapping_sub(word(d, at));
            put(d, at - 0x74, &all.to_be_bytes());
            put(d, at, &(n as u16).to_be_bytes());
        }),
        "arkexp" => number().map(|n| {
            let next = big(d, at - 8).wrapping_add(big(d, at)).wrapping_sub(n as u32);
            put(d, at - 8, &next.to_be_bytes());
            put(d, at, &(n as u32).to_be_bytes());
        }),
        "actlevel" => number().map(|n| {
            let japan = actraiser_shift(d) == Some(3);
            d[at] = n as u8;
            put(d, at + 6, &next_level(japan, n).to_le_bytes());
        }),
        "score" => number().and_then(|n| {
            if n % 10 != 0 {
                return Err(crate::i18n::tr("This amount has to be a multiple of 10.").into());
            }
            let pair = |n: usize| (n / 10 % 10 << 4 | n % 10) as u8;
            put(d, at, &[pair(n / 10), pair(n / 1000)]);
            Ok(())
        }),
        "actpro" => {
            put(d, at, if value == "Unlocked" { b"ACT" } else { &[0; 3] });
            Ok(())
        }
        _ => return voyages::change(d, kind, at, id, value),
    })
}

/// The step that makes a game's own checks again after an edit.
pub fn seal_of(key: &str) -> Option<Checksum> {
    Some(Checksum::Touched(match key {
        "sf1" | "sf2" | "sf3" => |d, _| {
            let sum = sum(d, 8, d.len());
            put(d, 4, &sum);
        },
        "ark" => |d, _| {
            let sum = sum(d, 0, 0xBB8);
            put(d, 0xBB8, &sum);
        },
        "act" => |d, _| {
            let sum = actraiser_sum(d);
            put(d, 0x1FEC, &sum);
        },
        // It has none.
        "gaw" => |_, _| {},
        _ => return voyages::seal_of(key),
    }))
}

/// A small save of a game with one slot in use, for the tests of the parent module.
#[cfg(any(test, feature = "testing"))]
pub fn sample(key: &str) -> Vec<u8> {
    if voyages::seal_of(key).is_some() {
        return voyages::sample(key);
    }
    let mut d = vec![0; 0x2000];
    match key {
        "sf1" | "sf2" | "sf3" => {
            d.resize([0x3268, 0x3F78, 0x5F18][scenario(key) - 1], 0);
            let first = if key == "sf3" { 0x35D8 } else { 0x23F8 };
            // Two spells and an item in hand and one more.
            put(&mut d, first + 0x24, &[1, 1, 2, 3]);
            put(&mut d, first + 0x2C, &[0x40, 1, 0, 0, 0x40, 2, 0, 3]);
        }
        "ark" => {
            d.resize(0x1000, 0);
            d[0] = b'A';
            for c in 0..8 {
                let at = c * 0xCC;
                d[at + 0x50..at + 0x78].fill(0xFF);
                put(&mut d, at + 0x50, &[0x80, 1, 0, 2]);
                d[at + 0x70] = 3;
                d[at + 0x9B] = 1;
                put(&mut d, at + 0xA0, &[0, 0, 0, 7, 0, 0, 0, 24, 0, 0, 0, 17]);
            }
        }
        "act" => {
            d[0x1442] = 1;
            d[0x1246] = 8;
            d[0x1448] = 80;
            d[0x144A] = 0x81;
        }
        _ => {
            put(&mut d, 0x10, b"Golden Axe Warrior Ver 1.0");
            put(&mut d, 0x400, b"PASS");
            put(&mut d, 0x429, &[24, 24, 8, 8]);
        }
    }
    if let Some(Checksum::Touched(f)) = seal_of(key) {
        f(&mut d, &[]);
    }
    d
}
