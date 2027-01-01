//! Might and Magic IX (`SaveGames/<name>.HDR`): the party, its items and gold, after the places visited
//! and a picture. Item names, skills and spells as described by the OpenYAMM project.

use std::sync::OnceLock;

use super::fields::{Builder, Checksum, Choices, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Might and Magic IX save";
/// The party starts here in every save: four records whose length depends on what each one carries.
const PARTY: usize = 120_088;
const PEOPLE: usize = 4;
const NAME: usize = 31;
/// A bonus from a spell, and an item.
const BONUS: usize = 28;
const ITEM: usize = 30;
/// The items worn, one place each.
const WORN: [&str; 16] = [
    "Helmet", "Armor", "Slot 3", "Boots", "Ring 1", "Ring 2", "Ring 3", "Ring 4", "Ring 5", "Ring 6", "Shield", "Weapon", "Gloves", "Belt", "Amulet",
    "Bow",
];
const STATS: [&str; 6] = ["Might", "Magic", "Endurance", "Accuracy", "Speed", "Luck"];
const SKILLS: [&str; 23] = [
    "Blade", "Cudgel", "Bow", "Spear", "Thrown", "Unarmed", "Armor", "Dodge", "Shield", "Elemental magic", "Dark magic", "Light magic", "Spirit magic",
    "Armsmaster", "Disarm trap", "Merchant", "Perception", "Repair item", "Identify item", "Identify monster", "Body building", "Learning", "Meditation",
];
const MASTERY: [&str; 5] = ["Not learned", "Normal", "Expert", "Master", "Grandmaster"];
/// By number; the fourth is not used.
const SPELLS: [&str; 49] = [
    "Arms of Earth", "Bless", "Chain Lightning", "", "Column of Fire", "Curse", "Dark Grasp", "Death's Touch", "Disease", "Divine Intervention",
    "Elemental Aura", "Elemental Blast", "Elemental Bolt", "Elemental Protection", "Enchant Item", "Enrage", "Eye of Leggib", "Eye of the Storm", "Faith",
    "Fear", "Feather Fall", "Fleet Foot", "Haste", "Heal", "Lloyd's Beacon", "Magic Mine", "Meteor Shower", "Natural Armor", "Pain Reflection", "Paralyze",
    "Phantom Fighter", "Poison", "Poison Cloud", "Power Draw", "Purify", "Regeneration", "Resist Death", "Resurrection", "Shared Life", "Souldrinker",
    "Sparks", "Spell Reaver", "Torchlight", "Town Portal", "Transfusion", "Turn Undead", "Wizard Eye", "Wound", "Wrath of Bugs",
];
const QUALITY: [&str; 3] = ["Normal", "Good", "Excellent"];
const LEVEL_MOST: i64 = 200;
const STAT_MOST: i64 = OPEN;
const SKILL_MOST: i64 = 60;
const POINTS_MOST: i64 = OPEN;
/// What an item can carry before anything looks wrong in the file.
const PACK_MOST: usize = 500;

fn items() -> &'static Choices {
    static CELL: OnceLock<Choices> = OnceLock::new();
    CELL.get_or_init(|| {
        let lines = crate::packed_text!("fmt/data/might_magic9_items.txt").lines();
        Choices::new(&lines.filter_map(|l| l.split_once('\t')).filter_map(|(i, n)| Some((n.to_string(), i.parse().ok()?))).collect::<Vec<_>>())
    })
}

/// Reads a file from one place onwards.
struct Walk<'a> {
    d: &'a [u8],
    at: usize,
}

impl Walk<'_> {
    fn u32(&mut self) -> Option<u32> {
        let v = self.peek(self.at)?;
        self.at += 4;
        Some(v)
    }

    fn peek(&self, at: usize) -> Option<u32> {
        Some(u32::from_le_bytes(self.d.get(at..at.checked_add(4)?)?.try_into().ok()?))
    }

    fn count(&mut self, most: usize) -> Option<usize> {
        Some(self.u32()? as usize).filter(|n| *n <= most)
    }

    /// Passes one item, when it is one.
    fn item(&mut self) -> Option<usize> {
        let r = self.d.get(self.at..self.at + ITEM)?;
        let fits = r[8] < 3 && r[9..12] == [0; 3] && r[16] < 2 && r[17] < 2;
        self.at += ITEM;
        fits.then_some(self.at - ITEM)
    }
}

/// Where the values of one character are.
struct Person {
    name: String,
    at: usize,
    pack: Vec<usize>,
    worn: Vec<(usize, usize)>,
    /// Behind the items: the class and what follows it.
    rest: usize,
}

struct Party {
    people: Vec<Person>,
    gold: usize,
}

