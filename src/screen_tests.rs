//! The made-up saves of the readers' tests, opened the way the program does: each on its own editor, and what the buttons
//! of an editor do to one.

use crate::formats::Content;
use crate::game_ui::{detect, Game, GameCtx};
use crate::tree::TreeDoc;
use serde_json::{json, Value};

#[test]
fn deathloop_state() {
    let v: serde_json::Value = serde_json::from_str(
        r#"{"date":"x","save":{"commonState":{"TimeEssence":{"m_currency":3500},"Progression":{"m_day":32,"stressLoop":{"currentStressLevel":99}}}}}"#,
    )
    .unwrap();
    let g = detect("JSON", &v).expect("spec");
    assert_eq!(g.name(), Some("Deathloop"));
}

#[test]
fn elden_ring_items() {
    use crate::fmt::bytes::le32_or_0;
    use crate::fmt::er_inv::tests::{add, blank, quick, storage_at};
    use crate::fmt::fromsoft::tests::{put32, put_name};
    use crate::fmt::fromsoft::{parse, ER_SLOT};
    use crate::fmt::sekiro_inv;
    let mut d = vec![0u8; ER_SLOT];
    let base = 0xAFC5;
    for i in 0..8 {
        put32(&mut d, base + i * 4, 10);
    }
    put32(&mut d, base + 0x2C, 1);
    put_name(&mut d, base + 0x60, "Tarnished");
    blank(&mut d, base, 3);
    add(&mut d, base, 0, 0, 10100, 10); // Smithing Stone [1]
    add(&mut d, base, 0, 1, 2900, 5); // Golden Rune [1], in a quick slot
    quick(&mut d, base, 2900);
    add(&mut d, base, 1, 0, 8000, 2); // Stonesword Key
    add(&mut d, base, 2, 0, 10100, 400);
    let mut doc = parse(&d).unwrap();
    let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
    assert_eq!(v(&doc, "/Items/Slot 1/Item"), "Smithing Stone [1]");
    assert_eq!(v(&doc, "/Key items/Slot 1/Item"), "Stonesword Key");
    assert_eq!(v(&doc, "/Storage/Slot 1/Quantity"), 400);
    assert!(v(&doc, "/Items/Slot 3").is_null(), "only the empty slots at the end are offered");
    // Each item has its own limit, and only goes in a list the game keeps it in.
    assert!(doc.set("/Storage/Slot 1889/Item", Value::from("Rune Arc")).is_ok());
    assert!(doc.set("/Storage/Slot 1889/Quantity", Value::from(601)).is_err());
    doc.set("/Storage/Slot 1889/Quantity", Value::from(600)).unwrap();
    doc.set("/Storage/Slot 1889/Item", Value::from(sekiro_inv::EMPTY)).unwrap();
    assert!(doc.set("/Items/Slot 2625/Item", Value::from("Stonesword Key")).is_err(), "a key item");
    assert!(doc.set("/Key items/Slot 369/Item", Value::from("Smithing Stone [1]")).is_err(), "not a key item");
    // Throwing pots take up a Cracked Pot each.
    assert!(doc.set("/Items/Slot 2625/Item", Value::from("Fire Pot")).is_err(), "no Cracked Pot");
    doc.set("/Key items/Slot 369/Item", Value::from("Cracked Pot")).unwrap();
    doc.set("/Key items/Slot 369/Quantity", Value::from(3)).unwrap();
    doc.set("/Items/Slot 2625/Item", Value::from("Fire Pot")).unwrap();
    assert!(doc.set("/Items/Slot 2625/Quantity", Value::from(4)).is_err());
    for p in ["/Items/Slot 2625/Item", "/Key items/Slot 369/Item"] {
        doc.set(p, Value::from(sekiro_inv::EMPTY)).unwrap();
    }
    assert_eq!(v(&doc, "/Items/Slot 2625/Item"), sekiro_inv::EMPTY);

    assert!(doc.set("/Key items/Slot 1/Item", Value::from(sekiro_inv::EMPTY)).is_err(), "key items stay");
    assert!(doc.set("/Items/Slot 2/Item", Value::from("Smithing Stone [2]")).is_err(), "in a quick slot");
    assert!(doc.set("/Items/Slot 1/Quantity", Value::from(1000)).is_err());
    doc.set("/Items/Slot 2/Quantity", Value::from(20)).unwrap();
    doc.set("/Storage/Slot 1/Quantity", Value::from(999)).unwrap();

    // The "Max upgrade materials" button.
    let root = doc.view.clone();
    let mut cx = GameCtx { root: &root, baseline: &root, tree: Some(&doc), edits: vec![], archive: None, open_entry: None };
    crate::game_ui::give_materials(Game::EldenRing, &mut cx);
    let edits = cx.edits;
    for (p, val) in edits {
        doc.set(&p, val).unwrap();
    }
    assert_eq!(v(&doc, "/Items/Slot 1/Quantity"), 999);
    assert_eq!(v(&doc, "/Items/Slot 2625/Item"), "Smithing Stone [2]");
    assert_eq!(v(&doc, "/Items/Slot 2662/Item"), "Great Ghost Glovewort");

    let out = doc.to_bytes().unwrap();
    let back = parse(&out).unwrap();
    assert!(doc.reshaped() && doc.agrees_with(&back));
    assert_eq!(v(&back, "/Items/Slot 3/Item"), "Smithing Stone [2]", "new items follow the last one");
    assert_eq!(v(&back, "/Items/Slot 40/Item"), "Great Ghost Glovewort");
    let inv = base + 0x370;
    assert_eq!(le32_or_0(&out, inv), 2 + 38, "carried count");
    let e = inv + 4 + 2 * 12;
    assert_eq!([le32_or_0(&out, e), le32_or_0(&out, e + 4), le32_or_0(&out, e + 8)], [0xB000_0000 | 10101, 999, 100]);
    let next = inv + 4 + 0xA80 * 12 + 4 + 0x180 * 12;
    assert_eq!([le32_or_0(&out, next), le32_or_0(&out, next + 4)], [0x180 + 39, 100 + 38], "the last slot used, and the order after the last item's");
    let st = storage_at(&out, base).unwrap();
    assert_eq!(le32_or_0(&out, st), 1);
    assert_eq!(le32_or_0(&out, st + 8), 999);
}

