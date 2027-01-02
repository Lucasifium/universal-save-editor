//! Duke Nukem Forever `last.dcp`: what Duke takes along to the next level, as text in 16-bit
//! characters. Each object is a line with its class and name, then its values in braces. The game
//! writes the file in text mode, which puts a `0D` byte in front of every `0A` byte. Copies from
//! Steam's cloud folder don't have those.

use super::text_values::{between, TextValues};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

const KIND: &str = "Duke Nukem Forever save";

/// Ammunition by the name of its object, and the most the game lets Duke carry.
const AMMO: [(&str, &str, i64); 16] = [
    ("PistolAmmo", tx("Pistol ammo"), 64),
    ("ShotgunAmmo", tx("Shotgun shells"), 28),
    ("MachineGunAmmo", tx("Ripper ammo"), 200),
    ("RPGAmmo", tx("Rockets"), 5),
    ("DevastatorAmmo", tx("Devastator rockets"), 69),
    ("RailgunAmmo", tx("Railgun ammo"), 12),
    ("ShrinkRayAmmo", tx("Shrink ray ammo"), 9),
    ("FreezeRayAmmo", tx("Freeze ray ammo"), 200),
    ("ATLaserAmmo", tx("AT laser ammo"), 60),
    ("ATCaptainLaserAmmo", tx("AT captain laser ammo"), 80),
    ("EnforcerGunAmmo", tx("Enforcer gun ammo"), 15),
    ("PipeBombAmmo", tx("Pipe bombs"), 4),
    ("TripMineAmmo", tx("Trip mines"), 4),
    ("SteroidsAmmo", tx("Steroids"), 1),
    ("FortyOunceBeerAmmo", tx("Beer"), 1),
    ("HolodukeAmmo", tx("Holoduke"), 1),
];

fn swap(d: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(d.len() + d.len() / 16);
    let mut at = 0;
    while at < d.len() {
        if d[at..].starts_with(from) {
            out.extend(to);
            at += from.len();
        } else {
            out.push(d[at]);
            at += 1;
        }
    }
    out
}

/// The text in single bytes. `None` when it isn't plain text or wouldn't come back the same.
fn plain(d: &[u8]) -> Option<Vec<u8>> {
    let wide = swap(d, b"\r\n", b"\n");
    let text: Vec<u8> = wide.chunks(2).map(|c| (c.len() == 2 && c[1] == 0 && c[0] < 0x80).then(|| c[0])).collect::<Option<_>>()?;
    (packed(d, &text) == d).then_some(text)
}

/// The text the way `file` has it.
fn packed(file: &[u8], text: &[u8]) -> Vec<u8> {
    let wide: Vec<u8> = text.iter().flat_map(|c| [*c, 0]).collect();
    let text_mode = file.windows(2).any(|w| w == b"\r\n");
    if text_mode {
        swap(&wide, b"\n", b"\r\n")
    } else {
        wide
    }
}

/// The values of every object with its class.
fn objects(text: &[u8]) -> Vec<(&str, Range<usize>)> {
    let mut found = vec![];
    let mut at = 0;
    while let Some(line) = between(text, at, "Class=", b'\n') {
        let class = std::str::from_utf8(&text[line.clone()]).unwrap_or("").split(' ').next().unwrap_or("");
        let end = text[line.end..].windows(3).position(|w| w == b"\n}\r").map_or(text.len(), |n| line.end + n + 1);
        found.push((class.rsplit('.').next().unwrap_or(class), line.end..end));
        at = end;
    }
    found
}

fn value(text: &[u8], object: &Range<usize>, name: &str) -> Option<Range<usize>> {
    between(&text[..object.end], object.start, &format!("\n{name}="), b'\n')
}

pub fn looks(d: &[u8]) -> bool {
    let start = b"C\0l\0a\0s\0s\0=\0";
    d.starts_with(start) && d.windows(20).take(120).any(|w| w == b"D\0u\0k\0e\0P\0l\0a\0y\0e\0r\0")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let text = plain(d).ok_or(problem!(Encoding, "This Duke Nukem Forever save has text the editor can't read"))?;
    let mut t = TextValues::new(&text);
    let objects = objects(&text);
    let duke = objects.iter().find(|o| o.0.starts_with("DukePlayer")).ok_or(problem!(Missing, "Duke isn't in this save"))?;
    let number = |at: Range<usize>| std::str::from_utf8(&text[at]).ok()?.trim().parse::<f64>().ok();
    let cap = value(&text, &duke.1, "HealthCap").and_then(number).ok_or("This save doesn't say how much ego Duke has.")?;
    t.padded(&["Player", tx("Ego")], value(&text, &duke.1, "Health"), 1, cap as i64, 6);
    t.show(&["Player", tx("Highest ego")], cap as i64);
    for (class, name, most) in AMMO {
        if let Some((_, object)) = objects.iter().find(|o| o.0 == class) {
            t.padded(&["Ammo", name], value(&text, object, "Charge"), 0, most, 6);
        }
    }
    t.inside(d, packed);
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "Class=dnGame.DukePlayer Name=DukePlayer___1\r\n{\r\nBladderLevel=10\r\nHealth=30.000000\r\nHealthCap=45.000000\r\n}\r\n\
        Class=dnGame.MachineGun Name=MachineGun___7\r\n{\r\nAmmo=MachineGunAmmo___7\r\nCharge=199.000000\r\n}\r\n\
        Class=dnGame.MachineGunAmmo Name=MachineGunAmmo___7\r\n{\r\nCharge=50.000000\r\nHealth=1.000000\r\n}\r\n\
        Class=dnGame.RailgunAmmo Name=RailgunAmmo___7\r\n{\r\nHealth=1.000000\r\n}\r\n\
        Class=dnGame.RPGAmmo Name=RPGAmmo___7\r\n{\r\nCharge=5.000000\r\n}\r\n\0";

    fn sample(text_mode: bool) -> Vec<u8> {
        packed(if text_mode { b"\r\n" } else { b"" }, TEXT.as_bytes())
    }

    #[test]
    fn ego_and_ammo_change_in_both_kinds_of_file() {
        for d in [sample(true), sample(false)] {
            let mut doc = reader::fmt::parse_binary(&d).unwrap();
            assert_eq!(doc.kind_name, KIND);
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Ammo"], serde_json::json!({ "Ripper ammo": 50, "Rockets": 5 }));
            doc.set("/Player/Ego", 45.into()).unwrap();
            doc.set("/Ammo/Ripper ammo", 200.into()).unwrap();
            assert!(doc.set("/Ammo/Rockets", 6.into()).is_err());
            let want = TEXT.replace("=30.", "=45.").replace("Charge=50.", "Charge=200.");
            assert_eq!(doc.to_bytes().unwrap(), packed(&d, want.as_bytes()));
        }
        assert_ne!(sample(true), sample(false));
    }

    #[test]
    fn other_text_is_left_alone() {
        assert!(!looks(b"") && !looks(TEXT.as_bytes()));
        let mut d = sample(true);
        d.push(0);
        assert!(looks(&d) && parse(&d).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("last.dcp", &sample(true), 20);
    }
}
