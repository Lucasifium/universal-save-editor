//! World in Conflict saves (`.WiCSaveGame`): a picture and a title, then the state of the battle
//! as values with their names. Every player has reinforcement points and tactical aid points, and
//! only the person playing has a limit on the second.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "World in Conflict save";
const MAGIC: &[u8] = b"RGMH";
const BODY: &[u8] = b"MSVWIC";
/// Where the battle starts when the picture has its usual size.
const START: usize = 0xE060;
const MOST_POINTS: i64 = OPEN;
const MOST_AID: i64 = OPEN;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && d.get(START..START + BODY.len()) == Some(BODY)
}

/// The value named `name` at `at`, if it takes four bytes, and where the next one starts.
fn value(d: &[u8], at: usize, name: &str) -> Option<(usize, usize)> {
    let full = format!("myPlayer.{name}");
    let text = at + 8;
    let size = text + full.len();
    let ok = u32_at(d, at)? == 1 && u32_at(d, at + 4)? as usize == full.len() && d.get(text..size)? == full.as_bytes() && u32_at(d, size)? == 4;
    (ok && d.len() >= size + 8).then_some((size + 4, size + 8))
}

/// Where a player's points stand: reinforcements, the most of them, aid and the most of it.
fn points(d: &[u8], at: usize) -> Option<[usize; 4]> {
    let (own, at) = value(d, at, "myAP")?;
    let (_, at) = value(d, at, "myRegrowthAP")?;
    let (most, at) = value(d, at, "myCurrentMaxAP")?;
    let (aid, at) = value(d, at, "myHonors")?;
    let (most_aid, _) = value(d, at, "myMaxHonors")?;
    Some([own, most, aid, most_aid])
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let limit = |at: usize| u32_at(d, at).map_or(0.0, f32::from_bits);
    let mut people = memchr::memmem::find_iter(d, b"myPlayer.myAP").filter_map(|at| points(d, at.checked_sub(8)?)).filter(|p| limit(p[3]) > 0.0);
    let (Some([own, most, aid, most_aid]), None) = (people.next(), people.next()) else {
        return Err("this save was made before the battle began".into());
    };
    let mut b = Builder::new(d);
    b.ranged(&["Player", "Reinforcement points"], own, Kind::I32, 0, MOST_POINTS).ok_or("the save ends early")?;
    b.ranged(&["Player", "Most reinforcement points"], most, Kind::I32, 0, MOST_POINTS);
    b.ranged(&["Player", "Tactical aid points"], aid, Kind::F32, 0, MOST_AID);
    b.ranged(&["Player", "Most tactical aid points"], most_aid, Kind::F32, 1, MOST_AID);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn player(own: i32, most: i32, aid: f32, most_aid: f32) -> Vec<u8> {
        let mut d = vec![];
        for (name, v) in [
            ("myAP", own.to_le_bytes()),
            ("myRegrowthAP", [0; 4]),
            ("myCurrentMaxAP", most.to_le_bytes()),
            ("myHonors", aid.to_le_bytes()),
            ("myMaxHonors", most_aid.to_le_bytes()),
        ] {
            let name = format!("myPlayer.{name}");
            d.extend(1u32.to_le_bytes());
            d.extend((name.len() as u32).to_le_bytes());
            d.extend(name.as_bytes());
            d.extend(4u32.to_le_bytes());
            d.extend(v);
        }
        d
    }

    fn save(players: &[Vec<u8>]) -> Vec<u8> {
        let mut d = MAGIC.to_vec();
        d.resize(START, 5);
        d.extend(BODY);
        d.extend(7u32.to_le_bytes());
        d.extend([3; 50]);
        d.extend(players.concat());
        d.extend([4; 50]);
        d
    }

    #[test]
    fn changes_the_points_of_the_person_playing() {
        let d = save(&[player(0, 0, 0.0, 0.0), player(6000, 6000, 0.0, -1.0), player(400, 1200, 14.5, 40.0)]);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        crate::edit_fuzz::edits_hold("sample", &d, 30);
        assert_eq!(
            doc.view["Player"],
            json!({"Reinforcement points": 400, "Most reinforcement points": 1200, "Tactical aid points": 14.5, "Most tactical aid points": 40.0})
        );
        doc.set("/Player/Reinforcement points", json!(9000)).unwrap();
        doc.set("/Player/Tactical aid points", json!(80)).unwrap();
        assert!(doc.set("/Player/Reinforcement points", json!(-1)).is_err());
        let new = doc.to_bytes().unwrap();
        assert_eq!(new, save(&[player(0, 0, 0.0, 0.0), player(6000, 6000, 0.0, -1.0), player(9000, 1200, 80.0, 40.0)]));
    }

    #[test]
    fn leaves_saves_without_a_player_alone() {
        let d = save(&[player(0, 0, 0.0, 0.0), player(6000, 6000, 0.0, -1.0)]);
        assert!(parse(&d).is_err());
        let d = save(&[player(400, 1200, 14.5, 40.0)]);
        for n in 0..d.len() - 50 {
            assert!(!looks(&d[..n]) || parse(&d[..n]).is_err(), "{n}");
        }
    }
}
