//! ARK: Survival Evolved: the world (`TheIsland.ark` and so on) with its players, tamed creatures
//! and storage, and the character file (`LocalPlayer.arkprofile`).
//!
//! Both hold a list of objects (class, instance name, where its properties start) and then every
//! object's Unreal properties. A world keeps each name once, in a table, and refers to it by
//! number. Properties at their usual value aren't written at all, so some edits add one. That
//! moves what comes after it, and `Moved` corrects the places kept in the lists. Layout from
//! ark-savegame-toolkit (MIT).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "ARK world";
pub const CHARACTER: &str = "ARK character";
pub const EMPTY: &str = "Empty";
/// A stat keeps its levels in one byte, and 255 is where the game starts over.
pub const MOST_POINTS: i64 = 254;
/// Every engram in the game together costs about a tenth of this.
pub const MOST_ENGRAM_POINTS: i64 = 99_999;
/// Slots a survivor has.
const SLOTS: usize = 45;
/// Free slots listed.
const MOST_NEW: usize = 20;
/// More objects than any world holds, and creatures and boxes listed.
const MOST_OBJECTS: usize = 5_000_000;
const MOST_LISTED: usize = 5_000;
/// Items read from one world.
const MOST_ITEMS: usize = 100_000;
const GONE: &str = "The save changed while saving.";
const CORE: &str = "/Game/PrimalEarth/CoreBlueprints/";
const POINTS: &str = "NumberOfLevelUpPointsApplied";
const TAMED_POINTS: &str = "NumberOfLevelUpPointsAppliedTamed";
/// The character file puts this in front of the stats' names.
const KEPT: &str = "CharacterStatusComponent_";

/// The stats by their number, without torpor and temperature.
const STATS: &[(i32, &str)] = &[(0, "Health"), (1, "Stamina"), (3, "Oxygen"), (4, "Food"), (5, "Water"), (7, "Weight"), (8, "Melee Damage"), (9, crate::i18n::tx("Movement Speed")), (10, "Fortitude"), (11, crate::i18n::tx("Crafting Skill"))];

/// The ones a creature has.
fn creature_stat(n: i32) -> bool {
    !matches!(n, 5 | 10 | 11)
}

struct Sort {
    /// `m` material, `n` material that can't be added, `a` other that can, `x` anything else.
    sort: u8,
    stack: i64,
    name: &'static str,
}

/// Everything that stacks, by its class without the `_C`.
fn items() -> &'static HashMap<&'static str, Sort> {
    static ITEMS: OnceLock<HashMap<&'static str, Sort>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        let row = |l: &'static str| {
            let mut f = l.split('\t');
            Some((f.next()?, Sort { sort: *f.next()?.as_bytes().first()?, stack: f.next()?.parse().ok()?, name: f.next()? }))
        };
        crate::packed_text!("fmt/data/ark_items.tsv").lines().filter_map(row).collect()
    })
}

fn can_add(s: &Sort) -> bool {
    matches!(s.sort, b'm' | b'a')
}

fn new_names() -> Arc<Vec<String>> {
    static NAMES: OnceLock<Arc<Vec<String>>> = OnceLock::new();
    let list = || {
        let mut all: Vec<&str> = items().values().filter(|i| can_add(i)).map(|i| i.name).collect();
        all.sort_unstable_by_key(|n| n.to_lowercase());
        Arc::new(std::iter::once(EMPTY).chain(all).map(String::from).collect())
    };
    NAMES.get_or_init(list).clone()
}

pub struct Engram {
    path: &'static str,
    pub group: &'static str,
    pub level: i64,
    pub points: i64,
    pub name: &'static str,
}

/// The engrams a survivor learns with points. Tek ones come from bosses.
pub fn engrams() -> &'static [Engram] {
    static ALL: OnceLock<Vec<Engram>> = OnceLock::new();
    ALL.get_or_init(|| {
        let row = |l: &'static str| {
            let mut f = l.split('\t');
            Some(Engram { path: f.next()?, group: f.next()?, level: f.next()?.parse().ok()?, points: f.next()?.parse().ok()?, name: f.next()? })
        };
        crate::packed_text!("fmt/data/ark_engrams.tsv").lines().filter_map(row).collect()
    })
}

impl Engram {
    fn class(&self) -> String {
        let path = self.path.replacen('~', CORE, 1);
        let name = path.rsplit('/').next().unwrap_or_default();
        format!("BlueprintGeneratedClass {path}.{name}_C")
    }
}

fn dinos() -> &'static HashMap<&'static str, &'static str> {
    static ALL: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    ALL.get_or_init(|| crate::packed_text!("fmt/data/ark_dinos.tsv").lines().filter_map(|l| l.split_once('\t')).collect())
}

fn i32_at(d: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// Reads on and stops at the end of the data. `names` is the world's table.
#[derive(Clone, Copy)]
struct Reader<'a, 'n> {
    d: &'a [u8],
    at: usize,
    names: Option<&'n [&'a [u8]]>,
}

impl<'a> Reader<'a, '_> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let b = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(b)
    }

    fn int(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn count(&mut self) -> Option<usize> {
        usize::try_from(self.int()?).ok()
    }

    /// The bytes of a text with its length in front, negative for two bytes a letter.
    fn text(&mut self) -> Option<&'a [u8]> {
        let n = self.int()?;
        let bytes = if n < 0 { (n.unsigned_abs() as usize).checked_mul(2)? } else { n as usize };
        self.take(bytes)
    }

    /// A name and the number after it (0 for none).
    fn name(&mut self) -> Option<(&'a str, i32)> {
        let Some(names) = self.names else { return Some((plain(self.text()?), 0)) };
        let n = usize::try_from(self.int()?).ok()?.checked_sub(1)?;
        Some((plain(names.get(n)?), self.int()?))
    }
}

fn plain(b: &[u8]) -> &str {
    std::str::from_utf8(b.strip_suffix(&[0]).unwrap_or(b)).unwrap_or("")
}

/// A text value, its length in front.
fn text_at(d: &[u8], at: usize) -> Option<String> {
    let wide = i32_at(d, at)? < 0;
    let b = Reader { d, at, names: None }.text()?;
    Some(if wide {
        let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()
    } else {
        plain(b).to_string()
    })
}

struct Object<'a> {
    class: &'a str,
    /// Its own name's number.
    instance: i32,
    item: bool,
    /// Where the list keeps the start of its properties.
    place: usize,
    start: usize,
}

