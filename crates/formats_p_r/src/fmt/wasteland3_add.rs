//! What a Wasteland 3 save can take: skills and perks a ranger hasn't learned, and items the
//! party doesn't carry.
//!
//! The game keeps a ranger's combat abilities in a list beside the perks, so a perk or skill
//! that comes with one needs both. Item template names are those w3se (GPL-3.0) lists.

use super::wasteland3::{root, Node};
use crate::tree::{child, Additions, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Skill numbers, from consolelogreece/wasteland-3-save-editor (MIT).
const SKILLS: [u32; 23] = [10, 20, 30, 40, 60, 80, 210, 220, 230, 240, 250, 260, 270, 280, 290, 310, 320, 330, 400, 410, 550, 560, 570];

/// Perks that can be learned, as the save names them after `PRK_`.
const PERKS: [&str; 55] = [
    "AnimalWhisperer_AnimalTraining",
    "AnimalWhisperer_SpiritAnimal",
    "AnimalWhisperer_VengefulBond",
    "ArmorModding_TenderLovingCare",
    "AutomaticWeapons_DoubleTap",
    "AutomaticWeapons_GopherHunter",
    "AutomaticWeapons_PuncturingShot",
    "AutomaticWeapons_Reckless",
    "AutomaticWeapons_SprayNPray",
    "AutomaticWeapons_Stormer",
    "AutomaticWeapons_TriggerHappy",
    "Barter_AntiquesAppraiser",
    "Barter_PennyPincher",
    "BigGuns_MoveUp",
    "BigGuns_PressureCooker",
    "BigGuns_SteadyShot",
    "BigGuns_Terrorizer",
    "BigGuns_WideSpread",
    "Explosives_BlastRadius",
    "Explosives_BombRecovery",
    "Explosives_DuckAndCover",
    "Explosives_HighImpact",
    "FirstAid_EmergencyResponse",
    "FirstAid_HypocriticOath",
    "FirstAid_PhysicalTherapy",
    "Generic_DeepPockets",
    "Generic_Hardened",
    "Generic_Healthy",
    "Generic_QuickReflexes",
    "Leadership_Demoralize",
    "Leadership_Rally",
    "Mechanics_Handy",
    "Mechanics_StructuralWeakness",
    "NerdStuff_ElectricLeakage",
    "NerdStuff_Overclock",
    "NerdStuff_TargetingOverride",
    "SmallArms_ClearCover",
    "SmallArms_Devastation",
    "SmallArms_Draw",
    "SmallArms_ShredderShot",
    "SmallArms_TrickShot",
    "SneakyShit_LightsOut",
    "SneakyShit_SecondChance",
    "SniperRifles_ChainAmbush",
    "SniperRifles_Concentration",
    "SniperRifles_MarkTarget",
    "SniperRifles_MasterfulPrecision",
    "Survival_BigGameHunter",
    "ToasterRepair_Toasty",
    "WeaponModding_ExpertDisassembler",
    "WeaponModding_PowderPacker",
    "WeaponModding_ScroungersTouch",
    "WeirdScience_Atomize",
    "WeirdScience_ConductiveBeams",
    "WeirdScience_Overcharge",
];

/// The ability a perk gives, for the ones that are used rather than always on.
fn perk_abilities(perk: &str) -> &'static [&'static str] {
    match perk {
        "AnimalWhisperer_AnimalTraining" => &["ABL_AnimalWhisperer_TameAnimal", "ABL_AnimalWhisperer_TameAnimalCombat"],
        "AutomaticWeapons_PuncturingShot" => &["ABL_AssaultRifle_PuncturingShot"],
        "AutomaticWeapons_SprayNPray" => &["ABL_SMG_SprayNPray"],
        "BigGuns_PressureCooker" => &["ABL_Flamethrower_PressureCooker"],
        "Leadership_Demoralize" => &["ABL_Leadership_Demoralize"],
        "Leadership_Rally" => &["ABL_Leadership_Rally"],
        "SmallArms_ShredderShot" => &["ABL_Shotgun_ShredderShot"],
        "SmallArms_TrickShot" => &["ABL_Handgun_TrickShot"],
        "SniperRifles_MarkTarget" => &["ABL_MarkTarget"],
        "WeirdScience_Overcharge" => &["ABL_Energy_Overcharge"],
        _ => &[],
    }
}

fn skill_abilities(skill: u32) -> &'static [&'static str] {
    match skill {
        210 => &["ABL_AnimalWhisperer_TameAnimal"],
        230 => &["ABL_Computers_HackRobot"],
        _ => &[],
    }
}

