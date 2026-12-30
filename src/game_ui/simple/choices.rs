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

/// Values the save keeps beside the two parts they are the sum of: `(screen, value, the part that
/// stays, the part that takes the rest)`, each the end of a pointer in one record. A trucker's
/// need is its permanent value plus what has drained from it.
pub const SUMS: &[(&str, &str, &str, &str)] = &[("Alaskan Road Truckers", "/CurrentValue", "/PermanentValue", "/TemporaryValue")];

/// Values the game keeps twice: `(screen, edited value, copy)`. When the first is changed the copy
/// is set to the same number, so the two never disagree. A copy that is a yes or no ("owned" beside
/// a count) is set to whether the number is above 0, and a copy kept as text stays text.
pub const MIRRORS: &[(&str, &str, &str)] = &[
    // The slot list's own copies.
    ("Paper Mario: The Origami King (Switch)", "/Pouch/coin", "/Header/Coin"),
    ("Paper Mario: The Origami King (Switch)", "/Pouch/hp", "/Header/HP"),
    ("Paper Mario: The Origami King (Switch)", "/Pouch/hp_max", "/Header/MaxHP"),
    // Some saves write the colony's name element twice.
    ("Planetbase", "/save-game/colony/name/0/@value", "/save-game/colony/name/1/@value"),
    // The load menu's own copies.
    ("Parisian Brasserie Simulator", "/BrasserieManager/fMoney", "/SaveInfo/fMoney"),
    ("Parisian Brasserie Simulator", "/BrasserieManager/fSatisfaction", "/SaveInfo/fCustomerSatisfaction"),
    ("Parisian Brasserie Simulator", "/BrasserieManager/sName", "/SaveInfo/sBrasserieName"),
    // The hunter's own guild card carries the rank as well.
    ("Monster Hunter Rise", "/**/?_HunterRankPoint/_HunterRank", "/**/MyData/HunterRank"),
    // RIDE 5 keeps the credits spent again among the career's own counts.
    ("RIDE 4", "/PlayerProfile/PlayerProgress/SavedRewardData/SpentPlayerCredits", "/PlayerProfile/PlayerProgress/CreditsSpentTotal"),
    // The report of the day in play carries the day's number too.
    ("Alien Market Simulator", "/b96005c7-7ac4-41b6-8efe-eba6fcfd1c23/value/=?components~10~1__type=GameManager,Assembly-CSharp/components/0/DayCount", "/b96005c7-7ac4-41b6-8efe-eba6fcfd1c23/value/=?components~10~1__type=DailyReportManager,Assembly-CSharp/components/0/currentProperties/DayNo"),
    // The dialogue variables hold the player's coins, flowers and health again.
    ("Big Hops", "/itemStates/=?uniqueName=Player/propertyStates/=?type=PlayerCollection/fields/=?name=coins/value", "/itemStates/=?uniqueName=YarnVariableStorage/propertyStates/=?type=YarnVariableStorageItem/properties/=?name=serializedFields/value/fields/=?value~1fields~10~1value=$player_playercollection_coins/value/fields/=?name=value/value"),
    ("Big Hops", "/itemStates/=?uniqueName=Player/propertyStates/=?type=PlayerCollection/fields/=?name=coins/value", "/itemStates/=?uniqueName=YarnVariableStorage/propertyStates/=?type=YarnVariableStorageItem/properties/=?name=serializedFields/value/fields/=?value~1fields~10~1value=$NumCoins/value/fields/=?name=value/value"),
    ("Big Hops", "/itemStates/=?uniqueName=Player/propertyStates/=?type=PlayerCollection/fields/=?name=flowers/value", "/itemStates/=?uniqueName=YarnVariableStorage/propertyStates/=?type=YarnVariableStorageItem/properties/=?name=serializedFields/value/fields/=?value~1fields~10~1value=$player_playercollection_flowers/value/fields/=?name=value/value"),
    ("Big Hops", "/itemStates/=?uniqueName=Player/propertyStates/=?type=PlayerCollection/fields/=?name=flowers/value", "/itemStates/=?uniqueName=YarnVariableStorage/propertyStates/=?type=YarnVariableStorageItem/properties/=?name=serializedFields/value/fields/=?value~1fields~10~1value=$NumFlowers/value/fields/=?name=value/value"),
    ("Big Hops", "/itemStates/=?uniqueName=Player/propertyStates/=?type=PlayerHealth/fields/=?name=health/value", "/itemStates/=?uniqueName=YarnVariableStorage/propertyStates/=?type=YarnVariableStorageItem/properties/=?name=serializedFields/value/fields/=?value~1fields~10~1value=$player_playerhealth_health/value/fields/=?name=value/value"),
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
    // A save made with the Everest mod loader lists the base game's figures again among the level sets.
    ("Celeste", "/SaveData/UnlockedAreas", "/SaveData/LevelSets/LevelSetStats/=?@Name=Celeste/UnlockedAreas"),
    ("Celeste", "/SaveData/TotalStrawberries", "/SaveData/LevelSets/LevelSetStats/=?@Name=Celeste/TotalStrawberries"),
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
    // The slot's summary under `meta` shows the money and the level again.
    ("Shred a Billion", "/entries/economy/dollars", "/meta/dollars"),
    ("Shred a Billion", "/entries/level/level", "/meta/level"),
    // An attribute is built from its starting dice, the first entry of its list of causes, and its
    // highest value stands beside it.
    ("Disco Elysium", "/characterSheet/intellect/value", "/characterSheet/intellect/maximumValue"),
    ("Disco Elysium", "/characterSheet/intellect/value", "/characterSheet/AbilityModifierCauseMap/INT/=?type=INITIAL_DICE/amount"),
    ("Disco Elysium", "/characterSheet/psyche/value", "/characterSheet/psyche/maximumValue"),
    ("Disco Elysium", "/characterSheet/psyche/value", "/characterSheet/AbilityModifierCauseMap/PSY/=?type=INITIAL_DICE/amount"),
    ("Disco Elysium", "/characterSheet/fysique/value", "/characterSheet/fysique/maximumValue"),
    ("Disco Elysium", "/characterSheet/fysique/value", "/characterSheet/AbilityModifierCauseMap/FYS/=?type=INITIAL_DICE/amount"),
    ("Disco Elysium", "/characterSheet/motorics/value", "/characterSheet/motorics/maximumValue"),
    ("Disco Elysium", "/characterSheet/motorics/value", "/characterSheet/AbilityModifierCauseMap/MOT/=?type=INITIAL_DICE/amount"),
    ("ABZÛ", "/DataPermanent/Seashells", "/DataPermanent/Achievements/ACH_COLLECTOR/Cur"),
    ("ABZÛ", "/DataPermanent/MeditationPoints", "/DataPermanent/Achievements/ACH_ZENMASTER/Cur"),
    ("ABZÛ", "/DataPermanent/Craters", "/DataPermanent/Achievements/ACH_ECOSYSTEM/Cur"),
    // The header the load list reads keeps the day.
    ("Potion Craft: Alchemist Simulator", "/1/day", "/0/day"),
    ("PC Building Simulator", "/2/m_cash", "/0/m_cash"),
    // The calendar's rent day (an event of type 1) carries the amount too.
    ("PC Building Simulator", "/2/m_rent", "/2/m_calendar/m_events/=?m_type~1value__=1/m_param"),
    ("PC Building Simulator", "/2/m_kudos", "/0/m_kudos"),
    // The slot list of the load menu keeps the level again, under the file's own name.
    ("Asterigos: Curse of the Stars", "/SaveGameDataBase/=?GroupName=Internal_PlayerData/Data/=?Key=PlayerLevel/Value", "/SaveGameDataBase/=?GroupName=SaveGameIndex_Level/Data/0/Value"),
    ("Voidtrain", "/WorldSaveData/SaveInfo/MapsCompleted", "/WorldSaveData/MapsCompleted"),
    // Everyone in the squad keeps the squad's level again.
    ("Miasma Chronicles", "/SquadXPData/SquadLevel", "/PlayerUnits/=?Name=Elvis/SquadLevel"),
    ("Miasma Chronicles", "/SquadXPData/SquadLevel", "/PlayerUnits/=?Name=Diggs/SquadLevel"),
    ("Miasma Chronicles", "/SquadXPData/SquadLevel", "/PlayerUnits/=?Name=Jade/SquadLevel"),
    ("Miasma Chronicles", "/SquadXPData/SquadLevel", "/PlayerUnits/=?Name=BhaMahdi/SquadLevel"),
    // The world map keeps the fruit again.
    ("Marsupilami 2: Salsa Palombia", "/SaveData/WorldProgressionData/GlobalProgressionData/CurrentTotalFruitAmount", "/SaveData/WorldMapHistorySaveData/HistoryCollectedFruit"),
    // The slot list keeps the shinies and the stamina again, and the dialogue has its own text
    // of the shinies and of the map.
    ("Little Kitty, Big City", "/CatCurrency/value/CurrencyAmounts/0/Amount", "/SaveInfo/value/CatData/shinyCount"),
    ("Little Kitty, Big City", "/CatCurrency/value/CurrencyAmounts/0/Amount", "/CatInMemoryVariableStorage/value/$CatsShinys/catValue"),
    ("Little Kitty, Big City", "/CatStaminaStat/value", "/SaveInfo/value/CatData/stamina"),
    ("Little Kitty, Big City", "/PlayerHasMap/value", "/CatInMemoryVariableStorage/value/$PlayerHasMap/catValue"),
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
    // Info.cfg is what the save list reads; it repeats the turn and the two scales of the adventure.
    ("King Arthur: Knight's Tale", "/Adventure.cfg/Turn", "/Info.cfg/AdventureRound"),
    ("King Arthur: Knight's Tale", "/Adventure.cfg/Morality", "/Info.cfg/Morality"),
    ("King Arthur: Knight's Tale", "/Adventure.cfg/Religin", "/Info.cfg/Religion"),
];

