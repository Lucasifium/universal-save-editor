//! Star Wars: Zero Company campaign saves. The `.sav` is a zip; its `SaveGame` entry is an Unreal
//! (5.6) save whose campaign sits in a byte array holding another property list. The file has no
//! checksum and every value here keeps its size, so edits are written in place.
//!
//! Layout and item names follow zero-company-save-editor (starmast, MIT).

use super::fields::{Builder, Checksum, Kind};
use super::uprops::{elements, get, int, int_at, props, text_of, Prop, Props};
use crate::tree::TreeDoc;

pub const KIND: &str = "Star Wars: Zero Company save";
/// The zip entry that holds the campaign, and the two beside it that tell the archive apart.
pub const ENTRY: &str = "SaveGame";
pub const BESIDE: [&str; 2] = ["SaveGameMetaData.json", "SaveGameTrackedClasses"];

const CLASS: &[u8] = b"/Script/Bruno.BrunoSaveGame\0";

/// The property list packed in the byte array `name`.
fn archive(d: &[u8], p: &[Prop], name: &str) -> Option<Props> {
    let wrap = get(p, name)?;
    let inner = if name == "ArchiveBytes" { wrap.clone() } else { get(&props(d, wrap.at)?.0, "ArchiveBytes")?.clone() };
    // A count, then a zero byte before the list.
    (inner.ty == "ArrayProperty" && d.get(inner.at + 4) == Some(&0)).then(|| props(d, inner.at + 5))?.map(|x| x.0)
}

type Guid = [u8; 16];

fn guid(d: &[u8], at: usize) -> Option<Guid> {
    d.get(at..at + 16)?.try_into().ok()
}

fn guids(d: &[u8], p: &[Prop], name: &str) -> Vec<Guid> {
    let Some((n, at)) = get(p, name).and_then(|x| elements(d, x)) else { return vec![] };
    (0..n).map_while(|i| guid(d, at + 16 * i)).collect()
}

/// "HighPoweredCapacitor" as "High Powered Capacitor".
fn spaced(s: &str) -> String {
    let mut out = String::new();
    let mut before = ' ';
    for c in s.replace('_', " ").chars() {
        if c.is_ascii_uppercase() && before.is_ascii_lowercase() {
            out.push(' ');
        }
        out.push(c);
        before = c;
    }
    out
}

/// "/Game/…/UtilityItem_Medkit_T1.UtilityItem_Medkit_T1" as "Medkit (tier 1)", and a scope as
/// "Scope: Long Range (tier 1)".
fn item_name(asset: &str) -> String {
    let id = asset.rsplit(['/', '.']).next().unwrap_or(asset);
    // "Modification_Scope_LongRange_T1": the slot, then the part.
    if let Some((slot, part)) = id.strip_prefix("Modification_").and_then(|x| x.split_once('_')) {
        return format!("{slot}: {}", tiered(part));
    }
    tiered(id.strip_prefix("UtilityItem_").unwrap_or(id))
}

/// "LongRange_T1" as "Long Range (tier 1)".
fn tiered(id: &str) -> String {
    match id.rsplit_once("_T") {
        Some((name, tier)) if !tier.is_empty() && tier.bytes().all(|b| b.is_ascii_digit()) => format!("{} (tier {tier})", spaced(name)),
        _ => spaced(id),
    }
}

const HEROES: [(&str, &str); 8] = [
    ("HAWKS", "Hawks"),
    ("JaeMordant", "Jae Mordant"),
    ("KabbUppercut", "Kabb Uppercut"),
    ("Trick", "Trick"),
    ("Astromech_BR-1", "BR-1"),
    ("Aurelio", "Aurelio"),
    ("TelRea", "Tel-Rea"),
    ("ClyKullervo", "Cly Kullervo"),
];

/// An operator's name from the class ("Char_Hero_JaeMordant_Assault_C"); recruits of the player's
/// own making share one class and carry the ids of their first and last names.
fn operator_name(d: &[u8], class: &str, record: &Prop) -> String {
    let id = class.strip_prefix("Char_Hero_").unwrap_or(class);
    if let Some((_, name)) = HEROES.iter().find(|(k, _)| id.starts_with(k)) {
        return name.to_string();
    }
    let id = id.strip_suffix("_C").unwrap_or(id);
    let part = |key: &[u8]| {
        let body = &d[record.at..record.end];
        let at = super::find_bytes(body, key)? + key.len();
        let end = body[at..].iter().position(|b| !b.is_ascii_alphanumeric() && !b"-'".contains(b))?;
        Some(spaced(std::str::from_utf8(&body[at..at + end]).ok()?)).filter(|s| !s.is_empty())
    };
    if id == "Humanoid" {
        let names: Vec<String> = [part(b"Name_First_"), part(b"Name_Last_")].into_iter().flatten().collect();
        return if names.is_empty() { "Recruit".into() } else { names.join(" ") };
    }
    // "LucoBronc_Sniper": the name, then the class.
    spaced(id.split('_').next().unwrap_or(id))
}