static ITEMS: &str = include_str!("data/wasteland3_items.txt");

/// Skills stop at this level.
const TOP_SKILL: i64 = 10;
/// The most of a stacking item to add at once.
const STACK: i64 = 9999;

#[derive(Clone, Debug)]
enum What {
    /// `.0`: which list the ranger is in and their place in it.
    Skill(Who, u32),
    Perk(Who, &'static str),
    Item(&'static str, i64),
}

#[derive(Clone, Debug)]
struct Who {
    bench: bool,
    at: usize,
    key: String,
}

impl Who {
    fn section(&self) -> &'static str {
        if self.bench { "Bench" } else { "Rangers" }
    }
}

#[derive(Debug)]
struct Adds(Vec<What>);

/// The kind of an item, and how many of it one stack holds.
pub fn group(id: &str) -> Option<(&'static str, i64)> {
    Some(match id.strip_prefix("ITM_").unwrap_or(id) {
        s if s.starts_with("Ammo") => ("Ammo", STACK),
        s if s.starts_with("Consumable_") => ("Consumables", STACK),
        s if s.starts_with("CraftingComponent_") => ("Crafting parts", STACK),
        s if s.starts_with("Equip_Weapon_") => ("Weapons", 1),
        s if s.starts_with("Equip_Armor_") => ("Armor", 1),
        s if s.starts_with("Equip_") => ("Other gear", 1),
        s if s.starts_with("WeaponMod_") => ("Weapon mods", 1),
        s if s.starts_with("ArmorMod_") => ("Armor mods", 1),
        s if s.starts_with("SkillBook_") => ("Skill books", 1),
        _ => return None,
    })
}

/// "SniperRifle" as "Sniper Rifle"; runs of capitals and model numbers stay whole.
pub fn spaced(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, &ch) in c.iter().enumerate() {
        if ch == '_' {
            out.push(' ');
            continue;
        }
        let after_lower = i > 0 && c[i - 1].is_lowercase();
        let after_other = i > 0 && (c[i - 1].is_uppercase() || c[i - 1].is_ascii_digit());
        if ch.is_uppercase() && (after_lower || (after_other && c.get(i + 1).is_some_and(|n| n.is_lowercase()))) {
            out.push(' ');
        }
        if i == 0 { out.extend(ch.to_uppercase()) } else { out.push(ch) }
    }
    out
}

/// A perk's skill ("" for the ones any ranger can have) and name; None for a background or quirk.
pub fn perk_parts(id: &str) -> Option<(&str, &str)> {
    let rest = id.strip_prefix("PRK_").unwrap_or(id);
    if rest.starts_with("BCK_") || rest.starts_with("QRK_") {
        return None;
    }
    let (kind, name) = rest.split_once('_').unwrap_or(("", rest));
    Some((if kind == "Generic" { "" } else { kind }, name))
}

/// An item's name as a player would know it, from its template name.
pub fn item_name(id: &str) -> String {
    let (id, copy) = id.split_once(" (").map_or((id, ""), |(a, _)| (a, &id[a.len()..]));
    let ammo = match id {
        "Ammo3006Cal" => ".30-06",
        "Ammo38Cal" => ".38 cal",
        "Ammo45Cal" => ".45 cal",
        "Ammo50Cal" => ".50 cal",
        "Ammo556mm" => "5.56 mm",
        "Ammo762mm" => "7.62 mm",
        "Ammo9mm" => "9 mm",
        "AmmoShotgun" => "Shotgun Shell",
        "AmmoBBGun" => "BB Gun Pellet",
        "AmmoFlamethrower" => "Flamethrower Fuel",
        "AmmoEnergy" => "Energy Cell",
        "ITM_CraftingComponent_T3_Tech_DimondEdgedBlades" => "Diamond Edged Blades",
        _ => "",
    };
    if !ammo.is_empty() {
        return format!("{ammo}{copy}");
    }
    let bare = id.strip_prefix("ITM_").or_else(|| id.strip_prefix("Ammo")).unwrap_or(id);
    let parts: Vec<&str> = bare.split('_').collect();
    let tier = parts.iter().position(|p| *p == "Unique" || (p.starts_with("Tier") && p.len() > 4));
    let name = match (parts[0], tier) {
        // "Barrel 3-1" for a mod with no name of its own.
        ("WeaponMod", Some(t)) if t + 1 == parts.len() => format!("{} {}", spaced(parts[t - 1]), &parts[t][4..]),
        ("WeaponMod", Some(t)) => format!("{}: {}", spaced(parts[t - 1]), spaced(&parts[t + 1..].join("_"))),
        ("Equip" | "ArmorMod", Some(t)) if t + 1 < parts.len() => {
            let kind = match (parts[1], t) {
                ("Armor", 4..) => format!("{} {}", parts[3], parts[2]),
                _ => spaced(parts[t - 1]),
            };
            format!("{kind}: {}", spaced(&parts[t + 1..].join("_")))
        }
        ("SkillBook", _) if parts.len() > 1 => format!("Skill Book: {}", spaced(&parts[1..].join("_"))),
        ("Consumable" | "CraftingComponent" | "Equip" | "Junk", _) if parts.len() > 1 => spaced(parts[parts.len() - 1]),
        ("Misc" | "Lorebook", _) if parts.len() > 2 => spaced(&parts[2..].join("_")),
        _ => spaced(bare),
    };
    format!("{name}{copy}")
}

