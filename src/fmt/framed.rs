//! Text saves inside a small frame of the game's own. Each frame is opened as plain JSON or XML
//! and written back around the edited text.
//!
//! - while True: learn(): an MD5 of the rest, then one LZF stream that holds up to three
//!   JSON documents with byte 3 between them: a header, the player (opened) and the quests.
//! - 10tons games (DYSMANTLE): `10tc`, the unpacked and the packed size, a zlib stream of a
//!   `10TONS_CONTAINER`; its first segment is the XML with the player's progress.
//! - Crimsonland: XML with every byte shifted behind a `10TONS_SECRET` header (see `tentons`).
//! - Void Bastards: XML filled up with NUL bytes to a fixed file size.
//! - TerraTech: several JSON documents, one to a line, opened as one JSON array.
//! - Farm Together: JSON whose keys have no quotes.
//! - Bus Simulator 18: an Unreal property list with its CRC-32 at the end.
//! - Punch Club 2: XOR with a key text over a tree of values (see `gk`).

use super::wasteland3::{lzf_compress, lzf_inflate};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use md5::{Digest, Md5};
use std::io::{Read, Write};
use std::sync::Arc;

const MAX_SIZE: usize = 1 << 28;
const PC2_KEY: &[u8] = b"pc2_xor_encrypt_key";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frame {
    /// The unpacked bytes in front of the player's JSON and after it.
    LearnTrue(Arc<(Vec<u8>, Vec<u8>)>),
    /// The container's bytes in front of the XML's length field and after the XML.
    TenTons(Arc<(Vec<u8>, Vec<u8>)>),
    TenTonsSecret,
    /// The file size.
    PaddedXml(usize),
    /// Whether the last line ends in a line break.
    JsonLines { newline_at_end: bool },
    BareKeys,
    PunchClub2,
    /// The CRC-32 of everything before it, at the end.
    CrcAtEnd,
}

impl Frame {
    pub fn label(&self) -> &'static str {
        match self {
            Frame::LearnTrue(_) => "while True: learn() save (LZF, MD5)",
            Frame::TenTons(_) => "10tons save container (zlib)",
            Frame::TenTonsSecret => "10tons save encoding",
            Frame::PaddedXml(_) => "XML padded to a fixed size",
            Frame::JsonLines { .. } => "One JSON document per line",
            Frame::BareKeys => "JSON with unquoted keys",
            Frame::PunchClub2 => "Punch Club 2 save encryption (XOR)",
            Frame::CrcAtEnd => "CRC-32 at the end (written again)",
        }
    }
}

pub fn open(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    match d {
        [b'1', b'0', b't', b'c', ..] => ten_tons(d),
        [b'1', b'0', b'T', b'O', ..] => Some((Frame::TenTonsSecret, super::tentons::open(d)?)),
        // One or two closing NULs are a terminator, not a block of a fixed size.
        [b'<', b'?', b'x', b'm', b'l', ..] if d.ends_with(&[0; 16]) => {
            let end = text_end(d);
            Some((Frame::PaddedXml(d.len()), d[..end].to_vec()))
        }
        [1, 0, 0, 0, 5, 0, 0, 0, b'G', b'u', b'i', b'd', 0, ..] => {
            let (body, crc) = d.split_last_chunk::<4>()?;
            (crc32(body) == *crc).then(|| (Frame::CrcAtEnd, body.to_vec()))
        }
        [b'{', ..] => json_lines(d).or_else(|| bare_keys(d)),
        _ if d.len() > PC2_KEY.len() * 4 && d[4..16] == PC2_KEY[4..16] => {
            let plain = xor(d);
            super::gk::looks(&plain).then_some((Frame::PunchClub2, plain))
        }
        _ => learn_true(d),
    }
}

