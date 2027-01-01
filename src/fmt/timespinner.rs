//! Timespinner: orbs, spells, rings, familiars, relics, gear and items the save doesn't have yet.
//!
//! The save is XML. Under `Inventory`, each kind of thing has an element of its own holding an
//! `<Item Key="7" Count="2" />` per thing owned. An orb's spell and ring are attributes of the
//! orb (`Spell="True"`, `Passive="True"`), left out until they are found. Names and numbers from
//! ArchipelagoMW/Archipelago (MIT) and Jarno458/TsRandomizer (facts only).

use super::xml;
use crate::i18n::tx;
use crate::tree::{child, Additions, TreeDoc};
use serde_json::{json, Map, Value};
use std::sync::Arc;

/// Where the tree lists what can be added.
const VIEW: &str = "Add items";
const INVENTORY: &str = "/TimespinnerSave/Inventory";

const ORBS: &[(&str, u8)] = &[
    ("Blue Orb", 1),
    ("Blade Orb", 2),
    ("Fire Orb", 3),
    ("Plasma Orb", 4),
    ("Iron Orb", 5),
    ("Ice Orb", 6),
    ("Wind Orb", 7),
    ("Gun Orb", 8),
    ("Umbra Orb", 9),
    ("Empire Orb", 10),
    ("Eye Orb", 11),
    ("Blood Orb", 12),
    ("Forbidden Tome", 13),
    ("Shattered Orb", 14),
    ("Nether Orb", 15),
    ("Radiant Orb", 16),
];

const SPELLS: &[(&str, u8)] = &[
    ("Aura Blast", 1),
    ("Colossal Blade", 2),
    ("Infernal Flames", 3),
    ("Plasma Geyser", 4),
    ("Colossal Hammer", 5),
    ("Frozen Spires", 6),
    ("Storm Eye", 7),
    ("Arm Cannon", 8),
    ("Dark Flames", 9),
    ("Aura Serpent", 10),
    ("Chaos Blades", 11),
    ("Crimson Vortex", 12),
    ("Djinn Inferno", 13),
    ("Bombardment", 14),
    ("Corruption", 15),
    ("Lightwall", 16),
];

const RINGS: &[(&str, u8)] = &[
    ("Bleak Ring", 1),
    ("Scythe Ring", 2),
    ("Pyro Ring", 3),
    ("Royal Ring", 4),
    ("Shield Ring", 5),
    ("Icicle Ring", 6),
    ("Tailwind Ring", 7),
    ("Economizer Ring", 8),
    ("Dusk Ring", 9),
    ("Star of Lachiem", 10),
    ("Oculus Ring", 11),
    ("Sanguine Ring", 12),
    ("Sun Ring", 13),
    ("Silence Ring", 14),
    ("Shadow Seal", 15),
    ("Hope Ring", 16),
];

const FAMILIARS: &[(&str, u8)] = &[
    ("Meyef", 1),
    ("Griffin", 2),
    ("Merchant Crow", 3),
    ("Kobo", 4),
    ("Sprite", 5),
    ("Demon", 6),
];

/// Without the parts of the Timespinner, the keycards and the pyramid key, which the story hands out.
const RELICS: &[(&str, u8)] = &[
    ("Celestial Sash", 7),
    ("Succubus Hairpin", 8),
    ("Talaria Attachment", 9),
    ("Water Mask", 10),
    ("Gas Mask", 11),
    ("Soul Scanner", 12),
    ("Jewelry Box", 20),
    ("Eternal Brooch", 21),
    ("Wyrm Brooch", 22),
    ("Greed Brooch", 23),
    ("Goddess Brooch", 24),
];

const GEAR: &[(&str, u8)] = &[
    ("Sunglasses", 1),
    ("Security Visor", 2),
    ("Engineer Goggles", 3),
    ("Leather Helmet", 4),
    ("Copper Helmet", 5),
    ("Pointy Hat", 6),
    ("Dragoon Helmet", 7),
    ("Buckle Hat", 8),
    ("Advisor Hat", 9),
    ("Librarian Hat", 10),
    ("Combat Helmet", 11),
    ("Captain's Cap", 12),
    ("Lab Glasses", 13),
    ("Empire Crown", 14),
    ("Viletian Crown", 15),
    ("Eternal Crown", 16),
    ("Old Coat", 33),
    ("Trendy Jacket", 34),
    ("Security Vest", 35),
    ("Leather Jerkin", 36),
    ("Copper Breastplate", 37),
    ("Traveler's Cloak", 38),
    ("Dragoon Armor", 39),
    ("Midnight Cloak", 40),
    ("Advisor Robe", 41),
    ("Librarian Robe", 42),
    ("Military Armor", 43),
    ("Captain's Uniform", 44),
    ("Lab Coat", 45),
    ("Empress Robe", 46),
    ("Princess Dress", 47),
    ("Eternal Coat", 48),
    ("Synthetic Plume", 65),
    ("Cheveur Plume", 66),
    ("Metal Wristband", 67),
    ("Nymph Hairband", 68),
    ("Mother o' Pearl", 69),
    ("Bird Statue", 70),
    ("Chaos Stole", 71),
    ("Pendulum", 72),
    ("Chaos Horn", 73),
    ("Filigree Clasp", 74),
    ("Azure Stole", 75),
    ("Ancient Coin", 76),
    ("Shiny Rock", 77),
    ("Galaxy Earrings", 78),
    ("Selen's Bangle", 79),
    ("Glass Pumpkin", 80),
    ("Gilded Egg", 81),
];

