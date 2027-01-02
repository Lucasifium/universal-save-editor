//! Solasta: Crown of the Magister saves (`.sav`), after their gzip layer.
//!
//! The file is a tree. A child is `name, i32 size, body`, where the size counts itself. A body is
//! `i32 size, fields`, again counting itself, followed by children up to its end. A field is
//! `i32 size, name, value`. Strings are .NET's: a length in seven-bit groups, then UTF-8. A list is
//! a `Count` field and that many children; a dictionary puts each key in front of a child called
//! `Value`.
//!
//! The party is at `Game/Campaign/Party`. A hero's or item's attributes keep their own limits, and
//! a base value beside the value in use. There is no checksum, and numbers have a fixed width, so
//! they are changed in place.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};

pub const KIND: &str = "Solasta save";
const COINS: [&str; 5] = ["Platinum", "Gold", "Electrum", "Silver", "Copper"];
const ABILITIES: [&str; 6] = ["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"];

/// A stretch of the file: a child's or a field's body.
#[derive(Clone, Copy)]
struct Span {
    from: usize,
    to: usize,
}

fn i32_at(d: &[u8], at: usize) -> Option<i64> {
    Some(i32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?).into())
}

fn text(d: &[u8], at: usize, end: usize) -> Option<(&str, usize)> {
    let (mut len, mut shift, mut at) = (0usize, 0, at);
    loop {
        let b = *d.get(..end)?.get(at)?;
        at += 1;
        len |= usize::from(b & 0x7f) << shift;
        shift += 7;
        if b < 0x80 {
            break;
        }
        if shift > 21 {
            return None;
        }
    }
    let to = at.checked_add(len).filter(|t| *t <= end)?;
    Some((std::str::from_utf8(&d[at..to]).ok()?, to))
}

/// A size at `at` that counts itself: the end of what it covers.
fn sized(d: &[u8], at: usize, end: usize) -> Option<usize> {
    let size = usize::try_from(i32_at(d, at)?).ok().filter(|n| *n >= 4)?;
    at.checked_add(size).filter(|to| *to <= end)
}

/// The child at `at`: its name and body, and where the next one starts.
fn child(d: &[u8], at: usize, end: usize) -> Option<(&str, Span)> {
    let (name, p) = text(d, at, end)?;
    Some((name, Span { from: p + 4, to: sized(d, p, end)? }))
}

impl Span {
    fn children<'a>(self, d: &'a [u8]) -> impl Iterator<Item = (&'a str, Span)> + 'a {
        let mut at = sized(d, self.from, self.to);
        std::iter::from_fn(move || {
            let (name, body) = child(d, at?, self.to)?;
            at = Some(body.to);
            Some((name, body))
        })
    }

    fn child(self, d: &[u8], name: &str) -> Option<Span> {
        self.children(d).find(|c| c.0 == name).map(|c| c.1)
    }

    fn path(self, d: &[u8], names: &[&str]) -> Option<Span> {
        names.iter().try_fold(self, |s, n| s.child(d, n))
    }

    fn field(self, d: &[u8], name: &str) -> Option<Span> {
        let end = sized(d, self.from, self.to)?;
        let mut at = self.from + 4;
        while at < end {
            let to = sized(d, at, end)?;
            let (n, from) = text(d, at + 4, to)?;
            if n == name {
                return Some(Span { from, to });
            }
            at = to;
        }
        None
    }

    /// Where a four-byte number of this body is.
    fn number(self, d: &[u8], name: &str) -> Option<usize> {
        self.field(d, name).filter(|f| f.to - f.from == 4).map(|f| f.from)
    }

    fn string(self, d: &[u8], name: &str) -> Option<String> {
        let f = self.field(d, name)?;
        text(d, f.from, f.to).map(|t| t.0.to_string())
    }

    /// The text of a child that holds nothing else.
    fn leaf(self, d: &[u8], name: &str) -> Option<String> {
        let c = self.child(d, name)?;
        text(d, c.from + 4, c.to).map(|t| t.0.to_string())
    }

    /// One entry of an attribute dictionary.
    fn score_of(self, d: &[u8], name: &str) -> Option<Attribute> {
        let all = self.child(d, "Attributes")?;
        let mut at = sized(d, all.from, all.to)?;
        while at < all.to {
            let (key, p) = text(d, at, all.to)?;
            let (_, v) = child(d, p, all.to).filter(|c| c.0 == "Value")?;
            if key == name {
                let n = |f: &str| v.number(d, f);
                let (base, current) = (n("BaseValue")?, n("CurrentValue")?);
                return Some(Attribute { base, current, value: i32_at(d, current)?, own: i32_at(d, base)?, min: i32_at(d, n("MinValue")?)?, max: i32_at(d, n("MaxValue")?)?, editable: i32_at(d, n("MaxEditableValue")?)?, forced: forced(d, v) });
            }
            at = v.to;
        }
        None
    }
}

