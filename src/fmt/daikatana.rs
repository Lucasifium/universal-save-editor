//! Daikatana: a folder for every save, with one `<map>.sav` for each map visited. The file of the
//! map being played holds the player among its creatures, just before the class name: experience,
//! level, the sword's experience, armour and health, then the five skills twice (as they are now
//! and without boosts).

use super::bytes::le32_or_0;
use super::fields::{open_to, Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Daikatana save";
const CLASS: &[u8] = b"player\0";
/// From the experience to the class name.
const TO_CLASS: usize = 0x1e8;
const SKILLS: [&str; 5] = ["Power", "Attack", "Speed", tx("Acro"), "Vitality"];

/// Where the map's name and the player's experience stand.
fn player(d: &[u8]) -> Option<usize> {
    let head = d.get(..0x1000)?;
    let map = &head[0x4c..0x52];
    let named = matches!(map, [b'e', b'1'..=b'4', b'm', b'1'..=b'9', b'a'..=b'z', 0]);
    if le32_or_0(d, 0) != 0x3a8 || !named {
        return None;
    }
    let class = head.windows(CLASS.len()).position(|w| w == CLASS)?;
    let at = class.checked_sub(TO_CLASS)?;
    let (experience, level) = (le32_or_0(d, at), le32_or_0(d, at + 4));
    let (armor, health) = (float(d, at + 0x90), float(d, at + 0x98));
    (experience < 10_000_000 && level < 100 && (0.0..=1000.0).contains(&armor) && (0.0..=1000.0).contains(&health)).then_some(at)
}

fn float(d: &[u8], at: usize) -> f32 {
    f32::from_bits(le32_or_0(d, at))
}

/// Where the skills start: the values now, then the same without boosts. Nothing else has their
/// surroundings, which don't change with the values.
fn skills(d: &[u8], player: usize) -> Option<usize> {
    let near = d.get(player + 0x200..(player + 0x2400).min(d.len()))?;
    let at = near.windows(76).position(|w| {
        let v: [f32; 10] = std::array::from_fn(|i| float(w, 4 + i * 4));
        let around = w[..4] == [0; 4] && w[44..64] == [0; 20] && w[64] < 2 && w[65..68] == [8, 0, 0] && w[72..] == [1, 0, 0, 0];
        around && v.iter().all(|v| (0.0..=5.0).contains(v) && v.fract() == 0.0)
    })?;
    Some(player + 0x204 + at)
}

pub fn looks(d: &[u8]) -> bool {
    player(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = player(d).ok_or(problem!(OtherFile, "not the map being played in a Daikatana save"))?;
    let mut b = Builder::new(d);
    b.info(&["Map"], String::from_utf8_lossy(&d[0x4c..0x51]).to_uppercase());
    b.info(&["Level"], le32_or_0(d, at + 4));
    b.ranged(&["Player", "Health"], at + 0x98, Kind::F32Int, 1, 400);
    b.ranged(&["Player", "Armor"], at + 0x90, Kind::F32Int, 0, 400);
    b.ranged(&["Player", "Experience"], at, Kind::U32, 0, open_to(9_999_999));
    b.ranged(&["Player", tx("Daikatana experience")], at + 8, Kind::U32, 0, open_to(9_999_999));
    if let Some(at) = skills(d, at) {
        for (i, name) in SKILLS.iter().enumerate() {
            b.ranged(&["Skills", name], at + 20 + i * 4, Kind::F32Int, 0, 5);
            if le32_or_0(d, at + i * 4) == le32_or_0(d, at + 20 + i * 4) {
                b.mirror(&["Skills", name], at + i * 4);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fmt::bytes::put32;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; 0x2000];
        put32(&mut d, 0, 0x3a8);
        d[0x4c..0x51].copy_from_slice(b"e2m1a");
        let at = 0x7d1;
        put32(&mut d, at, 3085);
        put32(&mut d, at + 4, 3);
        put32(&mut d, at + 0x90, 100f32.to_bits());
        put32(&mut d, at + 0x98, 200f32.to_bits());
        d[at + TO_CLASS..][..7].copy_from_slice(CLASS);
        for start in [0x2b4, 0x2c8] {
            put32(&mut d, at + start, 1f32.to_bits());
            put32(&mut d, at + start + 16, 2f32.to_bits());
        }
        d[at + 0x2c8 + 21 + 20] = 8;
        d[at + 0x2c8 + 48] = 1;
        d
    }

    #[test]
    fn a_skill_is_changed_in_both_places() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Player"]["Health"], &doc.view["Skills"]["Vitality"]), (&200.into(), &2.into()));
        doc.set("/Skills/Speed", 5.into()).unwrap();
        doc.set("/Player/Armor", 400.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((float(&out, 0x7d1 + 0x2bc), float(&out, 0x7d1 + 0x2d0)), (5.0, 5.0));
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("e2m1a.sav", &sample(), 30);
    }
}
