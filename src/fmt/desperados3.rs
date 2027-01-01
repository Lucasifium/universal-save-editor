//! Desperados III saves (`.save`): a tar archive with a small header, the state of the level, a
//! picture and the last checkpoint. All but the picture are packed with gzip. The header notes how
//! many bytes the packed state takes.
//!
//! Header and state are in the game's own tagged format, `BOML` version 2: the size of the values,
//! where the type names are, one value, then the type names and the field names. The state is one
//! list of every object in the level. An object is a number, a type and its fields, which are
//! known by a hash of their names.

use std::collections::HashMap;

use super::bytes::{le16, le32, put32, size_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Desperados III save";

const BLOCK: usize = 512;
const MOST_DATA: usize = 512 << 20;
const MOST_DEPTH: usize = 40;
const FIRST: usize = 14;

const GAME_OBJECT: i32 = -2094636637;
/// The character that carries a bag.
const CHARACTER: i32 = -123779797;
const NAME: i32 = -1966748341;
const ITEMS: i32 = -1170134986;
const ITEM_TYPE: i32 = 1421151742;
const ITEM_COUNT: i32 = 696029444;
/// The most that is carried, for each of the four levels of ammunition the game offers.
const ITEM_MOST: [i32; 4] = [-1982802279, 1536054366, -1713773736, 2106578867];

/// What a hero's object is called, the hero, and the number of the ammunition they shoot.
const HEROES: [(&str, &str, i64); 4] = [
    ("ply_cooper", "John Cooper", 4),
    ("ply_mccoy", "Doc McCoy", 5),
    ("ply_trapper", "Hector Mendoza", 4),
    ("ply_kate", "Kate O'Hara", 4),
];

/// A file of the archive: its name, where its head starts and where its bytes are.
struct Part {
    head: usize,
    at: usize,
    size: usize,
}

impl Part {
    fn next(&self) -> usize {
        self.at + self.size.next_multiple_of(BLOCK)
    }
}

fn part(d: &[u8], name: &str) -> Option<Part> {
    let mut head = 0;
    while let Some(block) = d.get(head..head + BLOCK).filter(|b| b[0] != 0) {
        let digits = std::str::from_utf8(&block[124..135]).ok()?;
        let part = Part { head, at: head + BLOCK, size: usize::from_str_radix(digits, 8).ok()? };
        if part.next() > d.len() {
            return None;
        }
        if block[..100].strip_prefix(name.as_bytes()).is_some_and(|rest| rest[0] == 0) {
            return Some(part);
        }
        head = part.next();
    }
    None
}

fn unpack(d: &[u8], name: &str) -> Option<Vec<u8>> {
    let p = part(d, name)?;
    super::zlib::ungzip_up_to(&d[p.at..p.at + p.size], MOST_DATA)
}

/// The archive with one of its files changed.
fn with_part(d: &[u8], name: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    let p = part(d, name)?;
    let mut head = d[p.head..p.at].to_vec();
    head[124..135].copy_from_slice(format!("{:011o}", bytes.len()).as_bytes());
    head[148..156].fill(b' ');
    let sum: u32 = head.iter().map(|b| u32::from(*b)).sum();
    head[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
    let mut out = d[..p.head].to_vec();
    out.extend(head);
    out.extend(bytes);
    out.resize(out.len().next_multiple_of(BLOCK), 0);
    out.extend(&d[p.next()..]);
    Some(out)
}

fn repack(outer: &[u8], inner: &[u8]) -> Option<Vec<u8>> {
    if unpack(outer, "data")? == inner {
        return Some(outer.to_vec());
    }
    let data = super::zlib::gzip(inner, 6);
    let mut header = unpack(outer, "header")?;
    let at = packed_size_at(&header)?;
    put32(&mut header, at, data.len() as u32);
    let out = with_part(outer, "data", &data)?;
    with_part(&out, "header", &super::zlib::gzip(&header, 6))
}

fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    repack(outer, inner).unwrap_or_default()
}

enum V {
    /// A whole number and where it is.
    Number(i64, usize),
    Text(String),
    Type(u16),
    Fields(Vec<(u16, V)>),
    List(Vec<V>),
    Pairs(Vec<(V, V)>),
    Other,
}

impl V {
    fn number(&self) -> Option<i64> {
        if let V::Number(n, _) = self { Some(*n) } else { None }
    }

    fn list(&self) -> &[V] {
        if let V::List(l) = self { l } else { &[] }
    }
}

struct Boml<'a> {
    d: &'a [u8],
    at: usize,
    types: Vec<String>,
    fields: Vec<String>,
}

