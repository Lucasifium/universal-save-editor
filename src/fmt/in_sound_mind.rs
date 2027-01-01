//! In Sound Mind: `|4|` and a JSON text. Unity writes each table as a row of names beside a row of
//! values, and the values are texts that hold such tables again. Only numbers are
//! changed, which read the same however deep the text around them is packed.

use super::text_values::TextValues;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "In Sound Mind save";

const START: &[u8] = b"{\"m_keys\":[\"_Flags\",\"_Strings\",\"_States\",\"_Inventory\"]";
const MOST: i64 = i32::MAX as i64;

/// Numbers by the name the game gives them, and how they are shown.
const PILLS: &[(&str, &str)] = &[("StatsHealth", "Health pills"), ("StatsStamina", "Stamina pills"), ("StatsSpeed", "Speed pills"), ("StatsStealth", "Stealth pills")];
const AMMO: &[(&str, &str, &str)] = &[
    ("Flashlight", "Amount", "Flashlight charge"),
    ("Pistol", "InClip", "Loaded pistol rounds"),
    ("Pistol", "Amount", "Pistol rounds"),
    ("Shotgun", "InClip", "Loaded shotgun shells"),
    ("Shotgun", "Amount", "Shotgun shells"),
    ("FlareGun", "InClip", "Loaded flares"),
    ("FlareGun", "Amount", "Flares"),
];

/// JSON taken out of its quotes, with the place in the file of every byte.
struct Json {
    text: Vec<u8>,
    at: Vec<usize>,
}

impl Json {
    /// Where a value that starts at `from` ends.
    fn end(&self, from: usize) -> Option<usize> {
        let (mut deep, mut quoted, mut at) = (0usize, false, from);
        loop {
            match *self.text.get(at)? {
                b'\\' if quoted => at += 1,
                b'"' => {
                    quoted = !quoted;
                    if !quoted && deep == 0 {
                        return Some(at + 1);
                    }
                }
                _ if quoted => {}
                b'{' | b'[' => deep += 1,
                b'}' | b']' | b',' if deep == 0 => return Some(at),
                b'}' | b']' => {
                    deep -= 1;
                    if deep == 0 {
                        return Some(at + 1);
                    }
                }
                _ => {}
            }
            at += 1;
        }
    }

    /// The entries of the list or object at `from`: a name, empty in a list, and the value.
    fn entries(&self, from: usize) -> Vec<(&str, Range<usize>)> {
        let mut out = vec![];
        let named = self.text.get(from) == Some(&b'{');
        let mut at = from + 1;
        while let Some(mut end) = self.end(at).filter(|end| *end > at) {
            let mut name = "";
            if named {
                name = self.text.get(at + 1..end - 1).and_then(|name| std::str::from_utf8(name).ok()).unwrap_or("");
                at = end + 1;
                let Some(value) = self.end(at) else { break };
                end = value;
            }
            out.push((name, at..end));
            if self.text.get(end) != Some(&b',') {
                break;
            }
            at = end + 1;
        }
        out
    }

    fn entry(&self, from: usize, name: &str) -> Option<Range<usize>> {
        self.entries(from).into_iter().find(|e| e.0 == name).map(|e| e.1)
    }

    /// A row of names and the row of values beside it.
    fn table(&self) -> Vec<(&str, Range<usize>)> {
        let rows = |name| Some(self.entries(self.entry(0, name)?.start));
        let (Some(keys), Some(values)) = (rows("m_keys"), rows("m_values")) else { return vec![] };
        keys.into_iter().map(|(_, k)| std::str::from_utf8(&self.text[k]).unwrap_or("").trim_matches('"')).zip(values.into_iter().map(|v| v.1)).collect()
    }

    /// The JSON in the quoted text at `at`.
    fn inner(&self, at: Range<usize>) -> Json {
        let mut inner = Json { text: vec![], at: vec![] };
        let mut from = at.start + 1;
        while from + 1 < at.end {
            let escaped = self.text[from] == b'\\';
            from += usize::from(escaped);
            inner.text.push(match self.text[from] {
                b'n' | b'r' | b't' if escaped => b' ',
                c => c,
            });
            inner.at.push(self.at[from]);
            from += 1;
        }
        inner
    }