fn objects<'a>(r: &mut Reader<'a, '_>, base: usize) -> Option<Vec<Object<'a>>> {
    let n = r.count().filter(|n| *n <= MOST_OBJECTS)?;
    let mut all = Vec::with_capacity(n.min(r.d.len() / 40));
    for _ in 0..n {
        r.take(16)?;
        let class = r.name()?.0;
        let item = r.int()? != 0;
        let names = r.count()?;
        let mut instance = 0;
        for i in 0..names {
            let n = r.name()?;
            if i == 0 {
                instance = n.1;
            }
        }
        r.take(8)?;
        if r.int()? != 0 {
            r.take(24)?;
        }
        let place = r.at;
        let start = base.checked_add(r.count()?)?;
        r.int()?;
        all.push(Object { class, instance, item, place, start });
    }
    Some(all)
}

#[derive(Clone, Copy)]
struct Property<'a> {
    name: &'a str,
    index: i32,
    sort: &'a str,
    inner: &'a str,
    /// Where its size is, then its value.
    size_at: usize,
    at: usize,
    size: usize,
}

/// The properties at `r`, and where the "None" that ends them starts.
fn properties<'a>(mut r: Reader<'a, '_>) -> Option<(Vec<Property<'a>>, usize)> {
    let mut all = vec![];
    loop {
        let start = r.at;
        let name = r.name()?.0;
        if name == "None" {
            return Some((all, start));
        }
        let sort = r.name()?.0;
        if !sort.ends_with("Property") {
            return None;
        }
        let size_at = r.at;
        let size = r.count()?;
        let index = r.int()?;
        let inner = if matches!(sort, "StructProperty" | "ByteProperty" | "ArrayProperty") { r.name()?.0 } else { "" };
        let at = r.at;
        r.take(if sort == "BoolProperty" { 1 } else { size })?;
        all.push(Property { name, index, sort, inner, size_at, at, size });
    }
}

struct World<'a> {
    d: &'a [u8],
    names: Vec<&'a [u8]>,
    names_end: usize,
    /// Where the number of objects is, and where their list ends.
    objects_at: usize,
    objects_end: usize,
    objects: Vec<Object<'a>>,
    map: String,
    base: usize,
}

/// The places in a world's head: what comes after the objects, the names, the properties.
const HEAD: [usize; 3] = [2, 10, 14];

fn world(d: &[u8]) -> Option<World<'_>> {
    let version = u16::from_le_bytes(d.get(..2)?.try_into().ok()?);
    if !(7..=9).contains(&version) || i32_at(d, 6)? != 0 {
        return None;
    }
    let place = |at: usize| usize::try_from(i32_at(d, at)?).ok();
    let [after, names_at, base] = [place(HEAD[0])?, place(HEAD[1])?, place(HEAD[2])?];
    if !(after <= names_at && names_at < base && base <= d.len()) {
        return None;
    }
    let mut r = Reader { d, at: names_at, names: None };
    let n = r.count()?;
    let mut names = Vec::with_capacity(n.min(d.len() / 5));
    for _ in 0..n {
        names.push(r.text()?);
    }
    let names_end = r.at;
    if names_end != base {
        return None;
    }
    let mut r = Reader { d, at: if version > 8 { 26 } else { 22 }, names: None };
    let mut map = String::new();
    for i in 0..r.count()? {
        let part = r.text()?;
        if i == 0 {
            map = plain(part).to_string();
        }
    }
    for _ in 0..r.count()? {
        r.text()?;
        for _ in 0..r.count()? {
            for _ in 0..r.count()? {
                let n = r.count()?;
                r.take(n.checked_mul(4)?)?;
            }
        }
    }
    for _ in 0..r.count()? {
        r.int()?;
        for _ in 0..r.count()? {
            r.text()?;
        }
    }
    let objects_at = r.at;
    r.names = Some(&names);
    let list = objects(&mut r, base)?;
    let objects_end = r.at;
    (objects_end == after).then_some(World { d, names, names_end, objects_at, objects_end, objects: list, map, base })
}

impl<'a> World<'a> {
    fn properties(&self, n: usize) -> Option<(Vec<Property<'a>>, usize)> {
        properties(Reader { d: self.d, at: self.objects.get(n)?.start, names: Some(&self.names) })
    }
}

/// The value of an object property that names an object in the same file.
fn link(d: &[u8], p: &Property) -> Option<usize> {
    (p.sort == "ObjectProperty" && p.size == 8 && i32_at(d, p.at)? == 0).then(|| usize::try_from(i32_at(d, p.at + 4)?).ok()).flatten()
}

fn find<'p, 'a>(all: &'p [Property<'a>], name: &str) -> Option<&'p Property<'a>> {
    all.iter().find(|p| p.name == name && p.index == 0)
}

/// Whether a one-byte true/false is there and set.
fn is_set(d: &[u8], all: &[Property], name: &str) -> bool {
    find(all, name).is_some_and(|p| p.sort == "BoolProperty" && d.get(p.at).is_some_and(|b| *b > 0))
}

/// A stack in someone's inventory.
struct Item {
    class: String,
    amount: i64,
    /// Where the amount is; a single item has none.
    at: Option<usize>,
}

/// A class in words: "StorageBox_Large_C" is "Storage Box Large".
fn words(class: &str) -> String {
    let class = class.strip_suffix("_C").unwrap_or(class);
    let class = class.strip_suffix("_BP").unwrap_or(class).replace("_Character", "");
    let mut out = String::new();
    let mut before = ' ';
    for c in class.chars() {
        let c = if c == '_' { ' ' } else { c };
        if c.is_uppercase() && before.is_lowercase() {
            out.push(' ');
        }
        if c != ' ' || before != ' ' {
            out.push(c);
        }
        before = c;
    }
    out.trim().to_string()
}

/// What the game calls the things that hold items.
const BOXES: &[(&str, &str)] = &[
    ("StorageBox_Small_C", "Storage Box"),
    ("StorageBox_Large_C", "Large Storage Box"),
    ("StorageBox_Huge_C", "Vault"),
    ("StorageBox_AnvilBench_C", "Smithy"),
    ("StorageBox_Fabricator_C", "Fabricator"),
    ("StorageBox_ChemBench_C", "Chemistry Bench"),
    ("StorageBox_IndustrialGrinder_C", "Industrial Grinder"),
    ("StorageBox_TekGenerator_C", "Tek Generator"),
    ("StorageBox_TekReplicator_C", "Tek Replicator"),
    ("Forge_C", "Refining Forge"),
    ("IndustrialForge_C", "Industrial Forge"),
    ("MortarAndPestle_C", "Mortar and Pestle"),
    ("Grill_C", "Industrial Grill"),
    ("IceBox_C", "Refrigerator"),
    ("CropPlotSmall_SM_C", "Small Crop Plot"),
    ("CropPlotMedium_SM_C", "Medium Crop Plot"),
    ("CropPlotLarge_SM_C", "Large Crop Plot"),
    ("DeathItemCache_PlayerDeath_C", "Bag of someone who died"),
];

