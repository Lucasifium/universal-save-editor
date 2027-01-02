//! Ninja Gaiden 4's `SlotData_<slot>.dat`: a header with the slot's name, then what the player
//! carries, 40 bytes for each kind of thing: a count, a number, and how many came as a bonus.

use super::super::bytes::{le32, le32_or_0};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Ninja Gaiden 4 save";
const SIZE: usize = 0x508;
const ITEMS: usize = 0x514;
const ITEM: usize = 40;
const MOST_KINDS: usize = 512;
const MOST_ITEMS: i64 = 99;
const MOST_MONEY: i64 = 999_999;
const LIFE: u32 = 1;
const DIVINE_LIFE: u32 = 2;
const COINS: u32 = 9;
const WEAPON_XP: u32 = 10;
/// The kinds that pile up. The rest are gear, moves and story items, of which there is one.
const PILES: [u32; 13] = [LIFE, DIVINE_LIFE, 3, 4, 5, 6, 7, 8, 100, 101, 104, 105, 106];

pub fn looks(d: &[u8]) -> bool {
    d.len() > ITEMS + ITEM && le32(d, 0) == 1 && d[4..].starts_with(b"Game Slot") && d[14..].starts_with(b" Data\0") && (le32(d, SIZE) as usize) < d.len()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    for at in (ITEMS..).step_by(ITEM).take(MOST_KINDS) {
        let (count, id) = (le32_or_0(d, at), le32_or_0(d, at + 4));
        if id == 0 {
            break;
        }
        let money = match id {
            COINS => "NinjaCoin",
            WEAPON_XP => tx("Weapon EXP"),
            _ => {
                if PILES.contains(&id) {
                    let name = match id {
                        LIFE => "Life Elixir".to_string(),
                        DIVINE_LIFE => "Divine Life Elixir".to_string(),
                        _ => format!("Item {id}"),
                    };
                    b.ranged(&["Items", &name, tx("Count")], at, Kind::U32, 0, MOST_ITEMS.max(count.into()));
                }
                continue;
            }
        };
        b.ranged(&["Player", money], at, Kind::U32, 0, MOST_MONEY.max(count.into()));
    }
    if b.is_empty() {
        return Err(ODD.into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 0x2000];
        d[0] = 1;
        d[4..19].copy_from_slice(b"Game Slot0 Data");
        d[SIZE + 1] = 0x10;
        for (i, (count, id)) in [(5u32, LIFE), (3, 4), (50_000, COINS), (700, WEAPON_XP), (1, 201)].into_iter().enumerate() {
            let at = ITEMS + i * ITEM;
            d[at..at + 4].copy_from_slice(&count.to_le_bytes());
            d[at + 4..at + 8].copy_from_slice(&id.to_le_bytes());
        }
        d
    }

    #[test]
    fn coins_and_items() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Items"].as_object().unwrap().len(), 2);
        doc.set("/Player/NinjaCoin", 999_999.into()).unwrap();
        doc.set("/Items/Item 4/Count", 99.into()).unwrap();
        assert!(doc.set("/Items/Life Elixir/Count", 100.into()).is_err());
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&back.view["Player"]["NinjaCoin"], &back.view["Player"]["Weapon EXP"]), (&999_999.into(), &700.into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SlotData_0.dat", &sample(), 30);
    }
}
