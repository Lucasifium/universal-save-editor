//! Last Epoch offline characters (`EPOCH` followed by JSON): the passive tree, the specialised
//! skill trees and the items in `savedItems`, whose `data` is a list of bytes.
//!
//! Item layout (serialisation versions 2 to 6): byte 0 is the version, then an instance id
//! (none in version 2, two bytes in 3 to 5, four bytes in 6), then the base type and subtype.
//! Gear then has the rarity, a flag byte and three implicit rolls; below unique rarity comes the
//! forging potential, the affix count and three bytes per affix (`tier << 4 | id >> 8`, `id & 255`,
//! roll); uniques, sets and legendaries have the unique id, eight unique rolls, a byte with the
//! affix count, then their affixes. A roll is 0 to 255 across the affix's range for its tier.
//!
//! Names and tree shapes (`last_epoch.tsv`) come from the game data published with
//! LastEpochBuilder (MIT), see THIRD_PARTY_NOTICES.

use crate::i18n::tx;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The five classes: name, passive tree id and the three masteries, in save order.
pub const CLASSES: [(&str, &str, [&str; 3]); 5] = [
    ("Primalist", "pr-1", ["Beastmaster", "Shaman", "Druid"]),
    ("Mage", "mg-1", ["Sorcerer", "Spellblade", "Runemaster"]),
    ("Sentinel", "kn-1", ["Void Knight", "Forge Guard", "Paladin"]),
    ("Acolyte", "ac-1", ["Necromancer", "Lich", "Warlock"]),
    ("Rogue", "rg-1", ["Bladedancer", "Marksman", "Falconer"]),
];

/// Highest forging potential the item byte holds (six bits).
pub const FP_MAX: i64 = 63;

pub struct Node {
    pub id: u8,
    pub max: u8,
    /// 0 for the base class part of a passive tree, else the mastery the node belongs to.
    pub section: u8,
    /// Points needed in the node's section before it can be taken.
    pub need: u8,
    /// Linked nodes: one of them must hold at least its points first (any one is enough, as
    /// played saves show).
    pub reqs: Vec<(u8, u8)>,
    pub name: &'static str,
}

pub struct Tree {
    pub id: &'static str,
    pub passive: bool,
    pub name: &'static str,
    pub nodes: Vec<Node>,
}

impl Tree {
    pub fn node(&self, id: u8) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
}

struct Data {
    bases: HashMap<u8, &'static str>,
    subs: HashMap<(u8, u16), &'static str>,
    uniques: HashMap<u16, &'static str>,
    affixes: HashMap<u16, &'static str>,
    trees: Vec<Tree>,
}

fn data() -> &'static Data {
    static D: OnceLock<Data> = OnceLock::new();
    D.get_or_init(|| {
        let mut d = Data { bases: HashMap::new(), subs: HashMap::new(), uniques: HashMap::new(), affixes: HashMap::new(), trees: vec![] };
        for line in crate::packed_text!("fmt/last_epoch.tsv").lines() {
            let f: Vec<&'static str> = line.split('\t').collect();
            let n = |i: usize| f.get(i).and_then(|s| s.parse::<u16>().ok());
            match (f[0], f.len()) {
                ("B", 3) => {
                    if let Some(b) = n(1) {
                        d.bases.insert(b as u8, f[2]);
                    }
                }
                ("S", 4) => {
                    if let (Some(b), Some(s)) = (n(1), n(2)) {
                        d.subs.insert((b as u8, s), f[3]);
                    }
                }
                ("U", 3) => {
                    if let Some(u) = n(1) {
                        d.uniques.insert(u, f[2]);
                    }
                }
                ("A", 4) => {
                    if let Some(a) = n(1) {
                        d.affixes.insert(a, f[2]);
                    }
                }
                ("T", 4) => d.trees.push(Tree { id: f[1], passive: f[2] == "passive", name: f[3], nodes: vec![] }),
                ("N", 7) => {
                    let reqs = f[5].split(',').filter_map(|r| r.split_once(':')).filter_map(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).collect();
                    if let (Some(t), Some(id), Some(max), Some(sec), Some(need)) = (d.trees.last_mut(), n(1), n(2), n(3), n(4)) {
                        t.nodes.push(Node { id: id as u8, max: max as u8, section: sec as u8, need: need as u8, reqs, name: f[6] });
                    }
                }
                _ => {}
            }
        }
        d
    })
}

