//! Sierra's early adventures (King's Quest, King's Quest II), saved by the game itself as
//! `KQ1SG.1`: 31 bytes for the name of the save, then five blocks, each after its length. The
//! first holds the id of the game and its 256 variables, the third every item with the place it is
//! in and its name. The layout and the first variables are known from ScummVM (`engines/agi`,
//! GPL-3.0, see THIRD_PARTY_NOTICES.md).

use super::bytes::u16_at;
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Sierra AGI save";
const NAME: usize = 31;
const BLOCKS: usize = 5;
/// The id of the game, before the variables.
const ID: usize = 7;
const ROOM: usize = 0;
const SCORE: usize = 3;
const MAX_SCORE: usize = 7;
const CARRIED: u8 = 255;
/// The place, a number and two bytes for where the name is, of one item.
const ITEM: usize = 3;

fn blocks(d: &[u8]) -> Option<[&[u8]; BLOCKS]> {
    let mut out = [&d[..0]; BLOCKS];
    let mut rest = d.get(NAME..)?;
    for block in &mut out {
        let len = usize::from(u16_at(rest, 0)?);
        *block = rest.get(2..2 + len)?;
        rest = &rest[2 + len..];
    }
    rest.is_empty().then_some(out)
}

fn game(d: &[u8]) -> Option<&str> {
    let id = d.get(NAME + 2..NAME + 2 + ID)?;
    let len = id.iter().position(|&c| c == 0)?;
    let named = len >= 2 && id[..len].iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) && id[len..].iter().all(|&c| c == 0);
    named.then(|| std::str::from_utf8(&id[..len]).ok()).flatten()
}

pub fn looks(d: &[u8]) -> bool {
    game(d).is_some() && blocks(d).is_some_and(|b| b[0].len() > ID + 256)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let [state, objects, items, ..] = blocks(d).filter(|_| looks(d)).ok_or(problem!(OtherFile, "not a save of an early Sierra adventure"))?;
    let mut b = Builder::new(d);
    b.info(&["Game", "Id"], game(d).unwrap_or_default());
    let vars = NAME + 2 + ID;
    let most = u64::from(state[ID + MAX_SCORE]);
    if most > 0 {
        b.ranged(&["Game", "Score"], vars + SCORE, Kind::U8, 0, i64::from(state[ID + MAX_SCORE]));
        b.info(&["Game", "Highest score"], most);
    }
    b.info(&["Game", "Room"], state[ID + ROOM]);
    let table = NAME + 2 + state.len() + 2 + objects.len() + 2;
    let count = usize::from(u16_at(items, 0).unwrap_or(0)) / ITEM;
    for at in (0..count).map(|i| i * ITEM) {
        let name = u16_at(items, at).and_then(|n| items.get(usize::from(n)..)).and_then(|n| n[..n.len().min(40)].split(|&c| c == 0).next());
        let (Some(name), Some(&place)) = (name.and_then(|n| std::str::from_utf8(n).ok()), items.get(at + 2)) else { continue };
        // Unused places in the list are called "?" or "nothing".
        if name.len() < 2 || name.eq_ignore_ascii_case("nothing") || !name.bytes().all(|c| c == b' ' || c.is_ascii_graphic()) {
            continue;
        }
        let mut name = name.to_string();
        if let Some(first) = name.get(..1) {
            name = first.to_uppercase() + &name[1..];
        }
        let away = if place == CARRIED { 0 } else { place };
        let both = Choices::new(&[("Yes".to_string(), CARRIED.into()), ("No".to_string(), away.into())]);
        b.pick_from(&["Items", &name, "Carried"], table + at + 2, Kind::U8, &both);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut state = vec![0; 0x5E1];
        state[..3].copy_from_slice(b"KQ1");
        for (var, value) in [(ROOM, 52), (SCORE, 87), (MAX_SCORE, 158)] {
            state[ID + var] = value;
        }
        let items = [&[9, 0, 0, 11, 0, 255, 18, 0, 7][..], b"?\0dagger\0gold egg\0"].concat();
        let mut d = b"By the lake".to_vec();
        d.resize(NAME, 0);
        for block in [&state[..], &[0; 43], &items, &[1, 2], &[0; 8]] {
            d.extend((block.len() as u16).to_le_bytes());
            d.extend(block);
        }
        d
    }

    #[test]
    fn score_and_items_change_in_place() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Game"]["Id"], "KQ1");
        assert_eq!(doc.view["Game"]["Score"], 87);
        assert_eq!(doc.view["Items"].as_object().unwrap().len(), 2);
        assert!(doc.set("/Game/Score", 200.into()).is_err());
        doc.set("/Game/Score", 100.into()).unwrap();
        doc.set("/Items/Gold egg/Carried", "Yes".into()).unwrap();
        doc.set("/Items/Dagger/Carried", "No".into()).unwrap();
        let out = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out.view["Game"]["Score"], 100);
        assert_eq!((&out.view["Items"]["Gold egg"]["Carried"], &out.view["Items"]["Dagger"]["Carried"]), (&"Yes".into(), &"No".into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("KQ1SG.1", &sample(), 30);
    }
}
