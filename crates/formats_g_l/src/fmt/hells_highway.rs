//! Brothers in Arms: Hell's Highway checkpoints: three numbers, the checkpoint and level names,
//! the weapons carried with their rounds, then the objects changed in the level. Numbers are big
//! endian and every text has its length in front, counting the zero that ends it.

use super::fields::{unique, Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Brothers in Arms: Hell's Highway checkpoint";

/// The weapon's class, what the screen calls it and how many rounds a magazine takes.
const WEAPONS: &[(&str, &str, i64)] = &[
    ("us_m1_carbine", "M1 Carbine", 15),
    ("us_colt1911", "M1911", 7),
    ("us_bar_m1918a2", "BAR", 20),
    ("us_1928_tommy", "Thompson M1928", 50),
    ("us_thompson", "Thompson M1A1", 30),
    ("us_m1_rifle", "M1 Garand", 8),
    ("us_m3grease", "M3 Grease Gun", 30),
    ("de_mp40", "MP 40", 32),
    ("de_k98", "Karabiner 98k", 5),
    ("de_mg42", "MG 42", 100),
    ("de_g43", "Gewehr 43", 10),
    ("de_stg44", "StG 44", 30),
];

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn number(&mut self) -> Option<u32> {
        let bytes = self.d.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(u32::from_be_bytes(bytes.try_into().ok()?))
    }

    fn text(&mut self) -> Option<&'a str> {
        let n = self.number().filter(|&n| n < 0x200)? as usize;
        let text = self.d.get(self.at..self.at + n)?;
        self.at += n;
        match text.split_last() {
            None => Some(""),
            Some((0, text)) => std::str::from_utf8(text).ok(),
            Some(_) => None,
        }
    }
}

struct Checkpoint<'a> {
    name: &'a str,
    /// Each thing carried: its class and where its rounds are.
    carried: Vec<(&'a str, usize)>,
}

fn read(d: &[u8]) -> Option<Checkpoint<'_>> {
    let mut r = Reader { d, at: 0 };
    if (r.number()?, r.number()?) != (4, 3) {
        return None;
    }
    r.number()?;
    let name = r.text()?;
    if !r.text()?.starts_with("p_") {
        return None;
    }
    r.text()?;
    r.text()?;
    let mut carried = vec![];
    for _ in 0..r.number().filter(|&n| n < 64)? {
        let class = r.text()?;
        r.text()?;
        carried.push((class, r.at));
        r.number()?;
        r.number()?;
    }
    for _ in 0..r.number().filter(|&n| n < 0x1000)? {
        r.text()?;
    }
    (r.at == d.len() && !name.is_empty()).then_some(Checkpoint { name, carried })
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&[0, 0, 0, 4, 0, 0, 0, 3]) && read(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let save = read(d).ok_or(problem!(OtherFile, "Not a Hell's Highway checkpoint"))?;
    let mut b = Builder::new(d);
    b.big_endian = true;
    b.info(&["Game", tx("Checkpoint")], save.name);
    let mut names = vec![];
    for (class, at) in save.carried {
        let class = class.rsplit('.').next().unwrap_or(class).to_ascii_lowercase();
        let Some((_, name, magazine)) = WEAPONS.iter().find(|w| class.starts_with(w.0)) else { continue };
        let name = unique(&mut names, name);
        b.open(&["Weapons", &name, tx("Spare rounds")], at, Kind::U32);
        b.ranged(&["Weapons", &name, tx("Rounds loaded")], at + 4, Kind::U32, 0, *magazine);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![];
        let number = |d: &mut Vec<u8>, n: u32| d.extend(n.to_be_bytes());
        let text = |d: &mut Vec<u8>, s: &str| {
            d.extend((s.len() as u32 + 1).to_be_bytes());
            d.extend(s.as_bytes());
            d.push(0);
        };
        for n in [4, 3, 3] {
            number(&mut d, n);
        }
        for s in ["CP01_BoF.s1", "p_BoF", "p_BoF", "p_BoF.TheWorld:PersistentLevel.SumacPlayerStart_1"] {
            text(&mut d, s);
        }
        number(&mut d, 3);
        for (class, mesh, spare, loaded) in [("d_weapons.US.US_M1_Carbine", "WM_US_M12", 224, 15), ("d_items.US_Grenade", "", 0, 0), ("d_weapons.US.US_Colt1911_DP", "WM_us_m1911", 147, 7)] {
            text(&mut d, class);
            if mesh.is_empty() {
                number(&mut d, 0);
            } else {
                text(&mut d, mesh);
            }
            number(&mut d, spare);
            number(&mut d, loaded);
        }
        number(&mut d, 1);
        text(&mut d, "10_c_BoF.TheWorld:PersistentLevel.DestructibleObject_6");
        d
    }

    #[test]
    fn rounds_change() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view, json!({"Game": {"Checkpoint": "CP01_BoF.s1"}, "Weapons": {"M1 Carbine": {"Spare rounds": 224, "Rounds loaded": 15}, "M1911": {"Spare rounds": 147, "Rounds loaded": 7}}}));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Weapons/M1911/Spare rounds", json!(999)).unwrap();
        let again = reader::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample();
        d.push(0);
        assert!(!looks(&d));
        assert!(!looks(&[0, 0, 0, 4, 0, 0, 0, 3]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("CP01_BoF.s1", &sample(), 30);
    }
}