const ZONES: [(&str, &str); 12] = [
    ("CoreWest", "Zone Aurek"),
    ("CoreSouth", "Zone Besh"),
    ("CoreEast", "Zone Cresh"),
    ("MidWest", "Zone Dorn"),
    ("MidSouthwest", "Zone Esk"),
    ("MidSoutheast", "Zone Forn"),
    ("MidEast", "Zone Grek"),
    ("OuterWest", "Zone Herf"),
    ("OuterSouthwest", "Zone Isk"),
    ("OuterSouth", "Zone Jenth"),
    ("OuterSouthEast", "Zone Krill"),
    ("OuterEast", "Zone Leth"),
];

/// `name`, or "`name` 2", "`name` 3"… for the ones after it.
fn numbered(seen: &mut std::collections::HashMap<String, usize>, name: String) -> String {
    let n = seen.entry(name.clone()).or_insert(0);
    *n += 1;
    if *n == 1 {
        name
    } else {
        format!("{name} #{n}")
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && super::find_bytes(&d[..d.len().min(16 << 10)], CLASS).is_some()
}

/// The campaign's property list, and the one around it.
fn campaign(d: &[u8]) -> Option<(Props, Props)> {
    let start = super::find_bytes(&d[..d.len().min(16 << 10)], CLASS)? + CLASS.len() + 1;
    let (top, _) = props(d, start)?;
    let game = archive(d, &top, "GameInstanceSaveGameWrapper")?;
    let strategy = props(d, get(&game, "StrategyData")?.at)?.0;
    Some((game, strategy))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Star Wars: Zero Company save".into());
    }
    let (game, strategy) = campaign(d).ok_or("the campaign could not be found in this save")?;
    let mut b = Builder::new(d);
    if let Some(turn) = int(d, &strategy, "StrategyTurn") {
        b.info(&["Campaign", "Cycle"], turn);
    }
    if let Some(level) = int(d, &strategy, "RosterLevel") {
        b.info(&["Campaign", "Roster level"], level);
    }
    items(d, &strategy, &mut b);
    facts(d, &strategy, &mut b);
    let names = operators(d, &game);
    focus(d, &strategy, &names, &mut b);
    bonds(d, &strategy, &names, &mut b);
    zones(d, &strategy, &mut b);
    if b.is_empty() {
        return Err("no campaign values were found in this save".into());
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tr("Close the game first. Gear an operator is wearing is left out of the lists.")))
}

/// Credits and the like, and the gear nobody is wearing. Each piece of gear is a record of its
/// own that counts 1, or 0 once it is used or sold.
fn items(d: &[u8], strategy: &[Prop], b: &mut Builder) {
    let Some((n, mut at)) = get(strategy, "InventoryItemData").and_then(|p| elements(d, p)) else { return };
    let mut seen = Default::default();
    for _ in 0..n {
        // The key is the item's id, a list of its own.
        let Some((item, end)) = props(d, at).and_then(|(_, next)| props(d, next)) else { return };
        at = end;
        let (Some(asset), Some(count)) = (text_of(d, &item, "ItemAsset"), int_at(&item, "ItemCount")) else { continue };
        let id = asset.rsplit('.').next().unwrap_or_default();
        match id {
            "Resource_Credits" => b.ranged(&["Campaign", "Credits"], count, Kind::I32, 0, 9_999_999),
            "Resource_Intelligence" => b.ranged(&["Campaign", "Intel"], count, Kind::I32, 0, 500),
            "Resource_UpgradeFacilityResource" => b.ranged(&["Campaign", "Facility upgrade resource"], count, Kind::I32, 0, 9_999),
            _ => {
                let list = if asset.contains("/UtilityItems/") {
                    "Utility items"
                } else if asset.contains("/Modifications/") {
                    "Weapon modifications"
                } else {
                    continue;
                };
                let worn = get(&item, "EquippedCharacterIDs").and_then(|p| elements(d, p)).is_some_and(|(n, _)| n > 0);
                if worn || !matches!(int(d, &item, "ItemCount"), Some(0 | 1)) {
                    continue;
                }
                let name = numbered(&mut seen, item_name(&asset));
                b.ranged(&[list, &name], count, Kind::I32, 0, 1)
            }
        };
    }
}

