//! Quake and Hexen II level saves. Both games write every object as a block of `"name" "value"`
//! lines, and leave out whatever is zero. Quake keeps one file for the whole game (`s0.sav`);
//! Hexen II one for each map (`demo1.gip`), each with the player as it was left there.

use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const QUAKE: &str = "Quake save";
pub const HEXEN2: &str = "Hexen II save";
/// Both games write six decimals.
const PLACES: usize = 6;

const WEAPONS: [(&str, u32); 7] = [
    ("Double-barrelled shotgun", 2),
    ("Nailgun", 4),
    ("Super nailgun", 8),
    ("Grenade launcher", 16),
    ("Rocket launcher", 32),
    ("Thunderbolt", 64),
    ("Shotgun", 1),
];
const AMMO: [(&str, &str, i64); 4] = [("Shells", "ammo_shells", 100), ("Nails", "ammo_nails", 200), ("Rockets", "ammo_rockets", 100), ("Cells", "ammo_cells", 100)];

const CLASSES: [&str; 5] = ["Paladin", "Crusader", "Necromancer", "Assassin", "Demoness"];
const CRUSADER: usize = 2;
/// How many of one artifact anybody carries: one found lying about stops at 15, but a dropped
/// bag fills up to 25. A Crusader takes more flasks and glyphs.
const ARTIFACTS_MOST: i64 = 25;
const ARTIFACTS: [(&str, &str); 11] = [
    ("Torch", "cnt_torch"),
    ("Krater of Might", "cnt_mana_boost"),
    ("Chaos Device", "cnt_teleport"),
    ("Tome of Power", "cnt_tome"),
    ("Summoning Stone", "cnt_summon"),
    ("Invisibility Sphere", "cnt_invisibility"),
    ("Boots of Speed", "cnt_haste"),
    ("Disc of Repulsion", "cnt_blast"),
    ("Seal of the Ovinomancer", "cnt_polymorph"),
    ("Icon of the Defender", "cnt_invincibility"),
    ("Force Cube", "cnt_cubeofforce"),
];
const STATS: [(&str, &str); 4] = [("Strength", "strength"), ("Intelligence", "intelligence"), ("Wisdom", "wisdom"), ("Dexterity", "dexterity")];

/// The lines of the player's block.
fn player(d: &[u8]) -> Option<Range<usize>> {
    let name = memchr::memmem::find(d, b"\n\"classname\" \"player\"")?;
    let start = memchr::memmem::rfind(&d[..name], b"\n{")? + 2;
    let end = name + memchr::memmem::find(&d[name..], b"\n}")? + 1;
    Some(start..end)
}

fn value(d: &[u8], block: &Range<usize>, name: &str) -> Option<Range<usize>> {
    between(&d[..block.end], block.start, &format!("\n\"{name}\" \""), b'"')
}

