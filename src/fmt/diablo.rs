//! Diablo `single_N.sv` files, from the original game and from DevilutionX.
//!
//! The save is an MPQ archive with fixed tables. `hero` is the character as the menu knows it and
//! `game` the running game, which has the character again with every item in full; loading a game
//! uses the second, starting a new one the first, so both are written. Each is enciphered in blocks of
//! 64 bytes with a changed SHA-1 over the text so far, and ends with a checksum of the same kind.
//!
//! Layout and limits as documented by the devilution projects.

use super::fields::{unique, Builder, Checksum, Kind};
use super::implode::{explode, implode};
use crate::tree::TreeDoc;

pub const KIND: &str = "Diablo save";

// ---------------------------------------------------------------- the archive

const SECTOR: usize = 4096;
/// Stored, in packed sectors, with no further encryption.
const PLAIN_PACKED: u32 = 0x8000_0100;

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn i32_at(d: &[u8], at: usize) -> i32 {
    u32_at(d, at).unwrap_or(0) as i32
}

fn words(d: &[u8]) -> impl Iterator<Item = u32> + '_ {
    d.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
}

struct Mpq {
    table: Vec<u32>,
}

impl Mpq {
    fn new() -> Self {
        let mut table = vec![0; 0x500];
        let mut seed = 0x0010_0001u32;
        let mut half = || {
            seed = (seed * 125 + 3) % 0x002A_AAAB;
            seed & 0xFFFF
        };
        for i in 0..0x100 {
            for k in 0..5 {
                let high = half() << 16;
                table[k * 0x100 + i] = high | half();
            }
        }
        Mpq { table }
    }

    fn hash(&self, name: &str, kind: usize) -> u32 {
        let (mut a, mut b) = (0x7FED_7FEDu32, 0xEEEE_EEEEu32);
        for c in name.to_ascii_uppercase().bytes() {
            a = self.table[kind * 0x100 + usize::from(c)] ^ a.wrapping_add(b);
            b = u32::from(c).wrapping_add(a).wrapping_add(b).wrapping_add(b << 5).wrapping_add(3);
        }
        a
    }

    /// Enciphers or deciphers a table.
    fn cipher(&self, d: &[u8], name: &str, writing: bool) -> Vec<u8> {
        let (mut key, mut seed) = (self.hash(name, 3), 0xEEEE_EEEEu32);
        let mut out = Vec::with_capacity(d.len());
        for w in words(d) {
            seed = seed.wrapping_add(self.table[0x400 + (key & 0xFF) as usize]);
            let new = w ^ key.wrapping_add(seed);
            key = (!key << 21).wrapping_add(0x1111_1111) | key >> 11;
            seed = (if writing { w } else { new }).wrapping_add(seed).wrapping_add(seed << 5).wrapping_add(3);
            out.extend(new.to_le_bytes());
        }
        out
    }
}

struct Archive {
    mpq: Mpq,
    names: Vec<u8>,
    blocks: Vec<u8>,
    blocks_at: usize,
}

fn archive(d: &[u8]) -> Option<Archive> {
    if d.get(..4)? != b"MPQ\x1A" || u32_at(d, 4)? != 32 || u32_at(d, 8)? as usize != d.len() || u32_at(d, 12)? != 3 << 16 {
        return None;
    }
    let [names_at, blocks_at, names, blocks] = [16, 20, 24, 28].map(|at| u32_at(d, at).unwrap_or(u32::MAX) as usize);
    if names > 0x1_0000 || blocks > 0x1_0000 {
        return None;
    }
    let mpq = Mpq::new();
    let names = mpq.cipher(d.get(names_at..names_at.checked_add(names * 16)?)?, "(hash table)", false);
    let blocks = mpq.cipher(d.get(blocks_at..blocks_at.checked_add(blocks * 16)?)?, "(block table)", false);
    Some(Archive { mpq, names, blocks, blocks_at })
}

