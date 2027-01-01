//! Grand Theft Auto III and Vice City (PC): `GTA3sf1.b` … and `GTAVCsf1.b` …, 22 and 24 blocks, each `[u32 size][data]`,
//! with the sum of every byte but the last four stored there as a u32 (little-endian).
//!
//! From public notes on the save format (facts): block 16 is the player info (money at 8 bytes
//! into the block, on-screen money at 23, packages collected and total at 27 and 31) and block
//! 17 the statistics. The player's ped sits in block 1: health and armor as floats, and further
//! on one 24-byte record per weapon slot (type, state, rounds in the clip, total rounds, timer,
//! padding). In GTA III health and armor are 722 and 726 bytes in (counted from the block's inner
//! size field), in Vice City 870 and 874.
//!
//! The PlayStation 2 saves have the same frame and sum around a few larger blocks, each holding
//! several of the PC's (padded, and followed by leftovers of memory). Player info and statistics
//! read the same; weapon records are 20 bytes in GTA III, with health and armor 172 bytes before.
//! In Vice City the ped is 20 bytes further into its block.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "GTA III save";
pub const KIND_VC: &str = "GTA Vice City save";

/// What differs between the two games: the block count, where the player info and the
/// statistics sit, their sizes, and the statistics' offsets (from the block's data).
struct Layout {
    kind: &'static str,
    blocks: usize,
    player: usize,
    player_size: usize,
    stats: usize,
    stats_size: usize,
    /// Size of the ped block (block 1) and where its weapon records start, counted from the block's inner size field (unlike the other offsets, which start after it).
    ped_size: usize,
    weapons_at: usize,
    /// Where health starts in the ped block, with the armor after it, counted like `weapons_at`.
    health_at: usize,
    /// The most health and armor offered.
    most: (i64, i64),
    /// Weapon slots that can be edited, each with the weapons that fit it (type, name).
    slots: &'static [(usize, &'static str, &'static [(u64, &'static str)])],
    /// On PlayStation 2: the sizes of the player info and the statistics.
    ps2: (usize, usize),
    /// (label, offset, float, maximum)
    fields: &'static [(&'static str, usize, bool, i64)],
}

const GTA3: Layout = Layout {
    kind: KIND,
    blocks: 22,
    player: 16,
    player_size: 0x140,
    stats: 17,
    stats_size: 0x1A8,
    ped_size: 1572,
    weapons_at: 878,
    health_at: 722,
    most: (125, 100),
    slots: &[
        (1, "Baseball bat", &[(1, "Baseball bat")]), (2, "Pistol", &[(2, "Pistol")]), (3, "Uzi", &[(3, "Uzi")]), (4, "Shotgun", &[(4, "Shotgun")]), (5, "AK-47", &[(5, "AK-47")]), (6, "M16", &[(6, "M16")]),
        (7, "Sniper rifle", &[(7, "Sniper rifle")]), (8, "Rocket launcher", &[(8, "Rocket launcher")]), (9, "Flamethrower", &[(9, "Flamethrower")]), (10, "Molotov cocktail", &[(10, "Molotov cocktail")]), (11, "Grenade", &[(11, "Grenade")]),
    ],
    ps2: (0x114, 0x1A4),
    fields: &[
        ("Progress made", 112, false, 154),
        ("Total progress in the game", 116, false, 154),
        ("Days passed", 148, false, 99_999),
        ("Unique stunt jumps found", 176, false, 20),
        ("Total unique stunt jumps", 180, false, 20),
        ("Missions given", 184, false, OPEN),
        ("Missions passed", 188, false, OPEN),
        ("Times arrested", 140, false, 99_999),
        ("Times died", 144, false, 99_999),
        ("People killed by the player", 0, false, OPEN),
        ("Cars exploded", 8, false, OPEN),
        ("Rounds fired", 12, false, 99_999_999),
        ("Helicopters destroyed", 108, false, 99_999),
    ],
};

