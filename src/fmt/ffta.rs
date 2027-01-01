//! Final Fantasy Tactics Advance (Game Boy Advance): the 64 KB of the cartridge.
//!
//! The game moves its saves around in 16 blocks of 4 KB. A save is four of them, listed in the
//! first, with a count that goes up each time, the slot it belongs to and a CRC-32. Here the
//! newest save of each slot is put together in the right order, one behind the other.
//! The layout is documented by ffta-tool (izaac).

use super::bytes::{le16_or_0, le32_or_0, put16, put32};
use super::consoles::{choices, tables};
use super::crc32;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Final Fantasy Tactics Advance save";
const BLOCK: usize = 0x1000;
const SAVE: usize = 4 * BLOCK;
/// What the checksum covers.
const COVERED: usize = 0x2FC4;
const UNITS: usize = 0x80;
const UNIT: usize = 0x108;
const LEARNED: usize = 0x41;
const BAG: usize = 0x1940;
const BAG_ROOM: usize = 375;
const GIL: usize = 0x1F64;

/// People who aren't recruits, by the byte that marks them.
const PEOPLE: [(u8, &str); 7] = [(2, "Marche"), (4, "Shara"), (8, "Montblanc"), (9, "Nu mou"), (10, "Nu mou"), (12, "Ritz"), (94, "Cid")];
/// The first job of each race, and how many abilities the race can learn.
const RACES: [(u8, &str, usize); 5] = [(1, "Human", 140), (13, "Bangaa", 76), (20, "Nu mou", 94), (28, "Viera", 84), (36, "Moogle", 87)];
const JOBS: usize = 43;

fn sum(save: &[u8]) -> u32 {
    let mut s = save[..COVERED].to_vec();
    s[12..16].fill(0);
    s[18..23].fill(0);
    crc32(&s)
}

/// The blocks of the newest good save of both slots.
fn saves(d: &[u8]) -> Vec<(u8, [usize; 4])> {
    let mut found: Vec<(u8, u32, [usize; 4])> = vec![];
    if d.len() != 16 * BLOCK && d.len() != 32 * BLOCK {
        return vec![];
    }
    for at in (0..16).map(|i| i * BLOCK).filter(|&at| d[at..].starts_with(b"FFTEX000")) {
        let (count, slot) = (le32_or_0(d, at + 8), d[at + 16]);
        let blocks: [usize; 4] = std::array::from_fn(|i| usize::from(d[at + 18 + i]));
        let twice = (1..4).any(|i| blocks[..i].contains(&blocks[i]));
        if slot > 1 || blocks[0] * BLOCK != at || twice || blocks.iter().any(|b| *b > 15) || sum(&together(d, &blocks)) != le32_or_0(d, at + 12) {
            continue;
        }
        match found.iter_mut().find(|f| f.0 == slot) {
            Some(f) if f.1 < count => *f = (slot, count, blocks),
            Some(_) => {}
            None => found.push((slot, count, blocks)),
        }
    }
    found.sort();
    found.into_iter().map(|f| (f.0, f.2)).collect()
}

fn together(d: &[u8], blocks: &[usize; 4]) -> Vec<u8> {
    blocks.iter().flat_map(|b| &d[b * BLOCK..(b + 1) * BLOCK]).copied().collect()
}

fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    for ((_, blocks), save) in saves(outer).iter().zip(inner.chunks_exact(SAVE)) {
        let mut save = save.to_vec();
        let new = sum(&save);
        put32(&mut save, 12, new);
        for (b, part) in blocks.iter().zip(save.chunks_exact(BLOCK)) {
            out[b * BLOCK..(b + 1) * BLOCK].copy_from_slice(part);
        }
    }
    out
}

fn list(name: &str) -> Vec<(String, u64)> {
    choices(&tables().lists[name])
}

fn items() -> &'static [(String, u64)] {
    static ITEMS: OnceLock<Vec<(String, u64)>> = OnceLock::new();
    ITEMS.get_or_init(|| list("ffta.item"))
}

