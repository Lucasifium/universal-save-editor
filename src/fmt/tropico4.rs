//! Tropico 4 saves: `ZLIB`, the unpacked size, the block size (64 KB) and a list of block
//! offsets, then one zlib stream per block. Inside is an archive with the game's own objects, a
//! dump of its script state, the text shown in the load menu (`LoadData`) and a picture. In the
//! script dump every text and number is an object with an id, and later uses are references to
//! that id. The treasury is the number stored under the key `money` that agrees with the load
//! menu. The Swiss bank account follows in the same table, and can be changed when it has a
//! number of its own. Both are 32-bit whole numbers, so only the blocks they are in are packed
//! again. The layout was worked out from public saves.

use super::find_bytes;
use crate::tree::{Backend, TreeDoc};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::Arc;

pub const KIND: &str = "Tropico 4 save";
pub(super) const BLOCK: usize = 0x1_0000;
const MAX_INNER: usize = 400 << 20;
pub(super) const MOST: i64 = 999_999_999;

pub(super) fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// Where each packed block starts, and the end of the file.
pub(super) fn blocks(d: &[u8]) -> Option<Vec<usize>> {
    let first = u32_at(d, 12)? as usize;
    let size = u32_at(d, 4)? as usize;
    if !d.starts_with(b"ZLIB") || u32_at(d, 8)? as usize != BLOCK || size > MAX_INNER {
        return None;
    }
    if first != 12 + 4 * size.div_ceil(BLOCK) || first > d.len() || size == 0 {
        return None;
    }
    let mut out: Vec<usize> = d[12..first].chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).collect();
    out.push(d.len());
    out.windows(2).all(|w| w[0] < w[1]).then_some(out)
}

fn unpack(packed: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(BLOCK);
    ZlibDecoder::new(packed).take(BLOCK as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() <= BLOCK).then_some(out)
}

pub(super) fn unpack_all(d: &[u8]) -> Option<Vec<u8>> {
    let at = blocks(d)?;
    let mut out = Vec::with_capacity(u32_at(d, 4)? as usize);
    for w in at.windows(2) {
        // Every block but the last one is full.
        if out.len() % BLOCK != 0 {
            return None;
        }
        out.extend(unpack(&d[w[0]..w[1]])?);
    }
    (out.len() == u32_at(d, 4)? as usize).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    blocks(d).is_some_and(|at| unpack(&d[at[0]..at[1]]).is_some_and(|b| b.starts_with(b"BPUL")))
}

/// Where the treasury line starts in the load menu text. The name of the save may hold the same word.
fn line(text: &[u8]) -> Option<usize> {
    (1..text.len()).find(|i| {
        let rest = &text[*i..];
        matches!(text[i - 1], b'\n' | b'\t' | b'{') && (rest.starts_with(b"treasury = \"") || rest.starts_with(b"treasury=\""))
    })
}

/// The text of the load menu up to the end of the treasury line, and the treasury in it.
fn menu(d: &[u8]) -> Option<(usize, usize, i64)> {
    let mut from = 0;
    loop {
        let start = from + find_bytes(&d[from..], b"LoadData = {")?;
        let text = &d[start..d.len().min(start + 4096)];
        if let Some(k) = line(text) {
            let open = k + text[k..].iter().position(|c| *c == b'"')?;
            let len = text[open + 1..].iter().position(|c| *c == b'"')?;
            let n = std::str::from_utf8(&text[open + 1..open + 1 + len]).ok()?.parse().ok()?;
            // The spaces a shorter number left behind can be used again.
            let end = open + len + 2;
            let spaces = text[end..].iter().take_while(|c| **c == b' ').count();
            return Some((start, start + end + spaces, n));
        }
        from = start + 1;
    }
}

/// The same text with another treasury, in exactly `text.len()` bytes: the spaces around the
/// equals signs make room for a longer number, and spaces after a shorter one fill it up.
fn new_menu(text: &[u8], n: i64) -> Option<Vec<u8>> {
    let cut = line(text)?;
    let room = text.len();
    let build = |tight: bool| {
        let mut out = vec![];
        for line in text[..cut].split_inclusive(|c| *c == b'\n') {
            let key = line.iter().position(|c| !(c.is_ascii_alphanumeric() || matches!(c, b'_' | b'\t'))).unwrap_or(0);
            if tight && line[key..].starts_with(b" = \"") {
                out.extend_from_slice(&line[..key]);
                out.push(b'=');
                out.extend_from_slice(&line[key + 3..]);
            } else {
                out.extend_from_slice(line);
            }
        }
        out.extend_from_slice(if tight { b"treasury=\"" } else { b"treasury = \"" });
        out.extend_from_slice(n.to_string().as_bytes());
        out.push(b'"');
        out
    };
    let mut out = Some(build(false)).filter(|o| o.len() <= room).unwrap_or_else(|| build(true));
    if out.len() > room {
        return None;
    }
    out.resize(room, b' ');
    Some(out)
}

