//! SaGa Frontier for the PlayStation: two 8 KiB blocks per save. Forty character records of 0xA0
//! bytes start at 0x180, the credits are at 0x1A8C, and 255 bag places of an item number and a
//! count follow at 0x1B10. The byte at 0x2F3C is the sum of all bytes from 0x180 up to it.
//!
//! The item numbers come from the published cheat lists (cheatcc.com); the places were worked out
//! from those lists and public saves.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "SaGa Frontier save";

const CHARACTERS: usize = 0x180;
const STRIDE: usize = 0xA0;
const COUNT: usize = 40;
const CREDITS: usize = 0x1A8C;
const BAG: usize = 0x1B10;
const BAG_SLOTS: usize = 255;
const SUM: usize = 0x2F3C;
const EMPTY: u8 = 0xFF;
const STACK: i64 = 99;

/// The seven main characters have the numbers 1 to 7; the others are shown by number.
const HEROES: [&str; 7] = ["Lute", "Red", "Emelia", "Blue", "Asellus", "T260G", "Riki"];
/// By number; the ones left empty were cut from the game.
const ITEM_NAMES: [&str; 255] = ["Cure", "PowerCure", "MaxCure", "Antistone", "SnakeOil", "LifeCandy", "", "Backpack", "RepairKit", "RottenMeat", "FlashBomb", "MagicStone", "LuckyCoin", "UnluckyCoin", "StunNeedle", "", "Knife", "BroadSword", "KukriBlade", "ShadowDagger", "FiendRod", "LaserKnife", "SamuraiSword", "CeramicSword", "TwinSword", "SilverSpread", "Osc-Sword", "Katana", "JackalSword", "", "Glirandly", "RaySword", "RuneSword", "Twin Dragon", "SplashSword", "TwiggyRod", "CometBlade", "ZeroSword", "Obsidian", "Kusanagi", "Murakumo", "IronPipe", "DragonSword", "SilverMoon", "Asura", "GoldenLion", "Lordstar", "LightSword", "AGUNI-SSP", "EasyRifle", "", "AGUNI-CP1", "KillerRifle", "TroopRifle", "EagleGun", "SniperRifle", "BehemothRifle", "AGUNI-MBX", "DuelGun", "LivingRifle", "ZenGun", "LethalGun", "BrokenRifle", "LightRifle", "HandBlaster", "LaserCarbine", "HyperBlaster", "BeamCannon", "LightningCannon", "SonicCannon", "WaterCannon", "JunkBazooka", "LightVulcan", "MachineVulcan", "Thunderbolt", "Flame Thrower", "Bolt Thrower", "IonCannon", "GrainCannon", "HG-Cannon", "GhostCannon", "LightBazooka", "HEAT Bazooka", "HyperionBazooka", "DOBBY Bazooka", "MissilePod", "BigMissile", "SuperMissile", "BeamSword", "MegaBeamSword", "Hammer", "LaserCannon", "AT Missile", "AT Missile (2)", "RailCannon", "MicroMissile", "RailCannon (2)", "RailCannon (3)", "MachineVulcan (2)", "LaserCannon (2)", "MinorLaser", "LaserCannon (3)", "DragonCannon", "JunkVulcan", "SatelliteBeam", "BitSystem", "MediPack", "RepairPack", "RepairPack (2)", "OctopusBoard", "NakajimaBoard", "NakajimaBoard2", "V-Special", "V-System", "JunkParts", "RailCannon (4)", "MemoryBoard", "SecretBoard", "LastRing", "TrainingGun", "Buckler", "ShellShield", "ExcelShield", "GenbuShield", "DragonShield", "Mizukagami", "DurahanShield", "WonderBangle", "FiberVest", "HardLeather", "ArmorVest", "ElectroArmor", "WarLordArmor", "DarkRobe", "BlueElf", "GlowRobe", "MoonlightRobe", "StardustRobe", "ShadeRobe", "Accelerator", "Mini Plant", "MecBody", "FortBody", "ECM System", "FireLeather", "CelestialLeather", "HyperScale", "AngelArmor", "PlutoArmor", "BeastLeather", "Protector", "SlimyArmor", "JerryArmor", "BoneBreast", "LivingArmor", "HarmoniumArmor", "SkeleMail", "MasterRobe", "GoldenFleece", "MysticMail", "CombatSuit", "JumpSuit", "CyberSuit", "PoweredSuit", "SprigganSuit", "RubberSuit", "GolemSuit", "WhiteDress", "CottonShirt", "SilkShirt", "Magicwear", "Budowear", "Defendwear", "Hyperwear", "PowerBelt", "Mysticwear", "JunkHelm", "Yolk Hat", "FiberHood", "LaserScope", "MirrorGlass", "InfraScope", "Egg Hat", "Magihat", "LeatherGlove", "ShellBracer", "ArmorGlove", "CyberGlove", "OgreGlove", "NornsBangle", "SH-Armlet", "HarmoniumBangle", "LeatherBoots", "RubberShoes", "JetBoots", "FeatherBoots", "Iron Clogs", "Catsocks", "SH-Anklet", "DanceShoes", "FangAmulet", "WingAmulet", "FlowerAmulet", "SteelAmulet", "FireCrystal", "IceCrystal", "BoltCrystal", "BloodChalice", "HarmoniumEarring", "EMES Tag", "WindShell", "FeatherCharm", "SeaStone", "PurpleEye", "MellowRing", "PearlHeart", "KrisKnife", "UnicornTear", "Tao-TiehPattern", "FovosGrail", "SandVessel", "AngelBroach", "CharmNecklace", "RING/Guardian", "RING/Merchant", "RING/Thief", "RING/Schemer", "RING/Hero", "RING/Hermit", "RING/Healer", "RING/Fighter", "RING/Lord", "BrokenBumper", "Junk", "Magatama", "Bumper", "JunkPart", "SleetCoin", "SolGrail", "ThunderCharm", "GoldIngot", "VirgilKey", "BlackXKey", "SmallStone", "RuneStone", "Card", "ArcanaTarot", "SandVessel (2)", "", "", "Magi-Water", "XMagi-Drink", "SanctuaryStone", "RegionMap", ""];
/// The first and the last piece of equipment.
const GEAR: std::ops::Range<usize> = 0x10..0xE8;

