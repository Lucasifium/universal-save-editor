//! Saves that are plain lists of named values, one list per type: Midnight Fight Express and
//! Double Dragon Gaiden: Rise of the Dragons. Names and texts have a 7-bit encoded length in
//! front. The layouts were worked out from public saves.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const MIDNIGHT: &str = "Midnight Fight Express save";
pub const DRAGON: &str = "Double Dragon Gaiden save";
/// Both Double Dragon Gaiden files are filled up to this size.
const DRAGON_SIZE: usize = 16_384;

#[derive(Clone, Copy, PartialEq)]
enum Type {
    Number,
    /// A tick kept in one byte or in four.
    Tick(usize),
    Text,
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let b = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(b)
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn text(&mut self) -> Option<&'a str> {
        let mut n = usize::from(self.take(1)?[0]);
        if n >= 0x80 {
            n = (n & 0x7F) | usize::from(self.take(1)?[0]) << 7;
            // No name or text comes near 16,384 letters.
            if !(0x80..0x4000).contains(&n) {
                return None;
            }
        }
        std::str::from_utf8(self.take(n)?).ok()
    }

    fn list(&mut self, b: &mut Builder, n: u32, of: Type) -> Option<()> {
        for _ in 0..n {
            let name = self.text().filter(|s| !s.is_empty())?;
            let at = self.at;
            match of {
                Type::Number => {
                    self.take(4)?;
                    b.field(&["Numbers", name], at, Kind::I32);
                }
                Type::Tick(size) => {
                    let v = self.take(size)?;
                    if v[0] > 1 || v[1..].iter().any(|x| *x != 0) {
                        return None;
                    }
                    b.tick(&["Ticks", name], at, Kind::U8, 0);
                }
                Type::Text => {
                    let v = self.text()?;
                    b.info(&["Texts", name], v);
                }
            }
        }
        Some(())
    }
}

/// Four counts, then whole numbers, decimal numbers kept as text, ticks and texts.
fn midnight(d: &[u8]) -> Option<Builder<'_>> {
    let (mut r, mut b) = (Reader { d, at: 0 }, Builder::new(d));
    let counts = [r.u32()?, r.u32()?, r.u32()?, r.u32()?];
    for (n, of) in counts.into_iter().zip([Type::Number, Type::Text, Type::Tick(4), Type::Text]) {
        r.list(&mut b, n, of)?;
    }
    (r.at == d.len()).then_some(b)
}

/// Ticks, whole numbers, an empty list and texts, each behind its own count, then zeros.
fn dragon(d: &[u8]) -> Option<Builder<'_>> {
    let (mut r, mut b) = (Reader { d, at: 0 }, Builder::new(d));
    for of in [Type::Tick(1), Type::Number, Type::Text, Type::Text] {
        let n = r.u32()?;
        r.list(&mut b, n, of)?;
    }
    d[r.at..].iter().all(|x| *x == 0).then_some(b)
}

fn starts_midnight(d: &[u8]) -> bool {
    d.get(16..).is_some_and(|r| r.starts_with(b"\x130_PlayerStats_Money"))
}

pub fn looks(d: &[u8]) -> bool {
    d.get(4..).is_some_and(|r| d.len() == DRAGON_SIZE && (r.starts_with(b"\x08slot_p00") || r.starts_with(b"\x0At0active_0")))
        || starts_midnight(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (b, kind) = if starts_midnight(d) { (midnight(d), MIDNIGHT) } else { (dragon(d), DRAGON) };
    let b = b.ok_or("the list of values could not be read")?;
    Ok(b.finish(kind, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(d: &mut Vec<u8>, s: &str) {
        d.push(s.len() as u8);
        d.extend(s.as_bytes());
    }

    #[test]
    fn edits_midnight_fight_express() {
        let mut d: Vec<u8> = [2u32, 1, 1, 1].iter().flat_map(|n| n.to_le_bytes()).collect();
        for (k, v) in [("0_PlayerStats_Money", 500i32), ("0_PlayerStats_SkillPoints", 2)] {
            text(&mut d, k);
            d.extend(v.to_le_bytes());
        }
        text(&mut d, "0_Time");
        text(&mut d, "1.5");
        text(&mut d, "0_Done_bool");
        d.extend(1u32.to_le_bytes());
        text(&mut d, "0_Name");
        text(&mut d, "");
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, MIDNIGHT);
        doc.set("/Numbers/0_PlayerStats_Money", 90_000.into()).unwrap();
        doc.set("/Ticks/0_Done_bool", false.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let back = parse(&out).unwrap();
        assert_eq!(back.view["Numbers"]["0_PlayerStats_Money"], 90_000);
        assert_eq!(back.view["Ticks"]["0_Done_bool"], false);
        assert!(parse(&d[..d.len() - 1]).is_err());
    }

    #[test]
    fn edits_double_dragon_gaiden() {
        let mut d = 1u32.to_le_bytes().to_vec();
        text(&mut d, "slot_p00");
        d.push(1);
        d.extend(1u32.to_le_bytes());
        text(&mut d, "tokens");
        d.extend(12i32.to_le_bytes());
        d.extend([0; 8]);
        d.resize(DRAGON_SIZE, 0);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        doc.set("/Numbers/tokens", 999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view["Numbers"]["tokens"], 999);
        d[DRAGON_SIZE - 1] = 1;
        assert!(parse(&d).is_err());
    }
}
