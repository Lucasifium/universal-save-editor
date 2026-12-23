//! Games that save with the Rama Save System plugin for Unreal 4: Drug Dealer Simulator, Ranch
//! Simulator and Daymare: 1998. The unpacked save is a list of actors, each with values that have a
//! name and an end but no type, so only fields whose type is known are shown.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::{props4 as tagged, structs4 as structs};
use super::uprops::{get, int, int_at, text, text_of, u32_at};
use crate::tree::TreeDoc;

pub const DEALER: &str = "Drug Dealer Simulator save";
pub const RANCH: &str = "Ranch Simulator save";
pub const DAYMARE: &str = "Daymare: 1998 inventory";
/// The most a value in one of these lists can claim to hold before it is taken for damage.
const MOST: usize = 1 << 20;

/// One named value: where its bytes start and end.
struct Value {
    name: String,
    at: usize,
    end: usize,
}

struct Actor {
    class: String,
    values: Vec<Value>,
}

struct Save {
    /// Values that belong to the save as a whole.
    own: Vec<Value>,
    actors: Vec<Actor>,
}

/// The end written at `at`: counted from after the first four bytes of the save.
fn end_at(d: &[u8], at: usize, limit: usize) -> Option<usize> {
    let end = usize::try_from(u64_at(d, at)?).ok()?.checked_add(4)?;
    (end >= at + 8 && end <= limit).then_some(end)
}

fn u64_at(d: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(d.get(at..at.checked_add(8)?)?.try_into().ok()?))
}

/// `n` values from `at` on, none past `limit`, added to `out`; where the last one ends.
fn values(d: &[u8], mut at: usize, n: u64, limit: usize, out: &mut Vec<Value>) -> Option<usize> {
    for _ in 0..n {
        let (name, next) = text(d, at)?;
        let end = end_at(d, next, limit)?;
        if name.is_empty() {
            return None;
        }
        out.push(Value { name, at: next + 8, end });
        at = end;
    }
    Some(at)
}

fn texts(d: &[u8], mut at: usize) -> Option<(Vec<String>, usize)> {
    let n = u32_at(d, at).filter(|&n| n < MOST)?;
    at += 4;
    let mut out = vec![];
    for _ in 0..n {
        let (t, next) = text(d, at)?;
        out.push(t);
        at = next;
    }
    Some((out, at))
}

pub fn looks(d: &[u8]) -> bool {
    u32_at(d, 0).and_then(|n| n.checked_add(4)) == Some(d.len()) && u32_at(d, 4) == Some(7) && matches!(text(d, 22), Some((branch, _)) if branch.starts_with("++UE4"))
}

fn actor(d: &[u8], at: usize) -> Option<(Actor, usize)> {
    let end = end_at(d, at, d.len())?;
    let (class, next) = text(d, at + 8)?;
    let (_, next) = text(d, next)?;
    let (_, next) = texts(d, next + 16)?;
    let (_, next) = text(d, next)?;
    // The plugin's own values, which nothing here needs, then the game's. A character has 32
    // bytes about its movement in between.
    let next = values(d, next + 8, u64_at(d, next)?, end, &mut vec![])?;
    let n = u64_at(d, next)?;
    let (mut list, next) = [0, 32].into_iter().find_map(|skip| {
        let mut list = vec![];
        values(d, next + 8 + skip, n, end, &mut list).map(|next| (list, next))
    })?;
    // Values of its components, when they are kept as one flat list that fills the rest.
    let mut more = vec![];
    if u64_at(d, next).and_then(|n| values(d, next + 8, n, end, &mut more)) == Some(end) {
        list.append(&mut more);
    }
    Some((Actor { class, values: list }, end))
}

fn read(d: &[u8]) -> Option<Save> {
    let (_, at) = text(d, 22)?;
    let (_, mut at) = texts(d, at)?;
    let mut own = vec![];
    let object = *d.get(at)?;
    at += 1;
    if object == 1 {
        let (_, next) = text(d, at)?;
        let end = end_at(d, next, d.len())?;
        values(d, next + 16, u64_at(d, next + 8)?, end, &mut own)?;
        at = end;
    }
    let n = u32_at(d, at)?;
    at += 4;
    let mut actors = vec![];
    for _ in 0..n {
        let (a, next) = actor(d, at)?;
        actors.push(a);
        at = next;
    }
    (at == d.len()).then_some(Save { own, actors })
}

