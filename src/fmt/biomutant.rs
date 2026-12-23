//! Biomutant `BIOMUTANT_SaveGame<nn>.sav`: an Unreal head up to the name of the save's class, the
//! size unpacked, a CRC-32 and the rest of the save as a zlib stream with every bit turned over.
//! The CRC-32 is of the stream the right way round, and starts from a number of the game's own.
//! Unpacked it is a list of Unreal properties.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue_tags::{items, tags, text, within, Tag};
use crate::tree::TreeDoc;
use std::io::{Read, Write};

pub const KIND: &str = "Biomutant save";

const CLASS: &[u8] = b"\x12\0\0\0BiomutantSaveGame\0";
const CRC_START: u32 = 0x1EFE_1EFE;
/// Real saves unpack to about 20 MB.
const MOST: u32 = 1 << 28;

/// In the order the game keeps them.
const ATTRIBUTES: [&str; 6] = ["Strength", "Vitality", "Charisma", "Intellect", "Agility", "Luck"];
const POINTS: &[(&str, &str)] = &[("TalentPoints", "Upgrade points"), ("BioPoints", "Bio points"), ("KarmaPoints", "Psi points")];
const RESOURCES: &[(&str, &str)] = &[
    ("CeramicResource", "Ceramic"),
    ("MetalResource", "Metal"),
    ("PlasticResource", "Plastic"),
    ("RubberResource", "Rubber"),
    ("WoodResource", "Wood"),
];
const SUPPLIES: &[(&str, &str)] = &[
    ("HealthpackSmall", "Small health packs"),
    ("EmergencyPack", "Emergency packs"),
    ("PillsBox", "Boxes of pills"),
    ("PillsJar", "Jars of pills"),
    ("Syringe", "Syringes"),
];

/// Where the size unpacked is.
fn start(d: &[u8]) -> Option<usize> {
    if !d.starts_with(b"GVAS") {
        return None;
    }
    let head = &d[..d.len().min(8192)];
    let at = head.windows(CLASS.len()).position(|w| w == CLASS)? + CLASS.len();
    // The settings have the same class and are not packed.
    (d.get(at + 8..at + 10)? == [!0x78, !0x9C]).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    start(d).is_some()
}

fn crc(d: &[u8]) -> u32 {
    !super::crc32_raw(CRC_START, d)
}

fn turned(d: &[u8]) -> Vec<u8> {
    d.iter().map(|b| !b).collect()
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let at = start(d)?;
    let size = u32_at(d, at).filter(|size| *size <= MOST)?;
    let mut out = vec![];
    flate2::read::ZlibDecoder::new(&turned(&d[at + 8..])[..]).take(u64::from(size) + 1).read_to_end(&mut out).ok()?;
    (out.len() == size as usize).then_some(out)
}

