//! The Darkness II (`CONTINUE.SAV` and the other `.SAV` files in the folder of the Steam account).
//!
//! Two zero bytes, the CRC-32 of the unpacked data, then LZF data XORed with a repeating key. The key
//! is the CRC-32 of a text, written out in decimal, and that text: the account's Steam id and the
//! file's name, one letter of each in turn. The packed data is full of zeros and short copies, so the
//! key shows through, and its own CRC tells that it's right.
//!
//! Inside are the level's objects, like those of Dark Sector: each with the lengths of its layer, its
//! type and its settings before them. The settings are plain text. Those of the player are kept twice.

use std::ops::Range;

use super::super::bytes::{le32_or_0, u32_at};
use super::super::sums::crc32;
use super::super::text_values::{between, TextValues};
use super::super::wasteland3::lzf_compress;
use super::super::witcher2::unlzf;
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "The Darkness II save";
const HEAD: usize = 6;
const BIGGEST: usize = 1 << 25;
const TYPE: &[u8] = b"/D2/Types/Game/D2PlayerInventory";
/// How much of a file is looked at to work out the key.
const SAMPLE: usize = 200_000;
/// What Jackie's 37 talents cost together, by the published list.
const MOST_ESSENCE: i64 = 36_900;

const TO_SPEND: &str = "\n    TalentPoints=";
const EARNED: &str = "\n    Essence=";

const AMMO: [(&str, &str); 7] = [
    ("Pistol", "PistolAmmo"),
    ("SMG", "SMGAmmo"),
    ("Assault rifle", "AssaultRifleAmmo"),
    ("Shotgun", "ShotgunAmmo"),
    ("Sniper rifle", "SniperRifleAmmo"),
    ("Gas can", "GasCanAmmo"),
    ("Darkness guns", "DarknessGunAmmo"),
];

/// The letter that fits best to every `period`th byte from `at` on.
fn letter(d: &[u8], at: usize, period: usize) -> u8 {
    let mut seen = [0u32; 256];
    d[at..].iter().step_by(period).for_each(|&b| seen[b as usize] += 1);
    let score = |k: u8| 2 * seen[k as usize] + [0x20, 0xE0, 1, 2, 3].iter().map(|x| seen[(k ^ x) as usize]).sum::<u32>();
    (b' '..=b'~').max_by_key(|&k| score(k)).unwrap_or(0)
}

/// The key's text without the number in front, for a file with these `letters`.
fn text(letters: &[u8], digits: usize) -> Option<String> {
    let s = letters.get(digits..)?;
    let id: Vec<u8> = s.iter().step_by(2).copied().take(17).collect();
    let plausible = s.len() > 20 && id.starts_with(b"76561") && s.is_ascii();
    plausible.then(|| s.iter().map(|&b| b as char).collect())
}

fn key(text: &str) -> Vec<u8> {
    format!("{}{text}", crc32(text.as_bytes())).into_bytes()
}

fn xor(d: &[u8], key: &[u8]) -> Vec<u8> {
    d.iter().zip(key.iter().cycle()).map(|(b, k)| b ^ k).collect()
}

/// The unpacked data and the key.
fn open(d: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if d.len() < 4096 || d.len() > BIGGEST || !d.starts_with(&[0, 0]) {
        return None;
    }
    let body = &d[HEAD..];
    let sample = &body[..body.len().min(SAMPLE)];
    // 17 digits of the id, a name of at least "1.SAV" and up to ten digits of the CRC.
    for period in 30..=60 {
        let letters: Vec<u8> = (0..period).map(|at| letter(sample, at, period)).collect();
        for digits in 7..=10 {
            let Some(key) = text(&letters, digits).map(|t| key(&t)).filter(|k| k.len() == period) else { continue };
            let plain = unlzf(&xor(body, &key), BIGGEST).filter(|p| Some(crc32(p)) == u32_at(d, 2));
            if let Some(plain) = plain {
                return Some((plain, key));
            }
        }
    }
    None
}

