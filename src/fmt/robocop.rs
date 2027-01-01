//! RoboCop: Rogue City and its expansion, by the maker of Terminator: Resistance: one zlib stream
//! with its unpacked size after it. Inside are the things of every place visited, each a path, a
//! class and a list of properties, those of Unreal 4 in the game (version 9) and of Unreal 5 in the
//! expansion (version 10). Places are written in the order they were visited,
//! so the player's own parts in the last one are what the game goes on with.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::uprops::{elements, get, int_at, props, props4, structs4, text, text_of, u32_at, Props};
use crate::tree::TreeDoc;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::io::{Read, Write};

pub const KIND: &str = "RoboCop: Rogue City save";
/// The last saves of the expansion unpack to 6.5 MB.
const MAX_SIZE: usize = 256 << 20;
/// What the game calls a skill in the save, and on its own screen.
const SKILLS: [(&str, &str); 8] = [
    ("WeaponsLevel", "Combat"),
    ("ArmorLevel", "Armor"),
    ("HealingLevel", "Vitality"),
    ("TechnologyLevel", "Engineering"),
    ("FocusLevel", "Focus"),
    ("VisionLevel", "Scanning"),
    ("DeductionLevel", "Deduction"),
    ("SpeechLevel", "Psychology"),
];
/// Things in the backpack: class, name, and the most to set. The Auto-9 never runs out.
const ITEMS: [(&str, &str, i64); 9] = [
    ("B_OCP_Battery01_C", "OCP batteries", 5),
    ("B_AccGrenadePipe_C", "Pipe bombs", OPEN),
    ("B_AmmoShotgun_C", "Shotgun shells", OPEN),
    ("B_AmmoRifle_C", "Rifle rounds", OPEN),
    ("B_AmmoGrenade_C", "Launcher grenades", OPEN),
    ("B_AmmoSmall_MetaHuman_C", "Small-calibre rounds", OPEN),
    ("B_AmmoSmg_C", "Submachine gun rounds", OPEN),
    ("B_AmmoCobra_C", "Cobra assault cannon rounds", OPEN),
    ("B_AmmoGattlingGun_C", "Minigun rounds", OPEN),
];

pub fn looks(d: &[u8]) -> bool {
    if d.len() < 64 || d[0] != 0x78 {
        return false;
    }
    let mut head = vec![];
    // The start is enough: a version, then the first place's name.
    let _ = ZlibDecoder::new(d).take(4096).read_to_end(&mut head);
    matches!(head[..], [9 | 10, 0, 0, 0, ..]) && super::find_bytes(&head, b"/Game/Maps/MAP_StartingMap.").is_some()
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let size = u32_at(d, d.len().checked_sub(4)?).filter(|&n| n <= MAX_SIZE)?;
    let mut out = vec![];
    ZlibDecoder::new(&d[..d.len() - 4]).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size).then_some(out)
}

/// The file with its data replaced: the original bytes when it is what they already hold.
fn put_back(original: &[u8], data: &[u8]) -> Vec<u8> {
    if unpack(original).as_deref() == Some(data) {
        return original.to_vec();
    }
    let mut z = ZlibEncoder::new(vec![], Compression::default());
    // Writing to memory cannot fail.
    let _ = z.write_all(data);
    let mut out = z.finish().unwrap_or_default();
    out.extend((data.len() as u32).to_le_bytes());
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a save of RoboCop: Rogue City").into());
    }
    let data = unpack(d).ok_or(problem!(CutOff))?;
    read(d, &data).ok_or_else(|| problem!(Damaged, "RoboCop's progress could not be read").into())
}

fn old(d: &[u8]) -> bool {
    d.first() == Some(&9)
}

fn list_at(d: &[u8], at: usize) -> Option<(Props, usize)> {
    if old(d) { props4(d, at) } else { props(d, at) }
}

/// The properties of the last thing in the file that is called this, and the place it is in.
fn last(d: &[u8], name: &str) -> Option<(String, Props)> {
    let end = memchr::memmem::rfind(d, format!(".{name}\0").as_bytes())? + name.len() + 2;
    let from = memchr::memmem::rfind(&d[..end], b"/Game/Maps/")?;
    let path = std::str::from_utf8(&d[from..end - 1]).ok().filter(|p| p.contains("GameState"))?;
    // The class, its size and version, the class again, where it is from, the size of the list.
    let (head, size) = if old(d) { (12, 8) } else { (16, 9) };
    let at = text(d, end)?.1;
    let at = text(d, text(d, at.checked_add(head)?)?.1)?.1;
    let place = path.split(['.', ':']).next()?.rsplit('/').next()?;
    Some((place.to_string(), list_at(d, at.checked_add(size)?)?.0))
}

fn structs(d: &[u8], list: &Props, name: &str) -> Option<Vec<Props>> {
    let list = get(list, name)?;
    let (n, mut at) = if old(d) { structs4(d, list)? } else { elements(d, list)? };
    let mut out = vec![];
    for _ in 0..n {
        let (one, next) = list_at(d, at)?;
        out.push(one);
        at = next;
    }
    Some(out)
}

