//! Until Dawn (2024) keeps the relationships and traits as one byte array: ten characters of
//! sixteen records, each a number and two values (now, and before the last change). The first ten
//! records are the feelings towards each character, the last six the traits.

use super::{Kind, P};
use crate::tree::{child, TreeDoc};
use serde_json::{Map, Value};

pub const CLASS: &str = "BatesSaveGame";
pub const DATA: &str = "/GameSaveData/CharacterRelationshipData";

/// The save has numbers for the characters and the traits, not names.
const PEOPLE: usize = 10;
const TRAITS: usize = 6;
const RECORD: usize = 9;
const RECORDS: usize = PEOPLE + TRAITS;
/// The lowest and highest trait seen in real saves.
const TRAIT_RANGE: (i64, i64) = (10, 100);

fn character(id: usize) -> String {
    format!("Character {}", id + 1)
}

pub(super) fn read(p: &mut P, end: usize, ptr: &str, sizes: &[usize]) -> Option<Value> {
    let d = p.d.get(p.pos..end)?;
    if d.len() != PEOPLE * RECORDS * RECORD {
        return None;
    }
    // Each block names every character once, and then the traits in order.
    let ids: Vec<usize> = d.chunks(RECORD).map(|r| r[0] as usize).collect();
    for block in ids.chunks(RECORDS) {
        let (who, traits) = block.split_at(PEOPLE);
        if (0..PEOPLE).any(|i| !who.contains(&i)) || !traits.iter().copied().eq(0..TRAITS) {
            return None;
        }
    }
    let start = p.pos;
    let (mut traits, mut feelings) = (Map::new(), Map::new());
    for (who, block) in ids.chunks(RECORDS).enumerate() {
        let (mut own, mut others) = (Map::new(), Map::new());
        for (i, &id) in block.iter().enumerate() {
            let is_trait = i >= PEOPLE;
            if !is_trait && id == who {
                continue;
            }
            let (group, m, name) = if is_trait { ("Traits", &mut own, format!("Trait {}", id + 1)) } else { ("Relationships", &mut others, character(id)) };
            p.pos = start + (who * RECORDS + i) * RECORD + 1;
            // How far a relationship can go isn't known: it is only shown.
            let at = if is_trait { child(&child(&child(ptr, group), &character(who)), &name) } else { "\u{0}".to_string() };
            m.insert(name, p.scalar(Kind::F32, &at, sizes).ok()?);
        }
        traits.insert(character(who), Value::Object(own));
        feelings.insert(character(who), Value::Object(others));
    }
    p.pos = end;
    let mut out = Map::new();
    out.insert("Traits".into(), Value::Object(traits));
    out.insert("Relationships".into(), Value::Object(feelings));
    Some(Value::Object(out))
}

pub(super) fn finish(doc: &mut TreeDoc) {
    let all: Vec<String> = doc.editable.iter().map(|(p, _)| p).filter(|p| p.starts_with(DATA)).collect();
    doc.limit(&all, TRAIT_RANGE.0, TRAIT_RANGE.1);
}
