//! Items added to an Unreal save's inventory: a new entry is a copy of one the game wrote, with
//! its id, counts and identifiers replaced.

use super::gvas_items::{Group, FORT_SOLIS, FORT_SOLIS_ADD, LIES_OF_P, LIES_OF_P_ADD, STELLAR_BLADE, STELLAR_BLADE_ADD};
use crate::i18n::tx;
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::sync::Arc;

/// Where the tree lists what can be added.
pub const VIEW: &str = "Add items";

/// The value a copied entry's property gets.
#[derive(Clone, Copy, Debug)]
enum To {
    Id,
    Count,
    /// An identifier no other entry has (a GUID).
    Fresh,
    /// The next free number.
    Next,
    Int(i32),
    Bool(bool),
    Text(&'static str),
    /// The kind of a Fort Solis collectible, which its id starts with.
    SolisKind,
}

pub struct Rule {
    class: &'static str,
    /// The inventory's list, and the id in each of its entries.
    pub list: &'static str,
    id: &'static str,
    /// Other lists whose items the player owns too.
    also: &'static [&'static str],
    /// A set that remembers every id ever owned.
    pub seen: Option<&'static str>,
    pub groups: &'static [Group],
    names: &'static [(&'static str, &'static str)],
    /// Numbers that identify an entry; a new one is higher than all of them.
    numbers: &'static [&'static str],
    set: &'static [(&'static str, To)],
}

const RULES: &[Rule] = &[
    Rule {
        class: "SBSaveGame",
        list: "/DataMap_SBItem/Item/Inventory",
        id: "/ItemInstance/ItemAlias",
        also: &["/DataMap_SBActor/PlayerActor/Equipment"],
        seen: Some("/DataMap_SBItem/Item/ItemOtaineSet"),
        groups: STELLAR_BLADE_ADD,
        names: STELLAR_BLADE,
        numbers: &[],
        set: &[
            ("/ItemInstance/SavedGuid", To::Fresh),
            ("/ItemInstance/PocketGuid", To::Fresh),
            ("/ItemInstance/ItemAlias", To::Id),
            ("/ItemInstance/ItemVisualAlias", To::Text("None")),
            ("/ItemInstance/StatLevel", To::Int(1)),
            ("/ItemInstance/ItemCount", To::Count),
            ("/ItemInstance/ItemChargeCount", To::Count),
            ("/ItemInstance/Equiped", To::Bool(false)),
            ("/ItemInstance/MatVarIndex", To::Int(0)),
            ("/ItemInstance/OverrideSaveType", To::Text("ESBItemOverrideSaveType_None")),
            ("/ItemInstance/bWithResetZone", To::Bool(false)),
            ("/ItemInstance/bFavorites", To::Bool(false)),
            ("/ItemInstance/bMustAcquisition", To::Bool(false)),
        ],
    },
    Rule {
        class: "LCharacterSaveGame",
        list: "/CharacterSaveData/CharacterItem/PlayerItems",
        id: "/FirstCodeName",
        also: &["/CharacterSaveData/CharacterItem/LockerItems"],
        seen: None,
        groups: LIES_OF_P_ADD,
        names: LIES_OF_P,
        numbers: &["/UniqueId", "/UniqueId_ComplexUnit"],
        set: &[
            ("/UniqueId", To::Next),
            ("/UniqueId_ComplexUnit", To::Int(-1)),
            ("/FirstCodeName", To::Id),
            ("/SecondCodeName", To::Text("None")),
            ("/bIsWeapon", To::Bool(false)),
            ("/EquipItemSlotType", To::Text("ELEquipSlotType::E_NONE")),
            ("/UseItemSlotIndexFirst", To::Int(-1)),
            ("/UseItemSlotIndexSecond", To::Int(-1)),
            ("/Count", To::Count),
            ("/CurrentInfoNoticeCount", To::Int(0)),
            ("/ReinforceLevel", To::Int(0)),
            ("/SecondReinforceLevel", To::Int(0)),
            ("/bRechargedPulse", To::Bool(false)),
            ("/PulseRechargedCount", To::Int(0)),
        ],
    },
    Rule {
        class: "SycamorePlayerProfile",
        list: "/PlayerCollectibleInventory/Items",
        id: "/ID",
        also: &[],
        seen: None,
        groups: FORT_SOLIS_ADD,
        names: FORT_SOLIS,
        numbers: &[],
        set: &[("/ID", To::Id), ("/Type", To::SolisKind), ("/AlreadyViewedInExtrasMenu", To::Bool(false))],
    },
];

pub fn rule(class: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.class == class)
}