fn pack(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(at) = start(outer) else { return outer.to_vec() };
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    let Ok(packed) = z.write_all(inner).and_then(|()| z.finish()) else { return outer.to_vec() };
    [&outer[..at], &(inner.len() as u32).to_le_bytes(), &crc(&packed).to_le_bytes(), &turned(&packed)].concat()
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let d = &unpack(file).ok_or("this isn't a Biomutant save, or it is damaged")?;
    let bad = "what the character has was not found";
    let player = tags(d, 0).find(|t| t.name == "PlayerSaveData").ok_or(bad)?;
    let character = within(d, &player, "CharacterSave").ok_or(bad)?;
    let mut b = Builder::new(d);
    let whole = |of: &Tag<'_>, name| within(d, of, name).and_then(|t| t.whole());
    if let Some(at) = whole(&character, "Gold") {
        b.field(&["Character", "Green leaves"], at, Kind::I32);
    }
    if let Some(at) = whole(&character, "CharacterLevel") {
        b.ranged(&["Character", "Level"], at, Kind::I32, 1, 100);
    }
    if let Some(at) = whole(&character, "CharacterXP") {
        b.field(&["Character", "Experience"], at, Kind::I32);
    }
    if let Some(points) = within(d, &player, "PlayerPoints") {
        for (code, name) in POINTS {
            if let Some(at) = whole(&points, code) {
                b.field(&["Character", name], at, Kind::I32);
            }
        }
    }
    for t in tags(&d[..character.end], character.at).filter(|t| t.name == "CharacterAttributes") {
        if let (Some(name), Some(at)) = (ATTRIBUTES.get(t.index as usize), t.whole()) {
            b.field(&["Attributes", name], at, Kind::I32);
        }
    }
    let list = within(d, &character, "CharacterInventory").and_then(|t| within(d, &t, "Items"));
    let list = list.and_then(|t| items(d, &t)).unwrap_or_default();
    for (group, names) in [("Resources", RESOURCES), ("Supplies", SUPPLIES)] {
        for (code, name) in names {
            let item = list.iter().find(|item| item.iter().any(|t| t.name == "Name" && text(d, t.at).is_some_and(|x| x.0 == *code)));
            if let Some(at) = item.and_then(|item| item.iter().find(|t| t.name == "StackCount")).and_then(Tag::whole) {
                b.field(&[group, name, "Count"], at, Kind::I32);
            }
        }
    }
    if b.is_empty() {
        return Err(bad.into());
    }
    b.inside(file, pack);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn s(t: &str) -> Vec<u8> {
        [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), b"\0"].concat()
    }

    fn prop(name: &str, kind: &str, index: u32, head: &[u8], body: &[u8]) -> Vec<u8> {
        [s(name), s(kind), (body.len() as u32).to_le_bytes().to_vec(), index.to_le_bytes().to_vec(), head.to_vec(), vec![0], body.to_vec()].concat()
    }

    fn int(name: &str, v: i32) -> Vec<u8> {
        prop(name, "IntProperty", 0, &[], &v.to_le_bytes())
    }

    fn group(name: &str, props: &[Vec<u8>]) -> Vec<u8> {
        prop(name, "StructProperty", 0, &[s("Data"), vec![0; 16]].concat(), &[props.concat(), s("None")].concat())
    }

    fn save() -> Vec<u8> {
        let item = |name: &str, count| [prop("Name", "StrProperty", 0, &[], &s(name)), int("StackCount", count), s("None")].concat();
        let inner = prop("Items", "StructProperty", 0, &[s("Data"), vec![0; 16]].concat(), &[item("Junk08", 1), item("WoodResource", 820)].concat());
        let items = prop("Items", "ArrayProperty", 0, &s("StructProperty"), &[vec![2, 0, 0, 0], inner].concat());
        let character = [
            prop("CharacterAttributes", "IntProperty", 0, &[], &40i32.to_le_bytes()),
            prop("CharacterAttributes", "IntProperty", 4, &[], &270i32.to_le_bytes()),
            int("CharacterLevel", 51),
            group("CharacterInventory", &[items]),
            int("Gold", 15575),
        ];
        let player = group("PlayerSaveData", &[group("PlayerPoints", &[int("BioPoints", 73)]), group("CharacterSave", &character)]);
        let head = [b"GVAS\x03\0\0\0".to_vec(), vec![7; 40], CLASS.to_vec(), vec![0; 8], vec![!0x78, !0x9C]].concat();
        pack(&head, &[player, s("None"), vec![0; 4]].concat())
    }

    #[test]
    fn opens_edits_and_packs_again() {
        let d = save();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(*t.view, json!({
            "Character": {"Green leaves": 15575, "Level": 51, "Bio points": 73},
            "Attributes": {"Strength": 40, "Agility": 270},
            "Resources": {"Wood": {"Count": 820}},
        }));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Character/Green leaves", json!(99_999)).unwrap();
        assert!(t.set("/Character/Level", json!(101)).is_err());
        let new = t.to_bytes().unwrap();
        let at = start(&new).unwrap();
        assert_eq!(u32_at(&new, at + 4).unwrap(), crc(&turned(&new[at + 8..])));
        assert_eq!(parse(&new).unwrap().view["Character"]["Green leaves"], 99_999);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = save();
        for end in 0..d.len() {
            assert!(parse(&d[..end]).is_err());
        }
        for at in 0..d.len() {
            let mut bad = d.clone();
            bad[at] = 0x55;
            let _ = parse(&bad);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
