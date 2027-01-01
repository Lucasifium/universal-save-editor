//! Master of Magic saves (`SAVE1.GAM` to `SAVE9.GAM`): the game's tables as they stand in memory,
//! always 123,300 bytes. Records and names as described by the ReMoM project.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Master of Magic save";
const SIZE: usize = 123_300;
/// Wizards, land size, magic, difficulty, cities, units and turn, two bytes each.
const HEADER: usize = 0x9D8;
/// The player's record, the first of the wizards'.
const WIZARD: usize = 0x9E8;
const RETORTS_AT: usize = WIZARD + 0x64;
const SPELLS_AT: usize = WIZARD + 0x264;
const CITIES: usize = 0x8AAC;
const CITY: usize = 114;

const MONEY_MOST: i64 = OPEN;
const DIFFICULTIES: [&str; 5] = ["Intro", "Easy", "Normal", "Hard", "Impossible"];
const TAXES: [&str; 7] = ["0", "0.5", "1", "1.5", "2", "2.5", "3"];
const BOOKS: [&str; 5] = ["Nature", "Sorcery", "Chaos", "Life", "Death"];
const RETORTS: [&str; 18] = [
    "Alchemy", "Warlord", "Chaos Mastery", "Nature Mastery", "Sorcery Mastery", "Infernal Power", "Divine Power", "Sage Master", "Channeler",
    "Myrran", "Archmage", "Mana Focusing", "Node Mastery", "Famous", "Runemaster", "Conjurer", "Charismatic", "Artificer",
];
const RACES: [&str; 14] = [
    "Barbarian", "Beastmen", "Dark Elf", "Draconian", "Dwarf", "Gnoll", "Halfling", "High Elf", "High Men", "Klackon", "Lizardmen", "Nomad", "Orc", "Troll",
];
const SPELL_STATES: [&str; 4] = ["Unknown", "Can be learned", "Known", "Offered for research"];
/// Forty spells of each colour of magic, then the arcane ones.
const REALMS: [&str; 6] = ["Nature", "Sorcery", "Chaos", "Life", "Death", "Arcane"];
const SPELLS: [&str; 214] = [
    "Earth to Mud", "Resist Elements", "Wall of Stone", "Giant Strength", "Web", "War Bears", "Stone Skin", "Water Walking", "Sprites", "Earth Lore",
    "Crack's Call", "Nature's Eye", "Ice Bolt", "Giant Spiders", "Change Terrain", "Pathfinding", "Cockatrices", "Transmute", "Nature's Cures",
    "Basilisk", "Elemental Armor", "Petrify", "Stone Giant", "Iron Skin", "Ice Storm", "Earthquake", "Gorgons", "Move Fortress", "Gaia's Blessing",
    "Earth Elemental", "Regeneration", "Behemoth", "Entangle", "Nature Awareness", "Call Lightning", "Colossus", "Earth Gate", "Herb Mastery",
    "Great Wyrm", "Nature's Wrath", "Resist Magic", "Dispel Magic True", "Floating Island", "Guardian Wind", "Phantom Warriors", "Confusion",
    "Word of Recall", "Counter Magic", "Nagas", "Psionic Blast", "Blur", "Disenchant True", "Vertigo", "Spell Lock", "Enchant Road", "Flight",
    "Wind Mastery", "Spell Blast", "Aura of Majesty", "Phantom Beast", "Disjunction True", "Invisibility", "Wind Walking", "Banish", "Storm Giant",
    "Air Elemental", "Mind Storm", "Stasis", "Magic Immunity", "Haste", "Djinn", "Spell Ward", "Creature Binding", "Mass Invisibility",
    "Great Unsummoning", "Spell Binding", "Flying Fortress", "Sky Drake", "Suppress Magic", "Time Stop", "Warp Wood", "Disrupt", "Fire Bolt",
    "Hell Hounds", "Corruption", "Eldritch Weapon", "Wall of Fire", "Shatter", "Warp Creature", "Fire Elemental", "Lightning Bolt", "Fire Giant",
    "Chaos Channels", "Flame Blade", "Gargoyles", "Fireball", "Doombat", "Raise Volcano", "Immolation", "Chimeras", "Warp Lightning", "Metal Fires",
    "Chaos Spawn", "Doom Bolt", "Magic Vortex", "Efreet", "Fire Storm", "Warp Reality", "Flame Strike", "Chaos Rift", "Hydra", "Disintegrate",
    "Meteor Storm", "Great Wasting", "Call Chaos", "Chaos Surge", "Doom Mastery", "Great Drake", "Call the Void", "Armageddon", "Bless", "Star Fires",
    "Endurance", "Holy Weapon", "Healing", "Holy Armor", "Just Cause", "True Light", "Guardian Spirit", "Heroism", "True Sight", "Plane Shift",
    "Resurrection", "Dispel Evil", "Planar Seal", "Unicorns", "Raise Dead", "Planar Travel", "Heavenly Light", "Prayer", "Lionheart", "Incarnation",
    "Invulnerability", "Righteousness", "Prosperity", "Altar of Battle", "Angel", "Stream of Life", "Mass Healing", "Holy Word", "High Prayer",
    "Inspirations", "Astral Gate", "Holy Arms", "Consecration", "Life Force", "Tranquility", "Crusade", "Arch Angel", "Charm of Life", "Skeletons",
    "Weakness", "Dark Rituals", "Cloak of Fear", "Black Sleep", "Ghouls", "Life Drain", "Terror", "Darkness", "Mana Leak", "Drain Power",
    "Possession", "Lycanthropy", "Black Prayer", "Black Channels", "Night Stalker", "Subversion", "Wall of Darkness", "Berserk", "Shadow Demons",
    "Wraith Form", "Wrack", "Evil Presence", "Wraiths", "Cloud of Shadow", "Warp Node", "Black Wind", "Zombie Mastery", "Famine", "Cursed Lands",
    "Cruel Unminding", "Word of Death", "Death Knights", "Death Spell", "Animate Dead", "Pestilence", "Eternal Night", "Evil Omens", "Death Wish",
    "Demon Lord", "Magic Spirit", "Dispel Magic", "Summoning Circle", "Disenchant Area", "Recall Hero", "Detect Magic", "Enchant Item", "Summon Hero",
    "Awareness", "Disjunction", "Create Artifact", "Summon Champion", "Spell of Mastery", "Spell of Return",
];