/// Without the one-off items of the side quests.
const ITEMS: &[(&str, u8)] = &[
    ("Potion", 1),
    ("Ether", 2),
    ("Sand Vial", 3),
    ("Hi-Potion", 4),
    ("Hi-Ether", 5),
    ("Sand Bottle", 6),
    ("Berry Pick-Mi-Up", 7),
    ("Berry Pick-Mi-Up+", 8),
    ("Mind Refresh", 9),
    ("Mind Refresh ULTRA", 10),
    ("Antidote", 11),
    ("Chaos Rose", 12),
    ("Warp Shard", 13),
    ("Dream Wisp", 14),
    ("Lachiemi Sun", 16),
    ("Jerky", 17),
    ("Biscuit", 18),
    ("Fried Cheveur", 19),
    ("Sautéed Wyvern Tail", 20),
    ("Unagi Roll", 21),
    ("Cheveur au Vin", 22),
    ("Royal Casserole", 23),
    ("Spaghetti", 24),
    ("Plump Maggot", 25),
    ("Orange Juice", 26),
    ("Filigree Tea", 27),
    ("Empress Cake", 28),
    ("Rotten Tail", 29),
    ("Essence Crystal", 33),
    ("Gold Ring", 34),
    ("Gold Necklace", 35),
    ("Herb", 36),
    ("Mushroom", 37),
    ("Plasma IV Bag", 39),
    ("Cheveur Drumstick", 40),
    ("Wyvern Tail", 41),
    ("Eel Meat", 42),
    ("Cheveur Breast", 43),
    ("Cheveur Feather", 45),
    ("Siren Ink", 46),
    ("Plasma Core", 47),
    ("Silver Ore", 48),
];

