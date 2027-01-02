//! Shadow Warrior (1997) saves (`GAME0.SAV`): packed blocks one after another, as in Duke Nukem
//! 3D. The player takes two of them, written as the difference from the byte before; his health
//! is in the block of the sprite he is, which follows the sprite's number.

use super::duke3d::{blocks, store, u16_at, unpack};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Shadow Warrior (1997) save";
/// What the first ten blocks hold once unpacked: name, level, skill, picture, four numbers, player.
const SIZES: [usize; 10] = [80, 2, 2, 16_000, 2, 2, 2, 32, 16_384, 4_098];
const PLAYER: usize = 8;
const PLAYER_SIZE: usize = 16_384 + 4_098;
/// The block of a sprite that acts, and his health there.
const ACTOR: usize = 273;
const HEALTH: usize = 84;

const SPRITE: usize = 326;
const OWNED: usize = 19_382;
const AMMO: usize = 19_386;
const LEFT: usize = 19_570;
const CARRIED: usize = 19_584;
const ARMOR: usize = 19_626;

/// The weapons after the fists, and the most ammo each holds.
const WEAPONS: [(&str, i64); 9] = [
    (tx("Shurikens"), 99),
    (tx("Riot Gun"), 52),
    (tx("Uzi"), 200),
    (tx("Missile Launcher"), 50),
    (tx("Grenade Launcher"), 50),
    (tx("Sticky Bombs"), 20),
    (tx("Rail Gun"), 20),
    (tx("Guardian Head"), 80),
    (tx("Ripper Heart"), 5),
];

struct Save {
    blocks: Vec<(usize, usize)>,
    player: Vec<u8>,
    /// Which block holds the player's sprite, and what is in it.
    actor: Option<(usize, Vec<u8>)>,
}

/// The size a block has once unpacked.
fn size(d: &[u8], (at, _): (usize, usize)) -> Option<usize> {
    u16_at(d, at)
}

fn read(d: &[u8]) -> Option<Save> {
    let blocks = blocks(d)?;
    let open = |i: usize| blocks.get(i).and_then(|&(at, len)| unpack(&d[at..at + len]));
    let mut player = [open(PLAYER)?, open(PLAYER + 1)?].concat();
    if player.len() != PLAYER_SIZE {
        return None;
    }
    let mut sum = 0u8;
    for b in &mut player {
        sum = sum.wrapping_add(*b);
        *b = sum;
    }
    let sprite = u16_at(&player, SPRITE)?;
    let actor = (SIZES.len()..blocks.len().saturating_sub(1)).find(|&i| {
        size(d, blocks[i]) == Some(2) && size(d, blocks[i + 1]) == Some(ACTOR) && open(i).is_some_and(|n| u16_at(&n, 0) == Some(sprite))
    });
    let actor = actor.and_then(|i| Some((i + 1, open(i + 1).filter(|a| a.len() == ACTOR)?)));
    Some(Save { blocks, player, actor })
}

fn inner(s: &Save) -> Vec<u8> {
    [&s.player[..], s.actor.as_ref().map_or(&[][..], |a| &a.1)].concat()
}

/// Writes the changed blocks back as they are, without packing them.
fn put(file: &[u8], new: &[u8]) -> Vec<u8> {
    let Some(s) = read(file).filter(|s| inner(s).len() == new.len()) else { return file.to_vec() };
    let mut changed = Vec::new();
    let (player, actor) = new.split_at(PLAYER_SIZE);
    if player != s.player {
        let mut before = 0;
        let steps: Vec<u8> = player.iter().map(|b| b.wrapping_sub(std::mem::replace(&mut before, *b))).collect();
        let (first, second) = steps.split_at(SIZES[PLAYER]);
        if player[..first.len()] != s.player[..first.len()] {
            changed.push((PLAYER, first.to_vec()));
        }
        // The first step of the second half starts from the end of the first.
        changed.push((PLAYER + 1, second.to_vec()));
    }
    if let Some((i, _)) = s.actor.filter(|a| a.1 != actor) {
        changed.push((i, actor.to_vec()));
    }
    store(file, &s.blocks, &changed)
}

