//! The Last of Us Part I and Part II on PC, `USR-DATA`. After a head with texts for the console's
//! menu comes a block with its CRC-32C and size in front. In it each character has three lists of
//! 71 places for things: what they carry, a spare one, and what the story lets them keep. All of
//! it is there twice, once for now and once for the last checkpoint, and further on again for
//! every chapter. Things go by the FNV-1a hash of the game's own name for them.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::wreckfest::crc32c;
use super::cyberpunk::fnv1a64 as hash;
use crate::tree::TreeDoc;

pub const KIND_1: &str = "The Last of Us Part I save";
pub const KIND_2: &str = "The Last of Us Part II save";

const HEAD: &[u8] = &[0x92, 0xEA, 0, 0];
/// Where the CRC-32C is. It covers everything after itself, and the size counts it too.
const SUM: usize = 0x590;
/// Places in the file are counted from here.
const BASE: usize = 0x9A8;
/// How far the places of a list are after its own start.
const PLACES: usize = 0x9F0 - BASE;
const PLACE: usize = 0x48;
const IN_LIST: usize = 71;
/// Lists for each character, and characters each time.
const LISTS: usize = 3;
const PEOPLE: usize = 2;
/// How far before the first list the names of the characters are, and the health.
const NAMES: usize = 0x620;
const HEALTH: usize = 0x510;
const HEALTH_NAMES: usize = 13;

const MATERIALS: &str = "Crafting materials";
const READY: &str = "Ready to use";
const AMMO: &str = "Ammunition";
const PLAYER: &str = "Player";
const TOOLS: &str = "tool-level";

/// The game's name for a thing, then ours. Part I puts `t1x-` in front of most.
const THINGS: &[(&str, &str, &str)] = &[
    (TOOLS, PLAYER, "Tool level"),
    ("player-upgrade-supplements", PLAYER, "Supplements"),
    ("parts", PLAYER, "Parts"),
    ("alcohol", MATERIALS, "Alcohol"),
    ("rag", MATERIALS, "Rags"),
    ("blade", MATERIALS, "Blades"),
    ("binding", MATERIALS, "Binding"),
    ("explosive", MATERIALS, "Explosives"),
    ("sugar", MATERIALS, "Sugar"),
    ("canister", MATERIALS, "Canisters"),
    ("health-kit", READY, "Health kits"),
    ("molotov", READY, "Molotovs"),
    ("shiv", READY, "Shivs"),
    ("smoke-bomb", READY, "Smoke bombs"),
    ("nail-bomb", READY, "Nail bombs"),
    ("trap-bomb", READY, "Trap mines"),
    ("stun-bomb", READY, "Stun bombs"),
    ("pipe-bomb", READY, "Pipe bombs"),
    ("ammo-9mm", AMMO, "9mm pistol"),
    ("ammo-pistol", AMMO, "Pistol"),
    ("ammo-revolver", AMMO, "Revolver"),
    ("ammo-pistol-shotgun", AMMO, "Shorty"),
    ("ammo-rifle", AMMO, "Hunting rifle"),
    ("ammo-rifle-vepr", AMMO, "Semi-auto rifle"),
    ("ammo-assault-rifle", AMMO, "Assault rifle"),
    ("ammo-shotgun", AMMO, "Shotgun"),
    ("ammo-shotgun-baserri", AMMO, "Double barrel"),
    ("ammo-arrow", AMMO, "Bow"),
    ("ammo-crossbow", AMMO, "Crossbow"),
    ("ammo-flamethrower", AMMO, "Flamethrower"),
];

const WEAPONS: &[(&str, &str)] = &[
    ("pistol-9mm", "9mm pistol"),
    ("pistol-ellie", "9mm pistol"),
    ("pistol-revolver", "Revolver"),
    ("pistol-shotgun", "Shorty"),
    ("rifle-bolt", "Hunting rifle"),
    ("shotgun-pump", "Shotgun"),
    ("assault-rifle-automatic", "Assault rifle"),
    ("pistol-beretta", "Semi-auto pistol"),
    ("pistol-glock", "Military pistol"),
    ("pistol-revolver-taurus", "Revolver"),
    ("rifle-remington-bolt", "Hunting rifle"),
    ("rifle-vepr", "Semi-auto rifle"),
    ("shotgun-remington-pump", "Shotgun"),
    ("bow", "Bow"),
    ("bow-ellie", "Bow"),
    ("crossbow", "Crossbow"),
    ("flamethrower", "Flamethrower"),
];

