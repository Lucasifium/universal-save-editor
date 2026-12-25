//! Difficulty and mode values that are chosen from a few named levels: a screen shows a button
//! per level instead of a bare number.

use crate::i18n::tr;

pub struct Choice {
    /// The game screen (`Spec::name`) it belongs to.
    pub spec: &'static str,
    pub caption: &'static str,
    pub ptr: &'static str,
    /// `(name, stored value)`.
    pub levels: &'static [(&'static str, i64)],
}

pub const CHOICES: &[Choice] = &[
    Choice { spec: "Farming Simulator 19, 22 and 25: savegame", caption: "Economic difficulty", ptr: "/careerSavegame/settings/economicDifficulty", levels: &[("Easy", 1), ("Normal", 2), ("Hard", 3)] },
    Choice { spec: "Farming Simulator 19, 22 and 25: savegame", caption: "Difficulty", ptr: "/careerSavegame/settings/difficulty", levels: &[("Easy", 1), ("Normal", 2), ("Hard", 3)] },
    Choice { spec: "Farming Simulator 17", caption: "Difficulty", ptr: "/careerSavegame/settings/difficulty", levels: &[("Easy", 1), ("Normal", 2), ("Hard", 3)] },
    Choice { spec: "Farming Simulator 15", caption: "Difficulty", ptr: "/careerSavegame/@difficulty", levels: &[("Easy", 1), ("Normal", 2), ("Hard", 3)] },
    Choice { spec: "Farming Simulator 2013", caption: "Difficulty", ptr: "/careerSavegame/@difficulty", levels: &[("Easy", 1), ("Normal", 2), ("Hard", 3)] },
    Choice { spec: "Farming Simulator 2011", caption: "Difficulty", ptr: "/careerSavegame/@difficulty", levels: &[("Easy", 1), ("Normal", 2), ("Hard", 3)] },
    Choice { spec: "Kingdom Rush and Kingdom Rush Frontiers", caption: "Difficulty", ptr: "/difficulty", levels: &[("Casual", 1), ("Normal", 2), ("Veteran", 3), ("Impossible", 4)] },
    Choice { spec: "Kingdom Rush Origins", caption: "Difficulty", ptr: "/difficulty", levels: &[("Casual", 1), ("Normal", 2), ("Veteran", 3), ("Impossible", 4)] },
    Choice { spec: "Kingdom Rush 5: Alliance TD", caption: "Difficulty", ptr: "/difficulty", levels: &[("Casual", 1), ("Normal", 2), ("Veteran", 3), ("Impossible", 4)] },
];

/// A value picked by name from a long list, such as a class or a weapon.
pub struct Pick {
    /// The game screen (`Spec::name`) it belongs to.
    pub spec: &'static str,
    pub caption: &'static str,
    pub ptr: &'static str,
    /// What 0 means, when the value may be empty.
    pub none: Option<&'static str>,
    /// `(stored value, the game's own name)`.
    pub names: &'static [(i64, &'static str)],
}

use crate::fmt::rogue2_names as rl2;

pub const PICKS: &[Pick] = &[
    Pick { spec: "Ghostrunner", caption: "Equipped sword", ptr: "/Swords/SelectedID", none: None, names: GHOSTRUNNER_SWORDS },
    Pick { spec: "Rogue Legacy 2", caption: "Class", ptr: "/CurrentCharacter/ClassType/value__", none: None, names: rl2::CLASSES },
    Pick { spec: "Rogue Legacy 2", caption: "Weapon", ptr: "/CurrentCharacter/Weapon/value__", none: None, names: rl2::WEAPONS },
    Pick { spec: "Rogue Legacy 2", caption: "Talent", ptr: "/CurrentCharacter/Talent/value__", none: None, names: rl2::TALENTS },
    Pick { spec: "Rogue Legacy 2", caption: "Spell", ptr: "/CurrentCharacter/Spell/value__", none: None, names: rl2::SPELLS },
    Pick { spec: "Rogue Legacy 2", caption: "First trait", ptr: "/CurrentCharacter/TraitOne/value__", none: Some("No trait"), names: rl2::TRAITS },
    Pick { spec: "Rogue Legacy 2", caption: "Second trait", ptr: "/CurrentCharacter/TraitTwo/value__", none: Some("No trait"), names: rl2::TRAITS },
];

