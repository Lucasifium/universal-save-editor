//! Dungeon Master on the Amiga and Atari ST: the champions of a saved game.
//!
//! The file starts with 256 random bytes, one of its words the key of the 256 after them, which
//! hold the keys and checksums of the parts that follow: the party, the monsters around it, the
//! champions, and two lists of timers. The dungeon itself comes last, plain. The layout is the
//! one the Dungeon Master Encyclopaedia (dmweb.free.fr) describes; what the numbers mean and how
//! high they go is from ScummVM's dm engine.

use super::bytes::{be16_or_0, be32_or_0};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Dungeon Master save";

/// Words of the random part and of the key part behind it.
const HEAD: usize = 128;
const HEAD_KEY: usize = 20;
/// Where the keys and the checksums of the parts are, in the file.
const KEYS: usize = 0x136;
const SUMS: usize = 0x156;
const PARTY: usize = 0x200;
const PARTY_SIZE: usize = 128;
const CHAMPIONS_IN_PARTY: usize = PARTY + 10;
const MAP: usize = PARTY + 18;
const MONSTERS: usize = PARTY + 46;
const MONSTER_SIZE: usize = 16;
/// A champion with a portrait and, from Amiga version 3 on, without one.
const SIZES: [usize; 2] = [800, 320];
/// What follows the four champions: the light and the spells at work.
const SPELLS: usize = 128;
const SKILL_AT: usize = 94;
/// Enough for the sixteenth level, the last that has a name.
const ARCHMASTER: i64 = 500 << 14;
/// The game counts with no more than this.
const STATISTIC: u8 = 170;

const STATISTICS: [&str; 7] = [tx("Luck"), tx("Strength"), tx("Dexterity"), tx("Wisdom"), tx("Vitality"), tx("Anti-magic"), tx("Anti-fire")];
const SKILLS: [&str; 20] = [
    tx("Fighter"), tx("Ninja"), tx("Priest"), tx("Wizard"), tx("Swing"), tx("Thrust"), tx("Club"), tx("Parry"), tx("Steal"), tx("Fight"), tx("Throw"), tx("Shoot"), tx("Identify"), tx("Heal"), tx("Influence"), tx("Defend"), tx("Fire"), tx("Air"), tx("Earth"), tx("Water"),
];

/// Puts the run of numbers that starts at `key` on the words of `d`, or takes it off. Gives the
/// checksum, which counts every word both ways.
fn turn(d: &mut [u8], key: u16) -> u16 {
    let (mut run, mut sum) = (key, key);
    let count = d.len() / 2;
    for (i, w) in d.chunks_exact_mut(2).enumerate() {
        let old = u16::from_be_bytes([w[0], w[1]]);
        let new = old ^ run;
        sum = sum.wrapping_add(old).wrapping_add(new);
        run = run.wrapping_add((count - i) as u16);
        w.copy_from_slice(&new.to_be_bytes());
    }
    sum
}

/// The sum of the random part, which has to be that of the plain key part.
fn head_sum(d: &[u8]) -> u16 {
    d[..HEAD * 2].chunks_exact(8).fold(0, |s: u16, q| {
        let w = |i: usize| be16_or_0(q, 2 * i);
        (s.wrapping_add(w(0)) ^ w(1)).wrapping_sub(w(2)) ^ w(3)
    })
}

fn words_sum(d: &[u8]) -> u16 {
    d.chunks_exact(2).fold(0, |s: u16, w| s.wrapping_add(be16_or_0(w, 0)))
}

/// Where the champions are. The party has to be plain.
fn champions(p: &[u8]) -> usize {
    PARTY + PARTY_SIZE + usize::from(be16_or_0(p, MONSTERS)) * MONSTER_SIZE
}

/// The save with its keys, the party and the champions plain, and the size of a champion.
fn open(d: &[u8]) -> Option<(Vec<u8>, usize)> {
    if d.len() < PARTY + PARTY_SIZE {
        return None;
    }
    let mut p = d.to_vec();
    turn(&mut p[HEAD * 2..HEAD * 4], be16_or_0(d, HEAD_KEY));
    if head_sum(d) != words_sum(&p[HEAD * 2..HEAD * 4]) {
        return None;
    }
    let key = |p: &[u8], part: usize| (be16_or_0(p, KEYS + 2 * part), be16_or_0(p, SUMS + 2 * part));
    let (k, s) = key(&p, 0);
    if turn(&mut p[PARTY..PARTY + PARTY_SIZE], k) != s || !(1..=4).contains(&be16_or_0(&p, CHAMPIONS_IN_PARTY)) {
        return None;
    }
    let at = champions(&p);
    let (k, s) = key(&p, 2);
    SIZES.into_iter().find_map(|size| {
        let mut plain = p.clone();
        (turn(plain.get_mut(at..at + size * 4 + SPELLS)?, k) == s).then_some((plain, size))
    })
}

/// Scrambles the champions again and makes the checksums right.
fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some((_, size)) = open(outer) else { return outer.to_vec() };
    let mut p = inner.to_vec();
    let at = champions(&p);
    for (i, part) in [(0, PARTY..PARTY + PARTY_SIZE), (2, at..at + size * 4 + SPELLS)] {
        let sum = turn(&mut p[part], be16_or_0(inner, KEYS + 2 * i));
        p[SUMS + 2 * i..SUMS + 2 * i + 2].copy_from_slice(&sum.to_be_bytes());
    }
    // The last random word makes the sum of the first part that of the keys.
    let want = words_sum(&p[HEAD * 2..HEAD * 4]);
    let last = HEAD * 2 - 2;
    let word = be16_or_0(&p, last) ^ head_sum(&p) ^ want;
    p[last..last + 2].copy_from_slice(&word.to_be_bytes());
    turn(&mut p[HEAD * 2..HEAD * 4], be16_or_0(inner, HEAD_KEY));
    p
}

