//! What every reader of a save shares: numbers, checksums, packed data and the tree of values.

pub mod bytes;
pub mod fields;
pub mod spans;
pub mod sums;
pub mod text_spots;
pub mod text_values;
pub mod zlib;

use crate::tree::TreeDoc;

/// Tells whether a file is of one format, and reads it.
pub type Format = (fn(&[u8]) -> bool, fn(&[u8]) -> Result<TreeDoc, String>);

/// Shown with a save that carries a check only the account's own copy of the game can write.
pub const LOCKED_TO_ACCOUNT: &str = crate::i18n::tx("This save was made with Games for Windows - Live and is locked to an account, so it can only be viewed.");

/// The most bytes `packed` packed bytes can hold, with room to spare: LZ4 and LZO give at most
/// a few hundred bytes for one. A larger plain size in a header is damage, and making room for
/// it could ask for gigabytes, which stops the program.
pub fn plain_limit(packed: usize) -> usize {
    packed.saturating_mul(1024).saturating_add(1 << 20)
}

/// Unpacks one LZ4 block that says it holds `size` bytes.
pub fn lz4_block(packed: &[u8], size: usize) -> Option<Vec<u8>> {
    if size > plain_limit(packed.len()) {
        return None;
    }
    lz4_flex::block::decompress(packed, size).ok()
}

pub use sums::{adler32, crc16_arc, crc16_ccitt, crc32, crc32_bzip2, crc32_msb, crc32_raw, crc32c};

/// Where `needle` first appears in `hay`: `hay.windows(needle.len()).position(|w| w == needle)`, but faster.
pub fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    assert!(!needle.is_empty(), "nothing to search for");
    memchr::memmem::find(hay, needle)
}

#[cfg(test)]
mod helper_tests {
    /// A header naming a plain size the packed data can't hold is refused before room for it is
    /// made (running out of memory there would stop the program).
    #[test]
    fn impossible_unpacked_sizes_are_refused() {
        let plain = vec![7u8; 3_000_000];
        let packed = lz4_flex::block::compress(&plain);
        assert_eq!(super::lz4_block(&packed, plain.len()).as_deref(), Some(&plain[..]));
        assert!(super::lz4_block(&packed[..100], u32::MAX as usize).is_none());
        assert!(super::lz4_block(&packed, usize::MAX).is_none());
        assert_eq!(super::plain_limit(usize::MAX), usize::MAX);
    }

    #[test]
    fn find_bytes_matches_windows() {
        let hay: Vec<u8> = (0..3000u32).map(|i| b"abcab\0zabq"[(i.wrapping_mul(2_654_435_761) >> 20) as usize % 10]).collect();
        for needle in [&b"a"[..], b"ab", b"abc", b"zab\0", b"cabab", b"abcabc", b"\0\0\0", b"q", b"bz", b"qq", b"x"] {
            for from in [0, 1, 7, 8, 9, 2990, 2995, 2999, 3000] {
                let h = &hay[from..];
                assert_eq!(super::find_bytes(h, needle), h.windows(needle.len()).position(|w| w == needle), "{needle:?} from {from}");
            }
        }
        assert_eq!(super::find_bytes(b"xxxxxxxxxxxxxxxxxxxxxxxxxxxab", b"ab"), Some(27));
    }
}