/// Swords 15 to 21 came with updates and have no public name, so they aren't offered.
const GHOSTRUNNER_SWORDS: &[(i64, &str)] = &[(0, "Seisouken"), (1, "TsuruGR-74"), (2, "Sentinel"), (3, "Twilight Seisouken"), (4, "Yama"), (5, "Kinteki Seisouken"), (6, "Venom TsuruGR"), (7, "Vintage Sentinel"), (8, "TsuruGR Nini-chan"), (9, "Modified Carbon Yama"), (10, "Izanami"), (11, "Void Dragon TsuruGR"), (12, "Izanami Unchained"), (13, "Dharma Street Yama"), (14, "Chrome Izanami")];

/// Values whose total the game keeps as well: `(screen, edited value, total)`. The total moves by as
/// much as the value did.
pub const TOTALS: &[(&str, &str, &str)] = &[("PAYDAY 2", "/SkillTreeManager/specializations/points", "/SkillTreeManager/specializations/total_points")];

/// Values the game keeps twice: `(screen, edited value, copy)`. When the first is changed the copy
/// is set to the same number, so the two never disagree. A copy that is a yes or no ("owned" beside
/// a count) is set to whether the number is above 0, and a copy kept as text stays text.
pub const MIRRORS: &[(&str, &str, &str)] = &[
    // The expedition's resources stand in the campaign's progress and the snapshot as well. The
    // progress inside the snapshot is older and keeps its own numbers.
    ("Pathway", "/exploration/player/resources/cash", "/progress/resources/cash"),
    ("Pathway", "/exploration/player/resources/cash", "/explorationSnapshot/player/resources/cash"),
    ("Pathway", "/exploration/player/resources/fuel", "/progress/resources/fuel"),
    ("Pathway", "/exploration/player/resources/fuel", "/explorationSnapshot/player/resources/fuel"),
    ("Pathway", "/exploration/player/resources/maxFuel", "/progress/resources/maxFuel"),
    ("Pathway", "/exploration/player/resources/maxFuel", "/explorationSnapshot/player/resources/maxFuel"),
    ("Pathway", "/exploration/player/resources/ammo", "/progress/resources/ammo"),
    ("Pathway", "/exploration/player/resources/ammo", "/explorationSnapshot/player/resources/ammo"),
    ("Pathway", "/exploration/player/resources/maxAmmo", "/progress/resources/maxAmmo"),
    ("Pathway", "/exploration/player/resources/maxAmmo", "/explorationSnapshot/player/resources/maxAmmo"),
    ("Pathway", "/exploration/player/resources/supplies", "/progress/resources/supplies"),
    ("Pathway", "/exploration/player/resources/supplies", "/explorationSnapshot/player/resources/supplies"),
    ("Pathway", "/exploration/player/resources/maxSupplies", "/progress/resources/maxSupplies"),
    ("Pathway", "/exploration/player/resources/maxSupplies", "/explorationSnapshot/player/resources/maxSupplies"),
    // The persistent manager keeps the Tears in hand again.
    ("Blasphemous", "/commonElements/ID_STATS/currentValues/Purge", "/commonElements/ID_PERSISTENT_MANAGER/Purge"),
    // The line under <info> is the load menu's; the faction's account and the statistic hold the
    // same credits (the account's other places are added in `copies`).
    ("X Rebirth", "/savegame/info/player/@money", "/savegame/universe/factions/faction/=?@id=player/account/@amount"),
    ("X Rebirth", "/savegame/info/player/@money", "/savegame/stats/stat/=?@id=money_player/@value"),
    ("The Banner Saga", "/caravans/=?name=rookcaravan/legend/renown", "/caravans/=?name=rookcaravan/vars/renown"),
    ("The Banner Saga", "/caravans/=?name=hakoncaravan/legend/renown", "/caravans/=?name=hakoncaravan/vars/renown"),
    ("The Banner Saga 2", "/caravans/=?name=hero_caravan/legend/renown", "/caravans/=?name=hero_caravan/vars/renown"),
    ("The Banner Saga 2", "/caravans/=?name=bolverk_caravan/legend/renown", "/caravans/=?name=bolverk_caravan/vars/renown"),
    ("The Banner Saga 2", "/caravans/=?name=iver_caravan/legend/renown", "/caravans/=?name=iver_caravan/vars/renown"),
    ("The Banner Saga 3", "/caravans/=?name=hero_caravan/legend/renown", "/caravans/=?name=hero_caravan/vars/renown"),
    ("The Banner Saga 3", "/caravans/=?name=iver_caravan/legend/renown", "/caravans/=?name=iver_caravan/vars/renown"),
    ("House Flipper", "/moneyProgress/Money", "/moneyProgress/_money"),
    ("ABZÛ", "/DataPermanent/Seashells", "/DataPermanent/Achievements/ACH_COLLECTOR/Cur"),
    ("ABZÛ", "/DataPermanent/MeditationPoints", "/DataPermanent/Achievements/ACH_ZENMASTER/Cur"),
    ("ABZÛ", "/DataPermanent/Craters", "/DataPermanent/Achievements/ACH_ECOSYSTEM/Cur"),
    // The header the load list reads keeps the day.
    ("Potion Craft: Alchemist Simulator", "/1/day", "/0/day"),
    ("PC Building Simulator", "/2/m_cash", "/0/m_cash"),
    ("PC Building Simulator", "/2/m_kudos", "/0/m_kudos"),
    // The slot list of the load menu keeps the level again, under the file's own name.
    ("Asterigos: Curse of the Stars", "/SaveGameDataBase/=?GroupName=Internal_PlayerData/Data/=?Key=PlayerLevel/Value", "/SaveGameDataBase/=?GroupName=SaveGameIndex_Level/Data/0/Value"),
    ("Voidtrain", "/WorldSaveData/SaveInfo/MapsCompleted", "/WorldSaveData/MapsCompleted"),
    // The race totals stand in the campaign in play, in the profile and in the campaign's slot.
    // Only the first slot's copy is written, and only while that slot is the one in play.
    ("Horizon Chase Turbo", "/CurrentCampaignData/TotalRaceCount", "/TotalRaceCount"),
    ("Horizon Chase Turbo", "/CurrentCampaignData/TotalRaceCount", "/=?CurrentCampaignSlot=0/CampaignSlots/0/TotalRaceCount"),
    ("Horizon Chase Turbo", "/TotalRaceCount", "/CurrentCampaignData/TotalRaceCount"),
    ("Horizon Chase Turbo", "/TotalRaceCount", "/=?CurrentCampaignSlot=0/CampaignSlots/0/TotalRaceCount"),
    ("Horizon Chase Turbo", "/CurrentCampaignData/TotalRaceTime", "/TotalRaceTime"),
    ("Horizon Chase Turbo", "/CurrentCampaignData/TotalRaceTime", "/=?CurrentCampaignSlot=0/CampaignSlots/0/TotalRaceTime"),
    // The token count stands in the same three places.
    ("Horizon Chase Turbo", "/CurrentCampaignData/NumberOfTokens", "/NumberOfTokens"),
    ("Horizon Chase Turbo", "/CurrentCampaignData/NumberOfTokens", "/=?CurrentCampaignSlot=0/CampaignSlots/0/NumberOfTokens"),
    // The truck's running state keeps the fuel again.
    ("Hard Truck Apocalypse", "/General/DynamicScene/Object/=?@Prototype=player/Object/Parts/CHASSIS/@Fuel", "/General/DynamicScene/Object/=?@Prototype=player/Object/Parts/CHASSIS/Runtime/@Fuel"),
    ("The Dark Occult", "/Talisman_Count", "/PlayerAttributes/TalismansCounter_10_5B787EE648A7B5756FFEFD93C26DEDCF"),
    ("Ultimate Fishing Simulator", "/BAIT_MAGGOT_01_amount", "/BAIT_MAGGOT_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_RED_WORM_01_amount", "/BAIT_RED_WORM_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_WAX_WORM_01_amount", "/BAIT_WAX_WORM_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_LEECH_01_amount", "/BAIT_LEECH_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_FLY_01_amount", "/BAIT_FLY_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_DRAGONFLY_01_amount", "/BAIT_DRAGONFLY_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_GRASS_HOPPER_01_amount", "/BAIT_GRASS_HOPPER_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_BREAD_01_amount", "/BAIT_BREAD_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_CORN_01_amount", "/BAIT_CORN_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_PEA_01_amount", "/BAIT_PEA_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_CHEESE_01_amount", "/BAIT_CHEESE_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_DOUGH_BALL_01_amount", "/BAIT_DOUGH_BALL_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_SEMOLINA_BALL_01_amount", "/BAIT_SEMOLINA_BALL_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_MARSHMALLOW_01_amount", "/BAIT_MARSHMALLOW_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_ARTIFICIAL_EGG_01_amount", "/BAIT_ARTIFICIAL_EGG_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_NATURAL_EGG_01_amount", "/BAIT_NATURAL_EGG_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_CUTBAIT_01_amount", "/BAIT_CUTBAIT_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_CUTBAIT_02_amount", "/BAIT_CUTBAIT_02_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_YOUNG_FISH_S_01_amount", "/BAIT_YOUNG_FISH_S_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_YOUNG_FISH_M_01_amount", "/BAIT_YOUNG_FISH_M_01_isBought"),
    ("Ultimate Fishing Simulator", "/BAIT_YOUNG_FISH_L_01_amount", "/BAIT_YOUNG_FISH_L_01_isBought"),
];

