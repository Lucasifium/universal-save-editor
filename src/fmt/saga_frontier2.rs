//! SaGa Frontier 2 for the PlayStation: one 8 KiB block per save. The chips are at 0x56C, 64 item
//! places of a number and the uses left at 0x234, and 27 character records of 0x70 bytes at
//! 0x1370. The byte at 0x181 is the sum of all the others from 0x180 to the end.
//!
//! The item, art and character numbers and the order inside a record come from the published
//! cheat lists (almarsguides.com); the places in the file were worked out from public saves.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "SaGa Frontier 2 save";

const DATA: usize = 0x180;
const SUM: usize = 0x181;
const END: usize = 0x2000;
const ITEMS: usize = 0x234;
const ITEM_SLOTS: usize = 64;
const CHIPS: usize = 0x56C;
const MONEY: i64 = 999_999;
const CHARACTERS: usize = 0x1370;
const STRIDE: usize = 0x70;

/// The records from here on are guests of the current chapter.
const NAMES: [&str; 24] = ["Nebelstern", "Cielmer", "Narcisse", "Nina", "Labelle", "Gustave", "Kelvin", "Tyler", "Cordelia", "Wil Knights", "Diana", "Johan", "Ventarbre", "Julie", "Eleanor", "Raymond", "Sargon", "Rich", "Patrick", "Gustaf", "Meythia", "Roberto", "Primeria", "Ginny Knights"];
const GUESTS: usize = 3;
/// Offset in the record. The top bit of the byte is a flag of the game's own.
const SKILLS: [(&str, usize); 12] = [("Martial arts", 0x1D), ("Sword", 0x1E), ("Axe", 0x1F), ("Staves", 0x20), ("Spear", 0x21), ("Bow", 0x22), ("Tree", 0x24), ("Stone", 0x25), ("Flame", 0x26), ("Water", 0x27), ("Tone", 0x28), ("Beast", 0x29)];
const GEAR: [&str; 6] = ["Weapon 1", "Weapon 2", "Armor 1", "Armor 2", "Armor 3", "Armor 4"];
#[rustfmt::skip]
const ITEM_NAMES: [&str; 256] = ["(empty)", "Tree Twig", "Mushroom", "Pasture", "Rocky Wall", "Stonetile", "Wastelands", "Rock Surface", "Puddle", "Snow & Ice", "Sea Breeze", "Deep Mist", "Wood Roots", "Fire Sparks", "#14", "#15", "Wood Dagger", "Stone Knife", "Fong Dagger", "Flame Rod", "Blast Sword", "Lightning Sword", "Fossil Dagger", "Screamer", "Wood Sword", "Fossil Sword", "Carithel", "Beowulf", "Flame Sword", "Valleria Heart", "Kris Knife", "Firebrand", "Stone Axe", "Flint Axe", "Rock Axe", "Dew Axe", "Berserker Axe", "Obsidian Axe", "Hawk Wind", "Golden Axe", "Sapling Staff", "Oak Staff", "Holly Staff", "Snake Staff", "Ice Staff", "Silver Staff", "Sandwurm Staff", "Granite Staff", "Limstokes", "Eternity Staff", "Wood Spear", "Light Spear", "Coral Spear", "Sacred Spear", "Antler Spear", "Seo-Beast Horn", "Babrashka", "Diamond Spear", "Uroborus", "Ice Lance", "Hunter Bow", "Ranger Bow", "Pit Spider", "Silence Bow", "Elder Bow", "Wysteria Bow", "Wild Rose", "Beast Dancer", "#68", "Elven Lyre", "Trial Dagger", "Gustave's Sword (Abl 29)", "Gustave's Sword (Abl 53)", "CinderforgeSword", "Steel Sword", "Steel Spear", "Steel Bow", "Steel Dagger", "#78", "#79", "Paladin Sword", "Paladin Spear", "Paladin Bow", "Gustaf's Sword", "Gustave's Sword (Abl 53, forged by Gustave)", "Beast Lance", "#86", "#87", "Buckler", "House Guard", "Stone Shield", "Knight Shield", "Lava Shield", "Glacier Shield", "Warlord Shield", "Water Mirror", "Plate Armor", "Full Armor", "Leather Suit", "Field Suit", "Reinforced Suit", "Hydra Suit", "Armor Suit", "#103", "Caster Cloth", "Leather Armor", "Padded Mail", "#107", "Hard Leather", "Caster Armor", "Alligator Armor", "Bone Armor", "Enhanced Armor", "Stone Plate", "Redstone Armor", "Lobster Mail", "Ceramic Mail", "Blackstone Armor", "#118", "#119", "#120", "#121", "#122", "#123", "Silk Toga", "Caster Robe", "Lake Robe", "Stardust Robe", "Fur", "Alligator Skin", "Slime Mail", "Mega Slime Mail", "Fire-Beast Skin", "Protector", "Skeleton Mail", "Bone Breastplate", "#136", "#137", "#138", "#139", "#140", "#141", "#142", "#143", "Iron Breastplate", "Brigandine", "Steel Armor", "Warlord Armor", "Heavy Armor", "Silver chain", "#150", "#151", "Head Band", "Hat", "Red Hood", "Scale Visor", "Feather Cap", "Mystic Veil", "Gem Band", "Funny Cap", "Work Gloves", "Coral Ring", "Gauntlet", "Bone Gloves", "Obsidian Gloves", "Silver Gloves", "Dominant Gloves", "Birch Ring", "Wood Shoes", "Fur Boots", "Rubber Soles", "Alligator Shoes", "Steel Greaves", "Pop Shoes", "Crystal Wings", "Titus Greaves", "Gem Particle", "Cross Branch", "Rock Heart", "Fire Charm", "Blue Water", "Wind Shell", "Beast Amulet", "Red Ore", "Blue Ore", "Green Ore", "Red Scarf", "Canary Heart", "Demongrass Fang", "#189", "#190", "Mushroom Tear", "Devil's Tear", "Dead Stone", "Peg Heart", "Hyper Water", "Fire Flake", "Green Glass", "Cielmerlion", "Steel Amulet", "Bone Gloves (2)", "Amber King", "Stardust", "Blue Chip", "Hyper Steel", "Last Leaf", "Eternal Rock", "Nova Heart", "Deep Blue", "Harmonium", "Tao Motif", "Cat's Eye", "Pan Flute", "Beast Rune", "Rock-Beast Tag", "#215", "#216", "#217", "#218", "#219", "#220", "#221", "#222", "#223", "#224", "#225", "Scorpion Tail", "#227", "#228", "#229", "#230", "#231", "#232", "Hot Stone", "Blood Star", "Dryad Grail", "Spring Orb", "Soul Crystal", "Anima Crystal", "#239", "Pocket Dragon", "Amber Maleate", "Anthurium", "Night Medallion", "Life Seed", "Ark Stone", "Forest Map", "Seven-Star Blade", "Galatyn", "#249", "Egg", "Pirate Bandana", "#252", "#253", "#254", "#255"];
#[rustfmt::skip]
const ART_NAMES: [&str; 512] = ["(empty)", "Ready", "Charge", "Focus", "Feint", "Lunge", "Retreat", "#7", "Punch", "Kick", "Grab", "Hit", "Bite", "Hit (2)", "Kick (2)", "#15", "Slash", "Backslash", "Cleave", "Slash (2)", "Backslash (2)", "Claw", "#22", "#23", "Slash (3)", "Backslash (3)", "Throw", "HardBlow", "BackSlash", "Fang", "Brawl Hit", "Fang (2)", "Beat", "Swing", "Whirl Beat", "Body Double", "Big Spin", "Hornets Nest", "Twig Glaive", "#39", "Thrust", "BackSlash (2)", "Thrust (2)", "Stab", "Thrust (3)", "Stab (2)", "#46", "#47", "Shoot", "QuickShot", "Sonic Blaster", "Air Pressure", "Earth Beat", "Psycho Whisper", "#54", "#55", "Trap", "Air Axe", "Beetle Rush", "#59", "#60", "Close In", "Yell", "Defend", "Tree", "Tree (2)", "Pollen Gas", "Leaf Dance", "Song Of Earth", "Deadly Moss", "#70", "Invisible Wave", "Stone", "Stone (2)", "Delta Petra", "#75", "#76", "#77", "#78", "#79", "Flame", "Flame (2)", "Heat Wave", "Burning Rush", "Meteor Swarm", "Fireball", "Egg", "Magmaxplosion", "Water", "Water (2)", "Aqua Viper", "Ice Bullet", "Call Thunder", "Box Thunder", "Bloody Gas", "Big Hammer", "Tone", "Tone (2)", "Tone (3)", "Tone (4)", "Tone (5)", "#101", "#102", "#103", "Beast", "Beast (2)", "Rotten Breath", "Strongest Hit", "Draconian Slicer", "#109", "#110", "Shooting Star", "Shooting Star (2)", "Star Quake", "Reincarnate", "Ancient Curse", "Xenocide", "#117", "#118", "#119", "Ghoul Scratch", "Griffith Scratch", "Claw Hammer", "Stone Lance", "Sap", "Death Looper", "Kings Tongue", "Screw Vine", "Fang (3)", "Fang Crush", "Beak", "Pierce", "Melty Kiss", "Thantos Kiss", "Bite Off", "Queens Kiss", "Spider Surf", "Thrust (4)", "Swallow", "Blood Suck", "Tongue", "Break Down", "Poisonous Bite", "Double Thrust", "Check", "Horn", "Headbutt", "Missile Head", "Pierce (2)", "Scissor Break", "Horn Swing", "Deadly Loop", "Air Slider", "Tackle", "Run Through", "Plunge", "Nail Driver", "Fire Dance", "Step In", "Glider Spike", "Rush", "Hypnotism", "Crippling Gaze", "Charm Gaze", "Petra Gaze", "Petra Pray", "Deaths Gaze", "Knights Kiss", "Slash (4)", "Fire Breath", "Fire Breath (2)", "Ice Breath", "Thunder Breath", "Thunder Breath (2)", "Acidic Spray", "Poison Gas", "Nature's Anger", "Zeal", "Dissolve", "Acid", "Water (3)", "Eruption", "Seed Shot", "Spit Fire", "Pollen Gas (2)", "Shout", "Hyper Sonic", "Scream", "Poison Gun", "Spore", "Hypnotic Gas", "Dust", "Poison Dust", "Heavy Hit", "Touch", "Stab (3)", "Heavy Blow", "Crush", "Rapid Hit", "Bombard", "Stab (4)", "Gentle Touch", "Dig", "Wing Clap", "Wing Slash", "Kick (3)", "Push", "Hish - Rise", "Somersault", "Heavy Kick", "Scratch", "Dance Dance", "Smile", "Earthquake", "Mega Eruption", "Charge (2)", "Skewer", "Reverse Drop", "Rock Down", "Stun Swing", "Hard Slash", "Reverse Cross", "Multi - Way", "Thunderbolt", "Oil", "Oscillation", "Press", "Energy Wire", "Alien", "Blizzard", "Volcano Crush", "Soul Crunch", "Hard Form", "Hidden Hit", "Torpedo", "Body Double (2)", "Ice Smash", "Steam Cyclone", "Nightmare", "Chiefs Temper", "Meditation", "Wide Shot", "Assimilation", "#243", "#244", "#245", "Hyper Rush", "Heavy Gale", "#248", "Fossil Cry", "Lava Shower", "#251", "#252", "#253", "#254", "#255", "#256", "Counter", "Deflect", "#259", "Block", "Windmill", "Reaction Shot", "#263", "Karate Punch", "Backhand", "Rotation Kick", "Bear Paw", "Brawl", "Ogre Run", "Crush Beat", "Heart Breaker", "Arm Hammer", "Kick Rush", "Corkscrew", "Somersault (2)", "Triangle Kick", "Sumo Throw", "Kitchen Sink", "#279", "Rolling Thunder", "Tumbler", "Cascade Rising", "Dragon Revolution", "Kamikaze", "Eradication", "#286", "#287", "Double Slash", "Cross Slash", "Strike Slash", "Running Slash", "Smash", "#293", "Mist Double", "Final Letter", "Dead End", "Double Stroke", "Cross Break", "Slice And Dice", "Dragon Tail", "Head Cracker", "Heaven And Hell", "Head Wind", "Bull Crush", "#305", "#306", "#307", "Aftervision", "No Moment", "Blade Spray", "Bear Crush", "Multi Way", "Thunder Blade", "#314", "#315", "#316", "#317", "#318", "#319", "Tomahawk", "Heel Crush", "Hyper Hammer", "Wood Cutter", "Fake Out", "Skull Crush", "Axel Turn", "Ogre Crossing", "Sky Drive", "MegaHit", "YOYO", "Wheel Grind", "Flash Trinity", "Sky Rendezvous", "Tornado Divide", "#335", "Roll Beat", "Heart Beat", "#338", "#339", "Lobster Slayer", "Bone Crush", "Head Splitter", "Gong Beat", "Painful Beat", "#345", "Rock Crush", "Turtle Killer", "Grand Slam", "Time And Tide", "#350", "#351", "Swing And Stab", "Double Thrust (2)", "Lawn Mower", "Rush (2)", "Skewer (2)", "Wave Thrust", "Wind Swing", "Brain Shaker", "Aiming", "Squash", "Shining Arm", "Heavenly Strike", "Beast Lightning", "Thousand Cross", "Fearless Triple", "#367", "Aim Shot", "Random Shot", "Shadow Bird", "Arrow Rain", "Mind Break", "Sidewinder", "Shadowslayer", "Thousand Needle", "Rapid Fire", "Hi Speed Arrow", "Crystal Prism", "#379", "#380", "#381", "#382", "#383", "Needle Shot", "Bushfire", "Life Water", "Woodstock", "Sleep", "Song Of Earth (2)", "#390", "Needle Burst", "Deltra Petra", "Magmaxplosion (2)", "Water Hammer", "Guard Beast", "Stone Armor", "#397", "#398", "#399", "Recovery Breath", "Flame Naga", "Firestorm", "Incineration", "Soul Hymn", "#405", "#406", "#407", "Sonic Poison", "Aqua Viper (2)", "Call Thunder (2)", "Permenance", "Heavens Thunder", "Deadly Snake", "#414", "#415", "Sonic Burner", "Spoil Wave", "Sonic Sanctuary", "Stone Memory", "Hymnal", "#421", "#422", "#423", "Mindscape", "Howling Heaven", "Reviva", "Berserk", "Regenerate", "#429", "#430", "#431", "Commet Fall", "Megabolt", "Astral Stair", "Shrub Storm", "Slime Net", "Berry Dance", "Mystic Dance", "Rasberry Dance", "Bloodberry Dance", "Divine Forest", "#442", "#443", "#444", "#445", "#446", "#447", "#448", "#449", "#450", "#451", "Tornado Blade", "Gale Blade", "Thunder Blade (2)", "#455", "#456", "Fire Wheel", "#458", "Gale Strike", "#460", "Snake Blaster", "Twin Dragon", "Jewel Strike", "#464", "Bird Hunter", "Poison Arrow", "Death Shot", "Spark Shot", "Windbreaker", "Spectrual Shot", "Fire Bird", "#472", "#473", "#474", "#475", "Wood Punch", "Stone Punch", "Flame Punch", "Tone Punch", "Wood Sword", "Stone Sword", "Flame Sword", "Tone Sword", "Wood Axe", "Stone Axe", "Flame Axe", "Tone Axe", "Stone Staff", "#489", "Flame Staff", "Tone Staff", "Wood Spear", "Stone Spear", "Flame Spear", "Tone Spear", "Wood Arrow", "Stone Arrow", "Flame Arrow", "Tone Arrow", "Arrow Rain (2)", "#501", "#502", "#503", "#504", "#505", "#506", "#507", "#508", "#509", "#510", "#511"];

