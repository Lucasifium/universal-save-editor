//! NASCAR Heat 3 saves: `savedata0_y0.dat` with the career and `savedata0_ag.dat` with the
//! driver. A JSON text under a repeating key, with a CRC-32 of the text in its first object.

use super::super::fields::{unique, Builder, Checksum};
use super::super::sums::crc32;
use super::{set_json, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use serde_json::Value;
use std::ops::Range;

const KIND: &str = "NASCAR Heat 3 save";
const KEY: &[u8; 68] = b"hLEs8z7p45nHRqnzh4Bbxbeiwib0iubH8pldqn9uj0FbrreF8juh04Ph1n0f243nOIhf";
const START: &[u8] = b"{\r\n  \"$type\": \"MGI.Utility.MemCard.";
const SERIES: [(&str, &str); 4] = [("dirt", "Xtreme Dirt"), ("truck", "Truck Series"), ("xfinity", "Xfinity Series"), ("cup", "Cup Series")];
const CAR: [(&str, &str); 3] = [("engine", "Engine"), ("aerodynamics", "Aerodynamics"), ("suspension", "Suspension")];
const SKILLS: [(&str, &str); 3] = [("engineSkill", "Engine"), ("aerodynamicsSkill", "Aerodynamics"), ("suspensionSkill", "Suspension")];
/// The best skill of a team member seen in a saved career.
const SKILL: i64 = 15;
/// The most money and fans in a saved career.
const MONEY: i64 = 489_632;
const FANS: i64 = 461;

fn turned(d: &[u8]) -> Vec<u8> {
    d.iter().zip(KEY.iter().cycle()).map(|(a, k)| a ^ k).collect()
}

/// The checksum stands in the first object of the text.
fn sum_at(text: &[u8]) -> Option<Range<usize>> {
    const NAME: &[u8] = b"\"checksum\": ";
    let from = memchr::memmem::find(&text[..text.len().min(2_048)], NAME)? + NAME.len();
    let n = text[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    (n > 0).then_some(from..from + n)
}

/// The checksum of the text, taken with a 0 in its own place.
fn sum(text: &[u8], at: &Range<usize>) -> u32 {
    crc32(&[&text[..at.start], b"0", &text[at.end..]].concat())
}

fn put(_: &[u8], text: &[u8]) -> Vec<u8> {
    let mut text = text.to_vec();
    if let Some(at) = sum_at(&text) {
        let now = sum(&text, &at).to_string();
        text.splice(at, now.bytes());
    }
    turned(&text)
}

fn open(d: &[u8]) -> Option<String> {
    (d.len() > 256 && turned(&d[..START.len()]) == START).then_some(())?;
    let text = turned(d);
    let at = sum_at(&text)?;
    (text[at.clone()] == *sum(&text, &at).to_string().as_bytes()).then_some(())?;
    String::from_utf8(text).ok()
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

fn list(v: &Value) -> impl Iterator<Item = (usize, &Value)> {
    v["$values"].as_array().into_iter().flatten().enumerate()
}

/// A whole number that can be changed, 0 to `most`.
fn whole(b: &mut Builder, path: &[&str], v: &Value, base: &str, key: &str, most: i64) {
    if let Some(n) = v[key].as_i64().filter(|n| (0..=i64::from(i32::MAX)).contains(n)) {
        b.count(path, n, 0, most.max(n), format!("{base}/{key}"));
    }
}

fn career(b: &mut Builder, base: &str, v: &Value) {
    let state = &v["careerPlayerState"];
    let base_state = format!("{base}/careerPlayerState");
    for key in ["characterFirstName", "characterLastName"] {
        if let Some(name) = state["data"][key].as_str() {
            b.info(&["Driver", if key.contains("First") { tx("First name") } else { tx("Last name") }], name);
        }
    }
    whole(b, &["Driver", tx("Money")], &state["wallet"], &format!("{base_state}/wallet"), "balance", MONEY);
    whole(b, &["Driver", tx("Money earned in all")], &state["wallet"], &format!("{base_state}/wallet"), "totalEarnings", MONEY);
    whole(b, &["Driver", tx("Fans")], &state["fans"], &format!("{base_state}/fans"), "fans", FANS);
    let mut seen = Vec::new();
    for (series, title) in SERIES {
        let mut cars = 0;
        for (bay, team) in list(&v["facilities"][series]["teamBays"]) {
            let at = format!("{base}/facilities/{series}/teamBays/$values/{bay}");
            for (i, car) in list(&team["allChassis"]) {
                cars += 1;
                let row = format!("{title} {cars}");
                if let Some(name) = car["name"].as_str() {
                    b.info(&["Cars", &row, tx("Built for")], name);
                }
                for (key, label) in CAR {
                    whole(b, &["Cars", &row, label], car, &format!("{at}/allChassis/$values/{i}"), key, 100);
                }
            }
            for (i, person) in list(&team["employees"]) {
                let row = unique(&mut seen, person["name"].as_str().unwrap_or(title));
                for (key, label) in SKILLS {
                    whole(b, &["Team", &row, label], person, &format!("{at}/employees/$values/{i}"), key, SKILL);
                }
            }
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let text = open(d).ok_or(ODD)?;
    let v: Value = serde_json::from_str(&text).map_err(|_| ODD)?;
    let mut b = Builder::new(text.as_bytes());
    b.inside(d, put);
    for (i, part) in list(&v["objs"]) {
        let base = format!("/objs/$values/{i}/data");
        match part["name"].as_str() {
            Some("CareerState") => career(&mut b, &format!("{base}/careerProgress"), &part["data"]["careerProgress"]),
            Some("PlayerState") => {
                let own = &part["data"]["shared_stats"];
                for (key, label) in [("wins", tx("Wins")), ("races", tx("Races"))] {
                    if let Some(n) = own[key].as_i64() {
                        b.info(&["Record", label], n);
                    }
                }
            }
            _ => {}
        }
    }
    if b.is_empty() {
        return Err(ODD.into());
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(set_json)))
}

/// The labels that only stand in the tables above.
#[allow(dead_code)]
fn labels() -> [&'static str; 3] {
    [tx("Engine"), tx("Aerodynamics"), tx("Suspension")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let text = r#"{
  "$type": "MGI.Utility.MemCard.MemCardSystem+MemCardSaveBlob, Assembly-CSharp",
  "objs": {
    "$values": [
      {
        "name": "MemCardSystemHeader0_y0",
        "checksum": 0
      },
      {
        "name": "PlayerState",
        "data": {
          "shared_stats": {
            "wins": 3,
            "races": 24,
            "miles_raced": 77.37101
          }
        }
      },
      {
        "name": "CareerState",
        "data": {
          "careerProgress": {
            "careerPlayerState": {
              "data": {
                "characterFirstName": "Race",
                "characterLastName": "Driver"
              },
              "wallet": {
                "totalEarnings": 489632,
                "balance": 489632
              },
              "fans": {
                "fans": 461
              }
            },
            "facilities": {
              "dirt": {
                "teamBays": {
                  "$values": [
                    {
                      "allChassis": {
                        "$values": [
                          {
                            "engine": 40,
                            "aerodynamics": 41,
                            "suspension": 42
                          }
                        ]
                      },
                      "employees": {
                        "$values": [
                          {
                            "name": "Sam Hill",
                            "engineSkill": 5
                          }
                        ]
                      }
                    },
                    {
                      "allChassis": {
                        "$values": [
                          {
                            "engine": 11
                          }
                        ]
                      },
                      "employees": null
                    }
                  ]
                }
              },
              "cup": {
                "teamBays": null
              }
            }
          }
        }
      }
    ]
  }
}"#;
        put(&[], text.replace('\n', "\r\n").as_bytes())
    }

    #[test]
    fn career_and_team() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Cars"]["Xtreme Dirt 2"], serde_json::json!({"Engine": 11}));
        doc.set("/Driver/Money", MONEY.into()).unwrap();
        doc.set("/Cars/Xtreme Dirt 1/Engine", 100.into()).unwrap();
        doc.set("/Team/Sam Hill/Engine", SKILL.into()).unwrap();
        assert!(doc.set("/Team/Sam Hill/Engine", (SKILL + 1).into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        let again = parse(&out).unwrap();
        assert_eq!((&again.view["Driver"]["Money"], &again.view["Cars"]["Xtreme Dirt 1"]["Engine"]), (&MONEY.into(), &100.into()));
        assert_eq!(open(&out).unwrap().matches("77.37101").count(), 1);
        let mut bad = d.clone();
        bad[900] ^= 1;
        assert!(!looks(&bad) && !looks(&vec![0; d.len()]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("savedata0_y0.dat", &sample(), 30);
    }
}