struct Attribute {
    base: usize,
    current: usize,
    /// The value in use, and the one before bonuses.
    value: i64,
    own: i64,
    min: i64,
    max: i64,
    /// The highest value the game's own editor of the number gives, 0 when it has none.
    editable: i64,
    /// Something sets the value in use outright, such as a belt of giant strength.
    forced: bool,
}

fn forced(d: &[u8], attribute: Span) -> bool {
    let Some(all) = attribute.child(d, "ActiveModifiers") else { return false };
    let any = all.children(d).any(|(_, m)| m.string(d, "Operation").as_deref() != Some("Additive"));
    any
}

impl Attribute {
    /// Editable while nothing changes the base value: then both are the same number.
    fn show(&self, b: &mut Builder, path: &[&str], lo: i64, hi: i64) {
        if self.own == self.value && (lo..=hi).contains(&self.value) {
            b.ranged(path, self.base, Kind::I32, lo, hi);
            b.mirror(path, self.current);
        } else {
            b.info(path, self.value);
        }
    }

    /// The base value, with the value in use moved along with it.
    fn show_base(&self, b: &mut Builder, path: &[&str]) {
        b.ranged(path, self.base, Kind::I32, self.min.max(1), self.editable.max(20));
        if !self.forced {
            b.mirror_less(path, self.current, self.own - self.value);
        }
    }
}

/// `Ingredient_Enchant_Blood_Gem` to "Blood Gem", `PotionOfHealing` to "Potion Of Healing".
fn readable(id: &str) -> String {
    let id = id.strip_prefix("Ingredient_").unwrap_or(id);
    let id = id.strip_prefix("Enchant_").unwrap_or(id);
    let mut out = String::new();
    let mut before = ' ';
    for c in id.chars() {
        let c = if c == '_' { ' ' } else { c };
        if c.is_uppercase() && (before.is_lowercase() || before.is_ascii_digit()) {
            out.push(' ');
        }
        out.push(c);
        before = c;
    }
    out
}

/// The items under `s`, in bags inside bags as well.
fn items(d: &[u8], s: Span, depth: u32, found: &mut Vec<Span>) {
    if depth > 24 || found.len() > 5000 {
        return;
    }
    for (name, c) in s.children(d) {
        if name == "EquipedItem" && c.field(d, "Guid").is_some() {
            found.push(c);
        }
        items(d, c, depth + 1, found);
    }
}

