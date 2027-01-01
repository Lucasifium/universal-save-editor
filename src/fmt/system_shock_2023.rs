//! System Shock (2023) saves: a row of Unreal chunks, each with its own header and a gzip
//! stream. Unpacked they are a head with a picture, the name of the level and the difficulty,
//! then every object of the station. The bag of the player is a set of objects, followed by the
//! values of each in the same order: how many there are and the slot they are in.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue_tags::{tag, tags, text};
use crate::tree::TreeDoc;
use std::io::{Read, Write};

pub const KIND: &str = "System Shock (2023) save";

const MARK: &[u8] = b"\xC1\x83\x2A\x9E\0\0\0\0\0\0\x02\0\0\0\0\0";
const CHUNK: usize = 1 << 17;
/// More than any save holds.
const MOST: usize = 1 << 28;
const HEAD: usize = 48;
const SET: &[u8] = b"\x08\0\0\0ItemSet\0";
const MAP: &[u8] = b"\x12\0\0\0AttribInstanceMap\0";
const PLAYER: &[u8] = b"PAWN_Hacker";
const BAG: &str = ".COMP_HackerInventory.";
/// What of the bag comes in numbers. Weapons and hardware are one of each.
const GROUPS: &[(&str, &str)] = &[("ITEM_", "Items"), ("PATCH_", "Patches"), ("AMMO_", "Ammunition")];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MARK) && d.get(HEAD..HEAD + 3) == Some(&[0x1F, 0x8B, 8])
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let (mut at, mut out) = (0, vec![]);
    while at < d.len() {
        d.get(at..)?.strip_prefix(MARK)?;
        let (packed, size) = (u32_at(d, at + 16)? as usize, u32_at(d, at + 24)? as usize);
        let from = at + HEAD;
        at = from.checked_add(packed)?;
        let before = out.len();
        flate2::read::GzDecoder::new(d.get(from..at)?).take(CHUNK as u64 + 1).read_to_end(&mut out).ok()?;
        if out.len() - before != size || size > CHUNK || out.len() > MOST {
            return None;
        }
    }
    Some(out)
}

fn pack(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    for chunk in inner.chunks(CHUNK) {
        let mut z = flate2::GzBuilder::new().operating_system(outer[HEAD + 9]).write(vec![], flate2::Compression::default());
        let Ok(packed) = z.write_all(chunk).and_then(|()| z.finish()) else { return outer.to_vec() };
        let sizes = [(packed.len() as u64).to_le_bytes(), (chunk.len() as u64).to_le_bytes()].concat();
        out.extend([MARK, &sizes, &sizes, &packed].concat());
    }
    out
}

/// The names in the set of objects at `at`, each behind the numbers that say where it belongs.
fn names(d: &[u8], at: usize) -> Option<Vec<&str>> {
    let count = u32_at(d, at + 4)?;
    let mut at = at + 8;
    let mut out = vec![];
    for _ in 0..count {
        let (name, end) = text(d, at + 12)?;
        out.push(name);
        at = end;
    }
    Some(out)
}

/// Where the count of each object of the bag is, by the name of its class.
fn bag(d: &[u8], set: usize) -> Option<Vec<(&str, usize)>> {
    let set = tag(d, set).filter(|t| t.kind == "SetProperty")?;
    let names = names(&d[..set.end], set.at)?;
    let after = |at: usize| Some(text(d, tags(d, at).last().map_or(at, |t| t.end))?.1 + 4);
    let mut at = after(set.end)?;
    let mut out = vec![];
    for name in names {
        let class = name.split_once(BAG)?.1.rsplit_once("_C_")?.0;
        if let Some(count) = tags(d, at).find(|t| t.name == "Count").and_then(|t| t.whole()) {
            out.push((class, count));
        }
        at = after(at)?;
    }
    Some(out)
}

/// Where the attributes of the player are. Each is a fraction: two whole numbers of eight bytes.
/// Only those over one are given, with the most they can be.
fn attributes(d: &[u8]) -> Vec<(&'static str, usize, u32)> {
    let find = |from: usize, what: &[u8]| Some(from + memchr::memmem::find(d.get(from..)?, what)?);
    let mut from = 0;
    let end = loop {
        let Some(at) = find(from, MAP) else { return vec![] };
        from = at + MAP.len();
        if let Some(t) = tag(d, at).filter(|t| d.get(t.at..t.end).is_some_and(|x| memchr::memmem::find(x, PLAYER).is_some())) {
            break t.end;
        }
    };
    let place = |name: &str| {
        let at = find(end, format!("/ATTRIB_{name}.ATTRIB_{name}\0\x05\0\0\0None\0\0\0\0\0").as_bytes())? + 2 * name.len() + 30;
        (d.get(at + 4..at + 16)? == [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]).then_some(at)
    };
    let mut out = vec![];
    for (label, name, most) in [("Health", "Health", "HealthMax"), ("Energy", "Energy", "MaxEnergy")] {
        if let (Some(at), Some(top)) = (place(name), place(most).and_then(|at| u32_at(d, at))) {
            out.push((label, at, top));
        }
    }
    out
}