fn word(d: &[u8], at: usize) -> i64 {
    i16::from_le_bytes([d[at], d[at + 1]]).into()
}

fn text(d: &[u8]) -> String {
    d.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE
        && (2..=6).contains(&word(d, HEADER))
        && (0..=2).contains(&word(d, HEADER + 2))
        && (0..=2).contains(&word(d, HEADER + 4))
        && (0..5).contains(&word(d, HEADER + 6))
        && (0..=100).contains(&word(d, HEADER + 8))
        && d[RETORTS_AT..RETORTS_AT + 18].iter().all(|&r| r <= 1)
        && d[SPELLS_AT..SPELLS_AT + SPELLS.len()].iter().all(|&s| s <= 3)
        && (0..5).all(|i| (0..=13).contains(&word(d, WIZARD + 0x5A + 2 * i)))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Master of Magic save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Wizard", "Name"], text(&d[WIZARD + 1..WIZARD + 21]));
    b.info(&["Wizard", "Turn"], word(d, HEADER + 12));
    b.named(&["Wizard", "Difficulty"], HEADER + 6, Kind::I16, &DIFFICULTIES);
    for (name, at) in [("Gold", 0x356), ("Mana", 0x25C)] {
        let at = WIZARD + at;
        b.ranged(&["Wizard", name], at, Kind::I16, word(d, at).min(0), MONEY_MOST.max(word(d, at)));
    }
    b.ranged(&["Wizard", "Fame"], WIZARD + 0x24, Kind::I16, 0, 1000.max(word(d, WIZARD + 0x24)));
    let skill = i32::from_le_bytes(d[WIZARD + 0x25E..WIZARD + 0x262].try_into().expect("four bytes"));
    b.ranged(&["Wizard", "Casting skill points"], WIZARD + 0x25E, Kind::I32, 0, 10_000.max(skill.into()));
    b.named(&["Wizard", "Tax per citizen"], WIZARD + 0x58, Kind::I16, &TAXES);
    for (i, name) in BOOKS.iter().enumerate() {
        b.info(&["Books", name], word(d, WIZARD + 0x5A + 2 * i));
    }
    for (i, name) in RETORTS.iter().enumerate() {
        b.tick(&["Retorts", name, "Picked"], RETORTS_AT + i, Kind::U8, 0);
    }
    // What is offered for research is also a list of its own in the wizard's record, so no spell
    // can be moved into that state.
    for (i, name) in SPELLS.iter().enumerate() {
        let states = if d[SPELLS_AT + i] == 3 { &SPELL_STATES[..] } else { &SPELL_STATES[..3] };
        b.named(&["Spells", REALMS[i / 40], name, "State"], SPELLS_AT + i, Kind::U8, states);
    }
    let mut names: Vec<String> = Vec::new();
    for c in 0..word(d, HEADER + 8) as usize {
        let at = CITIES + CITY * c;
        // The player's own cities. An outpost has no citizens yet.
        if d[at + 18] != 0 || !(1..=25).contains(&d[at + 20]) {
            continue;
        }
        let mut name = text(&d[at..at + 14]);
        if name.is_empty() || names.contains(&name) {
            name = format!("{name} {}", c + 1).trim_start().into();
        }
        b.info(&["Cities", &name, "Race"], RACES.get(usize::from(d[at + 14])).copied().unwrap_or("?"));
        b.ranged(&["Cities", &name, "Population"], at + 20, Kind::U8, 1, 25);
        names.push(name);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        for (i, v) in [5u16, 2, 1, 2, 3, 40, 12].iter().enumerate() {
            d[HEADER + 2 * i..HEADER + 2 * i + 2].copy_from_slice(&v.to_le_bytes());
        }
        d[WIZARD + 1..WIZARD + 7].copy_from_slice(b"Player");
        d[WIZARD + 0x356..WIZARD + 0x358].copy_from_slice(&75u16.to_le_bytes());
        d[SPELLS_AT] = 2;
        for (c, (owner, people)) in [(0, 4), (0, 0), (5, 9)].into_iter().enumerate() {
            let at = CITIES + CITY * c;
            d[at..at + 4].copy_from_slice(b"York");
            d[at + 14] = 8;
            d[at + 18] = owner;
            d[at + 20] = people;
        }
        d
    }

    #[test]
    fn gold_spells_and_cities_change() {
        let mut d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Cities/York/Race").unwrap(), "High Men");
        assert_eq!(doc.view.pointer("/Cities").unwrap().as_object().unwrap().len(), 1);
        assert_eq!(doc.view.pointer("/Spells/Nature/Earth to Mud/State").unwrap(), "Known");
        assert!(doc.set("/Wizard/Gold", 5_000_000_000i64.into()).is_err());
        doc.set("/Wizard/Gold", 30_000.into()).unwrap();
        assert!(doc.set("/Spells/Arcane/Summon Hero/State", "Offered for research".into()).is_err());
        doc.set("/Spells/Arcane/Summon Hero/State", "Known".into()).unwrap();
        doc.set("/Retorts/Archmage/Picked", true.into()).unwrap();
        d[WIZARD + 0x356..WIZARD + 0x358].copy_from_slice(&30_000u16.to_le_bytes());
        d[SPELLS_AT + 207] = 2;
        d[RETORTS_AT + 10] = 1;
        assert_eq!(doc.to_bytes().unwrap(), d);
        d[RETORTS_AT] = 2;
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
