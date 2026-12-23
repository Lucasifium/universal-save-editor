//! SpellForce: The Order of Dawn and its add-ons The Breath of Winter and Shadow of the Phoenix.
//! A save is a list of parts, each with a 16-byte head: number, packed or not, size, version, size
//! unpacked. An exported hero (`SAVE\CHAR`) is one packed part. A campaign save holds whole files
//! as parts, `DB.sav` among them, which is such a list again and has the hero in part 2000.
//! No checksum. Where the hero's values are: facts from the SpellForce Freegame Save Editor.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

const MAGIC: [u8; 8] = [0x12, 0xDD, 0x72, 0xDD, 3, 0, 0, 0];
const HEAD: usize = 20;
const FILE: u16 = 36;
const HERO: u16 = 2000;
const EXPORT: u16 = 7001;
/// What the game has told the player's client lately; the newest state of the hero is repeated.
const TOLD: u16 = 2070;
/// The biggest unpacked part we read.
const MOST: usize = 64 << 20;

struct Part {
    id: u16,
    packed: bool,
    /// Where the head is, and how long the part is as stored.
    at: usize,
    len: usize,
    size: usize,
}

fn i32_at(d: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn parts(d: &[u8]) -> Option<Vec<Part>> {
    if !d.starts_with(&MAGIC) {
        return None;
    }
    let (mut at, mut out) = (HEAD, vec![]);
    while at < d.len() {
        let len = usize::try_from(i32_at(d, at + 6)?).ok()?;
        let size = usize::try_from(i32_at(d, at + 12)?).ok().filter(|&n| n <= MOST)?;
        let packed = match u16::from_le_bytes([d[at + 4], d[at + 5]]) {
            0 if size == len => false,
            1 => true,
            _ => return None,
        };
        let end = (at + 16).checked_add(len).filter(|&e| e <= d.len())?;
        out.push(Part { id: u16::from_le_bytes([d[at], d[at + 1]]), packed, at, len, size });
        at = end;
    }
    Some(out)
}

impl Part {
    fn data(&self, d: &[u8]) -> Option<Vec<u8>> {
        use std::io::Read;
        let body = &d[self.at + 16..self.at + 16 + self.len];
        if !self.packed {
            return Some(body.to_vec());
        }
        let mut out = Vec::with_capacity(self.size);
        flate2::read::ZlibDecoder::new(body).take(self.size as u64 + 1).read_to_end(&mut out).ok()?;
        (out.len() == self.size).then_some(out)
    }

    /// The part with other contents, head included.
    fn write(&self, d: &[u8], data: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let body = if self.packed {
            let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            // Writing to memory can't fail.
            let _ = e.write_all(data);
            e.finish().unwrap_or_default()
        } else {
            data.to_vec()
        };
        let mut out = d[self.at..self.at + 16].to_vec();
        out[6..10].copy_from_slice(&(body.len() as u32).to_le_bytes());
        out[12..16].copy_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend(body);
        out
    }
}

/// Rewrites the parts `change` gives new contents for.
fn rebuild(d: &[u8], mut change: impl FnMut(&Part) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    let mut out = d.get(..HEAD)?.to_vec();
    for p in parts(d)? {
        match change(&p) {
            Some(data) => out.extend(p.write(d, &data)),
            None => out.extend(&d[p.at..p.at + 16 + p.len]),
        }
    }
    Some(out)
}

/// Where the file inside a campaign save's part starts (its name and some leftovers come first).
fn file_at(data: &[u8]) -> Option<usize> {
    data[..data.len().min(256)].windows(MAGIC.len()).position(|w| w == MAGIC)
}

/// How far into the hero's data the common layout starts.
fn start(id: u16, data: &[u8]) -> Option<usize> {
    if id == HERO {
        return Some(0);
    }
    // An export: a title, the map it came from and the time, then a few flags.
    let title = usize::try_from(i32_at(data, 0)?).ok().filter(|&n| n < 1000)?;
    let map = 4 + 2 * title;
    let map_len = usize::try_from(i32_at(data, map)?).ok().filter(|&n| n < 1000)?;
    Some(map + 4 + 2 * map_len + 4 + 11)
}

fn hero_ok(h: &[u8]) -> bool {
    h.len() >= 212 && i32_at(h, 0).is_some_and(|n| (0..1000).contains(&n)) && (1..=50).contains(&h[4]) && h[5] != 0 && (0..7).all(|i| (1..2000).contains(&i16::from_le_bytes([h[101 + 2 * i], h[102 + 2 * i]])))
}

/// The hero's data, and which part it is.
fn find(d: &[u8]) -> Option<(u16, Vec<u8>)> {
    let list = parts(d)?;
    if let Some(p) = list.first().filter(|p| p.id == EXPORT) {
        let data = p.data(d)?;
        return hero_ok(data.get(start(EXPORT, &data)?..)?).then_some((EXPORT, data));
    }
    for p in list.iter().filter(|p| p.id == FILE) {
        let data = p.data(d)?;
        let Some(inner) = file_at(&data).map(|at| &data[at..]) else { continue };
        let Some(hero) = parts(inner)?.into_iter().find(|p| p.id == HERO) else { continue };
        let hero = hero.data(inner)?;
        return hero_ok(&hero).then_some((HERO, hero));
    }
    None
}

/// Level, experience, name, money and free points, as the client was told them.
fn told(h: &[u8]) -> Vec<u8> {
    [&[0x45, 0x1F, 0x64, 0, 0, 0, h[4]], &h[185..189], &h[5..89], &h[161..181], &h[189..193]].concat()
}

fn replace(data: &mut [u8], from: &[u8], to: &[u8]) -> bool {
    let (mut at, mut any) = (0, false);
    while let Some(i) = data[at..].windows(from.len()).position(|w| w == from) {
        data[at + i..at + i + to.len()].copy_from_slice(to);
        at += i + to.len();
        any = true;
    }
    any
}

fn put(outer: &[u8], edited: &[u8]) -> Vec<u8> {
    let done = match find(outer) {
        Some((EXPORT, _)) => rebuild(outer, |p| (p.id == EXPORT).then(|| edited.to_vec())),
        Some((_, old)) => rebuild(outer, |p| {
            let data = p.data(outer).filter(|_| p.id == FILE)?;
            let at = file_at(&data)?;
            let inner = &data[at..];
            let file = rebuild(inner, |q| match q.id {
                HERO => Some(edited.to_vec()),
                TOLD => q.data(inner).and_then(|mut m| replace(&mut m, &told(&old), &told(edited)).then_some(m)),
                _ => None,
            })?;
            Some([&data[..at], &file].concat())
        }),
        None => None,
    };
    done.unwrap_or_else(|| outer.to_vec())
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&MAGIC) && find(d).is_some()
}

