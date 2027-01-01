//! Trials of Mana (the 2020 remake): the bag of an Unreal Engine save (`G00SaveDataBase`).
//!
//! `InventoryList` has a fixed place for every item. A place that is empty has the item type
//! `ITEM_ID_NONE`, so an item is added by giving its place its own type and a count. The ring menu
//! takes up to nine of an item (`InRingCommandNum`), and `InRingCommandList` repeats the entry of
//! each item set in it; both follow the count.

use crate::tree::Rules;
use serde_json::Value;

/// The class the save file names.
pub const CLASS: &str = "G00SaveDataBase";
const BAG: &str = "/InventoryListInfo/InventoryList/";
const RING: &str = "/InventoryListInfo/InRingCommandList";
const TYPE: &str = "EItemType::ITEM_ID_";
const NONE: &str = "EItemType::ITEM_ID_NONE";
/// The most the ring menu takes of one item.
const RING_MOST: i64 = 9;
/// The most this editor puts in the bag.
const MOST: i64 = i32::MAX as i64;
/// The most of the items that raise a stat for good: the game hands out no more than ten of each.
const MOST_SERUM: i64 = 10;

/// (place in the bag, item type without its prefix)
const ITEMS: &[(usize, &str)] = &[
    (0, "DROP"), (1, "CHOCO"), (2, "HONEY"), (3, "WALNUT"), (4, "PUIPUI"), (5, "STARDUST"), (6, "ANGEL"), (7, "ROPE"), (8, "DREAMING"),
    (9, "EXP_BOOST_1"), (10, "EXP_BOOST_2"), (11, "EXP_BOOST_3"), (12, "LUC_BOOST_1"), (13, "LUC_BOOST_2"), (14, "LUC_BOOST_3"), (15, "POW_NOSTRUM"),
    (16, "DEF_NOSTRUM"), (17, "INT_NOSTRUM"), (18, "SPI_NOSTRUM"), (19, "LUK_NOSTRUM"), (20, "HP_NOSTRUM"), (21, "MP_NOSTRUM"), (22, "EARTH"),
    (23, "GNOME"), (24, "BASILISK"), (25, "BULETTE"), (26, "MALLBEAR"), (27, "STORM"), (28, "JINN"), (29, "HARPY"), (30, "BEESEYE"), (31, "SIREN"),
    (32, "ICECOIN"), (33, "UNDINE"), (34, "WHITE"), (35, "SAHAGIN"), (36, "SLIME"), (37, "POSIEDON"), (38, "FIRECOIN"), (39, "SALAMAND"),
    (40, "LIZARD"), (41, "DRAKE"), (42, "BATTOM"), (43, "KERBEROS"), (44, "DARKCOIN"), (45, "SHADE"), (46, "GHOST"), (47, "SPECTER"), (48, "SHADOW"),
    (49, "DEMON"), (50, "LIGHT"), (51, "WISP"), (52, "POTO"), (53, "PAKKUN"), (54, "MAMAPOTO"), (55, "PAPAPOTO"), (56, "MOONCOIN"), (57, "LUNA"),
    (58, "DEVIL"), (59, "POROBIN"), (60, "WOLFDEV"), (61, "CARMIRA"), (62, "MICONID"), (63, "BUGEYE"), (64, "DRYAD"), (65, "GRELL"), (66, "MATANGO"),
    (67, "CRAWLER"), (68, "HANDAXE"), (69, "SHURIKEN"), (70, "DART"), (71, "PUMPKIN"), (72, "PALADIN"), (73, "LORD"), (74, "MASTER"), (75, "DUELIST"),
    (76, "ARCANE"), (77, "SECRET"), (78, "RUNE"), (79, "FORBID"), (80, "GOLDEN"), (81, "SILVER"), (82, "DEADWOLF"), (83, "DEMONWLF"), (84, "HOLY"),
    (85, "SALT"), (86, "ASH"), (87, "BLOOD"), (88, "GOODLUCK"), (89, "BADLUCK"), (90, "BULLSEYE"), (91, "NIGHTEYE"), (92, "BRIESIN"), (93, "VENUS"),
    (94, "DRAGON"), (95, "GREIPNIR"), (103, "ITEMSEED_N"), (104, "ITEMSEED_R"), (105, "ITEMSEED_SR"), (106, "ITEMSEED_SSR"), (107, "ITEMSEED_UK"),
];

/// Is this the item type of a place in the bag, in a save of this kind?
pub fn is_item_type(kind: &str, ptr: &str) -> bool {
    ptr.starts_with(BAG) && ptr.ends_with("/ItemType") && kind.contains(CLASS)
}

/// The place and item type a count belongs to.
fn item(ptr: &str) -> Option<(usize, &'static str)> {
    let place = ptr.strip_prefix(BAG)?.strip_suffix("/Num")?.parse::<usize>().ok()?;
    ITEMS.iter().find(|i| i.0 == place).copied()
}

/// The places in the ring menu's own list that hold this item.
fn in_ring<'a>(view: &'a Value, code: &'a str) -> impl Iterator<Item = usize> + 'a {
    let list = view.pointer(RING).and_then(Value::as_array).map_or(&[][..], |a| a);
    list.iter().enumerate().filter(move |(_, e)| e["ItemType"].as_str().and_then(|t| t.strip_prefix(TYPE)) == Some(code)).map(|(i, _)| i)
}

#[derive(Debug)]
pub struct Bag;

impl Rules for Bag {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let Some((place, code)) = item(ptr) else { return vec![] };
        let Some(n) = view.pointer(ptr).and_then(Value::as_i64) else { return vec![] };
        let ring = n.min(RING_MOST);
        // The game leaves the seeds their type when none are left.
        let kind = if n == 0 && !code.starts_with("ITEMSEED") { NONE.to_string() } else { format!("{TYPE}{code}") };
        let mut out = vec![(format!("{BAG}{place}/ItemType"), kind.into()), (format!("{BAG}{place}/InRingCommandNum"), ring.into())];
        for i in in_ring(view, code) {
            out.push((format!("{RING}/{i}/Num"), n.into()));
            out.push((format!("{RING}/{i}/InRingCommandNum"), ring.into()));
        }
        out
    }

    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        if is_item_type(CLASS, ptr) {
            return Err("The item type goes with its place: change the count instead".into());
        }
        let Some((place, code)) = item(ptr) else { return Ok(()) };
        let Some(n) = v.as_i64() else { return Ok(()) };
        let now = view.pointer(&format!("{BAG}{place}/ItemType")).and_then(Value::as_str).unwrap_or("");
        if now != NONE && now.strip_prefix(TYPE) != Some(code) {
            return Err("This save keeps its items in another order".into());
        }
        let most = if code.ends_with("NOSTRUM") { MOST_SERUM } else { MOST };
        if !(0..=most).contains(&n) {
            return Err(format!("this must be a number from 0 to {most}"));
        }
        if n == 0 && in_ring(view, code).next().is_some() {
            return Err("This item is in the ring menu, so at least one has to stay".into());
        }
        Ok(())
    }
}
