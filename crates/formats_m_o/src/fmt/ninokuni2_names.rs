//! Item names of Ni no Kuni II, by the code whose CRC-32 stands for each item in the save.

pub const RECOVERY: [&str; 25] = [
    "Angel's Tear", "Savior's Tear", "Phoenix Tear", "Burn-Be-Gone", "Wet-Be-Gone", "Venom-Be-Gone", "Sleep-Be-Gone", "Chill-Be-Gone",
    "Hush-Be-Gone", "Confusion-Be-Gone", "All-Be-Gone", "One-And-All-Be-Gone", "Soreaway", "Three-Leafed Soreaway", "Four-Leafed Soreaway",
    "Sovereign Soreaway", "Soreaway Sweet", "Sovereign Soreaway Sweet", "Sixth Censer", "Strong Sixth Censer", "Superior Sixth Censer",
    "Supreme Sixth Censer", "Sage's Secret", "Great Sage's Secret", "Wizard King's Secret",
];

const RECOVERY_CODES: [&str; 25] = [
    "ihd0010", "ihd0020", "ihd0030", "ihd0040", "ihd0050", "ihd0080", "ihd0090", "ihd0100", "ihd0110", "ihd0120", "ihd0130", "ihd0140", "ihh0010",
    "ihh0020", "ihh0030", "ihh0040", "ihh0050", "ihh0060", "ihm0010", "ihm0020", "ihm0030", "ihm0040", "ihw0010", "ihw0020", "ihw0030",
];

pub const SWEETS: [&str; 6] = [
    "Cough Sweet", "Strawberry Chew", "Lemon Drop", "Violet Pastille", "Treacle Toffee", "Milk Chew",
];

const SWEETS_CODES: [&str; 6] = [
    "ihd1010", "ihd1020", "ihd1030", "ihd1040", "ihd1050", "ihd1060",
];

pub const MEALS: [&str; 51] = [
    "Freshly Baked Bread", "Sardine Sandwich", "Country Corn Soup", "Om-Nom-Nomelet", "Fish Supper", "Cozy Curry", "Steak Dinner", "Crabapple Tea",
    "Frothy Coffee", "Milkmaid's Delight", "Pile o' Pancakes", "Dice Dumplings", "Hot Streak Spicy Noodles", "Potluck Potsticker",
    "Victor's Volcano", "Meat Jackpot", "Lucky Lobster", "Peachy Player's Punch", "Hot-Tip Tea", "Double-Down Dumplings", "Fruits of Fortune",
    "Siren's Salad", "Mermaid's Delight", "Medusa's Hair", "Ocean's Bounty", "Kraken's Catch", "Hydropolitan Stew", "Centaur's Blood",
    "Zephyr Zabaglione", "Ice Cream Cornucopia", "Aquarium Jelly", "Gotta-Fly Flakes", "Bona Fide Fried Game", "Shot-O-Salad", "Mom's Meat Pie",
    "The CEO", "Executive Steak", "Good Ol' Eggnog", "Rocket Fuel", "Get-Up-and-Gonuts", "Big Cheese Cake", "Mush Kebab", "Fruity Fried Rice",
    "Killer Kebab", "Gooey Curry", "Gloopy Curry", "Molten Curry", "Classy Lassi", "Genie Juice", "Rosehip Tart", "Sultan's Crown",
];

const MEALS_CODES: [&str; 51] = [
    "igm0010", "igm0015", "igm0020", "igm0030", "igm0040", "igm0050", "igm0060", "igm0070", "igm0080", "igm0090", "igm0100", "igm0110", "igm0120",
    "igm0130", "igm0140", "igm0150", "igm0160", "igm0170", "igm0180", "igm0190", "igm0200", "igm0210", "igm0220", "igm0230", "igm0240", "igm0250",
    "igm0260", "igm0270", "igm0280", "igm0290", "igm0300", "igm0310", "igm0320", "igm0330", "igm0340", "igm0350", "igm0360", "igm0370", "igm0380",
    "igm0390", "igm0400", "igm0410", "igm0420", "igm0430", "igm0440", "igm0450", "igm0460", "igm0470", "igm0480", "igm0490", "igm0500",
];

