//! LithTech shooters of 1998 to 2005 (`Slot01.sav`, `save0.npg`): Shogo, No One Lives Forever 1
//! and 2, Contract Jack, Aliens versus Predator 2, TRON 2.0 and the many budget shooters made
//! with their code. A save is a chain of objects, each one the offset of the next, the offset of
//! what the game itself keeps, the engine's class name and its settings. The player's object
//! holds health, armor and ammo in more than one place; all of them are written.

use super::fear::{bits, put_bits};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

/// One kind of ammo: its place in the game's list, the name shown, and the most to hand out.
type Ammo = (usize, &'static str, i64);

const TYPES: [&str; 20] = [
    tx("Ammo type 1"),
    tx("Ammo type 2"),
    tx("Ammo type 3"),
    tx("Ammo type 4"),
    tx("Ammo type 5"),
    tx("Ammo type 6"),
    tx("Ammo type 7"),
    tx("Ammo type 8"),
    tx("Ammo type 9"),
    tx("Ammo type 10"),
    tx("Ammo type 11"),
    tx("Ammo type 12"),
    tx("Ammo type 13"),
    tx("Ammo type 14"),
    tx("Ammo type 15"),
    tx("Ammo type 16"),
    tx("Ammo type 17"),
    tx("Ammo type 18"),
    tx("Ammo type 19"),
    tx("Ammo type 20"),
];

/// How the player's data is written.
#[derive(Clone, Copy)]
enum Layout {
    /// Bit-packed. The running speeds that tell the game, and how far before them health is.
    Packed([f32; 4], usize),
    /// Every value ends with a marker. Ammo is a count and floats.
    Counted,
    /// Every value ends with a marker. Ammo is a whole number and a zero for each kind, behind another zero.
    Flagged,
    /// Plain values at fixed places: where health is, its copy, the first ammo and the step.
    Fixed { sizes: Range16, health: [usize; 2], ammo: usize, step: usize },
}

/// The sizes of the player's data, in KB.
type Range16 = (usize, usize);

struct Game {
    kind: &'static str,
    layout: Layout,
    /// How many kinds of ammo the game knows.
    kinds: usize,
    ammo: &'static [(usize, i64)],
}

const GAMES: [Game; 15] = [
    Game {
        kind: "No One Lives Forever 2 save",
        layout: Layout::Packed([120.0, 150.0, 180.0, 90.0], 6140),
        kinds: 52,
        ammo: &[(3, 20), (5, 4), (6, 5), (7, 3), (9, 27), (10, 19), (11, 10), (12, 3), (13, 10), (14, 7), (17, 20), (18, 5), (19, 180), (20, 149), (24, 20), (25, 5), (26, 10), (28, 5), (35, 4), (47, 10)],
    },
    Game {
        kind: "Mob Enforcer save",
        layout: Layout::Packed([120.0, 150.0, 180.0, 90.0], 6140),
        kinds: 10,
        ammo: &[(1, 100), (2, 20), (3, 80), (4, 5), (5, 3)],
    },
    Game {
        kind: "Contract Jack save",
        layout: Layout::Packed([140.0, 150.0, 180.0, 110.0], 6164),
        kinds: 32,
        ammo: &[(0, 5), (1, 5), (5, 40), (6, 22), (7, 360), (8, 102), (9, 37), (11, 47), (20, 309), (21, 10), (26, 108)],
    },
    Game {
        kind: "World War II Sniper: Call to Victory save",
        layout: Layout::Packed([120.0, 150.0, 280.0, 140.0], 6140),
        kinds: 19,
        ammo: &[(2, 40), (3, 120), (4, 270), (5, 77), (6, 48), (7, 3)],
    },
    Game {
        kind: "Marine Sharpshooter 2 save",
        layout: Layout::Packed([120.0, 150.0, 220.0, 110.0], 6140),
        kinds: 11,
        ammo: &[(1, 225), (3, 35), (7, 80), (9, 245), (10, 80)],
    },
    Game {
        kind: "Army Ranger: Mogadishu save",
        layout: Layout::Packed([120.0, 150.0, 240.0, 140.0], 6140),
        kinds: 19,
        ammo: &[(2, 400), (3, 303), (6, 280), (7, 10), (12, 20), (13, 40), (16, 60)],
    },
    Game {
        kind: "No One Lives Forever save",
        layout: Layout::Counted,
        kinds: 54,
        ammo: &[(0, 460), (1, 100), (2, 25), (3, 200), (4, 60), (5, 20), (6, 50), (7, 10), (8, 100), (9, 10), (11, 327), (14, 5), (23, 5), (25, 2), (26, 5), (34, 5), (38, 5), (39, 3), (46, 10)],
    },
    Game {
        kind: "Vietnam 2: Special Assignment save",
        layout: Layout::Counted,
        kinds: 10,
        ammo: &[(0, 40), (1, 72), (2, 200), (3, 15), (4, 21), (5, 15), (7, 10), (9, 3)],
    },
    Game {
        kind: "NINA: Agent Chronicles save",
        layout: Layout::Flagged,
        kinds: 10,
        ammo: &[(0, 600), (1, 120), (2, 147), (5, 567), (7, 60), (8, 10), (9, 399)],
    },
    Game {
        kind: "Aliens versus Predator 2 save",
        layout: Layout::Flagged,
        kinds: 32,
        ammo: &[(1, 20), (2, 3), (4, 54), (5, 198), (6, 9), (7, 7), (9, 12), (10, 6), (14, 300), (15, 450), (17, 4), (19, 8), (21, 6), (23, 6), (25, 8), (28, 6)],
    },
    Game {
        kind: "Aliens versus Predator 2: Primal Hunt save",
        layout: Layout::Flagged,
        kinds: 33,
        ammo: &[(1, 10), (10, 96), (25, 16), (27, 72)],
    },
    Game {
        kind: "Elite Forces: Navy SEALs save",
        layout: Layout::Fixed { sizes: (9, 13), health: [63, 79], ammo: 217, step: 4 },
        kinds: 11,
        ammo: &[(4, 170), (6, 70), (8, 375), (10, 5)],
    },
    Game {
        kind: "Elite Forces: Navy SEALs 2 save",
        layout: Layout::Fixed { sizes: (14, 22), health: [67, 83], ammo: 221, step: 4 },
        kinds: 13,
        ammo: &[(1, 400), (2, 400), (3, 235), (5, 8), (11, 160), (12, 256)],
    },
    Game {
        kind: "Marine Sharpshooter save",
        layout: Layout::Fixed { sizes: (55, 80), health: [67, 83], ammo: 221, step: 4 },
        kinds: 12,
        ammo: &[(1, 233), (8, 390), (9, 145), (11, 195)],
    },
    // Last: with full health the others would fit this one too, but for the 400 they start with.
    Game {
        kind: "Die Hard: Nakatomi Plaza save",
        layout: Layout::Fixed { sizes: (11, 19), health: [63, 71], ammo: 214, step: 9 },
        kinds: 4,
        ammo: &[(1, 400), (2, 176), (3, 396)],
    },
];

const VIETNAM: [Ammo; 9] = [
    (5, TYPES[0], 50),
    (6, TYPES[1], 200),
    (7, TYPES[2], 30),
    (8, TYPES[3], 300),
    (9, TYPES[4], 100),
    (10, TYPES[5], 200),
    (12, TYPES[6], 10),
    (14, TYPES[7], 10),
    (16, TYPES[8], 15),
];

const SHOGO: [Ammo; 14] = [
    (3, tx("Pulse rifle"), 300),
    (4, tx("Laser cannon"), 186),
    (5, tx("Spider"), 46),
    (6, tx("Bullgut"), 100),
    (7, tx("Sniper rifle"), 400),
    (8, tx("Juggernaut"), 50),
    (9, tx("Shredder"), 93),
    (16, "Colt .45", 200),
    (17, tx("Shotgun"), 100),
    (18, tx("Assault rifle"), 400),
    (19, tx("Energy grenades"), 25),
    (20, tx("Kato grenades"), 44),
    (21, tx("MAC-10"), 400),
    (22, tx("TOW launcher"), 19),
];

const MARK: [u8; 4] = [0xAF, 0xEF, 0xCD, 0xAB];

/// Where the game keeps one copy of a value, in bits from the start of the player's data.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    Int(usize),
    Float(usize),
    /// A whole number whose four bytes each end with a marker.
    Split(usize),
    /// Two flags this far apart: the player has had this ammo, and holds some now.
    Held(usize, usize),
}

