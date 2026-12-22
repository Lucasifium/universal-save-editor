//! PKWARE's "implode" compression, as older games use it. The reader follows the format as
//! described with zlib's `blast.c`; the writer makes streams of plain literals and matches.

/// Symbols by code length, with how many codes each length has.
struct Codes {
    count: [usize; 16],
    symbols: Vec<u8>,
}

impl Codes {
    /// `packed`: each byte is a code length (low half) and how many more symbols have it.
    fn new(packed: &[u8]) -> Self {
        let lengths: Vec<usize> = packed.iter().flat_map(|&b| std::iter::repeat_n(usize::from(b & 15), usize::from(b >> 4) + 1)).collect();
        let mut count = [0; 16];
        lengths.iter().for_each(|&l| count[l] += 1);
        let mut symbols: Vec<u8> = (0..=255).take(lengths.len()).collect();
        symbols.sort_by_key(|&s| lengths[usize::from(s)]);
        Self { count, symbols }
    }

    /// The code of a symbol and its length.
    fn code(&self, symbol: u8) -> (u32, u32) {
        let (mut first, mut index) = (0u32, 0);
        for len in 1..16 {
            let n = self.count[len];
            if let Some(i) = self.symbols[index..index + n].iter().position(|&s| s == symbol) {
                return (first + i as u32, len as u32);
            }
            index += n;
            first = (first + n as u32) << 1;
        }
        (0, 0)
    }
}

#[rustfmt::skip]
const LITERALS: [u8; 98] = [
    11, 124, 8, 7, 28, 7, 188, 13, 76, 4, 10, 8, 12, 10, 12, 10, 8, 23, 8, 9, 7, 6, 7, 8, 7, 6, 55, 8, 23, 24, 12, 11, 7,
    9, 11, 12, 6, 7, 22, 5, 7, 24, 6, 11, 9, 6, 7, 22, 7, 11, 38, 7, 9, 8, 25, 11, 8, 11, 9, 12, 8, 12, 5, 38, 5, 38, 5,
    11, 7, 5, 6, 21, 6, 10, 53, 8, 7, 24, 10, 27, 44, 253, 253, 253, 252, 252, 252, 13, 12, 45, 12, 45, 12, 61, 12, 45,
    44, 173,
];
const LENGTHS: [u8; 6] = [2, 35, 36, 53, 38, 23];
const DISTANCES: [u8; 7] = [2, 20, 53, 230, 247, 151, 248];
const BASE: [usize; 16] = [3, 2, 4, 5, 6, 7, 8, 9, 10, 12, 16, 24, 40, 72, 136, 264];
const EXTRA: [u32; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
/// The match length that ends a stream.
const END: usize = 519;

struct Bits<'a> {
    d: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, n: u32) -> Option<usize> {
        let mut v = 0;
        for i in 0..n {
            v |= usize::from(self.d.get(self.at / 8)? >> (self.at % 8) & 1) << i;
            self.at += 1;
        }
        Some(v)
    }

    fn symbol(&mut self, codes: &Codes) -> Option<usize> {
        let (mut code, mut first, mut index) = (0usize, 0usize, 0usize);
        for len in 1..16 {
            code |= self.take(1)? ^ 1;
            let n = codes.count[len];
            if code < first + n {
                return codes.symbols.get(index + code - first).map(|&s| usize::from(s));
            }
            index += n;
            first = (first + n) << 1;
            code <<= 1;
        }
        None
    }
}