/// Loot that isn't anybody's.
fn is_wild(class: &str) -> bool {
    ["TributeTerminal", "ArtifactCrate", "SupplyCrate", "BeaverDam", "BossArena", "Raft_BP"].iter().any(|w| class.starts_with(w))
}

/// The stat levels at `places`, each where its byte is or, for one the game left out, as a choice
/// that adds it. `end` is where properties are added; `inside` are the sizes around it.
fn levels(b: &mut Builder, base: &[&str], all: &[Property], name: &str, stats: impl Fn(i32) -> bool, end: usize, inside: &[usize]) {
    let around: Vec<String> = inside.iter().map(|n| n.to_string()).collect();
    for (n, label) in STATS.iter().filter(|s| stats(s.0)) {
        let path = [base, &[*label]].concat();
        match all.iter().find(|p| p.name == name && p.index == *n) {
            Some(p) if p.sort == "ByteProperty" && p.size == 1 => {
                let now = i64::from(b.d[p.at]);
                b.ranged(&path, p.at, Kind::U8, 0, MOST_POINTS.max(now));
            }
            Some(_) => {}
            None => b.count(&path, 0, 0, MOST_POINTS, format!("stat|{end}|{name}|{n}|{}", around.join(","))),
        }
    }
}

fn show_items(b: &mut Builder, place: &str, slot: &str, held: &[Item]) {
    for (n, i) in held.iter().enumerate() {
        let class = i.class.strip_suffix("_C").unwrap_or(&i.class);
        let Some(sort) = items().get(class) else { continue };
        let row = (n + 1).to_string();
        let path = |k| [place, slot, "Items", &row, k];
        b.info(&path("Item"), sort.name);
        match i.at {
            Some(at) => drop(b.ranged(&path("Amount"), at, Kind::I32, 1, sort.stack.max(i.amount))),
            None => b.info(&path("Amount"), i.amount),
        }
        b.info(&path("Stack"), sort.stack);
        if matches!(sort.sort, b'm' | b'n') {
            b.info(&path("Material"), true);
        }
    }
}

pub fn looks(d: &[u8]) -> bool {
    is_character(d) || d.len() > 26 && matches!(d[..2], [7..=9, 0]) && d[6..10] == [0; 4] && world(d).is_some()
}

fn is_character(d: &[u8]) -> bool {
    d.starts_with(&[1, 0, 0, 0]) && d.get(28..46).is_some_and(|c| c == &b"PrimalPlayerData"[..] || c.starts_with(b"PrimalPlayerData"))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if is_character(d) {
        return character_view(d);
    }
    let w = world(d).ok_or("This ARK world has a layout this version doesn't know.")?;
    let mut b = Builder::new(d);
    b.info(&["World", "Map"], words(w.map.strip_suffix("_P").unwrap_or(&w.map)));
    // Who has which inventory, and what is in each.
    let (mut held, mut holders): (HashMap<usize, Vec<Item>>, Vec<usize>) = Default::default();
    let (mut carried, mut read): (HashMap<usize, usize>, usize) = Default::default();
    let mut seen = HashSet::new();
    for (n, o) in w.objects.iter().enumerate() {
        if !seen.insert(o.start) {
            continue;
        }
        let Some((all, _)) = w.properties(n) else { continue };
        if !o.item {
            if find(&all, "MyInventoryComponent").is_some() || find(&all, "TamedAtTime").is_some() {
                holders.push(n);
            }
            continue;
        }
        let Some(owner) = find(&all, "OwnerInventory").and_then(|p| link(d, p)) else { continue };
        if is_set(d, &all, "bIsEngram") {
            continue;
        }
        *carried.entry(owner).or_default() += 1;
        if is_set(d, &all, "bIsBlueprint") || read >= MOST_ITEMS {
            continue;
        }
        let amount = find(&all, "ItemQuantity").filter(|p| p.sort == "IntProperty");
        let item = Item { class: o.class.to_string(), amount: amount.and_then(|p| i32_at(d, p.at)).unwrap_or(1).into(), at: amount.map(|p| p.at) };
        held.entry(owner).or_default().push(item);
        read += 1;
    }
    let (mut players, mut tames, mut boxes) = (0, 0, 0);
    for n in holders {
        let class = w.objects[n].class;
        let Some((all, _)) = w.properties(n) else { continue };
        let all = &all;
        let inventory = find(all, "MyInventoryComponent").and_then(|p| link(d, p));
        // Nobody shares an inventory.
        let inside = inventory.and_then(|i| held.remove(&i));
        let status = find(all, "MyCharacterStatusComponent").and_then(|p| link(d, p)).and_then(|s| w.properties(s));
        let named = |k: &str| find(all, k).filter(|p| p.sort == "StrProperty").and_then(|p| text_at(d, p.at)).filter(|t| !t.is_empty());
        let level = |k: &str| status.as_ref().and_then(|s| find(&s.0, k)).and_then(|p| Some(i64::from(u16::from_le_bytes(d.get(p.at..p.at + 2)?.try_into().ok()?))));
        if class.starts_with("PlayerPawn") {
            if players >= MOST_LISTED {
                continue;
            }
            players += 1;
            let slot = players.to_string();
            b.info(&["Survivors", &slot, "Name"], named("PlayerName").unwrap_or_default());
            b.info(&["Survivors", &slot, "Level"], 1 + level("ExtraCharacterLevel").unwrap_or(0));
            if let Some((s, end)) = &status {
                levels(&mut b, &["Survivors", &slot, "Points"], s, POINTS, |_| true, *end, &[]);
            }
            if let Some(i) = &inside {
                show_items(&mut b, "Survivors", &slot, i);
            }
            // New items go to the first survivor, the one who plays.
            let Some(i) = inventory.filter(|i| players == 1 && w.properties(*i).is_some_and(|p| find(&p.0, "InventoryItems").is_some_and(|p| p.inner == "ObjectProperty"))) else { continue };
            let free = SLOTS.saturating_sub(carried.get(&i).copied().unwrap_or(0));
            for k in 1..=free.min(MOST_NEW) {
                b.option_list(&["New items", &k.to_string()], new_names(), 0, format!("item|{i}"));
            }
        } else if find(all, "TamedAtTime").is_some() && status.is_some() && !is_wild(class) {
            if tames >= MOST_LISTED {
                continue;
            }
            tames += 1;
            let slot = tames.to_string();
            let sort = dinos().get(class.strip_suffix("_C").unwrap_or(class)).map_or_else(|| words(class), |n| n.to_string());
            if let Some(name) = named("TamedName") {
                b.info(&["Creatures", &slot, "Name"], name);
            }
            b.info(&["Creatures", &slot, "Species"], sort);
            if let Some((s, end)) = &status {
                // The wild levels below come on top of these.
                let unlisted = |p: &&Property| p.name == POINTS && p.size == 1 && !STATS.iter().any(|(n, _)| *n == p.index && creature_stat(*n));
                let other: i64 = s.iter().filter(unlisted).map(|p| i64::from(d[p.at])).sum();
                b.info(&["Creatures", &slot, "Other levels"], 1 + other + level("ExtraCharacterLevel").unwrap_or(0));
                levels(&mut b, &["Creatures", &slot, "Wild levels"], s, POINTS, creature_stat, *end, &[]);
                levels(&mut b, &["Creatures", &slot, "Tamed levels"], s, TAMED_POINTS, creature_stat, *end, &[]);
                if let Some(p) = find(s, "DinoImprintingQuality").filter(|p| p.sort == "FloatProperty") {
                    b.ranged(&["Creatures", &slot, "Imprint"], p.at, Kind::PercentF32, 0, 100);
                }
            }
            if let Some(i) = &inside {
                show_items(&mut b, "Creatures", &slot, i);
            }
        } else if let Some(i) = inside.filter(|_| !is_wild(class) && boxes < MOST_LISTED) {
            if !i.iter().any(|i| items().contains_key(i.class.strip_suffix("_C").unwrap_or(&i.class))) {
                continue;
            }
            boxes += 1;
            let slot = boxes.to_string();
            let sort = BOXES.iter().find(|n| n.0 == class).map_or_else(|| words(class), |n| n.1.to_string());
            b.info(&["Storage", &slot, "Box"], sort);
            if let Some(name) = named("BoxName") {
                b.info(&["Storage", &slot, "Name"], name);
            }
            show_items(&mut b, "Storage", &slot, &i);
        }
    }
    if b.is_empty() {
        return Err("nobody has played in this world yet".into());
    }
    b.agree_by(agrees);
    Ok(b.finish_with(KIND, Checksum::None, Some(add)))
}

