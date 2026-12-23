//! The Witcher: Enhanced Edition saves (`.TheWitcherSave`).
//!
//! `RGMH`, a header with the slot's title and picture, then the save's files one after another,
//! not packed. The last eight bytes are where the list of files starts and how many there are;
//! an entry is the name's length, the name, the file's size and where it starts. The player is
//! the file ending in `player.utc`: BioWare GFF, version 3.3. There is no checksum, so numbers
//! are changed in place.

use super::fields::{Builder, Checksum};
use super::gff::{Field, Gff};
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};

pub const KIND: &str = "The Witcher save";

/// `BaseItem` of alchemy ingredients and of food, and how many of one the game stacks.
const INGREDIENT: i64 = 33;
const FOOD: i64 = 44;
const POTION: i64 = 22;
const INGREDIENT_STACK: i64 = 50;
const FOOD_STACK: i64 = 10;
/// Items the story hands out.
const QUEST: i64 = 40;

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// Where the player's file is: (start, end).
fn player(d: &[u8]) -> Option<(usize, usize)> {
    if !d.starts_with(b"RGMH") || d.len() < 64 {
        return None;
    }
    let (mut at, count) = (u32_at(d, d.len() - 8)?, u32_at(d, d.len() - 4)?);
    let mut found = None;
    for _ in 0..count.min(100_000) {
        let len = u32_at(d, at)?;
        let name = d.get(at + 4..(at + 4).checked_add(len)?)?;
        at += 4 + len;
        let (size, start) = (u32_at(d, at)?, u32_at(d, at + 4)?);
        at += 8;
        if name.to_ascii_lowercase().ends_with(b"player.utc") {
            let end = start.checked_add(size).filter(|e| *e <= d.len())?;
            found = Some((start, end));
        }
    }
    found
}

fn open(d: &[u8]) -> Option<Gff<'_>> {
    let (start, end) = player(d)?;
    Gff::open(d, start, end).filter(|g| g.file_type == *b"UTC ")
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

/// The item's name: English if the save holds it, else the first text there is.
fn name_of(g: &Gff, f: &Field) -> Option<String> {
    let texts = g.texts_of(f);
    let pick = [4, 2].iter().find_map(|id| texts.iter().find(|(i, t)| i == id && !t.is_empty())).or_else(|| texts.iter().find(|(_, t)| !t.is_empty()))?;
    let name = String::from_utf8_lossy(pick.1).trim().to_string();
    (!name.is_empty()).then_some(name)
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let g = open(d)?;
    let mut b = Builder::new(d);
    g.edit(&mut b, &["Geralt", "Orens"], 0, "Gold", 0, 999_999)?;
    g.edit(&mut b, &["Geralt", "Experience"], 0, "Experience", 0, 9_999_999)?;
    if let Some(level) = g.int(0, "ExpLevel") {
        b.info(&["Geralt", "Level"], level);
    }
    for (label, key) in [("Bronze talents", "TalentBronze"), ("Silver talents", "TalentSilver"), ("Gold talents", "TalentGold")] {
        g.edit(&mut b, &["Geralt", label], 0, key, 0, 99);
    }
    if let Some((at, kind)) = g.get(0, "CurrentToxicity").and_then(|f| g.number(&f)) {
        b.ranged(&["Geralt", "Toxicity"], at, kind, 0, 100);
    }

    let mut used: Map<String, Value> = Map::new();
    for item in g.list(0, "ItemList") {
        let (Some(base), Some(count)) = (g.int(item, "BaseItem"), g.int(item, "StackSize")) else { continue };
        if base == QUEST || g.int(item, "Plot") == Some(1) || g.int(item, "QuestItem") == Some(1) {
            continue;
        }
        let (group, cap) = match base {
            INGREDIENT => ("Ingredients", INGREDIENT_STACK),
            FOOD => ("Food", FOOD_STACK),
            POTION => ("Potions", 0),
            _ => ("Other items", 0),
        };
        let Some(name) = g.get(item, "LocalizedName").and_then(|f| name_of(&g, &f)).or_else(|| g.text(item, "Tag")) else { continue };
        let key = unique_key(&used, &name);
        used.insert(key.clone(), Value::Null);
        if cap > 0 && (1..=cap).contains(&count) {
            g.edit(&mut b, &[group, &key], item, "StackSize", 1, cap);
        } else {
            b.info(&[group, &key], count);
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::super::gff::build::{gff, V};
    use super::*;

    fn made_up() -> Vec<u8> {
        let item = |base: i32, count: u16, name: &'static str| (0, vec![("BaseItem", V::Int(base)), ("StackSize", V::Word(count)), ("LocalizedName", V::Loc(-1, name)), ("Plot", V::Byte(0))]);
        let mut player = gff(
            "UTC ",
            vec![
                ("Gold", V::Dword(120)),
                ("Experience", V::Dword(5000)),
                ("ExpLevel", V::Byte(7)),
                ("TalentBronze", V::Short(3)),
                ("ItemList", V::List(vec![item(33, 12, "Venom sac"), item(33, 4, "Venom sac"), item(44, 2, "Cheese"), item(40, 1, "Key"), item(22, 1, "Swallow")])),
            ],
        );
        player[4..8].copy_from_slice(b"V3.3");
        let mut d = b"RGMH".to_vec();
        d.resize(100, 0);
        let start = d.len() as u32;
        d.extend(&player);
        let list = d.len() as u32;
        let name = b"lev/player.utc";
        d.extend((name.len() as u32).to_le_bytes());
        d.extend(name);
        d.extend((player.len() as u32).to_le_bytes());
        d.extend(start.to_le_bytes());
        d.extend(list.to_le_bytes());
        d.extend(1u32.to_le_bytes());
        d
    }

    #[test]
    fn reads_and_edits_in_place() {
        let d = made_up();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Geralt/Orens"), Some(&Value::from(120)));
        assert_eq!(doc.view.pointer("/Ingredients/Venom sac"), Some(&Value::from(12)));
        assert!(doc.view.pointer("/Other items/Key").is_none(), "quest items stay out");
        assert!(doc.set("/Ingredients/Venom sac", Value::from(51)).is_err());
        assert!(!doc.editable.contains_key("/Potions/Swallow"));
        doc.set("/Ingredients/Venom sac 2", Value::from(50)).unwrap();
        assert!(doc.view.pointer("/Geralt/Gold talents").is_none());
        doc.set("/Geralt/Bronze talents", Value::from(9)).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(*again.view, *doc.view);
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = made_up();
        for n in [0, 4, 63, 100, d.len() - 1, d.len() - 9] {
            let _ = parse(&d[..n]);
        }
        let mut bad = d.clone();
        let n = bad.len();
        bad[n - 8..n - 4].fill(0xff);
        assert!(parse(&bad).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made_up", &made_up(), 30);
    }
}
