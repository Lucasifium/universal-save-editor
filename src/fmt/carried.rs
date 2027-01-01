//! What adventure games share: a list of the items the player can have, each either carried or
//! not. For saves that keep the bag as a list, so that a change adds or takes out an entry.

use super::fields::Builder;

pub const CARRIED: &str = "Carried";
pub const AWAY: &str = "Not carried";

/// Shows an item with its place. `tag` comes back to the format's `Post` step on a change.
pub fn offer(b: &mut Builder, item: &str, have: bool, tag: String) {
    b.option_at(&["Inventory", item, "Where"], vec![AWAY.into(), CARRIED.into()], usize::from(have), tag);
}

/// Brings a list of what is carried in line with the changes, new items last. `id` reads the
/// entry an item has in the list from the tag it was offered with.
pub fn apply<T: PartialEq>(bag: &mut Vec<T>, picks: &[(std::sync::Arc<str>, String)], id: impl Fn(&str) -> Option<T>) -> Result<(), String> {
    for (tag, place) in picks {
        let item = id(tag).ok_or(problem!(Layout, "this item is not known"))?;
        bag.retain(|have| *have != item);
        if place == CARRIED {
            bag.push(item);
        }
    }
    Ok(())
}
