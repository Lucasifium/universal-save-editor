//! Medal of Honor: Airborne (`MOHASAVEDGAME`): a header with the map's name and the sizes of
//! three streams, each `BVAR` and a run of values (a type, a zero, then a whole number or a text
//! with its length). The first stream starts with a version, then the weapons and, for each kind of ammunition, how
//! much is carried and the most that fits.

use super::bytes::le32_or_0;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Medal of Honor: Airborne save";
const STREAM: &[u8] = b"BVAR";
const NUMBER: u32 = 2;
const TEXT: u32 = 5;
const AMMUNITION: [(&str, &str); 10] = [
    ("MOHASMGAmmoClass", "Submachine gun"),
    ("MOHARifleAmmoClass", "Rifle"),
    ("MOHAAutoRifleAmmoClass", tx("Automatic rifle")),
    ("MOHASniperAmmoClass", "Sniper rifle"),
    ("MOHAShotgunAmmoClass", "Shotgun"),
    ("MOHAPistolAmmoClass", "Pistol"),
    ("MOHARocketAmmoClass", "Rockets"),
    ("MOHAMKIIFragGrenadeAmmoClass", tx("Frag grenades")),
    ("MOHAStickGrenadeAmmoClass", tx("Stick grenades")),
    ("MOHAGammonGrenadeAmmoClass", tx("Gammon grenades")),
];

/// Where the first stream starts, when the sizes add up to the file.
fn stream(d: &[u8]) -> Option<usize> {
    let size = |at| le32_or_0(d, at) as usize;
    let start = size(0) + 4;
    let whole = [size(8), size(12), size(16)].into_iter().try_fold(start, usize::checked_add)?;
    (le32_or_0(d, 4) == 1000 && whole == d.len() && (20..0x400).contains(&start) && d.get(start..start + 4) == Some(STREAM)).then_some(start)
}

pub fn looks(d: &[u8]) -> bool {
    stream(d).is_some()
}

/// Reads one value after another.
struct Values<'a> {
    d: &'a [u8],
    at: usize,
}

impl Values<'_> {
    fn kind(&mut self, kind: u32) -> Option<()> {
        let ok = le32_or_0(self.d, self.at) == kind && self.at + 8 <= self.d.len();
        self.at += 8;
        ok.then_some(())
    }

    /// Where the number stands.
    fn number(&mut self) -> Option<usize> {
        self.kind(NUMBER)?;
        self.at += 4;
        (self.at <= self.d.len()).then_some(self.at - 4)
    }

    fn text(&mut self) -> Option<String> {
        self.kind(TEXT)?;
        let from = self.at + 4;
        self.at = from.checked_add(le32_or_0(self.d, self.at) as usize)?;
        let text = self.d.get(from..self.at)?;
        Some(String::from_utf8_lossy(text.strip_suffix(&[0]).unwrap_or(text)).into_owned())
    }
}

/// Each kind of ammunition with the places of its amount and the most of it.
fn ammunition(d: &[u8], start: usize) -> Option<Vec<(String, usize, usize)>> {
    let mut v = Values { d, at: start + STREAM.len() };
    v.number()?;
    let weapons = le32_or_0(d, v.number()?);
    for _ in 0..weapons.min(64) {
        v.text()?;
    }
    let kinds = le32_or_0(d, v.number()?);
    (0..kinds.min(64)).map(|_| Some((v.text()?, v.number()?, v.number()?))).collect()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let start = stream(d).ok_or(problem!(OtherFile, "not a Medal of Honor: Airborne save"))?;
    let mut b = Builder::new(d);
    for (class, at, most) in ammunition(d, start).ok_or(problem!(Damaged, "the ammunition of this save can't be read"))? {
        let class = class.rsplit('.').next().unwrap_or_default();
        if let Some((_, label)) = AMMUNITION.iter().find(|a| a.0 == class) {
            b.ranged(&["Ammunition", label], at, Kind::I32, 0, le32_or_0(d, most).into());
        }
    }
    if b.is_empty() {
        return Err(problem!(Missing, "this save holds no ammunition").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let number = |n: u32| [NUMBER, 0, n].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let text = |t: &str| [&TEXT.to_le_bytes()[..], &[0; 4], &(t.len() as u32 + 1).to_le_bytes(), t.as_bytes(), &[0]].concat();
        let first = [
            STREAM.to_vec(),
            number(4),
            number(1),
            text("Game.MOHAColt45"),
            number(2),
            text("Game.MOHAPistolAmmoClass"),
            number(30),
            number(100),
            text("Game.MOHARocketAmmoClass"),
            number(8),
            number(13),
        ]
        .concat();
        let mut d = [18u32, 1000, first.len() as u32, 4, 4].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        d.extend([b'A', 0]);
        d.extend(first);
        d.extend(b"BVARBVAR");
        d
    }

    #[test]
    fn ammunition_is_filled_to_its_own_limit() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Ammunition/Pistol", 101.into()).is_err());
        doc.set("/Ammunition/Pistol", 100.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
