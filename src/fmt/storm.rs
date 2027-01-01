//! Pirates of the Caribbean (2003), Age of Pirates: Caribbean Tales, Age of Pirates 2: City of
//! Abandoned Ships, Sea Dogs: To Each His Own and Caribbean Legend. Their engine saves every variable of the
//! game's scripts: a table of names, then each variable by type. People, ships and places are
//! trees of names with a text each. The first game writes this plain, the later ones pack it with
//! zlib. The picture for the load menu follows and is kept as it is.

use crate::tree::{Backend, TreeDoc};
use flate2::read::ZlibDecoder;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::Read;
use std::ops::Range;
use std::sync::Arc;
use super::bytes::size_at;
use super::zlib::zlib;

pub const PIRATES: &str = "Pirates of the Caribbean save";
pub const TALES: &str = "Age of Pirates: Caribbean Tales save";
pub const ABANDONED: &str = "Age of Pirates 2: City of Abandoned Ships save";
pub const EACH: &str = "Sea Dogs: To Each His Own save";
pub const LEGEND: &str = "Caribbean Legend save";

const PROGRAM: &[u8] = b"\x09PROGRAM\\\0";
/// The version text, then where the picture is, its size, and both sizes of the variables.
const HEAD: usize = 48;
/// The most the variables may unpack to.
const MOST: u64 = 1 << 26;
/// How long the number of a thing is in front of its tree, and in Caribbean Legend.
const THING: usize = 24;
const THING_LATER: usize = 8;
/// Names inside names: the games go about eight deep.
const DEEPEST: usize = 64;
/// The games have some thousand names.
const MOST_NAMES: usize = 1 << 17;

fn packed(d: &[u8]) -> bool {
    (d.starts_with(b"ver ") || d.starts_with(b"ADDON ver ")) && size_at(d, 44).and_then(|n| n.checked_add(HEAD)).is_some_and(|end| size_at(d, 32) == Some(end) && end <= d.len())
}

pub fn looks(d: &[u8]) -> bool {
    let plain = d.get(8..).is_some_and(|x| x.starts_with(PROGRAM)) && size_at(d, 0).zip(size_at(d, 4)).and_then(|(a, b)| a.checked_add(b)) == Some(d.len());
    plain || packed(d)
}

/// A number: one byte, or `FE` and two bytes, or `FF` and four.
fn number(d: &[u8], at: &mut usize) -> Option<usize> {
    let first = *d.get(*at)?;
    *at += 1;
    let size = match first {
        0xFE => 2,
        0xFF => 4,
        n => return Some(n.into()),
    };
    let bytes = d.get(*at..*at + size)?;
    *at += size;
    Some(bytes.iter().rev().fold(0, |n, b| n << 8 | usize::from(*b)))
}

/// A text with its length in front, which counts the zero at the end.
fn text(d: &[u8], at: &mut usize) -> Option<Range<usize>> {
    let len = number(d, at)?;
    let end = at.checked_add(len).filter(|end| *end <= d.len())?;
    let start = std::mem::replace(at, end);
    Some(start..end - usize::from(len > 0))
}

/// The place in the engine's table of names a name is put in.
fn place(name: &[u8]) -> usize {
    let hash = name.iter().fold(0u32, |h, c| {
        let h = (h << 4).wrapping_add(c.to_ascii_lowercase().into());
        let top = h & 0xF000_0000;
        (h ^ (top >> 24)) ^ top
    });
    (hash % 512) as usize
}

/// The names by the numbers the trees use for them: the place in the table, then the turn there.
fn names(d: &[u8], at: &mut usize) -> Option<HashMap<usize, String>> {
    let (mut turns, mut all) = (vec![0; 512], HashMap::new());
    for _ in 0..number(d, at).filter(|n| *n <= MOST_NAMES)? {
        let name = d.get(text(d, at)?).filter(|n| n.len() < 256)?;
        let place = place(name);
        all.insert(place << 16 | turns[place], String::from_utf8_lossy(name).to_ascii_lowercase());
        turns[place] += 1;
    }
    Some(all)
}

