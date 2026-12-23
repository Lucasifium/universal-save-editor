//! Monster Hunter Wilds item facts and decoration names by the ids the save keeps.
//!
//! Item ids are `app.ItemDef.ID_Fixed`, decoration ids `app.EquipDef.ACCESSORY_ID`. The tables come
//! from mhdb-wilds-data (GPL-3.0); the decoration ids are matched to it through the enum tables of
//! ree-save-editor (GPL-3.0).

use super::mhrise_names::Item;
use std::sync::OnceLock;

pub fn items() -> &'static [Item] {
    static ITEMS: OnceLock<Vec<Item>> = OnceLock::new();
    ITEMS.get_or_init(|| super::mhrise_names::read_items(crate::packed_text!("fmt/data/mhwilds_items.tsv")))
}

pub fn item(id: i64) -> Option<&'static Item> {
    let id = u32::try_from(id).ok()?;
    items().binary_search_by_key(&id, |i| i.id).ok().map(|i| &items()[i])
}

/// `(decoration id, name)`, in id order.
pub fn decorations() -> &'static [(i64, &'static str)] {
    static DECORATIONS: OnceLock<Vec<(i64, &'static str)>> = OnceLock::new();
    DECORATIONS.get_or_init(|| {
        crate::packed_text!("fmt/data/mhwilds_decorations.tsv")
            .lines()
            .filter_map(|l| {
                let (id, name) = l.split_once('\t')?;
                Some((id.parse().ok()?, name))
            })
            .collect()
    })
}
