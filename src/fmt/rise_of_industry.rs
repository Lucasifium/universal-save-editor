//! Rise of Industry saves, once unpacked (see `lz4net`): a .NET head with the name of the save,
//! then every object of the world. The balances of all companies are one block: how many there
//! are, then the id of each and its money. The company of the player is the one whose parts
//! follow the object `HumanPlayer`.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use crate::tree::TreeDoc;

pub const KIND: &str = "Rise of Industry save";

/// The .NET head, after the four bytes of its size (which changes with the name of the save).
pub const HEAD: &[u8] = &[0, 1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF];
const HEADER: &[u8] = b"ProjectAutomata.SavegameHeader";
const PLAYER: &[u8] = b"ProjectAutomata.HumanPlayer, ";
/// The first of the parts of a company, with the length of its name before it.
const PURSE: &[u8] = b"bProjectAutomata.MoneyAgent, ";
const FREE: &[u8] = b"\x0E_infiniteMoney\0[";
const BALANCES: &[u8] = b"\x09_balances\0";
/// The block of bytes in the .NET object that holds the balances.
const BLOCK: &[u8] = &[15, 4, 0, 0, 0];
/// The id of a company and its money.
const ENTRY: usize = 24;

pub fn looks(d: &[u8]) -> bool {
    d.get(4..).is_some_and(|d| d.starts_with(HEAD)) && d[..d.len().min(256)].windows(HEADER.len()).any(|w| w == HEADER)
}

/// Where `what` next ends, from `at`.
fn past(d: &[u8], at: usize, what: &[u8]) -> Option<usize> {
    Some(at + memchr::memmem::find(d.get(at..)?, what)? + what.len())
}

fn fields(d: &[u8]) -> Option<(usize, usize)> {
    let purse = past(d, past(d, 0, PLAYER)?, PURSE)? - PURSE.len();
    // The id of the company, and how many parts it has.
    let id = d.get(purse.checked_sub(20)?..purse - 4)?;
    let kind = past(d, purse, FREE)?;
    let free = kind + usize::from(d[kind - 1]);
    let block = past(d, past(d, 0, BALANCES)?, BLOCK)?;
    let count = u32_at(d, block + 5)? as usize;
    let first = block + 9;
    let entries = d.get(first..first.checked_add(count.checked_mul(ENTRY)?)?)?;
    let at = entries.chunks_exact(ENTRY).position(|e| e.starts_with(id))?;
    (*d.get(free)? < 2).then_some((first + at * ENTRY + 16, free))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (money, free) = fields(d).ok_or(problem!(NoPlayer, "the company of the player was not found in this Rise of Industry save"))?;
    let mut b = Builder::new(d);
    b.field(&["Company", "Money"], money, Kind::F64Int);
    b.field(&["Company", "Unlimited money"], free, Kind::B8);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = [&[17, 2, 0, 0], HEAD, &[0; 30], HEADER, &[0; 40]].concat();
        let (rival, own) = ([3u8; 16], [9u8; 16]);
        for (id, player) in [(rival, false), (own, true)] {
            d.extend(if player { PLAYER } else { b"ProjectAutomata.AiPlayer, " });
            d.extend([&id[..], &12u32.to_le_bytes(), PURSE, FREE, &[b'x'; 91], &[0], b"tail"].concat());
        }
        d.extend([BALANCES, b"text", BLOCK, &53u32.to_le_bytes(), &[2], &2u32.to_le_bytes()].concat());
        for (id, money) in [(rival, 5.0f64), (own, 1500.0)] {
            d.extend([&id[..], &money.to_le_bytes()].concat());
        }
        d
    }

    #[test]
    fn the_money_is_that_of_the_player() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(*t.view, json!({"Company": {"Money": 1500, "Unlimited money": false}}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Company/Money", json!(2_000_000)).unwrap();
        t.set("/Company/Unlimited money", json!(true)).unwrap();
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(*back.view, json!({"Company": {"Money": 2_000_000, "Unlimited money": true}}));
        for end in 0..d.len() {
            assert!(parse(&d[..end]).is_err());
        }
    }
}
