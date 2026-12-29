//! Painkiller (2025) keeps its progress as a list of named facts and signs them: `SaveHash` is the
//! MD5 of every fact's name and value written one after the other, the names in alphabetical order.

use md5::{Digest, Md5};
use serde_json::Value;

pub const CLASS: &str = "MHFactSystemSecuredSave";
pub const HASH: &str = "/SaveHash";

fn name(fact: &Value) -> Option<&str> {
    fact.pointer("/Tag/TagName")?.as_str()
}

/// The hash the game would write for these facts, or nothing when a fact isn't a kind known here.
pub fn hash(view: &Value) -> Option<String> {
    let list = |key: &str| view.get(key).map_or(Some(&[][..]), |v| v.as_array().map(Vec::as_slice));
    let mut numbers = vec![];
    for f in list("IntFacts")? {
        numbers.push((name(f)?, f.get("Value")?.as_i64()?));
    }
    numbers.sort_by_key(|n| n.0);
    let mut text: String = numbers.iter().map(|(n, v)| format!("{n}{v}")).collect();
    for f in list("GameplayTagContainerFacts")? {
        text += name(f)?;
        for tag in f.get("Value")?.as_array()? {
            text += tag.as_str()?;
        }
    }
    Some(Md5::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect())
}

pub fn is(name: &str) -> bool {
    name.contains(CLASS)
}

/// Can the editor work this save's hash out? It has to match before anything is changed.
pub fn sound(view: &Value) -> bool {
    hash(view).is_some_and(|h| view.pointer(HASH).and_then(Value::as_str) == Some(&h))
}

#[cfg(test)]
mod tests {
    use super::super::fstring_bytes as fs;
    use super::*;

    fn prop(name: &str, ty: &str, tag: &[u8], value: &[u8]) -> Vec<u8> {
        [&fs(name)[..], &fs(ty), &(value.len() as i32).to_le_bytes(), &[0; 4], tag, &[0], value].concat()
    }

    fn save(gold: i32, hash: &str) -> Vec<u8> {
        let of = |ty: &str| [&fs(ty)[..], &[0; 16]].concat();
        let named = |name: &str, value: Vec<u8>| {
            let tag = prop("Tag", "StructProperty", &of("GameplayTag"), &[prop("TagName", "NameProperty", &[], &fs(name)), fs("None")].concat());
            [tag, value, fs("None")].concat()
        };
        let list = |name: &str, ty: &str, facts: &[Vec<u8>]| {
            let body = facts.concat();
            let head = [&fs(name)[..], &fs("StructProperty"), &(body.len() as i32).to_le_bytes(), &[0; 4], &of(ty), &[0]].concat();
            prop(name, "ArrayProperty", &fs("StructProperty"), &[&(facts.len() as i32).to_le_bytes()[..], &head, &body].concat())
        };
        let int = |v: i32| prop("Value", "IntProperty", &[], &v.to_le_bytes());
        let tags = prop("Value", "StructProperty", &of("GameplayTagContainer"), &[&1i32.to_le_bytes()[..], &fs("Skins.Default")].concat());
        super::super::packed_tests::file("/Script/Mayhem.MHFactSystemSecuredSave", &[
            list("IntFacts", "MHIntFact", &[named("Currency.Gold", int(gold)), named("Currency.AncientSouls", int(3))]),
            list("GameplayTagContainerFacts", "MHGameplayContainerFact", &[named("Cosmetics", tags)]),
            prop("SaveHash", "StrProperty", &[], &fs(hash)),
        ])
    }

    fn sign(text: &str) -> String {
        Md5::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn the_hash_follows_the_facts() {
        let d = save(500, &sign("Currency.AncientSouls3Currency.Gold500CosmeticsSkins.Default"));
        let mut t = super::super::parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert!(!t.editable.contains_key(HASH));
        t.set("/IntFacts/0/Value", Value::from(900)).unwrap();
        assert_eq!(t.to_bytes().unwrap(), save(900, &sign("Currency.AncientSouls3Currency.Gold900CosmeticsSkins.Default")));
    }

    #[test]
    fn a_hash_that_does_not_match_locks_the_save() {
        let t = super::super::parse(&save(500, &sign("else"))).unwrap();
        assert!(t.editable.is_empty() && t.note.is_some());
    }
}