fn tab(item: u64) -> &'static str {
    match item {
        ..=0xFC => "Weapons",
        0xFD..=0x108 => "Shields",
        0x109..=0x11F => "Helmets",
        0x120..=0x152 => "Armor",
        0x153..=0x169 => "Accessories",
        _ => "Items",
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let saves = saves(d);
    if saves.is_empty() {
        return None;
    }
    let inner = saves.iter().map(|s| together(d, &s.1)).collect::<Vec<_>>().concat();
    let mut b = Builder::new(&inner);
    b.inside(d, put_back);
    let jobs = list("ffta.job");
    for (i, (slot, _)) in saves.iter().enumerate() {
        let (start, slot) = (i * SAVE, format!("Slot {}", slot + 1));
        let gil = i64::from(le32_or_0(&inner, start + GIL));
        b.ranged(&["Status", "Gil", &slot], start + GIL, Kind::U32, 0, gil.max(99_999_999));
        for u in 0..24 {
            let at = start + UNITS + u * UNIT;
            let (who, job, level) = (inner[at + 4], inner[at + 7], i64::from(inner[at + 9]));
            if level == 0 {
                continue;
            }
            let race = RACES.iter().rev().find(|r| (r.0..JOBS as u8 + 1).contains(&job));
            let title = match (PEOPLE.iter().find(|p| p.0 == who), race, jobs.iter().find(|j| j.1 == u64::from(job))) {
                (Some(p), ..) => p.1.to_string(),
                (_, Some(r), Some(j)) => format!("{}, {}", r.1, j.0),
                _ => "Guest".to_string(),
            };
            let name = format!("{slot}, {}. {title}", u + 1);
            b.ranged(&["Clan", &name, "Level"], at + 9, Kind::U8, 1, level.max(50));
            let xp = i64::from(inner[at + 10]);
            b.ranged(&["Clan", &name, "EXP"], at + 10, Kind::U8, 0, xp.max(99));
            for (stat, off) in [("HP", 0x1A), ("MP", 0x1E), ("Weapon Attack", 0x20), ("Weapon Defense", 0x22), ("Magic Power", 0x24), ("Magic Resistance", 0x26)] {
                let now = i64::from(le16_or_0(&inner, at + off));
                b.ranged(&["Clan", &name, stat], at + off, Kind::U16, now.min(1), now.max(999));
                // HP and MP are full between battles.
                if off < 0x20 && le16_or_0(&inner, at + off - 2) as i64 == now {
                    b.mirror(&["Clan", &name, stat], at + off - 2);
                }
            }
            if let Some(r) = race.filter(|_| usize::from(job) <= JOBS) {
                let all = at + LEARNED..at + LEARNED + r.2;
                if inner[all.clone()].iter().all(|a| a & 0x80 != 0) {
                    b.info(&["Clan", &name, "All abilities"], true);
                } else {
                    b.choose_at(&["Clan", &name, "All abilities"], false, format!("learn:{}:{}", all.start, all.end));
                }
            }
        }
        let bag: Vec<(u64, u8, u8)> = inner[start + BAG..][..BAG_ROOM * 4].chunks_exact(4).map(|e| (u64::from(le16_or_0(e, 0)), e[2], e[3])).collect();
        for (name, id) in items() {
            let (n, worn) = bag.iter().find(|e| e.0 == *id).map_or((0, 0), |e| (i64::from(e.1), i64::from(e.2)));
            b.count(&[tab(*id), name, &slot], n, worn.min(n), n.max(99), format!("item:{}:{id}", start + BAG));
        }
    }
    Some(b.finish_with(KIND, Checksum::None, Some(apply)).with_note(tx("Close the emulator first.")))
}

