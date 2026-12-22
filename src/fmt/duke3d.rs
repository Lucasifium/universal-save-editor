//! Duke Nukem 3D: Atomic Edition saves (`GAME0.SAV`): the state of the engine written as one
//! packed block after another, each with its length before it. The player's block is written
//! whole, and the sprites, which hold his health, as the difference from the sprite before.
//! A block may also be stored as it is, which is how the edited ones are written back.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Duke Nukem 3D save";
/// The first block: the version of the Atomic Edition, 0x75, stored as it is.
const START: &[u8] = &[8, 0, 4, 0, 0, 0, 0x75, 0, 0, 0];
const NAME: usize = 2;
const EPISODE: usize = 3;
const LEVEL: usize = 4;
/// The blocks of the 4,096 sprites, and how many sprites a full one holds.
const SPRITES: std::ops::Range<usize> = 28..40;
const SPRITE: usize = 44;
const PER_BLOCK: usize = 372;
const HEALTH: usize = 42;
/// The block of the sixteen players, and the size of one.
const PLAYERS: usize = 48;
const PLAYER: usize = 911;
const LAST_HEALTH: usize = 654;
const AMMO: usize = 658;
const PLAYER_SPRITE: usize = 734;
const ARMOR: usize = 810;
const OWNED: usize = 881;

/// Name, place among the weapons and the most ammo it holds.
const WEAPONS: [(&str, usize, i64); 10] = [
    (tx("Pistol"), 1, 200),
    (tx("Shotgun"), 2, 50),
    (tx("Chaingun Cannon"), 3, 200),
    (tx("RPG"), 4, 50),
    (tx("Pipebombs"), 5, 50),
    (tx("Shrinker"), 6, 50),
    (tx("Devastator"), 7, 99),
    (tx("Laser Tripbombs"), 8, 10),
    (tx("Freezethrower"), 9, 99),
    (tx("Expander"), 11, 50),
];
/// What is left of each item when it is picked up.
const ITEMS: [(&str, usize, i64); 7] = [
    (tx("Portable Medkit"), 728, 100),
    (tx("Steroids"), 808, 400),
    (tx("Holoduke"), 698, 2_400),
    (tx("Jetpack"), 806, 1_600),
    (tx("Night Vision Goggles"), 754, 1_200),
    (tx("Scuba Gear"), 804, 6_400),
    (tx("Protective Boots"), 826, 200),
];

fn u16_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?).into())
}

/// Unpacks one block: LZW codes that grow from eight bits, after the size and the last code.
fn unpack(b: &[u8]) -> Option<Vec<u8>> {
    let (size, last) = (u16_at(b, 0)?, u16_at(b, 2)?);
    if last == 0 {
        return Some(b.get(4..4 + size)?.to_vec());
    }
    let mut letter: Vec<u8> = (0..=255).collect();
    let mut before: Vec<usize> = (0..256).collect();
    let (mut bit, mut width, mut out) = (32, 8, Vec::with_capacity(size));
    for code in 256..last.max(257) {
        let mut word = [0; 4];
        let from = b.get(bit >> 3..)?;
        let n = from.len().min(4);
        if n == 0 {
            return None;
        }
        word[..n].copy_from_slice(&from[..n]);
        let mut now = (u32::from_le_bytes(word) >> (bit & 7)) as usize & ((1 << width) - 1);
        bit += width;
        // The codes that can't come yet are written with one bit less.
        let half = (1 << (width - 1)) - 1;
        if now & half > (code - 1) & half {
            now &= half;
            bit -= 1;
        }
        if now >= code {
            return None;
        }
        before.push(now);
        letter.push(0);
        let start = out.len();
        while now >= 256 {
            out.push(letter[now]);
            now = before[now];
        }
        // The word reads backwards, and its first letter also ends the word before it.
        letter[code - 1] = now as u8;
        letter[code] = now as u8;
        out.push(now as u8);
        out[start..].reverse();
        if code + 1 > 1 << width {
            width += 1;
        }
    }
    (out.len() >= size).then(|| {
        out.truncate(size);
        out
    })
}

/// Where each block's data starts, and its length.
fn blocks(d: &[u8]) -> Option<Vec<(usize, usize)>> {
    let (mut at, mut found) = (0, Vec::new());
    while at < d.len() {
        let len = u16_at(d, at)?;
        if len < 4 || at + 2 + len > d.len() || found.len() > 1_000 {
            return None;
        }
        found.push((at + 2, len));
        at += 2 + len;
    }
    Some(found)
}

