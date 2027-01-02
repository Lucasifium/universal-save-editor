//! Imperialism II saves (`.imp`): a map, then a record for each great power. Places as described
//! by the imp project.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Imperialism II save";
const POWERS: [&str; 6] = ["France", "England", "Sweden", "Holland", "Portugal", "Spain"];
const GOODS: [&str; 23] = [
    "Wool", "Timber", "Tin", "Copper", "Iron ore", "Coal", "Cotton", "Sugar cane", "Tobacco", "Fur", "Horses", "Fabric", "Lumber", "Paper", "Bronze",
    "Cast iron", "Steel", "Refined sugar", "Cigars", "Hats", "Grain", "Fish", "Livestock",
];
/// From the end of a record's header to the treasury.
const MONEY: usize = 0x52;
/// Twelve numbers that stand once in each record, and how far behind them the warehouse is.
const MARK: [u32; 12] = [3, 12, 16, 11, 7, 2, 4, 0, 3, 5, 1, 6];
const WAREHOUSE: usize = 0x20C;

/// The game's buttons for research spending stop working above this.
const MONEY_MOST: i64 = 5_000_000;
const GOODS_MOST: i64 = 9999;

struct Power {
    name: &'static str,
    /// The player's own record has a space before the name.
    played: bool,
    money: usize,
    warehouse: usize,
}

/// Every record: the name twice, each with its length before it, the power's number and `FF FF`.
fn powers(d: &[u8]) -> Option<Vec<Power>> {
    let mut heads: Vec<(usize, usize, &'static str, bool)> = Vec::new();
    for (i, name) in POWERS.into_iter().enumerate() {
        for played in [true, false] {
            let own = if played { format!(" {name}") } else { name.to_string() };
            let mut head = Vec::new();
            for _ in 0..2 {
                head.push(own.len() as u8);
                head.extend(own.as_bytes());
            }
            head.extend([i as u8, 0, 0xFF, 0xFF]);
            let mut found = memchr::memmem::find_iter(d, &head);
            if let Some(at) = found.next() {
                if found.next().is_some() {
                    return None;
                }
                heads.push((at, at + head.len(), name, played));
            }
        }
    }
    heads.sort_unstable();
    let mark: Vec<u8> = MARK.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut out = Vec::new();
    for (i, &(_, body, name, played)) in heads.iter().enumerate() {
        let end = heads.get(i + 1).map_or(d.len(), |h| h.0);
        let mut found = memchr::memmem::find_iter(&d[body..end], &mark);
        let at = body + found.next()?;
        let warehouse = at + WAREHOUSE;
        if found.next().is_some() || at < body + MONEY + 4 || warehouse + 2 * GOODS.len() > end {
            return None;
        }
        out.push(Power { name, played, money: body + MONEY, warehouse });
    }
    (out.iter().filter(|p| p.played).count() == 1).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"IBMAa")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let powers = Some(d).filter(|d| looks(d)).and_then(powers).ok_or(problem!(OtherFile, "This is not an Imperialism II save"))?;
    let mut b = Builder::new(d);
    for p in &powers {
        let money = i64::from(i32::from_le_bytes(d[p.money..p.money + 4].try_into().expect("four bytes")));
        let path = if p.played { ["Nation", "Money"] } else { ["Rivals", p.name] };
        if p.played {
            b.info(&["Nation", "Name"], p.name);
        }
        b.ranged(&path, p.money, Kind::I32, money.min(0), MONEY_MOST.max(money));
        if p.played {
            b.big_endian = true;
            for (i, good) in GOODS.iter().enumerate() {
                b.ranged(&["Warehouse", good], p.warehouse + 2 * i, Kind::I16, 0, GOODS_MOST);
            }
            b.big_endian = false;
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"IBMAa".to_vec();
        d.resize(100, 0);
        for (name, number, money) in [("France", 0u8, 900i32), (" England", 1, 50_800)] {
            for _ in 0..2 {
                d.push(name.len() as u8);
                d.extend(name.as_bytes());
            }
            d.extend([number, 0, 0xFF, 0xFF]);
            let body = d.len();
            d.resize(body + MONEY, 0);
            d.extend(money.to_le_bytes());
            d.resize(body + 200, 0);
            d.extend(MARK.iter().flat_map(|v| v.to_le_bytes()));
            d.resize(body + 200 + WAREHOUSE, 0);
            d.extend((0..23u16).flat_map(|v| (v * 100).to_be_bytes()));
            d.extend([0; 40]);
        }
        d
    }

    #[test]
    fn money_and_goods_change() {
        let mut d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Nation/Name").unwrap(), "England");
        assert_eq!(doc.view.pointer("/Rivals/France").unwrap(), 900);
        assert_eq!(doc.view.pointer("/Warehouse/Livestock").unwrap(), 2200);
        assert!(doc.set("/Nation/Money", 5_000_001.into()).is_err());
        doc.set("/Nation/Money", 100_000.into()).unwrap();
        doc.set("/Warehouse/Wool", 300.into()).unwrap();
        let p = powers(&d).unwrap().pop().unwrap();
        d[p.money..p.money + 4].copy_from_slice(&100_000i32.to_le_bytes());
        d[p.warehouse..p.warehouse + 2].copy_from_slice(&300u16.to_be_bytes());
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
