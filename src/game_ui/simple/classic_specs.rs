//! Screens for older PC favourites.

use super::{List, Max, Section, Shape, Spec, Table};
use crate::fmt::ninokuni2_names as nnk2;
use crate::i18n::tx;

pub static CLASSIC: &[Spec] = &[GTA5, GTA3_DE, GTAVC_DE, GTASA_DE, NINOKUNI2, JADE];

// ------------------------------------------------------------------ Grand Theft Auto V

const TRIO: &[(&str, &str)] = &[("Michael", "/Michael"), ("Franklin", "/Franklin"), ("Trevor", "/Trevor")];
const DONE: &[(&str, &str)] = &[(tx("Done"), "/Done")];
const GUN: &[(&str, &str)] = &[
    (tx("Ammo"), "/Ammo"),
    (tx("Clip"), "/Clip"),
    (tx("Scope"), "/Scope"),
    (tx("Flashlight"), "/Flashlight"),
    (tx("Suppressor"), "/Suppressor"),
    (tx("Grip"), "/Grip"),
    (tx("Tint"), "/Tint"),
];

const GTA5: Spec = Spec {
    name: "Grand Theft Auto V",
    tab: "Characters",
    accent: (90, 150, 80),
    kind: Some(crate::fmt::gta5::KIND),
    markers: &["/Characters/Michael/Cash ($)"],
    subtitle: tx("Money, health, armor, wanted level, skills, weapons, businesses, collectibles, statistics, and time of day."),
    place: tx("SGTA5nnnn in Documents\\Rockstar Games\\GTA V\\Profiles\\<id> (story mode on PC; GTA Online is kept on Rockstar's servers and can't be edited)."),
    note: tx("Turn cloud saves off in the Rockstar Games Launcher first, or the old save may come back. Ticking the checklist changes the record only: it doesn't play the activity for you."),
    tiles: &[
        ("Michael", "/Characters/Michael/Cash ($)"),
        ("Franklin", "/Characters/Franklin/Cash ($)"),
        ("Trevor", "/Characters/Trevor/Cash ($)"),
        (tx("Completion (%)"), "/Progress/Completion (%)"),
    ],
    sections: &[
        Section {
            title: tx("Progress"),
            rows: &[
                (tx("Completion (%)"), "/Progress/Completion (%)"),
                (tx("Missions"), "/Progress/Missions"),
                (tx("Hobbies and pastimes"), "/Progress/Hobbies and pastimes"),
                (tx("Strangers and freaks"), "/Progress/Strangers and freaks"),
                (tx("Random events"), "/Progress/Random events"),
                (tx("Miscellaneous"), "/Progress/Miscellaneous"),
            ],
        },
        Section {
            title: tx("World"),
            rows: &[
                (tx("Hour"), "/World/Hour"),
                (tx("Minute"), "/World/Minute"),
                (tx("Day"), "/World/Day"),
                (tx("Month"), "/World/Month"),
                (tx("Year"), "/World/Year"),
                (tx("Playing as"), "/Save/Playing as"),
                (tx("Save title"), "/Save/Title"),
            ],
        },
    ],
    lists: &[],
    tables: &[
        Table {
            title: tx("Characters"),
            path: "/Characters",
            name: &[],
            cols: &[
                (tx("Cash ($)"), "/Cash ($)"),
                (tx("Health (%)"), "/Health (%)"),
                (tx("Body armor (%)"), "/Body armor (%)"),
                (tx("Special ability (%)"), "/Special ability (%)"),
                (tx("Wanted level"), "/Wanted level"),
            ],
            only: &[],
            names: &[],
        },
        Table {
            title: tx("Skills"),
            path: "/Skills",
            name: &[],
            cols: TRIO,
            only: &[],
            names: &[],
        },
        Table { title: tx("Michael's weapons"), path: "/Weapons/Michael", name: &[], cols: GUN, only: &[], names: &[] },
        Table { title: tx("Franklin's weapons"), path: "/Weapons/Franklin", name: &[], cols: GUN, only: &[], names: &[] },
        Table { title: tx("Trevor's weapons"), path: "/Weapons/Trevor", name: &[], cols: GUN, only: &[], names: &[] },
        Table { title: tx("Add weapons"), path: "/Add weapons", name: &[], cols: TRIO, only: &[], names: &[] },
        Table { title: tx("Businesses"), path: "/Businesses", name: &[], cols: &[(tx("Owner"), "/Owner")], only: &[], names: &[] },
        Table { title: tx("Collectibles"), path: "/Collectibles", name: &[], cols: &[(tx("Found"), "/Found"), (tx("Total"), "/Total"), (tx("Change"), "/Change")], only: &[], names: &[] },
        Table { title: tx("Hobbies and pastimes"), path: "/Checklist/Hobbies and pastimes", name: &[], cols: DONE, only: &[], names: &[] },
        Table { title: tx("Random events"), path: "/Checklist/Random events", name: &[], cols: DONE, only: &[], names: &[] },
        Table { title: tx("Miscellaneous"), path: "/Checklist/Miscellaneous", name: &[], cols: DONE, only: &[], names: &[] },
        Table { title: tx("Statistics"), path: "/Statistics", name: &[], cols: TRIO, only: &[], names: &[] },
    ],
};

