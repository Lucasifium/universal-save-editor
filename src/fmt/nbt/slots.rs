//! The slots of a Minecraft player: every inventory, armour and ender chest slot with its item,
//! count, damage and enchantments in one shape, whichever way the game version stores them, so
//! that empty slots can be filled and items replaced, removed and enchanted.
//!
//! | Game | item | count | damage | enchantments |
//! |---|---|---|---|---|
//! | Java before 1.13 | `id` | `Count` byte | `Damage` short | `tag.ench`, by number |
//! | Java 1.13 to 1.20.4 | `id` | `Count` byte | `tag.Damage` | `tag.Enchantments`, by name |
//! | Java since 1.20.5 | `id` | `count` int | `components` | `components`, name to level |
//! | Bedrock | `Name` | `Count` byte | `tag.Damage` | `tag.ench`, by number |
//!
//! Java leaves empty slots out of the list. Bedrock keeps them, with an empty name.
//!
//! Before 1.13 the damage of an item that doesn't wear out is its kind: `dye` 4 is lapis lazuli.
//! What a potion is comes from `tag.Potion`, `minecraft:potion_contents` or, on Bedrock, `Damage`.

use super::{get, get_mut, Tag};
use std::collections::HashMap;
use std::sync::OnceLock;

/// The section of the tree these are shown under.
pub const SECTION: &str = "Item slots";
/// Highest enchantment level the game reads.
pub const MAX_LEVEL: i64 = 255;
/// Highest count an item stack can have since Java 1.20.5.
pub const MAX_COUNT: i64 = 99;

/// An item of the game: which versions have it, how it stacks and how long it lasts.
#[derive(Debug)]
pub struct Item {
    pub id: &'static str,
    since: i64,
    until: i64,
    pub stack: i64,
    /// Uses before it breaks; 0 when it doesn't wear out.
    pub durability: i64,
    groups: Vec<&'static str>,
    java: bool,
    bedrock: bool,
}

/// An enchantment, with its usual top level and its numbers where the game stores numbers.
#[derive(Debug)]
pub struct Enchantment {
    pub id: &'static str,
    since: i64,
    until: i64,
    pub max: i64,
    group: &'static str,
    legacy: Option<i64>,
    bedrock: Option<i64>,
}

fn rows(text: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).map(|l| l.split('\t').collect())
}

fn number(s: &str) -> Option<i64> {
    s.parse().ok()
}

/// Every item of Java Edition since 1.13, and the Bedrock ones that aren't blocks.
pub fn items() -> &'static [Item] {
    static ITEMS: OnceLock<Vec<Item>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        rows(crate::packed_text!("fmt/data/minecraft_items.tsv"))
            .map(|r| Item {
                id: r[0],
                since: number(r[1]).unwrap_or(i64::MAX),
                until: number(r[2]).unwrap_or(i64::MAX),
                stack: number(r[3]).unwrap_or(1),
                durability: number(r[4]).unwrap_or(0),
                groups: r[5].split(',').filter(|g| !g.is_empty()).collect(),
                java: r[6].contains('j'),
                bedrock: r[6].contains('b'),
            })
            .collect()
    })
}

pub fn enchantments() -> &'static [Enchantment] {
    static LIST: OnceLock<Vec<Enchantment>> = OnceLock::new();
    LIST.get_or_init(|| {
        rows(include_str!("../data/minecraft_enchantments.tsv"))
            .map(|r| Enchantment {
                id: r[0],
                since: number(r[1]).unwrap_or(0),
                until: number(r[2]).unwrap_or(i64::MAX),
                max: number(r[3]).unwrap_or(1),
                group: r[4],
                legacy: number(r[5]),
                bedrock: number(r[6]),
            })
            .collect()
    })
}

/// An item of Java 1.8 to 1.12, where the damage says which kind of the id it is.
#[derive(Debug)]
pub struct LegacyItem {
    pub id: &'static str,
    pub damage: i64,
    since: i64,
    until: i64,
    pub stack: i64,
    pub name: &'static str,
}

fn legacy_items() -> &'static [LegacyItem] {
    static LIST: OnceLock<Vec<LegacyItem>> = OnceLock::new();
    LIST.get_or_init(|| {
        rows(crate::packed_text!("fmt/data/minecraft_items_legacy.tsv"))
            .map(|r| LegacyItem {
                id: r[0],
                damage: number(r[1]).unwrap_or(0),
                since: number(r[2]).unwrap_or(i64::MAX),
                until: number(r[3]).unwrap_or(i64::MAX),
                stack: number(r[4]).unwrap_or(1),
                name: r[5],
            })
            .collect()
    })
}

