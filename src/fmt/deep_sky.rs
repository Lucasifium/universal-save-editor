//! Deep Sky Derelicts saves (`SavedGame_<N>.sav`): `SDSD`, a version, the title, time and place
//! for the menu, filled up with zeros to 256 bytes, then a gzip stream of an Odin object.

use flate2::{bufread::GzDecoder, write::GzEncoder, Compression};
use std::io::{Read, Write};

const HEAD: usize = 256;
const MOST: u64 = 1 << 28;

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    if !d.starts_with(b"SDSD\x03") {
        return None;
    }
    let mut rest = d.get(HEAD..)?;
    let mut out = vec![];
    // The end of the stream is checked against its CRC-32 and length.
    let n = GzDecoder::new(&mut rest).take(MOST).read_to_end(&mut out).ok()? as u64;
    (n < MOST && rest.is_empty()).then_some(out)
}

pub fn pack(old: &[u8], d: &[u8]) -> Result<Vec<u8>, String> {
    let head = old.get(..HEAD).ok_or("the save is cut off")?;
    let mut z = GzEncoder::new(head.to_vec(), Compression::default());
    z.write_all(d).map_err(|e| e.to_string())?;
    z.finish().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_and_packs() {
        let mut head = b"SDSD\x03\x04Crew".to_vec();
        head.resize(HEAD, 0);
        let d = pack(&head, b"some data").unwrap();
        assert_eq!(open(&d).unwrap(), b"some data");
        let new = pack(&d, b"other").unwrap();
        assert_eq!((open(&new).unwrap(), &new[..HEAD]), (b"other".to_vec(), &head[..]));
        for i in 0..d.len() {
            assert!(open(&d[..i]).is_none());
        }
        assert!(open(&[&d[..], b"x"].concat()).is_none());
    }
}
