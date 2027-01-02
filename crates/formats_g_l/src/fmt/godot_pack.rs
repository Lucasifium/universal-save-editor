//! Godot's packed files: saves written with `open_compressed` (`GCPF`) and packed resources (`RSCC`). A header with the method, the block size and the full
//! size, a list of the packed sizes, the blocks, and the mark again.

use std::io::{Read, Write};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub mark: [u8; 4],
    /// 0 FastLZ, 1 zlib, 2 Zstandard, 3 gzip.
    pub mode: u32,
    pub block: usize,
}

/// Larger than any save, so a damaged size can't ask for all the memory.
const MAX: usize = 512 << 20;

pub fn unpack(d: &[u8]) -> Option<(Info, Vec<u8>)> {
    let u32_at = |p: usize| d.get(p..p + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let mark: [u8; 4] = d.get(..4).filter(|m| [b"GCPF", b"RSCC"].iter().any(|k| *m == *k))?.try_into().ok()?;
    let (mode, block, total) = (u32_at(4)? as u32, u32_at(8)?, u32_at(12)?);
    if mode > 3 || !(16..=16 << 20).contains(&block) || total > MAX || !d.ends_with(&mark) {
        return None;
    }
    let blocks = total / block + 1;
    let mut pos = 16 + blocks.checked_mul(4)?;
    if pos > d.len() {
        return None;
    }
    let mut out = Vec::with_capacity(total.min(d.len().saturating_mul(64)));
    for i in 0..blocks {
        let n = u32_at(16 + 4 * i)?;
        let want = if i + 1 == blocks { total % block } else { block };
        let b = d.get(pos..pos.checked_add(n)?)?;
        pos += n;
        if want == 0 {
            continue;
        }
        let plain = expand(mode, b, want)?;
        if plain.len() != want {
            return None;
        }
        out.extend(plain);
    }
    (pos + 4 == d.len()).then_some((Info { mark, mode, block }, out))
}

pub fn pack(plain: &[u8], info: &Info) -> Result<Vec<u8>, String> {
    let blocks = plain.len() / info.block + 1;
    let mut packed = vec![];
    for i in 0..blocks {
        let b = &plain[(i * info.block).min(plain.len())..((i + 1) * info.block).min(plain.len())];
        packed.push(squeeze(info.mode, b).map_err(|e| e.to_string())?);
    }
    let mut out = info.mark.to_vec();
    for n in [info.mode, info.block as u32, plain.len() as u32].into_iter().chain(packed.iter().map(|p| p.len() as u32)) {
        out.extend(n.to_le_bytes());
    }
    packed.iter().for_each(|p| out.extend(p));
    out.extend(info.mark);
    Ok(out)
}

fn expand(mode: u32, b: &[u8], want: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(want);
    let limit = want as u64 + 1;
    match mode {
        0 => {
            // FastLZ works on 16 bytes at least: a shorter end was filled up with zeros.
            out = fastlz(b, want.max(16))?;
            out.truncate(want);
        }
        1 => drop(flate2::read::ZlibDecoder::new(b).take(limit).read_to_end(&mut out).ok()?),
        2 => drop(zstd::Decoder::new(b).ok()?.take(limit).read_to_end(&mut out).ok()?),
        _ => drop(flate2::read::GzDecoder::new(b).take(limit).read_to_end(&mut out).ok()?),
    }
    Some(out)
}

fn squeeze(mode: u32, b: &[u8]) -> std::io::Result<Vec<u8>> {
    let level = flate2::Compression::default();
    match mode {
        0 => {
            let mut b = b.to_vec();
            b.resize(b.len().max(16), 0);
            // Runs of up to 32 bytes as they are, which every FastLZ reader takes.
            Ok(b.chunks(32).flat_map(|c| std::iter::once(c.len() as u8 - 1).chain(c.iter().copied())).collect())
        }
        1 => {
            let mut e = flate2::write::ZlibEncoder::new(vec![], level);
            e.write_all(b)?;
            e.finish()
        }
        2 => zstd::encode_all(b, 3),
        _ => {
            let mut e = flate2::write::GzEncoder::new(vec![], level);
            e.write_all(b)?;
            e.finish()
        }
    }
}

/// FastLZ, both of its levels, up to `max` bytes.
fn fastlz(b: &[u8], max: usize) -> Option<Vec<u8>> {
    let two = match b.first()? >> 5 {
        0 => false,
        1 => true,
        _ => return None,
    };
    let mut out: Vec<u8> = Vec::with_capacity(max);
    let mut pos = 0;
    let mut first = true;
    while pos < b.len() {
        let mut c = usize::from(b[pos]);
        pos += 1;
        if std::mem::take(&mut first) {
            c &= 31;
        }
        if c < 32 {
            out.extend(b.get(pos..pos + c + 1)?);
            pos += c + 1;
        } else {
            let mut len = (c >> 5) + 2;
            let mut far = (c & 31) << 8;
            if len == 9 {
                loop {
                    let n = usize::from(*b.get(pos)?);
                    pos += 1;
                    len += n;
                    if n != 255 || !two {
                        break;
                    }
                }
            }
            let low = usize::from(*b.get(pos)?);
            pos += 1;
            if two && low == 255 && far == 31 << 8 {
                far = 8191 + (usize::from(*b.get(pos)?) << 8) + usize::from(*b.get(pos + 1)?);
                pos += 2;
            } else {
                far += low;
            }
            let from = out.len().checked_sub(far + 1)?;
            if out.len() + len > max {
                return None;
            }
            for i in from..from + len {
                out.push(out[i]);
            }
        }
        if out.len() > max {
            return None;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_method_round_trips() {
        for n in [0usize, 5, 16, 4096, 9000] {
            let plain: Vec<u8> = (0..n).map(|i| (i % 37) as u8).collect();
            for mode in 0..4 {
                let info = Info { mark: *b"GCPF", mode, block: 4096 };
                let packed = pack(&plain, &info).unwrap();
                assert_eq!(unpack(&packed).unwrap(), (info, plain.clone()), "{mode} {n}");
                assert!(unpack(&packed[..packed.len() - 1]).is_none());
            }
        }
        // "abc", then nine more of the same three letters, in FastLZ's own notation.
        assert_eq!(fastlz(b"\x02abc\xE0\x00\x02", 16).unwrap(), b"abcabcabcabc");
        assert!(fastlz(b"\x00a\xE0\x00\x09", 16).is_none());
    }
}
