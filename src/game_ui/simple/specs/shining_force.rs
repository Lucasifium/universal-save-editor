//! Shining Force (Genesis): the party of every save slot in use, one character per row.

use crate::i18n::tx;
use super::super::{Section, Spec, Table};

const CHARACTERS: &[(&str, &str)] = &[("Place", "/Place"), ("Class", "/Class"), ("Level", "/Level"), ("Experience", "/Experience"), ("HP", "/HP"), ("Max HP", "/Max HP"), ("MP", "/MP"), ("Max MP", "/Max MP"), ("Base attack", "/Attack"), ("Base defense", "/Defense"), ("Base agility", "/Agility"), ("Base move", "/Move"), ("Critical", "/Critical")];
const EQUIPMENT: &[(&str, &str)] = &[("Item 1", "/Item 1"), ("Item 2", "/Item 2"), ("Item 3", "/Item 3"), ("Item 4", "/Item 4"), ("Spell 1", "/Spell 1"), ("Spell 2", "/Spell 2"), ("Spell 3", "/Spell 3"), ("Spell 4", "/Spell 4")];

pub const SHINING_FORCE: Spec = Spec {
    name: "Shining Force",
    tab: "Party",
    accent: (170, 70, 60),
    kind: Some(crate::fmt::shiningforce::KIND),
    markers: &[],
    subtitle: tx("Gold, the squad, every character's stats, items and spells for all three slots."),
    place: tx("The battery save of the Genesis game."),
    note: "",
    tiles: &[],
    sections: &[
        Section { title: "Slot 1", rows: &[("Chapter", "/Slot 1/Status/Chapter"), ("Gold", "/Slot 1/Status/Gold")] },
        Section { title: "Slot 2", rows: &[("Chapter", "/Slot 2/Status/Chapter"), ("Gold", "/Slot 2/Status/Gold")] },
        Section { title: "Slot 3", rows: &[("Chapter", "/Slot 3/Status/Chapter"), ("Gold", "/Slot 3/Status/Gold")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Slot 1: characters", path: "/Slot 1/Characters", name: &[], only: &[], names: &[], cols: CHARACTERS },
        Table { title: "Slot 1: items and magic", path: "/Slot 1/Equipment", name: &[], only: &[], names: &[], cols: EQUIPMENT },
        Table { title: "Slot 2: characters", path: "/Slot 2/Characters", name: &[], only: &[], names: &[], cols: CHARACTERS },
        Table { title: "Slot 2: items and magic", path: "/Slot 2/Equipment", name: &[], only: &[], names: &[], cols: EQUIPMENT },
        Table { title: "Slot 3: characters", path: "/Slot 3/Characters", name: &[], only: &[], names: &[], cols: CHARACTERS },
        Table { title: "Slot 3: items and magic", path: "/Slot 3/Equipment", name: &[], only: &[], names: &[], cols: EQUIPMENT },
    ],
};
