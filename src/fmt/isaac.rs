//! The Binding of Isaac: Rebirth, Afterbirth, Afterbirth+ and Repentance persistent data
//! (`persistentgamedata1.dat`, `rep_persistentgamedata1.dat`, ...): the file starts with
//! `ISAACNGSAVE09R` and a checksum, then ten sections (a 12-byte header and `count` entries
//! of 1 or 4 bytes each). Achievements, seen items and challenges are one byte per entry
//! (numbered from 1); the second section holds the counters and checklist as 32-bit
//! numbers. The checksum is a CRC over everything between the 16-byte header and the last
//! four bytes, stored in those four bytes, with a table of the game's own. Rebirth (`06R`) sums
//! the numbers instead.
//!
//! Rebirth itself has nine sections and fewer entries in each; every later version added more.
//!
//! The section walk and the checksum table follow the MIT-licensed isaac-save-edit-script by
//! jamesthejellyfish (itself based on the Afterbirth Save Editor). Which counter is which
//! follows the EventCounter list in the REPENTOGON documentation.

use super::fields::{Builder, Checksum, Kind};
use super::isaac_names::{CHARACTERS, ITEMS};
use crate::tree::TreeDoc;

pub const KIND: &str = "The Binding of Isaac save";
const MAGIC: &[u8] = b"ISAACNGSAVE";
const ENTRY_LEN: [usize; 10] = [1, 4, 4, 1, 1, 1, 1, 4, 4, 1];