struct Save {
    blocks: Vec<(usize, usize)>,
    sprites: Vec<Vec<u8>>,
    players: Vec<u8>,
    /// Which sprite is the player.
    sprite: usize,
}

fn read(d: &[u8]) -> Option<Save> {
    let blocks = blocks(d)?;
    let open = |i: usize| blocks.get(i).and_then(|&(at, len)| unpack(&d[at..at + len]));
    let players = open(PLAYERS).filter(|p| p.len() == 16 * PLAYER)?;
    let sprites: Vec<_> = SPRITES.map(open).collect::<Option<_>>()?;
    let full = sprites.iter().take(SPRITES.len() - 1).all(|s| s.len() == PER_BLOCK * SPRITE);
    let sprite = u16_at(&players, PLAYER_SPRITE)?;
    let whole = sprites.last()?.len() == 4 * SPRITE;
    (full && whole && sprite < 4_096).then_some(Save { blocks, sprites, players, sprite })
}

/// The place of a sprite: its block and where it starts there.
fn place(sprite: usize) -> (usize, usize) {
    (sprite / PER_BLOCK, sprite % PER_BLOCK * SPRITE)
}

/// The player's block, then the sprite he is.
fn inner(s: &Save) -> Vec<u8> {
    let mut sprite = [0u8; SPRITE];
    for i in 0..=s.sprite {
        let (block, at) = place(i);
        for (sum, step) in sprite.iter_mut().zip(&s.sprites[block][at..at + SPRITE]) {
            *sum = sum.wrapping_add(*step);
        }
    }
    [&s.players[..], &sprite].concat()
}

