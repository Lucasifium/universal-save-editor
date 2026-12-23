//! Yu-Gi-Oh! Legacy of the Duelist (and Link Evolution): savegame.dat, a fixed-layout binary file
//! with a CRC-32 signature at offset 12 and a save counter at offset 16. The places of the unlocks,
//! the campaign and the card list are those of the Lotd tools by pixeltris (facts only).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

const KIND: &str = "Yu-Gi-Oh! Legacy of the Duelist save";
const MAGIC1: u32 = 0x54CE_29F9;
const MAGIC_LOTD: u32 = 0x0471_4D02;
const MAGIC_LINK: u32 = 0x04AB_E802;
const STATS: usize = 36;

const STAT_NAMES: [&str; 43] = [
    "Games: campaign",
    "Games: campaign, normal",
    "Games: campaign, reverse",
    "Games: challenge",
    "Games: multiplayer",
    "Games: multiplayer, 1 vs 1",
    "Games: multiplayer, tag",
    "Games: multiplayer, ranked",
    "Games: multiplayer, friendly",
    "Games: multiplayer, any battle pack",
    "Games: multiplayer, battle pack 1",
    "Games: multiplayer, battle pack 2",
    "Games: multiplayer, battle pack 3",
    "Wins: campaign",
    "Wins: campaign, normal",
    "Wins: campaign, reverse",
    "Wins: challenge",
    "Wins: multiplayer",
    "Wins: multiplayer, 1 vs 1",
    "Wins: multiplayer, tag",
    "Wins: multiplayer, ranked",
    "Wins: multiplayer, friendly",
    "Wins: multiplayer, any battle pack",
    "Wins: multiplayer, battle pack 1",
    "Wins: multiplayer, battle pack 2",
    "Wins: multiplayer, battle pack 3",
    "Wins: match",
    "Wins: non-match",
    "Normal Summons",
    "Tribute Summons",
    "Ritual Summons",
    "Fusion Summons",
    "Xyz Summons",
    "Synchro Summons",
    "Pendulum Summons",
    "Damage dealt",
    "Battle damage",
    "Direct damage",
    "Effect damage",
    "Reflected damage",
    "Chains",
    "Decks created",
    "Cards earned",
];

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

