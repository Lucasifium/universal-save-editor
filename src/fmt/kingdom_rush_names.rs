//! Kingdom Rush: the upgrades of Alliance, which its saves keep by number.

/// `(tree, [(number, name)])`.
pub const UPGRADES: &[(&str, &[(i64, &str)])] = &[
    ("towers", &[(1, "War Rations"), (2, "Wise Investment"), (3, "Scoping Mechanism"), (4, "Golden Time"), (5, "Royal Training"), (6, "Favorite Customer"), (7, "Improved Formulas"), (8, "Keen Accuracy")]),
    ("heroes", &[(1, "Desperate Effort"), (2, "Lone Wolves"), (3, "Visual Learning"), (4, "Unlimited Vigor"), (5, "Lethal Focus"), (6, "Nimble Physique"), (7, "Limit Pushing")]),
    ("reinforcements", &[(1, "Master Blacksmiths"), (2, "Intense Workout"), (3, "Rebel Militia"), (4, "Shadow Archer"), (5, "Thorny Armor"), (6, "Night Veil"), (7, "Power Trio"), (8, "Power Trio (Dark Army)")]),
    ("alliance", &[(1, "Courageous Stand"), (2, "Merciless"), (3, "Friends of the Crown"), (4, "Shady Company"), (5, "Shared Reserves"), (6, "Flux Altering Coils"), (7, "Seal of Punishment"), (8, "Display of True Might (Linirea)"), (9, "Display of True Might (Dark Army)")]),
];