pub const INGREDIENTS: [&str; 100] = [
    "Hearty Wheat", "Jinglewheat", "Blossomwheat", "Lilywheat", "Wonder Wheat", "Mellowfat Peas", "Brazen Beans", "Yaht Peas", "Cosmic Peas",
    "Beanstalk Giant", "Sun-Kissed Tomato", "Arrowhead Carrot", "Radiant Radish", "Lampkin", "Rugged Spud", "Crybaby Onion", "Classic Cabbage",
    "Loonycorn", "Prism Pepper", "Beaubergine", "Thorngerine", "Swirly Apple", "Bananza", "Good-Time Grapes", "Awwberries", "Quiltaloupe", "Moongo",
    "Blushing Peach", "Rhino Pineapple", "Noon Glory", "Lean Meat", "Middling Meat", "Bony Bits", "Brawny Meat", "Mystery Meat", "Gamey Meat",
    "Tender Tripe", "Chunky Meat", "Lardons", "Melt-in-the-Mouth Meat", "Coy Carp", "Flexible Fish", "Frilly Fish", "Wriggly Eel", "Cuttyfish",
    "Swish Fish", "Devilish Fish", "Blimpfish", "Breamweaver", "Trophy Fish", "Swayweed", "Seasilk", "Splendid Squid", "Socktopus", "Glam Clams",
    "Swellfish", "Scariwinkle", "Wee Urchins", "Top Lobster", "Fab Crab", "Fresh Milk", "Whole Milk", "Creamy Cheese", "Mature Cheese",
    "Churned Butter", "Better Butter", "Single Cream", "Quadruple Cream", "Thick Yogurt", "Scrumptious Yogurt", "Good Egg", "Dinky Eggs", "Jazz Egg",
    "Uptown Egg", "Bad Egg", "Lesser-Spotted Egg", "Amiable Egg", "Egg Shell", "Mammoth Egg", "Golden Egg", "Mock Toadstool", "Toadstool",
    "Cobbler's Nails", "Gunkshrooms", "Moonbeam Mushrooms", "Bluesky Buttontops", "Grandad's Chair", "Cutesy Pops", "Sweet Dream Truffle",
    "Dusk Star", "Munchy Nut", "Runny Honey", "Prickled Pepper", "Bitter Broth", "Sour Salts", "Shooting Star Salt", "Stardust Pepper", "Sheermint",
    "Deathbreath Garlic", "Secret Sauce",
];

const INGREDIENTS_CODES: [&str; 100] = [
    "iss0010", "iss0020", "iss0030", "iss0040", "iss0050", "iss0060", "iss0070", "iss0080", "iss0090", "iss0100", "iss0110", "iss0120", "iss0130",
    "iss0140", "iss0150", "iss0160", "iss0170", "iss0180", "iss0190", "iss0200", "iss0210", "iss0220", "iss0230", "iss0240", "iss0250", "iss0260",
    "iss0270", "iss0280", "iss0290", "iss0300", "iss0310", "iss0320", "iss0330", "iss0340", "iss0350", "iss0360", "iss0370", "iss0380", "iss0390",
    "iss0400", "iss0410", "iss0420", "iss0430", "iss0440", "iss0450", "iss0460", "iss0470", "iss0480", "iss0490", "iss0500", "iss0510", "iss0520",
    "iss0530", "iss0540", "iss0550", "iss0560", "iss0570", "iss0580", "iss0590", "iss0600", "iss0610", "iss0620", "iss0630", "iss0640", "iss0650",
    "iss0660", "iss0670", "iss0680", "iss0690", "iss0700", "iss0710", "iss0720", "iss0730", "iss0740", "iss0750", "iss0760", "iss0770", "iss0780",
    "iss0790", "iss0800", "iss0810", "iss0820", "iss0830", "iss0840", "iss0850", "iss0860", "iss0870", "iss0880", "iss0890", "iss0900", "iss0910",
    "iss0920", "iss0930", "iss0940", "iss0950", "iss0960", "iss0970", "iss0980", "iss0990", "iss1000",
];

