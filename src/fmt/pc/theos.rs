//! Theos: Cities of Myth saves (`Save - <n>.bytes`): the money in the treasury. The numbers are
//! packed one after the other, each decimal number as the byte 0xCA and four more, highest first.

use super::super::bytes::be32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Theos: Cities of Myth save";
const HEAD: &[u8] = b"\x07\x00\x00\x00\x06\x00\x00\x00HEADER";
/// The highest in public saves.
const MOST: i64 = 225_885;

/// The treasury is the one group of six that starts with three numbers, then a yes or no and a
/// fourth number. The money comes first.
fn money(d: &[u8]) -> Option<usize> {
    let mut found = memchr::memmem::find_iter(d, &[0x96, 0xCA]).filter(|at| {
        d.get(*at..at + 22).is_some_and(|g| g[6] == 0xCA && g[11] == 0xCA && matches!(g[16], 0xC2 | 0xC3) && g[17] == 0xCA)
    });
    let at = found.next()? + 2;
    let now = f32::from_bits(be32(d, at));
    (found.next().is_none() && (-1e7..1e9).contains(&now)).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD) && money(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.big_endian = true;
    b.ranged(&["City", tx("Drachmas")], money(d).ok_or(ODD)?, Kind::F32, 0, MOST);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = HEAD.to_vec();
        d.extend([0; 30]);
        d.push(0x96);
        for (i, v) in [6_250.0f32, 10.0, 20.0, 0.5].into_iter().enumerate() {
            if i == 3 {
                d.push(0xC2);
            }
            d.push(0xCA);
            d.extend(v.to_be_bytes());
        }
        d.extend([0xC0; 30]);
        d
    }

    #[test]
    fn treasury() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["City"]["Drachmas"], 6_250.0);
        doc.set("/City/Drachmas", MOST.into()).unwrap();
        assert!(doc.set("/City/Drachmas", (MOST + 1).into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view["City"]["Drachmas"], MOST as f64);
        assert!(!looks(&vec![0; d.len()]));
        for n in 0..d.len() {
            looks(&d[..n]);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Save - 1.bytes", &sample(), 30);
    }
}
