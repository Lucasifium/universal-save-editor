//! Miasmata saves (`saves.dat`): one table of named values with the settings and three saves. A
//! value is a letter for its type and its bytes: `T` a table (name, value, ... and an empty name
//! at the end), `s` a text, `f` a number with decimals, `i` a whole number, `.` nothing, `F`, `I`,
//! `S` and `M` lists (a count first) of decimals, whole numbers, texts and values, `R` bytes.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Miasmata save";
const DEEPEST: usize = 32;
const CARRIED: [(&str, &str, i64); 10] = [
    ("special_drink_canteen", tx("Canteen"), 5),
    ("MEDS_1_BasicMedicine", tx("Basic Medicine"), 1),
    ("MEDS_2_ExtraStrengthMedicine", tx("Extra Strength Medicine"), 1),
    ("MEDS_3_MentalStimulant", tx("Mental Stimulant"), 1),
    ("MEDS_4_AdrenalineStimulant", tx("Adrenaline Stimulant"), 1),
    ("MEDS_6_clarityTonic", tx("Clarity Tonic"), 1),
    ("MEDS_7_herculeanTonic", tx("Herculean Tonic"), 1),
    ("MEDS_14_AgentX", tx("Agent X"), 1),
    ("MEDS_15_AgentY", tx("Agent Y"), 1),
    ("MEDS_16_AgentZ", tx("Agent Z"), 1),
];

#[derive(Clone)]
enum Value<'a> {
    Table(Vec<(&'a [u8], Value<'a>)>),
    List(Vec<Value<'a>>),
    Text(&'a [u8]),
    /// Where the number is.
    Decimal(usize),
    Whole(usize),
    Other,
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let part = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(part)
    }

    fn text(&mut self) -> Option<&'a [u8]> {
        let n = memchr::memchr(0, self.d.get(self.at..)?)?;
        let text = self.take(n)?;
        self.at += 1;
        Some(text)
    }

    /// The length of a list whose items take at least `least` bytes each.
    fn length(&mut self, least: usize) -> Option<usize> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().ok()?) as usize;
        (n.checked_mul(least)? <= self.d.len() - self.at).then_some(n)
    }

    fn value(&mut self, deep: usize) -> Option<Value<'a>> {
        if deep > DEEPEST {
            return None;
        }
        Some(match self.take(1)?[0] {
            b'T' => {
                let mut table = vec![];
                loop {
                    let name = self.text()?;
                    if name.is_empty() {
                        break Value::Table(table);
                    }
                    table.push((name, self.value(deep + 1)?));
                }
            }
            b's' => Value::Text(self.text()?),
            b'f' => {
                self.take(4)?;
                Value::Decimal(self.at - 4)
            }
            b'i' => {
                self.take(4)?;
                Value::Whole(self.at - 4)
            }
            b'.' => Value::Other,
            b'F' | b'I' => {
                let n = self.length(4)?;
                self.take(4 * n)?;
                Value::Other
            }
            b'R' => {
                let n = self.length(1)?;
                self.take(n)?;
                Value::Other
            }
            b'S' => {
                for _ in 0..self.length(1)? {
                    self.text()?;
                }
                Value::Other
            }
            b'M' => {
                let n = self.length(1)?;
                Value::List((0..n).map(|_| self.value(deep + 1)).collect::<Option<_>>()?)
            }
            _ => return None,
        })
    }
}

impl<'a> Value<'a> {
    fn get(&self, path: &[&str]) -> Option<&Value<'a>> {
        path.iter().try_fold(self, |v, name| match v {
            Value::Table(t) => t.iter().find(|(n, _)| *n == name.as_bytes()).map(|(_, v)| v),
            _ => None,
        })
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"Tsave0\0T")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    const UNKNOWN: &str = "This Miasmata save is laid out in a way this editor does not know.";
    let mut r = Reader { d, at: 0 };
    let all = r.value(0).filter(|_| r.at == d.len()).ok_or(UNKNOWN)?;
    let mut b = Builder::new(d);
    let mut any = false;
    for slot in 0..3 {
        let Some(save) = all.get(&[&format!("save{slot}")]).filter(|s| s.get(&["player"]).is_some()) else { continue };
        any = true;
        let slot = format!("Slot {}", slot + 1);
        if let Some(Value::Text(t)) = save.get(&["text_description"]) {
            b.info(&["Saves", &slot, "Saved at"], String::from_utf8_lossy(t).into_owned());
        }
        if let Some(Value::Whole(at)) = save.get(&["weather", "day"]) {
            b.ranged(&["Saves", &slot, "Day"], *at, Kind::I32, 1, OPEN);
        }
        for (label, name) in [("Thirst", "thirst"), ("Sickness", "sickness"), ("Tiredness", "tiredness")] {
            // The game spells it this way.
            if let Some(Value::Decimal(at)) = save.get(&["player", "condition", "sicknness", name]) {
                b.ranged(&["Saves", &slot, label], *at, Kind::F32, 0, 1);
            }
        }
        if let Some(Value::Table(t)) = save.get(&["player", "journal", "inventory"]) {
            for (_, carried) in t {
                let Value::List(pair) = carried else { continue };
                let [Value::Text(name), Value::Whole(at)] = pair[..] else { continue };
                if let Some((_, label, most)) = CARRIED.iter().find(|(n, ..)| n.as_bytes() == name) {
                    b.ranged(&["Saves", &slot, label], at, Kind::I32, 0, *most);
                }
            }
        }
    }
    if !any {
        return Err(problem!(Nothing, "There is no saved game in this file").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"Tsave0\0Tstate\0Turns\0.lit\0S\x02\0\0\0a\0bc\0\0weather\0Ttime\0f\0\0\x58\x41day\0i\x19\0\0\0\0text_description\0sDay 25, 1pm\0player\0T".to_vec();
        d.extend(b"MAP\0R\x03\0\0\0\x01\0\x02look\0F\x01\0\0\0\0\0\x80\x3f");
        d.extend(b"journal\0Tinventory\0T_5\0M\x02\0\0\0sMEDS_6_clarityTonic\0i\0\0\0\0_6\0M\x02\0\0\0sspecial_drink_canteen\0i\x02\0\0\0\0\0");
        d.extend(b"condition\0Tsicknness\0Tthirst\0f\0\0\0\x3fsickness\0f\0\0\0\0tiredness\0f\0\0\0\0\0\0");
        d.extend(b"\0\0save1\0Ttext_description\0.\0\0");
        d
    }

    #[test]
    fn needs_and_medicine_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Saves"].as_object().unwrap().len(), 1);
        assert_eq!(doc.view.pointer("/Saves/Slot 1/Thirst").unwrap(), 0.5);
        assert!(doc.set("/Saves/Slot 1/Canteen", 6.into()).is_err());
        doc.set("/Saves/Slot 1/Canteen", 5.into()).unwrap();
        doc.set("/Saves/Slot 1/Clarity Tonic", 1.into()).unwrap();
        doc.set("/Saves/Slot 1/Thirst", 0.0.into()).unwrap();
        let new = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((new.view.pointer("/Saves/Slot 1/Canteen").unwrap(), new.view.pointer("/Saves/Slot 1/Thirst").unwrap()), (&5.into(), &0.0.into()));
        assert!(parse(&d[..d.len() - 1]).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("saves.dat", &sample(), 30);
    }
}
