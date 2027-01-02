//! Blur's `blursave`: a mark, the size of the profile, the size of its zlib data and that data,
//! which has no last block. Records stand behind lists that grow, so they are looked for: the fan
//! level is 60 bytes before the list of the nine groups, whose first entry is always the same.
//!
//! The places and what they mean are from blursave-editor by ZR1Legend (MIT).

use super::super::bytes::{put32, u32_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::tree::TreeDoc;
use flate2::{write::ZlibEncoder, Compression, Decompress, FlushDecompress};
use std::io::Write;

const KIND: &str = "Blur save";
const MARK: &[u8] = &[0x37, 0xE3, 0xCD, 0xAB];
const HEAD: usize = 12;
const MOST: usize = 1 << 20;
/// The first entry of the list of groups, which is sorted by number.
const FIRST_GROUP: [u8; 4] = [0x73, 0xA9, 0x17, 0x3F];
const LEVEL_BEFORE: usize = 60;
const RECORD: usize = 24;
/// The fans at which each level starts. The game works the level out from them.
const LEVELS: [u32; 25] = [
    0, 700, 3350, 6300, 9500, 14_300, 18_450, 22_880, 27_500, 32_600, 37_950, 43_450, 53_900, 60_600, 67_700, 75_100, 82_800, 90_850, 99_250,
    116_900, 126_750, 136_750, 147_150, 158_000, 170_300,
];
/// Seven for each group, the last one against its leader.
const EVENTS: [(u32, &str); 63] = [
    (0xEF354172, "Barcelona Oval, Race"),
    (0x1E87B247, "Amboy, Race"),
    (0xAA6745F8, "Brighton, Destruction"),
    (0x4254CDC2, "LA Docks, Race"),
    (0x44F9B413, "Amboy, Race"),
    (0xB263E5B8, "LA River, Destruction"),
    (0x4D1751A5, "Brighton, One-on-One"),
    (0x9EA337AD, "LA Downtown, Checkpoint"),
    (0x99D6CF50, "LA River, Race"),
    (0x0B5D6CB2, "Tokyo Shutoko, Race"),
    (0xC55BCE99, "San Francisco Sausalito, Race"),
    (0x24187316, "LA Docks, Checkpoint"),
    (0x78621F57, "Barcelona Oval, Race"),
    (0x0CC2DD80, "Barcelona Gracia, One-on-One"),
    (0x6F013062, "LA Downtown, Race"),
    (0xADE357FE, "LA Docks, Destruction"),
    (0xF90FA36C, "Brighton, Race"),
    (0x31E2A104, "Amboy, Checkpoint"),
    (0x47989751, "Barcelona Gracia, Race"),
    (0xCDA63559, "LA Docks, Checkpoint"),
    (0xBF40A8B5, "LA River, One-on-One"),
    (0xB54D06C1, "LA Downtown, Destruction"),
    (0x7FBE7E01, "Barcelona Gracia, Destruction"),
    (0x94310AE9, "LA Docks, Race"),
    (0xCD17A6AD, "LA River, Destruction"),
    (0x2264956E, "Barcelona Gracia, Race"),
    (0xE2818201, "Brighton, Destruction"),
    (0xCD34B0BC, "San Francisco Russian Hill, One-on-One"),
    (0x48BB7FA9, "LA Downtown, Race"),
    (0xD3A2711D, "Hollywood Hills, Destruction"),
    (0xD04BDA36, "Brighton, Race"),
    (0xFABA9C34, "Hackney, Checkpoint"),
    (0x41112B32, "Tokyo Shutoko, Destruction"),
    (0xD37FEA76, "Amboy, Race"),
    (0x5F091E46, "San Francisco Sausalito, One-on-One"),
    (0xCD042716, "Hollywood Hills, Checkpoint"),
    (0x49691210, "Hackney, Race"),
    (0xAD27B3F3, "San Francisco Russian Hill, Checkpoint"),
    (0x6618426D, "LA Downtown, Race"),
    (0x16A1A2C2, "Barcelona Gracia, Checkpoint"),
    (0x44283F59, "LA Downtown, Race"),
    (0xA6AC98C2, "New York Dumbo, One-on-One"),
    (0x9AFA635F, "Tokyo Shutoko, Race"),
    (0x76859E50, "LA Downtown, Destruction"),
    (0xFE43ACAC, "Hollywood Hills, Checkpoint"),
    (0x753F3A58, "Barcelona Oval, Race"),
    (0xB7FF2560, "Barcelona Gracia, Destruction"),
    (0xEE29CA4D, "New York Dumbo, Race"),
    (0xEE267352, "Mount Haruna, One-on-One"),
    (0x090B8BBE, "New York Dumbo, Race"),
    (0x1C383EF2, "Hollywood Hills, Destruction"),
    (0x07D5FF15, "Tokyo Shutoko, Race"),
    (0xEC70EE8C, "Mount Haruna, Checkpoint"),
    (0x26B57B5C, "San Francisco Russian Hill, Destruction"),
    (0xEF2B0920, "San Francisco Sausalito, Race"),
    (0x5B9FADDD, "Tokyo Shutoko, One-on-One"),
    (0x43654481, "LA Downtown, Race"),
    (0x2356E5DD, "San Francisco Sausalito, Race"),
    (0x9F3EF5CA, "Hackney, Race"),
    (0x6EE4761C, "Mount Haruna, Race"),
    (0x8B59DF4F, "New York Dumbo, Race"),
    (0x16B504F8, "Brighton, Race"),
    (0x3DE2682D, "Hollywood Hills, One-on-One"),
];

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if !d.starts_with(MARK) || u32_at(d, 8)? as usize != d.len() - HEAD {
        return None;
    }
    let size = u32_at(d, 4).filter(|n| *n as usize <= MOST)? as usize;
    let mut out = Vec::with_capacity(size + 1);
    Decompress::new(true).decompress_vec(&d[HEAD..], &mut out, FlushDecompress::Sync).ok()?;
    (out.len() == size).then_some(out)
}