pub fn pack(f: &Frame, d: &[u8]) -> Result<Vec<u8>, String> {
    match f {
        Frame::LearnTrue(parts) => {
            let packed = lzf_compress(&[&parts.0, d, &parts.1].concat());
            Ok([&Md5::digest(&packed)[..], &packed].concat())
        }
        Frame::TenTons(parts) => {
            let (before, after) = &**parts;
            let n = u32::try_from(d.len()).map_err(|_| "The save is too big")?;
            let mut c = before[..before.len() - 8].to_vec();
            c.extend((n + 4).to_le_bytes());
            c.extend_from_slice(XML_TAG);
            c.extend(n.to_le_bytes());
            c.extend_from_slice(d);
            c.extend_from_slice(after);
            let mut z = ZlibEncoder::new(Vec::new(), Compression::best());
            z.write_all(&c).map_err(|e| e.to_string())?;
            let z = z.finish().map_err(|e| e.to_string())?;
            let mut out = b"10tc".to_vec();
            out.extend((c.len() as u32).to_le_bytes());
            out.extend((z.len() as u32).to_le_bytes());
            out.extend(z);
            Ok(out)
        }
        Frame::TenTonsSecret => super::tentons::pack(d),
        Frame::PaddedXml(size) => pad(d.to_vec(), *size),
        Frame::JsonLines { newline_at_end } => {
            let mut out = Vec::with_capacity(d.len());
            for (i, e) in elements(d)?.into_iter().enumerate() {
                if i > 0 {
                    out.extend_from_slice(b"\r\n");
                }
                one_line(e, &mut out);
            }
            if *newline_at_end {
                out.extend_from_slice(b"\r\n");
            }
            Ok(out)
        }
        Frame::BareKeys => Ok(drop_key_quotes(d)),
        Frame::PunchClub2 => Ok(xor(d)),
        Frame::CrcAtEnd => Ok([d, &crc32(d)].concat()),
    }
}

fn crc32(d: &[u8]) -> [u8; 4] {
    let mut c = flate2::Crc::new();
    c.update(d);
    c.sum().to_le_bytes()
}

fn xor(d: &[u8]) -> Vec<u8> {
    d.iter().zip(PC2_KEY.iter().cycle()).map(|(a, b)| a ^ b).collect()
}

fn text_end(d: &[u8]) -> usize {
    d.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1)
}

fn pad(mut d: Vec<u8>, size: usize) -> Result<Vec<u8>, String> {
    if d.len() > size {
        return Err(format!("The save no longer fits: the game's file holds {size} bytes and this needs {}", d.len()));
    }
    d.resize(size, 0);
    Ok(d)
}

fn learn_true(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    // An LZF stream starts with a run of plain bytes, and the text starts with `{"`.
    if d.len() < 24 || d[16] >= 32 || d[17..19] != *b"{\"" || Md5::digest(&d[16..])[..] != d[..16] {
        return None;
    }
    let plain = lzf_inflate(&d[16..], MAX_SIZE).ok()?;
    // Byte 3 cannot be inside a JSON text, so it always parts two documents.
    let mut start = 0;
    for doc in plain.split(|b| *b == 3) {
        if super::find_bytes(doc, b"\"Money\":").is_some() && super::find_bytes(doc, b"\"ActionPoints\":").is_some() {
            let (before, after) = (plain[..start].to_vec(), plain[start + doc.len()..].to_vec());
            return Some((Frame::LearnTrue(Arc::new((before, after))), doc.to_vec()));
        }
        start += doc.len() + 1;
    }
    None
}

const XML_TAG: &[u8] = b"xml\0";

fn ten_tons(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    let at = |d: &[u8], i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize);
    let raw = at(d, 4)?;
    if at(d, 8)? != d.len() - 12 || raw > MAX_SIZE {
        return None;
    }
    let mut c = Vec::with_capacity(raw.min(1 << 24));
    ZlibDecoder::new(&d[12..]).take(raw as u64 + 1).read_to_end(&mut c).ok()?;
    if c.len() != raw || !c.starts_with(b"10TONS_CONTAINER\0") {
        return None;
    }
    // The XML is the first segment: "SEGMENT", its size, "xml", the text's size, the text.
    let seg = c[..c.len().min(256)].windows(8).position(|w| w == b"SEGMENT\0")?;
    let text = seg + 20;
    let n = at(&c, seg + 16)?;
    if c.get(seg + 12..seg + 16)? != XML_TAG || at(&c, seg + 8)? != n.checked_add(4)? || !c.get(text.checked_add(n)?..)?.starts_with(b"SEGMENT_END\0") {
        return None;
    }
    let xml = c[text..text + n].to_vec();
    Some((Frame::TenTons(Arc::new((c[..seg + 16].to_vec(), c[text + n..].to_vec()))), xml))
}