/// A name in a tree: where its text and the length in front of it are, and the names below it.
#[derive(Default)]
struct Node {
    at: Range<usize>,
    below: HashMap<String, Node>,
}

fn node(d: &[u8], at: &mut usize, names: &HashMap<usize, String>, depth: usize) -> Option<(usize, Node)> {
    let count = number(d, at).filter(|_| depth < DEEPEST)?;
    let name = number(d, at)?;
    let start = *at;
    text(d, at)?;
    let mut node = Node { at: start..*at, below: HashMap::new() };
    for _ in 0..count {
        let (name, child) = self::node(d, at, names, depth + 1)?;
        if let Some(name) = names.get(&name) {
            if !node.below.contains_key(name) {
                node.below.insert(name.clone(), child);
            }
        }
    }
    Some((name, node))
}

fn skip_node(d: &[u8], at: &mut usize) -> Option<()> {
    let mut left = 1usize;
    while left > 0 {
        left = (left - 1).checked_add(number(d, at)?)?;
        number(d, at)?;
        text(d, at)?;
    }
    Some(())
}

/// Goes over every variable up to the end and returns the player's tree.
fn player(d: &[u8], thing: usize) -> Option<Node> {
    let mut at = 0;
    text(d, &mut at)?;
    let names = names(d, &mut at)?;
    for _ in 0..number(d, &mut at)? {
        text(d, &mut at)?;
    }
    let (mut people, mut main) = (vec![], None);
    for _ in 0..number(d, &mut at)? {
        let name = text(d, &mut at)?;
        let (kind, count) = (size_at(d, at)?, size_at(d, at + 4)?);
        at += 8;
        // Whole numbers and fractions.
        if matches!(kind, 6 | 7) {
            if count > 0 && &d[name] == b"nMainCharacterIndex" && kind == 6 {
                main = size_at(d, at);
            }
            at = count.checked_mul(4).and_then(|n| at.checked_add(n)).filter(|end| *end <= d.len())?;
            continue;
        }
        for _ in 0..count {
            match kind {
                8 => {
                    text(d, &mut at)?;
                }
                // A tree, after the number of the thing it belongs to.
                9 => {
                    at += thing;
                    if &d[name.clone()] == b"Characters" {
                        people.push(at);
                    }
                    skip_node(d, &mut at)?;
                }
                // A link to a variable, or to a name in one.
                10 | 11 => {
                    if number(d, &mut at)? != 0xFFFF_FFFF {
                        number(d, &mut at)?;
                        if kind == 11 {
                            text(d, &mut at)?;
                        }
                    }
                }
                // Other kinds are written with nothing behind them.
                _ => break,
            }
        }
        d.get(..at)?;
    }
    (at == d.len()).then_some(())?;
    Some(node(d, people.get_mut(main?)?, &names, 0)?.1)
}

#[derive(Clone, Copy, Debug)]
struct Kind {
    least: f64,
    most: f64,
    whole: bool,
}

const fn whole(least: u32, most: u32) -> Kind {
    Kind { least: least as f64, most: most as f64, whole: true }
}

const fn real(least: u32, most: u32) -> Kind {
    Kind { least: least as f64, most: most as f64, whole: false }
}

const MANY: Kind = whole(0, i32::MAX as u32);
const POINTS: Kind = whole(0, i32::MAX as u32);
const SHARE: Kind = real(0, 100);

