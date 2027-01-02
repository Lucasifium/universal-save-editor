//! Metroid Prime (GameCube): three slots of single bits. Health is a number with decimals, every
//! item is how many there are and how many there can be, each just as wide as its highest number.
//! The European disc keeps all of it twice. For editing, the numbers are laid out behind the save
//! as whole ones and packed into their bits again.

use super::bytes::{be32_or_0, le32_or_0};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Metroid Prime save";

/// The memory card's own entry stands in front of the save.
const ENTRY: usize = 0x40;
/// How long a part with a check of its own is.
const PART: usize = 0x2000;

/// The items in their order in the save, with the most of each. Those with no name are left alone.
const ITEMS: [(&str, u32); 41] = [
    ("", 1), ("Ice Beam", 1), ("Wave Beam", 1), ("Plasma Beam", 1), ("Missiles", 250), ("Scan Visor", 1), ("Morph Ball Bomb", 1), ("Power Bombs", 8), ("Flamethrower", 1), ("Thermal Visor", 1),
    ("Charge Beam", 1), ("Super Missile", 1), ("Grapple Beam", 1), ("X-Ray Visor", 1), ("Ice Spreader", 1), ("Space Jump Boots", 1), ("Morph Ball", 1), ("", 1), ("Boost Ball", 1), ("Spider Ball", 1),
    ("", 1), ("Gravity Suit", 1), ("Varia Suit", 1), ("Phazon Suit", 1), ("Energy Tanks", 14), ("", 1), ("", 0), ("", 1), ("Wavebuster", 1), ("Artifact of Truth", 1),
    ("Artifact of Strength", 1), ("Artifact of Elder", 1), ("Artifact of Wild", 1), ("Artifact of Lifegiver", 1), ("Artifact of Warrior", 1), ("Artifact of Chozo", 1), ("Artifact of Nature", 1), ("Artifact of Sun", 1), ("Artifact of World", 1), ("Artifact of Spirit", 1),
    ("Artifact of Newborn", 1),
];
/// Found, these count one as well; of the others only the room for them is there.
const COUNTED: [&str; 2] = ["Charge Beam", "Space Jump Boots"];

/// Where the numbers of a slot are: a bit, a width, and the one that follows it for an item.
struct Slot {
    hard: usize,
    health: usize,
    /// For every item where its two numbers are, and how wide each is.
    items: Vec<(usize, usize)>,
}

fn bits(d: &[u8], at: usize, width: usize) -> u32 {
    (at..at + width).fold(0, |n, i| n << 1 | u32::from(d[i / 8] >> (7 - i % 8) & 1))
}

fn put_bits(d: &mut [u8], at: usize, width: usize, v: u32) {
    for i in 0..width {
        let (byte, bit) = ((at + i) / 8, 7 - (at + i) % 8);
        d[byte] = d[byte] & !(1 << bit) | ((v >> (width - 1 - i) & 1) as u8) << bit;
    }
}

/// Where the parts with the slots are, the first of them, and how far the next slot is.
fn layout(d: &[u8]) -> Option<(Vec<usize>, usize, usize)> {
    if !d.starts_with(b"GM8") {
        return None;
    }
    match d.len() {
        0x2040 => Some((vec![ENTRY], 0x14F9, 0x3AC)),
        0x6040 => Some((vec![ENTRY + PART, ENTRY + 2 * PART], 0x81, 0xA7F)),
        _ => None,
    }
}

fn sum(d: &[u8], part: usize) -> u32 {
    !super::crc32(&d[part + 4..part + PART])
}

/// The slots in use of the copy with more time played, and where that is. The other can be one
/// save behind, or one ahead where a slot was started over.
fn slots(d: &[u8]) -> Option<(usize, Vec<(usize, Slot)>)> {
    let (parts, first, stride) = layout(d)?;
    let time = |part: usize| (0..3).map(|i| f64::from_bits((bits_64(d, slot_at(part, first, stride, i) + 0x84 * 8 + 34)) & (u64::MAX >> 1))).filter(|t| t.is_finite()).sum::<f64>();
    let good = parts.into_iter().filter(|p| be32_or_0(d, *p) == sum(d, *p));
    let part = good.fold(None, |best: Option<usize>, p| Some(best.filter(|b| time(*b) >= time(p)).unwrap_or(p)))?;
    Some((part, slots_of(d, part, first, stride)))
}

