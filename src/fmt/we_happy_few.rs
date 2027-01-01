//! We Happy Few: a head that ends in the size and MD5 of the data, a class name and the size of
//! one zlib stream. The stream holds Unreal properties whose names all carry a number behind
//! them. What an item is stands in a list of classes at the end of the save.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue_tags::text;
use crate::tree::TreeDoc;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use md5::Digest;
use memchr::memmem;
use std::io::{Read, Write};
use std::ops::Range;

pub const KIND: &str = "We Happy Few save";

const CLASS: &[u8] = b"/Script/GlimpseGame.GlimpseSaveGameWorldState\0";
/// How far in front of the class name the MD5 starts. The size of the data stands eight bytes
/// before that.
const SUM: usize = 20;
const MOST: u64 = 512 << 20;

struct Tag<'a> {
    name: &'a str,
    kind: &'a str,
    /// The struct, or what a list is made of.
    of: &'a str,
    value: Range<usize>,
}

/// A name and the number behind it.
fn name(d: &[u8], at: usize) -> Option<(&str, usize)> {
    text(d, at).map(|(name, at)| (name, at + 4))
}

fn tag(d: &[u8], at: usize) -> Option<Tag<'_>> {
    let (title, at) = name(d, at)?;
    if title == "None" {
        return None;
    }
    let (kind, at) = name(d, at)?;
    let size = u32_at(d, at)? as usize;
    let at = at + 8;
    let (of, at) = match kind {
        "StructProperty" => name(d, at).map(|(of, at)| (of, at + 16))?,
        "ArrayProperty" | "SetProperty" | "ByteProperty" | "EnumProperty" => name(d, at)?,
        "MapProperty" => ("", name(d, name(d, at)?.1)?.1),
        // The value itself stands here, in front of the mark.
        "BoolProperty" => return (*d.get(at + 1)? == 0 && size == 0).then_some(Tag { name: title, kind, of: "", value: at..at + 2 }),
        _ => ("", at),
    };
    let at = at + if *d.get(at)? == 0 { 1 } else { 17 };
    let end = at.checked_add(size).filter(|end| *end <= d.len())?;
    Some(Tag { name: title, kind, of, value: at..end })
}

fn tags(d: &[u8], mut at: usize) -> impl Iterator<Item = Tag<'_>> {
    std::iter::from_fn(move || tag(d, at).inspect(|t| at = t.value.end))
}

fn find<'a>(d: &'a [u8], outer: &Range<usize>, name: &str) -> Option<Tag<'a>> {
    tags(&d[..outer.end], outer.start).find(|t| t.name == name)
}

/// The structs in a list: each one's properties run to a `None`.
fn items(d: &[u8], list: &Tag) -> Vec<Range<usize>> {
    let mut out = vec![];
    let d = &d[..list.value.end];
    let Some(first) = tag(d, list.value.start + 4).filter(|t| t.kind == "StructProperty" && list.of == t.kind) else { return out };
    let mut at = first.value.start;
    for _ in 0..u32_at(d, list.value.start).unwrap_or(0) {
        let end = tags(d, at).last().map_or(at, |t| t.value.end);
        let Some((_, next)) = name(d, end) else { break };
        out.push(at..end);
        at = next;
    }
    out
}

/// `/Game/.../EmptyAtomizer.EmptyAtomizer_C` is "Empty Atomizer".
fn shown(class: &str) -> String {
    let id = class.rsplit(['.', '/']).next().unwrap_or(class);
    let mut out = String::new();
    for c in id.strip_suffix("_C").unwrap_or(id).replace('_', " ").chars() {
        if c.is_uppercase() && out.ends_with(char::is_lowercase) {
            out.push(' ');
        }
        out.push(if out.is_empty() { c.to_ascii_uppercase() } else { c });
    }
    out
}