const CAPTAIN: [(&str, &str, Kind); 15] = [
    ("Money", "money", MANY),
    ("Doubloons", "dublon", MANY),
    ("Level", "rank", whole(1, i32::MAX as u32)),
    ("Experience", "experience", MANY),
    ("Reputation", "reputation", real(1, 90)),
    ("Fame", "reputation/fame", SHARE),
    ("Nobility", "reputation/nobility", SHARE),
    ("Authority", "reputation/authority", SHARE),
    ("Health", "chr_ai/hp", real(1, i32::MAX as u32)),
    // Health stays at or below this.
    ("Max health", "chr_ai/hp_max", real(1, i32::MAX as u32)),
    ("Skill points", "skill/freeskill", POINTS),
    ("Attribute points", "skill/freespecial", POINTS),
    ("Ability points", "perks/freepoints", POINTS),
    ("Personal ability points", "perks/freepoints_self", POINTS),
    ("Ship ability points", "perks/freepoints_ship", POINTS),
];

const SKILLS: [(&str, &str); 20] = [
    ("Leadership", "leadership"),
    ("Light weapons", "fencinglight"),
    ("Light weapons", "fencingl"),
    ("Medium weapons", "fencings"),
    ("Heavy weapons", "fencingheavy"),
    ("Heavy weapons", "fencingh"),
    ("Pistols", "pistol"),
    ("Pistols", "gun"),
    ("Luck", "fortune"),
    ("Commerce", "commerce"),
    ("Accuracy", "accuracy"),
    ("Cannons", "cannons"),
    ("Sailing", "sailing"),
    ("Repair", "repair"),
    ("Grappling", "grappling"),
    ("Defense", "defence"),
    ("Stealth", "sneak"),
    ("Fencing", "fencing"),
    ("Medium weapons", "fencing"),
    ("Luck", "sneak"),
];

const ATTRIBUTES: [(&str, &str); 7] =
    [("Strength", "strength"), ("Perception", "perception"), ("Endurance", "endurance"), ("Charisma", "charisma"), ("Intellect", "intellect"), ("Agility", "agility"), ("Luck", "luck")];

const SHIP: [(&str, &str, Kind); 7] = [
    ("Hull", "ship/hp", real(1, i32::MAX as u32)),
    ("Sails", "ship/sp", SHARE),
    ("Crew", "ship/crew/quantity", whole(0, i32::MAX as u32)),
    ("Crew morale", "ship/crew/morale", SHARE),
    ("Sailors' experience", "ship/crew/exp/sailors", SHARE),
    ("Cannoneers' experience", "ship/crew/exp/cannoners", SHARE),
    ("Soldiers' experience", "ship/crew/exp/soldiers", SHARE),
];

const CARGO: [(&str, &str); 36] = [
    ("Cannonballs", "balls"),
    ("Grapeshot", "grapes"),
    ("Chain shot", "knippels"),
    ("Bombs", "bombs"),
    ("Gunpowder", "powder"),
    ("Weapons", "weapon"),
    ("Food", "food"),
    ("Medicine", "medicament"),
    ("Sailcloth", "sailcloth"),
    ("Planks", "planks"),
    ("Bricks", "brick"),
    ("Ropes", "ropes"),
    ("Ship silk", "shipsilk"),
    ("Chocolate", "chocolate"),
    ("Coffee", "coffee"),
    ("Tobacco", "tobacco"),
    ("Sugar", "sugar"),
    ("Wheat", "wheat"),
    ("Wine", "wine"),
    ("Rum", "rum"),
    ("Ale", "ale"),
    ("Cotton", "cotton"),
    ("Linen", "linen"),
    ("Leather", "leather"),
    ("Silk", "silk"),
    ("Clothes", "clothes"),
    ("Ebony", "ebony"),
    ("Mahogany", "mahogany"),
    ("Sandalwood", "sandal"),
    ("Cinnamon", "cinnamon"),
    ("Copra", "copra"),
    ("Paprika", "paprika"),
    ("Fruit", "fruits"),
    ("Resin", "oil"),
    ("Gold", "gold"),
    ("Silver", "silver"),
];

