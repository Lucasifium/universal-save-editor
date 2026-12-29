//! Made-up saves of the games that pack their values into byte arrays.

use crate::fmt::gvas::{fstring_bytes as fs, parse};
use serde_json::json;

fn prop(name: &str, ty: &str, tag: &[u8], value: &[u8]) -> Vec<u8> {
    [&fs(name)[..], &fs(ty), &(value.len() as i32).to_le_bytes(), &[0; 4], tag, &[0], value].concat()
}

fn bytes(name: &str, body: &[u8]) -> Vec<u8> {
    prop(name, "ArrayProperty", &fs("ByteProperty"), &[&(body.len() as i32).to_le_bytes()[..], body].concat())
}

fn number(name: &str, v: f32) -> Vec<u8> {
    prop(name, "FloatProperty", &[], &v.to_le_bytes())
}

/// A structure of property lists.
fn group(name: &str, body: Vec<u8>) -> Vec<u8> {
    prop(name, "StructProperty", &[&fs("Group")[..], &[0; 16]].concat(), &[body, fs("None")].concat())
}

/// A map from names to property lists.
fn map(name: &str, of: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let entries: Vec<u8> = of.iter().flat_map(|(k, v)| [&fs(k)[..], v, &fs("None")].concat()).collect();
    let types = [fs("StrProperty"), fs("StructProperty")].concat();
    prop(name, "MapProperty", &types, &[&0i32.to_le_bytes()[..], &(of.len() as i32).to_le_bytes(), &entries].concat())
}

pub(super) fn file(class: &str, body: &[Vec<u8>]) -> Vec<u8> {
    let mut d = b"GVAS".to_vec();
    d.extend(2i32.to_le_bytes());
    d.extend(522i32.to_le_bytes());
    d.extend([4, 0, 27, 0, 0, 0, 0, 0, 0, 0]);
    d.extend(fs("++UE4+Release-4.27"));
    d.extend([3i32, 0].map(i32::to_le_bytes).concat());
    d.extend(fs(class));
    d.extend(body.concat());
    d.extend(fs("None"));
    d.extend([0; 4]);
    d
}

fn crash() -> Vec<u8> {
    let int = |n: i32| bytes("CategoryValue", &n.to_le_bytes());
    let text = |s: &str| bytes("CategoryValue", &fs(s));
    let owner = |keys: &[(&str, Vec<u8>)]| map("CategoryToValueMap", keys);
    let unlocks = [
        ("1-1", owner(&[
            ("bCompleted", int(1)),
            ("ELavaGemType::AllCrates", int(1)),
            ("ELavaGemType::HiddenGem", int(0)),
            ("ELavaGemType::HiddenGem_Bizarro", int(0)),
            ("ELavaGemType::ColorGem", int(0)),
            ("Totals", bytes("CategoryValue", &[1i32, 0].map(i32::to_le_bytes).concat())),
            ("TimeTrialRelic", int(1)),
        ])),
    ];
    let player = [("1-1", owner(&[("DeathCount", int(4))])), ("Lives", owner(&[("Lives", text("9"))])), ("X", owner(&[("CollectedWumpa", int(12))]))];
    let settings = [("SKIN", owner(&[("crash-pirate", text("Locked")), ("selectedCrashSkin", text("crash-normal"))]))];
    let groups = [
        ("Unlocks", map("OwnerToSaveCategories", &unlocks)),
        ("Player", map("OwnerToSaveCategories", &player)),
        ("Settings", map("OwnerToSaveCategories", &settings)),
    ];
    file("/Script/Lava.TfbSaveGame", &[map("SaveGroupNameToSaveGroup", &groups)])
}