/// A list in the file that can take one more element.
#[derive(Clone, Debug)]
pub struct Spot {
    pub count_at: usize,
    pub sizes: Arc<[usize]>,
    /// Where each element starts, and where the last one ends.
    pub starts: Vec<usize>,
    pub end: usize,
}

fn solis_kind(id: &str) -> Option<String> {
    let name = id.split_once("::")?.1;
    let kind = match name.split_once('_')?.0 {
        "M" => "Mail",
        "VL" => "VideoLog",
        "AL" => "AudioLog",
        "CCTV" | "FakeCCTV" => "CCTV",
        "C" => "Character",
        "P" => "Poster",
        "R" => "Report",
        "F" => "Flag",
        "B" => "Banner",
        _ => return None,
    };
    Some(format!("ESycamoreCollectibleType::{kind}"))
}

#[derive(Clone)]
pub struct Adder {
    rule: &'static Rule,
    pub list: Spot,
    pub seen: Option<Spot>,
    seen_ids: HashSet<String>,
    /// The entry that is copied.
    model: (usize, usize),
    /// The first free number.
    next: i64,
    /// What each addable leaf stands for: its id and the most of it.
    items: Vec<(&'static str, i64)>,
}

impl std::fmt::Debug for Adder {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Adder({}, {} items)", self.rule.class, self.items.len())
    }
}

fn elements(v: &Value) -> Vec<&Value> {
    match v {
        Value::Array(a) => a.iter().collect(),
        Value::Object(m) => m.values().collect(),
        _ => vec![],
    }
}

impl Adder {
    /// The adder for this save, the tree's list of what can be added, and each item's group and
    /// name there; `None` when the save's inventory isn't laid out as expected.
    pub fn new(raw: &[u8], rule: &'static Rule, view: &Value, list: Spot, seen: Option<Spot>) -> Option<(Adder, Value, Vec<(&'static str, &'static str)>)> {
        let have = view.pointer(rule.list)?.as_array()?;
        if have.len() != list.starts.len() || rule.seen.is_some() != seen.is_some() {
            return None;
        }
        // The part of the entry before the id ("/ItemInstance") holds it in the worn items too.
        let last = &rule.id[rule.id.rfind('/')?..];
        let mut owned: HashSet<&str> = have.iter().filter_map(|e| e.pointer(rule.id)?.as_str()).collect();
        let mut next = 0;
        let others: Vec<&Value> = rule.also.iter().filter_map(|p| view.pointer(p)).flat_map(elements).collect();
        owned.extend(others.iter().filter_map(|e| e.pointer(last)?.as_str()));
        for e in have.iter().chain(others) {
            for n in rule.numbers {
                next = next.max(e.pointer(n).and_then(Value::as_i64).unwrap_or(0));
            }
        }
        let seen_ids = rule.seen.and_then(|p| view.pointer(p)?.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let mut adder = Adder { rule, list, seen, seen_ids, model: (0, 0), next: next + 1, items: vec![] };
        // An entry that holds every property to be set, so that none of them needs adding; one
        // that isn't worn or in a quick slot if there is any.
        let whole = |e: &Value| rule.set.iter().all(|(p, _)| e.pointer(p).is_some());
        let plain = |e: &Value| {
            rule.set.iter().all(|(p, to)| match (*to, e.pointer(p)) {
                (To::Int(n), Some(v)) => v.as_i64() == Some(n.into()),
                (To::Bool(b), Some(v)) => v.as_bool() == Some(b),
                (To::Text(t), Some(v)) => v.as_str() == Some(t),
                (_, v) => v.is_some(),
            })
        };
        let model = have.iter().position(plain).or_else(|| have.iter().position(whole))?;
        let end = adder.list.starts.get(model + 1).copied().unwrap_or(adder.list.end);
        adder.model = (adder.list.starts[model], end);
        let (mut out, mut places) = (Map::new(), vec![]);
        for &(group, most, ids) in rule.groups {
            let mut m = Map::new();
            for &id in ids.iter().filter(|id| !owned.contains(*id)) {
                let Ok(i) = rule.names.binary_search_by(|n| n.0.as_bytes().cmp(id.as_bytes())) else { continue };
                m.insert(rule.names[i].1.to_string(), if most == 1 { Value::Bool(false) } else { Value::from(0) });
                adder.items.push((id, most));
                places.push((group, rule.names[i].1));
            }
            if !m.is_empty() {
                out.insert(group.to_string(), Value::Object(m));
            }
        }
        // The copy has to come out right before anything is offered.
        adder.element(raw, 0, 1, 0).ok()?;
        Some((adder, Value::Object(out), places))
    }

    /// How many of item `i` the value `v` asks for.
    pub fn amount(&self, i: usize, v: &Value) -> Result<i64, String> {
        match (self.items[i].1, v) {
            (1, Value::Bool(b)) => Ok(*b as i64),
            (1, _) => Err("must be on/off".into()),
            (most, _) => crate::tree::int_in(v, 0, most as i128, "This number").map(|n| n as i64),
        }
    }

    /// The id to remember as owned, unless the save has it already.
    pub fn unseen(&self, i: usize) -> Option<&'static str> {
        let id = self.items[i].0;
        (self.seen.is_some() && !self.seen_ids.contains(id)).then_some(id)
    }

