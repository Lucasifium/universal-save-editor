//! Aliens versus Predator (1999, also Gold Edition and Classic 2000) `.sav`: a 28-byte head for
//! the load menu, then "REBCRIF1" data: Huffman codes of 1 to 11 bits over single bytes. Inside
//! are blocks, each a type and a size; one holds the player with ten weapon slots, one the saves
//! left.

use super::super::bytes::{le32, u32_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Aliens versus Predator save";
const HEAD: usize = 28;
const MARK: &[u8] = b"\0\0\0\0\x1C\0\0\0AVPSAVE0";
/// The packed data's mark, its two sizes, how many codes each length has, and the bytes in the
/// order of their codes.
const CODES: usize = HEAD + 60;
const DATA: usize = CODES + 256;
const LENGTHS: usize = 11;
const END: usize = 256;
const LIMIT: usize = 16 << 20;

const PLAYER: (u32, usize) = (2, 1860);
const GLOBAL: (u32, usize) = (10, 404);
const SLOTS: usize = 0x14;
const SLOT: usize = 0x80;
const HEALTH: usize = 0x520;
const ARMOR: usize = 0x528;
const CHARGE: usize = 0x550;
/// The copies of health and armor that take the damage.
const HEALTH_2: usize = 0x734;
const ARMOR_2: usize = 0x738;
const SAVES_LEFT: usize = 392;
const ONE: Kind = Kind::PartsI32(0x1_0000);

/// The species with the most health and armor it can have.
const SPECIES: [(&str, i64, i64); 3] = [(tx("Marine"), 100, 20), (tx("Predator"), 450, 0), (tx("Alien"), 90, 30)];
const DIFFICULTY: [(&str, i64); 3] = [(tx("Easy"), 8), (tx("Medium"), 4), (tx("Hard"), 2)];
const MAGAZINES: i64 = 99;
/// Id, name, the most rounds loaded, whether it takes magazines, and what else it fires.
type Weapon = (u32, &'static str, i64, bool, Option<(&'static str, i64)>);
const WEAPONS: [Weapon; 12] = [
    (0, tx("Pulse rifle"), 99, true, Some((tx("Grenades"), 5))),
    (2, tx("Smartgun"), 500, true, None),
    (3, tx("Flamethrower"), 100, true, None),
    (5, tx("Rocket launcher"), 1, true, None),
    (6, tx("Grenade launcher"), 6, true, None),
    (7, tx("Minigun"), 800, true, None),
    (22, tx("Pistol"), 12, true, None),
    (12, tx("Energy pistol"), 0, false, None),
    (13, tx("Speargun"), 99, false, None),
    (14, tx("Shoulder cannon"), 0, false, None),
    (15, tx("Disc"), 1, true, None),
    (16, tx("Medicomp"), 4, false, None),
];

/// The code of every byte and of the end: how long it is and its bits, first bit lowest.
fn codes(d: &[u8]) -> Option<Vec<(u32, u32)>> {
    let symbols = d.get(CODES..DATA)?;
    let mut out = vec![(0, 0); 257];
    // The longest codes come first, the end's before all others.
    let mut next = std::iter::once(END).chain(symbols.iter().map(|b| usize::from(*b)));
    let mut code = 0u32;
    for len in (1..=LENGTHS).rev() {
        let count = u32_at(d, HEAD + 16 + 4 * (len - 1)).filter(|n| *n <= 257)?;
        for _ in 0..count {
            let bits = ((1u32 << len) - 1).checked_sub(code)?;
            let slot = &mut out[next.next()?];
            if slot.0 != 0 {
                return None;
            }
            *slot = (len as u32, bits.reverse_bits() >> (32 - len));
            code += 1;
        }
        if code % 2 != 0 {
            return None;
        }
        code /= 2;
    }
    (code == 1 && next.next().is_none()).then_some(out)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if !d.starts_with(MARK) || d.get(HEAD..HEAD + 8)? != b"REBCRIF1" {
        return None;
    }
    let size = u32_at(d, HEAD + 12)? as usize;
    if size > LIMIT || u32_at(d, HEAD + 8)? as usize > d.len() {
        return None;
    }
    let mut table = vec![(0, 0u32); 1 << LENGTHS];
    for (symbol, (len, bits)) in codes(d)?.into_iter().enumerate() {
        for high in 0..1usize << (LENGTHS as u32 - len) {
            table[bits as usize | high << len] = (symbol, len);
        }
    }
    let mut out = Vec::with_capacity(size);
    let (mut have, mut n) = (0u32, 0);
    let mut data = d[DATA..].iter();
    loop {
        while n < LENGTHS as u32 {
            // Past the end there are only zeroes, and never more of them than `size`.
            have |= u32::from(data.next().copied().unwrap_or_default()) << n;
            n += 8;
        }
        let (symbol, len) = table[have as usize & ((1 << LENGTHS) - 1)];
        have >>= len;
        n -= len;
        if symbol == END {
            return (out.len() == size).then_some(out);
        }
        if out.len() == size {
            return None;
        }
        out.push(symbol as u8);
    }
}

