//! ARMORED CORE VI (PC) saves (`AC60000.sl2`): a BND4 container of parts, each a 16-byte IV and AES-128-CBC data
//! that ends in the MD5 of what is before it and 12 bytes of padding. The progress is in the first part, as named
//! sections: a 16-byte name, the size, 12 bytes of zeros and the data, which may hold sections itself.
//!
//! The container, the key, the sections and the mission list follow HearHeart-Re/ac6-save-checker and
//! WarpZephyr/ac6sl2tool (both MIT; see THIRD_PARTY_NOTICES.md).

use super::bytes::u32_at;
use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use aes::cipher::block_padding::NoPadding;
use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use md5::{Digest, Md5};
use std::ops::Range;

pub const KIND: &str = "ARMORED CORE VI save";

const KEY: [u8; 16] = [0xb1, 0x56, 0x87, 0x9f, 0x13, 0x48, 0x97, 0x98, 0x70, 0x05, 0xc4, 0x87, 0x00, 0xae, 0xf8, 0x79];
/// What follows the data of a part: its MD5 and the padding.
const TAIL: usize = 28;
/// In `PlayerBasicInfo`: the COAM in hand and the pilot's name.
const COAM: usize = 0x70;
const PILOT: usize = 0x80;

const RANKS: [(&str, u64); 6] = [("Not rated", 0xff), ("D", 0), ("C", 1), ("B", 2), ("A", 3), ("S", 4)];

const MISSIONS: [(u32, &str); 59] = [
    (2010, "Illegal Entry"),
    (2020, "Attack the Dam Complex"),
    (2025, "Attack the Dam Complex"),
    (2030, "Operation Wallclimber"),
    (2050, "Attack the Watchpoint"),
    (2055, "Attack the Watchpoint"),
    (2060, "Investigate BAWS Arsenal No. 2"),
    (2080, "Destroy the Weaponized Mining Ship"),
    (2100, "Retrieve Combat Logs"),
    (2120, "Infiltrate Grid 086"),
    (2140, "Prisoner Rescue"),
    (2170, "Eliminate V.VII"),
    (2180, "Ocean Crossing"),
    (2200, "Obstruct the Mandatory Inspection"),
    (2211, "Coral Export Denial"),
    (2220, "Heavy Missile Launch Support"),
    (2230, "Stop the Secret Data Breach"),
    (2240, "Defend the Dam Complex"),
    (2250, "Escort the Weaponized Mining Ship"),
    (3011, "Steal the Survey Data"),
    (3030, "Attack the Refueling Base"),
    (3043, "Attack the Old Spaceport"),
    (3230, "Destroy the Ice Worm"),
    (3320, "Eliminate \"Honest\" Brute"),
    (3420, "Tunnel Sabotage"),
    (3430, "Destroy the Special Forces Craft"),
    (3500, "Historic Data Recovery"),
    (4000, "Underground Exploration – Depth 1"),
    (4010, "Underground Exploration – Depth 2"),
    (4015, "Underground Exploration – Depth 2"),
    (4020, "Underground Exploration – Depth 3"),
    (4021, "Unknown Territory Survey"),
    (4026, "Unknown Territory Survey"),
    (4030, "Reach the Coral Convergence"),
    (4035, "Reach the Coral Convergence"),
    (4100, "MIA"),
    (4110, "Ambush the Vespers"),
    (4200, "Escape"),
    (5010, "Take the Uninhabited Floating City"),
    (5020, "Intercept the Corporate Forces"),
    (5030, "Destroy the Drive Block"),
    (5040, "Breach the Kármán Line"),
    (5050, "Eliminate \"Cinder\" Carla"),
    (5100, "Survey the Uninhabited Floating City"),
    (5105, "Survey the Uninhabited Floating City"),
    (5110, "Regain Control of the Xylem"),
    (6000, "Shut Down the Closure Satellites"),
    (6010, "Bring Down the Xylem"),
    (6020, "Coral Release"),
    (7900, "Destroy the Transport Helicopters"),
    (7910, "Prevent Corporate Salvage of New Tech"),
    (7920, "Grid 135 Cleanup"),
    (7930, "Intercept the Redguns"),
    (7940, "Eliminate V.III"),
    (7950, "Defend the Old Spaceport"),
    (7960, "Eliminate the Doser Faction"),
    (7970, "Destroy Artillery Installations"),
    (7980, "Destroy the Tester AC"),
    (7990, "Eliminate the Enforcement Squads"),
];

