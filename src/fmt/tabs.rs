//! Totally Accurate Battle Simulator `tabssave.tabsprogress`: a .NET BinaryFormatter file whose
//! list of texts names the secret and legacy units that are unlocked.
//!
//! The names of the list are as in TABS_AP_Plugin (duckboycool, MIT).

use super::nrbf::{self, New};
use crate::i18n::tx;
use crate::tree::{child, Additions, TreeDoc};
use serde_json::{Map, Value};
use std::sync::Arc;

const KIND: &str = ".NET BinaryFormatter (TABSSave)";
const LIST: &str = "m_UnlockedSecrets";
/// Where the tree lists the units.
pub const VIEW: &str = "Units";

const GROUPS: [(&str, &[(&str, &str)]); 2] = [
    (tx("Secret units"), &[
        ("SECRET_BALLOONER", "Ballooner"),
        ("SECRET_BOMBONASTICK", "Bomb on a Stick"),
        ("SECRET_FAN", "Fan Bearer"),
        ("SECRET_RAPTOR", "Raptor"),
        ("SECRET_TEACHER2", "Teacher"),
        ("SECRET_JESTER", "Jester"),
        ("SECRET_BALLANDCHAIN", "Ball 'n' Chain"),
        ("SECRET_CHUKONU", "Chu-Ko-Nu"),
        ("SECRET_EXECUTIONER2", "Executioner"),
        ("SECRET_SHOUTER", "Shouter"),
        ("SECRET_TAEKWONDO", "Taekwondo"),
        ("SECRET_RAPTORRIDER", "Raptor Rider"),
        ("SECRET_CHEER2", "Cheerleader"),
        ("SECRET_CUPID", "Cupid"),
        ("SECRET_SPINNER", "Mace Spinner"),
        ("SECRET_CLAMS", "CLAMS"),
        ("SECRET_PRESENT", "Present Elf"),
        ("SECRET_ICEMAGE", "Ice Mage"),
        ("SECRET_WHIP", "Infernal Whip"),
        ("SAFE_THROWER", "Bank Robbers"),
        ("SECRET_WITCH", "Witch"),
        ("SECRET_BANSHEE", "Banshee"),
        ("SECRET_NECROMANCER", "Necromancer"),
        ("SECRET_SOLARARCHITECT", "Solar Architect"),
        ("SECRET_WHEELBARROWDRAGON", "Wheelbarrow Dragon"),
        ("SECRET_BOMBCANNON", "Bomb Cannon"),
        ("SECRET_SKELETONGIANT", "Skeleton Giant"),
        ("SECRET_CAVALRY", "Cavalry"),
        ("SECRET_VLAD", "Vlad"),
        ("SECRET_GATLINGGUN", "Gatling Gun"),
        ("SECRET_BLACKBEARD", "Blackbeard"),
        ("SECRET_SAMURAI GIANT", "Samurai Giant"),
        ("SECRET_ULLR", "Ullr"),
        ("SECRET_REDJADE", "Lady Red Jade"),
        ("SECRET_SENSEI", "Sensei"),
        ("SECRET_SHOGUN", "Shogun"),
        ("SECRET_TREEGIANT", "Tree Giant"),
        ("SECRET_ARTEMIS", "Artemis"),
        ("SECRET_ICEGIANT", "Ice Giant"),
    ]),
    (tx("Legacy units"), &[
        ("SECRET_BANNER", "Banner Bearer"),
        ("SECRET_POACHER", "Poacher"),
        ("SECRET_BLOWDART", "Blowdarter"),
        ("SECRET_PIKE", "Piker"),
        ("SECRET_BARRELROLLER", "Barrel Roller"),
        ("SECRET_BOXER", "Boxer"),
        ("SECRET_FLAG", "Flag Bearer"),
        ("SECRET_PHARAOH", "Pharaoh"),
        ("SECRET_WIZARD", "Wizard"),
        ("SECRET_CHARIOT", "Chariot"),
        ("SECRET_THOR", "Thor"),
        ("SECRET_TANK", "Tank"),
        ("SECRET_SUPERBOXER", "Super Boxer"),
        ("SECRET_DARKPEASANT", "Dark Peasant"),
        ("SECRET_SUPERPEASANT", "Super Peasant"),
    ]),
];

