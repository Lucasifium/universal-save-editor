//! Packing and unpacking whole zlib, gzip and raw deflate pieces of a save.

use flate2::{read, write, Compression};
use std::io::{Read, Write};

fn up_to(from: impl Read, packed: usize, limit: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(limit.min(packed.saturating_mul(4)));
    from.take((limit as u64).saturating_add(1)).read_to_end(&mut out).ok()?;
    (out.len() <= limit).then_some(out)
}

/// Unpacks zlib data that holds exactly `size` bytes.
pub fn unzlib(z: &[u8], size: usize) -> Option<Vec<u8>> {
    unzlib_up_to(z, size).filter(|out| out.len() == size)
}

/// Unpacks zlib data, unless it holds more than `limit` bytes.
pub fn unzlib_up_to(z: &[u8], limit: usize) -> Option<Vec<u8>> {
    up_to(read::ZlibDecoder::new(z), z.len(), limit)
}

/// Unpacks gzip data that holds exactly `size` bytes.
pub fn ungzip(z: &[u8], size: usize) -> Option<Vec<u8>> {
    ungzip_up_to(z, size).filter(|out| out.len() == size)
}

/// Unpacks gzip data, unless it holds more than `limit` bytes.
pub fn ungzip_up_to(z: &[u8], limit: usize) -> Option<Vec<u8>> {
    up_to(read::GzDecoder::new(z), z.len(), limit)
}

/// Unpacks raw deflate data, unless it holds more than `limit` bytes.
pub fn inflate_up_to(z: &[u8], limit: usize) -> Option<Vec<u8>> {
    up_to(read::DeflateDecoder::new(z), z.len(), limit)
}

/// Packs at `level` 0 to 9. Zlib's own default is 6.
pub fn zlib(d: &[u8], level: u32) -> Vec<u8> {
    let mut z = write::ZlibEncoder::new(Vec::new(), Compression::new(level));
    z.write_all(d).and_then(|()| z.finish()).expect("writing to memory")
}

pub fn gzip(d: &[u8], level: u32) -> Vec<u8> {
    let mut z = write::GzEncoder::new(Vec::new(), Compression::new(level));
    z.write_all(d).and_then(|()| z.finish()).expect("writing to memory")
}

pub fn deflate(d: &[u8], level: u32) -> Vec<u8> {
    let mut z = write::DeflateEncoder::new(Vec::new(), Compression::new(level));
    z.write_all(d).and_then(|()| z.finish()).expect("writing to memory")
}

fn small(d: &[u8], format: zopfli::Format) -> Vec<u8> {
    let options = zopfli::Options { iteration_count: 5.try_into().expect("not zero"), ..Default::default() };
    let mut out = vec![];
    zopfli::compress(options, format, d, &mut out).expect("writing to memory");
    out
}

/// Raw deflate data a few percent smaller than `deflate` at level 9, and much slower to make.
pub fn deflate_small(d: &[u8]) -> Vec<u8> {
    small(d, zopfli::Format::Deflate)
}

/// The same for zlib data.
pub fn zlib_small(d: &[u8]) -> Vec<u8> {
    small(d, zopfli::Format::Zlib)
}

/// One zstd frame with the length in its header and the data in a single segment, up to 128 MB. Trails through Daybreak,
/// Trails in the Sky 1st Chapter and Trails to Azure read no other kind.
pub fn zstd_frame(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = zstd::bulk::Compressor::new(3).map_err(|e| e.to_string())?;
    let window = data.len().max(1024).next_power_of_two().ilog2();
    if window <= 27 {
        z.set_parameter(zstd::zstd_safe::CParameter::WindowLog(window)).map_err(|e| e.to_string())?;
    }
    z.compress(data).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_what_it_packs_within_the_limit() {
        let d = [&b"gold and silver, "[..]; 40].concat();
        for level in [1, 6, 9] {
            let (z, g) = (zlib(&d, level), gzip(&d, level));
            assert_eq!((unzlib(&z, d.len()).as_ref(), ungzip(&g, d.len()).as_ref()), (Some(&d), Some(&d)));
            assert_eq!((unzlib(&z, d.len() - 1), unzlib(&z, d.len() + 1), ungzip(&g, d.len() + 1)), (None, None, None));
            assert_eq!((unzlib_up_to(&z, d.len() + 1).as_ref(), unzlib_up_to(&z, d.len() - 1)), (Some(&d), None));
            let r = deflate(&d, level);
            assert_eq!((inflate_up_to(&r, d.len()).as_ref(), inflate_up_to(&r, d.len() - 1)), (Some(&d), None));
            assert_eq!((ungzip_up_to(&g, usize::MAX).as_ref(), ungzip_up_to(&g, 3)), (Some(&d), None));
            let mut plain = Vec::new();
            read::DeflateDecoder::new(&deflate(&d, level)[..]).read_to_end(&mut plain).unwrap();
            assert_eq!(plain, d);
        }
        assert_eq!(unzlib(&zlib_small(&d), d.len()).as_ref(), Some(&d));
        assert_eq!((unzlib(&zlib(&d, 6)[..20], d.len()), unzlib(b"plain", 5)), (None, None));
    }
}