/// `v` in the form `old` has: a number the save also keeps as text stays text there.
pub fn same_kind(v: &serde_json::Value, old: &serde_json::Value) -> serde_json::Value {
    match (v, old) {
        (serde_json::Value::Number(n), serde_json::Value::String(_)) => n.to_string().into(),
        (serde_json::Value::String(t), serde_json::Value::Number(_)) => t.parse::<serde_json::Number>().map_or_else(|_| old.clone(), Into::into),
        _ => v.clone(),
    }
}

/// Tables whose rows are named by an id that another list of the same save explains:
/// `(screen, table path, [(list path, pointer of the id inside an entry, pointer of the name)])`.
pub const NAME_LOOKUPS: &[(&str, &str, &[(&str, &str, &str)])] = &[(
    "Space Engineers",
    "/MyObjectBuilder_Checkpoint/SessionComponents/MyObjectBuilder_SessionComponent/=MyObjectBuilder_BankingSystem/Accounts/MyObjectBuilder_AccountEntry",
    &[
        ("/MyObjectBuilder_Checkpoint/Identities/MyObjectBuilder_Identity", "/IdentityId", "/DisplayName"),
        ("/MyObjectBuilder_Checkpoint/Factions/Factions/MyObjectBuilder_Faction", "/FactionId", "/Name"),
    ],
), (
    // Asterigos keeps an item's number and its name in two lists under the same key.
    ASTERIGOS,
    "/SaveGameDataBase/=?GroupName=Internal_PlayerItem_StackCount/Data",
    &[("/SaveGameDataBase/=?GroupName=Internal_PlayerItem_DataName/Data", "/Key", "/Value")],
), (
    ASTERIGOS,
    "/SaveGameDataBase/=?GroupName=Internal_StorageItem_StackCount/Data",
    &[("/SaveGameDataBase/=?GroupName=Internal_StorageItem_DataName/Data", "/Key", "/Value")],
)];