impl<'a> Boml<'a> {
    fn open(d: &'a [u8]) -> Option<(Self, V)> {
        if !d.starts_with(b"BOML\0\x02") {
            return None;
        }
        let mut b = Boml { d, at: FIRST + size_at(d, 10)?, types: vec![], fields: vec![] };
        b.types = b.names()?;
        b.fields = b.names()?;
        if b.at != d.len() {
            return None;
        }
        b.at = FIRST + 2;
        let root = b.value(0)?;
        (b.at == FIRST + size_at(d, 10)?).then_some((b, root))
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let bytes = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(bytes)
    }

    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| le16(b, 0))
    }

    fn text(&mut self) -> Option<String> {
        let mut size = 0;
        for shift in (0..28).step_by(7) {
            let b = self.take(1)?[0];
            size |= usize::from(b & 0x7F) << shift;
            if b < 0x80 {
                return Some(String::from_utf8_lossy(self.take(size)?).into_owned());
            }
        }
        None
    }

    /// Names are counted from 1.
    fn names(&mut self) -> Option<Vec<String>> {
        let mut out = vec![String::new()];
        for _ in 0..self.u16()? {
            out.push(self.text()?);
        }
        Some(out)
    }

    fn whole(&mut self) -> Option<V> {
        let at = self.at;
        Some(V::Number(i64::from(le32(self.take(4)?, 0) as i32), at))
    }

    fn skip(&mut self, n: usize) -> Option<V> {
        self.take(n).map(|_| V::Other)
    }

    fn value(&mut self, depth: usize) -> Option<V> {
        if depth > MOST_DEPTH {
            return None;
        }
        let ty = usize::from(self.u16()?);
        let tag = self.take(1)?[0];
        match tag {
            0 => match self.types.get(ty)?.strip_suffix(",System")?.strip_prefix("System.")? {
                "Int32" | "UInt32" => self.whole(),
                "String" => self.text().map(V::Text),
                "SByte" | "Byte" => self.skip(1),
                "Int16" | "UInt16" => self.skip(2),
                "Single" => self.skip(4),
                "Int64" | "UInt64" | "Double" => self.skip(8),
                _ => None,
            },
            1..=3 => Some(V::Other),
            4 | 5 | 6 | 8 => {
                let count = if tag == 6 { le32(self.take(8)?, 4) as usize } else { usize::from(self.u16()?) };
                // Every value takes three bytes or more.
                if count > (self.d.len() - self.at) / 3 {
                    return None;
                }
                match tag {
                    5 => (0..count).map(|_| Some((self.value(depth + 1)?, self.value(depth + 1)?))).collect::<Option<_>>().map(V::Pairs),
                    8 => (0..count).map(|_| Some((self.u16()?, self.value(depth + 1)?))).collect::<Option<_>>().map(V::Fields),
                    _ => (0..count).map(|_| self.value(depth + 1)).collect::<Option<_>>().map(V::List),
                }
            }
            9 | 0xA => self.whole(),
            0xB => self.skip(8),
            0xC => self.skip(12),
            0xD | 0xE => self.skip(16),
            0xF => self.skip(20),
            0x10 => self.u16().map(V::Type),
            _ => None,
        }
    }

    fn field<'v>(&self, v: &'v V, name: &str) -> Option<&'v V> {
        let V::Fields(fields) = v else { return None };
        fields.iter().find(|(f, _)| self.fields.get(usize::from(*f)).is_some_and(|n| n == name)).map(|(_, v)| v)
    }
}

