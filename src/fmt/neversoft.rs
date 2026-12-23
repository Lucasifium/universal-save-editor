//! Gun and Tony Hawk's American Wasteland saves. Both hold two lists of the engine's script values:
//! a short one for the load screen, then everything else. A value's name is kept as its CRC-32 and
//! a whole number takes only as many bytes as it needs, so every number is widened for editing and
//! packed again on save. The rest of the file, which never changes its size, is filled with "i".

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Gun save";
pub const KIND_THAW: &str = "Tony Hawk's American Wasteland save";
const HEAD: usize = 20;
/// The version of the file, by game.
const GUN: u32 = 62;
const THAW: u32 = 61;
/// Saves nest their values seven deep at most.
const MAX_DEPTH: u8 = 32;

/// CRC-32 without the last inversion, the way the engine makes it.
fn crc(parts: &[&[u8]]) -> u32 {
    parts.iter().fold(u32::MAX, |c, p| super::crc32_raw(c, p))
}

fn id(name: &str) -> u32 {
    crc(&[name.as_bytes()])
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// The size of everything before the filling.
fn used(d: &[u8]) -> Option<usize> {
    let n = u32_at(d, 12)? as usize;
    let list = HEAD.checked_add(u32_at(d, 8)? as usize)?;
    (list <= n && n <= d.len() && u32_at(d, 4)? == crc(&[&d[HEAD..list]])).then_some(n)
}

pub fn looks(d: &[u8]) -> bool {
    matches!(u32_at(d, 16), Some(GUN | THAW)) && used(d).is_some()
}

/// Copies a list of values, either widening every whole number or packing it again.
struct Copy<'a> {
    d: &'a [u8],
    at: usize,
    out: Vec<u8>,
    widen: bool,
    /// The names down to the value being read, and where each widened number went.
    path: Vec<u32>,
    found: Vec<(Vec<u32>, usize)>,
}

impl<'a> Copy<'a> {
    fn new(d: &'a [u8], widen: bool) -> Self {
        Copy { d, at: HEAD, out: d[..HEAD.min(d.len())].to_vec(), widen, path: vec![], found: vec![] }
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let part = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(part)
    }

    fn copy(&mut self, n: usize) -> Option<()> {
        let part = self.take(n)?;
        self.out.extend(part);
        Some(())
    }

    fn list(&mut self, depth: u8) -> Option<()> {
        if depth == 0 {
            return None;
        }
        loop {
            let tag = self.take(1)?[0];
            if tag == 0 {
                self.out.push(0);
                return Some(());
            }
            let name = self.take(match tag & 0xC0 {
                0 => 4,
                0x40 => 2,
                _ => 1,
            })?;
            self.path.push(name.iter().rev().fold(0, |n, &b| n << 8 | u32::from(b)));
            let kind = tag & 0x3F;
            if let Some(n) = self.whole(kind)? {
                let small = if self.widen { 1 } else { smallest(n) };
                self.out.push(tag & 0xC0 | small);
                self.out.extend(name);
                if small == 1 {
                    self.found.push((self.path.clone(), self.out.len()));
                }
                self.out.extend(&n.to_le_bytes()[..size(small)?]);
            } else {
                self.out.push(tag);
                self.out.extend(name);
                self.value(kind, depth)?;
            }
            self.path.pop();
        }
    }

    /// A whole number of any width; `Some(None)` when the value is something else.
    fn whole(&mut self, kind: u8) -> Option<Option<i32>> {
        if !matches!(kind, 1 | 14..=18) {
            return Some(None);
        }
        let raw = self.take(size(kind)?)?;
        let n = raw.iter().rev().fold(0u32, |n, &b| n << 8 | u32::from(b)) as i32;
        Some(Some(match kind {
            14 => i32::from(n as i8),
            15 => i32::from(n as i16),
            _ => n,
        }))
    }

    fn value(&mut self, kind: u8, depth: u8) -> Option<()> {
        match kind {
            3 | 4 => {
                let n = self.d.get(self.at..)?.iter().position(|&b| b == 0)?;
                self.copy(n + 1)
            }
            10 => self.list(depth - 1),
            12 => {
                let head = self.take(3)?;
                self.out.extend(head);
                for _ in 0..u16::from_le_bytes([head[1], head[2]]) {
                    if depth == 1 {
                        return None;
                    }
                    self.value(head[0], depth - 1)?;
                }
                Some(())
            }
            _ => self.copy(size(kind)?),
        }
    }
}

/// How many bytes a value of that type takes.
fn size(kind: u8) -> Option<usize> {
    Some(match kind {
        1 | 2 | 13 => 4,
        5 => 8,
        6 => 12,
        14 | 16 => 1,
        15 | 17 => 2,
        // Zero, whole or not, is told by its type alone.
        18 | 19 => 0,
        _ => return None,
    })
}

