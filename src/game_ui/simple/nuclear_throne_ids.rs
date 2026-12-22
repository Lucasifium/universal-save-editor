//! Nuclear Throne: the mutants with the weapon each starts with, and the crowns in the save's
//! order (from ntunlock, see THIRD_PARTY_NOTICES.md).

pub const MUTANTS: [(&str, &str, i64); 12] = [
    ("charData_1", "Fish", 1),
    ("charData_2", "Crystal", 1),
    ("charData_3", "Eyes", 1),
    ("charData_4", "Melting", 1),
    ("charData_5", "Plant", 1),
    ("charData_6", "Y.V.", 39),
    ("charData_7", "Steroids", 1),
    ("charData_8", "Robot", 1),
    ("charData_9", "Chicken", 46),
    ("charData_10", "Rebel", 1),
    ("charData_11", "Horror", 1),
    ("charData_12", "Rogue", 81),
];

/// The first two places in a mutant's list stand for no crown.
pub const FIRST_CROWN: usize = 2;
pub const CROWNS: [&str; 12] = ["Death", "Life", "Haste", "Guns", "Hatred", "Blood", "Destiny", "Love", "Luck", "Curses", "Risk", "Protection"];
