//! Detroit: Become Human (PC) saves (`*.qdsav`): the unpacked size, then a zlib stream that holds the engine's
//! objects one after another. A named variable is its name with a 32-bit length in front, 12 bytes of its own, a
//! type (`ff ff ff` and a byte), the mark below and the value. Objects point at each other by offset, so values
//! are only ever written in place.
//!
//! `Options.qdsav` holds what is bought in the Extras menu, and a checkpoint how the characters get along.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::zlib::{unzlib_up_to, zlib};
use crate::tree::TreeDoc;

pub const KIND: &str = "Detroit: Become Human save";

const MARK: [u8; 4] = [0x2b, 0x09, 0x22, 0x90];
/// From the end of a name to the mark.
const GAP: usize = 16;
const MAX: usize = 64 << 20;

/// The gauges: the variable, a copy that the display uses, and the name shown.
const GAUGES: [(&str, &str, &str); 10] = [
    ("GM 0000XJaugeConnorDeviance", "_fPreviousDeviance", "Connor: software instability"),
    ("GM 0000XRelationHankConnor", "_fPreviousHank", "Connor and Hank"),
    ("GM 0000XJaugeConnorAmanda", "_fPreviousAmanda", "Connor and Amanda"),
    ("GM 0000XJaugeKaraAliceRelation", "_fPreviousAlice", "Kara and Alice"),
    ("GM 0000XJaugeKaraLutherRelation", "_fPreviousLuther", "Kara and Luther"),
    ("GM 0000XJaugeMarkusNorthRelation", "_fPreviousNorth", "Markus and North"),
    ("GM 0000XJaugeMarkusJoshRelation", "_fPreviousJosh", "Markus and Josh"),
    ("GM 0000XJaugeMarkusSimonRelation", "_fPreviousSimon", "Markus and Simon"),
    ("GM 0000XJaugeMarkusLeadership", "_fPreviousLeader", "Markus: standing in Jericho"),
    ("GM 0000XPublicOpinion", "_fPreviousPublic", "Public opinion"),
];
/// The groups of things sold in the Extras menu.
const EXTRAS: [(&str, &str); 4] = [("GALLERY_", "Gallery"), ("ARTWORKS_", "Artwork"), ("MAKINGOF_", "Making of"), ("SOUNDTRACK_", "Soundtrack")];

#[derive(Clone, Copy, PartialEq)]
enum Type {
    Bool,
    Int,
    Float,
}

struct Var<'a> {
    name: &'a str,
    at: usize,
    ty: Type,
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let n = u32_at(d, 0)? as usize;
    // Every save starts with the same few words, so other packed files are left alone.
    if d.get(4)? != &0x78 || !(0x100..=MAX).contains(&n) {
        return None;
    }
    let out = unzlib_up_to(&d[4..], MAX)?;
    let known = out.len() == n && out.get(8..16)? == [0xff, 0xff, 0xff, 0x1f, 0xff, 0xff, 0xff, 0xff] && memchr::memmem::find(&out[..0x100], b"DetroitBecomeHuman ").is_some();
    known.then_some(out)
}

fn put(_: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = (inner.len() as u32).to_le_bytes().to_vec();
    out.extend(zlib(inner, 6));
    out
}

