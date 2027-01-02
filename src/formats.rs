//! Opening and writing saves (`reader::formats`), with the editors of this program known to the reader: it asks whether a
//! save has one when a file holds several saves, and when it decides which values to offer.

pub use reader::formats::*;

#[cfg(test)]
pub fn decode(raw: &[u8]) -> Decoded {
    decode_with(raw, &Options::default())
}

pub fn decode_with(raw: &[u8], opts: &Options) -> Decoded {
    know_screens();
    reader::formats::decode_with(raw, opts)
}

pub fn know_screens() {
    base::screens::install(|kind, root| crate::game_ui::detect(kind, root).is_some());
}
