//! F.E.A.R. and its two expansions (`Slot01.sav`). The engine packs its save bit by bit and writes
//! a marker after every value, so the values are found by the markers around them. The player's
//! state is kept three times: with the gear, with the body the level holds, and for the display.
use std::ops::Range;

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "F.E.A.R. save";
pub(super) const MARK: u32 = 0xABCD_EFAF;
const HEAD: [u8; 13] = [0xD2, 7, 0, 0, 0xAF, 0xEF, 0xCD, 0xAB, 1, 0xAF, 0xEF, 0xCD, 0xAB];
/// Seconds played, as a double after the header.
const TIME: usize = 33;
/// The display's copy starts with the bits it takes and its number; then health, damage, armor,
/// most health, most armor and every kind of ammo.
pub(super) const VIEW: usize = 24;
/// In the first game the display's copy also has the medkits, this far behind the ammo.
const VIEW_MEDKITS: usize = 251;
const MEDKITS: i64 = 10;
/// How many kinds of ammo each game knows.
const GAMES: [(usize, &str); 3] = [(35, "F.E.A.R."), (44, "F.E.A.R. Extraction Point"), (55, "F.E.A.R. Perseus Mandate")];

/// What the game calls the ammo, our name and the most the player can carry.
fn ammo(id: &str) -> Option<(&'static str, i64)> {
    Some(match id {
        "Pistol" => (tx("Pistol"), 200),
        "SMG" => (tx("Submachine gun"), 500),
        "AssaultRifle" => (tx("Assault rifle"), 450),
        "Shotgun" => (tx("Shotgun"), 180),
        "Rifle" => (tx("Semi-automatic rifle"), 200),
        "AdvancedRifle" => (tx("Advanced rifle"), 350),
        "NailGun" => (tx("Penetrator"), 250),
        "Cannon" => (tx("Repeating cannon"), 100),
        "Plasma" => (tx("Particle weapon"), 100),
        "Missile" => (tx("Rocket launcher"), 30),
        "Laser" => (tx("Laser carbine"), 600),
        "Minigun" => (tx("Minigun"), 900),
        "GrenadeLauncher" => (tx("Grenade launcher"), 80),
        "ChainLightningGun" => (tx("Lightning gun"), 80),
        "Frag" => (tx("Grenades"), 5),
        "Proximity" => (tx("Proximity mines"), 5),
        "Remote Charge" => (tx("Remote bombs"), 5),
        "DeployableTurretGrenade" => (tx("Turrets"), 3),
        _ => return None,
    })
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&HEAD)
}

/// `n` bits (up to 32) from bit `at`.
pub(super) fn bits(d: &[u8], at: usize, n: usize) -> u32 {
    let mut b = [0; 8];
    let from = d.get(at / 8..).unwrap_or_default();
    let have = from.len().min(8);
    b[..have].copy_from_slice(&from[..have]);
    ((u64::from_le_bytes(b) >> (at % 8)) & ((1 << n) - 1)) as u32
}

pub(super) fn put_bits(d: &mut [u8], at: usize, n: usize, v: u32) {
    for k in 0..n {
        let (byte, bit) = ((at + k) / 8, (at + k) % 8);
        d[byte] = d[byte] & !(1 << bit) | (((v >> k) & 1) as u8) << bit;
    }
}

/// The bits between one marker and the next.
pub(super) fn values(d: &[u8]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut last: Option<usize> = None;
    for (byte, w) in d.windows(5).enumerate() {
        let v = w.iter().rev().fold(0u64, |v, &b| v << 8 | u64::from(b));
        for bit in 0..8 {
            if (v >> bit) as u32 == MARK {
                let at = byte * 8 + bit;
                if let Some(from) = last.filter(|&f| f <= at) {
                    out.push(from..at);
                }
                last = Some(at + 32);
            }
        }
    }
    out
}