const ITEMS: [(&str, &str); 10] = [
    ("Healing potions", "potion1"),
    ("Elixirs", "potion2"),
    ("Antidotes", "potion3"),
    ("Mixtures", "potion4"),
    ("Bottles of rum", "potionrum"),
    ("Bullets", "bullet"),
    ("Gunpowder", "gunpowder"),
    ("Grapeshot", "grapeshot"),
    ("Paper cartridges", "cartridge"),
    ("Bottles of wine", "potionwine"),
];

#[derive(Clone, Debug)]
struct Storm {
    file: Arc<Vec<u8>>,
    vars: Arc<Vec<u8>>,
    /// Every copy of a value with the length in front, and what may go there.
    places: Vec<(Vec<Range<usize>>, Kind)>,
    /// The sails with holes, if there are any.
    torn: Option<Torn>,
}

/// The engine works the state of the sails out again from the holes of each sail, so on a ship
/// with holes the value alone does not last: it can only go to 100, with the holes taken out.
#[derive(Clone, Debug)]
struct Torn {
    /// Which value the sails are, and what it was.
    leaf: usize,
    was: f64,
    /// The holes of each torn sail and their count.
    holes: Vec<Range<usize>>,
}

impl Backend for Storm {
    /// To seven places, as it is written.
    fn normalize(&self, _leaf: usize, v: Value) -> Value {
        match v.as_f64() {
            Some(f) if v.is_f64() && f.is_finite() => format!("{f:.7}").parse().map_or(v, plain),
            _ => v,
        }
    }

    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok((*self.file).clone());
        }
        let mut todo = vec![];
        for (i, v) in changes {
            for at in &self.places[*i].0 {
                // Fractions are written with seven digits, as the game does.
                let point = self.vars[at.clone()].contains(&b'.');
                let new = match v.as_i64() {
                    Some(n) if !point => n.to_string(),
                    _ => format!("{:.7}", v.as_f64().ok_or(problem!(Number))?),
                };
                todo.push((at.clone(), new));
            }
            if let Some(torn) = self.torn.as_ref().filter(|t| t.leaf == *i && v.as_f64() == Some(100.0)) {
                todo.extend(torn.holes.iter().map(|at| (at.clone(), "0".to_string())));
            }
        }
        // From the back, so the places in front stay where they are.
        todo.sort_by_key(|(at, _)| std::cmp::Reverse(at.start));
        let mut vars = (*self.vars).clone();
        for (at, new) in todo {
            vars.splice(at, [&[new.len() as u8 + 1], new.as_bytes(), &[0]].concat());
        }
        let too_big = |_| "The save is too big";
        if !packed(&self.file) {
            let picture = size_at(&self.file, 0).ok_or(problem!(CutOff))?;
            let at = u32::try_from(8 + vars.len()).map_err(too_big)?;
            return Ok([&at.to_le_bytes(), &self.file[4..8], &vars, &self.file[picture..]].concat());
        }
        let picture = size_at(&self.file, 32).ok_or(problem!(CutOff))?;
        let small = zlib(&vars, 9);
        let at = u32::try_from(HEAD + small.len()).map_err(too_big)?;
        let sizes = [u32::try_from(vars.len()).map_err(too_big)?.to_le_bytes(), (at - HEAD as u32).to_le_bytes()].concat();
        Ok([&self.file[..32], &at.to_le_bytes(), &self.file[36..40], &sizes, &small, &self.file[picture..]].concat())
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let k = self.places[leaf].1;
        if self.torn.as_ref().is_some_and(|t| t.leaf == leaf && v.as_f64().is_some_and(|n| n != 100.0 && n != t.was)) {
            return Err("the sails have holes, so this can only be set to 100, which mends them".into());
        }
        match v.as_f64() {
            Some(n) if (k.least..=k.most).contains(&n) && (!k.whole || v.as_i64().is_some()) => Ok(()),
            _ => Err(format!("this must be a number from {} to {}", k.least, k.most)),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

#[derive(Default)]
struct Shown {
    view: Map<String, Value>,
    editable: HashMap<String, usize>,
    places: Vec<(Vec<Range<usize>>, Kind)>,
}

/// Where the holes of the torn sails are written, under `ship/sails/<mast>/<sail>`.
fn holes(d: &[u8], you: &Node) -> Vec<Range<usize>> {
    let Some(sails) = find(you, "ship/sails") else { return vec![] };
    sails
        .below
        .values()
        .flat_map(|mast| mast.below.values())
        .filter(|sail| sail.below.get("hd").and_then(|n| read(d, n)).is_some_and(|v| v.as_i64() != Some(0)))
        .flat_map(|sail| ["hd", "hc"].iter().filter_map(|name| sail.below.get(*name)))
        .map(|n| n.at.clone())
        .collect()
}

fn find<'a>(root: &'a Node, path: &str) -> Option<&'a Node> {
    path.split('/').try_fold(root, |n, name| n.below.get(name))
}

