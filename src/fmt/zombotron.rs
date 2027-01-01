//! Zombotron `SaveData.zsav`: a tree of named values. A name has its length in one byte in front
//! and the type of its value behind it. Each level that was entered keeps the player as he came in.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use serde_json::{Map, Value};

pub const KIND: &str = "Zombotron save";
const HEAD: &[u8] = b"\x02\x04\0\0\0\x06Header\x02";

enum Node<'a> {
    Group(Vec<(&'a str, Node<'a>)>),
    List,
    Text(&'a str),
    /// Where the 32-bit number is.
    Int(usize),
    Flag(bool),
    Other,
}

impl<'a> Node<'a> {
    fn get(&self, name: &str) -> Option<&Node<'a>> {
        match self {
            Node::Group(all) => all.iter().find(|(n, _)| *n == name).map(|(_, v)| v),
            _ => None,
        }
    }

    fn text(&self, name: &str) -> Option<&'a str> {
        match self.get(name)? {
            Node::Text(s) => Some(s),
            _ => None,
        }
    }

    fn int(&self, name: &str) -> Option<usize> {
        match self.get(name)? {
            Node::Int(at) => Some(*at),
            _ => None,
        }
    }
}

fn take<'a>(d: &'a [u8], at: &mut usize, n: usize) -> Option<&'a [u8]> {
    let b = d.get(*at..at.checked_add(n)?)?;
    *at += n;
    Some(b)
}

fn count(d: &[u8], at: &mut usize) -> Option<u32> {
    Some(u32::from_le_bytes(take(d, at, 4)?.try_into().ok()?))
}

fn text<'a>(d: &'a [u8], at: &mut usize) -> Option<&'a str> {
    let n = take(d, at, 1)?[0];
    // A longer text would have a second length byte.
    std::str::from_utf8(take(d, at, usize::from(n)).filter(|_| n < 0x80)?).ok()
}