fn party(d: &[u8]) -> Option<Party> {
    if !d.starts_with(b"worlds\\") {
        return None;
    }
    let mut w = Walk { d, at: PARTY };
    let mut people: Vec<Person> = Vec::new();
    for _ in 0..PEOPLE {
        let at = w.at;
        let own = d.get(at..at + NAME)?.split(|b| *b == 0).next()?;
        let own: String = own.iter().map(|b| *b as char).collect();
        if own.is_empty() || own.chars().any(char::is_control) {
            return None;
        }
        if !(1..=1000).contains(&w.peek(at + 65)?) {
            return None;
        }
        w.at = at + 85;
        w.at += w.count(64)? * BONUS + 4 * 9 + 4 * 5 + 26;
        let pack = (0..w.count(PACK_MOST)?).map(|_| w.item()).collect::<Option<Vec<_>>>()?;
        let used = (0..WORN.len()).map(|_| w.count(1)).collect::<Option<Vec<_>>>()?;
        let worn = (0..WORN.len()).filter(|i| used[*i] == 1).map(|i| Some((i, w.item()?))).collect::<Option<Vec<_>>>()?;
        let rest = w.at + 4;
        if w.peek(rest)? > 13 {
            return None;
        }
        let same = people.iter().filter(|p| p.name == own || p.name.starts_with(&format!("{own} ("))).count();
        let name = if same > 0 { format!("{own} ({})", same + 1) } else { own };
        people.push(Person { name, at, pack, worn, rest });
        w.at = rest + 4 + 36 + 16 + 2 + 16 + 5 * STATS.len() + SPELLS.len() + 8 * SKILLS.len();
        d.get(..w.at)?;
    }
    // Then the people for hire, in records of no fixed length, and the order everyone stands in: a list
    // of the six places that ends in -1. The quest items, the notes and the gold follow it.
    let start = w.at;
    for at in start..start + 1024 {
        w.at = at;
        let places = (0..6).map(|_| w.u32()).collect::<Option<Vec<_>>>()?;
        let mut sorted = places.clone();
        sorted.sort_unstable();
        if sorted != [0, 1, 2, 3, 4, 5] || w.u32()? != u32::MAX {
            continue;
        }
        for _ in 0..w.count(PACK_MOST)? {
            w.item()?;
        }
        w.at += 4 * w.count(5000)?;
        w.peek(w.at)?;
        return Some(Party { people, gold: w.at });
    }
    None
}

pub fn looks(d: &[u8]) -> bool {
    party(d).is_some()
}

fn numbered(names: &[&str], first: i64) -> Vec<(String, u64)> {
    names.iter().zip(first..).map(|(n, v)| (n.to_string(), v as u32 as u64)).collect()
}

fn class(n: u32) -> String {
    match n {
        0 => "Fighter",
        1 => "Mercenary",
        2 => "Crusader",
        6 => "Paladin",
        7 => "Initiate",
        8 => "Scholar",
        9 => "Healer",
        10 => "Mage",
        12 => "Priest",
        _ => return format!("Class {n}"),
    }
    .to_string()
}

