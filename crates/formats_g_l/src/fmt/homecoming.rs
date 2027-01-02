//! Silent Hill: Homecoming saves for PC (`shv_save.bin`): a CRC-32 that starts from zero, a short
//! head and five saves of one size. What Alex carries is one line of text in each of them,
//! `name:loaded:spare:magazine,` for every item, in a room of 2,048 bytes.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Silent Hill: Homecoming save";
const SIZE: usize = 3_385_344;
const SLOTS: usize = 5;
const SLOT: usize = 0xA501B;
const HEAD: usize = 0x14;
const HEALTH: usize = 0x10EF;
const BAG: usize = 0x111B;
const BAG_ROOM: usize = 0x800;
/// Health only rises above 100 with serums; saves near the end hold this much.
const MOST_HEALTH: i64 = 150;

/// Things carried one by one, and how many of them a save near the end holds.
const SUPPLIES: [(&str, &str, i64); 3] =
    [("pill_bottle", tx("Health drinks"), 32), ("firstaid", tx("First aid kits"), 13), ("serum", tx("Serums"), 8)];
const GUNS: [(&str, &str); 3] =
    [("pistol", tx("Pistol ammo")), ("shotgun", tx("Shotgun ammo")), ("rifle", tx("Rifle ammo"))];
/// The numbers of one save, laid out behind the file while it is edited.
const NUMBERS: usize = 2 * (SUPPLIES.len() + GUNS.len());

fn slot(i: usize) -> usize {
    HEAD + i * SLOT
}

/// The text of what is carried, or nothing for a save that is not used.
fn bag(d: &[u8], i: usize) -> Option<&str> {
    let room = d.get(slot(i) + BAG..)?.get(..BAG_ROOM)?;
    let text = std::str::from_utf8(&room[..room.iter().position(|b| *b == 0)?]).ok()?;
    let whole = text.ends_with(',') && text[..text.len() - 1].split(',').all(|item| item.split(':').count() == 4);
    whole.then_some(text)
}

fn items(text: &str) -> impl Iterator<Item = (&str, Vec<&str>)> {
    text.split_terminator(',').map(|item| {
        let mut parts = item.split(':');
        (parts.next().unwrap_or(""), parts.collect())
    })
}

fn count(text: &str, name: &str) -> u16 {
    items(text).filter(|item| item.0 == name).count() as u16
}

/// Spare rounds and the size of the magazine of the gun in use: the first one of its name.
fn spare(text: &str, gun: &str) -> Option<(u16, u16)> {
    let (_, numbers) = items(text).find(|item| item.0 == gun)?;
    Some((numbers.get(1)?.parse().ok()?, numbers.get(2)?.parse().ok()?))
}

/// The line of text with `numbers` (supplies, then spare rounds) in place of its own.
fn rewrite(text: &str, numbers: &[u16]) -> String {
    let (supplies, rounds) = numbers.split_at(SUPPLIES.len());
    let mut list: Vec<String> = text.split_terminator(',').map(str::to_owned).collect();
    let named = |item: &str, name: &str| item.split(':').next() == Some(name);
    for ((name, ..), want) in SUPPLIES.iter().zip(supplies) {
        let have = count(text, name);
        for _ in have..*want {
            list.push(format!("{name}:0:0:0"));
        }
        for _ in *want..have {
            if let Some(last) = list.iter().rposition(|item| named(item, name)) {
                list.remove(last);
            }
        }
    }
    for ((name, _), want) in GUNS.iter().zip(rounds) {
        if spare(text, name).is_none_or(|(now, _)| now == *want) {
            continue;
        }
        if let Some(item) = list.iter_mut().find(|item| named(item, name)) {
            let mut parts: Vec<&str> = item.split(':').collect();
            let want = want.to_string();
            parts[2] = &want;
            *item = parts.join(":");
        }
    }
    list.iter().map(|item| format!("{item},")).collect()
}

fn seal(d: &[u8]) -> u32 {
    crate::fmt::crc32_raw(0, &d[4..])
}

