//! Fable III hero files (`hero1autosave_herosave.bin`, `hero1save1_herosave.bin`): blocks of one
//! zlib stream holding a tree of named, typed values, big-endian, then a CRC-32 and its length.
//! `*_checksumsave.bin` beside it holds the size of all the files of the save together. A copy
//! made with Games for Windows - Live keeps the CRC-32 locked to the account, so it is only shown.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

pub const KIND: &str = "Fable III save";
const BLOCK: usize = 0x10000;
const LIMIT: usize = 64 << 20;
const START: &[u8] = b"\0\0\0\0\0\0\x09HeroSave\0";
const TAIL: &str = "_herosave.bin";

const HERO: [&str; 4] = ["HeroSave", "HeroSaveData", "HeroEntity", "EntityComponents"];
/// Value in the save, where it is shown, its type there, and its range.
const VALUES: [(&str, &str, u8, Kind, i64, i64); 5] = [
    ("MoneyAmount", "Gold", 3, Kind::I32, 0, 999_999_999),
    ("NumGuildSealsPure", "Guild seals", 3, Kind::I32, 0, 99_999),
    ("NumGuildSealsRenown", "Guild seals (renown)", 3, Kind::I32, 0, 99_999),
    ("Morality", "Morality", 4, Kind::F32, -1000, 1000),
    ("Treasury", "Royal treasury", 3, Kind::I32, 0, 999_999_999),
];

/// The game's CRC-32: the usual one without the inverted start and end.
fn crc(d: &[u8]) -> u32 {
    d.iter().fold(0, |c, &b| {
        let mut c = c ^ u32::from(b);
        for _ in 0..8 {
            c = if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 };
        }
        c
    })
}

fn u32_be(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// The unpacked tree, where the blocks end, and whether the CRC-32 is one we can write.
fn unpack(d: &[u8]) -> Option<(Vec<u8>, usize, bool)> {
    let foot = u32::from_le_bytes(d.get(d.len().checked_sub(4)?..)?.try_into().ok()?) as usize;
    let end = d.len().checked_sub(foot.checked_add(4)?)?;
    let (mut stream, mut total, mut at) = (Vec::new(), 0, 0);
    while at < end {
        let (packed, size) = (u32_be(d, at)?, u32_be(d, at + 4)?);
        let body = d[..end].get(at + 8..(at + 8).checked_add(packed)?)?;
        total += size;
        if size == 0 || size > BLOCK || total > LIMIT {
            return None;
        }
        stream.extend_from_slice(body);
        at += 8 + packed;
    }
    // The stream is flushed after the last block, but never closed.
    let mut out = Vec::new();
    let mut z = flate2::read::ZlibDecoder::new(&stream[..]).take(total as u64);
    let _ = z.read_to_end(&mut out);
    if out.len() != total {
        return None;
    }
    let ours = foot == 4;
    if ours && d[end..end + 4] != crc(&d[..end]).to_le_bytes() {
        return None;
    }
    Some((out, end, ours))
}

/// The tree packed the way the game does it: one stream, flushed after each block.
fn pack(_: &[u8], new: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    let mut out = Vec::new();
    for block in new.chunks(BLOCK) {
        // Writing to memory cannot fail.
        let _ = z.write_all(block).and_then(|()| z.flush());
        let part = std::mem::take(z.get_mut());
        out.extend((part.len() as u32).to_be_bytes());
        out.extend((block.len() as u32).to_be_bytes());
        out.extend(part);
    }
    let sum = crc(&out);
    out.extend(sum.to_le_bytes());
    out.extend(4u32.to_le_bytes());
    out
}

pub fn looks(d: &[u8]) -> bool {
    let size = |at| u32_be(d, at).unwrap_or(0);
    if d.len() < 64 || d[8..10] != [0x78, 0xDA] || size(0) + 8 > d.len() || !(1..=BLOCK).contains(&size(4)) {
        return false;
    }
    let mut head = Vec::with_capacity(START.len());
    let _ = flate2::Decompress::new(true).decompress_vec(&d[8..], &mut head, flate2::FlushDecompress::None);
    head == START
}

struct Walk<'a> {
    d: &'a [u8],
    at: usize,
    names: Vec<&'a [u8]>,
}