// ------------------------------------------------------------------ Grand Theft Auto: The Trilogy (Definitive Edition)

const GTA3_DE: Spec = Spec {
    name: "Grand Theft Auto III - The Definitive Edition",
    tab: "Player",
    accent: (70, 110, 150),
    kind: Some(crate::fmt::gtade::KIND_III),
    markers: &["/Player/Money", "/World/Weather"],
    subtitle: tx("Money, hidden packages, stunt jumps, mission rewards, time of day, weather, and statistics."),
    place: tx("GTA3sfN.sav in Documents\\Rockstar Games\\GTA III Definitive Edition\\Profiles\\<id>."),
    note: "",
    tiles: &[(tx("Money"), "/Player/Money"), (tx("Progress made"), "/Statistics/Progress made"), (tx("Hidden packages collected"), "/Player/Hidden packages collected")],
    sections: &[
        Section {
            title: tx("Player"),
            rows: &[
                (tx("Money"), "/Player/Money"),
                (tx("Hidden packages collected"), "/Player/Hidden packages collected"),
                (tx("Infinite sprint"), "/Player/Infinite sprint"),
                (tx("Fast reload"), "/Player/Fast reload"),
                (tx("Free release once busted"), "/Player/Free release once busted"),
                (tx("Free release once wasted"), "/Player/Free release once wasted"),
            ],
        },
        Section {
            title: tx("World"),
            rows: &[
                (tx("Hour"), "/World/Hour"),
                (tx("Minute"), "/World/Minute"),
                (tx("Weather"), "/World/Weather"),
            ],
        },
        Section {
            title: tx("Statistics"),
            rows: &[
                (tx("Progress made"), "/Statistics/Progress made"),
                (tx("Missions passed"), "/Statistics/Missions passed"),
                (tx("Missions given"), "/Statistics/Missions given"),
                (tx("Rampages passed"), "/Statistics/Rampages passed"),
                (tx("Days passed"), "/Statistics/Days passed"),
                (tx("Times busted"), "/Statistics/Times busted"),
                (tx("Times wasted"), "/Statistics/Times wasted"),
                (tx("People killed by the player"), "/Statistics/People killed by the player"),
                (tx("Cars exploded"), "/Statistics/Cars exploded"),
                (tx("Helicopters destroyed"), "/Statistics/Helicopters destroyed"),
                (tx("Rounds fired"), "/Statistics/Rounds fired"),
                (tx("Taxi fares"), "/Statistics/Taxi fares"),
                (tx("Lives saved"), "/Statistics/Lives saved"),
                (tx("Highest Paramedic level"), "/Statistics/Highest Paramedic level"),
                (tx("Criminals killed"), "/Statistics/Criminals killed"),
                (tx("Fires extinguished"), "/Statistics/Fires extinguished"),
            ],
        },
    ],
    lists: &[],
    tables: &[
        Table { title: tx("Unique stunt jumps"), path: "/Jumps", name: &[], cols: &[(tx("Done"), "/Done")], only: &[], names: &[] },
        Table { title: tx("Import and export cars"), path: "/Exports", name: &[], cols: &[(tx("Crane"), "/Crane"), (tx("Delivered"), "/Delivered")], only: &[], names: &[] },
    ],
};

