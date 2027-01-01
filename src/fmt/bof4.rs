//! Breath of Fire IV for PC (`BOF4-NN.DAT`): the console game's own save block (`SC`, picture,
//! data) without the memory card around it. The byte at 0x184F is all bytes before it XORed.
//! Offsets and names from bof4-save-editor (MIT).

use super::bytes::le16;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

const LEN: usize = 6272;
/// The PlayStation save has the same content in one block of the memory card.
const BLOCK: usize = 0x2000;
const SUM: usize = 0x184F;
const PEOPLE: (usize, usize) = (0x180, 0x98);
const ZENNY: usize = 0x5B4;
const BAGS: usize = 0x5CC;
/// Pairs of an item number and how many there are.
const PLACES: usize = 128;
/// From one bag to the next: items, weapons, armor, accessories.
const BAG: usize = 0x200;

#[rustfmt::skip]
const ITEMS: [&str; 119] = [
    "Nothing", "Healing Herb", "Vitamin", "MultiVitamin", "SuperVitamin", "Vitamins", "Berries", "Apple",
    "Wisdom Seed", "Wisdom Fruit", "Croc Tear", "Antidote", "Eye drops", "Jabbergrass", "Panacea", "Ammonia",
    "Life Shard", "Magic Shard", "Power food", "Protein", "Swallow Eye", "Fish-head", "Ambrosia",
    "Weather Vane", "Void Sphere", "Molotov", "Firecracker", "Electrode", "Dynamite", "Water Bomb", "Icicle",
    "Napalm", "Taser", "Belladonna", "ScorchedRice", "Aurum", "Moon Tears", "Ginseng", "Ivory Dice",
    "Dragon Scale", "Headband", "Knockout Gas", "FlashGrenade", "PoisonPowder", "Mouth Gag", "Jellyfish",
    "Piranha", "Bass", "Blue Gill", "Sweetfish", "Browntail", "Black Bass", "Angelfish", "Trout",
    "RainbowTrout", "Bullcat", "MartianSquid", "Dorado", "Salmon", "Barandy", "Sturgeon", "Man-o'-War",
    "Flying fish", "Blowfish", "Moorfish", "Sea Bass", "Flatfish", "Sea Bream", "Octopus", "Bonito",
    "Black Porgy", "Angler", "Spearfish", "Whale", "Acheron", "Rice Ball", "Mozweed", "Straw", "Faerie Drop",
    "Stamp Card", "Ship Parts", "Glass Shard", "Iron Scraps", "LotteryStub", "Ribs", "Roast", "Flank", "Loins",
    "Fire Seed", "Wind Seed", "Water Seed", "Earth Seed", "Spirit Seed", "Vigor Seed", "Phoenix Seed",
    "Holy Seed", "StrengthSeed", "Hard Seed", "Speed Seed", "Sage Seed", "Strike Seed", "Reflex Seed",
    "Dodge Seed", "Sight Seed", "Target Seed", "Elixer", "Elixer +", "Wassail", "Wassail +", "Draught",
    "Draught +", "Dark Draught", "Bird Drop", "Rotten Meat", "Bent Screw", "Old Tire", "Dirty Filter",
    "Burnt Plug", "Rusty Pipe",
];

#[rustfmt::skip]
const WEAPONS: [&str; 88] = [
    "Nothing", "King's Sword", "Flame Sword", "Bowie Knife", "Broken Sword", "Short Sword", "Moon Sword",
    "Scramasax", "Katzbalger", "Broad Sword", "BastardSword", "Claymore", "PiercingEdge", "Firangi",
    "FeatherSword", "Barbarossa", "Ascension", "Slicer", "DamascusSwd", "Dragon Blade", "Royal Sword",
    "GooKingSword", "Cursed Sword", "Chopsticks", "Jang'do", "Taegum", "Ice Blade", "Biter", "Cleaver",
    "Render", "HiddenDagger", "PointedStick", "Baton", "Sage's Staff", "Magic Wand", "Ruby Scepter",
    "Reed Baton", "Wand of Air", "WardingStaff", "Rune Staff", "BlessedStaff", "Ouroboros", "Skull Staff",
    "Bamboo Stick", "Log", "Steel Bat", "Spiked Rod", "Mace", "Quarterstaff", "Stone Club", "Flail", "Crusher",
    "Giant Club", "Pole", "Nunchaku", "Earthbreaker", "Cudgel", "Linked Pole", "MultiGun", "Scattershot",
    "Flintlock", "Sparkler", "Arquebus", "Flamethrower", "Repeater", "Electrifier", "Mortar", "Culverin",
    "Red Knuckles", "Fork", "Raptor Claws", "Drill Punch", "Homing Bomb", "Rocket Punch", "Toxic Claws",
    "Stunner", "Atomic Punch", "Ghostbuster", "Mass Driver", "Power Glove", "Flame Punch", "Ice Punch",
    "Weather Wand", "Rusted Sword", "Slayer", "Earth Claws", "Dragonslayer", "Battle Rod",
];

