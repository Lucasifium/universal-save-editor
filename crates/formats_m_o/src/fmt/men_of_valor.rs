//! Men of Valor saves (`Save/<date> - <campaign> - <mission>.usa`): text, with the map's actors one
//! after the other. The player's actor also holds what they carry. A value at the game's default,
//! such as full health, is left out.

use super::text_values::{between, TextValues};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Men of Valor save";
const PLAYER: &str = "Class=VietnamCharacters.PlayerCharacter Name=";
const RECORD: &str = "Class=VietnamGame.VietnamPlayerReplicationInfo Name=";
const MOST_COUNT: i64 = i32::MAX as i64;

/// Label, class and the most a full kit holds.
const AMMO: [(&str, &str, i64); 9] = [
    (tx("5.56 mm ammo"), "Ammo556NATO", 500),
    (tx("7.62 mm NATO ammo"), "Ammo762NATO", 200),
    (tx("7.62 mm belt ammo"), "Ammo762NATOBeltFed", 300),
    (tx("7.62 mm Warsaw Pact ammo"), "Ammo762WP", 500),
    (tx(".45 ammo"), "Ammo45Cal", 375),
    (tx("Fragmentation grenades"), "AmmoFragGrenade", 6),
    (tx("M79 grenades"), "AmmoM79FragGrenade", 15),
    (tx("M79 buckshot"), "AmmoM79Buckshot", 12),
    (tx("RPG-7 rockets"), "AmmoRPG7", 2),
];

/// The block in braces under the line of the first `class` in `within`.
fn block(d: &[u8], within: &Range<usize>, class: &str) -> Option<Range<usize>> {
    let at = within.start + memchr::memmem::find(&d[within.clone()], class.as_bytes())?;
    let line = at + memchr::memchr(b'\n', &d[at..within.end])?;
    let open = line + d[line..within.end].iter().position(|c| !c.is_ascii_whitespace())?;
    (d[open] == b'{').then_some(())?;
    Some(open..open + memchr::memchr(b'}', &d[open..within.end])?)
}

/// The value of the line `name=` in a block.
fn line(d: &[u8], within: &Range<usize>, name: &str) -> Option<Range<usize>> {
    between(&d[..within.end], within.start, &format!("\n{name}="), b'\n')
}

/// The player's actor, up to its end.
fn player(d: &[u8]) -> Option<Range<usize>> {
    let at = memchr::memmem::find(d, PLAYER.as_bytes())?;
    Some(at..at + memchr::memmem::find(&d[at..], b"END_ACTOR")?)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"LEVEL=") && player(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = player(d).ok_or(problem!(NoPlayer, "This Men of Valor save has no player in it"))?;
    let mut t = TextValues::new(d);
    match block(d, &all, PLAYER).and_then(|b| line(d, &b, "Health")) {
        Some(at) => t.whole(&["Dean", "Health"], Some(at), 1, 100),
        None => t.show(&["Dean", "Health"], 100),
    }
    if let Some(level) = between(d, 0, "LEVEL=", b'\n') {
        t.show(&["Dean", "Map"], String::from_utf8_lossy(&d[level]).into_owned());
    }
    let record = block(d, &all, RECORD);
    for (label, name) in [("Enemies killed", "iEnemiesKilled"), ("Headshots", "iHeadShots"), ("Shots fired", "iShotsFired"), ("Shots hit", "iShotsHit"), ("Hits taken", "iHitsTaken")] {
        t.whole(&["Mission", label], record.as_ref().and_then(|r| line(d, r, name)), 0, MOST_COUNT);
    }
    for (label, class, most) in AMMO {
        let of = block(d, &all, &format!("Class=VietnamWeapons.{class} Name="));
        t.whole(&["Ammo", label], of.and_then(|b| line(d, &b, "AmmoAmount")), 0, most);
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &str = "LEVEL=op1_l5e\nOPTIONS=?Class=?team=\nBEGIN_ACTOR=Ammo556NATO1\nClass=VietnamWeapons.Ammo556NATO Name=Ammo556NATO1\r\n{\r\nAmmoAmount=30\r\n}\r\nEND_ACTOR\nBEGIN_ACTOR=PlayerController0\nClass=VietnamCharacters.PlayerCharacter Name=PlayerCharacter0\r\n{\r\nHealth=60\r\n}\r\nClass=VietnamGame.VietnamPlayerReplicationInfo Name=Info1\r\n{\r\niShotsFired=537\r\niEnemiesKilled=82\r\n}\r\nClass=VietnamWeapons.Ammo762NATO Name=Ammo762NATO30\r\n{\r\nLocation=(X=1.0)\r\n}\r\nClass=VietnamWeapons.Ammo556NATO Name=Ammo556NATO25\r\n{\r\nAmmoAmount=167\r\n}\r\nEND_ACTOR\n";

    #[test]
    fn what_the_player_carries_changes_and_nothing_else() {
        assert!(looks(SAVE.as_bytes()));
        let mut doc = parse(SAVE.as_bytes()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAVE.as_bytes());
        assert_eq!((&doc.view["Dean"]["Health"], &doc.view["Ammo"]["5.56 mm ammo"]), (&60.into(), &167.into()));
        assert!(doc.view["Ammo"].get("7.62 mm NATO ammo").is_none());
        doc.set("/Ammo/5.56 mm ammo", 500.into()).unwrap();
        doc.set("/Dean/Health", 100.into()).unwrap();
        assert!(doc.set("/Ammo/5.56 mm ammo", 501.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out, SAVE.replace("=167", "=500").replace("Health=60", "Health=100").as_bytes());
    }

    #[test]
    fn full_health_is_not_in_the_save() {
        let doc = parse(SAVE.replace("Health=60\r\n", "").as_bytes()).unwrap();
        assert_eq!(doc.view["Dean"]["Health"], 100);
        assert!(!doc.editable.contains_key("/Dean/Health"));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE", SAVE.as_bytes(), 30);
    }
}
