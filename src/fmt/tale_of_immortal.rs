//! Tale of Immortal `.cache` files: a fixed 21-byte header, then a gzip stream whose bytes are
//! each raised by a byte of a repeating 23-byte key (counted from the end of the header). Inside
//! is JSON: the characters of the world, the map, the sects, the log, the settings.
//!
//! The key, the header and the meaning of the character fields are as published by ggse
//! (godcong, MIT).
//!
//! Opening returns the gzip stream, which the next layer unpacks.

const KEY: &[u8; 23] = b"5:.A%KL;,.?<aH._=-/DF4s";
/// `2a;ad.,&fSf^SX.,:12@D` with every byte XORed with 3.
const HEAD: &[u8; 21] = b"1b8bg-/%ePe]P[-/921CG";

pub fn open(data: &[u8]) -> Option<Vec<u8>> {
    let body = data.strip_prefix(HEAD)?;
    let plain: Vec<u8> = body.iter().enumerate().map(|(i, b)| b.wrapping_sub(KEY[i % KEY.len()])).collect();
    // A gzip stream with deflate and no reserved flags.
    (plain.len() > 18 && plain[..3] == [0x1F, 0x8B, 8] && plain[3] & 0xE0 == 0).then_some(plain)
}

pub fn pack(gzip: &[u8]) -> Vec<u8> {
    let mut out = HEAD.to_vec();
    out.extend(gzip.iter().enumerate().map(|(i, b)| b.wrapping_add(KEY[i % KEY.len()])));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(json: &str) -> Vec<u8> {
        pack(&crate::fmt::zlib::gzip(json.as_bytes(), 6))
    }

    #[test]
    fn header_is_the_published_inner_key() {
        let inner = b"2a;ad.,&fSf^SX.,:12@D";
        assert!(inner.iter().zip(HEAD).all(|(a, b)| a ^ 3 == *b));
    }

    #[test]
    fn opens_and_packs_back_the_same_bytes() {
        let file = sample(r#"{"allUnit":{"a1":{"q":{"q":["Li","Mei"],"l":130,"z":150}}},"curUnitIndexNum":3}"#);
        let gz = open(&file).unwrap();
        assert_eq!(pack(&gz), file);
        let json = crate::fmt::zlib::ungzip_up_to(&gz, 1 << 20).unwrap();
        assert!(json.starts_with(b"{\"allUnit\""));
    }

    #[test]
    fn edits_survive_a_round_trip_through_the_layers() {
        use crate::formats::{decode, encode, Content, Layer};
        let file = sample(r#"{"allUnit":{"a1":{"q":{"l":130,"z":150}}},"curUnitIndexNum":3}"#);
        let mut d = decode(&file);
        assert!(matches!(d.layers.as_slice(), [Layer::TaleOfImmortal, Layer::Gzip]), "{:?}", d.layers);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), file, "unchanged save written back as it was");
        let Content::Json { value, .. } = &mut d.content else { panic!("not JSON") };
        *value.pointer_mut("/allUnit/a1/q/l").unwrap() = 150.into();
        let out = encode(&d.layers, &d.content).unwrap();
        let back = crate::fmt::zlib::ungzip_up_to(&open(&out).unwrap(), 1 << 20).unwrap();
        assert!(String::from_utf8(back).unwrap().contains("\"l\":150"));
    }

    #[test]
    fn other_files_are_left_alone() {
        assert!(open(b"1b8bg-/%ePe]P[-/921CG").is_none());
        assert!(open(&crate::fmt::zlib::gzip(b"{}", 6)).is_none());
        assert!(open(b"{\"allUnit\":{}}").is_none());
    }
}
