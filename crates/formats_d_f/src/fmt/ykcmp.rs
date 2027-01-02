//! `YKCMP_V1`, the packed blocks of Nippon Ichi games: the magic, a kind, the packed and the
//! unpacked size, then the data. Kind 4 is byte codes (literal runs and back references), kind 3
//! Huffman codes behind a count of every byte, kind 10 LZMA. Newer games pack with all three,
//! one inside the other.

use super::spans::u32_at;

pub const MAGIC: &[u8] = b"YKCMP_V1";
/// The magic, the kind and the sizes.
const HEAD: usize = 20;
const COUNTS: usize = 256 * 4;
/// The LZMA settings every save has: the usual ones and a window of 1 MB.
const LZMA: [u8; 5] = [0x5D, 0, 0, 0x10, 0];
/// The LZMA settings and the unpacked size in front of an LZMA stream.
const LZMA_HEAD: usize = 9;

/// The byte codes of kind 4: `1..=0x7F` copies that many bytes; `0x80..` copies bytes from earlier
/// in the output (one, two or three byte codes).
pub fn unpack(c: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(size);
    let mut p = 0usize;
    while p < c.len() && out.len() < size {
        let b = c[p] as usize;
        let (len, back) = match b {
            0 => {
                p += 1;
                continue;
            }
            1..=0x7F => {
                out.extend(c.get(p + 1..p + 1 + b)?);
                p += 1 + b;
                continue;
            }
            0x80..=0xBF => {
                p += 1;
                (((b - 0x80) >> 4) + 1, ((b - 0x80) & 15) + 1)
            }
            0xC0..=0xDF => {
                let v = (b - 0xC0 + 2, *c.get(p + 1)? as usize + 1);
                p += 2;
                v
            }
            _ => {
                let (t, t2) = (*c.get(p + 1)? as usize, *c.get(p + 2)? as usize);
                p += 3;
                (((b - 0xE0) << 4) + (t >> 4) + 3, ((t & 15) << 8) + t2 + 1)
            }
        };
        if back > out.len() || out.len() + len > size {
            return None;
        }
        for _ in 0..len {
            out.push(out[out.len() - back]);
        }
    }
    (out.len() == size).then_some(out)
}

/// A greedy packer for the same codes: literal runs of up to 127 bytes and back references of
/// the one (up to 4 long), two and three byte forms (up to 4096 bytes back, 514 long).
pub fn pack(d: &[u8]) -> Vec<u8> {
    const WINDOW: usize = 4096;
    const MAX_LEN: usize = 514;
    fn flush(out: &mut Vec<u8>, lit: &mut Vec<u8>) {
        for c in lit.chunks(0x7F) {
            out.push(c.len() as u8);
            out.extend(c);
        }
        lit.clear();
    }
    let hash = |i: usize| (usize::from(d[i]) << 8 ^ usize::from(d[i + 1]) << 4 ^ usize::from(d[i + 2])) & 0xFFFF;
    let mut head = vec![usize::MAX; 0x10000];
    // Only the last places count, so older ones are written over.
    let mut prev = vec![usize::MAX; WINDOW];
    let mut out = Vec::with_capacity(d.len() / 8 + 64);
    let mut lit: Vec<u8> = vec![];
    let mut i = 0usize;
    let insert = |head: &mut Vec<usize>, prev: &mut Vec<usize>, i: usize| {
        if i + 3 <= d.len() {
            let h = hash(i);
            prev[i % WINDOW] = head[h];
            head[h] = i;
        }
    };
    while i < d.len() {
        let (mut best, mut best_back) = (0usize, 0usize);
        if i + 3 <= d.len() {
            let max = MAX_LEN.min(d.len() - i);
            let mut cand = head[hash(i)];
            let mut tries = 0;
            while cand != usize::MAX && i - cand <= WINDOW && tries < 48 {
                let mut l = 0;
                while l < max && d[cand + l] == d[i + l] {
                    l += 1;
                }
                if l > best {
                    best = l;
                    best_back = i - cand;
                    if l == max {
                        break;
                    }
                }
                cand = prev[cand % WINDOW];
                tries += 1;
            }
        }
        // The longer codes are worth it only for a longer run.
        let code = if (2..=4).contains(&best) && best_back <= 16 {
            let l = best;
            Some((l, vec![0x80 + (((l - 1) << 4) | (best_back - 1)) as u8]))
        } else if (2..=33).contains(&best) && best_back <= 256 {
            let l = best;
            Some((l, vec![0xC0 + (l - 2) as u8, (best_back - 1) as u8]))
        } else if best >= 3 {
            let l = best;
            Some((l, vec![0xE0 + ((l - 3) >> 4) as u8, ((((l - 3) & 15) << 4) | ((best_back - 1) >> 8)) as u8, ((best_back - 1) & 0xFF) as u8]))
        } else {
            None
        };
        match code {
            Some((l, bytes)) => {
                flush(&mut out, &mut lit);
                out.extend(bytes);
                for k in 0..l {
                    insert(&mut head, &mut prev, i + k);
                }
                i += l;
            }
            None => {
                lit.push(d[i]);
                insert(&mut head, &mut prev, i);
                i += 1;
            }
        }
    }
    flush(&mut out, &mut lit);
    out
}