#[test]
fn crash_levels_lives_and_skins() {
    let d = crash();
    let mut t = parse(&d).unwrap();
    assert_eq!(t.to_bytes().unwrap(), d);
    assert_eq!(t.view["Player"], json!({"Lives": "9", "Wumpa": 12}));
    assert_eq!(t.view["Skins"], json!({"Crash: Pirate": "Locked"}));
    assert_eq!(t.view["Levels"]["1-1"]["DeathCount"], 4);
    assert!(!t.editable.contains_key("/Levels/1-1/DeathCount"));
    for (at, v) in [("/Player/Lives", json!("100")), ("/Player/Lives", json!("x")), ("/Player/Lives", json!("")), ("/Player/Wumpa", json!(100)), ("/Skins/Crash: Pirate", json!("yes")), ("/Levels/1-1/TimeTrialRelic", json!(4))] {
        assert!(t.set(at, v).is_err(), "{at}");
    }
    t.set("/Player/Lives", json!("99")).unwrap();
    t.set("/Skins/Crash: Pirate", json!("UNLOCKED")).unwrap();
    t.set("/Levels/1-1/HiddenGem", json!(true)).unwrap();
    // The colored gems aren't counted.
    t.set("/Levels/1-1/ColorGem", json!(true)).unwrap();
    assert_eq!(t.view["Levels"]["1-1"]["Totals"], json!([2, 0]));
    t.set("/Levels/1-1/HiddenGem_Bizarro", json!(true)).unwrap();
    assert_eq!(t.view["Levels"]["1-1"]["Totals"], json!([2, 1]));
    assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view, t.view);
}

fn dawn() -> Vec<u8> {
    let mut d = vec![];
    for who in 0..10u8 {
        for (i, id) in [8u8, 0, 7, 5, 1, 4, 9, 6, 3, 2, 0, 1, 2, 3, 4, 5].into_iter().enumerate() {
            let v = if i < 10 { f32::from(who * 10 + id) } else { 50.0 + f32::from(id) };
            d.push(id);
            d.extend(v.to_le_bytes().repeat(2));
        }
    }
    let found = prop("bValue", "BoolProperty", &[0], &[]);
    file("/Script/Bates.BatesSaveGame", &[group("GameSaveData", bytes("CharacterRelationshipData", &d)), group("Clue", found)])
}

#[test]
fn until_dawn_traits_and_feelings() {
    let d = dawn();
    let mut t = parse(&d).unwrap();
    assert_eq!(t.to_bytes().unwrap(), d);
    let at = "/GameSaveData/CharacterRelationshipData";
    assert_eq!(t.view.pointer(&format!("{at}/Traits/Character 9/Trait 6")), Some(&json!(55.0)));
    assert_eq!(t.view.pointer(&format!("{at}/Relationships/Character 4/Character 5")), Some(&json!(34.0)));
    assert!(t.view.pointer(&format!("{at}/Relationships/Character 4/Character 4")).is_none());
    assert!(!t.editable.iter().any(|(p, _)| p.starts_with(at)));
    t.set("/Clue/bValue", json!(true)).unwrap();
    assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view, t.view);
}