/// Where the header notes the size of the packed state.
fn packed_size_at(header: &[u8]) -> Option<usize> {
    let (boml, root) = Boml::open(header)?;
    if let V::Number(_, at) = boml.field(&root, "m_iDataSize")? { Some(*at) } else { None }
}

/// One of the level's objects, by the hashes of its fields' names.
struct Object<'v>(&'v [(V, V)]);

impl<'v> Object<'v> {
    fn get(&self, key: i32) -> Option<&'v V> {
        self.0.iter().find(|(k, _)| k.number() == Some(key.into())).map(|(_, v)| v)
    }

    fn number(&self, key: i32) -> Option<i64> {
        self.get(key)?.number()
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"header\0") && part(d, "data").is_some_and(|p| d[p.at..].starts_with(&[0x1F, 0x8B])) && unpack(d, "header").is_some_and(|h| packed_size_at(&h).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = unpack(d, "data").ok_or(problem!(OtherFile, "Not a Desperados III save, or not all of it"))?;
    let (boml, root) = Boml::open(&inner).ok_or(problem!(Layout, "This Desperados III save has an unknown layout"))?;
    let mut objects = HashMap::new();
    let mut inventories = vec![];
    for o in boml.field(&root, "lLoadDataStructure").map_or(&[][..], V::list) {
        let (Some(id), Some(V::Pairs(values))) = (boml.field(o, "m_iID").and_then(V::number), boml.field(o, "m_dIDObj")) else { continue };
        objects.insert(id, Object(values));
        if let Some(V::Type(t)) = boml.field(o, "m_type") {
            if boml.types.get(usize::from(*t)).is_some_and(|t| t == "MiCharacterInventory") {
                inventories.push(id);
            }
        }
    }
    let mut b = Builder::new(&inner);
    for (object, hero, ammunition) in HEROES {
        for bag in inventories.iter().filter_map(|id| objects.get(id)) {
            let linked = |o: &Object, key| objects.get(&o.number(key)?);
            let owner = linked(bag, CHARACTER).and_then(|c| linked(c, GAME_OBJECT)).and_then(|o| o.get(NAME));
            if !matches!(owner, Some(V::Text(name)) if name.contains(object)) {
                continue;
            }
            let items = bag.get(ITEMS).map_or(&[][..], V::list).iter().filter_map(|v| objects.get(&v.number()?));
            for item in items.filter(|i| i.number(ITEM_TYPE) == Some(ammunition)) {
                let most = ITEM_MOST.iter().filter_map(|k| item.number(*k)).max().unwrap_or(0);
                if let (Some(V::Number(now, at)), 1..=99) = (item.get(ITEM_COUNT), most) {
                    if (0..=most).contains(now) {
                        b.ranged(&["Ammunition", hero], *at, Kind::U32, 0, most);
                    }
                }
            }
        }
    }
    if b.is_empty() {
        return Err(problem!(NoPlayer, "No hero in this Desperados III save carries ammunition").into());
    }
    b.inside(d, put_back);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    const INT: u16 = 1;

    fn short(v: u16) -> Vec<u8> {
        v.to_le_bytes().to_vec()
    }

    fn int(v: i32) -> Vec<u8> {
        [short(INT), vec![0], v.to_le_bytes().to_vec()].concat()
    }

    fn text(v: &str) -> Vec<u8> {
        [short(2), vec![0, v.len() as u8], v.as_bytes().to_vec()].concat()
    }

    fn id(v: i32) -> Vec<u8> {
        [short(3), vec![0xA], v.to_le_bytes().to_vec()].concat()
    }

    fn list(v: &[Vec<u8>]) -> Vec<u8> {
        [short(3), vec![6], vec![0; 4], (v.len() as u32).to_le_bytes().to_vec(), v.concat()].concat()
    }

    fn object(number: i32, ty: u16, fields: &[(i32, Vec<u8>)]) -> Vec<u8> {
        let pairs: Vec<u8> = fields.iter().flat_map(|(k, v)| [int(*k), v.clone()].concat()).collect();
        [short(3), vec![8], short(3), short(2), int(number), short(3), short(3), vec![0x10], short(ty), short(4), short(3), vec![5], short(fields.len() as u16), pairs].concat()
    }

    fn boml(root_field: u16, root: &[u8]) -> Vec<u8> {
        let mut d = b"BOML\0\x02".to_vec();
        let body = [short(1), short(3), vec![8], short(1), short(root_field), root.to_vec()].concat();
        let names = |list: &[&str]| -> Vec<u8> { [short(list.len() as u16), list.iter().flat_map(|n| [vec![n.len() as u8], n.as_bytes().to_vec()].concat()).collect()].concat() };
        let types = names(&["System.Int32,System", "System.String,System", "Thing", "MiCharacterInventory"]);
        d.extend(((body.len() + types.len()) as u32).to_le_bytes());
        d.extend((body.len() as u32).to_le_bytes());
        [d, body, types, names(&["lLoadDataStructure", "m_iID", "m_type", "m_dIDObj", "m_iDataSize"])].concat()
    }

    fn item(number: i32, ty: i32, count: i32, most: [i32; 4]) -> Vec<u8> {
        let mut f = vec![(ITEM_COUNT, int(count)), (ITEM_TYPE, int(ty))];
        f.extend(ITEM_MOST.iter().zip(most).map(|(k, v)| (*k, int(v))));
        object(number, 3, &f)
    }

    fn sample() -> Vec<u8> {
        let level = list(&[
            object(1, 3, &[(NAME, text("character_[hard:ply_cooper]"))]),
            object(5, 3, &[(GAME_OBJECT, id(1))]),
            object(2, 4, &[(CHARACTER, id(5)), (ITEMS, list(&[id(3), id(4)]))]),
            item(3, 0, 0, [1; 4]),
            item(4, 4, 5, [8, 8, 6, 4]),
        ]);
        let data = super::super::zlib::gzip(&boml(1, &level), 9);
        let header = super::super::zlib::gzip(&boml(5, &int(data.len() as i32)), 9);
        let mut out = vec![];
        for (name, bytes) in [("header", &header), ("data", &data), ("checkpoint", &vec![7; 600])] {
            let mut head = vec![0; BLOCK];
            head[..name.len()].copy_from_slice(name.as_bytes());
            head[124..135].copy_from_slice(format!("{:011o}", bytes.len()).as_bytes());
            out.extend(head);
            out.extend(bytes);
            out.resize(out.len().next_multiple_of(BLOCK), 0);
        }
        out.resize(out.len() + 1024, 0);
        out
    }

    #[test]
    fn ammunition_can_be_refilled() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Ammunition/John Cooper", 8.into()).unwrap();
        assert!(doc.set("/Ammunition/John Cooper", 9.into()).is_err());
        let out = doc.to_bytes().unwrap();
        let data = part(&out, "data").unwrap();
        let header = unpack(&out, "header").unwrap();
        assert_eq!(le32(&header, packed_size_at(&header).unwrap()) as usize, data.size);
        assert_eq!(out[part(&out, "checkpoint").unwrap().head..], d[part(&d, "checkpoint").unwrap().head..]);
        assert_eq!(parse(&out).unwrap().view["Ammunition"]["John Cooper"], 8);
    }

    #[test]
    fn a_cut_file_is_refused() {
        let d = sample();
        for end in [0, 100, 600, 1100] {
            assert!(parse(&d[..end]).is_err());
        }
        assert!(!looks(b"header\0"));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &sample(), 30);
    }
}