/// The parts of a character file: the first object's own data and its stats.
struct Character<'a> {
    objects: Vec<Object<'a>>,
    mine: Vec<Property<'a>>,
    stats: Vec<Property<'a>>,
    /// Where the stats end, and the sizes around them.
    end: usize,
    inside: [usize; 2],
}

fn character(d: &[u8]) -> Option<Character<'_>> {
    let mut r = Reader { d, at: 4, names: None };
    let all = objects(&mut r, 0)?;
    let within = |p: &Property| properties(Reader { d: d.get(..p.at + p.size)?, at: p.at, names: None });
    let (first, _) = properties(Reader { d, at: all.first()?.start, names: None })?;
    let mine = find(&first, "MyData")?;
    let (inner, _) = within(mine)?;
    let kept = find(&inner, "MyPersistentCharacterStats")?;
    let (stats, end) = within(kept)?;
    Some(Character { objects: all, inside: [mine.size_at, kept.size_at], mine: inner, stats, end })
}

/// The engrams already learned, by class.
fn learned<'a>(d: &'a [u8], c: &Character<'a>) -> HashSet<&'a str> {
    let list = || {
        let p = find(&c.stats, "PlayerState_EngramBlueprints").filter(|p| p.inner == "ObjectProperty")?;
        let mut r = Reader { d: d.get(..p.at + p.size)?, at: p.at, names: None };
        let mut all = HashSet::new();
        for _ in 0..r.count()? {
            if r.int()? == 0 {
                r.int()?;
            } else {
                all.insert(plain(r.text()?));
            }
        }
        Some(all)
    };
    list().unwrap_or_default()
}

fn character_view(d: &[u8]) -> Result<TreeDoc, String> {
    let c = character(d).ok_or("This ARK character has a layout this version doesn't know.")?;
    let mut b = Builder::new(d);
    let config = find(&c.mine, "MyPlayerCharacterConfig").and_then(|p| properties(Reader { d: d.get(..p.at + p.size)?, at: p.at, names: None }));
    let name = config.and_then(|(all, _)| text_at(d, find(&all, "PlayerCharacterName")?.at));
    b.info(&["Character", "Name"], name.unwrap_or_default());
    let kept = |k: &str| c.stats.iter().find(|p| p.index == 0 && p.name.strip_prefix(KEPT) == Some(k));
    let level = kept("ExtraCharacterLevel").and_then(|p| d.get(p.at..p.at + 2)).map_or(0, |b| i64::from(u16::from_le_bytes([b[0], b[1]])));
    b.info(&["Character", "Level"], level + 1);
    if let Some(xp) = kept("ExperiencePoints").and_then(|p| d.get(p.at..p.at + 4)) {
        b.info(&["Character", "Experience"], f32::from_le_bytes([xp[0], xp[1], xp[2], xp[3]]).round() as i64);
    }
    levels(&mut b, &["Points"], &c.stats, &format!("{KEPT}{POINTS}"), |_| true, c.end, &c.inside);
    let path = ["Engram points"];
    match find(&c.stats, "PlayerState_TotalEngramPoints") {
        Some(p) if p.sort == "IntProperty" => {
            let now = i32_at(d, p.at).unwrap_or(0).into();
            b.ranged(&path, p.at, Kind::I32, 0, MOST_ENGRAM_POINTS.max(now));
        }
        _ => b.count(&path, 0, 0, MOST_ENGRAM_POINTS, format!("points|{}", c.end)),
    }
    let known = learned(d, &c);
    b.info(&["Engrams learned"], known.len());
    for (n, e) in engrams().iter().enumerate().filter(|(_, e)| !known.contains(e.class().as_str())) {
        b.choose(&["Engrams", e.group, e.name], format!("engram|{n}"));
    }
    b.agree_by(agrees);
    Ok(b.finish_with(CHARACTER, Checksum::None, Some(add)))
}

/// Bytes to put in at a place in the file as it was.
#[derive(Default)]
struct Moved(BTreeMap<usize, Vec<u8>>);

impl Moved {
    fn put(&mut self, at: usize, new: &[u8]) {
        self.0.entry(at).or_default().extend_from_slice(new);
    }

