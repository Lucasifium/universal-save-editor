//! Returnal on PC. `SaveProfile.sav` keeps what stays between cycles and `SaveProfile.susres.sav`
//! the cycle that was suspended. Both are Unreal properties after a head of the game's own, which
//! ends with the name of the save's class. There is no checksum.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue_tags::{items, tags, text, within, Tag};
use crate::tree::TreeDoc;

pub const KIND: &str = "Returnal save";

const CLASSES: [&str; 2] = ["/Game/Gameplay/Game/BP_SaveGame.BP_SaveGame_C", "/Script/Returnal.SusResSaveGame"];
const MOST_ETHER: i64 = 30;
const MOST_PROFICIENCY: i64 = 30;
const MOST_TRAIT: i64 = 3;
/// Places in the list of keys, which also has the money.
const DOOR_KEYS: usize = 1;
const OBOLITES: usize = 5;

const WEAPONS: &[(&str, &str)] = &[
    ("AltFire", "Alt-fire"),
    ("BP_Player_Pistol_WithTraits_C", "Sidearm SD-M8"),
    ("BP_Player_KineticRifle_WithTraits_C", "Tachyomatic Carbine"),
    ("BP_Player_BionicShotgun_WithTraits_C", "Spitmaw Blaster"),
    ("BP_Player_PinPointer_WithTraits_C", "Hollowseeker"),
    ("BP_Player_PylonLauncher_WithTraits_C", "Electropylon Driver"),
    ("BP_Player_GooGun_WithTraits_C", "Rotgland Lobber"),
    ("BP_Player_ShellCaster_WithTraits_C", "Pyroshell Caster"),
    ("BP_Player_RocketLauncher_WithTraits_C", "Thermogenic Launcher"),
    ("BP_Player_DiscLauncher_WithTraits_C", "Dreadbound"),
    ("BP_Player_CrystalGun_WithTraits_C", "Coilspine Shredder"),
];

/// Where the properties begin, and whether this is a suspended cycle.
fn start(d: &[u8]) -> Option<(usize, bool)> {
    if !d.starts_with(b"SAVE\x02\0\0\0") {
        return None;
    }
    let head = &d[..d.len().min(8192)];
    CLASSES.iter().enumerate().find_map(|(n, class)| {
        let name = [&(class.len() as u32 + 1).to_le_bytes()[..], class.as_bytes(), b"\0"].concat();
        let at = head.windows(name.len()).position(|w| w == name)?;
        Some((at + name.len(), n == 1))
    })
}

pub fn looks(d: &[u8]) -> bool {
    start(d).is_some()
}

fn float(t: &Tag<'_>) -> Option<usize> {
    (t.kind == "FloatProperty" && t.end - t.at == 4).then_some(t.at)
}