/// Where the first part is, its IV included.
fn part(d: &[u8]) -> Option<Range<usize>> {
    if !d.starts_with(b"BND4") {
        return None;
    }
    let at = u32_at(d, 0x10)? as usize;
    let start = u32_at(d, at.checked_add(0x10)?)? as usize;
    let end = start.checked_add(u32_at(d, at + 8)? as usize)?;
    (end <= d.len() && end - start > 64 && (end - start) % 16 == 0).then_some(start..end)
}

fn unlock(d: &[u8]) -> Option<Vec<u8>> {
    let p = &d[part(d)?];
    let iv: [u8; 16] = p[..16].try_into().ok()?;
    let plain = cbc::Decryptor::<aes::Aes128>::new(&KEY.into(), &iv.into()).decrypt_padded_vec_mut::<NoPadding>(&p[16..]).ok()?;
    let body = plain.len() - TAIL;
    (Md5::digest(&plain[4..body])[..] == plain[body..body + 16]).then_some(plain)
}

fn lock(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    let Some(place) = part(outer) else { return out };
    let iv: [u8; 16] = out[place.start..place.start + 16].try_into().unwrap_or_default();
    let data = cbc::Encryptor::<aes::Aes128>::new(&KEY.into(), &iv.into()).encrypt_padded_vec_mut::<NoPadding>(inner);
    if data.len() == place.len() - 16 {
        out[place.start + 16..place.end].copy_from_slice(&data);
    }
    out
}

fn sum(d: &mut Vec<u8>) {
    let body = d.len() - TAIL;
    let md5 = Md5::digest(&d[4..body]);
    d[body..body + 16].copy_from_slice(&md5);
}

