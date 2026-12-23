//! Lords of the Fallen (2023) `Save<nn>.sav`: an Unreal save header with the class
//! `/Script/LOTF2.LOTF2SaveGame`, the size of the packed part, chunks of 128 KiB packed with zlib
//! (each has the tag `C1 83 2A 9E 22 22 22 22`) and a CRC-32 of everything before it. Unpacked it
//! is a size and one list of Unreal properties, up to 100 MB because of the world. The player is
//! in `PlayerStatsData`, `PlayerInventoryData` and `PlayerStorageData`.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue_tags::{tag, tags, text, within, Tag};
use crate::tree::TreeDoc;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::Arc;

pub const KIND: &str = "Lords of the Fallen (2023) save";

const CLASS: &[u8] = b"/Script/LOTF2.LOTF2SaveGame\0";
const TAG: &[u8] = b"\xC1\x83\x2A\x9E\x22\x22\x22\x22";
const CHUNK: usize = 0x2_0000;
/// The tag, the size of a chunk, how it is packed and twice both sizes.
const CHUNK_HEAD: usize = 49;
/// More than any save seen, by far.
const MOST_UNPACKED: usize = 1 << 28;

/// The file as it was, and where its packed part begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    file: Arc<Vec<u8>>,
    from: usize,
}

fn crc32(d: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(d);
    c.sum()
}

fn size_at(d: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u64::from_le_bytes(d.get(at..at.checked_add(8)?)?.try_into().ok()?)).ok()
}

/// The next chunk: its bytes with the head, and the size it unpacks to.
fn chunk(d: &[u8]) -> Option<(&[u8], usize)> {
    let (packed, size) = (size_at(d, 33)?, size_at(d, 41)?);
    let end = CHUNK_HEAD.checked_add(packed)?;
    (d.starts_with(TAG) && size_at(d, 8)? == CHUNK && size <= CHUNK && d[16] == 3).then_some(())?;
    Some((d.get(..end)?, size))
}

fn unpack(chunk: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(size);
    flate2::read::ZlibDecoder::new(&chunk[CHUNK_HEAD..]).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size).then_some(out)
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    let at = d.get(..4096.min(d.len()))?.windows(CLASS.len()).position(|w| w == CLASS)? + CLASS.len();
    let (from, end) = (at + 4, d.len().checked_sub(4)?);
    if u32_at(d, at)? as usize != end.checked_sub(from)? || u32_at(d, end)? != crc32(&d[..end]) {
        return None;
    }
    let mut out = Vec::new();
    let mut rest = &d[from..end];
    while !rest.is_empty() {
        let (one, size) = chunk(rest)?;
        out.extend(unpack(one, size)?);
        rest = &rest[one.len()..];
        if out.len() > MOST_UNPACKED {
            return None;
        }
    }
    Some((Packed { file: Arc::new(d.to_vec()), from }, out))
}

/// Packs only the chunks that changed; the others stay as the game wrote them.
pub fn close(p: &Packed, data: &[u8]) -> Result<Vec<u8>, String> {
    let bad = || "the save could not be packed again".to_string();
    let mut rest = &p.file[p.from..p.file.len() - 4];
    let mut out = p.file[..p.from].to_vec();
    for now in data.chunks(CHUNK) {
        let before = chunk(rest);
        rest = before.map_or(&[], |(one, _)| &rest[one.len()..]);
        if let Some((one, _)) = before.filter(|(one, size)| *size == now.len() && unpack(one, *size).is_some_and(|was| was == now)) {
            out.extend_from_slice(one);
            continue;
        }
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(now).map_err(|_| bad())?;
        let z = z.finish().map_err(|_| bad())?;
        let sizes = [z.len() as u64, now.len() as u64].map(u64::to_le_bytes).concat();
        out.extend_from_slice(TAG);
        out.extend_from_slice(&(CHUNK as u64).to_le_bytes());
        out.push(3);
        out.extend_from_slice(&sizes);
        out.extend_from_slice(&sizes);
        out.extend_from_slice(&z);
    }
    let size = u32::try_from(out.len() - p.from).map_err(|_| bad())?;
    out[p.from - 4..p.from].copy_from_slice(&size.to_le_bytes());
    let sum = crc32(&out);
    out.extend_from_slice(&sum.to_le_bytes());
    Ok(out)
}

/// Something the player has: its code, and where its two counts and its level are.
struct Thing<'a> {
    code: &'a str,
    stock: usize,
    usable: usize,
    level: usize,
}