fn find<'a>(list: &'a [Value], name: &str) -> Option<&'a Value> {
    list.iter().find(|v| v.name == name)
}

/// Where a four-byte value is.
fn four(list: &[Value], name: &str) -> Option<usize> {
    find(list, name).filter(|v| v.end - v.at == 4).map(|v| v.at)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Rama Save System save".into());
    }
    let save = read(d).ok_or("the save's actors could not be read")?;
    dealer(d, &save).or_else(|| ranch(d, &save)).or_else(|| daymare(d, &save)).ok_or_else(|| "not a game the editor knows".into())
}

/// Drug Dealer Simulator: the actor each value belongs to, its name in the save, the group and
/// name to show, its type and its limits.
const DEALER_FIELDS: [(&str, &str, &str, &str, Kind, i64, i64); 19] = [
    ("", "playerBankMoney", "Money", "Bank account", Kind::F32, 0, 999_999_999),
    ("", "playerCryptoCount", "Money", "Cryptocurrency", Kind::F32, 0, 999_999_999),
    ("", "PlayerEddieDebt", "Money", "Debt to Eddie", Kind::F32, 0, 999_999_999),
    ("", "MoneyToLaunder", "Money", "Money being laundered", Kind::F32, 0, 999_999_999),
    ("statisticsManager_C", "playerLevel", "Player", "Level", Kind::I32, 1, 999),
    ("statisticsManager_C", "playerExp", "Player", "Experience", Kind::F32, 0, 999_999_999),
    ("statisticsManager_C", "playerSkillPoints", "Player", "Skill points", Kind::I32, 0, 9_999),
    ("statisticsManager_C", "reputationFactorLevel", "Player", "Reputation", Kind::F32, 0, 100),
    ("statisticsManager_C", "expoFactorLevel", "Player", "Exposure", Kind::F32, 0, 1_000),
    ("statisticsManager_C", "riskFactorLevel", "Player", "Risk", Kind::F32, 0, 100),
    ("gangManager_C", "gangSatisfaction", "Player", "Gang satisfaction", Kind::F32, 0, 9_999),
    ("statisticsManager_C", "skillLevelLockpick", "Skills", "Lockpicking", Kind::F32, 0, 100),
    ("statisticsManager_C", "skillLevelPockets", "Skills", "Pockets", Kind::F32, 0, 100),
    ("statisticsManager_C", "skillLevelStamina", "Skills", "Stamina", Kind::F32, 0, 100),
    ("statisticsManager_C", "skillLevelRunner", "Skills", "Runner", Kind::F32, 0, 100),
    ("statisticsManager_C", "skillLevelStealth", "Skills", "Stealth", Kind::F32, 0, 100),
    ("statisticsManager_C", "skillLevelIllusionist", "Skills", "Illusionist", Kind::F32, 0, 100),
    ("statisticsManager_C", "skillLevelSalesman", "Skills", "Salesman", Kind::F32, 0, 100),
    ("statisticsManager_C", "skillLevelQuickLearner", "Skills", "Quick learner", Kind::F32, 0, 100),
];
/// What one stack of cash holds at most.
const CASH_STACK: i64 = 5_000;

fn dealer(d: &[u8], save: &Save) -> Option<TreeDoc> {
    let stats = save.actors.iter().find(|a| a.class == "statisticsManager_C")?;
    four(&stats.values, "skillLevelSalesman")?;
    let mut b = Builder::new(d);
    for (class, key, group, name, kind, lo, hi) in DEALER_FIELDS {
        let mut owners = save.actors.iter().filter(|a| class.is_empty() || a.class == class);
        if let Some(at) = owners.find_map(|a| four(&a.values, key)) {
            // Mods and other editors go past the game's own limits: what the save has can stay.
            let now = if kind == Kind::F32 { u32_at(d, at).map_or(0, |v| f32::from_bits(v as u32) as i64) } else { 0 };
            b.ranged(&[group, name], at, kind, lo, hi.max(now));
        }
    }
    if let Some(day) = save.actors.iter().find_map(|a| four(&a.values, "curDayNum")).and_then(|at| u32_at(d, at)) {
        b.info(&["Player", "Day"], day as u64);
    }
    let mut stacks = 0;
    for a in &save.actors {
        for (item, at) in items(d, a).unwrap_or_default() {
            if item == "ITEM-MONEY" {
                stacks += 1;
                let row = stacks.to_string();
                b.info(&["Cash", &row, "Place"], place(&a.class));
                b.ranged(&["Cash", &row, "Amount"], at, Kind::I32, 1, CASH_STACK);
            }
        }
    }
    Some(b.finish(DEALER, Checksum::None))
}

