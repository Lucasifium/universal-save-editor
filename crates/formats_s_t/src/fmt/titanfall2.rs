//! Titanfall 2 profile (`profile.cfg`): one setting to a line, its name and then the value in
//! quotes. The campaign's progress is kept among the settings of the menus.

use super::text_values::{between, TextValues};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Titanfall 2 profile";

const UNLOCKED: &str = "sp_unlockedMission";
/// The missions in order. The mission after the last one counts too, once the campaign is done.
const MISSIONS: [&str; 9] = [
    "The Pilot's Gauntlet",
    "BT-7274",
    "Blood and Rust",
    "Into the Abyss",
    "Effect and Cause",
    "The Beacon",
    "Trial by Fire",
    "The Ark",
    "The Fold Weapon",
];
const HARDEST: i64 = 3;

/// A setting stands at the start of its line.
fn setting(d: &[u8], name: &str) -> Option<Range<usize>> {
    if d.starts_with(name.as_bytes()) {
        return between(d, 0, &format!("{name} \""), b'"');
    }
    between(d, 0, &format!("\n{name} \""), b'"')
}

pub fn looks(d: &[u8]) -> bool {
    d.len() < 1 << 20 && setting(d, UNLOCKED).is_some() && setting(d, "sp_lastMission").is_some() && std::str::from_utf8(d).is_ok()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Titanfall 2 profile").into());
    }
    let mut t = TextValues::new(d);
    let most = MISSIONS.len() as i64;
    t.whole(&["Campaign", tx("Missions unlocked")], setting(d, UNLOCKED), 0, most);
    t.whole(&["Campaign", "Difficulty"], setting(d, "sp_difficulty"), 0, HARDEST);
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "cl_fovScale \"1\"\r\nsp_difficulty \"0\"\r\nsp_lastMission \"3\"\r\nsp_unlockedMission \"4\"\r\nsprint_camera_smoothing_enabled \"1\"\r\n";

    #[test]
    fn the_campaign_opens_and_saves() {
        let mut doc = parse(SAMPLE.as_bytes()).unwrap();
        assert_eq!(doc.view["Campaign"]["Missions unlocked"], 4);
        assert_eq!(doc.to_bytes().unwrap(), SAMPLE.as_bytes());
        assert!(doc.set("/Campaign/Missions unlocked", 10.into()).is_err());
        doc.set("/Campaign/Missions unlocked", 9.into()).unwrap();
        doc.set("/Campaign/Difficulty", 3.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(String::from_utf8(out.clone()).unwrap(), SAMPLE.replace("Mission \"4\"", "Mission \"9\"").replace("culty \"0\"", "culty \"3\""));
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", SAMPLE.as_bytes(), 30);
    }
}
