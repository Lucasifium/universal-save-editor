//! Blood saves (`GAME0000.SAV`), from the first release to the last patch: the game's own tables
//! as they were in memory, one after another. The player is found by the order of the weapon
//! keys, which never changes. Health isn't with the player but in the extra record of the
//! player's sprite: there is one for every sprite that needs it, in the order of the sprites.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Blood save";
const MAPS: usize = 20;
/// The order of the weapon keys, on land and again under water: patched and first release.
const ORDERS: [[i32; 14]; 2] = [[3, 4, 2, 8, 9, 10, 7, 1, 1, 1, 1, 1, 1, 1], [3, 5, 4, 8, 5, 2, 9, 10, 7, 12, 11, 6, 1, 0]];
/// From the start of a player to that order.
const ORDER: usize = 0x111;
/// How long a player is, for each order.
const LENGTHS: [usize; 2] = [899, 883];

const SPRITE_NUMBER: usize = 0x5b;
const WEAPONS: usize = 0xcb;
const AMMO: usize = 0x181;
const PACK: usize = 0x325;
const ARMOR: usize = 0x33e;

const SPRITES: usize = 4096;
const SPRITE: usize = 44;
const EXTRA: usize = 56;
/// Caleb's own type, and the list of everyone alive.
const CALEB: i16 = 231;
const DUDES: i16 = 6;

const FULL: i64 = 200;

/// Weapon 0 is no weapon, 13 is the beast's claws.
const WEAPON_NAMES: [&str; 12] = [tx("Pitchfork"), "Flare gun", "Sawed-off shotgun", "Tommy gun", "Napalm launcher", tx("Dynamite bundles"), tx("Spray can"), tx("Tesla cannon"), tx("Life leech"), tx("Voodoo doll"), tx("Proximity dynamite"), tx("Remote dynamite")];

/// What each counter is and the most of it, from the second one.
const AMMO_NAMES: [(&str, i64); 11] = [
    ("Flares", 100),
    ("Shotgun shells", 100),
    ("Bullets", 500),
    (tx("Napalm cans"), 100),
    (tx("Dynamite bundles"), 50),
    (tx("Spray can fuel"), 2880),
    (tx("Tesla charges"), 250),
    (tx("Trapped souls"), 100),
    (tx("Voodoo doll pins"), 100),
    (tx("Proximity dynamite"), 50),
    (tx("Remote dynamite"), 50),
];

const PACK_NAMES: [&str; 5] = [tx("Doctor's bag (%)"), tx("Diving suit (%)"), tx("Crystal ball (%)"), tx("Beast vision (%)"), tx("Jump boots (%)")];
const ARMOR_NAMES: [&str; 3] = ["Body armor", "Fire armor", tx("Spirit armor")];