/// The id of the text object `key`.
pub(super) fn text_ids(d: &[u8], key: &str) -> Vec<[u8; 4]> {
    let mark = [&4u32.to_le_bytes()[..], &(key.len() as u32).to_le_bytes(), key.as_bytes()].concat();
    let mut out = vec![];
    let mut from = 0;
    while let Some(i) = find_bytes(&d[from..], &mark) {
        let at = from + i;
        if at >= 8 && d[at - 8..at - 4] == [1, 0, 0, 0] {
            out.push([d[at - 4], d[at - 3], d[at - 2], d[at - 1]]);
        }
        from = at + 1;
    }
    out
}

/// Numbers of their own stored under `key` between two places: where the value is.
pub(super) fn numbers(d: &[u8], key: &str, from: usize, to: usize) -> Vec<usize> {
    let ids = text_ids(d, key);
    // A save keeps each text once.
    if ids.len() > 64 {
        return vec![];
    }
    let mut marks: Vec<Vec<u8>> = ids.iter().map(|id| [&[0; 4][..], id, &[1, 0, 0, 0]].concat()).collect();
    marks.push([&(key.len() as u32).to_le_bytes()[..], key.as_bytes(), &[1, 0, 0, 0]].concat());
    let mut out = vec![];
    for m in marks {
        let mut p = from;
        while let Some(i) = find_bytes(&d[p..to], &m) {
            let at = p + i + m.len();
            // A new object: its id, the type (3, a number) and the number.
            if u32_at(d, at + 4) == Some(3) && at + 12 <= d.len() {
                out.push(at + 8);
            }
            p += i + 1;
        }
    }
    out
}

/// `file` with `data` in place of `before`: only the blocks that differ are packed again.
pub(super) fn repack(file: &[u8], before: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    let at = blocks(file).ok_or("not a packed save")?;
    let mut out = file[..at[0]].to_vec();
    for (i, w) in at.windows(2).enumerate() {
        let here = i * BLOCK..((i + 1) * BLOCK).min(data.len());
        let start = u32::try_from(out.len()).map_err(|e| e.to_string())?;
        out[12 + 4 * i..16 + 4 * i].copy_from_slice(&start.to_le_bytes());
        if data[here.clone()] == before[here.clone()] {
            out.extend_from_slice(&file[w[0]..w[1]]);
        } else {
            let mut z = ZlibEncoder::new(out, Compression::default());
            z.write_all(&data[here]).map_err(|e| e.to_string())?;
            out = z.finish().map_err(|e| e.to_string())?;
        }
    }
    Ok(out)
}

#[derive(Clone, Debug)]
struct Tropico {
    file: Arc<Vec<u8>>,
    data: Arc<Vec<u8>>,
    /// Where each number is; the treasury comes first.
    at: Vec<usize>,
}