const CRC: [u32; 256] = [
    0x00000000, 0x09073096, 0x120E612C, 0x1B0951BA, 0xFF6DC419, 0xF66AF48F, 0xED63A535, 0xE46495A3,
    0xFEDB8832, 0xF7DCB8A4, 0xECD5E91E, 0xE5D2D988, 0x01B64C2B, 0x08B17CBD, 0x13B82D07, 0x1ABF1D91,
    0xFDB71064, 0xF4B020F2, 0xEFB97148, 0xE6BE41DE, 0x02DAD47D, 0x0BDDE4EB, 0x10D4B551, 0x19D385C7,
    0x036C9856, 0x0A6BA8C0, 0x1162F97A, 0x1865C9EC, 0xFC015C4F, 0xF5066CD9, 0xEE0F3D63, 0xE7080DF5,
    0xFB6E20C8, 0xF269105E, 0xE96041E4, 0xE0677172, 0x0403E4D1, 0x0D04D447, 0x160D85FD, 0x1F0AB56B,
    0x05B5A8FA, 0x0CB2986C, 0x17BBC9D6, 0x1EBCF940, 0xFAD86CE3, 0xF3DF5C75, 0xE8D60DCF, 0xE1D13D59,
    0x06D930AC, 0x0FDE003A, 0x14D75180, 0x1DD06116, 0xF9B4F4B5, 0xF0B3C423, 0xEBBA9599, 0xE2BDA50F,
    0xF802B89E, 0xF1058808, 0xEA0CD9B2, 0xE30BE924, 0x076F7C87, 0x0E684C11, 0x15611DAB, 0x1C662D3D,
    0xF6DC4190, 0xFFDB7106, 0xE4D220BC, 0xEDD5102A, 0x09B18589, 0x00B6B51F, 0x1BBFE4A5, 0x12B8D433,
    0x0807C9A2, 0x0100F934, 0x1A09A88E, 0x130E9818, 0xF76A0DBB, 0xFE6D3D2D, 0xE5646C97, 0xEC635C01,
    0x0B6B51F4, 0x026C6162, 0x196530D8, 0x1062004E, 0xF40695ED, 0xFD01A57B, 0xE608F4C1, 0xEF0FC457,
    0xF5B0D9C6, 0xFCB7E950, 0xE7BEB8EA, 0xEEB9887C, 0x0ADD1DDF, 0x03DA2D49, 0x18D37CF3, 0x11D44C65,
    0x0DB26158, 0x04B551CE, 0x1FBC0074, 0x16BB30E2, 0xF2DFA541, 0xFBD895D7, 0xE0D1C46D, 0xE9D6F4FB,
    0xF369E96A, 0xFA6ED9FC, 0xE1678846, 0xE860B8D0, 0x0C042D73, 0x05031DE5, 0x1E0A4C5F, 0x170D7CC9,
    0xF005713C, 0xF90241AA, 0xE20B1010, 0xEB0C2086, 0x0F68B525, 0x066F85B3, 0x1D66D409, 0x1461E49F,
    0x0EDEF90E, 0x07D9C998, 0x1CD09822, 0x15D7A8B4, 0xF1B33D17, 0xF8B40D81, 0xE3BD5C3B, 0xEABA6CAD,
    0xEDB88320, 0xE4BFB3B6, 0xFFB6E20C, 0xF6B1D29A, 0x12D54739, 0x1BD277AF, 0x00DB2615, 0x09DC1683,
    0x13630B12, 0x1A643B84, 0x016D6A3E, 0x086A5AA8, 0xEC0ECF0B, 0xE509FF9D, 0xFE00AE27, 0xF7079EB1,
    0x100F9344, 0x1908A3D2, 0x0201F268, 0x0B06C2FE, 0xEF62575D, 0xE66567CB, 0xFD6C3671, 0xF46B06E7,
    0xEED41B76, 0xE7D32BE0, 0xFCDA7A5A, 0xF5DD4ACC, 0x11B9DF6F, 0x18BEEFF9, 0x03B7BE43, 0x0AB08ED5,
    0x16D6A3E8, 0x1FD1937E, 0x04D8C2C4, 0x0DDFF252, 0xE9BB67F1, 0xE0BC5767, 0xFBB506DD, 0xF2B2364B,
    0xE80D2BDA, 0xE10A1B4C, 0xFA034AF6, 0xF3047A60, 0x1760EFC3, 0x1E67DF55, 0x056E8EEF, 0x0C69BE79,
    0xEB61B38C, 0xE266831A, 0xF96FD2A0, 0xF068E236, 0x140C7795, 0x1D0B4703, 0x060216B9, 0x0F05262F,
    0x15BA3BBE, 0x1CBD0B28, 0x07B45A92, 0x0EB36A04, 0xEAD7FFA7, 0xE3D0CF31, 0xF8D99E8B, 0xF1DEAE1D,
    0x1B64C2B0, 0x1263F226, 0x096AA39C, 0x006D930A, 0xE40906A9, 0xED0E363F, 0xF6076785, 0xFF005713,
    0xE5BF4A82, 0xECB87A14, 0xF7B12BAE, 0xFEB61B38, 0x1AD28E9B, 0x13D5BE0D, 0x08DCEFB7, 0x01DBDF21,
    0xE6D3D2D4, 0xEFD4E242, 0xF4DDB3F8, 0xFDDA836E, 0x19BE16CD, 0x10B9265B, 0x0BB077E1, 0x02B74777,
    0x18085AE6, 0x110F6A70, 0x0A063BCA, 0x03010B5C, 0xE7659EFF, 0xEE62AE69, 0xF56BFFD3, 0xFC6CCF45,
    0xE00AE278, 0xE90DD2EE, 0xF2048354, 0xFB03B3C2, 0x1F672661, 0x166016F7, 0x0D69474D, 0x046E77DB,
    0x1ED16A4A, 0x17D65ADC, 0x0CDF0B66, 0x05D83BF0, 0xE1BCAE53, 0xE8BB9EC5, 0xF3B2CF7F, 0xFAB5FFE9,
    0x1DBDF21C, 0x14BAC28A, 0x0FB39330, 0x06B4A3A6, 0xE2D03605, 0xEBD70693, 0xF0DE5729, 0xF9D967BF,
    0xE3667A2E, 0xEA614AB8, 0xF1681B02, 0xF86F2B94, 0x1C0BBE37, 0x150C8EA1, 0x0E05DF1B, 0x0702EF8D,
];

fn crc(d: &[u8]) -> u32 {
    let mut c = !0xFEDC_BA76u32;
    for &b in d {
        c = CRC[((c & 0xFF) as u8 ^ b) as usize] ^ (c >> 8);
    }
    !c
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 0x100 && d.starts_with(MAGIC)
}

/// Where a section's entries start (the game numbers most of them from 1), and how many there are.
#[derive(Clone, Copy, Default)]
struct Section {
    at: usize,
    count: usize,
}

fn sections(d: &[u8]) -> Option<[Section; 10]> {
    let mut ofs = 0x14usize;
    let mut out = [Section::default(); 10];
    for (i, len) in ENTRY_LEN.iter().enumerate() {
        // Rebirth ends after the ninth.
        if i == 9 && ofs + 12 > d.len() {
            break;
        }
        let count = u16::from_le_bytes(d.get(ofs + 8..ofs + 10)?.try_into().ok()?) as usize;
        ofs += 12;
        out[i] = Section { at: ofs, count };
        ofs += count * len;
        if ofs > d.len() {
            return None;
        }
    }
    Some(out)
}