/// What an actor holds: each stack's item and where its count is.
fn items(d: &[u8], a: &Actor) -> Option<Vec<(String, usize)>> {
    let names = texts(d, find(&a.values, "ItemNames")?.at)?.0;
    let counts = find(&a.values, "ItemQuantities")?;
    let n = u32_at(d, counts.at).filter(|&n| n == names.len() && n * 4 + 4 == counts.end - counts.at)?;
    Some(names.into_iter().zip((0..n).map(|i| counts.at + 4 + 4 * i)).collect())
}

fn place(class: &str) -> String {
    match class {
        "playerCharacterBP_C" => "On you".into(),
        "ContainerSafeSmall_C" => "Small safe".into(),
        "ContainerMoneyDeposit_C" => "Money deposit".into(),
        "weedMoneySafe_C" => "Safe".into(),
        "SmuggleBox_C" => "Smuggling box".into(),
        "hiddenWallContainerBP_C" => "Hidden wall container".into(),
        "ratDeadDrop_C" => "Dead drop".into(),
        "backpackSmallBP_C" => "Small backpack".into(),
        "backpackMediumBP_C" => "Medium backpack".into(),
        _ => words(class.trim_end_matches("_C").trim_end_matches("BP")),
    }
}

/// `closetSmall01` as "Closet small 01", `RUHealthLiquid` as "RU health liquid".
fn words(s: &str) -> String {
    let c: Vec<char> = s.chars().filter(|c| *c != '_').collect();
    let mut parts: Vec<String> = vec![];
    for i in 0..c.len() {
        let before = i.checked_sub(1).map(|i| c[i]);
        let after = c.get(i + 1);
        let starts = match before {
            None => true,
            Some(b) if c[i].is_uppercase() => !b.is_uppercase() || after.is_some_and(|a| a.is_lowercase()),
            Some(b) => c[i].is_ascii_digit() && b.is_lowercase(),
        };
        if starts {
            parts.push(String::new());
        }
        if let Some(p) = parts.last_mut() {
            p.push(c[i]);
        }
    }
    for (i, p) in parts.iter_mut().enumerate() {
        let mut rest = p.chars();
        let first = rest.next().unwrap_or_default();
        let rest: String = rest.collect();
        if i == 0 {
            *p = format!("{}{rest}", first.to_uppercase());
        } else if rest.chars().all(|c| c.is_lowercase()) {
            *p = format!("{}{rest}", first.to_lowercase());
        }
    }
    parts.join(" ")
}

/// A name without the number and id Unreal adds to the fields of a struct made in its editor.
fn plain(name: &str) -> &str {
    let mut parts = name.rsplitn(3, '_');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(id), Some(n), Some(rest)) if id.len() == 32 && n.bytes().all(|c| c.is_ascii_digit()) => rest,
        _ => name,
    }
}

/// The tagged properties at `at`, up to `end`, under their plain names.
fn fields(d: &[u8], at: usize, end: usize) -> Option<(super::uprops::Props, usize)> {
    let (mut list, next) = tagged(d.get(..end)?, at)?;
    for p in &mut list {
        p.name = plain(&p.name).to_string();
    }
    Some((list, next))
}

