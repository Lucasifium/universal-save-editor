//! Call of the Wild: The Angler (`player_save_data`): an Avalanche ADF file like the profile of
//! theHunter: Call of the Wild (see `adf`), so every value is found through the type definitions
//! that come with the save. Nothing is checksummed.
//!
//! Reserves, fish and gear are named by the lookup3 hash of the game's own id for them. Money is
//! the first entry of `Currencies`; the `Credits` field beside it is a leftover that stays 0.

use super::adf::{f32at, u32at, Adf};
use super::fields::{Builder, Checksum, Kind};
use crate::apollo::hash::lookup3_little2;
use crate::tree::{round_f32, unique_key, TreeDoc};
use serde_json::{Map, Value};
use std::cell::Cell;

pub const KIND: &str = "Call of the Wild: The Angler save";

/// The most structs to read from one save.
const MOST: usize = 50_000;
/// The game's name for an empty test world, which has a set of tokens too.
const NO_RESERVE: &str = "empty";
const RESERVES: [(u32, &str); 5] = [
    (4_210_767_150, "Golden Ridge Reserve"),
    (2_314_549_597, "Trollsporet Nature Reserve"),
    (2_475_458_638, "Aguas Claras"),
    (1_682_659_162, "Kamuibetsu"),
    (3_015_735_943, "Izilo Zasendulo"),
];
/// Reaching it earns the "Max your reputation score" achievement of a reserve.
const MAX_REPUTATION: i64 = 1000;
const TOKENS: [&str; 3] = ["Gold tokens", "Diamond tokens", "Legendary tokens"];
const COUNTERS: [(&str, &str); 4] = [("Perfect casts", "PerfectCasts"), ("Lines snapped", "LinesSnapped"), ("Fish escaped", "FishEscaped"), ("Falls from a boat", "TimesFallenFromBoat")];

const BAIT: [(&str, &str); 12] = [
    ("bait_barley_01", "Pearl barley"),
    ("bait_bloodworm_01", "Bloodworm"),
    ("bait_bread_01", "Bread"),
    ("bait_cheese_01", "Cheese"),
    ("bait_dough_01", "Dough"),
    ("bait_eggs_01", "Eggs"),
    ("bait_hotdog_01", "Hot dog"),
    ("bait_leech_01", "Leech"),
    ("bait_liver_01", "Liver"),
    ("bait_marshmallow_01", "Marshmallow"),
    ("bait_minnow_01", "Minnow"),
    ("bait_redworm_01", "Redworm"),
];

