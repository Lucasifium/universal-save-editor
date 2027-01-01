//! Final Fantasy XIII (PC, Steam): `ff13-NN.dat`, 300,600 bytes. A plain 0x208-byte header
//! (the in-game title at 0x08), then the game data in 8-byte blocks, each encrypted on its own
//! with a key that depends on the block number.
//!
//! The cipher and its key schedule are the documented ones from the public FFXIII
//! save-editor notes (facts only; written here from the algorithm). The decrypted data
//! starts with `Sound::Snapshot`; its last four bytes (little-endian) hold the sum of every
//! fourth byte before the last eight. The gil is a big-endian u32 at 0x46B4 into the data.
//!
//! The party members' records and the item lists are at the places the Final Fantasy XIII PC
//! save editor in BtEtta/save-editors (GPL-3.0) gives, less the 0x208-byte header.

use super::ff13_gear::{Gear, ABILITIES, ACCESSORIES, WEAPONS};
use super::ff13_tables::{COMPONENTS, ITEMS};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashSet;
use std::sync::Arc;

pub const KIND: &str = "Final Fantasy XIII save";
pub const HEAD: usize = 0x208;
const SIZE: usize = 300_600;
const CONST: u32 = 0xA165_2347;
const GIL: usize = 0x46B4;

/// Where each party member's record starts, with the id it holds at +5.
const CHARACTERS: [(usize, &str, &str); 6] = [
    (0x27288 - HEAD, "lightning", "Lightning"),
    (0x29B08 - HEAD, "snow", "Snow"),
    (0x28008 - HEAD, "sazz", "Sazh"),
    (0x25788 - HEAD, "hope", "Hope"),
    (0x2A888 - HEAD, "vanira", "Vanille"),
    (0x23C88 - HEAD, "fang", "Fang"),
];
const ID: usize = 0x05;
const CP: usize = 0xC41;
const HP: usize = 0xC4D;
const STRENGTH: usize = 0xC5D;
const MAGIC: usize = 0xC61;
/// From a record's start: how many abilities it lists, the list (16-byte ids with no gaps) and
/// the six role levels.
const ABILITY_COUNT: usize = 0x26;
const ABILITY_LIST: (usize, usize) = (0x28, 128);
const ROLES: usize = 0xC28;

/// An item list: 0x14 bytes each, a 16-byte id and a big-endian u32 count.
const ENTRY: usize = 0x14;
const ITEM_LIST: (usize, usize) = (0x374A0 - HEAD, 50);
const WEAPON_LIST: (usize, usize) = (0x37954 - HEAD, 200);
const ACCESSORY_LIST: (usize, usize) = (0x38C18 - HEAD, 300);
const COMPONENT_LIST: (usize, usize) = (0x3A83C - HEAD, 200);
/// The things picked up last; an entry may name an equipment record too.
const RECENT_LIST: (usize, usize) = (0x3730C - HEAD, 20);
/// The equipment table: 28 bytes each, a 16-byte id, whether it's worn, the level (u8), a bonus
/// (u16), the experience (u32) and the accessory's own bonus (i32) at its level.
const EQUIPMENT: (usize, usize) = (0x45610 - HEAD, 512);
const RECORD: usize = 28;
const LEVEL: usize = 17;
const NOT_OWNED: &str = "Not owned";
/// The most of one item or component the game holds.
pub const STACK: i64 = 99;

fn text(d: &[u8], at: usize) -> &str {
    let b = d.get(at..at + 16).unwrap_or_default();
    std::str::from_utf8(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]).unwrap_or("")
}