#[derive(PartialEq, Debug)]
struct Cell {
    group: &'static str,
    name: &'static str,
    kind: Cells,
    now: u32,
    low: i64,
    most: i64,
    places: Vec<Place>,
}

/// What a value is: a float, a share of the whole, or a whole number.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Cells {
    Float,
    Share,
    Whole,
}

fn word(d: &[u8], at: usize) -> Option<u32> {
    (at + 32 <= d.len() * 8).then(|| bits(d, at, 32))
}

fn float(d: &[u8], at: usize) -> Option<f32> {
    word(d, at).map(f32::from_bits).filter(|f| f.is_finite())
}

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// The engine's version: 1113 to 2002.
pub fn looks(d: &[u8]) -> bool {
    d.len() > 1000 && matches!(u32_at(d, 0), Some(1113 | 2001 | 2002)) && player(d).is_some()
}

/// What the game keeps for the player's object, and the object's class and settings before it.
fn player(d: &[u8]) -> Option<(Range<usize>, Range<usize>)> {
    let class = |name: &[u8]| {
        let mut key = (name.len() as u16).to_le_bytes().to_vec();
        key.extend(name);
        memchr::memmem::find_iter(d, &key).find_map(|i| {
            let from = i.checked_sub(8)?;
            let [next, data] = [u32_at(d, from)?, u32_at(d, from + 4)?];
            (i < data && data < next && next <= d.len()).then_some((data..next, i..data))
        })
    };
    class(b"CPlayerObj").or_else(|| class(b"CTronPlayerObj"))
}