impl Archive {
    /// The row of the block table that a file has.
    fn row(&self, name: &str) -> Option<usize> {
        let want = [self.mpq.hash(name, 1), self.mpq.hash(name, 2)];
        let entry = self.names.chunks_exact(16).find(|e| words(e).take(2).eq(want) && i32_at(e, 12) >= 0)?;
        let row = i32_at(entry, 12) as usize * 16;
        (u32_at(&self.blocks, row + 12)? == PLAIN_PACKED).then_some(row)
    }

    fn read(&self, d: &[u8], name: &str) -> Option<Vec<u8>> {
        let row = self.row(name)?;
        let [at, packed, size] = [0, 4, 8].map(|o| u32_at(&self.blocks, row + o).unwrap_or(0) as usize);
        let whole = d.get(at..at.checked_add(packed)?)?;
        if size > 16 << 20 {
            return None;
        }
        let mut out = Vec::with_capacity(size);
        for i in 0..size.div_ceil(SECTOR) {
            let (from, to) = (u32_at(whole, i * 4)? as usize, u32_at(whole, i * 4 + 4)? as usize);
            let (sector, want) = (whole.get(from..to)?, SECTOR.min(size - out.len()));
            let part = if sector.len() == want { sector.to_vec() } else { explode(sector, want)? };
            if part.len() != want {
                return None;
            }
            out.extend(part);
        }
        Some(out)
    }

    /// Writes a file of the same size over an old one, or behind everything else when it no longer
    /// fits there.
    fn write(&mut self, d: &mut Vec<u8>, name: &str, new: &[u8]) -> Option<()> {
        let row = self.row(name)?;
        let file = pack(new);
        let (mut at, room) = (u32_at(&self.blocks, row)? as usize, u32_at(&self.blocks, row + 4)? as usize);
        if file.len() > room {
            at = d.len();
            d.resize(at + file.len(), 0);
            let size = d.len() as u32;
            d[8..12].copy_from_slice(&size.to_le_bytes());
        }
        d[at..at + file.len()].copy_from_slice(&file);
        self.blocks[row..row + 4].copy_from_slice(&(at as u32).to_le_bytes());
        self.blocks[row + 4..row + 8].copy_from_slice(&(file.len() as u32).to_le_bytes());
        let table = self.mpq.cipher(&self.blocks, "(block table)", true);
        d[self.blocks_at..self.blocks_at + table.len()].copy_from_slice(&table);
        Some(())
    }
}

/// Where each sector starts and where the last one ends, then the sectors, packed where that helps.
fn pack(d: &[u8]) -> Vec<u8> {
    let count = d.len().div_ceil(SECTOR);
    let mut at = (count + 1) * 4;
    let (mut starts, mut sectors) = ((at as u32).to_le_bytes().to_vec(), Vec::<u8>::new());
    for s in d.chunks(SECTOR) {
        let packed = implode(s);
        let s = if packed.len() < s.len() { &packed[..] } else { s };
        at += s.len();
        starts.extend((at as u32).to_le_bytes());
        sectors.extend(s);
    }
    starts.extend(sectors);
    starts
}

// ---------------------------------------------------------------- the cipher