fn list(b: &mut Builder, d: &[u8], title: &str, bag: (usize, usize), names: &[(&str, &str)]) {
    let mut seen = HashSet::new();
    for slot in 0..bag.1 {
        let e = bag.0 + slot * ENTRY;
        let id = text(d, e);
        if id.is_empty() {
            continue;
        }
        let mut name = names.iter().find(|(i, _)| *i == id).map_or(id, |(_, n)| n).to_string();
        if !seen.insert(name.clone()) {
            name = format!("{name} ({})", slot + 1);
        }
        b.ranged(&[title, &name], e + 16, Kind::U32, 0, STACK);
    }
    // Things not carried yet, as long as the bag has room for one of each.
    let missing: Vec<_> = names.iter().filter(|(_, n)| !seen.contains(*n)).collect();
    if (0..bag.1).filter(|s| text(d, bag.0 + s * ENTRY).is_empty()).count() >= missing.len() {
        for (id, name) in missing {
            b.count(&[title, name], 0, 0, STACK, format!("{title}|{id}"));
        }
    }
}

/// The equipment record a bag's entry names.
fn record(d: &[u8], entry: usize) -> Option<usize> {
    usize::from_str_radix(text(d, entry).strip_prefix("0000000_")?, 16).ok().filter(|i| *i < EQUIPMENT.1)
}

fn level(n: u8) -> String {
    format!("Level {n}")
}

/// The gear in a bag, the best copy of each kind, and the kinds that can be added.
fn gear(b: &mut Builder, d: &[u8], bag: (usize, usize), kind: &str, table: &[Gear], path: impl Fn(&Gear) -> Option<Vec<String>>) {
    let held: Vec<usize> = (0..bag.1).filter_map(|s| record(d, bag.0 + s * ENTRY)).map(|i| EQUIPMENT.0 + i * RECORD).collect();
    for g in table {
        let Some(path) = path(g) else { continue };
        let path: Vec<&str> = path.iter().map(String::as_str).collect();
        let best = held.iter().copied().filter(|r| text(d, *r) == g.id).max_by_key(|r| d[*r + LEVEL]);
        let mut steps = vec![best.map_or(NOT_OWNED.to_string(), |r| level(d[r + LEVEL]))];
        if best.is_none() && g.first.is_some() {
            steps.push(level(1));
        }
        if g.last.is_some() && best.is_none_or(|r| d[r + LEVEL] < g.top) && !steps.contains(&level(g.top)) {
            steps.push(level(g.top));
        }
        match best {
            _ if steps.len() > 1 => b.option(&path, steps, best.map_or(format!("{kind}|{}", g.id), |r| format!("raise|{r}"))),
            Some(_) => b.info(&path, steps.remove(0)),
            None => {}
        }
    }
}

/// The abilities of the roles a party member has, and techniques.
fn abilities(b: &mut Builder, d: &[u8], who: usize) {
    let (at, _, name) = CHARACTERS[who];
    let known = known(d, at);
    for (id, ability, role, whose) in ABILITIES {
        if known.contains(id) {
            b.info(&["Abilities", name, ability], true);
        } else if whose & (1 << who) != 0 && (*role == 6 || d[at + ROLES + 4 * usize::from(*role)..][..4] != [0; 4]) {
            b.choose(&["Abilities", name, ability], format!("ability|{who}|{id}"));
        }
    }
}

fn known(d: &[u8], at: usize) -> Vec<&str> {
    (0..ABILITY_LIST.1).map(|i| text(d, at + ABILITY_LIST.0 + 16 * i)).take_while(|t| !t.is_empty()).collect()
}

fn put_id(d: &mut [u8], at: usize, id: &str) {
    d[at..at + 16].fill(0);
    d[at..at + id.len()].copy_from_slice(id.as_bytes());
}

/// Puts `id` in the first empty place of a bag.
fn put_in(d: &mut [u8], bag: (usize, usize), id: &str, n: u32) -> Result<(), String> {
    let e = (0..bag.1).map(|s| bag.0 + s * ENTRY).find(|e| text(d, *e).is_empty()).ok_or(problem!(NoRoom, "The bag has no room for more kinds of this"))?;
    put_id(d, e, id);
    d[e + 16..e + 20].copy_from_slice(&n.to_be_bytes());
    Ok(())
}

