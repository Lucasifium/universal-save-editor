//! Aliens: Dark Descent saves: a head of 32 bytes (a mark, a zero, the size unpacked and the
//! SHA-1 of what is unpacked), then a gzip stream. Unpacked it is an Unreal save with a map of
//! the level's objects, each with its values as names and raw bytes. The base, the UNSS Otago,
//! keeps the materials, supplies and marines; a level keeps the squad that is in it.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue_tags::{items, tags, text, Tag};
use crate::tree::TreeDoc;
use sha1::{Digest, Sha1};
use std::io::{Read, Write};
use std::ops::Range;

pub const KIND: &str = "Aliens: Dark Descent save";

const MAGIC: &[u8] = b"\xED\xC0\xDA\x71\0\0\0\0";
const CLASS: &[u8] = b"/Script/ASF.LevelSaveGame\0";
const HEAD: usize = 32;
/// The largest real saves unpack to about 25 MB.
const MOST: u32 = 1 << 28;

const RESOURCES: &[(&str, &str, &str)] = &[
    ("Resource.Material", "Base", "Materials"),
    ("Resource.XenoSample", "Base", "Xeno samples"),
    ("Supplies.Tool", "Supplies", "Tools"),
    ("Supplies.MedicalSupplies", "Supplies", "Medikits"),
    ("Supplies.SentryGun", "Supplies", "Sentry guns"),
    ("Supplies.AmmoClip", "Supplies", "Ammo clips"),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && d.get(HEAD..HEAD + 3) == Some(&[0x1F, 0x8B, 8])
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let size = u32_at(d, 8).filter(|size| *size <= MOST)?;
    let mut out = vec![];
    flate2::read::GzDecoder::new(&d[HEAD..]).take(u64::from(size) + 1).read_to_end(&mut out).ok()?;
    (out.len() == size as usize).then_some(out)
}

fn pack(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut z = flate2::GzBuilder::new().operating_system(11).write(vec![], flate2::Compression::default());
    let Ok(packed) = z.write_all(inner).and_then(|()| z.finish()) else { return outer.to_vec() };
    [MAGIC, &(inner.len() as u32).to_le_bytes(), &Sha1::digest(inner), &packed].concat()
}

/// One value of an object: the part of the object it belongs to, its name, and where its bytes are.
struct Kept<'a> {
    part: &'a str,
    name: &'a str,
    data: Range<usize>,
}