/// A node of the Huffman tree: a byte, or the nodes for 0 and 1.
#[derive(Clone, Copy)]
enum Node {
    Byte(u8),
    Fork(usize, usize),
}

/// The tree for these counts, its root last. The two rarest are joined until one is left, and the
/// first in the row wins a tie; the new node takes the place of the one nearer the front.
fn tree(counts: &[u32]) -> Vec<Node> {
    let mut nodes = vec![];
    let mut row: Vec<Option<(u64, usize)>> = vec![];
    for (byte, &n) in counts.iter().enumerate() {
        row.push((n > 0).then_some((u64::from(n), nodes.len())));
        if n > 0 {
            nodes.push(Node::Byte(byte as u8));
        }
    }
    loop {
        let mut order: Vec<_> = row.iter().enumerate().filter_map(|(i, v)| v.map(|(n, node)| (n, i, node))).collect();
        order.sort_unstable();
        let [(n, i, first), (m, j, second), ..] = order[..] else { return nodes };
        nodes.push(Node::Fork(second, first));
        row[i.max(j)] = None;
        row[i.min(j)] = Some((n + m, nodes.len() - 1));
    }
}

fn from_huffman(block: &[u8], size: usize) -> Option<Vec<u8>> {
    let counts: Vec<u32> = block.get(HEAD..HEAD + COUNTS)?.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    if counts.iter().map(|&n| u64::from(n)).sum::<u64>() != size as u64 {
        return None;
    }
    let nodes = tree(&counts);
    let root = *nodes.last()?;
    let mut out = Vec::with_capacity(size.min(block.len() * 8));
    let mut now = root;
    for byte in &block[HEAD + COUNTS..] {
        for bit in (0..8).rev() {
            let Node::Fork(zero, one) = now else { return None };
            now = nodes[if byte >> bit & 1 == 1 { one } else { zero }];
            if let Node::Byte(b) = now {
                out.push(b);
                now = root;
                if out.len() == size {
                    return Some(out);
                }
            }
        }
    }
    None
}

fn to_huffman(d: &[u8]) -> Option<Vec<u8>> {
    let mut counts = [0u32; 256];
    d.iter().for_each(|&b| counts[usize::from(b)] += 1);
    let nodes = tree(&counts);
    let mut codes = vec![vec![]; 256];
    let mut todo = vec![(*nodes.last()?, vec![])];
    while let Some((node, code)) = todo.pop() {
        match node {
            Node::Byte(b) => codes[usize::from(b)] = code,
            Node::Fork(zero, one) => {
                for (next, bit) in [(zero, false), (one, true)] {
                    todo.push((nodes[next], [&code[..], &[bit]].concat()));
                }
            }
        }
    }
    let mut out: Vec<u8> = counts.iter().flat_map(|n| n.to_le_bytes()).collect();
    let (mut byte, mut bits) = (0u8, 0usize);
    for &bit in d.iter().flat_map(|&b| &codes[usize::from(b)]) {
        byte = byte << 1 | u8::from(bit);
        bits += 1;
        if bits % 8 == 0 {
            out.push(byte);
        }
    }
    if bits % 8 > 0 {
        out.push(byte << (8 - bits % 8));
    }
    // This kind counts its packed size in bits, with the header.
    Some(block(3, (HEAD + COUNTS) * 8 + bits, d.len(), &out))
}

