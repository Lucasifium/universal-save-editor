//! Bloodstained: Ritual of the Night saves are an Unreal GVAS file XORed byte by byte with a
//! repeating counter: byte `i` is XORed with `(0x3A + i) mod 255`.
//!
//! The last 16 bytes are the MD5 of all the (scrambled) bytes before them.
//!
//! The key stream is as published by Bloodstained_RotN_SaveConverter (DarkMarkZX, MIT) and
//! bloodsaved (jeromydean, MIT).

fn key(i: usize) -> u8 {
    ((0x3A + i) % 255) as u8
}

fn xor(d: &[u8]) -> Vec<u8> {
    d.iter().enumerate().map(|(i, b)| b ^ key(i)).collect()
}

/// What stands around the GVAS file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Around {
    /// The bytes after its last property (four zeros and the checksum), in the clear.
    tail: Vec<u8>,
    /// Is the file scrambled? The game reads plain ones too.
    scrambled: bool,
    /// Do the last 16 bytes hold the MD5 of everything before them, as the file has it?
    summed: bool,
}

const SUM: usize = 16;

fn md5(d: &[u8]) -> [u8; SUM] {
    use md5::{Digest, Md5};
    Md5::digest(d).into()
}

fn summed(data: &[u8]) -> bool {
    data.split_last_chunk::<SUM>().is_some_and(|(body, sum)| md5(body) == *sum)
}

/// The GVAS file inside and what stands around it.
pub fn open(data: &[u8]) -> Option<(Vec<u8>, Around)> {
    if data.len() < 32 {
        return None;
    }
    if data.starts_with(b"GVAS") {
        // Without a checksum it is an Unreal save like any other.
        super::find_bytes(&data[..data.len().min(8192)], b"PBSaveGameData\0").filter(|_| summed(data))?;
        return parts(data.to_vec(), false, true);
    }
    let head: Vec<u8> = data[..4].iter().enumerate().map(|(i, b)| b ^ key(i)).collect();
    if head != b"GVAS" {
        return None;
    }
    parts(xor(data), true, summed(data))
}

fn parts(mut plain: Vec<u8>, scrambled: bool, summed: bool) -> Option<(Vec<u8>, Around)> {
    let n = [20usize, 16, 4, 0].into_iter().filter(|n| !summed || *n >= SUM).find(|n| plain.len().checked_sub(*n).is_some_and(|end| super::gvas::parse(&plain[..end]).is_ok()))?;
    let tail = plain.split_off(plain.len() - n);
    Some((plain, Around { tail, scrambled, summed }))
}

pub fn pack(plain: &[u8], around: &Around) -> Vec<u8> {
    let mut all = plain.to_vec();
    all.extend_from_slice(&around.tail);
    if around.scrambled {
        all = xor(&all);
    }
    if around.summed {
        let body = all.len() - SUM;
        let sum = md5(&all[..body]);
        all[body..].copy_from_slice(&sum);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xor_is_its_own_inverse() {
        let mut plain = b"GVAS".to_vec();
        plain.extend((0..600u32).map(|i| i as u8));
        assert_eq!(xor(&xor(&plain)), plain);
        assert_eq!(key(0), 0x3A);
        assert_eq!(key(197), 0);
    }
}
