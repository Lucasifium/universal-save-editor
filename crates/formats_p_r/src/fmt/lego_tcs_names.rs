//! Names for LEGO Star Wars: The Complete Saga: chapters, characters and extras, by the number
//! the save uses. Taken from the MIT-licensed Archipelago world for the game (see
//! THIRD_PARTY_NOTICES).

/// The level record of each chapter.
pub const CHAPTERS: [(usize, &str); 36] = [
    (0, "1-1 Negotiations"), (1, "1-2 Invasion of Naboo"), (2, "1-3 Escape From Naboo"), (3, "1-4 Mos Espa Pod Race"), (5, "1-5 Retake Theed Palace"),
    (6, "1-6 Darth Maul"), (10, "2-1 Bounty Hunter Pursuit"), (11, "2-2 Discovery on Kamino"), (12, "2-3 Droid Factory"), (13, "2-4 Jedi Battle"),
    (14, "2-5 Gunship Cavalry"), (16, "2-6 Count Dooku"), (20, "3-1 Battle over Coruscant"), (21, "3-2 Chancellor in Peril"),
    (22, "3-3 General Grievous"), (23, "3-4 Defense of Kashyyyk"), (24, "3-5 Ruin of the Jedi"), (25, "3-6 Darth Vader"), (30, "4-1 Secret Plans"),
    (31, "4-2 Through the Jundland Wastes"), (32, "4-3 Mos Eisley Spaceport"), (33, "4-4 Rescue the Princess"), (34, "4-5 Death Star Escape"),
    (35, "4-6 Rebel Attack"), (39, "5-1 Hoth Battle"), (40, "5-2 Escape From Echo Base"), (41, "5-3 Falcon Flight"), (42, "5-4 Dagobah"),
    (43, "5-5 Cloud City Trap"), (44, "5-6 Betrayal over Bespin"), (48, "6-1 Jabba's Palace"), (49, "6-2 The Great Pit of Carkoon"),
    (50, "6-3 Speeder Showdown"), (51, "6-4 The Battle of Endor"), (52, "6-5 Jedi Destiny"), (53, "6-6 Into the Death Star"),
];

/// The level records of the bonus levels that give a gold brick.
pub const BONUS_LEVELS: [(usize, &str); 6] = [
    (4, "Pod Race (Original)"), (15, "Gunship Cavalry (Original)"), (29, "A New Hope"), (57, "New Town"), (58, "Anakin's Flight"), (59, "LEGO City"),
];

/// The bounty hunter missions, in the save's order.
pub const BOUNTIES: [&str; 20] = [
    "Qui-Gon Jinn", "Queen Amidala", "Jar Jar Binks", "Mace Windu", "Kit Fisto", "Luminara", "Ki-Adi Mundi", "Rebel Trooper", "Shaak Ti",
    "Commander Cody", "R2-D2", "Obi-Wan Kenobi", "Chewbacca", "Princess Leia", "Admiral Ackbar", "Yoda", "C-3PO", "Lando Calrissian", "Luke Skywalker",
    "Han Solo",
];