fn node<'a>(d: &'a [u8], at: &mut usize, depth: u32) -> Option<Node<'a>> {
    if depth > 32 {
        return None;
    }
    Some(match take(d, at, 1)?[0] {
        1 => {
            for _ in 0..count(d, at)? {
                node(d, at, depth + 1)?;
            }
            Node::List
        }
        2 => {
            let mut all = vec![];
            for _ in 0..count(d, at)? {
                all.push((text(d, at)?, node(d, at, depth + 1)?));
            }
            Node::Group(all)
        }
        3 => Node::Text(text(d, at)?),
        4 => {
            let place = *at;
            take(d, at, 4)?;
            Node::Int(place)
        }
        6 => Node::Flag(take(d, at, 1)?[0] != 0),
        7 => {
            take(d, at, 4)?;
            Node::Other
        }
        _ => return None,
    })
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut at = 0;
    let tree = node(d, &mut at, 0).filter(|_| at == d.len()).ok_or(problem!(Damaged, "the save's values could not be read"))?;
    let Node::Group(top) = &tree else { return Err("the save is not a list of slots".into()) };
    let mut b = Builder::new(d);
    let mut bags = Map::new();
    let mut played = false;
    for (slot, data) in top.iter().filter(|(n, _)| n.starts_with("SaveSlot")) {
        // A slot without a game still holds the first level's start, which a new game writes over.
        if matches!(data.get("isEmpty"), Some(Node::Flag(true))) {
            b.info(&[slot, "Saved level"], crate::i18n::tx("Empty slot"));
            continue;
        }
        let Some(level) = data.get("CurrentLevel").and_then(|c| c.text("stageID")) else { continue };
        let Some(player) = data.get("Levels").and_then(|l| l.get(level)).and_then(|l| l.get("PlayerData0")) else { continue };
        b.info(&[slot, "Saved level"], level);
        played = true;
        if let Some(stats) = player.get("Characteristics") {
            for (label, name) in [("Level", "level"), ("Experience", "exp"), ("Points to spend", "availPoints"), ("Strength", "strength"), ("Dexterity", "dexterity"), ("Vitality", "vitality")] {
                if let Some(at) = stats.int(name) {
                    b.ranged(&[slot, label], at, Kind::I32, 0, OPEN);
                }
            }
        }
        let Some(Node::Group(things)) = player.get("ThingBox") else { continue };
        let mut names = vec![];
        for thing in things.iter().map(|(_, t)| t) {
            if let (Some(name), Some(at)) = (thing.text("name"), thing.int("quantity")) {
                b.ranged(&[slot, "Backpack", &names.len().to_string(), "Amount"], at, Kind::I32, 1, OPEN);
                names.push(name);
            }
        }
        bags.insert(slot.to_string(), names.into());
    }
    if !played {
        return Err(problem!(Missing, "no game has been started in this save").into());
    }
    let mut doc = b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first."));
    for (slot, names) in bags {
        let bag: Vec<Value> = names.as_array().into_iter().flatten().enumerate().map(|(i, name)| {
            let amount = doc.view[&slot]["Backpack"][i.to_string()]["Amount"].clone();
            serde_json::json!({"Item": name, "Amount": amount})
        }).collect();
        doc.view[&slot]["Backpack"] = bag.into();
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(d: &mut Vec<u8>, s: &str) {
        d.push(s.len() as u8);
        d.extend(s.as_bytes());
    }

    fn group(d: &mut Vec<u8>, title: &str, n: u32) {
        name(d, title);
        d.push(2);
        d.extend(n.to_le_bytes());
    }

    fn int(d: &mut Vec<u8>, title: &str, v: i32) {
        name(d, title);
        d.push(4);
        d.extend(v.to_le_bytes());
    }

    #[test]
    fn a_slot_marked_empty_offers_nothing() {
        let mut d = b"\x02\x04\0\0\0".to_vec();
        group(&mut d, "Header", 1);
        int(&mut d, "version", 2);
        for (slot, empty) in [("SaveSlot0", 1u8), ("SaveSlot1", 0), ("SaveSlot2", 1)] {
            group(&mut d, slot, 3);
            name(&mut d, "isEmpty");
            d.extend([6, empty]);
            group(&mut d, "CurrentLevel", 1);
            name(&mut d, "stageID");
            d.push(3);
            name(&mut d, "Landing_S01");
            group(&mut d, "Levels", 1);
            group(&mut d, "Landing_S01", 1);
            group(&mut d, "PlayerData0", 1);
            group(&mut d, "Characteristics", 1);
            int(&mut d, "vitality", 2);
        }
        let doc = parse(&d).unwrap();
        assert_eq!(doc.view["SaveSlot0"], serde_json::json!({"Saved level": "Empty slot"}));
        assert_eq!(doc.view["SaveSlot1"]["Vitality"], 2);
        assert!(doc.view["SaveSlot2"].get("Vitality").is_none());
    }

    #[test]
    fn edits_the_level_you_continue_in() {
        let mut d = b"\x02\x04\0\0\0".to_vec();
        group(&mut d, "Header", 1);
        int(&mut d, "version", 2);
        group(&mut d, "SaveSlot0", 2);
        group(&mut d, "CurrentLevel", 1);
        name(&mut d, "stageID");
        d.push(3);
        name(&mut d, "Ship_S02");
        group(&mut d, "Levels", 2);
        for (level, exp, coins) in [("Ship_S01", 10, 5), ("Ship_S02", 240, 81)] {
            group(&mut d, level, 1);
            group(&mut d, "PlayerData0", 2);
            group(&mut d, "Characteristics", 3);
            int(&mut d, "exp", exp);
            name(&mut d, "hp");
            d.push(7);
            d.extend(20f32.to_le_bytes());
            name(&mut d, "Buffs");
            d.extend([1, 1, 0, 0, 0, 6, 1]);
            group(&mut d, "ThingBox", 1);
            group(&mut d, "Item0", 2);
            name(&mut d, "name");
            d.push(3);
            name(&mut d, "CopperCoin");
            int(&mut d, "quantity", coins);
        }
        group(&mut d, "SaveSlot1", 0);
        group(&mut d, "SaveSlot2", 0);
        assert!(looks(&d));
        let opened = crate::formats::decode_with(&d, &crate::formats::Options::default());
        assert!(matches!(&opened.content, crate::formats::Content::Tree(t) if t.kind_name == KIND));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["SaveSlot0"]["Backpack"], serde_json::json!([{"Item": "CopperCoin", "Amount": 81}]));
        doc.set("/SaveSlot0/Backpack/0/Amount", 900.into()).unwrap();
        doc.set("/SaveSlot0/Experience", 300.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        let back = parse(&new).unwrap();
        assert_eq!(back.view["SaveSlot0"]["Backpack"][0]["Amount"], 900);
        assert_eq!(back.view["SaveSlot0"]["Experience"], 300);
        assert_eq!(new.iter().zip(&d).filter(|(a, b)| a != b).count(), 4);
        for end in 0..d.len() {
            assert!(parse(&d[..end]).is_err());
        }
    }
}