/// Potions: the id, Java's first data version with it (none if Bedrock only) and Bedrock's number.
#[rustfmt::skip]
const POTIONS: &[(&str, Option<i64>, Option<i64>)] = &[
    ("water", Some(EFFECT_POTIONS), Some(0)), ("mundane", Some(EFFECT_POTIONS), Some(1)), ("long_mundane", None, Some(2)),
    ("thick", Some(EFFECT_POTIONS), Some(3)), ("awkward", Some(EFFECT_POTIONS), Some(4)),
    ("night_vision", Some(EFFECT_POTIONS), Some(5)), ("long_night_vision", Some(EFFECT_POTIONS), Some(6)),
    ("invisibility", Some(EFFECT_POTIONS), Some(7)), ("long_invisibility", Some(EFFECT_POTIONS), Some(8)),
    ("leaping", Some(EFFECT_POTIONS), Some(9)), ("long_leaping", Some(EFFECT_POTIONS), Some(10)), ("strong_leaping", Some(EFFECT_POTIONS), Some(11)),
    ("fire_resistance", Some(EFFECT_POTIONS), Some(12)), ("long_fire_resistance", Some(EFFECT_POTIONS), Some(13)),
    ("swiftness", Some(EFFECT_POTIONS), Some(14)), ("long_swiftness", Some(EFFECT_POTIONS), Some(15)), ("strong_swiftness", Some(EFFECT_POTIONS), Some(16)),
    ("slowness", Some(EFFECT_POTIONS), Some(17)), ("long_slowness", Some(EFFECT_POTIONS), Some(18)), ("strong_slowness", Some(FLATTENING), Some(42)),
    ("water_breathing", Some(EFFECT_POTIONS), Some(19)), ("long_water_breathing", Some(EFFECT_POTIONS), Some(20)),
    ("healing", Some(EFFECT_POTIONS), Some(21)), ("strong_healing", Some(EFFECT_POTIONS), Some(22)),
    ("harming", Some(EFFECT_POTIONS), Some(23)), ("strong_harming", Some(EFFECT_POTIONS), Some(24)),
    ("poison", Some(EFFECT_POTIONS), Some(25)), ("long_poison", Some(EFFECT_POTIONS), Some(26)), ("strong_poison", Some(EFFECT_POTIONS), Some(27)),
    ("regeneration", Some(EFFECT_POTIONS), Some(28)), ("long_regeneration", Some(EFFECT_POTIONS), Some(29)), ("strong_regeneration", Some(EFFECT_POTIONS), Some(30)),
    ("strength", Some(EFFECT_POTIONS), Some(31)), ("long_strength", Some(EFFECT_POTIONS), Some(32)), ("strong_strength", Some(EFFECT_POTIONS), Some(33)),
    ("weakness", Some(EFFECT_POTIONS), Some(34)), ("long_weakness", Some(EFFECT_POTIONS), Some(35)),
    ("wither", None, Some(36)), ("luck", Some(EFFECT_POTIONS), None),
    ("turtle_master", Some(FLATTENING), Some(37)), ("long_turtle_master", Some(FLATTENING), Some(38)), ("strong_turtle_master", Some(FLATTENING), Some(39)),
    ("slow_falling", Some(FLATTENING), Some(40)), ("long_slow_falling", Some(FLATTENING), Some(41)),
    ("wind_charged", Some(3953), Some(43)), ("weaving", Some(3953), Some(44)), ("oozing", Some(3953), Some(45)), ("infested", Some(3953), Some(46)),
];

/// Is `id` an item that is some potion?
pub fn is_potion(id: &str) -> bool {
    matches!(id.strip_prefix("minecraft:"), Some("potion" | "splash_potion" | "lingering_potion" | "tipped_arrow"))
}

/// The table's entry for an item id, with or without `minecraft:`.
pub fn item(id: &str) -> Option<&'static Item> {
    static BY_ID: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    let by = BY_ID.get_or_init(|| items().iter().enumerate().map(|(i, it)| (it.id, i)).collect());
    let short = id.strip_prefix("minecraft:").unwrap_or(id);
    by.get(short).map(|&i| &items()[i])
}

/// How a player file stores its items.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edition {
    Bedrock,
    /// Java, with the world's data version (0 when the file is too old to have one).
    Java(i64),
}

/// Stands for Java 1.8, which has no data version but already stores item ids as text.
const NAMED_IDS: i64 = 1;
/// Java 1.9, the first to store potions by name.
const EFFECT_POTIONS: i64 = 169;
/// Data versions where Java's storage changed.
const FLATTENING: i64 = 1519;
const COMPONENTS: i64 = 3837;
const FLAT_ENCHANTMENTS: i64 = 4325;