/// The units still locked, by their place among the additions.
#[derive(Debug)]
struct Locked(Vec<&'static str>);

/// Lists the units, the unlocked ones ticked, when the file is a game's progress.
pub fn offer(mut t: TreeDoc) -> TreeDoc {
    if t.kind_name != KIND {
        return t;
    }
    // A list without any entry isn't described well enough to add to.
    let Some(have) = t.view.get(LIST).and_then(Value::as_array).filter(|h| !h.is_empty()) else { return t };
    let (mut top, mut pointers, mut locked) = (Map::new(), vec![], vec![]);
    for (group, units) in GROUPS {
        let mut m = Map::new();
        for &(id, name) in units {
            let open = have.iter().any(|v| v == id);
            m.insert(name.into(), open.into());
            if !open {
                pointers.push(child(&child(&child("", VIEW), group), name));
                locked.push(id);
            }
        }
        top.insert(group.into(), Value::Object(m));
    }
    t.offer(Map::from_iter([(VIEW.to_string(), Value::Object(top))]), pointers, Arc::new(Locked(locked)));
    t
}

impl Locked {
    fn chosen(&self, changes: &[(usize, Value)]) -> Vec<String> {
        changes.iter().filter(|c| c.1 == true).filter_map(|c| Some(self.0.get(c.0)?.to_string())).collect()
    }
}

impl Additions for Locked {
    fn check(&self, _: usize, v: &Value) -> Result<(), String> {
        v.as_bool().map(|_| ()).ok_or_else(|| "must be on/off".into())
    }

    fn write(&self, file: Vec<u8>, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        nrbf::append(&file, &[(LIST, self.chosen(changes).into_iter().map(New::Text).collect())])
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> bool {
        let (mut want, mut got) = (view.clone(), other.clone());
        for v in [&mut want, &mut got] {
            v.as_object_mut().map(|m| m.remove(VIEW));
        }
        let Some(list) = want.get_mut(LIST).and_then(Value::as_array_mut) else { return false };
        list.extend(self.chosen(changes).into_iter().map(Value::from));
        want == got
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(s: &str) -> Vec<u8> {
        [&[s.len() as u8][..], s.as_bytes()].concat()
    }

    /// A made-up file with one unit and `free` empty places behind it.
    fn save(free: u8) -> Vec<u8> {
        let mut d = vec![0];
        d.extend([1i32, -1, 1, 0].map(i32::to_le_bytes).concat());
        d.extend([&[12][..], &2i32.to_le_bytes(), &text("Assembly-CSharp")].concat());
        // The root: one member of a system class type.
        d.extend([&[5][..], &1i32.to_le_bytes(), &text("Landfall.TABS.Save.TABSSave"), &1i32.to_le_bytes(), &text(LIST), &[3], &text("System.Collections.Generic.List`1[[System.String]]"), &2i32.to_le_bytes(), &[9], &3i32.to_le_bytes()].concat());
        d.extend([&[4][..], &3i32.to_le_bytes(), &text("System.Collections.Generic.List`1[[System.String]]"), &3i32.to_le_bytes(), &text("_items"), &text("_size"), &text("_version"), &[6, 0, 0, 8, 8, 9], &4i32.to_le_bytes(), &1i32.to_le_bytes(), &1i32.to_le_bytes()].concat());
        d.extend([&[17][..], &4i32.to_le_bytes(), &(1 + i32::from(free)).to_le_bytes(), &[6], &5i32.to_le_bytes(), &text("SECRET_VLAD")].concat());
        match free {
            0 => {}
            1 => d.push(10),
            n => d.extend([13, n]),
        }
        d.push(11);
        d
    }

    #[test]
    fn units_are_unlocked() {
        for free in [0, 1, 2, 3] {
            let d = save(free);
            let mut t = offer(nrbf::parse(&d).unwrap());
            assert_eq!(t.to_bytes().unwrap(), d);
            assert_eq!(t.view[VIEW]["Secret units"]["Vlad"], true);
            t.set("/Units/Secret units/Ullr", json!(true)).unwrap();
            t.set("/Units/Legacy units/Tank", json!(true)).unwrap();
            let back = offer(nrbf::parse(&t.to_bytes().unwrap()).unwrap());
            assert_eq!(back.view[LIST], json!(["SECRET_VLAD", "SECRET_ULLR", "SECRET_TANK"]));
            assert_eq!(back.view[VIEW], t.view[VIEW]);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("tabssave.tabsprogress", &save(1), 200);
    }
}
