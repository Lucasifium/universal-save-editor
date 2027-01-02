//! What the data files of an RPG Maker game say: the names of its items, skills, maps and switches.

use std::collections::BTreeMap;

/// What a carried thing is, by the list it is kept in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Item,
    Weapon,
    Armor,
}

/// One entry of the game's database.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub name: String,
    /// Items: 1 is an ordinary item that is used up. Armor: the part of the body it goes on. In
    /// 2000 and 2003, the item's type.
    pub kind: i64,
    /// Characters and classes that hold a second weapon where the shield goes.
    pub two_weapons: bool,
    /// Characters: the highest level.
    pub max_level: i64,
    /// Classes (or characters): (level, skill) learned on the way up.
    pub learns: Vec<(i64, i64)>,
    /// What each level costs, in the engine's own four or three numbers.
    pub curve: Vec<f64>,
}

pub type Table = BTreeMap<i64, Entry>;

/// What the game's data files say, for the names on the screen.
#[derive(Clone, Debug, Default)]
pub struct Db {
    pub items: Table,
    pub weapons: Table,
    pub armors: Table,
    pub skills: Table,
    pub classes: Table,
    pub actors: Table,
    pub maps: Table,
    pub switches: BTreeMap<i64, String>,
    pub variables: BTreeMap<i64, String>,
    /// Parts of the body, by the number armor gives.
    pub parts: BTreeMap<i64, String>,
    /// 2003, whose characters level on another curve than 2000's.
    pub is_2003: bool,
    /// From an `RPG_RT.ldb`, where one numbering covers items, weapons and armor.
    pub is_lcf: bool,
}

impl Db {
    /// The name of a carried or worn thing.
    pub fn name(&self, kind: Kind, id: i64) -> Option<&str> {
        self.table(kind).get(&id).or_else(|| self.items.get(&id).filter(|_| self.is_lcf)).map(|e| e.name.as_str())
    }
    /// Whether item `id` is an ordinary one that is used up (never a key item).
    pub fn ordinary(&self, id: i64) -> bool {
        self.items.get(&id).is_some_and(|e| if self.is_lcf { matches!(e.kind, 6 | 8) } else { e.kind == 1 })
    }
    pub fn table(&self, kind: Kind) -> &Table {
        match kind {
            Kind::Item => &self.items,
            Kind::Weapon => &self.weapons,
            Kind::Armor => &self.armors,
        }
    }
}