/// Whether `code` is the game's `name`, or the same with the front Part I puts there.
fn is(code: u64, name: &str) -> bool {
    code == hash(name) || code == hash(&format!("t1x-{name}"))
}

fn u64_at(d: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(d.get(at..at.checked_add(8)?)?.try_into().ok()?))
}

/// Where the block with a CRC-32C ends.
fn end(d: &[u8]) -> Option<usize> {
    (d.starts_with(HEAD) && u32_at(d, SUM + 8)? == 27).then_some(())?;
    SUM.checked_add(u32_at(d, SUM + 4)? as usize).filter(|end| *end > BASE && *end <= d.len())
}

pub fn looks(d: &[u8]) -> bool {
    end(d).is_some()
}

fn sum(d: &mut Vec<u8>) {
    let Some(end) = end(d) else { return };
    let crc = crc32c(&d[SUM + 4..end]);
    d[SUM..SUM + 4].copy_from_slice(&crc.to_le_bytes());
}

/// Whether a list has its first place at `at`: every place says where the list begins.
fn list_at(d: &[u8], at: usize) -> bool {
    let from = at.checked_sub(PLACES + BASE).map(|from| from as u64);
    (0..IN_LIST).all(|n| {
        let at = at + n * PLACE;
        u64_at(d, at) == Some(0x4_0000_0006) && from.is_some() && u64_at(d, at + 0x18) == from
    })
}

/// The first place of the lists of both characters, now and at the last checkpoint.
fn lists(d: &[u8]) -> Vec<usize> {
    let mut out = vec![];
    let mut at = BASE;
    while out.len() < 2 * PEOPLE * LISTS && at + IN_LIST * PLACE <= d.len() {
        if list_at(d, at) {
            out.push(at);
            at += IN_LIST * PLACE;
        } else {
            at += 8;
        }
    }
    out
}

struct Thing {
    code: u64,
    at: usize,
    count: u32,
    loaded: u32,
}

const COUNT: usize = 0x10;
const LOADED: usize = 0x18;