const GTAVC_DE: Spec = Spec {
    name: "Grand Theft Auto: Vice City - The Definitive Edition",
    tab: "Player",
    accent: (240, 110, 170),
    kind: Some(crate::fmt::gtade::KIND_VC),
    markers: &["/Player/Money", "/World/Weather"],
    subtitle: tx("A weapon picked for a slot comes with ammo."),
    place: tx("GTAVCsfN.sav in Documents\\Rockstar Games\\GTA Vice City Definitive Edition\\Profiles\\<id>."),
    note: "",
    tiles: &[(tx("Money"), "/Player/Money"), (tx("Health"), "/Player/Health"), (tx("Armor"), "/Player/Armor"), (tx("Progress made"), "/Statistics/Progress made")],
    sections: &[
        Section {
            title: tx("Player"),
            rows: &[
                (tx("Money"), "/Player/Money"),
                (tx("Health"), "/Player/Health"),
                (tx("Armor"), "/Player/Armor"),
                (tx("Max health"), "/Player/Maximum health"),
                (tx("Maximum armor"), "/Player/Maximum armor"),
                (tx("Hidden packages collected"), "/Player/Hidden packages collected"),
                (tx("Infinite sprint"), "/Player/Infinite sprint"),
                (tx("Fast reload"), "/Player/Fast reload"),
                (tx("Fireproof"), "/Player/Fireproof"),
                (tx("Drive-by shooting"), "/Player/Drive-by shooting"),
                (tx("Free release once busted"), "/Player/Free release once busted"),
                (tx("Free release once wasted"), "/Player/Free release once wasted"),
            ],
        },
        Section {
            title: tx("World"),
            rows: &[
                (tx("Hour"), "/World/Hour"),
                (tx("Minute"), "/World/Minute"),
                (tx("Weather"), "/World/Weather"),
            ],
        },
        Section {
            title: tx("Statistics"),
            rows: &[
                (tx("Progress made"), "/Statistics/Progress made"),
                (tx("Property owned"), "/Statistics/Property owned"),
                (tx("Unique stunt jumps found"), "/Statistics/Unique stunt jumps found"),
                (tx("Rampages passed"), "/Statistics/Rampages passed"),
                (tx("Days passed"), "/Statistics/Days passed"),
                (tx("Safehouse visits"), "/Statistics/Safehouse visits"),
                (tx("Times busted"), "/Statistics/Times busted"),
                (tx("Times wasted"), "/Statistics/Times wasted"),
                (tx("Times cheated"), "/Statistics/Times cheated"),
                (tx("Wanted stars attained"), "/Statistics/Wanted stars attained"),
                (tx("Wanted stars evaded"), "/Statistics/Wanted stars evaded"),
                (tx("People killed by the player"), "/Statistics/People killed by the player"),
                (tx("Headshots"), "/Statistics/Headshots"),
                (tx("Rounds fired"), "/Statistics/Rounds fired"),
                (tx("Bullets that hit"), "/Statistics/Bullets that hit"),
                (tx("Cars exploded"), "/Statistics/Cars exploded"),
                (tx("Boats exploded"), "/Statistics/Boats exploded"),
                (tx("Helicopters destroyed"), "/Statistics/Helicopters destroyed"),
                (tx("Property destroyed ($)"), "/Statistics/Property destroyed ($)"),
                (tx("Spent on weapons ($)"), "/Statistics/Spent on weapons ($)"),
                (tx("Spent on clothes ($)"), "/Statistics/Spent on clothes ($)"),
                (tx("Photos taken"), "/Statistics/Photos taken"),
            ],
        },
        Section {
            title: tx("Side jobs"),
            rows: &[
                (tx("Taxi fares"), "/Statistics/Taxi fares"),
                (tx("Lives saved"), "/Statistics/Lives saved"),
                (tx("Highest Paramedic level"), "/Statistics/Highest Paramedic level"),
                (tx("Criminals killed"), "/Statistics/Criminals killed"),
                (tx("Highest Vigilante level"), "/Statistics/Highest Vigilante level"),
                (tx("Fires extinguished"), "/Statistics/Fires extinguished"),
                (tx("Highest Firefighter level"), "/Statistics/Highest Firefighter level"),
                (tx("Pizzas delivered"), "/Statistics/Pizzas delivered"),
                (tx("Ice cream sold"), "/Statistics/Ice cream sold"),
            ],
        },
    ],
    lists: &[],
    tables: &[
        Table { title: tx("Weapons"), path: "/Weapons", name: &[], cols: &[(tx("Weapon"), "/Weapon"), (tx("Ammo"), "/Ammo")], only: &[], names: &[] },
    ],
};

