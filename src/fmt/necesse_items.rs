//! Necesse's items: the game's id, a readable name, and the group it is offered in when adding
//! items (0 for things that only stand in the world, such as ore still in the rock).

use crate::i18n::tx;
use std::sync::OnceLock;

/// The groups, by the number in `items`.
pub const GROUPS: [&str; 12] = [
    "",
    tx("Materials"),
    tx("Weapons"),
    tx("Ammo"),
    tx("Armor and clothing"),
    tx("Tools"),
    tx("Potions"),
    tx("Food"),
    tx("Seeds and saplings"),
    tx("Furniture"),
    tx("Building"),
    tx("Other"),
];

/// Id, name and group of every item, sorted by id.
pub fn items() -> &'static [(&'static str, &'static str, u8)] {
    static ITEMS: OnceLock<Vec<(&str, &str, u8)>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        let row = |l: &'static str| {
            let mut c = l.split('\t');
            Some((c.next()?, c.next()?, c.next()?.parse().ok()?))
        };
        crate::packed_text!("fmt/data/necesse_items.tsv").lines().filter_map(row).collect()
    })
}

/// The item's name; one this list doesn't know keeps the game's id.
pub fn name(id: &str) -> &str {
    items().binary_search_by(|x| x.0.cmp(id)).map_or(id, |i| items()[i].1)
}

/// The most of an item that is added at once: one of each thing that is worn or wielded.
pub fn most(group: u8) -> i64 {
    if matches!(GROUPS[group as usize], "Weapons" | "Armor and clothing" | "Tools" | "Other") { 1 } else { 100 }
}

#[cfg(test)]
mod tests {
    #[test]
    fn items_are_sorted_and_named_once() {
        let mut names: Vec<&str> = super::items().iter().map(|x| x.1).collect();
        assert!(super::items().windows(2).all(|w| w[0].0 < w[1].0));
        names.sort_unstable();
        assert!(names.windows(2).all(|w| w[0] != w[1]));
        assert_eq!(super::name("goldbar"), "Gold bar");
        assert_eq!(super::name("newthing"), "newthing");
    }
}