impl<'a> Walk<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }

    /// A name by number; a new one has its text right behind the number.
    fn name(&mut self) -> Option<&'a [u8]> {
        let n = usize::from(u16::from_be_bytes(self.take(2)?.try_into().ok()?));
        if n == self.names.len() {
            let len = u32_be(self.take(4)?, 0)?;
            let s = self.take(len)?.strip_suffix(b"\0")?;
            self.names.push(s);
        }
        self.names.get(n).copied()
    }

    /// The type and place of the value that starts here.
    fn value(&mut self) -> Option<(u8, usize)> {
        let kind = self.take(1)?[0];
        let at = self.at;
        match kind {
            1 => {
                self.name()?;
            }
            2..=4 => {
                self.take(4)?;
            }
            5 => {
                self.take(1)?;
            }
            _ => return None,
        }
        Some((kind, at))
    }
}

/// Where each of `VALUES` stands in the hero's own components.
fn find(d: &[u8]) -> Option<[Option<usize>; VALUES.len()]> {
    let mut w = Walk { d, at: 0, names: vec![] };
    let mut open: Vec<&[u8]> = vec![];
    let mut found = [None; VALUES.len()];
    loop {
        match w.take(1)?[0] {
            0 => {
                let name = w.name()?;
                open.push(name);
            }
            1 => {
                open.pop()?;
            }
            2 => {
                let (kind, at) = w.value()?;
                // HeroSave/HeroSaveData/HeroEntity/EntityComponents/<component>/<value>
                if open.len() == HERO.len() + 2 && open.iter().zip(HERO).all(|(a, b)| *a == b.as_bytes()) {
                    let i = VALUES.iter().position(|v| v.0.as_bytes() == open[open.len() - 1] && v.2 == kind);
                    if let Some(i) = i {
                        if found[i].replace(at).is_some() {
                            return None;
                        }
                    }
                }
            }
            3 => {
                w.name()?;
                w.value()?;
            }
            5 => return (open.is_empty() && w.at == d.len()).then_some(found),
            _ => return None,
        }
    }
}

pub fn parse(outer: &[u8]) -> Result<TreeDoc, String> {
    let bad = || "This Fable III hero file is damaged, or laid out in a way this editor does not know.".to_string();
    let (d, _, ours) = unpack(outer).ok_or_else(bad)?;
    let found = find(&d).filter(|f| f.iter().any(Option::is_some)).ok_or_else(bad)?;
    let mut b = Builder::new(&d);
    b.big_endian = true;
    for ((_, name, _, kind, lo, hi), at) in VALUES.iter().zip(found) {
        let Some(at) = at else { continue };
        if ours {
            b.ranged(&["Hero", name], at, *kind, *lo, *hi);
        } else if let Some(v) = super::fields::read(&d, at, *kind, true) {
            b.info(&["Hero", name], v);
        }
    }
    b.info(&["Hero", "Locked to an account"], !ours);
    b.inside(outer, pack);
    Ok(b.finish(KIND, Checksum::None))
}