pub const CLOTH: [&str; 180] = [
    "Plain Cloth", "Sackcloth", "Heavy-Duty Cloth", "Quality Cloth", "Cool Cloth", "Seraphic Silk", "Spectral Silk", "Spritefire Silk",
    "Fairy's Breath Silk", "Celestial Silk", "Rough Cloth", "Stonewashed Cloth", "Comfy Cloth", "Cozy Cloth", "Fluffy Cloth", "Footman's Brocade",
    "Knight's Brocade", "Rook's Brocade", "Queen's Brocade", "King's Brocade", "Wild Wool", "Heartwarming Wool", "Hardwearing Wool", "Snuggly Wool",
    "Lovely Wool", "Ponderwool", "Witch's Wool", "Pure Wool", "Impure Wool", "Wonder Wool", "Shabby Leather", "Shoe Leather",
    "Dark And Scaly Leather", "Dark And Stormy Leather", "Knobbly Leather", "Gnarly Leather", "Wild Leather", "Savage Leather", "Sparkly Leather",
    "Twinkly Leather", "Shaggy Fur", "Rugged Fur", "Fierce Fur", "Fearless Fur", "Fine Fur", "Flowing Fur", "Super-Cool Fur", "Super-Hot Fur",
    "Hellish Fur", "Heavenly Fur", "Lambkin Cotton", "Gloaming Cotton", "Greenglade Cotton", "Cloudhaze Cotton", "Raincloud Cotton",
    "Frostyfluff Cotton", "Cuddlywarm Cotton", "Woebegone Cotton", "Sunnysmile Cotton", "Tinkletune Cotton", "Snow-White Thread",
    "Coral-Pink Thread", "Lemon-Yellow Thread", "Slate-Grey Thread", "Grass-Green Thread", "Sea-Blue Thread", "Fir-Green Thread",
    "Night-White Thread", "Sunset Thread", "Moonrise Thread", "Simple String", "Smart String", "Stylish String", "Snazzy String", "Sumptuous String",
    "Coarse Cord", "Pretty Ribbon", "Chic Ribbon", "Hip Ribbon", "Classic Cord", "Humble Button", "Just-Right Button", "Bright Button",
    "Bully Button", "Spring Bloom Button", "Summer Meadow Button", "Autumn Haze Button", "Winter Moon Button", "Soldier's Button",
    "Champion's Button", "Ruby Huebloom", "Sapphire Huebloom", "Emerald Huebloom", "Citrine Huebloom", "Coral Huebloom", "Amethyst Huebloom",
    "Smoky Quartz Huebloom", "Diamond Huebloom", "Onyx Huebloom", "Opal Huebloom", "High-Quality Cloth", "Classic Cloth", "Archangel's Silk",
    "Spine-Chilling Silk", "Cushioned Cloth", "Feathery Cloth", "Butler's Brocade", "Courtier's Brocade", "Cuddly-Wuddly Wool", "Luxury Wool",
    "Fathomwool", "Wicked Witch's Wool", "Black And Blustery Leather", "Nouveau Knobbly Leather", "Nouveau Gnarly Leather", "Buck-Wild Leather",
    "Peerless Fur", "Refined Fur", "Gushing Fur", "Super-Sick Fur", "Brightlight Cotton", "Blackcloud Cotton", "Icecrust Cotton",
    "Curse-Crossed Cotton", "Steel-Gray Thread", "Meadow-Green Thread", "Forest-Green Thread", "Midnight-Black Thread", "Slick String",
    "Effortlessly Chic Ribbon", "Sophisticated String", "Achingly Hip Ribbon", "Burly Button", "Cherry Blossom Button", "Goldbloom Button",
    "Bad Button", "Golden Huebloom", "Vermilion Huebloom", "Diamond Dust Huebloom", "Hades Huebloom", "Super-Heavy-Duty Cloth", "Spirited-Away Silk",
    "Nymph's Sigh Silk", "God's Breath Silk", "Velvety Cloth", "Black Rook's Brocade", "Empress's Brocade", "Emperor's Brocade", "Hardworking Wool",
    "Pristine Wool", "Unwholesome Wool", "Out-Of-This-world Wool", "Black And Brutal Leather", "Feral Leather", "Scintillating Leather",
    "Dazzling Leather", "Ferocious Fur", "Head-Turningly Hot Fur", "Infernal Fur", "Elysian Fur", "Jademeadow Cotton", "Hugglesnug Cotton",
    "Sunkissed Cotton", "Dazydoze Cotton", "Sun-Gold Thread", "Starlight-Silver Thread", "Mornstar Thread", "Polestar Thread",
    "Pretty-Pretty Ribbon", "Splendid String", "Timelessly Classic Cord", "Spectacular String", "Brilliant Button", "Starless Night Button",
    "Knight's Button", "Sovereign's Button", "Chartreuse Huebloom", "Magenta Huebloom", "Obsidian Huebloom", "Iridescent Huebloom",
];

