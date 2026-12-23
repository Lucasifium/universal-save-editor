//! The Fall: Last Days of Gaia: a zip archive of XML files. `act_mission` is the area the party is
//! in, with everybody in it; a member of the party is somebody who has skill points to spend. Each
//! value stands behind its name. What a person carries follows, an entry for every item.

use super::text_values::TextValues;
use crate::tree::TreeDoc;
use memchr::memmem;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

/// The archive's file with the party, and what else is always in there.
pub const ENTRY: &str = "act_mission";
pub const BESIDE: [&str; 2] = ["info", "preview.png"];

const ATTRIBUTES: [(&str, &str); 6] =
    [("Strength", "strength"), ("Constitution", "constitution"), ("Agility", "agility"), ("Dexterity", "dexterity"), ("Intelligence", "intelligence"), ("Charisma", "charisma")];
#[rustfmt::skip]
const SKILLS: [(&str, &str); 14] = [
    ("Light weapons", "light_weapons"), ("Heavy weapons", "heavy_weapons"), ("Sniper weapons", "sniper_weapons"),
    ("Throwing", "throw_weapons"), ("Close combat", "close_combat"), ("Explosives", "explosives"),
    ("Sneaking", "sneak"), ("Lock picking", "lock_pick"), ("Pickpocketing", "pick_pocket"), ("Speech", "speech"),
    ("Technology", "technic"), ("Medicine", "medicine"), ("Survival", "survival"), ("Driving", "driving"),
];

/// Where the value called `name` stands, inside `part`.
fn value(d: &[u8], part: &Range<usize>, name: &str) -> Option<Range<usize>> {
    let here = d.get(part.clone())?;
    let key = format!("<Key type=\"STRING\">{name}</Key>");
    let from = memmem::find(here, key.as_bytes())? + key.len();
    let tag = b"<value type=\"";
    let near = &here[from..here.len().min(from + 200)];
    let at = from + memmem::find(near, tag)? + tag.len();
    let start = at + memchr::memchr(b'>', &here[at..])? + 1;
    let end = start + memchr::memchr(b'<', &here[start..])?;
    Some(part.start + start..part.start + end)
}

fn text(d: &[u8], part: &Range<usize>, name: &str) -> Option<String> {
    Some(String::from_utf8_lossy(&d[value(d, part, name)?]).trim().to_string()).filter(|s| !s.is_empty())
}

fn whole(d: &[u8], at: &Option<Range<usize>>) -> Option<i64> {
    std::str::from_utf8(&d[at.clone()?]).ok()?.trim().parse().ok()
}

/// The party: for each member, where their own values and what they carry stand.
fn party(d: &[u8]) -> Vec<(Range<usize>, Vec<Range<usize>>)> {
    let mut all = vec![];
    let mut from = 0;
    while let Some(at) = memmem::find(&d[from..], b"<Key type=\"STRING\">skill_points_left</Key>").map(|i| from + i) {
        let start = from + memmem::rfind(&d[from..at], b"<Object>").unwrap_or(0);
        let end = memmem::find(&d[at..], b"</Object>").map_or(d.len(), |i| at + i);
        let bag = memmem::find(&d[at..end], b"<CInventory>").map_or(end, |i| at + i);
        let items: Vec<usize> = memmem::find_iter(&d[bag..end], b"<equ_id type=\"STRING\">").map(|i| bag + i).collect();
        let items = items.iter().enumerate().map(|(i, &s)| s..items.get(i + 1).copied().unwrap_or(end)).collect();
        all.push((start..bag, items));
        from = end;
    }
    all
}

