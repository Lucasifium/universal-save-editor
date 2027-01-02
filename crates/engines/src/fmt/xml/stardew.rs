//! What Stardew Valley's lists can hold: professions, recipes, collections and mail flags.

/// (skill, level key, [(level 5 profession id, name, [(level 10 id, name); 2]); 2]).
pub type Tree = (&'static str, &'static str, [(u8, &'static str, [(u8, &'static str); 2]); 2]);

pub const PROFESSIONS: [Tree; 5] = [
    ("Farming", "farmingLevel", [(0, "Rancher", [(2, "Coopmaster"), (3, "Shepherd")]), (1, "Tiller", [(4, "Artisan"), (5, "Agriculturist")])]),
    ("Fishing", "fishingLevel", [(6, "Fisher", [(8, "Angler"), (9, "Pirate")]), (7, "Trapper", [(10, "Mariner"), (11, "Luremaster")])]),
    ("Foraging", "foragingLevel", [(12, "Forester", [(14, "Lumberjack"), (15, "Tapper")]), (13, "Gatherer", [(16, "Botanist"), (17, "Tracker")])]),
    ("Mining", "miningLevel", [(18, "Miner", [(20, "Blacksmith"), (21, "Prospector")]), (19, "Geologist", [(22, "Excavator"), (23, "Gemologist")])]),
    ("Combat", "combatLevel", [(24, "Fighter", [(26, "Brute"), (27, "Defender")]), (25, "Scout", [(28, "Acrobat"), (29, "Desperado")])]),
];

/// The recipes the game has, as the save spells them (`list<TAB>name` per line).
pub fn recipe_names(list: &str) -> Vec<&'static str> {
    packed_text!("fmt/xml/stardew_names.tsv").lines().filter_map(|l| l.split_once('\t')).filter(|(k, _)| *k == list).map(|(_, n)| n).collect()
}

/// (id, name) of the items a collection list knows; `kind` is `fish`, `mineral` or `artifact`.
pub fn item_names(kind: &str) -> Vec<(&'static str, &'static str)> {
    include_str!("stardew_collections.tsv").lines().filter_map(|l| l.split_once('\t')).filter(|(k, _)| *k == kind).filter_map(|(_, r)| r.split_once('\t')).collect()
}

pub fn collection_kind(list: &str) -> &'static str {
    match list {
        "fish" => "fish",
        "minerals" => "mineral",
        _ => "artifact",
    }
}

/// (room as `bundleData` names it, its mail flag).
pub const ROOMS: [(&str, &str); 6] = [
    ("Pantry", "ccPantry"),
    ("Crafts Room", "ccCraftsRoom"),
    ("Fish Tank", "ccFishTank"),
    ("Boiler Room", "ccBoilerRoom"),
    ("Vault", "ccVault"),
    ("Bulletin Board", "ccBulletin"),
];

/// The entries each list offers besides the ones the save already has.
pub fn offered(list: &str) -> Vec<String> {
    match list {
        "professions" => PROFESSIONS.iter().flat_map(|t| t.2.iter().flat_map(|p| std::iter::once(p.0).chain(p.2.iter().map(|s| s.0)))).map(|n| n.to_string()).collect(),
        "cooking" | "crafting" => recipe_names(list).into_iter().map(String::from).collect(),
        "fish" | "minerals" | "artifacts" => item_names(collection_kind(list)).into_iter().map(|(id, _)| id.to_string()).collect(),
        "mail" => ROOMS.iter().map(|r| r.1.to_string()).chain(["ccIsComplete".to_string()]).collect(),
        _ => vec![],
    }
}
