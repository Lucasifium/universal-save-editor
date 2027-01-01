//! Metal Gear Solid 2: Sons of Liberty and Substance, and Metal Gear Solid 3: Snake Eater and
//! Subsistence, on the PlayStation 2, and the PC release of the third game in the Master Collection.
//!
//! Both files are mixed byte by byte with a text key and the byte before. In the second game the
//! values below that are hidden once more, under a stream that starts at a number in the file, and
//! two parts of the file share a CRC-32 of their own. The name of each file holds the CRC-32 of the
//! whole save, so an edited save keeps the CRC it had: four bytes the game leaves unused make up
//! the difference.
//!
//! The keys and the places of the statistics follow MGS-Master-Collection-Save-Decrypter (MIT; see
//! THIRD_PARTY_NOTICES.md). The order of weapons and items is the one the published cheat codes for
//! both games give. How many of each can be carried stands in the save itself.

use super::bytes::{le16, le32, put32};
use super::fields::{Builder, Checksum, Kind};
use super::{crc32, crc32_raw};
use crate::apollo::hash::mgs2 as signed_crc;
use crate::tree::TreeDoc;

pub const KIND_2: &str = "Metal Gear Solid 2 (PlayStation 2) save";
pub const KIND_3: &str = "Metal Gear Solid 3 (PlayStation 2) save";
pub const KIND_3_PC: &str = "Metal Gear Solid 3 (Master Collection) save";
/// How long a save of the third game is in the Master Collection.
const PC: usize = 19_068;
const KEY_2: &[u8] = b"2MetalOfSolidSonsLibertyGear";
const KEY_3: &[u8] = b"3MetalSolidSnakeEaterGear";

/// The value a weapon that isn't carried has.
const NOT_CARRIED: u16 = 0xFFFF;

fn unmix(d: &[u8], key: &[u8]) -> Vec<u8> {
    let before = std::iter::once(&0).chain(d);
    d.iter().zip(before).enumerate().map(|(i, (c, b))| c.wrapping_sub(*b).wrapping_sub(key[i % key.len()])).collect()
}

fn mix(d: &[u8], key: &[u8]) -> Vec<u8> {
    let mut last = 0u8;
    let step = |(i, b): (usize, &u8)| {
        last = b.wrapping_add(last).wrapping_add(key[i % key.len()]);
        last
    };
    d.iter().enumerate().map(step).collect()
}

/// Sets the four bytes at `at` so that the CRC-32 of the whole becomes `want`.
fn keep_crc(d: &mut [u8], at: usize, want: u32) {
    d[at..at + 4].fill(0);
    let mut miss = crc32(d) ^ want;
    let after = vec![0; d.len() - at - 4];
    // What each bit of the four bytes changes, reduced to rows with a leading bit of their own.
    let mut rows = [(0u32, 0u32); 32];
    for bit in 0..32 {
        let mut set = 1u32 << bit;
        let mut row = crc32_raw(crc32_raw(0, &set.to_le_bytes()), &after);
        while row != 0 {
            let lead = row.ilog2() as usize;
            if rows[lead].0 == 0 {
                rows[lead] = (row, set);
                break;
            }
            row ^= rows[lead].0;
            set ^= rows[lead].1;
        }
    }
    let mut chosen = 0;
    while miss != 0 {
        let (row, set) = rows[miss.ilog2() as usize];
        if row == 0 {
            return;
        }
        miss ^= row;
        chosen ^= set;
    }
    put32(d, at, chosen);
}

/// The second game's stream: a register of 32 bits that shifts in the parity of fourteen of them.
const TAPS: u32 = 0x8260_8EDB;

struct Stream(u32);

impl Stream {
    fn next(&mut self) -> u8 {
        self.0 = self.0 << 1 | (self.0 & TAPS).count_ones() & 1;
        self.0 as u8
    }

    fn take_off(&mut self, d: &[u8]) -> Vec<u8> {
        unmix(d, &[0]).iter().map(|c| c.wrapping_sub(self.next())).collect()
    }

    fn put_on(&mut self, d: &[u8]) -> Vec<u8> {
        mix(&d.iter().map(|b| b.wrapping_add(self.next())).collect::<Vec<_>>(), &[0])
    }
}

