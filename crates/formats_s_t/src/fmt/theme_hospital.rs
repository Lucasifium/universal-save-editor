//! Theme Hospital saves (`<name>.h1` to `.h8`): the state of the level as the game keeps it in
//! memory, always 420,314 bytes. The balance stands after the bank statement, which begins with
//! the balance from before its oldest entry.

use super::fields::{open_to, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Theme Hospital save";
const SIZE: usize = 420_314;
/// The balance before the first of the statement's entries, each an amount, type, day and month.
const STATEMENT: usize = 398_619;
const ENTRIES: usize = 50;
const BALANCE: usize = 400_021;
/// In the first player's record: the loan, then the most that can be borrowed (a third of the
/// hospital's value plus 10,000).
const LOAN: usize = 400_029;
const LOAN_LIMIT: usize = 400_033;

const MONEY_MOST: i64 = open_to(99_999_999);

fn le(d: &[u8], at: usize) -> i64 {
    i32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes")).into()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE
        && d[0] == 3
        && d[3..].starts_with(b"FULL\0")
        && (0..ENTRIES).all(|i| {
            let entry = STATEMENT + 4 + 8 * i;
            d[entry + 5] <= 31 && d[entry + 6] <= 12
        })
        && le(d, BALANCE).abs() < 100_000_000
        && (0..100_000_000).contains(&le(d, LOAN))
        && (0..100_000_000).contains(&le(d, LOAN_LIMIT))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Theme Hospital save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Hospital", "Loan"], le(d, LOAN));
    b.info(&["Hospital", "Loan limit"], le(d, LOAN_LIMIT));
    // A hospital in debt keeps its balance until it is changed.
    b.ranged(&["Hospital", "Money"], BALANCE, Kind::I32, le(d, BALANCE).min(0), MONEY_MOST.max(le(d, BALANCE)));
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_changes_and_a_debt_opens() {
        let mut d = vec![0; SIZE];
        d[..8].copy_from_slice(b"\x03\0\x46FULL\0");
        d[LOAN_LIMIT..LOAN_LIMIT + 4].copy_from_slice(&30_000i32.to_le_bytes());
        d[LOAN..LOAN + 4].copy_from_slice(&10_000i32.to_le_bytes());
        d[BALANCE..BALANCE + 4].copy_from_slice(&(-500i32).to_le_bytes());
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Hospital/Loan").unwrap(), 10_000);
        assert!(doc.set("/Hospital/Money", 5_000_000_000i64.into()).is_err());
        doc.set("/Hospital/Money", 999_999.into()).unwrap();
        d[BALANCE..BALANCE + 4].copy_from_slice(&999_999i32.to_le_bytes());
        assert_eq!(doc.to_bytes().unwrap(), d);
        d[STATEMENT + 4 + 5] = 32;
        assert!(!looks(&d));
    }
}