    /// How much is put in before `at`, or at it too.
    fn before(&self, at: usize, here: bool) -> usize {
        self.0.iter().take_while(|(p, _)| **p < at || here && **p == at).map(|(_, b)| b.len()).sum()
    }

    /// Puts everything in, back to front.
    fn write(self, out: &mut Vec<u8>) {
        for (at, new) in self.0.into_iter().rev() {
            out.splice(at..at, new);
        }
    }
}

fn set(out: &mut [u8], at: usize, n: usize) -> Result<(), String> {
    let n = i32::try_from(n).map_err(|_| "This would make the save too big.")?;
    out.get_mut(at..at + 4).ok_or(GONE)?.copy_from_slice(&n.to_le_bytes());
    Ok(())
}

/// Names as a world writes them (by number, new ones at the end of its table) or in full.
struct Names<'a> {
    /// The number of each name, and how many the table has.
    table: Option<(HashMap<&'a str, i32>, usize)>,
    new: Vec<String>,
}

impl Names<'_> {
    fn id(&mut self, name: &str) -> Option<i32> {
        let (table, len) = self.table.as_ref()?;
        if let Some(n) = table.get(name) {
            return Some(*n);
        }
        let n = self.new.iter().position(|x| x == name).unwrap_or_else(|| {
            self.new.push(name.to_string());
            self.new.len() - 1
        });
        Some((len + n) as i32 + 1)
    }

    fn put(&mut self, out: &mut Vec<u8>, name: &str) {
        self.put_numbered(out, name, 0);
    }

    fn put_numbered(&mut self, out: &mut Vec<u8>, name: &str, instance: i32) {
        match self.id(name) {
            Some(n) => [n, instance].iter().for_each(|n| out.extend(n.to_le_bytes())),
            None => put_text(out, name),
        }
    }

    fn property(&mut self, name: &str, index: i32, sort: &str, inner: Option<&str>, value: &[u8]) -> Vec<u8> {
        let mut out = vec![];
        self.put(&mut out, name);
        self.put(&mut out, sort);
        out.extend((value.len() as i32).to_le_bytes());
        out.extend(index.to_le_bytes());
        if let Some(i) = inner {
            self.put(&mut out, i);
        }
        out.extend(value);
        out
    }
}

fn put_text(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as i32 + 1).to_le_bytes());
    out.extend(s.as_bytes());
    out.push(0);
}

/// Adds the stats, engrams and items that were chosen, then moves what comes after them.
fn add(out: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let d = out.clone();
    if is_character(&d) {
        return add_to_character(out, &d, chosen);
    }
    let w = world(&d).ok_or(GONE)?;
    let table: HashMap<&str, i32> = w.names.iter().enumerate().rev().map(|(i, n)| (plain(n), i as i32 + 1)).collect();
    let mut names = Names { table: Some((table, w.names.len())), new: vec![] };
    let mut moved = Moved::default();
    let mut wanted: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
    for (tag, value) in chosen {
        let mut t = tag.split('|');
        match t.next() {
            Some("stat") => add_stat(&mut moved, &mut names, t, value)?,
            Some("item") if value != EMPTY => {
                let to = t.next().and_then(|n| n.parse().ok()).ok_or(GONE)?;
                wanted.entry(to).or_default().push(value);
            }
            _ => {}
        }
    }
    let (mut rows, mut tail, mut count) = (vec![], vec![], 0usize);
    let mut last: HashMap<String, i32> = HashMap::new();
    if !wanted.is_empty() {
        for o in &w.objects {
            match last.get_mut(o.class) {
                Some(n) => *n = (*n).max(o.instance),
                None => drop(last.insert(o.class.to_string(), o.instance)),
            }
        }
    }
    // Any number does as long as no other item has it.
    let mut lot = d.len() as u64 ^ 0x9E37_79B9_7F4A_7C15;
    for (inventory, list) in &wanted {
        let (all, _) = w.properties(*inventory).ok_or(GONE)?;
        let p = find(&all, "InventoryItems").filter(|p| p.inner == "ObjectProperty").ok_or(GONE)?;
        let held = i32_at(&d, p.at).and_then(|n| usize::try_from(n).ok()).ok_or(GONE)?;
        for name in list {
            let (class, sort) = items().iter().find(|(_, s)| can_add(s) && s.name == *name).ok_or("Pick an item from the list.")?;
            let full = format!("{class}_C");
            let n = last.entry(full.clone()).or_default();
            *n = n.checked_add(1).ok_or(GONE)?;
            let n = *n;
            let id = w.objects.len() + count;
            count += 1;
            rows.extend([0; 16]);
            names.put(&mut rows, &full);
            rows.extend(1i32.to_le_bytes());
            rows.extend(1i32.to_le_bytes());
            names.put_numbered(&mut rows, &full, n);
            rows.extend([0; 12]);
            let place = rows.len();
            rows.extend([0; 8]);
            let start = d.len() - w.base + tail.len();
            rows[place..place + 4].copy_from_slice(&i32::try_from(start).map_err(|_| GONE)?.to_le_bytes());
            let mut key = vec![];
            for k in ["ItemID1", "ItemID2"] {
                lot ^= lot << 13;
                lot ^= lot >> 7;
                lot ^= lot << 17;
                key.extend(names.property(k, 0, "UInt32Property", None, &((lot >> 32) as u32 | 1).to_le_bytes()));
            }
            names.put(&mut key, "None");
            tail.extend(names.property("ItemId", 0, "StructProperty", Some("ItemNetID"), &key));
            tail.extend(names.property("OwnerInventory", 0, "ObjectProperty", None, &[0i32.to_le_bytes(), (*inventory as i32).to_le_bytes()].concat()));
            tail.extend(names.property("ItemQuantity", 0, "IntProperty", None, &(sort.stack as i32).to_le_bytes()));
            names.put(&mut tail, "None");
            tail.extend([0; 4]);
            moved.put(p.at + p.size, &[0i32.to_le_bytes(), (id as i32).to_le_bytes()].concat());
        }
        set(out, p.at, held + list.len())?;
        set(out, p.size_at, p.size + 8 * list.len())?;
    }
    // The new items' properties come after everything else, which moves them as well.
    let shift = moved.before(d.len(), true);
    for row in 0..count {
        let place = (row + 1) * (rows.len() / count) - 8;
        let start = i32::from_le_bytes([rows[place], rows[place + 1], rows[place + 2], rows[place + 3]]) as usize + shift;
        rows[place..place + 4].copy_from_slice(&i32::try_from(start).map_err(|_| GONE)?.to_le_bytes());
    }
    for o in &w.objects {
        set(out, o.place, o.start - w.base + moved.before(o.start, false))?;
    }
    if count > 0 {
        moved.put(d.len(), &tail);
        moved.put(w.objects_end, &rows);
        set(out, w.objects_at, w.objects.len() + count)?;
    }
    if !names.new.is_empty() {
        let mut more = vec![];
        names.new.iter().for_each(|n| put_text(&mut more, n));
        moved.put(w.names_end, &more);
        set(out, i32_at(&d, HEAD[1]).ok_or(GONE)? as usize, w.names.len() + names.new.len())?;
    }
    for at in HEAD {
        let old = i32_at(&d, at).ok_or(GONE)? as usize;
        set(out, at, old + moved.before(old, true))?;
    }
    moved.write(out);
    Ok(())
}