fn slots_of(d: &[u8], part: usize, first: usize, stride: usize) -> Vec<(usize, Slot)> {
    let slots = (0..3).filter_map(|i| {
        // 128 bytes and a number, two switches, the world, the time played and two numbers more.
        let at = slot_at(part, first, stride, i) + 0x84 * 8;
        let health = at + 2 + 32 + 64 + 32;
        let mut next = health + 32 + 6;
        let items = ITEMS.iter().map(|(_, most)| {
            let width = (32 - most.leading_zeros()) as usize;
            next += 2 * width;
            (next - 2 * width, width)
        });
        let slot = Slot { hard: at, health, items: items.collect() };
        // Samus always has the Power Beam and some health.
        let played = f32::from_bits(bits(d, health, 32));
        (played > 0.0 && played < 2000.0 && bits(d, slot.items[0].0 + 1, 1) == 1).then_some((i, slot))
    });
    slots.collect()
}

fn slot_at(part: usize, first: usize, stride: usize, i: usize) -> usize {
    (part + first + i * stride) * 8
}

fn bits_64(d: &[u8], at: usize) -> u64 {
    u64::from(bits(d, at, 32)) << 32 | u64::from(bits(d, at + 32, 32))
}

/// The numbers of a slot in the order they are laid out: hard mode, health, then each item's two.
fn numbers(d: &[u8], s: &Slot) -> Vec<u32> {
    let mut n = vec![bits(d, s.hard, 1), f32::from_bits(bits(d, s.health, 32)) as u32];
    n.extend(s.items.iter().flat_map(|(at, w)| [bits(d, *at, *w), bits(d, at + w, *w)]));
    n
}

/// How many numbers a slot has.
const NUMBERS: usize = 2 + 2 * ITEMS.len();

/// Writes what was changed into both copies, so neither has to give way to the other.
fn put_back(original: &[u8], wide: &[u8]) -> Vec<u8> {
    let mut d = original.to_vec();
    let (Some((_, slots)), Some((parts, first, stride))) = (slots(original), layout(original)) else { return d };
    for part in parts.into_iter().filter(|p| be32_or_0(original, *p) == sum(original, *p)) {
        let copies = slots_of(original, part, first, stride);
        for (n, (i, shown)) in slots.iter().enumerate() {
            let Some((_, copy)) = copies.iter().find(|c| c.0 == *i) else { continue };
            let had = numbers(original, shown);
            let new: Vec<u32> = (0..NUMBERS).map(|i| le32_or_0(wide, original.len() + (n * NUMBERS + i) * 4)).collect();
            put_slot(&mut d, copy, &had, &new);
        }
        let sum = sum(&d, part);
        d[part..part + 4].copy_from_slice(&sum.to_be_bytes());
    }
    d
}

fn put_slot(d: &mut [u8], s: &Slot, had: &[u32], new: &[u32]) {
    if had[0] != new[0] {
        put_bits(d, s.hard, 1, new[0]);
    }
    if had[1] != new[1] {
        put_bits(d, s.health, 32, (new[1] as f32).to_bits());
    }
    for (i, (at, width)) in s.items.iter().enumerate() {
        let (name, most) = ITEMS[i];
        let [mut have, room] = [new[2 + 2 * i], new[3 + 2 * i]];
        if room == had[3 + 2 * i] && have == had[2 + 2 * i] {
            continue;
        }
        if most == 1 {
            have = room & u32::from(COUNTED.contains(&name) || name.starts_with("Artifact"));
        } else if name == "Energy Tanks" {
            have = room;
        }
        put_bits(d, *at, *width, have);
        put_bits(d, at + width, *width, room);
    }
}

