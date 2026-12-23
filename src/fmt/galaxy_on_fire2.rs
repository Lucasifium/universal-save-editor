//! Galaxy on Fire 2 saves (`GOF2_save_game_<number>`): plain numbers one after another. The first
//! ones are the stations you have been to, then your credits and the figures on your status page.
//! Later versions end the file with a SHA-256 of the rest and a fixed text.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use sha2::{Digest, Sha256};

pub const KIND: &str = "Galaxy on Fire 2 save";
const SALT: [u8; 25] = *b"\x23\x2b\xc2\xa7R0LL3r(0aSter&_%=$+#\0";
const SEAL: usize = 32;

fn int(d: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// Where the numbers after the list of stations start.
fn numbers(d: &[u8]) -> Option<usize> {
    let stations = usize::try_from(int(d, 0)?).ok().filter(|n| (90..=130).contains(n))?;
    let at = 4 + stations;
    let sane = d.get(4..at)?.iter().all(|b| *b <= 1)
        && int(d, at)? >= 0
        && (0..=1_000_000_000).contains(&int(d, at + 8)?)
        && int(d, at + 12)? == 0
        && (0..=1_000_000).contains(&int(d, at + 16)?)
        && (0..=100_000).contains(&int(d, at + 20)?)
        && (0..=100).contains(&int(d, at + 24)?)
        && (0..=300).contains(&int(d, at + 40)?);
    sane.then_some(at)
}

fn seal(body: &[u8]) -> [u8; SEAL] {
    Sha256::new().chain_update(body).chain_update(SALT).finalize().into()
}

enum Ending {
    Plain,
    Sealed,
    Unknown,
}

fn ending(d: &[u8]) -> Ending {
    let (body, tail) = d.split_at(d.len().saturating_sub(SEAL));
    // Without a seal the file ends in switches, all 0 or 1.
    match tail {
        _ if tail == seal(body) => Ending::Sealed,
        _ if tail.iter().all(|b| *b <= 1) => Ending::Plain,
        _ => Ending::Unknown,
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 2_000 && numbers(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = numbers(d).ok_or("This is not a Galaxy on Fire 2 save.")?;
    let mut b = Builder::new(d);
    let ending = ending(d);
    if matches!(ending, Ending::Unknown) {
        b.info(&["Pilot", "Credits"], int(d, at));
    } else {
        b.ranged(&["Pilot", "Credits"], at, Kind::I32, 0, 99_999_999);
    }
    for (name, off) in [("Level", 24), ("Kills", 16), ("Missions completed", 20)] {
        b.info(&["Pilot", name], int(d, at + off));
    }
    b.info(&["Pilot", "Minutes played"], int(d, at + 8).map(|ms| ms / 60_000));
    Ok(b.finish(
        KIND,
        match ending {
            Ending::Sealed => Checksum::Custom(|d| {
                let body = d.len() - SEAL;
                let new = seal(&d[..body]);
                d[body..].copy_from_slice(&new);
            }),
            _ => Checksum::None,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = 109u32.to_le_bytes().to_vec();
        d.extend([1; 109]);
        for n in [15_000_000, 0, 600_000, 0, 576, 62, 20, 0, 77, 100, 45, -1, -1i32] {
            d.extend(n.to_le_bytes());
        }
        d.resize(3000, 0);
        d
    }

    #[test]
    fn credits_with_and_without_a_seal() {
        let plain = sample();
        let mut sealed = plain.clone();
        sealed.extend(seal(&plain));
        for d in [&plain, &sealed] {
            assert!(looks(d));
            let mut doc = parse(d).unwrap();
            assert_eq!(&doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Pilot/Level").unwrap(), 20);
            assert_eq!(doc.view.pointer("/Pilot/Minutes played").unwrap(), 10);
            doc.set("/Pilot/Credits", 500.into()).unwrap();
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        }
        assert!(matches!(ending(&sealed), Ending::Sealed));
        sealed[2900] = 1;
        assert!(parse(&sealed).unwrap().editable.is_empty());
        for n in 0..200 {
            let _ = parse(&plain[..n]);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