pub fn looks(d: &[u8]) -> bool {
    let Some(rest) = d.strip_prefix(b"5\r\n").or_else(|| d.strip_prefix(b"5\n")) else { return false };
    // WRATH runs on the same engine and has a screen of its own.
    rest.first().is_some_and(|b| !b.is_ascii_control()) && !super::wrath::looks(d) && player(d).is_some_and(|p| value(d, &p, "health").is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let block = player(d).ok_or(problem!(NoPlayer, "This level save has no player in it"))?;
    let get = |name: &str| value(d, &block, name);
    let number = |name: &str| get(name).and_then(|r| std::str::from_utf8(&d[r]).ok()?.parse::<f64>().ok());
    let line_end = if d[..block.end].ends_with(b"\r\n") { "\r\n" } else { "\n" };
    let mut t = TextValues::new(d);
    // Something the player has none of is not in the file, so it gets a line of its own.
    let set = |t: &mut TextValues, path: &[&str], name: &str, most: i64| match get(name) {
        Some(at) => t.padded(path, Some(at), 0, most, PLACES),
        None => t.missing(path, block.end, (format!("\"{name}\" \""), format!("\"{line_end}")), 0, most, PLACES),
    };
    if let Some(class) = number("playerclass").map(|n| n as usize) {
        if let Some(name) = CLASSES.get(class.wrapping_sub(1)) {
            t.show(&["Hero", "Class"], *name);
        }
        for (shown, name) in [("Level", "level"), ("Experience", "experience")] {
            t.show(&["Hero", shown], number(name).unwrap_or_default().round() as i64);
        }
        t.decimal(&["Hero", "Health"], get("health"), 1.0, number("max_health").unwrap_or(1.0).max(1.0), PLACES);
        let mana = number("max_mana").unwrap_or_default() as i64;
        set(&mut t, &["Hero", "Blue mana"], "bluemana", mana);
        set(&mut t, &["Hero", "Green mana"], "greenmana", mana);
        for (shown, name) in STATS {
            t.show(&["Hero", shown], number(name).unwrap_or_default() as i64);
        }
        let more = |n| if class == CRUSADER { n } else { ARTIFACTS_MOST };
        for (shown, name, most) in [("Quartz Flask", "cnt_h_boost", more(30)), ("Mystic Urn", "cnt_sh_boost", ARTIFACTS_MOST), ("Glyph of the Ancients", "cnt_glyph", more(50))] {
            set(&mut t, &["Artifacts", shown], name, most);
        }
        for (shown, name) in ARTIFACTS {
            set(&mut t, &["Artifacts", shown], name, ARTIFACTS_MOST);
        }
        return Ok(t.finish(HEXEN2));
    }
    t.decimal(&["Player", "Health"], get("health"), 1.0, 250.0, PLACES);
    // Armour works only with a type, which comes with picking it up.
    if get("armortype").is_some() {
        set(&mut t, &["Player", "Armor"], "armorvalue", 200);
    }
    for (shown, name, most) in AMMO {
        set(&mut t, &["Ammo", shown], name, most);
    }
    // The status bar's big number is a copy of the ammunition of the weapon in hand.
    let in_hand = match number("weapon").map(|n| n as u32) {
        Some(1 | 2) => Some(AMMO[0]),
        Some(4 | 8) => Some(AMMO[1]),
        Some(16 | 32) => Some(AMMO[2]),
        Some(64) => Some(AMMO[3]),
        _ => None,
    };
    if let (Some((shown, name, _)), Some(at)) = (in_hand, get("currentammo")) {
        if number("currentammo") == Some(number(name).unwrap_or_default()) {
            t.also(&["Ammo", shown], at);
        }
    }
    for (shown, bit) in WEAPONS {
        t.bit(&["Weapons", shown, "Owned"], get("items"), bit, PLACES);
    }
    Ok(t.finish(QUAKE))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "5\r\nthe_Slipgate_Complex\r\n0.000000\r\n{\r\n}\r\n{\r\n\"classname\" \"worldspawn\"\r\n}\r\n{\r\n\"modelindex\" \"59.000000\"\r\n\"classname\" \"player\"\r\n";

    #[test]
    fn quake_ammo_and_weapons_change() {
        let d = format!("{HEAD}\"health\" \"100.000000\"\r\n\"ammo_shells\" \"25.000000\"\r\n\"items\" \"4353.000000\"\r\n}}\r\n{{\r\n\"health\" \"30.000000\"\r\n}}\r\n");
        assert!(looks(d.as_bytes()));
        let mut doc = parse(d.as_bytes()).unwrap();
        assert_eq!(doc.kind_name, QUAKE);
        assert_eq!(doc.to_bytes().unwrap(), d.as_bytes());
        assert!(doc.set("/Ammo/Shells", 101.into()).is_err());
        doc.set("/Ammo/Shells", 100.into()).unwrap();
        doc.set("/Ammo/Rockets", 7.into()).unwrap();
        doc.set("/Weapons/Rocket launcher/Owned", true.into()).unwrap();
        doc.set("/Weapons/Nailgun/Owned", true.into()).unwrap();
        doc.set("/Weapons/Shotgun/Owned", false.into()).unwrap();
        let want = d
            .replace("\"25.000000\"", "\"100.000000\"")
            .replace("\"4353.000000\"\r\n", "\"4388.000000\"\r\n\"ammo_rockets\" \"7.000000\"\r\n");
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out, want);
        assert_eq!(parse(out.as_bytes()).unwrap().view.pointer("/Ammo/Rockets").unwrap(), 7);
    }

    #[test]
    fn ammo_of_the_weapon_in_hand_is_written_twice() {
        let d = format!("{HEAD}\"health\" \"100.000000\"\r\n\"weapon\" \"4.000000\"\r\n\"currentammo\" \"30.000000\"\r\n\"ammo_shells\" \"30.000000\"\r\n\"ammo_nails\" \"30.000000\"\r\n}}\r\n");
        let mut doc = parse(d.as_bytes()).unwrap();
        doc.set("/Ammo/Shells", 40.into()).unwrap();
        doc.set("/Ammo/Nails", 90.into()).unwrap();
        let want = d
            .replace("\"currentammo\" \"30.", "\"currentammo\" \"90.")
            .replace("\"ammo_shells\" \"30.", "\"ammo_shells\" \"40.")
            .replace("\"ammo_nails\" \"30.", "\"ammo_nails\" \"90.");
        assert_eq!(String::from_utf8(doc.to_bytes().unwrap()).unwrap(), want);
    }

    #[test]
    fn hexen_mana_stays_under_its_own_limit() {
        let d = format!("{HEAD}\"playerclass\" \"3.000000\"\r\n\"level\" \"4.000000\"\r\n\"health\" \"51.250000\"\r\n\"max_health\" \"80.000000\"\r\n\"max_mana\" \"120.000000\"\r\n\"bluemana\" \"9.000000\"\r\n}}\r\n");
        let mut doc = parse(d.as_bytes()).unwrap();
        assert_eq!(doc.kind_name, HEXEN2);
        assert_eq!(doc.to_bytes().unwrap(), d.as_bytes());
        assert_eq!(doc.view.pointer("/Hero/Class").unwrap(), "Necromancer");
        assert!(doc.set("/Hero/Blue mana", 121.into()).is_err());
        assert!(doc.set("/Artifacts/Tome of Power", 26.into()).is_err());
        doc.set("/Hero/Blue mana", 120.into()).unwrap();
        doc.set("/Artifacts/Tome of Power", 15.into()).unwrap();
        doc.set("/Artifacts/Torch", 3.into()).unwrap();
        let want = d.replace("\"9.000000\"\r\n", "\"120.000000\"\r\n\"cnt_torch\" \"3.000000\"\r\n\"cnt_tome\" \"15.000000\"\r\n");
        assert_eq!(String::from_utf8(doc.to_bytes().unwrap()).unwrap(), want);
        for n in 0..d.len() {
            looks(&d.as_bytes()[..n]);
            let _ = parse(&d.as_bytes()[..n]);
        }
    }
}