/// Unpacks a stream of at most `limit` bytes.
pub fn explode(d: &[u8], limit: usize) -> Option<Vec<u8>> {
    let (coded, dict) = (*d.first()?, u32::from(*d.get(1)?));
    if coded > 1 || !(4..=6).contains(&dict) {
        return None;
    }
    let (literals, lengths, distances) = (Codes::new(&LITERALS), Codes::new(&LENGTHS), Codes::new(&DISTANCES));
    let mut bits = Bits { d, at: 16 };
    let mut out = vec![];
    loop {
        if bits.take(1)? == 0 {
            out.push(if coded == 1 { bits.symbol(&literals)? } else { bits.take(8)? } as u8);
        } else {
            let s = bits.symbol(&lengths)?;
            let len = BASE[s] + bits.take(EXTRA[s])?;
            if len == END {
                return Some(out);
            }
            let low = if len == 2 { 2 } else { dict };
            let back = (bits.symbol(&distances)? << low) + bits.take(low)? + 1;
            let from = out.len().checked_sub(back)?;
            for i in 0..len {
                out.push(out[from + i]);
            }
        }
        if out.len() > limit {
            return None;
        }
    }
}

struct Writer {
    out: Vec<u8>,
    used: u32,
}

impl Writer {
    fn put(&mut self, value: usize, n: u32) {
        for i in 0..n {
            if self.used == 0 {
                self.out.push(0);
            }
            *self.out.last_mut().unwrap_or(&mut 0) |= ((value >> i & 1) as u8) << self.used;
            self.used = (self.used + 1) % 8;
        }
    }

    fn symbol(&mut self, codes: &Codes, symbol: usize) {
        let (code, len) = codes.code(symbol as u8);
        for i in (0..len).rev() {
            self.put((code >> i & 1 ^ 1) as usize, 1);
        }
    }

    fn length(&mut self, codes: &Codes, len: usize) {
        self.put(1, 1);
        let s = if len == 3 { 0 } else { (2..16).rev().find(|&s| BASE[s] <= len).unwrap_or(0) };
        self.symbol(codes, s);
        self.put(len - BASE[s], EXTRA[s]);
    }
}

/// Packs `d` with plain literals and a 4 KiB window, the way the games themselves do.
pub fn implode(d: &[u8]) -> Vec<u8> {
    const WINDOW: usize = 4096;
    let (lengths, distances) = (Codes::new(&LENGTHS), Codes::new(&DISTANCES));
    let mut w = Writer { out: vec![0, 6], used: 0 };
    // Where each group of three bytes was last seen.
    let mut seen = std::collections::HashMap::new();
    let mut at = 0;
    while at < d.len() {
        let here = d.get(at..at + 3);
        let from = here.and_then(|h| seen.get(h).copied()).filter(|&f: &usize| at - f <= WINDOW);
        let len = from.map_or(0, |f| (0..(d.len() - at).min(END - 1)).take_while(|&i| d[f + i] == d[at + i]).count());
        let step = match from {
            Some(f) if len >= 3 => {
                w.length(&lengths, len);
                let back = at - f - 1;
                w.symbol(&distances, back >> 6);
                w.put(back & 63, 6);
                len
            }
            _ => {
                w.put(0, 1);
                w.put(usize::from(d[at]), 8);
                1
            }
        };
        for i in at..at + step {
            if let Some(h) = d.get(i..i + 3) {
                seen.insert(h, i);
            }
        }
        at += step;
    }
    w.length(&lengths, END);
    w.out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_known_stream() {
        // The example that comes with blast.c.
        let d = [0x00, 0x04, 0x82, 0x24, 0x25, 0x8f, 0x80, 0x7f];
        assert_eq!(explode(&d, 100).unwrap(), b"AIAIAIAIAIAIA");
        assert_eq!(explode(&d, 5), None);
        assert_eq!(explode(&d[..5], 100), None);
        assert_eq!(explode(&[2, 4, 0], 100), None);
    }

    #[test]
    fn packs_and_unpacks() {
        let mut mixed: Vec<u8> = (0..20_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
        mixed.extend([0; 9000]);
        mixed.extend(b"abcabcabcabd".repeat(100));
        for d in [&b""[..], b"a", b"aaa", b"aaaa", &[7; 519], &[7; 1040], &mixed] {
            assert_eq!(explode(&implode(d), d.len()).unwrap(), d);
        }
        assert!(implode(&[0; 50_000]).len() < 400);
    }
}
