//! Duke Nukem 3D (1.3D and the Atomic Edition), Redneck Rampage and Redneck Rampage Rides Again
//! saves (`GAME0.SAV`): the state of the engine written as one packed block after another, each with its length before it. The sprites,
//! which hold the player's health, are written as the difference from the sprite before, and
//! Redneck Rampage writes the players as the difference from the byte before.
//! 1.3D has no block for the number of players, so every later block comes one place earlier.
//! A block may also be stored as it is, which is how the edited ones are written back.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const NAME: usize = 2;
const EPISODE: usize = 3;
const LEVEL: usize = 4;
/// The blocks of the 4,096 sprites, and how many sprites a full one holds.
const SPRITES: std::ops::Range<usize> = 28..40;
const SPRITE: usize = 44;
const PER_BLOCK: usize = 372;
const HEALTH: usize = 42;
/// The players start with this block; there is room for sixteen of them.
const PLAYERS: usize = 48;

/// A label, a place and the most of it.
type Amount = (&'static str, usize, i64);

struct Game {
    kind: &'static str,
    /// The first block: the version of the save, stored as it is.
    start: &'static [u8],
    /// Whether the blocks are those of 1.3D: one fewer at the start, and codes of a plain size.
    first: bool,
    /// The size of one player.
    #[cfg_attr(not(test), allow(dead_code))]
    player: usize,
    /// How the sixteen of them are cut into blocks.
    cut: &'static [usize],
    /// Whether each byte is written as the difference from the one before.
    steps: bool,
    last_health: usize,
    sprite: usize,
    armor: Option<usize>,
    /// The ammo of the first weapon; each has two bytes.
    ammo: usize,
    owned: usize,
    /// Name, place among the weapons and the most ammo.
    weapons: &'static [Amount],
    /// Weapons that share their ammo, which is written for both.
    shared: Option<(usize, usize)>,
    /// What is left of each item when it is picked up.
    items: &'static [Amount],
}

impl Game {
    /// Where a block stands in the file; the numbers above are those of the Atomic Edition.
    fn block(&self, i: usize) -> usize {
        i - usize::from(self.first)
    }

    fn open(&self, d: &[u8], blocks: &[(usize, usize)], i: usize) -> Option<Vec<u8>> {
        let &(at, len) = blocks.get(self.block(i))?;
        unpack_codes(&d[at..at + len], self.first)
    }
}

const DUKE: [Amount; 10] = [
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

const LEONARD: [Amount; 7] = [
    (tx("Revolver"), 1, 200),
    (tx("Shotgun"), 2, 50),
    (tx("Hunting rifle"), 3, 200),
    (tx("Crossbow"), 4, 30),
    (tx("Dynamite"), 5, 30),
    (tx("Alien Arm Gun"), 7, 99),
    (tx("Powder Keg"), 8, 1),
];

const GAMES: [Game; 4] = [
    Game {
        kind: "Duke Nukem 3D save",
        start: &[8, 0, 4, 0, 0, 0, 0x75, 0, 0, 0],
        first: false,
        player: 911,
        cut: &[14_576],
        steps: false,
        last_health: 654,
        sprite: 734,
        armor: Some(810),
        ammo: 658,
        owned: 881,
        weapons: &DUKE,
        shared: None,
        items: &[
            (tx("Portable Medkit"), 728, 100),
            (tx("Steroids"), 808, 400),
            (tx("Holoduke"), 698, 2_400),
            (tx("Jetpack"), 806, 1_600),
            (tx("Night Vision Goggles"), 754, 1_200),
            (tx("Scuba Gear"), 804, 6_400),
            (tx("Protective Boots"), 826, 200),
        ],
    },
    Game {
        kind: "Redneck Rampage save",
        start: &[8, 0, 4, 0, 0, 0, 0x6c, 0, 0, 0],
        first: false,
        player: 1_439,
        cut: &[16_384, 6_640],
        steps: true,
        last_health: 670,
        sprite: 750,
        armor: None,
        ammo: 672,
        owned: 1_361,
        weapons: &LEONARD,
        shared: Some((4, 5)),
        items: &[
            (tx("Whiskey"), 744, 100),
            (tx("Moonshine"), 1_304, 400),
            (tx("Beer"), 1_302, 600),
            (tx("Cow Pies"), 714, 2_400),
            (tx("Snorkel"), 1_300, 6_400),
            (tx("Hip Waders"), 1_310, 2_000),
        ],
    },
    Game {
        kind: "Duke Nukem 3D save",
        start: &[8, 0, 4, 0, 0, 0, 0x67, 0, 0, 0],
        first: true,
        player: 1_362,
        cut: &[16_344, 5_448],
        steps: false,
        last_health: 650,
        sprite: 724,
        armor: Some(1_280),
        ammo: 652,
        owned: 1_333,
        // The Expander came with the Atomic Edition.
        weapons: DUKE.split_at(9).0,
        shared: None,
        items: &[
            (tx("Portable Medkit"), 718, 100),
            (tx("Steroids"), 1_278, 400),
            (tx("Holoduke"), 688, 2_400),
            (tx("Jetpack"), 1_276, 1_600),
            (tx("Night Vision Goggles"), 744, 1_200),
            (tx("Scuba Gear"), 1_274, 6_400),
            (tx("Protective Boots"), 1_296, 200),
        ],
    },
    // Rides Again, whose player has room for more weapons.
    Game {
        kind: "Redneck Rampage save",
        start: &[8, 0, 4, 0, 0, 0, 0x6c, 0, 0, 0],
        first: false,
        player: 1_551,
        cut: &[16_384, 8_432],
        steps: true,
        last_health: 670,
        sprite: 760,
        armor: None,
        ammo: 672,
        owned: 1_371,
        weapons: &LEONARD,
        shared: Some((4, 5)),
        items: &[
            (tx("Whiskey"), 754, 100),
            (tx("Moonshine"), 1_314, 400),
            (tx("Beer"), 1_312, 600),
            (tx("Cow Pies"), 722, 2_400),
            (tx("Snorkel"), 1_310, 6_400),
            (tx("Hip Waders"), 1_320, 2_000),
        ],
    },
];

pub(super) use super::bytes::size16_at as u16_at;

/// Unpacks one block: LZW codes that grow from eight bits, after the size and the last code.
pub(super) fn unpack(b: &[u8]) -> Option<Vec<u8>> {
    unpack_codes(b, false)
}

/// `first`: as 1.3D packs, with codes as long as the count of words needs and never shorter.
fn unpack_codes(b: &[u8], first: bool) -> Option<Vec<u8>> {
    let (size, last) = (u16_at(b, 0)?, u16_at(b, 2)?);
    if last == 0 {
        return Some(b.get(4..4 + size)?.to_vec());
    }
    let mut letter: Vec<u8> = (0..=255).collect();
    let mut before: Vec<usize> = (0..256).collect();
    let (mut bit, mut width, mut out) = (32, if first { 9 } else { 8 }, Vec::with_capacity(size));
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
        if !first && now & half > (code - 1) & half {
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
        // Nothing after this is kept, and a damaged block could grow without end.
        if out.len() >= size {
            break;
        }
        if code + 1 + usize::from(first) > 1 << width {
            width += 1;
        }
    }
    (out.len() >= size).then(|| {
        out.truncate(size);
        out
    })
}

/// Where each block's data starts, and its length.
pub(super) fn blocks(d: &[u8]) -> Option<Vec<(usize, usize)>> {
    let (mut at, mut found) = (0, Vec::new());
    while at < d.len() {
        let len = u16_at(d, at)?;
        if len < 4 || at + 2 + len > d.len() || found.len() > 200_000 {
            return None;
        }
        found.push((at + 2, len));
        at += 2 + len;
    }
    Some(found)
}

struct Save {
    game: &'static Game,
    blocks: Vec<(usize, usize)>,
    sprites: Vec<Vec<u8>>,
    players: Vec<u8>,
    /// Which sprite is the player.
    sprite: usize,
}

fn read(d: &[u8]) -> Option<Save> {
    let blocks = blocks(d)?;
    GAMES.iter().filter(|g| d.starts_with(g.start)).find_map(|g| read_as(d, g, &blocks))
}

fn read_as(d: &[u8], game: &'static Game, blocks: &[(usize, usize)]) -> Option<Save> {
    let open = |i: usize| game.open(d, blocks, i);
    let mut players = Vec::new();
    for (i, size) in game.cut.iter().enumerate() {
        players.extend(open(PLAYERS + i).filter(|p| p.len() == *size)?);
    }
    if game.steps {
        let mut sum = 0u8;
        for b in &mut players {
            sum = sum.wrapping_add(*b);
            *b = sum;
        }
    }
    let sprites: Vec<_> = SPRITES.map(open).collect::<Option<_>>()?;
    let full = sprites.iter().take(SPRITES.len() - 1).all(|s| s.len() == PER_BLOCK * SPRITE);
    let sprite = u16_at(&players, game.sprite)?;
    let whole = sprites.last()?.len() == 4 * SPRITE;
    (full && whole && sprite < 4_096).then(|| Save { game, blocks: blocks.to_vec(), sprites, players, sprite })
}

/// The blocks of the players, as the game writes them.
fn cut(game: &Game, players: &[u8]) -> Vec<Vec<u8>> {
    let mut before = 0;
    let written: Vec<u8> = players.iter().map(|b| if game.steps { b.wrapping_sub(std::mem::replace(&mut before, *b)) } else { *b }).collect();
    let mut rest = &written[..];
    game.cut
        .iter()
        .map(|size| {
            let (this, after) = rest.split_at(*size);
            rest = after;
            this.to_vec()
        })
        .collect()
}

/// The place of a sprite: its block and where it starts there.
fn place(sprite: usize) -> (usize, usize) {
    (sprite / PER_BLOCK, sprite % PER_BLOCK * SPRITE)
}

/// The players, then the sprite the first one is.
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
    let end = s.players.len();
    let mut changed: Vec<(usize, Vec<u8>)> = Vec::new();
    for (i, (was, now)) in cut(s.game, &old[..end]).into_iter().zip(cut(s.game, &new[..end])).enumerate() {
        if was != now {
            changed.push((s.game.block(PLAYERS + i), now));
        }
    }
    if old[end..] != new[end..] {
        // The next sprite is written as the difference from this one.
        let (this, next) = (place(s.sprite), place(s.sprite + 1));
        for i in 0..SPRITE {
            let by = new[end + i].wrapping_sub(old[end + i]);
            let step = &mut s.sprites[this.0][this.1 + i];
            *step = step.wrapping_add(by);
            if s.sprite + 1 < 4_096 {
                let step = &mut s.sprites[next.0][next.1 + i];
                *step = step.wrapping_sub(by);
            }
        }
        changed.push((s.game.block(SPRITES.start + this.0), s.sprites[this.0].clone()));
        if s.sprite + 1 < 4_096 && next.0 != this.0 {
            changed.push((s.game.block(SPRITES.start + next.0), s.sprites[next.0].clone()));
        }
    }
    store(file, &s.blocks, &changed)
}

/// The file with some of its blocks replaced, written as they are.
pub(super) fn store(file: &[u8], blocks: &[(usize, usize)], changed: &[(usize, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(file.len() + 32_768);
    for (i, &(at, len)) in blocks.iter().enumerate() {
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
    GAMES.iter().any(|g| d.starts_with(g.start))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a save from Duke Nukem 3D or Redneck Rampage").into());
    }
    let s = read(d).ok_or(problem!(Version, "This save has a layout from another version of the game"))?;
    let (g, inner) = (s.game, inner(&s));
    let open = |i: usize| g.open(d, &s.blocks, i).unwrap_or_default();
    let mut b = Builder::new(&inner);
    let name: String = open(NAME).iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect();
    b.info(&["Save", "Name"], name);
    for (label, block) in [("Episode", EPISODE), ("Level", LEVEL)] {
        if let Some(n) = u16_at(&open(block), 0) {
            b.info(&["Save", label], n + 1);
        }
    }
    let short = |at: usize| i64::from(i16::from_le_bytes([inner[at], inner[at + 1]]));
    let health = s.players.len() + HEALTH;
    if short(health) > 0 {
        b.ranged(&["Player", "Health"], health, Kind::I16, 1, short(health).max(200));
        b.mirror(&["Player", "Health"], g.last_health);
    }
    let mut amount = |path: &[&str], at: usize, most: i64| {
        b.ranged(path, at, Kind::I16, short(at).min(0), short(at).max(most));
    };
    if let Some(at) = g.armor {
        amount(&["Player", "Armor"], at, 100);
    }
    // Of two weapons that share their ammo, the first one is shown.
    let twin = g.shared.map(|(_, i)| i);
    for (name, i, most) in g.weapons.iter().filter(|w| Some(w.1) != twin) {
        amount(&["Ammo", name], g.ammo + 2 * i, *most);
    }
    for (name, at, most) in g.items {
        amount(&["Items", name], *at, *most);
    }
    if let Some((first, second)) = g.shared {
        let name = g.weapons.iter().find(|w| w.1 == first).map_or("", |w| w.0);
        b.mirror(&["Ammo", name], g.ammo + 2 * second);
    }
    for (name, i, _) in g.weapons {
        b.tick(&["Weapons", name, "Owned"], g.owned + i, Kind::U8, 0);
    }
    b.inside(d, put);
    Ok(b.finish(g.kind, Checksum::None))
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
    fn sample(g: &Game) -> Vec<u8> {
        let mut players = vec![0; 16 * g.player];
        players[g.sprite..][..2].copy_from_slice(&371u16.to_le_bytes());
        players[g.ammo + 2] = 93;
        players[g.owned + 1] = 1;
        players[g.last_health] = 150;
        let mut players = cut(g, &players).into_iter();
        let mut d = g.start.to_vec();
        for i in 1 + usize::from(g.first)..PLAYERS + 4 {
            let mut data = match i {
                NAME => b"E1L2\0".to_vec(),
                28..39 => vec![0; PER_BLOCK * SPRITE],
                39 => vec![0; 4 * SPRITE],
                PLAYERS.. => players.next().unwrap_or_else(|| vec![0; 4]),
                _ => vec![0; 4],
            };
            if i == 28 {
                data[371 * SPRITE + HEALTH] = 150;
            }
            if i == 29 {
                data[HEALTH] = 106; // back to 0
                data[HEALTH + 1] = 255;
            }
            stored(&mut d, &data);
        }
        d
    }

    #[test]
    fn health_changes_in_the_sprites_and_ammo_in_the_player() {
        let d = sample(&GAMES[0]);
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
        assert_eq!((s.players[654], s.players[660], s.players[883]), (200, 200, 1));
        assert_eq!((s.sprites[0][371 * SPRITE + HEALTH], s.sprites[1][HEALTH]), (200, 56));
        // The sprites after the player stay as they were.
        let sum = |s: &Save| (0..400).fold(0u8, |sum, i| sum.wrapping_add(s.sprites[place(i).0][place(i).1 + HEALTH]));
        assert_eq!(sum(&old), sum(&s));
        assert_eq!(new.len(), d.len());
        assert!(parse(&d[..d.len() - 1]).is_err());
    }

    #[test]
    fn the_steps_of_redneck_rampage_are_written_again() {
        let d = sample(&GAMES[1]);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Ammo/Revolver").unwrap(), 93);
        doc.set("/Ammo/Crossbow", 30.into()).unwrap();
        doc.set("/Items/Beer", 600.into()).unwrap();
        doc.set("/Player/Health", 100.into()).unwrap();
        let (mut want, new) = (read(&d).unwrap().players, read(&doc.to_bytes().unwrap()).unwrap().players);
        want[670] = 100;
        want[680] = 30;
        want[682] = 30;
        want[1_302..1_304].copy_from_slice(&600u16.to_le_bytes());
        assert_eq!(new, want);
        assert!(doc.view.pointer("/Ammo/Dynamite").is_none());
    }

    #[test]
    fn the_first_release_and_rides_again() {
        let mut doc = parse(&sample(&GAMES[2])).unwrap();
        doc.set("/Player/Armor", 100.into()).unwrap();
        doc.set("/Weapons/Freezethrower/Owned", true.into()).unwrap();
        assert!(doc.view.pointer("/Weapons/Expander").is_none());
        let s = read(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((s.players[654], s.players[1_280], s.players[1_342]), (93, 100, 1));
        let mut doc = parse(&sample(&GAMES[3])).unwrap();
        doc.set("/Items/Hip Waders", 255.into()).unwrap();
        let s = read(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((s.players[674], s.players[1_320], s.players.len()), (93, 255, 16 * 1_551));
    }

    /// 1.3D gives nine bits even to the first letter, and ten from the 257th word on.
    #[test]
    fn a_block_of_the_first_release_reads() {
        let mut bits: Vec<bool> = Vec::new();
        for code in 256..514usize {
            let width = if code < 512 { 9 } else { 10 };
            let value = if code == 256 { 7 } else { code - 1 };
            bits.extend((0..width).map(|i| value >> i & 1 == 1));
        }
        let size = 33_411u16; // 1 + 2 + ... + 258
        let mut b = [size.to_le_bytes(), 514u16.to_le_bytes()].concat();
        b.extend(bits.chunks(8).map(|c| c.iter().rev().fold(0u8, |n, bit| n << 1 | u8::from(*bit))));
        assert_eq!(unpack_codes(&b, true).unwrap(), vec![7; size.into()]);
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
        // Words that each repeat the one before stop at the size the block gives.
        let mut b = vec![8, 0, 0, 0x7f, 97];
        b.resize(30_000, 0xff);
        assert!(unpack(&b).is_none_or(|o| o.len() == 8 && o.capacity() < 100_000));
        assert!(unpack(&[4, 0, 0, 0, 1]).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        for g in &GAMES {
            crate::edit_fuzz::edits_hold("GAME0.SAV", &sample(g), 3);
        }
    }
}
