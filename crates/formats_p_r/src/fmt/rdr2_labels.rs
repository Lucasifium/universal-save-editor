//! Reads Red Dead Redemption 2's internal item and weapon names as the names players know:
//! "AMMO_REVOLVER_HIGH_VELOCITY" becomes "Revolver Cartridge, High Velocity".

/// Names that no rule below gets right.
const EXACT: &[(&str, &str)] = &[
    ("PROVISION_GOLDBAR_LARGE", "Gold Bar"),
    ("PROVISION_GOLDBAR_SMALL", "Small Gold Bar"),
    ("PROVISION_GOLDRING", "Gold Ring"),
    ("PROVISION_GOLDTOOTH", "Gold Tooth"),
    ("PROVISION_SILVERTOOTH", "Silver Tooth"),
    ("PROVISION_BRA_SHIELD", "Bra Shield"),
    ("PROVISION_ANIMAL_CARCASS_HIGH_QUALITY", "Good Animal Carcass"),
    ("PROVISION_ANIMAL_CARCASS_PERFECT", "Perfect Animal Carcass"),
    ("PROVISION_ANIMAL_CARCASS_POOR", "Poor Animal Carcass"),
    ("CONSUMABLE_COFFEE_GNDS_REG", "Ground Coffee"),
    ("CONSUMABLE_CORN", "Corn"),
    ("CONSUMABLE_SWEET_CORN_CAN", "Canned Sweetcorn"),
    ("CONSUMABLE_CORNEDBEEF_CAN", "Canned Corned Beef"),
    ("CONSUMABLE_KIDNEYBEANS_CAN", "Canned Kidney Beans"),
    ("CONSUMABLE_GINSENG_ELIXIER", "Ginseng Elixir"),
    ("CONSUMABLE_HAIR_GREASE", "Hair Pomade"),
    ("CONSUMABLE_HAYCUBE", "Hay Cube"),
    ("CONSUMABLE_SUGARCUBE", "Sugar Cube"),
    ("CONSUMABLE_JERKY", "Beef Jerky"),
    ("CONSUMABLE_JERKY_VENISON", "Venison Jerky"),
    ("CONSUMABLE_CIGARETTE_BOX", "Premium Cigarettes"),
    ("CONSUMABLE_CIGARETTE_BOX_USED", "Premium Cigarettes (part used)"),
    ("CONSUMABLE_CIGARETTE_BOX_CHEAP", "Cigarettes"),
    ("CONSUMABLE_CIGARETTE_BOX_CHEAP_USED", "Cigarettes (part used)"),
    ("CONSUMABLE_COCAINE_CHEWING_GUM", "Cocaine Gum"),
    ("CONSUMABLE_COCAINE_CHEWING_GUM_USED", "Cocaine Gum (part used)"),
    ("CONSUMABLE_COVER_SCENT", "Cover Scent Lotion"),
    ("CONSUMABLE_COVER_SCENT_USED", "Cover Scent Lotion (part used)"),
    ("CONSUMABLE_BISCUIT_BOX", "Assorted Biscuits"),
    ("CONSUMABLE_CANDY_BAG", "Candy"),
    ("CONSUMABLE_OAT_CAKES", "Oatcakes"),
    ("CONSUMABLE_RESTORATIVE", "Bitters"),
    ("CONSUMABLE_RESTORATIVE_USED", "Bitters (part used)"),
    ("CONSUMABLE_POTENT_RESTORATIVE", "Potent Bitters"),
    ("CONSUMABLE_SPECIAL_RESTORATIVE_CRAFTED", "Special Bitters"),
    ("CONSUMABLE_TONIC", "Miracle Tonic"),
    ("CONSUMABLE_TONIC_USED", "Miracle Tonic (part used)"),
    ("CONSUMABLE_POTENT_TONIC", "Potent Miracle Tonic"),
    ("CONSUMABLE_SPECIAL_TONIC_CRAFTED", "Special Miracle Tonic"),
    ("CONSUMABLE_MEDICINE", "Health Cure"),
    ("CONSUMABLE_MEDICINE_USED", "Health Cure (part used)"),
    ("CONSUMABLE_POTENT_MEDICINE", "Potent Health Cure"),
    ("CONSUMABLE_SPECIAL_MEDICINE_CRAFTED", "Special Health Cure"),
    ("CONSUMABLE_HERB_BLACK_BERRY", "Blackberry"),
    ("CONSUMABLE_HERB_RAMS_HEAD", "Ram's Head"),
    ("CONSUMABLE_IRISH_WHISKEY", "Irish Whiskey"),
    ("CONSUMABLE_TENN_WHISKEY", "Tennessee Whiskey"),
    ("AMMO_22", ".22 Cartridge"),
    ("AMMO_22_TRANQUILIZER", ".22 Tranquilizer Cartridge"),
    ("AMMO_DYNAMITE", "Dynamite"),
    ("AMMO_DYNAMITE_VOLATILE", "Volatile Dynamite"),
    ("AMMO_MOLOTOV", "Fire Bottle"),
    ("AMMO_MOLOTOV_VOLATILE", "Volatile Fire Bottle"),
    ("AMMO_THROWING_KNIVES", "Throwing Knife"),
    ("AMMO_THROWING_KNIVES_IMPROVED", "Improved Throwing Knife"),
    ("AMMO_THROWING_KNIVES_POISON", "Poison Throwing Knife"),
    ("AMMO_TOMAHAWK", "Tomahawk"),
    ("AMMO_TOMAHAWK_ANCIENT", "Ancient Tomahawk"),
    ("AMMO_TOMAHAWK_HOMING", "Homing Tomahawk"),
    ("AMMO_TOMAHAWK_IMPROVED", "Improved Tomahawk"),
    ("AMMO_ARROW_SMALL_GAME", "Small Game Arrow"),
    ("AMMO_SHOTGUN", "Shotgun Shell, Regular"),
    ("AMMO_SHOTGUN_SLUG", "Shotgun Shell, Slug"),
    ("AMMO_SHOTGUN_BUCKSHOT_INCENDIARY", "Shotgun Shell, Incendiary Buckshot"),
    ("AMMO_SHOTGUN_SLUG_EXPLOSIVE", "Shotgun Shell, Explosive Slug"),
    ("WEAPON_BOW", "Bow"),
    ("WEAPON_BOW_CHARLES", "Charles' Bow"),
    ("WEAPON_BOW_IMPROVED", "Improved Bow"),
    ("WEAPON_PISTOL_M1899", "M1899 Pistol"),
    ("WEAPON_PISTOL_MAUSER", "Mauser Pistol"),
    ("WEAPON_PISTOL_MAUSER_DRUNK", "Billy Midnight's Pistol"),
    ("WEAPON_PISTOL_SEMIAUTO", "Semi-Automatic Pistol"),
    ("WEAPON_PISTOL_VOLCANIC", "Volcanic Pistol"),
    ("WEAPON_REPEATER_CARBINE", "Carbine Repeater"),
    ("WEAPON_REPEATER_EVANS", "Evans Repeater"),
    ("WEAPON_REPEATER_HENRY", "Litchfield Repeater"),
    ("WEAPON_REPEATER_WINCHESTER", "Lancaster Repeater"),
    ("WEAPON_REVOLVER_CATTLEMAN", "Cattleman Revolver"),
    ("WEAPON_REVOLVER_CATTLEMAN_MEXICAN", "Flaco's Revolver"),
    ("WEAPON_REVOLVER_CATTLEMAN_PIG", "Granger's Revolver"),
    ("WEAPON_REVOLVER_DOUBLEACTION", "Double-Action Revolver"),
    ("WEAPON_REVOLVER_DOUBLEACTION_EXOTIC", "Algernon's Revolver"),
    ("WEAPON_REVOLVER_DOUBLEACTION_GAMBLER", "High Roller Double-Action Revolver"),
    ("WEAPON_REVOLVER_DOUBLEACTION_MICAH", "Micah's Revolver"),
    ("WEAPON_REVOLVER_LEMAT", "LeMat Revolver"),
    ("WEAPON_REVOLVER_NAVY", "Navy Revolver"),
    ("WEAPON_REVOLVER_NAVY_CROSSOVER", "Lowry's Revolver"),
    ("WEAPON_REVOLVER_SCHOFIELD", "Schofield Revolver"),
    ("WEAPON_REVOLVER_SCHOFIELD_CALLOWAY", "Calloway's Revolver"),
    ("WEAPON_REVOLVER_SCHOFIELD_GOLDEN", "Otis Miller's Revolver"),
    ("WEAPON_RIFLE_BOLTACTION", "Bolt Action Rifle"),
    ("WEAPON_RIFLE_ELEPHANT", "Elephant Rifle"),
    ("WEAPON_RIFLE_SPRINGFIELD", "Springfield Rifle"),
    ("WEAPON_RIFLE_VARMINT", "Varmint Rifle"),
    ("WEAPON_SHOTGUN_DOUBLEBARREL", "Double-Barreled Shotgun"),
    ("WEAPON_SHOTGUN_DOUBLEBARREL_EXOTIC", "Rare Shotgun"),
    ("WEAPON_SHOTGUN_PUMP", "Pump-Action Shotgun"),
    ("WEAPON_SHOTGUN_REPEATING", "Repeating Shotgun"),
    ("WEAPON_SHOTGUN_SAWEDOFF", "Sawed-Off Shotgun"),
    ("WEAPON_SHOTGUN_SEMIAUTO", "Semi-Auto Shotgun"),
    ("WEAPON_SNIPERRIFLE_CARCANO", "Carcano Rifle"),
    ("WEAPON_SNIPERRIFLE_ROLLINGBLOCK", "Rolling Block Rifle"),
    ("WEAPON_SNIPERRIFLE_ROLLINGBLOCK_EXOTIC", "Rare Rolling Block Rifle"),
];

