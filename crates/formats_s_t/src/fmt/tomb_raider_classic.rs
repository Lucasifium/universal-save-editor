//! Saves of the first five Tomb Raider games on PC (`savegame.<number>`). Every game writes files of
//! one fixed size. In the first three, ammo is kept twice: what Lara owns for the level, and what is
//! loaded in the guns she carries. The second copy moves with the level, so it is found by its shape
//! and has to agree with the first. Offsets read from TR-SaveMaster.

use super::bytes::{le16, le32};
use super::fields::{open_to, Builder, Checksum, Kind, read};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const TR1: &str = "Tomb Raider save";
pub const UNFINISHED: &str = "Tomb Raider: Unfinished Business save";
pub const TR2: &str = "Tomb Raider II save";
pub const TR3: &str = "Tomb Raider III save";
pub const TR4: &str = "Tomb Raider: The Last Revelation save";
pub const TR5: &str = "Tomb Raider: Chronicles save";

const NAME: usize = 75;
/// 65,535 stands for ammunition that never runs out.
const MOST: i64 = open_to(65_534);
/// The shotgun's ammunition is kept as pellets, six to a shell, and shown in shells.
const PELLETS: u16 = 6;
const SHELLS: Kind = Kind::WholesU16(PELLETS);
/// In the live copy the pistols come first, with ammo that never runs out.
const PISTOL_AMMO: [u32; 2] = [1000, 999];

/// Where a gun is marked: a bit of the weapons byte, or a byte of its own.
#[derive(Clone, Copy)]
enum Owned {
    Bit(u32),
    Next,
}
use Owned::{Bit, Next};

struct Gun {
    ammo: &'static str,
    name: &'static str,
    owned: Owned,
    /// Place in the live copy, after the pistols.
    live: usize,
}

const fn gun(name: &'static str, ammo: &'static str, owned: Owned, live: usize) -> Gun {
    Gun { ammo, name, owned, live }
}

/// The first three games: one block of Lara's belongings for every level.
struct Early {
    kind: &'static str,
    size: usize,
    level: usize,
    first: u8,
    levels: u8,
    /// Block of level 0 and distance to the next.
    ammo: usize,
    step: usize,
    small: usize,
    flares: Option<usize>,
    weapons: usize,
    guns: &'static [Gun],
    /// Bytes from one gun to the next in the live copy.
    stride: usize,
}

const EARLY: [Early; 4] = [
    Early {
        kind: TR1,
        size: 10675,
        level: 0x1a3,
        first: 1,
        levels: 15,
        ammo: 0x18c,
        step: 0,
        small: 0x192,
        flares: None,
        weapons: 0x197,
        guns: &[
            gun(tx("Magnums"), tx("Magnum ammo"), Bit(2), 0),
            gun(tx("Uzis"), tx("Uzi ammo"), Bit(3), 1),
            gun(tx("Shotgun"), tx("Shotgun ammo"), Bit(4), 2),
        ],
        stride: 12,
    },
    Early {
        kind: UNFINISHED,
        size: 10435,
        level: 0xb3,
        first: 0,
        levels: 3,
        ammo: 0x9c,
        step: 0,
        small: 0xa2,
        flares: None,
        weapons: 0xa7,
        guns: &[
            gun(tx("Magnums"), tx("Magnum ammo"), Bit(2), 0),
            gun(tx("Uzis"), tx("Uzi ammo"), Bit(3), 1),
            gun(tx("Shotgun"), tx("Shotgun ammo"), Bit(4), 2),
        ],
        stride: 12,
    },
    Early {
        kind: TR2,
        size: 7442,
        level: 0x483,
        first: 1,
        levels: 18,
        ammo: 0x51,
        step: 0x2c,
        small: 0x5d,
        flares: Some(0x60),
        weapons: 0x63,
        guns: &[
            gun(tx("Automatic pistols"), tx("Automatic pistol ammo"), Bit(2), 0),
            gun(tx("Uzis"), tx("Uzi ammo"), Bit(3), 1),
            gun(tx("Shotgun"), tx("Shotgun ammo"), Bit(4), 2),
            gun(tx("M16"), tx("M16 ammo"), Bit(5), 5),
            gun(tx("Grenade launcher"), tx("Grenades"), Bit(6), 4),
            gun(tx("Harpoon gun"), tx("Harpoons"), Bit(7), 3),
        ],
        stride: 4,
    },
    Early {
        kind: TR3,
        size: 13913,
        level: 0x5c6,
        first: 1,
        levels: 20,
        ammo: 0xa5,
        step: 0x33,
        small: 0xb3,
        flares: Some(0xb6),
        weapons: 0xba,
        guns: &[
            gun(tx("Desert Eagle"), tx("Desert Eagle ammo"), Bit(2), 0),
            gun(tx("Uzis"), tx("Uzi ammo"), Bit(3), 1),
            gun(tx("Shotgun"), tx("Shotgun ammo"), Bit(4), 2),
            gun(tx("MP5"), tx("MP5 ammo"), Bit(5), 6),
            gun(tx("Rocket launcher"), tx("Rockets"), Bit(6), 4),
            gun(tx("Harpoon gun"), tx("Harpoons"), Next, 3),
            gun(tx("Grenade launcher"), tx("Grenades"), Bit(7), 5),
        ],
        stride: 4,
    },
];