/// Writes the changed blocks back as they are, without packing them.
fn put(file: &[u8], new: &[u8]) -> Vec<u8> {
    let Some(mut s) = read(file) else { return file.to_vec() };
    let old = inner(&s);
    if old.len() != new.len() {
        return file.to_vec();
    }
    let mut changed: Vec<(usize, Vec<u8>)> = Vec::new();
    if old[..16 * PLAYER] != new[..16 * PLAYER] {
        changed.push((PLAYERS, new[..16 * PLAYER].to_vec()));
    }
    if old[16 * PLAYER..] != new[16 * PLAYER..] {
        // The next sprite is written as the difference from this one.
        let (this, next) = (place(s.sprite), place(s.sprite + 1));
        for i in 0..SPRITE {
            let by = new[16 * PLAYER + i].wrapping_sub(old[16 * PLAYER + i]);
            let step = &mut s.sprites[this.0][this.1 + i];
            *step = step.wrapping_add(by);
            if s.sprite + 1 < 4_096 {
                let step = &mut s.sprites[next.0][next.1 + i];
                *step = step.wrapping_sub(by);
            }
        }
        changed.push((SPRITES.start + this.0, s.sprites[this.0].clone()));
        if s.sprite + 1 < 4_096 && next.0 != this.0 {
            changed.push((SPRITES.start + next.0, s.sprites[next.0].clone()));
        }
    }
    let mut out = Vec::with_capacity(file.len() + 32_768);
    for (i, &(at, len)) in s.blocks.iter().enumerate() {
        match changed.iter().find(|(b, _)| *b == i) {
            Some((_, data)) => {
                out.extend((data.len() as u16 + 4).to_le_bytes());
                out.extend((data.len() as u16).to_le_bytes());
                out.extend([0, 0]);
                out.extend(data);
            }
            None => out.extend(&file[at - 2..at + len]),
        }
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(START)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("This is not a Duke Nukem 3D save.".into());
    }
    let s = read(d).ok_or("This save doesn't have the layout of the Atomic Edition.")?;
    let inner = inner(&s);
    let open = |i: usize| s.blocks.get(i).and_then(|&(at, len)| unpack(&d[at..at + len])).unwrap_or_default();
    let mut b = Builder::new(&inner);
    let name: String = open(NAME).iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect();
    b.info(&["Save", "Name"], name);
    for (label, block) in [("Episode", EPISODE), ("Level", LEVEL)] {
        if let Some(n) = u16_at(&open(block), 0) {
            b.info(&["Save", label], n + 1);
        }
    }
    let short = |at: usize| i64::from(i16::from_le_bytes([inner[at], inner[at + 1]]));
    let health = 16 * PLAYER + HEALTH;
    if short(health) > 0 {
        b.ranged(&["Player", "Health"], health, Kind::I16, 1, short(health).max(200));
        b.mirror(&["Player", "Health"], LAST_HEALTH);
    }
    let mut amount = |path: &[&str], at: usize, most: i64| {
        b.ranged(path, at, Kind::I16, short(at).min(0), short(at).max(most));
    };
    amount(&["Player", "Armor"], ARMOR, 100);
    for (name, i, most) in WEAPONS {
        amount(&["Ammo", name], AMMO + 2 * i, most);
    }
    for (name, at, most) in ITEMS {
        amount(&["Items", name], at, most);
    }
    for (name, i, _) in WEAPONS {
        b.tick(&["Weapons", name, "Owned"], OWNED + i, Kind::U8, 0);
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(out: &mut Vec<u8>, data: &[u8]) {
        out.extend((data.len() as u16 + 4).to_le_bytes());
        out.extend((data.len() as u16).to_le_bytes());
        out.extend([0, 0]);
        out.extend(data);
    }

    /// A save of stored blocks, the player as the last sprite of the first block.
    fn sample() -> Vec<u8> {
        let mut d = START.to_vec();
        for i in 1..PLAYERS + 2 {
            let mut data = match i {
                NAME => b"E1L2\0".to_vec(),
                28..39 => vec![0; PER_BLOCK * SPRITE],
                39 => vec![0; 4 * SPRITE],
                PLAYERS => vec![0; 16 * PLAYER],
                _ => vec![0; 4],
            };
            if i == 28 {
                data[371 * SPRITE + HEALTH] = 150;
            }
            if i == 29 {
                data[HEALTH] = 106; // back to 0
                data[HEALTH + 1] = 255;
            }
            if i == PLAYERS {
                data[PLAYER_SPRITE..][..2].copy_from_slice(&371u16.to_le_bytes());
                data[AMMO + 2] = 93;
                data[OWNED + 1] = 1;
                data[LAST_HEALTH] = 150;
            }
            stored(&mut d, &data);
        }
        d
    }

    #[test]
    fn health_changes_in_the_sprites_and_ammo_in_the_player() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Save/Name").unwrap(), "E1L2");
        assert_eq!(doc.view.pointer("/Player/Health").unwrap(), 150);
        assert!(doc.set("/Player/Health", 201.into()).is_err());
        doc.set("/Player/Health", 200.into()).unwrap();
        doc.set("/Ammo/Pistol", 200.into()).unwrap();
        doc.set("/Weapons/Shotgun/Owned", true.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        let (old, s) = (read(&d).unwrap(), read(&new).unwrap());
        assert_eq!((s.players[LAST_HEALTH], s.players[AMMO + 2], s.players[OWNED + 2]), (200, 200, 1));
        assert_eq!((s.sprites[0][371 * SPRITE + HEALTH], s.sprites[1][HEALTH]), (200, 56));
        // The sprites after the player stay as they were.
        let sum = |s: &Save| (0..400).fold(0u8, |sum, i| sum.wrapping_add(s.sprites[place(i).0][place(i).1 + HEALTH]));
        assert_eq!(sum(&old), sum(&s));
        assert_eq!(new.len(), d.len());
        assert!(parse(&d[..d.len() - 1]).is_err());
    }

    /// `abababab` as eight-bit letters, then the codes of the pairs seen before.
    #[test]
    fn a_packed_block_reads() {
        // Codes 'a', 'b', 256 ("ab"), 258 ("aba"), 'b': letters in 8 bits, words in 9.
        let mut bits = Vec::new();
        for (code, width) in [(97u32, 8), (98, 8), (256, 9), (258, 9), (98, 8)] {
            bits.extend((0..width).map(|i| code >> i & 1 == 1));
        }
        let mut b = vec![8, 0, 5, 1];
        b.extend(bits.chunks(8).map(|c| c.iter().rev().fold(0u8, |n, bit| n << 1 | u8::from(*bit))));
        assert_eq!(unpack(&b).unwrap(), b"abababab");
        assert!(unpack(&b[..6]).is_none());
        assert!(unpack(&[4, 0, 0, 0, 1]).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("GAME0.SAV", &sample(), 3);
    }
}