fn close(plain: &[u8], key: &[u8]) -> Vec<u8> {
    let mut out = vec![0, 0];
    out.extend(crc32(plain).to_le_bytes());
    out.extend(xor(&lzf_compress(plain), key));
    out
}

/// The settings of the player, everywhere they're kept.
fn players(d: &[u8]) -> Vec<Range<usize>> {
    let mut free = 0;
    memchr::memmem::find_iter(d, TYPE)
        .filter_map(|name| {
            let at = name + TYPE.len() + 4;
            let end = at.checked_add(le32_or_0(d, at - 4) as usize)?;
            let ours = name >= free && between(d.get(at..end)?, 0, TO_SPEND, b'\n').is_some();
            ours.then(|| {
                free = end;
                at..end
            })
        })
        .collect()
}

fn number(text: &[u8], name: &str) -> Option<(Range<usize>, i64)> {
    let at = between(text, 0, name, b'\n')?;
    let n = std::str::from_utf8(&text[at.clone()]).ok()?.parse().ok()?;
    Some((at, n))
}

/// The 0 or 1 of every relic, in the game's order.
fn relics(text: &[u8]) -> Vec<Range<usize>> {
    let list = between(text, 0, "\nRelicsFound={\n", b'}').unwrap_or_default();
    list.filter(|&i| matches!(text[i], b'0' | b'1')).map(|i| i..i + 1).collect()
}

/// Writes the relics and what's left to spend everywhere, and adds the same to all that was ever earned.
fn put(outer: &[u8], text: &[u8]) -> Vec<u8> {
    let (Some((mut d, key)), Some((_, now))) = (open(outer), number(text, TO_SPEND)) else { return outer.to_vec() };
    let mut changed = false;
    for block in players(&d).into_iter().rev() {
        let mut t = d[block.clone()].to_vec();
        let Some((at, was)) = number(&t, TO_SPEND) else { continue };
        changed |= was != now;
        for (from, to) in relics(text).into_iter().zip(relics(&t)) {
            changed |= text[from.clone()] != t[to.clone()];
            t[to].copy_from_slice(&text[from]);
        }
        t.splice(at, now.to_string().into_bytes());
        if let Some((at, earned)) = number(&t, EARNED) {
            t.splice(at, earned.saturating_add(now.saturating_sub(was)).max(0).to_string().into_bytes());
        }
        let size = (t.len() as u32).to_le_bytes();
        d.splice(block.start - 4..block.end, size.into_iter().chain(t));
    }
    if changed { close(&d, &key) } else { outer.to_vec() }
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some_and(|(p, _)| !players(&p).is_empty())
}