fn text(d: &[u8]) -> String {
    d.iter().take_while(|c| **c != 0).map(|c| if (32..127).contains(c) { *c as char } else { ' ' }).collect::<String>().trim().to_string()
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let (p, size) = open(d)?;
    let first = champions(&p);
    let mut b = Builder::new(&p);
    b.big_endian = true;
    b.inside(d, put_back);
    b.info(&["Party", "Dungeon level"], u32::from(be16_or_0(&p, MAP)) + 1);
    for i in 0..usize::from(be16_or_0(&p, CHAMPIONS_IN_PARTY)) {
        let at = first + size * i;
        let who = format!("Champion {}", i + 1);
        b.info(&["Champions", &who, "Name"], text(&p[at..at + 8]));
        for (what, place, most) in [("Health", 52, 999), ("Stamina", 56, 9999), ("Mana", 60, 900)] {
            b.ranged(&["Champions", &who, what], at + place, Kind::I16, 0, most);
            b.ranged(&["Champions", &who, &format!("Max {}", what.to_lowercase())], at + place + 2, Kind::I16, 0, most);
        }
        for (what, place) in [("Food", 66), ("Water", 68)] {
            b.ranged(&["Champions", &who, what], at + place, Kind::I16, -1024, 2048);
        }
        for (n, what) in STATISTICS.iter().enumerate() {
            for (which, at) in [("Now", at + 71 + 3 * n), ("Maximum", at + 70 + 3 * n)] {
                // A number over the limit stays as it is until it is changed.
                b.ranged(&[&who, "Statistics", what, which], at, Kind::U8, 0, STATISTIC.max(p[at]).into());
            }
        }
        for (n, what) in SKILLS.iter().enumerate() {
            let at = at + SKILL_AT + 6 * n;
            b.ranged(&[&who, "Experience", what], at, Kind::I32, 0, ARCHMASTER.max(i64::from(be32_or_0(&p, at) as i32)));
        }
    }
    Some(b.finish(KIND, Checksum::None).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A saved game with two champions; `size` is that of a champion.
    fn sample(size: usize) -> Vec<u8> {
        let mut p: Vec<u8> = (0..0x3000u32).map(|i| (i * i / 5) as u8).collect();
        p[HEAD * 2..0x2000].fill(0);
        for i in 0..5 {
            p[KEYS + 2 * i..KEYS + 2 * i + 2].copy_from_slice(&[7 * i as u8 + 1, 0x31]);
        }
        p[CHAMPIONS_IN_PARTY + 1] = 2;
        p[MAP + 1] = 3;
        p[MONSTERS + 1] = 60;
        let at = champions(&p);
        for (i, name) in ["ELIJA", "HALK"].iter().enumerate() {
            let c = at + size * i;
            p[c..c + name.len()].copy_from_slice(name.as_bytes());
            p[c + 53] = 60;
            p[c + 55] = 80;
            p[c + 67] = 200;
            p[c + 70..c + 73].copy_from_slice(&[50, 45, 10]);
            p[c + SKILL_AT + 2] = 4;
        }
        // Everything put_back does, for a save that isn't one yet.
        for (i, part) in [(0, PARTY..PARTY + PARTY_SIZE), (2, at..at + size * 4 + SPELLS)] {
            let key = be16_or_0(&p, KEYS + 2 * i);
            let sum = turn(&mut p[part], key);
            p[SUMS + 2 * i..SUMS + 2 * i + 2].copy_from_slice(&sum.to_be_bytes());
        }
        let word = be16_or_0(&p, HEAD * 2 - 2) ^ head_sum(&p) ^ words_sum(&p[HEAD * 2..HEAD * 4]);
        p[HEAD * 2 - 2..HEAD * 2].copy_from_slice(&word.to_be_bytes());
        let key = be16_or_0(&p, HEAD_KEY);
        turn(&mut p[HEAD * 2..HEAD * 4], key);
        p
    }

    #[test]
    fn champions_change_and_the_sums_follow() {
        for size in SIZES {
            let d = sample(size);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Champions"].as_object().unwrap().len(), 2);
            assert_eq!(doc.view["Champions"]["Champion 2"]["Name"], "HALK");
            assert_eq!(doc.view["Champion 2"]["Experience"]["Fighter"], 1024);
            doc.set("/Champions/Champion 2/Max health", 999.into()).unwrap();
            doc.set("/Champion 1/Statistics/Luck/Now", 50.into()).unwrap();
            assert!(doc.set("/Champions/Champion 2/Max mana", 901.into()).is_err());
            let again = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(again.view["Champions"]["Champion 2"]["Max health"], 999);
            assert_eq!(again.view["Champions"]["Champion 2"]["Health"], 60);
            assert_eq!(again.view["Champion 1"]["Statistics"]["Luck"]["Now"], 50);
        }
    }

    #[test]
    fn a_wrong_sum_is_not_opened() {
        let d = sample(800);
        for at in [0x40, 0x140, 0x210, 0x700] {
            let mut bad = d.clone();
            bad[at] = bad[at].wrapping_add(3);
            assert!(parse(&bad).is_none(), "{at:x}");
        }
        assert!(parse(&d[..0x700]).is_none() && parse(&[0; 0x3000]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("dungeon master", &sample(800), 10);
    }
}
