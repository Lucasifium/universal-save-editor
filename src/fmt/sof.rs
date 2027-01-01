//! Soldier of Fortune (`*.sof`): chunks of a tag, a length, a check value, the data and an end
//! mark. Every console variable takes three chunks: its name, its value as text and its flags.
//! What the player carries stands in such variables, and once more as numbers in the inventory
//! and client chunks.

use super::bytes::{le32_or_0, put32};
use super::fields::{Builder, Checksum, OPEN};
use super::raven::check;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Soldier of Fortune save";
const END: [u8; 4] = 0x1234_ABCDu32.to_le_bytes();

/// The variable, its section and name on the screen, the most of it, and where the same number
/// stands in the inventory.
enum Copy {
    Client(usize),
    At(usize),
    /// In the list of items, under this number.
    Item(u32),
}

const CARRIED: [(&str, &str, &str, i64, Copy); 16] = [
    ("health", "Player", "Health", 100, Copy::Client(764)),
    ("armor", "Player", "Armor", 100, Copy::At(316)),
    ("a9mm", "Ammunition", tx("9 mm rounds"), OPEN, Copy::At(268)),
    ("a44", "Ammunition", tx(".44 rounds"), OPEN, Copy::At(264)),
    ("a556", "Ammunition", tx("5.56 mm rounds"), OPEN, Copy::At(276)),
    ("shells", "Ammunition", "Shotgun shells", OPEN, Copy::At(272)),
    ("rockets", "Ammunition", "Rockets", OPEN, Copy::At(280)),
    ("slug", "Ammunition", tx("Slugger rounds"), OPEN, Copy::At(292)),
    ("battery", "Ammunition", "Batteries", OPEN, Copy::At(284)),
    ("fuel", "Ammunition", "Fuel", OPEN, Copy::At(288)),
    ("aknife", "Ammunition", "Throwing knives", OPEN, Copy::At(260)),
    ("medkit", "Items", "Medkits", 2, Copy::Item(5)),
    ("grenade", "Items", "Grenades", 6, Copy::Item(6)),
    ("fpak", "Items", tx("Flash packs"), 5, Copy::Item(1)),
    ("c4", "Items", "C4", 4, Copy::Item(2)),
    ("goggles", "Items", tx("Night vision battery"), 100, Copy::Item(3)),
];
/// The items in the inventory: a number, how many, and eight more bytes for each.
const ITEMS: Range<usize> = 400..640;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"MMOC") && le32_or_0(d, 4) == 64 && d.get(76..80) == Some(&END) && d.get(80..84) == Some(b"TOHS")
}

struct Chunk {
    tag: [u8; 4],
    at: Range<usize>,
}

fn chunks(d: &[u8]) -> Option<Vec<Chunk>> {
    let (mut out, mut p) = (vec![], 0);
    while p < d.len() {
        let at = p + 12..(p + 12).checked_add(le32_or_0(d, p + 4) as usize)?;
        if d.get(at.end..at.end + 4)? != END || check(&d[at.clone()]) != le32_or_0(d, p + 8) {
            return None;
        }
        out.push(Chunk { tag: d[p..p + 4].try_into().ok()?, at: at.clone() });
        p = at.end + 4;
    }
    Some(out)
}

fn text(d: &[u8]) -> &str {
    std::str::from_utf8(d.strip_suffix(&[0]).unwrap_or(d)).unwrap_or_default()
}

/// The chunk with the value of this variable.
fn value_of(d: &[u8], chunks: &[Chunk], name: &str) -> Option<usize> {
    let i = chunks.iter().position(|c| &c.tag == b"RAVC" && text(&d[c.at.clone()]) == name)?;
    (&chunks.get(i + 1)?.tag == b"ULAV").then_some(i + 1)
}

