//! 9 Years of Shadows `NineYearsSaveLog<N>.sf`: how many whole numbers, decimals and texts there
//! are, then each list as a name and its value. Texts have a 7-bit encoded length in front.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "9 Years of Shadows save";
/// The save holds counts of pickups. None of them comes near this.
const MOST: u32 = 2000;

fn take<'a>(d: &'a [u8], at: &mut usize, n: usize) -> Option<&'a [u8]> {
    let b = d.get(*at..at.checked_add(n)?)?;
    *at += n;
    Some(b)
}

fn u32_at(d: &[u8], at: &mut usize) -> Option<u32> {
    Some(u32::from_le_bytes(take(d, at, 4)?.try_into().ok()?))
}

fn text<'a>(d: &'a [u8], at: &mut usize) -> Option<&'a str> {
    let mut n = 0;
    for i in 0..4 {
        let b = take(d, at, 1)?[0];
        n |= usize::from(b & 0x7F) << (7 * i);
        if b < 0x80 {
            return std::str::from_utf8(take(d, at, n)?).ok();
        }
    }
    None
}

pub fn looks(d: &[u8]) -> bool {
    d.get(12..).is_some_and(|r| r.starts_with(b"\x08validLog"))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let b = read(d).ok_or(problem!(Damaged, "the list of values could not be read"))?;
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

fn read(d: &[u8]) -> Option<Builder<'_>> {
    let (mut at, mut b) = (0, Builder::new(d));
    let counts = [u32_at(d, &mut at)?, u32_at(d, &mut at)?, u32_at(d, &mut at)?];
    if counts.iter().any(|n| *n > MOST) {
        return None;
    }
    for _ in 0..counts[0] {
        let name = text(d, &mut at)?;
        let place = at;
        let v = u32_at(d, &mut at)?;
        // `Unlocked`, `Upgraded` and the like are yes or no.
        let yes_no = ["Unlocked", "Upgraded", "Obtained", "Present", "Log"].iter().any(|end| name.ends_with(end));
        if yes_no && v < 2 {
            b.tick(&["Abilities", name], place, Kind::I32, 0);
        } else {
            b.ranged(&["Numbers", name], place, Kind::I32, 0, i32::MAX.into());
        }
    }
    for _ in 0..counts[1] {
        let name = text(d, &mut at)?;
        b.field(&["Decimals", name], at, Kind::F32);
        take(d, &mut at, 4)?;
    }
    for _ in 0..counts[2] {
        let (name, v) = (text(d, &mut at)?, text(d, &mut at)?);
        // The longer ones are the map and lists of visited places.
        if v.len() < 80 {
            b.info(&["Texts", name], v);
        }
    }
    (at == d.len()).then_some(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_nine_years_of_shadows() {
        let mut d: Vec<u8> = [3u32, 1, 2].iter().flat_map(|n| n.to_le_bytes()).collect();
        let put = |d: &mut Vec<u8>, s: &str| {
            if s.len() >= 0x80 {
                d.push(s.len() as u8 | 0x80);
                d.push((s.len() >> 7) as u8);
            } else {
                d.push(s.len() as u8);
            }
            d.extend(s.as_bytes());
        };
        for (name, v) in [("validLog", 1u32), ("DoubleJumpUnlocked", 0), ("Money", 1400)] {
            put(&mut d, name);
            d.extend(v.to_le_bytes());
        }
        put(&mut d, "PlayDuration");
        d.extend(12.5f32.to_le_bytes());
        for (name, v) in [("Scene", "Map_Area_H".to_string()), ("MapCells", "R:2,".repeat(500))] {
            put(&mut d, name);
            put(&mut d, &v);
        }
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Texts"], serde_json::json!({"Scene": "Map_Area_H"}));
        doc.set("/Numbers/Money", 9000.into()).unwrap();
        doc.set("/Abilities/DoubleJumpUnlocked", true.into()).unwrap();
        assert!(doc.set("/Numbers/Money", (-1).into()).is_err());
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view["Numbers"]["Money"], 9000);
        assert_eq!(back.view["Abilities"]["DoubleJumpUnlocked"], true);
        for end in 0..d.len() {
            assert!(parse(&d[..end]).is_err());
        }
    }
}
