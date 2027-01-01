//! Final Fantasy Tactics A2: Grimoire of the Rift (DS): the cartridge save.
//!
//! The file starts with two copies of a list that says which of the four places after it holds
//! which slot; the newer good copy counts. Each place has a sum and is scrambled with a running
//! number. The layout is documented by ffta2-tool (izaac).

use super::bytes::{le16_or_0, le32_or_0, put16, put32};
use super::consoles::{choices, tables};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Final Fantasy Tactics A2 save";
const LIST: usize = 0xDC;
const ENTRY: usize = 0x2C;
const FIRST: usize = 2 * LIST;
const PLACE: usize = 0x3408;
const UNITS: usize = 0x80;
const UNIT: usize = 0x11C;
const BAG: usize = 0x1C44;
const BAG_ROOM: usize = 400;
const GIL: usize = 0x2664;
const POINTS: usize = 0x2668;
const TALENTS: usize = 0x266C;
const RACES: [&str; 7] = ["Hume", "Bangaa", "Nu Mou", "Viera", "Moogle", "Gria", "Seeq"];

/// Every byte with a sign, plus how many bytes are left.
fn sum(d: &[u8]) -> u32 {
    let n = d.len() as u32;
    d.iter().skip(4).fold(n * (n + 1) / 2, |s, x| s.wrapping_add_signed(i32::from(*x as i8)))
}

fn good(d: &[u8]) -> bool {
    le32_or_0(d, 0) == sum(d)
}

/// Takes the running number off every byte, or puts it on again.
fn turn(d: &[u8], on: bool) -> Vec<u8> {
    let mut key = d[6];
    let mut out = d.to_vec();
    for x in &mut out[8..] {
        key = key.wrapping_mul(5).wrapping_add(1);
        *x = if on { x.wrapping_add(key) } else { x.wrapping_sub(key) };
    }
    out
}

/// Slots 1 and 2 with where each is, opened.
fn slots(d: &[u8]) -> Vec<(u8, usize, Vec<u8>)> {
    if !matches!(d.len(), 0x10000 | 0x20000 | 0x40000 | 0x80000) {
        return vec![];
    }
    let lists = [&d[..LIST], &d[LIST..FIRST]];
    let count = |l: &[u8]| le32_or_0(l, 4);
    let list = match lists.map(good) {
        [true, true] if count(lists[0]) > count(lists[1]) => lists[0],
        [true, false] => lists[0],
        [_, true] => lists[1],
        _ => return vec![],
    };
    let at = |slot: u8| (0..4).find(|i| list[ENTRY * (i + 1) + 4] != 0 && list[ENTRY * (i + 1) + 5..][..2] == [0, slot]);
    let found = |slot: u8| at(slot).map(|i| FIRST + i * PLACE).map(|at| (slot, at, turn(&d[at..at + PLACE], false)));
    [0, 1].into_iter().filter_map(found).filter(|s| le16_or_0(&s.2, 4) == 2 && good(&s.2)).collect()
}

fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    for ((_, at, _), s) in slots(outer).iter().zip(inner.chunks_exact(PLACE)) {
        let mut s = s.to_vec();
        let new = sum(&s);
        put32(&mut s, 0, new);
        out[*at..at + PLACE].copy_from_slice(&turn(&s, true));
    }
    out
}

fn tab(item: u64) -> &'static str {
    match item {
        ..=0x11F => "Weapons",
        0x120..=0x134 => "Shields",
        0x135..=0x14F => "Helmets",
        0x150..=0x174 => "Armor",
        _ => "Accessories",
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let slots = slots(d);
    if slots.is_empty() {
        return None;
    }
    let inner = slots.iter().flat_map(|s| &s.2).copied().collect::<Vec<_>>();
    let list = |name: &str| choices(&tables().lists[name]);
    let (items, jobs) = (list("ffta2.item"), list("ffta2.job"));
    let mut b = Builder::new(&inner);
    b.inside(d, put_back);
    for (i, (slot, ..)) in slots.iter().enumerate() {
        let (start, slot) = (i * PLACE, format!("Slot {}", slot + 1));
        b.ranged(&["Status", "Gil", &slot], start + GIL, Kind::U32, 0, 99_999_999);
        b.ranged(&["Status", "Clan points", &slot], start + POINTS, Kind::U16, 0, 9999);
        for (i, talent) in [tx("Negotiation"), tx("Aptitude"), tx("Teamwork"), tx("Adaptability")].iter().enumerate() {
            b.ranged(&["Status", talent, &slot], start + TALENTS + i, Kind::U8, 0, 99);
        }
        for u in 0..24 {
            let at = start + UNITS + u * UNIT;
            let (job, race) = (inner[at + 0xE], usize::from(inner[at + 0xF]));
            let Some(race) = race.checked_sub(1).and_then(|r| RACES.get(r)).filter(|_| job != 0) else { continue };
            let name = match jobs.iter().find(|j| j.1 == u64::from(job)) {
                Some(j) => format!("{slot}, {}. {race}, {}", u + 1, j.0),
                None => format!("{slot}, {}. {race}", u + 1),
            };
            b.ranged(&["Clan", &name, "Level"], at + 0x22, Kind::U8, 1, 99);
            b.ranged(&["Clan", &name, "EXP"], at + 0x23, Kind::U8, 0, 99);
            for (stat, off) in [("HP", 0x3E), ("MP", 0x42), ("Attack", 0x44), ("Defense", 0x46), ("Magick", 0x48), ("Resistance", 0x4A)] {
                b.ranged(&["Clan", &name, stat], at + off, Kind::U16, 1, 999);
            }
            // HP is full between battles.
            if le16_or_0(&inner, at + 0x3C) == le16_or_0(&inner, at + 0x3E) {
                b.mirror(&["Clan", &name, "HP"], at + 0x3C);
            }
        }
        let bag: Vec<&[u8]> = inner[start + BAG..][..BAG_ROOM * 4].chunks_exact(4).collect();
        for (name, id) in &items {
            let (worn, n) = bag.iter().find(|e| u64::from(le16_or_0(e, 0)) == *id).map_or((0, 0), |e| (i64::from(e[2]), i64::from(e[3])));
            b.count(&[tab(*id), name, &slot], n, worn.min(n), n.max(99), format!("{}:{id}", start + BAG));
        }
    }
    Some(b.finish_with(KIND, Checksum::None, Some(apply)).with_note(tx("Close the emulator first.")))
}

