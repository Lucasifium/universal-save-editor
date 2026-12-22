//! UFO: Extraterrestrials `game.sav`: "XBIG", a version, where the list of files is (and its two
//! sizes), then zlib files, the zlib list and a short trailer. The list has each file's offset,
//! packed size, size and name. `globeSave.xsv` holds the campaign and `baseSave.xsv` the names of
//! the items that the stores count by number, both as indented text: `name value` lines, and
//! blocks as a name with braces on the lines below. Edits change the value's own text.

use crate::tree::{int_in, Backend, Patches, TreeDoc};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::ops::Range;

pub const KIND: &str = "UFO: Extraterrestrials save";
const GLOBE: &str = "globeSave.xsv";
const HEAD: usize = 18;
const MOST: u64 = 64 << 20;
/// For numbers without a limit of their own: what the game's 32 bits hold.
const OPEN: i64 = i32::MAX as i64;

/// The seven attributes, as the save and the screen call them.
const SKILLS: [(&str, &str); 7] = [
    ("shooting", "Shooting"),
    ("throwing", "Throwing"),
    ("strength", "Strength"),
    ("agility", "Agility"),
    ("perception", "Perception"),
    ("bravery", "Bravery"),
    ("vitality", "Vitality"),
];
/// Aircraft, the people in a mission and the parts of the story's ship aren't stores.
const NOT_STORES: [&str; 3] = ["planetype", "neutralunit", "kentaurpartitem"];

#[derive(Clone, Debug)]
struct Entry {
    name: Vec<u8>,
    packed: Range<usize>,
    size: usize,
}

/// A number in the text, its highest value, and the attribute's own limit that has to rise with it.
#[derive(Clone, Debug)]
struct Spot {
    at: Range<usize>,
    most: i64,
    limit: Option<(Range<usize>, i64)>,
}

#[derive(Clone, Debug)]
struct Ufo {
    raw: Vec<u8>,
    list: Range<usize>,
    files: Vec<Entry>,
    text: Vec<u8>,
    spots: Vec<Spot>,
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    ZlibDecoder::new(d).take(MOST).read_to_end(&mut out).ok()?;
    Some(out)
}

fn pack(d: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::best());
    z.write_all(d).and_then(|_| z.finish()).map_err(|e| e.to_string())
}

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

impl Backend for Ufo {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.clone());
        }
        let mut patches = Patches::default();
        for (leaf, v) in changes {
            let spot = self.spots.get(*leaf).ok_or("couldn't locate an edited value")?;
            let n = int_in(v, 0, spot.most as i128, "this number")? as i64;
            patches.add(spot.at.start, spot.at.end, n.to_string().into_bytes());
            if let Some((at, _)) = spot.limit.as_ref().filter(|l| n > l.1) {
                patches.add(at.start, at.end, n.to_string().into_bytes());
            }
        }
        let text = patches.apply(&self.text)?;
        let (mut out, mut list) = (self.raw[..HEAD].to_vec(), Vec::new());
        for f in &self.files {
            let changed = f.name == GLOBE.as_bytes();
            let packed = if changed { pack(&text)? } else { self.raw[f.packed.clone()].to_vec() };
            let size = if changed { text.len() } else { f.size };
            for n in [out.len(), packed.len(), size] {
                list.extend((n as u32).to_le_bytes());
            }
            list.extend((f.name.len() as u16).to_le_bytes());
            list.extend(&f.name);
            out.extend(packed);
        }
        let packed = pack(&list)?;
        for (at, n) in [(6, out.len()), (10, packed.len()), (14, list.len())] {
            out[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
        }
        out.extend(packed);
        out.extend(&self.raw[self.list.end..]);
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let spot = self.spots.get(leaf).ok_or("missing value")?;
        int_in(v, 0, spot.most as i128, "this number").map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// A block of the text: its values with their places, and the blocks inside.
#[derive(Default)]
struct Block<'a> {
    name: &'a [u8],
    values: Vec<(&'a [u8], Range<usize>)>,
    blocks: Vec<Block<'a>>,
}

impl<'a> Block<'a> {
    fn block(&self, name: &str) -> Option<&Block<'a>> {
        self.blocks.iter().find(|b| b.name == name.as_bytes())
    }
    fn at(&self, name: &str) -> Option<Range<usize>> {
        self.values.iter().find(|v| v.0 == name.as_bytes()).map(|v| v.1.clone())
    }
    fn text(&self, d: &[u8], name: &str) -> Option<String> {
        let raw = d.get(self.at(name)?)?;
        let plain = raw.strip_prefix(b"\"").and_then(|r| r.strip_suffix(b"\"")).unwrap_or(raw);
        Some(crate::fmt::bethesda::decode_text(plain, 0))
    }
}

