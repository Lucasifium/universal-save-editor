//! Packs zlib data for games that keep only the last few kilobytes while they unpack. The usual
//! encoder looks back up to 32 KB, which such a game can't follow.

use super::sums::adler32;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const LONGEST: usize = 258;
/// How many earlier places with the same three bytes are tried.
const TRIES: usize = 256;
/// Literals and matches in one block, each block with codes of its own.
const BLOCK: usize = 16_384;
const HASH: usize = 1 << 15;
const NONE: u32 = u32::MAX;

/// The first length or distance of each code and its extra bits.
fn table<const N: usize>(first: u16, plain: usize, every: usize) -> [(u16, u8); N] {
    let mut from = first;
    std::array::from_fn(|i| {
        let extra = if i < plain { 0 } else { ((i - plain) / every + 1) as u8 };
        let here = (from, extra);
        from += 1 << extra;
        here
    })
}

fn code_of(codes: &[(u16, u8)], v: u16) -> usize {
    codes.partition_point(|c| c.0 <= v) - 1
}

/// (0, byte) or (distance, length).
type Token = (u16, u16);

fn tokens(d: &[u8], window: usize) -> Vec<Token> {
    let key = |i: usize| (d[i] as usize * 0x9E5 ^ (d[i + 1] as usize) << 6 ^ (d[i + 2] as usize) << 1) % HASH;
    let mut last = vec![NONE; HASH];
    let mut before = vec![NONE; d.len()];
    let mut out = vec![];
    let mut at = 0;
    while at < d.len() {
        let room = (d.len() - at).min(LONGEST);
        let (mut length, mut distance) = (2, 0);
        if room > 2 {
            let mut from = last[key(at)];
            for _ in 0..TRIES {
                if from == NONE || at - from as usize > window {
                    break;
                }
                let n = d[from as usize..].iter().zip(&d[at..at + room]).take_while(|(a, b)| a == b).count();
                if n > length {
                    (length, distance) = (n, at - from as usize);
                }
                from = before[from as usize];
            }
        }
        let step = if distance == 0 { 1 } else { length };
        out.push(if distance == 0 { (0, d[at].into()) } else { (distance as u16, length as u16) });
        for i in (at..at + step).take_while(|i| i + 2 < d.len()) {
            before[i] = std::mem::replace(&mut last[key(i)], i as u32);
        }
        at += step;
    }
    out
}

/// The length of each symbol's code, none longer than `most`.
fn lengths(counts: &[u32], most: u8) -> Vec<u8> {
    let mut counts = counts.to_vec();
    // A code needs at least two symbols.
    while counts.iter().filter(|c| **c > 0).count() < 2 {
        let free = counts.iter().position(|c| *c == 0).unwrap_or(0);
        counts[free] = 1;
    }
    loop {
        let mut heap: BinaryHeap<_> = counts.iter().enumerate().filter(|(_, c)| **c > 0).map(|(i, c)| Reverse((*c, i))).collect();
        let mut parent = vec![0usize; counts.len()];
        while let (Some(Reverse(a)), Some(Reverse(b))) = (heap.pop(), heap.pop()) {
            let new = parent.len();
            parent.push(0);
            (parent[a.1], parent[b.1]) = (new, new);
            if heap.is_empty() {
                break;
            }
            heap.push(Reverse((a.0 + b.0, new)));
        }
        let mut deep = vec![0u8; parent.len()];
        for i in (0..parent.len() - 1).rev().filter(|i| parent[*i] > 0) {
            deep[i] = deep[parent[i]].saturating_add(1);
        }
        deep.truncate(counts.len());
        if deep.iter().all(|n| *n <= most) {
            return deep;
        }
        for c in counts.iter_mut().filter(|c| **c > 0) {
            *c = *c / 2 + 1;
        }
    }
}