fn item(b: &mut Builder, list: &str, row: &str, at: usize) {
    b.pick(&[list, row, "Quality"], at + 8, Kind::U32, &numbered(&QUALITY, 0));
    b.tick(&[list, row, "Identified"], at + 16, Kind::U8, 0);
    b.tick(&[list, row, "Broken"], at + 17, Kind::U8, 0);
    b.ranged(&[list, row, "Charges"], at + 18, Kind::U32, 0, OPEN);
    b.ranged(&[list, row, "Added value"], at + 22, Kind::U32, 0, OPEN);
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let Party { people, gold } = party(d).ok_or(problem!(OtherFile, "This is not a Might and Magic IX save"))?;
    let u32_at = |at: usize| Walk { d, at }.u32().unwrap_or_default();
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Gold"], gold, Kind::U32, 0, OPEN);
    let place: String = d[7..].iter().take(40).take_while(|c| c.is_ascii_graphic()).map(|c| *c as char).collect();
    b.info(&["Party", "Place"], place);
    let mastery = numbered(&MASTERY, -1);
    for p in &people {
        let row = |c: &'static str| ["Characters", p.name.as_str(), c];
        b.info(&row("Class"), class(u32_at(p.rest)));
        b.ranged(&row("Level"), p.at + 65, Kind::U32, 1, LEVEL_MOST);
        b.ranged(&row("Experience"), p.at + 69, Kind::U32, 0, OPEN);
        b.ranged(&row("Hit points"), p.at + 77, Kind::I32, 0, POINTS_MOST);
        b.info(&row("Max hit points"), u32_at(p.rest + 40) as i32);
        b.ranged(&row("Spell points"), p.rest + 44, Kind::I32, 0, POINTS_MOST);
        b.info(&row("Max spell points"), u32_at(p.rest + 48) as i32);
        b.ranged(&row("Skill points"), p.rest + 56, Kind::U16, 0, POINTS_MOST);

        let stats = p.rest + 74;
        for (i, stat) in STATS.iter().enumerate() {
            b.ranged(&["Attributes", &p.name, stat], stats + 5 * i, Kind::I32, 0, STAT_MOST);
            b.tick(&["Pure potions used", &p.name, stat], stats + 5 * i + 4, Kind::U8, 0);
        }
        let spells = stats + 5 * STATS.len();
        let skills = spells + SPELLS.len();
        for (i, skill) in SKILLS.iter().enumerate() {
            let row = format!("{}: {skill}", p.name);
            b.ranged(&["Skills", &row, "Level"], skills + 4 * i, Kind::I32, 0, SKILL_MOST);
            b.pick(&["Skills", &row, "Mastery"], skills + 4 * (SKILLS.len() + i), Kind::U32, &mastery);
        }
        for (i, spell) in SPELLS.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
            b.tick(&["Spells", &format!("{}: {spell}", p.name), "Known"], spells + i, Kind::U8, 0);
        }
        for (slot, at) in &p.worn {
            let row = format!("{}: {}", p.name, WORN[*slot]);
            let id = u64::from(u32_at(*at));
            b.info(&["Equipment", &row, "Item"], items().name(id).map_or_else(|| format!("Item {id}"), str::to_string));
            item(&mut b, "Equipment", &row, *at);
        }
        for (i, at) in p.pack.iter().enumerate() {
            let row = format!("{}: {}", p.name, i + 1);
            b.pick_from(&["Backpack", &row, "Item"], *at, Kind::U32, items());
            item(&mut b, "Backpack", &row, *at);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(d: &mut Vec<u8>, v: u32) {
        d.extend(v.to_le_bytes());
    }

    fn put_item(d: &mut Vec<u8>, id: u32) {
        for v in [id, 105, 1, 50] {
            put(d, v);
        }
        d.extend([1, 0]);
        d.extend([0; 12]);
    }

    fn sample() -> Vec<u8> {
        let mut d = vec![0; PARTY];
        d[..14].copy_from_slice(b"worlds\\Yorwick");
        for (own, class) in [("Alda", 2), ("Borin", 8), ("Alda", 9), ("Cele", 12)] {
            let at = d.len();
            d.resize(at + 65, 0);
            d[at..at + own.len()].copy_from_slice(own.as_bytes());
            for v in [21, 224_098, 0, 192, 0, 1] {
                put(&mut d, v);
            }
            d.resize(d.len() + BONUS + 82, 0);
            put(&mut d, 2);
            put_item(&mut d, 362);
            put_item(&mut d, 590);
            for i in 0..16 {
                put(&mut d, u32::from(i == 11));
            }
            put_item(&mut d, 17);
            put(&mut d, 0);
            put(&mut d, class);
            d.resize(d.len() + 36, 0);
            for v in [182, 64, 63, 0] {
                put(&mut d, v);
            }
            d.extend([8, 0]);
            d.resize(d.len() + 16, 0);
            for v in [35, 10, 19, 19, 22, 14] {
                put(&mut d, v);
                d.push(0);
            }
            d.extend([0; 49]);
            for i in 0..23 {
                put(&mut d, u32::from(i != 7));
            }
            for i in 0..23 {
                put(&mut d, if i == 7 { u32::MAX } else { 0 });
            }
        }
        d.resize(d.len() + 90, 7);
        for v in [0, 1, 4, 3, 2, 5, u32::MAX, 1] {
            put(&mut d, v);
        }
        put_item(&mut d, 359);
        for v in [3, 474, 475, 496, 80_210, 0, 9, 9] {
            put(&mut d, v);
        }
        d
    }

    #[test]
    fn the_party_changes() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = |p: &str| doc.view.pointer(p).unwrap().clone();
        assert_eq!(v("/Party/Gold"), 80_210);
        assert_eq!(v("/Party/Place"), "Yorwick");
        assert_eq!(v("/Characters/Alda/Class"), "Crusader");
        assert_eq!(v("/Characters/Alda (2)/Experience"), 224_098);
        assert_eq!(v("/Characters/Cele/Max spell points"), 63);
        assert_eq!(v("/Attributes/Borin/Might"), 35);
        assert_eq!(v("/Skills/Borin: Dodge/Mastery"), "Not learned");
        assert_eq!(v("/Skills/Borin: Blade/Mastery"), "Normal");
        assert_eq!(v("/Equipment/Alda: Weapon/Item"), "Saber");
        assert_eq!(v("/Backpack/Alda: 2/Item"), "Clover");
        doc.set("/Party/Gold", 500_000.into()).unwrap();
        doc.set("/Skills/Borin: Dodge/Mastery", "Expert".into()).unwrap();
        doc.set("/Spells/Cele: Heal/Known", true.into()).unwrap();
        doc.set("/Backpack/Alda: 2/Item", "Mjulnir".into()).unwrap();
        doc.set("/Attributes/Borin/Luck", 60.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        let v = |p: &str| again.view.pointer(p).unwrap().clone();
        assert_eq!(v("/Party/Gold"), 500_000);
        assert_eq!(v("/Skills/Borin: Dodge/Mastery"), "Expert");
        assert_eq!(v("/Spells/Cele: Heal/Known"), true);
        assert_eq!(v("/Backpack/Alda: 2/Item"), "Mjulnir");
        assert_eq!(v("/Attributes/Borin/Luck"), 60);
        assert!(doc.set("/Characters/Alda/Level", 201.into()).is_err());
    }

    #[test]
    fn other_files_are_left_alone() {
        let mut d = sample();
        assert!(!looks(&d[..d.len() - 40]));
        d[PARTY + 65] = 0;
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("might and magic ix", &sample(), 20);
    }
}
