//! Super Mario Galaxy and Super Mario Galaxy 2 (Wii) `GameData.bin` (decrypted): a 32-bit check,
//! a table of named blocks (16 bytes each from 0x10: a 12-byte name and the block's offset), and in
//! each block a count and a list of four-letter sections that carry their own length. Galaxy has
//! `mario1` and `luigi1` to `luigi6` blocks and Galaxy 2 `user1` to `user3`; a `config` block says
//! whether a slot is in use. The check is the sum of the 16-bit words in the high half and the sum
//! of their complements in the low half, over everything after it.
//!
//! The Switch game (Super Mario Galaxy + Super Mario Galaxy 2) writes the same file with every
//! number the other way round, the section names included, and with longer records in GALA: see
//! `moved`.
//!
//! Layout after RyudoSynbios/game-tools-collection (MIT; see THIRD_PARTY_NOTICES.md).

use super::bytes::{le16, size_be_at};
use super::fields::{Builder, Checksum, Kind};
use super::n64data::{add, galaxy as g, F};
use crate::tree::TreeDoc;

pub const KIND: &str = "Super Mario Galaxy save";
pub const KIND2: &str = "Super Mario Galaxy 2 save";
pub const KIND_SWITCH: &str = "Super Mario Galaxy (Switch) save";
pub const KIND2_SWITCH: &str = "Super Mario Galaxy 2 (Switch) save";
const SIZE: usize = 0xbe00;
const SIZE2: usize = 0x30a0;
/// Galaxy 2: "Grandmaster Galaxy unlocked" in FLG1 (bit 7), and the galaxy's own bit in GALA (bit 1).
const GRANDMASTER_FLAG: usize = 0x72;
const GRANDMASTER_OPEN: usize = 0x19a;
/// Galaxy 2: "World 1 first play" in FLG1. The game can't open a file with Power Stars and this off.
const WORLD_MAP: usize = 0x2c;
/// Galaxy: the name of the value in VLE1 that counts deaths (`MissNum`), as the game hashes it.
const DEATHS: u16 = 0xb4ca;
/// Galaxy: where the first galaxy record of GALA has its Power Star bits, and how long a record is.
/// The byte after the stars marks the missions that have been played.
const G1_STARS: usize = 0x24;
const G1_RECORD: usize = 20;
/// Galaxy: where the records themselves start, and how long the Switch game's are.
const G1_FIRST: usize = 0x22;
const G1_RECORD_SWITCH: usize = 52;

type Blocks = Vec<(String, Vec<([u8; 4], usize)>)>;

/// Whether the file is the Switch game's: the number of blocks has its low byte first there.
fn switch(d: &[u8]) -> bool {
    d.get(8).is_some_and(|b| *b != 0)
}

/// A 32-bit length or offset in the file's own byte order.
fn size_at(d: &[u8], at: usize) -> Option<usize> {
    let n: [u8; 4] = d.get(at..at + 4)?.try_into().ok()?;
    if switch(d) {
        Some(u32::from_le_bytes(n) as usize)
    } else {
        size_be_at(d, at)
    }
}

/// The block table: every block's name and where each of its sections starts.
fn table(d: &[u8], count: usize) -> Option<Blocks> {
    let mut out = vec![];
    for i in 0..count {
        let e = 0x10 + i * 0x10;
        let name = d.get(e..e + 12)?;
        let name = String::from_utf8_lossy(&name[..name.iter().position(|&b| b == 0).unwrap_or(12)]).into_owned();
        let off = size_at(d, e + 12)?;
        let n = usize::from(*d.get(off + 1)?);
        let mut o = off + 4;
        let mut secs = vec![];
        for _ in 0..n {
            let mut tag: [u8; 4] = d.get(o..o + 4)?.try_into().ok()?;
            if switch(d) {
                tag.reverse();
            }
            let size = size_at(d, o + 8)?;
            if size < 12 || o.saturating_add(size) > d.len() {
                return None;
            }
            secs.push((tag, o));
            o += size;
        }
        out.push((name, secs));
    }
    Some(out)
}