impl Edition {
    /// Can new items be written? Before 1.8 items are numbers only.
    pub fn adds(self) -> bool {
        !matches!(self, Edition::Java(v) if v < NAMED_IDS)
    }
    /// Does an id alone say which item it is? Before 1.13 the damage does too.
    pub fn flat(self) -> bool {
        !matches!(self, Edition::Java(v) if v < FLATTENING)
    }
    /// The items of a version before 1.13; none for the others.
    pub fn legacy(self) -> impl Iterator<Item = &'static LegacyItem> {
        let v = if let (Edition::Java(v), false) = (self, self.flat()) { v } else { i64::MIN };
        legacy_items().iter().filter(move |i| i.since <= v && v < i.until)
    }
    /// Is it an item of the game itself, not of a mod?
    pub fn known(self, id: &str) -> bool {
        item(id).is_some() || id.strip_prefix("minecraft:").is_some_and(|short| self.legacy().any(|i| i.id == short))
    }
    /// The kind of `id` that `damage` stands for before 1.13.
    pub fn legacy_kind(self, id: &str, damage: i64) -> Option<&'static LegacyItem> {
        let short = id.strip_prefix("minecraft:")?;
        // The damage of a tool is wear, not another kind.
        let damage = if item(id).is_some_and(|i| i.durability > 0) { 0 } else { damage };
        self.legacy().find(|i| i.id == short && i.damage == damage)
    }
    /// How many of an item (of the kind `damage`, before 1.13) one stack usually holds.
    pub fn stack_size(self, id: &str, damage: i64) -> Option<i64> {
        self.legacy_kind(id, damage).map(|i| i.stack).or_else(|| item(id).map(|i| i.stack))
    }
    /// The potions of this version, by id with `minecraft:`.
    pub fn potions(self) -> impl Iterator<Item = String> {
        POTIONS.iter().filter(move |(_, java, bedrock)| if let Edition::Java(v) = self { java.is_some_and(|s| s <= v) } else { bedrock.is_some() }).map(|p| format!("minecraft:{}", p.0))
    }
    /// Is `id` an item of this version that is some potion? (Before 1.9 the damage says which.)
    pub fn holds_potion(self, id: &str) -> bool {
        is_potion(id) && !matches!(self, Edition::Java(v) if v < EFFECT_POTIONS)
    }
    fn components(self) -> bool {
        matches!(self, Edition::Java(v) if v >= COMPONENTS)
    }
    /// Enchantments are stored as numbers.
    fn numbered(self) -> bool {
        self == Edition::Bedrock || !self.flat()
    }
    /// Can `it` be stored in this version? (On Bedrock a block needs its block state too, so
    /// only the other items can.)
    fn knows(self, it: &Item) -> bool {
        match self {
            Edition::Bedrock => it.bedrock,
            Edition::Java(v) => self.flat() && it.since <= v && v < it.until,
        }
    }
    /// Is `it` an item to offer: one that is complete with nothing but its id?
    pub fn offers(self, it: &Item) -> bool {
        self.knows(it) && (self == Edition::Bedrock || it.java)
    }
    fn enchantment_number(self, e: &Enchantment) -> Option<i64> {
        if self == Edition::Bedrock { e.bedrock } else { e.legacy }
    }
    pub fn has(self, e: &Enchantment) -> bool {
        match self {
            Edition::Java(v) if self.flat() => e.since <= v && v < e.until,
            // Those 1.9, 1.11 and 1.11.1 brought.
            Edition::Java(v) if v < 1139 => e.legacy.is_some_and(|n| v >= match n { 9 | 70 => EFFECT_POTIONS, 10 | 71 => 819, 22 => 921, _ => 0 }),
            _ => self.enchantment_number(e).is_some(),
        }
    }
    /// The enchantments of this version that suit `item`; all of them for an enchanted book.
    pub fn suitable(self, item_id: &str) -> Vec<&'static Enchantment> {
        let Some(it) = item(item_id) else { return vec![] };
        enchantments().iter().filter(|e| self.has(e) && (it.id == BOOK || it.groups.contains(&e.group))).collect()
    }
    /// The most of `item` one slot may hold.
    pub fn count_limit(self, item_id: &str) -> i64 {
        match (self.components(), item(item_id)) {
            (true, Some(it)) => it.stack,
            (true, None) => MAX_COUNT,
            _ => 127,
        }
    }
}

const BOOK: &str = "enchanted_book";
const POTION: &str = "minecraft:potion_contents";

fn is_book(id: &str) -> bool {
    id.strip_prefix("minecraft:").unwrap_or(id) == BOOK
}

/// What one slot holds. `item` is empty for an empty slot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stack {
    pub item: String,
    pub count: i64,
    pub damage: i64,
    /// Enchantment (without `minecraft:`; `#7` for a number the table doesn't know) and level.
    pub enchantments: Vec<(String, i64)>,
    /// Which potion it is (`minecraft:strong_healing`, or `#50` for a number the table doesn't
    /// know), for the items that are one.
    pub potion: String,
}

/// Enchantments as one line of text: `sharpness 5, unbreaking 3`.
pub fn text(list: &[(String, i64)]) -> String {
    list.iter().map(|(n, l)| format!("{n} {l}")).collect::<Vec<_>>().join(", ")
}

pub fn from_text(s: &str) -> Result<Vec<(String, i64)>, String> {
    let mut out: Vec<(String, i64)> = vec![];
    for part in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (name, level) = part.rsplit_once(' ').ok_or("write each enchantment as its name and level, like sharpness 5")?;
        let name = name.trim();
        let name = name.strip_prefix("minecraft:").unwrap_or(name).to_string();
        let level = level.parse().map_err(|_| "the level: this must be a whole number".to_string())?;
        if out.iter().any(|(n, _)| *n == name) {
            return Err(format!("{name} is there twice"));
        }
        out.push((name, level));
    }
    Ok(out)
}

/// Where a slot's item is kept.
#[derive(Clone, Debug)]
enum Home {
    /// In a list of items that each say their slot.
    List { list: Vec<usize>, slot: i8 },
    /// Under a name in the player's `equipment` (Java since 1.21.5).
    Equipment(&'static str),
    /// Always there, empty or not (Bedrock).
    Fixed,
}

#[derive(Clone, Debug)]
pub struct Slot {
    /// Pointer of the slot's row under `/Item slots`.
    pub row: String,
    home: Home,
    /// Path to the item, when the slot isn't empty.
    pub at: Option<Vec<usize>>,
    /// Where the tree shows that item.
    pub pointer: Option<String>,
    pub was: Stack,
}

impl Slot {
    /// The item has enchantments a line of text can't hold, such as one of them twice: they stay
    /// as they are unless the item is replaced.
    pub fn enchantments_fixed(&self) -> bool {
        from_text(&text(&self.was.enchantments)).ok().as_ref() != Some(&self.was.enchantments)
    }
}

#[derive(Clone, Debug)]
pub struct Slots {
    pub edition: Edition,
    player: Vec<usize>,
    pub slots: Vec<Slot>,
    /// Items no slot shows because another one has the same slot number.
    doubled: usize,
}

fn field<'a>(t: &'a Tag, key: &str) -> Option<(usize, &'a Tag)> {
    let Tag::Compound(f) = t else { return None };
    f.iter().position(|(k, _)| k == key).map(|i| (i, &f[i].1))
}