fn number(d: &[u8], at: &Range<usize>) -> Option<i64> {
    std::str::from_utf8(d.get(at.clone())?).ok()?.parse().ok()
}

fn blocks(d: &[u8]) -> Option<Block<'_>> {
    let mut open = vec![Block::default()];
    let (mut at, mut before): (usize, &[u8]) = (0, b"");
    for line in d.split(|&b| b == b'\n') {
        let start = at + line.iter().take_while(|b| **b == b' ' || **b == b'\t').count();
        at += line.len() + 1;
        let words = line.trim_ascii();
        match words.first() {
            Some(b'{') => {
                // The name above may have a space in it, and was then taken for a value.
                let parent = open.last_mut()?;
                if before.contains(&b' ') && !before.starts_with(b"}") {
                    parent.values.pop();
                }
                open.push(Block { name: before, ..Block::default() });
                (open.len() < 64).then_some(())?;
            }
            Some(b'}') => {
                let done = open.pop()?;
                open.last_mut()?.blocks.push(done);
            }
            Some(_) => {
                if let Some(gap) = words.iter().position(|b| *b == b' ') {
                    open.last_mut()?.values.push((&words[..gap], start + gap + 1..start + words.len()));
                }
            }
            None => {}
        }
        before = words;
    }
    (open.len() == 1).then(|| open.pop())?
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"XBIG\x03\0") && d.len() > HEAD
}

fn listed(d: &[u8]) -> Option<(Range<usize>, Vec<Entry>)> {
    let start = u32_at(d, 6)?;
    let list = start..start.checked_add(u32_at(d, 10)?).filter(|e| *e <= d.len())?;
    let l = unpack(&d[list.clone()])?;
    let (mut files, mut at, mut next) = (vec![], 0, HEAD);
    while at < l.len() {
        let (offset, packed, size) = (u32_at(&l, at)?, u32_at(&l, at + 4)?, u32_at(&l, at + 8)?);
        let len = u16::from_le_bytes(l.get(at + 12..at + 14)?.try_into().ok()?) as usize;
        let name = l.get(at + 14..at + 14 + len)?.to_vec();
        at += 14 + len;
        files.push(Entry { name, packed: offset..offset.checked_add(packed)?, size });
    }
    files.sort_by_key(|f| f.packed.start);
    // The files fill the space up to the list, so moving one moves the rest.
    for f in &files {
        (f.packed.start == next).then_some(())?;
        next = f.packed.end;
    }
    (next == list.start).then_some((list, files))
}

