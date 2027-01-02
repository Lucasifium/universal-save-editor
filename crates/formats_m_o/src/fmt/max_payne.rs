//! Max Payne (`.mps`) and Max Payne 2 (`.mp2s`) saves.
//!
//! Both games write a value as a byte that says its type and then the value. A number takes one,
//! two or four bytes, the fewest it fits with room for a sign. Values sit in blocks inside blocks, each with its id,
//! version and length in front, so when a number grows every block around it does too.
//!
//! The first block has the save's name and picture. The second has the level, and in it the
//! characters: a name, then a block with everything about that character. Whoever is played is
//! `player`.
//! Every character has the same list of weapons, with the ammo in reserve, what is loaded, and
//! for each way to hold the weapon whether the character has it.

use super::fields::{Builder, Checksum, Kind};
use super::pharaoh::u32_at;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Max Payne save";
pub const KIND2: &str = "Max Payne 2 save";
/// A block's type byte, id, version and length.
const HEAD: usize = 13;
const LEVEL: u32 = 0x10;
const CHARACTERS: u32 = 0x11;

/// A weapon in the order both games list them: what each way to hold it is called, and the most
/// ammo that can be carried for it (0 for one that needs none).
type Weapon = (&'static [&'static str], u32);

const FIRST: [Weapon; 14] = [
    (&[""], 0),
    (&["Lead Pipe"], 0),
    (&["Baseball Bat"], 0),
    (&["Beretta", "Dual Berettas"], 162),
    (&["Desert Eagle"], 48),
    (&["Sawed-Off Shotgun", "Pump-Action Shotgun"], 80),
    (&["Ingram", "Dual Ingrams"], 300),
    (&["Sniper Rifle"], 20),
    (&["Colt Commando"], 150),
    (&["Jackhammer"], 156),
    (&["Grenade"], 10),
    (&["Molotov Cocktail"], 10),
    (&["M79"], 10),
    (&["Painkillers"], 8),
];

const SECOND: [Weapon; 15] = [
    (&[""], 0),
    (&["9mm Pistol", "Dual 9mm Pistols"], 160),
    (&["Desert Eagle", "Dual Desert Eagles"], 100),
    (&["Sawed-Off Shotgun", "Pump-Action Shotgun"], 140),
    (&["Striker"], 190),
    (&["Ingram", "Dual Ingrams"], 320),
    (&["MP5"], 270),
    (&["Kalashnikov"], 270),
    (&["M4 Carbine"], 270),
    (&["Sniper Rifle"], 45),
    (&["Dragunov"], 90),
    (&["Painkillers"], 8),
    (&[""], 0),
    (&["Molotov Cocktail"], 10),
    (&["Grenade"], 10),
];

/// Which game wrote it: the number after the first block's length says.
fn weapons(d: &[u8]) -> Option<(&'static str, &'static [Weapon])> {
    if d.len() < 64 || d[0] != 0x0C || u32_at(d, 1)? != 1 || u32_at(d, 5)? != 1 || d[13] != 0x14 || d[15] != 0x0D {
        return None;
    }
    match d[14] {
        0x30 => Some((KIND, &FIRST)),
        0x4F => Some((KIND2, &SECOND)),
        _ => None,
    }
}

struct Block {
    id: u32,
    at: usize,
    end: usize,
}

fn block(d: &[u8], at: usize, limit: usize) -> Option<Block> {
    if *d.get(at)? != 0x0C {
        return None;
    }
    let end = at.checked_add(u32_at(d, at + 9)? as usize)?;
    (end >= at + HEAD && end <= limit).then_some(Block { id: u32_at(d, at + 1)?, at, end })
}

/// The blocks that follow one another from `at`, up to `most`.
fn blocks(d: &[u8], mut at: usize, limit: usize, most: usize) -> Vec<Block> {
    let mut out = vec![];
    while let Some(b) = block(d, at, limit).filter(|_| out.len() < most) {
        at = b.end;
        out.push(b);
    }
    out
}

/// A number at `at` and where it ends.
fn number(d: &[u8], at: usize) -> Option<(u32, usize)> {
    match *d.get(at)? {
        0x14 => Some((u32::from(*d.get(at + 1)?), at + 2)),
        0x13 => Some((u32::from(u16::from_le_bytes([*d.get(at + 1)?, *d.get(at + 2)?])), at + 3)),
        0x12 => Some((u32_at(d, at + 1)?, at + 5)),
        _ => None,
    }
}

