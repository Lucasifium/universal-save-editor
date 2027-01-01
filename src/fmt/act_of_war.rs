//! Act of War: Direct Action saves (`.sav`): objects whose classes, properties and texts are
//! listed in tables at the end of the file. A camp holds its resources, a kind and an amount each,
//! and then says whose camp it is.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Act of War save";
/// The file's size without its 32 bytes of header, three times over.
const HEADER: usize = 32;
/// The places of the tables, at the end: classes, properties, two more, a count and the texts.
const TABLES: usize = 24;
const AMOUNT: &[u8] = b"QuantiteRessource";
const GROUP: &[u8] = b"RessourceGroup";
const CAMP: &[u8] = b"Camp";
/// The game's own names of the money and of the person playing.
const MONEY: &[u8] = b"petrole\0";
const PLAYER: &[u8] = b"joueur\0";
const TEXT: u32 = 0x2C;
const INT: u32 = 0;
const SHORT: u32 = 0x21;
/// How far after its resources a camp's owner can stand.
const REACH: usize = 400;
const MOST: i64 = OPEN;

pub fn looks(d: &[u8]) -> bool {
    let size = d.len().checked_sub(HEADER).and_then(|n| u32::try_from(n).ok());
    size.is_some_and(|n| n > 0 && (0..3).all(|i| u32_at(d, 4 * i) == Some(n))) && u32_at(d, 12) == Some(16)
}

/// The number and class of every property called `name`.
fn properties(table: &[u8], name: &[u8]) -> Vec<(u32, u32)> {
    let entry = [&(name.len() as u32).to_le_bytes(), name].concat();
    memchr::memmem::find_iter(table, &entry).filter_map(|at| Some((u32_at(table, at.checked_sub(8)?)?, u32_at(table, at - 4)?))).collect()
}

/// The number of a text that is in the table once.
fn text(table: &[u8], name: &[u8]) -> Option<u32> {
    let mut found = memchr::memmem::find_iter(table, name);
    let at = found.next().filter(|_| found.next().is_none())?;
    u32_at(table, at.checked_sub(4)?)
}

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|n| n.to_le_bytes()).collect()
}

/// Where the player's money stands, and what it is written as.
fn money(d: &[u8]) -> Option<(usize, Kind)> {
    let end = d.len() - TABLES;
    let [classes, first, last, texts] = [0, 4, 8, 20].map(|i| u32_at(d, end + i).map_or(usize::MAX, |n| n as usize));
    let (names, texts) = (d.get(first..last)?, d.get(texts..end)?);
    let objects = d.get(..classes.min(first))?;
    let &[(amount, class)] = &properties(names, AMOUNT)[..] else { return None };
    let (group, _) = properties(names, GROUP).into_iter().find(|p| p.1 == class)?;
    let camps = properties(names, CAMP);
    let (money, player) = (text(texts, MONEY)?, text(texts, PLAYER)?);
    let start = bytes(&[class, TEXT, group, money]);
    let mut found = memchr::memmem::find_iter(objects, &start).filter_map(|at| {
        let kind = match (u32_at(objects, at + 16)?, u32_at(objects, at + 20)?) {
            (INT, p) if p == amount => Kind::I32,
            (SHORT, p) if p == amount => Kind::U16,
            _ => return None,
        };
        let after = &objects[at + 24..objects.len().min(at + 24 + REACH)];
        let owner = camps.iter().filter_map(|c| memchr::memmem::find(after, &bytes(&[TEXT, c.0]))).min()?;
        (u32_at(after, owner + 8)? == player).then_some((at + 24, kind))
    });
    found.next().filter(|_| found.next().is_none())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (at, kind) = money(d).ok_or(problem!(Missing, "the player's camp was not found"))?;
    let mut b = Builder::new(d);
    b.ranged(&["Money"], at, kind, 0, MOST).ok_or(problem!(CutOff))?;
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn camp(owner: u32, money: &[u8]) -> Vec<u8> {
        [bytes(&[54, TEXT, 113, 416]), money.to_vec(), bytes(&[54, TEXT, 113, 418, SHORT, 114]), vec![0xD4, 0x30], vec![1; 30], bytes(&[TEXT, 107, owner]), vec![2; 500]].concat()
    }

    fn save(camps: &[Vec<u8>]) -> Vec<u8> {
        let mut d = vec![0; HEADER];
        d[12] = 16;
        d.extend(camps.concat());
        let classes = d.len() as u32;
        d.extend(b"classes");
        let first = d.len() as u32;
        for (id, class, name) in [(107, 52, CAMP), (113, 54, GROUP), (114, 54, AMOUNT)] {
            d.extend(bytes(&[id, class, name.len() as u32]));
            d.extend(name);
        }
        let last = d.len() as u32;
        for (id, name) in [(384u32, &b"objectifs\0"[..]), (386, PLAYER), (416, MONEY), (418, b"sommeprisonier\0")] {
            d.extend(id.to_le_bytes());
            d.extend(name);
        }
        d.extend(bytes(&[classes, first, last, last, 421, last]));
        let size = (d.len() - HEADER) as u32;
        d[..12].copy_from_slice(&bytes(&[size; 3]));
        d
    }

    #[test]
    fn changes_the_players_money() {
        let int = |n: u32| bytes(&[INT, 114, n]);
        let short = |n: u16| [bytes(&[SHORT, 114]), n.to_le_bytes().to_vec()].concat();
        for (now, edited, most) in [(short(44_600), short(60_000), 65_535), (int(44_600), int(60_000), MOST)] {
            let d = save(&[camp(384, &int(99_976_050)), camp(386, &now)]);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            crate::edit_fuzz::edits_hold("sample", &d, 30);
            assert_eq!(doc.view, json!({"Money": 44_600}));
            assert!(doc.set("/Money", json!(most + 1)).is_err());
            doc.set("/Money", json!(60_000)).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), save(&[camp(384, &int(99_976_050)), camp(386, &edited)]));
        }
    }

    #[test]
    fn leaves_other_files_alone() {
        assert!(parse(&save(&[camp(384, &bytes(&[INT, 114, 5]))])).is_err());
        let d = save(&[camp(386, &bytes(&[INT, 114, 5]))]);
        for n in 0..d.len() {
            assert!(!looks(&d[..n]));
            let mut cut = d[..n].to_vec();
            if n > HEADER {
                let size = (n - HEADER) as u32;
                cut[..12].copy_from_slice(&bytes(&[size; 3]));
                assert!(!looks(&cut) || parse(&cut).is_err(), "{n}");
            }
        }
    }
}