pub fn looks(d: &[u8]) -> bool {
    let head = &d[..d.len().min(200)];
    head.starts_with(b"<?xml") && memmem::find(head, b"<CY2KMission>").is_some() && memmem::find(d, b">skill_points_left</Key>").is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let party = party(d);
    if party.is_empty() {
        return Err("not a The Fall: Last Days of Gaia save".into());
    }
    // A full pack holds as many rounds as the fullest one of its kind.
    let mut packs: HashMap<String, i64> = HashMap::new();
    for item in party.iter().flat_map(|p| &p.1) {
        if let (Some(kind), Some(n)) = (text(d, item, "typeid").filter(|k| k.contains("AMMOPACK")), whole(d, &value(d, item, "act_ammo_count"))) {
            let most = packs.entry(kind).or_insert(1);
            *most = (*most).max(n);
        }
    }
    let mut t = TextValues::new(d);
    let mut names: BTreeMap<String, usize> = BTreeMap::new();
    let mut unique = |s: String| {
        let n = names.entry(s.clone()).or_insert(0);
        *n += 1;
        if *n == 1 { s } else { format!("{s} ({n})") }
    };
    for (i, (own, items)) in party.iter().enumerate() {
        let who = text(d, own, "name").unwrap_or_else(|| format!("{}", i + 1));
        let who = unique(who);
        let who = who.as_str();
        if let Some(level) = whole(d, &value(d, own, "level")) {
            t.show(&["Party", who, "Level"], level);
        }
        t.whole(&["Party", who, "Experience"], value(d, own, "experience"), 0, 9_999_999);
        t.whole(&["Party", who, "Skill points"], value(d, own, "skill_points_left"), 0, 999);
        t.whole(&["Party", who, "Attribute points"], value(d, own, "attribute_points_left"), 0, 99);
        let most = text(d, own, "maxhitpoints").and_then(|s| s.parse::<f64>().ok()).filter(|m| m.is_finite()).unwrap_or(0.0);
        t.decimal(&["Party", who, "Health"], value(d, own, "hitpoints"), 0.0, most, 16);
        for (group, list, top) in [("Attributes", &ATTRIBUTES[..], 20), ("Skills", &SKILLS[..], 100)] {
            for (name, key) in list {
                let at = value(d, own, key);
                let high = whole(d, &at).unwrap_or(0).max(top);
                t.whole(&[group, who, name], at, 1, high);
            }
        }
        for item in items {
            let (Some(kind), Some(name)) = (text(d, item, "typeid"), text(d, item, "name")) else { continue };
            if let Some(&most) = packs.get(&kind) {
                t.whole(&["Ammo", &unique(format!("{who}: {name}"))], value(d, item, "act_ammo_count"), 1, most);
            } else if value(d, item, "weapon_type").is_some() || value(d, item, "armor").is_some() {
                t.whole(&["Condition", &unique(format!("{who}: {name}"))], value(d, item, "quality"), 0, 100);
            }
        }
    }
    Ok(t.finish("The Fall: Last Days of Gaia save"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str, v: &str) -> String {
        format!("<Item>\n<Key type=\"STRING\">{name}</Key>\n<Value>\n<PyInt_Type>\n<value type=\"INTEGER\">{v}</value>\n</PyInt_Type>\n</Value>\n</Item>\n")
    }

    fn made() -> String {
        let own: String = [("name", "Player"), ("level", "3"), ("experience", "900"), ("hitpoints", "20.0000000000000000"), ("maxhitpoints", "64.0000000000000000"), ("light_weapons", "101"), ("skill_points_left", "2")]
            .iter()
            .map(|(n, v)| key(n, v))
            .collect();
        let pack = |n: &str| format!("<equ_id type=\"STRING\">A</equ_id>\n{}{}{}", key("name", "9 mm"), key("typeid", "SET_AMMOPACK_9_MM"), key("act_ammo_count", n));
        let gun = format!("<equ_id type=\"STRING\">B</equ_id>\n{}{}{}{}", key("name", "Colt"), key("typeid", "SET_COLT"), key("weapon_type", "1"), key("quality", "80"));
        let other = format!("<Object>\n{}</Object>\n", key("light_weapons", "42"));
        format!("<?xml version=\"1.0\"?>\n<root>\n<CY2KMission>\n{other}<Object>\n{own}<CInventory>\n{}{}{gun}</CInventory>\n</Object>\n{other}</CY2KMission>\n</root>\n", pack("5"), pack("30"))
    }

    #[test]
    fn the_party_and_what_it_carries_can_be_changed() {
        let s = made();
        assert!(looks(s.as_bytes()));
        let mut doc = parse(s.as_bytes()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), s.as_bytes());
        doc.set("/Party/Player/Skill points", 50.into()).unwrap();
        doc.set("/Party/Player/Health", 64.into()).unwrap();
        doc.set("/Ammo/Player: 9 mm", 30.into()).unwrap();
        doc.set("/Condition/Player: Colt", 100.into()).unwrap();
        assert!(doc.set("/Ammo/Player: 9 mm (2)", 31.into()).is_err());
        assert!(doc.set("/Skills/Player/Light weapons", 102.into()).is_err());
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        let want = s.replace("\">2</value>", "\">50</value>").replace("\">20.0", "\">64.0").replace("\">5</value>", "\">30</value>").replace("\">80</value>", "\">100</value>");
        assert_eq!(out, want);
        assert!(!looks(s.replace("skill_points_left", "x").as_bytes()));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made()", made().as_bytes(), 30);
    }
}