fn find(t: &Blocks, block: &str, tag: &[u8; 4]) -> Option<usize> {
    t.iter().find(|(n, _)| n == block)?.1.iter().find(|(s, _)| s == tag).map(|&(_, o)| o)
}

fn sum(d: &[u8]) -> u32 {
    let little = switch(d);
    let (mut hi, mut lo) = (0u32, 0u32);
    for c in d[4..].chunks_exact(2) {
        let v = u32::from(if little { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) });
        hi = hi.wrapping_add(v);
        lo = lo.wrapping_add(!v);
    }
    (hi << 16) | (lo & 0xffff)
}

/// The check as the file keeps it.
fn check(d: &[u8]) -> [u8; 4] {
    if switch(d) { sum(d).to_le_bytes() } else { sum(d).to_be_bytes() }
}

/// Where the Switch file keeps the value that the Wii file has `at` bytes into the section at
/// `base`. The records of GALA were packed on the Wii; the Switch game has a wider clock and
/// two more fields in them.
fn moved(d: &[u8], two: bool, tag: &[u8; 4], base: usize, at: usize) -> Option<usize> {
    let place = match (tag, two) {
        // More fields are listed ahead of the same first few values.
        (b"PLAY", true) => at + 0x30,
        (b"PLAY", false) => at.checked_sub(2)?,
        // Each flag is the top bit of a 16-bit number.
        (b"FLG1", _) => at + 1,
        (b"GALA", false) => {
            let at = at.checked_sub(G1_FIRST)?;
            0x2a + at / G1_RECORD * G1_RECORD_SWITCH + at % G1_RECORD
        }
        (b"GALA", true) => {
            // A galaxy is 7 bytes and one record for each of its missions.
            let (mut wii, mut own) = (0x36, 0x42);
            for _ in 0..le16(d.get(base + 0xc..)?.get(..2)?, 0) {
                let missions = usize::from(*d.get(base + own + 4)?);
                if at < wii + 7 {
                    return Some(base + own + at.checked_sub(wii)?);
                }
                let inside = at - wii - 7;
                if inside < missions * 6 {
                    // Only the first and the last byte of a mission are in the same place.
                    return matches!(inside % 6, 0 | 5).then_some(base + own + 7 + inside / 6 * 12 + inside % 6);
                }
                wii += 7 + missions * 6;
                own += 7 + missions * 12;
            }
            return None;
        }
        _ => at,
    };
    Some(base + place)
}

/// Which game the file is: (is Galaxy 2, number of blocks, number of slots).
fn which(d: &[u8]) -> Option<(bool, usize, usize)> {
    match d.len() {
        SIZE if d.get(0x10..0x15) == Some(b"mario") => Some((false, 0x13, 6)),
        SIZE2 if d.get(0x10..0x15) == Some(b"user1") => Some((true, 7, 3)),
        _ => None,
    }
}

/// Where VLE1 keeps the value of `name`. It is a list of pairs of name and value, and the Korean
/// game has one more of them than the others, so the place isn't the same in every save.
fn value(d: &[u8], at: usize, name: u16) -> Option<usize> {
    let end = at.checked_add(size_at(d, at + 8)?)?.min(d.len());
    let name = if switch(d) { name.to_le_bytes() } else { name.to_be_bytes() };
    (at + 0xc..end.saturating_sub(3)).step_by(4).find(|&o| d[o..o + 2] == name).map(|o| o + 2)
}

fn used(d: &[u8], t: &Blocks, k: usize) -> bool {
    find(t, &format!("config{k}"), b"CONF").and_then(|o| d.get(o + 0xc)).is_some_and(|&b| b != 0)
}

pub fn looks(d: &[u8]) -> bool {
    let Some((_, count, _)) = which(d) else { return false };
    d[..4] == check(d) && table(d, count).is_some()
}

