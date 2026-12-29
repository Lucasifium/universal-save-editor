//! LZHUF, the compressor of many DOS games: matches in the last 4,096 bytes, with an adaptive
//! Huffman code for the letters and lengths. Games differ in the longest match (`ahead`).

const RING: usize = 4096;
/// Matches are longer than this.
const SHORT: usize = 2;
/// The code tree is halved when its root has counted this far.
const MOST: u16 = 0x8000;

/// The bits of the high six bits of a distance: how many places share each length.
const PLACE_BITS: [(u32, usize); 6] = [(3, 1), (4, 3), (5, 8), (6, 12), (7, 24), (8, 16)];

/// The code of each high part of a distance: its bits, set at the top of a byte, and how many.
fn places() -> Vec<(u8, u32)> {
    let mut code = 0u32;
    let mut out = vec![];
    for (bits, n) in PLACE_BITS {
        for _ in 0..n {
            out.push((code as u8, bits));
            code += 1 << (8 - bits);
        }
    }
    out
}

struct Tree {
    size: usize,
    count: Vec<u16>,
    up: Vec<usize>,
    down: Vec<usize>,
}

impl Tree {
    fn new(ahead: usize) -> Self {
        let codes = 256 - SHORT + ahead;
        let size = codes * 2 - 1;
        let mut t = Tree { size, count: vec![1; size + 1], up: vec![0; size + codes], down: vec![0; size] };
        for i in 0..codes {
            t.down[i] = i + size;
            t.up[i + size] = i;
        }
        for (i, j) in (0..).step_by(2).zip(codes..size) {
            t.count[j] = t.count[i] + t.count[i + 1];
            t.down[j] = i;
            (t.up[i], t.up[i + 1]) = (j, j);
        }
        t.count[size] = u16::MAX;
        t
    }

    fn halve(&mut self) {
        let mut leaves: Vec<_> = (0..self.size).filter(|&i| self.down[i] >= self.size).map(|i| (self.count[i].div_ceil(2), self.down[i])).collect();
        let codes = leaves.len();
        for i in (0..).step_by(2).take(codes - 1) {
            let sum = leaves[i].0 + leaves[i + 1].0;
            let at = leaves.iter().rposition(|l| l.0 <= sum).map_or(0, |p| p + 1);
            leaves.insert(at, (sum, i));
        }
        for (i, (count, down)) in leaves.into_iter().enumerate() {
            (self.count[i], self.down[i]) = (count, down);
            self.up[down] = i;
            if down < self.size {
                self.up[down + 1] = i;
            }
        }
    }

    fn seen(&mut self, code: usize) {
        let root = self.size - 1;
        if self.count[root] == MOST {
            self.halve();
        }
        let mut c = self.up[code + self.size];
        loop {
            self.count[c] += 1;
            let k = self.count[c];
            let mut l = c + 1;
            if k > self.count[l] {
                while k > self.count[l + 1] {
                    l += 1;
                }
                self.count.swap(c, l);
                let (i, j) = (self.down[c], self.down[l]);
                for (child, to) in [(i, l), (j, c)] {
                    self.up[child] = to;
                    if child < self.size {
                        self.up[child + 1] = to;
                    }
                }
                self.down.swap(c, l);
                c = l;
            }
            if c == root {
                break;
            }
            c = self.up[c];
        }
    }
}