/// `weapons.Pweapons.other.laserHeavyAmmo` as "Laser heavy ammo".
fn item_name(path: &str) -> String {
    let last = path.rsplit('.').next().unwrap_or(path);
    let last = last.strip_prefix("ufo").or_else(|| last.strip_prefix("CAF")).unwrap_or(last);
    let mut out = String::new();
    for (i, c) in last.chars().enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase());
        } else if c.is_ascii_uppercase() && out.ends_with(|p: char| p.is_ascii_lowercase()) {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let (list, files) = listed(d)?;
    let open = |name: &str| files.iter().find(|f| f.name == name.as_bytes()).and_then(|f| unpack(&d[f.packed.clone()]).filter(|t| t.len() == f.size));
    let text = open(GLOBE)?;
    let globe = blocks(&text)?;
    let part = globe.block("config")?.block("StrategicPart")?;
    let (mut editable, mut spots) = (HashMap::new(), vec![]);
    let mut put = |ptr: String, at: Range<usize>, most: i64, limit: Option<Range<usize>>| {
        let n = number(&text, &at)?;
        let limit = limit.and_then(|l| Some((l.clone(), number(&text, &l)?)));
        editable.insert(ptr, spots.len());
        spots.push(Spot { at, most: most.max(n), limit });
        Some(n)
    };

    let mut player = Map::new();
    for (name, key) in [("Money", "actualFinance"), ("Scientists", "scientists"), ("Technicians", "technicians")] {
        if let Some(n) = part.at(key).and_then(|at| put(format!("/Campaign/{name}"), at, OPEN, None)) {
            player.insert(name.into(), n.into());
        }
    }
    player.contains_key("Money").then_some(())?;

    let database = open("baseSave.xsv").unwrap_or_default();
    let items: HashMap<Vec<u8>, String> = blocks(&database)
        .as_ref()
        .and_then(|b| b.block("config")?.block("itemDatabase"))
        .map(|b| {
            b.blocks
                .iter()
                .filter_map(|i| {
                    let (class, path) = (i.text(&database, "className")?.to_lowercase(), i.text(&database, "otherData")?);
                    let stored = !NOT_STORES.contains(&class.as_str()) && !["dummy", "notank"].iter().any(|n| path.to_lowercase().contains(n));
                    stored.then(|| (i.name.to_vec(), item_name(&path)))
                })
                .collect()
        })
        .unwrap_or_default();

    let (mut soldiers, mut stores) = (vec![], vec![]);
    for base in part.block("bases").map_or(&[][..], |b| &b.blocks) {
        let base_name = base.text(&text, "name").unwrap_or_default();
        for unit in base.block("units").map_or(&[][..], |b| &b.blocks) {
            if unit.text(&text, "unitTypeId").as_deref() != Some("human") {
                continue;
            }
            let row = soldiers.len();
            let mut s = Map::new();
            s.insert("Name".into(), unit.text(&text, "name").into());
            s.insert("Base".into(), base_name.clone().into());
            s.insert("Rank".into(), unit.at("rank").and_then(|at| number(&text, &at)).into());
            for (key, name) in SKILLS {
                let n = unit.at(&format!("{key}ACT")).and_then(|at| put(format!("/Soldiers/{row}/{name}"), at, 100, unit.at(&format!("{key}MAX"))));
                s.insert(name.into(), n.into());
            }
            soldiers.push(Value::Object(s));
        }
        for (number, at) in base.block("storeItems").map_or(&[][..], |b| &b.values) {
            let Some(item) = items.get(*number) else { continue };
            if let Some(n) = put(format!("/Stores/{}/Count", stores.len()), at.clone(), OPEN, None) {
                stores.push(json!({ "Item": item, "Base": base_name, "Count": n }));
            }
        }
    }
    let view = json!({ "Campaign": player, "Soldiers": soldiers, "Stores": stores });
    Some(TreeDoc::new(view, editable, KIND, Box::new(Ufo { raw: d.to_vec(), list, files, text, spots })))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "\r\nconfig\r\n{\r\nitemDatabase\r\n{\r\n    0\r\n    {\r\n        className \"PWeaponType\"\r\n        otherData \"weapons.Pweapons.laserRifle\"\r\n    }  //0\r\n    1\r\n    {\r\n        className \"PlaneType\"\r\n        otherData \"planes.CAFjag\"\r\n    }  //1\r\n}  //itemDatabase\r\n}  //config\r\n";

    fn globe(money: &str, shooting: (u8, u8), rifles: u32) -> String {
        format!(
            "\r\nconfig\r\n{{\r\nStrategicPart\r\n{{\r\n    actualFinance {money}\r\n    bases\r\n    {{\r\n        0\r\n        {{\r\n            name \"Main base\"\r\n            storeItems\r\n            {{\r\n                0 {rifles}\r\n                1 2\r\n                className \"CVector\"\r\n            }}  //storeItems\r\n            units\r\n            {{\r\n                0\r\n                {{\r\n                    name \"Ann Lee\"\r\n                    shootingACT {}\r\n                    shootingMAX {}\r\n                    unitTypeId \"human\"\r\n                }}  //0\r\n            }}  //units\r\n        }}  //0\r\n    }}  //bases\r\n    carriedMissionResults\r\n    {{\r\n        \"raider 1\"\r\n        {{\r\n            baseIndex 0\r\n        }}  //\"raider 1\"\r\n    }}  //carriedMissionResults\r\n    scientists 40\r\n}}  //StrategicPart\r\n}}  //config\r\n",
            shooting.0, shooting.1
        )
    }

    fn file(globe: &str) -> Vec<u8> {
        let (mut out, mut list) = (b"XBIG\x03\0".to_vec(), vec![]);
        out.extend([0; 12]);
        for (name, text) in [(GLOBE, globe), ("baseSave.xsv", BASE)] {
            let packed = pack(text.as_bytes()).unwrap();
            for n in [out.len(), packed.len(), text.len()] {
                list.extend((n as u32).to_le_bytes());
            }
            list.extend((name.len() as u16).to_le_bytes());
            list.extend(name.bytes());
            out.extend(packed);
        }
        let packed = pack(&list).unwrap();
        for (at, n) in [(6, out.len()), (10, packed.len()), (14, list.len())] {
            out[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
        }
        out.extend(packed);
        out.extend(b"trailer");
        out
    }

    #[test]
    fn soldiers_stores_and_money_change_in_the_text() {
        let d = file(&globe("150000", (36, 88), 3));
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Stores"], json!([{ "Item": "Laser rifle", "Base": "Main base", "Count": 3 }]));
        assert_eq!(t.view["Soldiers"][0]["Name"], "Ann Lee");
        t.set("/Campaign/Money", 9_000_000.into()).unwrap();
        t.set("/Soldiers/0/Shooting", 95.into()).unwrap();
        t.set("/Stores/0/Count", 20.into()).unwrap();
        assert!(t.set("/Soldiers/0/Shooting", 101.into()).is_err());
        assert_eq!(t.to_bytes().unwrap(), file(&globe("9000000", (95, 95), 20)));
        assert!(parse(&d[..d.len() / 2]).is_none());
    }
}