/// Characters and vehicles that can be played in Free Play.
pub const CHARACTERS: [(usize, &str); 149] = [
    (1, "Obi-Wan Kenobi"), (2, "Zam Wesell"), (3, "Anakin's Speeder"), (6, "The Emperor"), (7, "Boba Fett"), (8, "R2-D2"), (9, "Tusken Raider"),
    (10, "Yoda"), (11, "Slave 1"), (12, "C-3PO"), (13, "Rebel Trooper"), (14, "Imperial Officer"), (16, "Chewbacca"), (17, "Gonk Droid"),
    (20, "Stormtrooper"), (22, "Jawa"), (23, "Princess Leia"), (24, "Princess Leia (Hoth)"), (25, "Luke Skywalker (Bespin)"),
    (26, "Luke Skywalker (Endor)"), (27, "Luke Skywalker (Jedi)"), (28, "Luke Skywalker (Tatooine)"), (29, "Luke Skywalker (Stormtrooper)"),
    (32, "Snowspeeder"), (33, "Han Solo"), (34, "Han Solo (Stormtrooper)"), (35, "Lando Calrissian"), (36, "X-wing"), (37, "TIE Fighter"),
    (38, "Millennium Falcon"), (39, "Y-wing"), (40, "Darth Vader"), (45, "Snowtrooper"), (48, "Beach Trooper"), (49, "Death Star Trooper"),
    (50, "TIE Fighter Pilot"), (51, "Sandtrooper"), (53, "Imperial Shuttle Pilot"), (56, "Ben Kenobi"), (57, "Princess Leia (Bespin)"),
    (58, "Rebel Pilot"), (59, "Jango Fett"), (60, "General Grievous"), (61, "Darth Maul"), (62, "Mace Windu"), (63, "Mace Windu (Episode III)"),
    (64, "Grievous' Bodyguard"), (65, "Droideka"), (66, "R4-P17"), (67, "Battle Droid"), (68, "Battle Droid (Commander)"),
    (69, "Battle Droid (Geonosis)"), (70, "Battle Droid (Security)"), (71, "TC-14"), (72, "Wookiee"), (73, "Chancellor Palpatine"),
    (74, "Obi-Wan Kenobi (Episode III)"), (75, "Obi-Wan Kenobi (Jedi Master)"), (76, "Padmé"), (77, "Padmé (Battle)"), (78, "Padmé (Clawed)"),
    (79, "Padmé (Geonosis)"), (80, "Queen Amidala"), (81, "Super Battle Droid"), (82, "Ki-Adi Mundi"), (83, "Kit Fisto"), (84, "Luminara"),
    (85, "Shaak Ti"), (86, "Clone"), (87, "Clone (Episode III)"), (88, "Clone (Episode III, Pilot)"), (89, "Commander Cody"),
    (90, "Clone (Episode III, Swamp)"), (91, "Clone (Episode III, Walker)"), (92, "Disguised Clone"), (93, "Anakin Skywalker (Boy)"),
    (94, "Boba Fett (Boy)"), (95, "Geonosian"), (96, "Anakin Skywalker (Jedi)"), (97, "Anakin Skywalker (Padawan)"), (98, "Captain Panaka"),
    (99, "Jar Jar Binks"), (100, "PK Droid"), (101, "Royal Guard"), (102, "Gamorrean Guard"), (103, "Count Dooku"), (104, "Qui-Gon Jinn"),
    (107, "Rebel Trooper (Hoth)"), (128, "TIE Interceptor"), (129, "Princess Leia (Boushh)"), (131, "Grand Moff Tarkin"), (141, "Han Solo (Skiff)"),
    (142, "Han Solo (Hood)"), (143, "Han Solo (Hoth)"), (156, "Luke Skywalker (Pilot)"), (157, "Luke Skywalker (Dagobah)"), (158, "Ugnaught"),
    (161, "Princess Leia (Slave)"), (162, "Princess Leia (Endor)"), (168, "Stranger 1"), (169, "Stranger 2"), (171, "Greedo"), (172, "Imperial Spy"),
    (182, "TIE Fighter (Darth Vader)"), (185, "Bib Fortuna"), (186, "Skiff Guard"), (190, "Rebel Friend"), (192, "Lobot"), (193, "Bespin Guard"),
    (194, "Imperial Guard"), (195, "Ben Kenobi (Ghost)"), (196, "Palace Guard"), (197, "IG-88"), (198, "Imperial Shuttle"), (199, "Ewok"),
    (201, "Lando (Palace Guard)"), (204, "Luke Skywalker (Hoth)"), (205, "Princess Leia (Prisoner)"), (206, "Han Solo (Endor)"),
    (207, "Captain Antilles"), (209, "TIE Bomber"), (211, "Admiral Ackbar"), (212, "Bossk"), (213, "Dengar"), (221, "Jedi Starfighter (Yellow)"),
    (223, "Wicket"), (225, "4-LOM"), (226, "Anakin Skywalker (Ghost)"), (227, "Yoda (Ghost)"), (254, "Boss Nass"), (259, "Anakin's Pod"),
    (261, "Sebulba's Pod"), (268, "Pit Droid"), (269, "Watto"), (272, "Naboo Starfighter"), (276, "Captain Tarpals"), (277, "Zam's Airspeeder"),
    (280, "Lama Su"), (281, "Taun We"), (285, "Republic Gunship"), (291, "Jedi Starfighter (Red)"), (292, "Droid Trifighter"), (293, "Vulture Droid"),
    (295, "Clone Arcfighter"), (304, "Dexter Jettster"), (314, "R2-Q5"), (315, "Aayla Secura"), (316, "Plo Koon"), (317, "Indiana Jones"),
];

/// The characters in the order of the shop's list of what was bought.
pub const CHARACTER_SHOP: [usize; 89] = [
    17, 100, 67, 70, 68, 65, 276, 254, 101, 76, 269, 268, 61, 2, 304, 86, 280, 281, 95, 69, 81, 59, 94, 84, 82, 83, 85, 315, 316, 103, 64, 60, 72, 87,
    88, 90, 91, 63, 92, 13, 20, 53, 9, 22, 51, 171, 172, 48, 49, 50, 14, 131, 142, 107, 58, 45, 204, 192, 158, 193, 205, 102, 185, 196, 212, 186, 7,
    199, 194, 6, 211, 197, 213, 225, 195, 226, 227, 314, 317, 261, 277, 292, 293, 295, 37, 128, 182, 209, 198,
];

/// The extras, by their bit.
pub const EXTRAS: [(u32, &str); 44] = [
    (0, "Extra Toggle"), (1, "Fertilizer"), (2, "Disguise"), (3, "Daisy Chains"), (4, "Chewbacca Carrying C-3PO"), (5, "Tow Death Star"),
    (6, "Silhouettes"), (7, "Beep Beep"), (8, "Super Gonk"), (9, "Poo Money"), (10, "Walkie Talkie Disable"), (11, "Power Brick Detector"),
    (12, "Super Slap"), (13, "Force Grapple Leap"), (14, "Stud Magnet"), (15, "Disarm Troopers"), (16, "Character Studs"), (17, "Perfect Deflect"),
    (18, "Exploding Blaster Bolts"), (19, "Force Pull"), (20, "Vehicle Smart Bomb"), (21, "Super Astromech"), (22, "Super Jedi Slam"),
    (23, "Super Thermal Detonator"), (24, "Deflect Bolts"), (25, "Dark Side"), (26, "Super Blasters"), (27, "Fast Force"), (28, "Super Lightsabers"),
    (29, "Tractor Beam"), (30, "Invincibility"), (31, "Score x2"), (32, "Self Destruct"), (33, "Fast Build"), (34, "Score x4"),
    (35, "Regenerate Hearts"), (36, "Minikit Detector"), (37, "Score x6"), (38, "Super Zapper"), (39, "Bounty Hunter Rockets"), (40, "Score x8"),
    (41, "Super Ewok Catapult"), (42, "Infinite Torpedos"), (43, "Score x10"),
];
