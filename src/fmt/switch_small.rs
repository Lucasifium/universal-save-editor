//! Switch saves with only a few values each.
//! - The Touryst (`save.bin`): "Savedata", a zero and JSON.
//! - Teenage Mutant Ninja Turtles: Shredder's Revenge (`GameSave.sav`): what .NET's BinaryWriter
//!   makes of the achievements, the statistics, the stages and, last, the seven characters.
//! - VOEZ (`playerprefs/intmap`): records of 0x44 bytes, a name and a number.
//! - Wulverblade (`UserProfile0`): 1337, 1 and the number of entries, then for each its type (0 a
//!   whole number, 1 a decimal, 2 yes or no in one byte), its name and the value.
//! - Tangledeep (`savedGame<n>.xml`): the length seven bits to a byte, XML with zeros behind it
//!   that count too, and more zeros up to the size of the file.

use super::bytes::le32_or_0;
use super::fields::{Builder, Checksum, Kind};
use super::text_values::{between, TextValues};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const TOURYST: &str = "The Touryst save";
pub const TMNT: &str = "TMNT: Shredder's Revenge save";
pub const VOEZ: &str = "VOEZ save";
pub const WULVERBLADE: &str = "Wulverblade save";
pub const TANGLEDEEP: &str = "Tangledeep (Switch) save";

const TOURYST_HEAD: &[u8] = b"Savedata\0{\n\"version\":";

pub fn looks_touryst(d: &[u8]) -> bool {
    d.starts_with(TOURYST_HEAD) && memchr::memmem::find(d, b"\"numCoinsMax\":").is_some()
}

pub fn parse_touryst(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_touryst(d) {
        return Err("not a save of The Touryst".into());
    }
    // The limits are the most that is known from saves.
    let mut t = TextValues::new(d);
    t.whole(&["Player", tx("Coins")], between(d, 0, "\"numCoins\":", b','), 0, 1_000_365);
    t.whole(&["Player", tx("Tokens")], between(d, 0, "\"numTokens\":", b','), 0, 78);
    Ok(t.finish(TOURYST))
}

/// Each character's name in the save.
const TURTLES: [(&str, &str); 7] =
    [("Leo", "Leonardo"), ("Michelangelo", "Michelangelo"), ("Raphael", "Raphael"), ("Donatello", "Donatello"), ("April", "April O'Neil"), ("Splinter", "Master Splinter"), ("Casey", "Casey Jones")];
const TMNT_HEAD: &[u8] = b"\x0b\0\0\0\x02\0\0\0\x1e\0\0\0\x0dSpecialReport";

/// Where the numbers of every character start: points, a zero, the power level and two flags.
fn turtles(d: &[u8]) -> Option<[usize; 7]> {
    let mut at = d.starts_with(TMNT_HEAD).then(|| memchr::memmem::rfind(d, b"\x07\0\0\0\x03Leo"))?? + 4;
    let mut out = [0; 7];
    for (place, (name, _)) in out.iter_mut().zip(TURTLES) {
        if d.get(at).copied() != Some(name.len() as u8) || !d[at + 1..].starts_with(name.as_bytes()) {
            return None;
        }
        *place = at + 1 + name.len();
        at = *place + 14;
    }
    (at <= d.len() && out.iter().all(|p| le32_or_0(d, p + 8) <= 10)).then_some(out)
}

pub fn looks_tmnt(d: &[u8]) -> bool {
    turtles(d).is_some()
}

pub fn parse_tmnt(d: &[u8]) -> Result<TreeDoc, String> {
    let all = turtles(d).ok_or("not a TMNT: Shredder's Revenge save")?;
    let mut b = Builder::new(d);
    for (at, (_, name)) in all.into_iter().zip(TURTLES) {
        b.ranged(&["Characters", name, tx("Power level")], at + 8, Kind::U32, 0, 10);
    }
    Ok(b.finish(TMNT, Checksum::None).with_note(tx("Close the emulator first.")))
}

const RECORD: usize = 0x44;
const KEYS: &[u8] = b"user_total_keys\0";

fn voez_keys(d: &[u8]) -> Option<usize> {
    let whole = !d.is_empty() && d.len().is_multiple_of(RECORD);
    whole.then(|| d.chunks(RECORD).position(|r| r.starts_with(KEYS))).flatten().map(|i| i * RECORD + 0x40)
}

pub fn looks_voez(d: &[u8]) -> bool {
    voez_keys(d).is_some()
}

pub fn parse_voez(d: &[u8]) -> Result<TreeDoc, String> {
    let at = voez_keys(d).ok_or("not a VOEZ save")?;
    let mut b = Builder::new(d);
    // The most that is known from saves.
    b.ranged(&["Player", tx("Keys")], at, Kind::U32, 0, 16_777_046);
    Ok(b.finish(VOEZ, Checksum::None).with_note(tx("Close the emulator first.")))
}