fn health(name: &'static str, now: f32, most: f32, low: i64, places: Vec<Place>) -> Cell {
    Cell { group: tx("Player"), name, kind: Cells::Float, now: now.to_bits(), low, most: most as i64, places }
}

fn rounds((_, name, most): &Ammo, now: u32, places: Vec<Place>) -> Cell {
    Cell { group: tx("Ammo"), name, kind: Cells::Whole, now, low: 0, most: *most, places }
}

/// The ammo of a game whose kinds have no public names.
fn listed(game: &Game) -> impl Iterator<Item = Ammo> + '_ {
    game.ammo.iter().zip(TYPES).map(|(a, name)| (a.0, name, a.1))
}

/// The six floats another object keeps: health, damage, armor, the most of both, and one.
fn also(d: &[u8], end: usize, now: [f32; 2], step: usize) -> Option<usize> {
    (0..end.saturating_sub(192)).step_by(step).find(|&q| word(d, q) == Some(now[0].to_bits()) && word(d, q + 64) == Some(now[1].to_bits()) && word(d, q + 32) == Some(0) && float(d, q + 160) == Some(1.0))
}

fn packed(d: &[u8]) -> Option<(&'static str, Vec<Cell>)> {
    let end = d.len() * 8;
    let speeds = (0..end.checked_sub(128)?).find_map(|at| {
        let first = word(d, at)?;
        let (g, _) = GAMES.iter().enumerate().find(|(_, g)| matches!(g.layout, Layout::Packed(s, _) if s[0].to_bits() == first && (1..4).all(|k| word(d, at + 32 * k) == Some(s[k].to_bits()))))?;
        Some((at, g))
    });
    let (at, Layout::Packed(own, back)) = (speeds?.0, GAMES[speeds?.1].layout) else { return None };
    let hp = at.checked_sub(back)?;
    let [now, most, armor, most_armor] = [0, 32, 128, 160].map(|k| float(d, hp + k));
    let [now, most, armor, most_armor] = [now?, most?, armor?, most_armor?];
    if !(1.0..=1000.0).contains(&most) || !(0.0..=most).contains(&now) || !(0.0..=1000.0).contains(&most_armor) || !(0.0..=most_armor).contains(&armor) || float(d, hp + 192) != Some(2000.0) {
        return None;
    }
    // The ammo is a count, the amounts, and then the name of the weapon that is always there.
    let (game, ammo) = (hp.saturating_sub(4000)..hp).find_map(|q| {
        let len = bits(d, q, 16) as usize;
        if !(4..=16).contains(&len) || bits(d, q + 8 + 8 * len, 8) != 0 || !(0..len - 1).all(|k| (bits(d, q + 16 + 8 * k, 8) as u8).is_ascii_alphabetic()) {
            return None;
        }
        GAMES.iter().find_map(|g| {
            let from = q.checked_sub(32 * g.kinds)?;
            (matches!(g.layout, Layout::Packed(s, _) if s == own) && bits(d, from.checked_sub(8)?, 8) as usize == g.kinds && (0..g.kinds).all(|k| bits(d, from + 32 * k, 32) <= 100_000)).then_some((g, from))
        })
    })?;
    let held: Vec<u32> = (0..game.kinds).map(|k| bits(d, ammo + 32 * k, 32)).collect();
    // The display's copy: health, damage, armor, the most of both, then flags and an amount each.
    let view = (160..ammo).find(|&q| {
        word(d, q - 64) == Some(most as u32) && word(d, q - 32) == Some(most_armor as u32) && held.iter().enumerate().all(|(k, v)| word(d, q + 34 * k + 2) == Some(*v))
    })?;
    let (mut hps, mut armors) = (vec![Place::Float(hp)], vec![Place::Float(hp + 128)]);
    // A save made while a level loads can show the health of a moment before.
    let near = |back: usize, f: f32| word(d, view - back).is_some_and(|n| (n as f32 - f).abs() <= 1.0);
    if near(160, now) && near(96, armor) {
        hps.push(Place::Int(view - 160));
        armors.push(Place::Int(view - 96));
    }
    if let Some(q) = also(d, ammo, [now, armor], 1) {
        hps.push(Place::Float(q));
        armors.push(Place::Float(q + 64));
    }
    let mut out = vec![health(tx("Health"), now, most, 1, hps)];
    if most_armor > 0.0 {
        out.push(health(tx("Armor"), armor, most_armor, 0, armors));
    }
    out.extend(listed(game).map(|a| {
        let row = view + 34 * a.0;
        rounds(&a, held[a.0], vec![Place::Int(ammo + 32 * a.0), Place::Int(row + 2), Place::Held(row, 1)])
    }));
    Some((game.kind, out))
}