fn sum(d: &[u8]) -> u8 {
    d[CHARACTERS..SUM].iter().fold(0, |a, x| a.wrapping_add(*x))
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 2) && title(d).starts_with("Frontier No") && d[SUM] == sum(d)
}

fn choices(ids: std::ops::Range<usize>) -> Vec<(String, u64)> {
    ids.filter(|i| !ITEM_NAMES[*i].is_empty()).map(|i| (ITEM_NAMES[i].to_string(), i as u64)).collect()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a SaGa Frontier save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Credits"], CREDITS, Kind::U32, 0, 9_999_999);
    let mut gear = vec![("(empty)".to_string(), u64::from(EMPTY))];
    gear.extend(choices(GEAR));
    let gear = Choices::new(&gear);
    for i in 0..COUNT {
        let at = CHARACTERS + i * STRIDE;
        if d[at + 6] == 0 && d[at + 7] == 0 {
            continue;
        }
        let who = match i {
            1..=7 => HEROES[i - 1].to_string(),
            _ => format!("#{i}"),
        };
        b.ranged(&["Characters", &who, "Max HP"], at + 6, Kind::U16, 1, 999);
        for (k, name) in ["LP", "Max LP", "WP", "Max WP", "JP", "Max JP"].iter().enumerate() {
            b.ranged(&["Characters", &who, name], at + 8 + k, Kind::U8, 0, 255);
        }
        for (k, name) in ["Strength", "Quickness", "Intelligence", "Willpower", "Psychic power", "Vitality", "Charm"].iter().enumerate() {
            b.ranged(&["Stats", &who, name], at + 0x10 + k, Kind::U8, 0, 99);
        }
        for k in 0..8 {
            b.pick_from(&["Equipment", &who, &format!("Item {}", k + 1)], at + 0x2A + k, Kind::U8, &gear);
        }
    }
    let all = Choices::new(&choices(0..ITEM_NAMES.len()));
    for i in 0..BAG_SLOTS {
        let at = BAG + i * 2;
        if d[at + 1] > 0 && all.has(d[at].into()) {
            let slot = format!("Item slot {}", i + 1);
            b.pick_from(&["Items", &slot, "Item"], at, Kind::U8, &all);
            b.ranged(&["Items", &slot, "Count"], at + 1, Kind::U8, 1, STACK);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>) {
    d[SUM] = sum(d);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_sum() {
        let mut d = vec![0u8; 0x4000];
        d[..4].copy_from_slice(b"SC\x13\x02");
        // "Frontier No" in wide letters.
        for (i, c) in b"Frontier No".iter().enumerate() {
            let w: u16 = match c {
                b' ' => 0x8140,
                b'A'..=b'Z' => 0x8260 + u16::from(c - b'A'),
                _ => 0x8281 + u16::from(c - b'a'),
            };
            d[4 + i * 2..6 + i * 2].copy_from_slice(&w.to_be_bytes());
        }
        let red = CHARACTERS + 2 * STRIDE;
        d[red + 6] = 120;
        d[red + 0x2A..red + 0x32].fill(EMPTY);
        d[BAG..BAG + 4].copy_from_slice(&[0, 5, 0x1D, 1]);
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Items/Item slot 2").is_none());
        doc.set("/Characters/Red/Max HP", 500.into()).unwrap();
        doc.set("/Equipment/Red/Item 1", "Kusanagi".into()).unwrap();
        doc.set("/Items/Item slot 1/Count", 99.into()).unwrap();
        doc.set("/General/Credits", 70_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        assert_eq!((out[red + 6], out[red + 0x2A], out[BAG + 1]), (0xF4, 0x27, 99));
        d[SUM] ^= 1;
        assert!(!looks_like(&d));
    }
}
