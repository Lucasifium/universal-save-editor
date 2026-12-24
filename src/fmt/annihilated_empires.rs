//! Heroes of Annihilated Empires (`SinglePlayerData.xml`): the heroes at the start of every
//! campaign mission. It is XML, except that item names end in a control character and are not UTF-8.

use super::xml;
use crate::tree::TreeDoc;

const START: &[u8] = b"<cvi_PlayerData>";
/// A mission can start with one hero or several, and a campaign can have one mission so far.
const LISTS: &[&str] = &["SinglePlayerData_HeroInfo", "SinglePlayerData_HeroesInfoList"];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(START)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    // Names can be in the alphabet of the game's language, which isn't written down anywhere.
    let known = std::str::from_utf8(d).is_ok();
    let plain = |c: &u8| match c {
        c if c.is_ascii_control() && !c.is_ascii_whitespace() => b' ',
        c if !known && !c.is_ascii() => b'?',
        c => *c,
    };
    let text = String::from_utf8(d.iter().map(plain).collect()).map_err(|e| e.to_string())?;
    Ok(xml::parse_with(&text, d, LISTS)?.with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SAVE: &str = "<cvi_PlayerData>\n <Aka>\n  <Mission>\n   <SinglePlayerData_HeroInfo>\n    <Money>258</Money>\n    <Hint>Speed potion\x1F</Hint>\n   </SinglePlayerData_HeroInfo>\n  </Mission>\n </Aka>\n</cvi_PlayerData>\n";

    #[test]
    fn changes_gold_and_keeps_the_rest() {
        let mut doc = parse(SAVE.as_bytes()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAVE.as_bytes());
        crate::edit_fuzz::edits_hold("sample", SAVE.as_bytes(), 30);
        doc.set("/cvi_PlayerData/Aka/Mission/SinglePlayerData_HeroInfo/0/Money", json!(9000)).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAVE.replace("258", "9000").as_bytes());
    }

    #[test]
    fn keeps_names_in_other_alphabets() {
        let mut d = SAVE.as_bytes().to_vec();
        let at = SAVE.find("Speed").unwrap();
        d[at] = 0xF8;
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/cvi_PlayerData/Aka/Mission/SinglePlayerData_HeroInfo/0/Money", json!(1)).unwrap();
        assert!(doc.to_bytes().unwrap().contains(&0xF8));
        assert!(doc.set("/cvi_PlayerData/Aka/Mission/SinglePlayerData_HeroInfo/0/Hint", json!("Mana potion")).is_err());
    }

    #[test]
    fn leaves_damaged_files_alone() {
        for n in 0..SAVE.len() - 1 {
            assert!(parse(&SAVE.as_bytes()[..n]).is_err(), "{n}");
        }
    }
}