/// The two later games: every value has one place.
struct Late {
    kind: &'static str,
    size: usize,
    level: usize,
    levels: u8,
    guns: &'static [(&'static str, usize)],
    tools: &'static [(&'static str, usize)],
    small: usize,
    ammo: &'static [(&'static str, usize)],
    secrets: (usize, i64),
}

const LATE: [Late; 2] = [
    Late {
        kind: TR4,
        size: 15954,
        level: 0x1e7,
        levels: 39,
        guns: &[(tx("Uzis"), 0x16a), (tx("Shotgun"), 0x16b), (tx("Crossbow"), 0x16c), (tx("Grenade gun"), 0x16d), (tx("Revolver"), 0x16e)],
        tools: &[(tx("Laser sight"), 0x16f), (tx("Binoculars"), 0x170)],
        small: 0x190,
        ammo: &[
            (tx("Uzi ammo"), 0x198),
            (tx("Revolver ammo"), 0x19a),
            (tx("Shotgun normal ammo"), 0x19c),
            (tx("Shotgun wideshot ammo"), 0x19e),
            (tx("Grenades"), 0x1a0),
            (tx("Super grenades"), 0x1a2),
            (tx("Flash grenades"), 0x1a4),
            (tx("Crossbow normal ammo"), 0x1a6),
            (tx("Crossbow poison ammo"), 0x1a8),
            (tx("Crossbow explosive ammo"), 0x1aa),
        ],
        secrets: (0x1fb, 70),
    },
    Late {
        kind: TR5,
        size: 7743,
        level: 0x1ec,
        levels: 14,
        guns: &[(tx("Uzis"), 0x170), (tx("Shotgun"), 0x171), (tx("Grappling gun"), 0x172), (tx("HK gun"), 0x173), (tx("Revolver or Desert Eagle"), 0x174)],
        tools: &[(tx("Laser sight"), 0x175), (tx("Binoculars or headset"), 0x177)],
        small: 0x194,
        ammo: &[
            (tx("Uzi ammo"), 0x19c),
            (tx("Revolver or Desert Eagle ammo"), 0x19e),
            (tx("Shotgun normal ammo"), 0x1a0),
            (tx("Shotgun wideshot ammo"), 0x1a2),
            (tx("HK ammo"), 0x1a4),
            (tx("Grappling gun ammo"), 0x1a6),
        ],
        // The game's total, which the statistics show; the level's own count is at 0x1c3.
        secrets: (0x1d7, 36),
    },
];

/// The Last Revelation: the last byte of the save data makes everything after the level name and
/// the clock add up to zero.
const SUMMED: std::ops::Range<usize> = 0x57..0x3e51;

fn level_name(d: &[u8]) -> Option<&[u8]> {
    let end = d.get(..NAME)?.iter().position(|c| *c == 0)?;
    (end > 0 && d[..end].iter().all(|c| *c >= 0x20)).then(|| &d[..end])
}