pub fn tree(id: &str) -> Option<&'static Tree> {
    data().trees.iter().find(|t| t.id == id)
}

/// Is this a Last Epoch character (the JSON under the `EPOCH` header)?
pub fn is_character(root: &Value) -> bool {
    ["/characterName", "/currentExp", "/characterClass", "/savedCharacterTree", "/savedItems"].iter().all(|p| root.pointer(p).is_some())
}

pub fn class(root: &Value) -> Option<&'static (&'static str, &'static str, [&'static str; 3])> {
    CLASSES.get(usize::try_from(root.pointer("/characterClass")?.as_u64()?).ok()?)
}

/// The chosen mastery's name ("" before one is chosen).
pub fn mastery(root: &Value) -> Option<&'static str> {
    let c = class(root)?;
    match root.pointer("/chosenMastery").and_then(Value::as_u64) {
        Some(0) | None => Some(""),
        Some(m) => c.2.get(m as usize - 1).copied(),
    }
}

// ------------------------------------------------------------------ trees

/// Points allocated in one tree of the save.
pub struct Alloc {
    /// Pointer of the tree's object in the save.
    pub at: String,
    pub tree: &'static Tree,
    pub points: Vec<(u8, u8)>,
    /// Sections whose nodes can be raised (a passive tree: the base class and the chosen mastery).
    pub open: Vec<u8>,
    /// Why the tree is shown but can't be edited.
    pub locked: Option<&'static str>,
}

fn bytes(v: Option<&Value>) -> Option<Vec<u8>> {
    v?.as_array()?.iter().map(|x| x.as_u64().and_then(|n| u8::try_from(n).ok())).collect()
}

fn read_alloc(root: &Value, at: &str, tree: &'static Tree, open: Vec<u8>) -> Option<Alloc> {
    let ids = bytes(root.pointer(&format!("{at}/nodeIDs")))?;
    let pts = bytes(root.pointer(&format!("{at}/nodePoints")))?;
    if ids.len() != pts.len() {
        return None;
    }
    let points: Vec<(u8, u8)> = ids.into_iter().zip(pts).collect();
    let mut locked = None;
    if points.iter().any(|(id, p)| tree.node(*id).is_none_or(|n| *p > n.max)) {
        locked = Some(tx("This tree has nodes this editor doesn't know (a newer or older game version), so it is shown as it is."));
    }
    let mut seen = std::collections::HashSet::new();
    if !points.iter().all(|(id, _)| seen.insert(*id)) {
        locked = Some(tx("This tree lists a node twice, so it is shown as it is."));
    }
    Some(Alloc { at: at.to_string(), tree, points, open, locked })
}

/// The character's passive tree.
pub fn passives(root: &Value) -> Option<Alloc> {
    let (_, id, _) = class(root)?;
    let mastery = root.pointer("/chosenMastery").and_then(Value::as_u64).and_then(|m| u8::try_from(m).ok()).filter(|m| *m <= 3).unwrap_or(0);
    let mut a = read_alloc(root, "/savedCharacterTree", tree(id)?, vec![0, mastery])?;
    // The game keeps the order points were spent in for refunds; an edit would leave it wrong.
    if root.pointer("/characterTreeNodeProgression").and_then(Value::as_array).is_some_and(|p| !p.is_empty()) {
        a.locked = Some(tx("This save keeps the order its passive points were spent in, which an edit here would not match, so the tree is shown as it is."));
    }
    Some(a)
}

/// The specialised skills: their tree and specialisation slot. Trees the editor doesn't know are left out.
pub fn skills(root: &Value) -> Vec<(Alloc, i64)> {
    let Some(list) = root.pointer("/savedSkillTrees").and_then(Value::as_array) else { return vec![] };
    list.iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let t = tree(s.get("treeID")?.as_str()?).filter(|t| !t.passive)?;
            let slot = s.get("slotNumber").and_then(Value::as_i64).unwrap_or(i as i64);
            Some((read_alloc(root, &format!("/savedSkillTrees/{i}"), t, vec![0])?, slot))
        })
        .collect()
}

impl Alloc {
    pub fn pts(&self, id: u8) -> u8 {
        self.points.iter().find(|p| p.0 == id).map_or(0, |p| p.1)
    }

