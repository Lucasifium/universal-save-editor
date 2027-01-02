//! Dynasty Warriors 6 (PC) saves: 41 officers in records of 168 bytes, each with eight weapons,
//! then the horses. No checksum. The places come from the universal-koei-tecmo-save-editor
//! project (MIT, see THIRD_PARTY_NOTICES).

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Dynasty Warriors 6 save";
/// The game wrote both lengths.
const SIZES: [usize; 2] = [212_168, 212_248];
const OFFICERS: usize = 2904;
const OFFICER: usize = 168;
const WEAPONS: usize = 8;
const WEAPON: usize = 16;
const HORSES: usize = 10_784;
const HORSE: usize = 60;
/// The best bonus seen on a weapon.
const MOST_BONUS: i64 = 44;

const NAMES: &str = "Xiahou Dun,Dian Wei,Sima Yi,Zhang Liao,Cao Cao,Zhou Yu,Lu Xun,Sun Shang Xiang,Gan Ning,Sun Jian,Zhao Yun,Guan Yu,Zhang Fei,Zhuge Liang,Liu Bei,Diao Chan,Lu Bu,Xu Zhu,Xiahou Yuan,Xu Huang,Zhang He,Cao Ren,Cao Pi,Taishi Ci,Lu Meng,Huang Gai,Zhou Tai,Ling Tong,Sun Ce,Sun Quan,Ma Chao,Huang Zhong,Wei Yan,Guan Ping,Pang Tong,Dong Zhuo,Yuan Shao,Zhang Jiao,Zhen Ji,Xiao Qiao,Yue Ying";
const WEAPON_NAMES: &str = "Rock Crusher,Wave Breaker,Thundersmash,Violent Soul Flail,Lion's Head Flail,Beserker Flail,Eradication Claws,Anguish Claws,Necrosis Claws,Twin Vipers,Twin Dragons,Twin Eagles,Sword of Heaven,Blue Blade,Seven Star Sword,Red Dusk,Dark Night,Scarlet Dawn,Silver Swallow,Blue Falcon,Jade Warbler,Madder Rose,Wisteria Breeze,Lotus Bow,Crescent Moon,Dancing Dragon,Wing Blade,Elder Sword,Nine Hook Sword,Golden Pheonix,Dragon Spike,Dragon Fang,Dragon Talon,Blue Dragon,Black Dragon,White Dragon,Serpent Blade,Python Blade,Viper Blade,Brilliance,Distinction,Enlightenment,Strength and Virtue,Heaven and Earth,Yin and Yang,Moonflower,Dewflower,Rainflower,Sky Piercer,Demon Bane,Heron Blade Halberd,Bone Crusher,Chaos Crusher,Whirlwind Crusher,Heavens Destroyer,Heavens Smasher,Heavens Cutter,Destroyer,Annihilator,Obliterator,Splendor,Mystery,Ostentation,Phoenix Wing,Dragon Scale,Tortoise Bite,Havoc,Mayhem,Chaos,Rage Trident,Savage Trident,Tsunami Trident,Valor,Spirit,Courage,River Slicer,Mountain Breaker,Sky Lasher,Flashstrike,Dawnstrike,Duskstrike,Flying Nimbus,Rising Nimbus,Lofting Nimbus,Tryant Strike,Glimmer Strike,Stoic Strike,Dragon's Might,Heaven's Might,Tiatan's Might,Ironhorse Glaive,Dragonrun Glaive,Warsteed Glaive,Immortal Blade,Battle Master Blade,Princeps Blade,The Awakener,Bone Splitter,Stormhowl,Blue Dragon Ji,Black Dragon Ji,White Dragon Ji,Firestorm Staff,Blizzard Staff,Typhoon Staff,Wizard Club,Magus Club,Augur Club,Sword of Kings,Sword of Severity,North Star Sword,Blaze Staff,Blight Staff,Judgement Staff,Allure,Charm,Seduction,True,True Beauty,True Luster,Emerald Dew,Emerald Veil,Emerald Mist";
const ELEMENTS: [&str; 4] = [tx("Fire"), tx("Ice"), tx("Lightning"), tx("None")];

