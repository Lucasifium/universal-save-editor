//! Saves of Gunfire Games' Unreal games: Darksiders III (`save_N.sav`) and Remnant: From the Ashes
//! (`profile.sav`), and Alone in the Dark (2024, `save_N.sav`). A file is one archive behind a
//! CRC-32 of everything after it: a list of objects, then the table with their names and classes, then the table with every property name, which
//! properties point into with two bytes. The player's own part is a smaller archive inside a
//! property of the outer one. Every value here keeps its size, so nothing moves.

use super::bytes::size16_at;
use super::fields::{Builder, Checksum, Kind};
use super::uprops::{spaced, text, u32_at};
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};
use std::rc::Rc;

pub mod remnant2;

pub const DARKSIDERS: &str = "Darksiders III save";
pub const REMNANT: &str = "Remnant: From the Ashes save";
pub const ALONE: &str = "Alone in the Dark save";

const DARKSIDERS_CLASS: &str = "/Game/_Core/Blueprints/Base/BP_DS3SaveSlot.BP_DS3SaveSlot_C";
const REMNANT_CLASS: &str = "/Game/_Core/Blueprints/Base/BP_RemnantSaveGameProfile.BP_RemnantSaveGameProfile_C";
const ALONE_CLASS: &str = "/Script/ObsidianFox.OFSaveGameWorld";

struct Prop<'a> {
    name: &'a str,
    ty: &'a str,
    /// The struct's type, or what an array holds.
    of: &'a str,
    at: usize,
    end: usize,
}

type Props<'a> = Vec<Prop<'a>>;

/// An object's own values, and those of its components by name.
struct Object<'a> {
    id: usize,
    props: Props<'a>,
    parts: Vec<(String, Props<'a>)>,
}

struct Archive<'a> {
    d: &'a [u8],
    names: Vec<Rc<str>>,
    /// Class paths, or the names of the objects made while playing.
    classes: Vec<Rc<str>>,
}

/// An offset of eight bytes, counted from `base`.
fn offset(d: &[u8], at: usize, base: isize) -> Option<usize> {
    (u32_at(d, at + 4)? == 0).then_some(())?;
    u32_at(d, at)?.checked_add_signed(base).filter(|&o| o < d.len())
}

/// The parts that hold a list of named numbers and not properties.
const VARIABLES: [&str; 6] = ["GlobalVariables", "Variables", "Variable", "PersistenceKeys", "PersistanceKeys1", "PersistenceKeys1"];

fn get<'a, 'b>(list: &'b [Prop<'a>], name: &str, ty: &str) -> Option<&'b Prop<'a>> {
    list.iter().find(|p| p.name == name && p.ty == ty)
}

impl<'a> Archive<'a> {
    /// Reads the tables of the archive whose two offsets stand at `at` and are counted from
    /// `base`. `first` is the class of the first object, for files that keep it at their start.
    fn new(d: &'a [u8], at: usize, base: isize, first: Option<&str>) -> Option<Self> {
        let mut names = vec![];
        let mut p = offset(d, at, base)?;
        let n = u32_at(d, p)?;
        p += 4;
        for _ in 0..n {
            let (name, next) = text(d, p)?;
            names.push(name.into());
            p = next;
        }
        let mut out = Self { d, names, classes: vec![] };
        let mut p = offset(d, at + 12, base)?;
        let n = u32_at(d, p)?;
        p += 4;
        let mut classes = vec![];
        for i in 0..n {
            let loaded = *d.get(p)?;
            if let Some(class) = first.filter(|_| i == 0 && loaded != 0) {
                classes.push(class.into());
                p += 1;
                continue;
            }
            let (path, mut next) = text(d, p + 1)?;
            let mut path: Rc<str> = path.into();
            if loaded == 0 {
                let (_, at) = out.name(next)?;
                if path.is_empty() {
                    path = out.names[size16_at(d, next)? & 0x7FFF].clone();
                }
                next = at + 4;
            }
            classes.push(path);
            p = next;
        }
        out.classes = classes;
        Some(out)
    }

    /// A name: its place in the table, and a number after it when the top bit is set.
    fn name(&self, at: usize) -> Option<(&str, usize)> {
        let i = size16_at(self.d, at)?;
        Some((self.names.get(i & 0x7FFF)?, at + if i & 0x8000 == 0 { 2 } else { 6 }))
    }

    fn props(&self, mut at: usize) -> Option<(Props<'_>, usize)> {
        let mut out = vec![];
        loop {
            let (name, next) = self.name(at)?;
            if name == "None" {
                return Some((out, next));
            }
            let (ty, next) = self.name(next)?;
            let size = u32_at(self.d, next)?;
            let next = next + 8;
            let (of, next) = match ty {
                "ArrayProperty" | "ByteProperty" | "EnumProperty" | "SetProperty" => self.name(next)?,
                "StructProperty" => self.name(next).map(|(of, n)| (of, n + 16))?,
                "MapProperty" => ("", self.name(self.name(next)?.1)?.1),
                "BoolProperty" => ("", next + 1),
                _ => ("", next),
            };
            let from = next + 1;
            let end = from.checked_add(size).filter(|&e| self.d.get(next) == Some(&0) && e <= self.d.len())?;
            out.push(Prop { name, ty, of, at: from, end });
            at = end;
        }
    }