/// Adds one stat byte. The tag holds the place, the name, the stat's number and the sizes around.
fn add_stat<'t>(moved: &mut Moved, names: &mut Names, mut tag: impl Iterator<Item = &'t str>, value: &str) -> Result<(), String> {
    let mut next = || tag.next().ok_or(GONE);
    let at = next()?.parse().map_err(|_| GONE)?;
    let (name, index) = (next()?, next()?.parse().map_err(|_| GONE)?);
    let n: u8 = value.parse().map_err(|_| GONE)?;
    moved.put(at, &names.property(name, index, "ByteProperty", Some("None"), &[n]));
    Ok(())
}

fn add_to_character(out: &mut Vec<u8>, d: &[u8], chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let c = character(d).ok_or(GONE)?;
    let mut names = Names { table: None, new: vec![] };
    let mut moved = Moved::default();
    let mut lessons = vec![];
    let mut learn = 0;
    for (tag, value) in chosen {
        let mut t = tag.split('|');
        match t.next() {
            Some("stat") => add_stat(&mut moved, &mut names, t, value)?,
            Some("points") => {
                let n: i32 = value.parse().map_err(|_| GONE)?;
                moved.put(c.end, &names.property("PlayerState_TotalEngramPoints", 0, "IntProperty", None, &n.to_le_bytes()));
            }
            Some("engram") if value == "true" => {
                let e = t.next().and_then(|n| n.parse::<usize>().ok()).and_then(|n| engrams().get(n)).ok_or(GONE)?;
                learn += 1;
                lessons.extend(1i32.to_le_bytes());
                put_text(&mut lessons, &e.class());
            }
            _ => {}
        }
    }
    if learn > 0 {
        match find(&c.stats, "PlayerState_EngramBlueprints") {
            Some(p) if p.inner == "ObjectProperty" => {
                let known = i32_at(d, p.at).and_then(|n| usize::try_from(n).ok()).ok_or(GONE)?;
                set(out, p.at, known + learn)?;
                set(out, p.size_at, p.size + lessons.len())?;
                moved.put(p.at + p.size, &lessons);
            }
            Some(_) => return Err(GONE.into()),
            None => {
                let list = [&(learn as i32).to_le_bytes()[..], &lessons].concat();
                moved.put(c.end, &names.property("PlayerState_EngramBlueprints", 0, "ArrayProperty", Some("ObjectProperty"), &list));
            }
        }
    }
    let more = moved.before(d.len(), true);
    for at in c.inside {
        set(out, at, i32_at(d, at).ok_or(GONE)? as usize + more)?;
    }
    for o in &c.objects {
        set(out, o.place, o.start + moved.before(o.start, false))?;
    }
    moved.write(out);
    Ok(())
}

