//! Pokémon Ranger saves of the Nintendo DS (the first game).
//!
//! After `PKR-059 a00` come two copies of a list of the files in the save, 0x1F4 bytes each. An
//! entry of the list says where a file is, how long it is and how many copies it has. The list and
//! every copy of a file are scrambled with random numbers: the first word is the seed, and each
//! word after it is combined with the high halves of the next two numbers. The word after the seed
//! is the CRC-16 of the data, and the game reads the copy with the highest count. The numbers'
//! multiplier follows from the saves, as the high half of that second word is always 0.

use super::bytes::{le32, le32_or_0, put32};
use super::fields::{Builder, Checksum, Kind};
use super::sums::crc16_arc;
use crate::tree::TreeDoc;

pub const KIND: &str = "Pokémon Ranger save";

const MARK: &[u8] = b"PKR-059\0a00\0";
/// Where the two copies of the list are, and how long one is.
const LISTS: [usize; 2] = [0xC, 0x20C];
const LIST: usize = 0x1F4;
/// The list's entries: the first starts at 0x30, each has 0x30 bytes.
const ENTRY: usize = 0x30;
/// What is in front of a file's data: seed, checksum, when it was saved, the count and a flag.
const HEAD: usize = 0x18;
const COUNT: usize = 0x10;
/// How long the data of the player's own file is.
const PLAYER: usize = 0x30D4;
const MULTIPLIER: u32 = 0x5D58_8B65;

/// Name, place, and the highest in public saves.
const RECORDS: [(&str, usize, i64); 12] = [
    ("Capture attempts", 0x7E0, 1092),
    ("Pokémon captured", 0x7E8, 1270),
    ("Times the styler broke", 0x7FC, 5),
    ("Poké Assists used", 0x808, 206),
    ("Conversations", 0x80C, 474),
    ("Targets checked", 0x818, 619),
    ("Times saved", 0x82C, 236),
    ("Capture Arena high score", 0x830, 0),
    ("Captures in the Capture Arena", 0x834, 0),
    ("Marine Challenge high score", 0x838, 4200),
    ("Captures in the Marine Challenge", 0x83C, 13),
    ("Times Plusle or Minun helped", 0x8CC, 67),
];

/// Scrambles or unscrambles: doing it twice changes nothing.
fn mix(d: &mut [u8]) {
    let mut n = le32(d, 0);
    let mut next = || {
        n = n.wrapping_mul(MULTIPLIER);
        n
    };
    for word in d.chunks_exact_mut(4).skip(1) {
        let with = next() & 0xFFFF_0000 | next() >> 16;
        put32(word, 0, le32(word, 0) ^ with);
    }
}

/// The readable form of the part at `at`, whose checksum covers everything from `head` on.
fn part(d: &[u8], at: usize, len: usize, head: usize) -> Option<Vec<u8>> {
    let mut b = d.get(at..at.checked_add(len)?)?.to_vec();
    mix(&mut b);
    (le32(&b, 4) == u32::from(crc16_arc(0, &b[head..]))).then_some(b)
}

/// The newest copy of the player's file: where it is, and its readable form.
fn player(d: &[u8]) -> Option<(usize, Vec<u8>)> {
    if !matches!(d.len(), 0x1_0000 | 0x4_0000) || !d.starts_with(MARK) {
        return None;
    }
    let list = LISTS.iter().find_map(|at| part(d, *at, LIST, 8))?;
    let copies = list[ENTRY..].chunks_exact(ENTRY).filter(|e| le32(e, 8) as usize == PLAYER).flat_map(|e| {
        let (count, at, room) = (usize::from(e[2]), le32(e, 4) as usize, le32(e, 12) as usize);
        (0..count).map(move |i| at.saturating_add(room / count * i))
    });
    let good = copies.filter_map(|at| Some((at, part(d, at, HEAD + PLAYER, HEAD)?)));
    good.max_by_key(|(_, b)| le32(b, COUNT))
}

fn put(file: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = file.to_vec();
    let Some((at, mut b)) = player(file) else { return vec![] };
    for ((_, place, _), new) in RECORDS.iter().zip(new.chunks_exact(4)) {
        b[*place..place + 4].copy_from_slice(new);
    }
    let sum = crc16_arc(0, &b[HEAD..]);
    put32(&mut b, 4, sum.into());
    mix(&mut b);
    out[at..at + b.len()].copy_from_slice(&b);
    out
}

pub fn looks(d: &[u8]) -> bool {
    player(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (_, save) = player(d).ok_or("not a Pokémon Ranger save with a player in it")?;
    let inner: Vec<u8> = RECORDS.iter().flat_map(|(_, at, _)| le32_or_0(&save, *at).to_le_bytes()).collect();
    let mut b = Builder::new(&inner);
    b.inside(d, put);
    for (i, (name, _, most)) in RECORDS.iter().enumerate() {
        b.limited(&["Records", name], 4 * i, Kind::U32, 0, Some(*most).filter(|m| *m > 0));
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up save with two copies of the player's file.
#[cfg(test)]
pub(crate) fn sample() -> Vec<u8> {
    let mut d = vec![0xFF; 0x1_0000];
    d[..MARK.len()].copy_from_slice(MARK);
    let seal = |mut b: Vec<u8>, head: usize| {
        put32(&mut b, 0, 0x1234_5679);
        let sum = crc16_arc(0, &b[head..]);
        put32(&mut b, 4, sum.into());
        mix(&mut b);
        b
    };
    let mut list = vec![0; LIST];
    for (i, n) in [0x2_0000, 0x400, PLAYER as u32, 0x6200].into_iter().enumerate() {
        put32(&mut list, ENTRY + 4 * i, n);
    }
    let list = seal(list, 8);
    LISTS.iter().for_each(|at| d[*at..at + LIST].copy_from_slice(&list));
    for (at, count) in [(0x400, 8), (0x3500, 7)] {
        let mut b = vec![0; HEAD + PLAYER];
        put32(&mut b, COUNT, count);
        put32(&mut b, 0x7E8, 40 + count);
        d[at..at + b.len()].copy_from_slice(&seal(b, HEAD));
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_copy_changes() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Records/Pokémon captured"), Some(&48.into()));
        doc.set("/Records/Pokémon captured", 999.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!((&new[..0x400], &new[0x3500..]), (&d[..0x400], &d[0x3500..]));
        assert_eq!(parse(&new).unwrap().view["Records"]["Pokémon captured"], 999);
        let mut bad = new;
        bad[0x900] ^= 1;
        assert_eq!(parse(&bad).unwrap().view["Records"]["Pokémon captured"], 47);
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Pokémon Ranger", &sample(), 40);
    }
}
