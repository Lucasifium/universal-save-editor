//! Red Faction: Guerrilla (2009, `rfasave_<number>.rfas_pc`, one world) and its Re-Mars-tered
//! edition (`keen_savegame_0_0.sav`, twelve worlds and a CRC-32 of the file).
//!
//! A world is "RFGS", 0x34, the name of the starting zone and blocks that each begin with where
//! they start and end. The list of zones between two of them has no such head. The world is filled
//! up to a multiple of 512 bytes, and its last 16 are a changed MD5 of everything before them.

use super::super::bytes::{le32_or_0, put32, u16_at, u32_at};
use super::super::fields::{read, Builder, Checksum, Kind};
use super::super::sums::crc32;
use super::ODD;
use crate::tree::TreeDoc;

const KIND: &str = "Red Faction: Guerrilla save";
const REMASTER: &str = "Red Faction: Guerrilla Re-Mars-tered save";
const MARK: &[u8] = b"RFGS\x34\0\0\0";
const SECTOR: usize = 512;
/// A world this big has no check at its end.
const NO_CHECK: usize = 0x28_0000;

const HEAD: usize = 0x188;
const SLOTS: usize = 12;
const SLOT: usize = 0x28_04D4 + 0x400;
/// Where the world starts in a slot.
const WORLD: usize = 0xC4;
const SIZE: usize = 31_479_964;

/// The blocks before the list of zones, and all of them.
const BEFORE_ZONES: usize = 18;
const BLOCKS: usize = 23;
const DISTRICTS: usize = 18;
const WEAPONS: usize = 20;
const PLAYER: usize = 21;
const TIME: usize = 17;

/// The first place in the list of districts belongs to none of them.
const NAMES: [(&str, usize); 7] = [("Parker", 2), ("Dust", 3), ("Badlands", 4), ("Oasis", 5), ("Free Fire Zone", 6), ("Eos", 7), ("Mount Vogel", 8)];
const DLC_NAMES: [(&str, usize); 1] = [("Mariner Valley", 1)];
const DIFFICULTIES: &[&str] = &["Easy", "Medium", "Hard", "Insane", "Custom"];
/// The difficulty, the number of its values, and those 27 values stand this far before the end of
/// the player's block, with four more numbers after them.
const DIFFICULTY_FROM_END: usize = 132;
/// The highest in public saves.
const MOST_SALVAGE: i64 = 6005;
const MOST_ORE: i64 = 4;
const MOST_CRATES: i64 = 73;

const GUNS: &[(&str, &str)] = &[
    ("arc_welder", "Arc Welder"),
    ("autoblaster", "Shotgun"),
    ("charge_placer", "Remote Charges"),
    ("edf_pistol", "EDF Pistol"),
    ("edf_subverter", "Subverter"),
    ("edf_super_gauss", "Super Gauss Rifle"),
    ("enforcer", "Enforcer"),
    ("gauss_rifle", "Gauss Rifle"),
    ("grinder", "Grinder"),
    ("gutter", "Gutter"),
    ("m16", "Assault Rifle"),
    ("mar_charge_placer", "Remote Charges"),
    ("mine_placer", "Proximity Mine"),
    ("missilepod", "Missilepod"),
    ("nano_rifle", "Nano Rifle"),
    ("rail_driver", "Rail Driver"),
    ("repair_tool", "Reconstructor"),
    ("rpg_launcher", "Rocket Launcher"),
    ("shotgun", "Marauder Shotgun"),
    ("singularity_bomb", "Singularity Bomb"),
    ("sniper_rifle", "Sniper Rifle"),
    ("spiker", "Spiker"),
    ("thermobaric_rockets", "Thermobaric Rockets"),
];