fn put_number(v: u32) -> Vec<u8> {
    match v {
        0..=0x7F => vec![0x14, v as u8],
        0x80..=0x7FFF => [&[0x13][..], &(v as u16).to_le_bytes()].concat(),
        _ => [&[0x12][..], &v.to_le_bytes()].concat(),
    }
}

/// A string at `at` and where it ends.
fn string(d: &[u8], at: usize) -> Option<(String, usize)> {
    if *d.get(at)? != 0x0D {
        return None;
    }
    let (n, from) = number(d, at + 1)?;
    let end = from.checked_add(n as usize)?;
    Some((d.get(from..end)?.iter().map(|&b| char::from(b)).collect(), end))
}

struct Item {
    at: usize,
    /// Where the ammo in reserve is written, and the ammo.
    ammo: Range<usize>,
    reserve: u32,
    /// Where each way to hold it says whether Max has it.
    carried: Vec<usize>,
}

struct Save {
    title: String,
    level: String,
    /// The blocks around the list, by where they start.
    around: Vec<usize>,
    items: Vec<Item>,
}

fn item(d: &[u8], b: &Block, ways: usize) -> Option<Item> {
    let from = b.at + HEAD;
    let (reserve, mut at) = number(d, from)?;
    let ammo = from..at;
    let mut carried = vec![];
    // What is loaded, a yes or no, then how many ways there are to hold it.
    at = number(d, at)?.1;
    if *d.get(at)? != 0x0E {
        return None;
    }
    let (n, next) = number(d, at + 2)?;
    if n as usize != ways {
        return None;
    }
    at = next;
    for _ in 0..ways {
        at = number(d, at)?.1;
        if *d.get(at)? != 0x0E || *d.get(at + 1)? > 1 {
            return None;
        }
        carried.push(at + 1);
        at += 2;
    }
    (at <= b.end).then_some(Item { at: b.at, ammo, reserve, carried })
}

fn read(d: &[u8], weapons: &[Weapon]) -> Option<Save> {
    let title = string(d, 15)?.0.trim().to_string();
    let first = block(d, 0, d.len())?;
    let level = block(d, first.end, d.len()).filter(|b| b.id == LEVEL)?;
    let (name, at) = string(d, level.at + HEAD).filter(|(_, at)| *at <= level.end)?;
    let mut around = vec![level.at];
    let mut inside = at..level.end;
    // The first game keeps the characters in a block, after one yes or no.
    if let Some(people) = block(d, at + 2, level.end).filter(|b| b.id == CHARACTERS) {
        around.push(people.at);
        inside = people.at + HEAD..people.end;
    }
    let player = b"\x0D\x14\x06player\x0C\0\0\0\0";
    let max = d[inside.clone()].windows(player.len()).enumerate().filter(|(_, w)| w == player).find_map(|(i, _)| {
        let at = inside.start + i + player.len() - 5;
        block(d, at, inside.end).filter(|_| u32_at(d, at + 5).is_some_and(|v| v > 1))
    })?;
    around.push(max.at);
    let mut at = max.at + HEAD;
    while at + HEAD < max.end {
        let Some(i) = d[at..max.end].iter().position(|&b| b == 0x0C) else { break };
        at += i;
        if let Some(list) = block(d, at, max.end).filter(|b| b.id == 0) {
            if let Some(items) = items(d, &list, weapons) {
                around.push(list.at);
                return Some(Save { title, level: name, around, items });
            }
        }
        at += 1;
    }
    None
}

/// The weapons, if this block is the list of them.
fn items(d: &[u8], list: &Block, weapons: &[Weapon]) -> Option<Vec<Item>> {
    let (_, at) = number(d, list.at + HEAD)?;
    let (n, at) = number(d, at)?;
    // The last level of the first game lists one more, which has no name and stays as it is.
    if n as usize != weapons.len() && (weapons.len() != FIRST.len() || n as usize != FIRST.len() + 1) {
        return None;
    }
    let all = blocks(d, at, list.end, weapons.len());
    if all.len() < weapons.len() {
        return None;
    }
    all.iter().zip(weapons).map(|(b, w)| item(d, b, w.0.len())).collect()
}

pub fn looks(d: &[u8]) -> bool {
    weapons(d).is_some()
}