/// Numbers the campaign keeps by tag.
fn facts(d: &[u8], strategy: &[Prop], b: &mut Builder) {
    let Some(p) = get(strategy, "LiteralFactValues") else { return };
    let Some((n, mut at)) = elements(d, p) else { return };
    let mut found = vec![];
    for _ in 0..n {
        let Some((key, end)) = props(d, at) else { return };
        at = end + 4;
        if let Some(tag) = text_of(d, &key, "TagName") {
            found.push((tag, end));
        }
    }
    // Four bytes a value only if the list ends where the map does.
    if at != p.end {
        return;
    }
    for (tag, value) in found {
        let (name, lo, hi) = match tag.as_str() {
            "Facts.Values.MaximumRosterCount" => ("Roster capacity", 1, 100),
            "Facts.Values.CurrentFieldTaskPerTurn" => ("Field tasks left this cycle", 0, 20),
            "Facts.Values.MaximumFieldTaskPerTurn" => ("Field tasks per cycle", 0, 20),
            "Facts.Values.ShopRefreshBaseCost" => ("Black Market refresh cost", 0, 100_000),
            _ => continue,
        };
        b.ranged(&["Campaign", name], value, Kind::F32Int, lo, hi);
    }
}

/// Every operator's id and name.
fn operators(d: &[u8], game: &[Prop]) -> Vec<(Guid, String)> {
    let read = || {
        let all = archive(d, game, "CharacterDataWrapper")?;
        let ids = guids(d, &all, "CharacterGuids");
        let (n, mut at) = elements(d, get(&all, "ObjectWrappers")?)?;
        let mut out = vec![];
        let mut seen = Default::default();
        for id in ids.into_iter().take(n) {
            let (wrap, end) = props(d, at)?;
            at = end;
            let Some(record) = get(&wrap, "ArchiveBytes") else { continue };
            let Some(data) = archive(d, &wrap, "ArchiveBytes").and_then(|p| Some(props(d, get(&p, "CharacterData")?.at)?.0)) else { continue };
            let class = text_of(d, &data, "CharacterClassName").unwrap_or_default();
            if class.starts_with("Char_Hero_") {
                out.push((id, numbered(&mut seen, operator_name(d, &class, record))));
            }
        }
        Some(out)
    };
    read().unwrap_or_default()
}

/// Focus points: the unspent ones can be changed, and the total earned moves with them.
fn focus(d: &[u8], strategy: &[Prop], names: &[(Guid, String)], b: &mut Builder) {
    let Some((n, mut at)) = get(strategy, "CharacterFocusData").and_then(|p| elements(d, p)) else { return };
    let dead = guids(d, strategy, "DeadCharacters");
    for _ in 0..n {
        let (Some(id), Some((data, end))) = (guid(d, at), props(d, at + 16)) else { return };
        at = end;
        let Some((_, name)) = names.iter().find(|(g, _)| *g == id && !dead.contains(g)) else { continue };
        let (Some(free), Some(total)) = (int(d, &data, "AvailableFocusPoints"), int(d, &data, "TotalFocusPoints")) else { continue };
        let (Some(free_at), Some(total_at)) = (int_at(&data, "AvailableFocusPoints"), int_at(&data, "TotalFocusPoints")) else { continue };
        if !(0..=500).contains(&free) || !(free..=5000).contains(&total) {
            continue;
        }
        let path = ["Operators", name.as_str(), "Unspent focus points"];
        b.ranged(&path, free_at, Kind::I32, 0, 500);
        b.mirror_less(&path, total_at, i64::from(free - total));
        b.info(&["Operators", name, "Focus points spent"], total - free);
    }
}

