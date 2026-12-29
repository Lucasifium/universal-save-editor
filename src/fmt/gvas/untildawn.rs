//! Until Dawn (2024) keeps the relationships and traits as one byte array: ten characters of
//! sixteen records, each a number and two values (now, and before the last change). The first ten
//! records are the feelings towards each character, the last six the traits.

use super::{Kind, P};
use crate::tree::{child, TreeDoc};
use serde_json::{Map, Value};

pub const CLASS: &str = "BatesSaveGame";
pub const DATA: &str = "/GameSaveData/CharacterRelationshipData";

const PEOPLE: [&str; 10] = ["Hannah", "Beth", "Sam", "Mike", "Jessica", "Emily", "Matt", "Chris", "Ashley", "Josh"];
/// The first two are only there for the prologue.
const PLAYED: usize = 2;
const TRAITS: [&str; 6] = ["Honest", "Charitable", "Funny", "Brave", "Romantic", "Curious"];
const RECORD: usize = 9;
const RECORDS: usize = PEOPLE.len() + TRAITS.len();

pub(super) fn read(p: &mut P, end: usize, ptr: &str, sizes: &[usize]) -> Option<Value> {
    let d = p.d.get(p.pos..end)?;
    if d.len() != PEOPLE.len() * RECORDS * RECORD {
        return None;
    }
    // Each block names every character once, and then the traits in order.
    let ids: Vec<usize> = d.chunks(RECORD).map(|r| r[0] as usize).collect();
    for block in ids.chunks(RECORDS) {
        let (who, traits) = block.split_at(PEOPLE.len());
        if (0..PEOPLE.len()).any(|i| !who.contains(&i)) || !traits.iter().copied().eq(0..TRAITS.len()) {
            return None;
        }
    }
    let start = p.pos;
    let (mut traits, mut feelings) = (Map::new(), Map::new());
    for (who, block) in ids.chunks(RECORDS).enumerate().skip(PLAYED) {
        let (mut own, mut others) = (Map::new(), Map::new());
        for (i, &id) in block.iter().enumerate() {
            let is_trait = i >= PEOPLE.len();
            if !is_trait && (id == who || id < PLAYED) {
                continue;
            }
            let (group, m, name) = if is_trait { ("Traits", &mut own, TRAITS[id]) } else { ("Relationships", &mut others, PEOPLE[id]) };
            p.pos = start + (who * RECORDS + i) * RECORD + 1;
            let at = child(&child(&child(ptr, group), PEOPLE[who]), name);
            m.insert(name.into(), p.scalar(Kind::F32, &at, sizes).ok()?);
        }
        traits.insert(PEOPLE[who].into(), Value::Object(own));
        feelings.insert(PEOPLE[who].into(), Value::Object(others));
    }
    p.pos = end;
    let mut out = Map::new();
    out.insert("Traits".into(), Value::Object(traits));
    out.insert("Relationships".into(), Value::Object(feelings));
    Some(Value::Object(out))
}

pub(super) fn finish(doc: &mut TreeDoc) {
    // Every bar runs from 0 to 100.
    let all: Vec<String> = doc.editable.iter().map(|(p, _)| p).filter(|p| p.starts_with(DATA)).collect();
    doc.limit(&all, 0, 100);
}