/// The variables that hold a number or a yes or no.
fn variables(d: &[u8]) -> Vec<Var<'_>> {
    let mut out = vec![];
    for p in memchr::memmem::find_iter(d, &MARK) {
        let Some(end) = p.checked_sub(GAP) else { continue };
        let ty = match d[p - 4..p] {
            [0xff, 0xff, 0xff, 0x2f] => Type::Bool,
            [0xff, 0xff, 0xff, 0x5f] => Type::Int,
            [0xff, 0xff, 0xff, 0x7f] => Type::Float,
            _ => continue,
        };
        let name = (2..80usize).find_map(|n| {
            let at = end.checked_sub(n)?;
            (u32_at(d, at.checked_sub(4)?)? as usize == n).then_some(&d[at..end])
        });
        if let Some(name) = name.filter(|n| n.iter().all(|c| (0x20..0x7f).contains(c))).and_then(|n| std::str::from_utf8(n).ok()) {
            out.push(Var { name, at: p + 4, ty });
        }
    }
    out
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let raw = unpack(d)?;
    let vars = variables(&raw);
    let find = |name: &str, ty: Type| vars.iter().find(|v| v.name == name && v.ty == ty).map(|v| v.at);
    let mut b = Builder::new(&raw);
    b.inside(d, put);
    if let Some(at) = find("iCurrency", Type::Int) {
        b.info(&["File"], "Options");
        b.ranged(&["Extras", "Bonus points"], at, Kind::I32, 0, OPEN);
        if let Some(at) = find("iCurrencyTotalSpent", Type::Int) {
            b.ranged(&["Extras", "Bonus points spent"], at, Kind::I32, 0, OPEN);
        }
        for i in 1..=99 {
            if let Some(at) = find(&format!("bMAGAZINE_{i}"), Type::Bool) {
                b.field(&["Magazines", &format!("{i:03}"), "Read"], at, Kind::B8);
            }
        }
        for (var, group) in EXTRAS {
            for i in 0..200 {
                if let Some(at) = find(&format!("{var}{i}"), Type::Int) {
                    b.named(&[group, &format!("{:03}", i + 1), "State"], at, Kind::I32, &["Not for sale yet", "For sale", "Bought"]);
                }
            }
        }
        return Some(b.finish(KIND, Checksum::None));
    }
    for (var, copy, shown) in GAUGES {
        let Some(at) = find(var, Type::Float) else { continue };
        let path = ["Relationships", shown];
        b.ranged(&path, at, Kind::F32Int, -100, 100);
        if let Some(copy) = find(copy, Type::Float) {
            b.mirror(&path, copy);
        }
    }
    if b.is_empty() {
        return None;
    }
    b.info(&["File"], "Checkpoint");
    for v in vars.iter().filter(|v| v.ty == Type::Bool) {
        if let Some(name) = v.name.strip_prefix("GM ").filter(|n| n.starts_with(|c: char| c.is_ascii_digit())) {
            b.field(&["Story", name], v.at, Kind::B8);
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variable(out: &mut Vec<u8>, name: &str, ty: u8, value: [u8; 4]) {
        out.extend((name.len() as u32).to_le_bytes());
        out.extend(name.bytes());
        out.extend([0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 0xff, 0xff, 0xff, ty]);
        out.extend(MARK);
        out.extend(value);
    }

    fn save(fill: impl Fn(&mut Vec<u8>)) -> Vec<u8> {
        let mut d = vec![0; 8];
        d.extend([0xff, 0xff, 0xff, 0x1f, 0xff, 0xff, 0xff, 0xff]);
        d.extend(b"DetroitBecomeHuman 1");
        d.resize(0x100, 0);
        fill(&mut d);
        put(&[], &d)
    }

    fn options() -> Vec<u8> {
        save(|d| {
            variable(d, "iCurrency", 0x5f, 1200i32.to_le_bytes());
            variable(d, "iCurrencyTotalSpent", 0x5f, 300i32.to_le_bytes());
            variable(d, "bMAGAZINE_1", 0x2f, [1, 0, 0, 0]);
            variable(d, "GALLERY_0", 0x5f, 2i32.to_le_bytes());
            variable(d, "SOUNDTRACK_3", 0x5f, 1i32.to_le_bytes());
        })
    }

    fn checkpoint() -> Vec<u8> {
        save(|d| {
            variable(d, "GM 0000XRelationHankConnor", 0x7f, 25f32.to_le_bytes());
            variable(d, "_fPreviousHank", 0x7f, 25f32.to_le_bytes());
            variable(d, "GM 0101 Fish saved", 0x2f, [1, 0, 0, 0]);
        })
    }

    #[test]
    fn extras_and_relationships_change() {
        let mut doc = parse(&options()).expect("the options");
        assert_eq!((doc.kind_name.as_str(), &doc.view["File"]), (KIND, &"Options".into()));
        assert_eq!((&doc.view["Magazines"]["001"]["Read"], &doc.view["Gallery"]["001"]["State"]), (&true.into(), &"Bought".into()));
        doc.set("/Extras/Bonus points", 5000.into()).unwrap();
        doc.set("/Soundtrack/004/State", "Bought".into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);

        let mut doc = parse(&checkpoint()).expect("a checkpoint");
        assert_eq!((&doc.view["Relationships"]["Connor and Hank"], &doc.view["Story"]["0101 Fish saved"]), (&25.into(), &true.into()));
        doc.set("/Relationships/Connor and Hank", (-40).into()).unwrap();
        let raw = unpack(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(memchr::memmem::find_iter(&raw, &(-40f32).to_le_bytes()).count(), 2);
    }

    #[test]
    fn runs_of_edits_hold() {
        for d in [options(), checkpoint()] {
            crate::edit_fuzz::edits_hold("sample", &d, 30);
        }
    }
}