/// `*_checksumsave.bin` beside a hero file, with the new size of the save's files together.
pub fn companions(path: &Path, bytes: &[u8]) -> Vec<(PathBuf, Vec<u8>)> {
    let Some(slot) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(TAIL)) else { return vec![] };
    let sum = path.with_file_name(format!("{slot}_checksumsave.bin"));
    let Ok(old) = std::fs::read(&sum) else { return vec![] };
    if !looks(bytes) || old.len() != 12 || old[4..8] != crc(&old[..4]).to_le_bytes() {
        return vec![];
    }
    let Some(dir) = path.parent().and_then(|p| std::fs::read_dir(p).ok()) else { return vec![] };
    let mut total = bytes.len() as u64;
    for entry in dir.flatten() {
        let name = entry.file_name();
        let part = name.to_str().and_then(|n| n.strip_prefix(slot)).filter(|n| n.starts_with('_') && n.ends_with("save.bin") || *n == "_entityuid.bin" || *n == "_saveuid.bin");
        if part.is_some_and(|n| n != TAIL && n != "_checksumsave.bin") {
            let Ok(meta) = entry.metadata() else { return vec![] };
            total += meta.len();
        }
    }
    let Ok(total) = u32::try_from(total) else { return vec![] };
    let mut new = total.to_le_bytes().to_vec();
    new.extend(crc(&new).to_le_bytes());
    new.extend(4u32.to_le_bytes());
    if new == old {
        return vec![];
    }
    vec![(sum, new)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes a tree with every name spelled out the first time only.
    #[derive(Default)]
    struct Write {
        d: Vec<u8>,
        names: Vec<String>,
    }

    impl Write {
        fn name(&mut self, s: &str) {
            let n = self.names.iter().position(|x| x == s);
            self.d.extend((n.unwrap_or(self.names.len()) as u16).to_be_bytes());
            if n.is_none() {
                self.names.push(s.into());
                self.d.extend((s.len() as u32 + 1).to_be_bytes());
                self.d.extend(s.as_bytes());
                self.d.push(0);
            }
        }

        fn open(&mut self, s: &str) {
            self.d.push(0);
            self.name(s);
        }

        fn close(&mut self, n: usize) {
            self.d.extend(vec![1; n]);
        }

        fn leaf(&mut self, s: &str, kind: u8, v: [u8; 4]) {
            self.open(s);
            self.d.extend([2, kind]);
            self.d.extend(v);
            self.close(1);
        }
    }

    fn sample() -> Vec<u8> {
        let mut w = Write::default();
        w.open("HeroSave");
        w.open("HeroSaveData");
        w.open("Name");
        w.d.extend([2, 1]);
        w.name("Hero");
        w.close(1);
        w.open("HeroEntity");
        w.open("EntityComponents");
        w.open("EC");
        w.d.push(3);
        w.name("Hash");
        w.d.extend([2, 1, 2, 3, 4]);
        w.leaf("Morality", 4, (-50f32).to_be_bytes());
        w.leaf("NumGuildSealsPure", 3, 73i32.to_be_bytes());
        w.close(1);
        w.open("EC");
        w.leaf("MoneyAmount", 3, 4_218_559i32.to_be_bytes());
        w.close(3);
        // The partner's money is not the hero's.
        w.open("Partner");
        w.leaf("MoneyAmount", 3, 5i32.to_be_bytes());
        for i in 0..9000u32 {
            w.leaf("Filler", 2, (i.wrapping_mul(2_654_435_761)).to_be_bytes());
        }
        w.close(3);
        w.d.push(5);
        pack(&[], &w.d)
    }

    #[test]
    fn gold_and_morality_are_changed() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Hero/Gold").unwrap(), 4_218_559);
        doc.set("/Hero/Gold", 1_000_000.into()).unwrap();
        doc.set("/Hero/Morality", 1000.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
        assert_eq!(again.view.pointer("/Hero/Gold").unwrap(), 1_000_000);
    }

    #[test]
    fn a_save_locked_to_an_account_is_only_shown() {
        let mut d = sample();
        d.truncate(d.len() - 8);
        d.extend([9; 360]);
        d.extend(360u32.to_le_bytes());
        let doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Hero/Locked to an account").unwrap(), true);
        assert!(!doc.editable.contains_key("/Hero/Gold"));
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn the_size_beside_the_save_follows() {
        let dir = std::env::temp_dir().join(format!("fable3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let hero = dir.join("hero1save1_herosave.bin");
        let d = sample();
        std::fs::write(&hero, &d).unwrap();
        std::fs::write(dir.join("hero1save1_mainsave.bin"), [0; 100]).unwrap();
        std::fs::write(dir.join("hero1save1_saveuid.bin"), [0; 16]).unwrap();
        std::fs::write(dir.join("hero1save10_mainsave.bin"), [0; 999]).unwrap();
        let sums = |n: u32| {
            let n = n.to_le_bytes();
            [&n[..], &crc(&n).to_le_bytes(), &[4, 0, 0, 0]].concat()
        };
        let side = dir.join("hero1save1_checksumsave.bin");
        std::fs::write(&side, sums(7)).unwrap();
        let out = companions(&hero, &d);
        assert_eq!(out, [(side.clone(), sums(d.len() as u32 + 116))]);
        std::fs::write(&side, &out[0].1).unwrap();
        assert!(companions(&hero, &d).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn damaged_saves_never_crash() {
        let d = sample();
        for cut in (0..d.len()).step_by(97) {
            let _ = parse(&d[..cut]);
        }
        let (inner, _, _) = unpack(&d).unwrap();
        for at in 0..inner.len().min(600) {
            let mut x = inner.clone();
            x[at] ^= 0xFF;
            let _ = find(&x);
            let _ = find(&inner[..at]);
        }
    }

    /// Checks real saves: `FABLE3_SAVES` is a list of files, one per line.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(list) = std::env::var("FABLE3_SAVES") else { return };
        for path in list.lines() {
            let d = std::fs::read(path).unwrap();
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            println!("{}", doc.view);
            assert_eq!(doc.to_bytes().unwrap(), d, "{path}");
            if d.ends_with(&[4, 0, 0, 0]) {
                assert!(companions(Path::new(path), &d).is_empty(), "the size is the one the game wrote");
                doc.set("/Hero/Gold", 4321.into()).unwrap();
                let new = doc.to_bytes().unwrap();
                println!("{} -> {} bytes", d.len(), new.len());
                assert_eq!(parse(&new).unwrap().view, doc.view);
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