fn pack(_: &[u8], profile: &[u8]) -> Vec<u8> {
    let mut out = [MARK, &[0; HEAD - MARK.len()]].concat();
    let mut z = ZlibEncoder::new(out, Compression::best());
    z.write_all(profile).and_then(|()| z.flush()).expect("writing to memory");
    out = z.get_ref().clone();
    put32(&mut out, 4, profile.len() as u32);
    let packed = (out.len() - HEAD) as u32;
    put32(&mut out, 8, packed);
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MARK) && d.len() < MOST && u32_at(d, 8).is_some_and(|n| n as usize + HEAD == d.len())
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let d = unpack(file).ok_or(ODD)?;
    let groups = d.windows(4).position(|w| w == FIRST_GROUP).filter(|at| *at >= LEVEL_BEFORE).ok_or(ODD)?;
    let fans = groups - LEVEL_BEFORE + 4;
    let mut b = Builder::new(&d);
    b.field(&["Player", "Fans"], fans, Kind::U32);
    b.moves(&["Player", "Fans"]);
    let has = u32_at(&d, fans).ok_or(ODD)?;
    b.info(&["Player", "Fan level"], LEVELS.iter().filter(|l| **l <= has).count());
    // The records of the events are in one list, sorted by their numbers.
    let mut sorted: Vec<u32> = EVENTS.iter().map(|e| e.0).collect();
    sorted.sort_unstable();
    let first = sorted[0].to_le_bytes();
    let list = (groups..(d.len() + 1).saturating_sub(RECORD * sorted.len()))
        .find(|at| d[*at..].starts_with(&first) && sorted.iter().enumerate().all(|(i, id)| u32_at(&d, at + i * RECORD) == Some(*id)))
        .ok_or(ODD)?;
    for (n, (id, name)) in EVENTS.iter().enumerate() {
        let at = list + RECORD * sorted.binary_search(id).map_err(|_| ODD)?;
        let row = format!("{:02}", n + 1);
        b.info(&["Events", &row, "Group"], n / 7 + 1);
        b.info(&["Events", &row, "Event"], *name);
        b.field(&["Events", &row, "Fans"], at + 4, Kind::U32);
        b.named(&["Events", &row, "Status"], at + 20, Kind::U8, &["Locked", "Available", "Played"]);
        b.named(&["Events", &row, "Place"], at + 21, Kind::U8, &["None", "3rd place", "2nd place", "1st place"]);
        b.named(&["Events", &row, "Difficulty"], at + 22, Kind::U8, &["None", "Easy", "Medium", "Hard"]);
        if n % 7 != 6 {
            b.tick(&["Events", &row, "Fan run"], at + 23, Kind::U8, 0);
        }
    }
    b.inside(file, pack);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_save() -> Vec<u8> {
        let mut d = vec![0; 40];
        d.extend(4u32.to_le_bytes());
        d.extend(6500u32.to_le_bytes());
        d.extend([0; LEVEL_BEFORE - 8]);
        d.extend(FIRST_GROUP);
        d.extend([0; 90]);
        let mut ids: Vec<u32> = EVENTS.iter().map(|e| e.0).collect();
        ids.sort_unstable();
        for id in ids {
            d.extend(id.to_le_bytes());
            d.extend(900u32.to_le_bytes());
            d.extend([0; 12]);
            d.extend([2, 3, 1, 1]);
        }
        d.extend([0; 30]);
        pack(&[], &d)
    }

    #[test]
    fn fans_and_events_change() {
        let d = a_save();
        assert!(looks(&d) && !looks(&d[..d.len() - 1]));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Player"]["Fan level"], 4);
        assert_eq!(doc.view["Events"]["01"]["Place"], "1st place");
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Player/Fans", 170_300.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Player"]["Fan level"], 25);
        crate::edit_fuzz::edits_hold("blursave", &d, 30);
    }
}
