//! Files that are a small header around compressed data: the game's own header, then one or
//! more zlib or gzip streams, sometimes with something after them. The parts are listed like
//! the files of an archive, one is opened, and on saving it is packed again with every size
//! and position the header keeps written to match.
//!
//! When something in the way can't be kept right (a hash the editor doesn't know, or a part
//! with more data after it and no size to correct), the file can be looked at but not changed.

use super::sumfind::{self, Algo, Sum};
use std::io::{Read, Write};
use std::sync::Arc;

/// The header a game puts in front of its packed data; anything longer is data of its own.
const MAX_HEAD: usize = 4096;
/// Most bytes between one part and the next.
const MAX_GAP: usize = 1024;
const MAX_PARTS: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Codec {
    Zlib,
    Gzip,
}

/// A number in the file that follows from the packed data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Field {
    at: usize,
    width: usize,
    be: bool,
    /// Added to the size it holds (a size that counts its own four bytes, say).
    plus: usize,
}

impl Field {
    fn write(&self, d: &mut [u8], value: usize) -> Result<(), String> {
        let v = (value + self.plus) as u64;
        if self.width == 4 && v > u64::from(u32::MAX) {
            return Err("the packed data is too large for this file".into());
        }
        let mut b = v.to_le_bytes()[..self.width].to_vec();
        if self.be {
            b.reverse();
        }
        d[self.at..self.at + self.width].copy_from_slice(&b);
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Part {
    at: usize,
    packed: usize,
    plain: usize,
    codec: Codec,
    name: String,
}

/// Why a file is only shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locked {
    /// Bytes that look like a hash or signature of an unknown kind.
    Hash,
    /// More data follows and nothing says where it starts.
    Layout,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    original: Arc<Vec<u8>>,
    parts: Vec<Part>,
    chosen: usize,
    pub locked: Option<Locked>,
    /// The header holds a number that may be a checksum the editor doesn't know.
    pub doubt: bool,
    /// Checksums of the whole file, worked out again after everything else.
    sums: Vec<Sum>,
}

/// The most one part may unpack to.
const MAX_PLAIN: u64 = if cfg!(target_arch = "wasm32") { 256 << 20 } else { 1 << 30 };

fn unpack(d: &[u8], codec: Codec) -> Option<(Vec<u8>, usize)> {
    let mut out = Vec::new();
    let rest = match codec {
        Codec::Zlib => {
            let mut z = flate2::bufread::ZlibDecoder::new(d);
            (&mut z).take(MAX_PLAIN).read_to_end(&mut out).ok()?;
            z.into_inner().len()
        }
        Codec::Gzip => {
            let mut z = flate2::bufread::GzDecoder::new(d);
            (&mut z).take(MAX_PLAIN).read_to_end(&mut out).ok()?;
            z.into_inner().len()
        }
    };
    if out.len() as u64 >= MAX_PLAIN {
        return None;
    }
    Some((out, d.len() - rest))
}

fn pack(d: &[u8], codec: Codec) -> Result<Vec<u8>, String> {
    let level = flate2::Compression::default();
    match codec {
        Codec::Zlib => {
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), level);
            z.write_all(d).and_then(|()| z.finish())
        }
        Codec::Gzip => {
            let mut z = flate2::write::GzEncoder::new(Vec::new(), level);
            z.write_all(d).and_then(|()| z.finish())
        }
    }
    .map_err(|e| e.to_string())
}

/// The stream that starts exactly at `at`. Both kinds end in a checksum, which has to match.
fn stream(d: &[u8], at: usize) -> Option<(Codec, Vec<u8>, usize)> {
    let codec = match d.get(at..at + 3)? {
        [0x78, f, _] if (0x7800 + u16::from(*f)) % 31 == 0 && f & 0x20 == 0 => Codec::Zlib,
        [0x1F, 0x8B, 8] => Codec::Gzip,
        _ => return None,
    };
    // A picture's own data (PNG) isn't the save.
    if at >= 4 && &d[at - 4..at] == b"IDAT" {
        return None;
    }
    let (plain, used) = unpack(&d[at..], codec)?;
    (plain.len() >= 16).then_some((codec, plain, used))
}