fn things<'a>(d: &'a [u8], of: &Tag<'_>) -> Option<Vec<Thing<'a>>> {
    let list = within(d, of, "Content").filter(|t| t.kind == "ArrayProperty")?;
    let d = &d[..list.end];
    // One description of the struct for all of them.
    let count = u32_at(d, list.at)?;
    let mut at = text(d, text(d, list.at + 4)?.1)?.1 + 8;
    at = text(d, at)?.1 + 17;
    let mut out = vec![];
    for _ in 0..count {
        let (mut code, mut stock, mut usable, mut level) = (None, None, None, None);
        while let Some(t) = tag(d, at) {
            at = t.end;
            match (t.name, t.kind) {
                ("AssetId", "NameProperty") => code = text(d, t.at).map(|t| t.0),
                ("Stock", _) => stock = t.whole(),
                ("UsableStock", _) => usable = t.whole(),
                ("ItemLevel", _) => level = t.whole(),
                _ => {}
            }
        }
        at = text(d, at).filter(|end| end.0 == "None")?.1;
        // A value the game leaves out is 0, and there is no place to write another one.
        if let (Some(code), Some(stock), Some(usable), Some(level)) = (code, stock, usable, level) {
            out.push(Thing { code, stock, usable, level });
        }
    }
    Some(out)
}

/// The names the game shows, where they are certain.
const NAMES: &[(&str, &str)] = &[
    ("AnchorSeed_ItemData", "Vestige Seed"),
    ("ITM_UPG_HealthPotionUpgrade", "Saintly Quintessence"),
    ("ITM_UPG_LanternUpgrade", "Antediluvian Chisel"),
    ("ITM_UPG_UmbralMemory", "Umbral Scouring"),
    ("ITM_UPG_WeaponUpgrade_01", "Deralium Fragment"),
    ("ITM_UPG_WeaponUpgrade_02", "Deralium Nugget"),
    ("ITM_UPG_WeaponUpgrade_03", "Deralium Shard"),
    ("ITM_UPG_WeaponUpgrade_04", "Deralium Chunk"),
    ("ITM_UTI_RespecItem", "Rebirth Chrysalis"),
];

/// `WPN_PLA_GS_DarkAbbessGreatSword` is "Dark Abbess Great Sword".
fn name(code: &str) -> String {
    if let Some((_, name)) = NAMES.iter().find(|n| n.0 == code) {
        return name.to_string();
    }
    let parts: Vec<&str> = code.split('_').collect();
    let skip = match parts[0] {
        "WPN" => 3,
        "ITM" => 2,
        _ => 0,
    };
    let mut out = String::new();
    for part in parts.get(skip..).unwrap_or(&parts) {
        let part = part.trim_start_matches('0');
        let mut small = false;
        for c in part.chars() {
            if out.is_empty() || (c.is_uppercase() && small) {
                out.push(' ');
            }
            small = c.is_lowercase();
            out.push(c);
        }
        out.push(' ');
    }
    let words: Vec<&str> = out.split_whitespace().collect();
    words.join(" ")
}

/// Which list something belongs to; None for armor, runes, keys and the like, of which there is
/// always one.
fn group(code: &str) -> Option<&'static str> {
    match code {
        // The flask's count is what is left in it, and its level comes from upgrades.
        "ITM_CON_HealthPotion" | "ITM_CON_DarkSign" | "ITM_UPG_CharacterResetCurrency" | "WPN_PLA_TH_HandBase" => None,
        "AnchorSeed_ItemData" | "ITM_UTI_RespecItem" | "ITM_UTI_WretchedFinger" | "ITM_UTI_ProtectionOfOrius" | "ITM_UTI_VengefulEyeball" => Some("Items"),
        _ if code.starts_with("ITM_CON_") => Some("Items"),
        _ if code.starts_with("ITM_UPG_") && !code.contains("RuneSmithing") => Some("Upgrade materials"),
        _ if code.starts_with("WPN_PLA_") => Some("Weapons"),
        _ => None,
    }
}

const STATS: [(&str, &str); 6] =
    [("PlayerStrength", "Strength"), ("PlayerAgility", "Agility"), ("PlayerEndurance", "Endurance"), ("PlayerVitality", "Vitality"), ("PlayerFaith", "Radiance"), ("PlayerChaos", "Inferno")];
/// The level is the sum of the six attributes less this.
const LEVEL_LESS: u32 = 53;
const MOST_STAT: i64 = 99;
const MOST_ITEMS: i64 = 9999;
const MOST_VIGOR: i64 = 999_999_999;

