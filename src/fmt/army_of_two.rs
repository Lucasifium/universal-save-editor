//! Army of Two on the PlayStation 3 (`SAVEGAME` in the folder BLUS30057): the checkpoint and the
//! eight weapons of the two soldiers with their ammunition. All numbers have the highest byte first.

use super::bytes::be32;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Army of Two save";
const LEN: usize = 4_108;
const HEAD: [u8; 8] = [0, 0, 0, 5, 0, 0, 0, 1];
const CHECKPOINT: &[u8] = b".TheWorld.PersistentLevel.AO2Checkpoint_";
/// Four weapons for each soldier.
const WEAPONS: usize = 8;

/// Text after its length, with a zero at the end that counts. Nothing at all has the length 0.
fn text(d: &[u8], at: &mut usize) -> Option<String> {
    let n = be32(d.get(..*at + 4)?, *at) as usize;
    let raw = d.get(*at + 4..(*at + 4).checked_add(n)?)?;
    *at += 4 + n;
    let raw = raw.strip_suffix(&[0]).or((n == 0).then_some(raw))?;
    raw.iter().all(|b| b.is_ascii_graphic()).then(|| String::from_utf8_lossy(raw).into_owned())
}

struct Weapon {
    name: String,
    ammo: usize,
}

fn weapons(d: &[u8]) -> Option<(String, Vec<Weapon>)> {
    let from = memchr::memmem::find(&d[..d.len().min(1_024)], CHECKPOINT)? + CHECKPOINT.len();
    let digits = d[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    let mut at = from + digits + 1;
    let mut out = Vec::new();
    for _ in 0..WEAPONS {
        let name = text(d, &mut at)?.strip_prefix("AO2")?.to_string();
        let ammo = at;
        at += 8;
        text(d, &mut at)?;
        (be32(d, ammo) <= 100_000).then_some(())?;
        out.push(Weapon { name: name.trim_start_matches("Weap_").replace("Grenade_Frag", "Frag Grenade"), ammo });
    }
    Some((String::from_utf8_lossy(&d[from..from + digits]).into_owned(), out))
}

/// The most rounds seen with a weapon in public saves. Any other weapon only shows its rounds.
const CARRIED: [(&str, i64); 7] = [("Famas", 237), ("P90", 456), ("SVD", 14), ("PKM", 500), ("M29", 106), ("Stinger", 2), ("Frag Grenade", 4)];

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && d.starts_with(&HEAD) && weapons(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (checkpoint, all) = weapons(d).filter(|_| looks(d)).ok_or("This is not an Army of Two save the editor knows.")?;
    let mut b = Builder::new(d);
    b.big_endian = true;
    for (i, w) in all.into_iter().enumerate() {
        let row = (i + 1).to_string();
        let most = CARRIED.iter().find(|c| c.0 == w.name).map(|c| c.1.max(be32(d, w.ammo).into()));
        b.info(&["Weapons", &row, tx("Weapon")], w.name);
        b.limited(&["Weapons", &row, tx("Ammo")], w.ammo, Kind::U32, 0, most);
    }
    b.info(&["Save", tx("Last checkpoint")], checkpoint);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = HEAD.to_vec();
        d.extend([0; 40]);
        d.extend(CHECKPOINT);
        d.extend(b"13\0");
        for (name, ammo, part) in [("Weap_Famas", 237u32, "AO2WPart_key\0"), ("Weap_P90", 456, ""), ("Weap_SVD", 14, ""), ("Grenade_Frag", 4, "")].repeat(2) {
            d.extend((name.len() as u32 + 4).to_be_bytes());
            d.extend(format!("AO2{name}\0").bytes());
            d.extend(ammo.to_be_bytes());
            d.extend([0; 4]);
            d.extend((part.len() as u32).to_be_bytes());
            d.extend(part.bytes());
        }
        d.resize(LEN, 0);
        d
    }

    #[test]
    fn ammo() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Weapons"]["8"], serde_json::json!({"Weapon": "Frag Grenade", "Ammo": 4}));
        assert_eq!(doc.view["Save"]["Last checkpoint"], "13");
        doc.set("/Weapons/1/Ammo", 100.into()).unwrap();
        assert!(doc.set("/Weapons/8/Ammo", 5.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view["Weapons"]["1"]["Ammo"], 100);
        assert!(!looks(&vec![0; LEN]) && !looks(&d[..LEN - 1]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVEGAME", &sample(), 30);
    }
}
