//! My Time at Sandrock saves (`.save`): the file's length, then named modules with a size each.
//! `Player` holds the bag, one record per slot, with the money right after it.
//! `ProficiencyModule` holds the four knowledge trees, `SocialModule` the friendships.
//! No checksum. Counts are changed where they stand.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use serde_json::Value;
use std::collections::HashMap;
use std::ops::Range;

pub const KIND: &str = "My Time at Sandrock save";
const FIRST: &[u8] = b"\x22Pathea.PatheaGDCNs.PatheaGDCModule";
/// Item number, group letter, name.
static ITEMS: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| crate::packed_text!("fmt/data/sandrock_items.txt"));

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn skip(&mut self, n: usize) -> Option<usize> {
        let at = self.at;
        self.at = at.checked_add(n).filter(|&e| e <= self.d.len())?;
        Some(at)
    }

    fn u8(&mut self) -> Option<u8> {
        self.skip(1).map(|at| self.d[at])
    }

    fn u32(&mut self) -> Option<u32> {
        let at = self.skip(4)?;
        Some(u32::from_le_bytes(self.d[at..at + 4].try_into().ok()?))
    }

    /// A short name with its length in front.
    fn name(&mut self) -> Option<&'a [u8]> {
        let len = usize::from(self.u8().filter(|n| *n < 0x80)?);
        let at = self.skip(len)?;
        Some(&self.d[at..at + len])
    }
}

/// Where the module whose name ends in `wanted` stands; it must be there once.
fn module(d: &[u8], wanted: &[u8]) -> Option<Range<usize>> {
    let mut r = Reader { d, at: 20 };
    let modules = r.u32()?;
    let mut found = None;
    for _ in 0..modules {
        let name = r.name()?;
        let size = r.u32()? as usize;
        let at = r.skip(size)?;
        if name.ends_with(wanted) && found.replace(at..at + size).is_some() {
            return None;
        }
    }
    found.filter(|_| r.at == d.len())
}

/// One knowledge tree: its level and the points left to spend.
struct Tree {
    name: &'static str,
    level: (usize, u32),
    free: (usize, u32),
    /// Skill levels bought in this tree, and all it has.
    spent: u32,
    most: u32,
}

/// The trees in file order, with the first digit of their skills' numbers.
const TREES: [(&str, u32); 4] = [("Gathering", 1), ("Workshop", 2), ("Combat", 4), ("Social", 3)];

/// The knowledge trees. A tree's level is always the points spent in it and those left, so a save
/// where it is not is left alone.
fn knowledge(d: &[u8]) -> Option<Vec<Tree>> {
    let part = module(d, b".ProficiencyModule")?;
    let mut r = Reader { d: &d[..part.end], at: part.start };
    r.skip(12)?;
    let count = r.u32()?;
    let mut stages = Vec::new();
    for i in 0..count {
        if r.u32()? != i {
            return None;
        }
        r.skip(4)?;
        let level = (r.at, r.u32()?);
        stages.push((level, (r.at, r.u32()?)));
    }
    // One byte for each level of a skill, 1 when it is bought.
    let (mut spent, mut most) = ([0u32; 10], [0u32; 10]);
    for _ in 0..r.u32()? {
        let tree = (r.u32()? / 100) as usize;
        let levels = r.u32()?;
        for _ in 0..levels {
            let bought = r.u8().filter(|b| *b < 2)?;
            *spent.get_mut(tree)? += u32::from(bought);
            most[tree] += 1;
        }
    }
    if r.at != part.end {
        return None;
    }
    TREES
        .iter()
        .zip(stages)
        .map(|((name, digit), (level, free))| {
            let (spent, most) = (spent[*digit as usize], most[*digit as usize]);
            (free.1.checked_add(spent) == Some(level.1) && level.1 <= most).then_some(Tree { name, level, free, spent, most })
        })
        .collect()
}

