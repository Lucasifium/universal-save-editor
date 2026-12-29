//! The checksums that saves of many games share.

/// The usual CRC-32, as zip and gzip have it.
pub(crate) fn crc32(d: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(d);
    c.sum()
}

/// CRC-32C (Castagnoli).
pub(crate) fn crc32c(d: &[u8]) -> u32 {
    const TABLE: [u32; 256] = lsb_table(0x82F6_3B78);
    !d.iter().fold(!0, |c, &b| (c >> 8) ^ TABLE[usize::from(c as u8 ^ b)])
}

/// The Adler-32 at the end of zlib data.
pub(crate) fn adler32(d: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in d.chunks(5552) {
        for &x in chunk {
            a += u32::from(x);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}

/// CRC-16 with the polynomial 0x1021, highest bit first, from `start`.
pub(crate) fn crc16_ccitt(start: u16, d: &[u8]) -> u16 {
    d.iter().fold(start, |c, &b| (0..8).fold(c ^ u16::from(b) << 8, |c, _| if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 }))
}

/// CRC-16 with the polynomial 0x8005, lowest bit first, from `start`.
pub(crate) fn crc16_arc(start: u16, d: &[u8]) -> u16 {
    d.iter().fold(start, |c, &b| (0..8).fold(c ^ u16::from(b), |c, _| if c & 1 != 0 { c >> 1 ^ 0xA001 } else { c >> 1 }))
}

const fn lsb_table(poly: u32) -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = (c >> 1) ^ (poly & (c & 1).wrapping_neg());
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

/// All bytes added up.
pub(crate) fn bytes_sum(d: &[u8]) -> u32 {
    d.iter().fold(0, |a, b| a.wrapping_add(u32::from(*b)))
}

/// CRC-32/BZIP2 (MSB-first, polynomial 0x04C11DB7), as XCOM uses.
pub(crate) fn crc32_bzip2(d: &[u8]) -> u32 {
    !crc32_msb(0xFFFF_FFFF, d)
}

/// The same MSB-first CRC-32 from register `c` and without any inversion.
pub(crate) fn crc32_msb(c: u32, d: &[u8]) -> u32 {
    static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut c = (i as u32) << 24;
            for _ in 0..8 {
                c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
            }
            *e = c;
        }
        t
    });
    d.iter().fold(c, |c, &b| (c << 8) ^ t[((c >> 24) as u8 ^ b) as usize])
}

/// CRC-32 with the 0xEDB88320 polynomial, from register `c` and without any inversion: what
/// the bit-by-bit loops `c ^= byte; 8 × c = (c >> 1) ^ (0xEDB88320 & -(c & 1))` give, worked a
/// byte at a time from a table.
pub(crate) fn crc32_raw(mut c: u32, d: &[u8]) -> u32 {
    const TABLE: [u32; 256] = lsb_table(0xEDB8_8320);
    for &b in d {
        c = (c >> 8) ^ TABLE[((c ^ u32::from(b)) & 0xFF) as usize];
    }
    c
}

/// CRC-16 with the polynomial 0x1021, most significant bit first, going on from `c`.
pub(crate) fn crc16(c: u16, d: &[u8]) -> u16 {
    d.iter().fold(c, |c, &b| (0..8).fold(c ^ u16::from(b) << 8, |c, _| if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn sums_give_their_check_values() {
        let d = b"123456789";
        assert_eq!((super::crc32(d), super::crc32c(d)), (0xCBF4_3926, 0xE306_9283));
        assert_eq!((super::crc16(!0, d), !super::crc16(!0, d)), (0x29B1, 0xD64E));
        assert_eq!((super::crc32_bzip2(d), super::crc32_msb(!0, d)), (0xFC89_1918, 0x0376_E6E7));
        assert_eq!((super::adler32(d), super::crc16_ccitt(0xFFFF, d), super::crc16_arc(0, d)), (0x091E_01DE, 0x29B1, 0xBB3D));
    }

    #[test]
    fn crc32_raw_matches_the_bitwise_loop() {
        let d: Vec<u8> = (0..5000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        for start in [0u32, 0x1F_3FFC, 0xFFFF_FFFF] {
            let mut c = start;
            for &b in &d {
                c ^= u32::from(b);
                for _ in 0..8 {
                    c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
                }
            }
            assert_eq!(super::crc32_raw(start, &d), c);
        }
        let mut z = flate2::Crc::new();
        z.update(&d);
        assert_eq!(!super::crc32_raw(!0, &d), z.sum());
    }
}
