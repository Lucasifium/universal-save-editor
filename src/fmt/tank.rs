//! Tank archives of the Dungeon Siege games: named files packed in zlib chunks, then a list of the
//! folders and one of the files. The header holds a CRC-32 of both lists and one of every file's
//! plain bytes in the order they are stored; each file has its own as well.

use super::uprops::u32_at;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::collections::HashMap;
use std::io::{Read, Write};

/// Every chunk but a file's last keeps this many bytes at its end as they are.
const TAIL: usize = 16;
const MOST: usize = 256 << 20;
/// The sums end here.
const HEADER: usize = 0x58;

struct Entry {
    name: String,
    /// Where it stands in the list of files, and where its chunk table starts.
    at: usize,
    chunks: usize,
    size: usize,
    /// Where its stored bytes are.
    from: usize,
    stored: usize,
    /// The size of a chunk, 0 for a file that is not packed.
    chunk: usize,
}

pub struct Tank<'a> {
    d: &'a [u8],
    files: Vec<Entry>,
}

fn set(d: &mut [u8], at: usize, n: usize) {
    d[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
}

/// Every place right after `what`.
pub fn after(d: &[u8], what: &[u8]) -> Vec<usize> {
    let mut out = vec![];
    let mut at = 0;
    while let Some(i) = d[at..].iter().position(|&b| b == what[0]) {
        at += i;
        if d[at..].starts_with(what) {
            out.push(at + what.len());
        }
        at += 1;
    }
    out
}

fn u16_at(d: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?)))
}

fn crc(parts: &[Vec<u8>]) -> usize {
    !parts.iter().fold(!0, |c, p| super::crc32_raw(c, p)) as usize
}

