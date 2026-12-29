//! The packing of the PKWARE Data Compression Library ("implode"), used inside older games'
//! saves. After two bytes, how letters are written and how far back a copy can reach, come bits
//! from the bottom of each byte up: a 0 and a byte, or a 1, a length and a distance.

/// How many bits the code of each length and each distance takes.
const LENGTHS: [u8; 16] = [2, 3, 3, 3, 4, 4, 4, 5, 5, 5, 5, 6, 6, 6, 7, 7];
const DISTANCES: [u8; 64] = [
    2, 4, 4, 5, 5, 5, 5, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8,
];
/// The shortest copy each length stands for, and the bits that are added to it.
const SHORTEST: [usize; 16] = [3, 2, 4, 5, 6, 7, 8, 9, 10, 12, 16, 24, 40, 72, 136, 264];
const MORE: [u32; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
/// The length that means the end.
const END: usize = 519;
const LONGEST: usize = 518;
/// Distances are written with this many plain bits; two for the shortest copies.
const PLAIN: u32 = 6;

/// The code of each symbol as it stands in the bits, first bit lowest. Codes are handed out by
/// length, and written with every bit turned over.
fn codes(lengths: &[u8]) -> Vec<(u32, u32)> {
    let mut out = vec![(0, 0); lengths.len()];
    let mut next = 0u32;
    for n in 1..=8u8 {
        for (i, _) in lengths.iter().enumerate().filter(|(_, l)| **l == n) {
            out[i] = ((!next).reverse_bits() >> (32 - u32::from(n)), u32::from(n));
            next += 1;
        }
        next <<= 1;
    }
    out
}

struct Bits<'a>(&'a [u8], usize);

impl Bits<'_> {
    fn take(&mut self, n: u32) -> Option<usize> {
        (0..n).try_fold(0, |v, k| {
            let bit = self.0.get(self.1 >> 3)? >> (self.1 & 7) & 1;
            self.1 += 1;
            Some(v | usize::from(bit) << k)
        })
    }

    fn symbol(&mut self, codes: &[(u32, u32)]) -> Option<usize> {
        let mut seen = 0;
        for n in 1..=8 {
            seen |= (self.take(1)? as u32) << (n - 1);
            if let Some(i) = codes.iter().position(|c| *c == (seen, n)) {
                return Some(i);
            }
        }
        None
    }
}

/// Unpacks up to `most` bytes. Only plain letters are read, the kind the games use.
pub fn unpack(d: &[u8], most: usize) -> Option<Vec<u8>> {
    let plain = u32::from(*d.get(1)?);
    if d[0] != 0 || !(4..=6).contains(&plain) {
        return None;
    }
    let (lengths, distances) = (codes(&LENGTHS), codes(&DISTANCES));
    let mut bits = Bits(d, 16);
    let mut out = vec![];
    loop {
        if bits.take(1)? == 0 {
            out.push(bits.take(8)? as u8);
        } else {
            let i = bits.symbol(&lengths)?;
            let len = SHORTEST[i] + bits.take(MORE[i])?;
            if len == END {
                return Some(out);
            }
            let low = if len == 2 { 2 } else { plain };
            let back = (bits.symbol(&distances)? << low | bits.take(low)?) + 1;
            let from = out.len().checked_sub(back)?;
            for k in from..from + len {
                out.push(out[k]);
            }
        }
        if out.len() > most {
            return None;
        }
    }
}

pub fn pack(d: &[u8]) -> Vec<u8> {
    let (lengths, distances) = (codes(&LENGTHS), codes(&DISTANCES));
    let mut out = vec![0, PLAIN as u8];
    let (mut hold, mut held) = (0u64, 0);
    let mut put = |v: u32, n: u32| {
        hold |= u64::from(v) << held;
        held += n;
        while held >= 8 {
            out.push(hold as u8);
            hold >>= 8;
            held -= 8;
        }
    };
    let long = |put: &mut dyn FnMut(u32, u32), len: usize| {
        // Three has a code of its own in front of two, so the last that is not longer is taken.
        let i = if len == 2 { 1 } else { (0..16).rev().find(|&i| i != 1 && SHORTEST[i] <= len).unwrap_or(0) };
        put(lengths[i].0, lengths[i].1);
        put((len - SHORTEST[i]) as u32, MORE[i]);
    };
    // For every three bytes, the last place they stood; `before` leads to the one before that.
    let mut last = std::collections::HashMap::new();
    let mut before = vec![usize::MAX; d.len()];
    let mut at = 0;
    while at < d.len() {
        let mut best = (0, 0);
        let mut from = d.get(at..at + 3).and_then(|k| last.get(k).copied()).unwrap_or(usize::MAX);
        for _ in 0..64 {
            if from == usize::MAX || at - from > 64 << PLAIN {
                break;
            }
            let len = d[at..].iter().zip(&d[from..]).take(LONGEST).take_while(|(a, b)| a == b).count();
            if len > best.0 {
                best = (len, at - from);
            }
            from = before[from];
        }
        let (len, back) = best;
        if len < 3 {
            put(0, 1);
            put(d[at].into(), 8);
        } else {
            put(1, 1);
            long(&mut put, len);
            let (code, n) = distances[(back - 1) >> PLAIN];
            put(code, n);
            put((back - 1) as u32 & ((1 << PLAIN) - 1), PLAIN);
        }
        let next = at + if len < 3 { 1 } else { len };
        for i in at..next.min(d.len().saturating_sub(2)) {
            before[i] = last.insert(&d[i..i + 3], i).unwrap_or(usize::MAX);
        }
        at = next;
    }
    put(1, 1);
    long(&mut put, END);
    put(0, 7);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_text_unpacks_and_everything_packs_back() {
        // The example that is published with the format.
        assert_eq!(unpack(&[0x00, 0x04, 0x82, 0x24, 0x25, 0x8f, 0x80, 0x7f], 100).unwrap(), b"AIAIAIAIAIAIA");
        let mut seed = 7u32;
        let noise: Vec<u8> = (0..9000).map(|i| if i % 700 < 300 { (i / 9 % 5) as u8 } else { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345); (seed >> 20) as u8 % 17 }).collect();
        for d in [&b""[..], b"a", b"aaaa", &[0; 5000], &noise] {
            assert_eq!(unpack(&pack(d), d.len()).unwrap(), d);
        }
        assert!(pack(&[0; 5000]).len() < 60);
    }

    #[test]
    fn cut_or_wrong_bytes_are_refused() {
        let p = pack(b"abcabcabcabcabc, and more of abcabc");
        assert!((0..p.len() - 1).all(|n| unpack(&p[..n], 100).is_none()));
        assert_eq!(unpack(&p, 10), None);
        assert_eq!(unpack(&[1, 6, 0, 0], 10), None);
    }
}