    pub fn spent(&self) -> u32 {
        self.points.iter().map(|p| u32::from(p.1)).sum()
    }

    fn section_total(&self, s: u8) -> i64 {
        self.points.iter().filter(|(id, _)| self.tree.node(*id).is_some_and(|n| n.section == s)).map(|p| i64::from(p.1)).sum()
    }

    /// A requirement on `id` holds (a node without points of its own, the root, always counts).
    fn has(&self, id: u8, need: u8) -> bool {
        self.tree.node(id).is_some_and(|n| n.max == 0) || self.pts(id) >= need.max(1)
    }

    /// The points node `id` may be set to: up to its maximum once one of its links is met,
    /// and down as far as the nodes taken after it still have what they need. Only rules that
    /// hold now are kept, so a save that already breaks one can still be changed.
    pub fn range(&self, id: u8) -> Option<(u8, u8)> {
        if self.locked.is_some() {
            return None;
        }
        let n = self.tree.node(id)?;
        if n.max == 0 {
            return None;
        }
        let cur = self.pts(id);
        let mut lo = 0u8;
        for (oid, op) in self.points.iter().filter(|p| p.0 != id && p.1 > 0) {
            let Some(o) = self.tree.node(*oid) else { continue };
            // A node taken after this one keeps it at its points only when no other link holds it.
            let held_elsewhere = o.reqs.iter().any(|(rid, r)| *rid != id && self.has(*rid, *r));
            for (rid, r) in &o.reqs {
                if *rid == id && cur >= (*r).max(1) && !held_elsewhere {
                    lo = lo.max((*r).max(1));
                }
            }
            if o.section == n.section && o.need > 0 {
                let slack = self.section_total(n.section) - i64::from(*op) - i64::from(o.need);
                if slack >= 0 {
                    lo = lo.max(u8::try_from((i64::from(cur) - slack).max(0)).unwrap_or(u8::MAX));
                }
            }
        }
        let can_take = self.open.contains(&n.section) && (n.reqs.is_empty() || n.reqs.iter().any(|(r, p)| self.has(*r, *p))) && self.section_total(n.section) - i64::from(cur) >= i64::from(n.need);
        let hi = if cur > 0 || can_take { n.max.max(cur) } else { 0 };
        let hi = if self.open.contains(&n.section) { hi } else { cur };
        Some((lo.min(cur), hi))
    }

    /// Edits that give node `id` `v` points (its entry is added or dropped as needed); the
    /// tree's unspent points go down (or up) by the change, never below zero.
    pub fn set(&self, root: &Value, id: u8, v: u8) -> Vec<(String, Value)> {
        let cur = self.pts(id);
        if v == cur {
            return vec![];
        }
        let mut points = self.points.clone();
        match points.iter().position(|p| p.0 == id) {
            Some(i) if v == 0 => {
                points.remove(i);
            }
            Some(i) => points[i].1 = v,
            None => points.push((id, v)),
        }
        let mut out = vec![
            (format!("{}/nodeIDs", self.at), Value::from(points.iter().map(|p| p.0).collect::<Vec<u8>>())),
            (format!("{}/nodePoints", self.at), Value::from(points.iter().map(|p| p.1).collect::<Vec<u8>>())),
        ];
        let un = format!("{}/unspentPoints", self.at);
        if let Some(u) = root.pointer(&un).and_then(Value::as_i64) {
            out.push((un, Value::from((u - (i64::from(v) - i64::from(cur))).max(0))));
        }
        out
    }
}

// ------------------------------------------------------------------ items

pub struct Affix {
    pub id: u16,
    /// As the game shows it (1 to 8).
    pub tier: u8,
    /// Index of the roll byte in the item's data.
    pub roll: usize,
}

pub struct Item {
    /// Index in `savedItems`.
    pub index: usize,
    pub container: i64,
    pub base: u8,
    pub sub: u16,
    pub rarity: Option<u8>,
    pub unique: Option<u16>,
    /// Index of the forging potential byte (normal to rare gear, not idols).
    pub fp: Option<usize>,
    /// Indexes of the roll bytes: implicits, unique rolls, then affixes.
    pub implicits: Vec<usize>,
    pub unique_rolls: Vec<usize>,
    pub affixes: Vec<Affix>,
    /// The data's serialisation version (2 to 6).
    pub version: u8,
}

