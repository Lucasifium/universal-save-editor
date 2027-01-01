//! Gun Metal (`data\SavedGames\<number>`): 256 KB, almost all of it zeros, under a key of 1591
//! bytes that repeats. The byte seen most often at each place of the key is the key itself.
//! Under it: the name, the date, the missions unlocked, the best time of each mission in seconds
//! and a CRC-32 (highest bit first) of everything before it.

use super::bytes::{le32_or_0, put32};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Gun Metal save";
const SIZE: usize = 0x40000;
const KEY: usize = 1591;
const MAGIC: [u8; 4] = [0x93, 0xE2, 0xCB, 0x9A];
const UNLOCKED: usize = 0x94;
const TIMES: usize = 0xC8;
const MISSIONS: usize = 14;
/// 950 hours: the time of a mission that wasn't finished.
const NO_TIME: u32 = 3_420_000;
const SUM: usize = 0x130;

fn key(d: &[u8]) -> Vec<u8> {
    (0..KEY)
        .map(|i| {
            let mut seen = [0u16; 256];
            d[i..].iter().step_by(KEY).for_each(|b| seen[*b as usize] += 1);
            (0..=u8::MAX).max_by_key(|b| seen[*b as usize]).unwrap_or(0)
        })
        .collect()
}

fn turn(d: &[u8], key: &[u8]) -> Vec<u8> {
    d.iter().zip(key.iter().cycle()).map(|(b, k)| b ^ k).collect()
}

fn sum(open: &[u8]) -> u32 {
    super::crc32_msb(0, &open[..SUM]) ^ 0xCDBA_2D86
}

fn open(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() != SIZE {
        return None;
    }
    let open = turn(d, &key(d));
    (open[0x90..0x94] == MAGIC && le32_or_0(&open, SUM) == sum(&open)).then_some(open)
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let open = open(d).ok_or(problem!(OtherFile, "not a Gun Metal save"))?;
    let mut b = Builder::new(&open);
    b.inside(d, |outer, open| turn(open, &key(outer)));
    let name: Vec<u16> = open[..0x80].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    b.info(&["Name"], String::from_utf16_lossy(&name));
    b.ranged(&["Campaign", "Missions unlocked"], UNLOCKED, Kind::U32, 1, MISSIONS as i64);
    for i in 0..MISSIONS {
        let at = TIMES + i * 4;
        if le32_or_0(&open, at) < NO_TIME {
            b.ranged(&[tx("Best times"), &format!("Mission {}", i + 1)], at, Kind::U32, 1, 359_999);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(|open| {
        let sum = sum(open);
        put32(open, SUM, sum);
    })))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[0] = b'A';
        d[0x90..0x94].copy_from_slice(&MAGIC);
        put32(&mut d, UNLOCKED, 3);
        (0..MISSIONS).for_each(|i| put32(&mut d, TIMES + i * 4, if i < 2 { 300 } else { NO_TIME }));
        let sum = sum(&d);
        put32(&mut d, SUM, sum);
        turn(&d, &(0..KEY).map(|i| (i * 7) as u8).collect::<Vec<_>>())
    }

    #[test]
    fn missions_and_times_round_trip() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Best times"], serde_json::json!({ "Mission 1": 300, "Mission 2": 300 }));
        doc.set("/Campaign/Missions unlocked", 14.into()).unwrap();
        doc.set("/Best times/Mission 2", 90.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert!(!looks(&d[1..]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