/// Rods and reels, by the brand names they are sold under.
const GEAR: &[(&str, &str)] = &[
    ("fishing_rod_starter", "Starter rod"),
    ("fishing_rod_01_a", "Genesis"),
    ("fishing_rod_01_b", "Matchmaker"),
    ("fishing_rod_01_c", "Nexus"),
    ("fishing_rod_01_d", "Power Nexus"),
    ("fishing_rod_02", "Workieticket"),
    ("fishing_rod_03", "Greenhorn"),
    ("fishing_rod_04", "Tenderfoot"),
    ("fishing_rod_05", "Graureiher"),
    ("fishing_rod_06", "Jafar"),
    ("fishing_rod_07", "B44 Trigger"),
    ("fishing_rod_08", "Ankaret"),
    ("fishing_rod_09", "Architect"),
    ("fishing_rod_10", "Brass Monkey"),
    ("fishing_rod_11", "Vizier"),
    ("fishing_rod_12", "X85 Marksman"),
    ("fishing_rod_12_b", "X86 Marksman"),
    ("fishing_rod_13", "Kormoran"),
    ("fishing_rod_14", "Advocate"),
    ("fishing_rod_15", "Harpunen"),
    ("fishing_rod_16", "Buckwheat"),
    ("fishing_rod_17", "Eisvogel"),
    ("fishing_rod_18", "Shahryar"),
    ("fishing_rod_19", "Scran Snagger"),
    ("fishing_rod_20", "Virtuoso"),
    ("fishing_rod_21", "Maiden"),
    ("fishing_rod_22", "Y934 Romulus"),
    ("fishing_rod_23", "D30 Remus"),
    ("fishing_rod_24", "Spira"),
    ("fishing_rod_25", "Consul"),
    ("fishing_rod_26", "Gilgamesh"),
    ("fishing_rod_27", "Vredesbringaren"),
    ("fishing_rod_28", "Kapitän"),
    ("fishing_rod_29", "Whippet"),
    ("fishing_rod_35", "Lucía"),
    ("fishing_rod_36", "Cetro del Rey"),
    ("fishing_rod_37", "Foundation"),
    ("fishing_rod_38", "Graduation"),
    ("fishing_rod_39", "Inhale"),
    ("fishing_rod_41", "Ace High"),
    ("fishing_rod_norway", "Stallo"),
    ("fishing_reel_starter", "Starter reel"),
    ("fishing_reel_01", "Prologue"),
    ("fishing_reel_02", "Muckle"),
    ("fishing_reel_03", "Brugden"),
    ("fishing_reel_04", "Scope"),
    ("fishing_reel_05", "Mediator"),
    ("fishing_reel_06", "Shoat"),
    ("fishing_reel_07", "Othello"),
    ("fishing_reel_08", "Tauch"),
    ("fishing_reel_08_a", "Tieftaucher"),
    ("fishing_reel_09", "Mint"),
    ("fishing_reel_10", "Iago"),
    ("fishing_reel_11", "Tyro"),
    ("fishing_reel_12", "Rüttelflug"),
    ("fishing_reel_13", "Director"),
    ("fishing_reel_14", "Optic"),
    ("fishing_reel_15", "Blåkäxa"),
    ("fishing_reel_16", "Cria"),
    ("fishing_reel_17", "Champion"),
    ("fishing_reel_18", "Belta"),
    ("fishing_reel_18_a", "Belta 2.0"),
    ("fishing_reel_19", "Colt"),
    ("fishing_reel_20", "Montano"),
    ("fishing_reel_21", "Nebuchadnezzar"),
    ("fishing_reel_22", "Steuerrad"),
    ("fishing_reel_23", "Härskaren"),
    ("fishing_reel_24", "Lurcher"),
    ("fishing_reel_31", "Camarón"),
    ("fishing_reel_33", "The Equalizer"),
    ("fishing_reel_norway", "Hund"),
];

/// Fish whose id is not their name in lower case without the spaces.
const FISH_IDS: [(&str, &str); 2] = [("crappie", "Black Crappie"), ("eurasiancarp", "Common Carp")];
const FISH: &[&str] = &[
    "African Mottled Eel", "African Sharptooth Catfish", "African Tigerfish", "Alpine Bullhead", "Amur Catfish",
    "Andalusian Barbel", "Arctic Char", "Asp", "Atlantic Salmon", "Ayu Sweetfish", "Black Crappie", "Blue Kurper",
    "Bluegill", "Bream", "Brook Trout", "Brown Trout", "Bullhead Catfish", "Burbot", "Canary Kurper", "Channel Catfish",
    "Cherry Salmon", "Chub", "Chum Salmon", "Comizo Barbel", "Common Carp", "Common Dace", "Crucian Carp",
    "Cutthroat Trout", "Dolly Varden Trout", "European Bullhead", "European Eel", "European Perch", "Feral Koi",
    "Freshwater Drum", "Golden Trout", "Grass Carp", "Grayling", "Green Sunfish", "Ide", "Japanese Dace",
    "Japanese Eel", "Japanese Freshwater Crab", "Japanese Smelt", "Kokanee Salmon", "Lake Trout", "Largemouth Bass",
    "Largemouth Yellowfish", "Magoi", "Mirror Carp", "Moggel", "Mountain Whitefish", "Mozambique Tilapia",
    "Northern Pike", "Northern Snakehead", "Ohrid Trout", "Pond Loach", "Pumpkinseed", "Purple Labeo",
    "Rainbow Trout", "Redbreast Kurper", "Rednose Labeo", "River Carpsucker", "Roach", "Rock Bass", "Rudd", "Ruffe",
    "Sakhalin Taimen", "Sauger", "Shovelnose Sturgeon", "Signal Crayfish", "Smallmouth Bass", "Smallmouth Yellowfish",
    "Sockeye Salmon", "Spotted Bass", "Tench", "Thicklip Mullet", "Thinlip Mullet", "Tiger Muskie", "Walleye",
    "Wels Catfish", "White Crappie", "White Spotted Char", "Yellow Perch", "Zander",
];

