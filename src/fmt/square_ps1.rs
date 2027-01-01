//! Chrono Trigger and Final Fantasy VI for the PlayStation, one 8 KiB block per save. Both keep the
//! Super Nintendo game's save slot at 0x200, so the fields are those of `chronotrigger` and
//! `ff6snes`; only the checks differ. Chrono Trigger puts the sum of the slot's 32-bit words in its
//! last word. Final Fantasy VI has the exclusive or of everything from 0x200 in the block's last
//! byte, and its letters start at 0x20 instead of 0x80.

use super::fields::{Builder, Checksum, Kind};
use super::ps1::{is_save, title};
use super::{chronotrigger, ff6snes};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND_CT: &str = "Chrono Trigger (PlayStation) save";
pub const KIND_FF6: &str = "Final Fantasy VI (PlayStation) save";

const SLOT: usize = 0x200;
const CT_SUM: usize = SLOT + chronotrigger::SLOT - 4;
const LAST: usize = 0x1FFF;
/// What the Final Fantasy VI load screen shows of the money and steps, and the sum of the bytes
/// of what it shows.
const SHOWN_MONEY: usize = 0x1C4;
const SHOWN_STEPS: usize = 0x1E0;
const SHOWN: std::ops::Range<usize> = 0x100..0x1E8;

fn ct_sum(d: &[u8]) -> [u8; 4] {
    d[SLOT..CT_SUM].chunks_exact(4).fold(0u32, |a, w| a.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]]))).to_le_bytes()
}

fn ff6_check(d: &[u8]) -> u8 {
    d[SLOT..LAST].iter().fold(0, |a, b| a ^ b)
}

/// The slot also ends in the Super Nintendo game's sum. The game writes it a few seconds before the
/// play time it saves, so it is always slightly off and only corrected when an edit moves it further.
fn ff6_fix(d: &mut Vec<u8>) {
    let end = SLOT + ff6snes::SLOT;
    let (sum, have) = (ff6snes::sum(d, SLOT), u16::from_le_bytes([d[end - 2], d[end - 1]]));
    if !(-64..=64).contains(&(sum.wrapping_sub(have) as i16)) {
        d[end - 2..end].copy_from_slice(&sum.to_le_bytes());
    }
    let shown = d[SHOWN].iter().fold(0u16, |a, &b| a.wrapping_add(u16::from(b)));
    d[SHOWN.end..SHOWN.end + 2].copy_from_slice(&shown.to_le_bytes());
    d[LAST] = ff6_check(d);
}

pub fn is_ct(d: &[u8]) -> bool {
    is_save(d, 1) && title(d).starts_with("Chrono") && d[SLOT..CT_SUM].iter().any(|x| *x != 0) && d[CT_SUM..CT_SUM + 4] == ct_sum(d)
}

pub fn is_ff6(d: &[u8]) -> bool {
    is_save(d, 1) && title(d).starts_with("FF6 FILE") && d[LAST] == ff6_check(d)
}

/// A-Z from 0x20 and a-z from 0x3a.
fn ff6_text(b: &[u8]) -> String {
    b.iter()
        .filter_map(|&c| match c {
            0x20..=0x39 => Some((b'A' + (c - 0x20)) as char),
            0x3a..=0x53 => Some((b'a' + (c - 0x3a)) as char),
            _ => None,
        })
        .collect()
}

pub fn parse_ct(d: &[u8]) -> Result<TreeDoc, String> {
    if !is_ct(d) {
        return Err(problem!(OtherFile, "not a Chrono Trigger (PlayStation) save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    chronotrigger::slot_fields(&mut b, d, SLOT, &[]);
    let items = chronotrigger::item_choices();
    for i in 0..256 {
        let key = format!("{:03}", i + 1);
        b.pick(&["Inventory", &key, "Item"], SLOT + i, Kind::U8, &items);
        b.ranged(&["Inventory", &key, "Quantity"], SLOT + 0x100 + i, Kind::U8, 0, 99);
    }
    Ok(b.finish(KIND_CT, Checksum::Custom(|d| {
        let v = ct_sum(d);
        d[CT_SUM..CT_SUM + 4].copy_from_slice(&v);
    }))
    .with_note(tx("Close the emulator first.")))
}

pub fn parse_ff6(d: &[u8]) -> Result<TreeDoc, String> {
    if !is_ff6(d) {
        return Err(problem!(OtherFile, "not a Final Fantasy VI (PlayStation) save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    ff6snes::slot_fields(&mut b, d, SLOT, &[], ff6_text);
    b.mirror(&["Game", "Money"], SHOWN_MONEY);
    b.mirror(&["Game", "Steps"], SHOWN_STEPS);
    Ok(b.finish(KIND_FF6, Checksum::Custom(ff6_fix)).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(name: &[u8]) -> Vec<u8> {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        for (i, c) in name.iter().enumerate() {
            let w: u16 = match c {
                b' ' => 0x8140,
                b'0'..=b'9' => 0x824F + u16::from(c - b'0'),
                b'A'..=b'Z' => 0x8260 + u16::from(c - b'A'),
                _ => 0x8281 + u16::from(c - b'a'),
            };
            d[4 + i * 2..6 + i * 2].copy_from_slice(&w.to_be_bytes());
        }
        d
    }

    #[test]
    fn chrono_trigger() {
        let mut d = block(b"Chrono FILE01");
        for c in 0..7 {
            d[SLOT + 0x200 + c * 0x50] = c as u8;
        }
        d[SLOT + 3] = 189;
        d[SLOT + 0x103] = 2;
        let v = ct_sum(&d);
        d[CT_SUM..CT_SUM + 4].copy_from_slice(&v);
        let mut doc = parse_ct(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Game/Gold", 5000.into()).unwrap();
        doc.set("/Party/Frog/Tech points", 77.into()).unwrap();
        doc.set("/Inventory/004/Quantity", 9.into()).unwrap();
        doc.set("/Inventory/005/Item", "Tonic".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(is_ct(&out));
        assert!(doc.agrees_with(&parse_ct(&out).unwrap()));
        assert_eq!((out[SLOT + 0x103], out[SLOT + 0x200 + 4 * 0x50 + 0x16]), (9, 77));
        d[CT_SUM] ^= 1;
        assert!(!is_ct(&d));
    }

    #[test]
    fn final_fantasy_6() {
        let mut d = block(b"FF6 FILE01");
        for c in 1..16 {
            d[SLOT + c * 0x25] = 0xFF;
        }
        d[SLOT + 2..SLOT + 8].copy_from_slice(&[0x2F, 0x3E, 0x3A, 0x3C, 0x41, 0xFF]);
        d[SLOT + 8] = 9;
        d[SLOT + 0x269..SLOT + 0x369].fill(0xFF);
        d[LAST] = ff6_check(&d);
        let mut doc = parse_ff6(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Party/Terra (Peach)/Level", 50.into()).unwrap();
        doc.set("/Game/Money", 1234.into()).unwrap();
        doc.set("/Game/Steps", 77.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(is_ff6(&out));
        assert_eq!(out[SLOT + 8], 50);
        assert_eq!(out[SHOWN_MONEY..SHOWN_MONEY + 3], [0xd2, 0x04, 0]);
        assert_eq!(out[SHOWN_STEPS..SHOWN_STEPS + 3], [77, 0, 0]);
        assert_eq!(out[SHOWN.end..SHOWN.end + 2], (0xd2u16 + 0x04 + 77).to_le_bytes());
        d[LAST] ^= 1;
        assert!(!is_ff6(&d));
    }
}