fn i16_at(d: &[u8], at: usize) -> Option<i16> {
    Some(i16::from_le_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn i32_at(d: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn map(d: &[u8]) -> Option<String> {
    let from = if d.starts_with(b"BLUD") { MAPS } else { MAPS - 10 };
    let name = d.get(from..from + 16)?.split(|&b| b == 0).next()?;
    (name.len() >= 3 && name.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')).then(|| String::from_utf8_lossy(name).to_uppercase())
}

/// Where the first player starts. There is room for eight, so the order comes again in the next.
fn player(d: &[u8]) -> Option<usize> {
    ORDERS.iter().zip(LENGTHS).find_map(|(order, length)| {
        let want: Vec<u8> = order.iter().chain(order).flat_map(|n| n.to_le_bytes()).collect();
        let at = memchr::memmem::find(d, &want)?;
        (d.get(at + length..)?.starts_with(&want)).then(|| at.checked_sub(ORDER))?
    })
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 200_000 && (d.starts_with(b"BLUD") || d.starts_with(b"\0\x01")) && map(d).is_some() && player(d).is_some()
}

/// Where the player's health is, kept in sixteenths in the low bits of two bytes.
fn health(d: &[u8], me: usize) -> Option<usize> {
    let number = usize::try_from(i32_at(d, me + SPRITE_NUMBER)?).ok().filter(|n| *n < SPRITES)?;
    let head = &d[..me];
    let field = |sprites: usize, n: usize, at: usize| i16_at(head, sprites + n * SPRITE + at);
    let caleb = CALEB.to_le_bytes();
    let lists = memchr::memmem::find_iter(head, &caleb).filter_map(|at| at.checked_sub(38 + number * SPRITE)).filter(|&sprites| {
        sprites + SPRITES * SPRITE < me && field(sprites, number, 26) == Some(DUDES) && field(sprites, number, 42).is_some_and(|x| x > 0)
    });
    // A real save has one such place, or a few by chance. Each takes a search of the whole file.
    let mut found = lists.take(8).filter_map(|sprites| {
        let extras = sprites + SPRITES * SPRITE;
        let field = |n: usize, at: usize| field(sprites, n, at);
        let used: Vec<u16> = (0..SPRITES).filter(|&n| field(n, 42).is_some_and(|x| x > 0) && field(n, 26).is_some_and(|list| (0..1024).contains(&list))).map(|n| n as u16).collect();
        let nth = used.iter().position(|&n| usize::from(n) == number)?;
        let last = me.checked_sub(used.len() * EXTRA)?;
        let first = (extras..last).find(|&at| used.iter().enumerate().all(|(k, &n)| i16_at(head, at + k * EXTRA).is_some_and(|v| v as u16 & 0x3fff == n)))?;
        Some(first + nth * EXTRA + 28)
    });
    let at = found.next()?;
    (found.next().is_none() && i16_at(d, at).is_some_and(|v| (1..=FULL * 16 + 15).contains(&i64::from(v as u16 & 0xfff)))).then_some(at)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let me = player(d).filter(|me| me + LENGTHS[1] <= d.len()).ok_or("The player isn't in this Blood save.")?;
    let mut b = Builder::new(d);
    b.info(&["Player", "Map"], map(d).unwrap_or_default());
    if let Some(at) = health(d, me) {
        b.bits(&["Player", "Health"], at, Kind::U16, 4, 8, 0, 1, FULL);
    }
    for (n, name) in ARMOR_NAMES.iter().enumerate() {
        b.bits(&["Player", name], me + ARMOR + n * 4, Kind::U32, 4, 16, 0, 0, FULL);
    }
    for (n, (name, most)) in AMMO_NAMES.iter().enumerate() {
        b.ranged(&["Ammo", name], me + AMMO + 4 + n * 4, Kind::U32, 0, *most);
    }
    for (n, name) in WEAPON_NAMES.iter().enumerate() {
        b.field(&["Weapons", name], me + WEAPONS + 1 + n, Kind::B8);
    }
    for (n, name) in PACK_NAMES.iter().enumerate() {
        b.ranged(&["Inventory", name], me + PACK + n * 5 + 1, Kind::U32, 0, 100);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPRITES_AT: usize = 4000;
    const ME: usize = 260_000;

    fn sample(patched: bool) -> Vec<u8> {
        let mut d = vec![0; ME + LENGTHS[0] * 8 + 300];
        let mut put = |at: usize, v: &[u8]| d[at..at + v.len()].copy_from_slice(v);
        if patched {
            put(0, b"BLUD\x14\x01\x03");
            put(MAPS, b"e3m7");
        } else {
            put(1, b"\x01");
            put(MAPS - 10, b"e1m2");
        }
        for n in 0..8 {
            let order: Vec<u8> = ORDERS[usize::from(!patched)].iter().flat_map(|n| n.to_le_bytes()).collect();
            put(ME + n * LENGTHS[usize::from(!patched)] + ORDER, &[&order[..], &order].concat());
        }
        for (n, kind, extra) in [(5usize, 10i16, 900i16), (70, CALEB, 1200), (71, 200, 3)] {
            let at = SPRITES_AT + n * SPRITE;
            put(at + 26, &DUDES.to_le_bytes());
            put(at + 38, &kind.to_le_bytes());
            put(at + 42, &extra.to_le_bytes());
        }
        for (n, sprite) in [5u16, 70, 71].into_iter().enumerate() {
            let at = SPRITES_AT + SPRITES * SPRITE + 500 + n * EXTRA;
            put(at, &(sprite | 0x4000).to_le_bytes());
            put(at + 28, &(1600u16 + 5 | 0x2000).to_le_bytes());
        }
        put(ME + SPRITE_NUMBER, &70i32.to_le_bytes());
        put(ME + ARMOR, &[0x40, 6, 0, 0, 0x80, 0xc]);
        put(ME + AMMO + 12, &343i32.to_le_bytes());
        put(ME + WEAPONS + 1, &[1, 0, 1]);
        put(ME + PACK + 1, &[79]);
        d
    }

    #[test]
    fn health_armor_ammo_and_weapons_round_trip() {
        let d = sample(true);
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert!(doc.to_bytes().unwrap() == d);
        assert_eq!(doc.view["Player"], serde_json::json!({ "Map": "E3M7", "Health": 100, "Body armor": 100, "Fire armor": 200, "Spirit armor": 0 }));
        assert_eq!((&doc.view["Ammo"]["Bullets"], &doc.view["Inventory"]["Doctor's bag (%)"]), (&343.into(), &79.into()));
        assert_eq!((&doc.view["Weapons"]["Pitchfork"], &doc.view["Weapons"]["Flare gun"]), (&true.into(), &false.into()));
        doc.set("/Player/Health", 200.into()).unwrap();
        doc.set("/Player/Spirit armor", 50.into()).unwrap();
        doc.set("/Weapons/Flare gun", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!((&again.view["Player"]["Health"], &again.view["Player"]["Spirit armor"], &again.view["Weapons"]["Flare gun"]), (&200.into(), &50.into(), &true.into()));
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 5);
    }

    #[test]
    fn the_first_release_opens() {
        let doc = crate::fmt::parse_binary(&sample(false)).unwrap();
        assert_eq!((&doc.view["Player"]["Map"], &doc.view["Ammo"]["Bullets"]), (&"E1M2".into(), &343.into()));
    }

    #[test]
    fn a_save_cut_short_is_refused() {
        assert!(!looks(&sample(true)[..ME]));
        assert!(parse(&sample(true)[..ME + LENGTHS[0] + 20]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("GAME0007.SAV", &sample(true), 10);
    }
}