fn block(kind: u32, packed: usize, size: usize, data: &[u8]) -> Vec<u8> {
    let sizes = [kind, packed as u32, size as u32].map(u32::to_le_bytes).concat();
    [MAGIC, &sizes, data].concat()
}

/// The kind of a block and its unpacked size.
fn head(d: &[u8]) -> Option<(u32, usize)> {
    Some((d.starts_with(MAGIC).then(|| u32_at(d, 8))??, u32_at(d, 16)? as usize))
}

pub fn is_nested(d: &[u8]) -> bool {
    head(d).is_some_and(|(kind, _)| kind == 10) && d[HEAD..].starts_with(&LZMA)
}

/// Unpacks the three blocks around a save, of `most` bytes in the end.
pub fn open_nested(d: &[u8], most: usize) -> Option<Vec<u8>> {
    let (10, size) = head(d).filter(|_| is_nested(d))? else { return None };
    let stream = d.get(HEAD + LZMA_HEAD..)?;
    if size > most || u32_at(d, HEAD + 5)? as usize != size || u32_at(d, 12)? as usize != d.len() - HEAD {
        return None;
    }
    let whole = [&LZMA[..], &(size as u64).to_le_bytes(), stream].concat();
    let mut coded = vec![];
    let mut r = lzma_rust2::LzmaReader::new_mem_limit(&whole[..], 1 << 16, None).ok()?;
    std::io::Read::read_to_end(&mut r, &mut coded).ok()?;
    let (3, size) = head(&coded)? else { return None };
    if size > most {
        return None;
    }
    let codes = from_huffman(&coded, size)?;
    let (4, size) = head(&codes)? else { return None };
    if size > most || u32_at(&codes, 12)? as usize != codes.len() {
        return None;
    }
    unpack(&codes[HEAD..], size)
}

/// Packs a save in the three blocks again.
pub fn pack_nested(inner: &[u8]) -> Option<Vec<u8>> {
    let codes = pack(inner);
    let coded = to_huffman(&block(4, HEAD + codes.len(), inner.len(), &codes))?;
    let options = lzma_rust2::LzmaOptions { dict_size: 1 << 20, ..Default::default() };
    let mut w = lzma_rust2::LzmaWriter::new_no_header(vec![], &options, false).ok()?;
    std::io::Write::write_all(&mut w, &coded).ok()?;
    let data = [&LZMA[..], &(coded.len() as u32).to_le_bytes(), &w.finish().ok()?].concat();
    Some(block(10, data.len(), coded.len(), &data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_blocks_come_back() {
        let inner: Vec<u8> = (0..60_000u32).map(|i| if i < 9_000 { (i * i >> 7) as u8 } else { 0 }).collect();
        let packed = pack_nested(&inner).unwrap();
        assert!(is_nested(&packed) && packed.len() < 12_000);
        assert_eq!(open_nested(&packed, 1 << 20).unwrap(), inner);
        assert_eq!(open_nested(&packed, 1 << 10), None);
        for end in (0..packed.len()).step_by(97) {
            assert_eq!(open_nested(&packed[..end], 1 << 20), None);
        }
    }

    #[test]
    fn ties_go_to_the_front() {
        // 1, 1, 1 and 1: the first two join and stay in front, so 2 and 3 have the next lowest.
        let mut counts = [0; 256];
        counts[..4].fill(1);
        let nodes = tree(&counts);
        assert!(matches!(nodes[4], Node::Fork(1, 0)) && matches!(nodes[5], Node::Fork(3, 2)) && matches!(nodes[6], Node::Fork(5, 4)));
    }
}