/// The games write an accent as a sign in front of its letter: "D)esert" is "Désert".
fn accents(name: &[u8]) -> String {
    const LETTERS: [(char, &str, &str); 4] = [(')', "aeiouAEIOU", "áéíóúÁÉÍÓÚ"), ('(', "aeiouAEIOU", "âêîôûÂÊÎÔÛ"), ('$', "aeiouAEIOU", "àèìòùÀÈÌÒÙ"), ('~', "aeiouAEIOU", "äëïöüÄËÏÖÜ")];
    let (mut out, mut mark) = (String::new(), None::<(char, &str, &str)>);
    for c in name.iter().map(|c| *c as char) {
        if let Some((sign, plain, marked)) = mark.take() {
            match plain.chars().position(|p| p == c).and_then(|n| marked.chars().nth(n)) {
                Some(letter) => {
                    out.push(letter);
                    continue;
                }
                None => out.push(sign),
            }
        }
        mark = LETTERS.iter().find(|l| l.0 == c).copied();
        if mark.is_none() {
            out.push(c);
        }
    }
    out.extend(mark.map(|m| m.0));
    out
}

fn sum(d: &[u8]) -> u8 {
    d[SUMMED].iter().fold(0u8, |s, b| s.wrapping_sub(*b))
}

impl Early {
    /// Distance from the block of level 0 to the block of the level being played.
    fn shift(&self, d: &[u8]) -> usize {
        d[self.level] as usize * self.step
    }

    fn owned(&self, d: &[u8], g: &Gun) -> bool {
        let at = self.weapons + self.shift(d);
        match g.owned {
            Bit(n) => d[at] >> n & 1 == 1,
            Next => d[at + 1] != 0,
        }
    }

    fn fits(&self, d: &[u8]) -> bool {
        d.len() == self.size && level_name(d).is_some() && (self.first..=self.levels).contains(&d[self.level]) && d[self.weapons + self.shift(d)] & 1 == 1
    }

    /// The live copy, by its shape alone: pistols, then a small number for every gun, then a value
    /// that can't be ammo. The amounts themselves don't matter, so an edit never moves it.
    fn live(&self, d: &[u8]) -> Option<usize> {
        let start = 0x500.max(self.level + 1);
        let guns = self.guns.len();
        // The first game follows the guns with a pointer, the others with a spare value and -1.
        let end = if self.stride == 4 { 4 * guns + 8 } else { 12 * (guns + 1) };
        let mut found = (start..d.len().saturating_sub(end + 4)).filter(|at| {
            PISTOL_AMMO.contains(&le32(d, *at)) && (1..=guns).all(|i| le32(d, at + i * self.stride) <= 0xffff) && if self.stride == 4 { le32(d, at + end) == u32::MAX } else { le32(d, at + end) >= 0x10_0000 }
        });
        let at = found.next()?;
        found.next().is_none().then_some(at + self.stride)
    }

    fn live_ammo(&self, d: &[u8], i: usize) -> u16 {
        if self.owned(d, &self.guns[i]) {
            le16(d, self.ammo + self.shift(d) + 2 * i)
        } else {
            0
        }
    }

    /// The live copy, only when it holds exactly what the level block says.
    fn agreeing(&self, d: &[u8]) -> Option<usize> {
        let live = self.live(d)?;
        self.guns.iter().enumerate().all(|(i, g)| le32(d, live + g.live * self.stride) == u32::from(self.live_ammo(d, i))).then_some(live)
    }