fn set_level(d: &mut [u8], r: usize, g: &Gear, to: &str) -> Result<(), String> {
    let (n, bonus) = [(g.top, g.last), (1, g.first)].into_iter().find(|(n, _)| level(*n) == to).ok_or(problem!(Lost, "unknown level"))?;
    d[r + LEVEL] = n;
    d[r + 18..r + 24].fill(0);
    d[r + 24..r + 28].copy_from_slice(&bonus.ok_or(problem!(NotInGame))?.to_be_bytes());
    Ok(())
}

/// What was added, raised or learned.
fn change(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, value) in chosen {
        let (what, id) = tag.split_once('|').unwrap_or_default();
        match what {
            _ if value == NOT_OWNED || value == "0" || value == "false" => {}
            "Items" | "Components" => {
                let n = value.parse().map_err(|_| problem!(Number))?;
                put_in(d, if what == "Items" { ITEM_LIST } else { COMPONENT_LIST }, id, n)?;
            }
            "raise" => {
                let r: usize = id.parse().map_err(|_| "not a record")?;
                let is = text(d, r).to_string();
                let g = WEAPONS.iter().chain(ACCESSORIES).find(|g| g.id == is).ok_or(problem!(Lost, "unknown gear"))?;
                if *value != level(d[r + LEVEL]) {
                    set_level(d, r, g, value)?;
                }
            }
            "weapon" | "accessory" => {
                let (table, bag) = if what == "weapon" { (WEAPONS, WEAPON_LIST) } else { (ACCESSORIES, ACCESSORY_LIST) };
                let g = table.iter().find(|g| g.id == id).ok_or(problem!(Lost, "unknown gear"))?;
                let used: HashSet<usize> = [WEAPON_LIST, ACCESSORY_LIST, RECENT_LIST].iter().flat_map(|l| (0..l.1).map(|s| l.0 + s * ENTRY)).filter_map(|e| record(d, e)).collect();
                let i = (0..EQUIPMENT.1)
                    .find(|i| !used.contains(i) && text(d, EQUIPMENT.0 + i * RECORD).is_empty())
                    .ok_or(problem!(NoRoom, "The bag has no room for more kinds of this"))?;
                let r = EQUIPMENT.0 + i * RECORD;
                d[r..r + RECORD].fill(0);
                put_id(d, r, id);
                set_level(d, r, g, value)?;
                put_in(d, bag, &format!("0000000_{i:07x}"), 1)?;
            }
            "ability" => {
                let (who, id) = id.split_once('|').unwrap_or_default();
                let at = CHARACTERS[who.parse::<usize>().map_err(|_| problem!(OtherFile, "not a character"))?].0;
                let n = known(d, at).len();
                if n >= ABILITY_LIST.1 {
                    return Err(problem!(NoRoom, "This character has no room for another ability").into());
                }
                put_id(d, at + ABILITY_LIST.0 + 16 * n, id);
                d[at + ABILITY_COUNT..][..2].copy_from_slice(&(n as u16 + 1).to_be_bytes());
            }
            _ => return Err(problem!(Lost, "unknown change").into()),
        }
    }
    Ok(())
}

struct Keys {
    ab: [(u32, u32); 32],
    sum: [u8; 32],
}

fn keys() -> Keys {
    let mut ab = [(0u32, 0u32); 32];
    let mut sum = [0u8; 32];
    let mut k: u64 = 0xC9FB_2201_23D7_E0EF;
    for i in 0..32 {
        let bytes = k.to_le_bytes();
        ab[i] = (u32::from_le_bytes(bytes[..4].try_into().unwrap()), u32::from_le_bytes(bytes[4..].try_into().unwrap()));
        let s: u32 = bytes.iter().map(|&b| u32::from(b)).sum();
        sum[i] = (8u32 * 0x78).wrapping_sub(s) as u8;
        k = k.wrapping_mul(5);
    }
    Keys { ab, sum }
}

