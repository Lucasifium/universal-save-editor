//! Gothic and Gothic II: the world file the hero is in (`WORLD.SAV`, `NEWWORLD.SAV`...), a ZenGin
//! archive in binary. Objects lie inside each other, each with its size (this header included), a
//! version, a number, a name and a class. The hero is the character called PC_HERO: the numbers
//! follow the look of the character, and most of what is carried is a line of text for every page
//! of the inventory, `ITFOAPPLE:3,ITFOCHEESE:1`. A changed line moves what follows it, so the
//! sizes of the objects around the hero change too. Such an object isn't always the world alone:
//! the game writes a character where it is first met, as the target of another one for example.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use memchr::memmem;
use std::collections::HashMap;
use std::sync::Arc;

pub const KIND: &str = "Gothic hero save";
pub const KIND_2: &str = "Gothic II hero save";
/// Before the character's name: what ends the description of the body.
const HERO: &[u8] = b"\xff\xff\x7f\x7fPC_HERO\0";
const TREE: &[u8] = b"\0\0\0\0\0\0VobTree\0\0";
/// Talents in Gothic and in Gothic II.
const TALENTS: [usize; 2] = [12, 22];
/// Pages of the inventory in Gothic; Gothic II has a single one.
const PAGES: usize = 9;
const MOST_POINTS: i64 = 999;
const MOST_HEALTH: i64 = 9_999;
const MOST_ITEMS: i64 = 9_999;
/// Ore and gold.
const MOST_MONEY: i64 = 999_999;

/// The four weapon skills come first in the list of talents.
const WEAPONS: [&str; 4] = [tx("One-handed"), tx("Two-handed"), tx("Bow"), tx("Crossbow")];
/// Skills by their number in the list of talents, in Gothic and in Gothic II.
const SKILLS: [&[(&str, usize)]; 2] = [
    &[(tx("Lockpicking"), 5), (tx("Pickpocketing"), 6), (tx("Sneaking"), 8), (tx("Acrobatics"), 11)],
    &[
        (tx("Lockpicking"), 5),
        (tx("Pickpocketing"), 12),
        (tx("Sneaking"), 8),
        (tx("Acrobatics"), 11),
        (tx("Smithing"), 13),
        (tx("Runes"), 14),
        (tx("Alchemy"), 15),
        (tx("Trophies"), 16),
    ],
];
/// The highest circle of magic. The talent isn't in the save before the first one is learned.
const CIRCLES: i64 = 6;
const CIRCLE: usize = 7;
/// In Gothic a skill keeps the chance that it goes wrong, and starts at this.
const CLUMSY: i64 = 90;
const RISKS: [(&str, usize); 2] = [(tx("Lockpick breaks (%)"), 5), (tx("Caught pickpocketing (%)"), 6)];
const ITEMS: [(&str, &str); 10] = [
    ("ITMINUGGET", tx("Ore")),
    ("ITMI_GOLD", tx("Gold")),
    ("ITAMARROW", tx("Arrows")),
    ("ITRW_ARROW", tx("Arrows")),
    ("ITAMBOLT", tx("Bolts")),
    ("ITRW_BOLT", tx("Bolts")),
    ("ITKELOCKPICK", tx("Lockpicks")),
    ("ITKE_LOCKPICK", tx("Lockpicks")),
    ("ITLSTORCH", tx("Torches")),
    ("ITMI_SULFUR", tx("Sulfur")),
];
/// Food, plants, potions, trophies, goods and scrolls: what lies in the bag in any number.
const STACKS: [&str; 7] = ["ITFO", "ITPL", "ITPO", "ITAT", "ITMI", "ITSC", "ITARSCROLL"];

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn text(d: &[u8], at: usize) -> Option<&[u8]> {
    let rest = d.get(at..)?;
    rest.get(..memchr::memchr(0, rest)?)
}

/// Where the objects begin, and how many there are.
fn head(d: &[u8]) -> Option<(usize, usize)> {
    let h = d.get(..d.len().min(256))?;
    if !h.starts_with(b"ZenGin Archive\n") || memmem::find(h, b"\nzCArchiverGeneric\nBINARY\nsaveGame 1\n").is_none() {
        return None;
    }
    let count = memmem::find(h, b"\nobjects ")? + 9;
    let line = count + memchr::memchr(b'\n', &h[count..])?;
    let start = line + memmem::find(&h[line..], b"\nEND\n\n")? + 6;
    Some((start, std::str::from_utf8(&h[count..line]).ok()?.trim().parse().ok()?))
}

