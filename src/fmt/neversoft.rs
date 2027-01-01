//! Gun, Tony Hawk's American Wasteland and Guitar Hero III saves. All hold two lists of the engine's
//! script values: a short one for the load screen, then everything else. A value's name is kept as its CRC-32 and
//! a whole number takes only as many bytes as it needs, so every number is widened for editing and
//! packed again on save. The rest of the file, which never changes its size, is filled with "i".

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Gun save";
pub const KIND_THAW: &str = "Tony Hawk's American Wasteland save";
pub const KIND_GH3: &str = "Guitar Hero III (PlayStation 2) save";
/// The version of the file, by game.
const GUN: u32 = 62;
const THAW: u32 = 61;
const GUITAR_HERO: u32 = 54;

/// What stands before the values. The version ends it.
#[derive(Clone, Copy, PartialEq)]
struct Head {
    len: usize,
    /// Where the size of everything before the filling is.
    size: usize,
}

const HEAD: Head = Head { len: 20, size: 12 };
/// Two empty words more.
const HEAD_GH3: Head = Head { len: 28, size: 20 };

fn head(d: &[u8]) -> Option<Head> {
    match u32_at(d, 16)? {
        GUN | THAW => Some(HEAD),
        0 if u32_at(d, 24)? == GUITAR_HERO && u32_at(d, 12)? == 0 => Some(HEAD_GH3),
        _ => None,
    }
}
/// Saves nest their values seven deep at most.
const MAX_DEPTH: u8 = 32;

/// CRC-32 without the last inversion, the way the engine makes it.
fn crc(parts: &[&[u8]]) -> u32 {
    parts.iter().fold(u32::MAX, |c, p| super::crc32_raw(c, p))
}

fn id(name: &str) -> u32 {
    crc(&[name.as_bytes()])
}

/// The size of everything before the filling.
fn used(d: &[u8]) -> Option<usize> {
    let head = head(d)?;
    let n = u32_at(d, head.size)? as usize;
    let list = head.len.checked_add(u32_at(d, 8)? as usize)?;
    (list <= n && n <= d.len() && u32_at(d, 4)? == crc(&[&d[head.len..list]])).then_some(n)
}

pub fn looks(d: &[u8]) -> bool {
    used(d).is_some()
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
    /// The same for each text.
    texts: Vec<(Vec<u32>, usize)>,
}