/// The two gears of a block from its byte offset.
fn gears(bc: u64) -> (u32, u32) {
    let v = bc << 20;
    let (lo, hi) = (v as u32, (v >> 32) as u32);
    let g1 = lo | ((bc << 10) as u32) | (bc as u32);
    let (g1, cf) = {
        let (r, o) = g1.overflowing_add(CONST);
        (r, u32::from(o))
    };
    let g2 = (((bc / 8) * 2) as u32 | hi).wrapping_add(cf);
    (g1, g2)
}

pub fn decrypt(src: &[u8]) -> Vec<u8> {
    let k = keys();
    let mut out = vec![0u8; src.len()];
    for blk in 0..src.len() / 8 {
        let bc = blk * 8;
        let ks = k.sum[blk & 31];
        let mut b = [0u8; 8];
        for p in 0..8 {
            let c = src[bc + p];
            let x = if p == 0 { 0x45 ^ (blk as u8) ^ c } else { c ^ src[bc + p - 1] };
            b[p] = x.wrapping_add(ks);
        }
        let ta = u32::from_le_bytes(b[..4].try_into().unwrap());
        let tb = u32::from_le_bytes(b[4..].try_into().unwrap());
        let (ka, kb) = k.ab[blk & 31];
        let (g1, g2) = gears(bc as u64);
        let cf2 = u32::from(ta < ka);
        let na = ka ^ g1 ^ ta.wrapping_sub(ka);
        let nb = kb ^ g2 ^ tb.wrapping_sub(kb).wrapping_sub(cf2);
        out[bc..bc + 4].copy_from_slice(&nb.to_le_bytes());
        out[bc + 4..bc + 8].copy_from_slice(&na.to_le_bytes());
    }
    out
}

pub fn encrypt(plain: &[u8]) -> Vec<u8> {
    let k = keys();
    let mut out = vec![0u8; plain.len()];
    for blk in 0..plain.len() / 8 {
        let bc = blk * 8;
        let nb = u32::from_le_bytes(plain[bc..bc + 4].try_into().unwrap());
        let na = u32::from_le_bytes(plain[bc + 4..bc + 8].try_into().unwrap());
        let (ka, kb) = k.ab[blk & 31];
        let (g1, g2) = gears(bc as u64);
        let ta = (na ^ ka ^ g1).wrapping_add(ka);
        let cf2 = u32::from(ta < ka);
        let tb = (nb ^ kb ^ g2).wrapping_add(kb).wrapping_add(cf2);
        let mut b = [0u8; 8];
        b[..4].copy_from_slice(&ta.to_le_bytes());
        b[4..].copy_from_slice(&tb.to_le_bytes());
        let ks = k.sum[blk & 31];
        for p in 0..8 {
            let x = b[p].wrapping_sub(ks);
            out[bc + p] = if p == 0 { x ^ 0x45 ^ (blk as u8) } else { x ^ out[bc + p - 1] };
        }
    }
    out
}

fn checksum(d: &[u8]) -> u32 {
    let end = d.len().saturating_sub(8);
    (0..end).step_by(4).fold(0u32, |a, i| a.wrapping_add(u32::from(d[i])))
}

fn fix_sum(d: &mut Vec<u8>) {
    let n = d.len() - 4;
    let s = checksum(d);
    d[n..].copy_from_slice(&s.to_le_bytes());
}

/// The header and the decrypted data when this is an FFXIII save (the checksum must match).
pub fn unpack(d: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if d.len() != SIZE {
        return None;
    }
    let body = decrypt(&d[HEAD..]);
    let stored = u32::from_le_bytes(body[body.len() - 4..].try_into().ok()?);
    (body.starts_with(b"Sound::Snapshot") && checksum(&body) == stored).then(|| (d[..HEAD].to_vec(), body))
}