struct Hero {
    kind: usize,
    /// Level, experience, experience for the next level, learning points.
    level: usize,
    /// The percentage and the level of each talent.
    talents: Vec<Option<(usize, usize)>>,
    /// Health, mana (each with its highest value), strength, dexterity and two more. In Gothic II
    /// the chances to hit follow, one for each weapon skill.
    values: usize,
    /// The lines of the inventory.
    pages: Vec<std::ops::Range<usize>>,
}

fn hero(d: &[u8]) -> Option<Hero> {
    let mut at = memmem::find(d, HERO)? + HERO.len() + 16;
    let looks = u32_at(d, at).filter(|n| *n < 64)?;
    at += 4;
    for _ in 0..looks {
        at += text(d, at)?.len() + 1;
    }
    let level = at + 12;
    let kind = TALENTS.iter().position(|n| u32_at(d, at + 28) == Some(*n))?;
    at += 32;
    let mut talents = vec![];
    for _ in 0..TALENTS[kind] {
        let size = u32_at(d, at).filter(|n| (14..=64).contains(n))?;
        talents.push((size == 36).then_some((at + 28, at + 32)));
        at += size;
    }
    let values = at + 15;
    let mut at = memmem::find(d.get(values..)?, b"\0enemy\0").map(|i| values + i + 1)?;
    // The target is nothing, a character met before, or one written here in full.
    let target = at.checked_sub(10)?;
    at = target + u32_at(d, target).filter(|n| *n >= 18)? + 1;
    let mut pages = vec![];
    for _ in 0..if kind == 0 { PAGES } else { 1 } {
        let line = text(d, at)?;
        if !line.is_empty() && !entries(line).all(|e| e.is_some()) {
            return None;
        }
        pages.push(at..at + line.len());
        at += line.len() + 1;
    }
    (u32_at(d, at)? < 1_000).then_some(Hero { kind, level, talents, values, pages })
}

/// The name of every item in a line, and where its number is.
fn entries(line: &[u8]) -> impl Iterator<Item = Option<(&str, std::ops::Range<usize>)>> {
    let mut at = 0;
    line.split(|c| *c == b',').filter_map(move |part| {
        let start = at;
        at += part.len() + 1;
        if part.is_empty() {
            return None;
        }
        Some(std::str::from_utf8(part).ok().and_then(|s| s.split_once(':')).and_then(|(name, n)| {
            let number = start + name.len() + 1;
            (!name.is_empty() && (1..=9).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_digit())).then_some((name, number..number + n.len()))
        }))
    })
}

/// The objects the hero is in, from the world to the hero, by where they begin. Each one reaches
/// past the last line of the inventory.
fn around(d: &[u8]) -> Option<Vec<usize>> {
    let lines = hero(d)?.pages.last()?.end;
    let (start, objects) = head(d)?;
    let place = memmem::find(d, HERO)?;
    let tree = memmem::find(d.get(start..place)?, TREE)? + start - 4;
    let (mut all, mut end, mut last) = (vec![], d.len(), None);
    let mut hero_class = false;
    let mut from = start;
    while let Some(i) = d[from..place].iter().position(|c| *c == 0).map(|i| from + i) {
        from = i + 1;
        let class = &d[from..(from + 5).min(place)];
        if !matches!(class, [b'o' | b'z', b'C', b'A'..=b'Z', ..]) {
            continue;
        }
        // The name before the class, with the ten bytes before it.
        let name = d[..i].iter().rposition(|c| !(0x20..0x7f).contains(c))? + 1;
        let found = (name..i).find_map(|n| {
            let at = n.checked_sub(10)?;
            let (size, number) = (u32_at(d, at)?, u32_at(d, at + 6)?);
            let stop = at + size;
            (at >= all.last().map_or(start, |a| a + 1) && number < objects && last.is_none_or(|l| number > l) && stop > lines && stop <= end).then_some((at, stop, number))
        });
        if let Some((at, stop, number)) = found {
            if all.is_empty() && (at, stop) != (start, d.len()) {
                return None;
            }
            (end, last) = (stop, Some(number));
            all.push(at);
            hero_class = d[from..].starts_with(b"oCNpc:");
        }
    }
    let tree_end = tree + u32_at(d, tree)?;
    let inside = *all.get(1)?;
    (hero_class && tree < inside && tree_end >= inside + u32_at(d, inside)? && tree_end <= d.len()).then(|| all.insert(1, tree))?;
    Some(all)
}