/// Where the level and the attributes are.
fn stats(d: &[u8]) -> Option<(usize, [usize; 6], Option<usize>)> {
    let of = tags(d, 4).find(|t| t.name == "PlayerStatsData")?;
    let at = |name: &str| within(d, &of, name)?.whole();
    let mut all = [0; 6];
    for (to, (name, _)) in all.iter_mut().zip(STATS) {
        *to = at(name)?;
    }
    Some((at("PlayerLevel")?, all, at("PlayerVigor")))
}

/// The level that goes with the attributes, 1 at least.
fn level(d: &[u8], stats: &[usize; 6]) -> Option<u32> {
    let sum = stats.iter().try_fold(0u32, |sum, at| sum.checked_add(u32_at(d, *at)?))?;
    Some(sum.saturating_sub(LEVEL_LESS).max(1))
}

/// Writes the level that goes with the attributes.
fn write_level(d: &mut Vec<u8>) {
    if let Some((at, now)) = stats(d).and_then(|(at, all, _)| Some((at, level(d, &all)?))) {
        d[at..at + 4].copy_from_slice(&now.to_le_bytes());
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.get(4..).is_some_and(|d| d.starts_with(b"\x12\0\0\0SerializationData\0\x0F\0\0\0StructProperty\0"))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    let (at, all, vigor) = stats(d).ok_or("the player was not found")?;
    let now = u32_at(d, at).unwrap_or(0);
    b.info(&["Player", "Level"], now);
    if let Some(at) = vigor {
        b.ranged(&["Player", "Vigor"], at, Kind::I32, 0, MOST_VIGOR);
    }
    let sums = level(d, &all) == Some(now);
    for ((_, name), at) in STATS.iter().zip(all) {
        b.ranged(&["Player", name], at, Kind::I32, 0, MOST_STAT);
        if sums {
            b.moves(&["Player", name]);
        }
    }
    for (part, stored) in [("PlayerInventoryData", false), ("PlayerStorageData", true)] {
        let Some(of) = tags(d, 4).find(|t| t.name == part) else { continue };
        let mut lists: BTreeMap<&str, Vec<(String, Thing)>> = BTreeMap::new();
        for thing in things(d, &of).ok_or("the player's things could not be read")? {
            if let Some(group) = group(thing.code) {
                lists.entry(group).or_default().push((name(thing.code), thing));
            }
        }
        for (group, mut list) in lists {
            list.sort_by(|a, b| a.0.cmp(&b.0));
            let title = match (stored, group) {
                (false, _) => group,
                (true, "Weapons") => "Stored weapons",
                (true, _) => "Stored items",
            };
            let mut same = 1;
            for i in 0..list.len() {
                let (name, thing) = &list[i];
                same = if i > 0 && list[i - 1].0 == *name { same + 1 } else { 1 };
                let name = if same > 1 { format!("{name} ({same})") } else { name.clone() };
                if group == "Weapons" {
                    let most = if thing.code.starts_with("WPN_PLA_SH_") { 5 } else { 10 };
                    b.ranged(&[title, &name, "Level"], thing.level, Kind::I32, 0, most);
                } else {
                    let path = [title, &name, "Count"];
                    b.ranged(&path, thing.stock, Kind::I32, 1, MOST_ITEMS);
                    if u32_at(d, thing.stock) == u32_at(d, thing.usable) {
                        b.mirror(&path, thing.usable);
                    }
                }
            }
        }
    }
    let sum = if sums { Checksum::Custom(write_level) } else { Checksum::None };
    Ok(b.finish(KIND, sum).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn s(t: &str) -> Vec<u8> {
        [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), b"\0"].concat()
    }

    fn prop(name: &str, kind: &str, head: &[u8], body: &[u8]) -> Vec<u8> {
        [s(name), s(kind), (body.len() as u64).to_le_bytes().to_vec(), head.to_vec(), vec![0], body.to_vec()].concat()
    }

    fn int(name: &str, v: i32) -> Vec<u8> {
        prop(name, "IntProperty", &[], &v.to_le_bytes())
    }

    fn object(name: &str, kind: &str, fields: &[Vec<u8>]) -> Vec<u8> {
        prop(name, "StructProperty", &[s(kind), vec![0; 16]].concat(), &[fields.concat(), s("None")].concat())
    }

    fn bag(name: &str, list: &[(&str, i32, i32)]) -> Vec<u8> {
        let all: Vec<u8> = list
            .iter()
            .flat_map(|(code, n, level)| [prop("AssetId", "NameProperty", &[], &s(code)), int("Stock", *n), int("UsableStock", *n), int("ItemLevel", *level), prop("bItemIsNew", "BoolProperty", &[0], &[]), s("None")].concat())
            .collect();
        let head = [(list.len() as u32).to_le_bytes().to_vec(), s("Content"), s("StructProperty"), (all.len() as u64).to_le_bytes().to_vec(), s("HexInventoryItemSaveData"), vec![0; 17]].concat();
        object(name, "HexInventoryComponentSaveData", &[prop("Content", "ArrayProperty", &s("StructProperty"), &[head, all].concat())])
    }

    fn inside() -> Vec<u8> {
        let stats = [("PlayerLevel", 23), ("PlayerStrength", 21), ("PlayerAgility", 8), ("PlayerEndurance", 14), ("PlayerVitality", 14), ("PlayerFaith", 11), ("PlayerChaos", 8), ("PlayerVigor", 2408)];
        let parts = [
            object("SerializationData", "SerializationData", &[prop("World", "ArrayProperty", &s("ByteProperty"), &vec![7; 300_000])]),
            object("PlayerStatsData", "PlayerStatsSave", &stats.map(|(n, v)| int(n, v))),
            bag("PlayerInventoryData", &[("ITM_CON_WeaponBuff_Holy_01", 3, 0), ("ITM_UPG_WeaponUpgrade_02", 5, 0), ("WPN_PLA_SH_HallowedBroShield", 1, 2), ("ARM_Armor_Legs_BroKnight", 1, 0)]),
            bag("PlayerStorageData", &[("WPN_PLA_GS_DarkAbbessGreatSword", 1, 4), ("WPN_PLA_GS_DarkAbbessGreatSword", 1, 0), ("ITM_CON_HomewardBone", 0, 0)]),
            s("None"),
            vec![0; 4],
        ]
        .concat();
        [(parts.len() as u32).to_le_bytes().to_vec(), parts].concat()
    }

    fn save() -> Vec<u8> {
        let head = [b"GVAS\x03\0\0\0".to_vec(), s("/Script/LOTF2.LOTF2SaveGame"), vec![0; 4]].concat();
        let empty = Packed { from: head.len(), file: Arc::new([head, vec![0; 4]].concat()) };
        close(&empty, &inside()).unwrap()
    }

    #[test]
    fn packs_only_what_changed() {
        let d = save();
        let (p, mut data) = open(&d).unwrap();
        assert_eq!(data, inside());
        assert_eq!(close(&p, &data).unwrap(), d);
        let last = data.len() - 40;
        data[last] ^= 1;
        let new = close(&p, &data).unwrap();
        assert_eq!(open(&new).unwrap().1, data);
        // The first two chunks and the header, but for the size, are as they were.
        let same = p.from + 2 * CHUNK_HEAD;
        assert_eq!(new[p.from..same], d[p.from..same]);
        let mut bad = d.clone();
        bad[60] ^= 1;
        assert!(open(&bad).is_none());
    }

    #[test]
    fn reads_and_edits() {
        let d = inside();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(*t.view, json!({
            "Player": {"Level": 23, "Vigor": 2408, "Strength": 21, "Agility": 8, "Endurance": 14, "Vitality": 14, "Radiance": 11, "Inferno": 8},
            "Items": {"Weapon Buff Holy 1": {"Count": 3}},
            "Upgrade materials": {"Deralium Nugget": {"Count": 5}},
            "Weapons": {"Hallowed Bro Shield": {"Level": 2}},
            "Stored items": {"Homeward Bone": {"Count": 0}},
            "Stored weapons": {"Dark Abbess Great Sword": {"Level": 4}, "Dark Abbess Great Sword (2)": {"Level": 0}},
        }));
        t.set("/Player/Strength", json!(31)).unwrap();
        t.set("/Upgrade materials/Deralium Nugget/Count", json!(200)).unwrap();
        t.set("/Stored weapons/Dark Abbess Great Sword (2)/Level", json!(10)).unwrap();
        assert!(t.set("/Weapons/Hallowed Bro Shield/Level", json!(6)).is_err());
        assert!(t.set("/Player/Agility", json!(100)).is_err());
        let new = t.to_bytes().unwrap();
        assert_eq!(new.len(), d.len());
        // The strength, the level that goes with it, the two counts and the weapon's level.
        assert_eq!(new.iter().zip(&d).filter(|(a, b)| a != b).count(), 5);
        assert_eq!(parse(&new).unwrap().view["Player"]["Level"], 33);
        // Attributes lower than any class has still give a level.
        t.set("/Player/Strength", json!(0)).unwrap();
        t.set("/Player/Endurance", json!(0)).unwrap();
        assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view["Player"]["Level"], 1);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = inside();
        let from = 300_000;
        for end in from..d.len() {
            let _ = parse(&d[..end]);
        }
        for at in from..d.len() {
            let mut bad = d.clone();
            bad[at] = 0xFF;
            let _ = parse(&bad);
        }
    }
}