/// `people`: section, place in its list and name of every ranger.
pub fn offer(doc: &mut TreeDoc, people: &[(&'static str, usize, String)]) {
    let (mut groups, mut pointers, mut adds) = (Map::new(), vec![], vec![]);
    let mut put = |path: &[&str], v: Value, what: What| {
        let (last, up) = path.split_last().unwrap();
        let mut m = &mut groups;
        for k in up {
            m = m.entry(k.to_string()).or_insert_with(|| Value::Object(Map::new())).as_object_mut().unwrap();
        }
        m.insert(last.to_string(), v);
        pointers.push(path.iter().fold(String::new(), |p, k| child(&p, k)));
        adds.push(what);
    };
    for (section, at, key) in people {
        let Some(ranger) = doc.view.get(section).and_then(|s| s.get(key)) else { continue };
        let who = Who { bench: *section == "Bench", at: *at, key: key.clone() };
        if let Some(Value::Object(known)) = ranger.get("Skills") {
            for n in SKILLS {
                let name = format!("Skill {n}");
                if !known.contains_key(&name) {
                    put(&["Learn", section, key, "Skills", &name], 0.into(), What::Skill(who.clone(), n));
                }
            }
        }
        if let Some(Value::Array(known)) = ranger.get("Perks") {
            let known: HashSet<&str> = known.iter().filter_map(Value::as_str).filter_map(|p| p.strip_prefix("PRK_")).collect();
            for p in PERKS {
                if !known.contains(p) {
                    put(&["Learn", section, key, "Perks", p], false.into(), What::Perk(who.clone(), p));
                }
            }
        }
    }
    if let Some(Value::Object(held)) = doc.view.get("Inventory") {
        for id in ITEMS.lines().filter(|id| !held.contains_key(*id)) {
            if let Some((g, most)) = group(id) {
                put(&["Add items", g, id], 0.into(), What::Item(id, most));
            }
        }
    }
    if !adds.is_empty() {
        doc.offer(groups, pointers, Arc::new(Adds(adds)));
    }
}

/// Puts `xml` at the end of what `node` holds.
fn append(d: &[u8], p: &mut Patches, node: &Node, tag: &str, xml: String) -> Result<(), String> {
    if d[..node.cs].ends_with(b"/>") {
        let start = d[..node.cs].iter().rposition(|&b| b == b'<').ok_or(problem!(Missing, "a list the save should have is missing"))?;
        p.add(start, node.cs, format!("<{tag}>{xml}</{tag}>").into_bytes());
    } else {
        p.add(node.ce, node.ce, xml.into_bytes());
    }
    Ok(())
}

/// What a file hashes to, so items added to different saves get different ids.
fn seed(d: &[u8]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    d.hash(&mut h);
    h.finish()
}

/// An id no other item has: the file and the item's place in the batch make it.
fn uid(seed: u64, n: usize) -> String {
    let half = |salt: u8| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (salt, n, seed).hash(&mut h);
        h.finish()
    };
    let (a, b) = (half(1), half(2));
    format!("{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xfff, 0x8000 | (b >> 50), b & 0xffff_ffff_ffff)
}

fn text<'a>(d: &'a [u8], n: &Node) -> &'a [u8] {
    &d[n.cs..n.ce]
}

impl Additions for Adds {
    fn check(&self, n: usize, v: &Value) -> Result<(), String> {
        let top = match &self.0[n] {
            What::Perk(..) if v.is_boolean() => return Ok(()),
            What::Perk(..) => return Err(problem!(OnOff).into()),
            What::Skill(..) => TOP_SKILL,
            What::Item(_, most) => *most,
        };
        if v.as_i64().is_some_and(|n| (0..=top).contains(&n)) { Ok(()) } else { Err(format!("this must be a number from 0 to {top}")) }
    }