const VC: Layout = Layout {
    kind: KIND_VC,
    blocks: 24,
    player: 18,
    player_size: 372,
    stats: 19,
    stats_size: 600,
    ped_size: 1800,
    weapons_at: 1050,
    health_at: 870,
    most: (200, 200),
    slots: &[
        (1, "Melee", &[(1, "Brass knuckles"), (2, "Screwdriver"), (3, "Golf club"), (4, "Nightstick"), (5, "Knife"), (6, "Baseball bat"), (7, "Hammer"), (8, "Meat cleaver"), (9, "Machete"), (10, "Katana"), (11, "Chainsaw")]),
        (2, "Thrown", &[(12, "Grenade"), (13, "Remote grenade"), (14, "Tear gas"), (15, "Molotov cocktail")]),
        (3, "Handgun", &[(17, "Colt .45"), (18, "Python")]),
        (4, "Shotgun", &[(19, "Shotgun"), (20, "SPAS-12"), (21, "Stubby shotgun")]),
        (5, "Submachine gun", &[(22, "Tec-9"), (23, "Uzi"), (24, "Ingram"), (25, "MP5")]),
        (6, "Assault rifle", &[(26, "M4"), (27, "Ruger")]),
        (7, "Heavy weapon", &[(30, "Rocket launcher"), (31, "Flamethrower"), (32, "M60"), (33, "Minigun")]),
        (8, "Sniper rifle", &[(28, "Sniper rifle"), (29, "Laser sniper")]),
    ],
    ps2: (0x16C, 0x24F),
    fields: &[
        ("Progress made", 120, true, 154),
        ("Total progress in the game", 124, true, 154),
        ("Days passed", 156, false, 99_999),
        ("Unique stunt jumps found", 188, false, 36),
        ("Total unique stunt jumps", 192, false, 36),
        ("Missions given", 196, false, OPEN),
        ("Times arrested", 148, false, 99_999),
        ("Times died", 152, false, 99_999),
        ("People killed by the player", 0, false, OPEN),
        ("Cars exploded", 8, false, OPEN),
        ("Boats exploded", 12, false, OPEN),
        ("Rounds fired", 20, false, 99_999_999),
        ("Helicopters destroyed", 116, false, 99_999),
    ],
};

fn u32_at(d: &[u8], at: usize) -> usize {
    d.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
}

/// Start offsets of the outer blocks when they tile the file exactly up to the checksum
/// (a few padding blocks may follow the game's own).
fn blocks(d: &[u8], count: usize) -> Option<Vec<usize>> {
    let end = d.len().checked_sub(4)?;
    let mut at = 0;
    let mut v = Vec::new();
    while at + 4 <= end {
        let n = u32_at(d, at);
        if n == 0 || n > end - at - 4 {
            return None;
        }
        v.push(at);
        at += 4 + n;
    }
    (at == end && v.len() >= count && v.len() <= count + 4).then_some(v)
}

/// Where everything of one save is.
struct Places {
    l: &'static Layout,
    player: usize,
    stats: usize,
    /// The first weapon record and the size of one.
    weapons: Option<(usize, usize)>,
    /// Health, with the armor after it.
    health: Option<usize>,
}

fn places(d: &[u8]) -> Option<Places> {
    [&GTA3, &VC].into_iter().find_map(|l| pc(d, l).or_else(|| ps2(d, l)))
}

fn pc(d: &[u8], l: &'static Layout) -> Option<Places> {
    let b = blocks(d, l.blocks)?;
    if u32_at(d, b[l.player]) != l.player_size || u32_at(d, b[l.stats]) != l.stats_size || u32_at(d, b[l.player] + 4) != l.player_size - 4 {
        return None;
    }
    // The ped block: only when it is the size every public save has and every weapon record holds a weapon of its slot.
    let ped = b[1] + 4;
    let fits = u32_at(d, b[1]) == l.ped_size && weapons_fit(d, ped + l.weapons_at, 24, l) && d.len() >= ped + l.health_at + 8;
    Some(Places { l, player: b[l.player] + 8, stats: b[l.stats] + 8, weapons: fits.then_some((ped + l.weapons_at, 24)), health: fits.then_some(ped + l.health_at) })
}