/// `ITEM_FirstAidKit` without its group, as words.
fn words(name: &str) -> String {
    let mut out = String::new();
    let mut last = ' ';
    let name = name.replace("ICad", "ICAD");
    let mut rest = name.chars().peekable();
    while let Some(c) = rest.next() {
        if c == '_' {
            out.push(' ');
        } else {
            // "EMPGrenade" is "EMP Grenade".
            let word = last.is_uppercase() && rest.peek().is_some_and(|n| n.is_lowercase());
            if c.is_uppercase() && (last.is_lowercase() || word) && last != ' ' {
                out.push(' ');
            }
            out.push(c);
        }
        last = c;
    }
    out
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let d = &unpack(file).ok_or(problem!(OtherFile, "this isn't a System Shock (2023) save, or it is damaged"))?;
    let mut b = Builder::new(d);
    for (label, at, top) in attributes(d) {
        b.ranged(&["Hacker", label], at, Kind::I32, 0, i64::from(top));
    }
    let mut stacks = std::collections::HashMap::new();
    for (class, at) in memchr::memmem::find_iter(d, SET).filter_map(|at| bag(d, at)).flatten() {
        if let Some((prefix, group)) = GROUPS.iter().find(|g| class.starts_with(g.0)) {
            let name = words(&class[prefix.len()..]);
            let n = stacks.entry(name.clone()).and_modify(|n| *n += 1).or_insert(1);
            b.field(&[group, &if *n > 1 { format!("{name} ({n})") } else { name }], at, Kind::I32);
        }
    }
    if b.is_empty() {
        return Err("no bag was found in this System Shock (2023) save".into());
    }
    b.inside(file, pack);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat()
    }

    fn number(s: &str, n: i32) -> Vec<u8> {
        [name(s), name("IntProperty"), vec![4, 0, 0, 0, 0, 0, 0, 0, 0], n.to_le_bytes().to_vec()].concat()
    }

    fn end() -> Vec<u8> {
        [name("None"), vec![0; 4]].concat()
    }

    fn sample() -> Vec<u8> {
        let link = [1u32, 0, 1].map(u32::to_le_bytes).concat();
        let object = |s: &str| [link.clone(), name(s)].concat();
        let mut d = vec![7; CHUNK];
        let map = object("PAWN_Hacker_Implant_C_1.COMP_AttribManager.A_1");
        d.extend([name("AttribInstanceMap"), name("MapProperty"), (map.len() as u64).to_le_bytes().to_vec(), name("ObjectProperty"), name("ObjectProperty"), vec![0], map, end()].concat());
        for (what, value, over) in [("HealthMax", 240u64, 1u64), ("Health", 90, 1), ("MaxEnergy", 240, 1), ("Energy", 9, 5)] {
            d.extend([name(&format!("/Game/ATTRIB_{what}.ATTRIB_{what}")), end(), value.to_le_bytes().to_vec(), over.to_le_bytes().to_vec()].concat());
        }
        let things = ["ITEM_FirstAidKit_C_12", "AMMO_Shotgun_FlechetteRound_C_9", "HANDHELD_Pipe_C_4"].map(|n| object(&format!("PAWN_Hacker_Implant_C_1.COMP_HackerInventory.{n}")));
        let set = [vec![0; 4], 3u32.to_le_bytes().to_vec(), things.concat()].concat();
        d.extend([name("ItemSet"), name("SetProperty"), (set.len() as u64).to_le_bytes().to_vec(), name("ObjectProperty"), vec![0], set, end()].concat());
        for n in [3, 40, 1] {
            d.extend([number("Count", n), number("SlotIndex", 2), end()].concat());
        }
        d
    }

    #[test]
    fn counts_and_health_are_read_and_written() {
        let head = [vec![0; HEAD], vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 11]].concat();
        let file = pack(&head, &sample());
        assert!(looks(&file));
        assert_eq!(unpack(&file).unwrap(), sample());
        let mut t = parse(&file).unwrap();
        assert_eq!(*t.view, serde_json::json!({"Hacker": {"Health": 90}, "Items": {"First Aid Kit": 3}, "Ammunition": {"Shotgun Flechette Round": 40}}));
        assert_eq!(t.to_bytes().unwrap(), file);
        t.set("/Items/First Aid Kit", serde_json::json!(12)).unwrap();
        t.set("/Hacker/Health", serde_json::json!(240)).unwrap();
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view["Items"]["First Aid Kit"], 12);
        assert_eq!(back.view["Hacker"]["Health"], 240);
    }
}