#[rustfmt::skip]
const ARMOR: [&str; 69] = [
    "Nothing", "LeatherArmor", "Chain Cap", "Cuirass", "Scale Mail", "AsbestosArmr", "Amber BPlate",
    "Brigandine", "Full Plate", "Silver Mail", "Magma Armor", "MithrilArmor", "BlizzardMail", "Force Armor",
    "DamascusMail", "Mist Armor", "King's Armor", "Life Armor", "Dragon Armor", "Gargantua", "Chopam Plate",
    "Clothing", "Waistcloth", "Ranger Garb", "FightingRobe", "Wetsuit", "Lgt.Clothing", "Armored Vest",
    "Wolfskin", "Burglar Garb", "Gideon'sGarb", "ManlyClothes", "Fancy Dress", "Crepe Cape", "Mage's Robes",
    "Short Skirt", "Party Dress", "Robe of Wind", "Sage's Frock", "Holy Robe", "PhantomDress", "Diana'sDress",
    "Angel's Vest", "Star Dress", "Royal Armor", "Steel BPlate", "Midas' Armor", "Stout Mail", "Booster",
    "Panzer", "Maelstrom", "Gravedigger", "Orihalcyon", "Defender", "Quicksilver", "Mithril Rig", "Psychometer",
    "Lightning", "Fire Rig", "Whirlwind", "Water Rig", "Earth Rig", "Heavy Armor", "Spirit Armor",
    "Light Armor", "Flame Armor", "Wind Armor", "Hydro Armor", "Earth Armor",
];

#[rustfmt::skip]
const ACCESSORIES: [&str; 86] = [
    "Nothing", "Bandana", "Hairband", "Brass Helm", "Glass Domino", "Long Boots", "Dress Shoes", "Divine Helm",
    "Combat Boots", "Spats", "DamacsusHelm", "Dragon Helm", "Titan's Boots", "Wisdom Ring", "Speed Boots",
    "Hawk's Ring", "Artemis' Cap", "Hunting Cap", "Winged Boots", "Dream Ring", "UV Goggles", "Balance Ring",
    "Bell Collar", "Holy Mantle", "Cupid's Lyre", "Ivory Bangle", "Ring of Fire", "Ring of Wind", "Ring of Ice",
    "Ring of Clay", "Aura Ring", "Barrier Ring", "Life Sandals", "Light Bangle", "Talisman", "Diamond Ring",
    "Topaz Tear", "Poison Ward", "Healing Ring", "Dragon Tear", "Shaman'sRing", "Soul Ring", "Spirit Ring",
    "Soul Gem", "Midas Stone", "Coupons", "Fire Ward", "Wind Ward", "Water Ward", "Earth Ward", "Astral Ward",
    "Body Ward", "HarmonicRing", "Red Cape", "Toothpick", "Wooden Rod", "Bamboo Rod", "Deluxe Rod",
    "Angling Rod", "Spanner", "Master's Rod", "Silver Top", "Gold Top", "Platinum Top", "Twister", "Warbler",
    "Dancer", "Popper", "Flattop", "Swisher", "Floater", "Hanger", "Deep Diver", "Baby Frog", "Toad",
    "Fat Frog", "Straight", "Tail", "Crab", "Spoon", "King Frog", "Demon's Helm", "BronzeShield", "Buckler",
    "Face Guard", "Medallion",
];