/// A save of the second game: the build number, then all this mixed with the key.
struct Second {
    body: Vec<u8>,
    /// How long the first part is, by game: Sons of Liberty or Substance.
    first: usize,
}

/// Between the first and the second part: a constant, the start of the stream and the CRC.
const BETWEEN: usize = 14;
/// The last part holds the pictures of the save list. Its two lengths come first.
const LAST: usize = 0x4000;

impl Second {
    fn open(d: &[u8]) -> Option<Self> {
        let first = match d.len() {
            28_066 => 0x1590,
            29_098 => 0x1598,
            _ => return None,
        };
        Some(Second { body: unmix(&d[4..], KEY_2), first })
    }

    fn parts(&self) -> [std::ops::Range<usize>; 3] {
        let last = self.body.len() - LAST;
        [0..self.first, self.first + BETWEEN..last, last..self.body.len()]
    }

    /// The values, and where the stream is after them.
    fn values(&self) -> (Vec<u8>, Stream) {
        let [a, b, _] = self.parts();
        let mut s = Stream(le32(&self.body, self.first + 6));
        let mut out = s.take_off(&self.body[a]);
        out.extend(s.take_off(&self.body[b]));
        (out, s)
    }

    fn sum(&self, values: &[u8]) -> u32 {
        signed_crc(&values[..self.first]) ^ signed_crc(&values[self.first..])
    }

    /// The end of the last part isn't used, which leaves room to make the CRC up.
    fn has_room(&self, mut s: Stream) -> bool {
        let [.., last] = self.parts();
        let head = s.take_off(&self.body[last.start..last.start + 8]);
        le32(&head, 0).saturating_add(le32(&head, 4)) <= LAST as u32 - 12
    }
}

/// The values of a save of the second game, and how long the first part is.
fn second(d: &[u8]) -> Option<(Vec<u8>, usize)> {
    let save = Second::open(d)?;
    let (values, s) = save.values();
    (le32(&save.body, save.first + 10) == save.sum(&values) && save.has_room(s)).then_some((values, save.first))
}

fn put_second(file: &[u8], values: &[u8]) -> Vec<u8> {
    let Some(mut save) = Second::open(file).filter(|s| s.values().0.len() == values.len()) else { return vec![] };
    if save.values().0 == values {
        return file.to_vec();
    }
    let crc = crc32(&save.body);
    let sum = save.sum(values);
    let [a, b, _] = save.parts();
    let mut s = Stream(le32(&save.body, save.first + 6));
    let (first, second) = values.split_at(save.first);
    save.body[a].copy_from_slice(&s.put_on(first));
    save.body[b].copy_from_slice(&s.put_on(second));
    put32(&mut save.body, save.first + 10, sum);
    let end = save.body.len() - 4;
    keep_crc(&mut save.body, end, crc);
    [&file[..4], &mix(&save.body, KEY_2)].concat()
}

/// The stage is a text of 16 bytes; what follows its end isn't used.
const STAGE: usize = 0x14;
const STAGE_REST: usize = 0x20;

fn third(d: &[u8]) -> Option<Vec<u8>> {
    if !matches!(d.len(), 18_756 | 18_812 | PC) {
        return None;
    }
    let v = unmix(d, KEY_3);
    let n = v[STAGE..STAGE_REST].iter().position(|b| *b == 0)?;
    let stage = v[STAGE..STAGE + n].iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_');
    (n >= 4 && stage && most_3(&v, 0) > 0 && most_3(&v, 9) > 0).then_some(v)
}

fn put_third(file: &[u8], values: &[u8]) -> Vec<u8> {
    let old = unmix(file, KEY_3);
    if old == values || values.len() != old.len() {
        return file.to_vec();
    }
    let mut v = values.to_vec();
    keep_crc(&mut v, STAGE_REST, crc32(&old));
    mix(&v, KEY_3)
}

