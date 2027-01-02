//! `reader::edit_fuzz`, with the editors of this program known to the reader.

pub use reader::edit_fuzz::{shape, Marks};

#[track_caller]
pub fn edits_hold(name: &str, raw: &[u8], runs: u64) {
    crate::formats::know_screens();
    reader::edit_fuzz::edits_hold(name, raw, runs);
}

#[test]
#[ignore]
fn edit_fuzz() {
    crate::formats::know_screens();
    reader::edit_fuzz::sweep();
}
