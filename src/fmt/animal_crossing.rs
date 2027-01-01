//! Animal Crossing (GameCube) town saves (`.gci`, 467,008 bytes): the town is kept twice, 0x26000
//! big-endian bytes each, and the 16-bit words of each copy add up to nothing.
//!
//! Layout and item numbers after ACreTeam/ac-decomp (CC0).

use super::bytes::{be16_or_0 as be16, be32};
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Animal Crossing save";

const SIZE: usize = 0x72040;
const TOWN: usize = 0x26040;
const TOWN_LEN: usize = 0x26000;
/// Where a copy keeps the number that brings its sum to nothing.
const SUM: usize = 0x12;
const PLAYERS: usize = 0x20;
const PLAYER_LEN: usize = 0x2440;
const VILLAGERS: usize = 0x17438;
const VILLAGER_LEN: usize = 0x988;
/// How a villager remembers a player: whose memory it is, and how much they like them.
const MEMORY_LEN: usize = 0x138;
const FRIENDSHIP: usize = 0x30;

const MONEY: [(&str, u64); 4] = [("1,000 Bells", 0x2100), ("10,000 Bells", 0x2101), ("30,000 Bells", 0x2102), ("100 Bells", 0x2103)];
const TOOLS: [(&str, u64); 8] = [
    ("Net", 0x2200), ("Axe", 0x2201), ("Shovel", 0x2202), ("Fishing Rod", 0x2203),
    ("Golden Net", 0x2239), ("Golden Axe", 0x223a), ("Golden Shovel", 0x223b), ("Golden Rod", 0x223c),
];
const PAINT: [&str; 12] = [
    "Red Paint", "Orange Paint", "Yellow Paint", "Pale Green Paint", "Green Paint", "Sky Blue Paint",
    "Blue Paint", "Purple Paint", "Pink Paint", "Black Paint", "White Paint", "Brown Paint",
];

/// The villagers by number, from 0xe000 on.
const NAMES: &str = include_str!("data/animal_crossing.txt");

fn towns() -> [usize; 2] {
    [TOWN, TOWN + TOWN_LEN]
}

fn sum(town: &[u8]) -> u16 {
    town.chunks_exact(2).fold(0, |sum, w| sum.wrapping_add(be16(w, 0)))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && (d.starts_with(b"GAFE01") || d.starts_with(b"GAFP01")) && sum(&d[TOWN..TOWN + TOWN_LEN]) == 0 && d[TOWN + 4..].starts_with(b"GAF")
}

fn fix(d: &mut Vec<u8>, old: &[u8]) {
    for at in towns() {
        let Some(town) = d.get_mut(at..at + TOWN_LEN) else { return };
        if town == &old[at..at + TOWN_LEN] {
            continue;
        }
        let off = sum(town);
        let kept = be16(town, SUM).wrapping_sub(off);
        town[SUM..SUM + 2].copy_from_slice(&kept.to_be_bytes());
    }
}

/// The game's own letters. Signs with no letter of their own are left out.
fn text(d: &[u8]) -> String {
    const LOW: [char; 31] = [
        '¡', '¿', 'Ä', 'À', 'Á', 'Â', 'Ã', 'Å', 'Ç', 'È', 'É', 'Ê', 'Ë', 'Ì', 'Í', 'Î', 'Ï', 'Ð', 'Ñ', 'Ò', 'Ó', 'Ô', 'Õ', 'Ö', 'Œ',
        'Ù', 'Ú', 'Û', 'Ü', 'ß', 'Þ',
    ];
    let name: String = d
        .iter()
        .filter_map(|c| match c {
            0..=30 => Some(LOW[usize::from(*c)]),
            b' ' | b'!' | b'"' | b'%'..=b'*' | b','..=b'.' | b'0'..=b':' | b'<'..=b'Z' | b'_' | b'a'..=b'z' => Some(char::from(*c)),
            _ => None,
        })
        .collect();
    name.trim().to_string()
}

