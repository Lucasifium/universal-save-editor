//! Avowed saves, once their Unreal chunks are unpacked: a length, the offset of the end of the
//! names, two tables of names (objects, then short names), and the properties, which name things
//! by their place in those tables. The bag comes first. Every stack is the item, its count, its
//! tags, an id, details with their own length (weapons, armor, potions) and the game time it was
//! picked up at. The attributes of the player come next, before those of the companions.
//! The layout was worked out from public saves.

use super::fields::{Builder, Checksum, Choices, Kind, OPEN};
use super::spans::u32_at;
use crate::tree::TreeDoc;
use memchr::memmem::find_iter;

pub const KIND: &str = "Avowed save";
const ITEMS: &str = "/Game/Blueprints/Items/ItemDescriptions/";
const ATTRIBUTES: [&str; 6] = ["Might", "Constitution", "Dexterity", "Perception", "Intellect", "Resolve"];
const TIERS: [&str; 5] = ["Common", "Fine", "Exceptional", "Superb", "Legendary"];

fn u(d: &[u8], at: usize) -> Option<usize> {
    u32_at(d, at).map(|v| v as usize)
}

/// The names at `at` and where the table ends.
fn table(d: &[u8], at: usize) -> Option<(Vec<&str>, usize)> {
    let (n, mut at) = (u(d, at)?, at + 4);
    let mut out = Vec::with_capacity(n.min(d.len() / 5));
    for _ in 0..n {
        let len = u32_at(d, at)? as i32;
        at += 4;
        // Text with other letters is kept as UTF-16; nothing read here has any.
        let size = if len < 0 { (len.unsigned_abs() as usize).checked_mul(2)? } else { len as usize };
        let text = d.get(at..at.checked_add(size)?)?;
        out.push(if len > 0 { std::str::from_utf8(&text[..size - 1]).unwrap_or("") } else { "" });
        at += size;
    }
    Some((out, at))
}

pub fn looks(d: &[u8]) -> bool {
    let start = |at: usize| u(d, at).is_some_and(|len| len < 4096 && d.get(at + 4..at + 4 + len).is_some_and(|t| t.starts_with(b"/Game/") || t.starts_with(b"/Engine/")));
    u(d, 0) == d.len().checked_sub(4) && u(d, 4).is_some_and(|end| end < d.len()) && start(12)
}