fn outcast() -> Vec<u8> {
    let item = |class: &str, n: i32, values: &[(&str, f32)]| {
        let mut b = [&fs(class)[..], &n.to_le_bytes(), &(values.len() as i32).to_le_bytes()].concat();
        values.iter().for_each(|v| b.extend(fs(v.0)));
        b.extend((values.len() as i32).to_le_bytes());
        values.iter().for_each(|v| b.extend(v.1.to_le_bytes()));
        b
    };
    let map_of = |name: &str, value: &str, entries: &[u8], n: i32| {
        let types = [fs("StrProperty"), fs(value)].concat();
        prop(name, "MapProperty", &types, &[&0i32.to_le_bytes()[..], &n.to_le_bytes(), entries].concat())
    };
    let end = [&fs("None")[..], &[0; 4]].concat();
    let limits = [&fs("Green helidium")[..], &2i32.to_le_bytes()].concat();
    let bag = [
        map_of("CustomLimitsLevels", "IntProperty", &limits, 1),
        end.clone(),
        6i32.to_le_bytes().to_vec(),
        item("/Game/A/Fillable_Zorkin.Fillable_Zorkin_C", 700, &[]),
        item("/Game/A/Helidium_Green.Helidium_Green_C", 150, &[]),
        item("/Game/A/Quest_Thing.Quest_Thing_C", 1, &[]),
        item("/Game/A/Fillable_Zorkin.Fillable_Zorkin_C", 5, &[]),
        item("/Game/A/Helidium_Green.Helidium_Green_C", 7, &[]),
        item("/Game/A/Module_ConcusiveShotBis_S.Module_ConcusiveShotBis_S_C", 1, &[("level", 1.0), ("Hovered", 1.0)]),
    ];
    let skills = [fs("/Game/U/CU_Parry.CU_Parry_C"), vec![0], fs("/Game/U/CU_Jetpack.CU_Jetpack_C"), vec![1]].concat();
    let health = [number("MaxLifeAmount", 130.0), number("LastLifeAmount", 90.0), end.clone(), fs("/Game/W/Gun.Gun_C")];
    let records = [bag.concat(), [map_of("UpgradesSave", "BoolProperty", &skills, 2), end.clone()].concat(), health.concat(), [&end[..], &[0; 4]].concat()];
    let list: Vec<u8> = records.iter().flat_map(|r| [prop("Class", "StrProperty", &[], &fs("/Script/O2.MainCharacterSaveData")), bytes("DataSerialize", r), fs("None")].concat()).collect();
    let head = [&fs("ObjectsRecord")[..], &fs("StructProperty"), &(list.len() as i32).to_le_bytes(), &[0; 4], &fs("ObjectRecord"), &[0; 17]].concat();
    let body = [&(records.len() as i32).to_le_bytes()[..], &head, &list].concat();
    file("/Script/O2.SaveSlot", &[prop("ObjectsRecord", "ArrayProperty", &fs("StructProperty"), &body)])
}

#[test]
fn outcast_bag_modules_and_skills() {
    let d = outcast();
    let mut t = parse(&d).unwrap();
    assert_eq!(t.to_bytes().unwrap(), d);
    assert_eq!(t.view["Supplies"], json!({"Zorkins": 700, "Green helidium": 150}));
    assert_eq!(t.view["Modules"], json!({"Concussive shot 2": {"Level": 1.0}}));
    assert_eq!(t.view["Skills"], json!({"Parry": false}));
    let items = "/ObjectsRecord/0/DataSerialize/Items";
    for at in ["/Supplies/Zorkins".to_string(), format!("{items}/2/Count"), format!("{items}/3/Count"), format!("{items}/5/Count")] {
        assert!(!t.editable.contains_key(&at), "{at}");
    }
    assert!(t.set(&format!("{items}/4/Count"), json!(401)).is_err());
    t.set(&format!("{items}/4/Count"), json!(400)).unwrap();
    for (at, v) in [("/Supplies/Green helidium", json!(401)), ("/Modules/Concussive shot 2/Level", json!(3.0)), ("/Modules/Concussive shot 2/Level", json!(1.5)), ("/Health/LastLifeAmount", json!(131.0))] {
        assert!(t.set(at, v).is_err(), "{at}");
    }
    t.set("/Supplies/Green helidium", json!(400)).unwrap();
    t.set("/Modules/Concussive shot 2/Level", json!(2.0)).unwrap();
    t.set("/Skills/Parry", json!(true)).unwrap();
    t.set("/Health/LastLifeAmount", json!(130.0)).unwrap();
    assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view, t.view);
}

#[test]
fn damaged_packed_values_never_panic() {
    for d in [crash(), dawn(), outcast()] {
        for i in 0..d.len() {
            let mut b = d.clone();
            b[i] ^= 0xFF;
            let _ = parse(&b);
            let _ = parse(&d[..i]);
        }
    }
}

#[test]
fn runs_of_edits_hold() {
    for (name, d) in [("PlayerSaveSlot0Save.sav", crash()), ("SaveGame0.sav", dawn()), ("Slot.sav", outcast())] {
        crate::edit_fuzz::edits_hold(name, &d, 100);
    }
}