/// Prefixes that say what kind of thing it is, which the list it is shown in says already.
const PREFIXES: &[&str] = &["A_C_HORSE_", "CONSUMABLE_HERB_", "CONSUMABLE_MEAL_", "CONSUMABLE_", "PROVISION_", "AMMO_", "WEAPON_"];

fn exact(name: &str) -> Option<&'static str> {
    EXACT.iter().find(|e| e.0 == name).map(|e| e.1)
}

/// "BLACK_BEAR" -> "Black Bear".
fn words(n: &str) -> String {
    n.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            let first = c.next().unwrap_or_default();
            first.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The name an item is shown under. Every internal name gives a different one.
pub fn item(name: &str) -> String {
    if let Some(n) = exact(name) {
        return n.to_string();
    }
    // The gang's own guns: "WEAPON_REVOLVER_CATTLEMAN_JOHN".
    if name.starts_with("WEAPON_") {
        let (gun, hand) = name.strip_suffix("_DUALWIELD").map_or((name, ""), |g| (g, " (off hand)"));
        if let Some((base, owner)) = gun.rsplit_once('_').and_then(|(b, o)| Some((exact(b)?, o))) {
            return format!("{}'s {base}{hand}", words(owner));
        }
    }
    let n = PREFIXES.iter().find_map(|p| name.strip_prefix(p)).unwrap_or(name);
    if let Some(n) = n.strip_suffix("_USED") {
        return format!("{} (part used)", words(n));
    }
    if let Some(n) = n.strip_suffix("_CAN") {
        return format!("Canned {}", words(n));
    }
    if let Some(n) = n.strip_prefix("SPECIAL_").and_then(|n| n.strip_suffix("_CRAFTED")) {
        return format!("Special {}", words(n));
    }
    // Cooked meat, plain or with a herb.
    if let Some(n) = n.strip_suffix("_COOKED") {
        let (meat, herb) = [("_OREGANO", "Oregano"), ("_THYME", "Thyme"), ("_WILD_MINT", "Minty"), ("_MINT", "Minty")]
            .iter()
            .find_map(|(end, herb)| n.strip_suffix(end).map(|m| (m, *herb)))
            .unwrap_or((n, "Cooked"));
        return format!("{herb} {}", words(meat.trim_end_matches("_MEAT")));
    }
    // Bullets: the gun, then the kind.
    for gun in ["REVOLVER", "PISTOL", "REPEATER", "RIFLE"] {
        if let Some(kind) = name.strip_prefix("AMMO_").and_then(|n| n.strip_prefix(gun)) {
            let kind = match kind {
                "" => "Regular".to_string(),
                "_EXPRESS_EXPLOSIVE" => "Explosive".to_string(),
                k => words(k),
            };
            return format!("{} Cartridge, {kind}", words(gun));
        }
    }
    if let Some(kind) = name.strip_prefix("AMMO_ARROW_").filter(|k| *k != "BUNDLE") {
        return format!("{} Arrow", words(kind));
    }
    // Carcasses and skins come in three qualities.
    if let Some(n) = n.strip_prefix("ANIMAL_CARCASS_") {
        for (end, quality) in [("_HIGH_QUALITY", "Good"), ("_PERFECT", "Perfect"), ("_POOR", "Poor")] {
            if let Some(n) = n.strip_suffix(end) {
                return format!("{quality} {} Carcass", words(n));
            }
        }
    }
    for skin in ["FUR", "PELT", "HIDE", "SKIN", "SKIN_LARGE", "WOOL", "HAIR"] {
        for (end, quality) in [("_PRISTINE", "Perfect "), ("_POOR", "Poor "), ("", "Good ")] {
            let Some(animal) = n.strip_suffix(end).and_then(|n| n.strip_suffix(skin)).and_then(|n| n.strip_suffix('_')) else { continue };
            let what = match skin {
                "FUR" => "Pelt",
                "SKIN_LARGE" => "Large Skin",
                _ => &words(skin),
            };
            return match animal.strip_suffix("_LEGENDARY") {
                Some(animal) => format!("Legendary {} {what}", words(animal)),
                None => format!("{quality}{} {what}", words(animal)),
            };
        }
    }
    if let Some(n) = n.strip_suffix("_LEGENDARY") {
        return format!("Legendary {}", words(n));
    }
    for metal in ["GOLD", "SILVER", "PLATINUM", "PEARL"] {
        if let Some(n) = n.strip_suffix(metal).and_then(|n| n.strip_suffix('_')) {
            return format!("{} {}", words(metal), words(n));
        }
    }
    words(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rdr2_item_names_read_well_and_stay_apart() {
        for (name, want) in [
            ("CONSUMABLE_HERB_YARROW", "Yarrow"),
            ("CONSUMABLE_PEACHES_CAN", "Canned Peaches"),
            ("CONSUMABLE_BIG_GAME_MEAT_WILD_MINT_COOKED", "Minty Big Game"),
            ("AMMO_REVOLVER_HIGH_VELOCITY", "Revolver Cartridge, High Velocity"),
            ("AMMO_RIFLE", "Rifle Cartridge, Regular"),
            ("AMMO_ARROW_POISON", "Poison Arrow"),
            ("AMMO_ARROW", "Arrow"),
            ("PROVISION_BEAR_FUR_PRISTINE", "Perfect Bear Pelt"),
            ("PROVISION_BEAR_LEGENDARY_FUR_PRISTINE", "Legendary Bear Pelt"),
            ("PROVISION_ANIMAL_CARCASS_WOLF_POOR", "Poor Wolf Carcass"),
            ("PROVISION_BUCKLE_SILVER", "Silver Buckle"),
            ("WEAPON_REVOLVER_CATTLEMAN_JOHN", "John's Cattleman Revolver"),
            ("WEAPON_REVOLVER_CATTLEMAN_SADIE_DUALWIELD", "Sadie's Cattleman Revolver (off hand)"),
            ("CONSUMABLE_RUM_USED", "Rum (part used)"),
        ] {
            assert_eq!(item(name), want);
        }
        // The labels are where the values live, so two items may not share one.
        let mut seen = std::collections::HashMap::new();
        for n in super::super::rdr2_names::NAMES.iter().chain(super::super::rdr2_compendium::GUNS) {
            if let Some(other) = seen.insert(item(n), *n) {
                panic!("{n} and {other} are both {}", item(n));
            }
        }
    }
}
