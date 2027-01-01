//! The first three Ultima games: `PLAYER1.U1` to `PLAYER4.U1`, `PLAYER` of Ultima II, and
//! `ROSTER.ULT` and `PARTY.ULT` of Ultima III. The second and third keep most numbers as decimal
//! digits, two to a byte.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND_1: &str = "Ultima I save";
pub const KIND_2: &str = "Ultima II save";
pub const KIND_3: &str = "Ultima III characters";

const LEN_1: usize = 820;
const LEN_2: usize = 384;
/// The third game: twenty records, or four with the state of the party before them.
const ROSTER: usize = 1280;
const PARTY: usize = 274;
const PARTY_HEAD: usize = 0x12;
const RECORD: usize = 64;

const MOST: i64 = 9999;
const FEW: i64 = 99;

const RACES_1: [&str; 4] = ["Human", "Elf", "Dwarf", "Bobbit"];
const RACES_2: [&str; 4] = ["Human", "Elf", "Dwarf", "Hobbit"];
const CLASSES: [&str; 4] = ["Fighter", "Cleric", "Wizard", "Thief"];
const SEXES_1: [&str; 2] = ["Male", "Female"];
const STATS: [&str; 6] = ["Strength", "Agility", "Stamina", "Charisma", "Wisdom", "Intelligence"];

const GEMS_1: [&str; 4] = ["Red gem", "Green gem", "Blue gem", "White gem"];
const ARMOR_1: [&str; 5] = ["Leather Armour", "Chain Mail", "Plate Mail", "Vacuum Suit", "Reflect Suit"];
const WEAPONS_1: [&str; 15] = [
    "Dagger", "Mace", "Axe", "Rope & Spikes", "Sword", "Great Sword", "Bow & Arrows", "Amulet", "Wand", "Staff", "Triangle", "Pistol", "Light Sword",
    "Phazor", "Blaster",
];
const SPELLS_1: [&str; 10] = ["Open", "Unlock", "Magic Missile", "Steal", "Ladder Down", "Ladder Up", "Blink", "Create", "Destroy", "Kill"];
/// Where the counts of the bare hands and the like are: always `FF FF`.
const NOTHING_1: [usize; 4] = [0x54, 0x60, 0x80, 0x96];

const WEAPONS_2: [&str; 9] = ["Dagger", "Mace", "Axe", "Bow", "Sword", "Great Sword", "Light Sword", "Phaser", "Quicksword"];
const ARMOR_2: [&str; 6] = ["Cloth", "Leather", "Chain", "Plate", "Reflect", "Power"];
const SPELLS_2: [&str; 9] = ["Light", "Down Ladder", "Up Ladder", "Passwall", "Surface", "Prayer", "Magic Missile", "Blink", "Kill"];
const ITEMS_2: [&str; 16] = [
    "Ring", "Wand", "Staff", "Boots", "Cloak", "Helm", "Gem", "Ankh", "Red Gem", "Skull Key", "Green Gem", "Brass Button", "Blue Tassle", "Strange Coin",
    "Green Idol", "Tri-Lithium",
];

const ARMOR_3: [&str; 7] = ["Cloth", "Leather", "Chain", "Plate", "+2 Chain", "+2 Plate", "Exotic"];
const WEAPONS_3: [&str; 15] = [
    "Dagger", "Mace", "Sling", "Axe", "Bow", "Sword", "2-H Sword", "+2 Axe", "+2 Bow", "+2 Sword", "Gloves", "+4 Axe", "+4 Bow", "+4 Sword", "Exotic",
];
const RACES_3: [(&str, u8); 5] = [("Human", b'H'), ("Elf", b'E'), ("Dwarf", b'D'), ("Bobbit", b'B'), ("Fuzzy", b'F')];
const CLASSES_3: [(&str, u8); 11] = [
    ("Fighter", b'F'), ("Cleric", b'C'), ("Wizard", b'W'), ("Thief", b'T'), ("Paladin", b'P'), ("Barbarian", b'B'), ("Lark", b'L'), ("Illusionist", b'I'),
    ("Druid", b'D'), ("Alchemist", b'A'), ("Ranger", b'R'),
];
const SEXES_3: [(&str, u8); 3] = [("Male", b'M'), ("Female", b'F'), ("Other", b'O')];
const STATUS_3: [(&str, u8); 4] = [("Good", b'G'), ("Poisoned", b'P'), ("Dead", b'D'), ("Ashes", b'A')];

/// A name, filled up with zeros.
fn name(d: &[u8]) -> Option<String> {
    let text = d.split(|b| *b == 0).next()?;
    (!text.is_empty() && text.len() < d.len() && text.iter().all(|b| (0x20..0x7F).contains(b))).then(|| String::from_utf8_lossy(text).trim_end().to_string())
}

fn digits(d: &[u8]) -> bool {
    d.iter().all(|b| b >> 4 < 10 && b & 15 < 10)
}

fn letter(b: u8, of: &[(&str, u8)]) -> bool {
    of.iter().any(|(_, l)| *l == b)
}