pub fn looks(d: &[u8]) -> bool {
    second(d).is_some() || third(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if let Some((values, first)) = second(d) {
        let mut b = Builder::new(&values);
        b.inside(d, put_second);
        sons_of_liberty(&mut b, &values, if first == 0x1590 { 0 } else { 8 });
        return Ok(b.finish(KIND_2, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")));
    }
    let values = third(d).ok_or(problem!(OtherFile, "not a Metal Gear Solid 2 or 3 save"))?;
    let mut b = Builder::new(&values);
    b.inside(d, put_third);
    snake_eater(&mut b, &values);
    if d.len() == PC {
        return Ok(b.finish(KIND_3_PC, Checksum::None).with_note(crate::i18n::tx("Close the game first.")));
    }
    Ok(b.finish(KIND_3, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// Statistics count up only. They can be lowered, for a better rank at the end.
fn statistics(b: &mut Builder, values: &[u8], rows: &[(&str, usize)]) {
    for &(name, at) in rows {
        b.ranged(&["Statistics", name], at, Kind::U16, 0, le16(values, at).into());
    }
}

const WEAPONS_2: [&str; 21] = [
    "M9", "USP", "SOCOM", "PSG1", "RGB6", "Nikita", "Stinger", "Claymore", "C4", "Chaff grenade", "Stun grenade", "Directional microphone", "HF blade", "Coolant", "AKS-74u", "Empty magazine", "Grenade", "M4", "PSG1-T",
    "Directional microphone 2", "Book",
];

fn sons_of_liberty(b: &mut Builder, v: &[u8], shift: usize) {
    // Each of the two has the weapons and their limits, then the items and theirs.
    for (who, start) in [("Snake", 0x154 + shift), ("Raiden", 0x2A4 + shift)] {
        for (i, name) in WEAPONS_2.iter().enumerate() {
            carried(b, v, &[who, name], start + 2 + 2 * i, le16(v, start + 0x4A + 2 * i));
        }
        let (items, most) = (start + 0x90, start + 0xF0);
        for (i, name) in [(1, "Ration"), (3, "Cold medicine"), (4, "Bandage"), (5, "Pentazemin")] {
            carried(b, v, &[who, name], items + 2 * i, le16(v, most + 2 * i));
        }
        for (i, name) in [(8, "Stealth"), (32, "Bandana"), (36, "Infinity wig")] {
            if le16(v, most + 2 * i) == 1 {
                b.pick(&["Equipment", name, who], items + 2 * i, Kind::U16, &[("No".into(), 0), ("Yes".into(), 1)]);
            }
        }
    }
    let rows = [("Continues", 0x12A), ("Saves", 0x12E), ("Shots fired", 0x138), ("Alerts", 0x13A), ("Kills", 0x13C), ("Damage taken", 0x13E)];
    statistics(b, v, &rows.map(|(n, at)| (n, at + shift)));
    time(b, v, 0x130 + shift);
}

/// What the save has room for; more than that is kept as it is.
fn carried(b: &mut Builder, v: &[u8], path: &[&str], at: usize, most: u16) {
    let have = le16(v, at);
    if most > 0 && have <= most && have != NOT_CARRIED {
        b.ranged(path, at, Kind::U16, 0, most.into());
    }
}

/// Play time in frames, sixty to a second.
fn time(b: &mut Builder, v: &[u8], at: usize) {
    let s = le32(v, at) / 60;
    b.info(&["Statistics", "Play time"], format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60));
}

/// The rest of the list has no amount: knife, fork, EZ gun, Patriot and torch.
const WEAPONS_3: [&str; 27] = [
    "Cigar gas-spray", "Handkerchief", "Mk22", "M1911A1", "", "Single Action Army", "", "Scorpion", "XM16E1", "AK-47", "M63", "M37", "SVD", "Mosin Nagant", "RPG-7", "", "Grenade", "WP grenade", "Stun grenade", "Chaff grenade",
    "Smoke grenade", "Empty magazine", "TNT", "C3", "Claymore", "Book", "Mousetrap",
];

/// How much of a weapon can be carried. The upper bits say what is fitted to it.
fn most_3(v: &[u8], i: usize) -> u16 {
    le16(v, 0x15C + 2 * i) & 0xFFF
}

/// Subsistence has the bag after a second set of values.
fn bag(len: usize) -> usize {
    if len == 18_812 { 0x3E6 } else { 0x56 }
}

fn snake_eater(b: &mut Builder, v: &[u8]) {
    let bag = bag(v.len());
    for (i, name) in WEAPONS_3.iter().enumerate().filter(|(_, n)| !n.is_empty()) {
        carried(b, v, &["Weapons", name], bag + 2 * i, most_3(v, i));
    }
    statistics(b, v, &[("Continues", 0x34), ("Saves", 0x36), ("Alerts", 0x38), ("Kills", 0x3A), ("Serious injuries", 0x40), ("Meals eaten", 0x46), ("Life medicine used", 0x5A8)]);
    time(b, v, 0x4C);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put16;
    use serde_json::Value;

    fn sons(len: usize) -> Vec<u8> {
        let (first, shift) = if len == 28_066 { (0x1590, 0) } else { (0x1598, 8) };
        let mut values = vec![0; len - 4 - BETWEEN - LAST];
        for (start, m9) in [(0x154 + shift, 26), (0x2A4 + shift, NOT_CARRIED)] {
            put16(&mut values, start + 2, m9);
            put16(&mut values, start + 0x4A, 46);
            put16(&mut values, start + 0x92, 2);
            put16(&mut values, start + 0xF2, 3);
            put16(&mut values, start + 0xF0 + 64, 1);
        }
        put16(&mut values, 0x13A + shift, 12);
        let mut s = Stream(0x1234_5678);
        let (a, b) = values.split_at(first);
        let sum = signed_crc(a) ^ signed_crc(b);
        let mut body = s.put_on(a);
        body.extend([&[1, 2, 3, 4, 5, 6][..], &0x1234_5678u32.to_le_bytes(), &sum.to_le_bytes()].concat());
        body.extend(s.put_on(b));
        body.extend(s.put_on(&vec![0; LAST]));
        [&[9, 0, 0, 0][..], &mix(&body, KEY_2)].concat()
    }

    fn snake(len: usize) -> Vec<u8> {
        let mut v = vec![0; len];
        v[STAGE..STAGE + 7].copy_from_slice(b"r_sna01");
        for i in 0..WEAPONS_3.len() {
            put16(&mut v, 0x15C + 2 * i, 0x4000 + 60);
            put16(&mut v, bag(len) + 2 * i, 7);
        }
        put16(&mut v, 0x38, 5);
        mix(&v, KEY_3)
    }

    fn whole(d: &[u8]) -> u32 {
        second(d).map_or_else(|| crc32(&unmix(d, KEY_3)), |_| crc32(&unmix(&d[4..], KEY_2)))
    }

    #[test]
    fn edits_keep_the_crc_the_file_name_holds() {
        for (d, edits) in [
            (sons(28_066), [("/Snake/M9", 46), ("/Statistics/Alerts", 0)]),
            (sons(29_098), [("/Raiden/Ration", 3), ("/Statistics/Alerts", 3)]),
            (snake(18_756), [("/Weapons/Mk22", 41), ("/Statistics/Alerts", 0)]),
            (snake(18_812), [("/Weapons/Mousetrap", 16), ("/Statistics/Alerts", 1)]),
            (snake(PC), [("/Weapons/Mk22", 60), ("/Statistics/Alerts", 0)]),
        ] {
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            for (path, n) in edits {
                doc.set(path, Value::from(n)).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            assert!(out != d && whole(&out) == whole(&d));
            let back = parse(&out).unwrap();
            for (path, n) in edits {
                assert_eq!(back.view.pointer(path), Some(&Value::from(n)));
            }
        }
    }

    #[test]
    fn a_weapon_that_is_not_carried_is_left_out() {
        let doc = parse(&sons(28_066)).unwrap();
        assert_eq!((&doc.view["Snake"]["M9"], doc.view["Raiden"].get("M9")), (&26.into(), None));
        assert_eq!(doc.view["Equipment"]["Bandana"]["Raiden"], "No");
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        for d in [sons(28_066), snake(18_756)] {
            for n in (0..d.len()).step_by(997) {
                assert!(!looks(&d[..n]));
                let mut x = d.clone();
                x[n] ^= 0x55;
                let _ = parse(&x);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("mgs2", &sons(29_098), 30);
        crate::edit_fuzz::edits_hold("mgs3", &snake(18_812), 30);
    }
}