/// Where the blocks of a world are, and where the world ends with its filling and check.
fn world(d: &[u8]) -> Option<([(usize, usize); BLOCKS], usize)> {
    if !d.starts_with(MARK) {
        return None;
    }
    let text = |at: usize| Some((at + 2 + usize::from(u16_at(d, at)?)).next_multiple_of(4));
    let mut at = text(8)?;
    let zones = u32_at(d, at)?;
    at += 4;
    let mut blocks = [(0, 0); BLOCKS];
    for (i, block) in blocks.iter_mut().enumerate() {
        if i == BEFORE_ZONES {
            for _ in 0..zones {
                at = text(at)?;
                let used = u32_at(d, at)? as usize;
                at = (at + 8).checked_add(used)?.next_multiple_of(4);
            }
        }
        let end = u32_at(d, at + 4)? as usize;
        if u32_at(d, at)? as usize != at || end < at + 8 || end > d.len() {
            return None;
        }
        *block = (at + 8, end);
        at = end;
    }
    let end = (at + 16) / SECTOR * SECTOR + SECTOR;
    (end <= d.len()).then_some((blocks, end))
}

/// The game's own MD5: the last of the four rounds mixes differently, the length stands four bytes
/// later, and a block goes on from the last one's numbers instead of from the sum.
fn check(d: &[u8]) -> [u8; 16] {
    const TURNS: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    let add: [u32; 64] = std::array::from_fn(|i| ((i as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32);
    let mut end = d[d.len() / 64 * 64..].to_vec();
    end.push(0x80);
    end.resize(end.len().next_multiple_of(64), 0);
    let last = end.len() - 4;
    put32(&mut end, last, (d.len() as u32).wrapping_mul(8));
    let (mut s, mut sum) = ([0x6745_2301u32, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476], [0u32; 4]);
    for block in d.chunks_exact(64).chain(end.chunks_exact(64)) {
        for i in 0..64 {
            let [a, b, c, e] = s;
            let (mix, word) = match i / 16 {
                0 => ((b & c) | (!b & e), i),
                1 => ((e & b) | (!e & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ e, (3 * i + 5) % 16),
                _ => (!e | (b ^ c), 7 * i % 16),
            };
            let turned = mix.wrapping_add(a).wrapping_add(add[i]).wrapping_add(le32_or_0(block, word * 4)).rotate_left(TURNS[i / 16][i % 4]);
            s = [e, b.wrapping_add(turned), b, c];
        }
        for (total, now) in sum.iter_mut().zip(s) {
            *total = total.wrapping_add(now);
        }
    }
    let mut out = [0; 16];
    for (i, v) in sum.iter().enumerate() {
        put32(&mut out, i * 4, *v);
    }
    out
}

fn fix_world(d: &mut [u8]) {
    if let Some((_, end)) = world(d).filter(|(_, end)| *end < NO_CHECK) {
        let sum = check(&d[..end - 16]);
        d[end - 16..end].copy_from_slice(&sum);
    }
}

fn fix(d: &mut Vec<u8>, _: &[usize]) {
    fix_world(d);
}

fn fix_remaster(d: &mut Vec<u8>, touched: &[usize]) {
    for slot in 0..SLOTS {
        let at = HEAD + slot * SLOT;
        if touched.iter().any(|t| (at..at + SLOT).contains(t)) {
            // The file ends a little before the last slot would.
            let end = (at + SLOT).min(d.len());
            fix_world(&mut d[at + WORLD..end]);
        }
    }
    put32(d, 4, 0);
    let crc = crc32(d);
    put32(d, 4, crc);
}

pub fn looks(d: &[u8]) -> bool {
    world(d).is_some_and(|(_, end)| end == d.len()) || (d.len() == SIZE && d.starts_with(&[0, 0, 0, 1]) && d[8..].starts_with(b"Red Faction Guerrilla: "))
}

/// What the player carries: the place on the weapon wheel, the name and where the ammunition is.
fn weapons(d: &[u8], (at, end): (usize, usize)) -> Vec<(u32, String, usize)> {
    let mut out = Vec::new();
    let mut p = at + 4;
    for _ in 0..le32_or_0(d, at).min(8) {
        let (Some(place), Some(len)) = (u32_at(d, p), u16_at(d, p + 4)) else { break };
        let ammo = p + 10 + usize::from(len);
        if ammo + 4 > end {
            break;
        }
        out.push((place, String::from_utf8_lossy(&d[p + 6..ammo - 4]).to_lowercase(), ammo));
        p = ammo + 4;
    }
    out.sort();
    out
}

/// The values of the world at `at`. `path` puts one in its place on the screen, from the list it
/// belongs to, its row and its name.
fn values(b: &mut Builder, d: &[u8], at: usize, path: impl Fn(&'static str, &str, &str) -> Vec<String>) -> Option<()> {
    let w = &d[at..];
    let (blocks, _) = world(w)?;
    let put = |b: &mut Builder, p: Vec<String>, place: usize, kind: Kind, most: i64| {
        let p: Vec<&str> = p.iter().map(String::as_str).collect();
        b.ranged(&p, place, kind, 0, most);
    };
    let (player, end) = blocks[PLAYER];
    let salvage = i64::from(u32_at(w, player)? as i32).max(MOST_SALVAGE);
    put(b, path("Player", "", "Salvage"), at + player, Kind::I32, salvage);
    put(b, path("Player", "", "Ore mined"), at + player + 4, Kind::I32, MOST_ORE);
    put(b, path("Player", "", "Supply crates destroyed"), at + player + 8, Kind::I32, MOST_CRATES);
    let p = path("Player", "", "Difficulty");
    b.named(&p.iter().map(String::as_str).collect::<Vec<_>>(), at + end.checked_sub(DIFFICULTY_FROM_END)?, Kind::U32, DIFFICULTIES);
    let time = blocks[TIME].0;
    put(b, path("Player", "", "Hour"), at + time, Kind::U8, 23);
    put(b, path("Player", "", "Minute"), at + time + 1, Kind::U8, 59);
    // The hammer needs no ammunition.
    for (place, name, ammo) in weapons(w, blocks[WEAPONS]).into_iter().filter(|g| g.0 < 3) {
        let name = GUNS.iter().find(|g| g.0 == name).map_or(name.as_str(), |g| g.1);
        let row = (place + 1).to_string();
        let p = path("Weapons", &row, "Weapon");
        b.info(&p.iter().map(String::as_str).collect::<Vec<_>>(), name);
        let p = path("Weapons", &row, "Ammunition");
        b.info(&p.iter().map(String::as_str).collect::<Vec<_>>(), u32_at(w, ammo)? as i32);
    }
    let (list, _) = blocks[DISTRICTS];
    let many = u32_at(w, list)? as usize;
    for (name, i) in if many > DLC_NAMES.len() + 1 { &NAMES[..] } else { &DLC_NAMES[..] } {
        let entry = list + 4 + i * 18;
        for (what, from) in [("Control", 0), ("Morale", 8)] {
            let most = read(w, entry + from, Kind::F32, false)?.as_f64()? as i64;
            if *i < many && most > 0 {
                put(b, path(what, "", name), at + entry + from + 4, Kind::F32, most);
            }
        }
    }
    Some(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    if d.starts_with(MARK) {
        values(&mut b, d, 0, |list, row, name| match list {
            "Weapons" => vec![list.into(), row.into(), name.into()],
            "Player" => vec![list.into(), name.into()],
            _ => vec!["Districts".into(), name.into(), list.into()],
        })
        .ok_or(ODD)?;
        return Ok(b.finish(KIND, Checksum::Touched(fix)));
    }
    for slot in 0..SLOTS {
        let at = HEAD + slot * SLOT;
        if le32_or_0(d, at) != 1 {
            continue;
        }
        let save = format!("Save {}", slot + 1);
        let date = |i: usize| le32_or_0(d, at + 4 + 4 * i);
        b.info(&["Player", &save, "Saved on"], format!("{:04}-{:02}-{:02}", date(7) + if date(7) < 100 { 2000 } else { 0 }, date(6), date(5)));
        values(&mut b, d, at + WORLD, |list, row, name| match list {
            "Weapons" => vec![list.into(), save.clone(), format!("{name} {row}")],
            _ => vec![list.into(), save.clone(), name.into()],
        })
        .ok_or(ODD)?;
    }
    if b.is_empty() {
        return Err(ODD.into());
    }
    Ok(b.finish(REMASTER, Checksum::Touched(fix_remaster)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A world with one zone, two weapons and the list of districts.
    fn a_world() -> Vec<u8> {
        let mut d = MARK.to_vec();
        d.extend(b"\x0c\0terr01_07_09\0\0");
        d.extend(1u32.to_le_bytes());
        for i in 0..BLOCKS {
            if i == BEFORE_ZONES {
                d.extend(b"\x02\0ab\x05\0\0\0\x08\0\0\0");
                d.extend([7; 8]);
            }
            let start = d.len();
            d.extend((start as u32).to_le_bytes());
            d.extend([0; 4]);
            match i {
                DISTRICTS => {
                    d.extend(9u32.to_le_bytes());
                    for _ in 0..9 {
                        d.extend([160f32, 40.0, 100.0, 20.0].iter().flat_map(|v| v.to_le_bytes()));
                        d.extend([0; 2]);
                    }
                }
                WEAPONS => {
                    d.extend(2u32.to_le_bytes());
                    for (place, name, ammo) in [(3u32, "sledgehammer", 1u32), (1, "m16", 120)] {
                        d.extend(place.to_le_bytes());
                        d.extend((name.len() as u16).to_le_bytes());
                        d.extend(name.as_bytes());
                        d.extend(1u32.to_le_bytes());
                        d.extend(ammo.to_le_bytes());
                    }
                }
                PLAYER => {
                    d.extend(5362u32.to_le_bytes());
                    d.extend([0; 260 + DIFFICULTY_FROM_END]);
                }
                _ => d.extend([0; 4]),
            }
            let end = d.len() as u32;
            put32(&mut d, start + 4, end);
        }
        let end = (d.len() + 16) / SECTOR * SECTOR + SECTOR;
        d.resize(end, 0);
        fix_world(&mut d);
        d
    }

    #[test]
    fn one_world_opens_and_saves() {
        let d = a_world();
        assert!(looks(&d) && !looks(&d[..d.len() - 1]));
        let doc = parse(&d).unwrap();
        assert_eq!(doc.view["Player"]["Salvage"], 5362);
        assert_eq!(doc.view["Weapons"]["2"]["Weapon"], "Assault Rifle");
        assert_eq!(doc.view["Districts"]["Dust"]["Control"], 40.0);
        assert_eq!(doc.to_bytes().unwrap(), d);
        crate::edit_fuzz::edits_hold(KIND, &d, 30);
    }

    #[test]
    fn the_check_is_the_games_own() {
        assert_eq!(check(&[0; 48]), [0x7A, 0x53, 0x03, 0x4D, 0x19, 0x78, 0x86, 0xEA, 0xEC, 0xCE, 0x72, 0xDE, 0x8E, 0x33, 0xC5, 0x0A]);
    }

    #[test]
    fn the_remaster_keeps_both_checks_right() {
        let mut d = vec![0; SIZE];
        d[3] = 1;
        d[8..31].copy_from_slice(b"Red Faction Guerrilla: ");
        let world = a_world();
        for slot in [2, SLOTS - 1] {
            let at = HEAD + slot * SLOT;
            d[at] = 1;
            d[at + WORLD..at + WORLD + world.len()].copy_from_slice(&world);
        }
        fix_remaster(&mut d, &[]);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Weapons"]["Save 3"]["Ammunition 2"], 120);
        assert_eq!(doc.to_bytes().unwrap(), d);
        // The last slot reaches past the end of the file.
        doc.set("/Player/Save 12/Salvage", 7.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Player"]["Save 12"]["Salvage"], 7);
    }
}