const PROFILE: &str = "__USER_PROFILE_";

/// The yes or no entries, by name and place, when every entry reads well.
fn wulverblade(d: &[u8]) -> Option<Vec<(&str, usize)>> {
    if d.len() < 16 || (le32_or_0(d, 0), le32_or_0(d, 4)) != (1337, 1) {
        return None;
    }
    let (mut at, mut out) = (12, vec![]);
    for _ in 0..le32_or_0(d, 8) {
        let len = usize::from(*d.get(at + 4)?);
        let value = at + 5 + len;
        let name = std::str::from_utf8(d.get(at + 5..value)?).ok()?;
        let size = match le32_or_0(d, at) {
            0 | 1 => 4,
            2 if *d.get(value)? < 2 => {
                out.extend(name.strip_prefix(PROFILE).map(|name| (name, value)));
                1
            }
            // A text, such as the time it was written.
            3 => 1 + usize::from(*d.get(value)?),
            _ => return None,
        };
        at = value + size;
    }
    (at == d.len()).then_some(out)
}

pub fn looks_wulverblade(d: &[u8]) -> bool {
    wulverblade(d).is_some_and(|v| !v.is_empty())
}

pub fn parse_wulverblade(d: &[u8]) -> Result<TreeDoc, String> {
    let mut all = wulverblade(d).filter(|v| !v.is_empty()).ok_or("not a Wulverblade save")?;
    all.sort_unstable();
    let title = |s: &str| {
        let words = s.split('_').filter(|w| !w.is_empty()).map(|w| format!("{}{}", w[..1].to_uppercase(), &w[1..]));
        words.collect::<Vec<_>>().join(" ")
    };
    let mut b = Builder::new(d);
    for (name, at) in all.into_iter().filter(|(name, _)| name.is_ascii()) {
        let level = name.strip_prefix("level_").and_then(|n| n.strip_suffix("_complete"));
        if let Some(n) = level {
            b.tick(&["Levels", &format!("Level {n}"), tx("Completed")], at, Kind::U8, 0); // i18n-ok
            continue;
        }
        for (start, group) in [("weapon_", "Weapons"), ("history_", "History"), ("letter_", "Letters"), ("research_", "Research")] {
            if let Some(what) = name.strip_prefix(start) {
                b.tick(&[group, &title(what), tx("Unlocked")], at, Kind::U8, 0);
            }
        }
    }
    Ok(b.finish(WULVERBLADE, Checksum::None).with_note(tx("Close the emulator first.")))
}

const HERO: &[u8] = b"</GameVersion><hero><displayname>";
/// The jobs in the order the game keeps their points.
const JOBS: [&str; 12] =
    ["Brigand", "Floramancer", "Sword Dancer", "Spellshaper", "Paladin", "Budoka", "Hunter", "Gambler", "HuSyn", "Soulkeeper", "Edge Thane", "Wild Child"];

/// The counted XML, zeros and all.
fn tangledeep(d: &[u8]) -> Option<&[u8]> {
    let text = super::counted_texts::counted(d)?;
    let known = d[text.clone()].starts_with(b"<?xml version=\"1.0\" encoding=\"utf-16\"?><DOCUMENT><GameVersion>");
    (known && memchr::memmem::find(&d[text.clone()][..200.min(text.len())], HERO).is_some() && d[text.end..].iter().all(|b| *b == 0)).then(|| &d[text])
}

pub fn looks_tangledeep(d: &[u8]) -> bool {
    tangledeep(d).is_some()
}