pub fn looks(d: &[u8]) -> bool {
    head(d).is_some_and(|(at, _)| u32_at(d, at).is_some_and(|size| at + size == d.len()) && text(d, at + 10) == Some(b"%") && text(d, at + 12) == Some(b"oCWorld:zCWorld"))
}

fn shown(name: &str) -> String {
    if let Some((_, n)) = ITEMS.iter().find(|(n, _)| *n == name) {
        return (*n).into();
    }
    let short = STACKS.iter().find_map(|s| name.strip_prefix(s)).unwrap_or(name);
    // "ITPO_HEALTH_01" and "ITARSCROLLHEAL" don't say what they are once the start is gone.
    let what = match name {
        n if n.starts_with("ITPO") => "POTION_",
        n if n.starts_with("ITSC") || n.starts_with("ITARSCROLL") => "SCROLL_",
        _ => "",
    };
    let words: Vec<String> = [what, short]
        .concat()
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            if let Ok(n) = w.parse::<u32>() {
                return n.to_string();
            }
            let (first, rest) = w.split_at(w.chars().next().map_or(0, char::len_utf8));
            first.to_uppercase() + &rest.to_lowercase()
        })
        .collect();
    words.join(" ")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let h = looks(d).then(|| hero(d)).flatten().ok_or("The hero isn't in this world. Open the file of the world you saved in.")?;
    let mut b = Builder::new(d);
    let now = |at: usize| u32_at(d, at).unwrap_or(0) as i64;
    // A limit never leaves out what the save already holds.
    let set = |b: &mut Builder, path: &[&str], at: usize, from: i64, to: i64| {
        let now = i32::from_le_bytes(d.get(at..at + 4).map_or([0; 4], |v| v.try_into().unwrap())).into();
        b.ranged(path, at, Kind::I32, from.min(now), to.max(now));
    };
    b.info(&["Hero", "Level"], now(h.level));
    set(&mut b, &["Hero", "Experience"], h.level + 4, 0, now(h.level + 8));
    b.info(&["Hero", "Next level at"], now(h.level + 8));
    set(&mut b, &["Hero", "Learning points"], h.level + 12, 0, MOST_POINTS);
    // The teachers stop at 100 in Gothic and at 300 in Night of the Raven.
    let taught = [100, 300][h.kind];
    let v = h.values;
    set(&mut b, &["Hero", "Health"], v, 1, now(v + 4));
    set(&mut b, &["Hero", "Maximum health"], v + 4, now(v).max(1), MOST_HEALTH);
    set(&mut b, &["Hero", "Mana"], v + 8, 0, now(v + 12));
    set(&mut b, &["Hero", "Maximum mana"], v + 12, now(v + 8), taught);
    set(&mut b, &["Hero", "Strength"], v + 16, 1, taught);
    set(&mut b, &["Hero", "Dexterity"], v + 20, 1, taught);
    for (i, name) in WEAPONS.iter().enumerate() {
        let talent = h.talents[i + 1];
        b.info(&["Skills", name], talent.map_or(0, |(_, level)| now(level)));
        if h.kind == 1 {
            set(&mut b, &["Weapon skills", name], v + 32 + i * 4, 0, 100);
        } else if let Some((chance, _)) = talent {
            set(&mut b, &["Critical hit chance", name], chance, 0, 100);
        }
    }
    for (name, i) in SKILLS[h.kind] {
        b.info(&["Skills", name], h.talents[*i].map_or(0, |(_, level)| now(level)));
    }
    if let Some((_, level)) = h.talents[CIRCLE] {
        set(&mut b, &["Skills", tx("Magic circle")], level, 1, CIRCLES);
    }
    if h.kind == 0 {
        for (name, i) in RISKS {
            if let Some((chance, _)) = h.talents[i] {
                set(&mut b, &["Skills", name], chance, 0, CLUMSY);
            }
        }
    }
    let room = around(d).is_some();
    let mut found: Vec<(String, i64, i64, String)> = vec![];
    for page in &h.pages {
        for (name, n) in entries(&d[page.clone()]).flatten() {
            // Quest items end in _MIS.
            if name.contains("_MIS") || !(ITEMS.iter().any(|(i, _)| *i == name) || STACKS.iter().any(|s| name.starts_with(s))) {
                continue;
            }
            let Some(count) = std::str::from_utf8(&d[page.start + n.start..page.start + n.end]).ok().and_then(|s| s.parse().ok()) else { continue };
            let most = if matches!(name, "ITMINUGGET" | "ITMI_GOLD") { MOST_MONEY } else { MOST_ITEMS };
            found.push((shown(name), count, most.max(count), format!("{}:{}", page.start + n.start, n.len())));
        }
    }
    let mut times: HashMap<&str, usize> = HashMap::new();
    for (name, count, most, tag) in &found {
        if name.is_empty() {
            continue;
        }
        let n = times.entry(name).or_default();
        *n += 1;
        let name = &if *n > 1 { format!("{name} ({n})") } else { name.clone() };
        if room {
            b.count(&["Items", name], *count, 1.min(*count), *most, tag.clone());
        } else {
            b.info(&["Items", name], *count);
        }
    }
    Ok(b.finish_with([KIND, KIND_2][h.kind], Checksum::None, Some(put)))
}