/// `v` in the form `old` has: a number the save also keeps as text stays text there.
pub fn same_kind(v: &serde_json::Value, old: &serde_json::Value) -> serde_json::Value {
    match (v, old) {
        (serde_json::Value::Number(n), serde_json::Value::String(_)) => n.to_string().into(),
        (serde_json::Value::String(t), serde_json::Value::Number(_)) => t.parse::<serde_json::Number>().map_or_else(|_| old.clone(), Into::into),
        // A yes or no kept as the text "True" or "False".
        (serde_json::Value::Bool(b), serde_json::Value::String(t)) if t == "True" || t == "False" => if *b { "True" } else { "False" }.into(),
        // A whole number stays one where the copy was kept as one.
        (serde_json::Value::Number(n), serde_json::Value::Number(o)) if n.is_f64() && !o.is_f64() => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9.0e15 => serde_json::Value::from(f as i64),
            _ => v.clone(),
        },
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
    // Poker hands are kept without their spaces: "FullHouse", "ThreeofaKind".
    if spec == "Balatro profile" {
        return Some(if table == "/hand_usage" { super::in_words(&id.replace("ofa", " of a ")) } else { crate::game_ui::dashboards::balatro_name(id) });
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
    fn king_arthur_scales_reach_the_save_list() {
        let i = super::super::all().iter().position(|s| s.name == "King Arthur: Knight's Tale").unwrap() as u16;
        let root = serde_json::json!({});
        assert_eq!(super::super::copies(i, &root, "/Adventure.cfg/Morality"), ["/Info.cfg/Morality"]);
        assert_eq!(super::super::copies(i, &root, "/Adventure.cfg/Religin"), ["/Info.cfg/Religion"]);
        assert_eq!(super::super::copies(i, &root, "/Adventure.cfg/Turn"), ["/Info.cfg/AdventureRound"]);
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
    fn the_rank_on_the_card_and_the_rent_day_follow() {
        let copies = |game: &str, root: &serde_json::Value, ptr: &str| {
            let i = super::super::all().iter().position(|s| s.name == game).unwrap() as u16;
            super::super::copies(i, root, ptr)
        };
        let root = serde_json::json!({"a": {"_HunterRank": 1, "_HunterRankPoint": 0}, "b": {"MyData": {"HunterRank": 1}}});
        assert_eq!(copies("Monster Hunter Rise", &root, "/a/_HunterRank"), ["/b/MyData/HunterRank"]);
        let root = serde_json::json!({"2": {"m_rent": 500, "m_calendar": {"m_events": [{"m_type": {"value__": 7}, "m_param": 0}, {"m_type": {"value__": 1}, "m_param": 500}]}}});
        assert_eq!(copies("PC Building Simulator", &root, "/2/m_rent"), ["/2/m_calendar/m_events/1/m_param"]);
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
    fn totals_worked_out_from_other_values_go_along() {
        let at = |name: &str| super::super::all().iter().position(|s| s.name == name).unwrap() as u16;
        let rad = at("Rad Rodgers");
        let root = serde_json::json!({"Progress": {"TotalGems": 30, "LevelProgress": [{"PickedUpGems": 15}, {"PickedUpGems": 20}]}});
        let got = super::super::worked_out(rad, &root, &root, "/Progress/LevelProgress/0/PickedUpGems", &10.into());
        assert_eq!(got, [("/Progress/TotalGems".to_string(), serde_json::json!(35))]);

        let rank = at("Schedule I: rank");
        let root = serde_json::json!({"Rank": 4, "Tier": 2, "XP": 400, "TotalXP": 11650});
        let got = super::super::worked_out(rank, &root, &root, "/XP", &375.into());
        assert_eq!(got, [("/TotalXP".to_string(), serde_json::json!(11675))]);
        let root = serde_json::json!({"Rank": 4, "Tier": 2, "XP": 375, "TotalXP": 16386});
        let got = super::super::worked_out(rank, &root, &root, "/TotalXP", &11650.into());
        assert_eq!(got, [("/Rank".to_string(), 5.into()), ("/Tier".to_string(), 1.into()), ("/XP".to_string(), 1011.into())]);
        let root = serde_json::json!({"Rank": 9, "Tier": 5, "XP": 589, "TotalXP": 54669});
        let got = super::super::worked_out(rank, &root, &root, "/Tier", &4.into());
        assert!(got.is_empty());
        let root = serde_json::json!({"Rank": 9, "Tier": 5, "XP": 589, "TotalXP": 55514});
        let got = super::super::worked_out(rank, &root, &root, "/XP", &0.into());
        assert!(got.is_empty());
        let root = serde_json::json!({"Rank": 9, "Tier": 4, "XP": 1819, "TotalXP": 55514});
        let got = super::super::worked_out(rank, &root, &root, "/TotalXP", &54669.into());
        assert_eq!(got, [("/Tier".to_string(), 5.into()), ("/XP".to_string(), 589.into())]);
        // A total that never fitted the rank stays as it is.
        let root = serde_json::json!({"Rank": 4, "Tier": 2, "XP": 400, "TotalXP": 7});
        assert!(super::super::worked_out(rank, &root, &root, "/XP", &375.into()).is_empty());
    }

    #[test]
    fn banner_saga_people_totals_go_along() {
        let at = super::super::all().iter().position(|s| s.name == "The Banner Saga").unwrap() as u16;
        let people = |fighters: &str, combatants: &str| serde_json::json!({"vars": {"num_fighters": fighters, "num_varl": "56", "num_peasants": "410", "num_combatants": combatants, "num_population": "621"}});
        let ptr = "/vars/num_fighters";
        // "200" typed digit by digit.
        for (typed, before, total) in [("2", "155", "58"), ("20", "2", "76"), ("200", "20", "256")] {
            let got = super::super::worked_out(at, &people("155", "211"), &people(typed, "0"), ptr, &before.into());
            assert_eq!(got[0], ("/vars/num_combatants".to_string(), serde_json::json!(total)));
        }
        // A total that didn't fit its parts in the file stays as it is.
        let got = super::super::worked_out(at, &people("155", "58"), &people("200", "58"), ptr, &"2".into());
        assert_eq!(got, [("/vars/num_population".to_string(), serde_json::json!("666"))]);
    }

    #[test]
    fn rogue_trader_profit_factor_in_force_goes_along() {
        let at = super::super::all().iter().position(|s| s.name == "Warhammer 40,000: Rogue Trader").unwrap() as u16;
        let ptr = "/player/ProfitFactor/InitialValue";
        let factor = |base: i64, current: i64| serde_json::json!({"player": {"ProfitFactor": {"InitialValue": base, "Current": current, "ModifiersTotal": [{"Value": 53.0}, {"Value": -2.0}]}}});
        let got = |file: i64, now: i64| super::super::worked_out(at, &factor(10, file), &factor(now, 0), ptr, &2.into());
        assert_eq!(got(61, 20), [("/player/ProfitFactor/Current".to_string(), serde_json::json!(71.0))]);
        // The file's own figure comes back with its base.
        assert_eq!(got(61, 10), [("/player/ProfitFactor/Current".to_string(), serde_json::json!(61))]);
        // A figure that didn't add up in the file stays as it is.
        assert!(got(53, 20).is_empty());
    }

    #[test]
    fn little_kitty_copies_keep_their_own_form() {
        let i = super::super::all().iter().position(|s| s.name == "Little Kitty, Big City").unwrap() as u16;
        let root = serde_json::json!({});
        assert_eq!(super::super::copies(i, &root, "/CatCurrency/value/CurrencyAmounts/0/Amount"), ["/SaveInfo/value/CatData/shinyCount", "/CatInMemoryVariableStorage/value/$CatsShinys/catValue"]);
        assert_eq!(super::super::copies(i, &root, "/PlayerHasMap/value"), ["/CatInMemoryVariableStorage/value/$PlayerHasMap/catValue"]);
        assert_eq!(same_kind(&serde_json::json!(12), &serde_json::json!("88877")), serde_json::json!("12"));
        assert_eq!(same_kind(&serde_json::json!(false), &serde_json::json!("True")), serde_json::json!("False"));
        assert_eq!(same_kind(&serde_json::json!(true), &serde_json::json!(false)), serde_json::json!(true));
    }

    #[test]
    fn big_hops_and_alien_market_copies_are_found() {
        let copies = |game: &str, root: &serde_json::Value, ptr: &str| {
            let i = super::super::all().iter().position(|s| s.name == game).unwrap() as u16;
            super::super::copies(i, root, ptr).into_iter().filter(|p| root.pointer(p).is_some()).collect::<Vec<_>>()
        };
        let var = |name: &str| serde_json::json!({"value": {"fields": [{"name": "name", "value": name}, {"name": "type", "value": "x"}, {"name": "value", "value": "19"}]}});
        let root = serde_json::json!({"itemStates": [
            {"uniqueName": "Player", "propertyStates": [{"type": "PlayerCollection", "fields": [{"name": "coins", "value": "19"}]}]},
            {"uniqueName": "YarnVariableStorage", "propertyStates": [{"type": "YarnVariableStorageItem", "properties": [
                {"name": "serializedFields", "value": {"fields": [var("$NumCoins"), var("$player_playercollection_coins")]}}]}]}]});
        assert_eq!(copies("Big Hops", &root, "/itemStates/0/propertyStates/0/fields/0/value"), [
            "/itemStates/1/propertyStates/0/properties/0/value/fields/1/value/fields/2/value",
            "/itemStates/1/propertyStates/0/properties/0/value/fields/0/value/fields/2/value",
        ]);
        let root = serde_json::json!({"b96005c7-7ac4-41b6-8efe-eba6fcfd1c23": {"value": [
            {"components": [{"__type": "GameManager,Assembly-CSharp", "DayCount": 2}]},
            {"components": [{"__type": "DailyReportManager,Assembly-CSharp", "currentProperties": {"DayNo": 2}}]}]}});
        assert_eq!(copies("Alien Market Simulator", &root, "/b96005c7-7ac4-41b6-8efe-eba6fcfd1c23/value/0/components/0/DayCount"), [
            "/b96005c7-7ac4-41b6-8efe-eba6fcfd1c23/value/1/components/0/currentProperties/DayNo",
        ]);
    }

    #[test]
    fn a_truckers_need_moves_what_has_drained_from_it() {
        let i = super::super::all().iter().position(|s| s.name == "Alaskan Road Truckers").unwrap() as u16;
        let root = serde_json::json!({"Attribute.Hunger": {"PermanentValue": 70.0, "CurrentValue": 24.922634, "TemporaryValue": -45.077366}, "Odd": {"PermanentValue": 70.0, "CurrentValue": 5.0, "TemporaryValue": 0.0}});
        let got = |p: &str, before: f64| super::super::rest(i, &root, p, &serde_json::json!(before), &serde_json::json!(60.0));
        assert_eq!(got("/Attribute.Hunger/CurrentValue", 24.922634), Some(("/Attribute.Hunger/TemporaryValue".to_string(), serde_json::json!(-10.0))));
        assert_eq!(got("/Odd/CurrentValue", 5.0), None);
        assert_eq!(got("/Attribute.Hunger/PermanentValue", 70.0), None);
    }

    #[test]
    fn pathway_resources_reach_their_other_places() {
        let root = serde_json::json!({"exploration": {"player": {"resources": {"cash": 5}}}});
        let i = super::super::all().iter().position(|s| s.name == "Pathway").unwrap() as u16;
        let got = super::super::copies(i, &root, "/exploration/player/resources/cash");
        assert_eq!(got, ["/progress/resources/cash", "/explorationSnapshot/player/resources/cash"]);
    }

    #[test]
    fn a_disco_elysium_attribute_reaches_its_starting_dice() {
        let root = serde_json::json!({"characterSheet": {
            "psyche": {"value": 5, "maximumValue": 5},
            "AbilityModifierCauseMap": {"PSY": [{"type": "INITIAL_DICE", "amount": 5}]}}});
        let i = super::super::all().iter().position(|s| s.name == "Disco Elysium").unwrap() as u16;
        let got = super::super::copies(i, &root, "/characterSheet/psyche/value");
        assert_eq!(got, ["/characterSheet/psyche/maximumValue", "/characterSheet/AbilityModifierCauseMap/PSY/0/amount"]);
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
