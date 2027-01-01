//! Kingdom Hearts HD 1.5+2.5 ReMIX (PC) `KHFM_WW.png`, `KHIIFM_WW.png` and `KHBbSFM_WW.png`: a PNG
//! whose private `sqEX` chunk is an archive (a 0x158-byte directory record per entry, then the
//! entries' data at a fixed stride: 200 entries 0x16C40 apart for Kingdom Hearts, 100 entries
//! 0x10FC0 apart for Kingdom Hearts II, 100 entries 0x13C00 apart for Birth by Sleep). The slots
//! of the first two are the PlayStation 2 Final Mix saves (93,184 or 69,568 bytes), so the
//! PlayStation 2 readers open them. The PNG chunk CRC is written again on save.
//!
//! The PlayStation 4 version keeps the same entries in a plain `SAVE0.DAT`, behind a directory of
//! 0x58-byte records.
//!
//! The archive layout follows Alba6rek/Kingdom-Hearts-1FM-Completion-Check (GPL-3.0; see
//! THIRD_PARTY_NOTICES.md).

use super::bytes::le32;

pub const CHUNK: [u8; 4] = *b"sqEX";
const DIR: usize = 0x10;
const RECORD: usize = 0x158;
/// The directory record of the PlayStation 4 file, which starts the same way.
const CONSOLE_RECORD: usize = 0x58;

/// One game's archive: record count, entry stride, save size, and a test of a save's first bytes.
struct Layout {
    count: usize,
    stride: usize,
    save: usize,
    check: fn(&[u8]) -> bool,
}

const LAYOUTS: [Layout; 3] = [
    Layout { count: 200, stride: 0x16C40, save: 93_184, check: |d| d.len() > 8 && (4..=5).contains(&d[0]) && d[1..4] == [0, 0, 0] },
    Layout { count: 100, stride: 0x10FC0, save: 69_568, check: |d| d.starts_with(b"KH2J") },
    // The second entry is the system file, which has another length and is passed over.
    Layout { count: 100, stride: 0x13C00, save: super::khbbs::SLOT, check: |d| d.starts_with(b"BBSD") },
];

/// The `sqEX` chunk's data.
pub fn chunk(png: &[u8]) -> Option<&[u8]> {
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let mut i = 8;
    while i + 12 <= png.len() {
        let len = u32::from_be_bytes(png[i..i + 4].try_into().ok()?) as usize;
        if &png[i + 4..i + 8] == &CHUNK {
            return png.get(i + 8..i + 8 + len);
        }
        i += 12 + len;
    }
    None
}

/// (layout, every save slot as (archive index, name shown, offset of its data in the chunk)).
fn slots(c: &[u8]) -> Option<(&'static Layout, Vec<(usize, String, usize)>)> {
    for l in &LAYOUTS {
        let Some(dir) = c.get(DIR..DIR + l.count * RECORD) else { continue };
        let mut dir = dir.to_vec();
        // The first 0xF0 bytes of the directory are XORed with the 16 bytes at 0xE0.
        let key: Vec<u8> = dir[0xE0..0xF0].to_vec();
        for (k, b) in dir[..0xF0].iter_mut().enumerate() {
            *b ^= key[k % 16];
        }
        let base = DIR + l.count * RECORD;
        let mut v = vec![];
        for i in 0..l.count {
            let r = &dir[i * RECORD..(i + 1) * RECORD];
            let len = i32::from_le_bytes(r[0x50..0x54].try_into().ok()?);
            let at = base + i * l.stride;
            if len as usize != l.save || at + l.save > c.len() {
                continue;
            }
            v.push((i, slot_name(v.len(), r), at));
        }
        if v.first().is_some_and(|e| (l.check)(&c[e.2..e.2 + l.save])) {
            return Some((l, v));
        }
    }
    None
}

/// The slots of a PlayStation 4 file.
fn console_slots(d: &[u8]) -> Option<(&'static Layout, Vec<(usize, String, usize)>)> {
    let l = LAYOUTS[..2].iter().zip([18_667_520, 6_966_272]).find(|(_, size)| d.len() == *size)?.0;
    let mut v = vec![];
    for (i, r) in d[..l.count * CONSOLE_RECORD].chunks(CONSOLE_RECORD).enumerate() {
        let at = l.count * CONSOLE_RECORD + i * l.stride;
        if le32(r, 0x50) as usize == l.save {
            v.push((i, slot_name(v.len(), r), at));
        }
    }
    let first = v.first()?.2;
    (l.check)(&d[first..first + l.save]).then_some((l, v))
}

