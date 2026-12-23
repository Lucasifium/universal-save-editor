//! Stardew Valley's backpack: items put into its slots by name, swapped or taken out.
//!
//! Each slot of `player/items` gets a row under `New items`: the item to put there, how many and
//! at which quality. A slot is written anew only when its item is chosen; everything else in the
//! file stays byte for byte as it was. Only for saves of version 1.6, which know items by id.

use super::sets::{line_indent, text_of};
use crate::i18n::tx;
use super::{Builder, Elem, Leaf};
use serde_json::{json, Map, Value};
use std::sync::{Arc, OnceLock};

/// Kind (Object, Big craftable, Ring, Weapon), id, name and the numbers the game gives a new one.
static TABLE: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| crate::packed_text!("fmt/data/stardew_items.tsv"));

pub const EMPTY: &str = "(empty)";
pub const KEEP: &str = "Keep";
pub const REMOVE: &str = "Remove";
/// The most one stack holds.
pub const STACK: i64 = 999;
/// The game's item qualities and how the file writes them.
pub const QUALITIES: [(&str, i64); 4] = [(tx("Normal"), 0), (tx("Silver"), 1), (tx("Gold"), 2), (tx("Iridium"), 4)];
/// Categories whose items come in qualities: eggs, milk, meat, truffles, sweets, artisan goods,
/// fish, fruit, vegetables, flowers and forage.
const WITH_QUALITY: [i64; 9] = [-4, -5, -6, -17, -18, -26, -75, -79, -81];
/// Bobbers and other tackle never stack.
const TACKLE: i64 = -22;

pub struct Item {
    kind: char,
    id: &'static str,
    pub name: &'static str,
    category: i64,
    rest: Vec<&'static str>,
}

impl Item {
    /// The most a slot holds.
    pub fn stack(&self) -> i64 {
        if matches!(self.kind, 'O' | 'B') && self.category != TACKLE { STACK } else { 1 }
    }

    pub fn has_quality(&self) -> bool {
        self.kind == 'O' && WITH_QUALITY.contains(&self.category)
    }

    /// The name in the file: without the id that tells two items of one name apart here.
    fn own_name(&self) -> &'static str {
        match self.id {
            "Book_Artifact" | "Book_Horse" | "Book_Grass" => self.id,
            id => self.name.strip_suffix(')').and_then(|n| n.strip_suffix(id)).and_then(|n| n.strip_suffix(" (")).unwrap_or(self.name),
        }
    }
}

pub fn items() -> &'static [Item] {
    static ITEMS: OnceLock<Vec<Item>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        TABLE
            .lines()
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                Some(Item { kind: c.first()?.chars().next()?, id: c.get(1)?, name: c.get(2)?, category: c.get(4)?.parse().ok()?, rest: c })
            })
            .collect()
    })
}

pub fn item_named(name: &str) -> Option<&'static Item> {
    items().iter().find(|i| i.name == name)
}