const ATTRIBUTES: [&str; 7] = ["Agility", "Charisma", "Dexterity", "Intelligence", "Stamina", "Strength", "Wisdom"];
const RESISTANCES: [&str; 4] = ["Fire", "Ice", "Black Magic", "Mind Magic"];
const SCHOOLS: [(&str, [&str; 4]); 7] = [
    ("Light Combat Arts", ["Piercing Weapons", "Light Blades", "Light Blunt Weapons", "Light Armor"]),
    ("Heavy Combat Arts", ["Heavy Blades", "Heavy Blunt Weapons", "Heavy Armor", "Shields"]),
    ("Ranged Combat", ["Bows", "Crossbows", "", ""]),
    ("White Magic", ["Life", "Nature", "Boons", ""]),
    ("Elemental Magic", ["Fire", "Ice", "Earth", ""]),
    ("Mind Magic", ["Enchantment", "Offensive", "Defensive", ""]),
    ("Black Magic", ["Death", "Necromancy", "Curses", ""]),
];

fn school(kind: u8, branch: u8) -> Option<String> {
    let (name, branches) = SCHOOLS.get(usize::from(kind).checked_sub(1)?)?;
    match usize::from(branch) {
        0 => Some((*name).to_string()),
        b => branches.get(b - 1).filter(|s| !s.is_empty()).map(|s| format!("{name}: {s}")),
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "not a SpellForce save";
    let (id, data) = find(d).ok_or(bad)?;
    let at = start(id, &data).ok_or(bad)?;
    let mut b = Builder::new(&data);
    let units: Vec<u16> = data[at + 5..at + 45].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
    b.info(&["Hero", "Name"], String::from_utf16_lossy(&units));
    b.ranged(&["Hero", "Level"], at + 4, Kind::U8, 1, 50);
    b.ranged(&["Hero", "Experience"], at + 185, Kind::U32, 0, 100_000_000);
    b.ranged(&["Hero", "Free ability points"], at + 189, Kind::U16, 0, 999);
    b.ranged(&["Hero", "Free attribute points"], at + 191, Kind::U16, 0, 999);
    // An exported hero often holds no purse, only leftover numbers where it would be.
    if id == HERO {
        for (i, name) in ["Gold", "Silver", "Copper"].iter().enumerate() {
            b.ranged(&["Money", name], at + 169 - 4 * i, Kind::U32, 0, 999_999);
        }
    }
    for (i, name) in ATTRIBUTES.iter().enumerate() {
        b.ranged(&["Attributes", name], at + 101 + 2 * i, Kind::U16, 1, 999);
    }
    for (i, name) in RESISTANCES.iter().enumerate() {
        b.ranged(&["Resistances", name], at + 115 + 2 * i, Kind::U16, 0, 100);
    }
    for i in 0..10 {
        let s = at + 129 + 3 * i;
        if (0..i).any(|k| data[at + 129 + 3 * k..at + 131 + 3 * k] == data[s..s + 2]) {
            continue;
        }
        if let Some(name) = school(data[s], data[s + 1]) {
            b.ranged(&["Schools", &name], s + 2, Kind::U8, 1, 20);
        }
    }
    b.inside(d, put);
    Ok(b.finish("SpellForce save", Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(id: u16, packed: bool, data: &[u8]) -> Vec<u8> {
        let mut head = vec![0u8; 16];
        head[..2].copy_from_slice(&id.to_le_bytes());
        head[4] = u8::from(packed);
        head[10] = 1;
        Part { id, packed, at: 0, len: 0, size: 0 }.write(&head, data)
    }

    fn list(all: &[Vec<u8>]) -> Vec<u8> {
        let mut d = MAGIC.to_vec();
        d.resize(HEAD, 0);
        d.extend(all.concat());
        d
    }

    fn hero() -> Vec<u8> {
        let mut h = vec![0u8; 212];
        h[0] = 100;
        h[4] = 7;
        for (i, c) in b"Player".iter().enumerate() {
            h[5 + 2 * i] = *c;
        }
        for i in 0..7 {
            h[101 + 2 * i] = 30;
        }
        h[129..159].fill(0xFF);
        h[129..132].copy_from_slice(&[7, 1, 12]);
        h[169] = 90;
        h[185] = 55;
        h
    }

    #[test]
    fn a_campaign_save_is_put_back_together() {
        let h = hero();
        let news = [vec![1, 2, 3], told(&h), vec![4, 5]].concat();
        let db = [b"DB.sav\0".to_vec(), list(&[part(9, true, b"other"), part(HERO, true, &h)])].concat();
        let map = [b"000_Map.sav\0".to_vec(), list(&[part(TOLD, true, &news)])].concat();
        let d = list(&[part(28, false, b"title"), part(FILE, false, &[b"x\0".as_slice(), &MAGIC].concat()), part(FILE, false, &map), part(FILE, false, &db)]);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Hero/Name").unwrap(), "Player");
        assert_eq!(doc.view.pointer("/Money/Gold").unwrap(), 90);
        assert_eq!(doc.view.pointer("/Schools/Black Magic: Death").unwrap(), 12);
        doc.set("/Money/Gold", 70_000.into()).unwrap();
        doc.set("/Attributes/Strength", 200.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let (_, now) = find(&out).unwrap();
        assert_eq!(i32_at(&now, 169), Some(70_000));
        assert_eq!(now[111], 200);
        let file = parts(&out).unwrap()[2].data(&out).unwrap();
        let inner = &file[file_at(&file).unwrap()..];
        let sent = parts(inner).unwrap()[0].data(inner).unwrap();
        assert_eq!(sent, [vec![1, 2, 3], told(&now), vec![4, 5]].concat());
    }

    #[test]
    fn an_exported_hero_opens_too() {
        let mut data = vec![];
        for s in ["Title", "Map"] {
            data.extend((s.len() as u32).to_le_bytes());
            data.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
        }
        data.extend([0; 15]);
        data.extend(hero());
        data.extend([0; 4]);
        let d = list(&[part(EXPORT, true, &data)]);
        let mut doc = parse(&d).unwrap();
        doc.set("/Hero/Level", 50.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view.pointer("/Hero/Level").unwrap(), 50);
        assert!(doc.view.pointer("/Money").is_none());
        assert!(!looks(&d[..d.len() - 3]));
        assert!(!looks(&list(&[part(5, false, b"x")])));
    }
}
