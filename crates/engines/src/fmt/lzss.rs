//! LZSS with a 4 KiB ring of zeros: a flag byte for every eight items (low bit first), where 1 is
//! a literal byte and 0 a pair of bytes, a 12-bit place in the ring and a 4-bit length of 3 to 18.
//! Games differ in where the ring is first written (`start`).

const RING: usize = 4096;

/// The first `size` bytes, or `None` when the stream ends early.
pub fn unpack(s: &[u8], size: usize, start: usize) -> Option<Vec<u8>> {
    let mut ring = [0u8; RING];
    let mut w = start;
    // Every two bytes give 18 at most, so a made-up size can't ask for much memory.
    let mut out = Vec::with_capacity(size.min(s.len() * 9));
    let mut i = 0;
    while i < s.len() && out.len() < size {
        let flags = s[i];
        i += 1;
        for bit in 0..8 {
            if i >= s.len() || out.len() >= size {
                break;
            }
            if flags >> bit & 1 == 1 {
                let c = s[i];
                i += 1;
                out.push(c);
                ring[w] = c;
                w = (w + 1) % RING;
            } else {
                let (a, b) = (s[i] as usize, *s.get(i + 1)? as usize);
                i += 2;
                let pos = a | ((b & 0xf0) << 4);
                for j in 0..(b & 0xf) + 3 {
                    let c = ring[(pos + j) % RING];
                    out.push(c);
                    ring[w] = c;
                    w = (w + 1) % RING;
                }
            }
        }
    }
    (out.len() == size).then_some(out)
}

/// Packs with a greedy match search over the last 4 KiB (matches stay inside bytes already written).
pub fn pack(data: &[u8], start: usize) -> Vec<u8> {
    let mut body = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let at = body.len();
        body.push(0);
        let mut flags = 0u8;
        for bit in 0..8 {
            if i >= data.len() {
                break;
            }
            let (mut best, mut at_pos) = (0usize, 0usize);
            for p in i.saturating_sub(RING - 1)..i {
                let mut n = 0;
                while n < 18 && i + n < data.len() && data[p + n] == data[i + n] {
                    n += 1;
                }
                if n > best {
                    best = n;
                    at_pos = p;
                    if n == 18 {
                        break;
                    }
                }
            }
            if best >= 3 {
                let ring = (at_pos + start) % RING;
                body.push(ring as u8);
                body.push((((ring >> 4) & 0xf0) | (best - 3)) as u8);
                i += best;
            } else {
                flags |= 1 << bit;
                body.push(data[i]);
                i += 1;
            }
        }
        body[at] = flags;
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_and_unpacks() {
        let data: Vec<u8> = (0..9000u32).map(|i| (i * i / 7 % 13) as u8).chain([5; 300]).collect();
        for start in [0xfee, 0xff0] {
            let z = pack(&data, start);
            assert!(z.len() < data.len());
            assert_eq!(unpack(&z, data.len(), start).unwrap(), data);
            assert!(unpack(&z[..z.len() - 3], data.len(), start).is_none());
        }
        assert_eq!(unpack(&[], 0, 0xff0), Some(vec![]));
        assert_eq!(unpack(&[0, 1], 3, 0xff0), None);
    }
}
