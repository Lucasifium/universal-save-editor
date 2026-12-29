//! Castles II: Siege and Conquest saves (`*.GAM`): blocks of fixed size, 11,682 bytes on floppy and
//! 11,733 on CD. In each block every byte is XORed with the one before it as it stands in the
//! file, and the first with the file's own key and the block's length.

use super::super::bytes::le16;
use super::super::fields::{Builder, Checksum, Kind};
use super::{dos_text, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Castles II save";
const FLOPPY: usize = 11_682;
const CD: usize = 11_733;
const KEY: usize = 1;
const START: usize = 4;
/// The lengths of the blocks both versions have, before the twelve of two bytes at the end.
const BLOCKS: [usize; 13] = [936, 2, 858, 2, 36, 2, 9252, 2, 400, 2, 88, 2, 72];
const CD_BLOCKS: [usize; 4] = [2, 2, 36, 11];

const FACTIONS: [&str; 6] = ["Valois", "Anjou", "Albion", "Burgundy", "The Pope", "Aragon"];
const PLAYER: usize = 942;
const PLAYER_SIZE: usize = 143;
const HAPPINESS: usize = 6;
const STOCK: usize = 13;
const ARMY: usize = 17;
const CHURCH: usize = 31;
const NAME: usize = 42;
const RELATIONS: usize = 1802;
const HUMAN: usize = 1838;
const LAND: usize = 1840;
const LAND_SIZE: usize = 257;
const DATE: usize = 11_660;
const MONTH: usize = 11_662;
const YEAR: usize = 11_664;
const PLOTS: usize = 11_668;
const BATTLES: usize = 11_678;
const FLOPPY_DIFFICULTY: usize = 11_680;
const CD_DIFFICULTY: usize = 11_684;
/// The stores stop at 99.
const MOST_STOCK: i64 = 99;
const GOODS: [&str; 4] = ["Food", "Timber", "Iron", "Gold"];
const TROOPS: [&str; 6] = ["Infantry", "Archers", "Knights", "Ballistae", "Catapults", "Siege towers"];
const LANDS: [&str; 36] = [
    "Brittany", "Normandy", "Rouen", "Amiens", "Calais", "Flanders", "Vannes", "Chartres", "Reims", "Nantes", "Maine", "Orleans", "Dijon", "Poitou", "Tours", "La Marche", "Blois", "Nevers",
    "Bourbon", "Angouleme", "Limoges", "Rochefort", "Bergerac", "Auvergne", "Bordeaux", "La Tour", "Quercy", "Loire", "Lyon", "Valence", "Gascony", "Toulouse", "Albi", "Narbonne", "Nimes", "Provence",
];

/// Every block and the byte its first byte is XORed with.
fn blocks(d: &[u8]) -> Vec<(usize, usize, u8)> {
    let cd: &[usize] = if d.len() == CD { &CD_BLOCKS } else { &[] };
    let mut at = START;
    let sizes = BLOCKS.iter().chain([2; 12].iter()).chain(cd);
    sizes
        .map(|&n| {
            at += n;
            (at - n, at, d[KEY] ^ n as u8)
        })
        .collect()
}

fn open(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    for (from, to, first) in blocks(d) {
        for i in from..to {
            out[i] ^= if i == from { first } else { d[i - 1] };
        }
    }
    out
}

fn close(d: &mut Vec<u8>) {
    for (from, to, first) in blocks(d) {
        for i in from..to {
            d[i] ^= if i == from { first } else { d[i - 1] };
        }
    }
}

fn game(d: &[u8]) -> Option<Vec<u8>> {
    ((d.len() == FLOPPY || d.len() == CD) && d[0] == 0x10 && d[2..4] == [if d.len() == CD { 29 } else { 25 }, 0]).then_some(())?;
    let g = open(d);
    let count = |at: usize, n: u16| le16(&g, at) == n;
    let sound = count(940, 36) && count(1800, 6) && count(11_092, 36) && le16(&g, HUMAN) < 6 && (0..6).all(|i| dos_text(&g[PLAYER + i * PLAYER_SIZE + NAME..][..8]).is_some());
    sound.then_some(g)
}

pub fn looks(d: &[u8]) -> bool {
    game(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let g = game(d).ok_or(ODD)?;
    let mut b = Builder::new(&g);
    let own = usize::from(le16(&g, HUMAN));
    let me = PLAYER + own * PLAYER_SIZE;
    b.info(&["Game", tx("Your house")], FACTIONS[own]);
    b.info(&["Game", tx("Date")], format!("{}-{:02}-{:02}", le16(&g, YEAR), u32::from(le16(&g, MONTH)) + 1, u32::from(le16(&g, DATE)) + 1));
    let (at, second) = if g.len() == CD { (CD_DIFFICULTY, "Average") } else { (FLOPPY_DIFFICULTY, "Easy (1)") };
    b.pick(&["Game", "Difficulty"], at, Kind::U16, &[("Easy".into(), 0), (second.into(), 1), ("Hard".into(), 2), ("Impossible".into(), 3)]);
    for (name, at) in [("Plots", PLOTS), ("Battles", BATTLES)] {
        b.pick(&["Game", name], at, Kind::U16, &[("Off".into(), 0), ("On".into(), 1)]);
    }
    b.info(&["Game", tx("Happiness")], g[me + HAPPINESS]);
    b.pick(&["Game", tx("In the church")], me + CHURCH, Kind::U8, &[("No".into(), 0), ("Yes".into(), 1)]);
    for (i, name) in GOODS.iter().enumerate() {
        b.ranged(&["Stores", name], me + STOCK + i, Kind::U8, 0, MOST_STOCK);
    }
    for (i, name) in TROOPS.iter().enumerate() {
        b.info(&["Army", name], g[me + ARMY + i]);
    }
    for (i, name) in FACTIONS.iter().enumerate().filter(|(i, _)| *i != own) {
        // Both sides keep the same number.
        let path = ["Houses", name, "Relations"];
        b.ranged(&path, RELATIONS + own * 6 + i, Kind::U8, 1, 9);
        b.mirror(&path, RELATIONS + i * 6 + own);
    }
    for (i, name) in LANDS.iter().enumerate() {
        let at = LAND + i * LAND_SIZE;
        b.info(&["Territories", name, tx("Owner")], FACTIONS.get(usize::from(g[at])).copied().unwrap_or("Neutral"));
        b.info(&["Territories", name, tx("Resource")], GOODS.get(usize::from(g[at + 1])).copied().unwrap_or("None"));
        b.info(&["Territories", name, tx("Castle built (%)")], if le16(&g, at + 244) == 0 { 0 } else { le16(&g, at + 250) });
    }
    Ok(b.finish(KIND, Checksum::Repack(close)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(len: usize) -> Vec<u8> {
        let mut d = vec![0; len];
        d[..4].copy_from_slice(&[0x10, 0xBE, if len == CD { 29 } else { 25 }, 0]);
        for (at, n) in [(940, 36), (1800, 6), (11_092, 36), (HUMAN, 2), (MONTH, 5), (YEAR, 61)] {
            d[at] = n;
        }
        for (i, name) in FACTIONS.iter().enumerate() {
            let at = PLAYER + i * PLAYER_SIZE;
            d[at + NAME..at + NAME + name.len()].copy_from_slice(name.as_bytes());
            d[at + STOCK..at + STOCK + 4].copy_from_slice(&[10, 20, 30, 40]);
        }
        d[RELATIONS..RELATIONS + 36].fill(5);
        close(&mut d);
        d
    }

    #[test]
    fn stores_and_relations() {
        for len in [FLOPPY, CD] {
            let d = sample(len);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!((&doc.view["Game"]["Your house"], &doc.view["Stores"]["Iron"]), (&"Albion".into(), &30.into()));
            assert!(doc.set("/Stores/Gold", 100.into()).is_err());
            doc.set("/Stores/Gold", 99.into()).unwrap();
            doc.set("/Houses/Aragon/Relations", 9.into()).unwrap();
            doc.set("/Game/Difficulty", "Hard".into()).unwrap();
            let out = doc.to_bytes().unwrap();
            let mut want = open(&d);
            want[PLAYER + 2 * PLAYER_SIZE + STOCK + 3] = 99;
            (want[RELATIONS + 2 * 6 + 5], want[RELATIONS + 5 * 6 + 2]) = (9, 9);
            want[if len == CD { CD_DIFFICULTY } else { FLOPPY_DIFFICULTY }] = 2;
            assert!(open(&out) == want);
        }
        let d = sample(CD);
        for n in 0..d.len() {
            assert!(!looks(&d[..n]));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE.GAM", &sample(CD), 30);
    }
}