/// A world too big for the memory budget still opens on its editor, which says why the characters aren't there.
#[test]
fn a_world_too_big_for_memory() {
    let raw = crate::fmt::gvas::tests::big_world(1, 3_000, 16, 1 << 20);
    let t = crate::memory::with_most_values(2_000, || crate::fmt::gvas::parse(&raw)).unwrap();
    assert_eq!(detect(&t.kind_name, &t.view), Some(Game::PalworldWorld));
}

/// Divinity: Original Sin 1 and 2 share an editor; a Baldur's Gate 3 summary has one too.
#[test]
fn larian_saves() {
    use crate::fmt::larian::tests::{bg3_summary, dos_save};
    for (raw, game) in [(dos_save(2), Game::Dos2), (dos_save(3), Game::Dos2), (bg3_summary(), Game::Bg3)] {
        let d = crate::formats::decode(&raw);
        let Content::Tree(t) = &d.content else { panic!("not read") };
        assert_eq!(detect(&t.kind_name, &t.view), Some(game));
    }
}

/// The "Max crafting materials" button on a made-up Java player: materials go to 64,
/// progression items stay as they are.
#[test]
fn minecraft_crafting_materials_round_trip() {
    use crate::fmt::nbt::{parse, tests::few_materials};
    let mut doc = parse(&few_materials()).unwrap();
    let view = doc.view.clone();
    let mut cx = GameCtx { root: &view, baseline: &view, tree: Some(&doc), edits: vec![], archive: None, open_entry: None };
    assert_eq!(crate::game_ui::max_crafting_materials(Game::Minecraft, &mut cx), 3);
    for (p, v) in cx.edits {
        doc.set(&p, v).unwrap().expect("editable");
    }
    let again = parse(&doc.to_bytes().unwrap()).unwrap();
    let v = |p: &str| again.view.pointer(p).cloned().unwrap();
    assert_eq!(v("/Data/Player/Inventory/0/Count"), 64);
    assert_eq!(v("/Data/Player/Inventory/1/Count"), 3);
    assert_eq!(v("/Data/Player/Inventory/2/Count"), 2);
    assert_eq!(v("/Data/Player/Inventory/3/Count"), 64, "a stack without a count gets one");
    assert_eq!(v("/Data/Player/EnderItems/0/Count"), 64);
}