fn find(chunks: &[Chunk], tag: &[u8; 4]) -> Option<usize> {
    chunks.iter().position(|c| &c.tag == tag)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = chunks(d).ok_or(problem!(Damaged, "this Soldier of Fortune save is damaged"))?;
    let mut b = Builder::new(d);
    let title = text(&d[all[0].at.clone()]).trim_end_matches('\0');
    if let Some((difficulty, map)) = title.strip_prefix("ENTERING/").and_then(|t| t.split_once('/')) {
        b.info(&["Difficulty"], difficulty);
        b.info(&["Map"], map);
    }
    for (name, section, label, most, _) in &CARRIED {
        let now = value_of(d, &all, name).and_then(|i| text(&d[all[i].at.clone()]).parse().ok());
        if let Some(now) = now {
            b.count(&[section, label], now, i64::from(*name == "health"), *most, (*name).into());
        }
    }
    if b.is_empty() {
        return Err("this save doesn't hold what the player carries".into());
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(store)))
}

/// Writes the new texts, and the same numbers in the inventory where they agreed before.
fn store(d: &mut Vec<u8>, edits: &[(Arc<str>, String)]) -> Result<(), String> {
    let all = chunks(d).ok_or(problem!(Damaged, "this Soldier of Fortune save is damaged"))?;
    let mut data: Vec<Vec<u8>> = all.iter().map(|c| d[c.at.clone()].to_vec()).collect();
    let (client, inventory) = (find(&all, b"TNLC"), find(&all, b"NVNI"));
    for (name, new) in edits {
        let i = value_of(d, &all, name).ok_or("the save doesn't hold this value")?;
        let old = text(&data[i]).parse::<u32>().ok();
        data[i] = [new.as_bytes(), &[0]].concat();
        let (Some(old), Ok(new), Some((.., copy))) = (old, new.parse::<u32>(), CARRIED.iter().find(|c| c.0 == &**name)) else { continue };
        let place = match copy {
            Copy::Client(at) => client.map(|i| (i, *at)),
            Copy::At(at) => inventory.map(|i| (i, *at)),
            Copy::Item(id) => inventory.and_then(|i| ITEMS.step_by(16).find(|at| le32_or_0(&data[i], *at) == *id).map(|at| (i, at + 4))),
        };
        if let Some((i, at)) = place.filter(|(i, at)| data[*i].len() >= at + 4 && le32_or_0(&data[*i], *at) == old) {
            put32(&mut data[i], at, new);
        }
    }
    let mut out = Vec::with_capacity(d.len());
    for (c, data) in all.iter().zip(&data) {
        out.extend(c.tag);
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(check(data).to_le_bytes());
        out.extend(data);
        out.extend(END);
    }
    *d = out;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn chunk(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
        [&tag[..], &(data.len() as u32).to_le_bytes(), &check(data).to_le_bytes(), data, &END].concat()
    }

    pub fn sample() -> Vec<u8> {
        let mut title = b"ENTERING/Medium/ARM1".to_vec();
        title.resize(64, 0);
        let mut d = [chunk(b"MMOC", &title), chunk(b"TOHS", &[0; 32])].concat();
        for (name, value) in [("health", "92"), ("a9mm", "169"), ("medkit", "1"), ("c4", "0")] {
            d.extend(chunk(b"RAVC", format!("{name}\0").as_bytes()));
            d.extend(chunk(b"ULAV", format!("{value}\0").as_bytes()));
            d.extend(chunk(b"SGLF", &[0, 2, 0, 0]));
        }
        let (mut client, mut inventory) = (vec![0; 1536], vec![0; 640]);
        put32(&mut client, 764, 92);
        put32(&mut inventory, 268, 169);
        put32(&mut inventory, 416, 5);
        put32(&mut inventory, 420, 1);
        d.extend(chunk(b"TNLC", &client));
        d.extend(chunk(b"NVNI", &inventory));
        d
    }

    #[test]
    fn a_value_is_changed_in_both_places() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Player/Health", 100.into()).unwrap();
        doc.set("/Ammunition/9 mm rounds", 5.into()).unwrap();
        doc.set("/Items/Medkits", 2.into()).unwrap();
        doc.set("/Items/C4", 4.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let all = chunks(&out).unwrap();
        let inventory = &out[all[find(&all, b"NVNI").unwrap()].at.clone()];
        assert_eq!((le32_or_0(inventory, 268), le32_or_0(inventory, 420)), (5, 2));
        assert_eq!(le32_or_0(&out[all[find(&all, b"TNLC").unwrap()].at.clone()], 764), 100);
    }

    #[test]
    fn a_wrong_check_value_is_refused() {
        let mut d = sample();
        d[20] ^= 1;
        assert!(parse(&d).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