fn bonds(d: &[u8], strategy: &[Prop], names: &[(Guid, String)], b: &mut Builder) {
    let Some((n, mut at)) = get(strategy, "Bonds").and_then(|p| elements(d, p)) else { return };
    let dead = guids(d, strategy, "DeadCharacters");
    for _ in 0..n {
        let Some((bond, end)) = props(d, at) else { return };
        at = end;
        let who = |key: &str| {
            let id = guid(d, get(&bond, key)?.at)?;
            names.iter().find(|(g, _)| *g == id && !dead.contains(g)).map(|(_, n)| n.as_str())
        };
        let (Some(x), Some(y)) = (who("BondCharacterAID"), who("BondCharacterBID")) else { continue };
        let pair = format!("{x} & {y}");
        if let Some(at) = int_at(&bond, "BondLevel") {
            b.ranged(&["Bonds", &pair, "Level"], at, Kind::I32, -4, 4);
        }
        if let Some(at) = int_at(&bond, "BondProgress") {
            b.ranged(&["Bonds", &pair, "Progress"], at, Kind::I32, 0, 1000);
        }
        if let Some(at) = int_at(&bond, "AvailableCrossTrainings") {
            b.ranged(&["Bonds", &pair, "Cross-trainings available"], at, Kind::I32, 0, 1000);
        }
    }
}

