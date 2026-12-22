//! MechWarrior 5: Mercenaries campaign saves: Unreal 4 property lists without the usual `GVAS`
//! header. Each part of the campaign is an object packed into the `PersistentModelData` bytes, as its
//! class name and then a property list of its own. There is no checksum.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::{get, int, int_at, props4, structs4, text, text_of, u32_at, Prop, Props};
use crate::tree::TreeDoc;
use std::collections::HashSet;

pub const KIND: &str = "MechWarrior 5 save";
const START: &[u8] = b"\x0e\0\0\0GameModeClass\0\x0f\0\0\0ObjectProperty\0";
const MODEL: &[u8] = b"/Script/MechWarrior.";

/// The six skills with a limit of their own for every pilot.
const SKILLS: [(&str, &str); 6] =
    [("Ballistics", "Ballistics"), ("Energy", "Energy"), ("Missile", "Missiles"), ("Evasiveness", "Evasion"), ("Shielding", "Shielding"), ("HeatManagement", "Heat management")];
/// Pilots stop gaining experience in a skill here.
const MOST_XP: i64 = 20_000;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(START) && super::find_bytes(&d[..d.len().min(4096)], MODEL).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a MechWarrior 5 save".into());
    }
    read(d).ok_or_else(|| "this MechWarrior 5 save could not be read".into())
}

/// The property list inside a struct property.
fn inner(d: &[u8], list: &[Prop], name: &str) -> Option<Props> {
    let p = get(list, name).filter(|p| p.ty == "StructProperty")?;
    let (out, end) = props4(d, p.at)?;
    (end <= p.end).then_some(out)
}

/// The property list of one of the campaign's parts, past its class name.
fn model(d: &[u8], models: &[Prop], name: &str) -> Option<Props> {
    let p = get(models, name).filter(|p| p.ty == "ObjectProperty")?;
    let (out, end) = props4(d, text(d, p.at)?.1)?;
    (end <= p.end).then_some(out)
}

/// The property lists of an array of structs.
fn rows(d: &[u8], list: &[Prop], name: &str) -> Option<Vec<Props>> {
    let p = get(list, name)?;
    let (n, mut at) = structs4(d, p)?;
    let mut out = vec![];
    for _ in 0..n {
        let (row, next) = props4(d, at)?;
        (next <= p.end).then(|| out.push(row))?;
        at = next;
    }
    Some(out)
}

/// A text the way Unreal keeps translatable ones: flags, then either a plain text or its place in the
/// translation tables with the English text last.
fn label(d: &[u8], p: &Prop) -> Option<String> {
    let at = p.at + 5;
    let out = match d.get(p.at + 4)? {
        0xff if u32_at(d, at)? == 1 => text(d, at + 4)?.0,
        0 => text(d, text(d, text(d, at)?.1)?.1)?.0,
        _ => return None,
    };
    (!out.trim().is_empty() && p.end <= d.len()).then(|| out.trim().to_string())
}

/// The name of the game asset a struct points to.
fn asset(d: &[u8], list: &[Prop], name: &str) -> Option<String> {
    text_of(d, &inner(d, &inner(d, list, name)?, "ID")?, "PrimaryAssetName")
}

/// "AC10_Standard_Half_AmmoEquipment" as "AC 10 half ammo", "MediumLaser_Lvl2" as "Medium Laser (level 2)".
fn title(id: &str) -> String {
    let (body, level) = match id.rsplit_once("_Lvl") {
        Some((body, n)) => (body, Some(n)),
        None => (id, None),
    };
    let (body, ammo) = match body.strip_suffix("_AmmoEquipment") {
        Some(rest) => match rest.strip_suffix("_Half") {
            Some(rest) => (rest, " half ammo"),
            None => (rest, " ammo"),
        },
        None => (body.strip_suffix("_Equipment").unwrap_or(body), ""),
    };
    let body: String = body.split('_').filter(|w| *w != "Standard").collect::<Vec<_>>().join(" ");
    let c: Vec<char> = body.chars().collect();
    let mut out = String::new();
    for (i, &x) in c.iter().enumerate() {
        if i > 0 && c[i - 1] != ' ' && x != ' ' {
            let last = c[i - 1];
            let next_small = c.get(i + 1).is_some_and(|n| n.is_lowercase());
            if (last.is_lowercase() && !x.is_lowercase()) || (last.is_alphabetic() && x.is_ascii_digit()) || (last.is_uppercase() && x.is_uppercase() && next_small) {
                out.push(' ');
            }
        }
        out.push(x);
    }
    out.push_str(ammo);
    if let Some(n) = level {
        out.push_str(&format!(" (level {n})"));
    }
    out
}

