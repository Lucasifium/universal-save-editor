//! Snow Plowing Simulator, `SnowPlow.sav`: an Unreal Engine save in which each thing in the
//! world keeps its own properties as a row of bytes. The names are Polish: `LS_Portfel` is the
//! wallet, `LS_Gracz Kalorie` and `LS_Gracz Temperatura` are the player's calories and body
//! temperature, and a vehicle in `LS_PojazydSave` is there to drive when it is `Dostepny`.

use super::fields::{Builder, Checksum, Kind};
use super::ue_tags::{tag, tags};
use crate::tree::TreeDoc;
use memchr::memmem;

pub const KIND: &str = "Snow Plowing Simulator save";

const CLASS: &[u8] = b"CSWAutoSaveObject\0";
const WALLET: &str = "LS_Portfel";
const VEHICLES: &[u8] = b"LS_PojazydSave\0\x0e\0\0\0ArrayProperty\0";
const VEHICLE: &[u8] = b"PojazdID_2_";

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && memmem::find(&d[..d.len().min(0x2000)], CLASS).is_some() && number(d, WALLET).is_some()
}

/// Where the number of the only property `name` is.
fn number(d: &[u8], name: &str) -> Option<usize> {
    let full = [&(name.len() as u32 + 1).to_le_bytes()[..], name.as_bytes(), &[0]].concat();
    let t = tag(d, memmem::find(d, &full)?)?;
    (t.kind == "FloatProperty" && t.end - t.at == 4).then_some(t.at)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let wallet = number(d, WALLET).ok_or(problem!(Missing, "The wallet was not found in this save"))?;
    let mut b = Builder::new(d);
    b.field(&["Player", "Money"], wallet, Kind::F32);
    if let Some(at) = number(d, "LS_Gracz Kalorie") {
        b.field(&["Player", "Calories"], at, Kind::F32);
    }
    if let Some(at) = number(d, "LS_Gracz Temperatura") {
        b.field(&["Player", "Body temperature"], at, Kind::F32);
    }
    // The first property of a vehicle is its number; the last vehicle ends the search.
    if let Some(from) = memmem::find(d, VEHICLES) {
        let list = tag(d, from - 4).map_or(from..from, |t| t.at..t.end);
        let mut row = 0;
        for at in memmem::find_iter(&d[list.clone()], VEHICLE).map(|p| p + list.start - 4) {
            let all: Vec<_> = tags(d, at).collect();
            let id = all.first().and_then(|t| super::ue_tags::text(d, t.at)).map(|(id, _)| id.trim_start_matches('V').trim_start_matches('0'));
            let ready = all.iter().find(|t| t.name.starts_with("Dostepny_") && t.kind == "BoolProperty");
            if let (Some(id), Some(ready)) = (id, ready) {
                row += 1;
                let row = row.to_string();
                b.info(&["Vehicles", &row, "Vehicle"], format!("Vehicle {id}"));
                b.tick(&["Vehicles", &row, "Available"], ready.at - 2, Kind::U8, 0);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn s(t: &str) -> Vec<u8> {
        [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), &[0]].concat()
    }

    fn property(name: &str, kind: &str, more: &[u8], value: &[u8]) -> Vec<u8> {
        [s(name), s(kind), (value.len() as u32).to_le_bytes().to_vec(), vec![0; 4], more.to_vec(), vec![0], value.to_vec()].concat()
    }

    #[test]
    fn the_wallet_and_the_vehicles_are_edited_in_place() {
        let mut d = b"GVAS\x02\0\0\0".to_vec();
        d.extend(s("/Script/CSW.CSWAutoSaveObject"));
        d.extend(property("LS_Gracz Kalorie", "FloatProperty", &[], &2500f32.to_le_bytes()));
        d.extend(property(WALLET, "FloatProperty", &[], &120.5f32.to_le_bytes()));
        let vehicle = |id: &str, ready: u8| [property("PojazdID_2_40B0", "NameProperty", &[], &s(id)), property("Dostepny_7_9518", "BoolProperty", &[ready], &[]), s("None")].concat();
        d.extend(property("LS_PojazydSave", "ArrayProperty", &s("StructProperty"), &[vehicle("V01", 1), vehicle("V12", 0)].concat()));
        d.extend(s("None"));
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(*t.view, json!({"Player": {"Money": 120.5, "Calories": 2500.0}, "Vehicles": {"1": {"Vehicle": "Vehicle 1", "Available": true}, "2": {"Vehicle": "Vehicle 12", "Available": false}}}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Player/Money", json!(5000.0)).unwrap();
        t.set("/Vehicles/2/Available", json!(true)).unwrap();
        let new = t.to_bytes().unwrap();
        assert_eq!(*parse(&new).unwrap().view, *t.view);
        assert!(!looks(&d[..60]));
    }
}
