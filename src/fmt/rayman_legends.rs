//! Rayman Legends on the PS Vita (`RaymanSave_0.bin`, which begins with its own name) and the Definitive Edition on the Switch
//! (`slot-000.sav`): a head with CRCs, then big-endian lists: the levels with the Teensies in each,
//! what was done in the last game, and the player's records. The order of the values is from
//! Rayman Control Panel and BinarySerializer.UbiArt (MIT).

use super::bytes::{be32_or_0, le32_or_0, put32};
use super::crc32_bzip2;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND_VITA: &str = "Rayman Legends (PS Vita) save";
pub const KIND_SWITCH: &str = "Rayman Legends: Definitive Edition save";

const VITA_SIZE: usize = 0x10_0000;
const VITA_DATA: usize = 0x190;
const SWITCH_DATA: usize = 0x8C;
/// What the game calls the class of a level's record.
const LEVEL: u32 = 0xC0E0_FDF1;

#[derive(Clone, Copy, PartialEq)]
enum Edition {
    Vita,
    Switch,
}

/// Which edition it is, when its checksums are right.
fn edition(d: &[u8]) -> Option<Edition> {
    if d.len() == VITA_SIZE && d.starts_with(b"RaymanSave_") {
        let data = d.get(VITA_DATA..VITA_DATA.checked_add(le32_or_0(d, 0x180) as usize)?)?;
        return (data.len() > 100 && le32_or_0(d, 0x184) == crc32_bzip2(data)).then_some(Edition::Vita);
    }
    // One, and the class of the first level behind the number of levels.
    let sure = d.len() > 0x1000 && d.len() < VITA_SIZE && be32_or_0(d, SWITCH_DATA) == 1 && be32_or_0(d, SWITCH_DATA + 8) == LEVEL;
    (sure && le32_or_0(d, 0x84) == crc32_bzip2(&d[SWITCH_DATA..]) && le32_or_0(d, 0x88) == crc32_bzip2(&d[..0x88])).then_some(Edition::Switch)
}

fn seal(d: &mut Vec<u8>) {
    if d.len() == VITA_SIZE {
        let sum = crc32_bzip2(&d[VITA_DATA..VITA_DATA + le32_or_0(d, 0x180) as usize]);
        put32(d, 0x184, sum);
    } else {
        let sum = crc32_bzip2(&d[SWITCH_DATA..]);
        put32(d, 0x84, sum);
        let sum = crc32_bzip2(&d[..0x88]);
        put32(d, 0x88, sum);
    }
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn number(&mut self) -> Option<u32> {
        let b = self.d.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(be32_or_0(b, 0))
    }

    fn skip(&mut self, numbers: usize) -> Option<()> {
        self.at += numbers * 4;
        (self.at <= self.d.len()).then_some(())
    }

    fn text(&mut self) -> Option<&[u8]> {
        let size = self.number()? as usize;
        let t = self.d.get(self.at..self.at.checked_add(size)?)?;
        self.at += size;
        Some(t)
    }

    fn many(&mut self, mut one: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        for _ in 0..self.number()? {
            one(self)?;
        }
        Some(())
    }
}

/// Where a level keeps whether it's completed, and whether each of its Teensies is free.
struct Level {
    completed: usize,
    teensies: Vec<usize>,
}

struct Save {
    levels: Vec<Level>,
    lums: u32,
    rank: u32,
    /// Diamond, gold, silver and bronze.
    cups: [u32; 4],
}

fn level(r: &mut Reader, edition: Edition) -> Option<Level> {
    let switch = edition == Edition::Switch;
    (r.number()? == LEVEL).then_some(())?;
    // An empty word and the number of its name, then lums and distance (Switch), and the best time.
    r.skip(if switch { 5 } else { 4 })?;
    let mut teensies = vec![];
    r.many(|r| {
        r.text()?;
        r.text()?;
        r.skip(2)?;
        teensies.push(r.at);
        (r.number()? < 2).then_some(())?;
        r.skip(2)
    })?;
    // The cup and the medals.
    r.skip(2)?;
    let completed = r.at;
    (r.number()? < 2).then_some(())?;
    r.skip(if switch { 4 } else { 3 })?;
    if switch {
        r.many(|r| {
            r.many(|r| {
                r.text()?;
                r.skip(1)
            })?;
            r.text()?;
            r.skip(1)
        })?;
        r.skip(1)?;
    }
    Some(Level { completed, teensies })
}

fn read(d: &[u8], edition: Edition) -> Option<Save> {
    let switch = edition == Edition::Switch;
    let mut r = Reader { d, at: if switch { SWITCH_DATA } else { VITA_DATA } };
    r.skip(1)?;
    let mut levels = vec![];
    r.many(|r| {
        levels.push(level(r, edition)?);
        Some(())
    })?;
    // What is kept of the last game.
    r.many(|r| r.skip(1))?;
    r.many(|r| r.skip(1))?;
    if switch {
        r.many(|r| r.skip(2))?;
    }
    r.many(|r| r.skip(1))?;
    r.many(|r| r.skip(1))?;
    let lums = r.number()?;
    r.skip(if switch { 2 } else { 4 })?;
    if switch {
        r.text()?;
    }
    r.text()?;
    let rank = r.number()?;
    r.skip(3)?;
    let cups = [r.number()?, r.number()?, r.number()?, r.number()?];
    Some(Save { levels, lums, rank, cups })
}

