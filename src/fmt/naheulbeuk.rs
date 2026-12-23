//! The Dungeon of Naheulbeuk saves (`Game_<name>.sav`): two Odin objects behind their sizes (the
//! version and what the menu shows), then a gzip stream to the end of the file. In the stream the
//! world and the game's own data follow the same way. A world has millions of values, so only the
//! party is read: its purse, and the characters after it that have earned experience.
//! Worked out from public saves.

use super::fields::{read, Builder, Checksum, Kind};
use super::spans::u32_at;
use crate::tree::TreeDoc;
use memchr::memmem;
use std::io::{Read, Write};

pub const KIND: &str = "The Dungeon of Naheulbeuk save";
const FORMAT: &[u8] = b"GameSave.GameFormatter+Format";
/// An Odin object of the type `World`, behind its size.
const WORLD: &[u8] = b"\x02/\0\0\0\0\0\x16\0\0\0World, Assembly-CSharp";
const MOST: u64 = 400 << 20;
const MOST_HEROES: usize = 16;

/// Where the gzip stream starts.
fn stream(d: &[u8]) -> Option<usize> {
    if d.get(19..19 + FORMAT.len())? != FORMAT {
        return None;
    }
    let mut at = 0usize;
    for _ in 0..2 {
        let size = u64::from_le_bytes(d.get(at..at.checked_add(8)?)?.try_into().ok()?);
        at = at.checked_add(8)?.checked_add(usize::try_from(size).ok()?)?;
    }
    (d.get(at..at.checked_add(3)?)? == [0x1F, 0x8B, 8]).then_some(at)
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let at = stream(d)?;
    let mut out = vec![];
    flate2::read::GzDecoder::new(&d[at..]).take(MOST + 1).read_to_end(&mut out).ok()?;
    (out.len() as u64 <= MOST && looks(&out)).then_some(out)
}

/// Puts `d` back into the file it came from.
pub fn pack(old: &[u8], d: &[u8]) -> Result<Vec<u8>, String> {
    if open(old).is_some_and(|x| x == d) {
        return Ok(old.to_vec());
    }
    let at = stream(old).ok_or("the save has no packed part")?;
    let mut z = flate2::write::GzEncoder::new(old[..at].to_vec(), flate2::Compression::default());
    z.write_all(d).map_err(|e| e.to_string())?;
    z.finish().map_err(|e| e.to_string())
}

pub fn looks(d: &[u8]) -> bool {
    d.get(8..).is_some_and(|d| d.starts_with(WORLD))
}

/// Where the number called `name` is, from `from` on: a tag, the width of the letters, the name.
fn number(d: &[u8], name: &str, from: usize, to: usize) -> Option<usize> {
    let key = [&[0x17, 0][..], &(name.len() as u32).to_le_bytes(), name.as_bytes()].concat();
    let at = from + memmem::find(d.get(from..to)?, &key)? + key.len();
    (at + 4 <= to).then_some(at)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    party(d).ok_or_else(|| "no party in this save".to_string())
}