/// The version's file length and the offset of the duel points, from the header.
fn layout(d: &[u8]) -> Option<(usize, usize)> {
    if u32_at(d, 0)? != MAGIC1 || u32_at(d, 8)? as usize != d.len() {
        return None;
    }
    match (u32_at(d, 4)?, d.len()) {
        (MAGIC_LOTD, 29005) => Some((3600, 380)),
        (MAGIC_LINK, 44008) => Some((4056, 836)),
        _ => None,
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 16 && layout(d).is_some()
}

/// The signature: CRC-32 (reflected, no final inversion) of the file with the signature zeroed.
fn sign(out: &mut Vec<u8>) {
    if out.len() < 20 {
        return;
    }
    let count = u32::from_le_bytes([out[16], out[17], out[18], out[19]]).wrapping_add(1);
    out[16..20].copy_from_slice(&count.to_le_bytes());
    out[12..16].fill(0);
    let crc = super::crc32_raw(0xFFFF_FFFF, out);
    out[12..16].copy_from_slice(&crc.to_le_bytes());
}

const SERIES: [&str; 6] = ["Yu-Gi-Oh!", "Yu-Gi-Oh! GX", "Yu-Gi-Oh! 5D's", "Yu-Gi-Oh! ZEXAL", "Yu-Gi-Oh! ARC-V", "Yu-Gi-Oh! VRAINS"];
const STATES: [&str; 4] = ["Locked", "Available", "Attempted", "Complete"];

/// The card shop's packs, by the bit that opens them.
const PACKS: [(u32, &str); 25] = [
    (1, "Grandpa Muto"),
    (2, "Mai Valentine"),
    (3, "Bakura"),
    (4, "Joey Wheeler"),
    (5, "Seto Kaiba"),
    (6, "Yugi Muto"),
    (7, "Alexis Rhodes"),
    (8, "Bastion Misawa"),
    (9, "Chazz Princeton"),
    (10, "Syrus Truesdale"),
    (11, "Jesse Anderson"),
    (12, "Jaden Yuki"),
    (13, "Tetsu Trudge"),
    (14, "Leo and Luna"),
    (15, "Akiza Izinski"),
    (16, "Jack Atlas"),
    (17, "Crow Hogan"),
    (18, "Yusei Fudo"),
    (19, "Cathy Katherine"),
    (20, "Quinton"),
    (21, "Kite Tenjo"),
    (22, "Shark"),
    (23, "Yuma Tsukumo"),
    (25, "Gong Strong"),
    (26, "Zuzu Boyle"),
];

/// Where the parts of a version's save lie, and which bits of its lists stand for something.
struct Parts {
    misc: usize,
    challenges: usize,
    /// Bytes of the deck recipe bits, and the first bit past those in use.
    recipes: (usize, usize),
    /// Bits of the avatars in use.
    avatars: &'static [std::ops::Range<usize>],
    campaign: usize,
    /// Duels of each series, after the entry that opens the series.
    duels: &'static [usize],
    /// One byte per card at the end: the copies owned in the low three bits, then "seen".
    cards: usize,
}

const FIRST: Parts = Parts { misc: 3600, challenges: 477, recipes: (60, 432), avatars: &[1..136, 148..160], campaign: 5648, duels: &[32, 32, 31, 26, 20], cards: 21424 };
const LINK: Parts = Parts { misc: 4056, challenges: 700, recipes: (88, 554), avatars: &[1..192], campaign: 7024, duels: &[32, 32, 32, 26, 33, 30], cards: 24008 };

impl Parts {
    fn of(d: &[u8]) -> &'static Parts {
        if d.len() == 29005 {
            &FIRST
        } else {
            &LINK
        }
    }

    /// Offsets of the bits a list of unlocks has in use.
    fn unlocks(&self, list: &str) -> Vec<(usize, u8)> {
        let avatars = self.misc + 24;
        let recipes = avatars + 32 + 4 * self.challenges;
        let bit = |from: usize, n: usize| (from + n / 8, 1 << (n % 8));
        match list {
            AVATARS => self.avatars.iter().cloned().flatten().map(|n| bit(avatars, n)).collect(),
            _ => (2..self.recipes.1).map(|n| bit(recipes, n)).collect(),
        }
    }

    fn shop(&self) -> usize {
        self.misc + 24 + 32 + 4 * self.challenges + self.recipes.0
    }
}

const CARDS: &str = "Three copies of every card";
const RECIPES: &str = "Every deck recipe";
const AVATARS: &str = "Every avatar";
const OWNED: u8 = 7;
const THREE_SEEN: u8 = 3 | 1 << 3;

fn has_all(d: &[u8], list: &str) -> bool {
    let p = Parts::of(d);
    if list == CARDS {
        d[p.cards..].iter().all(|c| c & OWNED >= 3)
    } else {
        p.unlocks(list).iter().all(|(at, bit)| d[*at] & bit != 0)
    }
}