fn ranch(d: &[u8], save: &Save) -> Option<TreeDoc> {
    let missions = save.actors.iter().find(|a| a.class == "BP_SaveMissionManager_C")?;
    let state = find(&missions.values, "SaveGameState")?;
    let (state, _) = fields(d, state.at, state.end)?;
    let mut b = Builder::new(d);
    let money = get(&state, "Money").filter(|p| p.ty == "FloatProperty" && p.end - p.at == 4)?;
    b.ranged(&["Ranch", "Money"], money.at, Kind::F32, 0, 99_999_999);
    if let Some(at) = int_at(&state, "BulletsToSave") {
        b.ranged(&["Ranch", "Bullets"], at, Kind::I32, 0, 9_999);
    }
    if let Some((tools, _)) = get(&state, "ToolStruct").and_then(|p| fields(d, p.at, p.end)) {
        for (key, name) in [("HasWeapon?", "Rifle"), ("HasAxe?", "Axe"), ("HasCrowbar?", "Crowbar"), ("HasHammer?", "Hammer"), ("HasPaintBrush?", "Paint brush")] {
            // A true/false is kept in the property's header, one byte before the value's place.
            if let Some(p) = get(&tools, key).filter(|p| p.ty == "BoolProperty" && d[p.at - 1] == 0 && d[p.at - 2] < 2) {
                b.field(&["Tools", name], p.at - 2, Kind::B8);
            }
        }
    }
    for (class, name) in [("BP_AV_UTV_C", "UTV"), ("BP_AV_SUV_C", "SUV")] {
        if let Some(at) = save.actors.iter().find(|a| a.class == class).and_then(|a| four(&a.values, "FuelToReplicate")) {
            b.info(&["Fuel", name], super::fields::read(d, at, Kind::F32, false)?);
        }
    }
    for (class, name) in [
        ("ABP_Chicken_C", "Hens"),
        ("ABP_Rooster_C", "Roosters"),
        ("ABP_Chick_C", "Chicks"),
        ("ABP_PigF_C", "Sows"),
        ("ABP_PigM_C", "Boars"),
        ("ABP_PigChild_C", "Piglets"),
        ("ABP_Cow_C", "Cows"),
        ("ABP_Bull_C", "Bulls"),
        ("ABP_Calf_C", "Calves"),
    ] {
        let n = save.actors.iter().filter(|a| a.class == class).count();
        if n > 0 {
            b.info(&["Animals", name], n);
        }
    }
    Some(b.finish(RANCH, Checksum::None))
}

fn daymare(d: &[u8], save: &Save) -> Option<TreeDoc> {
    let mut b = Builder::new(d);
    for (key, who) in [
        ("InventoryObjectLiev", "Liev"),
        ("InventoryObjectRaven", "Raven"),
        ("InventoryObjectSam", "Samuel"),
        ("StorageRaven", "Raven's storage"),
        ("StorageSam", "Samuel's storage"),
    ] {
        let list = find(&save.own, key)?;
        let (n, mut at) = array(d, list)?;
        for i in 0..n {
            let (item, next) = fields(d, at, list.end)?;
            at = next;
            // Only ammunition holds more than one.
            let (Some(class), Some(size), Some(most)) = (text_of(d, &item, "Class"), int_at(&item, "ActualSize"), int(d, &item, "MaxSize")) else { continue };
            if most > 1 {
                let row = (i + 1).to_string();
                b.info(&[who, &row, "Item"], thing(&class));
                b.ranged(&[who, &row, "Rounds"], size, Kind::I32, 0, most.into());
            }
        }
    }
    (!b.is_empty()).then(|| b.finish(DAYMARE, Checksum::None))
}

/// How many structs a list holds and where the first one starts.
fn array(d: &[u8], v: &Value) -> Option<(usize, usize)> {
    let p = super::uprops::Prop { name: String::new(), ty: "ArrayProperty".into(), at: v.at, end: v.end };
    structs(d, &p)
}

