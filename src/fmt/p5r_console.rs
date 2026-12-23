//! Persona 5 Royal data as the PS4 version writes it: the same blocks in the same order as on
//! PC, with big-endian numbers, 8-byte block headers and no padding. Block layout and field
//! sizes from P3R Save Lab (MIT), checked against public saves. The data is laid out like a
//! PC save for the screen, and only what the screen knows is put back.

use super::p5r::{self, DATA_LEN};

/// The PS4 data's version, and the size of the summary in front of the blocks.
const VERSION: [u8; 4] = [0, 0, 0, 0x2D];
const HEAD: usize = 0x48;
/// The load screen's level in that summary.
const HEAD_LEVEL: usize = 0x10;
const END: u32 = 0x2000;
/// The second copy of a block has this added to its number.
const OLDER: u32 = 0x8000;

fn be32(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(o..o + 4)?.try_into().unwrap()))
}

/// How big the numbers of a block are at `o`: 1, 2 or 4 bytes.
fn width(block: u32, o: usize) -> usize {
    let persona = |o: usize| match o % 0x30 {
        4 | 5 | 0x1C.. => 1,
        8..=11 => 4,
        _ => 2,
    };
    match block {
        // A party member, with their Personas from 0x44.
        0x10001..=0x1000A => match o {
            0..=3 | 8..=0x13 | 0x1C..=0x1F => 4,
            4..=7 | 0x18..=0x1B => 2,
            0x44..=0x283 => persona(o - 0x44),
            _ => 1,
        },
        0x10013 | 0x10021 => 4,
        0x10016 => persona(o),
        0x1001A | 0x1001D => 2,
        _ => 1,
    }
}

/// The PC layout with the PS4 data in it, and where each of its bytes comes from.
fn lay_out(d: &[u8]) -> Option<(Vec<u8>, Vec<(usize, usize)>)> {
    if !d.starts_with(&VERSION) {
        return None;
    }
    let mut out = vec![0u8; 0x10];
    out[0] = 0x31;
    let (mut from, mut at) = (Vec::new(), HEAD);
    loop {
        let (id, size) = (be32(d, at)?, be32(d, at + 4)? as usize);
        at += 8;
        if id == END {
            break;
        }
        let block = d.get(at..at.checked_add(size)?)?;
        // The names take more room on PC.
        let room = if id & !OLDER == 0x1001C { 0x190 } else { size.next_multiple_of(16) };
        if size > room || out.len() + 16 + room > DATA_LEN {
            return None;
        }
        for v in [id, room as u32, 0, 0] {
            out.extend(v.to_le_bytes());
        }
        let to = out.len();
        out.extend(block);
        out.resize(to + room, 0);
        let mut o = 0;
        while o < size {
            let w = width(id & !OLDER, o).min(size - o);
            out[to + o..to + o + w].reverse();
            from.extend((0..w).map(|k| (to + o + k, at + o + w - 1 - k)));
            o += w;
        }
        at += size;
    }
    out.extend(u32::MAX.to_le_bytes());
    out.resize(out.len().next_multiple_of(16), 0);
    p5r::looks(&out).then_some((out, from))
}

pub fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    lay_out(d).map(|(pc, _)| pc)
}

/// The PS4 data `was` with the changes made to its PC layout.
pub fn pack(was: &[u8], pc: &[u8]) -> Option<Vec<u8>> {
    let (old, from) = lay_out(was)?;
    if old.len() != pc.len() {
        return None;
    }
    let mut out = was.to_vec();
    for (to, at) in from {
        out[at] = pc[to];
    }
    // The summary can differ from the game's own level, so it only follows a change.
    if p5r::level(pc) != p5r::level(&old) {
        out[HEAD_LEVEL] = p5r::level(pc) as u8;
    }
    Some(out)
}