#[allow(dead_code)]
fn texts() -> [&'static str; 14] {
    use crate::i18n::tr;
    [
        tr("Pearl barley"), tr("Bloodworm"), tr("Bread"), tr("Cheese"), tr("Dough"), tr("Eggs"), tr("Hot dog"),
        tr("Leech"), tr("Liver"), tr("Marshmallow"), tr("Minnow"), tr("Redworm"), tr("Starter rod"), tr("Starter reel"),
    ]
}

fn hash(id: &str) -> u32 {
    lookup3_little2(id.as_bytes(), 0, 0).0
}

fn known(list: &[(&'static str, &'static str)], id: u32) -> Option<&'static str> {
    list.iter().find(|(k, _)| hash(k) == id).map(|(_, name)| *name)
}

/// Whether a name (also "Scope (2)") is a brand, which reads the same in every language.
pub fn is_brand(name: &str) -> bool {
    let name = name.split(" (").next().unwrap_or(name);
    GEAR.iter().any(|(id, n)| *n == name && !id.ends_with("starter"))
}

fn fish_name(id: u32) -> String {
    let named = FISH.iter().copied().find(|n| hash(&n.to_lowercase().replace(' ', "")) == id);
    known(&FISH_IDS, id).or(named).map_or_else(|| format!("Fish {id:08X}"), str::to_string)
}

fn item_name(id: u32) -> String {
    known(&BAIT, id).or_else(|| known(GEAR, id)).map_or_else(|| format!("Item {id:08X}"), str::to_string)
}

/// The name of a reserve, or None for the game's empty world.
fn reserve_name(id: u32) -> Option<String> {
    if id == hash(NO_RESERVE) {
        return None;
    }
    Some(RESERVES.iter().find(|r| r.0 == id).map_or_else(|| format!("Reserve {id:08X}"), |r| r.1.to_string()))
}

/// Walks the save from one member to the next: a place in the file and the type found there.
struct Walk<'a> {
    f: Adf<'a>,
    /// How many more structs may be read. A real save holds a few hundred; a broken one can point
    /// many of its lists at the same long one.
    left: Cell<usize>,
}

type Place = (usize, u32);

impl Walk<'_> {
    fn step(&self, (at, ty): Place, name: &str) -> Option<Place> {
        self.f.member(ty, name).map(|(off, ty)| (at + off, ty))
    }
    fn down(&self, from: Place, names: &[&str]) -> Option<Place> {
        names.iter().try_fold(from, |p, n| self.step(p, n))
    }
    /// Every struct of the array found by going down `names`; none when it isn't there.
    fn each(&self, from: Place, names: &[&str]) -> Vec<Place> {
        let list = || {
            let (at, ty) = self.down(from, names)?;
            let ty = self.f.element(ty)?;
            let found: Vec<Place> = self.f.items(at, ty)?.take(self.left.get()).map(|p| (p, ty)).collect();
            self.left.set(self.left.get() - found.len());
            Some(found)
        };
        list().unwrap_or_default()
    }
}

fn open(d: &[u8]) -> Option<(Walk<'_>, Place)> {
    let f = Adf::read(d)?;
    let root = (f.start, f.root_type());
    let w = Walk { f, left: Cell::new(MOST) };
    let profile = w.step(root, "PlayerProfileData")?;
    w.down(profile, &["PlayerProgressionData", "WorldTrophyTokens"])?;
    Some((w, profile))
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    build(d).ok_or_else(|| problem!(OtherFile, "not a save of The Angler").to_string())
}