/// What a slot can be given: `first`, then every item A to Z.
fn offered(used: bool) -> Arc<Vec<String>> {
    static LISTS: OnceLock<[Arc<Vec<String>>; 2]> = OnceLock::new();
    let lists = LISTS.get_or_init(|| {
        let mut names: Vec<String> = items().iter().map(|i| i.name.to_string()).collect();
        names.sort_by_key(|n| n.to_lowercase());
        let list = |first: &[&str]| Arc::new(first.iter().map(|s| s.to_string()).chain(names.iter().cloned()).collect::<Vec<_>>());
        [list(&[EMPTY]), list(&[KEEP, REMOVE])]
    });
    lists[usize::from(used)].clone()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Part {
    Item,
    Stack,
    Quality,
}

/// A field of a slot's row.
#[derive(Clone, Copy, Debug)]
pub(super) struct Field {
    slot: usize,
    pub part: Part,
}

/// A slot's element in the file.
#[derive(Clone, Debug)]
struct Slot {
    span: (usize, usize),
    used: bool,
    indent: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct Backpack {
    /// The whole list, from its start tag to its end.
    pub tag: (usize, usize),
    slots: Vec<Slot>,
    unit: String,
    nl: &'static str,
}

/// Adds the rows of the player's slots, for a save of version 1.6.
pub(super) fn add(b: &mut Builder, root: Elem, raw: &[u8], map: &mut Map<String, Value>) -> Option<Backpack> {
    text_of(root.child("gameVersion")?).filter(|v| v.starts_with("1.6"))?;
    let list = root.child("player")?.child("items")?;
    let mut slots = vec![];
    for e in list.children() {
        // A slot holds an item with its type, or is marked as nothing.
        let used = match (e.name(), e.attr("xsi:type"), e.attr("xsi:nil").and_then(|a| a.value)) {
            ("Item", Some(_), None) => true,
            ("Item", None, Some(v)) if v == "true" => false,
            _ => return None,
        };
        slots.push(Slot { span: (e.tag_start(), e.tag_end()), used, indent: line_indent(raw, e.tag_start()) });
    }
    let nl = if crate::fmt::find_bytes(raw, b"\r\n").is_some() { "\r\n" } else { "\n" };
    let outer = line_indent(raw, list.tag_start()).unwrap_or_default();
    let unit = slots.first().and_then(|s| s.indent.as_ref()?.strip_prefix(outer.as_str())).unwrap_or("  ").to_string();
    let mut rows = Map::new();
    for (n, s) in slots.iter().enumerate() {
        let mut row = Map::new();
        for (key, part, now) in [("Item", Part::Item, json!(if s.used { KEEP } else { EMPTY })), ("Stack", Part::Stack, json!(1)), ("Quality", Part::Quality, json!(QUALITIES[0].0))] {
            let id = b.leaves.len();
            b.leaves.push(Leaf::Slot(Field { slot: n, part }));
            b.editable.insert(format!("/New items/{n}/{key}"), id);
            row.insert(key.into(), now);
        }
        rows.insert(n.to_string(), Value::Object(row));
    }
    map.insert("New items".into(), Value::Object(rows));
    Some(Backpack { tag: (list.tag_start(), list.tag_end()), slots, unit, nl })
}

impl Backpack {
    pub fn choices(&self, f: Field) -> Option<Arc<Vec<String>>> {
        match f.part {
            Part::Item => Some(offered(self.slots[f.slot].used)),
            Part::Stack => None,
            Part::Quality => {
                static Q: OnceLock<Arc<Vec<String>>> = OnceLock::new();
                Some(Q.get_or_init(|| Arc::new(QUALITIES.iter().map(|q| q.0.to_string()).collect())).clone())
            }
        }
    }

    pub fn check(&self, f: Field, v: &Value) -> Result<(), String> {
        match self.choices(f) {
            Some(list) if v.as_str().is_some_and(|s| list.iter().any(|n| n == s)) => Ok(()),
            Some(_) => Err("not one of the choices".into()),
            None if v.as_i64().is_some_and(|n| (1..=STACK).contains(&n)) => Ok(()),
            None => Err(format!("Must be a whole number between 1 and {STACK}")),
        }
    }

    /// The new text of every slot that was given something else, with its place in the file. A
    /// count or quality that the slot's new item can't have (or that has no new item) is refused.
    pub fn patch(&self, changes: &[(Field, &Value)]) -> Result<Vec<(usize, usize, Vec<u8>)>, String> {
        let of = |slot: usize, part: Part| changes.iter().find(|(f, _)| f.slot == slot && f.part == part).map(|(_, v)| *v);
        let mut out = vec![];
        for (n, s) in self.slots.iter().enumerate() {
            let what = of(n, Part::Item).and_then(Value::as_str);
            let item = what.and_then(item_named);
            let stack = of(n, Part::Stack).and_then(Value::as_i64).unwrap_or(1);
            let quality = of(n, Part::Quality).and_then(Value::as_str).and_then(|q| QUALITIES.iter().find(|x| x.0 == q)).map_or(0, |q| q.1);
            if stack > item.map_or(1, Item::stack) || quality > 0 && !item.is_some_and(Item::has_quality) {
                return Err(format!("backpack slot {}: that stack or quality doesn't fit the item picked for it", n + 1));
            }
            let text = match item {
                Some(item) => self.element(item, stack, quality, s.indent.as_deref()),
                None if what == Some(REMOVE) => "<Item xsi:nil=\"true\" />".to_string(),
                None => continue,
            };
            out.push((s.span.0, s.span.1, text.into_bytes()));
        }
        Ok(out)
    }

    /// A new item as the game writes it.
    fn element(&self, item: &Item, stack: i64, quality: i64, indent: Option<&str>) -> String {
        let mut w = Writer { out: String::new(), break_at: indent.map(|i| (self.nl, i, self.unit.as_str())), depth: 1 };
        let r = |n: usize| item.rest.get(n).copied().unwrap_or("0");
        let class = match item.kind {
            'W' => "MeleeWeapon",
            'R' => "Ring",
            _ => "Object",
        };
        w.out.push_str(&format!("<Item xsi:type=\"{class}\">"));
        w.all(&[("isLostItem", "false"), ("category", &item.category.to_string()), ("hasBeenInInventory", "true"), ("name", item.own_name())]);
        // Ids that are numbers are also the item's place in its sheet of pictures.
        let sheet = if item.id.parse::<u32>().is_ok() { item.id } else { r(7) };
        if class == "Object" {
            w.one("parentSheetIndex", sheet);
        }
        w.all(&[("itemId", item.id), ("specialItem", "false"), ("isRecipe", "false"), ("quality", &quality.to_string()), ("stack", &stack.to_string()), ("SpecialVariable", "0")]);
        match class {
            "Object" => {
                let big = item.kind == 'B';
                let (outdoors, indoors, lamp) = if big { (r(8), r(9), r(10)) } else { ("false", "false", "false") };
                w.group("tileLocation", &[("X", "0"), ("Y", "0")]);
                w.all(&[("owner", "0"), ("type", r(3)), ("canBeSetDown", "true"), ("canBeGrabbed", "true"), ("isSpawnedObject", "false"), ("questItem", "false"), ("isOn", "true"), ("fragility", "0")]);
                w.all(&[("price", r(5)), ("edibility", r(6)), ("bigCraftable", if big { "true" } else { "false" }), ("setOutdoors", outdoors), ("setIndoors", indoors)]);
                w.all(&[("readyForHarvest", "false"), ("showNextIndex", "false"), ("flipped", "false"), ("isLamp", lamp), ("minutesUntilReady", "0")]);
                w.open("boundingBox");
                w.all(&[("X", "0"), ("Y", "0"), ("Width", "0"), ("Height", "0")]);
                w.group("Location", &[("X", "0"), ("Y", "0")]);
                w.group("Size", &[("X", "0"), ("Y", "0")]);
                w.close("boundingBox");
                w.group("scale", &[("X", "0"), ("Y", "0")]);
                w.all(&[("uses", "0"), ("destroyOvernight", "false")]);
            }
            "Ring" => w.all(&[("price", r(5)), ("indexInTileSheet", sheet)]),
            _ => {
                w.all(&[("initialParentTileIndex", sheet), ("currentParentTileIndex", sheet), ("indexOfMenuItemView", sheet), ("instantUse", "false"), ("isEfficient", "false"), ("animationSpeedModifier", "1")]);
                w.all(&[("upgradeLevel", "0"), ("numAttachmentSlots", "0")]);
                w.line("<attachments />");
                w.all(&[("InitialParentTileIndex", sheet), ("IndexOfMenuItemView", sheet), ("InstantUse", "false"), ("IsEfficient", "false"), ("AnimationSpeedModifier", "1"), ("type", r(3))]);
                w.all(&[("minDamage", r(5)), ("maxDamage", r(6)), ("speed", r(7)), ("addedPrecision", r(8)), ("addedDefense", r(9)), ("addedAreaOfEffect", r(10))]);
                w.all(&[("knockback", r(11)), ("critChance", r(12)), ("critMultiplier", r(13)), ("isOnSpecial", "false")]);
            }
        }
        w.depth = 0;
        w.line("</Item>");
        w.out
    }
}

/// Writes elements one per line, or without breaks where the save has none.
struct Writer<'a> {
    out: String,
    /// Line break, indentation of the slot and of one more level.
    break_at: Option<(&'a str, &'a str, &'a str)>,
    depth: usize,
}

impl Writer<'_> {
    fn line(&mut self, text: &str) {
        if let Some((nl, indent, unit)) = self.break_at {
            self.out.push_str(nl);
            self.out.push_str(indent);
            (0..self.depth).for_each(|_| self.out.push_str(unit));
        }
        self.out.push_str(text);
    }

    fn one(&mut self, name: &str, value: &str) {
        self.line(&format!("<{name}>{}</{name}>", super::escape(value, None)));
    }

    fn all(&mut self, list: &[(&str, &str)]) {
        list.iter().for_each(|(n, v)| self.one(n, v));
    }

    fn open(&mut self, name: &str) {
        self.line(&format!("<{name}>"));
        self.depth += 1;
    }

    fn close(&mut self, name: &str) {
        self.depth -= 1;
        self.line(&format!("</{name}>"));
    }

    fn group(&mut self, name: &str, list: &[(&str, &str)]) {
        self.open(name);
        self.all(list);
        self.close(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::xml::parse;

    const PRETTY: &str = "<SaveGame xmlns:xsi=\"x\">\n  <player>\n    <items>\n      <Item xsi:type=\"Hoe\">\n        <name>Hoe</name>\n        <stack>1</stack>\n      </Item>\n      <Item xsi:nil=\"true\" />\n      <Item xsi:nil=\"true\" />\n    </items>\n    <farmName>F</farmName>\n  </player>\n  <gameVersion>1.6.8</gameVersion>\n</SaveGame>\n";

    #[test]
    fn table_reads_and_names_are_unique() {
        let mut names: Vec<&str> = items().iter().map(|i| i.name).collect();
        assert_eq!(names.len(), TABLE.lines().count());
        names.sort_unstable();
        let n = names.len();
        names.dedup();
        assert_eq!(names.len(), n);
        for i in items() {
            assert_eq!(i.rest.len(), match i.kind { 'O' | 'R' => 8, 'B' => 11, _ => 14 }, "{}", i.name);
        }
        assert_eq!(item_named("Large Egg (174)").unwrap().own_name(), "Large Egg");
        assert_eq!(item_named("Fireworks (Red)").unwrap().own_name(), "Fireworks (Red)");
        assert_eq!(item_named("Trap Bobber").unwrap().stack(), 1);
    }

    #[test]
    fn puts_swaps_and_takes_items() {
        let mut doc = parse(PRETTY).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), PRETTY.as_bytes());
        for (p, v) in [("0/Item", json!(REMOVE)), ("1/Item", json!("Parsnip")), ("1/Stack", json!(40)), ("1/Quality", json!("Iridium")), ("2/Item", json!("Galaxy Sword"))] {
            doc.set(&format!("/New items/{p}"), v).unwrap().expect("exists");
        }
        // An edit inside the item that goes away goes with it.
        doc.set("/SaveGame/player/items/Item/0/stack", json!(2)).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(out.starts_with("<SaveGame xmlns:xsi=\"x\">\n  <player>\n    <items>\n      <Item xsi:nil=\"true\" />\n      <Item xsi:type=\"Object\">\n        <isLostItem>false</isLostItem>\n"), "{out}");
        assert!(out.ends_with("        <isOnSpecial>false</isOnSpecial>\n      </Item>\n    </items>\n    <farmName>F</farmName>\n  </player>\n  <gameVersion>1.6.8</gameVersion>\n</SaveGame>\n"), "{out}");
        let again = parse(&out).unwrap();
        assert!(doc.reshaped() && doc.agrees_with(&again));
        let at = |p: &str| again.view.pointer(&format!("/SaveGame/player/items/Item/{p}")).cloned().unwrap_or_default();
        assert_eq!((at("1/name"), at("1/itemId"), at("1/stack"), at("1/quality")), (json!("Parsnip"), json!(24), json!(40), json!(4)));
        assert_eq!((at("2/itemId"), at("2/stack"), at("2/maxDamage")), (json!(4), json!(1), json!(80)));
        for (p, v) in [("2/Stack", json!(9)), ("0/Quality", json!("Gold"))] {
            let mut doc = parse(PRETTY).unwrap();
            doc.set("/New items/2/Item", json!("Galaxy Sword")).unwrap();
            doc.set(&format!("/New items/{p}"), v).unwrap();
            assert!(doc.to_bytes().is_err(), "{p}");
        }
        assert!(doc.set("/New items/1/Item", json!("Nonsense")).is_err());
        assert!(doc.set("/New items/1/Stack", json!(1000)).is_err());
    }

    #[test]
    fn compact_and_older_saves() {
        let flat: String = PRETTY.lines().map(str::trim).collect();
        let mut doc = parse(&flat).unwrap();
        doc.set("/New items/1/Item", json!("Keg")).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert!(!out.contains('\n') && out.contains("<bigCraftable>true</bigCraftable>"), "{out}");
        assert_eq!(out.len() - flat.len(), out.find("</Item><Item xsi:nil").unwrap() + 7 - flat.find("<Item xsi:nil").unwrap() - "<Item xsi:nil=\"true\" />".len());
        assert!(parse(&PRETTY.replace("1.6.8", "1.5.6")).unwrap().view.get("New items").is_none());
    }

    /// Every item into a public save's empty slot, one after another (SDV_SAMPLE).
    #[test]
    fn real_save_takes_every_item() {
        let Ok(text) = std::fs::read_to_string(std::env::var("SDV_SAMPLE").unwrap_or_default()) else { return };
        let text = text.trim_start_matches('\u{feff}').to_string();
        let mut doc = parse(&text).unwrap();
        let slot = (0..36).find(|n| doc.view.pointer(&format!("/New items/{n}/Item")) == Some(&json!(EMPTY))).unwrap();
        for i in items().iter().step_by(40) {
            doc.set(&format!("/New items/{slot}/Item"), json!(i.name)).unwrap();
            doc.set(&format!("/New items/{slot}/Stack"), json!(i.stack())).unwrap();
            let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
            let again = parse(&out).unwrap();
            assert!(doc.agrees_with(&again), "{}", i.name);
            assert_eq!(again.view.pointer(&format!("/SaveGame/player/items/Item/{slot}/stack")), Some(&json!(i.stack())));
            if let Ok(p) = std::env::var("SDV_OUT") {
                std::fs::write(p, &out).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("PRETTY", PRETTY.as_bytes(), 30);
    }
}
