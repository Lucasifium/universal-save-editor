//! The Last Hero of Nostalgaia (`SaveData.txt`): the settings, `~SettingsSplit~`, then pieces of
//! JSON with semicolons between them. The first piece is the hero, the others the places visited.

use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;
use memchr::memmem;
use std::collections::HashMap;
use std::ops::Range;

const SPLIT: &[u8] = b"~SettingsSplit~";

const STATS: [(&str, &str); 7] = [
    ("Vitality", "_stat_vitality"),
    ("Stamina", "_stat_stamina"),
    ("Equip load", "_stat_equipLoad"),
    ("Strength", "_stat_strength"),
    ("Dexterity", "_stat_dexterity"),
    ("Attunement", "_stat_attunement"),
    ("Luck", "_stat_luck"),
];

/// The hero's piece.
fn hero(d: &[u8]) -> Option<Range<usize>> {
    let start = memmem::find(d, SPLIT)? + SPLIT.len();
    let end = memmem::find(&d[start..], b"\n};").map_or(d.len(), |i| start + i + 2);
    memmem::find(&d[start..end], b"\n    \"_stat_vitality\": ")?;
    Some(start..end)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"{") && hero(d).is_some()
}

/// The number named `name` in `part`, `deep` levels in.
fn number(d: &[u8], part: &Range<usize>, name: &str, deep: usize) -> Option<Range<usize>> {
    let at = between(&d[..part.end], part.start, &format!("\n{}\"{name}\": ", "    ".repeat(deep)), b'\n')?;
    Some(at.start..if d[..at.end].ends_with(b",") { at.end - 1 } else { at.end })
}

/// "Consumable_WepStatus_Glitch" as "Wep Status Glitch". Only things that are used up have a name:
/// armor, spells, relics and keys are left alone.
fn item_name(id: &str) -> Option<String> {
    let known = match id {
        "HealthPotion" => "Health Potion",
        "GenericAmmo" => "Ammo",
        "Honer1" => "Honer 1",
        "Honer2" => "Honer 2",
        "Honer3" => "Honer 3",
        _ => "",
    };
    if !known.is_empty() {
        return Some(known.into());
    }
    let (before, rest) = [("Memory ", "GenericMemoryPickup_"), ("Infuser ", "Infuser_"), ("", "Consumable_"), ("", "Throwable_")].iter().find_map(|(b, p)| Some((*b, id.strip_prefix(p)?)))?;
    let mut out = before.to_string();
    let mut last = ' ';
    for c in rest.chars() {
        if c == '_' || (c.is_ascii_uppercase() && last.is_ascii_lowercase()) {
            out.push(' ');
        }
        if c != '_' {
            out.push(c);
        }
        last = c;
    }
    Some(out)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let hero = hero(d).ok_or(problem!(OtherFile, "not a The Last Hero of Nostalgaia save"))?;
    let mut t = TextValues::new(d);
    if let Some(at) = number(d, &hero, "name", 1) {
        t.show(&["Hero", "Name"], String::from_utf8_lossy(&d[at]).trim_matches('"'));
    }
    t.whole(&["Hero", "Memory"], number(d, &hero, "memory", 1), 0, i32::MAX.into());
    // The healing item (the "HealthPotion" of the bag) is filled up to this at every rest.
    t.whole(&["Hero", "Heroic Icon charges"], number(d, &hero, "maxIconUses", 1), 1, i32::MAX.into());
    for (label, name) in STATS {
        t.whole(&["Stats", label], number(d, &hero, name, 1), 1, i32::MAX.into());
    }
    let bag = memmem::find(&d[hero.clone()], b"\n    \"inventory\": [").map(|i| hero.start + i);
    if let Some(bag) = bag {
        let end = memmem::find(&d[bag..hero.end], b"\n    ]").map_or(hero.end, |i| bag + i);
        let found: Vec<usize> = memmem::find_iter(&d[bag..end], b"\n        {").map(|i| bag + i).collect();
        let mut names: HashMap<String, usize> = HashMap::new();
        for (i, &at) in found.iter().enumerate() {
            let next = found.get(i + 1).copied().unwrap_or(end);
            let one = at..memmem::find(&d[at..next], b"\n        }").map_or(next, |i| at + i + 1);
            let Some(id) = number(d, &one, "GUID", 3) else { continue };
            let Some(name) = item_name(String::from_utf8_lossy(&d[id]).trim_matches('"')) else { continue };
            let copies = names.entry(name.clone()).and_modify(|n| *n += 1).or_insert(1);
            let row = if *copies == 1 { name } else { format!("{name} ({copies})") };
            t.whole(&["Items", &row], number(d, &one, "uses", 3), 1, i32::MAX.into());
        }
    }
    Ok(t.finish("The Last Hero of Nostalgaia save"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hero_and_items_can_be_changed() {
        let item = |id: &str, n: i32| format!("        {{\n            \"GUID\": \"{id}\",\n            \"uses\": {n}\n        }}");
        let s = format!(
            "{{\n    \"volume\": 1\n}}~SettingsSplit~{{\n    \"memory\": 317548,\n    \"totalMemorySinceStart\": 9,\n    \"name\": \"Player\",\n    \"inventory\": [\n{},\n{},\n{}\n    ],\n    \"_stat_vitality\": 11,\n    \"_stat_luck\": 4\n}};{{\n    \"memory\": 1\n}}",
            item("HealthPotion", 3),
            item("Consumable_WepStatus_Glitch", 12),
            item("KingArmor_Helm", -1) + ",\n" + &item("HealthPotion", 7)
        );
        assert!(looks(s.as_bytes()));
        let mut doc = parse(s.as_bytes()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), s.as_bytes());
        assert_eq!(doc.view.pointer("/Hero/Name").unwrap(), "Player");
        assert_eq!(doc.view.pointer("/Items").unwrap().as_object().unwrap().len(), 3);
        assert_eq!(doc.view.pointer("/Items/Health Potion (2)").unwrap(), 7);
        doc.set("/Hero/Memory", 5.into()).unwrap();
        doc.set("/Items/Wep Status Glitch", 99.into()).unwrap();
        doc.set("/Stats/Luck", 20.into()).unwrap();
        let want = s.replace("317548", "5").replace("\"uses\": 12", "\"uses\": 99").replace("luck\": 4", "luck\": 20");
        assert_eq!(doc.to_bytes().unwrap(), want.as_bytes());
        assert!(!looks(b"{\n}~SettingsSplit~{\n}"));
    }
}
