//! Lionheart: Legacy of the Crusader characters (`Characters/<name>.RPG`): plain text packed with
//! zlib behind nine bytes: a 1, the packed size and the unpacked size. An attribute or a skill is
//! written with its lowest and highest value next to it.

use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;
use std::io::{Read, Write};
use std::ops::Range;

pub const KIND: &str = "Lionheart character";
const HEAD: usize = 9;
const BIGGEST: usize = 16 << 20;
const START: &[u8] = b"CSavedCharacter\r\n{";
const MOST_POINTS: i64 = 9_999;

const ATTRIBUTES: [(&str, &str); 7] = [("Strength", "ST"), ("Perception", "PE"), ("Endurance", "EN"), ("Charisma", "CH"), ("Intelligence", "IN"), ("Agility", "AG"), ("Luck", "LK")];
/// The part of the screen, and the game's name for the branch.
const BRANCHES: [(&str, &str); 5] =
    [("Fighting", "Fighting"), ("Thieving", "Thieving"), ("Divine magic", "Magic Divine"), ("Thought magic", "Magic Thought"), ("Tribal magic", "Magic Tribal")];

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if d.first() != Some(&1) || u32_at(d, 1)?.checked_add(HEAD) != Some(d.len()) {
        return None;
    }
    let size = u32_at(d, 5).filter(|n| *n <= BIGGEST)?;
    let mut out = vec![];
    flate2::read::ZlibDecoder::new(&d[HEAD..]).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size && out.starts_with(START)).then_some(out)
}

fn pack(_: &[u8], text: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(vec![1, 0, 0, 0, 0, 0, 0, 0, 0], flate2::Compression::default());
    let _ = z.write_all(text);
    let mut out = z.finish().unwrap_or_default();
    let packed = (out.len() - HEAD) as u32;
    out[1..5].copy_from_slice(&packed.to_le_bytes());
    out[5..HEAD].copy_from_slice(&(text.len() as u32).to_le_bytes());
    out
}

pub fn looks(d: &[u8]) -> bool {
    unpack(d).is_some()
}

/// `value,lowest,highest`: where the value stands, and the two limits.
fn limited(d: &[u8], at: Range<usize>) -> Option<(Range<usize>, i64, i64)> {
    let line = std::str::from_utf8(&d[at.clone()]).ok()?;
    let mut parts = line.split(',');
    let value = parts.next()?;
    let (low, high) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    parts.next().is_none().then_some((at.start..at.start + value.len(), low, high))
}

/// Skill names read from the save, listed so the translation catalogs track them.
#[allow(dead_code)]
fn skill_texts() -> [&'static str; 7] {
    use crate::i18n::tr;
    [tr("One-handed melee"), tr("Two-handed melee"), tr("Find traps and secret doors"), tr("Lockpick and disarm traps"), tr("Divine Favor"), tr("Smite"), tr("Wounding")]
}

/// "OneHandedMelee" in words.
fn words(name: &str) -> String {
    // The four the game writes differently on its character sheet.
    for (id, shown) in [("OneHandedMelee", "One-handed melee"), ("TwoHandedMelee", "Two-handed melee"), ("Find Traps Secret Doors", "Find traps and secret doors"), ("Lockpick Disarm Traps", "Lockpick and disarm traps")] {
        if name == id {
            return shown.into();
        }
    }
    let mut out = String::new();
    for c in name.chars() {
        let inside = out.ends_with(|c: char| c.is_ascii_lowercase());
        if c.is_ascii_uppercase() && inside {
            out.push('-');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let text = unpack(d).ok_or("This is not a Lionheart character.")?;
    let line = |name: &str| between(&text, 0, &format!("\t{name}="), b'\n');
    let mut t = TextValues::new(&text);
    t.inside(d, pack);
    for (label, name) in [("Name", "User Assigned Name"), ("Race", "Race"), ("Spirit", "Spirit")] {
        if let Some(at) = line(name) {
            // The game writes names in the code page of the player's Windows.
            let value = super::bethesda_legacy_text(&text[at]);
            t.show(&["Character", label], value.rsplit('/').next().unwrap_or_default());
        }
    }
    for (label, name, most) in [("Level", "Character Level", 0), ("Experience", "Experience Points", i64::from(i32::MAX)), ("Unspent skill points", "Skill Points", MOST_POINTS)] {
        match line(name) {
            Some(at) if most == 0 => t.show(&["Character", label], String::from_utf8_lossy(&text[at]).parse::<i64>().unwrap_or_default()),
            at => t.whole(&["Character", label], at, 0, most),
        }
    }
    for (label, short) in ATTRIBUTES {
        if let Some((at, low, high)) = line(&format!("Character Attributes/({short}) {label}")).and_then(|at| limited(&text, at)) {
            t.whole(&["Attributes", label], Some(at), low, high);
        }
    }
    // The skills stand in one block, each spell of a branch one step further down.
    let block = memchr::memmem::find(&text, b"\tSkill Values=Array").unwrap_or(text.len());
    let end = memchr::memchr(b'}', &text[block..]).map_or(text.len(), |n| block + n);
    let mut at = block;
    while let Some(found) = between(&text[..end], at, "\tSkills/", b'\n') {
        at = found.end;
        let Some(equals) = memchr::memchr(b'=', &text[found.clone()]) else { continue };
        let name = String::from_utf8_lossy(&text[found.start..found.start + equals]).into_owned();
        let Some((label, skill)) = BRANCHES.iter().find_map(|(label, id)| Some((*label, name.strip_prefix(id)?.strip_prefix('/')?))) else { continue };
        if skill.contains('/') {
            continue;
        }
        if let Some((at, low, high)) = limited(&text, found.start + equals + 1..found.end) {
            t.whole(&["Skills", label, &words(skill)], Some(at), low, high);
        }
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "CSavedCharacter\r\n{\r\n\tCharacter Profile=CAICharacterProfile\r\n\t{\r\n\t\t\tSpirit=Spirits/Demonic\r\n\t\tUser Assigned Name=Rowan\r\n\t\t\
        Experience Points=85219\r\n\t\tCharacter Level=13\r\n\t\tSkill Points=0\r\n\t\tCharacterAttribute Values=Array\r\n\t\t{\r\n\t\t\tCharacter Attributes/(AG) Agility=4,3,10\r\n\t\t}\r\n\t\t\
        Skill Values=Array\r\n\t\t{\r\n\t\t\tSkills/Fight=450,-5700,5700\r\n\t\t\tSkills/Fighting/OneHandedMelee=137,-300,300\r\n\t\t\tSkills/Magic Thought/Fire=65,-300,300\r\n\t\t\t\
        Skills/Magic Thought/Offensive/Fireball=0,-300,300\r\n\t\t}\r\n\t}\r\n}\r\n";

    #[test]
    fn skills_keep_the_limits_the_game_wrote() {
        let d = pack(&[], TEXT.as_bytes());
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Character"]["Spirit"], "Demonic");
        assert_eq!(t.view["Skills"]["Thought magic"], serde_json::json!({ "Fire": 65 }));
        t.set("/Attributes/Agility", 10.into()).unwrap();
        assert!(t.set("/Attributes/Agility", 11.into()).is_err());
        t.set("/Skills/Fighting/One-handed melee", 300.into()).unwrap();
        t.set("/Character/Unspent skill points", 40.into()).unwrap();
        let want = TEXT.replace("=4,3", "=10,3").replace("=137,", "=300,").replace("Skill Points=0", "Skill Points=40");
        assert_eq!(unpack(&t.to_bytes().unwrap()).unwrap(), want.as_bytes());
    }
}