fn kept<'a>(d: &'a [u8], item: &[Tag<'a>]) -> Option<Kept<'a>> {
    let one = |name| item.iter().find(|t| t.name == name);
    let datas = one("Datas")?;
    let at = datas.at + 4;
    let end = at.checked_add(u32_at(d, datas.at)? as usize).filter(|end| *end <= datas.end)?;
    Some(Kept { part: text(d, one("ComponentName")?.at)?.0, name: text(d, one("PropertyName")?.at)?.0, data: at..end })
}

fn values<'a>(d: &'a [u8], object: &[Tag<'a>]) -> Vec<Kept<'a>> {
    let list = object.iter().find(|t| t.name == "Properties").and_then(|t| items(d, t));
    list.unwrap_or_default().iter().filter_map(|item| kept(d, item)).collect()
}

/// The values of every object in the level: those that belong to it, then those that came into
/// it, such as the squad of a mission.
fn objects(d: &[u8]) -> Option<Vec<Vec<Kept<'_>>>> {
    let from = d[..d.len().min(8192)].windows(CLASS.len()).position(|w| w == CLASS)? + CLASS.len();
    let map = tags(d, from).find(|t| t.name == "SavedObjects" && t.kind == "MapProperty")?;
    let whole = d;
    let d = &d[..map.end];
    let mut at = map.at + 8;
    let mut out = vec![];
    for _ in 0..u32_at(d, map.at + 4)? {
        let object: Vec<_> = tags(d, text(d, at)?.1).collect();
        at = text(d, object.last()?.end)?.1;
        out.push(values(d, &object));
    }
    let more = tags(whole, from).find(|t| t.name == "SavedDynamicObjects").and_then(|t| items(whole, &t));
    out.extend(more.unwrap_or_default().iter().map(|object| values(whole, object)));
    Some(out)
}

/// A text that may be in the wide form (a length below zero).
fn wide_text(d: &[u8], at: usize) -> Option<String> {
    let n = u32_at(d, at)? as i32;
    if n >= 0 {
        return Some(text(d, at)?.0.to_string());
    }
    let from = at + 4;
    let end = from.checked_add((n.unsigned_abs() as usize).checked_mul(2)?)?;
    let units: Vec<u16> = d.get(from..end)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some(String::from_utf16_lossy(&units).trim_end_matches('\0').to_string())
}

/// Counts by gameplay tag: a zero, how many, then a tag and a whole number each.
fn counts<'a>(d: &'a [u8], data: &Range<usize>) -> Option<Vec<(&'a str, usize)>> {
    let d = &d[..data.end];
    let mut at = data.start + 8;
    let mut out = vec![];
    for _ in 0..u32_at(d, data.start + 4)? {
        let tag = tags(d, at).find(|t| t.name == "TagName")?;
        let count = text(d, tag.end)?.1;
        u32_at(d, count)?;
        out.push((text(d, tag.at)?.0, count));
        at = count + 4;
    }
    Some(out)
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let d = &unpack(file).ok_or("this isn't an Aliens: Dark Descent save, or it is damaged")?;
    let all = objects(d).ok_or("this part of the save has no marines or supplies: open the one for the Otago or for a mission")?;
    let mut b = Builder::new(d);
    let mut names = std::collections::HashMap::new();
    for object in &all {
        let one = |part, name| object.iter().find(|k| k.part == part && k.name == name).map(|k| &k.data);
        let four = |name| one("None", name).filter(|r| r.len() == 4).map(|r| r.start);
        for name in ["Engineers", "Physicians"] {
            if let Some(at) = four(name) {
                b.field(&["Base", name], at, Kind::I32);
            }
        }
        if let Some(list) = one("InventoryResourceComponent", "Resources").and_then(|r| counts(d, r)) {
            for (code, group, name) in RESOURCES {
                if let Some((_, at)) = list.iter().find(|x| x.0 == *code) {
                    b.field(&[group, name], *at, Kind::I32);
                }
            }
        }
        let Some(look) = one("None", "Customization") else { continue };
        let name = tags(&d[..look.end], look.start).find(|t| t.name == "Name").and_then(|t| wide_text(d, t.at)).unwrap_or_default();
        // Those who are not in the squad start without a bravery of their own.
        let own = four("InitialBravery").and_then(|at| u32_at(d, at)).is_some_and(|v| (1..=1000).contains(&v));
        let (Some(points), Some(level), true) = (four("NbXPPoints"), four("Level"), own && !name.is_empty()) else { continue };
        let n = names.entry(name.clone()).and_modify(|n| *n += 1).or_insert(1);
        let name = if *n > 1 { format!("{name} ({n})") } else { name };
        b.info(&["Marines", &name, "Level"], u32_at(d, level));
        b.field(&["Marines", &name, "Experience"], points, Kind::I32);
        if let Some(at) = four("LostHealth") {
            let lost = u32_at(d, at).map_or(0.0, f32::from_bits);
            if (0.0..=1000.0).contains(&lost) {
                b.ranged(&["Marines", &name, "Lost health"], at, Kind::F32, 0, lost.ceil() as i64);
            }
        }
    }
    if b.is_empty() {
        return Err("this part of the save has no marines or supplies: open the one for the Otago or for a mission".into());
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

    fn prop(name: &str, kind: &str, head: &[u8], body: &[u8]) -> Vec<u8> {
        [s(name), s(kind), (body.len() as u32).to_le_bytes().to_vec(), vec![0; 4], head.to_vec(), vec![0], body.to_vec()].concat()
    }

    fn array(name: &str, of: &str, body: &[u8]) -> Vec<u8> {
        prop(name, "ArrayProperty", &s(of), body)
    }

    fn value(part: &str, name: &str, data: &[u8]) -> Vec<u8> {
        let datas = [&(data.len() as u32).to_le_bytes(), data].concat();
        [prop("ComponentName", "NameProperty", &[], &s(part)), prop("PropertyName", "NameProperty", &[], &s(name)), array("Datas", "ByteProperty", &datas), s("None")].concat()
    }

    fn object(name: &str, values: &[Vec<u8>]) -> Vec<u8> {
        let inner = prop("Properties", "StructProperty", &[s("PropertySaveStruct"), vec![0; 16]].concat(), &values.concat());
        [s(name), array("Properties", "StructProperty", &[&(values.len() as u32).to_le_bytes()[..], &inner].concat()), s("None")].concat()
    }

    fn save() -> Vec<u8> {
        let count = |code: &str, n: i32| [prop("TagName", "NameProperty", &[], &s(code)), s("None"), n.to_le_bytes().to_vec()].concat();
        let list = [vec![0; 4], 2u32.to_le_bytes().to_vec(), count("Resource.Material", 140), count("Supplies.Tool", 13)].concat();
        let wide: Vec<u8> = [&(-4i32).to_le_bytes()[..], "Ли1\0".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>().as_slice()].concat();
        let look = [prop("Name", "StrProperty", &[], &wide), s("None")].concat();
        let marine = |bravery: i32| {
            object("Marine", &[
                value("None", "LostHealth", &7.5f32.to_le_bytes()),
                value("None", "InitialBravery", &bravery.to_le_bytes()),
                value("None", "NbXPPoints", &70i32.to_le_bytes()),
                value("None", "Level", &8i32.to_le_bytes()),
                value("None", "Customization", &look),
            ])
        };
        let all = [object("Medbay", &[value("None", "Physicians", &4i32.to_le_bytes())]), object("Bag", &[value("InventoryResourceComponent", "Resources", &list)]), marine(-1)];
        let map = prop("SavedObjects", "MapProperty", &[s("NameProperty"), s("StructProperty")].concat(), &[vec![0; 4], 3u32.to_le_bytes().to_vec(), all.concat()].concat());
        let came = marine(10);
        let came = prop("SavedDynamicObjects", "StructProperty", &[s("Data"), vec![0; 16]].concat(), &came[4 + "Marine".len() + 1..]);
        let came = array("SavedDynamicObjects", "StructProperty", &[&1u32.to_le_bytes()[..], &came].concat());
        pack(&[], &[b"GVAS".to_vec(), vec![1; 40], CLASS.to_vec(), map, came, s("None"), vec![0; 4]].concat())
    }

    #[test]
    fn opens_edits_and_packs_again() {
        let d = save();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(*t.view, json!({
            "Base": {"Physicians": 4, "Materials": 140},
            "Supplies": {"Tools": 13},
            "Marines": {"Ли1": {"Level": 8, "Experience": 70, "Lost health": 7.5}},
        }));
        assert_eq!(t.to_bytes().unwrap(), d);
        assert!(t.editable.get("/Marines/Ли1/Level").is_none());
        t.set("/Base/Materials", json!(500)).unwrap();
        t.set("/Marines/Ли1/Lost health", json!(0)).unwrap();
        let new = t.to_bytes().unwrap();
        assert_eq!(new[12..32], Sha1::digest(unpack(&new).unwrap())[..]);
        assert_eq!(parse(&new).unwrap().view["Base"]["Materials"], 500);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = save();
        for end in 0..d.len() {
            assert!(!looks(&d[..end]) || parse(&d[..end]).is_err());
        }
        let inner = unpack(&d).unwrap();
        for at in 0..inner.len() {
            let mut bad = inner.clone();
            bad[at] = 0xF5;
            let _ = parse(&pack(&[], &bad));
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