pub fn parse_tangledeep(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = tangledeep(d).ok_or("not a Tangledeep save")?;
    let mut t = TextValues::new(raw);
    t.inside(d, |file, text| {
        let Some(end) = memchr::memmem::rfind(text, b"</DOCUMENT>").map(|i| i + 11) else { return vec![] };
        let mut out = vec![];
        let mut n = end;
        while n > 0x7F {
            out.push(n as u8 | 0x80);
            n >>= 7;
        }
        out.push(n as u8);
        out.extend_from_slice(&text[..end]);
        // The zeros behind the text make up for a longer or shorter number.
        if out.len() > file.len() {
            return vec![];
        }
        out.resize(file.len(), 0);
        out
    });
    let end = memchr::memmem::find(raw, b"</hero>").unwrap_or(raw.len());
    let hero = &raw[..end];
    // The limits are the most that is known from saves.
    t.whole(&["Hero", tx("Money")], between(hero, 0, "<money>", b'<'), 0, 741_953);
    let mut from = memchr::memmem::find(hero, b"<herojobs>").unwrap_or(end);
    for job in JOBS {
        let Some(at) = between(hero, from, "<jp>", b'<') else { break };
        from = at.end;
        t.decimal(&["Job Points", job], Some(at), 0.0, 3700.0, 2);
    }
    if let Some(n) = between(hero, from, "<lv>", b'<').and_then(|r| std::str::from_utf8(&hero[r]).ok()?.parse::<i64>().ok()) {
        t.show(&["Hero", tx("Level")], n);
    }
    Ok(t.finish(TANGLEDEEP))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(d: &[u8]) -> TreeDoc {
        match crate::formats::decode_with(d, &crate::formats::Options::default()).content {
            crate::formats::Content::Tree(t) => *t,
            _ => panic!("not opened"),
        }
    }

    fn hold(kind: &str, d: &[u8], path: &str, new: i64) -> Vec<u8> {
        let mut doc = opened(d);
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (kind, d.to_vec()));
        doc.set(path, new.into()).unwrap();
        crate::edit_fuzz::edits_hold(kind, d, 30);
        doc.to_bytes().unwrap()
    }

    #[test]
    fn touryst_coins_change_in_the_text() {
        let d = b"Savedata\0{\n\"version\":1,\n\"numCoins\":2,\n\"numCoinsMax\":2,\n\"numTokens\":0,\n\"numDeaths\":0\n}\n";
        let out = hold(TOURYST, d, "/Player/Coins", 5000);
        assert!(memchr::memmem::find(&out, b"\"numCoins\":5000,\n\"numCoinsMax\":2,").is_some());
    }

    #[test]
    fn turtles_level_up() {
        let mut d = [TMNT_HEAD, b"\x02\x07\0\0\0"].concat();
        for (name, _) in TURTLES {
            d.push(name.len() as u8);
            d.extend(name.as_bytes());
            d.extend([5, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
        }
        d.extend([0; 8]);
        let out = hold(TMNT, &d, "/Characters/Casey Jones/Power level", 10);
        assert_eq!(le32_or_0(&out, turtles(&d).unwrap()[6] + 8), 10);
        assert!(!looks_tmnt(&d[..d.len() - 12]));
    }

    #[test]
    fn wulverblade_ticks() {
        let mut d = [1337u32, 1, 5].iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>();
        for (kind, name, value) in [(2u8, "level_4_complete", &[0u8][..]), (0, "TotalKills", &[1, 2, 3, 4]), (1, "volume", &[0; 4]), (3, "last_write", b"\x03now"), (2, "weapon_sword_lugus", &[1])] {
            d.extend([kind, 0, 0, 0, (PROFILE.len() + name.len()) as u8]);
            d.extend(PROFILE.bytes().chain(name.bytes()));
            d.extend(value);
        }
        let mut doc = opened(&d);
        assert_eq!(doc.view.pointer("/Weapons/Sword Lugus/Unlocked"), Some(&true.into()));
        doc.set("/Levels/Level 4/Completed", true.into()).unwrap();
        let mut want = d.clone();
        want[12 + 5 + PROFILE.len() + 16] = 1;
        assert_eq!(doc.to_bytes().unwrap(), want);
        assert!(!looks_wulverblade(&d[..d.len() - 1]));
        crate::edit_fuzz::edits_hold("sample", &d, 30);
    }

    #[test]
    fn tangledeep_money_keeps_the_length() {
        let text = b"<?xml version=\"1.0\" encoding=\"utf-16\"?><DOCUMENT><GameVersion>129</GameVersion><hero><displayname>A</displayname><money>5</money><herojobs><jp>92.5</jp><jpspent>2</jpspent><jp>0.25</jp></herojobs><sts><lv>3</lv></sts></hero></DOCUMENT>";
        let mut d = vec![text.len() as u8 | 0x80, (text.len() >> 7) as u8];
        d.extend(text);
        d.resize(700, 0);
        let out = hold(TANGLEDEEP, &d, "/Hero/Money", 40_000);
        assert!(out.len() == 700 && out[0] == d[0] + 4 && memchr::memmem::find(&out, b"<money>40000</money>").is_some());
        let doc = parse_tangledeep(&out).unwrap();
        assert_eq!((doc.view.pointer("/Hero/Level"), doc.view.pointer("/Job Points/Floramancer")), (Some(&3.into()), Some(&0.25.into())));
    }

    #[test]
    fn voez_keys_change_in_their_record() {
        let mut d = vec![0xAA; 3 * RECORD];
        d[RECORD..RECORD + KEYS.len()].copy_from_slice(KEYS);
        d[RECORD + 0x40..2 * RECORD].fill(0);
        let out = hold(VOEZ, &d, "/Player/Keys", 99);
        assert_eq!(le32_or_0(&out, RECORD + 0x40), 99);
    }
}