fn party(d: &[u8]) -> Option<TreeDoc> {
    if !looks(d) {
        return None;
    }
    // Merchants and chests have a purse too, but only the party has the Randomia gauge behind it.
    let gauge = memmem::find(d, b"m_randomiaGauge")?;
    let mut gold = number(d, "m_gold", gauge.checked_sub(100)?, gauge)?;
    while let Some(next) = number(d, "m_gold", gold, gauge) {
        gold = next;
    }
    let mut b = Builder::new(d);
    let most = |at: usize, usual: i64| read(d, at, Kind::I32, false).and_then(|v| v.as_i64()).unwrap_or(0).max(usual);
    b.ranged(&["Gold"], gold, Kind::I32, 0, most(gold, 999_999))?;
    let end = number(d, "m_gold", gauge, d.len()).unwrap_or(d.len());
    let (mut at, mut n) = (gauge, 0);
    while let Some(level) = number(d, "m_currentLevel", at, end) {
        // The five numbers follow each other without a gap.
        let xp = level + 4 + 6 + "m_currentXp".len();
        let stats = xp + 4 + 6 + "m_statsPoints".len();
        let active = stats + 4 + 6 + "m_activeSkillPoints".len();
        let passive = active + 4 + 6 + "m_passiveSkillPoints".len();
        for (name, place) in [("m_currentXp", xp), ("m_statsPoints", stats), ("m_activeSkillPoints", active), ("m_passiveSkillPoints", passive)] {
            (number(d, name, level, end)? == place).then_some(())?;
        }
        at = passive;
        if u32_at(d, xp)? == 0 {
            continue;
        }
        n += 1;
        if n > MOST_HEROES {
            break;
        }
        let hero = format!("Hero {n}");
        b.info(&["Party", &hero, "Level"], u32_at(d, level)?);
        // A hero without experience would drop out of the list.
        for (name, place, least, usual) in [("Experience", xp, 1, 999_999), ("Attribute points", stats, 0, 99), ("Active skill points", active, 0, 99), ("Passive skill points", passive, 0, 99)] {
            b.ranged(&["Party", &hero, name], place, Kind::I32, least, most(place, usual))?;
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, v: i32) -> Vec<u8> {
        [&[0x17, 0][..], &(name.len() as u32).to_le_bytes(), name.as_bytes(), &v.to_le_bytes()].concat()
    }

    fn hero(level: i32, xp: i32, points: i32) -> Vec<u8> {
        [entry("m_currentLevel", level), entry("m_currentXp", xp), entry("m_statsPoints", 2), entry("m_activeSkillPoints", points), entry("m_passiveSkillPoints", 1), vec![5; 9]].concat()
    }

    fn world(gold: i32, points: i32) -> Vec<u8> {
        let gauge = b"\x01\0\x0f\0\0\0m_randomiaGauge";
        [&[9; 8][..], WORLD, &entry("m_gold", 77), &[0; 120], &entry("m_gold", gold), &entry("m_weight", 3), gauge, &hero(3, 900, points), &hero(5, 0, 0), &hero(4, 1200, 0), &entry("m_gold", 8), &hero(9, 9, 9)].concat()
    }

    fn file(world: &[u8]) -> Vec<u8> {
        let first = [&[2, 0x2F, 0, 0, 0, 0, 0, 0x2E, 0, 0, 0][..], FORMAT].concat();
        let mut d = [&(first.len() as u64).to_le_bytes()[..], &first, &3u64.to_le_bytes(), b"abc"].concat();
        let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
        z.write_all(world).unwrap();
        d.extend(z.finish().unwrap());
        d
    }

    #[test]
    fn party_changes() {
        let d = world(500, 4);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Gold"], doc.view["Party"].as_object().unwrap().len()), (&500.into(), 2));
        assert_eq!(doc.view["Party"]["Hero 2"]["Experience"], 1200);
        assert!(doc.set("/Party/Hero 1/Active skill points", 100.into()).is_err());
        doc.set("/Gold", 9000.into()).unwrap();
        doc.set("/Party/Hero 1/Active skill points", 20.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), world(9000, 20));
        crate::edit_fuzz::edits_hold("made", &d, 30);
    }

    #[test]
    fn stream_goes_both_ways() {
        let d = file(&world(500, 4));
        let body = open(&d).unwrap();
        assert_eq!(body, world(500, 4));
        assert_eq!(pack(&d, &body).unwrap(), d);
        let new = pack(&d, &world(501, 4)).unwrap();
        assert_eq!(open(&new).unwrap(), world(501, 4));
        for n in 0..d.len() {
            assert!(open(&d[..n]).is_none());
        }
    }

    #[test]
    fn damage_is_refused() {
        let d = world(500, 4);
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
            let mut bad = d.clone();
            bad[n] ^= 0xFF;
            let _ = parse(&bad);
        }
    }
}