/// Where the class name starts and where the stream does.
fn places(d: &[u8]) -> Option<(usize, usize)> {
    let class = memmem::find(&d[..d.len().min(0x400)], CLASS)?;
    let stream = class + CLASS.len() + 4;
    (class >= SUM + 8 && u32_at(d, stream - 4)? as usize == d.len() - stream).then_some((class, stream))
}

pub fn looks(d: &[u8]) -> bool {
    places(d).is_some()
}

fn pack(file: &[u8], data: &[u8]) -> Vec<u8> {
    let Some((class, stream)) = places(file) else { return vec![] };
    let mut z = ZlibEncoder::new(file[..stream].to_vec(), Compression::default());
    let _ = z.write_all(data);
    let mut out = z.finish().unwrap_or_default();
    let sum = class - SUM;
    let packed = (out.len() - stream) as u32;
    out[sum - 8..sum - 4].copy_from_slice(&(data.len() as u32).to_le_bytes());
    out[sum..sum + 16].copy_from_slice(&md5::Md5::digest(data));
    out[stream - 4..stream].copy_from_slice(&packed.to_le_bytes());
    out
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let (_, stream) = places(file).ok_or(problem!(OtherFile, "Not a We Happy Few save"))?;
    let mut d = vec![];
    ZlibDecoder::new(&file[stream..]).take(MOST + 1).read_to_end(&mut d).map_err(|e| e.to_string())?;
    if d.len() as u64 > MOST {
        return Err(problem!(TooBig).into());
    }
    let all = 0..d.len();
    let player = find(&d, &all, "Player").ok_or(problem!(NoPlayer, "This save has no player in it"))?.value;
    let classes: Vec<&str> = find(&d, &all, "ClassMap")
        .and_then(|map| find(&d, &map.value, "Classes"))
        .map_or(vec![], |list| items(&d, &list))
        .iter()
        .map(|c| find(&d, c, "ClassReference").and_then(|r| text(&d, r.value.start)).map_or("", |t| if t.0.len() > 512 { "" } else { t.0 }))
        .collect();
    let mut b = Builder::new(&d);
    let character = find(&d, &player, "Character").map(|c| c.value);
    let places = [
        ("Bag", character.and_then(|c| find(&d, &c, "Inventory"))),
        ("Holster", find(&d, &player, "HolsterInventory")),
        ("Clothes", find(&d, &player, "ClothingInventory")),
        ("Pneumatic Stash", find(&d, &player, "StashInventory")),
    ];
    for (group, place) in places {
        let Some(list) = place.and_then(|p| find(&d, &p.value, "Items")) else { continue };
        for (i, item) in items(&d, &list).iter().enumerate() {
            let Some(item) = find(&d, item, "Pickup").map(|p| p.value) else { continue };
            let class = find(&d, &item, "ClassIndex").and_then(|c| u32_at(&d, c.value.start)).and_then(|i| classes.get(i as usize));
            let row = (i + 1).to_string();
            b.info(&[group, &row, "Item"], class.map_or("?".into(), |c| shown(c)));
            if let Some(n) = find(&d, &item, "CurrentStackSize").filter(|t| t.kind == "IntProperty") {
                b.ranged(&[group, &row, "Amount"], n.value.start, Kind::I32, 1, i32::MAX.into());
            }
            if let Some(n) = find(&d, &item, "Durability").filter(|t| t.kind == "FloatProperty") {
                b.ranged(&[group, &row, "Condition"], n.value.start, Kind::F32, 0, 1);
            }
        }
    }
    if let Some(list) = find(&d, &player, "SkillStates") {
        for (i, skill) in items(&d, &list).into_iter().enumerate() {
            let id = find(&d, &skill, "SkillKey").and_then(|k| name(&d, k.value.start)).map(|k| k.0);
            if let (Some(id), Some(bought)) = (id, find(&d, &skill, "bIsBought").filter(|t| t.kind == "BoolProperty")) {
                let row = (i + 1).to_string();
                b.info(&["Skills", &row, "Skill"], shown(id));
                b.tick(&["Skills", &row, "Learned"], bought.value.start, Kind::U8, 0);
            }
        }
    }
    if b.is_empty() {
        return Err(problem!(Nothing, "Nothing is carried in this save yet").into());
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

    fn n(t: &str) -> Vec<u8> {
        [s(t), vec![0; 4]].concat()
    }

    fn property(name: &str, kind: &str, of: Option<&str>, body: &[u8]) -> Vec<u8> {
        let mut out = [n(name), n(kind), (body.len() as u32).to_le_bytes().to_vec(), vec![0; 4]].concat();
        out.extend(of.map_or(vec![], n));
        out.resize(out.len() + if kind == "StructProperty" { 17 } else { 1 }, 0);
        [out, body.to_vec()].concat()
    }

    fn list(name: &str, all: &[Vec<u8>]) -> Vec<u8> {
        let rows = all.iter().flat_map(|r| [r.clone(), n("None")].concat()).collect::<Vec<_>>();
        let body = [(all.len() as u32).to_le_bytes().to_vec(), property(name, "StructProperty", Some("Some"), &rows)].concat();
        property(name, "ArrayProperty", Some("StructProperty"), &body)
    }

    fn part(name: &str, inner: &[Vec<u8>]) -> Vec<u8> {
        property(name, "StructProperty", Some("Some"), &[inner.concat(), n("None")].concat())
    }

    fn item(class: i32, amount: i32) -> Vec<u8> {
        part("Pickup", &[
            property("ClassIndex", "IntProperty", None, &class.to_le_bytes()),
            property("CurrentStackSize", "IntProperty", None, &amount.to_le_bytes()),
            property("Durability", "FloatProperty", None, &0.5f32.to_le_bytes()),
        ])
    }

    #[test]
    fn stacks_and_skills_change_and_the_md5_follows() {
        let skill = [property("SkillKey", "NameProperty", None, &n("LightningSpeed")), [n("bIsBought"), n("BoolProperty"), vec![0; 10]].concat()].concat();
        let class = |c: &str| property("ClassReference", "StructProperty", Some("StringClassReference"), &s(c));
        let data = [
            part("Player", &[
                part("Character", &[part("Inventory", &[list("Items", &[item(1, 4)])])]),
                part("StashInventory", &[list("Items", &[item(0, 1)])]),
                list("SkillStates", &[skill]),
            ]),
            part("ClassMap", &[list("Classes", &[class("/Game/JollyBrolly.JollyBrolly_C"), class("/Game/EmptyAtomizer.EmptyAtomizer_C")])]),
            n("None"),
        ]
        .concat();
        let head = [&[0x12, 0, 0, 0][..], &[0; 24], &(CLASS.len() as u32).to_le_bytes(), CLASS, &[0; 4]].concat();
        let d = pack(&head, &data);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Bag"]["1"], json!({"Item": "Empty Atomizer", "Amount": 4, "Condition": 0.5}));
        assert_eq!(t.view["Pneumatic Stash"]["1"]["Item"], json!("Jolly Brolly"));
        assert_eq!(t.view["Skills"]["1"], json!({"Skill": "Lightning Speed", "Learned": false}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Bag/1/Amount", json!(9)).unwrap();
        t.set("/Skills/1/Learned", json!(true)).unwrap();
        let out = t.to_bytes().unwrap();
        let (class, stream) = places(&out).unwrap();
        let mut back = vec![];
        ZlibDecoder::new(&out[stream..]).read_to_end(&mut back).unwrap();
        assert_eq!(back.len(), data.len());
        assert_eq!(back.iter().zip(&data).filter(|(a, b)| a != b).count(), 2);
        assert_eq!(out[class - SUM..class - SUM + 16], md5::Md5::digest(&back)[..]);
        assert_eq!(*parse(&out).unwrap().view, *t.view);
    }
}