/// A group: its name, the element that holds its things, the attribute to give them besides the
/// key, and the things.
type Group = (&'static str, &'static str, &'static str, &'static [(&'static str, u8)]);

const GROUPS: &[Group] = &[
    (tx("Orbs"), "Orbs", "", ORBS),
    (tx("Spells"), "Orbs", "Spell", SPELLS),
    (tx("Rings"), "Orbs", "Passive", RINGS),
    (tx("Familiars"), "Familiars", "", FAMILIARS),
    (tx("Relics"), "Relics", "IsActive", RELICS),
    (tx("Equipment"), "Equipment", "Count", GEAR),
    (tx("Items"), "UseItems", "Count", ITEMS),
];

/// The relics that change how a familiar looks: they join switched off.
const LOOKS: [u8; 2] = [22, 23];

/// A thing on offer.
#[derive(Clone, Copy, Debug)]
struct Add {
    /// The element it belongs in.
    list: &'static str,
    attr: &'static str,
    key: u8,
}

impl Add {
    /// Does it change an entry the save has (an orb's spell or ring) rather than add one?
    fn on_orb(&self) -> bool {
        matches!(self.attr, "Spell" | "Passive")
    }

    /// What it gets besides its key, as the file writes it and as the tree shows it.
    fn attr(&self) -> Option<(&'static str, Value)> {
        match self.attr {
            "Count" => Some(("1", json!(1))),
            "" => None,
            "IsActive" if LOOKS.contains(&self.key) => None,
            _ => Some(("True", json!(true))),
        }
    }
}

/// The things on offer, in the tree's order.
#[derive(Debug)]
struct Adds(Vec<Add>);

impl Adds {
    fn ticked<'a>(&'a self, changes: &'a [(usize, Value)]) -> impl Iterator<Item = &'a Add> {
        changes.iter().filter(|c| c.1 == true).filter_map(|c| self.0.get(c.0))
    }
}

/// The entry with the given key in one of the inventory's lists.
fn entry<'a>(view: &'a Value, list: &str, key: u8) -> Option<(usize, &'a Value)> {
    let items = view.pointer(&format!("{INVENTORY}/{list}/Item"))?.as_array()?;
    items.iter().enumerate().find(|(_, e)| e["@Key"] == key)
}

pub fn looks(t: &str) -> bool {
    t.starts_with("<TimespinnerSave ")
}

/// Reads the save. Every `Item` is a list even when it holds one, so the pointers stay the same.
pub fn parse(text: &str) -> Result<TreeDoc, String> {
    let mut t = xml::parse_with(text, text.as_bytes(), &["Item"])?;
    let (mut groups, mut pointers, mut adds) = (Map::new(), vec![], vec![]);
    for &(group, list, attr, things) in GROUPS {
        if section(text, list).is_none() {
            continue;
        }
        let mut m = Map::new();
        for &(name, key) in things {
            let add = Add { list, attr, key };
            let there = entry(&t.view, list, key);
            // A spell or a ring needs its orb.
            let open = if add.on_orb() { there.is_some_and(|e| e.1.get(format!("@{attr}")).is_none()) } else { there.is_none() };
            if open {
                m.insert(name.to_string(), Value::Bool(false));
                pointers.push(child(&child(&child("", VIEW), group), name));
                adds.push(add);
            }
        }
        if !m.is_empty() {
            groups.insert(group.to_string(), Value::Object(m));
        }
    }
    if !adds.is_empty() {
        t.offer(Map::from_iter([(VIEW.to_string(), Value::Object(groups))]), pointers, Arc::new(Adds(adds)));
    }
    Ok(t)
}

/// Where one of the inventory's lists is in the file: from its start tag to the end of its end
/// tag. `<` never stands inside a value, so a tag is found by its text.
fn section(text: &str, list: &str) -> Option<(usize, usize)> {
    let inventory = text.find("<Inventory ")?;
    let start = inventory + text[inventory..].find(&format!("<{list}"))?;
    let rest = &text[start + 1 + list.len()..];
    let end = if rest.starts_with(" />") { " />".len() } else { rest.starts_with('>').then(|| rest.find(&format!("</{list}>")))?? + list.len() + 3 };
    Some((start, start + 1 + list.len() + end))
}

/// Puts new `<Item />` lines at the end of a list, laid out like the rest of the file.
fn append(text: &mut String, list: &str, lines: &[String]) -> Result<(), String> {
    let (start, end) = section(text, list).ok_or(problem!(Layout, "the inventory isn't laid out as expected"))?;
    let line = text[..start].rfind('\n').map_or(0, |n| n + 1);
    let indent = text[line..start].to_string();
    let nl = match (line, text[..line].ends_with("\r\n")) {
        (0, _) => "",
        (_, true) => "\r\n",
        _ => "\n",
    };
    let pad = if nl.is_empty() { String::new() } else { format!("{nl}{indent}  ") };
    let new: String = lines.iter().map(|l| format!("{pad}{l}")).collect();
    if text[start..end].ends_with("/>") {
        let close = if nl.is_empty() { String::new() } else { format!("{nl}{indent}") };
        text.replace_range(start..end, &format!("<{list}>{new}{close}</{list}>"));
    } else {
        let close = end - list.len() - 3;
        let at = text[..close].trim_end().len();
        text.insert_str(at, &new);
    }
    Ok(())
}

impl Additions for Adds {
    fn check(&self, _n: usize, v: &Value) -> Result<(), String> {
        v.as_bool().map(|_| ()).ok_or_else(|| problem!(OnOff).into())
    }

    fn write(&self, file: Vec<u8>, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut text = String::from_utf8(file).map_err(|_| problem!(Encoding, "this save isn't UTF-8 text"))?;
        let (on_orbs, new): (Vec<&Add>, Vec<&Add>) = self.ticked(changes).partition(|a| a.on_orb());
        for add in on_orbs {
            let (start, end) = section(&text, add.list).ok_or(problem!(Layout, "the inventory isn't laid out as expected"))?;
            let key = format!("<Item Key=\"{}\"", add.key);
            let at = start + text[start..end].find(&key).ok_or(problem!(Layout, "this orb isn't laid out as expected"))? + key.len();
            text.insert_str(at, &format!(" {}=\"True\"", add.attr));
        }
        for list in ["Orbs", "Familiars", "Relics", "UseItems", "Equipment"] {
            let lines: Vec<String> = new
                .iter()
                .filter(|a| a.list == list)
                .map(|a| format!("<Item Key=\"{}\"{} />", a.key, a.attr().map_or(String::new(), |(v, _)| format!(" {}=\"{v}\"", a.attr))))
                .collect();
            if !lines.is_empty() {
                append(&mut text, list, &lines)?;
            }
        }
        Ok(text.into_bytes())
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> bool {
        let (mut want, mut got) = (view.clone(), other.clone());
        for v in [&mut want, &mut got] {
            v.as_object_mut().map(|m| m.remove(VIEW));
        }
        for add in self.ticked(changes) {
            let Some(list) = want.pointer_mut(&format!("{INVENTORY}/{}", add.list)) else { return false };
            if !list.is_object() {
                *list = json!({ "Item": [] }); // it was empty
            }
            let Some(items) = list["Item"].as_array_mut() else { return false };
            let found = items.iter().position(|e| e["@Key"] == add.key);
            let i = found.unwrap_or_else(|| {
                items.push(json!({ "@Key": add.key }));
                items.len() - 1
            });
            if let Some((_, v)) = add.attr() {
                items[i][format!("@{}", add.attr)] = v;
            }
        }
        want == got
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{verified, Content};

    fn save(nl: &str, pad: &str) -> String {
        let lines = [
            (0, r#"<TimespinnerSave Level="1" Money="5">"#),
            (1, r#"<Inventory Familiar="1">"#),
            (2, "<Orbs>"),
            (3, r#"<Item Key="1" Passive="True" Exp="9" />"#),
            (2, "</Orbs>"),
            (2, "<Familiars />"),
            (2, "<Relics>"),
            (3, r#"<Item Key="1" IsActive="True" />"#),
            (2, "</Relics>"),
            (2, "<UseItems>"),
            (3, r#"<Item Key="1" Count="9" />"#),
            (3, r#"<Item Key="16" Count="2" />"#),
            (2, "</UseItems>"),
            (2, "<Equipment />"),
            (1, "</Inventory>"),
            (0, "</TimespinnerSave>"),
        ];
        lines.map(|(d, l)| format!("{}{l}", pad.repeat(d))).join(nl)
    }

    #[test]
    fn new_things_join_the_inventory() {
        for (nl, pad) in [("\r\n", "  "), ("\n", "  "), ("", "")] {
            let d = save(nl, pad);
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d.as_bytes());
            let offered = |t: &TreeDoc, p: &str| t.view.pointer(&format!("/Add items/{p}")).is_some();
            // Owned already, or a spell whose orb isn't there.
            for p in ["Orbs/Blue Orb", "Rings/Bleak Ring", "Spells/Colossal Blade", "Items/Potion"] {
                assert!(!offered(&t, p), "{p}");
            }
            let picks = ["Orbs/Blade Orb", "Spells/Aura Blast", "Familiars/Kobo", "Relics/Water Mask", "Relics/Wyrm Brooch", "Equipment/Pendulum", "Items/Ether"];
            assert!(t.set("/Add items/Orbs/Blade Orb", json!(1)).is_err());
            for p in picks {
                t.set(&format!("/Add items/{p}"), json!(true)).unwrap();
            }
            t.set("/TimespinnerSave/Inventory/UseItems/Item/0/@Count", json!(8)).unwrap();
            let out = String::from_utf8(t.to_bytes().unwrap()).unwrap();
            let at = |d: usize| format!("{nl}{}", pad.repeat(d));
            let want = d
                .replace(r#"Key="1" Passive="True" Exp="9" />"#, &format!(r#"Key="1" Spell="True" Passive="True" Exp="9" />{}<Item Key="2" />"#, at(3)))
                .replace("<Familiars />", &format!(r#"<Familiars>{}<Item Key="4" />{}</Familiars>"#, at(3), at(2)))
                .replace(r#"IsActive="True" />"#, &format!(r#"IsActive="True" />{0}<Item Key="10" IsActive="True" />{0}<Item Key="22" />"#, at(3)))
                .replace(r#"Count="9""#, r#"Count="8""#)
                .replace(r#"Key="16" Count="2" />"#, &format!(r#"Key="16" Count="2" />{}<Item Key="2" Count="1" />"#, at(3)))
                .replace("<Equipment />", &format!(r#"<Equipment>{}<Item Key="72" Count="1" />{}</Equipment>"#, at(3), at(2)));
            assert_eq!(out, want);
            let back = parse(&out).unwrap();
            assert!(picks.iter().all(|p| !offered(&back, p)));
            let tree = |t: &TreeDoc| Content::Tree(Box::new(t.clone()));
            assert!(verified(&tree(&back), &tree(&t)));
            assert!(!verified(&tree(&parse(&d).unwrap()), &tree(&t)));
        }
    }
}