const ASTERIGOS: &str = "Asterigos: Curse of the Stars";

/// `ron_gas_barricadedsuspects_core` is the gas station in the Barricaded Suspects mode.
fn ready_or_not_mission(id: &str) -> Option<String> {
    let (place, mode) = id.strip_prefix("ron_")?.trim_end_matches("_core").rsplit_once('_')?;
    let place = match place {
        "datacenter" => "Data Center".to_string(),
        "gas" => "Gas Station".to_string(),
        other => crate::names::humanize(other),
    };
    let mode = match mode {
        "barricadedsuspects" => tr("Barricaded Suspects"),
        "activeshooter" => tr("Active Shooter"),
        "bombthreat" => tr("Bomb Threat"),
        "hostagerescue" => tr("Hostage Rescue"),
        "raid" => tr("Raid"),
        _ => return None,
    };
    Some(format!("{place}: {mode}"))
}

/// The name another list gives to `id` for this table, if any.
pub fn lookup_name(root: &serde_json::Value, spec: &str, table: &str, id: &str) -> Option<String> {
    if spec == "Ready or Not" {
        return ready_or_not_mission(id);
    }
    let (_, _, lists) = NAME_LOOKUPS.iter().find(|(s, t, _)| *s == spec && *t == table)?;
    for (list, id_ptr, name_ptr) in *lists {
        let list = super::resolve(root, list);
        let entries: Vec<&serde_json::Value> = match root.pointer(&list)? {
            serde_json::Value::Array(a) => a.iter().collect(),
            o @ serde_json::Value::Object(_) => vec![o],
            _ => continue,
        };
        for e in entries {
            let same = match e.pointer(id_ptr) {
                Some(serde_json::Value::String(s)) => s == id,
                Some(v) => v.to_string() == id,
                None => false,
            };
            if same {
                if let Some(n) = e.pointer(name_ptr).and_then(|v| v.as_str()).filter(|n| !n.is_empty()) {
                    return Some(n.to_string());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod lookup_tests {
    use super::*;

    #[test]
    fn x_rebirth_credits_reach_the_account_and_the_statistic() {
        let root = serde_json::json!({"savegame": {
            "info": {"player": {"@money": 5}},
            "universe": {
                "factions": {"faction": [{"@id": "argon", "account": {"@id": "[0x1]", "@amount": 1}}, {"@id": "player", "account": {"@id": "[0x3d]", "@amount": 5}}]},
                "component": [{"account": {"@id": "[0x3d]", "@amount": 5}}, {"account": {"@id": "[0x4]", "@amount": 2}}]},
            "stats": {"stat": [{"@id": "money_player", "@value": 5}]}}});
        let i = super::super::all().iter().position(|s| s.name == "X Rebirth").unwrap() as u16;
        let mut got = super::super::copies(i, &root, "/savegame/info/player/@money");
        got.sort();
        assert_eq!(got, [
            "/savegame/stats/stat/0/@value",
            "/savegame/universe/component/0/account/@amount",
            "/savegame/universe/factions/faction/1/account/@amount",
        ]);
    }

    #[test]
    fn a_cars_kilometres_reach_its_odometer() {
        let i = super::super::all().iter().position(|s| s.name == "Car Dealership Simulator 2").unwrap() as u16;
        let km = "/worldState/runtimeSaveables/a.id[1]/CarSaveData.74e46a23aad84b018e8a25b4949e1f99/Km";
        assert_eq!(super::super::copies(i, &serde_json::json!({}), km), [format!("{km}_Odo")]);
    }

    #[test]
    fn ferocious_rounds_reach_the_players_own_weapon() {
        let gun = |owner: &str| serde_json::json!({"typeID": "Firearm", "rounds": 3, "persitentID": format!("{owner}__Gadgets__R870 Socket__R870")});
        let root = serde_json::json!({"objects": [
            {"typeID": "InventorySystem.Inventory", "equipmentSlots": [{"equipment": [{"name": "R870", "data": {"rounds": 3}}]}]},
            gun("Soldier"), gun("Player_Full")]});
        let i = super::super::all().iter().position(|s| s.name == "Ferocious").unwrap() as u16;
        assert_eq!(super::super::copies(i, &root, "/objects/0/equipmentSlots/0/equipment/0/data/rounds"), ["/objects/2/rounds"]);
    }

    #[test]
    fn fishing_sim_world_counts_reach_the_statistics() {
        let stat = |n: &str| serde_json::json!({"StatName": n, "StatValue": 2});
        let root = serde_json::json!({"PlayerData": {
            "fish": [{"Name": "Pike_Trophy", "lakeId": "dtg_fishing_lake_alabama", "Quantity": 2}],
            "StatData": [stat("fish_fishCaught_alabama_species_Pike"), stat("fish_fishCaught_alabama_species__BOSS_Pike")]}});
        let i = super::super::all().iter().position(|s| s.name == "Fishing Sim World").unwrap() as u16;
        assert_eq!(super::super::copies(i, &root, "/PlayerData/fish/0/Quantity"), ["/PlayerData/StatData/1/StatValue"]);
    }

    #[test]
    fn horizon_chase_slot_copy_is_written_only_while_its_slot_is_in_play() {
        let slot = MIRRORS.iter().find(|m| m.0 == "Horizon Chase Turbo" && m.2.contains("CampaignSlots")).unwrap().2;
        let mut root = serde_json::json!({"CurrentCampaignSlot": 0, "CampaignSlots": [{"TotalRaceCount": 1}]});
        assert_eq!(super::super::resolve(&root, slot), "/CampaignSlots/0/TotalRaceCount");
        root["CurrentCampaignSlot"] = 1.into();
        assert_eq!(root.pointer(&super::super::resolve(&root, slot)), None);
    }

    #[test]
    fn pathway_resources_reach_their_other_places() {
        let root = serde_json::json!({"exploration": {"player": {"resources": {"cash": 5}}}});
        let i = super::super::all().iter().position(|s| s.name == "Pathway").unwrap() as u16;
        let got = super::super::copies(i, &root, "/exploration/player/resources/cash");
        assert_eq!(got, ["/progress/resources/cash", "/explorationSnapshot/player/resources/cash"]);
    }

    #[test]
    fn a_pathway_member_is_kept_in_all_three_places() {
        let i = super::super::all().iter().position(|s| s.name == "Pathway").unwrap() as u16;
        let root = serde_json::json!({
            "exploration": {"party": [{"entityId": "baron"}]},
            "explorationSnapshot": {"party": [{"entityId": "natalya"}, {"entityId": "baron"}]},
            "progress": {"characterProgress": [{"key": "omar", "value": {}}, {"key": "baron", "value": {}}]},
        });
        let copies = |field: &str| super::super::copies(i, &root, &format!("/exploration/party/0/{field}"));
        assert_eq!(copies("xp"), ["/explorationSnapshot/party/1/xp", "/progress/characterProgress/1/value/xp"]);
        assert_eq!(copies("hp"), ["/explorationSnapshot/party/1/hp"]);
        assert!(copies("entityId").is_empty());
    }

    #[test]
    fn space_engineers_credits_are_named_from_identities_and_factions() {
        let root = serde_json::json!({"MyObjectBuilder_Checkpoint": {
            "Identities": {"MyObjectBuilder_Identity": [{"IdentityId": 7, "DisplayName": "Pilot"}]},
            "Factions": {"Factions": {"MyObjectBuilder_Faction": [{"FactionId": 9, "Name": "Space Pirates"}]}}}});
        let t = NAME_LOOKUPS[0].1;
        assert_eq!(lookup_name(&root, "Space Engineers", t, "7").as_deref(), Some("Pilot"));
        assert_eq!(lookup_name(&root, "Space Engineers", t, "9").as_deref(), Some("Space Pirates"));
        assert_eq!(lookup_name(&root, "Space Engineers", t, "11"), None);
    }
}