/// The ticks that fill a whole list.
fn fill(d: &mut Vec<u8>, chosen: &[(std::sync::Arc<str>, String)]) -> Result<(), String> {
    let p = Parts::of(d);
    for (list, _) in chosen.iter().filter(|(_, on)| on == "true") {
        if list.as_ref() == CARDS {
            for c in d[p.cards..].iter_mut().filter(|c| **c & OWNED < 3) {
                *c = *c & !OWNED | THREE_SEEN;
            }
        } else {
            for (at, bit) in p.unlocks(list) {
                d[at] |= bit;
            }
        }
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (misc, packs) = layout(d).ok_or("not a Legacy of the Duelist save")?;
    let p = Parts::of(d);
    let mut b = Builder::new(d);
    b.ranged(&["Duelist", "Duel points"], misc + 16, Kind::U64, 0, 99_999_999);
    for list in [CARDS, RECIPES, AVATARS] {
        if has_all(d, list) {
            b.info(&["Unlocks", list], true);
        } else {
            b.choose(&["Unlocks", list], list.to_string());
        }
    }
    let shop = p.shop();
    for (i, name) in ["Duelist challenges", "Battle packs", "Card shop"].iter().enumerate() {
        b.tick(&["Unlocks", name], shop + 20, Kind::U32, i as u32);
    }
    for (bit, name) in PACKS {
        b.tick(&["Card packs", name], shop, Kind::U32, bit);
    }
    // The four packs that came with Link Evolution.
    for n in (1..5u32).filter(|_| p.duels.len() == 6) {
        b.tick(&["Card packs", &format!("VRAINS {n}")], shop, Kind::U32, 26 + n);
    }
    for (s, &duels) in p.duels.iter().enumerate() {
        // The first entry opens the series and is eight bytes longer than the others.
        let series = p.campaign + 8 + s * (50 * 24 + 8);
        for n in 1..=duels {
            let at = series + 8 + n * 24;
            let row = format!("Duel {n}");
            b.named(&["Campaign", SERIES[s], &row, "Duel"], at, Kind::U32, &STATES);
            // The first duel has no reverse duel.
            if n > 1 {
                b.named(&["Campaign", SERIES[s], &row, "Reverse duel"], at + 4, Kind::U32, &STATES);
            }
        }
    }
    let numbers = (packs - STATS) / 8;
    for (i, name) in STAT_NAMES.iter().enumerate().take(numbers) {
        b.ranged(&["Statistics", name], STATS + 8 * i, Kind::U64, 0, 2_000_000_000);
    }
    Ok(b.finish_with(KIND, Checksum::Custom(sign), Some(fill)).with_note(crate::i18n::tx("Close the game first. The save's signature is written again when you save. Decks are not edited.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Vec<u8> {
        let mut d = vec![0u8; 29005];
        d[0..4].copy_from_slice(&MAGIC1.to_le_bytes());
        d[4..8].copy_from_slice(&MAGIC_LOTD.to_le_bytes());
        d[8..12].copy_from_slice(&29005u32.to_le_bytes());
        d[3616..3624].copy_from_slice(&337_398u64.to_le_bytes());
        d
    }

    #[test]
    fn reads_edits_and_signs_again() {
        let d = save();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Duelist"]["Duel points"], 337_398);
        assert_eq!(t.to_bytes().unwrap(), d, "unchanged data returns the file");
        t.set("/Duelist/Duel points", 5.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(&out[3616..3624], &5u64.to_le_bytes());
        let mut check = out.clone();
        let stored = u32_at(&check, 12).unwrap();
        check[12..16].fill(0);
        assert_eq!(super::super::crc32_raw(0xFFFF_FFFF, &check), stored);
    }

    #[test]
    fn unlocks_fill_only_what_is_in_use() {
        let mut d = save();
        d[21424] = 1;
        d[21425] = 0x83;
        let mut t = parse(&d).unwrap();
        t.set("/Unlocks/Three copies of every card", true.into()).unwrap();
        t.set("/Unlocks/Every avatar", true.into()).unwrap();
        t.set("/Card packs/Yugi Muto", true.into()).unwrap();
        t.set("/Campaign/Yu-Gi-Oh! GX/Duel 2/Reverse duel", "Complete".into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!((out[21424], out[21425], out[21426]), (11, 0x83, 11), "a card that has three copies stays as it was");
        assert_eq!(&out[3624..3656], [&[0xFE][..], &[0xFF; 16], &[0, 0xF0, 0xFF], &[0; 12]].concat());
        let shop = 3656 + 477 * 4 + 60;
        assert_eq!(u32_at(&out, shop), Some(1 << 6));
        // GX starts after the 50 entries of the first series.
        assert_eq!(u32_at(&out, 5648 + 8 + 1208 + 8 + 48 + 4), Some(3));
        assert_eq!(parse(&out).unwrap().view["Unlocks"]["Every avatar"], true);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
