//! Mafia: The Old Country. An Unreal save whose parts are whole Unreal saves of their own, packed
//! into byte arrays. `Collectibles.sav` holds the dinari, `StoryProgression.sav` what Enzo carries.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::uprops::{get, int_at, props, text_of, Props};
use crate::tree::TreeDoc;

pub const KIND: &str = "Mafia: The Old Country save";
const PROFILE: &[u8] = b"/Script/H13SaveGame.H13ProfileDatastoreSaveGame\0";
const PLAYER: &[u8] = b"/Script/H13SaveGame.H13PlayerDataSaveGame\0";
/// Each set of gear the save keeps, and how the game uses it.
const SETS: [(&str, &str); 4] = [
    ("LastInventory", "Story"),
    ("LastExploreInventory", "Explore mode"),
    ("LastDLCInventory", "Man of Honor"),
    ("OverrideLastInventory", "Set by the chapter"),
];
const COUNTS: [(&str, &str, i64); 7] = [
    ("BandageCount", "Bandages", OPEN),
    ("WhetstoneCount", "Whetstones", OPEN),
    ("GrenadeCount", "Grenades", OPEN),
    ("CoinCount", "Coins to throw", OPEN),
    ("PistolAmmo", "Pistol ammo", OPEN),
    ("ShotgunAmmo", "Shotgun ammo", OPEN),
    ("RifleAmmo", "Rifle ammo", OPEN),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && (super::find_bytes(d, PROFILE).is_some() || super::find_bytes(d, PLAYER).is_some())
}

/// The values of the packed save of this class. A flag byte sits between its name and the list.
fn part(d: &[u8], class: &[u8]) -> Option<Props> {
    let at = super::find_bytes(d, class)? + class.len();
    (d.get(at) == Some(&0)).then_some(())?;
    Some(props(d, at + 1)?.0)
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let mut b = Builder::new(d);
    if let Some(p) = part(d, PROFILE) {
        b.ranged(&["Dinari"], int_at(&p, "Dinari")?, Kind::I32, 0, OPEN);
    }
    if let Some(p) = part(d, PLAYER) {
        for (id, set) in SETS {
            let Some(gear) = get(&p, id).filter(|x| x.ty == "StructProperty").and_then(|x| props(d, x.at)) else { continue };
            let mut any = false;
            for (id, name, max) in COUNTS {
                if let Some(at) = int_at(&gear.0, id) {
                    any |= b.ranged(&["Gear", set, name], at, Kind::I32, 0, max).is_some();
                }
            }
            // The weapons are only shown: other names have other lengths.
            for (id, name) in [("LongWeapon", "Long weapon"), ("ShortWeapon", "Pistol"), ("MeleeWeapon", "Knife")] {
                let tag = get(&gear.0, id).and_then(|x| props(d, x.at)).and_then(|(tag, _)| text_of(d, &tag, "TagName"));
                if let Some(last) = tag.as_deref().filter(|_| any).and_then(|t| t.rsplit('.').next()) {
                    b.info(&["Gear", set, name], words(last));
                }
            }
        }
    }
    (!b.is_empty()).then(|| b.finish(KIND, Checksum::None))
}

/// "PumpActionShotgun" as "Pump Action Shotgun", "Knife_08" as "Knife 08".
fn words(id: &str) -> String {
    let mut out = String::new();
    let mut before = ' ';
    for c in id.chars() {
        if c.is_uppercase() && before.is_lowercase() {
            out.push(' ');
        }
        out.push(if c == '_' { ' ' } else { c });
        before = c;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn put(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
    }

    fn prop(name: &str, ty: &str, value: &[u8]) -> Vec<u8> {
        [put(name), put(ty), vec![0; 4], (value.len() as u32).to_le_bytes().to_vec(), vec![0], value.to_vec()].concat()
    }

    fn list(parts: &[Vec<u8>]) -> Vec<u8> {
        [parts.concat(), put("None")].concat()
    }

    fn save(class: &[u8], parts: &[Vec<u8>]) -> Vec<u8> {
        [b"GVAS\x03\0\0\0", class, b"\0", &list(parts)[..]].concat()
    }

    #[test]
    fn dinari_and_gear_change_in_place() {
        let d = save(PROFILE, &[prop("Dinari", "IntProperty", &500i32.to_le_bytes())]);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        t.set("/Dinari", Value::from(9000)).unwrap();
        assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view["Dinari"], 9000);

        let tag = prop("ShortWeapon", "StructProperty", &list(&[prop("TagName", "NameProperty", &put("Weapon.Ranged.Short.Pistol.BigGun_2"))]));
        let gear = prop("LastInventory", "StructProperty", &list(&[tag, prop("BandageCount", "IntProperty", &2i32.to_le_bytes())]));
        let empty = prop("LastDLCInventory", "StructProperty", &list(&[]));
        let d = save(PLAYER, &[gear, empty]);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!((&t.view["Gear"]["Story"]["Pistol"], t.view["Gear"].get("Man of Honor")), (&"Big Gun 2".into(), None));
        assert!(t.set("/Gear/Story/Bandages", Value::from(5_000_000_000i64)).is_err());
        t.set("/Gear/Story/Bandages", Value::from(9)).unwrap();
        assert_eq!(t.to_bytes().unwrap().iter().zip(&d).filter(|(a, b)| a != b).count(), 1);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = save(PLAYER, &[prop("LastInventory", "StructProperty", &list(&[prop("CoinCount", "IntProperty", &[1, 0, 0, 0])]))]);
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
            let mut x = d.clone();
            x[n] ^= 0xFF;
            let _ = parse(&x);
        }
    }
}