fn put(outer: &[u8], open: &[u8]) -> Vec<u8> {
    let mut d = open[..SIZE].to_vec();
    for (i, numbers) in open[SIZE..].chunks_exact(NUMBERS).enumerate() {
        let Some(text) = bag(outer, i) else { continue };
        let numbers: Vec<u16> = numbers.chunks_exact(2).map(|n| u16::from_le_bytes([n[0], n[1]])).collect();
        let new = rewrite(text, &numbers);
        if new.len() >= BAG_ROOM {
            // No room for it: giving back nothing stops the save.
            return Vec::new();
        }
        if new != text {
            let room = &mut d[slot(i) + BAG..][..new.len().max(text.len()) + 1];
            room.fill(0);
            room[..new.len()].copy_from_slice(new.as_bytes());
        }
    }
    if d[..] != outer[..] {
        let crc = seal(&d);
        d[..4].copy_from_slice(&crc.to_le_bytes());
    }
    d
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d[4..8] == [14, 0, 0, 0] && (0..SLOTS).any(|i| bag(d, i).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if d.len() != SIZE || seal(d).to_le_bytes() != d[..4] {
        return Err(problem!(Checksum, "This Silent Hill: Homecoming save is damaged: its checksum does not match").into());
    }
    let mut open = d.to_vec();
    for i in 0..SLOTS {
        let text = bag(d, i).unwrap_or("");
        let supplies = SUPPLIES.iter().map(|(name, ..)| count(text, name));
        let rounds = GUNS.iter().map(|(name, _)| spare(text, name).map_or(0, |s| s.0));
        open.extend(supplies.chain(rounds).flat_map(u16::to_le_bytes));
    }
    let mut b = Builder::new(&open);
    b.inside(d, put);
    for (i, text) in (0..SLOTS).filter_map(|i| Some((i, bag(d, i)?))) {
        let row = format!("Slot {}", i + 1);
        let numbers = SIZE + i * NUMBERS;
        b.ranged(&["Saves", &row, "Health"], slot(i) + HEALTH, Kind::F32, 1, MOST_HEALTH);
        for (n, (name, label, most)) in SUPPLIES.iter().enumerate() {
            let most = (*most).max(count(text, name).into());
            b.ranged(&["Saves", &row, label], numbers + 2 * n, Kind::U16, 0, most);
        }
        for (n, (name, label)) in GUNS.iter().enumerate() {
            // The game itself never leaves more than two magazines to spare.
            if let Some((now, magazine)) = spare(text, name).filter(|s| s.1 > 0) {
                let most = (2 * i64::from(magazine)).max(now.into());
                b.ranged(&["Ammo", &row, label], numbers + 2 * (SUPPLIES.len() + n), Kind::U16, 0, most);
            }
        }
    }
    if b.is_empty() {
        return Err(problem!(Nothing, "There is no saved game in this file yet").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "barehands:0:0:0,pill_bottle:0:0:0,Flashlight:0:0:0,pill_bottle:0:0:0,serum:0:0:0,\
                        pistol:5:7:5,pistol:9:0:9,upgrade_pistol:12:0:12,";

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[4] = 14;
        for i in 0..2 {
            d[slot(i) + HEALTH..][..4].copy_from_slice(&41f32.to_le_bytes());
            d[slot(i) + BAG..][..TEXT.len()].copy_from_slice(TEXT.as_bytes());
        }
        let crc = seal(&d);
        d[..4].copy_from_slice(&crc.to_le_bytes());
        d
    }

    #[test]
    fn items_come_and_go_in_the_text() {
        let d = sample();
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view["Saves"].get("Slot 3").is_none() && doc.view["Ammo"]["Slot 1"].get("Shotgun ammo").is_none());
        doc.set("/Saves/Slot 1/Health drinks", 1.into()).unwrap();
        doc.set("/Saves/Slot 1/First aid kits", 2.into()).unwrap();
        doc.set("/Ammo/Slot 1/Pistol ammo", 10.into()).unwrap();
        doc.set("/Saves/Slot 2/Health", 100.0.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let want = "barehands:0:0:0,pill_bottle:0:0:0,Flashlight:0:0:0,serum:0:0:0,\
                    pistol:5:10:5,pistol:9:0:9,upgrade_pistol:12:0:12,firstaid:0:0:0,firstaid:0:0:0,";
        assert_eq!((bag(&out, 0), bag(&out, 1)), (Some(want), Some(TEXT)));
        let again = reader::fmt::parse_binary(&out).unwrap();
        assert_eq!((&again.view["Saves"]["Slot 1"]["First aid kits"], &again.view["Saves"]["Slot 2"]["Health"]), (&2.into(), &100.0.into()));
        let mut bad = out;
        bad[slot(1) + HEALTH] ^= 1;
        assert!(parse(&bad).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("shv_save.bin", &sample(), 4);
    }
}