pub fn looks(d: &[u8]) -> bool {
    let mut at = 0;
    SIZES.iter().all(|want| {
        let len = u16_at(d, at).unwrap_or(0);
        let same = len >= 4 && u16_at(d, at + 2) == Some(*want);
        at += 2 + len;
        same
    })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Shadow Warrior save").into());
    }
    let s = read(d).ok_or(problem!(NoPlayer, "The player was not found in this save"))?;
    let inner = inner(&s);
    let open = |i: usize| s.blocks.get(i).and_then(|&(at, len)| unpack(&d[at..at + len])).unwrap_or_default();
    let short = |at: usize| i64::from(i16::from_le_bytes([inner[at], inner[at + 1]]));
    let mut b = Builder::new(&inner);
    let name: String = open(0).iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect();
    b.info(&["Save", "Name"], name);
    b.info(&["Save", "Level"], u16_at(&open(1), 0).unwrap_or(0));
    let health = PLAYER_SIZE + HEALTH;
    if s.actor.is_some() && short(health) > 0 {
        b.ranged(&["Player", "Health"], health, Kind::I16, 1, short(health).max(200));
    }
    b.ranged(&["Player", "Armor"], ARMOR, Kind::I16, short(ARMOR).min(0), short(ARMOR).max(100));
    for (i, (name, most)) in WEAPONS.into_iter().enumerate() {
        let at = AMMO + 2 * (i + 1);
        b.ranged(&["Ammo", name], at, Kind::I16, short(at).min(0), short(at).max(most));
        b.tick(&["Weapons", name, "Owned"], OWNED, Kind::U32, i as u32 + 1);
    }
    // What is left of the items that wear off, when there is one.
    for (name, i) in [(tx("Portable Medkit"), 0), (tx("Smoke Bomb"), 2), (tx("Night Vision"), 3)] {
        let at = LEFT + 2 * i;
        if inner[CARRIED + i] > 0 && (1..=100).contains(&short(at)) {
            b.ranged(&["Items", name], at, Kind::I16, 1, 100);
        }
    }
    for (name, i, most) in [(tx("Gas Bombs"), 4, 1), (tx("Flash Bombs"), 5, 2), (tx("Caltrops"), 6, 3)] {
        b.ranged(&["Items", name], CARRIED + i, Kind::U8, 0, most.max(inner[CARRIED + i].into()));
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut player = vec![0u8; PLAYER_SIZE];
        player[SPRITE..][..2].copy_from_slice(&599u16.to_le_bytes());
        player[OWNED] = 0x07;
        player[AMMO + 2] = 93;
        player[ARMOR] = 40;
        player[LEFT] = 73;
        player[CARRIED] = 1;
        let mut before = 0;
        let steps: Vec<u8> = player.iter().map(|b| b.wrapping_sub(std::mem::replace(&mut before, *b))).collect();
        let mut data: Vec<Vec<u8>> = SIZES.iter().map(|n| vec![0; *n]).collect();
        data[0][..8].copy_from_slice(b"Level 04");
        data[1][0] = 4;
        data[PLAYER] = steps[..16_384].to_vec();
        data[PLAYER + 1] = steps[16_384..].to_vec();
        // Two sprites that act; the second is the player.
        for (sprite, health) in [(12u16, 80), (599, 150)] {
            let mut actor = vec![0; ACTOR];
            actor[HEALTH] = health;
            data.extend([sprite.to_le_bytes().to_vec(), actor]);
        }
        let mut d = Vec::new();
        for block in data {
            d.extend((block.len() as u16 + 4).to_le_bytes());
            d.extend((block.len() as u16).to_le_bytes());
            d.extend([0, 0]);
            d.extend(block);
        }
        d
    }

    #[test]
    fn the_player_and_his_sprite_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Save/Level").unwrap(), 4);
        assert_eq!(doc.view.pointer("/Player/Health").unwrap(), 150);
        assert_eq!(doc.view.pointer("/Weapons/Riot Gun/Owned").unwrap(), true);
        assert!(doc.view.pointer("/Items/Night Vision").is_none());
        assert!(doc.set("/Ammo/Uzi", 201.into()).is_err());
        doc.set("/Ammo/Uzi", 200.into()).unwrap();
        doc.set("/Player/Health", 200.into()).unwrap();
        doc.set("/Weapons/Uzi/Owned", true.into()).unwrap();
        doc.set("/Items/Caltrops", 3.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        let (old, now) = (read(&d).unwrap(), read(&new).unwrap());
        let mut want = old.player;
        want[AMMO + 6] = 200;
        want[OWNED] = 0x0f;
        want[CARRIED + 6] = 3;
        assert_eq!(now.player, want);
        assert_eq!((now.actor.as_ref().unwrap().0, now.actor.unwrap().1[HEALTH]), (13, 200));
        assert!(parse(&d[..20_000]).is_err());
        assert!(!looks(&d[2..]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("GAME0.SAV", &sample(), 10);
    }
}