/// Townsfolk by number, from 8001.
const PEOPLE: [&str; 44] = [
    "Owen", "Grace", "Cooper", "Mabel", "Elsie", "Trudy", "Qi", "Justice", "Heidi", "Hugo", "Logan", "Haru", "Andy", "Arvio", "Amirah", "Fang", "Mi-an", "Matilda", "Miguel", "Pen", "Burgess", "Pablo",
    "Jensen", "Catori", "", "Unsuur", "Mason", "", "Rhok", "Bram", "Peck", "Fei", "Zeke", "Bronco the Kid", "Raven", "Pembe", "Bamna", "Venti", "Vivi", "Jasmine", "Mort", "X", "Yan", "Rocky",
];
/// Relationships of the plain kind: the name in the file, the name the game shows, and the fewest
/// and most points each one spans. The game gives the next one, with its scenes, when the points
/// pass the last number.
const BONDS: [(&[u8], &str, u32, u32); 3] = [(b"NormalStranger", "Acquaintance", 0, 99), (b"NormalAssociate", "Associate", 100, 199), (b"Friend", "Buddy", 200, 399)];

/// Name, relationship, and the place, fewest and most of the points of everyone in town.
fn friends(d: &[u8]) -> Option<Vec<(&'static str, &'static str, usize, (u32, u32))>> {
    let part = module(d, b".SocialModule")?;
    let mut r = Reader { d: &d[..part.end], at: part.start };
    r.skip(16)?;
    // Two lists of the people met, before the relationships.
    for _ in 0..2 {
        let met = r.u32()? as usize;
        r.skip(met.checked_mul(4)?)?;
    }
    let mut out = Vec::new();
    for _ in 0..r.u32()? {
        let id = r.u32()?;
        let at = r.at;
        let points = r.u32()?;
        r.skip(4)?;
        let (kind, now, last) = (r.name()?, r.name()?, r.name()?);
        let person = id.checked_sub(8001).and_then(|i| PEOPLE.get(i as usize)).filter(|n| !n.is_empty());
        let bond = BONDS.iter().find(|b| b.0 == now && (b.2..=b.3).contains(&points)).filter(|_| kind == b"Normal" && now == last);
        if let (Some(person), Some(bond)) = (person, bond) {
            out.push((*person, bond.1, at, (bond.2, bond.3)));
        }
    }
    out.sort();
    Some(out)
}

/// Where the bag's counts and the money stand: (item number, count), then the money.
fn player(d: &[u8]) -> Option<(Vec<(u32, usize)>, usize)> {
    let part = module(d, b".Player")?;
    let mut r = Reader { d: &d[..part.end], at: part.start };
    if r.u32()? != 3 || r.skip(4).is_none() || r.name()? != b"Max" {
        return None;
    }
    let slots = r.u32()?;
    r.skip(4)?;
    let mut items = Vec::new();
    for _ in 0..slots {
        match r.u8()? {
            0 => continue,
            1 => {}
            _ => return None,
        }
        items.push((r.u32()?, r.at));
        r.skip(14)?;
        for _ in 0..r.u32()? {
            r.name()?;
            let size = r.u32()? as usize;
            r.skip(size)?;
        }
    }
    // Nothing here, then the money and the eight quick slots.
    if r.u32()? != 0 {
        return None;
    }
    let money = r.skip(4)?;
    (r.u32()? == 8).then_some((items, money))
}