fn put(b: &mut Builder, d: &[u8], two: bool, prefix: &[&str], tag: &[u8; 4], base: Option<usize>, fields: &[F]) {
    let Some(base) = base else { return };
    if switch(d) {
        for f in fields {
            if let Some(at) = moved(d, two, tag, base, f.at) {
                add(b, prefix, 0, &[F { at, be: false, ..*f }]);
            }
        }
    } else {
        add(b, prefix, base, fields);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (two, count, slots) = which(d).ok_or(problem!(OtherFile, "not a Galaxy save"))?;
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Galaxy save").into());
    }
    let t = table(d, count).ok_or(problem!(OtherFile, "not a Galaxy save"))?;
    let mut b = Builder::new(d);
    b.info(&["Info", "Slots in use"], (1..=slots).filter(|&k| used(d, &t, k)).count());
    for k in (1..=slots).filter(|&k| used(d, &t, k)) {
        let slot = format!("Slot {k}");
        if two {
            let at = |tag: &[u8; 4]| find(&t, &format!("user{k}"), tag);
            let p = [slot.as_str()];
            put(&mut b, d, two, &p, b"PLAY", at(b"PLAY"), g::G2_PLAY);
            if let Some(base) = at(b"FLG1") {
                // Once set it can only stay set; see `WORLD_MAP`.
                let world = base + WORLD_MAP + usize::from(switch(d));
                let set = d.get(world).is_some_and(|&x| x & 0x80 != 0);
                let opts: Vec<(String, u64)> = [("No", 0), ("Yes", 1)].iter().skip(usize::from(set)).map(|&(n, v)| (n.to_string(), v)).collect();
                b.pick_bits(&[&slot, "General", "World map unlocked"], world, Kind::U8, 7, 1, &opts);
                put(&mut b, d, two, &p, b"FLG1", Some(base), g::G2_FLG1);
            }
            b.follows(&[&slot, "General", "World map unlocked"]);
            put(&mut b, d, two, &p, b"VLE1", at(b"VLE1"), g::G2_VLE1);
            put(&mut b, d, two, &p, b"STF1", at(b"STF1"), g::G2_STF1);
            put(&mut b, d, two, &p, b"SSWM", at(b"SSWM"), g::G2_SSWM);
            put(&mut b, d, two, &p, b"GALA", at(b"GALA"), g::G2_GALA);
        } else {
            for (name, tag, stars) in [("Mario", "mario", g::G1_GALA_MARIO), ("Luigi", "luigi", g::G1_GALA_LUIGI)] {
                let at = |s: &[u8; 4]| find(&t, &format!("{tag}{k}"), s);
                let p = [slot.as_str(), name];
                put(&mut b, d, two, &p, b"PLAY", at(b"PLAY"), g::G1_PLAY);
                put(&mut b, d, two, &p, b"FLG1", at(b"FLG1"), g::G1_FLG1);
                if let Some(o) = at(b"VLE1").and_then(|o| value(d, o, DEATHS)) {
                    let was = b.big_endian;
                    b.big_endian = !switch(d);
                    b.ranged(&[&slot, name, "General", "Death count"], o, Kind::U16, 0, 9999);
                    b.big_endian = was;
                }
                put(&mut b, d, two, &p, b"PCE1", at(b"PCE1"), g::G1_PCE1);
                put(&mut b, d, two, &p, b"GALA", at(b"GALA"), stars);
            }
        }
    }
    let note = if switch(d) {
        crate::i18n::tx("Close the emulator first.")
    } else if two {
        crate::i18n::tx("Close the emulator first. Only a decrypted GameData.bin works. Changing a Power Star also marks the world map as unlocked, and the file's check is made again.")
    } else {
        crate::i18n::tx("Close the emulator first. Only a decrypted GameData.bin works. Ticking a Power Star also marks its mission as played, and the file's check is made again.")
    };
    let kind = match (two, switch(d)) {
        (false, false) => KIND,
        (true, false) => KIND2,
        (false, true) => KIND_SWITCH,
        (true, true) => KIND2_SWITCH,
    };
    Ok(b.finish(kind, Checksum::Touched(fix)).with_note(note))
}