fn first(d: &[u8]) -> bool {
    let short = |at: usize| u16::from_le_bytes([d[at], d[at + 1]]);
    d.len() == LEN_1 && name(&d[..16]).is_some() && NOTHING_1.iter().all(|at| short(*at) == 0xFFFF) && short(0x10) < 4 && short(0x12) < 4 && short(0x14) < 2
}

fn second(d: &[u8]) -> bool {
    d.len() == LEN_2 && name(&d[..16]).is_some() && matches!(d[0x10], b'M' | b'F') && d[0x11] < 4 && d[0x12] < 4 && digits(&d[0x15..0x24]) && d[0x100] == 0x1A
}

/// Where each character of the third game is, with a name of its own.
fn third(d: &[u8]) -> Option<Vec<(usize, String)>> {
    let start = match d.len() {
        ROSTER => 0,
        PARTY => PARTY_HEAD,
        _ => return None,
    };
    let mut out: Vec<(usize, String)> = Vec::new();
    for at in (start..d.len()).step_by(RECORD) {
        let r = &d[at..at + RECORD];
        if r[0] == 0 {
            continue;
        }
        let fits = letter(r[0x11], &STATUS_3) && letter(r[0x16], &RACES_3) && letter(r[0x17], &CLASSES_3) && letter(r[0x18], &SEXES_3) && digits(&r[0x12..0x16]) && digits(&r[0x1A..0x25]);
        let own = name(&r[..14]).filter(|_| fits)?;
        let same = out.iter().filter(|(_, n)| *n == own || n.starts_with(&format!("{own} ("))).count();
        out.push((at, if same > 0 { format!("{own} ({})", same + 1) } else { own }));
    }
    (!out.is_empty()).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    first(d) || second(d) || third(d).is_some()
}

fn counts(b: &mut Builder, group: &str, names: &[&str], at: usize, kind: Kind) {
    for (i, n) in names.iter().enumerate() {
        b.ranged(&[group, n], at + i * kind.size(), kind, 0, FEW);
    }
}

fn parse_first(d: &[u8]) -> TreeDoc {
    let mut b = Builder::new(d);
    b.info(&["Character", "Name"], name(d).unwrap_or_default());
    b.named(&["Character", "Race"], 0x10, Kind::U16, &RACES_1);
    b.named(&["Character", "Class"], 0x12, Kind::U16, &CLASSES);
    b.named(&["Character", "Sex"], 0x14, Kind::U16, &SEXES_1);
    for (n, at) in [("Hit points", 0x16), ("Coin", 0x24), ("Experience", 0x26), ("Food", 0x28)] {
        b.ranged(&["Character", n], at, Kind::U16, 0, MOST);
    }
    counts(&mut b, "Attributes", &STATS, 0x18, Kind::U16);
    counts(&mut b, "Gems", &GEMS_1, 0x4C, Kind::U16);
    counts(&mut b, "Armor", &ARMOR_1, 0x56, Kind::U16);
    counts(&mut b, "Weapons", &WEAPONS_1, 0x62, Kind::U16);
    counts(&mut b, "Spells", &SPELLS_1, 0x82, Kind::U16);
    b.finish(KIND_1, Checksum::None)
}

fn parse_second(d: &[u8]) -> TreeDoc {
    let mut b = Builder::new(d);
    // Four digits have the high two first in this game.
    b.big_endian = true;
    b.info(&["Character", "Name"], name(d).unwrap_or_default());
    b.pick(&["Character", "Sex"], 0x10, Kind::U8, &[("Male".into(), b'M'.into()), ("Female".into(), b'F'.into())]);
    b.named(&["Character", "Class"], 0x11, Kind::U8, &CLASSES);
    b.named(&["Character", "Race"], 0x12, Kind::U8, &RACES_2);
    for (n, at) in [("Hit points", 0x1B), ("Food", 0x1D), ("Experience", 0x20), ("Gold", 0x22)] {
        b.ranged(&["Character", n], at, Kind::Bcd16, 0, MOST);
    }
    counts(&mut b, "Attributes", &STATS, 0x15, Kind::Bcd8);
    counts(&mut b, "Supplies", &["Torches", "Keys", "Tools"], 0x2E, Kind::Bcd8);
    counts(&mut b, "Weapons", &WEAPONS_2, 0x41, Kind::Bcd8);
    counts(&mut b, "Armor", &ARMOR_2, 0x61, Kind::Bcd8);
    counts(&mut b, "Spells", &SPELLS_2, 0x81, Kind::Bcd8);
    counts(&mut b, "Items", &ITEMS_2, 0xA0, Kind::Bcd8);
    b.finish(KIND_2, Checksum::None)
}

