//! Mercenaries 2: World in Flames saves (`.profile`, 13,404 bytes).
//!
//! CRC-32 (BZIP2 style) of the rest, 4, the size without the first eight bytes, 3, 0, the time
//! played, the money, the fuel, then texts for the menu. From 1,120 the packed and the unpacked
//! size (big-endian) and a zlib stream of a Lua table, one value to a line. What follows the
//! stream is left over from older saves.

use super::spans::{self, u32_at, Kind, Span};
use crate::tree::TreeDoc;
use flate2::bufread::ZlibDecoder;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use super::zlib::zlib;

pub const KIND: &str = "Mercenaries 2 save";

pub const SIZE: usize = 13_404;
const SIZES: usize = 1120;
const PACKED: usize = SIZES + 8;
/// Where the two values shown in the menu are, and where the table has them.
const MENU: [(usize, &str); 2] = [(24, "/tPmcData/nCash"), (28, "/tPmcData/nFuel")];
/// The stockpile's money, shown only for a save without `nCash`.
const STOCK_MONEY: &str = "/tPmcInteriorData/tStockpileQty/money";
/// More airstrikes of a kind than anyone could use.
const MOST_STRIKES: f64 = 9999.0;
/// Above this the money no longer fits the menu's number.
const MOST: f64 = 1_000_000_000.0;

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() != SIZE || u32_at(d, 4)? != 4 || u32_at(d, 8)? as usize != SIZE - 4 || u32_at(d, 0)? != super::crc32_bzip2(&d[4..]) {
        return None;
    }
    let size = |at: usize| Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize);
    let (packed, size) = (size(SIZES)?, size(SIZES + 4)?);
    let mut text = vec![];
    ZlibDecoder::new(d.get(PACKED..PACKED.checked_add(packed)?)?).take(1 << 24).read_to_end(&mut text).ok()?;
    (text.len() == size && text.starts_with(b"{\n")).then_some(text)
}

pub fn pack(old: &[u8], text: &[u8]) -> Result<Vec<u8>, String> {
    let z = zlib(text, 9);
    let mut out = old.to_vec();
    out.get_mut(PACKED..PACKED + z.len()).ok_or("The save is too big")?.copy_from_slice(&z);
    out[SIZES..SIZES + 4].copy_from_slice(&(z.len() as u32).to_be_bytes());
    out[SIZES + 4..PACKED].copy_from_slice(&(text.len() as u32).to_be_bytes());
    if let (Some(was), Some(now)) = (open(old).and_then(|t| parse(&t)), parse(text)) {
        for (at, path) in MENU {
            let value = |t: &TreeDoc| {
                let shown = t.view.pointer(path).or_else(|| if path == MENU[0].1 { t.view.pointer(STOCK_MONEY) } else { None });
                shown.and_then(Value::as_f64)
            };
            if let Some(n) = value(&now).filter(|n| value(&was) != Some(*n)) {
                out[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
            }
        }
    }
    let crc = super::crc32_bzip2(&out[4..]);
    out[..4].copy_from_slice(&crc.to_le_bytes());
    Ok(out)
}

/// `["name"]` or `[1.000000]` without the brackets.
fn name(s: &str) -> Option<String> {
    let s = s.strip_prefix('[')?.strip_suffix(']')?;
    match s.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        Some(s) => Some(s.to_string()),
        None => Some(s.parse::<f64>().ok()?.to_string()),
    }
}

