//! The Darkness II `CONTINUE.SAV`: two zeros, the CRC-32 of the unpacked data, then an LZF stream
//! XORed with a repeating key: a number of up to ten digits, and behind it the Steam account's
//! number and the file's name with their letters taken in turn. Worked out from public saves.
//!
//! The number and the last ten digits of the account come from the file: each digit turns one
//! byte in every 39 or so, and only the right one makes those bytes as common as the others are.
//! The sum tells whether all of them are right.

use super::bytes::u32_at;
use super::sums::crc32;
use super::wasteland3::{lzf_compress, lzf_inflate};

const HEAD: usize = 6;
const NAME: &[u8; 12] = b"CONTINUE.SAV";
/// Every Steam account's number starts like this and has 17 digits.
const STEAM: &[u8; 7] = b"7656119";
const DIGITS: usize = 17;
const LIMIT: usize = 64 << 20;
/// How the packed data starts: five bytes as they are, the first four of them a 19.
const START: [u8; 5] = [4, 19, 0, 0, 0];

fn turn(d: &[u8], key: &[u8]) -> Vec<u8> {
    d.iter().zip(key.iter().cycle()).map(|(a, b)| a ^ b).collect()
}

/// A key with a number of this many digits; a 0 stands for each digit that has to be found.
fn known(number: usize) -> Vec<u8> {
    let mut key = vec![0; number];
    for i in 0..DIGITS {
        key.push(STEAM.get(i).copied().unwrap_or(0));
        key.extend(NAME.get(i));
    }
    key
}

fn find_key(body: &[u8], number: usize) -> Vec<u8> {
    let mut key = known(number);
    // How common each byte is where the key is known.
    let mut seen = [1f64; 256];
    for (b, k) in body.iter().zip(key.iter().cycle()).filter(|(_, k)| **k != 0) {
        seen[usize::from(b ^ k)] += 1.0;
    }
    let weight = seen.map(f64::ln);
    let every = key.len();
    for (at, k) in key.iter_mut().enumerate().filter(|(_, k)| **k == 0) {
        let fits = |c: u8| body.iter().skip(at).step_by(every).map(|b| weight[usize::from(b ^ c)]).sum::<f64>();
        *k = (b'0'..=b'9').max_by(|a, b| fits(*a).total_cmp(&fits(*b))).unwrap_or(b'0');
    }
    key
}

pub fn open(d: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let body = d.get(HEAD..)?;
    if d[..2] != [0, 0] || body.len() < 1_000 || !START.iter().zip(body).all(|(a, b)| (a ^ b).is_ascii_digit()) {
        return None;
    }
    let sum = u32_at(d, 2)?;
    (START.len()..=10).rev().find_map(|number| {
        let key = find_key(body, number);
        let plain = lzf_inflate(&turn(body, &key), LIMIT).ok()?;
        (crc32(&plain) == sum).then_some((key, plain))
    })
}

pub fn pack(key: &[u8], plain: &[u8]) -> Vec<u8> {
    let mut out = vec![0, 0];
    out.extend(crc32(plain).to_le_bytes());
    out.extend(turn(&lzf_compress(plain), key));
    out
}

/// A save of an account that doesn't exist.
#[cfg(test)]
pub fn sample(plain: &[u8], number: &str) -> Vec<u8> {
    let mut key = known(number.len());
    let digits = number.bytes().chain(*b"0123456789");
    for (k, c) in key.iter_mut().filter(|k| **k == 0).zip(digits) {
        *k = c;
    }
    pack(&key, plain)
}