fn items() -> Choices {
    let mut all = vec![("-".to_string(), 0)];
    all.extend(MONEY.iter().chain(&TOOLS).map(|(n, id)| (n.to_string(), *id)));
    all.extend(PAINT.iter().zip(0x222d..).map(|(n, id)| (n.to_string(), id)));
    Choices::new(&all)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not an Animal Crossing save").to_string());
    }
    let names: Vec<&str> = NAMES.lines().collect();
    let mut b = Builder::new(d);
    b.big_endian = true;
    // An edit goes to both copies of the town, unless the second is damaged or has something else
    // in the part around the value.
    let whole = sum(&d[TOWN + TOWN_LEN..TOWN + 2 * TOWN_LEN]) == 0;
    let same = |at: usize, n: usize| d[at..at + n] == d[at + TOWN_LEN..at + TOWN_LEN + n];
    let twice = |b: &mut Builder, path: &[&str], part: usize, at: usize| {
        if whole && same(part, 0x14) && same(at, 4) {
            b.mirror(path, at + TOWN_LEN);
        }
    };
    let items = items();
    let players: Vec<(String, usize)> = (0..4)
        .map(|i| TOWN + PLAYERS + i * PLAYER_LEN)
        .filter(|at| d[at + 0x1086] == 1)
        .zip(1..)
        .map(|(at, n)| (format!("Player {n}"), at))
        .collect();
    if let Some((_, at)) = players.first() {
        b.info(&["General", "Town"], text(&d[at + 8..at + 16]));
    }
    for (who, at) in &players {
        let (who, at) = (who.as_str(), *at);
        b.info(&["Players", who, "Name"], text(&d[at..at + 8]));
        for (name, off, hi) in [("Bells", 0x8c, 99_999), ("Savings", 0x122c, 999_999_999), ("Loan", 0x90, 798_000)] {
            let path = ["Players", who, name];
            b.ranged(&path, at + off, Kind::U32, 0, hi);
            twice(&mut b, &path, at, at + off);
        }
        for i in 0..15 {
            let slot = format!("Slot {}", i + 1);
            let path = ["Pockets", who, &slot];
            let item = at + 0x68 + i * 2;
            if items.has(u64::from(be16(d, item))) {
                b.pick_from(&path, item, Kind::U16, &items);
                twice(&mut b, &path, at, item);
            } else {
                b.info(&path, "Other");
            }
        }
    }
    for i in 0..15 {
        let at = TOWN + VILLAGERS + i * VILLAGER_LEN;
        let Some(name) = be16(d, at).checked_sub(0xe000).and_then(|n| names.get(usize::from(n))) else { continue };
        b.info(&["Villagers", name, "Name"], *name);
        for memory in (0..7).map(|m| at + 0x10 + m * MEMORY_LEN) {
            // A player is known by name, town and both numbers.
            let Some((who, _)) = players.iter().find(|(_, p)| be32(d, *p) != 0 && d[*p..p + 0x14] == d[memory..memory + 0x14]) else { continue };
            let label = format!("Friendship with {who}");
            let path = ["Villagers", *name, label.as_str()];
            b.ranged(&path, memory + FRIENDSHIP, Kind::I8, -128, 127);
            if same(at, 2) {
                twice(&mut b, &path, memory, memory + FRIENDSHIP);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Against(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up town with one player and one villager.
#[cfg(test)]
pub(crate) fn sample() -> Vec<u8> {
    let mut d = vec![0; SIZE];
    d[..6].copy_from_slice(b"GAFE01");
    let town = &mut d[TOWN..TOWN + TOWN_LEN];
    town[4..8].copy_from_slice(b"GAFE");
    let id = b"Maple\xc3  Rivers  \xf0\x01\x30\x02";
    let me = &mut town[PLAYERS..PLAYERS + PLAYER_LEN];
    me[..0x14].copy_from_slice(id);
    me[0x68..0x6c].copy_from_slice(&[0x22, 0x02, 0x28, 0x00]);
    me[0x8c..0x94].copy_from_slice(&[0, 0, 4, 0xd2, 0, 0, 0x4d, 0x58]);
    me[0x1086] = 1;
    let villager = &mut town[VILLAGERS..VILLAGERS + VILLAGER_LEN];
    villager[..2].copy_from_slice(&[0xe0, 0x0b]);
    villager[0x10..0x24].copy_from_slice(id);
    villager[0x10 + FRIENDSHIP] = 12;
    d.copy_within(TOWN..TOWN + TOWN_LEN, TOWN + TOWN_LEN);
    let blank = vec![0; SIZE];
    fix(&mut d, &blank);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_goes_to_both_copies() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["General"]["Town"], "Rivers");
        assert_eq!(doc.view["Players"]["Player 1"]["Name"], "Maple");
        assert_eq!(doc.view["Players"]["Player 1"]["Bells"], 1234);
        assert_eq!(doc.view["Pockets"]["Player 1"]["Slot 1"], "Shovel");
        assert_eq!(doc.view["Pockets"]["Player 1"]["Slot 2"], "Other");
        assert_eq!(doc.view["Villagers"]["Tom"]["Friendship with Player 1"], 12);
        doc.set("/Players/Player 1/Bells", 99_999.into()).unwrap();
        doc.set("/Pockets/Player 1/Slot 1", "Golden Shovel".into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert!(looks(&new));
        assert_eq!(new[TOWN..TOWN + TOWN_LEN], new[TOWN + TOWN_LEN..]);
        assert_eq!(parse(&new).unwrap().view["Players"]["Player 1"]["Bells"], 99_999);
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Animal Crossing", &sample(), 40);
    }
}