/// The bytes between one marker and the next.
fn marked(d: &[u8]) -> Vec<Range<usize>> {
    let mut from = 0;
    let mut out = vec![];
    for at in memchr::memmem::find_iter(d, &MARK) {
        out.push(from..at);
        from = at + 4;
    }
    out
}

fn counted(d: &[u8], v: &[Range<usize>]) -> Option<(&'static str, Vec<Cell>)> {
    let f = |i: usize| v.get(i).filter(|r| r.len() == 4).and_then(|r| float(d, r.start * 8));
    let (game, ammo) = v.iter().enumerate().find_map(|(i, r)| {
        let n = usize::from(*d.get(r.start).filter(|_| r.len() == 1)?);
        let game = GAMES.iter().find(|g| matches!(g.layout, Layout::Counted) && g.kinds == n)?;
        let [len, name] = [v.get(i + 1 + n)?, v.get(i + 2 + n)?];
        let named = len.len() == 2 && name.len() > 3 && usize::from(d[len.start]) == name.len() && d[name.end - 1] == 0;
        (named && (i + 1..i + 1 + n).all(|k| f(k).is_some_and(|x| (0.0..=100_000.0).contains(&x)))).then_some((game, i + 1))
    })?;
    // Health, the most, armor and the most; the player's weight follows.
    let at = (ammo + game.kinds..v.len()).find(|&i| f(i + 4) == Some(2000.0) && f(i + 1).is_some_and(|m| m >= 20.0))?;
    let [now, most, armor, most_armor] = [f(at)?, f(at + 1)?, f(at + 2)?, f(at + 3)?];
    if !(0.0..=most).contains(&now) || !(0.0..=most_armor).contains(&armor) || most > 1000.0 || most_armor > 1000.0 {
        return None;
    }
    let first = (0..ammo).find(|&i| f(i) == Some(now) && f(i + 1) == Some(armor) && f(i + 4) == Some(1.0) && f(i + 2).is_some() && f(i + 3).is_some())?;
    // The display's copy of it all, with a marker behind every byte.
    let byte = |i: usize| v.get(i).filter(|r| r.len() == 1).map(|r| u32::from(d[r.start]));
    let whole = |i: usize| Some(byte(i)? | byte(i + 1)? << 8 | byte(i + 2)? << 16 | byte(i + 3)? << 24);
    let view = (first + 5..ammo).find(|&i| {
        let near = |at: usize, held: f32| whole(at).is_some_and(|n| (n as f32 - held).abs() <= 1.0);
        let rounds = |k: usize| byte(i + 6 * k).and(byte(i + 6 * k + 1)).and(whole(i + 6 * k + 2)).map(|n| n as f32);
        (0..game.kinds).all(|k| rounds(k).is_some_and(|n| Some(n) == f(ammo + k).map(f32::trunc))) && i >= first + 24 && whole(i - 4) == Some(1) && near(i - 24, now) && near(i - 16, armor)
    })?;
    let bit = |i: usize| v[i].start * 8;
    let mut out = vec![health(tx("Health"), now, most, 1, vec![Place::Float(bit(at)), Place::Float(bit(first)), Place::Split(bit(view - 24))])];
    out.push(health(tx("Armor"), armor, most_armor, 0, vec![Place::Float(bit(at + 2)), Place::Float(bit(first + 1)), Place::Split(bit(view - 16))]));
    for a in listed(game) {
        let row = view + 6 * a.0;
        out.push(rounds(&a, f(ammo + a.0)? as u32, vec![Place::Float(bit(ammo + a.0)), Place::Split(bit(row + 2)), Place::Held(bit(row), 40)]));
    }
    Some((game.kind, out))
}

