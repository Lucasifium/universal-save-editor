//! Dungeon Defenders heroes (`DunDefHeroes.dun`): version 34, the game's build, the unpacked
//! size, the size of the rest, its CRC-32/BZIP2, then one Unreal Engine 3 compressed chunk. A
//! hero's level, the ten places points go to and the experience stand a fixed way in front of
//! the name, which the name of the hero's class follows.

use super::bytes::{i32_at, size_at, u32_at};
use super::fields::{unique, Builder, Checksum, Kind, OPEN};
use super::sums::crc32_bzip2;
use super::ue3pkg::{chunk, pack_chunk};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Dungeon Defenders heroes";
const HEAD: usize = 0x14;
const CLASS: &[u8] = b"DunDefPlayers.HeroTemplate";
/// From the level to the length of the name.
const BACK: usize = 0x7B;
const POINTS: usize = 10;

/// The name whose length is at the found place, right in front of `end`.
fn name_before(d: &[u8], end: usize) -> Option<(usize, String)> {
    (1..=64i32).find_map(|n| {
        let plain = end.checked_sub(n as usize + 4).filter(|&at| i32_at(d, at) == Some(n)).map(|at| (at, String::from_utf8_lossy(&d[at + 4..end - 1]).into_owned()));
        plain.filter(|_| d[end - 1] == 0).or_else(|| {
            let at = end.checked_sub(2 * n as usize + 4).filter(|&at| i32_at(d, at) == Some(-n))?;
            let wide: Vec<u16> = d[at + 4..end - 2].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            Some((at, String::from_utf16_lossy(&wide)))
        })
    })
}

/// Each hero's name and class, and where the level is.
fn heroes(d: &[u8]) -> Vec<(String, String, usize)> {
    memchr::memmem::find_iter(d, CLASS)
        .filter_map(|class| {
            let (at, name) = name_before(d, class.checked_sub(4)?)?;
            let level = at.checked_sub(BACK).filter(|&p| p > 0 && d[p - 1] == 1)?;
            let sound = u32_at(d, level).is_some_and(|n| (1..=100).contains(&n)) && (1..=POINTS).all(|i| u32_at(d, level + 4 * i).is_some_and(|n| n <= 400));
            let class = d[class + CLASS.len()..].iter().take(24).take_while(|b| b.is_ascii_alphanumeric()).map(|&b| b as char).collect();
            (sound && !name.is_empty()).then_some((name, class, level))
        })
        .collect()
}

fn unpack(d: &[u8]) -> Option<(Vec<u8>, usize)> {
    let (raw, block, end) = chunk(d, HEAD)?;
    (end == d.len()).then_some((raw, block))
}

fn pack(outer: &[u8], raw: &[u8]) -> Vec<u8> {
    let mut out = outer[..HEAD].to_vec();
    pack_chunk(raw, unpack(outer).map_or(0x20000, |u| u.1), &mut out);
    let size = (out.len() - HEAD) as u32;
    let sum = crc32_bzip2(&out[HEAD..]);
    out[12..16].copy_from_slice(&size.to_le_bytes());
    out[16..20].copy_from_slice(&sum.to_le_bytes());
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&[0x22, 0, 0, 0]) && size_at(d, 12) == d.len().checked_sub(HEAD) && d.get(HEAD..HEAD + 4) == Some(&[0xC1, 0x83, 0x2A, 0x9E]) && u32_at(d, 16) == Some(crc32_bzip2(&d[HEAD..]))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = Some(d).filter(|d| looks(d)).and_then(unpack).ok_or(problem!(OtherFile, "Not a Dungeon Defenders save"))?.0;
    let mut b = Builder::new(&raw);
    let mut names = vec![];
    for (name, class, at) in heroes(&raw) {
        let name = unique(&mut names, &name);
        // The classes are named after their first costume.
        b.info(&["Heroes", &name, "Class"], if class == "Recruit" { "Monk" } else if class == "Initiate" { "Huntress" } else { &class });
        b.ranged(&["Heroes", &name, "Level"], at, Kind::U32, 1, 100);
        b.ranged(&["Heroes", &name, "Experience"], at + 4 + 4 * POINTS, Kind::U32, 0, OPEN);
        for (i, label) in
            [tx("Hero health"), tx("Hero speed"), tx("Hero damage"), tx("Casting rate"), tx("Ability 1"), tx("Ability 2"), tx("Tower health"), tx("Tower attack rate"), tx("Tower damage"), tx("Tower range")].into_iter().enumerate()
        {
            b.ranged(&["Heroes", &name, label], at + 4 + 4 * i, Kind::U32, 0, 70);
        }
    }
    b.inside(d, pack);
    let doc = b.finish(KIND, Checksum::None);
    if doc.view.get("Heroes").is_none() {
        return Err(problem!(NoPlayer, "No heroes were found in this save").into());
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut raw = vec![0; 0x100];
        for (name, wide, points) in [("Ada", false, [19u32, 0, 0, 0, 0, 0, 70, 70, 70, 70]), ("Bo", true, [3, 1, 0, 0, 0, 70, 15, 32, 2, 70])] {
            let at = raw.len();
            raw.push(1);
            raw.extend([70].iter().chain(&points).chain(&[3_279_707, 0]).flat_map(|n: &u32| n.to_le_bytes()));
            raw.resize(at + 1 + BACK, 0);
            if wide {
                raw.extend((-(name.len() as i32 + 1)).to_le_bytes());
                raw.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
            } else {
                raw.extend((name.len() as u32 + 1).to_le_bytes());
                raw.extend(name.as_bytes());
                raw.push(0);
            }
            raw.extend((CLASS.len() as u32 + 7).to_le_bytes());
            raw.extend(CLASS);
            raw.extend(b"Squire\0");
            raw.resize(raw.len() + 300, 0);
        }
        let mut head = [0x22u32, 30663, raw.len() as u32, 0, 0].iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<_>>();
        head.extend([0; 4]);
        pack(&head, &raw)
    }

    #[test]
    fn points_change() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Heroes"]["Ada"]["Tower range"], 70);
        assert_eq!(doc.view["Heroes"]["Bo"]["Experience"], 3_279_707);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Heroes/Bo/Tower damage", json!(70)).unwrap();
        assert!(doc.set("/Heroes/Bo/Level", json!(101)).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(reader::fmt::parse_binary(&out).unwrap().view, doc.view);
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample();
        *d.last_mut().unwrap() ^= 1;
        assert!(!looks(&d));
        assert!(!looks(&d[..HEAD]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("DunDefHeroes.dun", &sample(), 30);
    }
}