/// Packs with the codes the file already has: they cover every byte.
fn pack(file: &[u8], plain: &[u8]) -> Vec<u8> {
    let Some(codes) = codes(file) else { return file.to_vec() };
    let mut out = file[..DATA].to_vec();
    let (mut have, mut n) = (0u32, 0);
    for symbol in plain.iter().map(|b| usize::from(*b)).chain([END]) {
        let (len, bits) = codes[symbol];
        have |= bits << n;
        n += len;
        while n >= 8 {
            out.push(have as u8);
            have >>= 8;
            n -= 8;
        }
    }
    out.push(have as u8);
    // The game writes whole words.
    out.resize(DATA + (out.len() - DATA - usize::from(n == 0)).next_multiple_of(4), 0);
    let packed = (out.len() - DATA) as u32;
    out[HEAD + 8..HEAD + 12].copy_from_slice(&packed.to_le_bytes());
    out[HEAD + 12..HEAD + 16].copy_from_slice(&(plain.len() as u32).to_le_bytes());
    out
}

/// Where the player's and the global block start. Every block has to lead to the next.
fn blocks(d: &[u8]) -> Option<(usize, usize)> {
    let (mut at, mut player, mut global) = (0, None, None);
    while at < d.len() {
        let (kind, size) = (u32_at(d, at)?, u32_at(d, at + 4)? as usize);
        if size < 8 || size > d.len() - at {
            return None;
        }
        let found = match (kind, size) {
            PLAYER => &mut player,
            GLOBAL => &mut global,
            _ => &mut None,
        };
        *found = Some(at);
        at += size;
    }
    Some((player?, global?))
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MARK) && unpack(d).is_some_and(|plain| blocks(&plain).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let plain = unpack(d).ok_or(ODD)?;
    let (player, global) = blocks(&plain).ok_or(ODD)?;
    let (species, health, armor) = SPECIES[usize::from(d[16]).min(2)];
    let mut b = Builder::new(&plain);
    b.inside(d, pack);
    b.info(&["Save", "Character"], species);
    b.info(&["Save", "Level"], u32::from(d[17]) + 1);
    if let Some((name, saves)) = DIFFICULTY.get(usize::from(d[24])) {
        b.info(&["Save", "Difficulty"], *name);
        b.ranged(&["Save", "Saves left"], global + SAVES_LEFT, Kind::I32, 0, *saves);
    }
    for (label, at, copy, most) in [(tx("Health"), HEALTH, HEALTH_2, health), (tx("Armor"), ARMOR, ARMOR_2, armor)] {
        if most > 0 {
            let least = i64::from(label == "Health");
            b.ranged(&["Player", label], player + at, ONE, least, most);
            b.mirror(&["Player", label], player + copy);
        }
    }
    if d[16] == 1 {
        b.ranged(&["Player", "Field charge"], player + CHARGE, ONE, 0, 30);
    }
    for slot in 0..10 {
        let at = player + SLOTS + SLOT * slot;
        let id = le32(&plain, at);
        let Some((_, name, rounds, magazines, second)) = WEAPONS.iter().find(|w| w.0 == id) else { continue };
        // Two bits, of which the game only ever sets the lower one.
        if plain[at + 0x7C] & 2 == 0 {
            b.tick(&["Weapons", name, "Owned"], at + 0x7C, Kind::U8, 0);
        }
        if *rounds > 0 {
            b.ranged(&["Weapons", name, "Rounds"], at + 0x0C, ONE, 0, *rounds);
        }
        if *magazines {
            b.ranged(&["Weapons", name, "Magazines"], at + 0x14, Kind::U8, 0, MAGAZINES);
        }
        if let Some((_, most)) = second {
            b.ranged(&["Weapons", name, "Grenades"], at + 0x10, ONE, 0, *most);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Vec<u8> {
        let mut d = vec![];
        let mut block = |kind: u32, body: Vec<u8>| {
            d.extend(kind.to_le_bytes());
            d.extend((body.len() as u32 + 8).to_le_bytes());
            d.extend(body);
        };
        block(1, (0..=255).collect());
        let mut p = vec![0u8; PLAYER.1 - 8];
        let mut put = |at: usize, v: u32| p[at - 8..at - 4].copy_from_slice(&v.to_le_bytes());
        for s in 0..10 {
            put(SLOTS + SLOT * s, u32::MAX);
        }
        put(SLOTS, 0);
        put(SLOTS + 0x0C, 99 << 16);
        put(SLOTS + 0x10, 5 << 16);
        put(SLOTS + 0x14, 0x7215_0002);
        put(SLOTS + 0x7C, 1);
        put(SLOTS + SLOT, 7);
        for at in [HEALTH, HEALTH_2] {
            put(at, 0x1D_8000);
        }
        for at in [ARMOR, ARMOR_2] {
            put(at, 20 << 16);
        }
        block(PLAYER.0, p);
        let mut g = vec![0u8; GLOBAL.1 - 8];
        g[SAVES_LEFT - 8] = 4;
        block(GLOBAL.0, g);
        d
    }

    /// One zero byte in 1 bit, the end and the other bytes in 9 or 8.
    fn sample() -> Vec<u8> {
        let mut head = MARK.to_vec();
        head.extend([0, 1, 0, 20, 0, 0, 0, 0, 0, 4, 0, 0]);
        head.extend(b"REBCRIF1");
        head.extend([0; 8]);
        // 1 of one bit, then 256 codes of nine.
        for len in 1..=LENGTHS {
            head.extend((if len == 1 { 1u32 } else if len == 9 { 256 } else { 0 }).to_le_bytes());
        }
        head.extend(1..=255);
        head.push(0);
        pack(&head, &plain())
    }

    #[test]
    fn a_marine_and_his_weapons() {
        let d = sample();
        assert!(looks(&d));
        assert_eq!(unpack(&d).unwrap(), plain());
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!((&t.view["Save"]["Character"], &t.view["Save"]["Level"]), (&"Marine".into(), &2.into()));
        t.set("/Player/Health", 100.into()).unwrap();
        assert!(t.set("/Player/Health", 101.into()).is_err());
        t.set("/Save/Saves left", 8.into()).unwrap();
        t.set("/Weapons/Pulse rifle/Magazines", 99.into()).unwrap();
        t.set("/Weapons/Minigun/Owned", true.into()).unwrap();
        t.set("/Weapons/Minigun/Rounds", 800.into()).unwrap();
        let out = unpack(&t.to_bytes().unwrap()).unwrap();
        let (p, g) = blocks(&out).unwrap();
        assert_eq!((le32(&out, p + HEALTH), le32(&out, p + HEALTH_2)), (100 << 16, 100 << 16));
        assert_eq!(le32(&out, p + SLOTS + 0x14), 0x7215_0063, "the bytes beside the magazines stay");
        assert_eq!((le32(&out, p + SLOTS + SLOT + 0x0C), out[p + SLOTS + SLOT + 0x7C], out[g + SAVES_LEFT]), (800 << 16, 1, 8));
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = sample();
        assert!(!looks(&d[..d.len() - 40]));
        let mut odd = d.clone();
        odd[HEAD + 12] ^= 1;
        assert!(!looks(&odd));
        odd[HEAD + 16] = 9;
        assert!(!looks(&odd));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