/// The number in a tree's text.
fn read(d: &[u8], node: &Node) -> Option<Value> {
    let mut at = node.at.start;
    let s = std::str::from_utf8(&d[text(d, &mut at)?]).ok()?;
    if let Ok(n) = s.parse::<i64>() {
        return (n.to_string() == s).then(|| n.into());
    }
    s.parse::<f64>().ok().filter(|n| n.is_finite()).map(plain)
}

/// 60.0000000 is shown as 60.
fn plain(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 1e15 { json!(n as i64) } else { json!(n) }
}

impl Shown {
    fn put(&mut self, d: &[u8], group: &str, label: &str, nodes: &[&Node], kind: Kind) {
        let Some(v) = nodes.first().and_then(|n| read(d, n)) else { return };
        if kind.whole && !v.is_i64() || nodes.iter().any(|n| read(d, n).as_ref() != Some(&v)) {
            return;
        }
        let Some(map) = self.view.entry(group).or_insert_with(|| json!({})).as_object_mut() else { return };
        if map.contains_key(label) {
            return;
        }
        map.insert(label.into(), v);
        self.editable.insert(format!("/{group}/{label}"), self.places.len());
        self.places.push((nodes.iter().map(|n| n.at.clone()).collect(), kind));
    }
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if !packed(d) {
        return Some(d.get(8..size_at(d, 0)?)?.to_vec());
    }
    let mut vars = vec![];
    ZlibDecoder::new(&d[HEAD..size_at(d, 32)?]).take(MOST).read_to_end(&mut vars).ok()?;
    (Some(vars.len()) == size_at(d, 40)).then_some(vars)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let vars = unpack(d).ok_or(problem!(Unpack, "the save can't be unpacked"))?;
    let older = player(&vars, THING);
    let legend = older.is_none();
    let you = older.or_else(|| player(&vars, THING_LATER)).ok_or(problem!(Damaged, "the variables of the save can't be read"))?;
    let kind = match () {
        () if legend => LEGEND,
        () if !packed(d) => PIRATES,
        () if find(&you, "skill/fencinglight").is_some() => ABANDONED,
        () if find(&you, "skill/fencingl").is_some() => EACH,
        () => TALES,
    };
    let late = kind == ABANDONED || kind == EACH || kind == LEGEND;
    // The first game's scripts keep reputation at 89 and crew morale at 99 or less.
    let top = |path: &str, k: Kind| match path {
        "reputation" if kind == PIRATES => real(1, 89),
        "ship/crew/morale" if kind == PIRATES => real(0, 99),
        _ => k,
    };
    let mut shown = Shown::default();
    for (label, path, limits) in CAPTAIN {
        // The later games count the way to the next level in `rank_exp` and leave `experience` at 0.
        let path = if path == "experience" && find(&you, "rank_exp").is_some() { "rank_exp" } else { path };
        let Some(node) = find(&you, path) else { continue };
        // The later games keep this number at 0 and never read it: a level there comes from skills gained.
        if late && path == "experience" {
            continue;
        }
        // Doubloons are counted once more with the items.
        let also = (path == "dublon").then(|| find(&you, "items/gold_dublon")).flatten();
        let split = path == "perks/freepoints" && find(&you, "perks/freepoints_self").is_some();
        if !split {
            shown.put(&vars, "Captain", label, &[Some(node), also].into_iter().flatten().collect::<Vec<_>>(), top(path, limits));
        }
    }
    for (label, name) in SKILLS {
        // The later games split fencing in three and have stealth and luck as two skills.
        let other = matches!((label, name), ("Fencing", _) | ("Luck", "sneak"));
        let later = matches!((label, name), ("Medium weapons", "fencing") | ("Stealth", _));
        if let Some(node) = find(&you, &format!("skill/{name}")).filter(|_| if late { !other } else { !later }) {
            shown.put(&vars, "Skills", label, &[node], whole(1, if late { 100 } else { 10 }));
        }
    }
    for (label, name) in ATTRIBUTES {
        if let Some(node) = find(&you, &format!("special/{name}")) {
            shown.put(&vars, "Attributes", label, &[node], whole(1, 10));
        }
    }
    for (label, path, limits) in SHIP {
        if let Some(node) = find(&you, path) {
            shown.put(&vars, "Ship", label, &[node], top(path, limits));
        }
    }
    for (group, folder, all) in [("Cargo", "ship/cargo/goods", &CARGO[..]), ("Items", "items", &ITEMS[..])] {
        for (label, name) in all {
            if let Some(node) = find(&you, &format!("{folder}/{name}")) {
                shown.put(&vars, group, label, &[node], whole(0, 1_000_000));
            }
        }
    }
    if shown.places.is_empty() {
        return Err(problem!(Nothing, "nothing in this save can be changed").into());
    }
    let torn = shown.editable.get("/Ship/Sails").and_then(|&leaf| {
        let holes = holes(&vars, &you);
        let was = shown.view.get("Ship")?.get("Sails")?.as_f64()?;
        (!holes.is_empty()).then_some(Torn { leaf, was, holes })
    });
    let backend = Storm { file: Arc::new(d.to_vec()), vars: Arc::new(vars), places: shown.places, torn };
    Ok(TreeDoc::new(shown.view.into(), shown.editable, kind, Box::new(backend)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_text(out: &mut Vec<u8>, s: &str) {
        out.push(s.len() as u8 + 1);
        out.extend_from_slice(s.as_bytes());
        out.push(0);
    }

    fn put_node(out: &mut Vec<u8>, all: &[&str], name: &str, text: &str, below: &[Vec<u8>]) {
        let nth = all.iter().take_while(|n| **n != name).filter(|n| place(n.as_bytes()) == place(name.as_bytes())).count();
        out.push(below.len() as u8);
        out.push(0xFF);
        out.extend_from_slice(&((place(name.as_bytes()) << 16 | nth) as u32).to_le_bytes());
        put_text(out, text);
        out.extend(below.concat());
    }

    /// Two people, the second one the player, and one variable of each other kind.
    fn vars(thing: usize) -> Vec<u8> {
        const ALL: [&str; 9] = ["Money", "skill", "fencing", "leadership", "ship", "hp", "cargo", "goods", "Rum"];
        let one = |name: &str, text: &str, below: &[Vec<u8>]| {
            let mut out = vec![];
            put_node(&mut out, &ALL, name, text, below);
            out
        };
        let mut d = PROGRAM.to_vec();
        d.push(ALL.len() as u8);
        ALL.iter().for_each(|n| put_text(&mut d, n));
        d.push(1);
        put_text(&mut d, "seadogs.c");
        let mut list = vec![];
        let mut var = |name: &str, kind: u32, count: u32, body: &[u8]| {
            put_text(&mut list, name);
            list.extend([kind.to_le_bytes(), count.to_le_bytes()].concat());
            list.extend_from_slice(body);
        };
        let people = |money: &str| {
            let skill = one("skill", "", &[one("fencing", "10", &[]), one("leadership", "3", &[])]);
            let ship = one("ship", "", &[one("hp", "585.6000977", &[]), one("cargo", "", &[one("goods", "", &[one("Rum", "7", &[])])])]);
            [&[0; THING][..thing], &one("Money", "", &[one("Money", money, &[]), skill, ship])].concat()
        };
        var("speed", 7, 2, &[0; 8]);
        var("Characters", 9, 2, &[people("5"), people("120")].concat());
        var("link", 11, 2, b"\xFF\xFF\xFF\xFF\xFF\x01\x02\x03ab\0");
        var("other", 10, 1, &[1, 1]);
        var("odd", 27, 1, &[]);
        var("nMainCharacterIndex", 6, 1, &1u32.to_le_bytes());
        d.push(6);
        d.extend(list);
        d
    }

    fn check(d: &[u8], kind: &str) {
        assert!(looks(d));
        let mut doc = parse(d).unwrap();
        assert_eq!(doc.kind_name, kind);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view, json!({"Captain": {"Money": 120}, "Skills": {"Leadership": 3, "Fencing": 10}, "Ship": {"Hull": 585.6000977}, "Cargo": {"Rum": 7}}));
        doc.set("/Captain/Money", 2_000_000_000.into()).unwrap();
        doc.set("/Ship/Hull", 900.into()).unwrap();
        doc.set("/Cargo/Rum", 55.into()).unwrap();
        assert!(doc.set("/Skills/Fencing", 11.into()).is_err());
        assert!(doc.set("/Cargo/Rum", json!(1.5)).is_err());
        let new = doc.to_bytes().unwrap();
        assert!(looks(&new));
        assert!(new.ends_with(b"picture"));
        let again = parse(&new).unwrap();
        assert_eq!(again.view["Captain"]["Money"], 2_000_000_000);
        assert_eq!(again.view["Ship"]["Hull"], 900);
        assert_eq!(again.view["Cargo"]["Rum"], 55);
        let vars = unpack(&new).unwrap();
        assert_eq!(memchr::memmem::find_iter(&vars, b"\x04900\0").count() + memchr::memmem::find_iter(&vars, b"\x0C900.0000000\0").count(), 1);
        for end in 0..d.len() {
            let _ = looks(&d[..end]) && parse(&d[..end]).is_ok();
        }
    }

    #[test]
    fn plain_and_packed_saves() {
        let vars = vars(THING);
        let plain = [&(8 + vars.len() as u32).to_le_bytes()[..], &7u32.to_le_bytes(), &vars, b"picture"].concat();
        check(&plain, PIRATES);
        let small = zlib(&vars, 9);
        let head = [&b"ver 1.0.7\0"[..], &[0xCC; 22]].concat();
        let sizes = [48 + small.len() as u32, 65590, vars.len() as u32, small.len() as u32].map(u32::to_le_bytes).concat();
        check(&[&head, &sizes, &small, &b"picture"[..]].concat(), TALES);
    }

    #[test]
    fn the_first_game_stops_reputation_at_89() {
        const ALL: [&str; 2] = ["reputation", "x"];
        let one = |name: &str, text: &str, below: &[Vec<u8>]| {
            let mut out = vec![];
            put_node(&mut out, &ALL, name, text, below);
            out
        };
        let mut d = PROGRAM.to_vec();
        d.push(ALL.len() as u8);
        ALL.iter().for_each(|n| put_text(&mut d, n));
        d.push(0);
        d.push(2);
        put_text(&mut d, "Characters");
        d.extend([9u32.to_le_bytes(), 1u32.to_le_bytes()].concat());
        d.extend([&[0; THING][..], &one("x", "", &[one("reputation", "73", &[])])].concat());
        put_text(&mut d, "nMainCharacterIndex");
        d.extend([6u32.to_le_bytes(), 1u32.to_le_bytes(), 0u32.to_le_bytes()].concat());
        let file = [&(8 + d.len() as u32).to_le_bytes()[..], &7u32.to_le_bytes(), &d, b"picture"].concat();
        let mut doc = parse(&file).unwrap();
        assert!(doc.set("/Captain/Reputation", 90.into()).is_err());
        doc.set("/Captain/Reputation", 89.into()).unwrap();
    }

    #[test]
    fn torn_sails_can_only_be_mended_whole() {
        const ALL: [&str; 7] = ["ship", "sp", "sails", "mast", "0", "hc", "hd"];
        let one = |name: &str, text: &str, below: &[Vec<u8>]| {
            let mut out = vec![];
            put_node(&mut out, &ALL, name, text, below);
            out
        };
        let mut d = PROGRAM.to_vec();
        d.push(ALL.len() as u8);
        ALL.iter().for_each(|n| put_text(&mut d, n));
        d.push(0);
        let sail = one("0", "", &[one("hc", "3", &[]), one("hd", "296", &[])]);
        let ship = one("ship", "", &[one("sp", "48.0000000", &[]), one("sails", "24", &[one("mast", "", &[sail])])]);
        d.push(2);
        put_text(&mut d, "Characters");
        d.extend([9u32.to_le_bytes(), 1u32.to_le_bytes()].concat());
        d.extend([&[0; THING][..], &one("ship", "", &[ship])].concat());
        put_text(&mut d, "nMainCharacterIndex");
        d.extend([6u32.to_le_bytes(), 1u32.to_le_bytes(), 0u32.to_le_bytes()].concat());
        let file = [&(8 + d.len() as u32).to_le_bytes()[..], &7u32.to_le_bytes(), &d, b"picture"].concat();
        let mut doc = parse(&file).unwrap();
        assert!(doc.set("/Ship/Sails", 80.into()).is_err());
        doc.set("/Ship/Sails", 100.into()).unwrap();
        let new = unpack(&doc.to_bytes().unwrap()).unwrap();
        let you = player(&new, THING).unwrap();
        for (path, want) in [("ship/sp", 100), ("ship/sails/mast/0/hd", 0), ("ship/sails/mast/0/hc", 0)] {
            assert_eq!(read(&new, find(&you, path).unwrap()), Some(want.into()), "{path}");
        }
    }

    #[test]
    fn caribbean_legend_has_shorter_numbers_of_things() {
        let vars = vars(THING_LATER);
        let small = zlib(&vars, 9);
        let head = [&b"ver 1.7.3\0"[..], &[0xCC; 22]].concat();
        let sizes = [48 + small.len() as u32, 65590, vars.len() as u32, small.len() as u32].map(u32::to_le_bytes).concat();
        let d = [&head, &sizes, &small, &b"picture"[..]].concat();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, LEGEND);
        assert_eq!(doc.view["Captain"]["Money"], 120);
        doc.set("/Captain/Money", 7.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Captain"]["Money"], 7);
    }

    #[test]
    fn a_huge_count_ends_at_once() {
        let mut d = PROGRAM.to_vec();
        d.extend(b"\0\0\x01\x02x\0");
        d.extend([6u32.to_le_bytes(), u32::MAX.to_le_bytes()].concat());
        assert!(player(&d, THING).is_none());
    }

    #[test]
    fn the_variables_can_be_cut_anywhere() {
        let vars = vars(THING);
        for end in 0..vars.len() {
            assert!(player(&vars[..end], THING).is_none());
        }
    }

    #[test]
    fn fractions_are_shown_as_they_are_written() {
        let storm = Storm { file: Default::default(), vars: Default::default(), places: vec![], torn: None };
        assert_eq!(storm.normalize(0, json!(19.27947615)), json!(19.2794762));
        assert_eq!(storm.normalize(0, json!(60.00000001)), json!(60));
        assert_eq!(storm.normalize(0, json!(7)), json!(7));
    }
}