/// The level the load screen shows.
pub fn shown_level(d: &[u8]) -> Option<usize> {
    d.starts_with(&VERSION).then(|| d.get(HEAD_LEVEL).map(|&l| l.into()))?
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A PS4 save with the blocks of an empty PC one.
    pub fn blank() -> Vec<u8> {
        let pc = p5r::tests::blank();
        let mut d = VERSION.to_vec();
        d.resize(HEAD, 0);
        d[HEAD_LEVEL] = 9;
        for copy in [0, OLDER] {
            for id in (0x10001..=0x1000A).chain([0x10011, 0x10012, 0x10013, 0x10014, 0x10015, 0x10016]) {
                let size = match id {
                    0x10011 => 0x14,
                    0x10012 => 0x1A78,
                    0x10013 => 4,
                    0x10014 => 0x640,
                    0x10015 => 0x600,
                    0x10016 => 0x5700,
                    _ => 0x2A0usize,
                };
                d.extend((id + copy).to_be_bytes());
                d.extend((size as u32).to_be_bytes());
                let at = d.len();
                d.resize(at + size, 0);
                if id <= 0x1000A {
                    d[at + 11] = (id - 0x10000) as u8;
                    d[at + 0x19] = 9;
                }
            }
            // The rest of a copy as one block, so that the second one starts where it should.
            let used: usize = 10 * 0x2B0 + 0x30 + 0x1A90 + 0x20 + 0x650 + 0x610 + 0x5710;
            let size = if copy == 0 { p5r::ITEM_COPY - used - 16 } else { pc.len() - 0x20 - p5r::ITEM_COPY - used - 16 };
            d.extend((0x1_0017 + copy).to_be_bytes());
            d.extend((size as u32).to_be_bytes());
            d.resize(d.len() + size, 0);
        }
        d.extend(END.to_be_bytes());
        d.extend(0x0100_0000u32.to_be_bytes());
        d.resize(0x40000, 0);
        d
    }

    #[test]
    fn a_ps4_save_edits_like_a_pc_one() {
        let d = blank();
        let pc = unpack(&d).unwrap();
        assert_eq!(pc.len(), DATA_LEN);
        assert_eq!(pack(&d, &pc).unwrap(), d, "unchanged");
        let mut doc = p5r::parse(&pc).unwrap();
        assert_eq!(doc.view["Joker"]["Level"], 9);
        doc.set("/Joker/Money", 1_234_567.into()).unwrap();
        doc.set("/Joker/Persona 01/Persona", "Jack Frost".into()).unwrap();
        doc.set("/Joker/Level", 50.into()).unwrap();
        let out = pack(&d, &doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(out[HEAD_LEVEL], 50);
        let joker = HEAD + 8;
        assert_eq!(out[joker + 0x18..joker + 0x1C], [0, 50, 0, 0]);
        assert_eq!(out[joker + 0x44..joker + 0x49], [0, 1, 0, 5, 11]);
        assert_eq!(*p5r::parse(&unpack(&out).unwrap()).unwrap().view, *doc.view);
        // Cut short or with another number of blocks: not opened.
        assert!(unpack(&d[..d.len() / 2]).is_none());
        assert!(unpack(&d[..3]).is_none());
        // A names block bigger than its room on PC.
        let mut names = d[..HEAD].to_vec();
        names.extend(0x1_001Cu32.to_be_bytes());
        names.extend(0x191u32.to_be_bytes());
        names.resize(names.len() + 0x191, 1);
        assert!(unpack(&names).is_none());
        let mut short = d.clone();
        short[HEAD..HEAD + 4].copy_from_slice(&END.to_be_bytes());
        assert!(unpack(&short).is_none());
    }

    /// SAVE_EDITOR_P5R_PS4 = a folder of saves: each opens, takes edits and changes nothing
    /// else. SAVE_EDITOR_OUT = where the edited saves go.
    #[test]
    #[ignore]
    fn real_folder() {
        use crate::formats::{decode, encode, Content, Layer};
        let mut n = 0;
        for e in std::fs::read_dir(std::env::var("SAVE_EDITOR_P5R_PS4").unwrap()).unwrap() {
            let path = e.unwrap().path();
            let file = std::fs::read(&path).unwrap();
            let mut dec = decode(&file);
            let was = dec.layers.iter().find_map(|l| if let Layer::P5rConsole(w) = l { Some(w.clone()) } else { None }).expect("PS4 data");
            let again = decode(&encode(&dec.layers, &dec.content).unwrap());
            assert_eq!(again.layers.iter().find_map(|l| if let Layer::P5rConsole(w) = l { Some(w.clone()) } else { None }).unwrap(), was, "unchanged");
            let Content::Tree(doc) = &mut dec.content else { panic!("no screen") };
            println!("{}: {} | {} | {}", path.display(), doc.view["Joker"]["Level"], doc.view["Joker"]["Money"], doc.view["Social stats"]);
            doc.set("/Joker/Money", 7_654_321.into()).unwrap();
            doc.set("/Joker/HP", 321.into()).unwrap();
            doc.set("/Joker/Persona 01/Strength", 88.into()).unwrap();
            doc.set("/Items/Consumables/Devil Fruit", 42.into()).unwrap();
            let view = doc.view.clone();
            let out = encode(&dec.layers, &dec.content).unwrap();
            let back = decode(&out);
            let Content::Tree(b) = &back.content else { panic!() };
            assert_eq!(*b.view, *view);
            if let Ok(dir) = std::env::var("SAVE_EDITOR_OUT") {
                std::fs::write(std::path::Path::new(&dir).join(path.file_name().unwrap()), out).unwrap();
            }
            n += 1;
        }
        assert!(n > 0);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("blank", &blank(), 30);
    }
}