fn value<'a>(t: &'a Tag, key: &str) -> Option<&'a Tag> {
    field(t, key).map(|(_, v)| v)
}

fn int(t: &Tag) -> Option<i64> {
    match t {
        Tag::Byte(v) => Some(i64::from(*v)),
        Tag::Short(v) => Some(i64::from(*v)),
        Tag::Int(v) => Some(i64::from(*v)),
        Tag::Long(v) => Some(*v),
        _ => None,
    }
}

fn string(t: &Tag) -> Option<&str> {
    if let Tag::String(s) = t { Some(s) } else { None }
}

fn child(path: &[usize], i: usize) -> Vec<usize> {
    let mut p = path.to_vec();
    p.push(i);
    p
}

/// Sets `key` in a compound, keeping the type a number is already stored with.
fn put(t: &mut Tag, key: &str, v: Tag) -> Result<(), String> {
    let Tag::Compound(f) = t else { return Err("an item isn't stored as expected".into()) };
    match f.iter_mut().find(|(k, _)| k == key) {
        Some((_, old)) => match (int(old), int(&v)) {
            (Some(_), Some(n)) => super::set(old, None, &n.into())?,
            _ => *old = v,
        },
        None => f.push((key.to_string(), v)),
    }
    Ok(())
}

fn remove(t: &mut Tag, key: &str) {
    if let Tag::Compound(f) = t {
        f.retain(|(k, _)| k != key);
    }
}

/// The compound under `key`, made if it isn't there.
fn section<'a>(t: &'a mut Tag, key: &str) -> Result<&'a mut Tag, String> {
    let Tag::Compound(f) = t else { return Err("an item isn't stored as expected".into()) };
    let i = f.iter().position(|(k, _)| k == key).unwrap_or_else(|| {
        f.push((key.to_string(), Tag::Compound(vec![])));
        f.len() - 1
    });
    match &mut f[i].1 {
        t @ Tag::Compound(_) => Ok(t),
        _ => Err(format!("the item's {key} isn't stored as expected")),
    }
}

/// Drops `key` when it is an empty compound: an item with an empty one doesn't stack.
fn prune(t: &mut Tag, key: &str) {
    if matches!(value(t, key), Some(Tag::Compound(f)) if f.is_empty()) {
        remove(t, key);
    }
}

