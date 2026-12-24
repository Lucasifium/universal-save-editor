//! Life is Strange: Before the Storm saves (`Data.Save`, `Header.Save`, `PrefData.Save`): four
//! bytes 51 37 6E AA, the MD5 of the plain text, then the text with a 32-byte key laid over it
//! again and again (each byte XORed). The text is JSON: the episodes and their state, every
//! checkpoint with its choices, the items and the current objective.

use md5::{Digest, Md5};
use std::sync::Arc;

const SIGN: [u8; 4] = [0x51, 0x37, 0x6E, 0xAA];
const HEAD: usize = 20;
const KEY: [u8; 32] = [
    0xAA, 0x11, 0x23, 0x34, 0x32, 0x21, 0xE8, 0x3B, 0xBA, 0x12, 0x24, 0x35, 0x42, 0x31, 0xF8, 0x5B, 0xCA, 0x13, 0x25, 0x36, 0x52, 0xA1, 0x08, 0x7B, 0xDA,
    0x14, 0x26, 0x37, 0x62, 0xC1, 0x78, 0x9B,
];
/// A finished game is about 2 MB.
const MOST: usize = 1 << 27;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    file: Arc<Vec<u8>>,
    text: Arc<Vec<u8>>,
}

fn flip(d: &[u8]) -> Vec<u8> {
    d.iter().zip(KEY.iter().cycle()).map(|(b, k)| b ^ k).collect()
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    if !d.starts_with(&SIGN) || d.len() <= HEAD || d.len() > MOST {
        return None;
    }
    let text = flip(&d[HEAD..]);
    if Md5::digest(&text)[..] != d[4..HEAD] || !text.trim_ascii_start().starts_with(b"{") {
        return None;
    }
    Some((Packed { file: Arc::new(d.to_vec()), text: Arc::new(text.clone()) }, text))
}

fn pack(text: &[u8]) -> Vec<u8> {
    [&SIGN[..], &Md5::digest(text)[..], &flip(text)].concat()
}

pub fn close(p: &Packed, text: &[u8]) -> Vec<u8> {
    if text == p.text.as_slice() {
        return (*p.file).clone();
    }
    pack(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_and_packs_again() {
        let json = br#"{"episodes":[{"episodeState":"kFinished","name":"E1"}],"timeInGame":33556}"#;
        let d = pack(json);
        let (p, text) = open(&d).unwrap();
        assert_eq!(text, json);
        assert_eq!(close(&p, &text), d);
        let more = String::from_utf8(json.to_vec()).unwrap().replace("kFinished", "kInProgress");
        assert_eq!(open(&close(&p, more.as_bytes())).unwrap().1, more.as_bytes());
        assert_eq!(crate::formats::decode(&d).layers.len(), 1);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = pack(br#"{"a":1}"#);
        for end in 0..d.len() {
            assert!(open(&d[..end]).is_none());
        }
        for i in 0..d.len() {
            let mut bad = d.clone();
            bad[i] ^= 1;
            assert!(open(&bad).is_none(), "byte {i}");
        }
    }
}
