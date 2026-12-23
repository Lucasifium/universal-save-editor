//! Names of Wasteland 2 skills, and where its two releases keep a ranger's things.

pub struct Layout {
    pub rangers: &'static str,
    pub skills: &'static str,
    pub key: &'static str,
    pub value: &'static str,
    pub pack: &'static str,
}

pub const ORIGINAL_NAME: &str = "Wasteland 2 (original release)";

pub const DIRECTORS_CUT: Layout = Layout { rangers: "/save/pcs/pc", skills: "skillXps/pair", key: "key", value: "value", pack: "inventory/item" };
pub const ORIGINAL: Layout = Layout {
    rangers: "/UserData/data/pcs/PcData",
    skills: "skillXps2/KeyValuePairOfStringInt32",
    key: "Key",
    value: "Value",
    pack: "inventory/ItemData",
};

/// The skill points that make each level, 0 to 10.
pub const LEVELS: [i64; 11] = [0, 2, 4, 6, 10, 14, 18, 24, 30, 36, 44];

/// Skills by the ids the saves use.
#[rustfmt::skip]
pub const SKILLS: [(&str, &str); 29] = [
    ("alarmDisarm", "Alarm Disarming"),
    ("animalWhisperer", "Animal Whisperer"),
    ("atWeapons", "Heavy Weapons"),
    ("barter", "Barter"),
    ("bladedWeapons", "Bladed Weapons"),
    ("bluntWeapons", "Blunt Weapons"),
    ("brawling", "Brawling"),
    ("bruteForce", "Brute Force"),
    ("combatShooting", "Combat Shooting"),
    ("computerTech", "Computer Science"),
    ("demolitions", "Demolitions"),
    ("doctor", "Surgeon"),
    ("energyWeapons", "Energy Weapons"),
    ("fieldMedic", "Field Medic"),
    ("handgun", "Handguns"),
    ("intimidate", "Hard Ass"),
    ("leadership", "Leadership"),
    ("manipulate", "Kiss Ass"),
    ("mechanicalRepair", "Mechanical Repair"),
    ("outdoorsman", "Outdoorsman"),
    ("perception", "Perception"),
    ("pickLock", "Lockpicking"),
    ("rifle", "Assault Rifles"),
    ("safecrack", "Safecracking"),
    ("shotgun", "Shotguns"),
    ("smg", "Submachine Guns"),
    ("sniperRifle", "Sniper Rifles"),
    ("spotLie", "Smart Ass"),
    ("weaponSmith", "Weaponsmithing"),
];

/// A ranger's name without the marks around it: `[@]Max{M}`. Any other text stays as it is.
pub fn ranger_name(name: &str) -> String {
    let Some(rest) = name.strip_prefix("[@]").or(name.strip_prefix("<@>")) else { return name.to_string() };
    rest.rfind('{').filter(|_| rest.ends_with('}')).map_or(rest, |at| &rest[..at]).to_string()
}

/// An item's id as words: `Ammo_9mm_S` is "Ammo 9mm" and `Usable_PainRelievers_1` "Pain Relievers".
pub fn item_name(id: &str) -> String {
    let short = ["Usable_", "Useable_", "Throwable_"].iter().find_map(|p| id.strip_prefix(p)).unwrap_or(id);
    let short = if id.starts_with("Ammo_") { short.strip_suffix("_S").unwrap_or(short) } else { short.strip_suffix("_1").filter(|_| pack_stack(id)).unwrap_or(short) };
    let id = short;
    let mut out = String::new();
    for c in id.chars() {
        if c.is_uppercase() && out.ends_with(char::is_lowercase) {
            out.push(' ');
        }
        out.push(if c == '_' { ' ' } else { c });
    }
    out
}

/// Things the game keeps in stacks.
pub fn pack_stack(id: &str) -> bool {
    ["Ammo_", "Usable_", "Useable_", "Throwable_"].iter().any(|p| id.starts_with(p)) || id == "Scrap"
}