pub(super) fn text(d: &[u8], v: &Range<usize>) -> Option<String> {
    let n = v.len() / 8;
    if v.len() % 8 != 0 || !(2..=64).contains(&n) {
        return None;
    }
    let s: Vec<u8> = (0..n).map(|k| bits(d, v.start + 8 * k, 8) as u8).collect();
    let (end, name) = s.split_last()?;
    (*end == 0 && name.iter().all(|c| (b' '..0x7F).contains(c))).then(|| String::from_utf8_lossy(name).into_owned())
}

/// A list the game writes as a count, then a name and a value of `width` bits for each entry.
pub(super) fn list(d: &[u8], v: &[Range<usize>], i: usize, width: usize) -> Option<Vec<(String, usize)>> {
    let first = v.get(i).filter(|r| r.len() == 8)?;
    let n = bits(d, first.start, 8) as usize;
    let rows = v.get(i + 1..i + 1 + 2 * n)?;
    if n < 8 {
        return None;
    }
    rows.chunks(2).map(|r| if r[1].len() == width { Some((text(d, &r[0])?, r[1].start)) } else { None }).collect()
}

/// Where the player's state is, in bits from the start of the file.
#[derive(PartialEq, Debug)]
struct Player {
    slow_motion: usize,
    slow_motion_most: usize,
    /// Health and armor beside the gear, then in the level; the most of each follows the latter.
    gear: [usize; 2],
    body: [usize; 2],
    medkits: usize,
    /// Health, damage, armor, most health, most armor and ammo of the display.
    view: usize,
    ammo: Vec<(String, usize)>,
}

fn find(d: &[u8]) -> Result<Player, String> {
    let v = values(d);
    let mut gears = (0..v.len()).filter_map(|i| {
        let l = list(d, &v, i, 8)?;
        let has = |n: &str| l.iter().any(|(name, _)| name == n);
        (has("MedKit") && has("HealthMax")).then_some((i + 1 + 2 * l.len(), l))
    });
    let (at, gear) = gears.next().ok_or(problem!(NoPlayer, "This save has no player in it"))?;
    if gears.next().is_some() {
        return Err("This save has more than one player in it.".into());
    }
    let odd = || "The player in this save is laid out in a way this editor does not know.".to_string();
    // A name, then slow motion, a flag, the most of it, its rate, two more, and health and armor.
    let shape: Vec<usize> = v[at..].iter().skip(1).take(8).map(|r| r.len()).collect();
    if shape != [32, 1, 32, 32, 1, 8, 32, 32] {
        return Err(odd());
    }
    let start = |k: usize| v[at + k].start;
    let word = |at: usize| bits(d, at, 32);
    let [health, armor] = [start(7), start(8)];
    let view = v[at..].iter().take(45).find(|r| r.len() > 4000).ok_or_else(odd)?;
    let screen = view.start + VIEW;
    if bits(d, view.start, 16) as usize + 16 != view.len() {
        return Err(odd());
    }
    let most = [3, 4].map(|k| word(screen + 32 * k) as f32);
    let body = (at..v.len().min(at + 300).saturating_sub(3))
        .find(|&k| {
            v[k..k + 4].iter().all(|r| r.len() == 32)
                && word(v[k].start) == word(health)
                && word(v[k + 2].start) == word(armor)
                && [1, 3].map(|n| f32::from_bits(word(v[k + n].start))) == most
        })
        .ok_or_else(odd)?;
    let ammo = (body..v.len()).find_map(|i| list(d, &v, i, 32)).ok_or_else(odd)?;
    let medkits = gear.iter().find(|(n, _)| n == "MedKit").ok_or_else(odd)?.1;
    if !GAMES.iter().any(|(n, _)| *n == ammo.len()) || view.len() < VIEW + 32 * (5 + ammo.len()) + VIEW_MEDKITS + 8 {
        return Err(odd());
    }
    Ok(Player {
        slow_motion: start(1),
        slow_motion_most: start(3),
        gear: [health, armor],
        body: [v[body].start, v[body + 2].start],
        medkits,
        view: screen,
        ammo,
    })
}