const CLOTH_CODES: [&str; 180] = [
    "isf0010", "isf0020", "isf0030", "isf0040", "isf0050", "isf0060", "isf0070", "isf0080", "isf0090", "isf0100", "isf0110", "isf0120", "isf0130",
    "isf0140", "isf0150", "isf0160", "isf0170", "isf0180", "isf0190", "isf0200", "isf0210", "isf0220", "isf0230", "isf0240", "isf0250", "isf0260",
    "isf0270", "isf0280", "isf0290", "isf0300", "isf0310", "isf0320", "isf0330", "isf0340", "isf0350", "isf0360", "isf0370", "isf0380", "isf0390",
    "isf0400", "isf0410", "isf0420", "isf0430", "isf0440", "isf0450", "isf0460", "isf0470", "isf0480", "isf0490", "isf0500", "isf0510", "isf0520",
    "isf0530", "isf0540", "isf0550", "isf0560", "isf0570", "isf0580", "isf0590", "isf0600", "isf0610", "isf0620", "isf0630", "isf0640", "isf0650",
    "isf0660", "isf0670", "isf0680", "isf0690", "isf0700", "isf0710", "isf0720", "isf0730", "isf0740", "isf0750", "isf0760", "isf0770", "isf0780",
    "isf0790", "isf0800", "isf0810", "isf0820", "isf0830", "isf0840", "isf0850", "isf0860", "isf0870", "isf0880", "isf0890", "isf0900", "isf0910",
    "isf0920", "isf0930", "isf0940", "isf0950", "isf0960", "isf0970", "isf0980", "isf0990", "isf1000", "isf1010", "isf1020", "isf1030", "isf1040",
    "isf1050", "isf1060", "isf1070", "isf1080", "isf1090", "isf1100", "isf1110", "isf1120", "isf1130", "isf1140", "isf1150", "isf1160", "isf1170",
    "isf1180", "isf1190", "isf1200", "isf1210", "isf1220", "isf1230", "isf1240", "isf1250", "isf1260", "isf1270", "isf1280", "isf1290", "isf1300",
    "isf1310", "isf1320", "isf1330", "isf1340", "isf1350", "isf1360", "isf1370", "isf1380", "isf1390", "isf1400", "isf2010", "isf2020", "isf2030",
    "isf2040", "isf2050", "isf2060", "isf2070", "isf2080", "isf2090", "isf2100", "isf2110", "isf2120", "isf2130", "isf2140", "isf2150", "isf2160",
    "isf2170", "isf2180", "isf2190", "isf2200", "isf2210", "isf2220", "isf2230", "isf2240", "isf2250", "isf2260", "isf2270", "isf2280", "isf2290",
    "isf2300", "isf2310", "isf2320", "isf2330", "isf2340", "isf2350", "isf2360", "isf2370", "isf2380", "isf2390", "isf2400",
];