/// `Consumable_Potion_Health` of `…ItemDesc_Consumable_Potion_Health_C`.
fn item(path: &str) -> Option<&str> {
    let name = path.strip_prefix(ITEMS)?.rsplit_once('.')?.1;
    let name = name.strip_prefix("ItemDesc_").unwrap_or(name);
    Some(name.strip_suffix("_C").unwrap_or(name)).filter(|n| !n.is_empty())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| problem!(Layout, "the bag or the attributes of this save are laid out differently").to_string())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    if !looks(d) {
        return None;
    }
    let (objects, at) = table(d, 8)?;
    let (names, at) = table(d, at)?;
    if at != u(d, 4)?.checked_add(8)? || u(d, at)? != d.len() - at - 4 {
        return None;
    }
    // The versions of the engine's parts, 20 bytes each.
    let mut at = at.checked_add(8)?.checked_add(u(d, at + 4)?.checked_mul(20)?)?;
    let tiers: Vec<(String, u64)> = (1..=17u64).map(|v| (v, (v - 1) / 4, (v - 1) % 4)).map(|(v, tier, plus)| (if plus == 0 { TIERS[tier as usize].to_string() } else { format!("{} +{plus}", TIERS[tier as usize]) }, v)).collect();
    let tiers = Choices::new(&tiers);
    let mut b = Builder::new(d);
    let count = u(d, at)?;
    at += 4;
    for i in 0..count {
        let (id, stack, tags) = (item(objects.get(u(d, at)?)?)?, at + 4, u(d, at + 8)?);
        if u(d, stack)? == 0 || u(d, stack)? > i32::MAX as usize || tags > 64 || (0..tags).any(|t| u(d, at + 12 + 4 * t).is_none_or(|n| n >= names.len())) {
            return None;
        }
        let details = at + 12 + 4 * tags + 16;
        let len = u(d, details)?;
        let time = details.checked_add(4)?.checked_add(len)?;
        let picked = f64::from_le_bytes(d.get(time..time.checked_add(8)?)?.try_into().ok()?);
        if !(picked == -1.0 || (0.0..1e9).contains(&picked)) {
            return None;
        }
        at = time + 8;
        let n = i.to_string();
        let gear = ["Weapon_", "Armor_", "Accessory_"].iter().any(|g| id.starts_with(g));
        b.info(&["Bag", &n, "Item"], id);
        // Quest items are named after a number.
        if gear || id.starts_with(|c: char| c.is_ascii_digit()) || id.starts_with("Quest") {
            b.info(&["Bag", &n, "Count"], u(d, stack)? as u64);
        } else {
            b.ranged(&["Bag", &n, "Count"], stack, Kind::I32, 1, OPEN)?;
        }
        if gear && len >= 20 {
            b.pick_from(&["Bag", &n, "Quality"], details + 4 + 16, Kind::I32, &tiers);
        }
    }
    let place = |name: &str| names.iter().position(|n| *n == name).map(|n| n as u32);
    let pair = |a: &str, b: &str| Some([place(a)?.to_le_bytes(), place(b)?.to_le_bytes()].concat());
    let value = [pair("AttributeBaseValue", "FloatProperty")?, vec![4, 0, 0, 0, 0, 0, 0, 0, 0]].concat();
    let mut seen: Vec<&str> = vec![];
    for i in find_iter(&d[at..], &pair("Attribute", "FieldPathProperty")?) {
        // The tag is 17 bytes; the path holds one name.
        let from = at + i + 17;
        let Some(&name) = names.get(u(d, from + 4)?).filter(|_| u(d, from) == Some(1)) else { continue };
        if seen.contains(&name) {
            break;
        }
        let Some(v) = find_iter(d.get(from..from + 128)?, &value).next().map(|v| from + v + value.len()) else { continue };
        seen.push(name);
        if ATTRIBUTES.contains(&name) {
            b.ranged(&["Attributes", name], v, Kind::F32Int, 1, 15)?;
        } else if ["Health", "Essence"].contains(&name) {
            b.ranged(&["Attributes", name], v, Kind::F32, 0, OPEN)?;
        }
    }
    ATTRIBUTES.iter().all(|a| seen.contains(a)).then(|| b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat()
    }

    fn made(stack: u32, might: f32, quality: u32) -> Vec<u8> {
        let objects = [format!("{ITEMS}Food/ItemDesc_Food_Honey.ItemDesc_Food_Honey_C"), format!("{ITEMS}Weapons/ItemDesc_Weapon_1H_Sword.ItemDesc_Weapon_1H_Sword_C"), format!("{ITEMS}Quest_Items/ItemDesc_0100_Key.ItemDesc_0100_Key_C")];
        let mut names = vec!["Attribute", "FieldPathProperty", "AttributeBaseValue", "FloatProperty", "Health"];
        names.extend(ATTRIBUTES);
        let mut body = [1u32.to_le_bytes().to_vec(), vec![0; 20], 3u32.to_le_bytes().to_vec()].concat();
        for (i, count) in [stack, 1, 1].into_iter().enumerate() {
            for v in [i as u32, count, 1, 4] {
                body.extend(v.to_le_bytes());
            }
            body.extend([7; 16]);
            let details: Vec<u32> = if i == 1 { vec![0, 0, 0, 1, quality, 0] } else { vec![] };
            body.extend((details.len() as u32 * 4).to_le_bytes());
            details.iter().for_each(|v| body.extend(v.to_le_bytes()));
            body.extend((-1f64).to_le_bytes());
        }
        // The player, then a companion.
        for who in 0..2 {
            for (i, _) in ATTRIBUTES.iter().enumerate() {
                for v in [0u32, 1, 12, 0] {
                    body.extend(v.to_le_bytes());
                }
                body.push(0);
                for v in [1, 5 + i as u32, 0, 2, 3, 4, 0] {
                    body.extend(v.to_le_bytes());
                }
                body.push(0);
                body.extend(if who == 0 && i == 0 { might } else { 2.0 }.to_le_bytes());
            }
        }
        let mut tables = 3u32.to_le_bytes().to_vec();
        objects.iter().for_each(|o| tables.extend(text(o)));
        tables.extend((names.len() as u32).to_le_bytes());
        names.iter().for_each(|n| tables.extend(text(n)));
        let mut out = (tables.len() as u32).to_le_bytes().to_vec();
        out.extend(tables);
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
        [(out.len() as u32).to_le_bytes().to_vec(), out].concat()
    }

    #[test]
    fn bag_and_attributes_change() {
        let d = made(3, 4.0, 5);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Bag"]["0"], json!({"Item": "Food_Honey", "Count": 3}));
        assert_eq!(doc.view["Bag"]["1"], json!({"Item": "Weapon_1H_Sword", "Count": 1, "Quality": "Fine"}));
        assert!(!doc.editable.contains_key("/Bag/1/Count") && !doc.editable.contains_key("/Bag/2/Count"));
        assert_eq!((doc.view["Attributes"]["Might"].as_f64(), doc.view["Attributes"]["Resolve"].as_f64()), (Some(4.0), Some(2.0)));
        assert!(doc.set("/Attributes/Might", 16.into()).is_err());
        doc.set("/Attributes/Might", 12.into()).unwrap();
        doc.set("/Bag/0/Count", 99.into()).unwrap();
        doc.set("/Bag/1/Quality", "Superb +1".into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), made(99, 12.0, 14));
    }

    #[test]
    fn damage_is_refused() {
        let d = made(3, 4.0, 5);
        for i in 0..d.len() {
            let _ = parse(&d[..i]);
            let mut bad = d.clone();
            bad[i] = 0xFF;
            let _ = parse(&bad);
        }
        assert!(!looks(&d[1..]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(3, 4.0, 5), 30);
    }
}