/// Rebirth's own checksum: every number of the file added to a sum that turns by one bit each time.
fn rebirth_sum(d: &[u8]) -> Option<u32> {
    let word = |at: usize| Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?));
    let mut sum = 0xFEDC_BA76u32;
    let mut add = |n: u32| sum = n.wrapping_add(sum.rotate_right(1));
    add(word(0x10)?);
    for (i, s) in sections(d)?.iter().enumerate().take(9) {
        for back in [12, 8, 4] {
            add(word(s.at - back)?);
        }
        for n in 0..s.count {
            add(if ENTRY_LEN[i] == 1 { (*d.get(s.at + n)?).into() } else { word(s.at + n * 4)? });
        }
    }
    // The last eight bytes are how often the file was loaded, and the checksum.
    add(word(d.len().checked_sub(8)?)?);
    Some(sum ^ 0x9669_6996)
}

fn fix(d: &mut Vec<u8>) {
    if d.len() > 0x14 {
        let n = d.len() - 4;
        let c = if d.starts_with(b"ISAACNGSAVE06R") { rebirth_sum(d) } else { Some(crc(&d[0x10..n])) };
        if let Some(c) = c {
            d[n..].copy_from_slice(&c.to_le_bytes());
        }
    }
}

/// Counters by their number in Afterbirth+ and later.
const COUNTERS: &[(&str, usize)] = &[
    ("Mom's Heart kills", 1), ("Rocks broken", 2), ("Tinted rocks broken", 3), ("Poop destroyed", 5), ("Pills eaten", 6), ("Arcades entered", 9),
    ("Deaths", 10), ("Shopkeepers destroyed", 12), ("Shell game plays", 14), ("Angel deals taken", 15), ("Devil deals taken", 16),
    ("Blood donations", 17), ("Slots destroyed", 18), ("Coins in the donation machine", 20), ("Eden tokens", 21), ("Win streak", 22),
    ("Best win streak", 23), ("Loss streak", 113), ("Coins in the greed donation machine", 115),
];

/// The completion marks.
pub const MARKS: [&str; 12] = ["Mom's Heart", "Isaac", "Satan", "Boss Rush", "???", "The Lamb", "Mega Satan", "Greed mode", "Hush", "Delirium", "Mother", "The Beast"];
pub const GREED: usize = 7;

/// How many counters a save of each version has at least.
const AFTERBIRTH: usize = 162;
const AFTERBIRTH_PLUS: usize = 214;
const REPENTANCE: usize = 496;

/// The place of a counter numbered as in Afterbirth+. Versions before it had no counter 4 (super
/// special rocks) and fewer characters, so everything after either sits lower.
fn counter(count: usize, n: usize) -> Option<usize> {
    if count >= AFTERBIRTH_PLUS {
        return Some(n);
    }
    match n {
        0..=3 => Some(n),
        5..=26 => Some(n - 1),
        // Six marks for each of 13 characters in Afterbirth, 11 in Rebirth.
        111.. if count >= AFTERBIRTH => Some(n - 7),
        111..=113 => Some(n - 19),
        _ => None,
    }
}

/// How many characters and marks a save has, and where a character's mark is.
fn marks(count: usize) -> (usize, usize) {
    match count {
        REPENTANCE.. => (34, 12),
        AFTERBIRTH_PLUS.. => (15, 10),
        AFTERBIRTH.. => (13, 9),
        _ => (11, 6),
    }
}