fn parse_third(d: &[u8], people: &[(usize, String)]) -> TreeDoc {
    let mut b = Builder::new(d);
    let letters = |of: &[(&str, u8)]| of.iter().map(|(n, l)| (n.to_string(), u64::from(*l))).collect::<Vec<_>>();
    for (at, who) in people {
        for (n, at, of) in [("Class", 0x17, &CLASSES_3[..]), ("Race", 0x16, &RACES_3), ("Sex", 0x18, &SEXES_3), ("Status", 0x11, &STATUS_3)].map(|(n, o, of)| (n, at + o, of)) {
            b.pick(&["Characters", who, n], at, Kind::U8, &letters(of));
        }
        for (n, o) in [("Hit points", 0x1A), ("Max hit points", 0x1C), ("Experience", 0x1E)] {
            b.ranged(&["Characters", who, n], at + o, Kind::Bcd16, 0, MOST);
        }
        for (n, o) in [("Strength", 0x12), ("Dexterity", 0x13), ("Intelligence", 0x14), ("Wisdom", 0x15)] {
            b.ranged(&["Attributes", who, n], at + o, Kind::Bcd8, 0, FEW);
        }
        for (n, o) in [("Gold", 0x23), ("Food", 0x21)] {
            b.ranged(&["Supplies", who, n], at + o, Kind::Bcd16, 0, MOST);
        }
        for (n, o) in [("Torches", 0x0F), ("Gems", 0x25), ("Keys", 0x26), ("Powders", 0x27)] {
            b.ranged(&["Supplies", who, n], at + o, Kind::Bcd8, 0, FEW);
        }
        for (i, n) in ARMOR_3.iter().enumerate() {
            b.ranged(&["Armor", who, n], at + 0x29 + i, Kind::Bcd8, 0, FEW);
        }
        for (i, n) in WEAPONS_3.iter().enumerate() {
            b.ranged(&["Weapons", who, n], at + 0x31 + i, Kind::Bcd8, 0, FEW);
        }
    }
    b.finish(KIND_3, Checksum::None)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if first(d) {
        return Ok(parse_first(d));
    }
    if second(d) {
        return Ok(parse_second(d));
    }
    let people = third(d).ok_or(problem!(OtherFile, "This is not an Ultima save"))?;
    Ok(parse_third(d, &people))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(game: u8) -> Vec<u8> {
        let mut d = vec![0; [LEN_1, LEN_2, PARTY][usize::from(game) - 1]];
        match game {
            1 => {
                d[..4].copy_from_slice(b"ALDA");
                (d[0x10], d[0x24]) = (1, 100);
                for at in NOTHING_1 {
                    d[at..at + 2].fill(0xFF);
                }
            }
            2 => {
                d[..4].copy_from_slice(b"ALDA");
                (d[0x10], d[0x12]) = (b'M', 1);
                d[0x15..0x24].copy_from_slice(&[0x45, 0x20, 0x15, 0x10, 0x10, 0x15, 0x04, 0, 0x03, 0x99, 0x80, 0, 0, 0x04, 0]);
                (d[0x41], d[0x100]) = (3, 0x1A);
            }
            _ => {
                for i in 0..2 {
                    let at = PARTY_HEAD + i * RECORD;
                    d[at..at + 4].copy_from_slice(b"ALDA");
                    d[at + 0x11..at + 0x19].copy_from_slice(b"G\x20\x10\x05\x15HPM");
                    d[at + 0x1A..at + 0x25].copy_from_slice(&[0x50, 1, 0x50, 1, 0, 0, 0x80, 0x49, 0x01, 0x50, 0x01]);
                    d[at + 0x29] = 1;
                }
            }
        }
        d
    }

    #[test]
    fn money_and_things_change() {
        for (game, gold, was, bytes, at) in [(1, "/Character/Coin", 100, [0xD2, 0x04], 0x24), (2, "/Character/Gold", 400, [0x12, 0x34], 0x22), (3, "/Supplies/ALDA (2)/Gold", 150, [0x34, 0x12], PARTY_HEAD + RECORD + 0x23)] {
            let mut d = sample(game);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer(gold).unwrap(), was);
            assert!(doc.set(gold, 10_000.into()).is_err());
            doc.set(gold, 1234.into()).unwrap();
            d[at..at + 2].copy_from_slice(&bytes);
            assert_eq!(doc.to_bytes().unwrap(), d);
        }
    }

    #[test]
    fn names_and_digits_read() {
        let doc = parse(&sample(2)).unwrap();
        assert_eq!(doc.view.pointer("/Character/Race").unwrap(), "Elf");
        assert_eq!(doc.view.pointer("/Character/Food").unwrap(), 399);
        assert_eq!(doc.view.pointer("/Weapons/Dagger").unwrap(), 3);
        let doc = parse(&sample(3)).unwrap();
        assert_eq!(doc.view.pointer("/Characters/ALDA/Class").unwrap(), "Paladin");
        assert_eq!(doc.view.pointer("/Supplies/ALDA/Food").unwrap(), 149);
    }

    #[test]
    fn runs_of_edits_hold() {
        for game in 1..=3 {
            crate::edit_fuzz::edits_hold("sample", &sample(game), 30);
        }
    }
}
