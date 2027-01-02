//! Krater saves (`dummy_backend`): Lua tables written as tokens, with every value in front of its
//! name: 0 starts a table, 1 ends one, 2 is a decimal, 3 a text and 4 a yes or no. No checksum.

use super::bytes::{size_at, u32_at};
use super::fields::{unique, Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Krater save";

enum Token<'a> {
    /// The start or end of a table.
    Table,
    Number(usize),
    Text(&'a str),
    Flag,
}

fn tokens(d: &[u8]) -> Option<Vec<Token<'_>>> {
    let (mut at, mut out) = (0, vec![]);
    while at + 4 <= d.len() {
        let (token, next) = match u32_at(d, at)? {
            0 | 1 => (Token::Table, at + 4),
            2 => (Token::Number(at + 4), at + 8),
            3 => {
                let end = at + 8 + size_at(d, at + 4).filter(|&n| n < 0x1000)?;
                (Token::Text(std::str::from_utf8(d.get(at + 8..end)?).ok()?), end.next_multiple_of(4))
            }
            4 => (Token::Flag, at + 8),
            _ => return None,
        };
        out.push(token);
        at = next;
    }
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    (0x100..0x40_0000).contains(&d.len()) && d[..8] == [0; 8] && super::find_bytes(d, b"\x06\0\0\0roster").is_some() && tokens(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Krater save").into());
    }
    let tokens = tokens(d).ok_or(problem!(OtherFile, "Not a Krater save"))?;
    let mut b = Builder::new(d);
    let mut seen = Vec::new();
    // Experience waiting for the name that follows it, then the names in order for the second copy.
    let (mut waiting, mut names, mut roster_done) = (None, Vec::new(), false);
    let mut copies = 0;
    for pair in tokens.windows(2) {
        match pair {
            [Token::Number(at), Token::Text("money")] => {
                b.ranged(&["Party", "Money"], *at, Kind::F32Int, 0, 9_999_999);
            }
            [Token::Number(at), Token::Text("experience")] if !roster_done => waiting = Some(*at),
            [Token::Text(name), Token::Text("name")] => {
                if let Some(at) = waiting.take() {
                    let name = unique(&mut seen, name.trim());
                    b.ranged(&["Characters", &name, "Experience"], at, Kind::F32Int, 0, OPEN);
                    names.push((name, at));
                }
            }
            [_, Token::Text("roster")] => roster_done = true,
            [Token::Number(at), Token::Text("experience")] => {
                if let Some((name, _)) = names.get(copies).filter(|(_, first)| u32_at(d, *first) == u32_at(d, *at)) {
                    b.mirror(&["Characters", name, "Experience"], *at);
                }
                copies += 1;
            }
            _ => {}
        }
    }
    if b.is_empty() {
        return Err(problem!(NoPlayer, "No money and no characters in this save").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(d: &mut Vec<u8>, s: &str) {
        d.extend(3u32.to_le_bytes());
        d.extend((s.len() as u32).to_le_bytes());
        d.extend(s.as_bytes());
        d.resize(d.len().next_multiple_of(4), 0);
    }

    fn number(d: &mut Vec<u8>, v: f32, name: &str) {
        d.extend(2u32.to_le_bytes());
        d.extend(v.to_le_bytes());
        text(d, name);
    }

    fn word(d: &mut Vec<u8>, v: u32) {
        d.extend(v.to_le_bytes());
    }

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 8];
        let people = [("James", 850.0), ("Kjell ", 400.0)];
        for (name, xp) in people {
            word(&mut d, 0);
            number(&mut d, xp, "experience");
            text(&mut d, name);
            text(&mut d, "name");
            word(&mut d, 1);
        }
        text(&mut d, "roster");
        number(&mut d, 5000.0, "money");
        for (_, xp) in people {
            word(&mut d, 0);
            number(&mut d, xp, "experience");
            word(&mut d, 1);
        }
        text(&mut d, "rankings");
        d.extend([4, 0, 0, 0, 1, 0, 0, 0]);
        text(&mut d, "done");
        d.extend([1, 0, 0, 0, 0, 0]);
        d
    }

    #[test]
    fn money_and_experience_open() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view, json!({"Characters": {"James": {"Experience": 850}, "Kjell": {"Experience": 400}}, "Party": {"Money": 5000}}));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Characters/James/Experience", json!(3)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.windows(4).filter(|w| **w == 3f32.to_le_bytes()).count(), 2);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(&vec![0; 0x200]));
        assert!(!looks(&vec![0xFF; 0x200]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("dummy_backend", &sample(), 20);
    }
}