fn fix(d: &mut Vec<u8>, touched: &[usize]) {
    let Some((two, count, slots)) = which(d) else { return };
    if !two {
        // A mission whose Power Star was ticked counts as played. Unticking leaves that alone.
        if let Some(t) = table(d, count) {
            for (_, secs) in &t {
                let Some(&(_, gala)) = secs.iter().find(|(s, _)| s == b"GALA") else { continue };
                let end = gala + size_at(d, gala + 8).unwrap_or(0);
                let (stars, record) = if switch(d) { (0x2c, G1_RECORD_SWITCH) } else { (G1_STARS, G1_RECORD) };
                for &x in touched {
                    if x >= gala + stars && x + 1 < end.min(d.len()) && (x - gala - stars) % record == 0 {
                        d[x + 1] |= d[x];
                    }
                }
            }
        }
    }
    if two {
        if let Some(t) = table(d, count) {
            for k in 1..=slots {
                let (Some(gala), Some(flg)) = (find(&t, &format!("user{k}"), b"GALA"), find(&t, &format!("user{k}"), b"FLG1")) else { continue };
                let (world, flag, open) = if switch(d) {
                    let Some(open) = moved(d, true, b"GALA", gala, GRANDMASTER_OPEN) else { continue };
                    (flg + WORLD_MAP + 1, flg + GRANDMASTER_FLAG + 1, open)
                } else {
                    (flg + WORLD_MAP, flg + GRANDMASTER_FLAG, gala + GRANDMASTER_OPEN)
                };
                let end = gala + size_at(d, gala + 8).unwrap_or(0);
                if touched.iter().any(|&x| x >= gala && x < end) && !touched.contains(&world) && world < d.len() {
                    d[world] |= 0x80;
                }
                // The Grandmaster Galaxy keeps its own "unlocked" bit, which goes with the flag.
                if touched.contains(&flag) && open < d.len() {
                    d[open] = (d[open] & !2) | (d[flag] >> 7 << 1);
                }
            }
        }
    }
    let new = check(d);
    d[..4].copy_from_slice(&new);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A save with every block of Galaxy 2 in place, as the real file lays them out.
    fn blank2() -> Vec<u8> {
        let mut d = vec![0u8; SIZE2];
        let blocks: [(&str, usize, &[(&[u8; 4], usize)]); 7] = [
            ("user1", 0x80, &[(b"PLAY", 0x2c), (b"FLG1", 0x82), (b"STF1", 0x8c), (b"VLE1", 0x9c), (b"GALA", 0x739), (b"SSWM", 0x15)]),
            ("config1", 0x1000, &[(b"CONF", 0xd)]),
            ("user2", 0x1060, &[(b"PLAY", 0x2c), (b"FLG1", 0x82), (b"STF1", 0x8c), (b"VLE1", 0x9c), (b"GALA", 0x739), (b"SSWM", 0x15)]),
            ("config2", 0x1fe0, &[(b"CONF", 0xd)]),
            ("user3", 0x2040, &[(b"PLAY", 0x2c), (b"FLG1", 0x82), (b"STF1", 0x8c), (b"VLE1", 0x9c), (b"GALA", 0x739), (b"SSWM", 0x15)]),
            ("config3", 0x2fc0, &[(b"CONF", 0xd)]),
            ("sysconf", 0x3020, &[(b"SYSC", 0x40)]),
        ];
        for (i, (name, off, secs)) in blocks.iter().enumerate() {
            let e = 0x10 + i * 0x10;
            d[e..e + name.len()].copy_from_slice(name.as_bytes());
            d[e + 12..e + 16].copy_from_slice(&(*off as u32).to_be_bytes());
            d[off + 1] = secs.len() as u8;
            let mut o = off + 4;
            for (tag, size) in *secs {
                d[o..o + 4].copy_from_slice(*tag);
                d[o + 8..o + 12].copy_from_slice(&(*size as u32).to_be_bytes());
                o += size;
            }
        }
        // Slot 2 is in use.
        d[0x1fe4 + 0xc] = 0xff;
        let s = sum(&d);
        d[..4].copy_from_slice(&s.to_be_bytes());
        d
    }

    #[test]
    fn edits_a_slot_and_the_check() {
        let d = blank2();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert!(doc.view.pointer("/Slot 1").is_none());
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Slot 2/General/Star Bits", 1234.into()).unwrap();
        doc.set("/Slot 2/World 1/Power Star: Sky Station Galaxy - Peewee Piranha's Temper Tantrum", "Yes".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let play = 0x1064;
        assert_eq!(u16::from_be_bytes([out[play + 0x25], out[play + 0x26]]), 1234);
        assert_eq!(out[0x123a + 0x267 + 0xc] & 1, 1);
        assert_eq!(out[0x1090 + 0x2c] & 0x80, 0x80);
        assert_eq!(out[..4], sum(&out).to_be_bytes());
        assert!(looks(&out));
    }

    #[test]
    fn grandmaster_galaxy_opens_in_both_places() {
        let mut doc = parse(&blank2()).unwrap();
        doc.set("/Slot 2/General/Grandmaster Galaxy unlocked", "Yes".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x1090 + GRANDMASTER_FLAG] & 0x80, 0x80);
        assert_eq!(out[0x123a + GRANDMASTER_OPEN], 2);
        let mut doc = parse(&out).unwrap();
        doc.set("/Slot 2/General/Grandmaster Galaxy unlocked", "No".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x123a + GRANDMASTER_OPEN], 0);
        assert!(looks(&out));
    }

    /// A Galaxy save with slot 1 in use: a death count behind one other value, and one galaxy.
    fn blank1() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        for i in 0..0x13 {
            let e = 0x10 + i * 0x10;
            let (name, off) = match i {
                0 => ("mario1".to_string(), 0x200),
                1 => ("config1".to_string(), 0x1000),
                _ => (format!("other{i}"), 0x1100 + i * 4),
            };
            d[e..e + name.len()].copy_from_slice(name.as_bytes());
            d[e + 12..e + 16].copy_from_slice(&(off as u32).to_be_bytes());
        }
        for (off, secs) in [(0x200, &[(b"VLE1", 20usize), (b"GALA", 0x24 + 20)][..]), (0x1000, &[(b"CONF", 0xd)][..])] {
            d[off + 1] = secs.len() as u8;
            let mut o = off + 4;
            for (tag, size) in secs {
                d[o..o + 4].copy_from_slice(*tag);
                d[o + 8..o + 12].copy_from_slice(&(*size as u32).to_be_bytes());
                o += size;
            }
        }
        d[0x1004 + 0xc] = 1;
        d[0x204 + 0x10..0x204 + 0x14].copy_from_slice(&[0xb4, 0xca, 0, 7]);
        let s = sum(&d);
        d[..4].copy_from_slice(&s.to_be_bytes());
        d
    }

    #[test]
    fn deaths_are_found_by_name_and_a_star_marks_its_mission() {
        let mut doc = parse(&blank1()).unwrap();
        assert_eq!(doc.view["Slot 1"]["Mario"]["General"]["Death count"], 7);
        let star = "/Slot 1/Mario/Gate/Power Star: Gateway Galaxy - Grand Star Rescue";
        doc.set(star, "Yes".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let gala = 0x204 + 20;
        assert_eq!(out[gala + G1_STARS..gala + G1_STARS + 2], [1, 1]);
        let mut doc = parse(&out).unwrap();
        doc.set(star, "No".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[gala + G1_STARS..gala + G1_STARS + 2], [0, 1]);
    }

    /// How many missions each galaxy of Galaxy 2 has, in the order of the file.
    const MISSIONS: [u8; 49] = [
        4, 6, 6, 6, 6, 4, 4, 6, 6, 2, 4, 6, 6, 6, 4, 6, 4, 6, 4, 4, 6, 4, 6, 4, 4, 6, 4, 6, 6, 4, 4, 6, 4, 4, 4, 6, 6, 4, 6, 6, 4, 4,
        4, 4, 4, 4, 6, 6, 6,
    ];

    /// The same kind of save as the Switch game writes it, with slot 1 in use.
    fn blank_switch(two: bool) -> Vec<u8> {
        type Secs = &'static [(&'static [u8; 4], usize)];
        let mut d = vec![0u8; if two { SIZE2 } else { SIZE }];
        let user: (&str, usize, Secs) = if two {
            ("user1", 0x80, &[(b"PLAY", 0x78), (b"FLG1", 0x82), (b"STF1", 0x8c), (b"VLE1", 0x9c), (b"GALA", 0xcf4), (b"SSWM", 0x18)])
        } else {
            ("mario1", 0x200, &[(b"PLAY", 0x2c), (b"VLE1", 20), (b"GALA", 0x2a + 52)])
        };
        d[8] = if two { 7 } else { 0x13 };
        for i in 0..usize::from(d[8]) {
            let e = 0x10 + i * 0x10;
            let (name, off, secs) = match i {
                0 => (user.0.to_string(), user.1, user.2),
                1 => ("config1".to_string(), 0x1000, &[(b"CONF", 0xd)][..]),
                _ => (format!("other{i}"), 0x1100 + i * 4, &[][..]),
            };
            d[e..e + name.len()].copy_from_slice(name.as_bytes());
            d[e + 12..e + 16].copy_from_slice(&(off as u32).to_le_bytes());
            d[off + 1] = secs.len() as u8;
            let mut o = off + 4;
            for (tag, size) in secs {
                let mut tag = **tag;
                tag.reverse();
                d[o..o + 4].copy_from_slice(&tag);
                d[o + 8..o + 12].copy_from_slice(&(*size as u32).to_le_bytes());
                if two && &tag == b"ALAG" {
                    d[o + 0xc] = MISSIONS.len() as u8;
                    let mut at = o + 0x42;
                    for n in MISSIONS {
                        d[at + 4] = n;
                        at += 7 + usize::from(n) * 12;
                    }
                }
                o += size;
            }
        }
        d[0x1004 + 0xc] = if two { 0xff } else { 1 };
        let new = check(&d);
        d[..4].copy_from_slice(&new);
        d
    }

    #[test]
    fn switch_galaxy_edits_and_the_check() {
        let mut d = blank_switch(false);
        d[0x230 + 0x10..0x230 + 0x14].copy_from_slice(&[0xca, 0xb4, 7, 0]);
        let new = check(&d);
        d[..4].copy_from_slice(&new);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_SWITCH);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Slot 1"]["Mario"]["General"]["Death count"], 7);
        doc.set("/Slot 1/Mario/General/Star Bits", 1234.into()).unwrap();
        doc.set("/Slot 1/Mario/Gate/Power Star: Gateway Galaxy - Grand Star Rescue", "Yes".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x204 + 0xd..0x204 + 0xf], 1234u16.to_le_bytes());
        let gala = 0x204 + 0x2c + 20;
        assert_eq!(out[gala + 0x2c..gala + 0x2e], [1, 1]);
        assert_eq!(out[..4], sum(&out).to_le_bytes());
        assert!(looks(&out));
    }

    #[test]
    fn switch_galaxy_2_edits_reach_their_places() {
        let d = blank_switch(true);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND2_SWITCH);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Slot 1/General/Star Bits", 1234.into()).unwrap();
        doc.set("/Slot 1/General/Grandmaster Galaxy unlocked", "Yes".into()).unwrap();
        doc.set("/Slot 1/World 1/Power Star: Sky Station Galaxy - Peewee Piranha's Temper Tantrum", "Yes".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x84 + 0x55..0x84 + 0x57], 1234u16.to_le_bytes());
        let flg = 0x84 + 0x78;
        assert_eq!(out[flg + GRANDMASTER_FLAG + 1], 0x80);
        assert_eq!(out[flg + WORLD_MAP + 1], 0x80);
        let gala = flg + 0x82 + 0x8c + 0x9c;
        let set: Vec<usize> = (gala + 0x42..gala + 0xcf1).filter(|&x| out[x] != d[x]).collect();
        // The opened galaxy's own byte, and one mission's star.
        assert_eq!(set.iter().map(|&x| out[x]).collect::<Vec<_>>().iter().filter(|b| **b == 2).count(), 1);
        assert_eq!(set.len(), 2);
        assert!(looks(&out));
    }

    #[test]
    fn switch_runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("switch 1", &blank_switch(false), 30);
        crate::edit_fuzz::edits_hold("switch 2", &blank_switch(true), 30);
    }

    #[test]
    fn rejects_a_bad_check() {
        let mut d = blank2();
        d[0x100] = 1;
        assert!(!looks(&d));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("blank2", &blank2(), 30);
    }
}