pub const ORE: [&str; 190] = [
    "Iron Nugget", "Copper Nugget", "Silver Nugget", "Gold Nugget", "Steely Nugget", "Tranquilium Nugget", "Somnium Nugget", "Nocturnium Nugget",
    "Arquum Nugget", "Suscitanium Nugget", "Clear Crystal", "Verdant Crystal", "Crimson Crystal", "Milky Crystal", "Dark Crystal",
    "Forest Crystal Cluster", "Inferno Crystal Cluster", "Glacier Crystal Cluster", "Storm Crystal Cluster", "Henge Crystal Cluster",
    "Lightweight Lumber", "Lumpen Lumber", "Solid Lumber", "Coarse-Grained Lumber", "Fine-Grained Lumber", "Jolly Lumber", "Grumpy Lumber",
    "Gloomy Lumber", "Lovely Lumber", "Dumb Lumber", "Crude Sap", "Earthy Sap", "Grassy Sap", "Sour Sap", "Scented Sap", "Scentless Sap",
    "Sweet Sap", "Inky Sap", "Aromatic Sap", "Ambrosial Sap", "Base Bone", "Flat Bone", "Sturdy Bone", "Spiky Bone", "Twisty Bone", "Giant Ribcage",
    "Delicate Wing Bones", "Forked Tail Bone", "Sturdy Jawbone", "Hefty Skull", "Fledgling Feather", "Waddleduck Feather", "Polyparrot Feather",
    "Candy-Owl Feather", "Cloud Crow Feather", "Slumbergull Feather", "Arrowhawk Feather", "Bolt Eagle Feather", "Everwing Feather",
    "Neverwing Feather", "Ebb Tide Shell", "High Tide Shell", "Waveskipper Shell", "Waveskater Shell", "Whirlpool Shell", "Maelstrom Shell",
    "Littlehorn Shell", "Bighorn Shell", "Warmflow Shell", "Iceflow Shell", "Comely Coral", "Bonsai Coral", "Briar Coral", "Pincushion Coral",
    "Jade Coral", "Amber Coral", "Hosepipe Coral", "Drainpipe Coral", "Electricoral", "Auroral Coral", "Fresh Wonderwater", "Holy Wonderwater",
    "Babbling Wonderwater", "Oasis Wonderwater", "Simmering Wonderwater", "Shivering Wonderwater", "Hellish Wonderwater", "Heavenly Wonderwater",
    "Blissful Wonderwater", "Enlightened Wonderwater", "Clear Prisms", "Red Prisms", "Green Prisms", "Blue Prisms", "Ice Prism", "Sunset Prism",
    "Enigma Prism", "Dream Prism", "Nightmare Prism", "Polestar Prism", "Solid Gold Nugget", "Solid Steel Nugget", "Destinium Nugget",
    "Malaisium Nugget", "Luminous Crystal Cluster", "Stygian Crystal Cluster", "Storm Crystal Formation", "Stygian Crystal Formation",
    "Razor-Grained Lumber", "Silk-Grained Lumber", "Joyful Lumber", "Grisly Lumber", "Super-Sour Sap", "Sweetly Scented Sap",
    "Sort-Of Scentless Sap", "Sickly Sweet Sap", "Barbed Bone", "Gnarled Bone", "Ginormous Ribcage", "Bewitching Wing Bone", "Taffy-Owl Feather",
    "Storm Crow Feather", "Dreamygull Feather", "Dreadfalcon Feather", "Fossilized Waveskater Shell", "Fossilized Whirlpool Shell",
    "Fossilized Maelstrom Shell", "Fossilized Holyhorn Shell", "Amethyst Coral", "Topaz Coral", "Peridot Coral", "Onyx Coral",
    "Lush Oasis Wonderwater", "Seething Wonderwater", "Quivering Wonderwater", "Nightmarish Wonderwater", "Emerald Prism", "Sapphire Prism",
    "Ruby Prism", "Starlight Prism", "Solid Silver Nugget", "Phantasium Nugget", "Arcadium Nugget", "Hallucinium Nugget", "Visceral Crystal Cluster",
    "Inferno Crystal Formation", "Glacial Crystal Formation", "Henge Crystal Formation", "Rock-Solid Lumber", "Grouchy Lumber", "Delightful Lumber",
    "Dunderheaded Lumber", "Grandly Grassy Sap", "Indelible Inky Sap", "Exceedingly Aromatic Sap", "Utterly Ambrosial Sap", "Robust Bone",
    "Fiercely Forked Tailbone", "Beefy Jawbone", "Substantial Skull", "Omniparrot Feather", "Cloud Condor Feather", "Carrion Crow Feather",
    "Never-Everwing Feather", "Fossilized Waveskipper Shell", "Fossilized Bighorn Shell", "Fossilized Warmflow Shell", "Fossilized Iceflow Shell",
    "Copal Coral", "Morion Coral", "Eclecticoral", "Coruscating Coral", "Gushing Wonderwater", "Astral Wonderwater", "Unfathomable Wonderwater",
    "Enchanted Wonderwater", "Topaz Prism", "Technicolor Prism", "Pitch-Black Prism", "Phantasia Prism", "Bronze Ingot", "Refined Bronze Ingot",
    "Pure Bronze Ingot", "Silver Ingot", "Refined Silver Ingot", "Pure Silver Ingot", "Gold Ingot", "Refined Gold Ingot", "Pure Gold Ingot",
    "240-Carat Gold Ingot",
];