fn build(d: &[u8]) -> Option<TreeDoc> {
    let (w, profile) = open(d)?;
    let progress = w.step(profile, "PlayerProgressionData")?;
    let read = |p: Place, name: &str| w.step(p, name).and_then(|(at, _)| u32at(d, at));
    let mut b = Builder::new(d);

    b.field(&["Angler", "XP"], w.step(progress, "XP")?.0, Kind::U32)?;
    if let Some((at, _)) = w.each(progress, &["Currencies"]).first().and_then(|c| w.step(*c, "Amount")) {
        b.ranged(&["Angler", "Money"], at, Kind::I32, 0, i32::MAX.into());
    }

    let reserve = |p: Place, key: &str| read(p, key).and_then(reserve_name);
    for p in w.each(progress, &["WorldReputation"]) {
        if let (Some(name), Some((at, _))) = (reserve(p, "WorldHash"), w.step(p, "Reputation")) {
            b.ranged(&["Reserves", &name, "Reputation"], at, Kind::U32, 0, MAX_REPUTATION);
        }
    }
    for p in w.each(progress, &["WorldTrophyTokens"]) {
        let Some(name) = reserve(p, "WorldHash") else { continue };
        for t in w.each(p, &["TrophyTokens"]) {
            let label = read(t, "Rank").and_then(|r| TOKENS.get(r as usize));
            if let (Some(label), Some((at, _))) = (label, w.step(t, "Amount")) {
                b.field(&["Reserves", &name, label], at, Kind::U32);
            }
        }
    }

    for (group, owner) in [("Bait", "InventoryData"), ("Stored bait", "OutpostInventoryData")] {
        let mut taken = Map::new();
        for p in w.each(profile, &[owner, "InventoryItems"]) {
            let (Some(id), Some((at, _))) = (read(p, "ItemDefIdHash"), w.step(p, "Amount")) else { continue };
            // Clothes, rods and vehicles come one at a time; anything else there are more of is something to use up.
            let least = if known(&BAIT, id).is_some() { 0 } else { 2 };
            if u32at(d, at)? < least {
                continue;
            }
            let name = unique_key(&taken, &item_name(id));
            b.ranged(&[group, &name, "Amount"], at, Kind::U32, least.into(), u32::MAX.into());
            taken.insert(name, Value::Null);
        }
    }
    let mut taken = Map::new();
    for p in w.each(progress, &["EquipmentMastery"]) {
        if let (Some(id), Some((at, _))) = (read(p, "ItemId"), w.step(p, "ItemXP")) {
            let name = unique_key(&taken, &item_name(id));
            b.field(&["Gear mastery", &name, "XP"], at, Kind::U32);
            taken.insert(name, Value::Null);
        }
    }

    let mut fish = Map::new();
    for p in w.each(profile, &["PlayerStatisticsData", "WorldStatisticsData"]) {
        let Some(name) = reserve(p, "WorldNameHash") else { continue };
        for (label, key) in COUNTERS {
            if let Some((at, _)) = w.step(p, key) {
                b.field(&["Statistics", &name, label], at, Kind::U32);
            }
        }
        for s in w.each(p, &["FishSpeciesStatisticsData"]) {
            let Some(id) = read(s, "FishSpeciesId") else { continue };
            let row = unique_key(&fish, &fish_name(id));
            b.info(&["Fish caught", &row, "Caught in"], name.as_str());
            for (label, key) in [("Caught", "NumCaught"), ("Escaped", "NumEscaped")] {
                if let Some((at, _)) = w.step(s, key) {
                    b.open(&["Fish caught", &row, label], at, Kind::U32);
                }
            }
            for (label, best, key) in [("Heaviest (kg)", "BiggestCatch", "Weight"), ("Best score", "HighestTruScoreCatch", "TruScore")] {
                if let Some(v) = w.down(s, &[best, key]).and_then(|(at, _)| f32at(d, at)).filter(|v| v.is_finite()) {
                    b.info(&["Fish caught", &row, label], round_f32(Value::from(f64::from((v * 100.0).round() / 100.0))));
                }
            }
            fish.insert(row, Value::Null);
        }
    }
    if w.left.get() == 0 {
        return None;
    }
    Some(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first. If there are several copies of the save, change the newest one.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::adf::tests::{file, Field};

    const U32: u32 = 0x075E_4E4F;
    const F32: u32 = 0x7515_A207;

    /// A made-up save: 1,234 money, tokens in two worlds, two baits, a rod and one caught fish.
    fn save() -> Vec<u8> {
        let m = |name, ty, at| Field { name, ty, at };
        let types = [
            (1, 1, 48, 0, vec![m("PlayerProfileData", 2, 0)]),
            (1, 2, 104, 0, vec![m("PlayerProgressionData", 3, 0), m("InventoryData", 4, 72), m("PlayerStatisticsData", 5, 88)]),
            (1, 3, 72, 0, vec![m("XP", U32, 0), m("Credits", U32, 4), m("WorldReputation", 10, 8), m("EquipmentMastery", 11, 24), m("WorldTrophyTokens", 12, 40), m("Currencies", 13, 56)]),
            (1, 4, 16, 0, vec![m("InventoryItems", 14, 0)]),
            (1, 5, 16, 0, vec![m("WorldStatisticsData", 15, 0)]),
            (3, 10, 16, 20, vec![]),
            (3, 11, 16, 21, vec![]),
            (3, 12, 16, 22, vec![]),
            (3, 13, 16, 23, vec![]),
            (3, 14, 16, 24, vec![]),
            (3, 15, 16, 25, vec![]),
            (3, 16, 16, 26, vec![]),
            (3, 17, 16, 27, vec![]),
            (1, 20, 8, 0, vec![m("WorldHash", U32, 0), m("Reputation", U32, 4)]),
            (1, 21, 8, 0, vec![m("ItemId", U32, 0), m("ItemXP", U32, 4)]),
            (1, 22, 24, 0, vec![m("WorldHash", U32, 0), m("TrophyTokens", 16, 8)]),
            (1, 23, 8, 0, vec![m("Id", U32, 0), m("Amount", U32, 4)]),
            (1, 24, 8, 0, vec![m("ItemDefIdHash", U32, 0), m("Amount", U32, 4)]),
            (1, 25, 24, 0, vec![m("WorldNameHash", U32, 0), m("PerfectCasts", U32, 4), m("FishSpeciesStatisticsData", 17, 8)]),
            (1, 26, 8, 0, vec![m("Rank", U32, 0), m("Amount", U32, 4)]),
            (1, 27, 20, 0, vec![m("FishSpeciesId", U32, 0), m("NumCaught", U32, 4), m("NumEscaped", U32, 8), m("BiggestCatch", 28, 12)]),
            (1, 28, 8, 0, vec![m("Weight", F32, 0)]),
        ];
        let mut d = vec![0u8; 104];
        let mut list = |at: usize, words: &[u32], n: u32| {
            let from = d.len() as u32;
            d[at..at + 4].copy_from_slice(&from.to_le_bytes());
            d[at + 8..at + 12].copy_from_slice(&n.to_le_bytes());
            d.extend(words.iter().flat_map(|w| w.to_le_bytes()));
            from as usize
        };
        let us = RESERVES[0].0;
        list(8, &[us, 10], 1);
        list(24, &[hash("fishing_rod_starter"), 191], 1);
        let tokens = list(40, &[us, 0, 0, 0, 0, 0, hash(NO_RESERVE), 0, 0, 0, 0, 0], 2);
        list(tokens + 8, &[0, 3, 1, 2, 2, 1], 3);
        list(tokens + 32, &[0, 9], 1);
        list(56, &[0, 1234], 1);
        list(72, &[hash("bait_minnow_01"), 18, hash("fishing_rod_starter"), 1, 0x1234_5678, 20, hash("bait_minnow_01"), 1], 4);
        let world = list(88, &[us, 7, 0, 0, 0, 0], 1);
        list(world + 8, &[hash("mountainwhitefish"), 5, 2, 1.25f32.to_bits(), 0], 1);
        d[..4].copy_from_slice(&195u32.to_le_bytes());
        file(&types, &d)
    }

    #[test]
    fn values_are_found_and_change_in_place() {
        let d = save();
        assert!(looks(&d) && !crate::fmt::adf::looks(&d) && !crate::fmt::adf_pop::looks(&d));
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        let at = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned();
        for (p, v) in [
            ("/Angler/XP", 195),
            ("/Angler/Money", 1234),
            ("/Reserves/Golden Ridge Reserve/Reputation", 10),
            ("/Reserves/Golden Ridge Reserve/Gold tokens", 3),
            ("/Reserves/Golden Ridge Reserve/Diamond tokens", 2),
            ("/Reserves/Golden Ridge Reserve/Legendary tokens", 1),
            ("/Bait/Minnow/Amount", 18),
            ("/Bait/Minnow (2)/Amount", 1),
            ("/Bait/Item 12345678/Amount", 20),
            ("/Gear mastery/Starter rod/XP", 191),
            ("/Statistics/Golden Ridge Reserve/Perfect casts", 7),
            ("/Fish caught/Mountain Whitefish/Caught", 5),
            ("/Fish caught/Mountain Whitefish/Escaped", 2),
        ] {
            assert_eq!(at(&doc, p), Some(v.into()), "{p}");
        }
        assert_eq!(at(&doc, "/Fish caught/Mountain Whitefish/Heaviest (kg)"), Some(1.25.into()));
        assert_eq!(doc.view["Reserves"].as_object().unwrap().len(), 1);
        assert_eq!(doc.view["Bait"].as_object().unwrap().len(), 3);
        assert_eq!(doc.to_bytes().unwrap(), d);

        assert!(doc.set("/Reserves/Golden Ridge Reserve/Reputation", 1001.into()).is_err());
        assert!(doc.set("/Angler/Money", (-1).into()).is_err());
        let edits = [("/Angler/Money", 5_000_000), ("/Reserves/Golden Ridge Reserve/Reputation", 1000), ("/Bait/Minnow/Amount", 500)];
        for (p, v) in edits {
            doc.set(p, v.into()).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let again = parse(&out).unwrap();
        for (p, v) in edits {
            assert_eq!(at(&again, p), Some(v.into()), "{p}");
        }
        assert_eq!(at(&again, "/Angler/XP"), Some(195.into()));
    }

    /// The ids behind hashes that real saves hold.
    #[test]
    fn hashes_give_the_names() {
        assert_eq!(item_name(869_157_872), "Minnow");
        assert_eq!(item_name(3_481_085_319), "Starter reel");
        assert_eq!(fish_name(3_253_326_535), "Mountain Whitefish");
        assert_eq!(fish_name(2_058_118_439), "Black Crappie");
        assert!(is_brand("Scope (2)") && !is_brand("Starter rod") && !is_brand("Minnow"));
        assert_eq!(reserve_name(2_153_005_885), None);
        assert_eq!(reserve_name(hash("doris")).as_deref(), Some("Kamuibetsu"));
        assert_eq!(reserve_name(hash("ceto")).as_deref(), Some("Izilo Zasendulo"));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("player_save_data", &save(), 30);
    }

    #[test]
    fn lists_that_share_a_long_one_are_refused() {
        let mut d = save();
        // The data starts at 5 + 0x40, and the list of tokens is at 40 in it.
        let at = 5 + 0x40 + 40;
        d[at + 8..at + 12].copy_from_slice(&1000u32.to_le_bytes());
        d.resize(d.len() + 300_000, 0);
        let world = 5 + 0x40 + u32at(&d, at).unwrap() as usize;
        for i in 0..1000 {
            let w = world + i * 24;
            d[w + 8..w + 12].copy_from_slice(&0u32.to_le_bytes());
            d[w + 16..w + 20].copy_from_slice(&1000u32.to_le_bytes());
        }
        assert!(parse(&d).is_err());
    }

    #[test]
    fn cut_off_saves_are_refused_or_read() {
        let d = save();
        for n in (0..d.len()).step_by(7) {
            let _ = parse(&d[..n]);
        }
    }
}