fn sum(d: &[u8]) -> u8 {
    let all = d[DATA..END].iter().fold(0u8, |a, x| a.wrapping_add(*x));
    all.wrapping_sub(d[SUM])
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 1) && title(d).starts_with("SaGa Frontier 2") && d[SUM] == sum(d)
}

fn choices(names: &[&str]) -> Choices {
    Choices::new(&names.iter().enumerate().map(|(i, n)| (n.to_string(), i as u64)).collect::<Vec<_>>())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a SaGa Frontier 2 save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Chips"], CHIPS, Kind::U32, 0, MONEY);
    let items = choices(&ITEM_NAMES);
    let arts = choices(&ART_NAMES);
    for i in 0..NAMES.len() + GUESTS {
        let at = CHARACTERS + i * STRIDE;
        let who = match NAMES.get(i) {
            Some(n) => n.to_string(),
            None => format!("Guest {}", i - NAMES.len() + 1),
        };
        let who = who.as_str();
        b.ranged(&["Characters", who, "HP"], at + 0x0C, Kind::U16, 0, 999);
        b.ranged(&["Characters", who, "Max HP"], at + 0x0E, Kind::U16, 1, 999);
        for (name, o) in [("LP", 0x10), ("Max LP", 0x11), ("WP", 0x14), ("Max WP", 0x15), ("SP", 0x18), ("Max SP", 0x19)] {
            b.ranged(&["Characters", who, name], at + o, Kind::U8, 0, 255);
        }
        b.ranged(&["Characters", who, "Crowns"], at + 8, Kind::U32, 0, MONEY);
        for (name, o) in SKILLS {
            b.bits(&["Skills", who, name], at + o, Kind::U8, 0, 7, 0, 0, 50);
        }
        for (k, slot) in GEAR.iter().enumerate() {
            b.pick_from(&["Equipment", who, slot], at + 0x3C + k * 2, Kind::U8, &items);
            // As in the item places: the uses left follow the item, 255 for one that never wears out.
            b.ranged(&["Equipment", who, &format!("{slot} uses")], at + 0x3D + k * 2, Kind::U8, 0, 255);
        }
        for k in 0..8 {
            b.pick_from(&["Arts", who, &format!("Art {}", k + 1)], at + 0x4C + k * 2, Kind::U16, &arts);
        }
    }
    for i in 0..ITEM_SLOTS {
        let slot = format!("Item slot {}", i + 1);
        b.pick_from(&["Items", &slot, "Item"], ITEMS + i * 2, Kind::U8, &items);
        b.ranged(&["Items", &slot, "Uses"], ITEMS + i * 2 + 1, Kind::U8, 0, 255);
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
        let mut d = vec![0u8; END];
        d[..4].copy_from_slice(b"SC\x11\x01");
        for (i, c) in b"SaGa Frontier 2".iter().enumerate() {
            let w: u16 = match c {
                b' ' => 0x8140,
                b'0'..=b'9' => 0x824F + u16::from(c - b'0'),
                b'A'..=b'Z' => 0x8260 + u16::from(c - b'A'),
                _ => 0x8281 + u16::from(c - b'a'),
            };
            d[4 + i * 2..6 + i * 2].copy_from_slice(&w.to_be_bytes());
        }
        let wil = CHARACTERS + 9 * STRIDE;
        d[wil + 0x0E] = 200;
        d[wil + 0x1E] = 0x85;
        d[wil + 0x3C..wil + 0x3E].copy_from_slice(&[0x49, 0xFF]);
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Equipment/Wil Knights/Weapon 1").unwrap(), "CinderforgeSword");
        assert_eq!(doc.view.pointer("/Equipment/Wil Knights/Weapon 1 uses").unwrap(), 255);
        doc.set("/Equipment/Wil Knights/Weapon 2", "Steel Sword".into()).unwrap();
        doc.set("/Equipment/Wil Knights/Weapon 2 uses", 255.into()).unwrap();
        doc.set("/Skills/Wil Knights/Sword", 30.into()).unwrap();
        doc.set("/Characters/Wil Knights/Crowns", 5000.into()).unwrap();
        doc.set("/Items/Item slot 1/Item", "Pocket Dragon".into()).unwrap();
        doc.set("/Arts/Wil Knights/Art 8", "Slash".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        assert_eq!(&out[wil + 0x3E..wil + 0x40], &[0x4A, 0xFF]);
        assert_eq!((out[wil + 0x1E], out[wil + 9], out[ITEMS], out[wil + 0x5A]), (0x80 | 30, 0x13, 0xF0, 0x10));
        d[SUM] ^= 1;
        assert!(!looks_like(&d));
    }
}