const ORE_CODES: [&str; 190] = [
    "isk0010", "isk0020", "isk0030", "isk0040", "isk0050", "isk0060", "isk0070", "isk0080", "isk0090", "isk0100", "isk0110", "isk0120", "isk0130",
    "isk0140", "isk0150", "isk0160", "isk0170", "isk0180", "isk0190", "isk0200", "isk0210", "isk0220", "isk0230", "isk0240", "isk0250", "isk0260",
    "isk0270", "isk0280", "isk0290", "isk0300", "isk0310", "isk0320", "isk0330", "isk0340", "isk0350", "isk0360", "isk0370", "isk0380", "isk0390",
    "isk0400", "isk0410", "isk0420", "isk0430", "isk0440", "isk0450", "isk0460", "isk0470", "isk0480", "isk0490", "isk0500", "isk0510", "isk0520",
    "isk0530", "isk0540", "isk0550", "isk0560", "isk0570", "isk0580", "isk0590", "isk0600", "isk0610", "isk0620", "isk0630", "isk0640", "isk0650",
    "isk0660", "isk0670", "isk0680", "isk0690", "isk0700", "isk0710", "isk0720", "isk0730", "isk0740", "isk0750", "isk0760", "isk0770", "isk0780",
    "isk0790", "isk0800", "isk0810", "isk0820", "isk0830", "isk0840", "isk0850", "isk0860", "isk0870", "isk0880", "isk0890", "isk0900", "isk0910",
    "isk0920", "isk0930", "isk0940", "isk0950", "isk0960", "isk0970", "isk0980", "isk0990", "isk1000", "isk1010", "isk1020", "isk1030", "isk1040",
    "isk1050", "isk1060", "isk1070", "isk1080", "isk1090", "isk1100", "isk1110", "isk1120", "isk1130", "isk1140", "isk1150", "isk1160", "isk1170",
    "isk1180", "isk1190", "isk1200", "isk1210", "isk1220", "isk1230", "isk1240", "isk1250", "isk1260", "isk1270", "isk1280", "isk1290", "isk1300",
    "isk1310", "isk1320", "isk1330", "isk1340", "isk1350", "isk1360", "isk1370", "isk1380", "isk1390", "isk1400", "isk2010", "isk2020", "isk2030",
    "isk2040", "isk2050", "isk2060", "isk2070", "isk2080", "isk2090", "isk2100", "isk2110", "isk2120", "isk2130", "isk2140", "isk2150", "isk2160",
    "isk2170", "isk2180", "isk2190", "isk2200", "isk2210", "isk2220", "isk2230", "isk2240", "isk2250", "isk2260", "isk2270", "isk2280", "isk2290",
    "isk2300", "isk2310", "isk2320", "isk2330", "isk2340", "isk2350", "isk2360", "isk2370", "isk2380", "isk2390", "isk2400", "isk2410", "isk2420",
    "isk2430", "isk2440", "isk2450", "isk2460", "isk2470", "isk2480", "isk2490", "isk2500",
];

pub const KEEPSAKES: [&str; 2] = [
    "Pebble", "Autumnian Purse",
];

const KEEPSAKES_CODES: [&str; 2] = [
    "isk9000", "isk9010",
];

/// Every consumable the game has but one it never names, by group: codes, then names.
pub const GROUPS: [(&str, &[&str], &[&str]); 7] = [
    ("Remedies", &RECOVERY_CODES, &RECOVERY),
    ("Higgledy sweets", &SWEETS_CODES, &SWEETS),
    ("Meals", &MEALS_CODES, &MEALS),
    ("Ingredients", &INGREDIENTS_CODES, &INGREDIENTS),
    ("Cloth, leather and thread", &CLOTH_CODES, &CLOTH),
    ("Ore, wood and other materials", &ORE_CODES, &ORE),
    ("Other items", &KEEPSAKES_CODES, &KEEPSAKES),
];
