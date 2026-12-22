//! Painkiller saves (`SaveGames/<number>/Save.dat`): a small archive of zlib-packed Lua scripts,
//! each of which puts one object of the level back. The first scripts keep the campaign, and one
//! is the player. The gold stands in every script that keeps the campaign.

use super::text_values::{between, TextValues};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::io::{Read, Write};
use std::ops::Range;

pub const KIND: &str = "Painkiller save";
/// Between the scripts that are shown; the scripts themselves are plain text.
const MARK: u8 = 0;
/// Past this the game writes numbers as powers of ten.
const MOST_GOLD: i64 = 999_999;
const MOST_ENTRIES: usize = 20_000;
const MOST_TEXT: usize = 8 << 20;
/// All the scripts that are shown together.
const MOST_SHOWN: usize = 64 << 20;
const GOLD: &str = "\no.PlayerMoney = ";

const AMMO: [(&str, &str, i64); 7] = [
    ("Shotgun", "Shotgun", 100),
    ("Freezer", "IceBullets", 100),
    (tx("Stakes"), "Stakes", 100),
    (tx("Grenades and rockets"), "Grenades", 100),
    (tx("Chaingun rounds"), "MiniGun", 500),
    (tx("Shurikens"), "Shurikens", 250),
    ("Electro", "Electro", 500),
];
const ARMOR: [(&str, i64); 4] = [("-", 0), ("Bronze", 100), ("Silver", 150), ("Gold", 200)];
const WEAPONS: [(&str, &str); 5] =
    [("Painkiller", "PainKiller"), ("Shotgun and freezer", "Shotgun"), ("Stake gun and grenades", "StakeGunGL"), ("Chaingun and rockets", "MiniGunRL"), ("Electrodriver", "DriverElectro")];

struct Entry {
    /// Where the name with its length stands, then where the packed script does.
    name: Range<usize>,
    at: Range<usize>,
    size: usize,
}

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// The scripts of a save, which stand one after the other, with the list of them at the end.
fn entries(d: &[u8]) -> Option<Vec<Entry>> {
    let list = (d.first() == Some(&1)).then(|| u32_at(d, 1))??;
    let count = u32_at(d, list)?;
    if count == 0 || count > MOST_ENTRIES {
        return None;
    }
    let (mut at, mut next, mut all) = (list + 4, 5, vec![]);
    for _ in 0..count {
        let end = at.checked_add(4)?.checked_add(u32_at(d, at)?)?;
        let (start, size, packed) = (u32_at(d, end)?, u32_at(d, end + 4)?, u32_at(d, end + 8)?);
        if start != next || size > MOST_TEXT {
            return None;
        }
        next = start.checked_add(packed).filter(|n| *n <= list)?;
        all.push(Entry { name: at..end, at: start..next, size });
        at = end + 12;
    }
    (next == list && at == d.len()).then_some(all)
}

fn unpack(d: &[u8], e: &Entry) -> Option<Vec<u8>> {
    let mut out = vec![];
    flate2::read::ZlibDecoder::new(&d[e.at.clone()]).take(e.size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == e.size && !out.contains(&MARK)).then_some(out)
}

fn has(script: &[u8], text: &str) -> bool {
    memchr::memmem::find(script, text.as_bytes()).is_some()
}

/// The scripts with the campaign or the player in them.
fn scripts(d: &[u8], list: &[Entry]) -> Vec<(usize, Vec<u8>)> {
    let (mut found, mut size) = (vec![], 0);
    for (n, e) in list.iter().enumerate() {
        // What is not text is something of the level, such as its physics.
        let Some(script) = unpack(d, e) else { continue };
        if has(&script, GOLD) || has(&script, "\no._Class = \"CPlayer\"") {
            size += script.len();
            if size > MOST_SHOWN {
                return vec![];
            }
            found.push((n, script));
        }
    }
    found
}

fn number_at(d: &[u8], name: &str) -> Option<Range<usize>> {
    between(d, 0, &format!("\no.{name} = "), b'\n')
}

fn gold(script: &[u8]) -> Option<i64> {
    std::str::from_utf8(&script[number_at(script, "PlayerMoney")?]).ok()?.parse().ok()
}

fn word(d: &[u8], name: &str) -> Option<String> {
    Some(String::from_utf8_lossy(&d[number_at(d, name)?]).into_owned())
}

/// Puts the shown scripts back and moves the gold of the older ones along with the newest.
fn put(file: &[u8], text: &[u8]) -> Vec<u8> {
    let list = entries(file).unwrap_or_default();
    let mut shown: Vec<(usize, Vec<u8>)> = scripts(file, &list);
    let last = shown.iter().filter_map(|s| gold(&s.1)).next_back().unwrap_or(0);
    let new: Vec<&[u8]> = text.split(|b| *b == MARK).collect();
    let more = new.iter().filter_map(|s| gold(s)).next_back().unwrap_or(last).saturating_sub(last);
    for ((_, script), new) in shown.iter_mut().zip(new) {
        let before = (gold(script), number_at(new, "PlayerMoney"));
        *script = new.to_vec();
        if let (Some(old), Some(at)) = before {
            let gold = if more == 0 { old } else { old.saturating_add(more).clamp(0, MOST_GOLD) };
            script.splice(at, gold.to_string().into_bytes());
        }
    }
    let (mut out, mut names) = (file[..5].to_vec(), (list.len() as u32).to_le_bytes().to_vec());
    for (n, e) in list.iter().enumerate() {
        let start = out.len();
        let mut size = e.size;
        let changed = shown.iter().find(|s| s.0 == n).filter(|s| unpack(file, e).as_ref() != Some(&s.1));
        match changed {
            Some((_, script)) => {
                size = script.len();
                let mut z = flate2::write::ZlibEncoder::new(&mut out, flate2::Compression::default());
                let _ = z.write_all(script);
                let _ = z.finish();
            }
            None => out.extend(&file[e.at.clone()]),
        }
        names.extend(&file[e.name.clone()]);
        for v in [start, size, out.len() - start] {
            names.extend((v as u32).to_le_bytes());
        }
    }
    let end = out.len() as u32;
    out[1..5].copy_from_slice(&end.to_le_bytes());
    out.extend(names);
    out
}