fn things(d: &[u8], list: usize) -> Vec<Thing> {
    (0..IN_LIST)
        .filter_map(|n| {
            let at = list + n * PLACE + 0x20;
            let code = u64_at(d, at).filter(|c| *c != 0)?;
            Some(Thing { code, at, count: u32_at(d, at + COUNT)?, loaded: u32_at(d, at + LOADED)? })
        })
        .collect()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    end(d).ok_or("this isn't a save of The Last of Us")?;
    let lists = lists(d);
    if lists.len() < 2 * PEOPLE * LISTS {
        return Err("what the characters carry was not found".into());
    }
    let (now, before) = lists.split_at(PEOPLE * LISTS);
    let people = now[0].checked_sub(NAMES).ok_or("the characters were not found")?;
    let who = |n: usize| ["Joel", "Ellie", "Abby"].into_iter().find(|name| u64_at(d, people + n * 8) == Some(hash(&name.to_lowercase())));
    let (Some(first), Some(second)) = (who(0), who(1)) else {
        return Err("the characters were not found".into());
    };
    let mut b = Builder::new(d);
    for (n, who) in [first, second].into_iter().enumerate() {
        let (now, before) = (&now[n * LISTS..][..LISTS], &before[n * LISTS..][..LISTS]);
        let carried = things(d, now[0]);
        if carried.is_empty() {
            continue;
        }
        let health = |list: usize| {
            let at = list.checked_sub(HEALTH)?;
            (u64_at(d, at)? == hash("health")).then_some(at + HEALTH_NAMES * 8)
        };
        if let Some(at) = health(now[0]) {
            let most = u32_at(d, at).unwrap_or(0).max(100);
            b.ranged(&[PLAYER, "Health", who], at, Kind::U32, 1, most.into());
            if let Some(copy) = health(before[0]).filter(|copy| u32_at(d, *copy) == u32_at(d, at)) {
                b.mirror(&[PLAYER, "Health", who], copy);
            }
        }
        // The same thing in the other lists follows as long as they agree.
        let others: Vec<Thing> = [before[0], now[2], before[2]].into_iter().flat_map(|list| things(d, list)).collect();
        for t in &carried {
            if let Some((_, group, name)) = THINGS.iter().find(|x| is(t.code, x.0)) {
                let (least, most) = match *group {
                    _ if t.code == hash(TOOLS) => (1, 5),
                    READY => (1, 99),
                    // 99 of each, in quarters.
                    MATERIALS => (0, 4 * 99),
                    _ => (0, 999),
                };
                b.ranged(&[group, name, who], t.at + COUNT, Kind::U32, least, most);
                for o in others.iter().filter(|o| o.code == t.code && o.count == t.count) {
                    b.mirror(&[group, name, who], o.at + COUNT);
                }
            } else if let Some((_, name)) = WEAPONS.iter().find(|x| is(t.code, x.0)) {
                b.ranged(&["Rounds loaded", name, who], t.at + LOADED, Kind::U32, 0, 999);
                for o in others.iter().filter(|o| o.code == t.code && o.loaded == t.loaded) {
                    b.mirror(&["Rounds loaded", name, who], o.at + LOADED);
                }
            }
        }
    }
    if b.is_empty() {
        return Err("what the characters carry was not found".into());
    }
    let kind = if first == "Joel" { KIND_1 } else { KIND_2 };
    Ok(b.finish(kind, Checksum::Custom(sum)).with_note(crate::i18n::tx("Four pieces of a crafting material make one.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put(d: &mut [u8], at: usize, v: u64) {
        d[at..at + 8].copy_from_slice(&v.to_le_bytes());
    }

    /// Two characters, now and at the checkpoint, the lists one after the other.
    fn save(names: [&str; 2], first: &[(&str, u32, u32)]) -> Vec<u8> {
        const LIST: usize = IN_LIST * PLACE + 0x600;
        let mut d = vec![0; BASE + 0x700 + 12 * LIST + 32];
        d[..4].copy_from_slice(HEAD);
        d[SUM + 8] = 27;
        let size = (d.len() - SUM - 16) as u32;
        d[SUM + 4..SUM + 8].copy_from_slice(&size.to_le_bytes());
        for n in 0..12 {
            let from = BASE + 0x700 + n * LIST;
            for place in 0..IN_LIST {
                let at = from + place * PLACE;
                put(&mut d, at, 0x4_0000_0006);
                put(&mut d, at + 0x18, (from - PLACES - BASE) as u64);
            }
            if n % 6 == 0 {
                put(&mut d, from - NAMES, hash(names[0]));
                put(&mut d, from - NAMES + 8, hash(names[1]));
                put(&mut d, from - HEALTH, hash("health"));
                put(&mut d, from - HEALTH + 104, 88);
                for (i, (name, count, loaded)) in first.iter().enumerate() {
                    let at = from + i * PLACE + 0x20;
                    put(&mut d, at, hash(name));
                    put(&mut d, at + COUNT, u64::from(*count));
                    put(&mut d, at + LOADED, u64::from(*loaded));
                }
            }
        }
        sum(&mut d);
        d
    }

    #[test]
    fn both_copies_change_and_the_sum_follows() {
        let d = save(["joel", "ellie"], &[("t1x-parts", 5, 0), ("t1x-pistol-revolver", 1, 6), ("t1x-shiv", 2, 0), ("tool-level", 5, 0)]);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.kind_name, KIND_1);
        assert_eq!(*t.view, json!({
            "Player": {"Health": {"Joel": 88}, "Parts": {"Joel": 5}, "Tool level": {"Joel": 5}},
            "Rounds loaded": {"Revolver": {"Joel": 6}},
            "Ready to use": {"Shivs": {"Joel": 2}},
        }));
        t.set("/Player/Parts/Joel", json!(300)).unwrap();
        assert!(t.set("/Player/Health/Joel", json!(101)).is_err());
        let new = t.to_bytes().unwrap();
        let mut again = new.clone();
        sum(&mut again);
        assert_eq!(new, again);
        assert_eq!(new[SUM + 4..].windows(4).filter(|w| *w == [44, 1, 0, 0]).count(), 2);
        assert_eq!(parse(&save(["ellie", "abby"], &[("rag", 3, 0)])).unwrap().kind_name, KIND_2);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = save(["joel", "ellie"], &[("t1x-parts", 5, 0)]);
        for cut in (0..d.len()).step_by(997) {
            assert!(parse(&d[..cut]).is_err());
        }
        let mut bad = d.clone();
        put(&mut bad, BASE + 0x700, 0);
        assert!(parse(&bad).is_err());
        let mut far = d.clone();
        put(&mut far, BASE + 0x718, u64::MAX);
        assert!(parse(&far).is_err());
    }
}
