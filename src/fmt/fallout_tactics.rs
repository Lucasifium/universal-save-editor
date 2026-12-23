//! Fallout Tactics: Brotherhood of Steel, campaign saves (`.sav`).
//!
//! A save holds the files the game was using, one after the other: name, length, bytes. The ones
//! for the bunkers and missions end in a `<world>` with everything in the place, zlib-packed.
//! Each thing there is a type and a list of named properties; the squad's soldiers are the ones
//! with a `GuiSlot`. The layout follows fot-save-edit (GPL-3.0).

use super::fields::{unique, Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};

pub const KIND: &str = "Fallout Tactics save";
const WORLD: &[u8] = b"<world>\0";
/// The most one world unpacks to; real ones have 2 MB.
const MOST: u64 = 64 << 20;

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

fn u16_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?).into())
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let b = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(b)
    }
    fn u32(&mut self) -> Option<usize> {
        self.take(4).and_then(|b| u32_at(b, 0))
    }
    /// A text: its length, with the top bit set for two bytes a letter.
    fn text(&mut self) -> Option<String> {
        let n = self.u32()?;
        let len = n & 0x7FFF_FFFF;
        Some(if n >> 31 == 1 {
            let b = self.take(len.checked_mul(2)?)?;
            String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
        } else {
            self.take(len)?.iter().map(|b| char::from(*b)).collect()
        })
    }
    /// `<name>\0version\0`
    fn tag(&mut self, name: &str) -> Option<()> {
        let b = self.take(name.len() + 1)?;
        if &b[..name.len()] != name.as_bytes() || b[name.len()] != 0 {
            return None;
        }
        let n = self.d[self.at..].iter().take(8).position(|b| *b == 0)?;
        self.take(n + 1).map(|_| ())
    }
    /// The named properties of a thing: where each value is and how long.
    fn props(&mut self) -> Option<Props> {
        self.tag("<esh>")?;
        let mut out = Props::new();
        for _ in 0..self.u32()? {
            let name = self.text()?;
            self.u32()?;
            let n = self.u32()?;
            out.insert(name, (self.at, n));
            self.take(n)?;
        }
        Some(out)
    }
}

type Props = HashMap<String, (usize, usize)>;

/// The things in a world by number, with their properties.
fn things(w: &[u8]) -> Option<HashMap<usize, Props>> {
    let mut r = Reader { d: w, at: 0 };
    r.text()?;
    r.tag("<sgd>")?;
    r.take(0x48)?;
    for _ in 0..r.u32()? {
        r.text()?;
    }
    for _ in 0..r.u32()? {
        for _ in 0..r.u32()? {
            r.text()?;
        }
    }
    r.tag("<SSG>")?;
    r.take(0x14)?;
    r.tag("<entity_file>")?;
    for _ in 0..r.u32()? {
        r.text()?;
    }
    let count = u16_at(r.take(2)?, 0)?;
    r.take(4)?;
    let mut out = HashMap::new();
    for i in 1..count {
        r.take(4)?;
        if u16_at(r.take(2)?, 0)? != 0xFFFF {
            out.insert(i, r.props()?);
        }
    }
    Some(out)
}

/// One world of a save.
struct World {
    /// The start of the file it is in, and of its packed data; that ends where the file does.
    file: usize,
    packed: usize,
    end: usize,
    data: Vec<u8>,
}

/// Where each world starts.
fn worlds(d: &[u8]) -> Vec<usize> {
    let mut out = vec![];
    let mut from = 0;
    while let Some(at) = super::find_bytes(&d[from..], WORLD).map(|i| i + from) {
        from = at + WORLD.len();
        out.push(at);
    }
    out
}

fn world(d: &[u8], at: usize) -> Option<World> {
    let mut r = Reader { d, at };
    r.tag("<world>")?;
    let size = r.u32()?;
    if r.u32()? != size || size as u64 > MOST {
        return None;
    }
    let packed = r.at;
    let mut z = flate2::read::ZlibDecoder::new(&d[packed..]);
    let mut data = vec![];
    z.by_ref().take(size as u64 + 1).read_to_end(&mut data).ok()?;
    let end = packed + z.total_in() as usize;
    // The file it is in starts shortly before it, with its length in front.
    let file = (at.saturating_sub(4096).max(4)..at).rev().find(|&s| d[s..].starts_with(b"<saveh>\0") && u32_at(d, s - 4) == Some(end - s))?;
    (data.len() == size).then_some(World { file, packed, end, data })
}

