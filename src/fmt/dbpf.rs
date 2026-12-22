//! Maxis DBPF 1.x packages with a 7.1 or 7.2 index (The Sims 2 neighbourhoods and lots).
//!
//! A 96-byte header, the resources, then the index: 24-byte entries (type, group, instance,
//! second instance, offset, size). A 7.1 index, which the base game writes and its three
//! original neighbourhoods come with, has no second instance (20-byte entries). The `DIR`
//! resource (type E86B1EEF) lists which resources are compressed, by the same key and their
//! unpacked size (20 or 16 bytes each); those are a 4-byte packed size followed by
//! QFS/RefPack (`10 FB`, a 3-byte unpacked size, then commands).
//!
//! Only the resources a game screen wants are unpacked into a flat form (`S2FL`, a count, then
//! type, group, instance, second instance, length, body for each). On save the changed ones
//! are stored uncompressed and dropped from `DIR` (the way SimPE writes them), and the index
//! is written again after the data.

pub const DIR_TYPE: u32 = 0xE86B_1EEF;
const HEAD: usize = 96;
const FLAT: &[u8; 4] = b"S2FL";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub key: [u32; 4],
    pub offset: u32,
    pub size: u32,
}

fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}

/// How many numbers a resource's key has in this package's index (`None`: another format).
fn key_words(d: &[u8]) -> Option<usize> {
    if d.len() < HEAD || &d[..4] != b"DBPF" || u32_at(d, 4)? != 1 || u32_at(d, 32)? != 7 {
        return None;
    }
    match u32_at(d, 60)? {
        1 => Some(3),
        2 => Some(4),
        _ => None,
    }
}

/// The key at `at`; the second instance is 0 when the package keeps none.
fn key_at(d: &[u8], at: usize, words: usize) -> Option<[u32; 4]> {
    let mut key = [0; 4];
    for (i, k) in key.iter_mut().take(words).enumerate() {
        *k = u32_at(d, at + 4 * i)?;
    }
    Some(key)
}

pub fn index(d: &[u8]) -> Option<Vec<Entry>> {
    let words = key_words(d)?;
    let stride = 4 * words + 8;
    let (n, off, size) = (u32_at(d, 36)? as usize, u32_at(d, 40)? as usize, u32_at(d, 44)? as usize);
    if size != n.checked_mul(stride)? || off.checked_add(size)? > d.len() {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let b = off + stride * i;
        let e = Entry { key: key_at(d, b, words)?, offset: u32_at(d, b + 4 * words)?, size: u32_at(d, b + 4 * words + 4)? };
        if (e.offset as usize).checked_add(e.size as usize)? > off.max(d.len()) {
            return None;
        }
        out.push(e);
    }
    Some(out)
}

pub fn qfs(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 5 || data[1] != 0xFB {
        return None;
    }
    let big = data[0] & 0x80 != 0;
    let mut p = if big { 6 } else { 5 };
    let size = if big { u32::from_be_bytes(data.get(2..6)?.try_into().ok()?) as usize } else { (data[2] as usize) << 16 | (data[3] as usize) << 8 | data[4] as usize };
    if size > 1 << 28 {
        return None;
    }
    let mut out: Vec<u8> = Vec::with_capacity(size);
    let lit = |out: &mut Vec<u8>, p: &mut usize, n: usize| -> Option<()> {
        out.extend_from_slice(data.get(*p..*p + n)?);
        *p += n;
        Some(())
    };
    while out.len() < size {
        let b0 = *data.get(p)? as usize;
        p += 1;
        let (nlit, off, n);
        if b0 < 0x80 {
            let b1 = *data.get(p)? as usize;
            p += 1;
            nlit = b0 & 3;
            off = ((b0 & 0x60) << 3) + b1 + 1;
            n = ((b0 & 0x1C) >> 2) + 3;
        } else if b0 < 0xC0 {
            let (b1, b2) = (*data.get(p)? as usize, *data.get(p + 1)? as usize);
            p += 2;
            nlit = b1 >> 6;
            off = ((b1 & 0x3F) << 8) + b2 + 1;
            n = (b0 & 0x3F) + 4;
        } else if b0 < 0xE0 {
            let (b1, b2, b3) = (*data.get(p)? as usize, *data.get(p + 1)? as usize, *data.get(p + 2)? as usize);
            p += 3;
            nlit = b0 & 3;
            off = ((b0 & 0x10) << 12) + (b1 << 8) + b2 + 1;
            n = ((b0 & 0x0C) << 6) + b3 + 5;
        } else if b0 < 0xFC {
            lit(&mut out, &mut p, ((b0 & 0x1F) << 2) + 4)?;
            continue;
        } else {
            lit(&mut out, &mut p, b0 & 3)?;
            break;
        }
        lit(&mut out, &mut p, nlit)?;
        if off > out.len() {
            return None;
        }
        for _ in 0..n {
            out.push(out[out.len() - off]);
        }
    }
    (out.len() >= size).then(|| {
        out.truncate(size);
        out
    })
}

