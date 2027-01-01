//! Codename: Iceman (`ICEMANSG.000` and on), which saves its whole memory like King's Quest IV.
//! Everything that can be carried is an object of the class the game calls `InvI`.

use super::bytes::size16_at;
use super::sierra_sci0::{globals, memory, name, story, Names, HEAD_OF_OBJECT, OBJECT};
use crate::tree::TreeDoc;

pub const KIND: &str = "Codename: Iceman save";
const GAME: Names = Names { base: 0x1580, player: "ego", game: "iceMan" };
const VERSION: &[u8] = b"1.033\n";
/// Where an object keeps the address of its class.
const CLASS: usize = 2;

pub fn looks(d: &[u8]) -> bool {
    d.get(4..).is_some_and(|d| d.starts_with(VERSION)) && memory(d).is_some_and(|(m, _)| globals(&m, &GAME).is_some() && item_class(&m).is_some())
}

fn item_class(m: &[u8]) -> Option<usize> {
    memchr::memmem::find_iter(m, &OBJECT.to_le_bytes()).map(|at| at + HEAD_OF_OBJECT).find(|at| name(m, GAME.base, *at) == Some("InvI")).map(|at| at + GAME.base)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let class = memory(d).and_then(|(m, _)| item_class(&m)).ok_or(problem!(OtherFile, "not a Codename: Iceman save"))?;
    story(d, &GAME, KIND, |m, item| size16_at(m, item + CLASS) == Some(class))
}

#[cfg(test)]
mod tests {
    use super::super::sierra_sci0::tests::build;
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = build(&GAME, 0x400, &[(11, 27), (15, 61), (16, 300)]);
        let (mut m, at) = memory(&d).unwrap();
        // The test save's third object becomes the class, the fourth a thing of that class.
        let class = 0xC0 + HEAD_OF_OBJECT;
        m[0x240..0x24A].copy_from_slice(b"InvI\0\0\0\0\0\0");
        let thing = 0x100 + HEAD_OF_OBJECT;
        m[thing + CLASS..thing + CLASS + 2].copy_from_slice(&((class + GAME.base) as u16).to_le_bytes());
        m[thing + 12..thing + 14].copy_from_slice(&((0x40 + HEAD_OF_OBJECT + GAME.base) as u16).to_le_bytes());
        d = super::super::sierra_sci0::put(&d, &m);
        d.splice(4..14, VERSION.iter().copied());
        assert!(at > 0 && memory(&d).is_some());
        d
    }

    #[test]
    fn score_and_carried_things() {
        let d = sample();
        assert!(looks(&d) && !super::super::sierra_sci0::looks(&d) && !looks(&d[..100]));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Game"]["Score"], &doc.view["Items"]), (&61.into(), &serde_json::json!({ "Lute": { "Carried": "Yes" } })));
        doc.set("/Game/Score", 300.into()).unwrap();
        doc.set("/Items/Lute/Carried", "No".into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("ICEMANSG.000", &sample(), 30);
    }
}