pub fn looks(d: &[u8]) -> bool {
    slots(d).is_some_and(|s| !s.1.is_empty())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (_, slots) = slots(d).filter(|s| !s.1.is_empty()).ok_or(problem!(Missing, "no slot of Metroid Prime in use"))?;
    let mut wide = d.to_vec();
    for (_, s) in &slots {
        wide.extend(numbers(d, s).iter().flat_map(|n| n.to_le_bytes()));
    }
    let mut b = Builder::new(&wide);
    for (n, (i, _)) in slots.iter().enumerate() {
        let slot = format!("Slot {}", i + 1);
        let at = |number: usize| d.len() + (n * NUMBERS + number) * 4;
        let mut number = |name: &str, i: usize, lo: i64, hi: i64| {
            // One save can carry a little more than the game gives.
            let hi = hi.max(i64::from(le32_or_0(&wide, at(i))));
            b.ranged(&["Status", name, &slot], at(i), Kind::U32, lo, hi);
        };
        number("Health", 1, 1, 1499);
        for (i, (name, most)) in ITEMS.iter().enumerate().filter(|(_, item)| item.1 > 1) {
            if *name != "Energy Tanks" {
                number(name, 2 + 2 * i, 0, i64::from(*most));
                number(&format!("{name}: most"), 3 + 2 * i, 0, i64::from(*most));
            } else {
                number(name, 3 + 2 * i, 0, i64::from(*most));
            }
        }
        b.tick(&["Status", "Hard mode", &slot], at(0), Kind::U32, 0);
        for (i, (name, _)) in ITEMS.iter().enumerate().filter(|(_, item)| item.1 == 1 && !item.0.is_empty()) {
            b.tick(&[if name.starts_with("Artifact") { "Artifacts" } else { "Equipment" }, name, &slot], at(3 + 2 * i), Kind::U32, 0);
        }
    }
    b.inside(d, put_back);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(double: bool) -> Vec<u8> {
        let mut d = vec![0; if double { 0x6040 } else { 0x2040 }];
        d[..6].copy_from_slice(b"GM8E01");
        let (parts, first, stride) = layout(&d).unwrap();
        for (n, part) in parts.iter().enumerate() {
            for i in 0..2 {
                let at = slot_at(*part, first, stride, i) + 0x84 * 8;
                let time = (3600.0 + n as f64 * 60.0).to_bits();
                put_bits(&mut d, at + 34, 32, (time >> 32) as u32);
                put_bits(&mut d, at + 66, 32, time as u32);
                put_bits(&mut d, at + 130, 32, (99f32 + 100.0 * n as f32).to_bits());
                put_bits(&mut d, at + 130 + 38, 2, 1);
                // Five missiles of thirty.
                put_bits(&mut d, at + 130 + 38 + 8, 16, 5 << 8 | 30);
            }
            let sum = sum(&d, *part);
            d[*part..part + 4].copy_from_slice(&sum.to_be_bytes());
        }
        d
    }

    #[test]
    fn reads_and_packs_the_bits() {
        for double in [false, true] {
            let d = sample(double);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let show = |v: &serde_json::Value, p: &str| v.pointer(p).cloned();
            assert_eq!(show(&doc.view, "/Status/Health/Slot 1"), Some(if double { 199 } else { 99 }.into()));
            assert_eq!(show(&doc.view, "/Status/Missiles/Slot 2"), Some(5.into()));
            assert_eq!(show(&doc.view, "/Status/Missiles: most/Slot 2"), Some(30.into()));
            doc.set("/Equipment/Charge Beam/Slot 2", true.into()).unwrap();
            doc.set("/Status/Missiles/Slot 2", 250.into()).unwrap();
            let new = doc.to_bytes().unwrap();
            assert_eq!(parse(&new).unwrap().view, doc.view);
            if double {
                // Both copies have the edit, and keep what was different before.
                for part in [ENTRY + PART, ENTRY + 2 * PART] {
                    assert_eq!(be32_or_0(&new, part), sum(&new, part));
                    let (_, first, stride) = layout(&new).unwrap();
                    let numbers = |d: &[u8]| numbers(d, &slots_of(d, part, first, stride)[0].1);
                    assert_eq!(numbers(&new)[1], numbers(&d)[1]);
                    assert_eq!(super::numbers(&new, &slots_of(&new, part, first, stride)[1].1)[2 + 2 * 4], 250);
                }
            }
            let (_, slots) = slots(&new).unwrap();
            assert_eq!(bits(&new, slots[1].1.items[10].0, 2), 3);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("metroid prime", &sample(false), 30);
        crate::edit_fuzz::edits_hold("metroid prime pal", &sample(true), 30);
    }
}
