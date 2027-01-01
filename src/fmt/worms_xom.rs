//! Worms 4 Mayhem and Worms Ultimate Mayhem saves (`SaveGame.xom`): a list of classes, a table of
//! texts, then one container for every object, in the order of the classes. Named resources hold
//! the coins, and there is one object for everything that can be unlocked.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::uprops::u32_at;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

pub const MAYHEM: &str = "Worms 4 Mayhem save";
pub const ULTIMATE: &str = "Worms Ultimate Mayhem save";

const HEAD: usize = 64;
const TYPE: usize = 64;
const MARK: &[u8] = b"CTNR";
/// The mark and three bytes of flags stand before what an object holds.
const BODY: usize = 7;
const MOST_TYPES: usize = 256;
const MOST_COINS: i64 = OPEN;
const LOCKED: usize = 0;
const UNLOCKED: usize = 2;

/// The groups of the shop by their number.
const GROUPS: [(usize, &str); 9] = [
    (3, tx("Hats")),
    (4, tx("Glasses")),
    (6, tx("Moustaches")),
    (5, tx("Gloves")),
    (9, tx("Outfits")),
    (1, tx("Voices")),
    (2, "Maps"),
    (8, tx("Game styles")),
    (7, "Weapons"),
];

pub(super) struct File<'a> {
    d: &'a [u8],
    pub(super) texts: Vec<&'a [u8]>,
    /// The name of each class and how many objects it has.
    types: Vec<(&'a [u8], usize)>,
    objects: Vec<Range<usize>>,
}

/// A number in groups of seven bits, and where it ends.
pub(super) fn short(d: &[u8], at: usize) -> Option<(usize, usize)> {
    let mut v = 0;
    for i in 0..4 {
        let b = *d.get(at + i)?;
        v |= usize::from(b & 127) << (7 * i);
        if b < 128 {
            return Some((v, at + i + 1));
        }
    }
    None
}

fn word(d: &[u8]) -> &[u8] {
    d.split(|b| *b == 0).next().unwrap_or_default()
}

impl<'a> File<'a> {
    pub(super) fn new(d: &'a [u8]) -> Option<Self> {
        Self::read(d, false)
    }

    /// `spare`: the file is as long as the console's buffer, which may still hold the end of an
    /// older and longer save.
    pub(super) fn read(d: &'a [u8], spare: bool) -> Option<Self> {
        if !d.starts_with(b"MOIK") {
            return None;
        }
        let (count, all) = (u32_at(d, 24).filter(|n| *n <= MOST_TYPES)?, u32_at(d, 28)?);
        let mut types = vec![];
        for i in 0..count {
            let row = d.get(HEAD + TYPE * i..HEAD + TYPE * (i + 1)).filter(|r| r.starts_with(b"TYPE"))?;
            types.push((word(&row[32..]), u32_at(row, 8)?));
        }
        let strings = HEAD + TYPE * count + 32;
        if d.get(strings..strings + 4)? != b"STRS" {
            return None;
        }
        let (many, size) = (u32_at(d, strings + 4)?, u32_at(d, strings + 8)?);
        let from = many.checked_mul(4)?.checked_add(strings + 12)?;
        let table = d.get(from..from.checked_add(size)?)?;
        let texts = (0..many).map(|i| table.get(u32_at(d, strings + 12 + 4 * i)?..).map(word)).collect::<Option<Vec<_>>>()?;
        let first = from + size;
        let mut starts: Vec<usize> = memchr::memmem::find_iter(&d[first..], MARK).map(|at| first + at).collect();
        // Every mark is the start of an object, so none of them stands inside another one.
        let told: usize = types.iter().map(|t| t.1).try_fold(0usize, |a, n| a.checked_add(n))?;
        let end = if spare { starts.get(all).copied() } else { None }.unwrap_or(d.len());
        if spare {
            starts.truncate(all);
        }
        if starts.first() != Some(&first) || starts.len() != all || told != all {
            return None;
        }
        starts.push(end);
        Some(Self { d, texts, types, objects: starts.windows(2).map(|w| w[0] + BODY..w[1]).collect() })
    }

    pub(super) fn of(&self, class: &[u8]) -> &[Range<usize>] {
        let mut from = 0;
        for (name, n) in &self.types {
            if *name == class {
                return &self.objects[from..from + n];
            }
            from += n;
        }
        &[]
    }

    /// Where the number called `name` stands.
    pub(super) fn number(&self, name: &str) -> Option<usize> {
        let named = |o: &&Range<usize>| short(&self.d[..o.end], o.start + 4).and_then(|(n, _)| self.texts.get(n).copied()) == Some(name.as_bytes());
        self.of(b"XUintResourceDetails").iter().find(named).map(|o| o.start)
    }
}

/// "FETXT.Hat.SpaceWorm.Grey" gives "Space Worm Grey".
pub(super) fn label(text: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(text).ok()?;
    let mut out = String::new();
    let parts: Vec<&str> = text.split('.').filter(|p| !["MissionName", "DLC1"].contains(p)).collect();
    for part in parts.get(parts.len().min(3).checked_sub(1)?..)? {
        let part = part.strip_prefix("kWeapon").unwrap_or(part);
        for (i, c) in part.chars().enumerate() {
            let before = i.checked_sub(1).and_then(|i| part.chars().nth(i));
            if i == 0 && !out.is_empty() || before.is_some_and(|b| b.is_lowercase() && (c.is_uppercase() || c.is_ascii_digit())) {
                out.push(' ');
            }
            out.push(c);
        }
    }
    let out = out.replace("Tut ", "Tutorial ");
    (!out.is_empty()).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"MOIK") && File::new(d).is_some_and(|f| f.number("WXFE.Shop.Balance").is_some())
}