/// `…/BP_MP510NormalAmmoBox.BP_MP510NormalAmmoBox_C` as "MP510 normal ammo box".
fn thing(class: &str) -> String {
    let name = class.rsplit('.').next().unwrap_or(class);
    words(name.trim_start_matches("BP_").trim_end_matches("_C"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
    }

    fn int32(n: i32) -> Vec<u8> {
        n.to_le_bytes().to_vec()
    }

    fn float(n: f32) -> Vec<u8> {
        n.to_le_bytes().to_vec()
    }

    /// The start of a save, with no levels listed.
    fn head() -> Vec<u8> {
        let mut d = vec![0; 4];
        d.extend(int32(7));
        d.extend([0; 14]);
        d.extend(text("++UE4+Release-4.21"));
        d.extend(int32(0));
        d
    }

    /// Writes an end once what comes before it is in place.
    fn close(d: &mut [u8], at: usize) {
        let end = d.len() as u64 - 4;
        d[at..at + 8].copy_from_slice(&end.to_le_bytes());
    }

    fn put(d: &mut Vec<u8>, list: &[(&str, Vec<u8>)]) {
        d.extend((list.len() as u64).to_le_bytes());
        for (name, v) in list {
            d.extend(text(name));
            let at = d.len();
            d.extend([0; 8]);
            d.extend(v);
            close(d, at);
        }
    }

    fn put_actor(d: &mut Vec<u8>, class: &str, skip: usize, list: &[(&str, Vec<u8>)], more: &[(&str, Vec<u8>)]) {
        let at = d.len();
        d.extend([0; 8]);
        d.extend(text(class));
        d.extend(text("/Game/Some"));
        d.extend([1; 16]);
        d.extend(int32(0));
        d.extend(text("theCity"));
        put(d, &[("RamaSave_Mass", int32(1))]);
        let from = d.len();
        put(d, list);
        d.splice(from + 8..from + 8, vec![9; skip]);
        // The ends inside moved along with the bytes put in.
        if skip > 0 {
            let mut p = from + 8 + skip;
            for (name, v) in list {
                p += text(name).len();
                let end = (p + 8 + v.len() - 4) as u64;
                d[p..p + 8].copy_from_slice(&end.to_le_bytes());
                p += 8 + v.len();
            }
        }
        put(d, more);
        close(d, at);
    }

    fn done(mut d: Vec<u8>) -> Vec<u8> {
        let n = d.len() as u32 - 4;
        d[..4].copy_from_slice(&n.to_le_bytes());
        d
    }

    fn dealer_save() -> Vec<u8> {
        let mut d = head();
        d.push(0);
        d.extend(int32(3));
        put_actor(&mut d, "statisticsManager_C", 0, &[("playerLevel", int32(12)), ("skillLevelSalesman", float(40.0))], &[]);
        put_actor(&mut d, "atm_C", 0, &[("playerBankMoney", float(1234.0)), ("curDayNum", int32(9))], &[]);
        let names = [int32(2), text("DRUG-LSD"), text("ITEM-MONEY")].concat();
        put_actor(&mut d, "playerCharacterBP_C", 32, &[("hasBackpack", vec![1])], &[("ItemNames", names), ("ItemQuantities", [int32(2), int32(10), int32(750)].concat())]);
        done(d)
    }

    fn prop(name: &str, ty: &str, of: &[u8], size: usize, value: &[u8]) -> Vec<u8> {
        [text(name), text(ty), (size as u64).to_le_bytes().to_vec(), of.to_vec(), vec![0], value.to_vec()].concat()
    }

    const ID: &str = "0123456789ABCDEF0123456789ABCDEF";

    fn ranch_save() -> Vec<u8> {
        let named = |n: &str| format!("{n}_5_{ID}");
        let tools = [prop(&named("HasAxe?"), "BoolProperty", &[0], 0, &[]), text("None")].concat();
        let state = [
            prop(&named("Money"), "FloatProperty", &[], 4, &float(706.5)),
            prop(&named("BulletsToSave"), "IntProperty", &[], 4, &int32(49)),
            prop(&named("ToolStruct"), "StructProperty", &[text("Tools"), vec![0; 16]].concat(), tools.len(), &tools),
            text("None"),
        ]
        .concat();
        let mut d = head();
        d.push(0);
        d.extend(int32(2));
        put_actor(&mut d, "BP_SaveMissionManager_C", 0, &[("SaveGameState", state)], &[]);
        put_actor(&mut d, "ABP_Chicken_C", 0, &[], &[]);
        done(d)
    }

    fn daymare_save() -> Vec<u8> {
        let item = |class: &str, now: i32, most: i32| {
            let class = text(&format!("/Game/A/{class}.{class}"));
            [
                prop(&format!("Class_14_{ID}"), "ObjectProperty", &[], class.len(), &class),
                prop(&format!("MaxSize_10_{ID}"), "IntProperty", &[], 4, &int32(most)),
                prop(&format!("ActualSize_11_{ID}"), "IntProperty", &[], 4, &int32(now)),
                text("None"),
            ]
            .concat()
        };
        let list = |name: &str, items: &[Vec<u8>]| {
            let all = items.concat();
            [int32(items.len() as i32), prop(name, "StructProperty", &[text("InvObject"), vec![0; 16]].concat(), all.len(), &all)].concat()
        };
        let mut d = head();
        d.push(1);
        d.extend(text("/Game/InventorySave"));
        let at = d.len();
        d.extend([0; 8]);
        let liev = [item("BP_MP510NormalAmmoBox_C", 22, 30), item("BP_RUHealthLiquid_C", 1, 1)];
        put(&mut d, &[("InventoryObjectLiev", list("a", &liev)), ("InventoryObjectRaven", list("b", &[])), ("InventoryObjectSam", list("c", &[])), ("StorageRaven", list("d", &[])), ("StorageSam", list("e", &[]))]);
        close(&mut d, at);
        d.extend(int32(0));
        done(d)
    }

    #[test]
    fn drug_dealer_money_and_skills_change_in_place() {
        let d = dealer_save();
        let mut t = parse(&d).unwrap();
        assert_eq!((t.kind_name.as_str(), t.to_bytes().unwrap()), (DEALER, d.clone()));
        assert_eq!(t.view["Player"]["Day"], 9);
        assert_eq!(t.view["Cash"]["1"], serde_json::json!({ "Place": "On you", "Amount": 750 }));
        assert!(t.set("/Cash/1/Amount", 5001.into()).is_err());
        t.set("/Cash/1/Amount", 5000.into()).unwrap();
        t.set("/Money/Bank account", 90_000.into()).unwrap();
        t.set("/Skills/Salesman", 100.into()).unwrap();
        let again = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Money"]["Bank account"], 90_000.0);
        assert_eq!((&again.view["Cash"]["1"]["Amount"], &again.view["Player"]["Level"]), (&5000.into(), &12.into()));
    }

    #[test]
    fn ranch_money_and_tools_change_in_place() {
        let d = ranch_save();
        let mut t = parse(&d).unwrap();
        assert_eq!((t.kind_name.as_str(), t.to_bytes().unwrap()), (RANCH, d.clone()));
        assert_eq!((&t.view["Animals"]["Hens"], &t.view["Tools"]["Axe"]), (&1.into(), &false.into()));
        t.set("/Tools/Axe", true.into()).unwrap();
        t.set("/Ranch/Bullets", 60.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        assert_eq!(parse(&out).unwrap().view["Tools"]["Axe"], true);
    }

    #[test]
    fn daymare_boxes_hold_no_more_than_they_can() {
        let d = daymare_save();
        let mut t = parse(&d).unwrap();
        assert_eq!((t.kind_name.as_str(), t.to_bytes().unwrap()), (DAYMARE, d.clone()));
        assert_eq!(t.view["Liev"]["1"], serde_json::json!({ "Item": "MP510 normal ammo box", "Rounds": 22 }));
        assert!(t.view["Liev"].get("2").is_none(), "a potion has no rounds");
        assert!(t.set("/Liev/1/Rounds", 31.into()).is_err());
        t.set("/Liev/1/Rounds", 30.into()).unwrap();
        assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view["Liev"]["1"]["Rounds"], 30);
    }

    #[test]
    fn class_names_read_as_words() {
        for (class, name) in [("closetSmall01", "Closet small 01"), ("9mmMagazine", "9mm magazine"), ("Glock22SpecialAmmoBox", "Glock 22 special ammo box"), ("ConstructionSiteIDCard", "Construction site ID card")] {
            assert_eq!(words(class), name);
        }
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        for d in [dealer_save(), ranch_save(), daymare_save()] {
            for n in 0..d.len() {
                let _ = parse(&done([&d[..n.max(4)]].concat()));
                let mut x = d.clone();
                x[n] ^= 0xFF;
                let _ = parse(&x);
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("dealer_save", &dealer_save(), 30);
        crate::edit_fuzz::edits_hold("ranch_save", &ranch_save(), 30);
        crate::edit_fuzz::edits_hold("daymare_save", &daymare_save(), 30);
    }
}