fn flagged(d: &[u8], v: &[Range<usize>]) -> Option<(&'static str, Vec<Cell>)> {
    let f = |i: usize| v.get(i).filter(|r| r.len() == 4).and_then(|r| float(d, r.start * 8));
    let pair = |i: usize| v.get(i).is_some_and(|r| r.len() == 1) && v.get(i + 1).is_some_and(|r| r.len() == 4);
    let mut from = 0;
    let (game, ammo) = loop {
        let n = (0..).take_while(|k| pair(from + 2 * k)).count();
        let ends = v.get(from + 2 * n + 1).is_some_and(|r| r.len() == 2);
        if let Some(g) = GAMES.iter().find(|g| ends && matches!(g.layout, Layout::Flagged) && g.kinds == n) {
            break (g, from + 1);
        }
        from += (2 * n).max(1);
        if from >= v.len() {
            return None;
        }
    };
    // First health, the most of it, the most armor and armor; later health, armor and weight.
    let [now, most, most_armor, armor] = [f(7)?, f(8)?, f(9)?, f(10)?];
    if !(1.0..=1000.0).contains(&most) || !(0.0..=most).contains(&now) || !(0.0..=1000.0).contains(&most_armor) || !(0.0..=most_armor).contains(&armor) {
        return None;
    }
    let at = (ammo + 2 * game.kinds..v.len()).find(|&i| f(i) == Some(now) && f(i + 1) == Some(most) && f(i + 2) == Some(armor) && f(i + 3) == Some(most_armor) && f(i + 4).is_some_and(|m| m >= 1000.0))?;
    let bit = |i: usize| v[i].start * 8;
    let mut out = vec![health(tx("Health"), now, most, 1, vec![Place::Float(bit(7)), Place::Float(bit(at))])];
    if most_armor > 0.0 {
        out.push(health(tx("Armor"), armor, most_armor, 0, vec![Place::Float(bit(10)), Place::Float(bit(at + 2))]));
    }
    for a in listed(game) {
        let place = bit(ammo + 2 * a.0);
        out.push(rounds(&a, bits(d, place, 32), vec![Place::Int(place)]));
    }
    Some((game.kind, out))
}

fn fixed(d: &[u8]) -> Option<(&'static str, Vec<Cell>)> {
    let share = |at: usize| float(d, at * 8).filter(|f| (0.0..=1.0).contains(f) && *f > 0.0);
    let (game, hp, first, step) = GAMES.iter().find_map(|g| {
        let Layout::Fixed { sizes, health, ammo, step } = g.layout else { return None };
        let same = share(health[0])? == share(health[1])? && (health[1] == 71 || [4, 8].iter().all(|k| float(d, (health[0] + k) * 8) == Some(1.0)));
        let start = step == 9 || u32_at(d, ammo) == Some(400);
        (same && start && (sizes.0 << 10..sizes.1 << 10).contains(&d.len())).then_some((g, health, ammo, step))
    })?;
    let mut out = vec![Cell { group: tx("Player"), name: tx("Health"), kind: Cells::Share, now: word(d, hp[0] * 8)?, low: 1, most: 100, places: hp.iter().map(|k| Place::Float(k * 8)).collect() }];
    for a in listed(game) {
        let at = first + step * a.0;
        // With a step of nine, a byte before the amount says that the player has the weapon.
        if step == 9 && d.get(at - 1) != Some(&1) {
            continue;
        }
        let now = word(d, at * 8).filter(|n| *n < 5000)?;
        out.push(rounds(&a, now, vec![Place::Int(at * 8)]));
    }
    Some((game.kind, out))
}

/// Shogo and Vietnam: Black Ops: health, armor, where the player is, and the ammo of each gun.
fn early(d: &[u8]) -> Option<(&'static str, Vec<Cell>)> {
    let f = |i: usize| float(d, i * 8);
    // Health, the most, armor and the most (a mech has ten times as much), then the weight.
    let at = (0..d.len().checked_sub(20)?).rev().find(|&i| {
        let size = [(100.0, 200.0), (1000.0, 2000.0)].iter().find(|s| f(i + 4) == Some(s.0) && f(i + 12) == Some(s.1));
        size.is_some_and(|s| f(i).is_some_and(|h| h > 0.0 && h <= s.0)) && f(i + 8).is_some_and(|a| a >= 0.0) && f(i + 16).is_some_and(|w| (1000.0..=100_000.0).contains(&w))
    })?;
    let [now, most, armor, most_armor] = [f(at)?, f(at + 4)?, f(at + 8)?, f(at + 12)?];
    let view = |i: &usize| u32_at(d, *i) == Some(now as usize) && matches!(u32_at(d, i + 8), Some(1 | 2));
    let shogo = (0..at).filter(view).find(|&i| [(48, 10_000), (52, 999), (56, 10_000), (60, 10_000)].iter().all(|(k, n)| u32_at(d, i + k) == Some(*n)));
    let (kind, start, list) = match shogo {
        Some(i) => ("Shogo: Mobile Armor Division save", i, &SHOGO[..]),
        None => ("Vietnam: Black Ops save", (0..at).filter(view).find(|&i| u32_at(d, i + 76) == Some(0x0101_0101) && (3..19).all(|k| u32_at(d, i + 4 * k).is_some_and(|n| n <= 1000)))?, &VIETNAM[..]),
    };
    let mut out = vec![health(tx("Health"), now, most, 1, vec![Place::Float(at * 8), Place::Int(start * 8)])];
    if shogo.is_some() && (0.0..=most_armor).contains(&armor) && u32_at(d, start + 4) == Some(armor as usize) {
        out.push(health(tx("Armor"), armor, most_armor, 0, vec![Place::Float(at * 8 + 64), Place::Int(start * 8 + 32)]));
    }
    for a in list {
        let place = (start + 4 * a.0) * 8;
        out.push(rounds(a, word(d, place)?, vec![Place::Int(place)]));
    }
    Some((kind, out))
}