fn ps2(d: &[u8], l: &'static Layout) -> Option<Places> {
    let b = blocks(d, 6).filter(|b| b.len() < 12)?;
    let (player, stats) = b.iter().find_map(|&at| {
        let end = at + 4 + u32_at(d, at);
        let mut p = at + 4;
        while p + 4 <= end {
            let n = u32_at(d, p);
            if n == 0 || n > end - p - 4 {
                return None;
            }
            let next = p + 4 + n;
            if (n, u32_at(d, next)) == l.ps2 && next + 4 + l.ps2.1 <= end {
                return Some((p + 4, next + 4));
            }
            p = next;
        }
        None
    })?;
    let (weapons, health) = if l.blocks == VC.blocks {
        // The ped is the PC's, 20 bytes further on.
        let ped = b[1] + 4 + 20;
        let fits = weapons_fit(d, ped + l.weapons_at, 24, l);
        let fine = |at: usize| (0.0..=200.0).contains(&f32::from_bits(u32_at(d, at) as u32));
        let health = ped + l.health_at;
        (fits.then_some((ped + l.weapons_at, 24)), (fits && fine(health) && fine(health + 4)).then_some(health))
    } else {
        let sane = |at: usize| f32::from_le_bytes(d[at..at + 4].try_into().unwrap());
        // The player follows the scripts, whose size changes with the story.
        let found = (172..b[1].saturating_sub(240)).find(|&q| {
            u32_at(d, q) == 0
                && (1..12).all(|k| u32_at(d, q + 20 * k + 4) < 5)
                && (1..12).any(|k| u32_at(d, q + 20 * k) == k)
                && weapons_fit(d, q, 20, l)
                && (1.0..=200.0).contains(&sane(q - 172))
                && (0.0..=200.0).contains(&sane(q - 168))
        });
        (found.map(|q| (q, 20)), found.map(|q| q - 172))
    };
    Some(Places { l, player, stats, weapons, health })
}

pub fn looks(d: &[u8]) -> bool {
    places(d).is_some()
}

pub(super) fn fix_sum(d: &mut Vec<u8>) {
    let n = d.len() - 4;
    let sum = d[..n].iter().fold(0u32, |a, &b| a.wrapping_add(u32::from(b)));
    d[n..].copy_from_slice(&sum.to_le_bytes());
}

/// Whether the weapon records from `at` all hold a weapon that belongs to their slot, or nothing.
fn weapons_fit(d: &[u8], at: usize, size: usize, l: &Layout) -> bool {
    l.slots.iter().all(|&(slot, _, weapons)| {
        let at = at + size * slot;
        d.get(at..at + 16).is_some() && (u32_at(d, at) == 0 || weapons.iter().any(|&(id, _)| id as usize == u32_at(d, at)))
    })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let Places { l, player: p, stats: s, weapons, health } = places(d).ok_or(problem!(OtherFile, "not a GTA III or Vice City save"))?;
    let mut b = Builder::new(d);
    let g = "Player";
    b.ranged(&[g, "Money"], p, Kind::I32, -99_999_999, 99_999_999);
    b.ranged(&[g, "Money shown on screen"], p + 15, Kind::I32, -99_999_999, 99_999_999);
    b.ranged(&[g, "Hidden packages collected"], p + 19, Kind::I32, 0, 100);
    b.ranged(&[g, "Hidden packages in the game"], p + 23, Kind::I32, 0, 100);
    for &(label, off, float, max) in l.fields {
        let kind = if float { Kind::F32Int } else { Kind::I32 };
        b.ranged(&["Statistics", label], s + off, kind, 0, max);
    }
    if let Some(at) = health {
        b.ranged(&[g, "Health"], at, Kind::F32Int, 1, l.most.0);
        b.ranged(&[g, "Armor"], at + 4, Kind::F32Int, 0, l.most.1);
    }
    if let Some((first, size)) = weapons {
        for &(slot, label, weapons) in l.slots {
            let at = first + size * slot;
            let mut options = vec![("None".to_string(), 0u64)];
            options.extend(weapons.iter().map(|&(id, n)| (n.to_string(), id)));
            b.pick(&["Weapons", label, "Weapon"], at, Kind::U32, &options);
            b.ranged(&["Weapons", label, "Ammo"], at + 12, Kind::U32, 0, 99_999);
        }
    }
    let mut doc = b.finish(l.kind, Checksum::Custom(fix_sum));
    if weapons.is_some_and(|(_, size)| size == 20) {
        doc.rule(std::sync::Arc::new(Armed));
    }
    Ok(doc.with_note(crate::i18n::tx("Close the game first. Money is kept in two places and both should match; the on-screen figure is what counts up and down.")))
}

