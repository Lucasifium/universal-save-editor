//! Homeworld: Deserts of Kharak (`.sbsave`, `.sbfleet`) and Rise of Industry (`.sav`): the
//! stream lz4-net writes. A row of
//! chunks, each with three numbers of seven bits a byte (flags, the size unpacked and, for a
//! packed chunk, the size packed) and its bytes: one LZ4 block, or the plain text where packing
//! gained nothing. Homeworld writes JSON text and Rise of Industry its objects, both in chunks
//! of 1 MiB.

use std::sync::Arc;

const CHUNK: usize = 1 << 20;
const PACKED: usize = 1;
/// lz4-net's mark for its slower, tighter packing. The blocks read the same.
const TIGHT: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    file: Arc<Vec<u8>>,
    original: Arc<Vec<u8>>,
    /// Where each chunk ends: in the file and in the text.
    ends: Vec<(usize, usize)>,
}

fn number(d: &[u8], at: &mut usize) -> Option<usize> {
    let mut n = 0;
    for shift in (0..35).step_by(7) {
        let b = *d.get(*at)?;
        *at += 1;
        n |= ((b & 0x7f) as usize) << shift;
        if b < 0x80 {
            return Some(n);
        }
    }
    None
}

fn put(out: &mut Vec<u8>, mut n: usize) {
    while n > 0x7f {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

/// Unpacks the chunk at `at` onto `out`.
fn chunk(d: &[u8], at: &mut usize, out: &mut Vec<u8>) -> Option<()> {
    let flags = number(d, at)?;
    let size = number(d, at)?;
    if flags & !(PACKED | TIGHT) != 0 || size == 0 || size > CHUNK {
        return None;
    }
    let packed = if flags & PACKED != 0 { number(d, at)? } else { size };
    let bytes = d.get(*at..at.checked_add(packed)?)?;
    *at += packed;
    if flags & PACKED == 0 {
        out.extend(bytes);
        return Some(());
    }
    let from = out.len();
    out.extend(lz4_flex::block::decompress(bytes, size).ok()?);
    (out.len() == from + size).then_some(())
}

pub fn maybe(d: &[u8]) -> bool {
    // An LZ4 block of plain text starts with a run of it: the line break and bracket (or
    // brace) the game's JSON opens with.
    let mut at = 0;
    let (flags, size, packed) = (number(d, &mut at), number(d, &mut at), number(d, &mut at));
    matches!(flags, Some(1 | 3)) && size.is_some_and(|n| (64..=CHUNK).contains(&n)) && packed.is_some_and(|n| n > 0 && n <= d.len() - at) && d.get(at).is_some_and(|b| b >> 4 > 2) && (d[at..].iter().take(4).any(|&b| b == b'\n') || d[at + 1..].get(4..).is_some_and(|d| d.starts_with(super::rise_of_industry::HEAD)))
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    let (mut at, mut text, mut ends) = (0, vec![], vec![]);
    while at < d.len() {
        if text.len() > 1 << 30 {
            return None;
        }
        chunk(d, &mut at, &mut text)?;
        ends.push((at, text.len()));
    }
    let homeworld = matches!(text.trim_ascii_start().first(), Some(b'[' | b'{')) && crate::fmt::find_bytes(&text[..text.len().min(400)], b"SaveLoad").is_some();
    if !homeworld && !super::rise_of_industry::looks(&text) {
        return None;
    }
    Some((Packed { file: Arc::new(d.to_vec()), original: Arc::new(text.clone()), ends }, text))
}

pub fn close(p: &Packed, text: &[u8]) -> Vec<u8> {
    // The chunks before the first change stay as the game packed them.
    let same = text.iter().zip(p.original.iter()).take_while(|(a, b)| a == b).count();
    if same == text.len() && same == p.original.len() {
        return (*p.file).clone();
    }
    let (kept, mut from) = p.ends.iter().copied().take_while(|&(_, end)| end <= same).last().unwrap_or((0, 0));
    let mut out = p.file[..kept].to_vec();
    while from < text.len() {
        let end = text.len().min(from + CHUNK);
        // The same length later on: a chunk nothing changed in goes back as it was too.
        let old = p.ends.iter().position(|&(_, e)| e == end).filter(|&n| {
            let start = n.checked_sub(1).map_or(0, |n| p.ends[n].1);
            text.len() == p.original.len() && start == from && p.original[from..end] == text[from..end]
        });
        if let Some(n) = old {
            out.extend(&p.file[n.checked_sub(1).map_or(0, |n| p.ends[n].0)..p.ends[n].0]);
        } else {
            let plain = &text[from..end];
            let block = lz4_flex::block::compress(plain);
            let packed = block.len() < plain.len();
            put(&mut out, packed as usize);
            put(&mut out, plain.len());
            if packed {
                put(&mut out, block.len());
            }
            out.extend(if packed { &block[..] } else { plain });
        }
        from = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_changed_chunk_is_packed_again() {
        let mut text = b"\r\n[\r\n    {\r\n        \"__type\" : \"BBI.Game.SaveLoad.SaveFileHeader\", \"n\" : 1,".to_vec();
        for i in 0..200_000 {
            text.extend(format!("\"k{i}\" : {},\r\n", i * 7).bytes());
        }
        let none = Packed { file: Arc::default(), original: Arc::default(), ends: vec![] };
        let file = close(&none, &text);
        assert!(maybe(&file) && file.len() < text.len());
        let (p, inner) = open(&file).unwrap();
        assert!(inner == text && p.ends.len() > 2);
        assert_eq!(close(&p, &inner), file);
        let mut changed = text.clone();
        *changed.last_mut().unwrap() = b' ';
        let out = close(&p, &changed);
        let kept = p.ends[p.ends.len() - 2].0;
        assert_eq!(out[..kept], file[..kept]);
        assert_eq!(open(&out).unwrap().1, changed);
        changed.splice(70..70, *b"99");
        assert_eq!(open(&close(&p, &changed)).unwrap().1, changed);
        assert!(open(&file[..file.len() - 1]).is_none());
    }
}