fn party(d: &[u8]) -> Option<Span> {
    let (name, _) = text(d, 0, d.len())?;
    if name != "VersionNumber" {
        return None;
    }
    let (mut at, mut descriptor) = (0, false);
    while at < d.len() {
        let (name, body) = child(d, at, d.len())?;
        descriptor |= name == "GameSaveDescriptor";
        if name == "Game" && descriptor {
            return body.path(d, &["Campaign", "Party"]);
        }
        at = body.to;
    }
    None
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"\x0dVersionNumber") && party(d).is_some()
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let party = party(d)?;
    let mut b = Builder::new(d);
    let coins: Vec<Span> = party.path(d, &["Treasury", "CurrencyAmounts"])?.children(d).map(|c| c.1).collect();
    if coins.len() != COINS.len() {
        return None;
    }
    for (name, c) in COINS.iter().zip(coins) {
        // Only the coin itself follows the empty field block.
        b.ranged(&["Party", name], c.from + 4, Kind::I32, 0, OPEN).filter(|_| c.to - c.from == 8)?;
    }
    let mut names: Map<String, Value> = Map::new();
    let mut stacks = Map::new();
    for (_, member) in party.child(d, "CharactersList")?.children(d) {
        let Some(hero) = member.child(d, "RulesetCharacter") else { continue };
        let first = hero.string(d, "Name").unwrap_or_default();
        let full = format!("{first} {}", hero.string(d, "SurName").unwrap_or_default());
        let name = unique_key(&names, full.trim());
        names.insert(name.clone(), Value::Null);
        let at = |field| ["Heroes", name.as_str(), field];
        if let Some(a) = hero.score_of(d, "CharacterLevel") {
            b.info(&at("Level"), a.value);
        }
        if let Some(a) = hero.score_of(d, "Experience") {
            a.show(&mut b, &at("Experience"), 0, a.max);
        }
        if let (Some(p), Some(a)) = (hero.number(d, "CurrentHitPoints"), hero.score_of(d, "HitPoints")) {
            b.ranged(&at("Hit points"), p, Kind::I32, 0, a.value.max(1));
            b.info(&at("Most hit points"), a.value);
        }
        for ability in ABILITIES {
            if let Some(a) = hero.score_of(d, ability) {
                a.show_base(&mut b, &at(ability));
            }
        }
        let mut found = vec![];
        if let Some(bag) = hero.child(d, "CharacterInventory") {
            items(d, bag, 0, &mut found);
        }
        for item in found {
            let (Some(id), Some(a)) = (item.leaf(d, "ItemDefinition"), item.score_of(d, "ItemStackCount")) else { continue };
            let group = if id.starts_with("Ingredient_") { "Ingredients" } else { "Other stacks" };
            let key = unique_key(&stacks, &format!("{} ({first})", readable(&id)));
            stacks.insert(key.clone(), Value::Null);
            a.show(&mut b, &[group, &key, "Count"], 1, a.max);
            b.info(&[group, &key, "MaxAmount"], a.max);
        }
    }
    (!names.is_empty()).then(|| b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: &str) -> Vec<u8> {
        let mut v = vec![t.len() as u8];
        v.extend(t.as_bytes());
        v
    }

    fn sized_up(body: Vec<u8>) -> Vec<u8> {
        let mut v = (body.len() as i32 + 4).to_le_bytes().to_vec();
        v.extend(body);
        v
    }

    fn field(name: &str, value: &[u8]) -> Vec<u8> {
        sized_up([s(name), value.to_vec()].concat())
    }

    fn int(name: &str, n: i32) -> Vec<u8> {
        field(name, &n.to_le_bytes())
    }

    fn node(name: &str, fields: Vec<Vec<u8>>, children: Vec<Vec<u8>>) -> Vec<u8> {
        [s(name), sized_up([sized_up(fields.concat()), children.concat()].concat())].concat()
    }

    fn score_of(name: &str, base: i32, current: i32, max: i32, editable: i32) -> Vec<u8> {
        let fields = vec![int("BaseValue", base), int("MinValue", 0), int("MaxEditableValue", editable), int("MaxValue", max), int("CurrentValue", current)];
        let bonus = node("ActiveModifiersItem", vec![field("Operation", &s(if current > 20 { "Force" } else { "Additive" }))], vec![]);
        let bonuses = if base == current { vec![] } else { vec![bonus] };
        [s(name), node("Value", fields, vec![node("ActiveModifiers", vec![int("Count", 1)], bonuses)])].concat()
    }

    fn item(id: &str, count: i32, max: i32) -> Vec<u8> {
        let children = vec![node("Attributes", vec![int("Count", 1)], vec![score_of("ItemStackCount", count, count, max, 0)]), node("ItemDefinition", vec![], vec![s(id)])];
        node("InventorySlotsItem", vec![], vec![node("EquipedItem", vec![int("Guid", 7)], children)])
    }

    fn made_up() -> Vec<u8> {
        let attributes = vec![score_of("Strength", 15, 15, 1000, 20), score_of("Wisdom", 17, 18, 1000, 20), score_of("Charisma", 9, 21, 1000, 20), score_of("Experience", 300, 300, 84999, 0), score_of("HitPoints", 30, 30, 1000, 0)];
        let bag = node("CharacterInventory", vec![], vec![item("Ingredient_Enchant_Blood_Gem", 2, 20), item("PotionOfHealing", 1, 20)]);
        let hero = node("RulesetCharacter", vec![field("Name", &s("Ada")), field("SurName", &s("Vale")), int("CurrentHitPoints", 12)], vec![node("Attributes", vec![int("Count", 5)], attributes), bag]);
        let coins = (0..5).map(|n| node("CurrencyAmountsItem", vec![], vec![(n * 10i32).to_le_bytes().to_vec()])).collect();
        let treasury = node("Treasury", vec![], vec![node("CurrencyAmounts", vec![int("Count", 5)], coins)]);
        let party = node("Party", vec![], vec![node("CharactersList", vec![int("Count", 1)], vec![node("CharactersListItem", vec![int("ControllerId", 0)], vec![hero])]), treasury]);
        [node("VersionNumber", vec![], vec![vec![11, 0, 0, 0]]), node("GameSaveDescriptor", vec![], vec![]), node("Game", vec![], vec![node("Campaign", vec![], vec![party])])].concat()
    }

    #[test]
    fn reads_and_edits_in_place() {
        let d = made_up();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let get = |doc: &TreeDoc, p: &str| doc.view.pointer(p).and_then(Value::as_i64);
        assert_eq!(get(&doc, "/Party/Gold"), Some(10));
        assert_eq!(get(&doc, "/Heroes/Ada Vale/Wisdom"), Some(17), "without its bonus");
        assert_eq!(get(&doc, "/Ingredients/Blood Gem (Ada)/MaxAmount"), Some(20));
        assert_eq!(get(&doc, "/Other stacks/Potion Of Healing (Ada)/Count"), Some(1));
        assert!(doc.set("/Heroes/Ada Vale/Strength", Value::from(21)).is_err());
        assert!(doc.set("/Heroes/Ada Vale/Hit points", Value::from(31)).is_err());
        doc.set("/Heroes/Ada Vale/Strength", Value::from(20)).unwrap();
        doc.set("/Heroes/Ada Vale/Wisdom", Value::from(12)).unwrap();
        doc.set("/Heroes/Ada Vale/Charisma", Value::from(10)).unwrap();
        doc.set("/Heroes/Ada Vale/Experience", Value::from(84999)).unwrap();
        doc.set("/Ingredients/Blood Gem (Ada)/Count", Value::from(20)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let hero = party(&out).unwrap().path(&out, &["CharactersList", "CharactersListItem", "RulesetCharacter"]).unwrap();
        let in_use = |name| hero.score_of(&out, name).unwrap().value;
        assert_eq!([in_use("Strength"), in_use("Wisdom"), in_use("Charisma"), in_use("Experience")], [20, 13, 21, 84999]);
        let again = parse(&out).unwrap();
        assert_eq!(*again.view, *doc.view);
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = made_up();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
        for i in 0..d.len() {
            let mut bad = d.clone();
            bad[i] = 0xff;
            let _ = parse(&bad);
        }
        assert!(!looks(b"\x0dVersionNumber\x10\0\0\0"));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made_up", &made_up(), 30);
    }
}