/// The player of a PlayStation 2 save of GTA III is found by the weapons carried, so one has to stay.
#[derive(Debug)]
struct Armed;

impl crate::tree::Rules for Armed {
    fn derived(&self, _: &str, _: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
        vec![]
    }
    fn check(&self, ptr: &str, v: &serde_json::Value, view: &serde_json::Value) -> Result<(), String> {
        let Some(slot) = ptr.strip_prefix("/Weapons/").and_then(|p| p.strip_suffix("/Weapon")).filter(|_| v == "None") else { return Ok(()) };
        let other = view["Weapons"].as_object().is_some_and(|all| all.iter().any(|(k, w)| k != slot && w["Weapon"] != "None"));
        if other || view.pointer(ptr) == Some(v) {
            return Ok(());
        }
        Err(crate::i18n::tx("The player has to keep one weapon in this save").into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn sample() -> Vec<u8> {
        let mut d = Vec::new();
        for i in 0..GTA3.blocks {
            let n = match i {
                16 => 0x13C,
                17 => 0x1A4,
                _ => 8,
            };
            d.extend_from_slice(&(n as u32 + 4).to_le_bytes());
            d.extend_from_slice(&(n as u32).to_le_bytes());
            d.extend(std::iter::repeat(0).take(n));
        }
        d.extend_from_slice(&[0; 4]);
        fix_sum(&mut d);
        d
    }

    #[test]
    fn money_is_written_and_the_sum_fixed() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        doc.set("/Player/Money", Value::from(5_000_000)).unwrap();
        let out = doc.to_bytes().unwrap();
        let at = blocks(&out, 22).unwrap()[16] + 8;
        assert_eq!(u32_at(&out, at), 5_000_000);
        let n = out.len() - 4;
        assert_eq!(out[..n].iter().fold(0u32, |a, &b| a.wrapping_add(u32::from(b))), u32_at(&out, n) as u32);
    }

    #[test]
    fn a_value_outside_the_range_as_read_can_be_put_back() {
        let mut d = sample();
        let at = blocks(&d, 22).unwrap()[17] + 8 + 180;
        d[at..at + 4].copy_from_slice(&50u32.to_le_bytes());
        fix_sum(&mut d);
        let mut doc = parse(&d).unwrap();
        let p = "/Statistics/Total unique stunt jumps";
        assert_eq!(doc.view.pointer(p), Some(&Value::from(50)));
        doc.set(p, Value::from(5)).unwrap();
        assert!(doc.set(p, Value::from(60)).is_err());
        // Undo puts the value the file held back.
        doc.set(p, Value::from(50)).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    /// A save whose block 1 is a ped block of the real size, holding a pistol, a molotov and a katana-less melee slot.
    fn with_ped(l: &Layout) -> Vec<u8> {
        let mut d = Vec::new();
        for i in 0..l.blocks {
            let n = if i == l.player { l.player_size - 4 } else if i == l.stats { l.stats_size - 4 } else if i == 1 { l.ped_size - 4 } else { 8 };
            d.extend_from_slice(&(n as u32 + 4).to_le_bytes());
            d.extend_from_slice(&(n as u32).to_le_bytes());
            d.extend(std::iter::repeat(0).take(n));
        }
        d.extend_from_slice(&[0; 4]);
        let ped = blocks(&d, l.blocks).unwrap()[1] + 4;
        d[ped + l.health_at..ped + l.health_at + 4].copy_from_slice(&100f32.to_le_bytes());
        let (slot, _, weapons) = l.slots[1];
        let at = ped + l.weapons_at + 24 * slot;
        d[at..at + 4].copy_from_slice(&(weapons[0].0 as u32).to_le_bytes());
        d[at + 12..at + 16].copy_from_slice(&40u32.to_le_bytes());
        fix_sum(&mut d);
        d
    }

    #[test]
    fn weapons_health_and_armor_are_edited_in_both_games() {
        for l in [&GTA3, &VC] {
            let d = with_ped(l);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            let (_, label, weapons) = l.slots[1];
            let path = format!("/Weapons/{label}");
            assert_eq!(doc.view.pointer(&format!("{path}/Weapon")).unwrap().clone(), Value::from(weapons[0].1));
            assert_eq!(doc.view.pointer(&format!("{path}/Ammo")).unwrap().clone(), Value::from(40));
            assert_eq!(doc.view.pointer("/Player/Health").unwrap().clone(), Value::from(100));
            assert_eq!(doc.view.pointer("/Player/Armor").unwrap().clone(), Value::from(0));
            doc.set(&format!("{path}/Ammo"), Value::from(99_999)).unwrap();
            doc.set("/Player/Armor", Value::from(100)).unwrap();
            doc.set("/Player/Health", Value::from(50)).unwrap();
            let out = doc.to_bytes().unwrap();
            let ped = blocks(&out, l.blocks).unwrap()[1] + 4;
            let at = ped + l.weapons_at + 24 * l.slots[1].0;
            assert_eq!(u32_at(&out, at + 12), 99_999);
            let health = ped + l.health_at;
            assert_eq!(f32::from_le_bytes(out[health + 4..health + 8].try_into().unwrap()), 100.0);
            assert_eq!(f32::from_le_bytes(out[health..health + 4].try_into().unwrap()), 50.0);
            let n = out.len() - 4;
            assert_eq!(out[..n].iter().fold(0u32, |a, &b| a.wrapping_add(u32::from(b))), u32_at(&out, n) as u32);
            // Unedited, the file is written back byte for byte.
            assert_eq!(parse(&d).unwrap().to_bytes().unwrap(), d);
        }
    }

    #[test]
    fn a_ped_block_with_a_foreign_weapon_is_left_alone() {
        let mut d = with_ped(&GTA3);
        let ped = blocks(&d, 22).unwrap()[1] + 4;
        d[ped + 878 + 24 * 2..ped + 878 + 24 * 2 + 4].copy_from_slice(&9u32.to_le_bytes());
        fix_sum(&mut d);
        let doc = parse(&d).unwrap();
        assert!(doc.view.pointer("/Weapons").is_none() && doc.view.pointer("/Player/Health").is_none());
    }

    #[test]
    fn playstation_2_saves() {
        for l in [&GTA3, &VC] {
            let ped = if l.blocks == VC.blocks { 1 } else { 0 };
            let mut d = Vec::new();
            for i in 0..8 {
                let mut body = vec![0u8; 2000];
                if i == 3 {
                    body = [(12, 7u8), (l.ps2.0, 0), (l.ps2.1, 0)].into_iter().flat_map(|(n, b)| [(n as u32).to_le_bytes().to_vec(), vec![b; n]].concat()).collect();
                    body.extend([0; 40]);
                }
                if i == ped {
                    let (at, size) = if ped == 1 { (1070, 24) } else { (1001, 20) };
                    let (slot, _, weapons) = l.slots[1];
                    body[at + slot * size..][..4].copy_from_slice(&(weapons[0].0 as u32).to_le_bytes());
                    body[at + slot * size + 12] = 40;
                    body[if ped == 1 { 890 } else { at - 172 }..][..4].copy_from_slice(&100f32.to_le_bytes());
                }
                d.extend((body.len() as u32).to_le_bytes());
                d.extend(body);
            }
            d.extend([0; 4]);
            fix_sum(&mut d);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Player/Health"), Some(&Value::from(100)));
            let ammo = format!("/Weapons/{}/Ammo", l.slots[1].1);
            assert_eq!(doc.view.pointer(&ammo), Some(&Value::from(40)));
            doc.set(&ammo, Value::from(500)).unwrap();
            doc.set("/Player/Money", Value::from(1234)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2 + 2 + 2);
            assert_eq!(parse(&out).unwrap().view.pointer("/Player/Money"), Some(&Value::from(1234)));
            let weapon = format!("/Weapons/{}/Weapon", l.slots[1].1);
            assert_eq!(doc.set(&weapon, "None".into()).is_err(), ped == 0);
            crate::edit_fuzz::edits_hold("sample", &d, 30);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