impl<'a> Tank<'a> {
    pub fn new(d: &'a [u8], magic: &[u8; 8]) -> Option<Self> {
        d.starts_with(magic).then_some(())?;
        let [dirs, list, len, data] = [12, 16, 20, 24].map(|at| u32_at(d, at).unwrap_or(usize::MAX));
        (HEADER <= data && data <= dirs && dirs < list && dirs.checked_add(len)? == d.len()).then_some(())?;
        let mut files = vec![];
        let n = u32_at(d, list)?;
        let (mut named, mut kept, mut plain) = (0, 0, 0);
        for i in 0..n {
            let at = list.checked_add(u32_at(d, list + 4 + i * 4)?)?;
            let [size, offset, packed, name] = [u32_at(d, at + 4)?, u32_at(d, at + 8)?, u32_at(d, at + 24)?, u32_at(d, at + 28)? & 0xFFFF];
            let name_at = at + 30;
            let end = at + 28 + ((name + 6) & !3);
            let zip = match packed & 0xFFFF {
                0 => None,
                1 => Some((u32_at(d, end)?, u32_at(d, end + 4)?)),
                _ => return None,
            };
            let (stored, chunk) = zip.unwrap_or((size, 0));
            let from = data.checked_add(offset)?;
            (from.checked_add(stored)? <= dirs && size <= MOST && (zip.is_none() || chunk > TAIL)).then_some(())?;
            // Entries that share bytes would add up to more names than the file holds.
            named += name;
            // The same goes for their contents.
            kept += stored;
            plain += size;
            (named <= d.len() && kept <= d.len() && plain <= MOST).then_some(())?;
            let name = d.get(name_at..name_at + name)?.iter().map(|&b| b as char).collect();
            files.push(Entry { name, at, chunks: end, size, from, stored, chunk });
        }
        Some(Self { d, files })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|f| f.name.as_str())
    }

    fn unpack(&self, f: &Entry) -> Option<Vec<u8>> {
        if f.chunk == 0 {
            return Some(self.d[f.from..f.from + f.stored].to_vec());
        }
        let mut out = Vec::with_capacity(f.size.min(self.d.len() * 8));
        for i in 0..f.size.div_ceil(f.chunk) {
            let at = f.chunks + 8 + i * 16;
            let [plain, packed, tail, from] = [u32_at(self.d, at)?, u32_at(self.d, at + 4)?, u32_at(self.d, at + 8)?, u32_at(self.d, at + 12)?];
            let part = self.d[f.from..f.from + f.stored].get(from..from.checked_add(packed)?.checked_add(tail)?)?;
            let start = out.len();
            (plain <= f.chunk && plain <= f.size - start).then_some(())?;
            if packed == plain {
                out.extend(&part[..plain]);
            } else {
                ZlibDecoder::new(&part[..packed]).take(plain as u64 + 1).read_to_end(&mut out).ok()?;
                out.extend(&part[packed..]);
            }
            (out.len() - start == plain).then_some(())?;
        }
        (out.len() == f.size).then_some(out)
    }

    /// One file, if it is whole.
    pub fn get(&self, name: &str) -> Option<Vec<u8>> {
        let f = self.files.iter().find(|f| f.name.eq_ignore_ascii_case(name))?;
        let out = self.unpack(f)?;
        (u32_at(self.d, f.at + 12)? == !super::crc32_raw(!0, &out) as usize).then_some(out)
    }

    /// The archive with other contents for some of its files.
    pub fn with(&self, new: &[(&str, Vec<u8>)]) -> Option<Vec<u8>> {
        let d = self.d;
        let (dirs, list, data) = (u32_at(d, 12)?, u32_at(d, 16)?, u32_at(d, 24)?);
        let mut order: Vec<usize> = (0..self.files.len()).collect();
        order.sort_by_key(|&i| self.files[i].from);
        let mut out = d[..data].to_vec();
        let mut plain = vec![];
        let mut entries = vec![vec![]; order.len()];
        for (n, &i) in order.iter().enumerate() {
            let f = &self.files[i];
            let mut entry = d.get(f.at..f.chunks)?.to_vec();
            let start = out.len();
            set(&mut entry, 8, start - data);
            let bytes = match new.iter().find(|(name, _)| f.name.eq_ignore_ascii_case(name)) {
                None => {
                    out.extend(&d[f.from..f.from + f.stored]);
                    let table = if f.chunk == 0 { 0 } else { 8 + f.size.div_ceil(f.chunk) * 16 };
                    entry.extend(d.get(f.chunks..f.chunks + table)?);
                    self.unpack(f)?
                }
                Some((_, bytes)) => {
                    let mut table = vec![];
                    if f.chunk == 0 {
                        out.extend(bytes);
                    }
                    let count = if f.chunk == 0 { 0 } else { bytes.len().div_ceil(f.chunk) };
                    for (c, part) in bytes.chunks(f.chunk.max(1)).take(count).enumerate() {
                        let tail = if c + 1 < count { TAIL } else { 0 };
                        let mut z = ZlibEncoder::new(vec![], Compression::default());
                        z.write_all(&part[..part.len() - tail]).ok()?;
                        let z = z.finish().ok()?;
                        let from = out.len() - start;
                        let row = if z.len() + tail < part.len() {
                            out.extend(&z);
                            out.extend(&part[part.len() - tail..]);
                            [part.len(), z.len(), tail, from]
                        } else {
                            out.extend(part);
                            [part.len(), part.len(), 0, from]
                        };
                        table.extend(row.iter().flat_map(|&n| (n as u32).to_le_bytes()));
                    }
                    if f.chunk != 0 {
                        entry.extend(((out.len() - start) as u32).to_le_bytes());
                        entry.extend((f.chunk as u32).to_le_bytes());
                    }
                    entry.extend(table);
                    set(&mut entry, 4, bytes.len());
                    set(&mut entry, 12, crc(std::slice::from_ref(bytes)));
                    bytes.clone()
                }
            };
            plain.push(bytes);
            entries[i] = entry;
            // Four empty bytes after the next multiple of four, or what ends the last one.
            let gap = match order.get(n + 1) {
                Some(_) => (4 - (out.len() - data) % 4) % 4 + 4,
                None => dirs.checked_sub(f.from + f.stored)?,
            };
            out.resize(out.len() + gap, 0);
        }
        let new_dirs = out.len();
        let mut index = d.get(dirs..list)?.to_vec();
        let mut at = 4 + entries.len() * 4;
        let mut moved = HashMap::new();
        index.extend((entries.len() as u32).to_le_bytes());
        for (f, e) in self.files.iter().zip(&entries) {
            moved.insert(f.at - dirs, list - dirs + at);
            index.extend((at as u32).to_le_bytes());
            at += e.len();
        }
        // The folders point at their files, counted from the start of both lists.
        for i in 0..u32_at(d, dirs)? {
            let folder = u32_at(d, dirs + 4 + i * 4)?;
            let children = folder.checked_add(16 + ((u16_at(d, dirs.checked_add(folder)? + 16)? + 6) & !3))?;
            for c in 0..u32_at(d, dirs + folder + 4)? {
                let child = children + c * 4;
                let to = u32_at(d, dirs + child)?;
                if to >= list - dirs {
                    let to = *moved.get(&to)?;
                    index.get_mut(child..child + 4)?.copy_from_slice(&(to as u32).to_le_bytes());
                }
            }
        }
        index.extend(entries.concat());
        set(&mut out, 12, new_dirs);
        set(&mut out, 16, new_dirs + list - dirs);
        set(&mut out, 20, index.len());
        set(&mut out, 0x54, crc(&plain));
        out.extend(&index);
        set(&mut out, 0x50, crc(&[index]));
        Some(out)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// An archive of these files, for the readers' tests.
    pub fn pack(magic: &[u8; 8], files: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut d = [&magic[..], &[0; 0x64]].concat();
        let start = d.len();
        set(&mut d, 24, start);
        set(&mut d, 12, start);
        // One folder without a name, which holds every file.
        let first = 8 + 20 + files.len() * 4;
        set(&mut d, 16, start + first);
        let mut list = (files.len() as u32).to_le_bytes().to_vec();
        let mut folder: Vec<u8> = [1u32, 8, 0, files.len() as u32, 0, 0, 0].iter().flat_map(|n| n.to_le_bytes()).collect();
        let mut entries = vec![];
        for (name, _) in files {
            folder.extend(((first + 4 + files.len() * 4 + entries.len()) as u32).to_le_bytes());
            list.extend(((4 + files.len() * 4 + entries.len()) as u32).to_le_bytes());
            let mut e = [&[0; 24][..], &[1, 0, 0, 0], &(name.len() as u16).to_le_bytes(), name.as_bytes()].concat();
            e.resize((e.len() + 4) & !3, 0);
            e.extend([0, 0, 0, 0, 0, 0x40, 0, 0]);
            entries.extend(e);
        }
        let list = [&folder[..], &list, &entries].concat();
        set(&mut d, 20, list.len());
        d.extend(list);
        Tank::new(&d, magic).unwrap().with(files).unwrap()
    }

    #[test]
    fn repacks_files() {
        let long: Vec<u8> = (0..40_000u32).map(|i| (i * i >> 7) as u8 & 31).collect();
        let d = pack(b"DSigTank", &[("a.gas", long.clone()), ("bc.gas", b"short".to_vec())]);
        let t = Tank::new(&d, b"DSigTank").unwrap();
        assert_eq!(t.names().collect::<Vec<_>>(), ["a.gas", "bc.gas"]);
        assert_eq!(t.get("a.gas").unwrap(), long);
        assert_eq!(t.get("bc.gas").unwrap(), b"short");
        assert_eq!(t.with(&[]).unwrap(), d);
        let d2 = t.with(&[("a.gas", b"now small".to_vec())]).unwrap();
        let t2 = Tank::new(&d2, b"DSigTank").unwrap();
        assert_eq!(t2.get("a.gas").unwrap(), b"now small");
        assert_eq!(t2.get("bc.gas").unwrap(), b"short");
        // The folder still leads to both files.
        let dirs = u32_at(&d2, 12).unwrap();
        let children = [28, 32].map(|at| dirs + u32_at(&d2, dirs + at).unwrap());
        assert_eq!(children.to_vec(), t2.files.iter().map(|f| f.at).collect::<Vec<_>>());
        for i in (0..d.len()).step_by(41) {
            let mut bad = d.clone();
            bad[i] ^= 0xA5;
            if let Some(t) = Tank::new(&bad, b"DSigTank") {
                let _ = (t.get("a.gas"), t.with(&[]));
            }
            assert!(Tank::new(&d[..i], b"DSigTank").is_none());
        }
    }

    #[test]
    fn refuses_a_short_header_and_too_much_to_unpack() {
        let magic = b"DSg2Tank";
        let d = pack(magic, &[("a", vec![7; 50_000]), ("b", vec![0; 9])]);
        assert!(Tank::new(&d, magic).is_some());
        let mut short = d.clone();
        set(&mut short, 24, 0);
        assert!(Tank::new(&short, magic).is_none());
        // Together the files would unpack to more than the limit.
        let mut large = d.clone();
        let list = u32_at(&d, 16).unwrap();
        set(&mut large, list + u32_at(&d, list + 4).unwrap() + 4, MOST);
        assert!(Tank::new(&large, magic).is_none());
    }
}