    /// The place in the file of a number, in quotes or not.
    fn place(&self, at: Range<usize>) -> Option<Range<usize>> {
        let quote = usize::from(self.text.get(at.start) == Some(&b'"'));
        let at = at.start + quote..at.end - quote;
        (!at.is_empty()).then(|| self.at[at.start]..self.at[at.end - 1] + 1)
    }
}

/// The JSON starts behind the version, `|4|`.
fn start(d: &[u8]) -> Option<usize> {
    let at = 2 + memchr::memchr(b'|', d.strip_prefix(b"|")?.get(..8)?)?;
    d[at..].starts_with(START).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    start(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let from = start(d).ok_or(problem!(OtherFile, "Not an In Sound Mind save"))?;
    let whole = Json { text: d[from..].to_vec(), at: (from..d.len()).collect() };
    let parts = whole.table();
    let part = |name| parts.iter().find(|p| p.0 == name).map(|p| whole.inner(p.1.clone()));
    let (Some(flags), Some(strings), Some(items)) = (part("_Flags"), part("_Strings"), part("_Inventory")) else { return Err(problem!(CutOff).into()) };
    let mut t = TextValues::new(d);
    if let Some((_, at)) = strings.table().into_iter().find(|v| v.0 == "PlayerHealth") {
        t.whole(&["Desmond", "Health"], strings.place(at), 1, MOST);
    }
    let table = flags.table();
    for (id, shown) in PILLS {
        if let Some((_, at)) = table.iter().find(|v| v.0 == *id) {
            t.whole(&["Desmond", shown], flags.place(at.clone()), 0, MOST);
        }
    }
    if let Some(gear) = items.entry(0, "EquippableItem") {
        for (id, field, shown) in AMMO {
            if let Some(at) = items.entry(gear.start, id).and_then(|at| items.entry(at.start, field)) {
                t.whole(&["Gear", shown], items.place(at), 0, MOST);
            }
        }
    }
    Ok(t.finish(KIND).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn table(rows: &[(&str, serde_json::Value)]) -> String {
        json!({"m_keys": rows.iter().map(|r| r.0).collect::<Vec<_>>(), "m_values": rows.iter().map(|r| r.1.clone()).collect::<Vec<_>>()}).to_string()
    }

    #[test]
    fn numbers_change_however_deep_they_are() {
        let flags = table(&[("has-pistol", json!(1)), ("StatsSpeed", json!(1)), ("StatsStamina", json!(4))]);
        let strings = table(&[("Aim, \"left\"", json!("[1,2]")), ("PlayerHealth", json!("68"))]);
        let items = json!({
            "EquippableItem": {"Pistol": {"Amount": 18, "InClip": 8}, "FlareGun": {"Amount": 2, "InClip": 0}}
        });
        let file = |f: String, s: String, i: String| format!("|4|{}", table(&[("_Flags", f.into()), ("_Strings", s.into()), ("_States", "{}".into()), ("_Inventory", i.into())])).into_bytes();
        let d = file(flags.clone(), strings.clone(), items.to_string());
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Desmond"], json!({"Health": 68, "Stamina pills": 4, "Speed pills": 1}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Desmond/Health", json!(100)).unwrap();
        t.set("/Desmond/Speed pills", json!(12)).unwrap();
        t.set("/Gear/Pistol rounds", json!(9)).unwrap();
        let mut now = items;
        now["EquippableItem"]["Pistol"]["Amount"] = json!(9);
        let after = file(flags.replacen("1,4", "12,4", 1), strings.replace("68", "100"), now.to_string());
        assert_eq!(String::from_utf8(t.to_bytes().unwrap()), String::from_utf8(after));
        assert!(parse(&d[..d.len() / 2]).is_err());
    }
}