pub fn parse(outer: &[u8]) -> Result<TreeDoc, String> {
    let (d, _) = open(outer).ok_or(ODD)?;
    let block = players(&d).into_iter().next().ok_or(ODD)?;
    let raw = &d[block];
    let mut t = TextValues::new(raw);
    t.inside(outer, put);
    let (at, now) = number(raw, TO_SPEND).ok_or(ODD)?;
    t.whole(&["Jackie", tx("Essence to spend")], Some(at), 0, MOST_ESSENCE.max(now));
    let talents = memchr::memmem::find_iter(raw, b"Talent=/D2/Types/Talents/").count();
    t.show(&["Jackie", tx("Talents bought")], talents);
    for (name, id) in AMMO {
        let line = format!("type=/D2/Weapons/Ammo/{id}\n        amount=");
        if let Some((_, n)) = number(raw, &line) {
            t.show(&["Ammunition", name], n);
        }
    }
    for (i, at) in relics(raw).into_iter().enumerate() {
        t.tick(&["Relics", &format!("Relic {}", i + 1), "Found"], Some(at));
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "7C6O5N6T1I1N9U7E9.6S0A2V65728";

    fn settings(spend: u32, extra: &str) -> String {
        format!("PlayerID=0\nAmmoEx={{\n    {{\n        type=/D2/Weapons/Ammo/PistolAmmo\n        amount=7\n    }}\n}}\n{extra}JACKIE={{\n    Rank=1\n    Essence=24993\n    TalentPoints={spend}\n    Talents={{\n        {{\n            Talent=/D2/Types/Talents/General/EatHeartTalent\n            Level=1\n        }}\n    }}\n}}\nRelicsFound={{\n    1,\n    0\n}}\n")
    }

    fn plain(spend: u32) -> Vec<u8> {
        let mut d = b"\x13\0\0\0/D2/Levels/A.level".to_vec();
        // Small numbers in wide fields: plenty of zeros that don't pack, as in a real save.
        let mut n = 1u32;
        for _ in 0..8000 {
            n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            d.extend([(n >> 16) as u8, (n >> 24) as u8, 0]);
        }
        for extra in ["", "XP=290\n"] {
            let s = settings(spend, extra);
            d.extend(TYPE);
            d.extend((s.len() as u32).to_le_bytes());
            d.extend(s.into_bytes());
        }
        d
    }

    fn save() -> Vec<u8> {
        close(&plain(1243), &key(NAME))
    }

    #[test]
    fn the_key_shows_through() {
        let (p, k) = open(&save()).unwrap();
        assert_eq!(String::from_utf8(k).unwrap(), String::from_utf8(key(NAME)).unwrap());
        assert_eq!(p, plain(1243));
    }

    #[test]
    fn essence_changes_in_both_places() {
        let d = save();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Jackie"]["Talents bought"], 1);
        assert_eq!(t.view["Ammunition"]["Pistol"], 7);
        assert!(t.set("/Jackie/Essence to spend", (MOST_ESSENCE + 1).into()).is_err());
        t.set("/Jackie/Essence to spend", 30_000.into()).unwrap();
        let out = open(&t.to_bytes().unwrap()).unwrap().0;
        let want = String::from_utf8_lossy(&plain(30_000)).replace("Essence=24993", "Essence=53750");
        assert_eq!(players(&out).len(), 2);
        assert_eq!(String::from_utf8_lossy(&out), want);
        for r in players(&out) {
            assert_eq!(number(&out[r.clone()], TO_SPEND).unwrap().1, 30_000);
            assert_eq!(number(&out[r], EARNED).unwrap().1, 53_750);
        }
    }

    #[test]
    fn a_relic_is_found_in_both_places() {
        let mut t = parse(&save()).unwrap();
        assert_eq!((&t.view["Relics"]["Relic 1"]["Found"], &t.view["Relics"]["Relic 2"]["Found"]), (&true.into(), &false.into()));
        t.set("/Relics/Relic 2/Found", true.into()).unwrap();
        let out = open(&t.to_bytes().unwrap()).unwrap().0;
        assert_eq!(String::from_utf8_lossy(&out), String::from_utf8_lossy(&plain(1243)).replace("    0\n}", "    1\n}"));
    }

    #[test]
    fn a_player_inside_another_is_left_out() {
        let inner = settings(5, "");
        let mut block = TYPE.to_vec();
        block.extend((inner.len() as u32).to_le_bytes());
        block.extend(inner.into_bytes());
        let outer = [settings(7, "").into_bytes(), block].concat();
        let mut d = TYPE.to_vec();
        d.extend((outer.len() as u32).to_le_bytes());
        d.extend(outer);
        assert_eq!(players(&d), [TYPE.len() + 4..d.len()]);
    }

    #[test]
    fn damaged_files_stay_out() {
        let mut d = save();
        d[3] ^= 1;
        assert!(!looks(&d));
        assert!(!looks(&[0; 9000]));
        assert!(!looks(&save()[..5000]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("CONTINUE.SAV", &save(), 6);
    }
}