fn tron(d: &[u8]) -> Option<(&'static str, Vec<Cell>)> {
    let end = d.len() * 8;
    let at = (0..end.checked_sub(256)?).find(|&q| {
        word(d, q + 192) == Some(2000f32.to_bits()) && word(d, q + 128) == Some(0) && word(d, q + 160) == Some(0) && [32, 96].iter().all(|k| float(d, q + k).is_some_and(|m| (50.0..=1000.0).contains(&m) && m.fract() == 0.0))
    })?;
    let [now, most, energy, most_energy] = [0, 32, 64, 96].map(|k| float(d, at + k));
    let [now, most, energy, most_energy] = [now?, most?, energy?, most_energy?];
    if !(0.0..=most).contains(&now) || !(0.0..=most_energy).contains(&energy) {
        return None;
    }
    // Two more copies of the pair, and one more of energy with its most.
    let pairs: Vec<usize> = [136, 1793].into_iter().filter(|&q| word(d, q) == Some(now.to_bits()) && word(d, q + 32) == Some(energy.to_bits())).collect();
    let own: Vec<usize> = (0..at).filter(|&q| word(d, q) == Some(energy.to_bits()) && word(d, q + 32) == Some(most_energy.to_bits()) && word(d, q + 64) == Some(0) && word(d, q + 96) == Some(28)).collect();
    if pairs.len() != 2 || own.len() != 1 {
        return None;
    }
    let with = |first: usize, rest: &mut dyn Iterator<Item = usize>| std::iter::once(first).chain(rest).map(Place::Float).collect::<Vec<_>>();
    let hp = with(at, &mut pairs.iter().copied());
    let en = with(at + 64, &mut pairs.iter().map(|q| q + 32).chain(own));
    Some(("TRON 2.0 save", vec![health(tx("Health"), now, most, 1, hp), health(tx("Energy"), energy, most_energy, 0, en)]))
}

fn find(d: &[u8]) -> Option<(usize, &'static str, Vec<Cell>)> {
    let (data, class) = player(d)?;
    let own = &d[data.clone()];
    let (kind, cells) = match u32_at(d, 0)? {
        2001 => tron(own)?,
        2002 => packed(own)?,
        _ => {
            let v = marked(own);
            if v.len() > 100 {
                counted(own, &v).or_else(|| flagged(own, &v))?
            } else if memchr::memmem::find(&d[class], b"PLAYER_BASE.LTB").is_some() {
                fixed(own)?
            } else {
                early(own)?
            }
        }
    };
    Some((data.start, kind, cells))
}

/// The player's values on their own, four bytes each.
fn take(cells: &[Cell]) -> Vec<u8> {
    cells.iter().flat_map(|c| c.now.to_le_bytes()).collect()
}