pub fn looks(d: &[u8]) -> bool {
    d.get(24..24 + FIRST.len()) == Some(FIRST) && d[..4] == (d.len() as u32).wrapping_sub(4).to_le_bytes()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (bag, money) = player(d).ok_or(problem!(Layout, "This My Time at Sandrock save is laid out in a way this editor does not know"))?;
    let names: HashMap<u32, (&str, &str)> = ITEMS
        .lines()
        .filter_map(|l| {
            let mut parts = l.split('\t');
            let id = parts.next()?.parse().ok()?;
            let group = match parts.next()? {
                "A" => "Ammo",
                "F" => "Food and ingredients",
                _ => "Materials",
            };
            Some((id, (group, parts.next()?)))
        })
        .collect();
    let mut b = Builder::new(d);
    b.ranged(&["Builder", "Gols"], money, Kind::I32, 0, OPEN);
    let mut levels = Levels(vec![]);
    for t in knowledge(d).unwrap_or_default() {
        b.info(&["Knowledge", t.name, "Level"], t.level.1);
        let points = ["Knowledge", t.name, "Points to spend"];
        b.ranged(&points, t.free.0, Kind::I32, 0, i64::from(t.most - t.spent));
        b.mirror_less(&points, t.level.0, -i64::from(t.spent));
        levels.0.push((format!("/Knowledge/{}/Points to spend", t.name), format!("/Knowledge/{}/Level", t.name), t.spent.into()));
    }
    for (name, bond, at, (least, most)) in friends(d).unwrap_or_default() {
        b.info(&["Friendships", name, "Relationship"], bond);
        b.ranged(&["Friendships", name, "Points"], at, Kind::I32, least.into(), most.into());
    }
    // The same item fills one slot per quality and one per full stack.
    let mut seen = HashMap::new();
    let mut items: Vec<_> = bag
        .iter()
        .filter_map(|(id, at)| {
            let (group, name) = names.get(id)?;
            let n = seen.entry((*group, *name)).or_insert(0u32);
            *n += 1;
            Some((*group, *name, *n, *at))
        })
        .collect();
    items.sort();
    for (group, name, n, at) in items {
        let shown = if n == 1 { name.to_string() } else { format!("{name} ({n})") };
        b.ranged(&[group, &shown], at, Kind::I32, 1, 999);
    }
    let mut doc = b.finish(KIND, Checksum::None);
    doc.rule(std::sync::Arc::new(levels));
    Ok(doc)
}

/// A knowledge tree's level is its points to spend and those already spent: the pointers of
/// the points and the level, and the points spent.
#[derive(Debug)]
struct Levels(Vec<(String, String, i64)>);