#[rustfmt::skip]
const SKILLS: [&str; 256] = [
    "--", "Flare", "Fireblast", "Inferno", "Sever", "Cyclone", "Typhoon", "Frost", "Ice Blast", "Blizzard",
    "Rock Blast", "Stone Pillar", "Quake", "Firewind", "Simoon", "Gigaflare", "Earthbreaker", "Jolt",
    "Lightning", "Thunderstorm", "Mjollnir", "Storm", "Tempest", "Disaster", "Catastrophe", "Eruption",
    "Magma Blast", "Ragnarok", "Supernova", "Kyrie", "Death", "Sleep", "Confuse", "Silence", "Blunt", "Weaken",
    "Slow", "Enfeeble", "Might", "Protect", "Shield", "Speed", "Inspire", "Barrier", "Heal", "Rejuvenate",
    "Restore", "Vitalize", "Vigor", "Raise Dead", "Resurrect", "Purify", "Remedy", "Drain", "Leech Power",
    "Sacrifice", "Boil", "Hatch", "Body Press", "Filch", "Gigaflame", "MetaStrike", "Waterspout",
    "MeteorStrike", "Stardrop", "DragonBreath", "KaiserBreath", "Onslaught", "Mud Flow", "Healing Wind",
    "Rainstorm", "Flood Tide", "Fulguration", "Holy Circle", "Eraser", "Dark Wave", "Meditate", "Revert Form",
    "Ponder", "Feeding Time", "Vacuum", "Summon Kin", "EldrichFlame", "Aura Smash", "Wild Swing", "Risky Blow",
    "Shadowwalk", "Disembowel", "Super Combo", "Magic Ball", "Blitz", "SwordBreaker", "Megaphone", "Snap",
    "Molasses", "Chlorine", "Knock Out", "Feint", "Blind", "Muffle", "Air Raid", "Feign Swing", "Distracted",
    "Bad Back", "Focus", "Concentrate", "Resist", "Counter", "Supplication", "Last Resort", "Celerity",
    "Final Hope", "Shout", "Sanctuary", "Command", "Rest", "Snooze", "Palliate", "Transfer", "Benediction",
    "Steal", "Pilfer", "Monopolize", "Charm", "Double Blow", "Multistrike", "Triple Blow", "Oracle", "Spray",
    "Clip", "SpiritBlast", "Cleave", "Flame Strike", "Wind Strike", "Frost Strike", "Searing Sand",
    "Holy Strike", "Backhand", "Timed Blow", "Coward's Way", "Reversal", "Egghead", "Douse", "Curse",
    "Sacrifice", "FaerieBreath", "War Shout", "FaerieAttack", "FaerieCharge", "Ebonfire", "Roulette",
    "Mind Flay", "Burn", "Eddy", "Icicle", "Plateau", "Target", "Tiger Fist", "Flex", "Flame Pillar", "?",
    "Hwa (fire)", "Jeh (fire)", "Hwajeh", "P'ung (Wind)", "Nah P'ung", "Ahryu P'ung", "Bing (water)", "Bing'ah",
    "Pa Bing'ah", "Patoh(earth)", "Chi Patoh", "Patoh Pah", "Phoenix", "Mudslide", "Ice Sword", "Reflect",
    "Lifestealer", "ShiningBlade", "Risky Shot", "Wild Shot", "Healing Herb", "MultiVitamin", "Absorb",
    "Dark Breath", "Chakra", "Syphon", "Devour", "Ram", "Flaming Fist", "Howling", "VenomBreath", "Spores",
    "Powder", "DreamBreath", "Ovum", "Gloom", "Mystic Fire", "Frost Breath", "Giant Growth", "Depress",
    "Recall", "Primus", "Backlash", "Watch Enemy", "Wither", "Malefication", "Jump", "Revolution", "Soul Rend",
    "Stasis", "Aura", "Kaiser", "Astral", "Tyrant", "Wyvern", "Weyr", "Myrmidon", "Knight", "Serpent", "Peist",
    "Behemoth", "Mammoth", "Mutant", "Punk", "Cheering", "CoveringFire", "Flail", "Whirlwind", "Jab", "Shift",
    "Nose Dive", "Power Flux", "Punch", "Kick", "SummonMinion", "Mystic Fire", "Flaming Fist", "EldrichFlame",
    "Identify", "Stand Out", "Rakhasa", "Aura Smash", "Whiteout", "Dark Wave", "Gigaflame", "Waterspout",
    "MeteorStrike", "MetaStrike", "Stardrop", "Booster", "Panzer", "Maelstrom", "Gravedigger", "Defender",
    "Quicksilver",
];

fn sum(d: &[u8]) -> u8 {
    d[..SUM].iter().fold(0, |a, b| a ^ b)
}

fn fix(d: &mut Vec<u8>) {
    d[SUM] = sum(d);
}

fn name(d: &[u8], i: usize) -> Option<String> {
    let at = PEOPLE.0 + i * PEOPLE.1;
    let n: Vec<u8> = d[at..at + 6].iter().copied().take_while(|&c| c != 0).collect();
    (!n.is_empty() && n.iter().all(|c| (0x20..0x7F).contains(c))).then(|| String::from_utf8_lossy(&n).into_owned())
}