/// A name written just before a part's sizes: its length, then the text (with or without a NUL).
fn name_before(d: &[u8], from: usize, at: usize) -> Option<String> {
    (from..at.saturating_sub(4)).find_map(|p| {
        let n = u32::from_le_bytes(d[p..p + 4].try_into().ok()?) as usize;
        if !(3..=260).contains(&n) || p + 4 + n > at || at - (p + 4 + n) > 16 {
            return None;
        }
        let raw = &d[p + 4..p + 4 + n];
        let raw = raw.strip_suffix(&[0]).unwrap_or(raw);
        (raw.len() >= 2 && raw.iter().all(|c| (32..127).contains(c))).then(|| String::from_utf8_lossy(raw).into_owned())
    })
}

fn number(d: &[u8], at: usize, width: usize, be: bool) -> u64 {
    let b = &d[at..at + width];
    let join = |s: u64, x: &u8| s << 8 | u64::from(*x);
    if be { b.iter().fold(0, join) } else { b.iter().rev().fold(0, join) }
}

impl Packed {
    /// Everything outside the packed streams, as ranges.
    fn plain_areas(&self) -> Vec<(usize, usize)> {
        let mut from = 0;
        let mut out = vec![];
        for p in &self.parts {
            out.push((from, p.at));
            from = p.at + p.packed;
        }
        out.push((from, self.original.len()));
        out
    }

    /// Where `value` is kept outside the packed streams. Each byte belongs to one field only.
    fn fields(&self, value: usize, areas: &[(usize, usize)], taken: &mut Vec<Field>, plus: &[usize]) -> Vec<Field> {
        let d = &self.original;
        let mut out = vec![];
        // Small numbers turn up everywhere: they only count right in front of the stream.
        for &(a, b) in areas {
            for at in a..b.saturating_sub(3) {
                if taken.iter().chain(&out).any(|f: &Field| at < f.at + f.width && f.at < at + 4) {
                    continue;
                }
                for be in [false, true] {
                    let v = number(d, at, 4, be) as usize;
                    if let Some(&plus) = plus.iter().find(|&&p| v == value + p) {
                        if value > 0xFFFF || (value > 0xFF && at % 4 == a % 4) || b - at <= 16 {
                            out.push(Field { at, width: 4, be, plus });
                            break;
                        }
                    }
                }
            }
        }
        taken.extend(&out);
        out
    }

    /// The file with part `chosen` holding `plain`.
    pub fn close(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        let d = &self.original;
        let part = &self.parts[self.chosen];
        if unpack(&d[part.at..part.at + part.packed], part.codec).is_some_and(|(old, _)| old == plain) {
            return Ok(d.to_vec());
        }
        match self.locked {
            Some(Locked::Hash) => return Err(crate::i18n::tr("this file has a checksum or signature the editor can't work out, so the game would refuse a changed file").to_string()),
            Some(Locked::Layout) => return Err(crate::i18n::tr("there is more data after this part and nothing the editor knows says where it starts, so a changed file wouldn't load").to_string()),
            None => {}
        }
        let packed = pack(plain, part.codec)?;
        let end = part.at + part.packed;
        let padded = self.padded();
        if padded && part.at + packed.len() > d.len() {
            return Err(crate::i18n::tr("there is more data after this part and nothing the editor knows says where it starts, so a changed file wouldn't load").to_string());
        }
        let mut head = d.to_vec();
        let mut taken = vec![];
        let areas = self.plain_areas();
        // Sizes first, right in front of the part.
        let near = [areas[self.chosen], areas[0]];
        let near = if self.chosen == 0 { &near[..1] } else { &near[..] };
        for f in self.fields(part.packed, near, &mut taken, &[0, 4]) {
            f.write(&mut head, packed.len())?;
        }
        for f in self.fields(part.plain, near, &mut taken, &[0]) {
            f.write(&mut head, plain.len())?;
        }
        // Then what the header says about the rest: where later parts start, and the file's size.
        let shift = |v: usize| v + packed.len() - part.packed;
        let mut later: Vec<usize> = self.parts[self.chosen + 1..].iter().map(|p| p.at).collect();
        later.push(end);
        // A padded file keeps its length.
        if !padded {
            later.push(d.len());
        }
        for v in later {
            for f in self.fields(v, &areas[..1], &mut taken, &[0]) {
                f.write(&mut head, shift(v))?;
            }
        }
        // A size of everything after itself, or after the header.
        for at in (0..areas[0].1.saturating_sub(3)).take(if padded { 0 } else { 64 }) {
            if taken.iter().any(|f| at < f.at + f.width && f.at < at + 4) {
                continue;
            }
            for be in [false, true] {
                let v = number(d, at, 4, be) as usize;
                if v > 0xFF && (v == d.len() - at - 4 || v == d.len() - areas[0].1) {
                    Field { at, width: 4, be, plus: 0 }.write(&mut head, shift(v))?;
                    break;
                }
            }
        }
        // Checksums of the part itself.
        let old = unpack(&d[part.at..end], part.codec).map(|x| x.0).unwrap_or_default();
        for (was, now) in [(&d[part.at..end], &packed[..]), (&old[..], plain)] {
            for (at, algo, be) in inner_sums(d, &areas, was) {
                let v = algo.bytes(now, be);
                head[at..at + v.len()].copy_from_slice(&v);
            }
        }
        let mut out = head[..part.at].to_vec();
        out.extend(&packed);
        if padded {
            out.resize(d.len(), 0);
        } else {
            out.extend(&head[end..]);
        }
        // Checksums after the part move along with the end of the file.
        let sums: Vec<Sum> = self.sums.iter().map(|s| Sum { at: if s.at >= end { shift(s.at) } else { s.at }, ..*s }).collect();
        sumfind::fix_all(&sums, &mut out)?;
        Ok(out)
    }