    /// After an edit: carried guns get their ammo in the live copy too, dropped ones lose it.
    fn follow(&self, d: &mut [u8]) {
        let Some(live) = self.live(d) else { return };
        for (i, g) in self.guns.iter().enumerate() {
            let n = u32::from(self.live_ammo(d, i));
            let at = live + g.live * self.stride;
            d[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
    }

    fn read(&self, d: &[u8]) -> TreeDoc {
        let shift = self.shift(d);
        let live = self.agreeing(d).is_some();
        let mut b = begin(d, self.level);
        b.ranged(&["Lara", tx("Small medipacks")], self.small + shift, Kind::U8, 0, 255);
        b.ranged(&["Lara", tx("Large medipacks")], self.small + 1 + shift, Kind::U8, 0, 255);
        if let Some(at) = self.flares {
            b.ranged(&["Lara", tx("Flares")], at + shift, Kind::U8, 0, 255);
        }
        for (i, g) in self.guns.iter().enumerate() {
            let at = self.weapons + shift;
            let (at, bit) = match g.owned {
                Bit(n) => (at, n),
                Next => (at + 1, 0),
            };
            let ammo = self.ammo + shift + 2 * i;
            let (kind, most) = if g.name == "Shotgun" { (SHELLS, open_to(65_534 / PELLETS as i64)) } else { (Kind::U16, MOST) };
            if live {
                b.tick(&["Weapons", g.name], at, Kind::U8, bit);
                b.ranged(&["Ammo", g.ammo], ammo, kind, 0, most);
            } else {
                b.info(&["Weapons", g.name], self.owned(d, g));
                if self.owned(d, g) {
                    b.info(&["Ammo", g.ammo], read(d, ammo, kind, false).unwrap_or_default());
                } else {
                    b.ranged(&["Ammo", g.ammo], ammo, kind, 0, most);
                }
            }
        }
        b.finish(self.kind, if live { Checksum::Custom(settle) } else { Checksum::None })
    }
}

impl Late {
    fn fits(&self, d: &[u8]) -> bool {
        d.len() == self.size && level_name(d).is_some() && (1..=self.levels).contains(&d[self.level]) && (self.kind != TR4 || d[SUMMED.end] == sum(d))
    }

    fn read(&self, d: &[u8]) -> TreeDoc {
        let mut b = begin(d, self.level);
        for (i, name) in [tx("Small medipacks"), tx("Large medipacks"), tx("Flares")].into_iter().enumerate() {
            count(&mut b, d, &["Lara", name], self.small + 2 * i, Kind::U16, MOST);
        }
        b.ranged(&["Lara", tx("Secrets found")], self.secrets.0, Kind::U8, 0, self.secrets.1);
        for (name, at) in self.guns.iter().chain(self.tools) {
            b.tick(&["Weapons", name], *at, Kind::U8, 0);
        }
        for (name, at) in self.ammo {
            let shells = name.starts_with("Shotgun");
            let (kind, most) = if shells { (SHELLS, open_to(65_534 / PELLETS as i64)) } else { (Kind::U16, MOST) };
            count(&mut b, d, &["Ammo", name], *at, kind, most);
        }
        b.finish(self.kind, Checksum::Custom(settle))
    }

    /// A gun that was added needs an ammo type loaded; one that was dropped keeps nothing.
    fn load(&self, d: &mut [u8]) {
        const LOADED: u8 = 0x38;
        for (_, at) in self.guns {
            if d[*at] & 1 == 0 {
                d[*at] = 0;
            } else if d[*at] & LOADED == 0 {
                d[*at] |= 8;
            }
        }
    }
}

/// The later games write -1 for something that never runs out.
fn count(b: &mut Builder, d: &[u8], path: &[&str], at: usize, kind: Kind, most: i64) {
    if le16(d, at) == u16::MAX {
        b.info(path, tx("Unlimited"));
    } else {
        b.ranged(path, at, kind, 0, most);
    }
}

fn begin(d: &[u8], level: usize) -> Builder<'_> {
    let mut b = Builder::new(d);
    b.info(&["Lara", tx("Level name")], accents(level_name(d).unwrap_or_default()));
    b.info(&["Lara", tx("Level")], d[level]);
    b.info(&["Lara", tx("Save number")], le32(d, NAME));
    b
}

fn settle(d: &mut Vec<u8>) {
    if let Some(g) = EARLY.iter().find(|g| g.size == d.len()) {
        g.follow(d);
    } else if let Some(g) = LATE.iter().find(|g| g.size == d.len()) {
        g.load(d);
        if g.kind == TR4 {
            d[SUMMED.end] = sum(d);
        }
    }
}

pub fn looks(d: &[u8]) -> bool {
    EARLY.iter().any(|g| g.fits(d)) || LATE.iter().any(|g| g.fits(d))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let early = EARLY.iter().find(|g| g.fits(d)).map(|g| g.read(d));
    early.or_else(|| LATE.iter().find(|g| g.fits(d)).map(|g| g.read(d))).ok_or_else(|| problem!(Layout, "This save has a layout that is not known yet").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(size: usize) -> Vec<u8> {
        let mut d = vec![0; size];
        d[..5].copy_from_slice(b"Caves");
        d[NAME] = 7;
        d
    }

    /// A save on level 3 with a shotgun and 10 shells, plus 90 rounds for the Uzis Lara lost.
    fn early(g: &Early) -> (Vec<u8>, usize) {
        let mut d = named(g.size);
        d[g.level] = 3;
        let shift = g.shift(&d);
        d[g.weapons + shift] = 1 | 2 | 16;
        d[g.small + shift] = 4;
        d[g.ammo + shift + 2] = 90;
        d[g.ammo + shift + 4] = 60;
        let live = 0x900;
        d[live..live + 4].copy_from_slice(&1000u32.to_le_bytes());
        d[live + 3 * g.stride] = 60;
        let end = if g.stride == 4 { 4 * g.guns.len() + 8 } else { 48 };
        d[live + end..live + end + 4].fill(0xff);
        (d, live + g.stride)
    }

    #[test]
    fn both_copies_of_the_ammo_follow_the_guns() {
        for g in &EARLY {
            let (d, live) = early(g);
            assert!(looks(&d), "{}", g.kind);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, g.kind);
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!((doc.view["Ammo"]["Shotgun ammo"].clone(), doc.view["Weapons"]["Uzis"].clone()), (10.into(), false.into()));
            doc.set("/Ammo/Shotgun ammo", 1000.into()).unwrap();
            doc.set("/Weapons/Uzis", true.into()).unwrap();
            doc.set("/Lara/Small medipacks", 9.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            let shift = g.shift(&out);
            assert_eq!((le32(&out, live + g.stride), le32(&out, live + 2 * g.stride)), (90, 6000));
            assert_eq!((out[g.small + shift], out[g.weapons + shift]), (9, 1 | 2 | 8 | 16));
            assert_eq!(g.agreeing(&out), Some(live), "{}", g.kind);
        }
    }

    #[test]
    fn ammo_of_carried_guns_is_only_shown_when_the_copies_disagree() {
        for g in &EARLY {
            let (mut d, live) = early(g);
            d[live + 2 * g.stride] = 61;
            let mut doc = parse(&d).unwrap();
            assert!(!doc.editable.contains_key("/Ammo/Shotgun ammo"));
            doc.set("/Ammo/Uzi ammo", 5.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view["Ammo"]["Uzi ammo"], 5);
            assert_eq!(out[live..], d[live..]);
        }
    }

    #[test]
    fn a_new_gun_is_loaded_and_the_sum_is_right() {
        for g in &LATE {
            let mut d = named(g.size);
            d[g.level] = 2;
            d[g.guns[1].1] = 0x11;
            d[g.small + 4..g.small + 6].fill(0xff);
            if g.kind == TR4 {
                d[SUMMED.end] = sum(&d);
            }
            assert!(looks(&d), "{}", g.kind);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Lara"]["Flares"], "Unlimited");
            doc.set("/Weapons/Uzis", true.into()).unwrap();
            doc.set("/Ammo/Uzi ammo", 300.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!((out[g.guns[0].1], out[g.guns[1].1], le16(&out, g.ammo[0].1)), (9, 0x11, 300));
            assert!(looks(&out));
            doc.set("/Weapons/Shotgun", false.into()).unwrap();
            assert_eq!(doc.to_bytes().unwrap()[g.guns[1].1], 0);
        }
    }

    #[test]
    fn the_last_revelation_counts_shells() {
        let g = &LATE[0];
        let mut d = named(g.size);
        d[g.level] = 2;
        d[0x19c..0x19e].copy_from_slice(&792u16.to_le_bytes());
        d[SUMMED.end] = sum(&d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Ammo"]["Shotgun normal ammo"], 132);
        doc.set("/Ammo/Shotgun normal ammo", 10.into()).unwrap();
        assert_eq!(le16(&doc.to_bytes().unwrap(), 0x19c), 60);
    }

    #[test]
    fn chronicles_counts_shells_too() {
        let g = &LATE[1];
        let mut d = named(g.size);
        d[g.level] = 2;
        d[0x1a2..0x1a4].copy_from_slice(&36u16.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Ammo"]["Shotgun wideshot ammo"], 6);
        doc.set("/Ammo/Shotgun normal ammo", 10.into()).unwrap();
        assert_eq!(le16(&doc.to_bytes().unwrap(), 0x1a0), 60);
        doc.set("/Lara/Secrets found", 12.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[0x1c3], out[0x1d7]), (0, 12));
    }

    #[test]
    fn level_names_read_with_their_accents() {
        assert_eq!(accents(b"Le D)esert du Nevada"), "Le Désert du Nevada");
        assert_eq!(accents(b"Village C(otier (1)"), "Village Côtier (1)");
    }
}
