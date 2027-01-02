//! Deus Ex: The Conspiracy (PlayStation 2): the `DXSAVEGAME_N` file of the save folder.
//!
//! The file starts with the name of the map JC is on, then from 0x20 a list of 40-byte entries:
//! a name (28 bytes), an address in the console's memory, a size and a zero. The entries' data
//! follows the 0x3E0 bytes of header, one right after the other: the options, then every map
//! visited. A map is packed as the first part of a zip file (a local header without a name, then
//! deflate). There is no checksum, but `DXSAVEINDEX` beside it also keeps the file's size, so a
//! changed map is packed to exactly the size it had.
//!
//! Unpacked, a map is its length and an Unreal package like the PC game's `.dxs` files. The
//! names the game has built in are only numbers. The numbers below were matched with the
//! properties of the PC game, which come in the same order; total skill points less the ones
//! left is also a sum the skills can cost.

use std::sync::Arc;

use super::fields::{Builder, Checksum, Kind};
use super::unreal_package::{float, get, int, u32_at, Pkg, Prop, MAGIC};
use super::zlib;
use crate::tree::TreeDoc;

pub const KIND: &str = "Deus Ex: The Conspiracy save";

const LIST: usize = 0x20;
const ENTRY: usize = 0x28;
const NAME: usize = 0x1C;
const DATA: usize = 0x3E0;
const ZIP_HEADER: usize = 30;
/// The largest map seen is 225 KB.
const MAX_MAP: usize = 8 << 20;

const PLAYER: &str = "JCDentonMale";
const SKILL_POINTS_TOTAL: &str = "#7731";
const SKILL_POINTS: &str = "#7732";
const CREDITS: &str = "#5106";
const ENERGY: &str = "#7733";
const HEALTH: &str = "#2331";
const SKILL_SYSTEM: &str = "#12345";
const MENU_NAME: &str = "#2363";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Map {
    original: Arc<Vec<u8>>,
    pub name: String,
    /// Where the packed data starts, after its header, and its size.
    at: usize,
    size: usize,
}

fn text(d: &[u8]) -> Option<&str> {
    let t = d.split(|&c| c == 0).next().filter(|t| !t.is_empty())?;
    std::str::from_utf8(t).ok().filter(|t| t.bytes().all(|c| c.is_ascii_graphic()))
}

/// The map JC is on, unpacked.
pub fn unpack(d: &[u8]) -> Option<(Map, Vec<u8>)> {
    d.get(..DATA)?;
    let current = text(&d[..9])?;
    let slot = |i: usize| LIST + i * ENTRY;
    if text(d.get(slot(0)..slot(0) + NAME)?)? != "DeusExOptions" {
        return None;
    }
    let mut at = DATA;
    let mut found = None;
    for from in (0..).map(slot).take_while(|from| from + ENTRY <= DATA) {
        let Some(name) = text(&d[from..from + NAME]) else { break };
        let size = u32_at(d, from + NAME + 4)? as usize;
        if name == current {
            found = Some((at, size));
        }
        at = at.checked_add(size)?;
    }
    if at != d.len() {
        return None;
    }
    let (at, size) = found?;
    let part = d.get(at..at + size)?;
    let packed = part.get(ZIP_HEADER..)?;
    // The game leaves the header's CRC-32 empty.
    if !part.starts_with(b"PK\x03\x04") || u32_at(part, 14)? != 0 || u32_at(part, 18)? as usize != packed.len() {
        return None;
    }
    let len = u32_at(part, 22)? as usize;
    if len > MAX_MAP {
        return None;
    }
    let inner = zlib::inflate_up_to(packed, len + 1).filter(|x| x.len() == len && looks(x))?;
    Some((Map { original: Arc::new(d.to_vec()), name: current.to_string(), at: at + ZIP_HEADER, size: packed.len() }, inner))
}

impl Map {
    /// The whole file again, with `inner` as this map.
    pub fn pack(&self, inner: &[u8]) -> Result<Vec<u8>, String> {
        let mut out = self.original.to_vec();
        let place = &mut out[self.at..self.at + self.size];
        // The size of a map is kept in other places too, and an edit never changes it.
        let len = u32_at(&self.original, self.at - 8).unwrap_or(0) as usize;
        if inner.len() != len {
            return Err(problem!(SameSize, "the map can't change its size").into());
        }
        if zlib::inflate_up_to(place, len + 1).as_deref() == Some(inner) {
            return Ok(out);
        }
        let packed = padded(&zlib::deflate(inner, 9), self.size).or_else(|| padded(&zlib::deflate_small(inner), self.size)).ok_or(problem!(WontFit, "the changed map no longer fits its place in the save"))?;
        place.copy_from_slice(&packed);
        Ok(out)
    }
}