impl Edition {
    fn id_key(self) -> &'static str {
        if self == Edition::Bedrock { "Name" } else { "id" }
    }
    pub fn count_key(self) -> &'static str {
        if self.components() { "count" } else { "Count" }
    }
    /// Where an item's damage is: the compound's key, if it is in one, and its own.
    fn damage_key(self) -> (Option<&'static str>, &'static str) {
        match self {
            _ if self.components() => (Some("components"), "minecraft:damage"),
            Edition::Java(_) if !self.flat() => (None, "Damage"),
            _ => (Some("tag"), "Damage"),
        }
    }
    fn enchantments_key(self, id: &str) -> (&'static str, &'static str) {
        match (self, is_book(id)) {
            (Edition::Bedrock, _) => ("tag", "ench"),
            (_, true) if self.components() => ("components", "minecraft:stored_enchantments"),
            _ if self.components() => ("components", "minecraft:enchantments"),
            (_, true) => ("tag", "StoredEnchantments"),
            _ if self.flat() => ("tag", "Enchantments"),
            _ => ("tag", "ench"),
        }
    }

    fn enchantment_name(self, id: &Tag) -> Option<String> {
        match id {
            Tag::String(s) => Some(s.strip_prefix("minecraft:").unwrap_or(s).to_string()),
            n => {
                let n = int(n)?;
                Some(enchantments().iter().find(|e| self.enchantment_number(e) == Some(n)).map_or_else(|| format!("#{n}"), |e| e.id.to_string()))
            }
        }
    }

    /// An enchantment's id as this version stores it.
    fn enchantment_id(self, name: &str) -> Result<Tag, String> {
        if !self.numbered() {
            return Ok(Tag::String(if name.contains(':') { name.to_string() } else { format!("minecraft:{name}") }));
        }
        let n = match name.strip_prefix('#') {
            Some(n) => n.parse().ok(),
            None => enchantments().iter().find(|e| e.id == name).and_then(|e| self.enchantment_number(e)).and_then(|n| i16::try_from(n).ok()),
        };
        n.map(Tag::Short).ok_or_else(|| format!("{name} isn't an enchantment of this version"))
    }

    /// The enchantments of an item, each with the path of its level below the item.
    pub(super) fn read_enchantments(self, it: &Tag, id: &str) -> Vec<(String, i64, Vec<usize>)> {
        let (outer, key) = self.enchantments_key(id);
        let Some((o, list)) = field(it, outer).and_then(|(o, t)| field(t, key).map(|(i, l)| (vec![o, i], l))) else { return vec![] };
        match list {
            Tag::List(_, l) => l
                .iter()
                .enumerate()
                .filter_map(|(i, e)| {
                    let (at, level) = field(e, "lvl")?;
                    Some((self.enchantment_name(value(e, "id")?)?, int(level)?, [&o[..], &[i, at]].concat()))
                })
                .collect(),
            Tag::Compound(_) => {
                // 1.20.5 to 1.21.4 keep the levels one compound further in.
                let (o, map) = match field(list, "levels") {
                    Some((i, m @ Tag::Compound(_))) => (child(&o, i), m),
                    _ => (o, list),
                };
                let Tag::Compound(f) = map else { return vec![] };
                f.iter()
                    .enumerate()
                    .filter_map(|(i, (k, v))| Some((k.strip_prefix("minecraft:").unwrap_or(k).to_string(), int(v)?, child(&o, i))))
                    .collect()
            }
            _ => vec![],
        }
    }

    /// Path of an item's stored damage, below the item.
    pub(super) fn damage_at(self, it: &Tag) -> Option<Vec<usize>> {
        let (outer, key) = self.damage_key();
        let (path, t) = match outer {
            Some(o) => field(it, o).map(|(i, t)| (vec![i], t))?,
            None => (vec![], it),
        };
        field(t, key).filter(|(_, v)| int(v).is_some()).map(|(i, _)| child(&path, i))
    }

    /// Where a potion's id is, below the item (Java).
    pub(super) fn potion_at(self, it: &Tag) -> Option<Vec<usize>> {
        let text = |t: &Tag| matches!(t, Tag::String(_));
        if self.components() {
            let (c, t) = field(it, "components")?;
            let (p, t) = field(t, POTION)?;
            // Either the contents with the potion in them, or only the potion.
            return match t {
                Tag::String(_) => Some(vec![c, p]),
                t => field(t, "potion").filter(|(_, t)| text(t)).map(|(i, _)| vec![c, p, i]),
            };
        }
        let (i, t) = field(it, "tag").filter(|_| self != Edition::Bedrock)?;
        field(t, "Potion").filter(|(_, t)| text(t)).map(|(j, _)| vec![i, j])
    }

    fn read_potion(self, it: &Tag, id: &str) -> String {
        if !self.holds_potion(id) {
            return String::new();
        }
        if self == Edition::Bedrock {
            let n = value(it, "Damage").and_then(int).unwrap_or(0);
            return POTIONS.iter().find(|p| p.2 == Some(n)).map_or_else(|| format!("#{n}"), |p| format!("minecraft:{}", p.0));
        }
        self.potion_at(it).and_then(|p| string(get(it, &p)?)).unwrap_or_default().to_string()
    }

    fn write_potion(self, it: &mut Tag, want: &Stack) -> Result<(), String> {
        if !self.holds_potion(&want.item) || self.read_potion(it, &want.item) == want.potion {
            return Ok(());
        }
        if self == Edition::Bedrock {
            let n = match want.potion.strip_prefix('#') {
                Some(n) => n.parse().ok(),
                None => POTIONS.iter().find(|p| want.potion.strip_prefix("minecraft:") == Some(p.0)).and_then(|p| p.2).and_then(|n| i16::try_from(n).ok()),
            };
            return put(it, "Damage", Tag::Short(n.ok_or(problem!(Version, "this version of the game doesn't have that potion"))?));
        }
        let new = Tag::String(want.potion.clone());
        match self.potion_at(it).and_then(|p| get_mut(it, &p)) {
            Some(old) => *old = new,
            None if self.components() => put(section(section(it, "components")?, POTION)?, "potion", new)?,
            None => put(section(it, "tag")?, "Potion", new)?,
        }
        Ok(())
    }

    fn read(self, it: &Tag) -> Option<Stack> {
        let id = string(value(it, self.id_key())?)?.to_string();
        if id.is_empty() {
            return None;
        }
        Some(Stack {
            count: value(it, self.count_key()).and_then(int).unwrap_or(1),
            damage: self.damage_at(it).and_then(|p| int(get(it, &p)?)).unwrap_or(0),
            enchantments: self.read_enchantments(it, &id).into_iter().map(|(n, l, _)| (n, l)).collect(),
            potion: self.read_potion(it, &id),
            item: id,
        })
    }

    /// Changes the item `it` from `was` to `want`.
    fn change(self, it: &mut Tag, was: &Stack, want: &Stack) -> Result<(), String> {
        let wears = |id: &str| item(id).is_some_and(|i| i.durability > 0);
        if want.item != was.item {
            // Between two tools (or to an item of a mod) the item keeps what else it had, such as
            // its name; anything else starts as a plain new item.
            if !(wears(&was.item) && wears(&want.item)) && self.known(&want.item) {
                remove(it, "tag");
                remove(it, "components");
            } else {
                let (outer, key) = self.enchantments_key(&was.item);
                if (outer, key) != self.enchantments_key(&want.item) && value(it, outer).is_some() {
                    remove(section(it, outer)?, key);
                }
            }
            if self == Edition::Bedrock {
                // Its block, and which kind of it (the colour, the potion), are the old item's.
                remove(it, "Block");
                put(it, "Damage", Tag::Short(0))?;
            }
            put(it, self.id_key(), Tag::String(want.item.clone()))?;
        }
        if want.count != value(it, self.count_key()).and_then(int).unwrap_or(1) {
            put(it, self.count_key(), if self.components() { Tag::Int(want.count as i32) } else { Tag::Byte(i8::try_from(want.count).map_err(|_| "The count: this must be a number from 1 to 127")?) })?;
        }
        let has = self.damage_at(it).and_then(|p| int(get(it, &p)?)).unwrap_or(0);
        if want.damage != has {
            let n = i32::try_from(want.damage).map_err(|_| "that much damage can't be stored")?;
            match self.damage_key() {
                (Some(outer), key) => put(section(it, outer)?, key, Tag::Int(n))?,
                (None, key) => put(it, key, Tag::Short(n as i16))?,
            }
        }
        self.write_potion(it, want)?;
        self.write_enchantments(it, want)?;
        prune(it, "tag");
        prune(it, "components");
        Ok(())
    }

    fn write_enchantments(self, it: &mut Tag, want: &Stack) -> Result<(), String> {
        let has = self.read_enchantments(it, &want.item);
        if has.len() == want.enchantments.len() && has.iter().zip(&want.enchantments).all(|((n, l, _), (wn, wl))| n == wn && l == wl) {
            return Ok(());
        }
        let (outer, key) = self.enchantments_key(&want.item);
        if want.enchantments.is_empty() {
            remove(section(it, outer)?, key);
            return Ok(());
        }
        let level = |l: i64| i32::try_from(l).map_err(|_| "that level can't be stored".to_string());
        let gone = |name: &str| !want.enchantments.iter().any(|(n, _)| n == name);
        let outer = section(it, outer)?;
        if self.components() {
            let flat = matches!(self, Edition::Java(v) if v >= FLAT_ENCHANTMENTS);
            let new = value(outer, key).is_none();
            let mut map = section(outer, key)?;
            if value(map, "levels").is_some() || (new && !flat) {
                map = section(map, "levels")?;
            }
            if let Tag::Compound(f) = map {
                f.retain(|(k, _)| !gone(k.strip_prefix("minecraft:").unwrap_or(k)));
            }
            for (n, l) in &want.enchantments {
                put(map, &if n.contains(':') { n.clone() } else { format!("minecraft:{n}") }, Tag::Int(level(*l)?))?;
            }
            return Ok(());
        }
        if value(outer, key).is_none() {
            put(outer, key, Tag::List(10, vec![]))?;
        }
        let Some((i, _)) = field(outer, key) else { return Err("the item's enchantments can't be stored".into()) };
        let Some(Tag::List(kind, list)) = get_mut(outer, &[i]) else { return Err("the item's enchantments aren't stored as expected".into()) };
        *kind = 10;
        let name = |e: &Tag| value(e, "id").and_then(|id| self.enchantment_name(id));
        list.retain(|e| name(e).is_none_or(|n| !gone(&n)));
        for (n, l) in &want.enchantments {
            let l = i16::try_from(*l).map_err(|_| "that level can't be stored")?;
            match list.iter_mut().find(|e| name(e).as_deref() == Some(n)) {
                Some(e) => put(e, "lvl", Tag::Short(l))?,
                None => list.push(Tag::Compound(vec![("id".into(), self.enchantment_id(n)?), ("lvl".into(), Tag::Short(l))])),
            }
        }
        Ok(())
    }

    /// A new item for `slot` (none for equipment, which doesn't say its slot).
    fn new_item(self, slot: Option<i8>, want: &Stack) -> Result<Tag, String> {
        let mut f = vec![];
        if let Some(s) = slot {
            f.push(("Slot".to_string(), Tag::Byte(s)));
        }
        f.push((self.id_key().to_string(), Tag::String(want.item.clone())));
        f.push((self.count_key().to_string(), if self.components() { Tag::Int(1) } else { Tag::Byte(1) }));
        if !self.flat() {
            f.push(("Damage".to_string(), Tag::Short(0)));
        }
        let mut t = Tag::Compound(f);
        self.change(&mut t, &Stack { item: want.item.clone(), ..Stack::default() }, want)?;
        Ok(t)
    }
}