fn apply(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, v) in chosen {
        let mut parts = tag.split(':');
        let kind = parts.next();
        let mut number = || parts.next().and_then(|p| p.parse::<usize>().ok()).ok_or(problem!(Lost, "this place is unknown"));
        let (first, second) = (number()?, number()?);
        if kind == Some("learn") {
            // The high bit is "learned"; the rest is progress the game keeps for itself.
            for a in d[first..second].iter_mut().filter(|a| v == "true" && **a & 0x80 == 0) {
                *a = 0xE4;
            }
            continue;
        }
        let n: u8 = v.parse().map_err(|_| problem!(Whole))?;
        let id = second as u16;
        let place = |id: u16| (0..BAG_ROOM).map(|i| first + i * 4).find(|&at| le16_or_0(d, at) == id);
        if let Some(at) = place(id) {
            d[at + 2] = n;
        } else if n > 0 {
            let at = place(0).ok_or(problem!(NoRoom, "the bag has no room for this"))?;
            put16(d, at, id);
            d[at + 2] = n;
            d[at + 3] = 0;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0xFF; 16 * BLOCK];
        for (slot, count, blocks) in [(0u8, 7u32, [5usize, 2, 9, 1]), (0, 6, [8, 7, 6, 4]), (1, 3, [15, 14, 13, 12])] {
            let mut s = vec![0; SAVE];
            s[..8].copy_from_slice(b"FFTEX000");
            put32(&mut s, 8, count);
            s[16] = slot;
            for (i, b) in blocks.iter().enumerate() {
                s[18 + i] = *b as u8;
            }
            put32(&mut s, GIL, 1500 * count);
            // The sixteenth unit goes over the end of a block.
            for (u, who, job) in [(0, 2, 2), (15, 1, 30), (16, 94, 115)] {
                let at = UNITS + u * UNIT;
                (s[at + 4], s[at + 7], s[at + 9]) = (who, job, 9);
                for stat in 0..8 {
                    put16(&mut s, at + 0x18 + stat * 2, 90 + stat as u16 / 2);
                }
            }
            for (i, e) in [[1, 0, 3, 2], [0x6A, 1, 10, 0]].iter().enumerate() {
                s[BAG + i * 4..][..4].copy_from_slice(e);
            }
            let check = sum(&s);
            put32(&mut s, 12, check);
            for (b, part) in blocks.iter().zip(s.chunks_exact(BLOCK)) {
                d[b * BLOCK..(b + 1) * BLOCK].copy_from_slice(part);
            }
        }
        d
    }

    #[test]
    fn the_newest_save_of_a_slot_changes() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert!(doc.to_bytes().unwrap() == d);
        assert_eq!(doc.view["Status"]["Gil"]["Slot 1"], 10_500);
        let red_mage = "/Clan/Slot 1, 16. Viera, Red Mage";
        doc.set("/Status/Gil/Slot 1", 99.into()).unwrap();
        doc.set(&format!("{red_mage}/HP"), 500.into()).unwrap();
        doc.set(&format!("{red_mage}/All abilities"), true.into()).unwrap();
        doc.set("/Items/Elixir/Slot 1", 99.into()).unwrap();
        doc.set("/Items/Potion/Slot 1", 0.into()).unwrap();
        // Two are worn.
        assert!(doc.set("/Weapons/Shortsword/Slot 1", 1.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(out[8 * BLOCK..9 * BLOCK] == d[8 * BLOCK..9 * BLOCK] && out[12 * BLOCK..] == d[12 * BLOCK..]);
        let again = parse(&out).unwrap();
        assert_eq!(again.view["Items"]["Elixir"]["Slot 1"], 99);
        assert_eq!(again.view["Items"]["Potion"]["Slot 1"], 0);
        assert_eq!(again.view["Items"]["Potion"]["Slot 2"], 10);
        let unit = again.view.pointer(red_mage).unwrap();
        assert_eq!((unit["HP"].as_u64(), unit["All abilities"].as_bool()), (Some(500), Some(true)));
        let whole = together(&out, &[5, 2, 9, 1]);
        assert_eq!(le16_or_0(&whole, UNITS + 15 * UNIT + 0x18), 500);
    }

    #[test]
    fn a_wrong_sum_or_a_short_file_is_not_opened() {
        let mut d = sample();
        for block in [5, 8, 15] {
            d[block * BLOCK + 40] ^= 1;
        }
        assert!(parse(&d).is_none());
        assert!(parse(&sample()[..0x8000]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("ffta", &sample(), 10);
    }
}
