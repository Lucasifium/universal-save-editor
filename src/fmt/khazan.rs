//! The First Berserker: Khazan, `SaveGame00_Player.sav`: a plain Unreal save whose `SavedDMs`
//! hold one packed block of bytes each. A block is a row of Unreal chunks with zlib streams, and
//! unpacks to its own size and a list of properties. What Khazan is and owns is in the block of
//! the class `xxCharacterInfoDM`.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue_tags::{items, tag, tags, text, within};
use crate::tree::TreeDoc;
use std::io::{Read, Write};

pub const KIND: &str = "The First Berserker: Khazan save";

const CLASS: &[u8] = b"xxSaveGameForPlayer\0";
const LIST: &[u8] = b"\x09\0\0\0SavedDMs\0";
const OWNER: &str = "/Script/BBQ.xxCharacterInfoDM";
const MARK: &[u8] = b"\xC1\x83\x2A\x9E\0\0\0\0\0\0\x02\0\0\0\0\0";
const CHUNK: usize = 1 << 17;
/// More than any save holds.
const MOST: usize = 1 << 28;
const HEAD: usize = 48;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && memchr::memmem::find(&d[..d.len().min(4096)], CLASS).is_some()
}

/// Where the packed block is, and where the sizes are that count it.
struct Block {
    from: usize,
    end: usize,
    sizes: [usize; 4],
}

/// Where the size of the property at `at` is.
fn size_at(d: &[u8], at: usize) -> Option<usize> {
    Some(text(d, text(d, at)?.1)?.1)
}

fn block(d: &[u8]) -> Option<Block> {
    let list = memchr::memmem::find(d, LIST)?;
    let array = tag(d, list)?;
    for item in items(d, &array)? {
        let class = item.iter().find(|t| t.name == "ClassPath").and_then(|t| text(d, t.at));
        if class.is_some_and(|c| c.0 == OWNER) {
            let n = item.iter().position(|t| t.name == "ByteData")?;
            // The property starts where the one before it ends.
            let own = size_at(d, item[n.checked_sub(1)?].end)?;
            let t = &item[n];
            (t.kind == "ArrayProperty" && Some(u32_at(d, t.at)? as usize) == (t.end - t.at).checked_sub(4)).then_some(())?;
            return Some(Block { from: t.at + 4, end: t.end, sizes: [size_at(d, list)?, size_at(d, array.at + 4)?, own, t.at] });
        }
    }
    None
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let (mut at, mut out) = (0, vec![]);
    while at < d.len() {
        d.get(at..)?.strip_prefix(MARK)?;
        let (packed, size) = (u32_at(d, at + 16)? as usize, u32_at(d, at + 24)? as usize);
        let from = at + HEAD;
        at = from.checked_add(packed)?;
        let before = out.len();
        flate2::read::ZlibDecoder::new(d.get(from..at)?).take(CHUNK as u64 + 1).read_to_end(&mut out).ok()?;
        if out.len() - before != size || size > CHUNK || out.len() > MOST {
            return None;
        }
    }
    (u32_at(&out, 0)? as usize == out.len() - 4).then_some(out)
}