/// Two or more JSON documents, one to a CRLF line.
fn json_lines(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    let first = d.windows(2).position(|w| w == b"\r\n")?;
    if d.get(first.wrapping_sub(1)) != Some(&b'}') || !matches!(d.get(first + 2), Some(b'{' | b'[')) {
        return None;
    }
    let newline_at_end = d.ends_with(b"\r\n");
    let body = std::str::from_utf8(d.strip_suffix(b"\r\n").unwrap_or(d)).ok()?;
    let mut out = String::with_capacity(d.len() + 2);
    for (i, line) in body.split("\r\n").enumerate() {
        out.push_str(if i == 0 { "[" } else { ",\n" });
        serde_json::from_str::<serde::de::IgnoredAny>(line).ok()?;
        out.push_str(line);
    }
    out.push(']');
    let frame = Frame::JsonLines { newline_at_end };
    (pack(&frame, out.as_bytes()).ok()? == d).then(|| (frame, out.into_bytes()))
}

/// The end of the JSON string that starts at `i`.
fn string_end(d: &[u8], mut i: usize) -> usize {
    i += 1;
    while i < d.len() && d[i] != b'"' {
        i += 1 + usize::from(d[i] == b'\\');
    }
    (i + 1).min(d.len())
}

/// The elements of a JSON array, as written.
fn elements(d: &[u8]) -> Result<Vec<&[u8]>, String> {
    let d = d.trim_ascii();
    let body = d.strip_prefix(b"[").and_then(|d| d.strip_suffix(b"]")).ok_or("The save must stay a list of documents")?;
    let (mut out, mut depth, mut start, mut i) = (vec![], 0usize, 0, 0);
    while i < body.len() {
        match body[i] {
            b'"' => {
                i = string_end(body, i);
                continue;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(body[start..i].trim_ascii());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(body[start..].trim_ascii());
    Ok(out)
}

/// Copies a JSON document without line breaks and the indent after them.
fn one_line(e: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    while i < e.len() {
        match e[i] {
            b'"' => {
                let end = string_end(e, i);
                out.extend_from_slice(&e[i..end]);
                i = end;
            }
            b'\r' | b'\n' => {
                while i < e.len() && e[i].is_ascii_whitespace() {
                    i += 1;
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
}

fn key_len(d: &[u8]) -> usize {
    match d.first() {
        Some(c) if c.is_ascii_alphabetic() || *c == b'_' => d.iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count(),
        _ => 0,
    }
}

/// JSON whose keys are plain words without quotes: they get quotes while editing.
fn bare_keys(d: &[u8]) -> Option<(Frame, Vec<u8>)> {
    if d.get(1 + key_len(&d[1..])) != Some(&b':') {
        return None;
    }
    let mut out = Vec::with_capacity(d.len() + d.len() / 4);
    let mut i = 0;
    while i < d.len() {
        if d[i] == b'"' {
            let end = string_end(d, i);
            out.extend_from_slice(&d[i..end]);
            i = end;
            continue;
        }
        out.push(d[i]);
        i += 1;
        if matches!(d[i - 1], b'{' | b',') {
            let n = key_len(&d[i..]);
            if n > 0 && d.get(i + n) == Some(&b':') {
                out.push(b'"');
                out.extend_from_slice(&d[i..i + n]);
                out.push(b'"');
                i += n;
            }
        }
    }
    // A file with both kinds of keys could not be written back as it was.
    (serde_json::from_slice::<serde::de::IgnoredAny>(&out).is_ok() && drop_key_quotes(&out) == d).then_some((Frame::BareKeys, out))
}

fn drop_key_quotes(d: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(d.len());
    let mut i = 0;
    while i < d.len() {
        if d[i] == b'"' {
            let end = string_end(d, i);
            let word = d.get(i + 1..end - 1).unwrap_or_default();
            let key = d.get(end) == Some(&b':') && !word.is_empty() && key_len(word) == word.len();
            out.extend_from_slice(if key { word } else { &d[i..end] });
            i = end;
        } else {
            out.push(d[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(d: &[u8]) -> (Frame, Vec<u8>) {
        let (f, inner) = open(d).expect("opens");
        let back = pack(&f, &inner).unwrap();
        assert_eq!(open(&back), Some((f.clone(), inner.clone())), "{}", f.label());
        (f, inner)
    }

    #[test]
    fn learn_true_keeps_its_header_and_sum() {
        let plain = b"{\"m\":\"WTL!\"}\x03{\"Money\":50,\"ActionPoints\":6}\x03{\"Quests\":{}}";
        let packed = lzf_compress(plain);
        let file = [&Md5::digest(&packed)[..], &packed].concat();
        let (f, inner) = round(&file);
        assert_eq!(inner, b"{\"Money\":50,\"ActionPoints\":6}");
        assert_eq!(pack(&f, &inner).unwrap(), file);
        let mut bad = file;
        *bad.last_mut().unwrap() ^= 1;
        assert!(open(&bad).is_none());
    }

    #[test]
    fn ten_tons_container_follows_a_longer_text() {
        let xml = b"<?xml version=\"1.0\"?><root/>";
        let mut c = b"10TONS_CONTAINER\0VERSION\0\x01\0\0\0FILE_SIZE\0\0\0\0\0SEGMENT\0".to_vec();
        c.extend((xml.len() as u32 + 4).to_le_bytes());
        c.extend_from_slice(b"xml\0");
        c.extend((xml.len() as u32).to_le_bytes());
        c.extend_from_slice(xml);
        c.extend_from_slice(b"SEGMENT_END\0CONTAINER_END\0");
        let mut z = ZlibEncoder::new(Vec::new(), Compression::best());
        z.write_all(&c).unwrap();
        let z = z.finish().unwrap();
        let mut file = b"10tc".to_vec();
        file.extend((c.len() as u32).to_le_bytes());
        file.extend((z.len() as u32).to_le_bytes());
        file.extend(z);
        let (f, inner) = round(&file);
        assert_eq!(inner, xml);
        assert_eq!(pack(&f, &inner).unwrap(), file);
        let longer = b"<?xml version=\"1.0\"?><root><a/></root>";
        assert_eq!(open(&pack(&f, longer).unwrap()).unwrap().1, longer);
    }

    #[test]
    fn a_padded_file_keeps_its_size() {
        let mut xml = b"<?xml version=\"1.0\"?><a>1</a>".to_vec();
        xml.resize(64, 0);
        let (f, inner) = round(&xml);
        assert_eq!(pack(&f, &inner).unwrap(), xml);
        assert_eq!(pack(&f, b"<?xml version=\"1.0\"?><a>12</a>").unwrap().len(), 64);
        assert!(pack(&f, &[b'x'; 65]).is_err());
    }

    #[test]
    fn a_sum_at_the_end_is_written_again() {
        let list = [&[1u8, 0, 0, 0, 5, 0, 0, 0][..], b"Guid\0", &[7; 40]].concat();
        let file = [&list[..], &crc32(&list)].concat();
        let (f, inner) = round(&file);
        assert_eq!(inner, list);
        assert_eq!(pack(&f, &inner).unwrap(), file);
        let mut bad = file;
        bad[20] ^= 1;
        assert!(open(&bad).is_none());
    }

    #[test]
    fn json_lines_become_a_list() {
        let file = b"{\"a\":\"x, ]\\\"\"}\r\n[-2, 3]\r\n{\"b\":[1,2]}\r\n";
        let (f, inner) = round(file);
        assert_eq!(pack(&f, &inner).unwrap(), file);
        let v: serde_json::Value = serde_json::from_slice(&inner).unwrap();
        assert_eq!(v[2]["b"][1], 2);
        assert_eq!(pack(&f, &serde_json::to_vec_pretty(&v).unwrap()).unwrap().iter().filter(|b| **b == b'\n').count(), 3);
        assert!(open(b"{\"a\":1,\r\n\"b\":2}").is_none());
    }

    #[test]
    fn bare_keys_lose_their_quotes_again() {
        let file = b"{Version:177,Money:{Coins:5},Lines:[{Id:\"a:{b,c:\"}],Off:\"false\"}";
        let (f, inner) = round(file);
        assert_eq!(pack(&f, &inner).unwrap(), file);
        assert!(open(b"{Version:1,\"Other\":2}").is_none());
    }
}