/// The player's values on their own: health, armor, slow motion, medkits, then the ammo.
fn take(d: &[u8], p: &Player) -> Vec<u8> {
    let mut o = Vec::new();
    for at in [p.gear[0], p.gear[1], p.slow_motion] {
        o.extend(bits(d, at, 32).to_le_bytes());
    }
    o.extend(bits(d, p.medkits, 8).to_le_bytes());
    for (_, at) in &p.ammo {
        o.extend(bits(d, *at, 32).to_le_bytes());
    }
    o
}

/// Writes the values that changed back to every place the game keeps them.
fn put(d: &[u8], new: &[u8]) -> Vec<u8> {
    let mut o = d.to_vec();
    let Ok(p) = find(d) else { return o };
    let old = take(d, &p);
    for (k, (a, b)) in old.chunks_exact(4).zip(new.chunks_exact(4)).enumerate() {
        if a == b {
            continue;
        }
        let v = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        match k {
            0 | 1 => {
                put_bits(&mut o, p.gear[k], 32, v);
                put_bits(&mut o, p.body[k], 32, v);
                put_bits(&mut o, p.view + 64 * k, 32, f32::from_bits(v) as u32);
            }
            2 => put_bits(&mut o, p.slow_motion, 32, v),
            3 => {
                put_bits(&mut o, p.medkits, 8, v);
                if p.ammo.len() == GAMES[0].0 {
                    put_bits(&mut o, p.view + 32 * (5 + p.ammo.len()) + VIEW_MEDKITS, 8, v);
                }
            }
            _ => {
                put_bits(&mut o, p.ammo[k - 4].1, 32, v);
                put_bits(&mut o, p.view + 32 * (5 + k - 4), 32, v);
            }
        }
    }
    o
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let p = find(d)?;
    let inner = take(d, &p);
    let float = |at: usize| f32::from_bits(bits(d, at, 32));
    let most = |k: usize| bits(d, p.view + 32 * k, 32);
    let mut b = Builder::new(&inner);
    let player = tx("Player");
    let game = GAMES.iter().find(|(n, _)| *n == p.ammo.len()).map_or("", |(_, n)| n);
    b.info(&[player, tx("Game")], game);
    if let Some(t) = d.get(TIME..TIME + 8).and_then(|t| t.try_into().ok()).map(f64::from_le_bytes).filter(|t| (0.0..1e8).contains(t)) {
        let s = t as u64;
        b.info(&[player, tx("Time played")], format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60));
    }
    b.ranged(&[player, tx("Health")], 0, Kind::F32, 1, i64::from(most(3)));
    b.info(&[player, tx("Max health")], most(3));
    b.ranged(&[player, tx("Armor")], 4, Kind::F32, 0, i64::from(most(4)));
    let slow = float(p.slow_motion_most);
    b.ranged(&[player, tx("Slow motion")], 8, Kind::F32, 0, slow.ceil() as i64);
    b.ranged(&[player, tx("Medkits")], 12, Kind::I32, 0, MEDKITS);
    for (k, (id, _)) in p.ammo.iter().enumerate() {
        if let Some((name, cap)) = ammo(id) {
            b.ranged(&[tx("Ammo"), name], 16 + 4 * k, Kind::I32, 0, cap);
        }
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use serde_json::json;

    /// Writes values the way the engine does.
    #[derive(Default)]
    pub struct Packed(pub Vec<u8>, pub usize);

    impl Packed {
        pub fn bits(&mut self, n: usize, v: u32) {
            self.0.resize((self.1 + n).div_ceil(8) + 8, 0);
            put_bits(&mut self.0, self.1, n, v);
            self.1 += n;
        }
        pub fn value(&mut self, n: usize, v: u32) {
            self.bits(n, v);
            self.bits(32, MARK);
        }
        pub fn floats(&mut self, all: &[f32]) {
            all.iter().for_each(|f| self.value(32, f.to_bits()));
        }
        pub fn text(&mut self, s: &str) {
            s.bytes().chain([0]).for_each(|c| self.bits(8, c.into()));
            self.bits(32, MARK);
        }
    }

    fn sample() -> Vec<u8> {
        let mut p = Packed::default();
        p.value(32, 0x7D2);
        p.value(8, 1);
        for v in [4, 0, 0, 0] {
            p.bits(32, v);
        }
        p.bits(32, 3_725_000);
        let t = 3725.5f64.to_bits();
        p.bits(32, t as u32);
        p.bits(32, (t >> 32) as u32);
        p.value(1, 1);
        p.value(8, 9);
        for (n, v) in [("Armor Heavy", 0), ("Bomb", 0), ("Health Large", 0), ("HealthMax", 0), ("MedKit", 6), ("SlowMo", 0), ("SlowMo MP", 0), ("SlowMoFull", 0), ("SlowMoMax", 0)] {
            p.text(n);
            p.value(8, v);
        }
        p.text("Default");
        p.floats(&[2.5]);
        p.value(1, 0);
        p.floats(&[10.75, 0.35]);
        p.value(1, 1);
        p.value(8, 0);
        p.floats(&[80.5, 40.25, 100.0, 100.0]);
        p.value(1, 1);
        let kinds: Vec<String> = ["AssaultRifle", "Frag", "Pistol", "SMG"].map(String::from).into_iter().chain((4..35).map(|k| format!("Melee_{k}"))).collect();
        let held = |k: usize| [378, 2, 194, 1].get(k).copied().unwrap_or(0);
        let len = VIEW + 32 * 40 + 3000;
        p.bits(16, (len - 16) as u32);
        p.bits(8, 3);
        [80, 0, 40, 135, 100].iter().for_each(|&v| p.bits(32, v));
        (0..35).for_each(|k| p.bits(32, held(k)));
        p.bits(1, 1);
        (1..VIEW_MEDKITS).for_each(|_| p.bits(1, 0));
        p.bits(8, 6);
        (0..3000 - VIEW_MEDKITS - 8).for_each(|_| p.bits(1, 0));
        p.bits(32, MARK);
        p.floats(&[80.5, 135.0, 40.25, 100.0, 2000.0]);
        p.value(1, 0);
        p.value(8, 35);
        for (k, n) in kinds.iter().enumerate() {
            p.text(n);
            p.value(32, held(k));
        }
        p.value(32, 0);
        p.0.truncate(p.1.div_ceil(8));
        p.0
    }

    #[test]
    fn health_ammo_and_medkits_are_written_to_every_copy() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Player"]["Time played"], "1:02:05");
        assert_eq!(doc.view["Player"]["Medkits"], 6);
        assert_eq!(doc.view["Ammo"]["Pistol"], 194);
        doc.set("/Player/Health", json!(135)).unwrap();
        doc.set("/Player/Armor", json!(100)).unwrap();
        doc.set("/Player/Medkits", json!(10)).unwrap();
        doc.set("/Ammo/Submachine gun", json!(500)).unwrap();
        for (path, v) in [("/Player/Health", 136), ("/Player/Medkits", 11), ("/Ammo/Grenades", 6), ("/Ammo/Pistol", 201)] {
            assert!(doc.set(path, json!(v)).is_err(), "{path}");
        }
        let o = doc.to_bytes().unwrap();
        assert_eq!(o.len(), d.len());
        let p = find(&o).unwrap();
        assert_eq!(find(&d).unwrap(), p);
        assert_eq!(p.body.map(|at| f32::from_bits(bits(&o, at, 32))), [135.0, 100.0]);
        assert_eq!([0, 2, 8].map(|k| bits(&o, p.view + 32 * k, 32)), [135, 100, 500]);
        assert_eq!(bits(&o, p.view + 32 * 40 + VIEW_MEDKITS, 8), 10);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Slot01.sav", &sample(), 20);
    }

    #[test]
    fn a_save_without_a_player_is_refused() {
        let mut d = sample();
        assert!(parse(&d[..200]).is_err());
        d[0] = 0;
        assert!(!looks(&d));
    }
}
