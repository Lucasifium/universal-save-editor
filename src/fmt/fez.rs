//! FEZ saves (`SaveSlot0` to `SaveSlot2`): 40,960 bytes, a time stamp, version 6, a few flags and
//! then the tutorials seen, the place the player stands in, the warp gates that are open and what
//! was collected. Texts have a byte that says whether they are there and a length in front.
//! Worked out from public saves.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use crate::tree::TreeDoc;

pub const KIND: &str = "FEZ save";
const SIZE: usize = 40_960;
const VERSION: u64 = 6;
const COUNTS: [(&str, i64); 6] = [("Keys", 99), ("Cubes", 32), ("Anti-cubes", 32), ("Cube bits", 7), ("Owls", 4), ("Heart cubes", 3)];
/// The Switch version has eight more bytes before the version, and writes its texts without the
/// byte that says whether they are there. Its saves are not all one size.
const SWITCH_SIZES: std::ops::RangeInclusive<usize> = 16_384..=20_496;

fn header_extra(d: &[u8]) -> usize {
    if d.len() != SIZE && d.get(16..24) == Some(&VERSION.to_le_bytes()) { 8 } else { 0 }
}

pub fn looks(d: &[u8]) -> bool {
    let from = header_extra(d);
    (d.len() == SIZE || from > 0 && SWITCH_SIZES.contains(&d.len()) && d[..8] != [0; 8]) && d[from + 8..from + 16] == VERSION.to_le_bytes() && d[from + 24..from + 30].iter().all(|b| *b < 2)
}

/// The text at `at`, if there is one, and where it ends.
fn text(d: &[u8], at: usize, switch: bool) -> Option<(Option<&str>, usize)> {
    if switch {
        let n = usize::from(*d.get(at)?);
        let s = std::str::from_utf8(d.get(at + 1..at + 1 + n)?).ok()?;
        return (n < 128).then_some(((n > 0).then_some(s), at + 1 + n));
    }
    match (*d.get(at)?, *d.get(at + 1)? as usize) {
        (0, _) => Some((None, at + 1)),
        (1, n) if n < 128 => Some((Some(std::str::from_utf8(d.get(at + 2..at + 2 + n)?).ok()?), at + 2 + n)),
        _ => None,
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| problem!(OtherFile, "not a FEZ save").to_string())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    if !looks(d) {
        return None;
    }
    let from = header_extra(d);
    let mut at = from + 34;
    for _ in 0..u32_at(d, from + 30)? {
        at = text(d, at, from > 0)?.1;
        (*d.get(at)? < 2).then_some(())?;
        at += 1;
    }
    let (level, end) = text(d, at, from > 0)?;
    // The view, three coordinates and the time of day.
    at = end + 4 + 12 + 8;
    let gates = u32_at(d, at)?;
    at += 4;
    for _ in 0..gates {
        at = text(d, at, from > 0)?.1;
    }
    let mut b = Builder::new(d);
    if let Some(level) = level {
        b.info(&["Level"], level);
    }
    for (i, (name, most)) in COUNTS.iter().enumerate() {
        if u32_at(d, at + 4 * i)? as i64 > *most {
            return None;
        }
        b.ranged(&[name], at + 4 * i, Kind::I32, 0, *most)?;
    }
    for (i, name) in ["Finished with 32 cubes", "Finished with 64 cubes", "First-person view", "3D glasses"].iter().enumerate() {
        b.field(&[name], from + 24 + i, Kind::B8)?;
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(keys: u32, cubes: u32, glasses: u8) -> Vec<u8> {
        let mut d = [&[9u8; 8][..], &VERSION.to_le_bytes(), &[7; 8], &[0, 0, 0, glasses, 0, 0], &1u32.to_le_bytes(), &[1, 3], b"DOT", &[1, 1, 4], b"DRUM", &[0; 24], &1u32.to_le_bytes(), &[1, 3], b"HUB"].concat();
        for v in [keys, cubes, 0, 7, 4, 3] {
            d.extend(v.to_le_bytes());
        }
        d.resize(SIZE, 0);
        d
    }

    #[test]
    fn counts_change() {
        let d = made(2, 12, 0);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Level"], &doc.view["Keys"], &doc.view["Cubes"], &doc.view["Heart cubes"]), (&"DRUM".into(), &2.into(), &12.into(), &3.into()));
        assert!(doc.set("/Cubes", 33.into()).is_err());
        doc.set("/Keys", 9.into()).unwrap();
        doc.set("/Cubes", 32.into()).unwrap();
        doc.set("/3D glasses", true.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), made(9, 32, 1));
        crate::edit_fuzz::edits_hold("made", &d, 30);
    }

    #[test]
    fn damage_is_refused() {
        for i in 0..120 {
            let mut bad = made(2, 12, 0);
            bad[i] = 0xFF;
            let _ = parse(&bad);
        }
        assert!(!looks(&made(2, 12, 0)[1..]));
        assert!(parse(&made(200, 12, 0)).is_err());
    }
}