/// The data of the section `name` in `within`.
fn section(d: &[u8], within: Range<usize>, name: &str) -> Option<Range<usize>> {
    let begin = within.start + memchr::memmem::find(&d[within.clone()], b"---- begin ----\0")?;
    let mut at = begin;
    while at + 32 <= within.end {
        let end = (at + 32).checked_add(u32_at(d, at + 16)? as usize)?;
        if end > within.end {
            return None;
        }
        if d[at..at + 16].split(|&c| c == 0).next() == Some(name.as_bytes()) {
            return Some(at + 32..end);
        }
        at = end;
    }
    None
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let raw = unlock(d)?;
    let game = section(&raw, 0..raw.len(), "GameDataMan")?;
    let player = section(&raw, game.clone(), "PlayerGameData")?;
    // This one stands alone behind the parts owned, whose number differs from save to save.
    let info = player.start + memchr::memmem::find(&raw[player.clone()], b"PlayerBasicInfo\0")? + 32;
    if info + 0x150 > player.end {
        return None;
    }
    let mut b = Builder::new(&raw);
    b.inside(d, lock);
    let pilot: Vec<u16> = raw[info + PILOT..info + PILOT + 32].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    b.info(&["Pilot", "Name"], String::from_utf16_lossy(&pilot));
    b.ranged(&["Pilot", "COAM"], info + COAM, Kind::U32, 0, 999_999_999);
    if let Some(p) = section(&raw, game.clone(), "ClearInfo").filter(|p| p.len() >= 4) {
        b.info(&["Pilot", "Endings reached"], u32_at(&raw, p.start)?);
    }
    if let Some(p) = section(&raw, game.clone(), "Contribution").filter(|p| p.len() >= 8) {
        b.ranged(&["Pilot", "Loghunt points"], p.start + 4, Kind::U32, 0, 999_999);
    }
    if let Some(p) = section(&raw, game, "MissionAchieve") {
        let ranks: Vec<(String, u64)> = RANKS.iter().map(|&(name, v)| (name.to_string(), v)).collect();
        let mut seen = vec![];
        for i in 0..u32_at(&raw, p.start)? as usize {
            let at = p.start + 4 + 5 * i;
            if at + 5 > p.end {
                break;
            }
            let id = u32_at(&raw, at)?;
            let Some((_, name)) = MISSIONS.iter().find(|m| m.0 == id) else { continue };
            b.pick(&["Missions", &unique(&mut seen, name), "Rank"], at + 4, Kind::U8, &ranks);
        }
    }
    Some(b.finish(KIND, Checksum::Custom(sum)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part_of(name: &str, data: &[u8]) -> Vec<u8> {
        let mut out = name.as_bytes().to_vec();
        out.resize(16, 0);
        out.extend((data.len() as u32).to_le_bytes());
        out.resize(32, 0);
        out.extend(data);
        out
    }

    fn sample() -> Vec<u8> {
        let mut info = vec![0; 0x150];
        info[COAM..COAM + 4].copy_from_slice(&250_000u32.to_le_bytes());
        info[PILOT..PILOT + 4].copy_from_slice(b"P\x001\x00");
        let mut ranks = 2u32.to_le_bytes().to_vec();
        for (id, rank) in [(2010u32, 0xff), (2020, 4)] {
            ranks.extend(id.to_le_bytes());
            ranks.push(rank);
        }
        let wrap = |parts: Vec<Vec<u8>>| [part_of("---- begin ----", &[]), parts.concat(), part_of("----  end  ----", &[])].concat();
        let game = wrap(vec![part_of("PlayerGameData", &[vec![0xff; 48], part_of("PlayerBasicInfo", &info)].concat()), part_of("MissionAchieve", &ranks), part_of("Contribution", &[1, 0, 0, 0, 0x2c, 1, 0, 0, 2]), part_of("ClearInfo", &[1, 0, 0, 0])]);
        let mut plain = [vec![0; 4], wrap(vec![part_of("GameDataMan", &game)])].concat();
        plain.resize(plain.len().next_multiple_of(16) + 4, 0);
        plain.resize(plain.len() + 16, 0);
        plain.resize(plain.len() + 12, 12);
        sum(&mut plain);
        let mut out = b"BND4".to_vec();
        out.resize(0x60, 0);
        out[0x10] = 0x40;
        out[0x48..0x4c].copy_from_slice(&(plain.len() as u32 + 16).to_le_bytes());
        out[0x50] = 0x60;
        out.extend([7; 16]);
        out.resize(out.len() + plain.len(), 0);
        out.extend(b"the other parts");
        lock(&out, &plain)
    }

    #[test]
    fn a_pilot_opens_and_changes() {
        let d = sample();
        let mut doc = parse(&d).expect("the save");
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Pilot"]["Name"], &doc.view["Pilot"]["COAM"], &doc.view["Pilot"]["Loghunt points"]), (&"P1".into(), &250_000.into(), &300.into()));
        assert_eq!((&doc.view["Missions"]["Illegal Entry"]["Rank"], &doc.view["Missions"]["Attack the Dam Complex"]["Rank"]), (&"Not rated".into(), &"S".into()));
        doc.set("/Pilot/COAM", 999_999_999.into()).unwrap();
        doc.set("/Missions/Illegal Entry/Rank", "S".into()).unwrap();
        doc.set("/Missions/Attack the Dam Complex/Rank", "Not rated".into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("AC60000.sl2", &sample(), 30);
    }
}