    /// Is `other`, the file read back, the save of `view` with `added` (item and how many) at the
    /// end of its inventory, and nothing else different?
    pub fn agrees(&self, view: &Value, added: &[(usize, i64)], other: &Value) -> bool {
        let count = self.rule.set.iter().find(|s| matches!(s.1, To::Count)).map_or("", |s| s.0);
        let (mut want, mut got) = (view.clone(), other.clone());
        for v in [&mut want, &mut got] {
            v.as_object_mut().map(|m| m.remove(VIEW));
        }
        let mut cut = |ptr: &str, n: usize| -> Option<Vec<Value>> {
            let a = got.pointer_mut(ptr)?.as_array_mut()?;
            Some(a.split_off(a.len().checked_sub(n)?))
        };
        let Some(entries) = cut(self.rule.list, added.len()) else { return false };
        let new: Vec<&str> = added.iter().filter_map(|a| self.unseen(a.0)).collect();
        let seen = match self.rule.seen {
            Some(p) => cut(p, new.len()).unwrap_or_default(),
            None => vec![],
        };
        seen.iter().map(Value::as_str).eq(new.iter().map(|s| Some(*s)))
            && entries.iter().zip(added).all(|(e, &(i, n))| {
                e.pointer(self.rule.id).and_then(Value::as_str) == Some(self.items[i].0) && (count.is_empty() || e.pointer(count).and_then(Value::as_i64) == Some(n))
            })
            && want == got
    }

    /// The bytes of a new entry: `n` of item `i`, the `nth` one added.
    pub fn element(&self, raw: &[u8], i: usize, n: i64, nth: usize) -> Result<Vec<u8>, String> {
        use md5::{Digest, Md5};
        let id = self.items.get(i).ok_or("nothing to add")?.0;
        let model = &raw[self.model.0..self.model.1];
        let mut left: Vec<&str> = self.rule.set.iter().map(|s| s.0).collect();
        let out = super::gvas::rewrite(model, &mut |ptr| {
            let (p, to) = self.rule.set.iter().find(|(p, _)| *p == ptr)?;
            left.retain(|l| l != p);
            Some(match *to {
                To::Id => super::gvas::Put::Text(id.to_string()),
                To::Text(t) => super::gvas::Put::Text(t.to_string()),
                To::SolisKind => super::gvas::Put::Text(solis_kind(id)?),
                To::Count => super::gvas::Put::Int(n),
                To::Int(n) => super::gvas::Put::Int(n as i64),
                To::Next => super::gvas::Put::Int(self.next + nth as i64),
                To::Bool(b) => super::gvas::Put::Bool(b),
                To::Fresh => super::gvas::Put::Bytes(Md5::new().chain_update(model).chain_update(id).chain_update(p).finalize().to_vec()),
            })
        })?;
        if left.is_empty() {
            Ok(out)
        } else {
            Err("the save's inventory entries differ from what was expected".into())
        }
    }
}