pub fn looks(d: &[u8]) -> bool {
    SIZES.contains(&d.len())
        && (0..41).all(|i| {
            let at = OFFICERS + i * OFFICER;
            u32_at(d, at + 136) == Some(i as u32) && u32_at(d, at + 148).is_some_and(|l| l < 50) && u32_at(d, at + 160).is_some_and(|w| w < 8)
        })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Dynasty Warriors 6 save").into());
    }
    let mut b = Builder::new(d);
    let weapon_names = Choices::new(&WEAPON_NAMES.split(',').zip(0..).map(|(n, i)| (n.to_string(), i)).collect::<Vec<_>>());
    let elements: Vec<(String, u64)> = ELEMENTS.iter().zip(0..).map(|(n, i)| (n.to_string(), i)).collect();
    for (i, name) in NAMES.split(',').enumerate() {
        let at = OFFICERS + i * OFFICER;
        b.tick(&["Officers", name, "Playable"], at + 164, Kind::U8, 0);
        b.bits(&["Officers", name, "Level"], at + 148, Kind::U32, 0, 32, 1, 1, 50);
        b.ranged(&["Officers", name, "Experience"], at + 152, Kind::U32, 0, 99_999);
        b.ranged(&["Officers", name, "Kills"], at + 156, Kind::U32, 0, 99_999);
        for w in 0..WEAPONS {
            let p = at + 8 + w * WEAPON;
            if !u32_at(d, p).is_some_and(|v| weapon_names.has(u64::from(v))) {
                continue;
            }
            let row = format!("{name} {}", w + 1);
            b.pick_from(&["Weapons", &row, "Weapon"], p, Kind::U32, &weapon_names);
            b.ranged(&["Weapons", &row, tx("Attack bonus")], p + 4, Kind::U32, 0, MOST_BONUS);
            b.pick(&["Weapons", &row, "Element"], p + 8, Kind::U32, &elements);
        }
    }
    for i in 0..8 {
        let at = HORSES + i * HORSE;
        if ![60, 61, 64].contains(&u32_at(d, at + 4).unwrap_or(0)) || u32_at(d, at + 16).unwrap_or(0) == 0 {
            continue;
        }
        let name = format!("Horse {}", i + 1);
        b.pick(&["Horses", &name, "Element"], at + 8, Kind::U32, &elements);
        for (stat, k) in [("Speed", 16), ("Attack", 24), (tx("Jump"), 28), (tx("Destruction"), 32)] {
            b.ranged(&["Horses", &name, stat], at + k, Kind::U32, 1, 500);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put32;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZES[1]];
        for i in 0..41 {
            let at = OFFICERS + i * OFFICER;
            for (k, v) in [(136, i as u32), (148, 20), (152, 24_958), (156, 3385), (164, 1)] {
                put32(&mut d, at + k, v);
            }
            for w in 0..WEAPONS {
                for (k, v) in [(8, if w < 2 { w as u32 } else { 174 }), (12, 9), (16, 3)] {
                    put32(&mut d, at + k + w * WEAPON, v);
                }
            }
        }
        for (k, v) in [0, 60, 3, 0, 343, 162, 196, 314, 143].into_iter().enumerate() {
            put32(&mut d, HORSES + 4 * k, v);
        }
        d
    }

    #[test]
    fn officers_weapons_and_horses_open() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Officers"]["Lu Bu"], json!({"Playable": true, "Level": 21, "Experience": 24_958, "Kills": 3385}));
        assert_eq!(doc.view["Weapons"]["Dian Wei 2"], json!({"Weapon": "Wave Breaker", "Attack bonus": 9, "Element": "None"}));
        assert_eq!(doc.view["Weapons"].as_object().unwrap().len(), 82);
        assert_eq!(doc.view["Horses"]["Horse 1"]["Speed"], json!(343));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Officers/Lu Bu/Level", json!(50)).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[OFFICERS + 16 * OFFICER + 148], 49);
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample();
        d[OFFICERS + 136] = 1;
        assert!(!looks(&d));
        assert!(!looks(&vec![0; SIZES[0]]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.dat", &sample(), 20);
    }
}