const GTASA_DE: Spec = Spec {
    name: "Grand Theft Auto: San Andreas - The Definitive Edition",
    tab: "Player",
    accent: (220, 140, 50),
    kind: Some(crate::fmt::gtade::KIND_SA),
    markers: &["/Player/Money", "/World/Weather"],
    subtitle: tx("The story table says which mission each contact offers next."),
    place: tx("GTASAsfN.sav in Documents\\Rockstar Games\\GTA San Andreas Definitive Edition\\Profiles\\<id>."),
    note: tx("Skipping missions leaves out everything they would have changed, such as new areas and contacts, so keep a backup."),
    tiles: &[(tx("Money"), "/Player/Money"), (tx("Health"), "/Player/Health"), (tx("Armor"), "/Player/Armor"), (tx("Respect"), "/Body/Respect")],
    sections: &[
        Section {
            title: tx("Player"),
            rows: &[
                (tx("Money"), "/Player/Money"),
                (tx("Health"), "/Player/Health"),
                (tx("Armor"), "/Player/Armor"),
                (tx("Maximum armor"), "/Player/Maximum armor"),
                (tx("Infinite sprint"), "/Player/Infinite sprint"),
                (tx("Fast reload"), "/Player/Fast reload"),
                (tx("Fireproof"), "/Player/Fireproof"),
                (tx("Drive-by shooting"), "/Player/Drive-by shooting"),
                (tx("Free release once busted"), "/Player/Free release once busted"),
                (tx("Free release once wasted"), "/Player/Free release once wasted"),
            ],
        },
        Section {
            title: tx("Physique"),
            rows: &[
                (tx("Max health"), "/Body/Maximum health"),
                (tx("Respect"), "/Body/Respect"),
                (tx("Total respect"), "/Body/Total respect"),
                (tx("Fat"), "/Body/Fat"),
                (tx("Stamina"), "/Body/Stamina"),
                (tx("Muscle"), "/Body/Muscle"),
                (tx("Sex appeal"), "/Body/Sex appeal"),
                (tx("Lung capacity"), "/Body/Lung capacity"),
                (tx("Luck"), "/Body/Luck"),
            ],
        },
        Section {
            title: tx("Skills"),
            rows: &[
                (tx("Driving skill"), "/Skills/Driving skill"),
                (tx("Flying skill"), "/Skills/Flying skill"),
                (tx("Bike skill"), "/Skills/Bike skill"),
                (tx("Cycling skill"), "/Skills/Cycling skill"),
                (tx("Gambling"), "/Skills/Gambling"),
                (tx("Pistol"), "/Skills/Pistol"),
                (tx("Silenced pistol"), "/Skills/Silenced pistol"),
                (tx("Desert Eagle"), "/Skills/Desert Eagle"),
                (tx("Shotgun"), "/Skills/Shotgun"),
                (tx("Sawn-off shotgun"), "/Skills/Sawn-off shotgun"),
                (tx("Combat shotgun"), "/Skills/Combat shotgun"),
                (tx("Machine pistol"), "/Skills/Machine pistol"),
                (tx("SMG"), "/Skills/SMG"),
                (tx("AK-47"), "/Skills/AK-47"),
                (tx("M4"), "/Skills/M4"),
                (tx("Rifle"), "/Skills/Rifle"),
            ],
        },
        Section {
            title: tx("Collectibles"),
            rows: &[
                (tx("Gang tags sprayed"), "/Collectibles/Gang tags sprayed"),
                (tx("Snapshots taken"), "/Collectibles/Snapshots taken"),
                (tx("Horseshoes collected"), "/Collectibles/Horseshoes collected"),
                (tx("Oysters collected"), "/Collectibles/Oysters collected"),
                (tx("Unique jumps found"), "/Collectibles/Unique jumps found"),
                (tx("Unique jumps done"), "/Collectibles/Unique jumps done"),
            ],
        },
        Section {
            title: tx("Girlfriends"),
            rows: &[
                ("Denise", "/Girlfriends/Denise"),
                ("Michelle", "/Girlfriends/Michelle"),
                ("Helena", "/Girlfriends/Helena"),
                ("Barbara", "/Girlfriends/Barbara"),
                ("Katie", "/Girlfriends/Katie"),
                ("Millie", "/Girlfriends/Millie"),
            ],
        },
        Section {
            title: tx("World"),
            rows: &[
                (tx("Hour"), "/World/Hour"),
                (tx("Minute"), "/World/Minute"),
                (tx("Weather"), "/World/Weather"),
            ],
        },
        Section {
            title: tx("Statistics"),
            rows: &[
                (tx("Progress made"), "/Statistics/Progress made"),
                (tx("Missions passed"), "/Statistics/Missions passed"),
                (tx("Days passed"), "/Statistics/Days passed"),
                (tx("Territories held"), "/Statistics/Territories held"),
                (tx("Times busted"), "/Statistics/Times busted"),
                (tx("Times wasted"), "/Statistics/Times wasted"),
                (tx("Times cheated"), "/Statistics/Times cheated"),
                (tx("People killed by the player"), "/Statistics/People killed by the player"),
                (tx("Cars exploded"), "/Statistics/Cars exploded"),
                (tx("Boats exploded"), "/Statistics/Boats exploded"),
                (tx("Rounds fired"), "/Statistics/Rounds fired"),
                (tx("Highest Vigilante level"), "/Statistics/Highest Vigilante level"),
                (tx("Highest Paramedic level"), "/Statistics/Highest Paramedic level"),
                (tx("Highest Firefighter level"), "/Statistics/Highest Firefighter level"),
            ],
        },
    ],
    lists: &[],
    tables: &[
        Table { title: tx("Weapons"), path: "/Weapons", name: &[], cols: &[(tx("Weapon"), "/Weapon"), (tx("Ammo"), "/Ammo")], only: &[], names: &[] },
        Table { title: tx("Story"), path: "/Story", name: &[], cols: &[(tx("Next mission"), "/Next mission"), (tx("Passed"), "/Passed")], only: &[], names: &[] },
        Table { title: tx("Catalina's robberies"), path: "/Robberies", name: &[], cols: &[(tx("Done"), "/Done")], only: &[], names: &[] },
    ],
};