    /// The parts by name, for the archive list.
    pub fn names(&self) -> Vec<String> {
        self.parts.iter().map(|p| p.name.clone()).collect()
    }

    pub fn name(&self) -> &str {
        &self.parts[self.chosen].name
    }

    /// The part shown, when there are others to choose from.
    pub fn entry(&self) -> Option<&str> {
        (self.parts.len() > 1).then(|| self.name())
    }

    /// Checksums and hashes in the file the editor knows how to make, as places.
    fn known_sums(&self, areas: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let d = &self.original;
        let mut known: Vec<(usize, usize)> = self.sums.iter().map(|s| (s.at, s.algo.width())).collect();
        for p in &self.parts {
            let packed = &d[p.at..p.at + p.packed];
            let plain = unpack(packed, p.codec).map(|x| x.0).unwrap_or_default();
            for over in [packed, &plain] {
                known.extend(inner_sums(d, areas, over).into_iter().map(|(at, a, _)| (at, a.width())));
            }
            if self.parts.len() > 16 {
                break;
            }
        }
        known
    }

    /// A number in front of or behind the only part that has the look of a checksum the editor
    /// doesn't know: nothing sure enough to refuse edits for, but the player should hear of it.
    fn doubtful(&self) -> bool {
        let d = &self.original;
        if self.locked.is_some() || self.parts.len() > 1 {
            return false;
        }
        let areas = self.plain_areas();
        let known = self.known_sums(&areas);
        areas.iter().any(|&(a, b)| {
            let b = b.min(a + 64);
            (a..b.saturating_sub(3)).step_by(4).any(|at| {
                let w = &d[at..at + 4];
                let random = !w.contains(&0) && !w.contains(&0xFF) && w.iter().filter(|c| (32..127).contains(*c)).count() < 4 && w.iter().any(|c| *c != w[0]);
                random && !known.iter().any(|&(k, n)| at < k + n && k < at + 4)
            })
        })
    }

    /// Whether everything the file keeps about the chosen part can be written to match.
    fn check(&self) -> Option<Locked> {
        let d = &self.original;
        let part = &self.parts[self.chosen];
        let areas = self.plain_areas();
        let known = self.known_sums(&areas);
        let hash = areas.iter().any(|&(a, b)| {
            (a..b.saturating_sub(15)).any(|at| hash_like(&d[at..at + 16]) && !known.iter().any(|&(k, w)| w >= 16 && at < k + w && k < at + 16))
        });
        if hash {
            return Some(Locked::Hash);
        }
        let last = part.at + part.packed == d.len();
        (!last && !self.sized() && !self.padded()).then_some(Locked::Layout)
    }

    /// Whether the header says how long the chosen part is.
    fn sized(&self) -> bool {
        let areas = self.plain_areas();
        !self.fields(self.parts[self.chosen].packed, &[areas[self.chosen]], &mut vec![], &[0, 4]).is_empty()
    }