/// Writes the values that changed back to every place the game keeps them.
fn put(d: &[u8], new: &[u8]) -> Vec<u8> {
    let mut o = d.to_vec();
    let Some((start, _, cells)) = find(d) else { return o };
    let own = &mut o[start..];
    for (c, b) in cells.iter().zip(new.chunks_exact(4)) {
        let v = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if v == c.now {
            continue;
        }
        let (real, whole) = match c.kind {
            Cells::Whole => (v as f32, v),
            _ => (f32::from_bits(v), f32::from_bits(v) as u32),
        };
        for place in &c.places {
            match *place {
                Place::Int(at) => put_bits(own, at, 32, whole),
                Place::Float(at) => put_bits(own, at, 32, real.to_bits()),
                Place::Split(at) => (0..4).for_each(|k| put_bits(own, at + 40 * k, 8, whole >> (8 * k) & 0xFF)),
                Place::Held(at, step) => {
                    if whole > 0 {
                        put_bits(own, at, 1, 1);
                    }
                    put_bits(own, at + step, 1, u32::from(whole > 0));
                }
            }
        }
    }
    o
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (_, kind, cells) = find(d).ok_or(problem!(NoPlayer, "The player was not found in this save"))?;
    let inner = take(&cells);
    let mut b = Builder::new(&inner);
    for (k, c) in cells.iter().enumerate() {
        let form = match c.kind {
            Cells::Float => Kind::F32,
            Cells::Share => Kind::PercentF32,
            Cells::Whole => Kind::I32,
        };
        b.ranged(&[c.group, c.name], 4 * k, form, c.low, c.most);
    }
    b.inside(d, put);
    Ok(b.finish(kind, Checksum::None))
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A save with one player object, whose class settings and data are given.
    fn save(version: u32, class: &str, model: &str, data: &[u8]) -> Vec<u8> {
        let mut o = version.to_le_bytes().to_vec();
        o.resize(100, 7);
        let start = o.len() + 10 + class.len() + model.len();
        o.extend(((start + data.len()) as u32).to_le_bytes());
        o.extend((start as u32).to_le_bytes());
        o.extend((class.len() as u16).to_le_bytes());
        o.extend(class.bytes());
        o.extend(model.bytes());
        o.extend(data);
        o.resize(o.len().max(1000) + 40, 3);
        o
    }

    fn float_bits(d: &mut [u8], at: usize, all: &[f32]) {
        all.iter().enumerate().for_each(|(k, f)| put_bits(d, at + 32 * k, 32, f.to_bits()));
    }

    fn whole_bits(d: &mut [u8], at: usize, all: &[u32]) {
        all.iter().enumerate().for_each(|(k, v)| put_bits(d, at + 32 * k, 32, *v));
    }

    /// Mob Enforcer, bit-packed at an odd place: the display's copy first, then the game's own.
    fn packed_save() -> Vec<u8> {
        let mut d = vec![0; 2200];
        let held = [0, 60, 0, 25, 0, 3, 0, 0, 1000, 0];
        float_bits(&mut d, 101, &[40.0, 0.0, 12.0, 50.0, 50.0, 1.0]);
        whole_bits(&mut d, 1003, &[40, 0, 12, 50, 50]);
        for (k, v) in held.iter().enumerate() {
            let row = 1003 + 160 + 34 * k;
            put_bits(&mut d, row, 2, if *v > 0 { 3 } else { 0 });
            put_bits(&mut d, row + 2, 32, *v);
        }
        put_bits(&mut d, 3003 - 8, 8, 10);
        whole_bits(&mut d, 3003, &held);
        let text = 3003 + 320;
        put_bits(&mut d, text, 16, 8);
        b"Holster\0".iter().enumerate().for_each(|(k, c)| put_bits(&mut d, text + 16 + 8 * k, 8, u32::from(*c)));
        float_bits(&mut d, 5001, &[40.0, 50.0, 0.0, 0.0, 12.0, 50.0, 2000.0]);
        float_bits(&mut d, 5001 + 6140, &[120.0, 150.0, 180.0, 90.0]);
        save(2002, "CPlayerObj", "", &d)
    }

    /// Values with a marker behind each.
    fn with_marks(all: &[Vec<u8>]) -> Vec<u8> {
        all.iter().flat_map(|v| [v.as_slice(), &MARK].concat()).collect()
    }

    fn floats(all: &[f32]) -> Vec<Vec<u8>> {
        all.iter().map(|f| f.to_le_bytes().to_vec()).collect()
    }

    fn counted_save() -> Vec<u8> {
        let held = [20.0, 72.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let bytes = |n: u32| n.to_le_bytes().map(|b| vec![b]).to_vec();
        let mut v = floats(&[5.0, 80.5, 30.0, 100.0, 100.0, 1.0]);
        [80, 0, 30, 100, 100, 1].iter().for_each(|n| v.extend(bytes(*n)));
        for h in held {
            let has = vec![u8::from(h > 0.0)];
            v.extend([has.clone(), has]);
            v.extend(bytes(h as u32));
        }
        v.push(vec![10]);
        v.extend(floats(&held));
        v.push(vec![8, 0]);
        v.push(b"Holster\0".to_vec());
        v.extend(floats(&[9.0, 80.5, 100.0, 30.0, 100.0, 2000.0]));
        save(1113, "CPlayerObj", "", &with_marks(&v))
    }

    fn flagged_save() -> Vec<u8> {
        let mut v = floats(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 90.0, 100.0, 100.0, 25.0]);
        v.push(vec![0]);
        for n in [600u32, 12, 0, 0, 0, 0, 0, 0, 10, 0] {
            v.push(n.to_le_bytes().to_vec());
            v.push(vec![0]);
        }
        v.push(vec![6, 0]);
        v.push(b"Knife\0".to_vec());
        v.extend(floats(&[90.0, 100.0, 25.0, 100.0, 1500.0]));
        v.resize(120, vec![0]);
        save(1113, "CPlayerObj", "", &with_marks(&v))
    }

    fn fixed_save(size: usize, health: [usize; 2], ammo: &[(usize, u32)]) -> Vec<u8> {
        let mut d = vec![0; size];
        if health[1] != 71 {
            float_bits(&mut d, (health[0] + 4) * 8, &[1.0, 1.0]);
        }
        health.iter().for_each(|k| float_bits(&mut d, k * 8, &[0.75]));
        ammo.iter().for_each(|(at, v)| whole_bits(&mut d, at * 8, &[*v]));
        save(1113, "CPlayerObj", "MODELS\\PLAYER_BASE.LTB", &d)
    }

    fn shogo_save() -> Vec<u8> {
        let mut d = vec![0; 900];
        whole_bits(&mut d, 1600, &[77, 50, 1, 221, 7, 46, 100, 383, 48, 93, 0, 0, 10_000, 999, 10_000, 10_000, 200, 81, 361, 4, 24, 400, 19]);
        float_bits(&mut d, 5000, &[77.5, 100.0, 50.0, 200.0, 2000.0]);
        save(1113, "CPlayerObj", "", &d)
    }

    fn vietnam_save() -> Vec<u8> {
        let mut d = vec![0; 900];
        whole_bits(&mut d, 1600, &[77, 5, 1, 0, 0, 50, 95, 30, 70, 0, 0, 0, 0, 1, 6, 0, 0, 0, 0, 0x0101_0101]);
        float_bits(&mut d, 5000, &[77.5, 100.0, 0.0, 200.0, 2000.0]);
        save(1113, "CPlayerObj", "", &d)
    }

    fn tron_save() -> Vec<u8> {
        let mut d = vec![0; 1200];
        float_bits(&mut d, 136, &[90.0, 60.0]);
        float_bits(&mut d, 1793, &[90.0, 60.0]);
        float_bits(&mut d, 3001, &[60.0, 100.0, 0.0]);
        put_bits(&mut d, 3001 + 96, 32, 28);
        float_bits(&mut d, 5005, &[90.0, 100.0, 60.0, 100.0, 0.0, 0.0, 2000.0]);
        save(2001, "CTronPlayerObj", "", &d)
    }

    fn all() -> Vec<(&'static str, Vec<u8>)> {
        let mut full = fixed_save(12 << 10, [63, 79], &[(217, 400), (233, 60)]);
        let data = player(&full).unwrap().0.start;
        [63, 79].iter().for_each(|k| float_bits(&mut full, (data + k) * 8, &[1.0]));
        vec![
            ("Mob Enforcer save", packed_save()),
            ("Vietnam 2: Special Assignment save", counted_save()),
            ("NINA: Agent Chronicles save", flagged_save()),
            ("Die Hard: Nakatomi Plaza save", fixed_save(12 << 10, [63, 71], &[(222, 1), (223, 100)])),
            ("Elite Forces: Navy SEALs save", fixed_save(10 << 10, [63, 79], &[(217, 400), (233, 60)])),
            ("Elite Forces: Navy SEALs 2 save", fixed_save(16 << 10, [67, 83], &[(221, 400), (225, 60)])),
            ("Elite Forces: Navy SEALs save", full),
            ("Marine Sharpshooter save", fixed_save(64 << 10, [67, 83], &[(221, 400), (225, 60)])),
            ("Shogo: Mobile Armor Division save", shogo_save()),
            ("Vietnam: Black Ops save", vietnam_save()),
            ("TRON 2.0 save", tron_save()),
        ]
    }

    #[test]
    fn every_kind_of_save_opens_and_edits() {
        for (kind, d) in all() {
            assert!(looks(&d), "{kind}");
            let mut doc = parse(&d).unwrap_or_else(|e| panic!("{kind}: {e}"));
            assert_eq!(doc.kind_name, kind);
            assert_eq!(doc.to_bytes().unwrap(), d, "{kind}");
            crate::edit_fuzz::edits_hold("Slot01.sav", &d, 4);
            let whole = doc.view["Ammo"].as_object().and_then(|a| a.keys().next().cloned());
            if let Some(name) = whole {
                doc.set(&format!("/Ammo/{name}"), json!(1)).unwrap();
                let out = doc.to_bytes().unwrap();
                assert_eq!(parse(&out).unwrap().view["Ammo"][&name], 1, "{kind}");
            }
        }
    }

    #[test]
    fn every_copy_follows_the_edit() {
        let d = packed_save();
        let mut doc = parse(&d).unwrap();
        doc.set("/Player/Health", json!(50)).unwrap();
        doc.set("/Ammo/Ammo type 2", json!(15)).unwrap();
        doc.set("/Ammo/Ammo type 1", json!(0)).unwrap();
        assert!(doc.set("/Player/Health", json!(51)).is_err());
        let out = doc.to_bytes().unwrap();
        let own = &out[player(&out).unwrap().0];
        assert_eq!([word(own, 101), word(own, 5001)], [Some(50f32.to_bits()); 2]);
        assert_eq!(word(own, 1003), Some(50));
        assert_eq!([word(own, 1163 + 34 * 2 + 2), word(own, 3003 + 64)], [Some(15); 2]);
        // The ammo now held gets its flags, the one used up keeps only the first.
        assert_eq!([bits(own, 1163 + 68, 2), bits(own, 1163 + 34, 2)], [3, 1]);
    }

    #[test]
    fn broken_saves_never_crash() {
        for (_, d) in all() {
            for n in (0..d.len()).step_by(d.len() / 60) {
                let _ = looks(&d[..n]) && parse(&d[..n]).is_ok();
                let mut o = d.clone();
                o[n] ^= 0xFF;
                let _ = looks(&o) && parse(&o).is_ok();
            }
        }
    }
}