#[test]
fn a_new_minecraft_player() {
    let t = crate::fmt::nbt::parse(&crate::fmt::nbt::tests::new_player()).unwrap();
    assert_eq!(detect(&t.kind_name, &t.view), Some(Game::Minecraft));
}

#[test]
fn zero_hour() {
    let t = crate::fmt::command_conquer::parse(&crate::fmt::command_conquer::tests::generals_save()).unwrap();
    assert!(detect(&t.kind_name, &t.view).is_some());
}

#[test]
fn warband() {
    use crate::formats::{decode_with, encode, Content, Options};
    let raw = crate::fmt::warband::tests::sample();
    let opts = Options::for_path(std::path::Path::new("sg00.sav"));
    let mut d = decode_with(&raw, &opts);
    assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
    let Content::Tree(t) = &mut d.content else { panic!("not a tree") };
    let screen = crate::game_ui::simple::detect(&t.kind_name, &t.view).map(crate::game_ui::simple::game_name);
    assert_eq!(screen, Some("Mount & Blade: Warband"));
    t.set("/Player/Charisma", json!(20)).unwrap();
    let out = encode(&d.layers, &d.content).unwrap();
    assert_eq!(crate::fmt::warband::parse(&out).unwrap().view.pointer("/Player/Charisma"), Some(&json!(20)));
}

#[test]
fn xenonauts() {
    use crate::formats::{decode_with, encode, Content, Options};
    let raw = crate::fmt::xenonauts::tests::sample();
    let opts = Options::for_path(std::path::Path::new("Autosave1.sav"));
    let mut d = decode_with(&raw, &opts);
    assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
    let Content::Tree(t) = &mut d.content else { panic!("not a tree") };
    let screen = crate::game_ui::simple::detect(&t.kind_name, &t.view).map(crate::game_ui::simple::game_name);
    assert_eq!(screen, Some("Xenonauts"));
    t.set("/Soldiers/0/Bravery", json!(70)).unwrap();
    let out = encode(&d.layers, &d.content).unwrap();
    let again = crate::fmt::xenonauts::parse(&out).unwrap();
    assert_eq!(again.view.pointer("/Soldiers/0/Bravery"), Some(&json!(70)));
}

#[test]
fn x4() {
    let t = crate::fmt::x4::parse(&crate::fmt::x4::tests::save()).unwrap();
    assert!(matches!(detect(&t.kind_name, &t.view), Some(Game::Simple(i)) if crate::game_ui::simple::game_name(i) == "X4: Foundations"));
}

#[test]
fn hogwarts_database() {
    let d = crate::formats::decode(&crate::formats::tests::hogwarts_save());
    let Content::Tree(t) = &d.content else { panic!("expected the database, got {}", d.content.kind()) };
    assert_eq!(detect(&t.kind_name, &t.view), Some(Game::HogwartsDb));
}

/// The saves of Capcom's RE Engine games.
mod ree {
    use crate::fmt::autostrong::tests::{checksum_ok, synthetic, Node};
    use crate::game_ui::{detect, simple::resolve};

    /// Opens a synthetic save the way the app does, checks its screen, edits `ptr` and saves.
    fn check_screen(file: &[u8], screen: &str, ptr: &str, before: u32, after: u32) {
        use crate::formats::{decode_with, encode, Content, Options};
        let dec = decode_with(file, &Options::default());
        let Content::Tree(mut doc) = dec.content.clone() else { panic!("not a tree: {:?}", dec.hint) };
        assert_eq!(detect(&doc.kind_name, &doc.view).and_then(|g| g.name()), Some(screen));
        assert_eq!(encode(&dec.layers, &dec.content).unwrap(), file);
        let r = resolve(&doc.view, ptr);
        assert_eq!(doc.view.pointer(&r), Some(&serde_json::Value::from(before)), "{r}");
        doc.set(&r, serde_json::Value::from(after)).unwrap();
        let out = encode(&dec.layers, &Content::Tree(doc)).unwrap();
        assert_eq!(out.len(), file.len());
        assert!(checksum_ok(&out));
        let Content::Tree(back) = decode_with(&out, &Options::default()).content else { panic!() };
        assert_eq!(back.view.pointer(&r), Some(&serde_json::Value::from(after)));
    }