pub fn byte_ptr(item: usize, k: usize) -> String {
    format!("/savedItems/{item}/data/{k}")
}

/// Reads one item's bytes; `None` when they don't follow a layout this editor knows.
pub fn read_item(index: usize, container: i64, b: &[u8]) -> Option<Item> {
    let version = *b.first()?;
    let o = match version {
        2 => 0,
        3..=5 => 2,
        6 => 4,
        _ => return None,
    };
    let base = *b.get(1 + o)?;
    let mut it = Item { index, container, base, sub: 0, rarity: None, unique: None, fp: None, implicits: vec![], unique_rolls: vec![], affixes: vec![], version };
    if base >= 101 {
        // Affix shards and lost memories keep a two-byte subtype.
        it.sub = match base {
            101 | 105 | 107 => u16::from(*b.get(2 + o)?) << 8 | u16::from(*b.get(3 + o)?),
            _ => u16::from(*b.get(2 + o)?),
        };
        return Some(it);
    }
    it.sub = u16::from(*b.get(2 + o)?);
    let rarity = b.get(3 + o)? & 63;
    if rarity > 9 {
        return None;
    }
    it.rarity = Some(rarity);
    it.implicits = (5 + o..8 + o).collect();
    let affixes = |at: usize, n: usize| -> Option<Vec<Affix>> {
        if b.len() < at + 3 * n {
            return None;
        }
        Some((0..n).map(|i| at + 3 * i).map(|k| Affix { id: u16::from(b[k] & 15) << 8 | u16::from(b[k + 1]), tier: (b[k] >> 4) + 1, roll: k + 2 }).collect())
    };
    if rarity < 7 {
        if !(25..=33).contains(&base) && base < 34 {
            it.fp = Some(8 + o);
        }
        it.affixes = affixes(10 + o, usize::from(b.get(9 + o)? & 63))?;
    } else {
        it.unique = Some(u16::from(*b.get(8 + o)?) << 8 | u16::from(*b.get(9 + o)?));
        it.unique_rolls = (10 + o..18 + o).collect();
        let c = *b.get(18 + o)?;
        let n = if rarity == 9 { c & 7 } else { c >> 5 };
        it.affixes = affixes(19 + o, usize::from(n))?;
    }
    Some(it)
}

/// The items of the save that this editor can read (others are left alone).
pub fn items(root: &Value) -> Vec<Item> {
    let Some(list) = root.pointer("/savedItems").and_then(Value::as_array) else { return vec![] };
    list.iter()
        .enumerate()
        .filter(|(_, e)| e.get("formatVersion").and_then(Value::as_u64) == Some(2))
        .filter_map(|(i, e)| read_item(i, e.get("containerID").and_then(Value::as_i64).unwrap_or(0), &bytes(e.get("data"))?))
        .collect()
}

impl Item {
    pub fn name(&self) -> String {
        let d = data();
        if let Some(n) = self.unique.and_then(|u| d.uniques.get(&u)) {
            return (*n).to_string();
        }
        let base = d.bases.get(&self.base).copied();
        if self.base == 101 {
            return match d.affixes.get(&self.sub) {
                Some(a) => format!("{}: {a}", base.unwrap_or("Affix Shard")),
                None => base.unwrap_or("Affix Shard").to_string(),
            };
        }
        match (d.subs.get(&(self.base, self.sub)), base) {
            (Some(s), _) => (*s).to_string(),
            (None, Some(b)) => b.to_string(),
            (None, None) => format!("#{}", self.base),
        }
    }

    /// Normal, Magic, Rare, Exalted (an affix of tier 6 or more), Unique, Set or Legendary.
    pub fn rarity_name(&self) -> &'static str {
        match self.rarity {
            // Blessings, lenses and the idol altar have no rarity of their own.
            _ if self.base >= 34 => "",
            None => "",
            Some(0) => tx("Normal"),
            Some(1..=6) if self.affixes.iter().any(|a| a.tier >= 6) => tx("Exalted"),
            Some(1 | 2) => tx("Magic"),
            Some(3..=6) => tx("Rare"),
            Some(7) => tx("Unique"),
            Some(8) => tx("Set"),
            _ => tx("Legendary"),
        }
    }

    /// Every roll byte of the item.
    pub fn rolls(&self) -> Vec<usize> {
        self.implicits.iter().chain(&self.unique_rolls).copied().chain(self.affixes.iter().map(|a| a.roll)).collect()
    }
}