impl crate::tree::Rules for Levels {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let Some((points, level, spent)) = self.0.iter().find(|(p, ..)| p == ptr) else { return vec![] };
        view.pointer(points).and_then(Value::as_i64).map(|n| (level.clone(), (n + spent).into())).into_iter().collect()
    }
    fn check(&self, _ptr: &str, _v: &Value, _view: &Value) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(s: &str) -> Vec<u8> {
        [&[s.len() as u8][..], s.as_bytes()].concat()
    }

    fn num(n: u32) -> [u8; 4] {
        n.to_le_bytes()
    }

    fn sample() -> Vec<u8> {
        let mut p = [&num(3)[..], &num(99), &name("Max"), &num(4), &num(0)].concat();
        for (id, count) in [(19112017, 40), (11000008, 1), (19112017, 7)] {
            p.push(1);
            p.extend(num(id));
            p.extend(num(count));
            p.extend([0; 10]);
            p.extend(num(1));
            p.extend(name("Pathea.SendGiftNs.GiftItemCmpt"));
            p.extend(num(4));
            p.extend([9; 4]);
        }
        p.push(0);
        for n in [0, 1234, 8] {
            p.extend(num(n));
        }
        p.extend([0; 40]);
        // Five stages (the last unused), then the skills: 101 has three levels, two bought.
        let mut k = [&num(0)[..], &num(0), &num(3), &num(5)].concat();
        for (i, level, free) in [(0, 3, 1), (1, 0, 0), (2, 1, 0), (3, 0, 0), (4, 0, 0)] {
            k.extend([num(i), 23f32.to_le_bytes(), num(level), num(free)].concat());
        }
        k.extend(num(5));
        for (id, levels) in [(999, &[0][..]), (101, &[1, 1, 0]), (102, &[0, 0]), (301, &[0]), (401, &[1, 0])] {
            k.extend([&num(id)[..], &num(levels.len() as u32), levels].concat());
        }
        let mut d = [&num(0)[..], &num(9), &[7; 8], &num(0), &num(4), FIRST, &num(9), &[0; 9]].concat();
        d.extend([&name("Pathea.PlayerNs.Player")[..], &num(p.len() as u32), &p].concat());
        let mut f = [&num(0)[..], &num(0), &num(11), &num(0), &num(1), &num(8001), &num(0), &num(3)].concat();
        for (id, points, bond) in [(8001, 95, "NormalStranger"), (8007, 283, "Friend"), (8059, 500, "FriendGood")] {
            f.extend([&num(id)[..], &num(points), &num(2), &name("Normal"), &name(bond), &name(bond)].concat());
        }
        d.extend([&name("Pathea.SocialNs.SocialModule")[..], &num(f.len() as u32), &f].concat());
        d.extend([&name("Pathea.ProficiencyNs.ProficiencyModule")[..], &num(k.len() as u32), &k].concat());
        let size = d.len() as u32 - 4;
        d[..4].copy_from_slice(&num(size));
        d
    }

    #[test]
    fn money_and_counts() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Builder/Gols").unwrap(), 1234);
        assert_eq!(doc.view.pointer("/Materials/Manganese Steel Bar (2)").unwrap(), 7);
        assert_eq!(doc.view["Materials"].as_object().unwrap().len(), 2);
        doc.set("/Builder/Gols", 50_000.into()).unwrap();
        doc.set("/Materials/Manganese Steel Bar", 500.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn knowledge_points_raise_the_level() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Knowledge"]["Gathering"], serde_json::json!({"Level": 3, "Points to spend": 1}));
        assert_eq!(doc.view["Knowledge"]["Combat"]["Level"], 1);
        assert!(doc.set("/Knowledge/Gathering/Points to spend", 4.into()).is_err());
        doc.set("/Knowledge/Gathering/Points to spend", 3.into()).unwrap();
        doc.set("/Knowledge/Combat/Points to spend", 1.into()).unwrap();
        assert_eq!(doc.view["Knowledge"]["Gathering"]["Level"], 5);
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Knowledge"]["Gathering"], serde_json::json!({"Level": 5, "Points to spend": 3}));
        assert_eq!(again.view["Knowledge"]["Combat"]["Level"], 2);
        assert_eq!(again.view["Knowledge"]["Social"]["Level"], 0);
        assert!(doc.agrees_with(&again));
    }

    #[test]
    fn friendship_stays_inside_the_relationship() {
        let mut doc = parse(&sample()).unwrap();
        assert_eq!(doc.view["Friendships"], serde_json::json!({"Owen": {"Relationship": "Acquaintance", "Points": 95}, "Qi": {"Relationship": "Buddy", "Points": 283}}));
        assert!(doc.set("/Friendships/Owen/Points", 100.into()).is_err());
        assert!(doc.set("/Friendships/Qi/Points", 199.into()).is_err());
        doc.set("/Friendships/Qi/Points", 399.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn damaged_saves_never_crash() {
        let d = sample();
        for at in 0..d.len() {
            assert!(parse(&d[..at]).is_err());
            let mut bad = d.clone();
            bad[at] ^= 0xFF;
            let _ = (looks(&bad), parse(&bad));
        }
    }

    /// Checks real saves: `SANDROCK_SAVES` is a list of files, one per line.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(list) = std::env::var("SANDROCK_SAVES") else { return };
        for path in list.lines() {
            let d = std::fs::read(path).unwrap();
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            println!("{}", doc.view["Builder"]);
            assert_eq!(doc.to_bytes().unwrap(), d, "{path}");
            doc.set("/Builder/Gols", 4321.into()).unwrap();
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