fn mark(count: usize, who: usize, m: usize) -> usize {
    if count < AFTERBIRTH_PLUS {
        let row = marks(count).0;
        // Greed, Hush and Mega Satan came with Afterbirth and sit after five other counters.
        return 26 + m * row + who + if m >= 6 { 5 } else { 0 };
    }
    match (m, who) {
        (10 | 11, _) => 423 + (m - 10) * 34 + who,
        (9, 14) => 213,
        (_, 14) => 203 + m,
        (9, 15..) => 404 + who - 15,
        (_, 15..) => 214 + m * 19 + who - 15,
        (9, _) => 173 + who,
        (6.., _) => 116 + (m - 6) * 14 + who,
        _ => 27 + m * 14 + who,
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Binding of Isaac save").into());
    }
    let s = sections(d).ok_or(problem!(Damaged, "the save's sections don't add up"))?;
    let mut b = Builder::new(d);
    // Counters live in the second section (a 4-byte entry list).
    let c = s[1];
    for (name, n) in COUNTERS {
        if let Some(n) = counter(c.count, *n).filter(|&n| n < c.count) {
            b.ranged(&["Counters", name], c.at + n * 4, Kind::I32, 0, i32::MAX.into());
        }
    }
    let (who, what) = marks(c.count);
    for (i, name) in CHARACTERS.iter().enumerate().take(who) {
        for (m, title) in MARKS.iter().enumerate().take(what) {
            let n = mark(c.count, i, m);
            if n < c.count {
                // Bits: normal, hard, and from Repentance+ the same two for a win online.
                b.ranged(&["Marks", name, title], c.at + n * 4, Kind::I32, 0, if c.count > REPENTANCE { 15 } else { 3 });
            }
        }
    }
    let one_byte = |b: &mut Builder, group: &str, sec: Section, has: &dyn Fn(usize) -> bool| {
        for i in (1..sec.count).filter(|i| has(*i)) {
            b.ranged(&[group, &format!("{i:03}")], sec.at + i, Kind::U8, 0, 1);
        }
    };
    one_byte(&mut b, "Achievements", s[0], &|_| true);
    // Numbers no collectible has are left out.
    one_byte(&mut b, "Items seen", s[3], &|i| ITEMS.binary_search_by_key(&i, |x| x.0 as usize).is_ok());
    one_byte(&mut b, "Challenges", s[6], &|_| true);
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic() -> Vec<u8> {
        let mut d = b"ISAACNGSAVE09R\0\0".to_vec();
        d.extend([0u8; 4]);
        for (i, len) in ENTRY_LEN.iter().enumerate() {
            let count: u16 = if i == 1 { 0x400 } else { 800 };
            d.extend([i as u8, 0, 0, 0, 0, 0, 0, 0]);
            d.extend(count.to_le_bytes());
            d.extend([0, 0]);
            d.extend(vec![0u8; count as usize * len]);
        }
        d.extend([0u8; 4]);
        fix(&mut d);
        d
    }

    #[test]
    fn edits_a_counter_and_rewrites_the_checksum() {
        let d = synthetic();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Counters/Eden tokens").unwrap(), 0);
        doc.set("/Counters/Eden tokens", 99.into()).unwrap();
        doc.set("/Achievements/001", 1.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let n = out.len() - 4;
        assert_eq!(out[n..], crc(&out[0x10..n]).to_le_bytes());
        assert_eq!(parse(&out).unwrap().view.pointer("/Counters/Eden tokens").unwrap(), 99);
    }

    #[test]
    fn rebirth_saves_get_their_own_checksum() {
        let mut d = b"ISAACNGSAVE06R  ".to_vec();
        d.extend([0u8; 4]);
        for (i, (len, count)) in ENTRY_LEN.iter().zip([179u32, 95, 12, 347, 7, 57, 21, 20, 1]).enumerate() {
            d.extend((i as u32 + 1).to_le_bytes());
            d.extend((count * if i == 0 { 1 } else { 4 }).to_le_bytes());
            d.extend(count.to_le_bytes());
            d.extend(vec![0u8; count as usize * len]);
        }
        d.extend(8u32.to_le_bytes());
        // What the game wrote for a save that has nothing but this in it.
        d.extend(0x80EB_6F45u32.to_le_bytes());
        assert_eq!(rebirth_sum(&d), Some(0x80EB_6F45));
        let mut doc = parse(&d).unwrap();
        doc.set("/Counters/Eden tokens", 5.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_ne!(out[out.len() - 4..], d[d.len() - 4..]);
        assert_eq!(rebirth_sum(&out).unwrap().to_le_bytes(), out[out.len() - 4..]);
        assert!(doc.view.pointer("/Marks/The Lost/The Lamb").is_some() && doc.view.pointer("/Marks/Lilith").is_none());
    }

    #[test]
    fn every_mark_has_a_counter_of_its_own() {
        for count in [95, AFTERBIRTH, AFTERBIRTH_PLUS, REPENTANCE] {
            let (who, what) = marks(count);
            let mut seen: Vec<usize> = COUNTERS.iter().filter_map(|c| counter(count, c.1)).filter(|&n| n < count).collect();
            for m in 0..what {
                seen.extend((0..who).map(|c| mark(count, c, m)));
            }
            assert!(seen.iter().all(|&n| n < count), "{count}");
            let n = seen.len();
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(seen.len(), n, "{count}: two values share a place");
        }
        assert_eq!((mark(REPENTANCE, 14, 9), mark(REPENTANCE, 16, 0), mark(REPENTANCE, 33, 9), mark(REPENTANCE, 33, 11)), (213, 215, 422, 490));
        assert_eq!((mark(AFTERBIRTH, 12, 8), mark(95, 10, 5)), (147, 91));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