/// The deflate data `z` with empty blocks in front, so that it takes `size` bytes. An empty
/// stored block takes 5 bytes, and one behind an empty block of fixed codes takes 6.
fn padded(z: &[u8], size: usize) -> Option<Vec<u8>> {
    let spare = size.checked_sub(z.len())?;
    let long = (0..5).find(|n| n * 6 <= spare && (spare - n * 6) % 5 == 0)?;
    let mut out = Vec::with_capacity(size);
    for _ in 0..long {
        out.extend([0x02, 0x00, 0x00, 0x00, 0xFF, 0xFF]);
    }
    for _ in 0..(spare - long * 6) / 5 {
        out.extend([0x00, 0x00, 0x00, 0xFF, 0xFF]);
    }
    out.extend(z);
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    u32_at(d, 0).is_some_and(|n| n as usize == d.len() - 4) && u32_at(d, 4) == Some(MAGIC) && player(d).is_some()
}

/// JC's own properties: he is the one linked to his skills.
fn player(d: &[u8]) -> Option<Vec<Prop>> {
    let pkg = Pkg::open_numbered(d.get(4..)?)?;
    (0..pkg.exports.len()).filter_map(|i| pkg.props(i)).find(|p| {
        let named = p.iter().any(|x| x.name == MENU_NAME && pkg.string(x).as_deref() == Some(PLAYER));
        named && get(p, SKILL_SYSTEM).is_some_and(|x| x.ty == 5)
    })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let jc = player(d).ok_or(problem!(Missing, "no JC Denton in this file"))?;
    let mut b = Builder::new(d);
    // The package starts after the map's length.
    let at = |p: &Prop| p.at + 4;
    let path = |label: &'static str| ["JC Denton", label];
    // The game's own cheat for credits gives 10,000, and the published code for skill points
    // keeps them at 9,999.
    if let Some(p) = int(get(&jc, CREDITS)) {
        b.ranged(&path("Credits"), at(p), Kind::I32, 0, 10_000);
    }
    if let Some(p) = int(get(&jc, SKILL_POINTS)) {
        b.ranged(&path("Skill points"), at(p), Kind::I32, 0, 9_999);
    }
    if let Some(p) = float(get(&jc, ENERGY)) {
        b.ranged(&path("Bioelectric energy"), at(p), Kind::F32, 0, 100);
    }
    for (label, name) in [("Skill points earned", SKILL_POINTS_TOTAL), ("Health", HEALTH)] {
        if let Some(v) = int(get(&jc, name)).and_then(|p| u32_at(d, at(p))) {
            b.info(&path(label), v as i32);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ci(v: u32) -> Vec<u8> {
        let mut out = vec![(v & 0x3F) as u8];
        let mut rest = v >> 6;
        if rest > 0 {
            out[0] |= 0x40;
        }
        while rest > 0 {
            out.push((rest & 0x7F) as u8 | if rest > 0x7F { 0x80 } else { 0 });
            rest >>= 7;
        }
        out
    }

    /// A made-up map: JC, and the object that stands for his skills.
    fn map() -> Vec<u8> {
        let names = [0, 7731, 7732, 5106, 7733, 2331, 12345, 2363];
        let mut jc = vec![];
        for (name, v) in [(1u8, 900), (2, 120), (3, 450), (5, 88)] {
            jc.extend([name, 0x22]);
            jc.extend(i32::to_le_bytes(v));
        }
        jc.extend([4, 0x24]);
        jc.extend(73.5f32.to_le_bytes());
        jc.extend([6, 0x05, 2, 7, 0x5D, 14, 13]);
        jc.extend(b"JCDentonMale\0");
        jc.push(0);
        let objects = [jc, vec![0]];

        let mut d = vec![];
        d.extend(MAGIC.to_le_bytes());
        d.extend(73u32.to_le_bytes());
        d.extend(1u32.to_le_bytes());
        d.resize(36, 0);
        let name_at = d.len();
        for n in names {
            d.extend(ci(n));
            d.extend(0x0007_0010u32.to_le_bytes());
        }
        // A name of the map itself, with its text.
        d.extend(ci(19_930));
        d.extend(b"\x05door\0");
        d.extend(0x0007_0010u32.to_le_bytes());
        // Something for the packer to work on.
        d.extend((0..6000u32).map(|i| (i.wrapping_mul(i) >> 7) as u8));
        let mut places = vec![];
        for o in &objects {
            places.push(d.len());
            d.extend(o);
        }
        let exports_at = d.len();
        for (o, at) in objects.iter().zip(places) {
            d.extend([0, 0]);
            d.extend([0; 4]);
            d.extend(ci(8));
            d.extend([0; 4]);
            d.extend(ci(o.len() as u32));
            d.extend(ci(at as u32));
        }
        for (i, v) in [names.len() + 1, name_at, objects.len(), exports_at, 0, exports_at].into_iter().enumerate() {
            d[12 + 4 * i..16 + 4 * i].copy_from_slice(&(v as u32).to_le_bytes());
        }
        let mut out = (d.len() as u32).to_le_bytes().to_vec();
        out.extend(d);
        out
    }

    fn save() -> Vec<u8> {
        let inner = map();
        let mut z = zlib::deflate(&inner, 9);
        z = padded(&z, z.len() + 40).unwrap();
        let mut part = b"PK\x03\x04".to_vec();
        part.resize(ZIP_HEADER, 0);
        part[8] = 8;
        part[18..22].copy_from_slice(&(z.len() as u32).to_le_bytes());
        part[22..26].copy_from_slice(&(inner.len() as u32).to_le_bytes());
        part.extend(z);
        let mut d = vec![0; DATA];
        d[..8].copy_from_slice(b"15MAP109");
        let blocks = [("DeusExOptions", vec![0; 52]), ("15MAP112", vec![7; 99]), ("15MAP109", part)];
        for (i, (name, data)) in blocks.iter().enumerate() {
            let at = LIST + i * ENTRY;
            d[at..at + name.len()].copy_from_slice(name.as_bytes());
            d[at + NAME + 4..at + NAME + 8].copy_from_slice(&(data.len() as u32).to_le_bytes());
            d.extend(data);
        }
        d
    }

    #[test]
    fn jc_is_read_and_changed_without_moving_anything() {
        let d = save();
        let (m, inner) = unpack(&d).unwrap();
        assert_eq!(m.name, "15MAP109");
        assert_eq!(m.pack(&inner).unwrap(), d);
        let mut t = parse(&inner).unwrap();
        assert_eq!(t.view["JC Denton"], json!({"Credits": 450, "Skill points": 120, "Bioelectric energy": 73.5, "Skill points earned": 900, "Health": 88}));
        assert!(t.set("/JC Denton/Credits", json!(10_001)).is_err());
        t.set("/JC Denton/Credits", json!(10_000)).unwrap();
        t.set("/JC Denton/Skill points", json!(9_999)).unwrap();
        t.set("/JC Denton/Bioelectric energy", json!(100)).unwrap();
        let out = m.pack(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(out[..m.at], d[..m.at]);
        let again = parse(&unpack(&out).unwrap().1).unwrap();
        assert_eq!(again.view["JC Denton"]["Credits"], 10_000);
        assert_eq!(again.view["JC Denton"]["Skill points"], 9_999);
        assert_eq!(again.view["JC Denton"]["Bioelectric energy"], 100.0);
    }

    #[test]
    fn padding_keeps_the_data() {
        let z = zlib::deflate(b"Deus Ex", 9);
        for spare in (0..60).filter(|n| ![1, 2, 3, 4, 7, 8, 9, 13, 14, 19].contains(n)) {
            let p = padded(&z, z.len() + spare).unwrap();
            assert_eq!(p.len(), z.len() + spare);
            assert_eq!(zlib::inflate_up_to(&p, 100).unwrap(), b"Deus Ex");
        }
        assert!(padded(&z, z.len() + 4).is_none());
        assert!(padded(&z, z.len() - 1).is_none());
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = save();
        for n in (0..DATA + 200).chain([d.len() - 1]) {
            assert!(unpack(&d[..n]).is_none(), "{n}");
        }
        let part = DATA + 52 + 99;
        for at in [0, 0x20, LIST + 2 * ENTRY, LIST + 2 * ENTRY + NAME + 4, part, part + 18, part + 22] {
            let mut bad = d.clone();
            bad[at] ^= 0x15;
            assert!(unpack(&bad).is_none(), "{at:#x}");
        }
        let inner = map();
        for n in 0..inner.len().min(400) {
            assert!(!looks(&inner[..n]));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("DXSAVEGAME_0", &save(), 30);
    }

    /// Real saves in the folder `DEUSEX_PS2_SAVES`: every value to its limits and back.
    #[test]
    #[ignore]
    fn real_saves() {
        for f in std::fs::read_dir(std::env::var("DEUSEX_PS2_SAVES").unwrap()).unwrap() {
            let d = std::fs::read(f.unwrap().path()).unwrap();
            let (m, inner) = unpack(&d).unwrap();
            assert_eq!(m.pack(&inner).unwrap(), d);
            println!("{} {}", m.name, parse(&inner).unwrap().view);
            for (key, values) in [("Credits", [0, 1, 777, 10_000]), ("Skill points", [0, 1, 777, 9_999]), ("Bioelectric energy", [0, 1, 77, 100])] {
                for v in values {
                    let mut t = parse(&inner).unwrap();
                    let path = format!("/JC Denton/{key}");
                    if t.view.pointer(&path).is_none() {
                        continue;
                    }
                    t.set(&path, json!(v)).unwrap();
                    let bytes = t.to_bytes().unwrap();
                    let out = m.pack(&bytes).unwrap();
                    assert_eq!(out.len(), d.len());
                    assert_eq!(unpack(&out).unwrap().1, bytes);
                    println!("{key} {v}: {} and {} bytes for {}", zlib::deflate(&bytes, 9).len(), zlib::deflate_small(&bytes).len(), m.size);
                }
            }
        }
    }
}
