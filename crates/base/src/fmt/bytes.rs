//! Reading and writing numbers at a place in a save. The names say how the bytes are ordered
//! (little-endian unless they say `be`) and what happens past the end of the data:
//! `u32_at` gives nothing, `le32` panics, and `le32_or_0` gives 0.

macro_rules! readers {
    ($($at:ident $from:ident $t:ident;)*) => {$(
        pub fn $at(d: &[u8], at: usize) -> Option<$t> {
            let end = at.checked_add(size_of::<$t>())?;
            Some($t::$from(d.get(at..end)?.try_into().ok()?))
        }
    )*};
}

macro_rules! take_numbers {
    ($($t:ident)*) => {$(
        fn $t(&mut self) -> Option<$t> {
            Some($t::from_le_bytes(self.take(size_of::<$t>())?.try_into().ok()?))
        }
    )*};
}

readers! {
    u16_at from_le_bytes u16;
    i16_at from_le_bytes i16;
    u32_at from_le_bytes u32;
    i32_at from_le_bytes i32;
    u64_at from_le_bytes u64;
    f32_at from_le_bytes f32;
    u32_be_at from_be_bytes u32;
    i16_be_at from_be_bytes i16;
    i32_be_at from_be_bytes i32;
}

/// A 32-bit number used as a place or a length.
pub fn size_at(d: &[u8], at: usize) -> Option<usize> {
    u32_at(d, at).map(|n| n as usize)
}

pub fn size_be_at(d: &[u8], at: usize) -> Option<usize> {
    u32_be_at(d, at).map(|n| n as usize)
}

/// A 16-bit number used as a place or a length.
pub fn size16_at(d: &[u8], at: usize) -> Option<usize> {
    u16_at(d, at).map(usize::from)
}

pub fn size16_be_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?).into())
}

pub fn le16(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

pub fn le32(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

pub fn le64(d: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(std::array::from_fn(|i| d[at + i]))
}

pub fn be32(d: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

pub fn le16_or_0(d: &[u8], at: usize) -> u16 {
    u16_at(d, at).unwrap_or(0)
}

pub fn le32_or_0(d: &[u8], at: usize) -> u32 {
    u32_at(d, at).unwrap_or(0)
}

pub fn be16_or_0(d: &[u8], at: usize) -> u16 {
    size16_be_at(d, at).map_or(0, |n| n as u16)
}

pub fn be32_or_0(d: &[u8], at: usize) -> u32 {
    u32_be_at(d, at).unwrap_or(0)
}

pub fn put16(d: &mut [u8], at: usize, v: u16) {
    d[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

pub fn put32(d: &mut [u8], at: usize, v: u32) {
    d[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// Reads values one after the other. A reader says what it reads and where it is, and stays
/// where it is when the data ends too early.
pub trait ReadBytes<'a> {
    fn place(&mut self) -> (&'a [u8], &mut usize);

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (d, at) = self.place();
        let part = d.get(*at..at.checked_add(n)?)?;
        *at += n;
        Some(part)
    }

    fn skip(&mut self, n: usize) -> Option<()> {
        self.take(n).map(|_| ())
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    take_numbers! { u16 i16 u32 i32 u64 i64 f32 f64 }
}

/// Up to `max` little-endian UTF-16 letters, as far as the first zero.
pub fn utf16_text(d: &[u8], at: usize, max: usize) -> String {
    let letters = d[at..at + max * 2].chunks_exact(2).map(|c| le16(c, 0)).take_while(|c| *c != 0);
    char::decode_utf16(letters).map(|c| c.unwrap_or('?')).collect()
}

/// The number `width` bits long that starts `at` bits in, the highest bit first (Nintendo 64
/// saves that give every value only as many bits as it needs).
pub fn bits_at(d: &[u8], at: usize, width: usize) -> u32 {
    (at..at + width).fold(0, |n, i| n << 1 | u32::from(d[i / 8] >> (7 - i % 8) & 1))
}

pub fn put_bits_at(d: &mut [u8], at: usize, width: usize, n: u32) {
    for (k, i) in (at..at + width).enumerate() {
        let on = n >> (width - 1 - k) & 1;
        d[i / 8] = d[i / 8] & !(0x80 >> (i % 8)) | (on as u8) << (7 - i % 8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_byte_orders_and_stops_at_the_end() {
        let d = [1, 2, 3, 4, 5, 6, 7, 0x88];
        assert_eq!((u16_at(&d, 0), u32_at(&d, 1), u64_at(&d, 0)), (Some(0x0201), Some(0x0504_0302), Some(0x8807_0605_0403_0201)));
        assert_eq!((i16_at(&d, 6), i32_at(&d, 4), i16_be_at(&d, 6)), (Some(-0x77F9), Some(-0x77F8_F9FB), Some(0x0788)));
        assert_eq!((u32_be_at(&d, 0), i32_be_at(&d, 0), size_be_at(&d, 0)), (Some(0x0102_0304), Some(0x0102_0304), Some(0x0102_0304)));
        assert_eq!((size_at(&d, 0), size16_at(&d, 0), size16_be_at(&d, 0)), (Some(0x0403_0201), Some(0x0201), Some(0x0102)));
        assert_eq!((le16(&d, 0), le32(&d, 0), le64(&d, 0), be32(&d, 0)), (0x0201, 0x0403_0201, 0x8807_0605_0403_0201, 0x0102_0304));
        assert_eq!(f32_at(&1.5f32.to_le_bytes(), 0), Some(1.5));
        for past in [5, 8, usize::MAX] {
            assert_eq!((u32_at(&d, past), size_at(&d, past), le32_or_0(&d, past), be32_or_0(&d, past)), (None, None, 0, 0));
        }
        assert_eq!((u16_at(&d, 7), le16_or_0(&d, 7), be16_or_0(&d, 7), be16_or_0(&d, 0)), (None, 0, 0, 0x0102));
    }

    #[test]
    fn writes_only_its_own_bytes() {
        let mut d = [9; 8];
        put16(&mut d, 1, 0x0201);
        put32(&mut d, 4, 0x0403_0201);
        assert_eq!(d, [9, 1, 2, 9, 1, 2, 3, 4]);
    }

    #[test]
    fn values_are_read_one_after_the_other() {
        struct R<'a>(&'a [u8], usize);
        impl<'a> ReadBytes<'a> for R<'a> {
            fn place(&mut self) -> (&'a [u8], &mut usize) {
                (self.0, &mut self.1)
            }
        }
        let mut r = R(&[1, 2, 0, 9, 9, 255, 255, 255, 255, 7], 0);
        assert_eq!((r.u8(), r.u16(), r.skip(2), r.i32()), (Some(1), Some(2), Some(()), Some(-1)));
        assert_eq!((r.u32(), r.1, r.take(usize::MAX), r.take(1)), (None, 9, None, Some(&[7][..])));
    }
}