/// The last world the squad is in: where the player left it.
fn with_squad(d: &[u8]) -> Option<(World, HashMap<usize, Props>)> {
    // A save has a few dozen at most.
    worlds(d).into_iter().rev().take(200).find_map(|at| {
        let w = world(d, at)?;
        let t = things(&w.data)?;
        t.values().any(|p| p.contains_key("GuiSlot")).then_some((w, t))
    })
}

fn put(outer: &[u8], data: &[u8]) -> Vec<u8> {
    let Some((w, _)) = with_squad(outer) else { return vec![] };
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::new(6));
    let Ok(packed) = z.write_all(data).and_then(|()| z.finish()) else { return vec![] };
    let mut out = outer[..w.packed].to_vec();
    out.extend(&packed);
    let len = (out.len() - w.file) as u32;
    out[w.file - 4..w.file].copy_from_slice(&len.to_le_bytes());
    out.extend(&outer[w.end..]);
    out
}

/// `plasmaGrenade` as "Plasma grenade"; ammunition is coded by its size.
fn item(code: &str) -> String {
    #[rustfmt::skip]
    const NAMES: [(&str, &str); 14] = [
        ("ammo762mm", "7.62mm ammo"), ("ammo9mmBall", "9mm ammo"), ("ammo2mmEC", "2mm EC ammo"), ("ammo45Calibre", ".45 caliber ammo"),
        ("ammo50Calibre", ".50 caliber ammo"), ("ammo303Calibre", ".303 caliber ammo"), ("ammo44Magnum", ".44 magnum ammo"), ("ammo556mm", "5.56mm ammo"),
        ("ammo12Guage", "12 gauge shells"), ("ammoFusionCell", "Fusion cells"), ("ammoBolt", "Bolts"), ("ammoRocketElectrical", "Electrical rockets"), ("radawayChem", "RadAway"), ("stimPack", "Stimpack"),
    ];
    if let Some((_, n)) = NAMES.iter().find(|(c, _)| c.eq_ignore_ascii_case(code)) {
        return n.to_string();
    }
    let mut out = String::new();
    for c in code.chars() {
        if out.is_empty() {
            out.extend(c.to_uppercase());
        } else if c.is_uppercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

const SPECIAL: [&str; 7] = ["Strength", "Perception", "Endurance", "Charisma", "Intelligence", "Agility", "Luck"];
const EXPERIENCE: usize = 7;
const SKILL_POINTS: usize = 8;
const PERKS_TO_TAKE: usize = 11;
const MAX_HEALTH: usize = 18;

/// Where the numbers of an `Attributes` or `Modifiers` block start.
fn numbers(w: &[u8], p: &Props, name: &str) -> Option<usize> {
    let (at, n) = nested(w, p, name)?.remove("esbin")?;
    let mut r = Reader { d: w, at: at + 4 };
    r.tag("<attribs>")?;
    (r.at + 4 * (MAX_HEALTH + 1) <= at + n).then_some(r.at)
}

/// Properties kept inside one property.
fn nested(w: &[u8], p: &Props, name: &str) -> Option<Props> {
    let (at, n) = *p.get(name)?;
    let end = at + n;
    Reader { d: &w[..end], at: at + 4 }.props()
}

fn soldier(b: &mut Builder, w: &[u8], all: &HashMap<usize, Props>, p: &Props, seen: &mut Vec<String>, bags: &mut HashSet<usize>) -> Option<()> {
    let text = |name: &str| p.get(name).and_then(|(at, _)| Reader { d: w, at: *at }.text()).unwrap_or_default();
    let int = |at: usize| u32_at(w, at).map_or(0, |n| n as u32 as i32 as i64);
    let base = numbers(w, p, "Attributes")?;
    let code = text("Display Name");
    let who = match code.strip_prefix("CORE_") {
        Some(c) if c.starts_with("prefab") => "Squad leader".to_string(),
        Some(c) => format!("Recruit {}", c.trim_start_matches("rec_").to_uppercase()),
        None => code,
    };
    let row = unique(seen, &who);
    let row = row.as_str();
    b.info(&["Squad", row, "Rank"], item(&text("Rank")));
    if let Some((at, _)) = nested(w, p, "Current Attributes").and_then(|mut c| c.remove("hitPoints")) {
        // The game works the maximum out from strength, endurance and what levels and gear add.
        let with = numbers(w, p, "Modifiers");
        let total = |i: usize| int(base + 4 * i) + with.map_or(0, |m| int(m + 4 * i));
        let most = 15 + total(0) + 2 * total(2) + total(MAX_HEALTH);
        b.ranged(&["Squad", row, "Health"], at, Kind::I32, 1, most.max(int(at)).max(1));
    }
    b.ranged(&["Squad", row, "Experience"], base + 4 * EXPERIENCE, Kind::I32, 0, i32::MAX.into());
    b.ranged(&["Squad", row, "Skill points"], base + 4 * SKILL_POINTS, Kind::I32, 0, 9_999);
    b.ranged(&["Squad", row, "Perks to take"], base + 4 * PERKS_TO_TAKE, Kind::I32, 0, 99);
    for (i, name) in SPECIAL.iter().enumerate() {
        b.ranged(&["Squad", row, name], base + 4 * i, Kind::I32, 1, 10);
    }
    // Only a stack of two or more has its number in the list.
    let id = |p: &Props, name: &str| p.get(name).and_then(|(at, _)| u16_at(w, *at));
    // Damaged files may give one bag, or one thing in it, to several.
    let bag = id(p, "Inventory").filter(|i| bags.insert(*i))?;
    let bag = all.get(&bag)?;
    let mut things = vec![];
    for i in 0..bag.get("IListSz").map_or(0, |(at, _)| int(*at)).clamp(0, 1000) {
        let Some((at, 4)) = bag.get(&format!("ILinkCnt{i}")).copied() else { continue };
        let Some(thing) = id(bag, &format!("ILink{i}")).and_then(|i| all.get(&i)) else { continue };
        let Some(name) = thing.get("Display Name").and_then(|(at, _)| Reader { d: w, at: *at }.text()) else { continue };
        b.ranged(&["Items", &format!("{} ({row})", unique(&mut things, &item(&name)))], at, Kind::I32, 1, 9_999);
    }
    Some(())
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(b"<saveh>\0") || super::find_bytes(d, b"<campaign_save>\0").is_none() {
        return None;
    }
    let (w, all) = with_squad(d)?;
    let slot = |p: &Props| p.get("GuiSlot").and_then(|(at, _)| u32_at(&w.data, *at));
    let mut squad: Vec<_> = all.iter().filter_map(|(id, p)| Some((slot(p)?, *id, p))).collect();
    squad.sort_by_key(|s| (s.0, s.1));
    let mut b = Builder::new(&w.data);
    let mut seen = vec![];
    let mut bags = HashSet::new();
    for (_, _, p) in squad {
        soldier(&mut b, &w.data, &all, p, &mut seen, &mut bags);
    }
    if b.is_empty() {
        return None;
    }
    b.inside(d, put);
    Some(b.finish(KIND, Checksum::None).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(s: &str) -> Vec<u8> {
        [&(s.len() as u32).to_le_bytes(), s.as_bytes()].concat()
    }

    fn props(list: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
        let mut out = b"<esh>\x001\0".to_vec();
        out.extend((list.len() as u32).to_le_bytes());
        for (name, kind, v) in list {
            out.extend(text(name));
            out.extend(kind.to_le_bytes());
            out.extend((v.len() as u32).to_le_bytes());
            out.extend(v);
        }
        out
    }

    fn inside(p: Vec<u8>) -> Vec<u8> {
        [(p.len() as u32).to_le_bytes().to_vec(), p].concat()
    }

    fn block(stats: &[(usize, i32)]) -> Vec<u8> {
        let mut n = vec![0u8; 780];
        for (i, v) in stats {
            n[4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes());
        }
        let numbers = [b"\x20\x03\0\0<attribs>\x003\0".to_vec(), n].concat();
        inside(props(&[("Binary", 1, vec![1]), ("esbin", 11, numbers)]))
    }

    fn place(squad: bool) -> Vec<u8> {
        let int = |n: i32| n.to_le_bytes().to_vec();
        let link = |id: u16| [id.to_le_bytes(), [0, 0]].concat();
        let base = block(&[(0, 5), (1, 6), (2, 5), (3, 6), (4, 8), (5, 6), (6, 4), (7, 1234), (8, 49), (18, 6)]);
        let mut man = vec![("Rank", 9, text("SeniorInitiate")), ("Display Name", 4, text("CORE_rec_hf03")), ("Inventory", 12, link(2))];
        if squad {
            man.push(("GuiSlot", 3, int(1)));
        }
        man.push(("Attributes", 11, base));
        man.push(("Modifiers", 11, block(&[(0, 1), (2, 1)])));
        man.push(("Current Attributes", 11, inside(props(&[("hitPoints", 3, int(20))]))));
        let things = [
            props(&man),
            props(&[("IListSz", 3, int(2)), ("ILink0", 12, link(3)), ("ILink1", 12, link(3)), ("ILinkCnt1", 3, int(156))]),
            props(&[("Display Name", 4, text("ammo762mm"))]),
        ];
        let mut w = text("campaigns/missions/core/bunker01.mis");
        w.extend(b"<sgd>\x005\0");
        w.extend([0; 0x48 + 8]);
        w.extend(b"<SSG>\x001\0");
        w.extend([0; 0x14]);
        w.extend(b"<entity_file>\x003\0");
        w.extend(1u32.to_le_bytes());
        w.extend(text("Actor"));
        w.extend(4u16.to_le_bytes());
        w.extend([0; 4]);
        for t in things {
            w.extend([0; 6]);
            w.extend(t);
        }
        w
    }

    fn sample() -> Vec<u8> {
        let mut out = b"<saveh>\x002\0<campaign_save>\x001\0\x02\0\0\0".to_vec();
        for (name, squad) in [("bunker01.sav", true), ("mission01.sav", false)] {
            let data = place(squad);
            let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::new(6));
            z.write_all(&data).unwrap();
            let size = (data.len() as u32).to_le_bytes();
            let file = [b"<saveh>\x002\0<world>\x0070\0".to_vec(), size.to_vec(), size.to_vec(), z.finish().unwrap()].concat();
            out.extend(text(name));
            out.extend(inside(file));
        }
        out
    }

    #[test]
    fn the_squad_and_its_things() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let one = &doc.view["Squad"]["Recruit HF03"];
        assert_eq!((&one["Rank"], &one["Health"], &one["Experience"], &one["Luck"]), (&json!("Senior initiate"), &json!(20), &json!(1234), &json!(4)));
        assert_eq!(doc.view["Items"], json!({"7.62mm ammo (Recruit HF03)": 156}));
        assert!(doc.set("/Squad/Recruit HF03/Health", 40.into()).is_err());
        doc.set("/Squad/Recruit HF03/Health", 39.into()).unwrap();
        doc.set("/Squad/Recruit HF03/Strength", 10.into()).unwrap();
        doc.set("/Items/7.62mm ammo (Recruit HF03)", 999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        // Both worlds still open, and only the squad's changed.
        let open = |d: &[u8]| -> Vec<World> { worlds(d).into_iter().filter_map(|at| world(d, at)).collect() };
        let (a, b) = (open(&d), open(&out));
        assert_eq!((a.len(), b.len()), (2, 2));
        assert_eq!(a[1].data, b[1].data);
        assert_eq!(a[0].data.iter().zip(&b[0].data).filter(|(a, b)| a != b).count(), 4);
        assert_eq!(b[1].end, out.len());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.sav", &sample(), 30);
    }
}