/// Writes the new counts and moves the sizes of the objects around them.
fn put(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    const LOST: &str = "The items could not be written.";
    let mut new: Vec<(usize, usize, &str)> = vec![];
    for (tag, count) in chosen {
        let (at, len) = tag.split_once(':').ok_or(LOST)?;
        new.push((at.parse().map_err(|_| LOST)?, len.parse().map_err(|_| LOST)?, count));
    }
    if new.is_empty() {
        return Ok(());
    }
    let sizes = around(d).ok_or(LOST)?;
    new.sort_by_key(|n| std::cmp::Reverse(n.0));
    let before = d.len();
    for (at, len, count) in new {
        d.splice(at..at + len, count.bytes());
    }
    for at in sizes {
        let size = u32_at(d, at).ok_or(LOST)? + d.len() - before;
        d[at..at + 4].copy_from_slice(&u32::try_from(size).map_err(|_| LOST)?.to_le_bytes());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An object around `inside`.
    fn object(number: u32, name: &str, class: &str, inside: &[u8]) -> Vec<u8> {
        let size = (12 + name.len() + class.len() + inside.len()) as u32;
        let mut out = vec![];
        for part in [&size.to_le_bytes()[..], &[0, 0], &number.to_le_bytes(), name.as_bytes(), &[0], class.as_bytes(), &[0], inside] {
            out.extend(part);
        }
        out
    }

    fn sample(second: bool) -> Vec<u8> {
        let mut c = b"\x01".to_vec();
        c.extend(HERO);
        c.extend([0; 16]);
        c.extend(1u32.to_le_bytes());
        c.extend(b"HUMANS_1HST1.MDS\0");
        let kind = usize::from(second);
        for n in [0, 0, 0, 4, 4_820, 7_500, 5, TALENTS[kind] as u32] {
            c.extend(n.to_le_bytes());
        }
        for i in 0..TALENTS[kind] as u32 {
            let numbers: Vec<u8> = [i, 0, u32::from(i == 1)].iter().flat_map(|n| n.to_le_bytes()).collect();
            c.extend(if i == 0 { object(0, "%", "%", &[]) } else { object(20 + i, "%", "oCNpcTalent", &numbers) });
        }
        c.extend([0; 14]);
        c.push(1);
        for n in [80, 86, 5, 5, 21, 10] {
            c.extend(i32::to_le_bytes(n));
        }
        c.extend([0; 8]);
        for n in [81, 39, 10, 10] {
            c.extend(i32::to_le_bytes(n));
        }
        c.extend([7; 6]);
        c.extend(object(0, "enemy", "%", &[]));
        c.push(0);
        c.extend(if second { &b"ITMI_GOLD:99,ITPO_HEALTH_01:8,ITMI_INNOSEYE_MIS:1\0"[..] } else { b"\0ITMW_1H_SWORD_01:1,\0\0\0\0ITFOAPPLE:3,ITFO_CHEESE_02:12\0\0\0ITMINUGGET:99\0" });
        c.extend([0; 40]);
        let npc = object(9, "%", "oCNpc:zCVob", &c);
        let mut tree = object(3, "%", "zCVob", &[5; 9]);
        tree.extend(npc);
        let mut world = object(0, "VobTree", "", &tree);
        world.extend([3; 50]);
        let mut d = b"ZenGin Archive\nver 1\nzCArchiverGeneric\nBINARY\nsaveGame 1\ndate 1.1.2003 10:00:00\nuser Player\nEND\nobjects 60       \nEND\n\n".to_vec();
        d.extend(object(1, "%", "oCWorld:zCWorld", &world));
        d
    }

    #[test]
    fn the_hero_and_the_items_change() {
        let d = sample(false);
        let mut doc = parse(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap() == d), (KIND, true));
        assert_eq!(doc.view.pointer("/Skills/One-handed").unwrap(), 1);
        assert_eq!(doc.view["Items"].as_object().unwrap().len(), 3);
        assert!(doc.set("/Hero/Experience", 7_501.into()).is_err());
        assert!(doc.view.get("Weapon skills").is_none());
        doc.set("/Critical hit chance/Bow", 30.into()).unwrap();
        assert!(doc.set("/Critical hit chance/Bow", 101.into()).is_err());
        doc.set("/Skills/Lockpick breaks (%)", 50.into()).unwrap();
        doc.set("/Skills/Magic circle", 6.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&again.view["Critical hit chance"]["Bow"], &again.view["Skills"]["Magic circle"]), (&30.into(), &6.into()));
        doc.set("/Hero/Learning points", 50.into()).unwrap();
        doc.set("/Hero/Strength", 100.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap().len(), d.len());
        doc.set("/Items/Ore", 1_500.into()).unwrap();
        doc.set("/Items/Cheese 2", 9.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(new.len(), d.len() + 1);
        assert!(looks(&new) && around(&new).unwrap().len() == 3);
        let again = parse(&new).unwrap();
        assert_eq!((&again.view["Items"]["Ore"], &again.view["Items"]["Cheese 2"], &again.view["Hero"]["Strength"]), (&1_500.into(), &9.into(), &100.into()));
    }

    #[test]
    fn gothic_2_has_one_line_of_items() {
        let d = sample(true);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_2);
        assert_eq!(doc.view["Items"].as_object().unwrap().len(), 2);
        assert_eq!(doc.view["Items"]["Potion Health 1"], 8);
        assert_eq!((shown("ITARSCROLLHEAL"), shown("ITSC_LIGHT")), ("Scroll Heal".into(), "Scroll Light".into()));
        assert!(doc.view.get("Critical hit chance").is_none() && doc.view["Skills"].get("Lockpick breaks (%)").is_none());
        assert_eq!(doc.view["Weapon skills"]["Two-handed"], 39);
        doc.set("/Weapon skills/Two-handed", 100.into()).unwrap();
        doc.set("/Items/Gold", 100.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Weapon skills"]["Two-handed"], 100);
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Items"]["Gold"], 100);
        let place = memmem::find(&d, HERO).unwrap();
        let mut other = d.clone();
        other[place + 4] = b'X';
        assert!(looks(&other) && parse(&other).is_err());
    }

    /// Saves changed by other means hold values far above what the game gives.
    #[test]
    fn a_value_above_the_limit_stays_allowed() {
        let mut d = sample(false);
        let v = hero(&d).unwrap().values;
        for at in [v, v + 4] {
            d[at..at + 4].copy_from_slice(&1_410_065_407u32.to_le_bytes());
        }
        let mut doc = parse(&d).unwrap();
        doc.set("/Hero/Health", 100.into()).unwrap();
        doc.set("/Hero/Maximum health", 1_410_065_407.into()).unwrap();
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("WORLD.SAV", &sample(false), 30);
        crate::edit_fuzz::edits_hold("NEWWORLD.SAV", &sample(true), 30);
    }
}