    #[test]
    fn re2_screen() {
        use Node::*;
        let file = synthetic(
            0,
            0x7c41_6083,
            &[(
                "GameSaveDataList",
                Objects(vec![
                    vec![("SaveTimes", U32(40)), ("Hash", U32(3_746_915_109))],
                    vec![("StartTimeOfRecord054", U32(0)), ("OpenItemBox", U32(68)), ("Hash", U32(3_066_583_330))],
                ]),
            )],
        );
        check_screen(&file, "Resident Evil 2 (2019)", "/#7c416083/GameSaveDataList/@3746915109/SaveTimes", 40, 12);
    }

    #[test]
    fn re3_screen() {
        use Node::*;
        let file = synthetic(
            1,
            0x7c41_6083,
            &[(
                "GameSaveDataList",
                Objects(vec![
                    vec![("SaveTimes", U32(7)), ("DeadCount", U32(2)), ("Hash", U32(3_746_915_109))],
                    vec![("NemesisDownCount", U32(5)), ("Hash", U32(3_066_583_330))],
                ]),
            )],
        );
        check_screen(&file, "Resident Evil 3 (2020)", "/#7c416083/GameSaveDataList/@3066583330/NemesisDownCount", 5, 9);
    }

    /// RE2 and RE3 share a root and a layout; each opens on its own screen whatever key it came with.
    #[test]
    fn re2_and_re3_screens_do_not_overlap() {
        use crate::formats::{decode_with, Content, Options};
        use Node::*;
        let re2 = || {
            vec![(
                "GameSaveDataList",
                Objects(vec![
                    vec![("SaveTimes", U32(3)), ("Hash", U32(3_746_915_109))],
                    vec![("StartTimeOfRecord054", U32(0)), ("Hash", U32(3_066_583_330))],
                ]),
            )]
        };
        let re3 = || {
            vec![(
                "GameSaveDataList",
                Objects(vec![
                    vec![("SaveTimes", U32(3)), ("Hash", U32(3_746_915_109))],
                    vec![("NemesisDownCount", U32(0)), ("Hash", U32(3_066_583_330))],
                ]),
            )]
        };
        for game in [0, 1] {
            for (fields, want) in [(re2(), "Resident Evil 2 (2019)"), (re3(), "Resident Evil 3 (2020)")] {
                let file = synthetic(game, 0x7c41_6083, &fields);
                let Content::Tree(doc) = decode_with(&file, &Options::default()).content else { panic!() };
                assert_eq!(detect(&doc.kind_name, &doc.view).and_then(|g| g.name()), Some(want));
            }
        }
    }

    #[test]
    fn re7_screen() {
        use Node::*;
        let file = synthetic(
            2,
            0x0511_4cb5,
            &[
                ("RestartCount", U32(45)),
                ("InventorySaveDataDicList", Object(vec![("Table", Objects(vec![vec![("Key", U32(0))]]))])),
            ],
        );
        check_screen(&file, "Resident Evil 7: Biohazard", "/#05114cb5/RestartCount", 45, 0);
    }

    #[test]
    fn village_screen() {
        use Node::*;
        let inventory = [0x74, 0xFD, 0xC7, 0x2D, 0xBD, 0xF7, 0x02, 0x03, 0x15, 0x74, 0x94, 0x9C, 0xE9, 0xE5, 0x2C, 0x4A];
        let rank = [0xBD, 0xFC, 0xE7, 0x3A, 0x2E, 0xAE, 0x50, 0x0F, 0x25, 0x52, 0x14, 0xAC, 0x80, 0xCE, 0x1F, 0x02];
        let file = synthetic(
            3,
            0x7c41_6083,
            &[(
                "SaveList",
                Objects(vec![
                    vec![("SaveGuid", Guid(rank)), ("rankPoint", U32(3000))],
                    vec![
                        ("SaveGuid", Guid(inventory)),
                        ("money", U32(1500)),
                        ("datas", Objects(vec![vec![("work", Object(vec![("ItemID", U32(7)), ("StackSize", U32(3))]))]])),
                    ],
                ]),
            )],
        );
        let money = "/#7c416083/SaveList/=74 FD C7 2D BD F7 02 03 15 74 94 9C E9 E5 2C 4A/money";
        check_screen(&file, "Resident Evil Village", money, 1500, 99_999);
        let stack = "/#7c416083/SaveList/=74 FD C7 2D BD F7 02 03 15 74 94 9C E9 E5 2C 4A/datas/0/work/StackSize";
        check_screen(&file, "Resident Evil Village", stack, 3, 10);
    }