/// Lists of owned things kept as plain names or numbers, one entry per thing. A new entry is its
/// name or number.
pub struct NameRule {
    class: &'static str,
    /// Each list, the group its things are shown under, and the things: id (a whole number in a
    /// list of numbers) and name.
    pub lists: &'static [NameList],
}
type NameList = (&'static str, &'static str, &'static [(&'static str, &'static str)]);

const NAME_RULES: &[NameRule] = &[
    NameRule { class: "GGSaveGame", lists: &[("/UnlockedGoatGear", tx("Gear"), super::gvas_items::GOAT_SIMULATOR_3_GEAR)] },
    NameRule {
        class: "SaveData",
        lists: &[
            ("/Player/Inventory/ItemSpirits", tx("Spirits"), super::gvas_items::ENDER_LILIES_SPIRITS),
            ("/Player/Inventory/ItemPassives", tx("Relics"), super::gvas_items::ENDER_LILIES_RELICS),
            ("/Player/Inventory/ItemAptitudes", tx("Abilities"), super::gvas_items::ENDER_LILIES_ABILITIES),
        ],
    },
    NameRule {
        class: "MetaGameProfile",
        lists: &[
            ("/CompletedLevels", tx("Missions"), super::gvas_items::READY_OR_NOT_MISSIONS),
            ("/ProgressionTags", tx("Grades"), super::gvas_items::READY_OR_NOT_GRADES),
        ],
    },
    NameRule {
        class: "GhostrunnerSaveGameBase",
        lists: &[
            ("/Swords/UnlockedList", tx("Swords"), super::gvas_items::GHOSTRUNNER_SWORDS),
            ("/Collectibles/CollectedStoryItems", tx("Artifacts"), super::gvas_items::GHOSTRUNNER_ARTIFACTS),
            ("/Collectibles/CollectedAudiologs", tx("Audio logs"), super::gvas_items::GHOSTRUNNER_AUDIO_LOGS),
        ],
    },
    NameRule {
        class: "BlueFireSaveGame_C",
        lists: &[
            ("/PlayerEquipment/Weapons_18_409D783242E4CBDA66AAB6A252C7A317", tx("Weapons"), super::gvas_items::BLUE_FIRE_WEAPONS),
            ("/PlayerEquipment/Tunics_19_8878CF744AF2806994F2E48778F1CC2D", tx("Tunics"), super::gvas_items::BLUE_FIRE_TUNICS),
            ("/PlayerEquipment/SpecialEffects_6_F506303E4AEAD142AFC632B92A252F0A", tx("Spirits"), super::gvas_items::BLUE_FIRE_SPIRITS),
            ("/Emotes", tx("Emotes"), super::gvas_items::BLUE_FIRE_EMOTES),
        ],
    },
    NameRule {
        class: "Kani_SaveGame",
        lists: &[
            ("/DiscoveredEquipment", tx("Equipment"), super::gvas_items::KILL_IT_WITH_FIRE_EQUIPMENT),
            ("/DiscoveredUpgrades", tx("Upgrades"), super::gvas_items::KILL_IT_WITH_FIRE_UPGRADES),
            ("/CollectedBatteries", tx("Batteries"), super::gvas_items::KILL_IT_WITH_FIRE_BATTERIES),
        ],
    },
    NameRule {
        class: "SG_GameState_C",
        lists: &[
            ("/UnlockedHorns", tx("Horns"), super::gvas_items::HELL_PIE_HORNS),
            ("/UnlockedHubLevels", tx("Levels"), super::gvas_items::HELL_PIE_LEVELS),
            ("/UnlockedChallengeLevel", tx("Challenges"), super::gvas_items::HELL_PIE_CHALLENGES),
            ("/UnlockedTeleporter", tx("Teleporters"), super::gvas_items::HELL_PIE_TELEPORTERS),
        ],
    },
    NameRule {
        class: "DefaultSaveGame_C",
        lists: &[
            ("/StartedChapters", tx("Chapters started"), super::gvas_items::BABY_IN_YELLOW_CHAPTERS),
            ("/CompetedChapters", tx("Chapters finished"), super::gvas_items::BABY_IN_YELLOW_CHAPTERS),
            ("/UnlockedSkins", tx("Skins"), super::gvas_items::BABY_IN_YELLOW_SKINS),
        ],
    },
    NameRule {
        class: "DraugenSaveGame",
        lists: &[
            ("/UnlockedJournalPages", tx("Journal pages"), super::gvas_items::DRAUGEN_PAGES),
            ("/UnlockedMapElements", tx("Map"), super::gvas_items::DRAUGEN_MAP),
            ("/UnlockedMineMapElements", tx("Mine map"), super::gvas_items::DRAUGEN_MINE_MAP),
        ],
    },
    NameRule {
        class: "COTSSlotsSaveGame",
        lists: &[
            ("/LevelStats/ELevelName::L01_WhiteBeach/ObjectsFound", tx("White Beach: journal finds"), super::gvas_items::CALL_OF_THE_SEA_WHITEBEACH_OBJECTS),
            ("/LevelStats/ELevelName::L02A_BaseCamp/MuralsDiscovered", tx("Base Camp: murals"), super::gvas_items::CALL_OF_THE_SEA_BASECAMP_MURALS),
            ("/LevelStats/ELevelName::L02A_BaseCamp/ObjectsFound", tx("Base Camp: journal finds"), super::gvas_items::CALL_OF_THE_SEA_BASECAMP_OBJECTS),
            ("/LevelStats/ELevelName::L03_BlackBeach/MuralsDiscovered", tx("Black Beach: murals"), super::gvas_items::CALL_OF_THE_SEA_BLACKBEACH_MURALS),
            ("/LevelStats/ELevelName::L03_BlackBeach/ObjectsFound", tx("Black Beach: journal finds"), super::gvas_items::CALL_OF_THE_SEA_BLACKBEACH_OBJECTS),
            ("/LevelStats/ELevelName::L04A_Peak/MuralsDiscovered", tx("Peak: murals"), super::gvas_items::CALL_OF_THE_SEA_PEAK_MURALS),
            ("/LevelStats/ELevelName::L04A_Peak/ObjectsFound", tx("Peak: journal finds"), super::gvas_items::CALL_OF_THE_SEA_PEAK_OBJECTS),
            ("/LevelStats/ELevelName::L05A_Town/MuralsDiscovered", tx("Town: murals"), super::gvas_items::CALL_OF_THE_SEA_TOWN_MURALS),
            ("/LevelStats/ELevelName::L05A_Town/ObjectsFound", tx("Town: journal finds"), super::gvas_items::CALL_OF_THE_SEA_TOWN_OBJECTS),
            ("/LevelStats/ELevelName::L06_Temple/MuralsDiscovered", tx("Temple: murals"), super::gvas_items::CALL_OF_THE_SEA_TEMPLE_MURALS),
            ("/LevelStats/ELevelName::L06_Temple/ObjectsFound", tx("Temple: journal finds"), super::gvas_items::CALL_OF_THE_SEA_TEMPLE_OBJECTS),
        ],
    },
];

/// An id as its list holds it.
fn entry(id: &str) -> Value {
    id.parse::<i32>().map_or_else(|_| Value::from(id), Value::from)
}

/// The same in the file.
pub fn entry_bytes(id: &str) -> Vec<u8> {
    id.parse::<i32>().map_or_else(|_| super::gvas::fstring_bytes(id), |n| n.to_le_bytes().to_vec())
}

pub fn name_rule(class: &str) -> Option<&'static NameRule> {
    NAME_RULES.iter().find(|r| r.class == class)
}