    /// The property lists of an array of structs.
    fn rows(&self, p: &Prop) -> Option<Vec<Props<'_>>> {
        let mut at = self.name(self.name(p.at + 4)?.1)?.1 + 8;
        at = self.name(at)?.1 + 17;
        let mut out = vec![];
        for _ in 0..u32_at(self.d, p.at)? {
            let (row, next) = self.props(at)?;
            (next <= p.end).then(|| out.push(row))?;
            at = next;
        }
        Some(out)
    }

    /// Every object from `at` on.
    fn objects(&self, mut at: usize, end: usize) -> Option<Vec<Object<'_>>> {
        let d = self.d;
        let mut out = vec![];
        while at < end {
            let (id, size) = (u32_at(d, at)?, u32_at(d, at + 4)?);
            at += 8;
            let props = if size == 0 { vec![] } else { self.props(at)?.0 };
            at = at.checked_add(size)?;
            let mut parts = vec![];
            let with_parts = *d.get(at)? != 0;
            at += 1;
            if with_parts {
                let n = u32_at(d, at)?;
                at += 4;
                for _ in 0..n {
                    let (name, next) = text(d, at)?;
                    let size = u32_at(d, next)?;
                    // The list ends the component, but for four empty bytes.
                    let list = if size == 0 || VARIABLES.contains(&name.as_str()) { vec![] } else { self.props(next + 4)?.0 };
                    parts.push((name, list));
                    at = (next + 4).checked_add(size)?;
                }
            }
            out.push(Object { id, props, parts });
        }
        Some(out)
    }

    fn int(&self, list: &[Prop], name: &str) -> Option<(usize, i64)> {
        let p = get(list, name, "IntProperty").filter(|p| p.end - p.at == 4)?;
        Some((p.at, i64::from(u32_at(self.d, p.at)? as u32 as i32)))
    }

    /// The class of the object a property points at, or that object's number.
    fn class(&self, list: &[Prop], name: &str) -> Option<(usize, &str)> {
        let id = u32_at(self.d, get(list, name, "ObjectProperty")?.at)?;
        Some((id, self.classes.get(id)?))
    }
}

/// The class a save is made from, and where its two offsets start.
fn class(d: &[u8]) -> Option<(String, usize)> {
    (u32_at(d, 4)? == d.len()).then(|| text(d, 0x14))?
}

pub fn looks(d: &[u8]) -> bool {
    class(d).is_some_and(|(c, _)| c == DARKSIDERS_CLASS || c == REMNANT_CLASS || c == ALONE_CLASS)
}

fn seal(d: &mut [u8]) {
    let sum = crc(d);
    d[..4].copy_from_slice(&sum.to_le_bytes());
}

fn crc(d: &[u8]) -> u32 {
    !super::crc32_raw(!0, &d[4..])
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (class, at) = class(d).filter(|_| looks(d)).ok_or("not a Darksiders III, Remnant or Alone in the Dark save")?;
    if u32_at(d, 0) != Some(crc(d) as usize) {
        return Err("the checksum of this save is wrong; it may be damaged".into());
    }
    let made = match class.as_str() {
        REMNANT_CLASS => remnant(d, at),
        ALONE_CLASS => alone(d, at),
        _ => darksiders(d, at),
    };
    made.ok_or_else(|| "this save could not be read".into())
}

/// The archive a file is, with its objects read by `then`.
fn whole<T>(d: &[u8], at: usize, then: impl FnOnce(&Archive, &[Object]) -> Option<T>) -> Option<T> {
    let a = Archive::new(d, at, 0, None)?;
    let objects = a.objects(at + 20, offset(d, at + 12, 0)?)?;
    then(&a, &objects)
}

/// The archive inside a property, which starts at `base` with its version.
fn nested<T>(d: &[u8], base: usize, then: impl FnOnce(&Archive, &[Object]) -> Option<T>) -> Option<T> {
    nested_at(d, base, 4, then)
}

/// Like `nested`, for an archive whose offsets start `head` bytes in.
fn nested_at<T>(d: &[u8], base: usize, head: usize, then: impl FnOnce(&Archive, &[Object]) -> Option<T>) -> Option<T> {
    let a = Archive::new(d, base + head, base as isize, None)?;
    let objects = a.objects(base + head + 20, offset(d, base + head + 12, base as isize)?)?;
    then(&a, &objects)
}

fn add(used: &mut Map<String, Value>, name: &str) -> String {
    let key = unique_key(used, name);
    used.insert(key.clone(), Value::Null);
    key
}