/// `name`, with a number behind it when it is already taken.
fn unique(seen: &mut HashSet<String>, name: String) -> String {
    let mut out = name.clone();
    let mut n = 2;
    while !seen.insert(out.clone()) {
        out = format!("{name} ({n})");
        n += 1;
    }
    out
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    // The file ends after its two properties, or with a closing "None" and padding.
    let (name, at) = text(d, 0)?;
    let mode = u32_at(d, text(d, at)?.1).filter(|_| name == "GameModeClass")?;
    let at = text(d, at)?.1.checked_add(9)?.checked_add(mode)?;
    let (name, at) = text(d, at)?;
    let (_, at) = text(d, at)?;
    let size = u32_at(d, at).filter(|_| name == "PersistentModelData")?;
    let at = text(d, at + 8)?.1 + 1;
    let end = at.checked_add(size).filter(|&e| e <= d.len())?;
    if u32_at(d, at)?.checked_add(4)? != size {
        return None;
    }
    let (models, stop) = props4(d, at + 4)?;
    if stop > end {
        return None;
    }

    let mut b = Builder::new(d);
    if let Some(inv) = model(d, &models, "InventoryModel") {
        if let Some(p) = inner(d, &inv, "AvailableCBills").and_then(|m| get(&m, "Value").filter(|p| p.ty == "Int64Property" && p.end - p.at == 8).cloned()) {
            b.ranged(&["Company", "C-Bills"], p.at, Kind::U64, 0, 999_999_999);
        }
        for (key, what, id) in [("WeaponInventory", "Weapons", "WeaponId"), ("EquipmentInventory", "Equipment", "EquipmentId")] {
            let mut seen = HashSet::new();
            for item in inner(d, &inv, key).and_then(|l| rows(d, &l, "Items")).unwrap_or_default() {
                let (Some(data), Some(at)) = (inner(d, &item, "ItemData"), int_at(&item, "Count")) else { continue };
                let Some(id) = asset(d, &data, id) else { continue };
                let fit = text_of(d, &data, "HealthState").is_none_or(|h| h.ends_with("::Healthy"));
                let name = title(&id) + if fit { "" } else { " (damaged)" };
                b.ranged(&[what, &unique(&mut seen, name)], at, Kind::I32, 1, 99);
            }
        }
    }
    if let Some(company) = model(d, &models, "MercCompanyModel") {
        if let Some(n) = int(d, &company, "Reputation") {
            b.info(&["Company", "Reputation"], n);
        }
        if let Some(stats) = inner(d, &company, "CompanyMissionStats") {
            if let Some(n) = int(d, &stats, "MissionsUndertaken") {
                b.info(&["Company", "Missions"], n);
            }
            if let Some(n) = int(d, &stats, "TimePlayed") {
                b.info(&["Company", "Hours played"], n / 3600);
            }
        }
        for row in inner(d, &company, "FactionStandingList").and_then(|l| rows(d, &l, "Standings")).unwrap_or_default() {
            if let (Some(id), Some(at)) = (asset(d, &row, "Faction"), int_at(&row, "Standing")) {
                b.ranged(&["Standing", &title(&id)], at, Kind::I32, -200, 300);
            }
        }
    }
    if let Some(roster) = model(d, &models, "RosterModel") {
        let mut seen = HashSet::new();
        for pilot in rows(d, &roster, "PilotRoster").unwrap_or_default() {
            let (Some(who), Some(skills)) = (inner(d, &pilot, "PersonaData"), inner(d, &pilot, "Skills")) else { continue };
            let Some(name) = ["Callsign", "FullName"].iter().find_map(|k| label(d, get(&who, k)?)) else { continue };
            let name = unique(&mut seen, name);
            for (key, shown) in SKILLS {
                let Some(skill) = inner(d, &skills, key) else { continue };
                if let Some(at) = int_at(&skill, "TotalExp") {
                    b.ranged(&["Pilot experience", &name, shown], at, Kind::I32, 0, MOST_XP);
                }
                if let Some(p) = get(&skill, "SkillCap").filter(|p| p.ty == "ByteProperty" && p.end - p.at == 1) {
                    b.ranged(&["Pilot skill limits", &name, shown], p.at, Kind::U8, 1, 10);
                }
            }
            if let Some(at) = int_at(&pilot, "SalaryCBills") {
                b.info(&["Pilot experience", &name, "Salary"], u32_at(d, at)? as u32 as i32);
            }
        }
    }
    (!b.is_empty()).then(|| b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn words(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
    }

    fn prop(name: &str, ty: &str, of: &[u8], value: &[u8]) -> Vec<u8> {
        [words(name), words(ty), (value.len() as u32).to_le_bytes().to_vec(), vec![0; 4], of.to_vec(), vec![0], value.to_vec()].concat()
    }

    fn list(parts: &[Vec<u8>]) -> Vec<u8> {
        [parts.concat(), words("None")].concat()
    }

    fn number(name: &str, n: i32) -> Vec<u8> {
        prop(name, "IntProperty", &[], &n.to_le_bytes())
    }

    fn strukt(name: &str, parts: &[Vec<u8>]) -> Vec<u8> {
        prop(name, "StructProperty", &[words("Some"), vec![0; 16]].concat(), &list(parts))
    }

    fn array(name: &str, rows: &[Vec<u8>]) -> Vec<u8> {
        let tag = prop(name, "StructProperty", &[words("Some"), vec![0; 16]].concat(), &[]);
        prop(name, "ArrayProperty", &words("StructProperty"), &[(rows.len() as u32).to_le_bytes().to_vec(), tag, rows.concat()].concat())
    }

    fn object(name: &str, parts: &[Vec<u8>]) -> Vec<u8> {
        prop(name, "ObjectProperty", &[], &[words("/Script/MechWarrior.Some"), list(parts)].concat())
    }

    fn asset(name: &str, id: &str) -> Vec<u8> {
        strukt(name, &[strukt("ID", &[prop("PrimaryAssetName", "NameProperty", &[], &words(id))])])
    }

    fn item(key: &str, id: &str, health: &str, n: i32) -> Vec<u8> {
        let health = prop("HealthState", "EnumProperty", &words("EMWHealthState"), &words(&format!("EMWHealthState::{health}")));
        list(&[strukt("ItemData", &[asset(key, id), health]), number("Count", n)])
    }

    fn pilot(name: &str, translated: bool) -> Vec<u8> {
        let text = match translated {
            true => [vec![0; 5], words(""), words("ABCD"), words(name)].concat(),
            false => [vec![2, 0, 0, 0, 0xff, 1, 0, 0, 0], words(name)].concat(),
        };
        let skill = |key: &str, xp: i32, cap: u8| strukt(key, &[prop("SkillCap", "ByteProperty", &words("None"), &[cap]), number("TotalExp", xp)]);
        list(&[
            strukt("PersonaData", &[prop("Callsign", "TextProperty", &[], &text)]),
            strukt("Skills", &[skill("Ballistics", 3700, 10), skill("HeatManagement", 0, 4)]),
            number("SalaryCBills", 1200),
        ])
    }

    fn synthetic() -> Vec<u8> {
        let models = [
            object("InventoryModel", &[
                strukt("AvailableCBills", &[prop("Value", "Int64Property", &[], &2_000_000i64.to_le_bytes())]),
                strukt("WeaponInventory", &[array("Items", &[item("WeaponId", "MediumLaser_Lvl2", "Healthy", 3), item("WeaponId", "MediumLaser_Lvl2", "Damaged", 1)])]),
                strukt("EquipmentInventory", &[array("Items", &[item("EquipmentId", "AC10_Standard_Half_AmmoEquipment", "Healthy", 2)])]),
            ]),
            object("MercCompanyModel", &[number("Reputation", 890), strukt("FactionStandingList", &[array("Standings", &[list(&[asset("Faction", "OutworldsAlliance"), number("Standing", -10)])])])]),
            object("RosterModel", &[array("PilotRoster", &[pilot("Commander", true), pilot("Bones", false)])]),
        ]
        .concat();
        let models = [models, words("None"), vec![0; 4]].concat();
        let data = [(models.len() as u32).to_le_bytes().to_vec(), models].concat();
        list(&[prop("GameModeClass", "ObjectProperty", &[], &words("/Game/Some")), prop("PersistentModelData", "ArrayProperty", &words("ByteProperty"), &data)])
    }

    #[test]
    fn money_stock_standing_and_pilots_change_in_place() {
        let d = synthetic();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Weapons"], serde_json::json!({ "Medium Laser (level 2)": 3, "Medium Laser (level 2) (damaged)": 1 }));
        assert_eq!(t.view["Equipment"], serde_json::json!({ "AC 10 half ammo": 2 }));
        assert_eq!(t.view["Standing"]["Outworlds Alliance"], -10);
        assert_eq!(t.view["Pilot experience"]["Commander"]["Ballistics"], 3700);
        assert_eq!(t.view["Pilot skill limits"]["Bones"]["Heat management"], 4);
        assert!(!t.editable.contains_key("/Company/Reputation"));
        for (path, v) in [("/Company/C-Bills", 5_000_000), ("/Weapons/Medium Laser (level 2)", 9), ("/Standing/Outworlds Alliance", 50), ("/Pilot experience/Bones/Ballistics", 20_000), ("/Pilot skill limits/Bones/Heat management", 10)] {
            t.set(path, Value::from(v)).unwrap();
        }
        assert!(t.set("/Pilot skill limits/Bones/Heat management", Value::from(11)).is_err());
        assert!(t.set("/Weapons/Medium Laser (level 2)", Value::from(0)).is_err());
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view, t.view);
    }

    #[test]
    fn item_names_read_as_words() {
        for (id, name) in [
            ("AC10_LBX_AmmoEquipment", "AC 10 LBX ammo"),
            ("Autocannon10_Burst_Lvl0", "Autocannon 10 Burst (level 0)"),
            ("ERLargeLaser", "ER Large Laser"),
            ("JumpJet_Class4_Equipment", "Jump Jet Class 4"),
            ("StreakSRM2", "Streak SRM 2"),
            ("LBXAutocannon10_SolidSlug", "LBX Autocannon 10 Solid Slug"),
            ("TAG", "TAG"),
        ] {
            assert_eq!(title(id), name);
        }
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = synthetic();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
            let mut x = d.clone();
            x[n] ^= 0xFF;
            let _ = parse(&x);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