pub fn looks(d: &[u8]) -> bool {
    (d.len() == LEN || d.len() == BLOCK) && d.starts_with(b"SC") && sum(d) == d[SUM] && (0..7).all(|i| name(d, i).is_some() && (1..=99).contains(&d[PEOPLE.0 + i * PEOPLE.1 + 10]))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Breath of Fire IV save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Zenny"], ZENNY, Kind::U32, 0, 9_999_999);
    for i in 0..7 {
        let at = PEOPLE.0 + i * PEOPLE.1;
        let Some(mut who) = name(d, i) else { continue };
        if (0..i).any(|k| name(d, k).as_ref() == Some(&who)) {
            who = format!("{who} ({})", i + 1);
        }
        let mut put = |label: &str, off: usize, kind: Kind, lo: i64, hi: i64, also: &[usize]| {
            let path = ["Characters", who.as_str(), label];
            b.ranged(&path, at + off, kind, lo, hi);
            for &o in also {
                if d[at + o..at + o + kind.size()] == d[at + off..at + off + kind.size()] {
                    b.mirror(&path, at + o);
                }
            }
        };
        put("Level", 10, Kind::U8, 1, 99, &[]);
        put("Experience", 12, Kind::U32, 0, 9_999_999, &[]);
        put("HP", 20, Kind::U32, 0, 9999, &[]);
        put("AP", 24, Kind::U32, 0, 999, &[]);
        // The game keeps the most twice: with what is worn, and without.
        put("Max HP", 92, Kind::U32, 1, 9999, &[56]);
        put("Max AP", 96, Kind::U32, 0, 999, &[60]);
        put("Power", 102, Kind::U16, 0, 999, &[]);
        put("Defense", 104, Kind::U16, 0, 999, &[]);
        put("Agility", 106, Kind::U16, 0, 999, &[]);
        put("Wisdom", 108, Kind::U16, 0, 999, &[]);
        let known: Vec<&str> = d[at + 30..at + 56].iter().filter(|&&s| s != 0 && SKILLS[usize::from(s)] != "--").map(|&s| SKILLS[usize::from(s)]).collect();
        if !known.is_empty() {
            b.info(&["Characters", &who, "Skills"], known.join(", "));
        }
    }
    let bags: [(&str, &[&str]); 4] = [("Items", &ITEMS), ("Weapons", &WEAPONS), ("Armor", &ARMOR), ("Accessories", &ACCESSORIES)];
    for (n, (bag, names)) in bags.into_iter().enumerate() {
        let mut seen: Vec<u8> = vec![];
        for p in 0..PLACES {
            let at = BAGS + n * BAG + 2 * p;
            let Some(name) = names.get(usize::from(d[at])).filter(|_| le16(d, at) > 0xFF && d[at] != 0) else { continue };
            // Two stacks of one item are told apart by a number.
            let stacks = seen.iter().filter(|&&s| s == d[at]).count();
            seen.push(d[at]);
            let row = if stacks == 0 { (*name).to_string() } else { format!("{name} ({})", stacks + 1) };
            b.ranged(&["Bag", bag, &row], at + 1, Kind::U8, 1, 99);
        }
    }
    if d.len() == BLOCK {
        return Ok(b.finish("Breath of Fire IV (PlayStation) save", Checksum::Custom(fix)));
    }
    Ok(b.finish("Breath of Fire IV save", Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_keep_the_check_byte() {
        let mut d = vec![0u8; LEN];
        d[..2].copy_from_slice(b"SC");
        for i in 0..7 {
            let at = PEOPLE.0 + i * PEOPLE.1;
            d[at] = b'A' + i as u8;
            d[at + 10] = 5;
            for o in [20, 56, 92] {
                d[at + o] = 80;
            }
        }
        d[BAGS + 2] = 1;
        d[BAGS + 3] = 4;
        // One of the first weapon, one of the second accessory.
        d[0x7CC..0x7CE].copy_from_slice(&[1, 2]);
        d[0xBCC..0xBCE].copy_from_slice(&[2, 1]);
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer(&format!("/Bag/Items/{}", ITEMS[1])).unwrap(), 4);
        assert_eq!(doc.view.pointer(&format!("/Bag/Weapons/{}", WEAPONS[1])).unwrap(), 2);
        assert_eq!(doc.view.pointer(&format!("/Bag/Accessories/{}", ACCESSORIES[2])).unwrap(), 1);
        doc.set("/Characters/C/Max HP", 900.into()).unwrap();
        doc.set("/Party/Zenny", 5000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        let c = PEOPLE.0 + 2 * PEOPLE.1;
        assert_eq!((le16(&out, c + 56), le16(&out, c + 92), le16(&out, ZENNY)), (900, 900, 5000));
        let mut card = d.clone();
        card.resize(BLOCK, 0);
        assert_eq!(parse(&card).unwrap().kind_name, "Breath of Fire IV (PlayStation) save");
        d[SUM] ^= 1;
        assert!(!looks(&d));
    }
}
