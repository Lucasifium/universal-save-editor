//! Saves of Command & Conquer: Renegade, from `Data\save` in the game folder. The file is a tree
//! of chunks: a number, a length whose top bit says that more chunks are inside, and the data.
//! The innermost ones hold values one after another, each with a number and a length of one byte.
//! Havoc is the only soldier with the data of a player.
//!
//! The numbers follow the game's own source code, released by Electronic Arts.

use std::ops::Range;

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Command & Conquer: Renegade save";

/// What the list of saves shows, then the game itself.
const SUMMARY: u32 = 0x3c51_c460;
const GAME: u32 = 0x3c51_c461;
const SOLDIER: u32 = 0x4_010e;
/// What every person and vehicle has, inside a soldier.
const SMART: u32 = 0x363d_5ee8;
const SMART_VALUES: u32 = 910_991_114;
const DEFENSE: u32 = 914_991_020;
const WEAPON: u32 = 910_991_544;

// Values by number.
const MAP: u8 = 1;
const PLAYER_DATA: u8 = 12;
const HEALTH: u8 = 3;
const MOST_HEALTH: u8 = 4;
const ARMOR: u8 = 6;
const MOST_ARMOR: u8 = 7;
const LOADED: u8 = 18;
const SPARE: u8 = 19;

const DEEPEST: usize = 24;

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

struct Chunk {
    id: u32,
    data: Range<usize>,
    /// More chunks are inside.
    nested: bool,
}

/// The chunks that fill `all` exactly.
fn chunks(d: &[u8], all: Range<usize>) -> Option<Vec<Chunk>> {
    let (mut at, mut out) = (all.start, vec![]);
    while at < all.end {
        let (id, size) = (u32_at(d, at)?, u32_at(d, at + 4)?);
        let data = at + 8..(at + 8).checked_add((size & 0x7fff_ffff) as usize)?;
        if data.end > all.end {
            return None;
        }
        at = data.end;
        out.push(Chunk { id, data, nested: size >> 31 == 1 });
    }
    Some(out)
}

/// Adds every chunk `id` inside `all` to `out`, in order.
fn find(d: &[u8], all: Range<usize>, id: u32, deep: usize, out: &mut Vec<Range<usize>>) {
    if deep == 0 {
        return;
    }
    for c in chunks(d, all).unwrap_or_default() {
        if c.id == id {
            out.push(c.data);
        } else if c.nested {
            find(d, c.data, id, deep - 1, out);
        }
    }
}

fn all(d: &[u8], inside: &Range<usize>, id: u32) -> Vec<Range<usize>> {
    let mut out = vec![];
    find(d, inside.clone(), id, DEEPEST, &mut out);
    out
}

/// Where the value `id` of an innermost chunk is.
fn value(d: &[u8], chunk: &Range<usize>, id: u8) -> Option<Range<usize>> {
    let mut at = chunk.start;
    while at + 2 <= chunk.end {
        let data = at + 2..at + 2 + usize::from(d[at + 1]);
        if data.end > chunk.end {
            return None;
        }
        if d[at] == id {
            return Some(data);
        }
        at = data.end;
    }
    None
}

/// Where the value `id` is, when it takes four bytes.
fn four(d: &[u8], chunk: &Range<usize>, id: u8) -> Option<usize> {
    value(d, chunk, id).filter(|v| v.len() == 4).map(|v| v.start)
}

pub fn looks(d: &[u8]) -> bool {
    u32_at(d, 0) == Some(SUMMARY) && matches!(chunks(d, 0..d.len()).as_deref(), Some([a, b]) if a.id == SUMMARY && b.id == GAME && b.nested)
}