fn apply(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, v) in chosen {
        let (bag, id) = tag.split_once(':').ok_or(problem!(Lost, "this place is unknown"))?;
        let number = |x: &str| x.parse::<usize>().map_err(|_| problem!(Whole));
        let (bag, id, n) = (number(bag)?, number(id)? as u16, number(v)? as u8);
        let place = |is: &dyn Fn(&[u8]) -> bool| (0..BAG_ROOM).map(|i| bag + i * 4).find(|&at| is(&d[at..at + 4]));
        if let Some(at) = place(&|e| le16_or_0(e, 0) == id) {
            d[at + 3] = n;
        } else if n > 0 {
            let at = place(&|e| e == [0; 4]).ok_or(problem!(NoRoom, "the bag has no room for this"))?;
            put16(d, at, id);
            d[at + 3] = n;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Slot 1 in the third place, by the newer list, and slot 2 in the first.
    fn sample() -> Vec<u8> {
        let mut d = vec![0xFF; 0x40000];
        for (copy, count, place) in [(0, 7, 2), (1, 6, 1)] {
            let l = &mut d[copy * LIST..][..LIST];
            l.fill(0);
            put32(l, 4, count);
            for i in 0..4 {
                let slot = if i == place { 0 } else { u8::from(i == 0) };
                let free = u8::from(i != 0 && i != place);
                l[ENTRY * (i + 1) + 4..][..3].copy_from_slice(&[1, free, slot]);
            }
            let new = sum(l);
            put32(l, 0, new);
        }
        for i in 0..4 {
            let mut s = vec![0; PLACE];
            (s[4], s[6]) = (2, 40 + i as u8);
            put32(&mut s, GIL, 1000 * (i as u32 + 1));
            for (u, job, race) in [(0, 1, 1), (1, 144, 1), (23, 0x2B, 4)] {
                let p = &mut s[UNITS + u * UNIT..][..UNIT];
                (p[0xE], p[0xF], p[0x22]) = (job, race, 9);
                for at in (0x3C..0x4C).step_by(2) {
                    put16(p, at, 90);
                }
            }
            for (i, e) in [[1, 0, 2, 3], [0x8D, 1, 0, 10]].iter().enumerate() {
                s[BAG + i * 4..][..4].copy_from_slice(e);
            }
            let new = sum(&s);
            put32(&mut s, 0, new);
            d[FIRST + i * PLACE..][..PLACE].copy_from_slice(&turn(&s, true));
        }
        d
    }

    #[test]
    fn the_newest_save_of_a_slot_changes() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((doc.view["Status"]["Gil"]["Slot 1"].as_u64(), doc.view["Status"]["Gil"]["Slot 2"].as_u64()), (Some(3000), Some(1000)));
        let sniper = "/Clan/Slot 1, 24. Viera, Sniper";
        doc.set("/Status/Gil/Slot 1", 99.into()).unwrap();
        doc.set(&format!("{sniper}/HP"), 500.into()).unwrap();
        doc.set("/Weapons/Jack Knife/Slot 1", 99.into()).unwrap();
        // Two are worn.
        assert!(doc.set("/Weapons/Dagger/Slot 1", 1.into()).is_err());
        let out = doc.to_bytes().unwrap();
        let at = FIRST + 2 * PLACE;
        assert!(out[..at] == d[..at] && out[at + PLACE..] == d[at + PLACE..]);
        let again = parse(&out).unwrap();
        assert_eq!(again.view["Weapons"]["Jack Knife"]["Slot 1"], 99);
        assert_eq!(again.view["Accessories"]["Mind Cuffs"]["Slot 1"], 10);
        assert_eq!(again.view.pointer(sniper).unwrap()["HP"], 500);
        assert!(again.view["Clan"].get("Slot 1, 2. Hume").is_some());
        let s = turn(&out[at..at + PLACE], false);
        assert_eq!((le16_or_0(&s, UNITS + 23 * UNIT + 0x3C), &s[BAG + 8..BAG + 12]), (500, &[2, 0, 0, 99][..]));
    }

    #[test]
    fn a_wrong_sum_or_a_short_file_is_not_opened() {
        let mut d = sample();
        d[FIRST + 2 * PLACE + 40] ^= 1;
        assert!(parse(&d).unwrap().view["Status"]["Gil"].get("Slot 1").is_none());
        assert!(parse(&d[1..]).is_none());
        d[20] ^= 1;
        d[LIST + 20] ^= 1;
        assert!(parse(&d).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("ffta2", &sample(), 10);
    }
}