impl<'a> Copy<'a> {
    fn new(d: &'a [u8], head: Head, widen: bool) -> Self {
        Copy { d, at: head.len, out: d[..head.len.min(d.len())].to_vec(), widen, path: vec![], found: vec![], texts: vec![] }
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
                if kind == 3 {
                    self.texts.push((self.path.clone(), self.out.len()));
                }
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

/// Every number, or every text, and where it is.
type Found = Vec<(Vec<u32>, usize)>;

/// The save with its numbers widened.
fn widen(d: &[u8]) -> Option<(Vec<u8>, Found, Found)> {
    let (n, head) = (used(d)?, head(d)?);
    let mut c = Copy::new(&d[..n], head, true);
    c.list(MAX_DEPTH)?;
    if c.at != head.len + u32_at(d, 8)? as usize {
        return None;
    }
    c.found.clear();
    c.list(MAX_DEPTH)?;
    (c.at == n).then_some((c.out, c.found, c.texts))
}

/// The save with these widened numbers packed again: the original bytes when nothing changed.
fn put_back(original: &[u8], wide: &[u8]) -> Vec<u8> {
    if widen(original).is_some_and(|w| w.0 == wide) {
        return original.to_vec();
    }
    let Some(head) = head(original) else { return vec![] };
    let mut c = Copy::new(wide, head, false);
    if wide.len() < head.len || c.list(MAX_DEPTH).is_none() {
        return vec![];
    }
    let list = c.out.len();
    if c.list(MAX_DEPTH).is_none() {
        return vec![];
    }
    let mut out = c.out;
    let n = out.len();
    out[8..12].copy_from_slice(&((list - head.len) as u32).to_le_bytes());
    out[head.size..head.size + 4].copy_from_slice(&(n as u32).to_le_bytes());
    let sum = crc(&[&out[head.len..list]]);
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
        return Err(problem!(OtherFile, "not a Gun, Tony Hawk's American Wasteland or Guitar Hero III save").into());
    }
    if used(d).and_then(|n| Some(u32_at(d, 0)? == crc(&[&[0; 4], &d[4..n]]))) != Some(true) {
        return Err(problem!(Checksum, "the save is damaged: its checksum doesn't match").into());
    }
    let (wide, found, texts) = widen(d).ok_or(problem!(Damaged, "the save's values could not be read"))?;
    let at = |path: &[&str]| {
        let path: Vec<u32> = path.iter().map(|x| id(x)).collect();
        found.iter().find(|f| f.0 == path).map(|f| f.1)
    };
    let mut b = Builder::new(&wide);
    let kind = match u32_at(d, 16) {
        Some(GUN) => KIND,
        Some(THAW) => KIND_THAW,
        _ => KIND_GH3,
    };
    if kind == KIND {
        cole(&mut b, &wide, &found, at);
    } else if kind == KIND_GH3 {
        guitar_hero(&mut b, &wide, &found, &texts);
    } else if let Some(cash) = at(&["globalinfo", "career", "cashmoney"]) {
        b.ranged(&["Career", "Cash"], cash, Kind::I32, 0, OPEN);
        if let Some(days) = at(&["globalinfo", "career", "dayspassed"]) {
            b.info(&["Career", "Days passed"], super::fields::read(&wide, days, Kind::I32, false).unwrap_or_default());
        }
    }
    if b.is_empty() {
        return Err(problem!(Missing, "the save has no career in it yet").into());
    }
    b.inside(d, put_back);
    let doc = b.finish(kind, Checksum::None);
    Ok(if kind == KIND_GH3 { doc.with_note(crate::i18n::tx("Close the emulator first.")) } else { doc })
}

/// The songs of the store, and the one the game gives for finishing the career.
const SONGS: [(&str, &str); 24] = [
    ("avalancha", "Avalancha"),
    ("cantbesaved", "Can't Be Saved"),
    ("closer", "Closer"),
    ("dontholdback", "Don't Hold Back"),
    ("downndirty", "Down 'N Dirty"),
    ("fcpremix", "F.C.P.R.E.M.I.X."),
    ("generationrock", "Generation Rock"),
    ("gothatfar", "Go That Far"),
    ("hierkommtalex", "Hier Kommt Alex"),
    ("imintheband", "I'm in the Band"),
    ("impulse", "Impulse"),
    ("inlove", "In Love"),
    ("mauvaisgarcon", "Mauvais Garçon"),
    ("metalheavylady", "Metal Heavy Lady"),
    ("minuscelsius", "Minus Celsius"),
    ("mycurse", "My Curse"),
    ("nothingformehere", "Nothing for Me Here"),
    ("prayeroftherefugee", "Prayer of the Refugee"),
    ("radiosong", "Radio Song"),
    ("ruby", "Ruby"),
    ("shebangsadrum", "She Bangs the Drums"),
    ("takethislife", "Take This Life"),
    ("thewayitends", "The Way It Ends"),
    ("thrufireandflames", "Through the Fire and Flames"),
];

/// Guitar Hero III keeps everything in one group whose name is unknown.
const PROGRESS: u32 = 0x5169_1862;

fn guitar_hero(b: &mut Builder, wide: &[u8], found: &Found, texts: &Found) {
    let number = |path: [u32; 3]| found.iter().find(|f| f.0 == path).map(|f| f.1);
    for (key, title) in SONGS {
        if let Some(at) = number([PROGRESS, id(key), id("unlocked")]) {
            b.pick(&["Bonus songs", title, "Owned"], at, Kind::U32, &[("No".into(), 0), ("Yes".into(), 1)]);
        }
    }
    let mut seen = vec![];
    for (path, at) in texts {
        // No card holds this many bands.
        if seen.len() == 64 {
            break;
        }
        let [PROGRESS, band, name] = path[..] else { continue };
        let Some(cash) = number([PROGRESS, band, id("cash")]).filter(|_| name == id("name")) else { continue };
        let text: String = wide[*at..].iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect();
        if !text.is_empty() {
            let text = super::fields::unique(&mut seen, &text);
            b.info(&["Bands", &text], super::fields::read(wide, cash, Kind::I32, false).unwrap_or_default());
        }
    }
}

/// The hero of Gun. What he carries is kept twice: as it was at the last checkpoint and at the start of the mission.
fn cole(b: &mut Builder, wide: &[u8], found: &Found, at: impl Fn(&[&str]) -> Option<usize>) {
    // The group of the hero's own values has an unknown name.
    let own = |rest: &[&str]| {
        let rest: Vec<u32> = rest.iter().map(|x| id(x)).collect();
        found.iter().find(|f| f.0.first() == Some(&id("globalinfo")) && f.0.get(1) == Some(&0x8819_FF92) && f.0.ends_with(&rest)).map(|f| f.1)
    };
    if let Some(cash) = own(&["cash"]) {
        b.ranged(&["Colton", "Cash"], cash, Kind::I32, 0, OPEN);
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
        let n = (20 + head.len() + body.concat().len() + 1) as u32;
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
        let (wide, found, _) = widen(&out).unwrap();
        let rifles: Vec<_> = found.iter().filter(|f| f.0.last() == Some(&id("rifle"))).map(|f| u32_at(&wide, f.1)).collect();
        assert_eq!(rifles, [Some(90), Some(90)]);
    }

    fn guitar_hero_save() -> Vec<u8> {
        let song = |key: &str, on| list(id(key), &[number(id("unlocked"), on)]);
        let name = [&[3][..], &id("name").to_le_bytes(), b"Player\0"].concat();
        let band = list(7, &[number(id("cash"), 13_840), name]);
        let d = synthetic(0, &[list(PROGRESS, &[song("ruby", 0), band, song("closer", 1)])]);
        let used = u32_at(&d, 12).unwrap() as usize;
        let head = [&d[..12], &[0; 8], &(used as u32 + 8).to_le_bytes(), &GUITAR_HERO.to_le_bytes()].concat();
        let mut d = [&head, &d[20..]].concat();
        let sum = crc(&[&[0; 4], &d[4..used + 8]]);
        d[..4].copy_from_slice(&sum.to_le_bytes());
        d
    }

    #[test]
    fn guitar_hero_opens_its_songs() {
        let d = guitar_hero_save();
        let mut t = parse(&d).unwrap();
        assert_eq!((t.kind_name.as_str(), t.to_bytes().unwrap()), (KIND_GH3, d.clone()));
        assert_eq!((&t.view["Bonus songs"]["Ruby"]["Owned"], &t.view["Bonus songs"]["Closer"]["Owned"], &t.view["Bands"]["Player"]), (&"No".into(), &"Yes".into(), &13_840.into()));
        t.set("/Bonus songs/Ruby/Owned", Value::from("Yes")).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!((out.len(), &parse(&out).unwrap().view["Bonus songs"]["Ruby"]["Owned"]), (d.len(), &"Yes".into()));
        crate::edit_fuzz::edits_hold("gh3", &d, 20);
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