    #[test]
    fn village_system_screen() {
        use Node::*;
        let empty = || vec![("Version", U32(1))];
        let file = synthetic(
            3,
            0xe1d9_97cd,
            &[(
                "SystemSaveList",
                Objects(vec![
                    empty(),
                    empty(),
                    vec![("CountOfGameClears", U32(2))],
                    empty(),
                    vec![("CP", U32(45_000))],
                ]),
            )],
        );
        check_screen(&file, "Resident Evil Village (system data)", "/#e1d997cd/SystemSaveList/4/CP", 45_000, 120_000);
    }

    #[test]
    fn dmc5_screen() {
        use Node::*;
        let file = synthetic(
            4,
            0x0511_4cb5,
            &[("Data", Bytes(10)), ("RedOrbCount", U32(52_000)), ("Data", Bytes(5000)), ("GoldOrbCount", U32(3))],
        );
        check_screen(&file, "Devil May Cry 5", "/#05114cb5/GoldOrbCount", 3, 10);
        check_screen(&file, "Devil May Cry 5", "/#05114cb5/RedOrbCount", 52_000, 999_999);
        // A picture-sized byte array is kept whole instead of one value per byte.
        let crate::formats::Content::Tree(doc) = crate::formats::decode_with(&file, &Default::default()).content else {
            panic!()
        };
        let root = &doc.view["#05114cb5"];
        assert_eq!(root["Data"].as_array().map(Vec::len), Some(10));
        assert_eq!(root.as_object().unwrap().values().filter(|v| *v == "<5000 bytes of data>").count(), 1);
    }

    /// Research aid: opens AUTOSTRONG_SAVE the way the app does, names its screen, prints the
    /// values at the pointers in AUTOSTRONG_PTRS (comma separated), writes it back unchanged
    /// and with AUTOSTRONG_EDIT (pointer=value) applied.
    #[test]
    #[ignore]
    fn real_save_screen() {
        use crate::formats::{decode_with, encode, same_data, Content, Options};
        let path = std::path::PathBuf::from(std::env::var("AUTOSTRONG_SAVE").unwrap());
        let raw = std::fs::read(&path).unwrap();
        let t = std::time::Instant::now();
        let dec = decode_with(&raw, &Options::for_path(&path));
        println!("{} in {:?}", crate::formats::describe(&dec.layers, &dec.content), t.elapsed());
        let Content::Tree(mut doc) = dec.content.clone() else { panic!("not a tree: {:?}", dec.hint) };
        let t = std::time::Instant::now();
        let game = detect(&doc.kind_name, &doc.view);
        println!("detect {:?}", t.elapsed());
        println!("screen: {:?}", game.and_then(|g| g.name()));
        for p in std::env::var("AUTOSTRONG_PTRS").unwrap_or_default().split(',').filter(|p| !p.is_empty()) {
            let r = resolve(&doc.view, p);
            let v = doc.view.pointer(&r).map(|v| { let t = v.to_string(); t[..t.len().min(200)].to_string() });
            println!("{p} -> {v:?} editable={}", doc.editable.contains_key(&r));
        }
        let t = std::time::Instant::now();
        assert_eq!(encode(&dec.layers, &dec.content).unwrap(), raw, "unchanged round trip");
        println!("encode {:?}", t.elapsed());
        if let Ok(e) = std::env::var("AUTOSTRONG_EDIT") {
            let (p, v) = e.rsplit_once('=').unwrap();
            let r = resolve(&doc.view, p);
            doc.set(&r, serde_json::from_str(v).unwrap()).unwrap();
            let content = Content::Tree(doc);
            let out = encode(&dec.layers, &content).unwrap();
            assert!(checksum_ok(&out));
            let back = decode_with(&out, &Options::for_path(&path));
            assert!(same_data(&back.content, &content));
            let Content::Tree(b) = back.content else { panic!() };
            println!("edited {p} -> {}", b.view.pointer(&r).unwrap());
        }
    }
}
