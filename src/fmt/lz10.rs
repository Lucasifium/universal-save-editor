//! LZ10, the packing the BIOS of the Game Boy Advance and the DS reads: 0x10 and the unpacked
//! length in three bytes, then a byte of flags before every eight items. An item is one byte, or
//! a copy of 3 to 18 bytes from up to 4 KB back.

const ID: u8 = 0x10;
const SHORTEST: usize = 3;
const LONGEST: usize = 18;
const FURTHEST: usize = 0x1000;
/// Video memory is written two bytes at a time, so a copy never starts one byte back.
const NEAREST: usize = 2;

/// `size`: what it has to unpack to.
pub fn unpack(d: &[u8], size: usize) -> Option<Vec<u8>> {
    let head = d.get(..4)?;
    if head[0] != ID || usize::from(head[1]) | usize::from(head[2]) << 8 | usize::from(head[3]) << 16 != size {
        return None;
    }
    let (mut out, mut at) = (Vec::with_capacity(size), 4);
    while out.len() < size {
        let flags = *d.get(at)?;
        at += 1;
        for bit in (0..8).rev() {
            if out.len() == size {
                break;
            }
            if flags >> bit & 1 == 0 {
                out.push(*d.get(at)?);
                at += 1;
                continue;
            }
            let (a, b) = (usize::from(*d.get(at)?), usize::from(*d.get(at + 1)?));
            at += 2;
            let from = out.len().checked_sub(((a & 15) << 8 | b) + 1)?;
            for i in from..from + (a >> 4) + SHORTEST {
                out.push(out[i]);
            }
        }
    }
    (out.len() == size).then_some(out)
}

pub fn pack(d: &[u8]) -> Vec<u8> {
    let size = d.len().to_le_bytes();
    let mut out = vec![ID, size[0], size[1], size[2]];
    // The last place each three bytes were seen, and for every place the one before it.
    let mut last = std::collections::HashMap::<[u8; SHORTEST], usize>::new();
    let mut before = vec![usize::MAX; d.len()];
    let (mut at, mut seen, mut flags, mut items) = (0, 0, 0, 0);
    while at < d.len() {
        if items % 8 == 0 {
            flags = out.len();
            out.push(0);
        }
        while seen + SHORTEST <= d.len() && seen <= at {
            let key = [d[seen], d[seen + 1], d[seen + 2]];
            before[seen] = last.insert(key, seen).unwrap_or(usize::MAX);
            seen += 1;
        }
        let room = LONGEST.min(d.len() - at);
        let (mut len, mut from, mut try_at) = (0, 0, before[at]);
        while try_at != usize::MAX && at - try_at <= FURTHEST && len < room {
            let same = (0..room).take_while(|i| d[try_at + i] == d[at + i]).count();
            if same > len && at - try_at >= NEAREST {
                (len, from) = (same, try_at);
            }
            try_at = before[try_at];
        }
        if len >= SHORTEST {
            let back = at - from - 1;
            out[flags] |= 0x80 >> (items % 8);
            out.push(((len - SHORTEST) << 4 | back >> 8) as u8);
            out.push(back as u8);
            at += len;
        } else {
            out.push(d[at]);
            at += 1;
        }
        items += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_and_unpacks() {
        let mixed: Vec<u8> = (0..9000u32).map(|i| if i % 700 < 300 { 0 } else { (i * i >> 5) as u8 }).collect();
        for d in [&b""[..], b"a", b"abcabcabcabcabcabcabcabcabcd", &[7; 5000], &mixed] {
            let packed = pack(d);
            assert_eq!(unpack(&packed, d.len()).as_deref(), Some(d));
            assert!(unpack(&packed, d.len() + 1).is_none());
        }
        assert!(pack(&[0; 5000]).len() < 700);
        // A copy from before the start, and a stream that ends too early.
        assert!(unpack(&[ID, 4, 0, 0, 0x80, 0x10, 5], 4).is_none());
        assert!(unpack(&[ID, 4, 0, 0, 0, 1], 4).is_none());
    }
}