/// The codes that go with the lengths, turned round as they are written.
fn codes(lengths: &[u8]) -> Vec<(u32, u8)> {
    let mut next = [0u32; 17];
    for n in 1..16u8 {
        next[n as usize + 1] = (next[n as usize] + lengths.iter().filter(|l| **l == n).count() as u32) << 1;
    }
    let mut one = |n: u8| {
        if n == 0 {
            return (0, 0);
        }
        let code = next[n as usize];
        next[n as usize] += 1;
        (code.reverse_bits() >> (32 - u32::from(n)), n)
    };
    lengths.iter().map(|n| one(*n)).collect()
}

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    held: u64,
    count: u32,
}

impl Bits {
    fn put(&mut self, (v, n): (u32, u8)) {
        self.held |= u64::from(v) << self.count;
        self.count += u32::from(n);
        while self.count >= 8 {
            self.out.push(self.held as u8);
            self.held >>= 8;
            self.count -= 8;
        }
    }
}

/// Packs `d` without ever looking back more than `1 << bits` bytes (`bits` is 8 to 14).
pub fn zlib(d: &[u8], bits: u8) -> Vec<u8> {
    let mut length_codes: [(u16, u8); 29] = table(3, 8, 4);
    length_codes[28] = (258, 0);
    let distance_codes: [(u16, u8); 28] = table(1, 4, 2);
    let head = (u16::from(bits - 8) << 12) | 0x0880;
    let mut w = Bits::default();
    w.out.extend((head + (31 - head % 31) % 31).to_be_bytes());

    let all = tokens(d, 1 << bits);
    let blocks = all.len().div_ceil(BLOCK).max(1);
    for i in 0..blocks {
        let part = all.get(i * BLOCK..((i + 1) * BLOCK).min(all.len())).unwrap_or_default();
        let (mut symbols, mut places) = ([0u32; 286], [0u32; 30]);
        symbols[256] = 1;
        for &(distance, v) in part {
            if distance == 0 {
                symbols[v as usize] += 1;
            } else {
                symbols[257 + code_of(&length_codes, v)] += 1;
                places[code_of(&distance_codes, distance)] += 1;
            }
        }
        let (symbols, places) = (lengths(&symbols, 15), lengths(&places, 15));
        let both = [&symbols[..], &places[..]].concat();
        let mut counts = [0u32; 19];
        both.iter().for_each(|n| counts[*n as usize] += 1);
        let small = lengths(&counts, 7);
        w.put((u32::from(i + 1 == blocks), 1));
        // Codes of its own, 286 symbols, 30 distances, 19 lengths of lengths.
        w.put((2 | 29 << 2 | 29 << 7 | 15 << 12, 16));
        for k in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15] {
            w.put((small[k].into(), 3));
        }
        let small = codes(&small);
        both.iter().for_each(|n| w.put(small[*n as usize]));
        let (symbols, places) = (codes(&symbols), codes(&places));
        for &(distance, v) in part {
            if distance == 0 {
                w.put(symbols[v as usize]);
                continue;
            }
            for (codes, table, from, v) in [(&symbols, &length_codes[..], 257, v), (&places, &distance_codes[..], 0, distance)] {
                let k = code_of(table, v);
                w.put(codes[from + k]);
                w.put(((v - table[k].0).into(), table[k].1));
            }
        }
        w.put(symbols[256]);
    }
    w.put((0, 7));
    w.out.extend(adler32(d).to_be_bytes());
    w.out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_and_stays_in_the_window() {
        let mut x = 7u32;
        let mut noise = |n: usize, most: u32| -> Vec<u8> {
            (0..n)
                .map(|_| {
                    x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    ((x >> 16) % most) as u8
                })
                .collect()
        };
        let part = noise(5_000, 250);
        let far = [&part[..], &[0; 9_000], &part, &noise(40_000, 9), &part, &part].concat();
        for d in [&b""[..], b"a", b"aaaaaaaaaaaaaaaaaaaaaaaaaaaa", &part, &far, &vec![5; 70_000]] {
            let z = zlib(d, 13);
            assert_eq!(z[..2], [0x58, 0x85]);
            assert_eq!(crate::fmt::zlib::unzlib(&z, d.len()).as_deref(), Some(d));
            assert!(tokens(d, 1 << 13).iter().all(|t| t.0 <= 1 << 13));
        }
        assert!(zlib(&far, 13).len() < far.len() * 2 / 3);
    }
}