/// The last part of a class path: "/Game/Items/Item_Health.Item_Health_C" gives "Item_Health".
fn short(path: &str) -> &str {
    let id = path.rsplit(['.', '/']).next().unwrap_or(path);
    id.strip_suffix("_C").unwrap_or(id)
}

fn part<'a, 'b>(o: &'b Object<'a>, name: &str) -> Option<&'b Props<'a>> {
    o.parts.iter().find(|(n, _)| n == name).map(|(_, p)| p)
}

fn play_time(a: &Archive, root: &[Prop]) -> Option<String> {
    let p = get(root, "TimePlayed", "FloatProperty").filter(|p| p.end - p.at == 4)?;
    let s = f32::from_le_bytes(a.d[p.at..p.end].try_into().ok()?);
    (0.0..1e9).contains(&s).then(|| format!("{}:{:02}", s as u64 / 3600, s as u64 / 60 % 60))
}

/// What a player carries: each item's class path, and the values kept with it.
fn items<'a, 'b>(a: &'b Archive<'a>, objects: &'b [Object<'b>]) -> Option<Vec<(&'b str, &'b [Prop<'b>])>> {
    let bag = part(objects.first()?, "Inventory")?;
    let mut out = vec![];
    for item in a.rows(get(bag, "Items", "ArrayProperty")?)? {
        let Some((_, path)) = a.class(&item, "ItemBP") else { continue };
        let at = u32_at(a.d, get(&item, "InstanceData", "ObjectProperty")?.at)?;
        out.push((path, objects.iter().find(|o| o.id == at).map_or(&[][..], |o| &o.props)));
    }
    Some(out)
}

// ---- Darksiders III ----

const ATTRIBUTES: [(&str, &str); 5] = [("HealthAttrib", "Health"), ("StaminaAttrib", "Stamina"), ("Strength", "Strength"), ("Arcane", "Arcane"), ("WrathAttrib", "Wrath")];
/// Fury stops at level 100, and each level gives a point.
const MOST_ATTRIBUTE: i64 = 100;
const MOST_SOULS: i64 = 9_999_999;
/// The highest weapon level and the largest count in a public save.
const MOST_WEAPON: i64 = 13;
const MOST_ITEM: i64 = 35;
const DARKSIDERS_NAMES: [(&str, &str); 9] = [
    ("Item_AdamantineShard_Small", "Adamantine sliver"),
    ("Item_AdamantineShard", "Adamantine fragment"),
    ("Item_AdamantineShard_Large", "Adamantine piece"),
    ("Item_AdamantineShard_Pure", "Adamantine chunk"),
    ("Item_Artifact_Angel", "Angelic artifact"),
    ("Item_Artifact_Demon", "Demonic artifact"),
    ("Item_OblivionOre_Small", "Oblivion ore"),
    ("Item_Weapon_Whip", "Barbs of Scorn"),
    ("Item_Weapon_Nunchaku", "Chains of Scorn"),
];

/// The names whose apostrophe the ids leave out: "Keepers Blessing" is "Keeper's Blessing".
fn apostrophe(name: String) -> String {
    const WORDS: [(&str, &str); 6] = [("Guardians ", "Guardian's "), ("Keepers ", "Keeper's "), ("Mothers ", "Mother's "), ("Minds ", "Mind's "), ("Houndmasters ", "Houndmaster's "), ("Mud Tooths ", "Mudtooth's ")];
    WORDS.iter().find_map(|(id, name_)| name.strip_prefix(id).map(|rest| format!("{name_}{rest}"))).unwrap_or(name)
}

/// Where the player's archive starts in a Darksiders III save.
fn fury(a: &Archive, objects: &[Object]) -> Option<usize> {
    let mine = objects.iter().find(|o| get(&o.props, "Key", "NameProperty").and_then(|p| a.name(p.at)).is_some_and(|(n, _)| n == "Player"))?;
    // A count of bytes, the version and sizes come first.
    Some(get(&mine.props, "RawData", "ArrayProperty")?.at + 20)
}

/// The attribute levels, and the points earned and spent.
#[allow(clippy::type_complexity)]
fn attributes(a: &Archive, me: &Object) -> Option<(Vec<(&'static str, usize, i64)>, (usize, i64), (usize, i64))> {
    let list = part(me, "Attributes")?;
    let mut out = vec![];
    for row in a.rows(get(list, "AttributeLevels", "ArrayProperty")?)? {
        let id = a.name(get(&row, "ID", "NameProperty")?.at)?.0;
        let (at, level) = a.int(&row, "Value")?;
        out.push((ATTRIBUTES.iter().find(|(i, _)| *i == id)?.1, at, level));
    }
    Some((out, a.int(list, "AttributePoints")?, a.int(list, "AttributePointsSpent")?))
}

fn darksiders(d: &[u8], at: usize) -> Option<TreeDoc> {
    let mut b = Builder::new(d);
    let (souls, base) = whole(d, at, |a, objects| {
        let root = &objects.first()?.props;
        if let Some((_, level)) = a.int(root, "FuryLevel") {
            b.info(&["Overview", "Level"], level);
        }
        if let Some(t) = play_time(a, root) {
            b.info(&["Overview", "Play time"], t);
        }
        Some((a.int(root, "LurcherQuanity"), fury(a, objects)?))
    })?;
    nested(d, base, |a, objects| {
        let me = objects.first()?;
        if let Some((_, xp)) = part(me, "progression").and_then(|p| a.int(p, "Experience")) {
            b.info(&["Overview", "Experience"], xp);
        }
        if let Some((list, earned, spent)) = attributes(a, me) {
            // Every attribute starts at one, and the rest is what was spent.
            let in_step = list.iter().map(|l| l.2 - 1).sum::<i64>() == spent.1 && earned.1 >= spent.1;
            for (name, at, level) in &list {
                if in_step {
                    b.ranged(&["Attributes", name], *at, Kind::I32, 1, MOST_ATTRIBUTE);
                } else {
                    b.info(&["Attributes", name], *level);
                }
            }
            b.info(&["Attributes", "Points left"], earned.1 - spent.1);
        }
        let mut used = Map::new();
        for (path, values) in items(a, objects)? {
            let id = short(path);
            let name = match DARKSIDERS_NAMES.iter().find(|(i, _)| *i == id) {
                Some((_, name)) => name.to_string(),
                None => spaced(["Item_Weapon_", "Item_Artifact_", "Item_"].iter().find_map(|p| id.strip_prefix(p)).unwrap_or(id)),
            };
            let count = a.int(values, "Quantity");
            match (id, count, a.int(values, "Level")) {
                ("Item_Lurcher", Some((at, n)), _) => {
                    b.ranged(&["Souls", "Souls"], at, Kind::I32, 0, MOST_SOULS);
                    if let Some((copy, _)) = souls.filter(|s| s.1 == n) {
                        b.mirror(&["Souls", "Souls"], copy);
                    }
                }
                // The charges of the healing flask are part of her upgrades.
                ("Item_Health", ..) => {}
                (_, Some((at, _)), _) => {
                    b.ranged(&["Items", &add(&mut used, &name)], at, Kind::I32, 1, MOST_ITEM);
                }
                (_, None, Some((at, now))) if id.starts_with("Item_Weapon_") => {
                    b.ranged(&["Weapons", &add(&mut used, &name)], at, Kind::I32, now.min(1), MOST_WEAPON);
                }
                _ => {}
            }
        }
        Some(())
    })?;
    Some(b.finish(DARKSIDERS, Checksum::Touched(close_darksiders)))
}

/// Keeps the attribute points in step with levels that were changed, then writes the checksum.
fn close_darksiders(d: &mut Vec<u8>, touched: &[usize]) {
    let writes = class(d).and_then(|(_, at)| whole(d, at, fury)).and_then(|base| {
        nested(d, base, |a, objects| {
            let (list, earned, spent) = attributes(a, objects.first()?)?;
            list.iter().any(|l| touched.contains(&l.1)).then_some(())?;
            let now = list.iter().map(|l| l.2 - 1).sum::<i64>();
            // Points not spent yet stay as many as they were, unless the new levels take them.
            Some([(spent.0, now), (earned.0, now.max(earned.1))])
        })
    });
    for (at, n) in writes.into_iter().flatten() {
        d[at..at + 4].copy_from_slice(&(n as i32).to_le_bytes());
    }
    seal(d);
}

// ---- Remnant: From the Ashes ----

const MOST_TRAIT: i64 = 20;
/// What public saves hold at most.
const MOST_CONSUMABLE: i64 = 290;
const RESOURCES: [(&str, &str, i64); 8] = [
    ("Resource_Scraps", "Scrap", 396_527),
    ("Resource_Rare_Iron", "Iron", 4891),
    ("Resource_Rare_ForgedIron", "Forged Iron", 4891),
    ("Resource_Rare_GalvanizedIron", "Galvanized Iron", 4891),
    ("Resource_Rare_HardenedIron", "Hardened Iron", 4891),
    ("Resource_Special_LumeniteCrystal", "Lumenite Crystal", 1458),
    ("Resource_Special_Simulacrum", "Simulacrum", 20),
    ("Resource_Special_GlowingFragment", "Glowing Fragment", 1219),
];

/// Where each character's archive starts, with the character's own values.
fn characters<'a, 'b>(objects: &'b [Object<'a>]) -> Vec<(&'b Object<'a>, usize)> {
    objects.iter().filter_map(|o| Some((o, get(&o.props, "CharacterData", "StructProperty").filter(|p| p.of == "PersistenceBlob")?.at + 4))).collect()
}

/// The trait levels of a character: class, place and level.
fn traits(a: &Archive, me: &Object) -> Option<Vec<(String, usize, i64)>> {
    let list = part(me, "Traits")?;
    let mut out = vec![];
    for row in a.rows(get(list, "Traits", "ArrayProperty")?)? {
        if let (Some((_, path)), Some((at, level))) = (a.class(&row, "TraitBP"), a.int(&row, "Level")) {
            out.push((apostrophe(spaced(short(path).trim_start_matches("Trait_"))), at, level));
        }
    }
    Some(out)
}

fn remnant(d: &[u8], at: usize) -> Option<TreeDoc> {
    let mut b = Builder::new(d);
    whole(d, at, |outer, objects| {
        // A profile that has not earned any yet has no list of them.
        let fragments = get(&objects.first()?.props, "AccountCurrencies", "ArrayProperty").and_then(|p| outer.rows(p)).unwrap_or_default();
        let fragments = fragments.iter().find(|r| outer.class(r, "CurrencyType").is_some_and(|(_, c)| short(c) == "Resource_Special_GlowingFragment")).and_then(|r| outer.int(r, "Quantity"));
        let all = characters(objects);
        let mut used = Map::new();
        let mut tied = false;
        for (i, (own, base)) in all.iter().enumerate() {
            let kind = get(&own.props, "Archetype", "SoftObjectProperty").and_then(|p| text(d, p.at)).map(|(t, _)| spaced(short(&t).trim_start_matches("Archetype_").trim_end_matches("_UI"))).unwrap_or_default();
            let who = format!("{} {kind}", i + 1).trim().to_string();
            // With one character the lists need no word on whose the things are.
            let mine = |name: &str| if all.len() == 1 { name.to_string() } else { format!("{who}: {name}") };
            nested(d, *base, |a, objects| {
                let me = objects.first()?;
                if let Some((_, power)) = outer.int(&own.props, "PowerLevel") {
                    b.info(&["Characters", &who, "Gear level"], power);
                }
                if let Some((_, rank)) = outer.int(&own.props, "TraitRank") {
                    b.info(&["Characters", &who, "Trait rank"], rank);
                }
                if let Some((_, xp)) = part(me, "Progression").and_then(|p| a.int(p, "Experience")) {
                    b.info(&["Characters", &who, "Experience"], xp);
                }
                if let Some((earned, spent)) = part(me, "Traits").and_then(|p| Some((a.int(p, "TraitPoints")?.1, a.int(p, "TraitPointsSpent")?.1))) {
                    b.info(&["Characters", &who, "Trait points left"], earned - spent);
                }
                for (name, at, _) in traits(a, me).unwrap_or_default() {
                    b.ranged(&["Traits", &add(&mut used, &mine(&name))], at, Kind::I32, 1, MOST_TRAIT);
                }
                for (path, values) in items(a, objects)? {
                    let id = short(path);
                    if let Some((_, name, most)) = RESOURCES.iter().find(|r| r.0 == id) {
                        if let Some((at, n)) = a.int(values, "Quantity") {
                            let path = ["Materials", &add(&mut used, &mine(name))];
                            b.ranged(&path, at, Kind::I32, 1, *most);
                            // The account keeps the fragments as well: the count of the first
                            // character that has the same number goes there too.
                            if let Some((copy, _)) = fragments.filter(|f| f.1 == n && *name == "Glowing Fragment" && !tied) {
                                b.mirror(&path, copy);
                                tied = true;
                            }
                        }
                    } else if let Some(rest) = id.strip_prefix("Consumable_") {
                        if let Some((at, _)) = a.int(values, "Quantity") {
                            b.ranged(&["Consumables", &add(&mut used, &mine(&apostrophe(spaced(rest))))], at, Kind::I32, 1, MOST_CONSUMABLE);
                        }
                    } else if id == "Weapon_Fist" {
                        // Bare hands.
                    } else if let (Some(rest), Some((at, now))) = (id.strip_prefix("Armor_").or(id.strip_prefix("Weapon_")), a.int(values, "Level")) {
                        // Weapons made from a boss stop at 10.
                        let most = if id.starts_with("Armor_") || path.contains("/Basic/") || now > 10 { 20 } else { 10 };
                        b.ranged(&["Gear", &add(&mut used, &mine(&apostrophe(spaced(rest))))], at, Kind::I32, now.min(1), most);
                    }
                }
                Some(())
            })?;
        }
        Some(())
    })?;
    Some(b.finish(REMNANT, Checksum::Touched(close_remnant)))
}

/// Keeps a character's trait rank the sum of the trait levels, then writes the checksum.
fn close_remnant(d: &mut Vec<u8>, touched: &[usize]) {
    let writes = class(d).and_then(|(_, at)| {
        whole(d, at, |outer, objects| {
            let mut out = vec![];
            for (own, base) in characters(objects) {
                let Some((rank, _)) = outer.int(&own.props, "TraitRank") else { continue };
                let Some(list) = nested(d, base, |a, objects| traits(a, objects.first()?)) else { continue };
                if list.iter().any(|t| touched.contains(&t.1)) {
                    out.push((rank, list.iter().map(|t| t.2).sum::<i64>()));
                }
            }
            Some(out)
        })
    });
    for (at, n) in writes.into_iter().flatten() {
        d[at..at + 4].copy_from_slice(&(n as i32).to_le_bytes());
    }
    seal(d);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds an archive the way the game does: values, then objects, then names.
    #[derive(Default)]
    pub(super) struct Made {
        names: Vec<String>,
        data: Vec<u8>,
    }

    pub(super) fn le(n: usize) -> [u8; 4] {
        (n as u32).to_le_bytes()
    }

    pub(super) fn s(t: &str) -> Vec<u8> {
        [&le(t.len() + 1)[..], t.as_bytes(), &[0]].concat()
    }

    impl Made {
        pub(super) fn name(&mut self, t: &str) -> [u8; 2] {
            let i = self.names.iter().position(|n| n == t).unwrap_or_else(|| {
                self.names.push(t.into());
                self.names.len() - 1
            });
            (i as u16).to_le_bytes()
        }

        pub(super) fn prop(&mut self, name: &str, ty: &str, of: &str, value: &[u8]) -> Vec<u8> {
            let mut out = [self.name(name), self.name(ty)].concat();
            out.extend([le(value.len()), le(0)].concat());
            if !of.is_empty() {
                out.extend(self.name(of));
            }
            if ty == "StructProperty" {
                out.extend([0; 16]);
            }
            out.push(0);
            out.extend(value);
            out
        }

        pub(super) fn int(&mut self, name: &str, n: usize) -> Vec<u8> {
            self.prop(name, "IntProperty", "", &le(n))
        }

        pub(super) fn object(&mut self, name: &str, id: usize) -> Vec<u8> {
            self.prop(name, "ObjectProperty", "", &le(id))
        }

        fn list(&mut self, props: Vec<Vec<u8>>) -> Vec<u8> {
            [props.concat(), self.name("None").to_vec()].concat()
        }

        pub(super) fn rows(&mut self, name: &str, rows: Vec<Vec<Vec<u8>>>) -> Vec<u8> {
            let mut out = le(rows.len()).to_vec();
            out.extend([self.name(name), self.name("StructProperty")].concat());
            out.extend([0; 8]);
            out.extend(self.name("Row"));
            out.extend([0; 17]);
            for row in rows {
                out.extend(self.list(row));
            }
            self.prop(name, "ArrayProperty", "StructProperty", &out)
        }

        pub(super) fn add(&mut self, id: usize, props: Vec<Vec<u8>>, parts: Vec<(&str, Vec<Vec<u8>>)>) {
            let list = [self.list(props), vec![0; 4]].concat();
            self.data.extend([&le(id)[..], &le(list.len()), &list, &[u8::from(!parts.is_empty())]].concat());
            if !parts.is_empty() {
                self.data.extend(le(parts.len()));
            }
            for (name, props) in parts {
                let list = [self.list(props), vec![0; 4]].concat();
                self.data.extend([s(name), le(list.len()).to_vec(), list].concat());
            }
        }

        /// The archive behind `head` bytes that its offsets count as well. A class with no name is
        /// one the file keeps elsewhere.
        pub(super) fn close(self, head: usize, classes: &[&str]) -> Vec<u8> {
            let objects: Vec<u8> = classes.iter().flat_map(|c| if c.is_empty() { vec![1] } else { [vec![1], s(c)].concat() }).collect();
            let at = head + 20 + self.data.len();
            let names: Vec<u8> = self.names.iter().flat_map(|n| s(n)).collect();
            let places = [le(at + 4 + objects.len()), le(0), le(1), le(at), le(0)].concat();
            [places, self.data, le(classes.len()).to_vec(), objects, le(self.names.len()).to_vec(), names].concat()
        }
    }

    fn file(class: &str, made: Made, classes: &[&str]) -> Vec<u8> {
        let mut d = [&[0; 8][..], &le(5), &le(9), &le(0x204), &s(class)].concat();
        d.extend(made.close(d.len(), classes));
        let len = d.len();
        d[4..8].copy_from_slice(&le(len));
        seal(&mut d);
        d
    }

    fn fury_save() -> Vec<u8> {
        let mut m = Made::default();
        let levels = [("HealthAttrib", 20), ("StaminaAttrib", 1), ("Strength", 6), ("Arcane", 1), ("WrathAttrib", 1)];
        let levels = levels.iter().map(|(id, n)| {
            let id = m.name(id);
            vec![m.prop("ID", "NameProperty", "", &id), m.int("Value", *n)]
        });
        let levels = levels.collect();
        let attributes = vec![m.rows("AttributeLevels", levels), m.int("AttributePoints", 26), m.int("AttributePointsSpent", 24)];
        let items = (0..4).map(|i| vec![m.object("ItemBP", i + 1), m.object("InstanceData", i + 5)]).collect();
        let bag = vec![m.rows("Items", items)];
        let progress = vec![m.int("Level", 27), m.int("Experience", 900)];
        m.add(0, vec![], vec![("progression", progress), ("Attributes", attributes), ("Inventory", bag)]);
        for (id, name, n) in [(5, "Quantity", 5585), (6, "Quantity", 3), (7, "Level", 4), (8, "Quantity", 12)] {
            let v = m.int(name, n);
            m.add(id, vec![v], vec![]);
        }
        let inner = m.close(4, &["Player", "/Game/I/Item_Lurcher.Item_Lurcher_C", "/Game/I/Item_Health.Item_Health_C", "/Game/I/Item_Weapon_Whip.Item_Weapon_Whip_C", "/Game/I/Item_HealingPotionSmall.Item_HealingPotionSmall_C", "a", "b", "c", "d"]);
        let raw = [&le(20 + inner.len())[..], &[0; 16], &le(0x204), &inner].concat();
        let mut m = Made::default();
        let root = vec![m.prop("TimePlayed", "FloatProperty", "", &3723f32.to_le_bytes()), m.int("FuryLevel", 27), m.int("LurcherQuanity", 5585)];
        m.add(0, root, vec![]);
        let key = m.name("Player");
        let mine = vec![m.prop("Key", "NameProperty", "", &key), m.prop("RawData", "ArrayProperty", "ByteProperty", &raw)];
        m.add(1, mine, vec![]);
        file(DARKSIDERS_CLASS, m, &["Slot", "Container"])
    }

    #[test]
    fn darksiders_keeps_points_and_souls_in_step() {
        let d = fury_save();
        let mut doc = parse(&d).unwrap();
        assert!(looks(&d));
        assert_eq!(doc.to_bytes().unwrap(), d);
        let at = |p: &str| doc.view.pointer(p).cloned().unwrap_or_default();
        assert_eq!(at("/Overview/Level"), 27);
        assert_eq!(at("/Overview/Play time"), "1:02");
        assert_eq!(at("/Attributes/Health"), 20);
        assert_eq!(at("/Attributes/Points left"), 2);
        assert_eq!(at("/Weapons/Barbs of Scorn"), 4);
        assert_eq!(at("/Items/Healing Potion Small"), 12);
        assert!(doc.set("/Attributes/Health", 101.into()).is_err());
        doc.set("/Attributes/Health", 21.into()).unwrap();
        doc.set("/Souls/Souls", 9000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Attributes/Points left").unwrap(), 1);
        assert_eq!(again.view.pointer("/Souls/Souls").unwrap(), 9000);
        assert_eq!(out.windows(4).filter(|w| *w == le(9000)).count(), 2);
        // More than the points left can pay for: the points earned go up with them.
        doc.set("/Attributes/Strength", 50.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/Attributes/Points left").unwrap(), 0);
        assert!(again.editable.contains_key("/Attributes/Health"));
    }

    fn person(m: &mut Made, traits: [usize; 2]) -> Vec<u8> {
        let mut i = Made::default();
        let rows = (0..2).map(|t| vec![i.int("Level", traits[t]), i.object("TraitBP", t + 1)]).collect();
        let list = vec![i.rows("Traits", rows), i.int("TraitPoints", 12), i.int("TraitPointsSpent", 9)];
        let items = (0..4).map(|n| vec![i.object("ItemBP", n + 3), i.object("InstanceData", n + 7)]).collect();
        let bag = vec![i.rows("Items", items)];
        let xp = vec![i.int("Experience", 5000)];
        i.add(0, vec![], vec![("Traits", list), ("Progression", xp), ("Inventory", bag)]);
        for (id, name, n) in [(7, "Quantity", 700), (8, "Level", 12), (9, "Level", 3), (10, "Quantity", 2)] {
            let v = i.int(name, n);
            i.add(id, vec![v], vec![]);
        }
        let names = ["Traits/Trait_Vigor.Trait_Vigor_C", "Traits/Trait_BarkSkin.Trait_BarkSkin_C", "R/Resource_Scraps.Resource_Scraps_C", "W/Basic/Weapon_HuntingRifle.Weapon_HuntingRifle_C", "W/Boss/Weapon_Ruin.Weapon_Ruin_C", "I/Consumable_Bloodwort.Consumable_Bloodwort_C"];
        let classes: Vec<&str> = [&["Me"][..], &names, &["a", "b", "c", "d"]].concat();
        let inner = i.close(4, &classes);
        let blob = [&le(4 + inner.len())[..], &le(0x205), &inner].concat();
        let kind = s("/Game/A/Archetype_ExCultist.Archetype_ExCultist_C");
        let props = vec![m.int("TraitRank", traits[0] + traits[1]), m.prop("Archetype", "SoftObjectProperty", "", &kind), m.prop("CharacterData", "StructProperty", "PersistenceBlob", &blob)];
        props.concat()
    }

    #[test]
    fn remnant_reads_every_character() {
        let make = |all: &[[usize; 2]]| {
            let mut m = Made::default();
            let none = m.rows("AccountCurrencies", vec![]);
            m.add(0, vec![none], vec![]);
            for (n, t) in all.iter().enumerate() {
                let props = person(&mut m, *t);
                m.add(n + 1, vec![props], vec![]);
            }
            file(REMNANT_CLASS, m, &["Profile", "One", "Two"])
        };
        let d = make(&[[3, 5]]);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let at = |p: &str| doc.view.pointer(p).cloned().unwrap_or_default();
        assert_eq!(at("/Characters/1 Ex Cultist/Trait rank"), 8);
        assert_eq!(at("/Characters/1 Ex Cultist/Trait points left"), 3);
        assert_eq!(at("/Traits/Bark Skin"), 5);
        assert_eq!(at("/Materials/Scrap"), 700);
        assert_eq!(at("/Consumables/Bloodwort"), 2);
        assert!(doc.set("/Gear/Ruin", 11.into()).is_err());
        doc.set("/Gear/Hunting Rifle", 20.into()).unwrap();
        doc.set("/Traits/Vigor", 20.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/Characters/1 Ex Cultist/Trait rank").unwrap(), 25);

        let mut doc = parse(&make(&[[1, 2], [4, 4]])).unwrap();
        doc.set("/Traits/2 Ex Cultist: Vigor", 10.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/Characters/1 Ex Cultist/Trait rank").unwrap(), 3);
        assert_eq!(again.view.pointer("/Characters/2 Ex Cultist/Trait rank").unwrap(), 14);
    }

    #[test]
    fn a_new_remnant_profile_has_no_currency_list() {
        let mut m = Made::default();
        m.add(0, vec![], vec![]);
        let props = person(&mut m, [1, 2]);
        m.add(1, vec![props], vec![]);
        let d = file(REMNANT_CLASS, m, &["Profile", "One"]);
        assert_eq!(parse(&d).unwrap().view.pointer("/Traits/Bark Skin"), Some(&2.into()));
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = fury_save();
        for n in (0..d.len()).step_by(7) {
            assert!(parse(&d[..n]).is_err());
            let mut bad = d.clone();
            bad[n] ^= 0x5A;
            assert!(parse(&bad).is_err());
            // With a right checksum it may read or not, but never crash.
            seal(&mut bad);
            let _ = parse(&bad);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("fury_save", &fury_save(), 30);
    }
}

// ---- Alone in the Dark ----

const MOST_SUPPLY: i64 = 999;
/// The health and ammunition a character carries, by the last part of the item's path.
const SUPPLIES: [(&str, &str); 5] = [
    ("ID_Player_HealthPickupWhiskey", "Whiskey"),
    ("ID_Player_RevolverBullet", "Revolver bullets"),
    ("ID_Player_ShotgunShell", "Shotgun shells"),
    ("ID_Player_TommygunBullet", "Tommy gun bullets"),
    ("ID_Player_Flare", "Flares"),
];

/// Where the player controller's archive starts.
fn controller(a: &Archive, objects: &[Object]) -> Option<usize> {
    let mine = objects.iter().find(|o| get(&o.props, "Key", "NameProperty").and_then(|p| a.name(p.at)).is_some_and(|(n, _)| n == "PlayerController"))?;
    Some(get(&mine.props, "Blob", "StructProperty").filter(|p| p.of == "PersistenceBlob")?.at + 20)
}

fn alone(d: &[u8], at: usize) -> Option<TreeDoc> {
    let mut b = Builder::new(d);
    let base = whole(d, at, |a, objects| {
        let root = &objects.first()?.props;
        if let Some(p) = get(root, "TotalPlayTime", "StructProperty").filter(|p| p.end - p.at == 8) {
            // Ten million ticks to the second.
            let s = u64::from_le_bytes(d[p.at..p.end].try_into().ok()?) / 10_000_000;
            b.info(&["Overview", "Play time"], format!("{}:{:02}", s / 3600, s / 60 % 60));
        }
        controller(a, objects)
    })?;
    nested(d, base, |a, objects| {
        let bag = part(objects.first()?, "Inventory")?;
        let map = get(bag, "InventoryItems", "MapProperty")?;
        let mut used = Map::new();
        let mut next = map.at + 8;
        for _ in 0..u32_at(d, map.at + 4)? {
            let (path, values) = text(d, next)?;
            let (values, end) = a.props(values)?;
            (end <= map.end).then_some(())?;
            next = end;
            let id = short(&path);
            if let (Some((_, name)), Some((at, _))) = (SUPPLIES.iter().find(|s| s.0 == id), a.int(&values, "Amount")) {
                b.ranged(&["Supplies", &add(&mut used, name)], at, Kind::I32, 1, MOST_SUPPLY);
            }
        }
        Some(())
    })?;
    Some(b.finish(ALONE, Checksum::Touched(|d, _| seal(d))))
}