fn zones(d: &[u8], strategy: &[Prop], b: &mut Builder) {
    let Some((n, mut at)) = get(strategy, "AvailableRegions").and_then(|p| elements(d, p)) else { return };
    for _ in 0..n {
        let Some((key, next)) = props(d, at) else { return };
        let Some((zone, end)) = props(d, next) else { return };
        at = end;
        let tag = text_of(d, &key, "TagName").unwrap_or_default();
        let id = tag.rsplit('.').next().unwrap_or_default();
        let Some((_, name)) = ZONES.iter().find(|(k, _)| k.eq_ignore_ascii_case(id)) else { continue };
        if let Some(at) = int_at(&zone, "Influence") {
            b.ranged(&["Zone influence", name], at, Kind::I32, 0, 1000);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn put_text(out: &mut Vec<u8>, s: &str) {
        out.extend((s.len() as u32 + 1).to_le_bytes());
        out.extend(s.as_bytes());
        out.push(0);
    }

    /// A property: its name, its type (without inner types), its value.
    fn prop(name: &str, ty: &str, value: &[u8]) -> Vec<u8> {
        let mut out = vec![];
        put_text(&mut out, name);
        put_text(&mut out, ty);
        out.extend([0; 4]);
        out.extend((value.len() as u32).to_le_bytes());
        out.push(0);
        out.extend(value);
        out
    }

    fn list(parts: &[Vec<u8>]) -> Vec<u8> {
        let mut out = parts.concat();
        put_text(&mut out, "None");
        out
    }

    fn text_value(s: &str) -> Vec<u8> {
        let mut out = vec![];
        put_text(&mut out, s);
        out
    }

    fn int_prop(name: &str, n: i32) -> Vec<u8> {
        prop(name, "IntProperty", &n.to_le_bytes())
    }

    fn array(items: &[Vec<u8>]) -> Vec<u8> {
        [(items.len() as u32).to_le_bytes().to_vec(), items.concat()].concat()
    }

    fn map(items: &[Vec<u8>]) -> Vec<u8> {
        [vec![0; 4], array(items)].concat()
    }

    fn packed(name: &str, inner: Vec<u8>) -> Vec<u8> {
        let bytes = [((inner.len() + 5) as u32).to_le_bytes().to_vec(), vec![0], inner, vec![0; 4]].concat();
        prop(name, "ArrayProperty", &bytes)
    }

    fn item(asset: &str, count: i32, worn: bool) -> Vec<u8> {
        let who: Vec<Vec<u8>> = if worn { vec![vec![1; 16]] } else { vec![] };
        [
            list(&[int_prop("A", 7)]),
            list(&[
                prop("ItemAsset", "ObjectProperty", &text_value(asset)),
                int_prop("ItemCount", count),
                prop("EquippedCharacterIDs", "ArrayProperty", &array(&who)),
            ]),
        ]
        .concat()
    }

    fn character(class: &str, extra: &str) -> Vec<u8> {
        let data = list(&[prop("CharacterClassName", "StrProperty", &text_value(class)), prop("Note", "StrProperty", &text_value(extra))]);
        list(&[packed("ArchiveBytes", list(&[prop("CharacterData", "StructProperty", &data)]))])
    }

    fn synthetic() -> Vec<u8> {
        let strategy = list(&[
            int_prop("StrategyTurn", 12),
            prop(
                "InventoryItemData",
                "MapProperty",
                &map(&[
                    item("/Game/Items/Resources/Resource_Credits.Resource_Credits", 1500, false),
                    item("/Game/Items/UtilityItems/UtilityItem_Medkit_T1.UtilityItem_Medkit_T1", 0, false),
                    item("/Game/Items/UtilityItems/UtilityItem_Medkit_T1.UtilityItem_Medkit_T1", 1, false),
                    item("/Game/Items/Modifications/Modification_Scope_LongRange_T2.Modification_Scope_LongRange_T2", 1, true),
                ]),
            ),
            prop(
                "LiteralFactValues",
                "MapProperty",
                &map(&[[list(&[prop("TagName", "NameProperty", &text_value("Facts.Values.MaximumRosterCount"))]), 8f32.to_le_bytes().to_vec()].concat()]),
            ),
            prop(
                "CharacterFocusData",
                "MapProperty",
                &map(&[[vec![1; 16], list(&[int_prop("TotalFocusPoints", 30), int_prop("AvailableFocusPoints", 5)])].concat()]),
            ),
            prop(
                "Bonds",
                "ArrayProperty",
                &array(&[list(&[
                    prop("BondCharacterAID", "StructProperty", &[1; 16]),
                    prop("BondCharacterBID", "StructProperty", &[2; 16]),
                    int_prop("BondLevel", -2),
                    int_prop("BondProgress", 40),
                ])]),
            ),
        ]);
        let characters = list(&[
            prop("CharacterGuids", "ArrayProperty", &array(&[vec![1; 16], vec![2; 16]])),
            prop("ObjectWrappers", "ArrayProperty", &array(&[character("Char_Hero_TelRea_Jedi_C", ""), character("Char_Hero_Humanoid_C", "Name_First_Ana Name_Last_DeVoe")])),
        ]);
        let game = list(&[prop("StrategyData", "StructProperty", &strategy), prop("CharacterDataWrapper", "StructProperty", &list(&[packed("ArchiveBytes", characters)]))]);
        let mut d = b"GVAS\x03\0\0\0".to_vec();
        d.extend([0; 30]);
        put_text(&mut d, "/Script/Bruno.BrunoSaveGame");
        d.push(0);
        d.extend(list(&[prop("GameInstanceSaveGameWrapper", "StructProperty", &list(&[packed("ArchiveBytes", game)]))]));
        d
    }

    #[test]
    fn campaign_values_read_and_write_in_place() {
        let d = synthetic();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        let v = |t: &TreeDoc, p: &str| t.view.pointer(p).cloned().unwrap_or(Value::Null);
        assert_eq!(v(&t, "/Campaign/Cycle"), 12);
        assert_eq!(v(&t, "/Campaign/Credits"), 1500);
        assert_eq!(v(&t, "/Campaign/Roster capacity"), 8);
        assert_eq!(v(&t, "/Utility items/Medkit (tier 1)"), 0);
        assert_eq!(v(&t, "/Utility items/Medkit (tier 1) #2"), 1);
        assert_eq!(v(&t, "/Weapon modifications"), Value::Null, "worn gear is left out");
        assert_eq!(v(&t, "/Bonds/Tel-Rea & Ana De Voe/Level"), -2);
        assert!(t.set("/Bonds/Tel-Rea & Ana De Voe/Level", Value::from(5)).is_err());
        t.set("/Campaign/Credits", Value::from(99_999)).unwrap();
        t.set("/Operators/Tel-Rea/Unspent focus points", Value::from(45)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let again = parse(&out).unwrap();
        assert_eq!(v(&again, "/Campaign/Credits"), 99_999);
        assert_eq!(v(&again, "/Operators/Tel-Rea/Unspent focus points"), 45);
        assert_eq!(v(&again, "/Operators/Tel-Rea/Focus points spent"), 25, "the total follows the unspent points");
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = synthetic();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
            let mut x = d.clone();
            x[n] ^= 0xFF;
            let _ = parse(&x);
        }
    }

    #[test]
    fn the_campaign_entry_of_the_archive_opens() {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in [("SaveGameMetaData.json", b"{}".to_vec()), ("SaveGameTrackedClasses", vec![0; 9]), (ENTRY, synthetic())] {
            zip.start_file(name, opts).unwrap();
            zip.write_all(&body).unwrap();
        }
        let file = zip.finish().unwrap().into_inner();
        let doc = crate::formats::decode(&file);
        let crate::formats::Content::Tree(t) = doc.content else { panic!("not opened as a tree") };
        assert_eq!(t.kind_name, KIND);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