    /// A save slot of a fixed size: the last part, with no length written anywhere and
    /// nothing but zeros after it. A changed file is padded back to the same size.
    fn padded(&self) -> bool {
        let part = &self.parts[self.chosen];
        let tail = &self.original[part.at + part.packed..];
        self.chosen + 1 == self.parts.len() && tail.len() >= 16 && tail.iter().all(|b| *b == 0) && !self.sized()
    }
}

/// Sixteen bytes with hardly a repeat and no zeros, that aren't text: a hash, a key or a signature.
fn hash_like(w: &[u8]) -> bool {
    let mut seen = [false; 256];
    let distinct = w.iter().filter(|&&b| !std::mem::replace(&mut seen[usize::from(b)], true)).count();
    distinct >= 14 && !w.contains(&0) && w.iter().filter(|b| (32..127).contains(*b)).count() < 13
}

/// Checksums of exactly `over` kept outside the packed streams.
fn inner_sums(d: &[u8], areas: &[(usize, usize)], over: &[u8]) -> Vec<(usize, Algo, bool)> {
    let mut out = vec![];
    for algo in [Algo::Crc32, Algo::Crc32c, Algo::Adler32, Algo::Fnv1a32, Algo::Md5, Algo::Sha1, Algo::Sha256] {
        let orders: &[bool] = if algo.width() == 4 { &[false, true] } else { &[false] };
        for &be in orders {
            let v = algo.bytes(over, be);
            for &(a, b) in areas {
                out.extend(d[a..b].windows(v.len()).enumerate().filter(|(_, w)| *w == v).map(|(i, _)| (a + i, algo, be)));
            }
        }
    }
    out
}

