//! Luminous Arc on the DS. The file is a row of records of 0x3100 bytes that are written one after
//! the other: a mark, a number that grows with each, what the record is, and at 0x20 its values
//! with a checksum after them. A saved game is the newest record of its slot; what the menu shows
//! of all three is a record of its own.

use super::bytes::{le16, le32, put32};
use super::fields::Checksum;
use super::layouts::{Layout, Open};

pub const KIND: &str = "Luminous Arc save";
const MARK: &[u8] = &[0xEF, 0xBE, 0x49, 0x46, 3, 0, 1, 0];
const RECORD: usize = 0x3100;
const VALUES: usize = 0x20;
const SLOTS: usize = 3;
const MENU: u16 = 1;
/// Where the checksum is: in a saved game, in one saved during a battle and in the menu's record.
const ENDS: [usize; 3] = [0x1D74, 0x29DC, 0x70];
const SIZE: usize = 0x20;
const MONEY: usize = 8;
const MENU_MONEY: usize = 0x2C;
const MENU_STEP: usize = 0x18;

pub const LAYOUTS: &[Layout] = &[Layout {
    kind: KIND,
    text: "#Slot|20|3\nGeneral>Money|8|u32|0..9999999\n",
    open,
    put: Some(put),
    used: |d| d.iter().take(SIZE).any(|x| *x != 0),
    checksum: Checksum::None,
    note: "",
}];

/// The u16s added up, with what doesn't fit in 16 bits added back in.
fn sum(d: &[u8]) -> u32 {
    let mut n: u32 = d.chunks_exact(2).map(|x| u32::from(le16(x, 0))).sum();
    while n > 0xFFFF {
        n = (n & 0xFFFF) + (n >> 16);
    }
    n
}

/// The place of the checksum.
fn end(r: &[u8]) -> Option<usize> {
    ENDS.into_iter().find(|&at| sum(&r[VALUES..at]) == le32(r, at))
}

/// Where the newest good record starts that `which` picks by what it is.
fn newest(d: &[u8], which: impl Fn(u16) -> bool) -> Option<usize> {
    let records = d.chunks_exact(RECORD).enumerate().filter(|(_, r)| r.starts_with(MARK) && which(le16(r, 12)) && end(r).is_some());
    records.max_by_key(|(_, r)| le32(r, 8)).map(|(i, _)| i * RECORD)
}

fn slot(d: &[u8], i: usize) -> Option<usize> {
    newest(d, |what| what != MENU && usize::from(what & 0xF) == i + 1)
}

fn open(d: &[u8]) -> Option<Open<'_>> {
    let mut data = vec![0; SLOTS * SIZE];
    let mut any = false;
    for (i, plain) in data.chunks_exact_mut(SIZE).enumerate() {
        if let Some(at) = slot(d, i) {
            plain.copy_from_slice(&d[at + VALUES..at + VALUES + SIZE]);
            any = true;
        }
    }
    any.then(|| Open { data: data.into(), base: 0, big_endian: false, without: &[] })
}

fn put(file: &[u8], plain: &[u8]) -> Vec<u8> {
    let mut out = file.to_vec();
    for (i, plain) in plain.chunks_exact(SIZE).enumerate() {
        let money = le32(plain, MONEY);
        let Some(at) = slot(file, i).filter(|at| le32(file, at + VALUES + MONEY) != money) else { continue };
        write(&mut out[at..at + RECORD], VALUES + MONEY, money);
        if let Some(at) = newest(file, |what| what == MENU) {
            write(&mut out[at..at + RECORD], MENU_MONEY + i * MENU_STEP, money);
        }
    }
    out
}

fn write(r: &mut [u8], at: usize, n: u32) {
    if let Some(end) = end(r) {
        put32(r, at, n);
        let sum = sum(&r[VALUES..end]);
        put32(r, end, sum);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(d: &mut [u8], place: usize, number: u32, what: u32, end: usize, values: &[(usize, u32)]) {
        let r = &mut d[place * RECORD..(place + 1) * RECORD];
        r[..end].fill(0);
        r[..8].copy_from_slice(MARK);
        put32(r, 8, number);
        put32(r, 12, what);
        for (at, n) in values {
            put32(r, *at, *n);
        }
        let sum = sum(&r[VALUES..end]);
        put32(r, end, sum);
    }

    #[test]
    fn money_changes_in_the_newest_record_and_the_menu() {
        let mut d = vec![0xFF; 0x40000];
        record(&mut d, 1, 7, 0x13, ENDS[0], &[(0x20, 1), (0x28, 500)]);
        record(&mut d, 2, 9, 0x13, ENDS[0], &[(0x20, 1), (0x28, 700)]);
        record(&mut d, 3, 8, 0x601, ENDS[1], &[(0x20, 1), (0x28, 900)]);
        record(&mut d, 4, 10, 1, ENDS[2], &[(0x20, 1), (0x2C, 900), (0x5C, 700)]);
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.view.pointer("/Slot 3/General/Money")), (KIND, Some(&700.into())));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Slot 3/General/Money", 1_234_567.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[..2 * RECORD], d[..2 * RECORD]);
        let r = &out[4 * RECORD..];
        assert_eq!((le32(r, 0x2C), le32(r, 0x5C), sum(&r[VALUES..0x70])), (900, 1_234_567, le32(r, 0x70)));
        assert_eq!(reader::fmt::parse_binary(&out).unwrap().view.pointer("/Slot 3/General/Money"), Some(&1_234_567.into()));
        crate::edit_fuzz::edits_hold("game.sav", &d, 5);
        d[2 * RECORD + 0x40] ^= 1;
        assert_eq!(slot(&d, 2), Some(RECORD));
    }
}
