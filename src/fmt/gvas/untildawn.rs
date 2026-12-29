//! Until Dawn (2024) keeps the relationships and traits as one byte array: ten characters of
//! sixteen records, each a number and two values (now, and before the last change). The first ten
//! records are the feelings towards each character, the last six the traits.

use super::{Kind, P};
use serde_json::{Map, Value};

pub const CLASS: &str = "BatesSaveGame";
pub const DATA: &str = "/GameSaveData/CharacterRelationshipData";

/// The save has numbers for the characters and the traits, not names.
const PEOPLE: usize = 10;
const TRAITS: usize = 6;
const RECORD: usize = 9;
const RECORDS: usize = PEOPLE + TRAITS;

fn character(id: usize) -> String {
    format!("Character {}", id + 1)
}

/// How far a trait or a relationship can go isn't known, so they are only shown.
pub(super) fn read(p: &mut P, end: usize, sizes: &[usize]) -> Option<Value> {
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
            let (m, name) = if is_trait { (&mut own, format!("Trait {}", id + 1)) } else { (&mut others, character(id)) };
            p.pos = start + (who * RECORDS + i) * RECORD + 1;
            m.insert(name, p.scalar(Kind::F32, "\u{0}", sizes).ok()?);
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
