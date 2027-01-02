//! Rainbow Six 3: Raven Shield's campaign (`Rainbow.cmp`), also with the Athena Sword expansion:
//! the mission, then every operative with eight skills and the equipment last chosen.

use super::super::fields::{Builder, Checksum, Kind};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Raven Shield campaign";
const CAMPAIGNS: [(&str, &str); 2] = [("RavenShieldCampaign", "Raven Shield"), ("AthenaSwordCampaign", "Athena Sword")];
const CLASS: &str = "R6Game.R6Operative";
const SKILLS: [&str; 8] = [tx("Assault"), tx("Demolitions"), tx("Electronics"), tx("Sniper"), tx("Stealth"), tx("Self Control"), tx("Leadership"), tx("Observation")];

struct Campaign<'a> {
    name: &'static str,
    mission: u32,
    /// The number of an operative and where the skills start.
    team: Vec<(&'a str, usize)>,
}

/// Text with its length first, the zero at the end counted.
fn text<'a>(w: &mut Walk<'a>) -> Option<&'a str> {
    let n = usize::from(w.u8()?);
    if n == 0 {
        return Some("");
    }
    w.utf8(n)?.strip_suffix('\0')
}

fn open(d: &[u8]) -> Option<Campaign<'_>> {
    let mut w = Walk::new(d);
    (w.u32()? == 4 && w.u32()? == 2).then_some(())?;
    let file = text(&mut w)?;
    let name = CAMPAIGNS.iter().find(|c| c.0 == file)?.1;
    let mission = w.u32()?;
    w.u8()?;
    let mut team = vec![];
    for _ in 0..w.u8()? {
        let number = text(&mut w)?.strip_prefix(CLASS).filter(|n| !n.is_empty())?;
        team.push((number, w.at));
        w.take(4 * SKILLS.len() + 4 * 6)?;
        for _ in 0..9 {
            text(&mut w)?;
        }
    }
    (w.at == d.len() && !team.is_empty()).then_some(Campaign { name, mission, team })
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let c = open(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.info(&["Campaign", "Name"], c.name);
    b.info(&["Campaign", "Mission"], c.mission);
    for (number, at) in c.team {
        let who = format!("Operative {number}");
        for (i, skill) in SKILLS.into_iter().enumerate() {
            b.ranged(&["Operatives", &who, skill], at + 4 * i, Kind::F32, 0, 100);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let text = |s: &str| [&[s.len() as u8 + 1][..], s.as_bytes(), b"\0"].concat();
        let mut d = [&[4, 0, 0, 0, 2, 0, 0, 0][..], &text("RavenShieldCampaign"), &[14, 0, 0, 0, 1, 2]].concat();
        for n in ["1", "12"] {
            d.extend(text(&format!("{CLASS}{n}")));
            for i in 0..8 {
                d.extend((50.5 + i as f32).to_le_bytes());
            }
            d.extend([0; 24]);
            for i in 0..9 {
                d.extend(if i == 4 { vec![0] } else { text("R6Description.Gun") });
            }
        }
        d
    }

    #[test]
    fn skills_change() {
        let d = sample();
        assert!(looks(&d) && !looks(&d[..d.len() - 1]));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Campaign"]["Mission"], 14);
        doc.set("/Operatives/Operative 12/Sniper", 100.into()).unwrap();
        assert!(doc.set("/Operatives/Operative 1/Sniper", 101.into()).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Rainbow.cmp", &sample(), 30);
    }
}