    fn write(&self, d: Vec<u8>, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let (save, seed) = (root(&d)?, seed(&d));
        const GONE: &str = "a list the save should have is missing";
        let mut p = Patches::default();
        let mut items = String::new();
        // Everything a ranger gains goes in together, so an emptied list is only opened once.
        let mut rangers: Vec<(&Who, [String; 2], Vec<&'static str>)> = vec![];
        for (i, (n, v)) in changes.iter().enumerate() {
            let what = &self.0[*n];
            let count = v.as_i64().unwrap_or(i64::from(v == true));
            if count == 0 {
                continue;
            }
            let who = match what {
                What::Skill(w, _) | What::Perk(w, _) => w,
                What::Item(id, _) => {
                    items += &format!(
                        "<item><templateName>{id}</templateName><slot>0</slot><ammoLoaded>0</ammoLoaded><quantity>{count}</quantity><uid>{}</uid><isLockedForMerchant>False</isLockedForMerchant><merchantBarterLevelRequirement>0</merchantBarterLevelRequirement></item>",
                        uid(seed, i)
                    );
                    continue;
                }
            };
            let k = rangers.iter().position(|r| r.0.bench == who.bench && r.0.at == who.at).unwrap_or_else(|| {
                rangers.push((who, Default::default(), vec![]));
                rangers.len() - 1
            });
            let (_, xml, abilities) = &mut rangers[k];
            match what {
                What::Skill(_, id) => {
                    xml[0] += &format!("<skill><skillId>{id}</skillId><level>{count}</level></skill>");
                    abilities.extend(skill_abilities(*id));
                }
                What::Perk(_, id) => {
                    xml[1] += &format!("<perk><perkname>PRK_{id}</perkname></perk>");
                    abilities.extend(perk_abilities(id));
                }
                What::Item(..) => {}
            }
        }
        for (who, [skills, perks], abilities) in rangers {
            let list = save.kid(if who.bench { "rosterpcs" } else { "pcs" }).ok_or(GONE)?;
            let pc = list.all("pc").nth(who.at).ok_or(GONE)?;
            for (tag, xml) in [("skills", skills), ("perks", perks)] {
                if !xml.is_empty() {
                    append(&d, &mut p, pc.kid(tag).ok_or(GONE)?, tag, xml)?;
                }
            }
            if !abilities.is_empty() {
                let list = pc.kid("abilities").ok_or(GONE)?;
                let mut known: HashSet<Vec<u8>> = list.all("ability").map(|a| text(&d, a).to_vec()).collect();
                let xml: String = abilities.into_iter().filter(|a| known.insert(a.as_bytes().to_vec())).map(|a| format!("<ability>{a}</ability>")).collect();
                if !xml.is_empty() {
                    append(&d, &mut p, list, "abilities", xml)?;
                }
            }
        }
        if !items.is_empty() {
            append(&d, &mut p, save.kid("hostInventory").ok_or(GONE)?, "hostInventory", items)?;
        }
        p.apply(&d)
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> bool {
        let strip = |v: &Value| {
            let mut v = v.clone();
            if let Value::Object(m) = &mut v {
                m.remove("Learn");
                m.remove("Add items");
            }
            v
        };
        let (mut want, other) = (strip(view), strip(other));
        for (n, v) in changes {
            if v == false || v.as_i64() == Some(0) {
                continue;
            }
            let (who, what) = match &self.0[*n] {
                What::Item(id, _) => {
                    want["Inventory"][*id] = v.clone();
                    continue;
                }
                w @ (What::Skill(who, _) | What::Perk(who, _)) => (who, w),
            };
            let ranger = &mut want[who.section()][&who.key];
            match what {
                What::Skill(_, id) => ranger["Skills"][format!("Skill {id}")] = v.clone(),
                What::Perk(_, id) => {
                    let Some(list) = ranger["Perks"].as_array_mut() else { return false };
                    list.push(format!("PRK_{id}").into());
                }
                What::Item(..) => {}
            }
        }
        want == other
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::wasteland3::{parse, tests::synthetic_xml};

    #[test]
    fn skills_perks_and_items_can_be_added() {
        let s = String::from_utf8(synthetic_xml()).unwrap();
        // One ranger with an empty perk list and a list of abilities.
        let s = s.replacen("<perks><perk><perkname>QRK_None</perkname></perk></perks>", "<perks /><abilities><ability>ABL_Defend</ability></abilities>", 1);
        let mut doc = parse(s.as_bytes()).unwrap();
        doc.set("/Learn/Rangers/Alpha/Skills/Skill 210", 4.into()).unwrap();
        doc.set("/Learn/Rangers/Alpha/Perks/AnimalWhisperer_AnimalTraining", true.into()).unwrap();
        doc.set("/Learn/Rangers/Alpha/Perks/SniperRifles_MarkTarget", true.into()).unwrap();
        doc.set("/Learn/Rangers/Bravo/Perks/Generic_Healthy", true.into()).unwrap();
        doc.set("/Add items/Ammo/AmmoEnergy", 500.into()).unwrap();
        doc.set("/Add items/Consumables/ITM_Consumable_RepairKit", 5.into()).unwrap();
        doc.set("/Rangers/Alpha/Skills/Skill 10", 9.into()).unwrap();
        assert!(doc.set("/Add items/Weapons/ITM_Equip_Weapon_SMG_Tier6-1_Ripper", 2.into()).is_err());
        assert!(doc.set("/Learn/Rangers/Alpha/Skills/Skill 220", 11.into()).is_err());
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert!(doc.agrees_with(&back));
        assert_eq!(back.view.pointer("/Rangers/Alpha/Skills/Skill 210"), Some(&4.into()));
        assert_eq!(back.view.pointer("/Rangers/Alpha/Perks/1"), Some(&"PRK_SniperRifles_MarkTarget".into()));
        assert_eq!(back.view.pointer("/Rangers/Bravo/Perks/1"), Some(&"PRK_Generic_Healthy".into()));
        assert_eq!(back.view.pointer("/Inventory/AmmoEnergy"), Some(&500.into()));
        assert!(back.view.pointer("/Learn/Rangers/Alpha/Skills/Skill 210").is_none());
        let t = String::from_utf8(out).unwrap();
        assert!(t.contains("<ability>ABL_Defend</ability><ability>ABL_AnimalWhisperer_TameAnimal</ability><ability>ABL_AnimalWhisperer_TameAnimalCombat</ability><ability>ABL_MarkTarget</ability></abilities>"));
        let ids: HashSet<&str> = t.split("<uid>").skip(1).map(|x| &x[..36]).collect();
        assert_eq!(ids.len(), 3, "each new item has an id of its own");
    }

    #[test]
    fn items_have_readable_names() {
        for (id, name) in [
            ("ITM_Equip_Weapon_SniperRifle_Tier6-1_SR2000Argent", "Sniper Rifle: SR2000 Argent"),
            ("ITM_Equip_Weapon_AssaultRifle_Tier4-1_M1989A1", "Assault Rifle: M1989A1"),
            ("ITM_Equip_Armor_Chest_Heavy_Tier6-1_Power", "Heavy Chest: Power"),
            ("ITM_Equip_Armor_Legs_Light_Unique_GimpACorn", "Light Legs: Gimp A Corn"),
            ("ITM_Equip_Trinket_WoolCap", "Wool Cap"),
            ("ITM_WeaponMod_Ranged_Barrel_Tier3-1 (2)", "Barrel 3-1 (2)"),
            ("ITM_WeaponMod_Ranged_Barrel_Unique_ShortBarrel", "Barrel: Short Barrel"),
            ("ITM_ArmorMod_Legs_Tier1-2_Exoknee", "Legs: Exoknee"),
            ("ITM_Consumable_Food_savorySmellingMushroom", "Savory Smelling Mushroom"),
            ("ITM_CraftingComponent_T2_Tech_LEDMatrix", "LED Matrix"),
            ("ITM_BroccoliBrat", "Broccoli Brat"),
            ("ITM_SkillBook_FirstAid", "Skill Book: First Aid"),
            ("Ammo3006Cal", ".30-06"),
            ("AmmoTacticalNuke", "Tactical Nuke"),
            ("SuitFancy_Legs", "Suit Fancy Legs"),
        ] {
            assert_eq!(item_name(id), name);
        }
        let mut seen = HashSet::new();
        for id in ITEMS.lines() {
            assert!(seen.insert((group(id).unwrap().0, item_name(id))), "{id} shares its name");
        }
    }

    #[test]
    fn every_listed_item_has_a_kind() {
        assert!(ITEMS.lines().count() > 300);
        assert!(ITEMS.lines().all(|i| group(i).is_some()));
    }
}