/// Unpacks up to `most` bytes, or as far as the packed bytes go.
pub fn unpack(d: &[u8], ahead: usize, most: usize) -> Vec<u8> {
    let end = d.len() * 8;
    let mut at = 0;
    let mut bit = || {
        let b = d.get(at / 8).is_some_and(|b| b >> (7 - at % 8) & 1 == 1);
        at += 1;
        (at <= end).then_some(usize::from(b))
    };
    let mut tree = Tree::new(ahead);
    let codes = places();
    let mut ring = [b' '; RING];
    let mut r = RING - ahead;
    let mut out = vec![];
    while out.len() < most {
        let mut c = tree.down[tree.size - 1];
        while c < tree.size {
            let Some(b) = bit() else { return out };
            c = tree.down[c + b];
        }
        let code = c - tree.size;
        tree.seen(code);
        if code < 256 {
            out.push(code as u8);
            ring[r] = code as u8;
            r = (r + 1) % RING;
            continue;
        }
        let (mut high, mut bits) = (0u8, 0);
        let place = loop {
            let Some(b) = bit() else { return out };
            high |= (b as u8) << (7 - bits);
            bits += 1;
            if let Some(p) = codes.iter().position(|&(c, n)| n == bits && c == high) {
                break p;
            }
        };
        let mut low = 0;
        for _ in 0..6 {
            let Some(b) = bit() else { return out };
            low = low << 1 | b;
        }
        let from = r + RING - (place << 6 | low) - 1;
        for i in 0..code - 255 + SHORT {
            let b = ring[(from + i) % RING];
            out.push(b);
            ring[r] = b;
            r = (r + 1) % RING;
        }
    }
    out.truncate(most);
    out
}

pub fn pack(d: &[u8], ahead: usize) -> Vec<u8> {
    let mut tree = Tree::new(ahead);
    let codes = places();
    let mut out = Bits::default();
    // The last place each pair of bytes was seen at, and the one before each.
    let mut last = vec![usize::MAX; 0x1_0000];
    let mut before = vec![usize::MAX; d.len()];
    let pair = |i: usize| usize::from(d[i]) << 8 | usize::from(d[i + 1]);
    let mut at = 0;
    while at < d.len() {
        let most = ahead.min(d.len() - at);
        let (mut len, mut far) = (0, 0);
        if most > SHORT {
            let mut from = last[pair(at)];
            for _ in 0..200 {
                if from == usize::MAX || at - from > RING - ahead {
                    break;
                }
                let same = (0..most).take_while(|&i| d[from + i] == d[at + i]).count();
                if same > len {
                    (len, far) = (same, at - from);
                }
                from = before[from];
            }
        }
        let code = if len > SHORT { 255 - SHORT + len } else { usize::from(d[at]) };
        let mut path = vec![];
        let mut c = tree.up[code + tree.size];
        while c != tree.size - 1 {
            path.push(c % 2 == 1);
            c = tree.up[c];
        }
        path.into_iter().rev().for_each(|b| out.put(b));
        tree.seen(code);
        if len > SHORT {
            let (high, bits) = codes[(far - 1) >> 6];
            (0..bits).for_each(|i| out.put(high >> (7 - i) & 1 == 1));
            (0..6).rev().for_each(|i| out.put((far - 1) >> i & 1 == 1));
        } else {
            len = 1;
        }
        for i in at..(at + len).min(d.len().saturating_sub(1)) {
            before[i] = std::mem::replace(&mut last[pair(i)], i);
        }
        at += len;
    }
    out.bytes
}

/// Bits from the top of each byte down.
#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    n: usize,
}

impl Bits {
    fn put(&mut self, bit: bool) {
        if self.n % 8 == 0 {
            self.bytes.push(0);
        }
        if let Some(b) = self.bytes.last_mut().filter(|_| bit) {
            *b |= 0x80 >> (self.n % 8);
        }
        self.n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_and_back() {
        let mut x = 1u32;
        let noise: Vec<u8> = (0..90_000)
            .map(|i| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                if i % 700 < 300 { (x >> 16) as u8 } else { (i / 50) as u8 }
            })
            .collect();
        for ahead in [30, 60] {
            for d in [&noise[..], &noise[..1], b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab", b""] {
                assert!(unpack(&pack(d, ahead), ahead, d.len()) == d);
            }
        }
        // Cut short, it gives what there is.
        assert!(unpack(&pack(&noise, 60)[..500], 60, noise.len()).len() < 3000);
    }
}