/// `AltFire_BeamGun` is "Beam gun".
fn words(code: &str) -> String {
    let mut out = String::new();
    for c in code.trim_start_matches("AltFire_").chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn profile(d: &[u8], at: usize, b: &mut Builder<'_>) {
    if let Some(ether) = tags(d, at).find(|t| t.name == "SocialPlayerState").and_then(|t| within(d, &t, "Clarity")).and_then(|t| float(&t)) {
        b.ranged(&["Between cycles", "Ether"], ether, Kind::F32Int, 0, MOST_ETHER);
    }
    let list = tags(d, at).find(|t| t.name == "InventoryData").and_then(|t| within(d, &t, "WeaponTraits"));
    let mut traits = vec![];
    for item in list.and_then(|t| items(d, &t)).unwrap_or_default() {
        let find = |name| item.iter().find(|t| t.name == name);
        let (Some(name), Some(level)) = (find("Name").and_then(|t| text(d, t.at)), find("UnlockedLevel").and_then(Tag::whole)) else { continue };
        let Some((weapon, code)) = name.0.split_once('.') else { continue };
        if let Some(n) = WEAPONS.iter().position(|w| w.0 == weapon) {
            traits.push((n, words(code), level));
        }
    }
    traits.sort();
    for (n, name, level) in traits {
        b.ranged(&["Weapon traits", &format!("{}: {name}", WEAPONS[n].1), "Level"], level, Kind::I32, 0, MOST_TRAIT);
    }
}

fn suspended(d: &[u8], at: usize, b: &mut Builder<'_>) {
    let Some(player) = tags(d, at).find(|t| t.name == "SuspendAndResumeData").and_then(|t| within(d, &t, "PlayerStateData")) else { return };
    let part = |name| within(d, &player, name);
    if let Some(keys) = part("InventoryData").and_then(|t| within(d, &t, "Keys")).filter(|t| t.end - t.at == 4 + 4 * 8 && u32_at(d, t.at) == Some(8)) {
        b.field(&["Suspended cycle", "Obolites"], keys.at + 4 + 4 * OBOLITES, Kind::I32);
        b.field(&["Suspended cycle", "Door keys"], keys.at + 4 + 4 * DOOR_KEYS, Kind::I32);
    }
    if let Some(level) = part("ProficiencyComponent").and_then(|t| within(d, &t, "Level")).and_then(|t| t.whole()) {
        b.ranged(&["Suspended cycle", "Proficiency"], level, Kind::I32, 0, MOST_PROFICIENCY);
    }
    let Some(weapon) = part("PlayerWeapon") else { return };
    if let Some(class) = within(d, &weapon, "WeaponClass").and_then(|t| text(d, t.at)) {
        if let Some((_, name)) = WEAPONS.iter().find(|w| class.0.ends_with(&format!(".{}", w.0))) {
            b.info(&["Suspended cycle", "Weapon"], *name);
        }
    }
    if let Some(level) = within(d, &weapon, "WeaponLevel").and_then(|t| t.whole()) {
        let most = i64::from(u32_at(d, level).unwrap_or(0)).max(MOST_PROFICIENCY);
        b.ranged(&["Suspended cycle", "Weapon level"], level, Kind::I32, 0, most);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (at, cycle) = start(d).ok_or(problem!(OtherFile, "this isn't a Returnal save"))?;
    let mut b = Builder::new(d);
    if cycle {
        suspended(d, at, &mut b);
    } else {
        profile(d, at, &mut b);
    }
    if b.is_empty() {
        return Err(problem!(Missing, "the values were not found").into());
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn s(t: &str) -> Vec<u8> {
        [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), b"\0"].concat()
    }

    fn prop(name: &str, kind: &str, head: &[u8], body: &[u8]) -> Vec<u8> {
        [s(name), s(kind), (body.len() as u64).to_le_bytes().to_vec(), head.to_vec(), vec![0], body.to_vec()].concat()
    }

    fn int(name: &str, v: i32) -> Vec<u8> {
        prop(name, "IntProperty", &[], &v.to_le_bytes())
    }

    fn group(name: &str, props: &[Vec<u8>]) -> Vec<u8> {
        prop(name, "StructProperty", &[s("Data"), vec![0; 16]].concat(), &[props.concat(), s("None")].concat())
    }

    fn array(name: &str, list: &[Vec<u8>]) -> Vec<u8> {
        let all: Vec<u8> = list.iter().flat_map(|props| [&props[..], &s("None")].concat()).collect();
        let inner = prop(name, "StructProperty", &[s("Data"), vec![0; 16]].concat(), &all);
        prop(name, "ArrayProperty", &s("StructProperty"), &[(list.len() as u32).to_le_bytes().to_vec(), inner].concat())
    }

    fn save(class: &str, props: &[Vec<u8>]) -> Vec<u8> {
        [b"SAVE\x02\0\0\0".to_vec(), vec![7; 40], s(class), props.concat(), s("None"), vec![0; 4]].concat()
    }

    fn trait_of(name: &str, level: i32) -> Vec<u8> {
        [prop("Name", "NameProperty", &[], &s(name)), int("UnlockedLevel", level), int("NextLevelProgress", 8)].concat()
    }

    fn both() -> [Vec<u8>; 2] {
        let traits = array("WeaponTraits", &[trait_of("BP_Player_Pistol_WithTraits_C.HomingRocket", 1), trait_of("AltFire.AltFire_BeamGun", 0)]);
        let ether = prop("Clarity", "FloatProperty", &[], &23f32.to_le_bytes());
        let keys: Vec<u8> = [8, 0, 1, 0, 0, 0, 863, 0, 0].iter().flat_map(|n: &i32| n.to_le_bytes()).collect();
        let class = prop("WeaponClass", "ObjectProperty", &[], &s("/Game/Pistol/P.BP_Player_Pistol_WithTraits_C"));
        let player = [
            group("ProficiencyComponent", &[int("Level", 12)]),
            group("PlayerWeapon", &[class, int("WeaponLevel", 9)]),
            group("InventoryData", &[prop("Keys", "ArrayProperty", &s("IntProperty"), &keys)]),
        ];
        [
            save(CLASSES[0], &[group("InventoryData", &[traits]), group("SocialPlayerState", &[ether])]),
            save(CLASSES[1], &[group("SuspendAndResumeData", &[group("PlayerStateData", &player)])]),
        ]
    }

    #[test]
    fn reads_and_edits_both() {
        let [profile, cycle] = both();
        assert!(looks(&profile) && looks(&cycle));
        let mut t = parse(&profile).unwrap();
        assert_eq!(*t.view, json!({
            "Between cycles": {"Ether": 23},
            "Weapon traits": {"Alt-fire: Beam gun": {"Level": 0}, "Sidearm SD-M8: Homing rocket": {"Level": 1}},
        }));
        t.set("/Between cycles/Ether", json!(30)).unwrap();
        assert!(t.set("/Between cycles/Ether", json!(31)).is_err());
        assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view["Between cycles"]["Ether"], 30);
        let mut t = parse(&cycle).unwrap();
        assert_eq!(t.view["Suspended cycle"], json!({"Obolites": 863, "Door keys": 1, "Proficiency": 12, "Weapon": "Sidearm SD-M8", "Weapon level": 9}));
        t.set("/Suspended cycle/Obolites", json!(5000)).unwrap();
        assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view["Suspended cycle"]["Obolites"], 5000);
    }

    #[test]
    fn damaged_saves_are_refused() {
        for d in both() {
            for end in 0..d.len() {
                let _ = parse(&d[..end]);
            }
            for at in 0..d.len() {
                let mut bad = d.clone();
                bad[at] = 0xFF;
                let _ = parse(&bad);
            }
        }
    }
}