pub fn affix_name(id: u16) -> Option<&'static str> {
    data().affixes.get(&id).copied()
}

/// Where the game keeps an item (container ids of the save).
pub fn container_name(c: i64) -> &'static str {
    match c {
        1 => tx("Inventory"),
        2 => tx("Helmet"),
        3 => tx("Body armour"),
        4 => tx("Weapon"),
        5 => tx("Off-hand"),
        6 => tx("Gloves"),
        7 => tx("Belt"),
        8 => tx("Boots"),
        9 => tx("Right ring"),
        10 => tx("Left ring"),
        11 => tx("Amulet"),
        12 => tx("Relic"),
        21 => tx("Stash"),
        29 => tx("Idols"),
        33..=39 | 43..=45 => tx("Blessing"),
        91..=96 => tx("Weaver tree"),
        _ => tx("Other"),
    }
}

/// Is the container a slot the character wears (gear, idols, blessings)?
pub fn equipped(c: i64) -> bool {
    matches!(c, 2..=12 | 29 | 33..=39 | 43..=45 | 91..=96)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn data_has_every_class_tree() {
        for (name, id, _) in CLASSES {
            let t = tree(id).unwrap_or_else(|| panic!("{name}"));
            assert!(t.passive && t.nodes.len() > 90, "{name}");
            assert!((1..=3).all(|m| t.nodes.iter().any(|n| n.section == m)), "{name}");
        }
        assert_eq!(tree("ac-1").unwrap().node(0).unwrap().name, "Bone Aura");
        assert!(data().trees.iter().filter(|t| !t.passive).count() > 100);
        assert!(affix_name(503).is_some());
    }

    #[test]
    fn reads_items_of_each_version() {
        // Version 2 gloves: rare, forging potential 20, four affixes.
        let v2 = [2, 4, 1, 4, 0, 61, 20, 192, 20, 4, 17, 247, 41, 16, 8, 181, 17, 248, 110, 0, 13, 151, 0];
        let it = read_item(0, 6, &v2).unwrap();
        assert_eq!((it.base, it.sub, it.rarity, it.fp), (4, 1, Some(4), Some(8)));
        assert_eq!(it.affixes.iter().map(|a| (a.id, a.tier, v2[a.roll])).collect::<Vec<_>>(), vec![(503, 2, 41), (8, 2, 181), (504, 2, 110), (13, 1, 151)]);
        assert_eq!(it.implicits, vec![5, 6, 7]);
        // Version 2 unique relic: eight unique rolls, no affixes.
        let u = [2, 22, 2, 7, 0, 145, 155, 180, 0, 68, 160, 194, 179, 131, 55, 154, 98, 152, 0];
        let it = read_item(0, 12, &u).unwrap();
        assert_eq!((it.unique, it.unique_rolls.len(), it.affixes.len(), it.fp), (Some(68), 8, 0, None));
        assert_eq!(it.rarity_name(), "Unique");
        // Version 6 helmet with five affixes, the first one sealed at tier 7.
        let v6 = [6, 7, 91, 205, 21, 0, 9, 4, 0, 10, 200, 255, 87, 133, 97, 245, 77, 64, 13, 3, 52, 0, 255, 16, 2, 0, 15, 255, 128];
        let it = read_item(0, 2, &v6).unwrap();
        assert_eq!((it.base, it.sub, it.fp), (0, 9, Some(12)));
        assert_eq!(it.affixes.iter().map(|a| (a.id, a.tier)).collect::<Vec<_>>(), vec![(501, 7), (13, 5), (1024, 4), (2, 2), (4095, 1)]);
        assert_eq!(it.rarity_name(), "Exalted");
        // Version 6 unique ring, its layout as IgorBabayan/le-save-editor (MIT) also reads it.
        let ring = [6, 1, 2, 3, 4, 21, 1, 7, 0, 5, 6, 7, 1, 2, 1, 2, 3, 4, 5, 6, 7, 8, 3];
        let it = read_item(0, 9, &ring).unwrap();
        assert_eq!((it.base, it.sub, it.unique, it.affixes.len()), (21, 1, Some(0x102), 0));
        assert_eq!(it.rolls().iter().map(|&k| ring[k]).collect::<Vec<_>>(), vec![5, 6, 7, 1, 2, 3, 4, 5, 6, 7, 8]);
        // Version 6 legendary with two affixes, the last one a corruption.
        let legendary = [6, 9, 9, 9, 9, 5, 0, 9, 16, 1, 2, 3, 0, 42, 1, 2, 3, 4, 5, 6, 7, 8, 0x82, 16, 5, 9, 32, 6, 10];
        let it = read_item(0, 4, &legendary).unwrap();
        assert_eq!(it.affixes.iter().map(|a| (a.id, a.tier, legendary[a.roll])).collect::<Vec<_>>(), vec![(5, 2, 9), (6, 3, 10)]);
        // Version 5 (two-byte id) normal body armour.
        let v5 = [5, 101, 64, 1, 8, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(read_item(0, 3, &v5).map(|i| (i.base, i.sub, i.affixes.len())), Some((1, 8, 0)));
        // Too short for its affix count, or an unknown version: not read.
        assert!(read_item(0, 2, &v6[..20]).is_none());
        assert!(read_item(0, 2, &[7, 0, 0, 0, 0, 0, 0]).is_none());
    }

    fn save(ids: &[u8], pts: &[u8], unspent: i64) -> Value {
        json!({"characterName": "Player", "currentExp": 0, "characterClass": 3, "chosenMastery": 1, "level": 50, "savedItems": [],
            "characterTreeNodeProgression": [],
            "savedCharacterTree": {"treeID": "", "version": 2, "nodeIDs": ids, "nodePoints": pts, "unspentPoints": unspent, "nodesTaken": null}})
    }

    fn apply(v: &mut Value, edits: Vec<(String, Value)>) {
        for (p, x) in edits {
            *v.pointer_mut(&p).unwrap() = x;
        }
    }

    #[test]
    fn passive_points_keep_the_tree_whole() {
        let t = tree("ac-1").unwrap();
        // Bone Aura (0, base, no needs) and a base node needing 5 points in the base tree.
        let needy = t.nodes.iter().find(|n| n.section == 0 && n.need == 5 && n.reqs.is_empty()).unwrap();
        let mut v = save(&[0], &[4], 10);
        assert!(is_character(&v));
        let a = passives(&v).unwrap();
        assert_eq!(a.range(0), Some((0, 8)));
        // Four points in the base tree are not enough for it.
        assert_eq!(a.range(needy.id), Some((0, 0)));
        let e = a.set(&v, 0, 5);
        apply(&mut v, e);
        let a = passives(&v).unwrap();
        assert_eq!(v.pointer("/savedCharacterTree/unspentPoints"), Some(&json!(9)));
        assert_eq!(a.range(needy.id), Some((0, needy.max)));
        let e = a.set(&v, needy.id, 2);
        apply(&mut v, e);
        let a = passives(&v).unwrap();
        assert_eq!(v.pointer("/savedCharacterTree/nodeIDs"), Some(&json!([0, needy.id])));
        // Bone Aura can't drop below what keeps five points beside the other node.
        assert_eq!(a.range(0), Some((5, 8)));
        // A node of another mastery can't be taken.
        let other = t.nodes.iter().find(|n| n.section == 2 && n.need == 0 && n.reqs.is_empty()).unwrap();
        assert_eq!(a.range(other.id), Some((0, 0)));
        // Taking a node out drops its entry and gives the points back.
        let e = a.set(&v, needy.id, 0);
        apply(&mut v, e);
        assert_eq!(v.pointer("/savedCharacterTree/nodeIDs"), Some(&json!([0])));
        assert_eq!(v.pointer("/savedCharacterTree/unspentPoints"), Some(&json!(9)));
        // Spending more than is unspent leaves it at zero.
        let mut v = save(&[0], &[1], 2);
        let e = passives(&v).unwrap().set(&v, 0, 8);
        apply(&mut v, e);
        assert_eq!(v.pointer("/savedCharacterTree/unspentPoints"), Some(&json!(0)));
    }

    #[test]
    fn one_link_is_enough() {
        // A skill node with two links (to nodes that have points of their own) can be taken with
        // either one, and a link can be dropped while the other still holds it.
        let (t, two) = data()
            .trees
            .iter()
            .filter(|t| !t.passive)
            .find_map(|t| t.nodes.iter().find(|n| n.reqs.len() == 2 && n.reqs.iter().all(|(r, _)| t.node(*r).is_some_and(|x| x.max > 0 && x.reqs.iter().all(|(q, _)| t.node(*q).is_some_and(|y| y.max == 0))))).map(|n| (t, n)))
            .unwrap();
        let ((a, pa), (b, pb)) = (two.reqs[0], two.reqs[1]);
        let al = |points: Vec<(u8, u8)>| Alloc { at: String::new(), tree: t, points, open: vec![0], locked: None };
        let both = al(vec![(a, pa.max(1)), (b, pb.max(1)), (two.id, 1)]);
        assert_eq!(both.range(a).map(|r| r.0), Some(0));
        let one = al(vec![(a, pa.max(1)), (two.id, 1)]);
        assert_eq!(one.range(a).map(|r| r.0), Some(pa.max(1)));
        assert!(al(vec![(b, pb.max(1))]).range(two.id).is_some_and(|r| r.1 == two.max));
        assert_eq!(al(vec![]).range(two.id), Some((0, 0)));
    }

    #[test]
    fn odd_trees_are_read_only() {
        let mut v = save(&[0, 250], &[1, 1], 0);
        assert!(passives(&v).unwrap().locked.is_some());
        v = save(&[0, 0], &[1, 1], 0);
        assert!(passives(&v).unwrap().range(0).is_none());
        v = save(&[0], &[1], 0);
        *v.pointer_mut("/characterTreeNodeProgression").unwrap() = json!(["0"]);
        assert!(passives(&v).unwrap().range(0).is_none());
        v = save(&[0], &[1, 2], 0);
        assert!(passives(&v).is_none());
    }

    /// Public saves: `SAVE_EDITOR_LAST_EPOCH` holds `|`-separated paths.
    #[test]
    #[ignore]
    fn real_saves() {
        use crate::formats::{decode, encode, Content};
        for path in std::env::var("SAVE_EDITOR_LAST_EPOCH").unwrap().split('|') {
            let raw = std::fs::read(path).unwrap();
            let d = decode(&raw);
            let Content::Json { value, layout } = &d.content else { panic!("{path}: not JSON") };
            // The game writes compact JSON; indented files made by other tools are kept as data.
            if !raw[5..].starts_with(b"{\n") && !raw[5..].starts_with(b"{\r") {
                assert_eq!(encode(&d.layers, &d.content).unwrap(), raw, "{path}");
            }
            assert!(is_character(value), "{path}");
            let all = value.pointer("/savedItems").and_then(Value::as_array).map_or(0, Vec::len);
            let its = items(value);
            println!("{path}: {} {:?}, {} of {all} items read, {} skill trees", class(value).unwrap().0, mastery(value), its.len(), skills(value).len());
            assert_eq!(its.len(), all, "{path}");
            for it in &its {
                assert!(!it.name().starts_with('#'), "{path}: item {} base {}", it.index, it.base);
            }
            let p = passives(value).unwrap();
            assert!(p.locked.is_none(), "{path}");
            for (id, _) in &p.points {
                let (lo, hi) = p.range(*id).unwrap();
                assert!(lo <= p.pts(*id) && p.pts(*id) <= hi, "{path}: node {id}");
            }
            // Raise every roll to the top and a passive by one: only those values change.
            let mut v = value.clone();
            for it in &its {
                for k in it.rolls() {
                    *v.pointer_mut(&byte_ptr(it.index, k)).unwrap() = Value::from(255);
                }
            }
            if let Some((id, _)) = p.points.iter().find(|(id, n)| p.range(*id).is_some_and(|r| r.1 > *n)) {
                let e = p.set(value, *id, p.pts(*id) + 1);
                apply(&mut v, e);
            }
            let out = encode(&d.layers, &Content::Json { value: v.clone(), layout: layout.clone() }).unwrap();
            let again = decode(&out);
            let Content::Json { value: back, .. } = &again.content else { panic!() };
            assert_eq!(back, &v, "{path}");
            let back_items = items(back);
            assert_eq!(back_items.len(), its.len());
            for it in &back_items {
                assert!(it.rolls().iter().all(|k| back.pointer(&byte_ptr(it.index, *k)) == Some(&Value::from(255))));
            }
        }
    }
}