impl Backend for Tropico {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok((*self.file).clone());
        }
        let mut data = (*self.data).clone();
        for (i, v) in changes {
            let n = v.as_i64().and_then(|n| i32::try_from(n).ok()).ok_or("expected a whole number")?;
            data[self.at[*i]..self.at[*i] + 4].copy_from_slice(&n.to_le_bytes());
            if *i == 0 {
                let (a, b, _) = menu(&self.data).ok_or("the load menu text is missing")?;
                let text = new_menu(&self.data[a..b], n.into()).ok_or("this number is too long for the load menu text")?;
                data[a..b].copy_from_slice(&text);
            }
        }
        repack(&self.file, &self.data, &data)
    }

    fn check(&self, _leaf: usize, v: &Value) -> Result<(), String> {
        match v.as_i64() {
            Some(n) if (0..=MOST).contains(&n) => Ok(()),
            _ => Err(format!("must be a whole number between 0 and {MOST}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let data = unpack_all(d).ok_or("not a Tropico 4 save")?;
    let (_, _, treasury) = menu(&data).ok_or("the load menu text is missing")?;
    let read = |at: usize| u32_at(&data, at).map(|n| i64::from(n as i32));
    let here: Vec<usize> = numbers(&data, "money", 0, data.len()).into_iter().filter(|at| read(*at) == Some(treasury)).collect();
    let [money] = here[..] else { return Err("the treasury was not found".into()) };
    let mut at = vec![money];
    let mut view = Map::new();
    let mut editable = HashMap::new();
    view.insert("Treasury".into(), treasury.into());
    editable.insert("/Treasury".to_string(), 0);
    // The account comes a little further on in the same table.
    let end = data.len().min(money + 0x1000);
    if let [swiss] = numbers(&data, "swiss_account", money, end)[..] {
        if let Some(n) = read(swiss).filter(|n| (0..=MOST).contains(n)) {
            view.insert("Swiss bank account".into(), n.into());
            editable.insert("/Swiss bank account".to_string(), at.len());
            at.push(swiss);
        }
    }
    let backend = Tropico { file: Arc::new(d.to_vec()), data: Arc::new(data), at };
    Ok(TreeDoc::new(Value::Object(view), editable, KIND, Box::new(backend)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub fn text(id: u32, s: &str) -> Vec<u8> {
        [&1u32.to_le_bytes()[..], &id.to_le_bytes(), &4u32.to_le_bytes(), &(s.len() as u32).to_le_bytes(), s.as_bytes()].concat()
    }

    pub fn number(id: u32, n: i32) -> Vec<u8> {
        [&1u32.to_le_bytes()[..], &id.to_le_bytes(), &3u32.to_le_bytes(), &n.to_le_bytes()].concat()
    }

    fn inner() -> Vec<u8> {
        let again = |id: u32| [&0u32.to_le_bytes()[..], &id.to_le_bytes()].concat();
        let mut d = b"BPUL".to_vec();
        d.resize(BLOCK - 40, 7);
        // Another table with money of its own, then the one that counts.
        d.extend([text(9, "money"), number(10, 55), vec![0; 90], again(9), number(11, 4200), text(12, "swiss_account"), number(13, 77)].concat());
        d.resize(2 * BLOCK, 0);
        d.extend(b"LoadData = {name = \"A = B, my treasury\",\nmap = \"Maps/One/\",\nera = \"Now\",\ntreasury = \"4200\",\n}");
        d.resize(2 * BLOCK + 500, 1);
        d
    }

    pub fn pack(d: &[u8]) -> Vec<u8> {
        let parts: Vec<Vec<u8>> = d
            .chunks(BLOCK)
            .map(|b| {
                let mut z = ZlibEncoder::new(vec![], Compression::default());
                z.write_all(b).unwrap();
                z.finish().unwrap()
            })
            .collect();
        let mut out = [&b"ZLIB"[..], &(d.len() as u32).to_le_bytes(), &(BLOCK as u32).to_le_bytes()].concat();
        let mut at = 12 + 4 * parts.len();
        for p in &parts {
            out.extend((at as u32).to_le_bytes());
            at += p.len();
        }
        out.extend(parts.concat());
        out
    }

    #[test]
    fn the_treasury_and_the_menu_change_together() {
        let d = pack(&inner());
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Treasury"], 4200);
        assert_eq!(doc.view["Swiss bank account"], 77);
        assert!(doc.set("/Treasury", (MOST + 1).into()).is_err());
        let mut first = doc;
        for n in [999_999_999, 5, 999_999_998, 123_456] {
            let mut doc = parse(&first.to_bytes().unwrap()).unwrap();
            doc.set("/Treasury", n.into()).unwrap();
            doc.set("/Swiss bank account", 900.into()).unwrap();
            let again = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(again.view["Treasury"], n);
            assert_eq!(again.view["Swiss bank account"], 900);
            let data = unpack_all(&again.to_bytes().unwrap()).unwrap();
            assert_eq!(data.len(), inner().len());
            assert!(find_bytes(&data, b"\"A = B, my treasury\"").is_some());
            first = again;
        }
    }

    #[test]
    fn other_files_are_not_taken() {
        let d = pack(&inner());
        assert!(!looks(&d[..200]));
        assert!(!looks(b"ZLIB"));
        assert!(parse(&d[..d.len() - 30]).is_err());
        let mut other = inner();
        other[..4].copy_from_slice(b"ELSE");
        assert!(!looks(&pack(&other)));
    }
}
