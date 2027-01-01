//! Little Big Adventure 2 saves (`.LBA`): a version byte whose top bit means "packed", the scene,
//! the name, then the game state behind a 160 x 120 picture. The game reads unpacked saves too, and
//! writes its own autosave that way, so an edited save is written unpacked.
//!
//! Layout read as facts from the published game source.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::u32_at;
use crate::tree::TreeDoc;

pub const KIND: &str = "Little Big Adventure 2 save";
const VERSION: u8 = 36;
const PACKED: u8 = 0x80;
const MOST_UNPACKED: usize = 4 << 20;

/// 256 story values of two bytes come after the picture.
const VALUES: usize = 160 * 120;
const MONEY: usize = VALUES + 2 * 8;
const CLOVERS: usize = VALUES + 2 * 251;
/// Behaviour, both purses, magic level and points, keys and clover boxes.
const HERO: usize = VALUES + 512 + 80;
/// The characters of the scene. Twinsen is always the first one.
const SCENE: usize = HERO + 886;
const LIFE: usize = SCENE + 54;

const MOST_BOXES: i64 = 10;

/// Where the state starts, behind the save's name.
fn start(d: &[u8]) -> Option<usize> {
    let name = d.get(5..)?.iter().take(200).position(|&b| b == 0)?;
    (name > 0 && d[0] & !PACKED == VERSION).then_some(5 + name + 1)
}

fn unpack(s: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(size);
    let mut s = s.iter().copied();
    while out.len() < size {
        let flags = s.next()?;
        for bit in 0..8 {
            if out.len() >= size {
                break;
            }
            let a = s.next()?;
            if flags >> bit & 1 == 1 {
                out.push(a);
            } else {
                let n = u16::from_le_bytes([a, s.next()?]) as usize;
                let from = out.len().checked_sub((n >> 4) + 1)?;
                for i in from..from + (n & 15) + 2 {
                    out.push(out[i]);
                }
            }
        }
    }
    (out.len() == size && s.next().is_none()).then_some(out)
}

fn state(d: &[u8]) -> Option<Vec<u8>> {
    let at = start(d)?;
    let inner = if d[0] & PACKED == 0 {
        d[at..].to_vec()
    } else {
        unpack(d.get(at + 4..)?, u32_at(d, at).filter(|&n| n <= MOST_UNPACKED)?)?
    };
    let hero = inner.get(HERO..HERO + 10)?;
    let boxes = i64::from(u16::from_le_bytes([hero[8], hero[9]]));
    let people = u32_at(&inner, SCENE)?;
    (inner.len() > LIFE + 2 && hero[5] <= 4 && hero[6] <= 20 * hero[5] && boxes <= MOST_BOXES && (1..=100).contains(&people)).then_some(inner)
}

pub fn looks(d: &[u8]) -> bool {
    start(d).is_some() && state(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = state(d).ok_or(problem!(OtherFile, "This is not a Little Big Adventure 2 save"))?;
    let u16_at = |at: usize| u16::from_le_bytes([inner[at], inner[at + 1]]);
    let mut b = Builder::new(&inner);
    b.inside(d, |outer, inner| {
        let mut out = outer[..start(outer).unwrap_or(0)].to_vec();
        out[0] &= !PACKED;
        out.extend(inner);
        out
    });
    let (kashes, zlitos) = (HERO + 1, HERO + 3);
    // The purse in use is kept once more among the story values. With as much in both, which one
    // that is can't be told, so neither changes.
    let same = u16_at(kashes) == u16_at(zlitos);
    for (label, at) in [("Kashes", kashes), ("Zlitos", zlitos)] {
        if same {
            b.info(&["Twinsen", label], u16_at(at));
            continue;
        }
        b.ranged(&["Twinsen", label], at, Kind::U16, 0, i64::from(i16::MAX));
        if u16_at(MONEY) == u16_at(at) {
            b.mirror(&["Twinsen", label], MONEY);
        }
    }
    b.ranged(&["Twinsen", "Health"], LIFE, Kind::I16, 1, 255);
    let level = inner[HERO + 5];
    b.info(&["Twinsen", "Magic level"], u64::from(level));
    b.ranged(&["Twinsen", "Magic"], HERO + 6, Kind::U8, 0, 20 * i64::from(level));
    b.ranged(&["Twinsen", "Clover boxes"], HERO + 8, Kind::U16, 0, MOST_BOXES);
    b.ranged(&["Twinsen", "Clovers"], CLOVERS, Kind::U16, 0, i64::from(u16_at(HERO + 8)));
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unpacked() -> Vec<u8> {
        let mut d = vec![0; LIFE + 200];
        d[MONEY] = 181;
        d[CLOVERS] = 3;
        d[HERO..HERO + 10].copy_from_slice(&[1, 181, 0, 2, 0, 2, 38, 0, 4, 0]);
        d[SCENE] = 12;
        d[LIFE] = 190;
        d
    }

    fn save(packed: bool) -> Vec<u8> {
        let mut d = vec![VERSION, 0, 0, 0, 0];
        d.extend(b"Zeelich\0");
        let inner = unpacked();
        if !packed {
            d.extend(inner);
            return d;
        }
        d[0] |= PACKED;
        d.extend((inner.len() as u32).to_le_bytes());
        // Every byte as it is, but for a run of zeros at the start.
        d.extend([0b1111_1101, 0, 0x0d, 0]);
        d.extend(&inner[16..22]);
        for run in inner[22..].chunks(8) {
            d.push(0xff);
            d.extend(run);
        }
        d
    }

    #[test]
    fn both_kinds_of_save_change() {
        for packed in [false, true] {
            let d = save(packed);
            assert!(looks(&d), "{packed}");
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Twinsen"], serde_json::json!({"Kashes": 181, "Zlitos": 2, "Health": 190, "Magic level": 2, "Magic": 38, "Clover boxes": 4, "Clovers": 3}));
            doc.set("/Twinsen/Kashes", 999.into()).unwrap();
            doc.set("/Twinsen/Magic", 40.into()).unwrap();
            assert!(doc.set("/Twinsen/Magic", 41.into()).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!(out[0], VERSION);
            let inner = state(&out).unwrap();
            assert_eq!(inner[MONEY..MONEY + 2], 999u16.to_le_bytes());
            assert_eq!(parse(&out).unwrap().view, doc.view);
        }
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(b""));
        assert!(!looks(&[0; 30_000]));
        assert!(!looks(&save(true)[..5_000]));
        assert!(!looks(&save(false)[..HERO]));
    }
}