fn slot_name(i: usize, record: &[u8]) -> String {
    let name = record[..0x40].split(|&b| b == 0).next().unwrap_or_default();
    format!("Slot {}: {}", i + 1, String::from_utf8_lossy(name))
}

/// The archive: the picture's chunk, or a whole PlayStation 4 file.
fn archive(file: &[u8]) -> Option<(&[u8], &'static Layout, Vec<(usize, String, usize)>)> {
    match chunk(file) {
        Some(c) => slots(c).map(|(l, v)| (c, l, v)),
        None => console_slots(file).map(|(l, v)| (file, l, v)),
    }
}

/// Whether this is a PlayStation 4 file.
pub fn is_console(file: &[u8]) -> bool {
    !file.starts_with(b"\x89PNG")
}

pub fn looks(file: &[u8]) -> bool {
    archive(file).is_some()
}

/// The chosen slot (by its listed name; the first when none is picked), every slot's name, and
/// the slot's save.
pub fn unpack(png: &[u8], pick: Option<&str>) -> Result<(usize, Vec<String>, Vec<u8>), String> {
    let (c, l, all) = archive(png).ok_or(problem!(Nothing, "no saved game in this file yet"))?;
    let i = pick.and_then(|n| all.iter().position(|e| e.1 == n)).unwrap_or(0);
    let at = all[i].2;
    let data = c[at..at + l.save].to_vec();
    Ok((i, all.into_iter().map(|e| e.1).collect(), data))
}

/// The archive with slot `slot` (its position in the list) replaced by `data`.
pub fn repack(png: &[u8], slot: usize, data: &[u8]) -> Result<Vec<u8>, String> {
    let (c, l, all) = archive(png).ok_or(problem!(Damaged, "the save archive is damaged"))?;
    if data.len() != l.save {
        return Err(problem!(SameSize, "a Kingdom Hearts save must keep its size").into());
    }
    let at = all.get(slot).ok_or(problem!(Missing, "no such save slot"))?.2;
    let mut out = c.to_vec();
    out[at..at + l.save].copy_from_slice(data);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_console_file_opens_and_changes() {
        let mut d = vec![0; 6_966_272];
        // The first entry is the system file.
        for (i, (name, size)) in [("BISLPM-66675FM-SYS", 1024u32), ("BISLPM-66675FM-00", 69_568), ("BISLPM-66675FM-07", 69_568)].into_iter().enumerate() {
            d[i * 0x58..][..name.len()].copy_from_slice(name.as_bytes());
            d[i * 0x58 + 0x50..][..4].copy_from_slice(&size.to_le_bytes());
            d[100 * 0x58 + i * 0x10FC0..][..4].copy_from_slice(b"KH2J");
        }
        assert!(looks(&d) && is_console(&d));
        assert!(!looks(&d[1..]));
        let (i, names, mut save) = unpack(&d, Some("Slot 2: BISLPM-66675FM-07")).unwrap();
        assert_eq!((i, names.len(), save.len()), (1, 2, 69_568));
        save[100] = 7;
        let out = repack(&d, i, &save).unwrap();
        assert_eq!(out.iter().zip(&d).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i).collect::<Vec<_>>(), [100 * 0x58 + 2 * 0x10FC0 + 100]);
        assert_eq!(unpack(&out, Some(&names[1])).unwrap().2, save);
    }

    #[test]
    fn public_sample() {
        let Ok(p) = std::env::var("KHFM_SAMPLE") else { return };
        let d = std::fs::read(p).unwrap();
        assert!(looks(&d));
        let (i, names, save) = unpack(&d, None).unwrap();
        assert_eq!(i, 0);
        assert!(names.len() >= 1);
        assert!(crate::fmt::kh1::looks(&save) || crate::fmt::kh2::looks(&save));
        assert_eq!(repack(&d, 0, &save).unwrap(), chunk(&d).unwrap());
        for n in &names {
            let (_, _, s) = unpack(&d, Some(n)).unwrap();
            assert!(crate::fmt::kh1::looks(&s) || crate::fmt::kh2::looks(&s), "{n}");
        }
    }
}
