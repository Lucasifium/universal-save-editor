//! Prey (2017) `save.CSF` and `*.level` files: "CRY3SDK", then RC4 (a key of 256 zero bytes,
//! the first 1024 keystream bytes dropped) over zlib chunks ([u32 packed][u32 unpacked][zlib])
//! and a 64-byte XMLCPB header ("0XBP" or "1XBP") whose bytes 4..20 are an MD5 of the chunks and the
//! header with those bytes zeroed. The editor shows the unpacked CryEngine binary XML and
//! packs it again (32 KiB chunks) with a new MD5. Layout from Shere-Khan510's
//! prey-save-editor (MIT).

use md5::{Digest, Md5};
use std::io::Read;
use std::sync::Arc;
use super::zlib::zlib;

const MAGIC: &[u8] = b"CRY3SDK";
const CHUNK: usize = 0x8000;

fn rc4(data: &mut [u8]) {
    let mut s: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut j = 0u8;
    for i in 0..256 {
        j = j.wrapping_add(s[i]);
        s.swap(i, j as usize);
    }
    let (mut i, mut j) = (0u8, 0u8);
    let mut next = || {
        i = i.wrapping_add(1);
        j = j.wrapping_add(s[i as usize]);
        s.swap(i as usize, j as usize);
        s[(s[i as usize].wrapping_add(s[j as usize])) as usize]
    };
    for _ in 0..1024 {
        next();
    }
    for b in data {
        *b ^= next();
    }
}

fn digest(body: &[u8], header: &[u8]) -> [u8; 16] {
    let mut h = Md5::new();
    h.update(body);
    h.update(&header[..4]);
    h.update([0u8; 16]);
    h.update(&header[20..]);
    h.finalize().into()
}

/// The file as it was, what was in it, and its header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    header: Vec<u8>,
    original: Arc<Vec<u8>>,
    file: Arc<Vec<u8>>,
}

/// The unpacked data, when the signature, MD5 and every chunk check out.
pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    if !d.starts_with(MAGIC) || d.len() < MAGIC.len() + 64 {
        return None;
    }
    let mut p = d[MAGIC.len()..].to_vec();
    rc4(&mut p);
    let (body, header) = p.split_at(p.len() - 64);
    if !super::cry_binary::marked(header) || digest(body, header)[..] != header[4..20] {
        return None;
    }
    let mut out = Vec::new();
    let mut at = 0;
    while at < body.len() {
        let c = u32::from_le_bytes(body.get(at..at + 4)?.try_into().ok()?) as usize;
        let u = u32::from_le_bytes(body.get(at + 4..at + 8)?.try_into().ok()?) as usize;
        let before = out.len();
        flate2::read::ZlibDecoder::new(body.get(at + 8..at + 8 + c)?).read_to_end(&mut out).ok()?;
        if out.len() - before != u {
            return None;
        }
        at += 8 + c;
    }
    // The header has the sizes that `cry_binary` needs to read the data.
    if super::cry_binary::fits(header, &out) {
        let at = out.len();
        out.extend_from_slice(header);
        // Saving works the sum out again, so it isn't shown as part of the data.
        out[at + 4..at + 20].fill(0);
    }
    Some((Packed { header: header.to_vec(), original: Arc::new(out.clone()), file: Arc::new(d.to_vec()) }, out))
}

pub fn close(p: &Packed, data: &[u8]) -> Result<Vec<u8>, String> {
    if data == p.original.as_slice() {
        return Ok((*p.file).clone());
    }
    match super::cry_binary::split(data) {
        Some((data, header)) => pack(header, data),
        None if super::cry_binary::split(&p.original).is_some() => Err(super::cry_binary::BROKEN.into()),
        None => pack(&p.header, data),
    }
}

fn pack(header: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    let mut body = Vec::with_capacity(data.len() / 2);
    for blk in data.chunks(CHUNK) {
        let c = zlib(blk, 5);
        body.extend_from_slice(&(c.len() as u32).to_le_bytes());
        body.extend_from_slice(&(blk.len() as u32).to_le_bytes());
        body.extend_from_slice(&c);
    }
    let mut h = header.to_vec();
    let sum = digest(&body, &h);
    h[4..20].copy_from_slice(&sum);
    body.extend_from_slice(&h);
    rc4(&mut body);
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&body);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rc4_drops_the_first_1024_bytes() {
        // RC4 with a 256-byte zero key; keystream bytes 1024.. (checked against a plain loop).
        let mut s: Vec<u8> = (0..=255).collect();
        let mut j = 0usize;
        for i in 0..256 {
            j = (j + s[i] as usize) & 255;
            s.swap(i, j);
        }
        let (mut i, mut j) = (0usize, 0usize);
        let mut ks = Vec::new();
        for _ in 0..1030 {
            i = (i + 1) & 255;
            j = (j + s[i] as usize) & 255;
            s.swap(i, j);
            ks.push(s[(s[i] as usize + s[j] as usize) & 255]);
        }
        let mut z = [0u8; 6];
        rc4(&mut z);
        assert_eq!(&z[..], &ks[1024..]);
    }

    /// Data whose sizes are in the header keeps an edit as it was made, with nothing else moved.
    #[test]
    fn an_edit_reads_back_as_it_was_made() {
        // One node of two bytes, and four empty tables of one offset and one byte.
        let data = vec![0u8; 5 + 5 + 5 + 4 + 2];
        let mut header = vec![0u8; 64];
        header[..4].copy_from_slice(b"1XBP");
        for (i, n) in [1u32, 1, 1, 1, 1, 1, 1, 1, 2, 1].into_iter().enumerate() {
            header[20 + 4 * i..24 + 4 * i].copy_from_slice(&n.to_le_bytes());
        }
        assert!(super::super::cry_binary::fits(&header, &data));
        let raw = pack(&header, &data).unwrap();
        let (packed, mut open_data) = open(&raw).unwrap();
        assert_eq!(open_data.len(), data.len() + 64);
        assert_eq!(close(&packed, &open_data).unwrap(), raw);
        open_data[3] = 9;
        let out = close(&packed, &open_data).unwrap();
        assert_eq!(open(&out).unwrap().1, open_data);
    }

    #[test]
    fn container_round_trip() {
        let data: Vec<u8> = (0..100_000u32).map(|i| (i % 97) as u8).collect();
        let mut header = vec![0u8; 64];
        header[..4].copy_from_slice(b"1XBP");
        header[20..24].copy_from_slice(&7u32.to_le_bytes());
        let raw = pack(&header, &data).unwrap();
        let (packed, back) = open(&raw).unwrap();
        assert_eq!(back, data);
        assert_eq!(&packed.header[20..24], &7u32.to_le_bytes());
        assert_eq!(close(&packed, &data).unwrap(), raw);
        assert_eq!(open(&close(&packed, b"new").unwrap()).unwrap().1, b"new");
        let mut bad = raw.clone();
        bad[40] ^= 1;
        assert!(open(&bad).is_none());
    }
}