/// The type the game gives a whole number.
fn smallest(n: i32) -> u8 {
    match n {
        0 => 18,
        1..=0xFF => 16,
        -0x80..=-1 => 14,
        0x100..=0xFFFF => 17,
        -0x8000..=-0x81 => 15,
        _ => 1,
    }
}

/// Every number and where it is.
type Found = Vec<(Vec<u32>, usize)>;

/// The save with its numbers widened.
fn widen(d: &[u8]) -> Option<(Vec<u8>, Found)> {
    let n = used(d)?;
    let mut c = Copy::new(&d[..n], true);
    c.list(MAX_DEPTH)?;
    if c.at != HEAD + u32_at(d, 8)? as usize {
        return None;
    }
    c.found.clear();
    c.list(MAX_DEPTH)?;
    (c.at == n).then_some((c.out, c.found))
}

/// The save with these widened numbers packed again: the original bytes when nothing changed.
fn put_back(original: &[u8], wide: &[u8]) -> Vec<u8> {
    if widen(original).is_some_and(|w| w.0 == wide) {
        return original.to_vec();
    }
    let mut c = Copy::new(wide, false);
    if wide.len() < HEAD || c.list(MAX_DEPTH).is_none() {
        return vec![];
    }
    let list = c.out.len();
    if c.list(MAX_DEPTH).is_none() {
        return vec![];
    }
    let mut out = c.out;
    let n = out.len();
    out[8..12].copy_from_slice(&((list - HEAD) as u32).to_le_bytes());
    out[12..16].copy_from_slice(&(n as u32).to_le_bytes());
    let sum = crc(&[&out[HEAD..list]]);
    out[4..8].copy_from_slice(&sum.to_le_bytes());
    let sum = crc(&[&[0; 4], &out[4..]]);
    out[..4].copy_from_slice(&sum.to_le_bytes());
    if n > original.len() {
        return vec![];
    }
    out.resize(original.len(), b'i');
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Gun or Tony Hawk's American Wasteland save".into());
    }
    if used(d).and_then(|n| Some(u32_at(d, 0)? == crc(&[&[0; 4], &d[4..n]]))) != Some(true) {
        return Err("the save is damaged: its checksum doesn't match".into());
    }
    let (wide, found) = widen(d).ok_or("the save's values could not be read")?;
    let at = |path: &[&str]| {
        let path: Vec<u32> = path.iter().map(|x| id(x)).collect();
        found.iter().find(|f| f.0 == path).map(|f| f.1)
    };
    let mut b = Builder::new(&wide);
    let gun = u32_at(d, 16) == Some(GUN);
    if gun {
        cole(&mut b, &wide, &found, at);
    } else if let Some(cash) = at(&["globalinfo", "career", "cashmoney"]) {
        b.ranged(&["Career", "Cash"], cash, Kind::I32, 0, 9_999_999);
        if let Some(days) = at(&["globalinfo", "career", "dayspassed"]) {
            b.info(&["Career", "Days passed"], super::fields::read(&wide, days, Kind::I32, false).unwrap_or_default());
        }
    }
    if b.is_empty() {
        return Err("the save has no career in it yet".into());
    }
    b.inside(d, put_back);
    Ok(b.finish(if gun { KIND } else { KIND_THAW }, Checksum::None))
}

