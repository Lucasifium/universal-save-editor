//! Helpers shared by the console and handheld save formats built on `fields::Builder`.

use super::fields::{Builder, Kind};

/// An editable yes/no bit of the byte at `at` (shown as a drop-down).
pub fn flag(b: &mut Builder, path: &[&str], at: usize, bit: u32) {
    b.pick_bits(path, at, Kind::U8, bit, 1, &[("No".to_string(), 0), ("Yes".to_string(), 1)]);
}

/// Sum of the bytes in `d[from..to]`.
pub fn byte_sum(d: &[u8], from: usize, to: usize) -> u32 {
    d[from..to].iter().map(|&x| x as u32).sum()
}