fn put(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (at, on) in changes {
        let at: usize = at.parse().map_err(|_| problem!(Lost, "This value has no place in the save"))?;
        let state = if on == "true" { UNLOCKED } else { LOCKED } as u32;
        d.get_mut(at..at + 4).ok_or(problem!(Lost, "This value has no place in the save"))?.copy_from_slice(&state.to_le_bytes());
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let file = File::new(d).ok_or(problem!(OtherFile, "This is not a Worms save"))?;
    let coins = file.number("WXFE.Shop.Balance").ok_or(problem!(Missing, "This Worms save has no coins in it"))?;
    let most = file.number("WXFE.Shop.MaxBalance").and_then(|at| u32_at(d, at));
    let mut b = Builder::new(d);
    b.ranged(&["Shop", "Coins"], coins, Kind::U32, 0, most.map_or(MOST_COINS, |n| n as i64));
    let mut seen = HashSet::new();
    let mut open = 0u32;
    let mut all = 0u32;
    for (number, group) in GROUPS {
        for o in file.of(b"WXFE_UnlockableItem") {
            let (Some(kind), Some(state)) = (u32_at(d, o.start), u32_at(d, o.start + 4)) else { continue };
            if kind != number || state > UNLOCKED {
                continue;
            }
            let Some(name) = short(d, o.start + 8).and_then(|(n, _)| label(file.texts.get(n)?)) else { continue };
            let mut own = name.clone();
            for n in 2.. {
                if seen.insert((number, own.clone())) {
                    break;
                }
                own = format!("{name} ({n})");
            }
            all += 1;
            open += u32::from(state == UNLOCKED);
            b.choose_at(&[group, &own, "Unlocked"], state == UNLOCKED, (o.start + 4).to_string());
        }
    }
    b.info(&["Shop", tx("Items unlocked")], format!("{open} / {all}"));
    Ok(b.finish_with(if most.is_some() { ULTIMATE } else { MAYHEM }, Checksum::None, Some(put)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(more: bool) -> Vec<u8> {
        let texts = ["", "WXFE.Shop.Balance", "WXFE.Shop.MaxBalance", "FETXT.Hat.SpaceWorm.Grey", "FETXT.Map.RobInTheHood"];
        let mut objects = vec![];
        let mut object = |body: &[&[u8]]| objects.push([&b"CTNR\0\0\0"[..], &body.concat()].concat());
        let item = |kind: u32, state: u32, name: u8| [&kind.to_le_bytes()[..], &state.to_le_bytes(), &[name], &[50, 0, 0, 0, 0, 1]].concat();
        object(&[&item(3, 1, 3)]);
        object(&[&item(3, 2, 3)]);
        object(&[&item(2, 0, 4)]);
        object(&[&3330u32.to_le_bytes(), &[1, 0x60, 0, 0, 0]]);
        if more {
            object(&[&11_000u32.to_le_bytes(), &[2, 0x60, 0, 0, 0]]);
        }
        let mut d = b"MOIK\0\0\0\x02".to_vec();
        d.resize(HEAD, 0);
        d[24] = 2;
        d[28] = objects.len() as u8;
        for (name, n) in [("WXFE_UnlockableItem", 3), ("XUintResourceDetails", objects.len() - 3)] {
            let mut row = b"TYPE".to_vec();
            row.resize(TYPE, 0);
            row[8] = n as u8;
            row[32..32 + name.len()].copy_from_slice(name.as_bytes());
            d.extend(row);
        }
        d.extend([0; 32]);
        let table: Vec<u8> = texts.iter().flat_map(|t| [t.as_bytes(), b"\0"].concat()).collect();
        d.extend(b"STRS");
        d.extend((texts.len() as u32).to_le_bytes());
        d.extend((table.len() as u32).to_le_bytes());
        let mut at = 0u32;
        for t in texts {
            d.extend(at.to_le_bytes());
            at += t.len() as u32 + 1;
        }
        [d, table, objects.concat()].concat()
    }

    #[test]
    fn coins_and_shop_items_change_in_place() {
        let d = save(false);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, MAYHEM);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Shop"]["Items unlocked"], "1 / 3");
        assert_eq!((&doc.view["Hats"]["Space Worm Grey"]["Unlocked"], &doc.view["Hats"]["Space Worm Grey (2)"]["Unlocked"]), (&false.into(), &true.into()));
        doc.set("/Shop/Coins", 9_999.into()).unwrap();
        doc.set("/Hats/Space Worm Grey/Unlocked", true.into()).unwrap();
        doc.set("/Maps/Rob In The Hood/Unlocked", true.into()).unwrap();
        assert!(doc.set("/Shop/Coins", 5_000_000_000i64.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let doc = parse(&out).unwrap();
        assert_eq!((&doc.view["Shop"]["Coins"], &doc.view["Shop"]["Items unlocked"]), (&9_999.into(), &"3 / 3".into()));
        assert!(!looks(&d[..d.len() - 20]));
    }

    #[test]
    fn the_coins_of_the_later_game_change() {
        let mut doc = parse(&save(true)).unwrap();
        assert_eq!(doc.kind_name, ULTIMATE);
        doc.set("/Shop/Coins", 11_000.into()).unwrap();
        assert!(doc.set("/Shop/Coins", 5_000_000_000i64.into()).is_err());
    }
}
