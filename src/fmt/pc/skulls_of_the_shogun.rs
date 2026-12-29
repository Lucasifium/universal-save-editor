//! Skulls of the Shogun `campaign.opt`: the game's settings object written out with the name of
//! every value in front of it.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Skulls of the Shogun campaign";
const HEAD: &[u8] = b"\x02\x01\x04Root\x01";
const TYPE: &[u8] = b"TBS.TBSOptionsCampaign, SkullsOfTheShogun";
const MOST: i64 = 999_999;
const SKULLS: usize = 3;

/// Where the plain value called `name` starts, from `from` on.
fn value(d: &[u8], name: &str, from: usize) -> Option<usize> {
    let what = [&[6, 1, name.len() as u8], name.as_bytes(), &[0, 1]].concat();
    Some(from + memchr::memmem::find(d.get(from..)?, &what)? + what.len())
}

/// Where each campaign level starts: its first value says whether it is open.
fn levels(d: &[u8]) -> Vec<usize> {
    let Some(mut at) = memchr::memmem::find(d, b"\x0CCampaignData") else { return vec![] };
    let mut out = vec![];
    while let Some(next) = value(d, "m_bUnlocked", at) {
        out.push(next);
        at = next;
    }
    out
}

/// Where the three gold skulls of the level at `open` are.
fn skulls(d: &[u8], open: usize) -> Option<Vec<usize>> {
    let from = open + memchr::memmem::find(d.get(open..open + 200)?, b"\x0Cm_goldSkulls")?;
    let first = from + memchr::memmem::find(d.get(from..from + 200)?, &[0, 1, SKULLS as u8, 6, 0, 0, 1])? + 7;
    let at: Vec<usize> = (0..SKULLS).map(|i| first + 5 * i).collect();
    let marked = |at: usize| d.get(at - 4..at) == Some(&[6, 0, 0, 1]) && d.get(at).is_some_and(|b| *b < 2);
    at.iter().all(|at| marked(*at)).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD) && d.get(HEAD.len() + 1..).is_some_and(|d| d.starts_with(TYPE)) && value(d, "m_experience", 0).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = value(d, "m_experience", 0).filter(|at| at + 4 <= d.len()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.ranged(&["General", tx("Experience")], at, Kind::I32, 0, MOST.max(le32(d, at) as i32 as i64));
    for (i, open) in levels(d).into_iter().enumerate() {
        let Some(skulls) = skulls(d, open) else { continue };
        let n = (i + 1).to_string();
        b.field(&["Levels", &n, tx("Unlocked")], open, Kind::B8);
        for (at, name) in skulls.into_iter().zip([tx("Gold skull 1"), tx("Gold skull 2"), tx("Gold skull 3")]) {
            b.field(&["Levels", &n, name], at, Kind::B8);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = [HEAD, b"\x2B", TYPE, b", \x01\x08Progress\0\x01\x06\x01\x0Cm_experience\0\x01\x57\x04\0\0\x07\x01\x0CCampaignData\0\x01\x02"].concat();
        for skulls in [[0, 1, 0], [1, 1, 1]] {
            d.extend(b"\x02\0\0\x01\x06\x06\x01\x0Bm_bUnlocked\0\x01\x01\x07\x01\x0Cm_goldSkulls\0\x01\x0ESystem.Boolean\0\x01\x03");
            for s in skulls {
                d.extend([6, 0, 0, 1, s]);
            }
        }
        d.extend([0; 200]);
        d
    }

    #[test]
    fn experience_and_levels() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["General"]["Experience"], 1_111);
        assert_eq!(doc.view["Levels"]["1"], serde_json::json!({"Unlocked": true, "Gold skull 1": false, "Gold skull 2": true, "Gold skull 3": false}));
        doc.set("/Levels/1/Gold skull 3", true.into()).unwrap();
        doc.set("/General/Experience", MOST.into()).unwrap();
        assert!(doc.set("/General/Experience", (MOST + 1).into()).is_err());
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view, doc.view);
        assert!(!looks(HEAD));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("campaign.opt", &sample(), 30);
    }
}