pub fn pack(head: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = head.to_vec();
    out.extend(encrypt(data));
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE - HEAD && d.starts_with(b"Sound::Snapshot") && u32::from_le_bytes(d[d.len() - 4..].try_into().unwrap()) == checksum(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not Final Fantasy XIII save data").into());
    }
    let mut b = Builder::new(d);
    b.big_endian = true;
    b.ranged(&["Party", "Gil"], GIL, Kind::U32, 0, 9_999_999);
    let mut party = vec![];
    for (who, (at, id, name)) in CHARACTERS.into_iter().enumerate() {
        if text(d, at + ID) != id {
            continue;
        }
        party.push(who);
        abilities(&mut b, d, who);
        for (key, off, lo) in [("CP", CP, 0), ("HP", HP, 1), ("Strength", STRENGTH, 0), ("Magic", MAGIC, 0)] {
            b.ranged(&["Characters", name, key], at + off, Kind::U32, lo, 999_999);
        }
    }
    list(&mut b, d, "Items", ITEM_LIST, ITEMS);
    list(&mut b, d, "Components", COMPONENT_LIST, COMPONENTS);
    gear(&mut b, d, WEAPON_LIST, "weapon", WEAPONS, |g| {
        let who = ["lig", "sno", "saz", "hop", "van", "fan"].iter().position(|c| g.id[4..].starts_with(c)).unwrap_or(0);
        Some(vec!["Weapons".into(), CHARACTERS[who].2.into(), g.name.into()]).filter(|_| party.contains(&who))
    });
    gear(&mut b, d, ACCESSORY_LIST, "accessory", ACCESSORIES, |g| Some(vec!["Accessories".into(), g.name.into()]));
    Ok(b.finish_with(KIND, Checksum::Custom(fix_sum), Some(change)).with_note(crate::i18n::tx("Close the game first (and turn off Steam cloud saves).")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn party_and_components_are_edited_in_place() {
        let mut d = b"Sound::Snapshot".to_vec();
        d.resize(SIZE - HEAD, 0);
        let (lightning, id, _) = CHARACTERS[0];
        d[lightning + ID..lightning + ID + id.len()].copy_from_slice(id.as_bytes());
        d[lightning + CP..lightning + CP + 4].copy_from_slice(&1500u32.to_be_bytes());
        let first = COMPONENT_LIST.0;
        d[first..first + 13].copy_from_slice(b"material_m000");
        d[first + 16..first + 20].copy_from_slice(&3u32.to_be_bytes());
        fix_sum(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Characters/Lightning/CP").unwrap(), 1500);
        assert!(doc.view.pointer("/Characters/Snow").is_none());
        assert_eq!(doc.view.pointer("/Components/Begrimed Claw").unwrap(), 3);
        assert!(doc.set("/Components/Begrimed Claw", serde_json::Value::from(100)).is_err());
        doc.set("/Components/Begrimed Claw", serde_json::Value::from(99)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(&out[first + 16..first + 20], &99u32.to_be_bytes());
        assert!(looks(&out), "the checksum is made again");
    }

    fn blank() -> Vec<u8> {
        let mut d = b"Sound::Snapshot".to_vec();
        d.resize(SIZE - HEAD, 0);
        for (at, id, _) in CHARACTERS {
            put_id(&mut d, at + ID, id);
        }
        d
    }

    #[test]
    fn gear_items_and_abilities_are_added() {
        let mut d = blank();
        let hope = CHARACTERS[3].0;
        d[hope + ROLES + 2 * 4 + 3] = 1;
        put_id(&mut d, hope + ABILITY_LIST.0, "mb300_00");
        d[hope + ABILITY_COUNT + 1] = 1;
        // One Airwing at level 5 with experience, and a recent pickup that names record 1.
        put_id(&mut d, EQUIPMENT.0, "wea_fan_001");
        d[EQUIPMENT.0 + LEVEL] = 5;
        d[EQUIPMENT.0 + 23] = 9;
        put_id(&mut d, WEAPON_LIST.0, "0000000_0000000");
        put_id(&mut d, RECENT_LIST.0, "0000000_0000001");
        fix_sum(&mut d);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view.pointer("/Weapons/Fang/Bladed Lance").unwrap(), "Level 5");
        assert_eq!(t.view.pointer("/Weapons/Fang/Glaive").unwrap(), NOT_OWNED);
        assert_eq!(t.view.pointer("/Abilities/Hope/Water").unwrap(), true);
        assert!(!t.editable.contains_key("/Abilities/Hope/Water"));
        assert!(t.view.pointer("/Abilities/Hope/Protect").is_none(), "Hope isn't a Synergist yet");
        t.set("/Weapons/Fang/Bladed Lance", "Level 26".into()).unwrap();
        t.set("/Weapons/Fang/Glaive", "Level 61".into()).unwrap();
        t.set("/Abilities/Hope/Watera", true.into()).unwrap();
        t.set("/Items/Potion", 12.into()).unwrap();
        t.set("/Components/Begrimed Claw", 99.into()).unwrap();
        let out = t.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(*back.view, *t.view);
        assert_eq!(&out[EQUIPMENT.0 + 16..EQUIPMENT.0 + RECORD], &[0, 26, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(text(&out, WEAPON_LIST.0 + ENTRY), "0000000_0000002", "record 1 is left alone");
        assert_eq!(text(&out, EQUIPMENT.0 + 2 * RECORD), "wea_fan_002");
        assert_eq!(&out[hope + ABILITY_COUNT..][..2], &[0, 2]);
        assert!(super::super::ff13_gear::WEAPONS.iter().chain(ACCESSORIES).all(|g| g.id.len() < 16));
    }

    /// Every public save: unchanged bytes stay the same, and with everything set the save reads
    /// back as edited.
    #[test]
    #[ignore = "needs saves in USE_FF13_SAVES"]
    fn real_saves() {
        let mut seen = 0;
        for f in std::fs::read_dir(std::env::var("USE_FF13_SAVES").unwrap()).unwrap() {
            let file = std::fs::read(f.unwrap().path()).unwrap();
            let Some((head, d)) = unpack(&file) else { continue };
            seen += 1;
            let mut t = parse(&d).unwrap();
            assert_eq!(pack(&head, &t.to_bytes().unwrap()), file);
            let mut all = vec![];
            for (group, v) in t.view.as_object().unwrap() {
                for (k, v) in v.as_object().unwrap() {
                    match v {
                        serde_json::Value::Object(m) if group != "Characters" => all.extend(m.keys().map(|n| format!("/{group}/{k}/{}", crate::json_view::pointer_escape(n)))),
                        _ if group != "Party" => all.push(format!("/{group}/{}", crate::json_view::pointer_escape(k))),
                        _ => {}
                    }
                }
            }
            let mut n = 0;
            for p in all.iter().filter(|p| t.editable.contains_key(p) && !p.starts_with("/Characters")).cloned().collect::<Vec<_>>().iter() {
                let v = match t.choices(p) {
                    Some(c) => c.last().unwrap().clone().into(),
                    None if p.starts_with("/Abilities") => true.into(),
                    None => serde_json::Value::from(99),
                };
                t.set(p, v).unwrap();
                n += 1;
            }
            match t.to_bytes() {
                Ok(out) => {
                    assert_eq!(*parse(&out).unwrap().view, *t.view);
                    if let Ok(dir) = std::env::var("USE_FF13_OUT") {
                        std::fs::write(format!("{dir}/{seen}.dat"), pack(&head, &out)).unwrap();
                    }
                }
                Err(e) => println!("save {seen}: {e}"),
            }
            println!("save {seen}: {n} set");
        }
        assert!(seen > 0);
    }

    #[test]
    fn cipher_round_trips() {
        let plain: Vec<u8> = (0..4096u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        assert_eq!(decrypt(&encrypt(&plain)), plain);
    }
}