/// Does the file read back hold what was edited? New items show up in the inventory, and learned
/// engrams leave the list.
fn agrees(now: &Value, back: &Value) -> bool {
    let bag = |v: &Value| -> Vec<String> {
        let held = v["Survivors"]["1"]["Items"].as_object().into_iter().flatten().map(|(_, i)| (i["Item"].to_string(), i["Amount"].to_string()));
        let stack = |name: &str| items().values().find(|s| can_add(s) && s.name == name);
        let new = v["New items"].as_object().into_iter().flatten().filter_map(|(_, i)| stack(i.as_str()?)).map(|s| (Value::from(s.name).to_string(), s.stack.to_string()));
        let mut all: Vec<String> = held.chain(new).map(|(a, b)| a + &b).collect();
        all.sort();
        all
    };
    let rest = |v: &Value| {
        let mut v = v.clone();
        if let Some(m) = v.as_object_mut() {
            ["New items", "Engrams", "Engrams learned"].iter().for_each(|k| drop(m.shift_remove(*k)));
        }
        if let Some(m) = v.pointer_mut("/Survivors/1").and_then(Value::as_object_mut) {
            m.shift_remove("Items");
        }
        v
    };
    // The engrams still to learn, and how many are known.
    let open = |v: &Value| -> (Vec<String>, u64) {
        let all = v["Engrams"].as_object().into_iter().flatten().flat_map(|(_, g)| g.as_object().into_iter().flatten());
        let (done, open): (Vec<_>, Vec<_>) = all.partition(|(_, on)| **on == true);
        let mut open: Vec<String> = open.into_iter().map(|(n, _)| n.clone()).collect();
        open.sort();
        (open, v["Engrams learned"].as_u64().unwrap_or(0) + done.len() as u64)
    };
    rest(now) == rest(back) && bag(now) == bag(back) && open(now) == open(back)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Default)]
    struct Made {
        names: Vec<String>,
        /// Class, item or not, properties.
        objects: Vec<(String, bool, Vec<u8>)>,
        /// The character file writes names in full.
        full: bool,
    }

    impl Made {
        fn name(&mut self, out: &mut Vec<u8>, name: &str) {
            if self.full {
                return put_text(out, name);
            }
            let at = self.names.iter().position(|n| n == name).unwrap_or_else(|| {
                self.names.push(name.into());
                self.names.len() - 1
            });
            out.extend((at as i32 + 1).to_le_bytes());
            out.extend([0; 4]);
        }

        fn tag(&mut self, out: &mut Vec<u8>, name: &str, index: i32, sort: &str, inner: Option<&str>, value: &[u8]) {
            self.name(out, name);
            self.name(out, sort);
            out.extend(if sort == "BoolProperty" { 0 } else { value.len() as i32 }.to_le_bytes());
            out.extend(index.to_le_bytes());
            if let Some(i) = inner {
                self.name(out, i);
            }
            out.extend(value);
        }

        fn end(&mut self, out: &mut Vec<u8>) {
            self.name(out, "None");
            if !self.full {
                out.extend([0; 4]);
            }
        }

        fn link(&mut self, out: &mut Vec<u8>, name: &str, to: i32) {
            self.tag(out, name, 0, "ObjectProperty", None, &[0i32.to_le_bytes(), to.to_le_bytes()].concat());
        }

        fn item(&mut self, class: &str, owner: i32, n: i32) {
            let mut o = vec![];
            self.link(&mut o, "OwnerInventory", owner);
            if n > 1 {
                self.tag(&mut o, "ItemQuantity", 0, "IntProperty", None, &n.to_le_bytes());
            }
            if n < 0 {
                self.tag(&mut o, "bIsEngram", 0, "BoolProperty", None, &[1]);
            }
            self.end(&mut o);
            self.objects.push((class.into(), true, o));
        }

        fn inventory(&mut self, ids: &[i32]) {
            let mut o = vec![];
            let list: Vec<u8> = [ids.len() as i32].into_iter().chain(ids.iter().flat_map(|i| [0, *i])).flat_map(i32::to_le_bytes).collect();
            self.tag(&mut o, "InventoryItems", 0, "ArrayProperty", Some("ObjectProperty"), &list);
            self.end(&mut o);
            self.objects.push(("PrimalInventoryComponent".into(), false, o));
        }

        fn status(&mut self, level: u16, points: &[(&str, i32, u8)], imprint: Option<f32>) {
            let mut o = vec![];
            for (name, n, v) in points {
                self.tag(&mut o, name, *n, "ByteProperty", Some("None"), &[*v]);
            }
            self.tag(&mut o, "ExtraCharacterLevel", 0, "UInt16Property", None, &level.to_le_bytes());
            if let Some(i) = imprint {
                self.tag(&mut o, "DinoImprintingQuality", 0, "FloatProperty", None, &i.to_le_bytes());
            }
            self.end(&mut o);
            self.objects.push(("CharacterStatus_C".into(), false, o));
        }

        fn holder(&mut self, class: &str, name: (&str, &str), inventory: i32, status: Option<i32>, tame: bool) {
            let mut o = vec![];
            let mut text = vec![];
            put_text(&mut text, name.1);
            self.tag(&mut o, name.0, 0, "StrProperty", None, &text);
            self.link(&mut o, "MyInventoryComponent", inventory);
            if let Some(s) = status {
                self.link(&mut o, "MyCharacterStatusComponent", s);
            }
            if tame {
                self.tag(&mut o, "TamedAtTime", 0, "DoubleProperty", None, &5f64.to_le_bytes());
            }
            self.end(&mut o);
            self.objects.push((class.into(), false, o));
        }

        /// The list of objects, their properties starting `base` bytes after where the caller wants.
        fn list(&mut self, base: usize) -> Vec<u8> {
            let mut out = (self.objects.len() as i32).to_le_bytes().to_vec();
            let mut start = base;
            for i in 0..self.objects.len() {
                let (class, item, o) = self.objects[i].clone();
                out.extend([0; 16]);
                self.name(&mut out, &class);
                out.extend(i32::from(item).to_le_bytes());
                out.extend(1i32.to_le_bytes());
                self.name(&mut out, &class);
                out.extend([0; 8]);
                out.extend(i32::from(!item).to_le_bytes());
                if !item {
                    out.extend([0; 24]);
                }
                out.extend((start as i32).to_le_bytes());
                out.extend([0; 4]);
                start += o.len();
            }
            out
        }
    }

    /// A made-up world: a survivor with two stacks, a tamed Dodo and a storage box.
    pub fn sample() -> Vec<u8> {
        let mut m = Made::default();
        m.holder("PlayerPawnTest_Male_C", ("PlayerName", "Player"), 1, Some(2), false);
        m.inventory(&[3, 4, 5]);
        m.status(3, &[(POINTS, 0, 2), (POINTS, 7, 1)], None);
        m.item("PrimalItemResource_Wood_C", 1, 40);
        m.item("PrimalItemResource_Stone_C", 1, 1);
        m.item("PrimalItem_WeaponSpear_C", 1, -1);
        m.holder("Dodo_Character_BP_C", ("TamedName", "Pip"), 7, Some(8), true);
        m.inventory(&[]);
        m.status(2, &[(POINTS, 0, 10), (TAMED_POINTS, 8, 2)], Some(0.5));
        m.holder("StorageBox_Large_C", ("BoxName", "Metal"), 10, None, false);
        m.inventory(&[11]);
        m.item("PrimalItemResource_Metal_C", 10, 90);
        let list = m.list(0);
        let mut d = 9i16.to_le_bytes().to_vec();
        d.extend([0; 16]);
        d.extend(100f32.to_le_bytes());
        d.extend(7i32.to_le_bytes());
        d.extend(1i32.to_le_bytes());
        put_text(&mut d, "TheIsland");
        d.extend([0; 8]);
        d.extend(list);
        let after = d.len();
        d.extend([0; 16]);
        let names = d.len();
        d.extend((m.names.len() as i32).to_le_bytes());
        m.names.iter().for_each(|n| put_text(&mut d, n));
        for (at, n) in [(2, after), (10, names), (14, d.len())] {
            d[at..at + 4].copy_from_slice(&(n as i32).to_le_bytes());
        }
        m.objects.iter().for_each(|o| d.extend(&o.2));
        d
    }

    /// A made-up character with one engram.
    pub fn character_sample() -> Vec<u8> {
        let mut m = Made { full: true, ..Default::default() };
        let mut stats = vec![];
        m.tag(&mut stats, "CharacterStatusComponent_ExtraCharacterLevel", 0, "UInt16Property", None, &9u16.to_le_bytes());
        m.tag(&mut stats, "CharacterStatusComponent_ExperiencePoints", 0, "FloatProperty", None, &420.4f32.to_le_bytes());
        let mut one = [1i32.to_le_bytes(), 1i32.to_le_bytes()].concat();
        put_text(&mut one, &engrams().iter().find(|e| e.name == "Campfire").unwrap().class());
        m.tag(&mut stats, "PlayerState_EngramBlueprints", 0, "ArrayProperty", Some("ObjectProperty"), &one);
        m.tag(&mut stats, "CharacterStatusComponent_NumberOfLevelUpPointsApplied", 0, "ByteProperty", Some("None"), &[4]);
        m.end(&mut stats);
        let (mut config, mut mine, mut all, mut name) = (vec![], vec![], vec![], vec![]);
        put_text(&mut name, "Player");
        m.tag(&mut config, "PlayerCharacterName", 0, "StrProperty", None, &name);
        m.end(&mut config);
        m.tag(&mut mine, "MyPlayerCharacterConfig", 0, "StructProperty", Some("PrimalPlayerCharacterConfigStruct"), &config);
        m.tag(&mut mine, "MyPersistentCharacterStats", 0, "StructProperty", Some("PrimalPersistentCharacterStatsStruct"), &stats);
        m.end(&mut mine);
        m.tag(&mut all, "MyData", 0, "StructProperty", Some("PrimalPlayerDataStruct"), &mine);
        m.end(&mut all);
        all.extend([0; 4]);
        let mut second = vec![];
        m.end(&mut second);
        m.objects = vec![("PrimalPlayerDataBP_C".into(), false, all), ("Other_C".into(), false, second)];
        let mut d = 1i32.to_le_bytes().to_vec();
        let base = 4 + m.list(0).len();
        d.extend(m.list(base));
        m.objects.iter().for_each(|o| d.extend(&o.2));
        d
    }

    fn edited(d: &[u8], edits: &[(&str, Value)]) -> TreeDoc {
        let mut t = parse(d).unwrap();
        for (p, v) in edits {
            t.set(p, v.clone()).unwrap_or_else(|e| panic!("{p}: {e}"));
        }
        parse(&t.to_bytes().unwrap()).unwrap()
    }

    #[test]
    fn world_edits_and_new_items() {
        let d = sample();
        assert!(looks(&d));
        let t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        let v = &t.view;
        assert_eq!((&v["World"]["Map"], &v["Survivors"]["1"]["Name"], &v["Survivors"]["1"]["Level"]), (&json!("The Island"), &json!("Player"), &json!(4)));
        assert_eq!(v["Survivors"]["1"]["Items"], json!({ "1": { "Item": "Wood", "Amount": 40, "Stack": 100, "Material": true }, "2": { "Item": "Stone", "Amount": 1, "Stack": 100, "Material": true } }));
        assert_eq!((&v["Creatures"]["1"]["Species"], &v["Creatures"]["1"]["Other levels"], &v["Creatures"]["1"]["Imprint"]), (&json!("Dodo"), &json!(3), &json!(50.0)));
        assert_eq!((&v["Storage"]["1"]["Box"], &v["Storage"]["1"]["Name"]), (&json!("Large Storage Box"), &json!("Metal")));
        assert_eq!(v["New items"].as_object().unwrap().len(), MOST_NEW);
        let mut wild = parse(&d).unwrap();
        wild.set("/Creatures/1/Wild levels/Melee Damage", json!(99)).unwrap();
        assert_eq!(*parse(&wild.to_bytes().unwrap()).unwrap().view, *wild.view);
        let edits = [
            ("/Survivors/1/Items/1/Amount", json!(100)),
            ("/Survivors/1/Points/Health", json!(30)),
            ("/Survivors/1/Points/Fortitude", json!(12)),
            ("/Creatures/1/Wild levels/Melee Damage", json!(254)),
            ("/Creatures/1/Tamed levels/Melee Damage", json!(20)),
            ("/Creatures/1/Imprint", json!(100)),
            ("/Storage/1/Items/1/Amount", json!(300)),
            ("/New items/1", json!("Cementing Paste")),
            ("/New items/3", json!("Wood")),
            ("/New items/4", json!("Wood")),
        ];
        let back = edited(&d, &edits).view;
        for (p, v) in &edits[..7] {
            assert_eq!(back.pointer(p).and_then(Value::as_f64), v.as_f64(), "{p}");
        }
        let held: Vec<(Value, Value)> = back["Survivors"]["1"]["Items"].as_object().unwrap().values().map(|i| (i["Item"].clone(), i["Amount"].clone())).collect();
        assert_eq!(held, [("Wood", 100), ("Stone", 1), ("Cementing Paste", 100), ("Wood", 100), ("Wood", 100)].map(|(n, k)| (json!(n), json!(k))));
        assert_eq!(back["Creatures"]["1"]["Tamed levels"]["Health"], 0);
        assert!(parse(&d).unwrap().set("/Survivors/1/Points/Health", json!(255)).is_err());
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
    }

    #[test]
    fn character_points_and_engrams() {
        let d = character_sample();
        assert!(looks(&d));
        let t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Character"], json!({ "Name": "Player", "Level": 10, "Experience": 420 }));
        assert_eq!((&t.view["Engrams learned"], &t.view["Points"]["Health"]), (&json!(1), &json!(4)));
        assert!(t.view["Engrams"]["Base game"].get("Campfire").is_none());
        let back = edited(&d, &[("/Engram points", json!(5000)), ("/Points/Weight", json!(60)), ("/Points/Health", json!(5)), ("/Engrams/Base game/Pike", json!(true)), ("/Engrams/Base game/Smithy", json!(true))]).view;
        assert_eq!((&back["Engram points"], &back["Points"]["Weight"], &back["Points"]["Health"], &back["Engrams learned"]), (&json!(5000), &json!(60), &json!(5), &json!(3)));
        assert!(back["Engrams"]["Base game"].get("Pike").is_none());
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
    }

    /// Set `ARK_SAVES` to a folder of worlds and character files to try the edits on them.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(dir) = std::env::var("ARK_SAVES") else { return };
        for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
            let d = std::fs::read(&f).unwrap();
            if !looks(&d) {
                println!("{f:?}: not known");
                continue;
            }
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            println!("{f:?}: {} {}", t.editable.len(), serde_json::to_string(&t.view).unwrap().chars().take(600).collect::<String>());
            let edits: Vec<(String, Value)> = if t.view.get("Character").is_some() {
                let mut all = vec![("/Points/Oxygen".to_string(), json!(11)), ("/Engram points".into(), json!(9000))];
                all.extend(t.view["Engrams"].as_object().unwrap().iter().flat_map(|(g, l)| l.as_object().unwrap().keys().map(move |n| (format!("/Engrams/{g}/{}", crate::json_view::pointer_escape(n)), json!(true)))));
                all
            } else {
                let mut all = vec![("/Survivors/1/Points/Crafting Skill".to_string(), json!(11)), ("/New items/1".into(), json!("Cementing Paste")), ("/New items/2".into(), json!("Absorbent Substrate"))];
                if t.view.pointer("/Creatures/1").is_some() {
                    all.push(("/Creatures/1/Tamed levels/Weight".into(), json!(99)));
                }
                all
            };
            for (p, v) in edits {
                t.set(&p, v).unwrap_or_else(|e| panic!("{p}: {e}"));
            }
            let out = t.to_bytes().unwrap();
            assert!(agrees(&t.view, &parse(&out).unwrap().view), "{f:?}");
            std::fs::write(std::env::temp_dir().join(f.file_name().unwrap()).with_extension("edited"), out).unwrap();
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