/// The `DIR` entries: the keys of the compressed resources.
fn dir_keys(d: &[u8], idx: &[Entry]) -> Vec<[u32; 4]> {
    let Some(e) = idx.iter().find(|e| e.key[0] == DIR_TYPE) else { return vec![] };
    let b = &d[e.offset as usize..(e.offset + e.size) as usize];
    let Some(words) = key_words(d) else { return vec![] };
    b.chunks_exact(4 * words + 4).filter_map(|c| key_at(c, 0, words)).collect()
}

pub fn resource(d: &[u8], e: &Entry, compressed: bool) -> Option<Vec<u8>> {
    let raw = d.get(e.offset as usize..(e.offset + e.size) as usize)?;
    if compressed {
        qfs(raw.get(4..)?)
    } else {
        Some(raw.to_vec())
    }
}

/// Unpacks the resources `want` accepts into the flat form.
pub fn flatten(d: &[u8], want: impl Fn(&[u32; 4]) -> Option<usize>) -> Option<Vec<u8>> {
    let idx = index(d)?;
    let comp: std::collections::HashSet<[u32; 4]> = dir_keys(d, &idx).into_iter().collect();
    let mut out = FLAT.to_vec();
    let mut n = 0u32;
    out.extend(0u32.to_le_bytes());
    for e in &idx {
        let Some(cap) = want(&e.key) else { continue };
        let Some(mut body) = resource(d, e, comp.contains(&e.key)) else { return None };
        body.truncate(cap);
        for v in e.key {
            out.extend(v.to_le_bytes());
        }
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
        n += 1;
    }
    out[4..8].copy_from_slice(&n.to_le_bytes());
    Some(out)
}

pub struct Flat<'a> {
    pub key: [u32; 4],
    pub body: &'a [u8],
    pub at: usize,
}

pub fn flat_entries(f: &[u8]) -> Option<Vec<Flat<'_>>> {
    if f.get(..4)? != FLAT {
        return None;
    }
    let n = u32_at(f, 4)? as usize;
    let mut at = 8;
    let mut out = vec![];
    for _ in 0..n {
        let key = [u32_at(f, at)?, u32_at(f, at + 4)?, u32_at(f, at + 8)?, u32_at(f, at + 12)?];
        let len = u32_at(f, at + 16)? as usize;
        let body = f.get(at + 20..at + 20 + len)?;
        out.push(Flat { key, body, at: at + 20 });
        at += 20 + len;
    }
    (at == f.len()).then_some(out)
}

/// Writes the package again: `flat` (same resources as `flatten` gave, same lengths) replaces
/// the originals that differ.
pub fn rebuild(original: &[u8], flat: &[u8], editable: impl Fn(&[u32; 4]) -> bool) -> Result<Vec<u8>, String> {
    let idx = index(original).ok_or("the package changed")?;
    let old = flat_entries(flat).ok_or("the package data is damaged")?;
    let comp: std::collections::HashSet<[u32; 4]> = dir_keys(original, &idx).into_iter().collect();
    let mut changed: std::collections::HashMap<[u32; 4], &[u8]> = Default::default();
    let mut seen: std::collections::HashMap<[u32; 4], usize> = Default::default();
    for f in &old {
        if !editable(&f.key) {
            continue;
        }
        // Two resources can share a key: pair them up in order.
        let nth = seen.entry(f.key).or_default();
        let e = idx.iter().filter(|e| e.key == f.key).nth(*nth).ok_or("a resource is missing")?;
        *nth += 1;
        let cur = resource(original, e, comp.contains(&f.key)).ok_or("a resource can't be read")?;
        if cur.len() != f.body.len() {
            return Err("this save's resources can't change size".into());
        }
        if cur != f.body {
            if idx.iter().filter(|e| e.key == f.key).count() > 1 {
                return Err("two resources in this package have the same key".into());
            }
            changed.insert(f.key, f.body);
        }
    }
    if changed.is_empty() {
        return Ok(original.to_vec());
    }
    let words = key_words(original).ok_or("the package changed")?;
    let mut out = original[..HEAD].to_vec();
    let mut entries: Vec<([u32; 4], u32, u32)> = vec![];
    let dir_new: Vec<u8> = {
        // A package without packed resources can do without a directory.
        let dir = idx.iter().find(|e| e.key[0] == DIR_TYPE).map_or(&[][..], |e| &original[e.offset as usize..(e.offset + e.size) as usize]);
        dir
            .chunks_exact(4 * words + 4)
            .filter(|c| key_at(c, 0, words).is_none_or(|k| !changed.contains_key(&k)))
            .flatten()
            .copied()
            .collect()
    };
    for e in &idx {
        let bytes: &[u8] = if e.key[0] == DIR_TYPE {
            &dir_new
        } else if let Some(b) = changed.get(&e.key) {
            b
        } else {
            &original[e.offset as usize..(e.offset + e.size) as usize]
        };
        entries.push((e.key, out.len() as u32, bytes.len() as u32));
        out.extend_from_slice(bytes);
    }
    let at = out.len() as u32;
    for (k, off, size) in &entries {
        for v in &k[..words] {
            out.extend(v.to_le_bytes());
        }
        out.extend(off.to_le_bytes());
        out.extend(size.to_le_bytes());
    }
    out[40..44].copy_from_slice(&at.to_le_bytes());
    out[44..48].copy_from_slice(&((entries.len() * (4 * words + 8)) as u32).to_le_bytes());
    out[48..60].fill(0);
    Ok(out)
}
