//! Goat Simulator 3 saves (`PlayerGoatSave.sav`): eight fixed bytes, the size of the plain data
//! and of the encrypted data, then AES-256 (each block on its own, padded the PKCS#7 way) over a
//! zlib stream that holds an Unreal Engine save. Layout and key from save-decrypters (GPL-3.0).

use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use aes::{Aes256, Block};
use std::io::{Read, Write};

const MAGIC: [u8; 8] = [0x1A, 0x47, 0x77, 0x92, 0x4F, 0x98, 0xF2, 0x82];
const HEAD: usize = 16;
#[rustfmt::skip]
const KEY: [u8; 32] = [
    0x4C, 0x08, 0x54, 0x71, 0x3A, 0x51, 0xA1, 0x04, 0xFE, 0x9B, 0x1F, 0x75, 0x22, 0x75, 0xD2, 0x36,
    0x4F, 0x60, 0x06, 0x44, 0xB6, 0xDE, 0x4F, 0x54, 0x73, 0xDB, 0x5B, 0x92, 0x27, 0x3E, 0xC0, 0xAF,
];

fn u32_at(d: &[u8], at: usize) -> usize {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize
}

/// The Unreal Engine save inside, if the file is one of these.
pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let body = d.strip_prefix(&MAGIC)?.get(HEAD - MAGIC.len()..)?;
    let size = u32_at(d, 8);
    if body.is_empty() || body.len() % 16 != 0 || body.len() != u32_at(d, 12) || size > 256 << 20 {
        return None;
    }
    let c = Aes256::new(&KEY.into());
    let mut z = body.to_vec();
    z.chunks_exact_mut(16).for_each(|b| c.decrypt_block(Block::from_mut_slice(b)));
    let pad = usize::from(*z.last()?);
    if !(1..=16).contains(&pad) {
        return None;
    }
    z.truncate(z.len() - pad);
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(&z[..]).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size).then_some(out)
}

pub fn close(plain: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(plain).map_err(|e| e.to_string())?;
    let mut z = z.finish().map_err(|e| e.to_string())?;
    let pad = 16 - z.len() % 16;
    z.resize(z.len() + pad, pad as u8);
    let c = Aes256::new(&KEY.into());
    z.chunks_exact_mut(16).for_each(|b| c.encrypt_block(Block::from_mut_slice(b)));
    let size = |n: usize| u32::try_from(n).map(u32::to_le_bytes).map_err(|_| "The save is too big".to_string());
    let mut out = MAGIC.to_vec();
    out.extend(size(plain.len())?);
    out.extend(size(z.len())?);
    out.extend(z);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_what_it_closes() {
        for n in [0usize, 5, 16, 5000] {
            let plain: Vec<u8> = (0..n).map(|i| (i * 7 % 251) as u8).collect();
            let d = close(&plain).unwrap();
            assert_eq!(open(&d).unwrap(), plain);
            assert!(open(&d[..d.len() - 1]).is_none());
        }
        let mut d = close(b"GVAS").unwrap();
        d[0] ^= 1;
        assert!(open(&d).is_none());
        assert!(open(&MAGIC).is_none());
    }
}
