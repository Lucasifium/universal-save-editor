//! Tropico 6 saves (`.t6sav`): a head that starts with `Lama` and names the map and the save, then
//! the size of the data, its packed size and the data in zlib. The data is Unreal Engine's: a list
//! of names, a list of objects, and each object's values, tagged with the numbers of their names.
//! Only the tags looked for here are read, each of which a save holds once.
//!
//! The layout is as described by TropicoAdvisor (Nabil Bennai, MIT).

use super::bytes::{le32, le32_or_0, put32, size_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Tropico 6 save";

const MOST_DATA: usize = 512 << 20;
/// The type of a value, its name in the save, the struct it is in, and the highest number offered.
const VALUES: [(&str, &str, Option<&str>, i64); 4] = [
    ("Treasury", "money", Some("T6Money"), 99_999_999),
    ("Swiss bank account", "SwissMoney", Some("T6SwissMoney"), 99_999_999),
    ("Raid points", "RaidPoints", None, 999_999),
    ("Research points", "ResearchPoints", None, 999_999),
];
const TAG: usize = 24;

/// Where the packed data starts.
fn packed_at(d: &[u8]) -> Option<usize> {
    if !d.starts_with(b"Lama") {
        return None;
    }
    (16..d.len().min(4096)).find(|&at| d[at] == 0x78 && size_at(d, at - 4) == Some(d.len() - at) && d.get(at + 1).is_some_and(|b| b & 0x20 == 0 && (0x7800 + u32::from(*b)) % 31 == 0))
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let at = packed_at(d)?;
    let size = size_at(d, at - 8).filter(|n| *n <= MOST_DATA)?;
    super::zlib::unzlib(&d[at..], size)
}

fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(at) = packed_at(outer) else { return vec![] };
    if unpack(outer).is_some_and(|old| old == inner) {
        return outer.to_vec();
    }
    let packed = super::zlib::zlib(inner, 6);
    let mut out = outer[..at].to_vec();
    put32(&mut out, at - 8, inner.len() as u32);
    put32(&mut out, at - 4, packed.len() as u32);
    out.extend(packed);
    out
}

struct Names<'a> {
    list: Vec<&'a [u8]>,
    end: usize,
}

fn names(d: &[u8]) -> Option<Names<'_>> {
    let count = size_at(d, 0).filter(|n| *n <= 100_000)?;
    let (mut list, mut end) = (Vec::with_capacity(count), 4);
    for _ in 0..count {
        let size = size_at(d, end).filter(|n| (1..1024).contains(n))?;
        let text = d.get(end + 4..end + 4 + size)?;
        list.push(&text[..size - 1]);
        end += 4 + size;
    }
    Some(Names { list, end })
}

impl Names<'_> {
    fn number(&self, name: &str) -> Option<u32> {
        self.list.iter().position(|n| *n == name.as_bytes()).map(|i| i as u32)
    }

    /// The only tag with this name and type; None when there is none, or more than one.
    fn tag(&self, d: &[u8], name: &str, ty: &str) -> Option<usize> {
        let mut head = [0u8; 16];
        put32(&mut head, 0, self.number(name)?);
        put32(&mut head, 8, self.number(ty)?);
        let first = self.end + super::find_bytes(&d[self.end..], &head)?;
        super::find_bytes(&d[first + 1..], &head).is_none().then_some(first)
    }

    /// Where the number itself is.
    fn value(&self, d: &[u8], name: &str, holder: Option<&str>) -> Option<usize> {
        let mut tag = self.tag(d, name, if holder.is_some() { "StructProperty" } else { "FloatProperty" })?;
        if let Some(holder) = holder {
            if le32_or_0(d, tag + TAG) != self.number(holder)? {
                return None;
            }
            // The struct's name, an id of 16 bytes and a flag; its one number comes first.
            tag += TAG + 8 + 17;
            if le32_or_0(d, tag + 8) != self.number("FloatProperty")? {
                return None;
            }
        }
        (le32_or_0(d, tag + 16) == 4 && d.get(tag + TAG) == Some(&0) && d.len() >= tag + TAG + 5).then_some(tag + TAG + 1)
    }
}

pub fn looks(d: &[u8]) -> bool {
    packed_at(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = unpack(d).ok_or("Not a Tropico 6 save, or not all of it")?;
    let names = names(&inner).ok_or("This Tropico 6 save has an unknown layout")?;
    let mut b = Builder::new(&inner);
    for (label, name, holder, most) in VALUES {
        let Some(at) = names.value(&inner, name, holder) else { continue };
        let now = f32::from_bits(le32(&inner, at));
        if (0.0..=most as f32).contains(&now) {
            b.ranged(&["Island", label], at, Kind::F32Int, 0, most);
        } else {
            b.info(&["Island", label], now as i64);
        }
    }
    if b.is_empty() {
        return Err("This Tropico 6 save holds no island".into());
    }
    b.inside(d, put_back);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 9] = ["None", "money", "StructProperty", "T6Money", "Value", "FloatProperty", "SwissMoney", "T6SwissMoney", "RaidPoints"];

    fn words(w: &[u32]) -> Vec<u8> {
        w.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    fn number(name: u32, v: f32) -> Vec<u8> {
        [words(&[name, 0, 5, 0, 4, 0]), vec![0], v.to_le_bytes().to_vec()].concat()
    }

    fn money(name: u32, holder: u32, v: f32) -> Vec<u8> {
        [words(&[name, 0, 2, 0, 37, 0, holder, 0, 0, 0, 0, 0]), vec![0], number(4, v), words(&[0, 0])].concat()
    }

    fn sample() -> Vec<u8> {
        let mut inner = words(&[NAMES.len() as u32]);
        for n in NAMES {
            inner.extend(words(&[n.len() as u32 + 1]));
            inner.extend(n.as_bytes());
            inner.push(0);
        }
        inner.extend([words(&[0; 6]), money(1, 3, 26_998.82), money(6, 7, 13_683.0), number(8, 284.5), words(&[0, 0])].concat());
        let packed = super::super::zlib::zlib(&inner, 9);
        [b"Lama\x09\0\0\0map".to_vec(), vec![0; 20], words(&[inner.len() as u32, packed.len() as u32]), packed].concat()
    }

    #[test]
    fn money_opens_and_saves() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Island"]["Treasury"], 26_998);
        assert_eq!(doc.view["Island"]["Swiss bank account"], 13_683);
        assert!(doc.view["Island"].get("Research points").is_none());
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Island/Treasury", 5_000_000.into()).unwrap();
        doc.set("/Island/Raid points", 900.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
        assert!(parse(&d[..d.len() - 9]).is_err());
    }

    #[test]
    fn a_name_found_twice_is_left_alone() {
        let inner = unpack(&sample()).unwrap();
        let twice = [inner.clone(), number(8, 3.0)].concat();
        assert!(names(&inner).unwrap().value(&inner, "RaidPoints", None).is_some());
        assert!(names(&twice).unwrap().value(&twice, "RaidPoints", None).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &sample(), 30);
    }
}
