//! Airline Tycoon First Class saves (`Game<number>.dat`): the four airlines and their money. The
//! file starts with the name the player gave the save and the kind of game with its date.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Airline Tycoon First Class save";
const MOST_MONEY: i64 = 999_999_999;

struct Airline {
    name: String,
    computer: bool,
    money: usize,
}

/// The airlines in the order of their numbers: the name, a code of two letters, whether the
/// computer plays it, its number and its money.
fn airlines(d: &[u8]) -> Option<Vec<Airline>> {
    let mut out: Vec<Airline> = Vec::new();
    for at in memchr::memmem::find_iter(d, &[3, 0, 0, 0]) {
        let Some(&[a, b, 0, computer @ 0..=1, number]) = d.get(at + 4..at + 9) else { continue };
        if usize::from(number) != out.len() || !a.is_ascii_uppercase() || !b.is_ascii_alphanumeric() || at < 8 || d[at - 1] != 0 {
            continue;
        }
        let Some(from) = (2..=40).find(|n| at >= n + 4 && le32(d, at - n - 4) as usize == *n) else { continue };
        let name = &d[at - from..at - 1];
        if name.iter().any(u8::is_ascii_control) || d.len() < at + 17 {
            continue;
        }
        out.push(Airline { name: name.iter().map(|b| char::from(*b)).collect(), computer: computer == 1, money: at + 9 });
        if out.len() == 4 {
            return Some(out);
        }
    }
    None
}

fn titled(d: &[u8]) -> Option<()> {
    let mut w = Walk::new(d);
    let n = w.u32().filter(|n| (2..256).contains(n))?;
    w.take(n as usize)?.ends_with(&[0]).then_some(())?;
    (w.u32()? == 1 && w.u32()? == 101 && w.u32()? < 256).then_some(())
}

pub fn looks(d: &[u8]) -> bool {
    (100_000..8 << 20).contains(&d.len()) && titled(d).is_some() && airlines(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    for (i, a) in airlines(d).ok_or(ODD)?.into_iter().enumerate() {
        let row = (i + 1).to_string();
        b.info(&["Airlines", &row, tx("Name")], a.name);
        b.ranged(&["Airlines", &row, tx("Money")], a.money, Kind::I32, 0, MOST_MONEY);
        b.info(&["Airlines", &row, tx("Player")], if a.computer { tx("Computer") } else { tx("You") });
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![12, 0, 0, 0];
        d.extend(b"BLUE LAG\xFCN!\0");
        d.extend([1, 0, 0, 0, 101, 0, 0, 0, 11, 0, 0, 0]);
        d.extend(b"Free game:\0");
        d.resize(100_000, 0);
        for (i, (name, code)) in [("Sunshine Airways", b"SA"), ("Falcon Lines", b"FL"), ("Phoenix Travel", b"PT"), ("Honey Airlines", b"HA")].into_iter().enumerate() {
            d.extend((name.len() as u32 + 1).to_le_bytes());
            d.extend(name.bytes());
            d.extend([0, 3, 0, 0, 0]);
            d.extend(code);
            d.extend([0, u8::from(i > 0), i as u8]);
            d.extend(2_500_000i32.to_le_bytes());
            d.extend([20, 0, 0, 0]);
            d.extend([0; 40]);
        }
        d
    }

    #[test]
    fn money_of_each_airline() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Airlines"]["3"], serde_json::json!({"Name": "Phoenix Travel", "Money": 2_500_000, "Player": "Computer"}));
        doc.set("/Airlines/1/Money", MOST_MONEY.into()).unwrap();
        assert!(doc.set("/Airlines/1/Money", (MOST_MONEY + 1).into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view["Airlines"]["1"]["Money"], MOST_MONEY);
        assert!(!looks(&vec![0; d.len()]) && !looks(&d[..99_000]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Game0.dat", &sample(), 30);
    }
}