fn read(original: &[u8], d: &[u8]) -> Option<TreeDoc> {
    let (place, player) = last(d, "PlayerProgressionManager")?;
    let mut b = Builder::new(d);
    b.info(&["Murphy", "Place"], place);
    if let Some(at) = int_at(&player, "ExpLevel") {
        b.info(&["Murphy", "Level"], super::fields::read(d, at, Kind::I32, false)?);
    }
    b.ranged(&["Murphy", "Free skill points"], int_at(&player, "FreeSkillPoints")?, Kind::I32, 0, OPEN);
    let skills = structs(d, &player, "AttributeCache")?;
    for (id, name) in SKILLS {
        let of = skills.iter().find(|s| text_of(d, s, "AttributeName").as_deref() == Some(id));
        if let Some(level) = of.and_then(|s| get(s, "AttributeValue")).filter(|p| p.ty == "FloatProperty" && p.end - p.at == 4) {
            b.ranged(&["Skills", name], level.at, Kind::F32Int, 0, 10);
        }
    }
    if let Some(bag) = last(d, "Backpack_0").and_then(|(_, bag)| structs(d, &bag, "Slots")) {
        for (id, name, most) in ITEMS {
            // A thing in two piles is left alone.
            let mut piles = bag.iter().filter(|s| get(s, "ItemClass").and_then(|p| text(d, p.at + 4)).is_some_and(|(class, _)| class.rsplit('.').next() == Some(id)));
            if let (Some(pile), None) = (piles.next(), piles.next()) {
                b.ranged(&["Backpack", name], int_at(pile, "Amount")?, Kind::I32, 1, most);
            }
        }
    }
    b.inside(original, put_back);
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn words(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
    }

    /// `of` is the types a list or an object holds, each followed by how many it holds itself.
    fn prop(v: u8, name: &str, ty: &str, of: &[u8], value: &[u8]) -> Vec<u8> {
        if v == 9 {
            return [words(name), words(ty), (value.len() as u64).to_le_bytes().to_vec(), of.to_vec(), vec![0], value.to_vec()].concat();
        }
        let inner = u32::from(!of.is_empty()).to_le_bytes();
        [words(name), words(ty), inner.to_vec(), of.to_vec(), (value.len() as u32).to_le_bytes().to_vec(), vec![0], value.to_vec()].concat()
    }

    fn number(v: u8, name: &str, n: i32) -> Vec<u8> {
        prop(v, name, "IntProperty", &[], &n.to_le_bytes())
    }

    fn list(v: u8, name: &str, rows: &[Vec<u8>]) -> Vec<u8> {
        if v == 9 {
            let tag = prop(v, name, "StructProperty", &[words("Row"), vec![0; 16]].concat(), &[]);
            return prop(v, name, "ArrayProperty", &words("StructProperty"), &[(rows.len() as u32).to_le_bytes().to_vec(), tag, rows.concat()].concat());
        }
        let of = [words("StructProperty"), vec![0; 4]].concat();
        prop(v, name, "ArrayProperty", &of, &[(rows.len() as u32).to_le_bytes().to_vec(), rows.concat()].concat())
    }

    fn thing(v: u8, map: &str, name: &str, body: &[Vec<u8>]) -> Vec<u8> {
        let head = [words(&format!("/Game/Maps/{map}.{map}:PersistentLevel.BP_MyGameState_C_0.{name}")), words(name), vec![0; if v == 9 { 12 } else { 16 }], words(name), words("/Script/Game"), vec![0; usize::from(v) - 1]];
        [head.concat(), body.concat(), words("None")].concat()
    }

    fn place(v: u8, map: &str, points: i32) -> Vec<u8> {
        let skill = |id: &str, n: f32| [prop(v, "AttributeName", "StrProperty", &[], &words(id)), prop(v, "AttributeValue", "FloatProperty", &[], &n.to_le_bytes()), words("None")].concat();
        let slot = |id: &str, n: i32| [prop(v, "ItemClass", "ObjectProperty", &[], &[vec![1, 0, 0, 0], words(id)].concat()), number(v, "Amount", n), words("None")].concat();
        let player = [list(v, "AttributeCache", &[skill("WeaponsLevel", 3.0), skill("ArmorLevel", 2.0)]), number(v, "ExpLevel", 8), number(v, "FreeSkillPoints", points)];
        let bag = [list(v, "Slots", &[slot("/Game/I/B_AmmoAuto9.B_AmmoAuto9_C", 9999), slot("/Game/I/B_AmmoSmg.B_AmmoSmg_C", 100)])];
        [thing(v, map, "PlayerProgressionManager", &player), thing(v, map, "Backpack_0", &bag)].concat()
    }

    fn synthetic(v: u8) -> Vec<u8> {
        put_back(&[], &[vec![v, 0, 0, 0], words("1.2.0.0"), vec![0; 4], place(v, "MAP_StartingMap", 0), place(v, "L01", 2)].concat())
    }

    #[test]
    fn the_last_place_is_the_one_that_changes() {
        for v in [9, 10] {
            let d = synthetic(v);
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            assert_eq!(t.view, json!({"Murphy": {"Place": "L01", "Level": 8, "Free skill points": 2}, "Skills": {"Combat": 3, "Armor": 2}, "Backpack": {"Submachine gun rounds": 100}}));
            t.set("/Murphy/Free skill points", Value::from(20)).unwrap();
            t.set("/Skills/Combat", Value::from(10)).unwrap();
            t.set("/Backpack/Submachine gun rounds", Value::from(500)).unwrap();
            let out = t.to_bytes().unwrap();
            let data = unpack(&out).unwrap();
            assert_eq!(data[..300], unpack(&d).unwrap()[..300]);
            let again = parse(&out).unwrap();
            assert_eq!((&again.view["Murphy"]["Free skill points"], &again.view["Skills"]["Combat"], &again.view["Backpack"]["Submachine gun rounds"]), (&20.into(), &10.into(), &500.into()));
        }
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        for v in [9, 10] {
            let d = synthetic(v);
            for n in 0..d.len() {
                let _ = parse(&d[..n]);
            }
            let data = unpack(&d).unwrap();
            for n in 0..data.len() {
                let mut x = data.clone();
                x[n] ^= 0xFF;
                let _ = parse(&put_back(&[], &x));
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("game", &synthetic(9), 30);
        crate::edit_fuzz::edits_hold("expansion", &synthetic(10), 30);
    }
}