/// The packed parts of `d` and the bytes of one: the part asked for, else the biggest.
pub fn open(d: &[u8], wanted: Option<&str>) -> Option<(Packed, Vec<u8>)> {
    let mut parts: Vec<Part> = vec![];
    let mut from = 0;
    let mut best: Option<(usize, Vec<u8>)> = None;
    while parts.len() < MAX_PARTS {
        let reach = if parts.is_empty() { MAX_HEAD } else { MAX_GAP };
        let Some((at, (codec, plain, packed))) = (from..d.len().min(from + reach)).find_map(|at| Some((at, stream(d, at)?))) else { break };
        let name = name_before(d, from, at).unwrap_or_else(|| (parts.len() + 1).to_string());
        let name = if parts.iter().any(|p| p.name == name) { format!("{name} ({})", parts.len() + 1) } else { name };
        let better = match wanted {
            Some(w) if w == name => true,
            _ => best.as_ref().is_none_or(|(i, b)| Some(parts[*i].name.as_str()) != wanted && plain.len() > b.len()),
        };
        parts.push(Part { at, packed, plain: plain.len(), codec, name });
        if better {
            best = Some((parts.len() - 1, plain));
        }
        from = at + packed;
    }
    let (chosen, plain) = best?;
    // Most of the file has to be these parts: otherwise they are details of something bigger.
    // A fixed-size slot (one byte, then gzip, then zeros) counts by what it uses: an early
    // save fills little of it.
    let used = match &parts[..] {
        [p] if p.at == 1 && d[0] == 2 && p.codec == Codec::Gzip && d[p.at + p.packed..].iter().all(|b| *b == 0) => p.at + p.packed,
        _ => d.len(),
    };
    if parts.iter().map(|p| p.packed).sum::<usize>() * 2 < used {
        return None;
    }
    let mut out = Packed { original: Arc::new(d.to_vec()), parts, chosen, locked: None, doubt: false, sums: sumfind::auto(d) };
    out.locked = out.check();
    out.doubt = out.doubtful();
    Some((out, plain))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(n: u32) -> Vec<u8> {
        (0..n).flat_map(|i| (i / 3).to_le_bytes()).collect()
    }

    fn le(v: usize) -> [u8; 4] {
        (v as u32).to_le_bytes()
    }

    /// magic, file size, unpacked, packed, stream, tail
    fn sample(p: &[u8], tail: &[u8]) -> Vec<u8> {
        let z = pack(p, Codec::Zlib).unwrap();
        let mut d = b"GAME\x01\0\0\0".to_vec();
        for v in [20 + z.len() + tail.len(), p.len(), z.len()] {
            d.extend(le(v));
        }
        d.extend(z);
        d.extend(tail);
        d
    }

    #[test]
    fn sizes_follow_an_edit() {
        for tail in [&b""[..], b"the end of the file"] {
            let old = plain(5000);
            let d = sample(&old, tail);
            let (p, got) = open(&d, None).unwrap();
            assert_eq!((got.as_slice(), p.locked), (&old[..], None));
            assert_eq!(p.close(&old).unwrap(), d, "unchanged");
            let mut new = old.clone();
            new[100..140].copy_from_slice(&[7; 40]);
            new.extend(b"more");
            assert_eq!(p.close(&new).unwrap(), sample(&new, tail));
        }
    }

    #[test]
    fn a_fixed_size_slot_keeps_its_size() {
        let old = plain(5000);
        let mut d = vec![2];
        d.extend(pack(&old, Codec::Gzip).unwrap());
        d.resize(65536, 0);
        let (p, got) = open(&d, None).unwrap();
        assert_eq!((got.as_slice(), p.locked), (&old[..], None));
        let mut new = old.clone();
        new[100..140].copy_from_slice(&[7; 40]);
        let out = p.close(&new).unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(open(&out, None).unwrap().1, new);
    }

    #[test]
    fn named_parts_and_their_positions() {
        let build = |a: &[u8], b: &[u8]| {
            let (za, zb) = (pack(a, Codec::Zlib).unwrap(), pack(b, Codec::Gzip).unwrap());
            let mut one = le(9).to_vec();
            one.extend(b"world.ar\0");
            one.extend(le(a.len()));
            one.extend(le(za.len()));
            one.extend(za);
            let mut two = le(9).to_vec();
            two.extend(b"party.ar\0");
            two.extend(le(b.len()));
            two.extend(le(zb.len()));
            let mut d = b"SAVE".to_vec();
            d.extend(le(8 + one.len() + two.len()));
            d.extend(one);
            d.extend(two);
            d.extend(zb);
            d
        };
        let (a, b) = (plain(3000), plain(900));
        let d = build(&a, &b);
        let (p, got) = open(&d, None).unwrap();
        assert_eq!((p.names(), p.name(), got == a), (vec!["world.ar".to_string(), "party.ar".into()], "world.ar", true));
        let mut a2 = a.clone();
        a2[..64].copy_from_slice(&[9; 64]);
        a2[500..564].copy_from_slice(&[3; 64]);
        assert_eq!(p.close(&a2).unwrap(), build(&a2, &b));
        let (p, got) = open(&d, Some("party.ar")).unwrap();
        assert_eq!((p.name(), got == b), ("party.ar", true));
        assert_eq!(p.close(&a2).unwrap(), build(&a, &a2));
    }

    #[test]
    fn checksums_are_worked_out_again() {
        let build = |p: &[u8]| {
            let z = pack(p, Codec::Zlib).unwrap();
            let mut d = b"HDR0".to_vec();
            d.extend(Algo::Crc32.bytes(p, false));
            d.extend(Algo::Md5.bytes(&z, false));
            d.extend(z);
            d.extend(Algo::Crc32.bytes(&d, false));
            d
        };
        let old = plain(4000);
        let (p, _) = open(&build(&old), None).unwrap();
        // The four bytes after the stream aren't covered by a size, so it stays as it is.
        assert_eq!(p.locked, Some(Locked::Layout));
        let mut p = p;
        p.locked = None;
        let mut new = old.clone();
        new[8..80].copy_from_slice(&[5; 72]);
        assert_eq!(p.close(&new).unwrap(), build(&new));
    }

    #[test]
    fn unknown_hashes_and_layouts_are_not_written() {
        let old = plain(4000);
        let mut d = b"HDR0".to_vec();
        d.extend((0..32u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 21) as u8 | 1));
        d.extend(pack(&old, Codec::Zlib).unwrap());
        let (p, _) = open(&d, None).unwrap();
        assert_eq!(p.locked, Some(Locked::Hash));
        assert_eq!(p.close(&old).unwrap(), d);
        assert!(p.close(&old[4..]).is_err());
        let mut d = b"HDR0".to_vec();
        d.extend(pack(&old, Codec::Zlib).unwrap());
        d.extend(b"and then some");
        assert_eq!(open(&d, None).unwrap().0.locked, Some(Locked::Layout));
    }

    #[test]
    fn a_small_packed_detail_is_not_the_save() {
        let mut d = plain(20_000);
        d.splice(100..100, pack(&plain(50), Codec::Zlib).unwrap());
        assert!(open(&d, None).is_none());
    }
}