/// The ammo of every weapon and what Max has, in the same room whatever the numbers are.
fn flat(d: &[u8], save: &Save) -> Vec<u8> {
    let mut out = vec![];
    for i in &save.items {
        out.extend(i.reserve.to_le_bytes());
        out.extend(i.carried.iter().map(|&at| d[at]));
    }
    out
}

fn put_back(d: &[u8], new: &[u8]) -> Vec<u8> {
    let Some((_, weapons)) = weapons(d) else { return vec![] };
    let Some(save) = read(d, weapons) else { return vec![] };
    let mut out = d.to_vec();
    let mut at = new.len();
    // From the last one, so the places of the ones before stay right.
    for (item, weapon) in save.items.iter().zip(weapons).rev() {
        let size = 4 + item.carried.len();
        let Some(from) = at.checked_sub(size) else { return vec![] };
        let (Some(ammo), has) = (u32_at(new, from), &new[from + 4..at]) else { return vec![] };
        at = from;
        for (&place, &v) in item.carried.iter().zip(has) {
            out[place] = v;
        }
        // The game marks the painkillers as carried when there are any.
        if weapon.0 == ["Painkillers"] && ammo > item.reserve {
            out[item.carried[0]] = 1;
        }
        if ammo == item.reserve {
            continue;
        }
        let number = put_number(ammo);
        let (was, now) = (item.ammo.len(), number.len());
        out.splice(item.ammo.clone(), number);
        for &b in save.around.iter().chain([&item.at]) {
            let size = u32_at(&out, b + 9).unwrap_or(0) as usize + now - was;
            out[b + 9..b + 13].copy_from_slice(&(size as u32).to_le_bytes());
        }
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (kind, weapons) = weapons(d).ok_or(problem!(OtherFile, "This is not a Max Payne save"))?;
    let save = read(d, weapons).ok_or(problem!(Missing, "Max's weapons could not be found in this save"))?;
    let flat = flat(d, &save);
    let mut b = Builder::new(&flat);
    b.inside(d, put_back);
    b.info(&["Save", "Name"], save.title);
    b.info(&["Save", "Level"], save.level);
    let mut at = 0;
    for (item, (names, most)) in save.items.iter().zip(weapons) {
        let ways = at + 4;
        if *names == ["Painkillers"] {
            b.ranged(&["Max", "Painkillers"], at, Kind::I32, 0, i64::from(*most));
        } else if !names[0].is_empty() {
            for (i, name) in names.iter().enumerate() {
                b.tick(&["Weapons", name, "Carried"], ways + i, Kind::U8, 0);
                // Both ways to hold a weapon use the same ammo.
                if *most > 0 && i == 0 {
                    b.ranged(&["Weapons", name, "Ammo"], at, Kind::I32, 0, i64::from(*most));
                }
            }
        }
        at = ways + item.carried.len();
    }
    Ok(b.finish(kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn boxed(id: u32, version: u32, body: &[u8]) -> Vec<u8> {
        let size = (body.len() + HEAD) as u32;
        [&[0x0C][..], &id.to_le_bytes(), &version.to_le_bytes(), &size.to_le_bytes(), body].concat()
    }

    fn text(s: &str) -> Vec<u8> {
        [&[0x0D, 0x14, s.len() as u8][..], s.as_bytes()].concat()
    }

    fn person(name: &str, weapons: &[Weapon], ammo: &[u32]) -> Vec<u8> {
        let mut list = [put_number(5), put_number(weapons.len() as u32)].concat();
        let mut id = 0;
        for (i, w) in weapons.iter().enumerate() {
            let mut one = [put_number(ammo.get(i).copied().unwrap_or(0)), put_number(1), vec![0x0E, 0], put_number(w.0.len() as u32)].concat();
            for _ in w.0 {
                one.extend(put_number(id));
                one.extend([0x0E, u8::from(ammo.get(i).is_some_and(|a| *a > 0))]);
                id += 1;
            }
            list.extend(boxed(0, 1, &one));
        }
        let body = [boxed(0, 3, &text("::Street")), vec![0x09, 0, 0, 0x0C, 0x42], boxed(0, 5, &[0x14, 0x0C]), boxed(0, 1, &list), text("Idle")].concat();
        [boxed(0x12, 1, &text(name)), boxed(0, 13, &body), vec![0x0E, 0]].concat()
    }

    fn save(version: u8, weapons: &[Weapon], ammo: &[u32]) -> Vec<u8> {
        let people = [person("::Street::e1", weapons, &[0, 0, 0, 7]), person("player", weapons, ammo)].concat();
        let head = [vec![0x14, version], text("Sat Aug 14 15:44 "), put_number(70_000), vec![9; 300]].concat();
        let level = [text("part2_level1"), vec![0x0E, 0], boxed(CHARACTERS, 1, &people), boxed(0, 1, &[1; 50])].concat();
        [boxed(1, 1, &head), boxed(LEVEL, 13, &level), boxed(0, 4, &[0x0E, 1])].concat()
    }

    const AMMO: [u32; 14] = [0, 0, 0, 162, 36, 50, 295, 0, 0, 0, 2, 0, 0, 4];

    #[test]
    fn ammo_and_weapons_read_and_write_back() {
        let d = save(0x30, &FIRST, &AMMO);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        let at = |t: &TreeDoc, p: &str| t.view.pointer(p).cloned();
        assert_eq!(at(&t, "/Weapons/Ingram/Ammo"), Some(Value::from(295)));
        assert_eq!(at(&t, "/Weapons/Dual Berettas/Carried"), Some(Value::from(true)));
        assert_eq!(at(&t, "/Max/Painkillers"), Some(Value::from(4)));
        assert_eq!(at(&t, "/Save/Level"), Some(Value::from("part2_level1")));
        // One grows from one byte to two, one shrinks from two to one.
        t.set("/Weapons/Sniper Rifle/Carried", Value::from(true)).unwrap();
        t.set("/Weapons/Sniper Rifle/Ammo", Value::from(20)).unwrap();
        t.set("/Weapons/Ingram/Ammo", Value::from(5)).unwrap();
        t.set("/Max/Painkillers", Value::from(8)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len() - 1);
        // 128 is the first number to take two bytes.
        assert_eq!((put_number(127), put_number(128)), (vec![0x14, 0x7F], vec![0x13, 0x80, 0]));
        let mut t = parse(&out).unwrap();
        assert_eq!(at(&t, "/Weapons/Sniper Rifle/Ammo"), Some(Value::from(20)));
        t.set("/Weapons/Ingram/Ammo", Value::from(300)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(at(&parse(&out).unwrap(), "/Weapons/Ingram/Ammo"), Some(Value::from(300)));
        // The blocks around the list still end where the next ones start.
        let (first, level) = (block(&out, 0, out.len()).unwrap(), block(&out, block(&out, 0, out.len()).unwrap().end, out.len()).unwrap());
        assert_eq!(blocks(&out, first.at, out.len(), 9).last().unwrap().end, out.len());
        assert_eq!(level.end, out.len() - HEAD - 2);
    }

    #[test]
    fn a_list_with_one_more_entry_opens() {
        let longer: Vec<Weapon> = FIRST.iter().copied().chain([(&[""][..], 0)]).collect();
        let d = save(0x30, &longer, &AMMO);
        let mut t = parse(&d).unwrap();
        t.set("/Weapons/Ingram/Ammo", Value::from(5)).unwrap();
        assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view.pointer("/Weapons/Ingram/Ammo"), Some(&Value::from(5)));
    }

    #[test]
    fn the_second_game_has_its_own_list() {
        let d = save(0x4F, &SECOND, &[0, 160, 100, 140, 0, 320, 0, 120, 270, 5, 0, 8, 0, 3, 9]);
        let t = parse(&d).unwrap();
        assert_eq!(t.view.pointer("/Weapons/M4 Carbine/Ammo"), Some(&Value::from(270)));
        assert_eq!(t.view.pointer("/Weapons/Grenade/Ammo"), Some(&Value::from(9)));
        assert_eq!(t.view.pointer("/Max/Painkillers"), Some(&Value::from(8)));
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = save(0x30, &FIRST, &AMMO);
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
            let mut hurt = d.clone();
            hurt[n] ^= 0xFF;
            let _ = parse(&hurt);
        }
        // The level's name runs past the end of the level.
        let short = [boxed(1, 1, &[&[0x14, 0x30, 0x0D, 0x14][..], &[0; 60]].concat()), boxed(LEVEL, 13, &[]), text("a")].concat();
        assert!(looks(&short) && parse(&short).is_err());
        assert!(parse(&d[..d.len() - 40]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &save(0x30, &FIRST, &AMMO), 10);
        crate::edit_fuzz::edits_hold("second", &save(0x4F, &SECOND, &[0; 15]), 10);
    }
}
