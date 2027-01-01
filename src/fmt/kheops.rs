//! Saves of Kheops Studio's adventure games (ECHO: Secrets of the Lost Cavern, Cleopatra: Riddle
//! of the Tomb, Nostradamus: The Last Prophecy, Dracula 3: The Path of the Dragon, Return to
//! Mysterious Island, Voyage, The Secrets of Da Vinci, Destination: Treasure Island). A picture of
//! the scene is followed by the variables of the game's scripts, each with its name: numbers,
//! texts and tables. The names are the game's own, in French.

use super::bytes::{f32_at, size_at};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

const MAGIC: &[u8] = b"SAV\x01";
/// The first variable, always there.
const FIRST: &[u8] = b"\x02\x08\0\0\0CurDecor";

struct Game {
    kind: &'static str,
    /// A variable only this game has.
    sign: &'static str,
    /// Values shown at the top: name in the view, variable, highest value.
    top: &'static [(&'static str, &'static str, i64)],
}

const GAMES: [Game; 8] = [
    Game { kind: "ECHO save", sign: "nNiveauTorcheM", top: &[("Moves", "nDeplacements", 99_999)] },
    Game { kind: "Cleopatra save", sign: "aPapyrusCount", top: &[("Papyri", "aPapyrusCount", 0)] },
    // The game's list of 80 bonuses adds up to 370 points.
    Game { kind: "Nostradamus save", sign: "nTiroirBureauNostradamus", top: &[("Bonus points", "nBonus", 370)] },
    Game { kind: "Dracula 3 save", sign: "DocumentCounter", top: &[("Documents", "DocumentCounter", 0), ("DiceGamesWon", "JeuxBohemienne_nJeuDeDesPartiesGagnees", 99)] },
    Game { kind: "Return to Mysterious Island save", sign: "nVieMina", top: &[("Health", "nVieMina", 40), ("Jep's health", "nVieJep", 40), ("Bonus points", "nBonus", 0)] },
    Game { kind: "Voyage save", sign: "bArgentLunaireDevoile", top: &[("Money", "nArgent", OPEN)] },
    Game { kind: "The Secrets of Da Vinci save", sign: "nPiecesDonneesASaturninC", top: &[("Bonus points", "nBonus", 0)] },
    Game { kind: "Destination: Treasure Island save", sign: "nJoursComptes", top: &[("Days counted", "nJoursComptes", 0)] },
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && memchr::memmem::find(d, FIRST).is_some()
}

fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let end = (at + 4).checked_add(size_at(d, at)?)?;
    Some((std::str::from_utf8(d.get(at + 4..end)?).ok()?, end))
}

/// Where a value of a table ends.
fn past(d: &[u8], at: usize, depth: u32) -> Option<usize> {
    match d.get(at)? {
        b's' => (at + 5).checked_add(size_at(d, at + 1)?),
        b'n' => Some(at + 5),
        b'b' => Some(at + 2),
        b't' if depth < 32 => past_table(d, at + 1, depth + 1),
        _ => None,
    }
}

fn past_table(d: &[u8], at: usize, depth: u32) -> Option<usize> {
    let count = f32_at(d, at + 1).filter(|_| d.get(at) == Some(&b'n'))?;
    let mut at = at + 5;
    for _ in 0..(count as usize).checked_mul(2)? {
        at = past(d, at, depth)?;
    }
    Some(at)
}

/// The numbers among the variables, and where each one is.
fn numbers(d: &[u8]) -> Option<Vec<(&str, usize)>> {
    let mut at = memchr::memmem::find(d, FIRST)?;
    let mut out = vec![];
    loop {
        at = match d.get(at)? {
            1 => {
                let (name, end) = text(d, at + 1)?;
                out.push((name, end));
                end + 4
            }
            2 => (text(d, at + 1)?.1 + 4).checked_add(size_at(d, text(d, at + 1)?.1)?)?,
            5 => past_table(d, past(d, at + 1, 0)?, 0)?,
            _ => return Some(out),
        };
    }
}

/// Flags start with a small letter for their kind: a yes or no, a state, a number.
fn is_story(name: &str) -> bool {
    let mut c = name.chars();
    matches!(c.next(), Some('b' | 'e' | 'n')) && c.next().is_some_and(|c| c.is_ascii_uppercase()) && !name.contains("Musi")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let numbers = numbers(d).filter(|_| looks(d)).ok_or(problem!(Missing, "the variables were not found in this save"))?;
    let find = |name: &str| numbers.iter().find(|n| n.0 == name).map(|n| n.1);
    let game = GAMES.iter().find(|g| find(g.sign).is_some()).ok_or(problem!(Layout, "this game is not known"))?;
    let mut b = Builder::new(d);
    for &(shown, name, most) in game.top {
        let Some(at) = find(name) else { continue };
        if most == 0 {
            b.info(&[shown], f32_at(d, at).unwrap_or(0.0) as i64);
        } else {
            b.ranged(&[shown], at, Kind::F32Int, 0, most);
        }
    }
    for &(name, at) in &numbers {
        let now = f32_at(d, at).unwrap_or(f32::NAN);
        if is_story(name) && now.fract() == 0.0 && now.abs() <= 1000.0 && !game.top.iter().any(|t| t.1 == name) {
            let now = now as i64;
            b.ranged(&["Story", name, "Value"], at, Kind::F32Int, now.min(0), now.max(99));
        }
    }
    Ok(b.finish(game.kind, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let string = |s: &str| [&(s.len() as u32).to_le_bytes()[..], s.as_bytes()].concat();
        let number = |name: &str, v: f32| [vec![1], string(name), v.to_le_bytes().to_vec()].concat();
        let mut d = [MAGIC, &1u32.to_le_bytes(), &string("Player"), &string("01/02/2006"), &[9; 50]].concat();
        d.extend([vec![2], string("CurDecor"), string("5M")].concat());
        d.extend(number("nDeplacements", 210.0));
        d.extend([&[5, b's'][..], &string("ePuzzle"), b"n", &1f32.to_le_bytes(), b"n", &1f32.to_le_bytes(), b"b\x01"].concat());
        d.extend(number("nNiveauTorcheM", 3.0));
        d.extend(number("eBaiesGenevrier", 2.0));
        d.extend(number("CurViewFOV", 1.25));
        d.extend([7, 0, 0, 0, 0]);
        d
    }

    #[test]
    fn story_changes() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, "ECHO save");
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Moves"], 210);
        assert!(doc.view["Story"].get("CurViewFOV").is_none());
        doc.set("/Story/eBaiesGenevrier/Value", 1.into()).unwrap();
        doc.set("/Moves", 12.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