fn is_havoc(d: &[u8], soldier: &Range<usize>) -> bool {
    all(d, soldier, SMART).first().is_some_and(|smart| {
        let own = chunks(d, smart.clone()).unwrap_or_default().into_iter().find(|c| c.id == SMART_VALUES);
        own.and_then(|c| u32_at(d, four(d, &c.data, PLAYER_DATA)?)).is_some_and(|data| data != 0)
    })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut havoc = all(d, &(0..d.len()), SOLDIER);
    havoc.retain(|s| is_havoc(d, s));
    let [me] = &havoc[..] else { return Err("Havoc isn't in this Renegade save.".into()) };
    let defense = all(d, me, DEFENSE);
    let [defense] = &defense[..] else { return Err("Havoc's health isn't in this Renegade save.".into()) };

    let mut b = Builder::new(d);
    let map = chunks(d, 0..d.len()).and_then(|c| value(d, &c[0].data, MAP)).and_then(|v| std::str::from_utf8(&d[v]).ok());
    if let Some(map) = map.and_then(|m| m.trim_end_matches('\0').strip_suffix(".lsd")) {
        b.info(&["Player", "Map"], map);
    }
    for (label, now, most, least) in [("Health", HEALTH, MOST_HEALTH, 1), ("Armor", ARMOR, MOST_ARMOR, 0)] {
        let most = four(d, defense, most).and_then(|at| u32_at(d, at)).map(f32::from_bits).filter(|v| (1.0..=100_000.0).contains(v));
        if let (Some(at), Some(most)) = (four(d, defense, now), most) {
            b.ranged(&["Player", label], at, Kind::F32, least, most as i64);
        }
    }
    let mut n = 0;
    for weapon in all(d, me, WEAPON) {
        let (Some(loaded), Some(spare)) = (four(d, &weapon, LOADED), four(d, &weapon, SPARE)) else { continue };
        // The pistol's -1 stands for ammo that never runs out.
        let (Some(rounds), Some(0..=9999)) = (u32_at(d, loaded), u32_at(d, spare)) else { continue };
        n += 1;
        let row = format!("{} {n}", crate::i18n::tr("Weapon"));
        b.info(&["Weapons", &row, "Loaded"], rounds);
        b.ranged(&["Weapons", &row, tx("Spare ammo")], spare, Kind::I32, 0, 999);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(id: u32, nested: bool, data: &[u8]) -> Vec<u8> {
        let size = data.len() as u32 | if nested { 1 << 31 } else { 0 };
        [&id.to_le_bytes()[..], &size.to_le_bytes(), data].concat()
    }

    fn values(list: &[(u8, u32)]) -> Vec<u8> {
        list.iter().flat_map(|(id, v)| [&[*id, 4][..], &v.to_le_bytes()].concat()).collect()
    }

    fn soldier(player: u32) -> Vec<u8> {
        let defense = chunk(DEFENSE, false, &values(&[(3, 63.9f32.to_bits()), (4, 120f32.to_bits()), (6, 75f32.to_bits()), (7, 125f32.to_bits())]));
        let guns = [(12, u32::MAX), (100, 283), (0, 0)].map(|(a, b)| chunk(5, true, &chunk(WEAPON, false, &values(&[(2, 0), (LOADED, a), (SPARE, b)])))).concat();
        let smart = [chunk(6, true, &[defense, guns].concat()), chunk(SMART_VALUES, false, &values(&[(4, 1), (PLAYER_DATA, player)]))].concat();
        chunk(SOLDIER, true, &chunk(SMART, true, &smart))
    }

    fn sample() -> Vec<u8> {
        let game = chunk(0x4_0000, true, &[soldier(0), soldier(0x707_2bf4)].concat());
        [chunk(SUMMARY, false, b"\x01\x08M05.lsd\0"), chunk(GAME, true, &game)].concat()
    }

    #[test]
    fn only_havoc_changes() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Player"]["Map"], &doc.view["Player"]["Armor"]), (&"M05".into(), &75.0.into()));
        let guns = doc.view["Weapons"].as_object().unwrap();
        assert_eq!(guns.values().cloned().collect::<Vec<_>>(), [serde_json::json!({ "Loaded": 100, "Spare ammo": 283 }), serde_json::json!({ "Loaded": 0, "Spare ammo": 0 })]);
        doc.set("/Player/Health", 120.into()).unwrap();
        doc.set("/Weapons/Weapon 1/Spare ammo", 400.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let mut both = all(&out, &(0..out.len()), DEFENSE).into_iter().map(|c| u32_at(&out, four(&out, &c, HEALTH).unwrap()).map(f32::from_bits));
        assert_eq!((both.next(), both.next()), (Some(Some(63.9)), Some(Some(120.0))));
        let spare: Vec<_> = all(&out, &(0..out.len()), WEAPON).iter().map(|c| u32_at(&out, four(&out, c, SPARE).unwrap()).unwrap()).collect();
        assert_eq!(spare, [u32::MAX, 283, 0, u32::MAX, 400, 0]);
    }

    #[test]
    fn a_save_cut_short_is_left_alone() {
        let d = sample();
        assert!(!looks(&d[..d.len() - 1]) && !looks(&d[..20]) && !looks(&[]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("savegame01.sav", &sample(), 20);
    }
}