fn pack(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(b) = block(outer) else { return outer.to_vec() };
    let mut packed = vec![];
    for chunk in inner.chunks(CHUNK) {
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        let Ok(stream) = z.write_all(chunk).and_then(|()| z.finish()) else { return outer.to_vec() };
        let sizes = [(stream.len() as u64).to_le_bytes(), (chunk.len() as u64).to_le_bytes()].concat();
        packed.extend([MARK, &sizes, &sizes, &stream].concat());
    }
    let mut out = [&outer[..b.from], &packed, &outer[b.end..]].concat();
    for at in b.sizes {
        let size = u32_at(outer, at).unwrap_or(0) as usize + packed.len() - (b.end - b.from);
        out[at..at + 4].copy_from_slice(&(size as u32).to_le_bytes());
    }
    out
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let bad = "Khazan's own values were not found in this save";
    let at = block(file).ok_or(bad)?;
    let d = &unpack(&file[at.from..at.end]).ok_or(bad)?;
    let me = tags(d, 4).find(|t| t.name == "MyCharacterInfo").ok_or(bad)?;
    let mut b = Builder::new(d);
    let field = |name: &str, kind: &str| within(d, &me, name).filter(|t| t.kind == kind);
    // The skill points of a map with one entry: its number is the last thing in it.
    let single = |name: &str| field(name, "MapProperty").filter(|t| u32_at(d, t.at + 4) == Some(1)).map(|t| t.end - 4);
    for (label, at, kind, editable) in [
        ("Gold", field("Gold", "IntProperty").map(|t| t.at), Kind::I32, true),
        ("Lacrima", field("CurExp", "Int64Property").map(|t| t.at), Kind::I64, true),
        ("Level", field("Level", "IntProperty").map(|t| t.at), Kind::I32, false),
        ("Skill points", single("SkillPoints"), Kind::I32, true),
        ("Weapon mastery", single("MasteryLevels"), Kind::I32, false),
    ] {
        let Some(at) = at else { continue };
        if editable {
            b.field(&["Khazan", label], at, kind);
        } else if let Some(n) = u32_at(d, at) {
            b.info(&["Khazan", label], n);
        }
    }
    let stats = field("DefaultStatus", "ArrayProperty").and_then(|t| items(d, &t)).unwrap_or_default();
    for stat in stats {
        let part = |name: &str| stat.iter().find(|t| t.name == name);
        let name = part("Status").and_then(|t| text(d, t.at)).and_then(|(n, _)| n.strip_prefix("EGrBaseStatus::"));
        if let (Some(name), Some(at)) = (name, part("Value").filter(|t| t.kind == "Int64Property").map(|t| t.at)) {
            b.field(&["Attributes", name], at, Kind::I64);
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

    fn name(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat()
    }

    /// A property: its name, its kind, what describes it and its value.
    fn prop(n: &str, kind: &str, about: &[u8], value: &[u8]) -> Vec<u8> {
        [name(n), name(kind), (value.len() as u64).to_le_bytes().to_vec(), about.to_vec(), vec![0], value.to_vec()].concat()
    }

    fn structs(n: &str, items: &[Vec<u8>]) -> Vec<u8> {
        let all: Vec<u8> = items.iter().flat_map(|i| [i.clone(), name("None")].concat()).collect();
        let about = [name("Thing"), vec![0; 16]].concat();
        let value = [(items.len() as u32).to_le_bytes().to_vec(), prop(n, "StructProperty", &about, &all)].concat();
        prop(n, "ArrayProperty", &name("StructProperty"), &value)
    }

    fn sample() -> Vec<u8> {
        let one = |v: i32| [&[0; 4][..], &1u32.to_le_bytes(), &name("Weapon"), &v.to_le_bytes()].concat();
        let map = [name("EnumProperty"), name("IntProperty")].concat();
        let stat = [prop("Status", "EnumProperty", &name("EGrBaseStatus"), &name("EGrBaseStatus::Strength")), prop("Value", "Int64Property", &[], &40i64.to_le_bytes())].concat();
        let me = [
            structs("DefaultStatus", &[stat]),
            prop("SkillPoints", "MapProperty", &map, &one(19)),
            prop("Gold", "IntProperty", &[], &500i32.to_le_bytes()),
            prop("Level", "IntProperty", &[], &35i32.to_le_bytes()),
            prop("CurExp", "Int64Property", &[], &1234i64.to_le_bytes()),
            name("None"),
        ]
        .concat();
        let inner = [prop("Pad", "StrProperty", &[], &vec![7; CHUNK]), prop("MyCharacterInfo", "StructProperty", &[name("CharacterInfo"), vec![0; 16]].concat(), &me), name("None")].concat();
        let inner = [(inner.len() as u32).to_le_bytes().to_vec(), inner].concat();
        let item = |class: &str, bytes: &[u8]| [prop("ClassPath", "StrProperty", &[], &name(class)), prop("ByteData", "ArrayProperty", &name("ByteProperty"), &[&(bytes.len() as u32).to_le_bytes()[..], bytes].concat())].concat();
        let file = |bytes: &[u8]| [b"GVAS".to_vec(), vec![1; 30], CLASS.to_vec(), structs("SavedDMs", &[item("/Script/BBQ.xxZoneDM", b"zone"), item(OWNER, bytes)]), name("None")].concat();
        pack(&file(b"none"), &inner)
    }

    #[test]
    fn the_block_of_the_character_is_edited() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(*t.view, json!({"Khazan": {"Gold": 500, "Lacrima": 1234, "Level": 35, "Skill points": 19}, "Attributes": {"Strength": 40}}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Khazan/Gold", json!(999_999)).unwrap();
        t.set("/Khazan/Lacrima", json!(987_654_321)).unwrap();
        let new = t.to_bytes().unwrap();
        let back = parse(&new).unwrap();
        assert_eq!((&back.view["Khazan"]["Gold"], &back.view["Khazan"]["Lacrima"]), (&json!(999_999), &json!(987_654_321)));
        // The list of properties still ends where the file does.
        let list = memchr::memmem::find(&new, LIST).unwrap();
        assert_eq!(tag(&new, list).unwrap().end + name("None").len(), new.len());
    }

    #[test]
    fn a_cut_save_is_refused() {
        let d = sample();
        for end in 0..d.len() - 9 {
            assert!(parse(&d[..end]).is_err());
        }
    }
}