/// One player and several players, each in the full game and in the shareware.
const PASSWORDS: [&[u8; 8]; 4] = [b"xrgyrkj1", b"adslhfb1", b"szqnlsk1", b"lshbkfg1"];
const START: [u32; 5] = [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
const KEY: [u32; 16] = [
    2_908_958_655, 4_146_550_480, 658_981_742, 1_113_311_088, 3_927_878_744, 679_301_322, 1_760_465_731, 3_305_370_375, 2_269_115_995,
    3_928_541_685, 580_724_401, 2_607_446_661, 2_233_092_279, 2_416_822_349, 4_106_933_702, 3_046_442_503,
];

/// SHA-1 as the game has it: words aren't spread out first, and turning one with its top bit set
/// fills in ones.
fn mix(state: &mut [u32; 5], block: &[u32; 16]) {
    let turn = |w: u32, n: u32| if w >> 31 == 1 { u32::MAX << n | w >> (32 - n) } else { w.rotate_left(n) };
    let mut w = [0u32; 80];
    w[..16].copy_from_slice(block);
    for i in 16..80 {
        w[i] = w[i - 16] ^ w[i - 14] ^ w[i - 8] ^ w[i - 3];
    }
    let [mut a, mut b, mut c, mut d, mut e] = *state;
    for (i, &w) in w.iter().enumerate() {
        let (f, k) = match i / 20 {
            0 => (b & c | !b & d, 0x5A82_7999),
            1 => (b ^ c ^ d, 0x6ED9_EBA1),
            2 => (b & c | b & d | c & d, 0x8F1B_BCDC),
            _ => (b ^ c ^ d, 0xCA62_C1D6u32),
        };
        let t = turn(a, 5).wrapping_add(f).wrapping_add(e).wrapping_add(w).wrapping_add(k);
        (e, d, c, b, a) = (d, c, turn(b, 30), a, t);
    }
    for (s, v) in state.iter_mut().zip([a, b, c, d, e]) {
        *s = s.wrapping_add(v);
    }
}

fn keyed(password: &[u8; 8]) -> [u32; 5] {
    let mut block = [0; 16];
    block.iter_mut().zip(words(password).collect::<Vec<_>>().into_iter().cycle()).for_each(|(b, w)| *b = w);
    let mut digest = START;
    mix(&mut digest, &block);
    let mut key = KEY;
    key.iter_mut().enumerate().for_each(|(i, k)| *k ^= digest[(i + 3) % 5]);
    let mut state = START;
    mix(&mut state, &key);
    state
}

fn decode(d: &[u8], password: &[u8; 8]) -> Option<Vec<u8>> {
    let body = d.len().checked_sub(8).filter(|n| *n > 0 && n % 64 == 0)?;
    let mut state = keyed(password);
    let mut out = Vec::with_capacity(body);
    for chunk in d[..body].chunks_exact(64) {
        let mut block = [0; 16];
        block.iter_mut().zip(words(chunk)).enumerate().for_each(|(i, (b, w))| *b = w ^ state[i % 5]);
        mix(&mut state, &block);
        block.iter().for_each(|w| out.extend(w.to_le_bytes()));
    }
    let last = usize::from(d[body + 5]);
    if u32_at(d, body)? != state[0] || d[body + 4] != 0 || !(1..=64).contains(&last) {
        return None;
    }
    out.truncate(body - 64 + last);
    Some(out)
}

fn encode(d: &[u8], password: &[u8; 8]) -> Vec<u8> {
    let mut state = keyed(password);
    let mut out = Vec::with_capacity(d.len() + 72);
    let mut last = 0;
    for chunk in d.chunks(64) {
        let mut whole = [0; 64];
        whole[..chunk.len()].copy_from_slice(chunk);
        let mut block = [0; 16];
        block.iter_mut().zip(words(&whole)).for_each(|(b, w)| *b = w);
        let before = state;
        mix(&mut state, &block);
        block.iter().enumerate().for_each(|(i, w)| out.extend((w ^ before[i % 5]).to_le_bytes()));
        last = chunk.len() as u8;
    }
    out.extend(state[0].to_le_bytes());
    out.extend([0, last, 0, 0]);
    out
}

// ---------------------------------------------------------------- the character

/// `hero`: a fixed record.
const HERO: usize = 1266;
const NAME: usize = 16;
const CLASS: usize = 48;
const STATS: usize = 49;
const LEVEL: usize = 53;
const POINTS: usize = 54;
const EXPERIENCE: usize = 55;
const GOLD: usize = 59;
const LIFE: usize = 63;
const SPELLS: usize = 79;
const KNOWN: usize = 116;
const ITEMS: usize = 124;
const ITEM: usize = 19;
/// Worn, carried and on the belt.
const WORN: usize = 7;
const CARRIED: usize = 40;
const BELT: usize = 8;
const COUNT: usize = ITEMS + (WORN + CARRIED) * ITEM + CARRIED;
const BELT_AT: usize = COUNT + 1;

/// Where `game` has the character's name, its first item, and how long an item is there. Behind the
/// name follow the same values in wider types.
struct Game {
    name: usize,
    items: usize,
    item: usize,
}

const CLASSES: [(&str, [i64; 4]); 6] = [
    ("Warrior", [250, 50, 60, 100]),
    ("Rogue", [55, 70, 250, 80]),
    ("Sorcerer", [45, 250, 85, 80]),
    ("Monk", [150, 80, 150, 80]),
    ("Bard", [120, 120, 120, 100]),
    ("Barbarian", [255, 0, 55, 150]),
];
/// Spells that books teach, by number.
const BOOKS: [(&str, usize); 24] = [
    ("Firebolt", 1), ("Healing", 2), ("Lightning", 3), ("Flash", 4), ("Fire Wall", 6), ("Town Portal", 7), ("Stone Curse", 8), ("Phasing", 10),
    ("Mana Shield", 11), ("Fireball", 12), ("Guardian", 13), ("Chain Lightning", 14), ("Flame Wave", 15), ("Inferno", 20), ("Golem", 21),
    ("Teleport", 23), ("Elemental", 29), ("Charged Bolt", 30), ("Holy Bolt", 31), ("Resurrect", 32), ("Telekinesis", 33), ("Heal Other", 34),
    ("Blood Star", 35), ("Bone Spirit", 36),
];
const SLOTS: [&str; WORN] = ["Head", "Left ring", "Right ring", "Amulet", "Left hand", "Right hand", "Body"];
/// Experience for level 50, the last.
const EXPERIENCE_MOST: i64 = 1_583_495_809;
/// The game holds life and mana at this.
const LIFE_MOST: i64 = 2000;
const SPELL_MOST: i64 = 15;
const POINTS_MOST: i64 = 245;
const PILE_MOST: i64 = 5000;
const GOLD_ITEM: u16 = 0;
const NO_ITEM: u16 = 0xFFFF;

fn layout(game: &[u8]) -> Option<Game> {
    match game.get(..4)? {
        b"RETL" | b"SHAR" => Some(Game { name: 499, items: 1071, item: 368 }),
        // Hellfire has eight more levels, two bytes and a seed each.
        b"HELF" | b"SHLF" => Some(Game { name: 563, items: 1151, item: 372 }),
        _ => None,
    }
}

/// The items as (place, where in `hero`, place among the items of `game`).
fn items(hero: &[u8]) -> Vec<(String, usize, usize)> {
    let carried = usize::from(hero[COUNT]).min(CARRIED);
    let mut out = vec![];
    for i in 0..WORN + CARRIED {
        if i < WORN + carried {
            let place = SLOTS.get(i).map_or("Backpack", |s| *s);
            out.push((place.to_string(), ITEMS + i * ITEM, i));
        }
    }
    out.extend((0..BELT).map(|i| ("Belt".to_string(), BELT_AT + i * ITEM, i)));
    out.retain(|(_, at, _)| u16::from_le_bytes([hero[at + 6], hero[at + 7]]) != NO_ITEM);
    out
}

/// Where `game` keeps an item: the belt comes after the backpack, its size and its grid.
fn full(g: &Game, belt: bool, i: usize) -> usize {
    let belt_at = (WORN + CARRIED) * g.item + 4 + CARRIED;
    g.items + if belt { belt_at } else { 0 } + i * g.item
}

fn text(d: &[u8]) -> String {
    let end = d.iter().position(|&b| b == 0).unwrap_or(d.len());
    match std::str::from_utf8(&d[..end]) {
        Ok(s) => s.to_string(),
        Err(_) => d[..end].iter().map(|&b| super::bethesda::cp1252(b)).collect(),
    }
}

/// Is the character in `game` the one in `hero`? Its values and its items must be the same.
fn agree(hero: &[u8], game: &[u8], g: &Game) -> bool {
    let Some(r) = game.get(g.name..full(g, true, BELT)) else { return false };
    let pairs = [(STATS, 40), (STATS + 1, 48), (STATS + 2, 56), (STATS + 3, 64), (POINTS, 68)];
    r[..32] == hero[NAME..NAME + 32]
        && r[32] == hero[CLASS]
        && r[120] == hero[LEVEL]
        && pairs.iter().all(|&(h, o)| i32_at(r, o) == i32::from(hero[h]))
        && [(EXPERIENCE, 124), (GOLD, 140), (LIFE, 80), (LIFE + 4, 84), (LIFE + 8, 100), (LIFE + 12, 104)].iter().all(|&(h, o)| i32_at(r, o) == i32_at(hero, h))
        && items(hero).iter().all(|(place, at, i)| i32_at(game, full(g, place == "Belt", *i)) == i32_at(hero, *at))
}

struct Save {
    password: &'static [u8; 8],
    hero: Vec<u8>,
    /// Missing for a character with no game under way.
    game: Option<(Vec<u8>, Game)>,
}

fn open(d: &[u8], a: &Archive) -> Option<Save> {
    let sealed = a.read(d, "hero")?;
    let (password, hero) = PASSWORDS.iter().find_map(|p| Some((*p, decode(&sealed, p)?)))?;
    if hero.len() != HERO || usize::from(hero[CLASS]) >= CLASSES.len() || !(1..=50).contains(&hero[LEVEL]) {
        return None;
    }
    let game = match a.read(d, "game") {
        Some(sealed) => {
            let game = decode(&sealed, password)?;
            let g = layout(&game)?;
            if !agree(&hero, &game, &g) {
                return None;
            }
            Some((game, g))
        }
        None if a.row("game").is_none() => None,
        None => return None,
    };
    Some(Save { password, hero, game })
}

pub fn looks(d: &[u8]) -> bool {
    d.len() < 32 << 20 && archive(d).is_some_and(|a| a.row("hero").is_some())
}

/// Follows the edits with what depends on them: the total of the gold piles, how big a pile looks
/// whether a spell is known, and the attributes with what the items add. Then both files go back into the archive.
fn put_back(d: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(mut a) = archive(d) else { return d.to_vec() };
    let Some(old) = open(d, &a) else { return d.to_vec() };
    let (hero, game) = inner.split_at(HERO);
    let (mut hero, mut game) = (hero.to_vec(), game.to_vec());
    let piles: Vec<_> = items(&hero).into_iter().filter(|(_, at, _)| u16::from_le_bytes([hero[at + 6], hero[at + 7]]) == GOLD_ITEM).collect();
    let sum = |h: &[u8]| piles.iter().map(|(_, at, _)| i32::from(u16::from_le_bytes([h[at + 13], h[at + 14]]))).sum::<i32>();
    let total = i32_at(&old.hero, GOLD) + sum(&hero) - sum(&old.hero);
    hero[GOLD..GOLD + 4].copy_from_slice(&total.to_le_bytes());
    let mut known = u64::from_le_bytes(hero[KNOWN..KNOWN + 8].try_into().unwrap_or_default());
    for (_, id) in BOOKS {
        if hero[SPELLS + id] != old.hero[SPELLS + id] {
            let bit = 1 << (id - 1);
            known = if hero[SPELLS + id] > 0 { known | bit } else { known & !bit };
        }
    }
    hero[KNOWN..KNOWN + 8].copy_from_slice(&known.to_le_bytes());
    if let Some((_, g)) = &old.game {
        game[g.name + 140..g.name + 144].copy_from_slice(&total.to_le_bytes());
        game[g.name - 56..g.name - 48].copy_from_slice(&known.to_le_bytes());
        for i in 0..4 {
            let at = g.name + 36 + i * 8;
            let with = i32_at(&game, at) + i32::from(hero[STATS + i]) - i32::from(old.hero[STATS + i]);
            game[at..at + 4].copy_from_slice(&with.to_le_bytes());
        }
        for (_, at, i) in &piles {
            if hero[at + 13..at + 15] != old.hero[at + 13..at + 15] {
                let look = match u16::from_le_bytes([hero[at + 13], hero[at + 14]]) {
                    0..=1000 => 4,
                    1001..=2499 => 5,
                    _ => 6,
                };
                let at = full(g, false, *i) + 192;
                game[at..at + 4].copy_from_slice(&i32::to_le_bytes(look));
            }
        }
    }
    let mut out = d.to_vec();
    if hero != old.hero {
        let _ = a.write(&mut out, "hero", &encode(&hero, old.password));
    }
    if old.game.is_some_and(|(was, _)| was != game) {
        let _ = a.write(&mut out, "game", &encode(&game, old.password));
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    view(d).ok_or_else(|| "This is not a Diablo save.".into())
}

fn view(d: &[u8]) -> Option<TreeDoc> {
    let save = open(d, &archive(d)?)?;
    let hero = &save.hero;
    let mut inner = hero.clone();
    if let Some((game, _)) = &save.game {
        inner.extend(game);
    }
    // Places in `game`, counted from the name.
    let run = save.game.as_ref().map(|(_, g)| HERO + g.name);
    let int = |at: usize| i64::from(i32_at(&inner, at));
    let mut b = Builder::new(&inner);
    b.inside(d, put_back);
    let (class, most) = CLASSES[usize::from(hero[CLASS])];
    b.info(&["Character", "Name"], text(&hero[NAME..NAME + 32]));
    b.info(&["Character", "Class"], class);
    b.info(&["Character", "Level"], hero[LEVEL]);
    b.ranged(&["Character", "Experience"], EXPERIENCE, Kind::U32, 0, EXPERIENCE_MOST);
    b.ranged(&["Character", "Points to spend"], POINTS, Kind::U8, 0, POINTS_MOST);
    if let Some(r) = run {
        b.mirror(&["Character", "Experience"], r + 124);
        b.mirror_as(&["Character", "Points to spend"], r + 68, Kind::I32);
    }
    for (i, name) in ["Strength", "Magic", "Dexterity", "Vitality"].iter().enumerate() {
        b.ranged(&["Attributes", name], STATS + i, Kind::U8, 0, most[i]);
        if let Some(r) = run {
            b.mirror_as(&["Attributes", name], r + 40 + i * 8, Kind::I32);
        }
    }
    for (i, (name, now)) in [("Maximum life", "Life"), ("Maximum mana", "Mana")].into_iter().enumerate() {
        // Without what the items add.
        let (at, there) = (LIFE + i * 8, 80 + i * 20);
        for (path, o, lo) in [(name, 4, 1 - i as i64), (now, 0, 0)] {
            b.ranged(&["Attributes", path], at + o, Kind::PartsI32(64), lo, LIFE_MOST);
            if let Some(r) = run {
                b.mirror(&["Attributes", path], r + there + o);
                // The same with it, eight bytes on.
                b.mirror_less(&["Attributes", path], r + there + 8 + o, int(at + o) - int(r + there + 8 + o));
            }
        }
    }
    for (name, id) in BOOKS {
        b.ranged(&["Spells", name], SPELLS + id, Kind::U8, 0, SPELL_MOST);
        if let Some(r) = run {
            b.mirror(&["Spells", name], r - 127 + id);
        }
    }
    let (mut seen, mut piles) = (vec![], 0);
    for (place, at, i) in items(hero) {
        let there = save.game.as_ref().map(|(_, g)| HERO + full(g, place == "Belt", i));
        if u16::from_le_bytes([hero[at + 6], hero[at + 7]]) == GOLD_ITEM {
            piles += 1;
            let pile = format!("Pile {piles}");
            b.ranged(&["Gold", &pile], at + 13, Kind::U16, 1, PILE_MOST);
            if let Some(t) = there {
                b.mirror_as(&["Gold", &pile], t + 196, Kind::I32);
            }
            continue;
        }
        // Names are only in the running game.
        let Some(t) = there else { continue };
        let magic = inner[t + 60] != 0;
        let identified = int(t + 56) != 0;
        let name = text(&inner[if magic && identified { t + 125..t + 189 } else { t + 61..t + 125 }]);
        if name.is_empty() {
            continue;
        }
        let row = unique(&mut seen, &format!("{name} ({})", place.to_lowercase()));
        b.info(&["Items", &row, "Place"], place);
        let (durability, charges) = (int(t + 240), int(t + 232));
        // 255 never wears out.
        if (1..255).contains(&durability) {
            b.ranged(&["Items", &row, "Durability"], at + 9, Kind::U8, 1, durability);
            b.mirror_as(&["Items", &row, "Durability"], t + 236, Kind::I32);
        }
        if (1..256).contains(&charges) {
            b.ranged(&["Items", &row, "Charges"], at + 11, Kind::U8, 0, charges);
            b.mirror_as(&["Items", &row, "Charges"], t + 228, Kind::I32);
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// A character with two items and a pile of gold, with a game under way or without.
    fn sample(password: &'static [u8; 8], mark: Option<&[u8; 4]>) -> Vec<u8> {
        let mut hero = vec![0; HERO];
        hero[NAME..NAME + 6].copy_from_slice(b"Player");
        hero[STATS..STATS + 6].copy_from_slice(&[30, 10, 20, 25, 1, 2]);
        for (at, v) in [(GOLD, 100), (LIFE, 60 * 64), (LIFE + 4, 70 * 64), (LIFE + 8, 640), (LIFE + 12, 650)] {
            hero[at..at + 4].copy_from_slice(&i32::to_le_bytes(v));
        }
        for i in 0..WORN {
            hero[ITEMS + i * ITEM + 6..ITEMS + i * ITEM + 8].fill(0xFF);
        }
        for i in 0..BELT {
            hero[BELT_AT + i * ITEM + 6..BELT_AT + i * ITEM + 8].fill(0xFF);
        }
        hero[COUNT] = 2;
        // A sword in the hand, a staff and gold in the backpack: number, seed, durability, charges, amount.
        for (i, seed, id, wear, charges, amount) in [(4, 11, 1, 24, 0, 0), (7, 12, 2, 9, 20, 0), (8, 13, 0, 0, 0, 100)] {
            let at = ITEMS + i * ITEM;
            hero[at] = seed;
            hero[at + 6..at + 8].copy_from_slice(&u16::to_le_bytes(id));
            hero[at + 9..at + 15].copy_from_slice(&[wear, wear, charges, charges, amount, 0]);
        }
        let mut files = vec![("hero", encode(&hero, password))];
        if let Some(mark) = mark {
            let mut game = mark.to_vec();
            let g = layout(&game).unwrap();
            game.resize(24_000, 0);
            let mut put = |at: usize, v: i32| game[at..at + 4].copy_from_slice(&v.to_le_bytes());
            let n = g.name;
            for (o, v) in [(36, 35), (40, 30), (44, 10), (48, 10), (52, 20), (56, 20), (60, 25), (64, 25), (68, 2), (140, 100)] {
                put(n + o, v);
            }
            for (o, v) in [(80, 3840), (84, 4480), (88, 4480), (92, 5120), (100, 640), (104, 650), (108, 640), (112, 650), (120, 1)] {
                put(n + o, v);
            }
            for (i, seed, wear, charges, amount) in [(4, 11, 24, 0, 0), (7, 12, 9, 20, 0), (8, 13, 0, 0, 100)] {
                let at = full(&g, false, i);
                for (o, v) in [(0, seed), (196, amount), (228, charges), (232, charges), (236, wear), (240, wear)] {
                    put(at + o, v);
                }
            }
            game[n..n + 6].copy_from_slice(b"Player");
            for (i, name) in [(4, "Short Sword"), (7, "Staff of Healing"), (8, "Gold")] {
                let at = full(&g, false, i) + 61;
                game[at..at + name.len()].copy_from_slice(name.as_bytes());
            }
            files.push(("game", encode(&game, password)));
        }
        let mpq = Mpq::new();
        let (mut names, mut blocks, mut body) = (vec![0xFF; 16 * 16], vec![0; 16 * 16], vec![]);
        for (i, (name, d)) in files.iter().enumerate() {
            let file = pack(d);
            let row = [mpq.hash(name, 1), mpq.hash(name, 2), 0, i as u32];
            names[i * 16 + 32..i * 16 + 48].copy_from_slice(&row.map(u32::to_le_bytes).concat());
            let row = [544 + body.len() as u32, file.len() as u32, d.len() as u32, PLAIN_PACKED];
            blocks[i * 16..i * 16 + 16].copy_from_slice(&row.map(u32::to_le_bytes).concat());
            body.extend(file);
        }
        let mut out = b"MPQ\x1A".to_vec();
        for v in [32, 544 + body.len() as u32, 3 << 16, 32, 288, 16, 16] {
            out.extend(u32::to_le_bytes(v));
        }
        out.extend(mpq.cipher(&names, "(hash table)", true));
        out.extend(mpq.cipher(&blocks, "(block table)", true));
        out.extend(body);
        out
    }

    #[test]
    fn values_read_and_write_back() {
        for (password, mark) in [(PASSWORDS[0], b"RETL"), (PASSWORDS[1], b"SHAR"), (PASSWORDS[0], b"HELF")] {
            let d = sample(password, Some(mark));
            assert!(looks(&d));
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            let edits = [
                ("/Gold/Pile 1", Value::from(100), Value::from(5000)),
                ("/Attributes/Strength", Value::from(30), Value::from(250)),
                ("/Attributes/Maximum life", Value::from(70.0), Value::from(500.0)),
                ("/Attributes/Life", Value::from(60.0), Value::from(500.0)),
                ("/Character/Points to spend", Value::from(2), Value::from(200)),
                ("/Spells/Fireball", Value::from(0), Value::from(15)),
                ("/Items/Short Sword (left hand)/Durability", Value::from(24), Value::from(3)),
                ("/Items/Staff of Healing (backpack)/Charges", Value::from(20), Value::from(4)),
            ];
            for (path, was, new) in &edits {
                assert_eq!(t.view.pointer(path).and_then(Value::as_f64), was.as_f64(), "{path}");
                t.set(path, new.clone()).unwrap();
            }
            assert!(t.set("/Attributes/Magic", Value::from(51)).is_err(), "a warrior's limit");
            let out = t.to_bytes().unwrap();
            // Opening it checks that both copies of the character are the same.
            let back = parse(&out).unwrap();
            for (path, _, new) in &edits {
                assert_eq!(back.view.pointer(path).and_then(Value::as_f64), new.as_f64(), "{path}");
            }
            let save = open(&out, &archive(&out).unwrap()).unwrap();
            let (game, g) = save.game.unwrap();
            assert_eq!(i32_at(&game, g.name + 140), 5000, "the total follows");
            assert_eq!(i32_at(&game, g.name + 36), 255, "with the items' share");
            assert_eq!(i32_at(&game, g.name + 92), 500 * 64 + 640, "with the items' share");
            assert_eq!(game[g.name - 56..g.name - 48], (1u64 << 11).to_le_bytes(), "the spell is known");
        }
    }

    #[test]
    fn characters_without_a_game_open() {
        let d = sample(PASSWORDS[2], None);
        let mut t = parse(&d).unwrap();
        t.set("/Gold/Pile 1", Value::from(4000)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view.pointer("/Gold/Pile 1"), Some(&Value::from(4000)));
        let hero = open(&out, &archive(&out).unwrap()).unwrap().hero;
        assert_eq!(i32_at(&hero, GOLD), 4000);
    }

    #[test]
    fn broken_saves_stay_closed() {
        let d = sample(PASSWORDS[0], Some(b"RETL"));
        assert!(!looks(&d[..d.len() - 1]));
        let mut bad = d.clone();
        let n = bad.len();
        bad[n - 6] ^= 1;
        assert!(parse(&bad).is_err(), "the checksum is checked");
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(PASSWORDS[0], Some(b"RETL")), 20);
    }
}