/// The hero of Gun. What he carries is kept twice: as it was at the last checkpoint and at the start of the mission.
fn cole(b: &mut Builder, wide: &[u8], found: &Found, at: impl Fn(&[&str]) -> Option<usize>) {
    // The group of the hero's own values has a name nobody has worked out.
    let own = |rest: &[&str]| {
        let rest: Vec<u32> = rest.iter().map(|x| id(x)).collect();
        found.iter().find(|f| f.0.first() == Some(&id("globalinfo")) && f.0.get(1) == Some(&0x8819_FF92) && f.0.ends_with(&rest)).map(|f| f.1)
    };
    if let Some(cash) = own(&["cash"]) {
        b.ranged(&["Colton", "Cash"], cash, Kind::I32, 0, 9_999_999);
    }
    for (key, name) in [("health", "Health"), ("gunhand", "Guns"), ("melee", "Melee"), ("quickdraw", "Quickdraw"), ("horse", "Horse")] {
        if let Some(at) = own(&["stats", key]) {
            b.ranged(&["Skills", name], at, Kind::I32, 0, 100);
        }
    }
    for (key, name) in [("pistol", "Pistol rounds"), ("rifle", "Rifle rounds"), ("shotgun", "Shotgun shells"), ("bow", "Arrows"), ("dynamite", "Dynamite"), ("molotov", "Molotov cocktails")] {
        let [now, start] = ["heroinfo_checkpoint", "heroinfo_mission"].map(|who| at(&["globalinfo", who, "hero_weapon", key]));
        if let Some(now) = now {
            // A full load of every kind opens at 100; more than that is kept.
            let have = u32_at(wide, now).map_or(0, i64::from);
            b.ranged(&["Ammunition", name], now, Kind::I32, 0, have.max(100));
            if let Some(start) = start {
                b.mirror(&["Ammunition", name], start);
            }
        }
    }
    for (key, name) in [("enemies_killed", "Enemies killed"), ("horses_lost", "Horses lost")] {
        if let Some(at) = own(&[key]) {
            b.info(&["Colton", name], super::fields::read(wide, at, Kind::I32, false).unwrap_or_default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn number(name: u32, n: i32) -> Vec<u8> {
        let kind = smallest(n);
        [&[kind][..], &name.to_le_bytes(), &n.to_le_bytes()[..size(kind).unwrap()]].concat()
    }

    fn list(name: u32, parts: &[Vec<u8>]) -> Vec<u8> {
        [&[10][..], &name.to_le_bytes(), &parts.concat(), &[0]].concat()
    }

    fn synthetic(version: u32, body: &[Vec<u8>]) -> Vec<u8> {
        let head = [&[0x83, 0x2B][..], b"Player\0", &[0]].concat();
        let n = (HEAD + head.len() + body.concat().len() + 1) as u32;
        let mut d = [[0; 8].to_vec(), (head.len() as u32).to_le_bytes().to_vec(), n.to_le_bytes().to_vec(), version.to_le_bytes().to_vec(), head.clone(), body.concat(), vec![0]].concat();
        let sum = crc(&[&head]);
        d[4..8].copy_from_slice(&sum.to_le_bytes());
        let sum = crc(&[&[0; 4], &d[4..]]);
        d[..4].copy_from_slice(&sum.to_le_bytes());
        d.resize(1024, b'i');
        d
    }

    fn gun() -> Vec<u8> {
        let carried = |who: &str| list(id(who), &[list(id("hero_weapon"), &[number(id("pistol"), 268), number(id("rifle"), 0)])]);
        let hero = list(0x8819_FF92, &[list(id("stats"), &[number(id("health"), 40)]), list(0xEFA3_DCBC, &[number(id("cash"), 325), number(id("enemies_killed"), 7)])]);
        let flags = [&[12][..], &id("globalflags").to_le_bytes(), &[16, 3, 0, 9, 8, 7]].concat();
        synthetic(GUN, &[list(id("globalinfo"), &[flags, carried("heroinfo_checkpoint"), hero, carried("heroinfo_mission")])])
    }

    #[test]
    fn numbers_grow_and_shrink_in_a_file_of_the_same_size() {
        let d = gun();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!((&t.view["Colton"]["Cash"], &t.view["Skills"]["Health"], &t.view["Ammunition"]["Pistol rounds"], &t.view["Ammunition"]["Rifle rounds"]), (&325.into(), &40.into(), &268.into(), &0.into()));
        t.set("/Colton/Cash", Value::from(1_000_000)).unwrap();
        t.set("/Skills/Health", Value::from(0)).unwrap();
        t.set("/Ammunition/Rifle rounds", Value::from(90)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let back = parse(&out).unwrap();
        assert_eq!((&back.view["Colton"]["Cash"], &back.view["Skills"]["Health"], &back.view["Ammunition"]["Rifle rounds"]), (&1_000_000.into(), &0.into(), &90.into()));
        let (wide, found) = widen(&out).unwrap();
        let rifles: Vec<_> = found.iter().filter(|f| f.0.last() == Some(&id("rifle"))).map(|f| u32_at(&wide, f.1)).collect();
        assert_eq!(rifles, [Some(90), Some(90)]);
    }

    #[test]
    fn american_wasteland_shows_its_cash() {
        let d = synthetic(THAW, &[list(id("globalinfo"), &[list(id("career"), &[number(id("cashmoney"), 500), number(id("dayspassed"), 23)])])]);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.kind_name, KIND_THAW);
        t.set("/Career/Cash", Value::from(70_000)).unwrap();
        assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view["Career"]["Cash"], 70_000);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = gun();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
            let mut x = d.clone();
            x[n] ^= 0xFF;
            let _ = parse(&x);
            // The same again past the checksums.
            let _ = widen(&x);
            let _ = put_back(&d, &x[..n]);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("gun", &gun(), 30);
    }
}