const ARMOUR: [(&str, i8, &str); 5] = [("Head", 103, "head"), ("Chest", 102, "chest"), ("Legs", 101, "legs"), ("Feet", 100, "feet"), ("Off hand", -106, "offhand")];

/// Finds the player and their slots; `None` when the file has no player with an inventory.
pub(super) fn find(root: &Tag, little_endian: bool) -> Option<Slots> {
    let player: Vec<usize> = match field(root, "Data").and_then(|(i, d)| field(d, "Player").map(|(j, _)| vec![i, j])) {
        Some(p) => p,
        None => vec![],
    };
    let p = get(root, &player)?;
    let (inventory, Tag::List(kind, items)) = field(p, "Inventory")? else { return None };
    if !(*kind == 10 || items.is_empty()) {
        return None;
    }
    if little_endian {
        if value(p, "identifier").and_then(string) != Some("minecraft:player") {
            return None;
        }
        return Some(bedrock(p));
    }
    if value(p, "foodLevel").is_none() && value(p, "playerGameType").is_none() {
        return None;
    }
    let version = value(p, "DataVersion").or_else(|| value(value(root, "Data")?, "DataVersion")).and_then(int).unwrap_or(0);
    // Snapshots between two versions: go by how the items themselves are stored.
    let spelled = |key: &str| items.iter().any(|it| value(it, key).is_some());
    // Java 1.8 has no data version, but unlike the ones before it stores ids as text.
    let ender = field(p, "EnderItems").and_then(|(_, t)| if let Tag::List(_, l) = t { Some(&l[..]) } else { None }).unwrap_or_default();
    let ids: Vec<bool> = items.iter().chain(ender).filter_map(|it| value(it, "id")).map(|id| string(id).is_some()).collect();
    let version = if version == 0 && !ids.is_empty() && ids.iter().all(|t| *t) { NAMED_IDS } else { version };
    let edition = Edition::Java(match (spelled("count"), spelled("Count")) {
        (true, false) => version.max(COMPONENTS),
        (false, true) => version.min(COMPONENTS - 1),
        _ => version,
    });
    let mut slots = vec![];
    let listed = |list: Vec<usize>, items: &[Tag], row: String, slot: i8| {
        let i = items.iter().position(|it| value(it, "Slot").and_then(int) == Some(i64::from(slot)));
        let was = i.and_then(|i| edition.read(&items[i]));
        Slot { row, pointer: None, at: i.filter(|_| was.is_some()).map(|i| child(&list, i)), was: was.unwrap_or_default(), home: Home::List { list, slot } }
    };
    let list = child(&player, inventory);
    for s in 0..36i8 {
        slots.push(listed(list.clone(), items, format!("Inventory/{s}"), s));
    }
    let equipment = field(p, "equipment");
    for (name, slot, key) in ARMOUR {
        let s = listed(list.clone(), items, format!("Armour/{name}"), slot);
        if s.at.is_some() || !(equipment.is_some() || version >= FLAT_ENCHANTMENTS) {
            slots.push(s);
            continue;
        }
        let found = equipment.and_then(|(e, t)| field(t, key).map(|(i, it)| (child(&child(&player, e), i), edition.read(it))));
        let (at, was) = match found {
            Some((at, Some(was))) => (Some(at), was),
            _ => (None, Stack::default()),
        };
        slots.push(Slot { row: s.row, home: Home::Equipment(key), at, pointer: None, was });
    }
    if let Some((e, Tag::List(kind, items))) = field(p, "EnderItems") {
        if *kind == 10 || items.is_empty() {
            for s in 0..27i8 {
                slots.push(listed(child(&player, e), items, format!("Ender chest/{s}"), s));
            }
        }
    }
    let mut found = Slots { edition, player, slots, doubled: 0 };
    found.doubled = found.count_doubled(root);
    Some(found)
}

