//! Final Fantasy IX item names, in item-id order (id 255 is an empty slot), as listed in
//! the Memoria engine's item table (MIT licence).

pub const ITEMS: [&str; 255] = [
    "Hammer", "Dagger", "Mage Masher", "Mythril Dagger", "Gladius", "Zorlin Shape", "Orichalcon", "Butterfly Sword",
    "The Ogre", "Exploda", "Rune Tooth", "Angel Bless", "Sargatanas", "Masamune", "The Tower", "Ultima Weapon",
    "Broadsword", "Iron Sword", "Mythril Sword", "Blood Sword", "Ice Brand", "Coral Sword", "Diamond Sword", "Flame Saber",
    "Rune Blade", "Defender", "Save the Queen", "Ultima Sword", "Excalibur", "Ragnarok", "Excalibur II", "Javelin",
    "Mythril Spear", "Partisan", "Ice Lance", "Trident", "Heavy Lance", "Obelisk", "Holy Lance", "Kain's Lance",
    "Dragon's Hair", "Cat's Claws", "Poison Knuckles", "Mythril Claws", "Scissor Fangs", "Dragon's Claws", "Tiger Fangs", "Avenger",
    "Kaiser Knuckles", "Duel Claws", "Rune Claws", "Air Racket", "Multina Racket", "Magic Racket", "Mythril Racket", "Priest's Racket",
    "Tiger Racket", "Rod", "Mythril Rod", "Stardust Rod", "Healing Rod", "Asura's Rod", "Wizard Rod", "Whale Whisker",
    "Golem's Flute", "Lamia's Flute", "Fairy Flute", "Hamelin", "Siren's Flute", "Angel Flute", "Mage Staff", "Flame Staff",
    "Ice Staff", "Lightning Staff", "Oak Staff", "Cypress Pile", "Octagon Rod", "High Mage Staff", "Mace of Zeus", "Fork",
    "Needle Fork", "Mythril Fork", "Silver Fork", "Bistro Fork", "Gastro Fork", "Pinwheel", "Rising Sun", "Wing Edge",
    "Wrist", "Leather Wrist", "Glass Armlet", "Bone Wrist", "Mythril Armlet", "Magic Armlet", "Chimera Armlet", "Egoist's Armlet",
    "N-Kai Armlet", "Jade Armlet", "Thief Gloves", "Dragon Wrist", "Power Wrist", "Bracer", "Bronze Gloves", "Silver Gloves",
    "Mythril Gloves", "Thunder Gloves", "Diamond Gloves", "Venetia Shield", "Defense Gloves", "Genji Gloves", "Aegis Gloves", "Gauntlets",
    "Leather Hat", "Straw Hat", "Feather Hat", "Steepled Hat", "Headgear", "Magus Hat", "Bandana", "Mage's Hat",
    "Lamia's Tiara", "Ritual Hat", "Twist Headband", "Mantra Band", "Dark Hat", "Green Beret", "Black Hood", "Red Hat",
    "Golden Hairpin", "Coronet", "Flash Hat", "Adaman Hat", "Thief Hat", "Holy Miter", "Golden Skullcap", "Circlet",
    "Rubber Helm", "Bronze Helm", "Iron Helm", "Barbut", "Mythril Helm", "Gold Helm", "Cross Helm", "Diamond Helm",
    "Platinum Helm", "Kaiser Helm", "Genji Helmet", "Grand Helm", "Aloha T-shirt", "Leather Shirt", "Silk Shirt", "Leather Plate",
    "Bronze Vest", "Chain Plate", "Mythril Vest", "Adaman Vest", "Magician Cloak", "Survival Vest", "Brigandine", "Judo Uniform",
    "Power Vest", "Gaia Gear", "Demon's Vest", "Minerva's Plate", "Ninja Gear", "Dark Gear", "Rubber Suit", "Brave Suit",
    "Cotton Robe", "Silk Robe", "Magician Robe", "Glutton's Robe", "White Robe", "Black Robe", "Light Robe", "Robe of Lords",
    "Tin Armor", "Bronze Armor", "Linen Cuirass", "Chain Mail", "Mythril Armor", "Plate Mail", "Gold Armor", "Shield Armor",
    "Demon's Mail", "Diamond Armor", "Platina Armor", "Carabini Mail", "Dragon Mail", "Genji Armor", "Maximillian", "Grand Armor",
    "Desert Boots", "Magician Shoes", "Germinas Boots", "Sandals", "Feather Boots", "Battle Boots", "Running Shoes", "Anklet",
    "Power Belt", "Black Belt", "Glass Buckle", "Madain's Ring", "Rosetta Ring", "Reflect Ring", "Coral Ring", "Promist Ring",
    "Rebirth Ring", "Protect Ring", "Pumice Piece", "Pumice", "Yellow Scarf", "Gold Choker", "Fairy Earrings", "Angel Earrings",
    "Pearl Rouge", "Pearl Armlet", "Cachusha", "Barette", "Extension", "Ribbon", "Maiden Prayer", "Ancient Aroma",
    "Garnet", "Amethyst", "Aquamarine", "Diamond", "Emerald", "Moonstone", "Ruby", "Peridot",
    "Sapphire", "Opal", "Topaz", "Lapis Lazuli", "Potion", "Hi-Potion", "Ether", "Elixir",
    "Phoenix Down", "Echo Screen", "Soft", "Antidote", "Eye Drops", "Magic Tag", "Vaccine", "Remedy",
    "Annoyntment", "Phoenix Pinion", "Dark Matter", "Gysahl Greens", "Dead Pepper", "Tent", "Ore",
];