/// The number of each airstrike is in two tables. Where both agree they are shown once and
/// changed together. The money is the company's `nCash` beside the fuel, which the menu's number
/// follows; the stockpile keeps a figure of its own, changed with it where the two agree and left
/// alone where they differ.
fn join(all: &mut Map<String, Value>, found: &mut Vec<(String, Span)>) {
    let places: HashMap<&str, usize> = found.iter().enumerate().map(|(i, (p, _))| (p.as_str(), i)).collect();
    let mut pairs = vec![];
    let Some(strikes) = all.get("tPmcInteriorData").and_then(|v| v.get("tStockpileQty")).and_then(Value::as_object) else { return };
    for (name, n) in strikes {
        let stock = format!("/tPmcData/tStockpile/{name}/nAmt");
        let first = places.get(format!("/tPmcInteriorData/tStockpileQty/{name}").as_str());
        let second = places.get(stock.as_str());
        if let (Some(first), Some(second)) = (first, second) {
            if all["tPmcData"]["tStockpile"][name]["nAmt"] == *n {
                pairs.push((*first, *second, name.clone()));
            }
        }
    }
    let cash = places.get(MENU[0].1).copied();
    let money = places.get(STOCK_MONEY).copied();
    let same = strikes.get("money") == all.get("tPmcData").and_then(|p| p.get("nCash"));
    let mut gone = HashSet::new();
    for (first, second, name) in pairs {
        // Left in the view, the copy would still show the old number after an edit.
        if let Some(stock) = all["tPmcData"]["tStockpile"][&name].as_object_mut() {
            stock.shift_remove("nAmt");
        }
        let copy = found[second].1.at.clone();
        found[first].1.at.extend(copy);
        gone.insert(second);
    }
    if let (Some(cash), Some(money)) = (cash, money) {
        if same {
            let copy = found[money].1.at.clone();
            found[cash].1.at.extend(copy);
        }
        if let Some(stock) = all["tPmcInteriorData"]["tStockpileQty"].as_object_mut() {
            stock.shift_remove("money");
        }
        gone.insert(money);
    }
    let mut i = 0;
    found.retain(|_| {
        i += 1;
        !gone.contains(&(i - 1))
    });
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(b"{\n[") {
        return None;
    }
    let (mut open, mut found): (Vec<(String, Map<String, Value>)>, _) = (vec![(String::new(), Map::new())], vec![]);
    let mut at = 2;
    for line in d[2..].split_inclusive(|b| *b == b'\n') {
        let start = at;
        at += line.len();
        let line = std::str::from_utf8(line).ok()?.trim_end_matches('\n');
        if open.is_empty() {
            return None;
        }
        if line == "}" || line == "}," {
            let (key, mut group) = open.pop()?;
            match open.last_mut() {
                Some(o) => {
                    o.1.insert(key, group.into());
                }
                None => {
                    // The end of the outermost table is the end of the text.
                    if !group.get("tPmcInteriorData").is_some_and(Value::is_object) {
                        return None;
                    }
                    join(&mut group, &mut found);
                    return (at == d.len()).then(|| spans::finish(d, group.into(), found, KIND));
                }
            }
            continue;
        }
        let (key, rest) = line.split_once("] = ")?;
        let key = name(&format!("{key}]")).filter(|k| k.len() <= 256)?;
        let from = start + (line.len() - rest.len());
        if rest == "{" {
            if open.len() > 16 {
                return None;
            }
            open.push((key, Map::new()));
            continue;
        }
        let value = rest.strip_suffix(',').unwrap_or(rest);
        let kind = if matches!(value, "true" | "false") { Kind::Truth } else { Kind::Six(-MOST, MOST) };
        let (outer, group) = open.last_mut()?;
        let strike = key == "nAmt" || outer == "tStockpileQty";
        if group.contains_key(&key) {
            return None;
        }
        match spans::read(value.as_bytes(), kind) {
            Some(v) => {
                // Neither goes below nothing, and the menu's copy could not hold it.
                let kind = match key.as_str() {
                    "money" | "nCash" | "nFuel" => Kind::Six(0.0, MOST),
                    _ if strike => Kind::Six(0.0, v.as_f64().map_or(MOST_STRIKES, |n| n.max(MOST_STRIKES))),
                    _ => kind,
                };
                group.insert(key.clone(), v);
                let path = open.iter().skip(1).map(|(k, _)| k).chain([&key]);
                let path = path.map(|k| format!("/{}", k.replace('~', "~0").replace('/', "~1"))).collect();
                found.push((path, Span { at: vec![from..from + value.len()], lengths: vec![], kind }));
            }
            None => {
                group.insert(key, value.trim_matches('"').into());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TEXT: &[u8] = b"{\n[\"tPmcInteriorData\"] = {\n[\"bUnlocked\"] = true,\n[\"tStockpileQty\"] = {\n[\"money\"] = 979196800.000000,\n[\"moab\"] = 2.000000,\n},\n},\n[\"tPmcData\"] = {\n[\"nFuel\"] = 6100.000000,\n[\"tStockpile\"] = {\n[\"oc\"] = {\n[\"nAmt\"] = 9.000000,\n},\n[\"moab\"] = {\n[\"nAmt\"] = 2.000000,\n},\n},\n},\n[\"list\"] = {\n[1.000000] = Sys.StringToGuid( '0x0013E2B5' ),\n[2.000000] = 12.500000,\n},\n[\"last\"] = {\n},\n}\n";

    fn save() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        for (at, n) in [(4, 4u32), (8, 13_400), (12, 3), (24, 1_000_000_000), (28, 6100)] {
            d[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        d[SIZE - 40..].fill(7);
        pack(&d, TEXT).unwrap()
    }

    #[test]
    fn opens_and_edits() {
        let d = save();
        assert_eq!(open(&d).unwrap(), TEXT);
        assert_eq!(pack(&d, TEXT).unwrap(), d);
        let mut t = parse(TEXT).unwrap();
        assert_eq!(t.view["list"], json!({"1": "Sys.StringToGuid( '0x0013E2B5' )", "2": 12.5}));
        assert_eq!(t.view["tPmcData"]["tStockpile"]["oc"]["nAmt"], json!(9));
        t.set(MENU[1].1, json!(500)).unwrap();
        assert!(t.set(STOCK_MONEY, json!(2_000_000_000u32)).is_err());
        let text = t.to_bytes().unwrap();
        assert_eq!(text, String::from_utf8(TEXT.to_vec()).unwrap().replace("6100.0", "500.0").into_bytes());
        let new = pack(&d, &text).unwrap();
        assert_eq!(open(&new).unwrap(), text);
        assert_eq!((u32_at(&new, 24), u32_at(&new, 28)), (Some(1_000_000_000), Some(500)), "only what changed");
        assert_eq!(new[SIZE - 40..], [7; 40]);
    }

    #[test]
    fn airstrikes_are_changed_in_both_tables() {
        let mut t = parse(TEXT).unwrap();
        assert!(t.view_and_editable().1.get("/tPmcData/tStockpile/moab/nAmt").is_none());
        t.set("/tPmcInteriorData/tStockpileQty/moab", json!(7)).unwrap();
        let again = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, t.view, "reads back as it was edited");
        assert_eq!(again.view["tPmcInteriorData"]["tStockpileQty"]["moab"], json!(7));
        let text = String::from_utf8(t.to_bytes().unwrap()).unwrap();
        assert_eq!(text.matches("7.000000").count(), 2);
        assert!(t.set("/tPmcInteriorData/tStockpileQty/moab", json!(-1)).is_err());
    }

    #[test]
    fn money_is_the_cash_and_the_stockpile_follows_where_they_agree() {
        let text = String::from_utf8(TEXT.to_vec()).unwrap().replace("[\"nFuel\"]", "[\"nCash\"] = 979196800.000000,\n[\"nFuel\"]");
        let mut t = parse(text.as_bytes()).unwrap();
        assert!(t.view_and_editable().1.get(STOCK_MONEY).is_none());
        t.set(MENU[0].1, json!(5000)).unwrap();
        let out = String::from_utf8(t.to_bytes().unwrap()).unwrap();
        assert!(out.contains("[\"money\"] = 5000.000000,") && out.contains("[\"nCash\"] = 5000.000000,"));
        assert_eq!(parse(out.as_bytes()).unwrap().view, t.view);
        assert_eq!(u32_at(&pack(&pack(&save(), text.as_bytes()).unwrap(), out.as_bytes()).unwrap(), 24), Some(5000));
        // A stockpile figure of its own is left as it is.
        let apart = text.replace("[\"nCash\"] = 979196800", "[\"nCash\"] = 12");
        let mut t = parse(apart.as_bytes()).unwrap();
        assert_eq!(t.view["tPmcData"]["nCash"], json!(12));
        assert!(t.view_and_editable().1.get(STOCK_MONEY).is_none());
        t.set(MENU[0].1, json!(700)).unwrap();
        let out = String::from_utf8(t.to_bytes().unwrap()).unwrap();
        assert_eq!(out, apart.replace("[\"nCash\"] = 12.000000", "[\"nCash\"] = 700.000000"));
    }

    #[test]
    fn numbers_keep_six_decimals() {
        let mut t = parse(TEXT).unwrap();
        t.set("/list/2", json!(37.2686655)).unwrap();
        assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view, t.view);
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = save();
        for i in (0..d.len()).step_by(7) {
            let mut bad = d.clone();
            bad[i] ^= 0x55;
            assert!(open(&bad).is_none());
        }
        for i in 0..TEXT.len() - 1 {
            assert!(parse(&TEXT[..i]).is_none());
        }
        let long: String = (0..200_000u32).map(|i| char::from(33 + (i.wrapping_mul(i) >> 7) as u8 % 90)).collect();
        assert!(pack(&d, long.as_bytes()).is_err());
    }
}