fn bedrock(p: &Tag) -> Slots {
    let mut slots = vec![];
    let mut add = |list: &str, name: &dyn Fn(usize) -> Option<String>| {
        let Some((l, Tag::List(10, items))) = field(p, list) else { return };
        // An entry without a name tag isn't one this could empty or fill, and the rows would no
        // longer be in step with the slots without it.
        if !items.iter().all(|it| value(it, "Name").is_some() && value(it, "Count").is_some()) {
            return;
        }
        for (i, it) in items.iter().enumerate() {
            if let Some(row) = name(i) {
                let was = Edition::Bedrock.read(it).filter(|s| s.count > 0).unwrap_or_default();
                slots.push(Slot { row, home: Home::Fixed, at: Some(vec![l, i]), pointer: None, was });
            }
        }
    };
    add("Inventory", &|i| Some(format!("Inventory/{i}")));
    add("Armor", &|i| ARMOUR[..4].get(i).map(|a| format!("Armour/{}", a.0)));
    add("Offhand", &|i| (i == 0).then(|| "Armour/Off hand".to_string()));
    add("EnderChestInventory", &|i| Some(format!("Ender chest/{i}")));
    Slots { edition: Edition::Bedrock, player: vec![], slots, doubled: 0 }
}

impl Slots {
    /// Writes the wanted stacks (by index into `slots`) and checks that they read back.
    pub(super) fn apply(&self, root: &mut Tag, wanted: &[(usize, Stack)], little_endian: bool) -> Result<(), String> {
        const MISSING: &str = "couldn't locate an edited slot";
        let ed = self.edition;
        let mut emptied: Vec<Vec<usize>> = vec![];
        let mut wanted = wanted.to_vec();
        for (i, want) in &mut wanted {
            let slot = &self.slots[*i];
            if let (Some(at), true) = (&slot.at, slot.enchantments_fixed() && want.item == slot.was.item) {
                want.enchantments = get(root, at).and_then(|it| ed.read(it)).ok_or(MISSING)?.enchantments;
            }
        }
        let wanted = &wanted;
        for (i, want) in wanted {
            let slot = &self.slots[*i];
            match (&slot.at, want.item.is_empty()) {
                (Some(at), true) if matches!(slot.home, Home::Fixed) => {
                    let it = get_mut(root, at).ok_or(MISSING)?;
                    ["tag", "Block"].iter().for_each(|k| remove(it, k));
                    put(it, "Name", Tag::String(String::new()))?;
                    put(it, "Count", Tag::Byte(0))?;
                    put(it, "Damage", Tag::Short(0))?;
                }
                (Some(at), true) => emptied.push(at.clone()),
                (Some(at), false) => {
                    let it = get_mut(root, at).ok_or(MISSING)?;
                    // The levels may already have been set one by one: start from what is there.
                    let was = ed.read(it).unwrap_or_default();
                    ed.change(it, &was, want)?;
                }
                (None, true) => {}
                (None, false) => match &slot.home {
                    Home::List { list, slot } => {
                        let new = ed.new_item(Some(*slot), want)?;
                        let Some(Tag::List(kind, items)) = get_mut(root, list) else { return Err(MISSING.into()) };
                        *kind = 10;
                        items.push(new);
                    }
                    Home::Equipment(key) => {
                        let new = ed.new_item(None, want)?;
                        let player = get_mut(root, &self.player).ok_or(MISSING)?;
                        put(section(player, "equipment")?, key, new)?;
                    }
                    Home::Fixed => return Err(MISSING.into()),
                },
            }
        }
        // Last to first, so the places of the others still hold.
        emptied.sort();
        for at in emptied.iter().rev() {
            let (Some((&i, parent)), true) = (at.split_last(), !at.is_empty()) else { return Err(MISSING.into()) };
            match get_mut(root, parent) {
                Some(Tag::List(kind, items)) if i < items.len() => {
                    items.remove(i);
                    if items.is_empty() {
                        *kind = 0;
                    }
                }
                Some(Tag::Compound(f)) if i < f.len() => {
                    f.remove(i);
                }
                _ => return Err(MISSING.into()),
            }
        }
        let after = find(root, little_endian).ok_or(problem!(Damaged, "the player can't be read after the change"))?;
        for (i, want) in wanted {
            let sorted = |s: &Stack| {
                let mut s = s.clone();
                s.enchantments.sort();
                s
            };
            let now = after.slots.iter().find(|s| s.row == self.slots[*i].row).map(|s| sorted(&s.was));
            if now != Some(sorted(want)) {
                return Err(problem!(WrongPlace, fmt "slot {} can't hold that item; nothing was written", self.slots[*i].row));
            }
        }
        if after.doubled > self.doubled {
            return Err("two items would share a slot; nothing was written".into());
        }
        Ok(())
    }

