//! Spaceforce: Rogue Universe profiles (`<name>.profile`): plain text in the Windows code page of
//! the player's language, one `name: value` on each line.

use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;

pub const KIND: &str = "Spaceforce: Rogue Universe profile";

const SHOWN: [(&str, &str); 2] = [("Experience", "experience"), ("Quests completed", "questsolved")];

pub fn looks(d: &[u8]) -> bool {
    let head = &d[..d.len().min(600)];
    head.starts_with(b"   {") && ["\n   CreatedOn: ", "\n   shipname: ", "\n   megajumptime: "].iter().all(|k| memchr::memmem::find(head, k.as_bytes()).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Spaceforce profile").into());
    }
    let mut t = TextValues::new(d);
    t.decimal(&["Pilot", "Money"], between(d, 0, "\n   money: ", b'\n'), 0.0, 9_999_999.0, 6);
    for (shown, name) in SHOWN {
        let value = between(d, 0, &format!("\n   {name}: "), b'\n').and_then(|r| std::str::from_utf8(&d[r]).ok()?.trim().parse::<f64>().ok());
        if let Some(n) = value {
            t.show(&["Pilot", shown], n as i64);
        }
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &[u8] = b"   {\r\n   CreatedOn: 12.42.16  8.9.2015\r\n   name: Pilot\r\n   shipname: \xcf\xc5\r\n   gametype: 1\r\n   money: 29857.449219\r\n   experience: 126894.000000\r\n   megajumptime: 27.3\r\n   questsolved: 116\r\n   }\r\n";

    #[test]
    fn money_keeps_the_line_ending() {
        let mut doc = parse(SAVE).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAVE);
        assert_eq!(doc.view.pointer("/Pilot/Quests completed").unwrap(), 116);
        doc.set("/Pilot/Money", crate::tree::num(500000.0)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(memchr::memmem::find(&out, b"money: 500000.000000\r\n   experience").is_some());
    }
}