pub fn looks(d: &[u8]) -> bool {
    entries(d).and_then(|l| unpack(d, &l[0])).is_some_and(|s| s.starts_with(b"o.") && has(&s, GOLD) && has(&s, "\no.CurrChapter = "))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let shown = entries(d).map(|l| scripts(d, &l)).filter(|s| !s.is_empty()).ok_or("This is not a Painkiller save.")?;
    let text = shown.iter().map(|s| s.1.as_slice()).collect::<Vec<_>>().join(&MARK);
    let part = |n: usize| {
        let start = shown[..n].iter().map(|s| s.1.len() + 1).sum::<usize>();
        (start, &shown[n].1)
    };
    let place = |n: usize, name: &str| {
        let (start, script) = part(n);
        number_at(script, name).map(|at| start + at.start..start + at.end)
    };
    let campaign = shown.iter().rposition(|s| gold(&s.1).is_some()).ok_or("This Painkiller save has no campaign in it.")?;
    let mut t = TextValues::new(&text);
    t.inside(d, put);
    t.whole(&["Daniel", "Gold"], place(campaign, "PlayerMoney"), 0, MOST_GOLD);
    let script = part(campaign).1;
    for (label, name) in [("Chapter", "CurrChapter"), ("Level", "CurrLevel")] {
        if let Some(n) = word(script, name).and_then(|n| n.parse::<i64>().ok()) {
            t.show(&["Daniel", label], n);
        }
    }
    let listed = |of: &str, what: &str| (1..=24).filter(|n| word(script, &format!("{of}[{n}]")).as_deref() == Some(what)).count();
    t.show(&["Daniel", "Tarot cards"], listed("CardsAvailable", "true"));
    let weapons: Vec<&str> = WEAPONS.iter().filter(|w| listed("PlayerEnabledWeapons", &format!("\"{}\"", w.1)) > 0).map(|w| w.0).collect();
    t.show(&["Daniel", "Weapons"], weapons.join(", "));
    if let Some(player) = shown.iter().position(|s| has(&s.1, "\no._Class = \"CPlayer\"")) {
        t.decimal(&["Daniel", "Health"], place(player, "Health"), 1.0, 200.0, 3);
        let armor = word(part(player).1, "ArmorType").and_then(|n| ARMOR.get(n.parse::<usize>().ok()?)).unwrap_or(&ARMOR[0]);
        t.show(&["Daniel", "Armor type"], armor.0);
        if armor.1 > 0 {
            t.decimal(&["Daniel", "Armor"], place(player, "Armor"), 0.0, armor.1 as f64, 3);
        }
        for (label, name, most) in AMMO {
            t.whole(&["Ammunition", label], place(player, &format!("Ammo.{name}")), 0, most);
        }
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(scripts: &[&str]) -> Vec<u8> {
        let (mut d, mut names) = (vec![1, 0, 0, 0, 0], (scripts.len() as u32).to_le_bytes().to_vec());
        for s in scripts {
            let start = d.len();
            let mut z = flate2::write::ZlibEncoder::new(&mut d, flate2::Compression::fast());
            z.write_all(s.as_bytes()).unwrap();
            z.finish().unwrap();
            names.extend([2, 0, 0, 0, b'a', b'b']);
            for v in [start, s.len(), d.len() - start] {
                names.extend((v as u32).to_le_bytes());
            }
        }
        let end = d.len() as u32;
        d[1..5].copy_from_slice(&end.to_le_bytes());
        d.extend(names);
        d
    }

    #[test]
    fn every_copy_of_the_gold_moves_along() {
        let campaign = |gold: i64| format!("o.GameInProgress = true\r\no.PlayerMoney = {gold}\r\no.CurrChapter = 5\r\no.CurrLevel = 2\r\no.PlayerEnabledWeapons[1] = \"PainKiller\"\r\no.CardsAvailable[6] = true\r\n");
        let player = "o.Active = true\r\no.Health = 180.862\r\no.Armor = 150\r\no.ArmorType = 2\r\no._Class = \"CPlayer\"\r\no.Ammo.Stakes = 56\r\n";
        let d = save(&[&campaign(1355), "o.Visible = true\r\n", &campaign(1373), player]);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Daniel"]["Gold"], 1373);
        assert_eq!(t.view["Daniel"]["Weapons"], "Painkiller");
        assert_eq!(t.view["Daniel"]["Tarot cards"], 1);
        t.set("/Daniel/Gold", 5_000.into()).unwrap();
        t.set("/Daniel/Health", 200.into()).unwrap();
        t.set("/Ammunition/Stakes", 100.into()).unwrap();
        assert!(t.set("/Daniel/Armor", 151.into()).is_err());
        let out = t.to_bytes().unwrap();
        let list = entries(&out).unwrap();
        assert_eq!(gold(&unpack(&out, &list[0]).unwrap()), Some(4_982));
        assert_eq!(gold(&unpack(&out, &list[2]).unwrap()), Some(5_000));
        assert_eq!(parse(&out).unwrap().view["Ammunition"]["Stakes"], 100);
        assert!(!looks(&out[..out.len() - 1]));
    }
}
