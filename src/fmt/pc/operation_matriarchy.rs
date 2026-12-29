//! Operation Matriarchy saves: values with a type byte in front, in the order the game reads them.
//! The health and the ammunition of the weapons carried come right after the player's place.

use super::super::bytes::f32_at;
use super::super::fields::{Builder, Checksum, Kind};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

const KIND: &str = "Operation Matriarchy save";
const HEAD: [u8; 4] = [0xDA, 0x31, 0x80, 0x07];

enum Token<'a> {
    Tick,
    Whole(i32),
    Real,
    Text(&'a [u8]),
}

struct Weapon {
    ammo: i32,
    most: i32,
    /// The value and its type byte.
    at: Range<usize>,
}

struct Player {
    level: String,
    weapons: Vec<Weapon>,
    health: usize,
}

fn token<'a>(w: &mut Walk<'a>) -> Option<Token<'a>> {
    Some(match w.u8()? {
        0 => {
            w.u8()?;
            Token::Tick
        }
        1 => Token::Whole(w.u32()? as i32),
        2 => {
            w.take(4)?;
            Token::Real
        }
        3 => {
            let n = w.d.get(w.at..)?.iter().position(|b| *b == 0)?;
            let text = w.take(n)?;
            w.take(1)?;
            Token::Text(text)
        }
        4 => Token::Whole(i32::from(w.u8()? as i8)),
        _ => return None,
    })
}

fn whole(w: &mut Walk) -> Option<i32> {
    match token(w)? {
        Token::Whole(n) => Some(n),
        _ => None,
    }
}

/// A whole number takes one byte if it fits.
fn written(n: i32) -> Vec<u8> {
    match i8::try_from(n) {
        Ok(n) => vec![4, n as u8],
        Err(_) => [&[1], &n.to_le_bytes()[..]].concat(),
    }
}

fn player(d: &[u8]) -> Option<Player> {
    let mut w = Walk::new(d);
    if w.take(4)? != HEAD || w.u32()? as usize != d.len() - 8 {
        return None;
    }
    let Token::Text(level) = token(&mut w)? else { return None };
    let level = std::str::from_utf8(level).ok()?.to_string();
    while w.d.get(w.at)? != &4 {
        if !matches!(token(&mut w)?, Token::Tick | Token::Real) || w.at > 128 {
            return None;
        }
    }
    let mut weapons = vec![];
    for _ in 0..usize::try_from(whole(&mut w)?).ok().filter(|n| *n <= 32)? {
        let id = whole(&mut w)?;
        let from = w.at;
        let ammo = whole(&mut w)?;
        let at = from..w.at;
        let most = whole(&mut w)?;
        if id > 0 && most > 0 && (0..=most).contains(&ammo) {
            weapons.push(Weapon { ammo, most, at });
        }
    }
    while w.d.get(w.at)? == &4 || w.d.get(w.at)? == &1 {
        whole(&mut w)?;
    }
    let health = w.at + 1;
    let now = f32_at(d, health)?;
    (matches!(token(&mut w)?, Token::Real) && (0.0..=100.0).contains(&now)).then_some(Player { level, weapons, health })
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&HEAD) && player(d).is_some()
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, now) in changes {
        let i: usize = tag.parse().map_err(|_| ODD)?;
        let at = player(d).ok_or(ODD)?.weapons.get(i).ok_or(ODD)?.at.clone();
        d.splice(at, written(now.parse().map_err(|_| ODD)?));
        let size = d.len() as u32 - 8;
        d[4..8].copy_from_slice(&size.to_le_bytes());
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let p = player(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.info(&["Player", tx("Level")], p.level);
    b.ranged(&["Player", tx("Health")], p.health, Kind::F32, 0, 100);
    for (i, w) in p.weapons.iter().enumerate() {
        let n = (i + 1).to_string();
        b.count(&["Weapons", &n, tx("Ammunition")], w.ammo.into(), 0, w.most.into(), i.to_string());
        b.info(&["Weapons", &n, tx("Holds")], w.most);
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(post)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"\x0301_01\0\0\x01\0\x02".to_vec();
        for _ in 0..7 {
            d.extend([2, 0, 0, 0x80, 0x3F]);
        }
        for n in [3, 1, 106, 160, 0, 0, -1, 2, 400, 400, 5, 0, 1, 1, 2, -1] {
            d.extend(written(n));
        }
        d.extend([2, 0, 0, 0x48, 0x42, 3, b'x', 0]);
        [&HEAD[..], &(d.len() as u32).to_le_bytes(), &d].concat()
    }

    #[test]
    fn ammunition_and_health() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Player"], serde_json::json!({"Level": "01_01", "Health": 50.0}));
        assert_eq!(doc.view["Weapons"], serde_json::json!({"1": {"Ammunition": 106, "Holds": 160}, "2": {"Ammunition": 400, "Holds": 400}}));
        doc.set("/Weapons/1/Ammunition", 160.into()).unwrap();
        doc.set("/Weapons/2/Ammunition", 7.into()).unwrap();
        doc.set("/Player/Health", 100.into()).unwrap();
        assert!(doc.set("/Weapons/1/Ammunition", 161.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let back = player(&out).unwrap();
        assert_eq!(back.weapons.iter().map(|w| w.ammo).collect::<Vec<_>>(), [160, 7]);
        assert_eq!(f32_at(&out, back.health), Some(100.0));
        assert!(!looks(&d[..d.len() - 1]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save00.sav", &sample(), 30);
    }
}