/// What each of the eight can learn, in the order the save keeps their AP: (the AP it takes, the
/// name). From the Memoria engine's ability tables (MIT licence). Beatrix and the stage crew
/// aren't listed.
pub const ABILITIES: [&[(u8, &str)]; 8] = [
    // Zidane
    &[
        (40, "Flee"), (40, "Detect"), (40, "What's That!?"), (35, "Soul Blade"), (50, "Annoy"), (55, "Sacrifice"), (85, "Lucky Seven"),
        (100, "Thievery"), (95, "Auto-Reflect"), (20, "Auto-Float"), (55, "Auto-Haste"), (25, "Auto-Regen"), (130, "Auto-Life"), (40, "HP+20%"),
        (30, "Accuracy+"), (30, "Distract"), (170, "Long Reach"), (45, "MP Attack"), (20, "Bird Killer"), (35, "Bug Killer"), (30, "Stone Killer"),
        (45, "Undead Killer"), (25, "Devil Killer"), (30, "Beast Killer"), (25, "Man Eater"), (50, "Master Thief"), (40, "Steal Gil"),
        (35, "Add Status"), (20, "Gamble Defense"), (35, "High Tide"), (70, "Counter attack"), (35, "Protect Girls"), (60, "Eye 4 Eye"), (25, "Body Temp"),
        (40, "Alert"), (75, "Level Up"), (95, "Ability Up"), (45, "Flee-Gil"), (30, "Insomniac"), (20, "Antibody"), (35, "Bright Eyes"),
        (85, "Restore HP"), (35, "Jelly"), (30, "Auto-Potion"), (30, "Locomotion"), (25, "Clear Headed"), (65, "Mug"), (40, "Bandit"),
    ],
    // Vivi
    &[
        (25, "Fire"), (50, "Fira"), (75, "Firaga"), (20, "Sleep"), (25, "Blizzard"), (50, "Blizzara"), (85, "Blizzaga"), (20, "Slow"),
        (25, "Thunder"), (50, "Thundara"), (80, "Thundaga"), (25, "Stop"), (35, "Poison"), (40, "Bio"), (70, "Osmose"), (60, "Drain"), (30, "Demi"),
        (55, "Comet"), (45, "Death"), (30, "Break"), (55, "Water"), (95, "Meteor"), (95, "Flare"), (150, "Doomsday"), (70, "Auto-Reflect"),
        (20, "Auto-Float"), (55, "Auto-Haste"), (30, "Auto-Regen"), (70, "Auto-Life"), (30, "MP+20%"), (20, "Healer"), (25, "Add Status"),
        (30, "Reflect-Null"), (110, "Reflectx2"), (115, "Mag Elem Null"), (140, "Half MP"), (25, "High Tide"), (15, "Body Temp"), (30, "Level Up"),
        (55, "Ability Up"), (25, "Insomniac"), (30, "Antibody"), (40, "Loudmouth"), (25, "Jelly"), (90, "Return Magic"), (10, "Auto-Potion"),
        (35, "Locomotion"), (15, "Clear Headed"),
    ],
    // Garnet
    &[
        (20, "Shiva"), (35, "Ifrit"), (30, "Ramuh"), (30, "Atomos"), (30, "Odin"), (40, "Leviathan"), (80, "Bahamut"), (100, "Ark"), (30, "Cure"),
        (50, "Cura"), (155, "Curaga"), (30, "Life"), (25, "Scan"), (15, "Panacea"), (25, "Stona"), (35, "Shell"), (30, "Protect"), (30, "Silence"),
        (40, "Mini"), (20, "Reflect"), (35, "Confuse"), (30, "Berserk"), (40, "Blind"), (20, "Float"), (75, "Auto-Reflect"), (20, "Auto-Float"),
        (55, "Auto-Haste"), (35, "Auto-Regen"), (105, "Auto-Life"), (45, "MP+20%"), (30, "Healer"), (15, "Chemist"), (45, "Reflect-Null"),
        (80, "Concentrate"), (125, "Half MP"), (30, "High Tide"), (25, "Body Temp"), (50, "Level Up"), (60, "Ability Up"), (25, "Insomniac"),
        (15, "Antibody"), (20, "Loudmouth"), (40, "Jelly"), (20, "Auto-Potion"), (30, "Locomotion"), (25, "Clear Headed"), (190, "Boost"),
        (50, "Odin's Sword"),
    ],
    // Steiner
    &[
        (30, "Darkside"), (35, "Minus Strike"), (40, "Iai Strike"), (40, "Power Break"), (30, "Armor Break"), (45, "Mental Break"),
        (25, "Magic Break"), (30, "Charge!"), (30, "Thunder Slash"), (35, "Stock Break"), (70, "Climhazzard"), (60, "Shock"), (95, "Auto-Reflect"),
        (20, "Auto-Float"), (65, "Auto-Haste"), (75, "Auto-Regen"), (155, "Auto-Life"), (20, "HP+10%"), (60, "HP+20%"), (40, "Accuracy+"),
        (30, "Distract"), (200, "Long Reach"), (50, "MP Attack"), (25, "Bird Killer"), (50, "Bug Killer"), (20, "Stone Killer"),
        (30, "Undead Killer"), (30, "Devil Killer"), (55, "Beast Killer"), (20, "Man Eater"), (50, "Add Status"), (20, "Chemist"), (35, "High Tide"),
        (100, "Counter attack"), (20, "Cover"), (35, "Eye 4 Eye"), (35, "Body Temp"), (60, "Alert"), (50, "Level Up"), (70, "Ability Up"),
        (25, "Insomniac"), (35, "Antibody"), (25, "Bright Eyes"), (100, "Restore HP"), (30, "Jelly"), (20, "Auto-Potion"), (35, "Locomotion"),
        (30, "Clear Headed"),
    ],
    // Freya
    &[
        (20, "Lancer"), (40, "Reis's Wind"), (205, "Dragon Breath"), (90, "White Draw"), (30, "Luna"), (25, "Six Dragons"), (40, "Cherry Blossom"),
        (45, "Dragon's Crest"), (95, "Auto-Reflect"), (20, "Auto-Float"), (75, "Auto-Haste"), (25, "Auto-Regen"), (125, "Auto-Life"), (30, "HP+10%"),
        (75, "HP+20%"), (35, "MP+10%"), (30, "Accuracy+"), (25, "Distract"), (210, "Long Reach"), (20, "MP Attack"), (30, "Bird Killer"),
        (25, "Bug Killer"), (20, "Stone Killer"), (20, "Undead Killer"), (70, "Dragon Killer"), (30, "Devil Killer"), (25, "Beast Killer"),
        (20, "Man Eater"), (75, "High Jump"), (25, "Add Status"), (20, "Gamble Defense"), (35, "Chemist"), (20, "High Tide"), (85, "Counter attack"),
        (30, "Cover"), (35, "Eye 4 Eye"), (20, "Body Temp"), (95, "Initiative"), (40, "Level Up"), (65, "Ability Up"), (30, "Insomniac"),
        (15, "Antibody"), (20, "Bright Eyes"), (85, "Restore HP"), (30, "Jelly"), (30, "Auto-Potion"), (25, "Locomotion"), (35, "Clear Headed"),
    ],
    // Quina
    &[
        (1, "Goblin Punch"), (1, "LV5 Death"), (1, "LV4 Holy"), (1, "LV3 Def-less"), (1, "Doom"), (1, "Roulette"), (1, "Aqua Breath"),
        (1, "Mighty Guard"), (1, "Matra Magic"), (1, "Bad Breath"), (1, "Limit Glove"), (1, "1,000 Needles"), (1, "Pumpkin Head"), (1, "Night"),
        (1, "Twister"), (1, "Earth Shake"), (1, "Angel's Snack"), (1, "Frog Drop"), (1, "White Wind"), (1, "Vanish"), (1, "Frost"),
        (1, "Mustard Bomb"), (1, "Magic Hammer"), (1, "Auto-Life (spell)"), (75, "Auto-Reflect"), (40, "Auto-Float"), (70, "Auto-Haste"), (30, "Auto-Regen"),
        (165, "Auto-Life"), (50, "MP+10%"), (60, "Healer"), (35, "Add Status"), (40, "Gamble Defense"), (90, "Half MP"), (250, "High Tide"),
        (55, "Counter attack"), (20, "Body Temp"), (60, "Level Up"), (40, "Ability Up"), (100, "Millionaire"), (40, "Insomniac"), (20, "Antibody"),
        (30, "Loudmouth"), (35, "Jelly"), (80, "Absorb MP"), (30, "Auto-Potion"), (20, "Locomotion"), (25, "Clear Headed"),
    ],
    // Eiko
    &[
        (35, "Carbuncle"), (55, "Fenrir"), (40, "Phoenix"), (120, "Madeen"), (20, "Cure"), (40, "Cura"), (80, "Curaga"), (25, "Regen"), (35, "Life"),
        (90, "Full-Life"), (15, "Panacea"), (25, "Stona"), (80, "Esuna"), (20, "Shell"), (20, "Protect"), (30, "Haste"), (25, "Silence"),
        (35, "Mini"), (25, "Reflect"), (25, "Float"), (35, "Dispel"), (25, "Might"), (50, "Jewel"), (110, "Holy"), (70, "Auto-Reflect"),
        (25, "Auto-Float"), (65, "Auto-Haste"), (35, "Auto-Regen"), (100, "Auto-Life"), (15, "MP+10%"), (50, "MP+20%"), (20, "Healer"),
        (55, "Reflect-Null"), (90, "Concentrate"), (120, "Half MP"), (30, "High Tide"), (20, "Body Temp"), (65, "Level Up"), (55, "Ability Up"),
        (30, "Guardian Mog"), (25, "Insomniac"), (20, "Antibody"), (15, "Loudmouth"), (35, "Jelly"), (30, "Auto-Potion"), (15, "Locomotion"),
        (15, "Clear Headed"), (150, "Boost"),
    ],
    // Amarant
    &[
        (30, "Chakra"), (90, "Spare Change"), (25, "No Mercy"), (25, "Aura"), (20, "Curse"), (35, "Revive"), (50, "Demi Shock"), (40, "Countdown"),
        (85, "Auto-Reflect"), (35, "Auto-Float"), (70, "Auto-Haste"), (35, "Auto-Regen"), (140, "Auto-Life"), (10, "HP+10%"), (40, "HP+20%"),
        (30, "Accuracy+"), (210, "Long Reach"), (60, "MP Attack"), (10, "Bird Killer"), (10, "Bug Killer"), (10, "Stone Killer"),
        (10, "Undead Killer"), (10, "Devil Killer"), (10, "Beast Killer"), (10, "Man Eater"), (40, "Healer"), (20, "Add Status"),
        (35, "Gamble Defense"), (125, "Power Throw"), (30, "Power Up"), (60, "High Tide"), (240, "Counter attack"), (90, "Cover"), (50, "Eye 4 Eye"),
        (30, "Body Temp"), (30, "Alert"), (50, "Level Up"), (80, "Ability Up"), (30, "Flee-Gil"), (20, "Insomniac"), (25, "Antibody"),
        (25, "Bright Eyes"), (75, "Restore HP"), (15, "Jelly"), (170, "Return Magic"), (30, "Auto-Potion"), (20, "Locomotion"), (30, "Clear Headed"),
    ],
];
