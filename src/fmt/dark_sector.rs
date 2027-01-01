//! Dark Sector saves (`<number>.SAV`, `CONTINUE.SAV`): the level's objects one after the other,
//! each with the lengths of its layer, its type and its settings before them. The settings are
//! plain text, and those of `/Types/PlayerInventory` are what the player carries.

use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;

pub const KIND: &str = "Dark Sector save";
const TYPE: &[u8] = b"\x16\0\0\0/Types/PlayerInventory";
const MOST_MONEY: i64 = i32::MAX as i64;

const WEAPONS: [(&str, &str); 6] =
    [("RazorDiscWeapon", "Glaive"), ("EmptyFragGrenade", "Grenades"), ("FragGrenade", "Grenades"), ("HandCannonWeapon", "Hand cannon"), ("BMTar", "Assault rifle"), ("M1PlayerTAR", "Assault rifle")];
/// The label, the line of the `Ammo` list, and where the game stops counting.
const AMMO: [(&str, usize, i64); 3] = [("Pistol rounds", 0, 350), ("Rifle rounds", 3, 800), ("Grenades", 4, 4)];

/// Where the length of the player's settings stands, and the settings.
fn inventory(d: &[u8]) -> Option<(usize, &[u8])> {
    if d.get(..4)? != [15, 0, 0, 0] || d.get(8..16)? != b"/Levels/" {
        return None;
    }
    let at = memchr::memmem::rfind(d, TYPE)? + TYPE.len();
    let n = u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize;
    let text = d.get(at + 4..(at + 4).checked_add(n)?)?;
    has_ammo(text).then_some((at, text))
}

fn has_ammo(text: &[u8]) -> bool {
    memchr::memmem::find(text, b"\nAmmo={").is_some()
}

/// Where one number of the `Ammo` list stands.
fn ammo(text: &[u8], line: usize) -> Option<std::ops::Range<usize>> {
    let list = between(text, 0, "\nAmmo={\n", b'}')?;
    let mut at = list.start;
    for (n, l) in text[list].split_inclusive(|b| *b == b'\n').enumerate() {
        if n == line {
            let start = at + l.iter().position(u8::is_ascii_digit)?;
            return Some(start..start + text[start..].iter().position(|b| !b.is_ascii_digit())?);
        }
        at += l.len();
    }
    None
}

fn put(file: &[u8], text: &[u8]) -> Vec<u8> {
    let Some((at, old)) = inventory(file) else { return file.to_vec() };
    [&file[..at], &(text.len() as u32).to_le_bytes(), text, &file[at + 4 + old.len()..]].concat()
}

pub fn looks(d: &[u8]) -> bool {
    inventory(d).is_some()
}

/// The lines of `name={ … }`, which stands at the start of a line.
fn lines(text: &str, name: &str) -> usize {
    let Some(start) = text.find(&format!("\n{name}={{\n")) else { return 0 };
    text[start + 1..].lines().skip(1).take_while(|l| *l != "}").count()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (_, raw) = inventory(d).ok_or(problem!(OtherFile, "This is not a Dark Sector save"))?;
    let mut t = TextValues::new(raw);
    t.inside(d, put);
    let money: &[&str] = &["Hayden", "Rubles"];
    if raw.starts_with(b"Money=") {
        t.whole(money, between(raw, 0, "Money=", b'\n'), 0, MOST_MONEY);
    } else {
        // The game leaves the line out while there is no money.
        t.missing(money, 0, ("Money=".into(), "\n".into()), 0, MOST_MONEY, 0);
    }
    for (label, line, most) in AMMO {
        t.whole(&["Ammunition", label], ammo(raw, line), 0, most);
    }
    let text = String::from_utf8_lossy(raw);
    t.show(&["Hayden", "Weapon upgrades to fit"], lines(&text, "WeaponUpgrades"));
    t.show(&["Hayden", "Weapon upgrades found"], lines(&text, "FoundUpgrades"));
    // A fitted weapon's upgrades close with a `}` at the start of a line, so the list
    // of weapons ends only where the ammo starts.
    let carried = text.split("\nAmmo={").next().unwrap_or_default();
    let names: Vec<String> = carried
        .lines()
        .filter_map(|l| l.trim().strip_prefix("Name=/Weapons/"))
        .filter_map(|path| path.rsplit('/').next())
        .filter(|id| *id != "NoWeapon")
        .map(|id| WEAPONS.iter().find(|w| w.0 == id).map_or_else(|| super::uprops::spaced(id.trim_end_matches("Weapon")), |w| w.1.to_string()))
        .collect();
    t.show(&["Hayden", "Weapons"], names.join(", "));
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(settings: &str) -> Vec<u8> {
        let mut d = vec![15, 0, 0, 0, 14, 0, 0, 0];
        d.extend(b"/Levels/A.scene");
        d.extend(TYPE);
        d.extend((settings.len() as u32).to_le_bytes());
        d.extend(settings.as_bytes());
        d.extend(b"\0\0\0\0/Types/Trigger");
        d
    }

    #[test]
    fn rubles_change_and_the_length_follows() {
        let with = "Money=8400\nSlot=0\nObjects={\n    {\n        Name=/Weapons/MorphWeapons/RazorDisc/RazorDiscWeapon\n    }\n}\nWeaponUpgrades={\n    WU_PUNCTURE,\n    WU_ACCURACY\n}\nAmmo={\n    350,\n    156,\n    25,\n    80,\n    1\n}\n";
        let d = save(with);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Hayden"]["Weapon upgrades to fit"], 2);
        assert_eq!(t.view["Hayden"]["Weapons"], "Glaive");
        t.set("/Hayden/Rubles", 100_000.into()).unwrap();
        t.set("/Ammunition/Rifle rounds", 800.into()).unwrap();
        assert!(t.set("/Ammunition/Grenades", 5.into()).is_err());
        assert_eq!(t.to_bytes().unwrap(), save(&with.replace("8400", "100000").replace(" 80,", " 800,")));

        let fitted = with.replace("RazorDiscWeapon\n", "RazorDiscWeapon\n        Properties=\"Upgrades={\n    WU_DOUBLER\n}\n\"\n    },\n    {\n        Name=/Weapons/TrooperAssaultRifle/BMTar\n");
        assert_eq!(parse(&save(&fitted)).unwrap().view["Hayden"]["Weapons"], "Glaive, Assault rifle");

        let without = &with[11..];
        let mut t = parse(&save(without)).unwrap();
        t.set("/Hayden/Rubles", 500.into()).unwrap();
        assert_eq!(t.to_bytes().unwrap(), save(&format!("Money=500\n{without}")));
    }
}