    fn count_doubled(&self, root: &Tag) -> usize {
        let mut lists: Vec<&Vec<usize>> = self.slots.iter().filter_map(|s| if let Home::List { list, .. } = &s.home { Some(list) } else { None }).collect();
        lists.dedup();
        lists
            .iter()
            .filter_map(|l| if let Tag::List(_, items) = get(root, l)? { Some(items) } else { None })
            .map(|items| {
                let mut seen: Vec<i64> = items.iter().filter_map(|i| value(i, "Slot").and_then(int)).collect();
                let all = seen.len();
                seen.sort_unstable();
                seen.dedup();
                all - seen.len()
            })
            .sum()
    }

    /// Checks a new item id for slot `i`.
    pub fn check_item(&self, i: usize, id: &str) -> Result<(), String> {
        if id == self.slots[i].was.item || id.is_empty() {
            return Ok(());
        }
        let part = |s: &str, more: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-.".contains(c) || more.contains(c));
        let Some((space, name)) = id.split_once(':').filter(|(a, b)| part(a, "") && part(b, "/")) else {
            return Err("an item id looks like minecraft:diamond".into());
        };
        if !self.edition.adds() {
            return if self.slots[i].at.is_some() { Ok(()) } else { Err("items can only be added to saves from Java 1.8 or later".into()) };
        }
        if !self.edition.flat() {
            let known = space != "minecraft" || self.edition.legacy().any(|it| it.id == name);
            return if known { Ok(()) } else { Err(problem!(NotInGame, fmt "this version of the game has no item called {name} that can be added here")) };
        }
        if space == "minecraft" && !item(name).is_some_and(|it| self.edition.knows(it)) {
            return Err(problem!(NotInGame, fmt "this version of the game has no item called {name} that can be added here"));
        }
        Ok(())
    }

    /// Checks a potion for an item `id`.
    pub fn check_potion(&self, id: &str, potion: &str) -> Result<(), String> {
        if !self.edition.holds_potion(id) {
            return if potion.is_empty() { Ok(()) } else { Err("this item isn't a potion".into()) };
        }
        if self.edition.potions().any(|p| p == potion) {
            return Ok(());
        }
        Err(problem!(NotInGame, fmt "this version of the game has no potion called {potion}"))
    }

    /// Checks an enchantment list for slot `i` holding `item_id`.
    pub fn check_enchantments(&self, i: usize, list: &[(String, i64)]) -> Result<(), String> {
        let was = &self.slots[i].was.enchantments;
        for (name, level) in list {
            let before = was.iter().find(|(n, _)| n == name);
            if before.is_some_and(|(_, l)| l == level) {
                continue;
            }
            if !(1..=MAX_LEVEL).contains(level) {
                return Err(format!("the level: this must be a number from 1 to {MAX_LEVEL}"));
            }
            let known = enchantments().iter().any(|e| e.id == name && self.edition.has(e));
            let modded = !self.edition.numbered() && name.contains(':') && !name.contains(char::is_whitespace);
            if before.is_none() && !known && !modded {
                return Err(problem!(NotInGame, fmt "this version of the game has no enchantment called {name}"));
            }
        }
        Ok(())
    }
}