// ------------------------------------------------------------------ Ni no Kuni II

const NNK2_MAX: &str = tx("Sets every ingredient and crafting material in this list to 999, the most the game holds, including the ones you haven't found yet. Remedies, sweets and meals are left alone.");

const fn nnk2_items(title: &'static str, path: &'static str, max: Option<&'static [&'static str]>) -> List {
    let max = match max {
        Some(ids) => Some(Max { ids, cap: 999, caps: &[], estimate: false, label: "", about: NNK2_MAX }),
        None => None,
    };
    List { title, path, shape: Shape::Map, names: &[], max }
}

const NINOKUNI2: Spec = Spec {
    name: "Ni no Kuni II: Revenant Kingdom",
    tab: "Kingdom",
    accent: (60, 130, 170),
    kind: Some(crate::fmt::ninokuni2::KIND),
    markers: &["/Save/Guilders"],
    subtitle: tx("Money, difficulty, experience, HP, MP, items, ingredients, and materials."),
    place: tx("data.bin in the USERDATA00 … USERDATA31 and AUTOSAVE folders of Steam\\userdata\\<account>\\589360\\remote."),
    note: tx("Every item is listed, held or not: give one you don't have a count to add it, or set a count to 0 to take the item out. Saves from before the expansions have room for fewer items, so some you don't have are missing from their lists. Turn Steam Cloud off for this game first, or the old save may come back."),
    tiles: &[
        (tx("Guilders"), "/Save/Guilders"),
        (tx("Kingsguilders"), "/Save/Kingsguilders"),
        (tx("Tokens"), "/Save/Tokens"),
    ],
    sections: &[
        Section {
            title: tx("Saved game"),
            rows: &[
                (tx("Difficulty"), "/Save/Difficulty"),
                (tx("Play time (seconds)"), "/Save/Play time (seconds)"),
                (tx("Saved on"), "/Save/Saved on"),
            ],
        },
        Section {
            title: tx("Statistics"),
            rows: &[
                (tx("Side quests finished"), "/Save/Side quests finished"),
                (tx("Skirmishes won"), "/Save/Skirmishes won"),
                (tx("Dreamers' Mazes cleared"), "/Save/Dreamers' Mazes cleared"),
                (tx("Enemies defeated"), "/Save/Enemies defeated"),
                (tx("Total damage dealt"), "/Save/Total damage dealt"),
                (tx("Highest damage in one hit"), "/Save/Highest damage in one hit"),
                (tx("Skills used"), "/Save/Skills used"),
                (tx("Jumps"), "/Save/Jumps"),
                (tx("Meals cooked"), "/Save/Meals cooked"),
                (tx("Weapons made"), "/Save/Weapons made"),
                (tx("Weapon upgrades"), "/Save/Weapon upgrades"),
                (tx("Spell upgrades"), "/Save/Spell upgrades"),
            ],
        },
    ],
    lists: &[
        nnk2_items(tx("Remedies"), "/Items/Remedies", None),
        nnk2_items(tx("Higgledy sweets"), "/Items/Higgledy sweets", None),
        nnk2_items(tx("Meals"), "/Items/Meals", None),
        nnk2_items(tx("Ingredients"), "/Items/Ingredients", Some(&nnk2::INGREDIENTS)),
        nnk2_items(tx("Cloth, leather and thread"), "/Items/Cloth, leather and thread", Some(&nnk2::CLOTH)),
        nnk2_items(tx("Ore, wood and other materials"), "/Items/Ore, wood and other materials", Some(&nnk2::ORE)),
        nnk2_items(tx("Other items"), "/Items/Other items", None),
    ],
    tables: &[Table {
        title: tx("Party"),
        path: "/Party",
        name: &[],
        cols: &[(tx("Level"), "/Level"), (tx("Experience"), "/Experience"), (tx("HP"), "/HP"), (tx("MP"), "/MP")],
        only: &[],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Jade Empire

const JADE: Spec = Spec {
    name: "Jade Empire: Special Edition",
    tab: "Character",
    accent: (70, 150, 120),
    kind: Some(crate::fmt::jade::KIND),
    markers: &["/Character/Body"],
    subtitle: tx("Money, level, experience, attributes, alignment, health, chi, focus, appearance, and follower levels."),
    place: tx("save.sac in the save\\<save name> folders where the game is installed."),
    note: tx("Alignment runs from 0 (Closed Fist) to 255 (Open Palm), with 128 in the middle. Raising the level here gives no attribute points by itself: set those under Unspent attribute points."),
    tiles: &[
        (tx("Silver"), "/Character/Silver"),
        (tx("Level"), "/Character/Level"),
        (tx("Experience"), "/Character/Experience"),
        (tx("Unspent attribute points"), "/Character/Unspent attribute points"),
    ],
    sections: &[
        Section {
            title: tx("Attributes"),
            rows: &[
                (tx("Body (health)"), "/Character/Body"),
                (tx("Mind (focus)"), "/Character/Mind"),
                (tx("Spirit (chi)"), "/Character/Spirit"),
                (tx("Charm (persuasion)"), "/Character/Charm"),
                (tx("Intuition"), "/Character/Intuition"),
                (tx("Intimidation"), "/Character/Intimidation"),
                (tx("Closed Fist to Open Palm"), "/Character/Alignment (0 Closed Fist, 255 Open Palm)"),
            ],
        },
        Section {
            title: tx("Health, chi and focus"),
            rows: &[
                (tx("Health"), "/Character/Health"),
                (tx("Health (maximum)"), "/Character/Health (maximum)"),
                (tx("Chi"), "/Character/Chi"),
                (tx("Chi (maximum)"), "/Character/Chi (maximum)"),
                (tx("Focus"), "/Character/Focus"),
                (tx("Focus (maximum)"), "/Character/Focus (maximum)"),
            ],
        },
        Section {
            title: tx("Character"),
            rows: &[
                (tx("Name"), "/Character/Name"),
                (tx("Appearance"), "/Character/Appearance"),
                (tx("Amulet sockets"), "/Character/Amulet sockets"),
                (tx("Enemies defeated"), "/Character/Enemies defeated"),
                (tx("Chapter"), "/Character/Chapter"),
            ],
        },
    ],
    lists: &[],
    tables: &[
        Table {
            title: tx("Fighting styles"),
            path: "/Styles",
            name: &[],
            cols: &[(tx("Level"), "/Level"), (tx("Time used (seconds)"), "/Time used (seconds)")],
            only: &[],
            names: &[],
        },
        Table {
            title: tx("Companions"),
            path: "/Followers",
            name: &[],
            cols: &[(tx("Level"), "/Level"), (tx("Time fought (seconds)"), "/Time fought (seconds)")],
            only: &[],
            names: &[],
        },
        Table { title: tx("Gems"), path: "/Gems", name: &[], cols: &[(tx("Gem"), "/Gem")], only: &[], names: &[] },
        Table { title: tx("Carried items"), path: "/Carried", name: &[], cols: &[(tx("Kind"), "/Kind")], only: &[], names: &[] },
    ],
};