pub fn looks(d: &[u8]) -> bool {
    edition(d).is_some_and(|e| read(d, e).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let ed = edition(d).ok_or(problem!(OtherFile, "not a Rayman Legends save"))?;
    let save = read(d, ed).ok_or(problem!(OtherFile, "not a Rayman Legends save"))?;
    let mut b = Builder::new(d);
    b.big_endian = true;
    let free = save.levels.iter().flat_map(|l| &l.teensies).filter(|at| be32_or_0(d, **at) == 1).count();
    b.info(&["Rayman", tx("Lums")], save.lums);
    b.info(&["Rayman", tx("Awesomeness level")], save.rank);
    b.info(&["Rayman", tx("Teensies freed")], free);
    for (name, n) in [tx("Diamond cups"), tx("Gold cups"), tx("Silver cups"), tx("Bronze cups")].into_iter().zip(save.cups) {
        b.info(&["Rayman", name], n);
    }
    // Challenges and levels nobody has been to have no Teensies.
    for (i, l) in save.levels.iter().enumerate().filter(|(_, l)| !l.teensies.is_empty()) {
        let row = format!("Level {}", i + 1);
        b.tick(&["Levels", &row, "Completed"], l.completed, Kind::U32, 0);
        for (n, at) in l.teensies.iter().enumerate() {
            b.tick(&["Levels", &row, &format!("Teensy {}", n + 1)], *at, Kind::U32, 0);
        }
    }
    b.big_endian = false;
    Ok(b.finish(if ed == Edition::Switch { KIND_SWITCH } else { KIND_VITA }, Checksum::Custom(seal)).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(edition: Edition) -> Vec<u8> {
        let switch = edition == Edition::Switch;
        let mut d = vec![];
        let mut n = |list: &[u32]| d.extend(list.iter().flat_map(|x| x.to_be_bytes()));
        n(&[1, 2]);
        for free in [1, 0] {
            n(&[LEVEL, 0, 77]);
            n(if switch { &[50, 0, 0] } else { &[0, 0] });
            n(&[1, 0, 4, 0x6B69_6E67, 0, 0, free, 3, 4]);
            n(&[7, 7, free, 1, 0, 0]);
            if switch {
                n(&[0, 1, 1, 0, 9, 0, 9, 0]);
            }
        }
        n(&[0, 1, 0]);
        if switch {
            n(&[1, 2, 3]);
        }
        n(&[1, 5, 1, 0, 1234, 0, 0]);
        n(if switch { &[4, 0x6162_6364] } else { &[0, 9] });
        n(&[0, 10, 1, 0, 0, 4, 3, 2, 1]);
        n(&[0; 1100]);
        let mut head = vec![0; if switch { SWITCH_DATA } else { VITA_DATA }];
        if !switch {
            head[..16].copy_from_slice(b"RaymanSave_0.bin");
            put32(&mut head, 0x180, d.len() as u32);
        }
        head.extend(d);
        if !switch {
            head.resize(VITA_SIZE, 0);
        }
        seal(&mut head);
        head
    }

    #[test]
    fn both_editions_open_and_free_a_teensy() {
        for edition in [Edition::Vita, Edition::Switch] {
            let d = sample(edition);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Rayman"], serde_json::json!({"Lums": 1234, "Awesomeness level": 10, "Teensies freed": 1, "Diamond cups": 4, "Gold cups": 3, "Silver cups": 2, "Bronze cups": 1}));
            assert_eq!(doc.view["Levels"]["Level 2"], serde_json::json!({"Completed": false, "Teensy 1": false}));
            doc.set("/Levels/Level 2/Teensy 1", true.into()).unwrap();
            let new = doc.to_bytes().unwrap();
            assert_eq!(new.len(), d.len());
            assert_eq!(parse(&new).unwrap().view["Rayman"]["Teensies freed"], 2);
        }
        crate::edit_fuzz::edits_hold("rayman legends", &sample(Edition::Switch), 20);
    }

    #[test]
    fn damage_is_refused() {
        let mut d = sample(Edition::Switch);
        assert!(!looks(&d[..d.len() - 1]) && !looks(&[0; 0x3000]) && !looks(&vec![0; VITA_SIZE]));
        d[0x200] ^= 1;
        assert!(!looks(&d));
        // Every number may be anything when the checksums are right.
        for at in (SWITCH_DATA..SWITCH_DATA + 200).step_by(4) {
            let mut d = sample(Edition::Switch);
            d[at..at + 4].fill(0xFF);
            seal(&mut d);
            let _ = parse(&d);
        }
    }
}