/// The names that can be put into a save's lists.
#[derive(Clone, Debug)]
pub struct NameAdder {
    /// Each list and where it is in the file.
    pub lists: Vec<(&'static str, Spot)>,
    /// What each addable leaf stands for: its list and its id.
    pub items: Vec<(usize, &'static str)>,
}

impl NameAdder {
    /// The adder, the tree's list of what can be added, and each thing's group and name there.
    /// A list the save leaves out can't be added to. `None` when none of the known things are
    /// owned: another game's save.
    pub fn new(rule: &NameRule, view: &Value, mut spot: impl FnMut(&str) -> Option<Spot>) -> Option<(NameAdder, Value, Vec<(&'static str, &'static str)>)> {
        let mut adder = NameAdder { lists: vec![], items: vec![] };
        let (mut out, mut places, mut known) = (Map::new(), vec![], false);
        for &(ptr, group, things) in rule.lists {
            let (Some(have), Some(spot)) = (view.pointer(ptr).and_then(Value::as_array), spot(ptr)) else { continue };
            // The engine compares names without regard to capitals, and saves mix both.
            let has = |id: &str| have.iter().any(|v| v.as_str().map_or_else(|| *v == entry(id), |s| s.eq_ignore_ascii_case(id)));
            adder.lists.push((ptr, spot));
            known |= things.iter().any(|t| has(t.0));
            let mut m = Map::new();
            for &(id, name) in things.iter().filter(|t| !has(t.0)) {
                m.insert(name.to_string(), Value::Bool(false));
                adder.items.push((adder.lists.len() - 1, id));
                places.push((group, name));
            }
            if !m.is_empty() {
                out.insert(group.to_string(), Value::Object(m));
            }
        }
        known.then_some((adder, Value::Object(out), places))
    }

    /// Is `other`, the file read back, the save of `view` with the items `added` at the ends of
    /// their lists, and nothing else different?
    pub fn agrees(&self, view: &Value, added: &[usize], other: &Value) -> bool {
        let (mut want, mut got) = (view.clone(), other.clone());
        for v in [&mut want, &mut got] {
            v.as_object_mut().map(|m| m.remove(VIEW));
        }
        for &i in added {
            let (list, id) = self.items[i];
            match want.pointer_mut(self.lists[list].0).and_then(Value::as_array_mut) {
                Some(a) => a.push(entry(id)),
                None => return false,
            }
        }
        want == got
    }
}
