//! FAST Racing NEO (Wii U, `save<n>.bin`): `sSavedata` and JSON, with zeros up to the size the
//! game sets aside. FAST RMX (Switch, `save.bin`) is the same game with more vehicles and cups.

use super::text_values::{between, TextValues};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "FAST Racing NEO save";
const HEAD: &[u8] = b"sSavedata{\n\"unlockedVehicles\":";
const VEHICLES: i64 = 10;
const LEAGUES: i64 = 3;

pub const RMX_KIND: &str = "FAST RMX save";
const RMX_HEAD: &[u8] = b"sSavedata\0{\n\"version\":";
const RMX_VEHICLES: i64 = 15;
const RMX_LEAGUES: [&str; 3] = [tx("Subsonic"), tx("Supersonic"), tx("Hypersonic")];

pub fn looks_rmx(d: &[u8]) -> bool {
    d.starts_with(RMX_HEAD)
}

/// The points are only shown: nothing says how high the game lets them go.
fn online(t: &mut TextValues, raw: &[u8], at: Option<std::ops::Range<usize>>) {
    if let Some(n) = at.and_then(|at| std::str::from_utf8(&raw[at]).ok()?.trim().parse::<i64>().ok()) {
        t.show(&[tx("Online points")], n);
    }
}

pub fn parse_rmx(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = text(d);
    let mut t = TextValues::new(raw);
    // Without zeros behind the text, the file is as long as the text.
    if raw.len() < d.len() {
        t.inside(d, put);
    }
    t.whole(&[tx("Vehicles unlocked")], between(raw, 0, "\n\"unlockedVehicles\":", b','), 1, RMX_VEHICLES);
    online(&mut t, raw, between(raw, 0, "\n\"onlinePoints\":", b'\n'));
    let starts: Vec<usize> = memchr::memmem::find_iter(raw, b"\"cupSaveInfo\":").collect();
    for (i, league) in RMX_LEAGUES.into_iter().enumerate() {
        let Some(&from) = starts.get(i) else { break };
        let end = starts.get(i + 1).copied().unwrap_or(raw.len());
        // A cup has its name first. The vehicles further on have no `unlocked`.
        for at in memchr::memmem::find_iter(&raw[from..end], b"\n\"name\":\"") {
            let Some(name) = between(raw, from + at, "\"name\":\"", b'"') else { break };
            let next = b"\",\n\"unlocked\":";
            if raw.get(name.end..name.end + next.len()) != Some(next) {
                continue;
            }
            let Ok(cup) = std::str::from_utf8(&raw[name.clone()]) else { continue };
            t.tick(&[league, cup, tx("Unlocked")], between(raw, name.end, "\"unlocked\":", b','));
        }
    }
    Ok(t.finish(RMX_KIND).with_note(tx("Close the game first.")))
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD) && d.ends_with(b"\0")
}

/// The text, without the zeros behind it.
fn text(d: &[u8]) -> &[u8] {
    &d[..d.iter().rposition(|b| *b != 0).map_or(0, |n| n + 1)]
}

fn put(file: &[u8], text: &[u8]) -> Vec<u8> {
    let mut out = text.to_vec();
    if out.len() < file.len() {
        out.resize(file.len(), 0);
        return out;
    }
    vec![]
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = text(d);
    let mut t = TextValues::new(raw);
    t.inside(d, put);
    let value = |name: &str| between(raw, 0, &format!("\n\"{name}\":"), b',');
    t.whole(&[tx("Vehicles unlocked")], value("unlockedVehicles"), 1, VEHICLES);
    t.whole(&[tx("Leagues unlocked")], value("unlockedLeague"), 1, LEAGUES);
    t.tick(&[tx("Jukebox")], value("jukeboxUnlocked"));
    online(&mut t, raw, value("onlinePoints"));
    Ok(t.finish(KIND).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut d = b"sSavedata{\n\"unlockedVehicles\":7,\n\"unlockedLeague\":1,\n\"jukeboxUnlocked\":0,\n\"league\":[],\n\"onlinePoints\":0,\n\"heroMode_oldUnlockedLevelNum\":0\n}\n".to_vec();
        d.resize(256, 0);
        d
    }

    #[test]
    fn the_file_keeps_its_size() {
        let d = save();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view, json!({"Vehicles unlocked": 7, "Leagues unlocked": 1, "Jukebox": false, "Online points": 0}));
        assert!(t.set("/Vehicles unlocked", 11.into()).is_err());
        t.set("/Vehicles unlocked", 10.into()).unwrap();
        t.set("/Jukebox", true.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view, json!({"Vehicles unlocked": 10, "Leagues unlocked": 1, "Jukebox": true, "Online points": 0}));
    }

    fn rmx() -> Vec<u8> {
        let cup = |name: &str| format!("{{\n\"name\":\"{name}\",\n\"unlocked\":0,\n\"unlockedFromStart\":0,\n\"bestRank\":0,\n\"levelSaveInfo\":[{{\n\"vehicleName\":\"Cebra\"\n}}\n]\n}}\n");
        let league = format!("{{\n\"cupSaveInfo\":[{},{}],\n\"played\":0,\n\"unlocked\":1\n}}\n", cup("Silicon"), cup("Thorium"));
        let mut d = b"sSavedata\0".to_vec();
        d.extend(format!("{{\n\"version\":30,\n\"unlockedVehicles\":9,\n\"leagues\":[{league},{league},{league}],\n\"vehicleSaveInfo\":[{{\n\"name\":\"Cebra\",\n\"used\":0\n}}\n],\n\"camView\":1,\n\"onlinePoints\":487\n}}").bytes());
        d.resize(4096, 0);
        d
    }

    #[test]
    fn rmx_cups_unlock() {
        let d = rmx();
        assert!(looks_rmx(&d) && !looks(&d));
        let mut t = parse_rmx(&d).unwrap();
        assert_eq!(t.view["Hypersonic"], json!({"Silicon": {"Unlocked": false}, "Thorium": {"Unlocked": false}}));
        assert_eq!((&t.view["Vehicles unlocked"], &t.view["Online points"]), (&json!(9), &json!(487)));
        t.set("/Supersonic/Thorium/Unlocked", true.into()).unwrap();
        t.set("/Vehicles unlocked", 15.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!((out.len(), parse_rmx(&out).unwrap().view), (d.len(), t.view.clone()));
        crate::edit_fuzz::edits_hold("save.bin", &d, 60);
        crate::edit_fuzz::edits_hold("save.bin", text(&d), 60);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save0.bin", &save(), 200);
    }
}
