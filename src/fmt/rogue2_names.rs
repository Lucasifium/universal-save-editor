//! Names of the heir's class, gear and traits in Rogue Legacy 2, by the number the save stores.
//! From Tormak9970/Rogue-Legacy-Save-Editor (GPL-3.0).

/// `ClassType`.
pub const CLASSES: &[(i64, &str)] = &[
    (40, "Assassin"), (210, "Astromancer"), (20, "Barbarian"), (200, "Bard"), (150, "Boxer"), (140, "Chef"), (160, "Dragon Lancer"), (50, "Duelist"), (170, "Gunslinger"), (10, "Knight"), (30, "Mage"), (190, "Pirate"), (90, "Ranger"), (180, "Ronin"), (70, "Valkyrie"),
];

/// `Weapon`.
pub const WEAPONS: &[(i64, &str)] = &[
    (40, "Axe"), (61, "Bag of Spoons"), (55, "Ballistic Bow"), (50, "Bow"), (68, "Boxing Gloves"), (80, "Cannon"), (128, "Celestial Sceptre"), (120, "Charge Lance"), (122, "Charon Scythe"), (66, "Dual Blades"), (53, "Electric Lute"), (126, "Enkindled Gauntlets"), (30, "Fauchard"), (60, "Frying Pan"), (41, "Hephaestus' Hammer"), (124, "Katana"), (54, "Kinetic Revolver"), (127, "Lute"), (62, "Pizza"), (90, "Sabre"), (20, "Sword"), (70, "Wand of Blasting"),
];

/// `Talent`.
pub const TALENTS: &[(i64, &str)] = &[
    (342, "Bastion"), (290, "Combat Roll"), (347, "Comet Form"), (305, "Crescendo"), (325, "Deflect"), (344, "Immortal Kotetsu"), (240, "Ivy Canopy"), (340, "Knockout Punch"), (294, "Makeshift Explosive"), (260, "Obscura"), (346, "Pirate Ship"), (200, "Shield"), (210, "Shout"), (225, "Stew"),
];

/// `Spell`.
pub const SPELLS: &[(i64, &str)] = &[
    (162, "Blaze Bellow"), (140, "Fireball"), (155, "Flame Barrier"), (189, "Freeze Strike"), (187, "Fungal Spread"), (183, "Gravity Beam"), (185, "Lightning Strike"), (181, "Magic 8 Ball"), (145, "Magma Mass"), (141, "Poison Bomb"), (184, "Prismatic Spectrum"), (178, "Searing Shot"), (180, "Shockwave"), (156, "Tesla Spike"), (186, "White Star"), (160, "Wind Shield"),
];

/// `TraitOne` and `TraitTwo`; 0 is no trait.
pub const TRAITS: &[(i64, &str)] = &[
    (260, "Aerodynamic"), (342, "Alexithymia"), (830, "Algesia"), (10000, "Antique"), (280, "Bookish"), (820, "Cartographer"), (360, "Charismatic"), (10, "Colorblind"), (270, "Combative"), (880, "Compulsive Gambling"), (900, "Compulsive Hoarding"), (990, "Contrarian"), (340, "Crippling Intellect"), (570, "Disattuned"), (462, "Dissociative Agnosia"), (70, "Dwarfism"), (860, "Dyspraxia"), (95, "Ectomorph"), (343, "Emotional Dysregularity"), (90, "Endomorph"), (960, "Exploding Casket Syndrome"), (341, "FMF Fan"), (520, "Gigantism"), (850, "Hero Complex"), (410, "Histrionic"), (470, "Hollow Bones"), (890, "Hypercoagulation"), (290, "Hypergonadism"), (230, "IIB Muscle Fibers"), (870, "Masochist"), (920, "Methemoglobinemia"), (140, "Muscle Weakness"), (150, "OCD"), (190, "Osteogenesis Imperfecta"), (210, "Pacifist"), (510, "Panic Attacks"), (950, "Paranoid"), (930, "Perfectionist"), (460, "Puritan"), (345, "Spelunker"), (740, "Super IBS"), (220, "Superfluid"), (780, "Vampirism"), (550, "Vegan"),
];
