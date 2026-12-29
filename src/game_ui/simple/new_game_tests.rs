//! Tests for games added from public save formats: synthetic saves built here, plus ignored
//! checks against real saves named in environment variables.

use crate::fmt::zlib::deflate;
use crate::formats::{decode_with, encode, Content, Options};
use serde_json::{json, Value};
use std::path::Path;

/// Opens `bytes` as `name` would be opened, edits one value and writes it again.
fn edit_and_reopen(name: &str, bytes: &[u8], pointer: &str, value: Value) -> (String, Value) {
    let opts = Options::for_path(Path::new(name));
    let mut d = decode_with(bytes, &opts);
    let kind = match &mut d.content {
        Content::Tree(t) => {
            t.set(pointer, value).unwrap();
            t.kind_name.clone()
        }
        Content::Json { value: root, .. } => {
            *root.pointer_mut(pointer).expect("value present") = value;
            "JSON".to_string()
        }
        other => panic!("{name}: opened as {}", other.kind()),
    };
    let out = encode(&d.layers, &d.content).expect("writes");
    let again = decode_with(&out, &opts);
    let names = |l: &[crate::formats::Layer]| l.iter().map(|l| l.name()).collect::<Vec<_>>();
    assert_eq!(names(&again.layers), names(&d.layers), "{name}: same wrapping after a save");
    let root = match &again.content {
        Content::Tree(t) => (*t.view).clone(),
        Content::Json { value, .. } => (**value).clone(),
        other => panic!("{name}: reopened as {}", other.kind()),
    };
    (kind, root)
}

fn screen_name(kind: &str, root: &Value) -> Option<&'static str> {
    super::detect(kind, root).map(super::game_name)
}

/// Research: real saves (`QUICK_B_SAMPLES`, files separated by `|`) open on their screen and
/// are written back byte for byte (or the difference is reported).
#[test]
#[ignore]
fn real_samples_round_trip() {
    let Ok(list) = std::env::var("QUICK_B_SAMPLES") else { return };
    for f in list.split('|').filter(|s| !s.is_empty()) {
        let raw = std::fs::read(f).unwrap();
        let d = decode_with(&raw, &Options::for_path(Path::new(f)));
        let (kind, root) = match &d.content {
            Content::Tree(t) => (t.kind_name.clone(), t.view.clone()),
            Content::Json { value, .. } => ("JSON".to_string(), value.clone()),
            other => {
                println!("{f}: opened as {}", other.kind());
                continue;
            }
        };
        let out = encode(&d.layers, &d.content).unwrap();
        let same = out == raw;
        println!("{f}: {:?} screen={:?} unchanged_write_identical={same} ({} vs {} bytes)", d.layers, screen_name(&kind, &root), out.len(), raw.len());
        if !same {
            let at = out.iter().zip(&raw).position(|(a, b)| a != b);
            println!("   first difference at {at:?}");
        }
    }
}

mod axiom_verge {
    use super::*;
    use crate::formats::Layer;

    fn xml() -> String {
        concat!(
            "<?xml version=\"1.0\"?>\r\n<THSaveData xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\">\r\n",
            "  <mScreenSize>4</mScreenSize>\r\n  <mPlayerName>Player</mPlayerName>\r\n  <mDifficulty>HARD</mDifficulty>\r\n",
            "  <mScreenCount>96</mScreenCount>\r\n  <mNumDeaths>1</mNumDeaths>\r\n  <mRedGooDestroyed>23</mRedGooDestroyed>\r\n  <mBricksDestroyed>28</mBricksDestroyed>\r\n",
            "  <THItemRecord mName=\"DataDisruptor\" mType=\"WEAPON\" mConsumable=\"false\" />\r\n",
            "</THSaveData>"
        )
        .to_string()
    }

    #[test]
    fn the_encrypted_save_opens_on_its_screen_and_saves_back_encrypted() {
        let bytes = crate::fmt::crypto::axiom_verge_encrypt(xml().as_bytes());
        assert_eq!(bytes.len() % 16, 0);
        let d = decode_with(&bytes, &Options::for_path(Path::new("Save0.sav")));
        assert_eq!(d.layers, vec![Layer::AxiomVerge]);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), bytes, "an unedited save is written back unchanged");
        let (kind, root) = edit_and_reopen("Save0.sav", &bytes, "/THSaveData/mNumDeaths", json!("0"));
        assert_eq!(screen_name(&kind, &root), Some("Axiom Verge"));
        assert_eq!(root.pointer("/THSaveData/mNumDeaths").and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_i64().map(|n| n.to_string()))).as_deref(), Some("0"));
        assert!(root.pointer("/THSaveData/THItemRecord").is_some(), "the rest of the save is kept");
    }

    #[test]
    fn other_encrypted_or_xml_files_are_not_taken_for_it() {
        assert!(crate::fmt::crypto::axiom_verge_decrypt(&[7u8; 64]).is_none());
        assert!(crate::fmt::crypto::axiom_verge_decrypt(xml().as_bytes()).is_none());
        assert!(crate::fmt::crypto::axiom_verge_decrypt(&[]).is_none());
        let other = crate::fmt::crypto::axiom_verge_encrypt(b"<?xml version=\"1.0\"?><Other><a>1</a></Other>");
        assert!(crate::fmt::crypto::axiom_verge_decrypt(&other).is_none(), "XML that isn't this game's save");
    }
}

mod moonlighter {
    use super::*;

    fn save() -> String {
        r#"{"gameSlot":{"willGold":1500,"willInventory":[{"prefabName":"ItemStack","name":"Fusion Big Sword","quantity":1,"sellingPrize":0,"enchantmentLevel":3},{"prefabName":"ItemStack","name":"HP Potion IV","quantity":5,"sellingPrize":0,"enchantmentLevel":0}],"willEquippedItems":[{"prefabName":"ItemStack","name":"Exeter Bow","quantity":1,"sellingPrize":0,"enchantmentLevel":1}]}}"#.to_string()
    }

    #[test]
    fn enchantment_levels_open_on_the_screen_and_edit_in_place() {
        let (kind, root) = edit_and_reopen("gameslot", save().as_bytes(), "/gameSlot/willInventory/1/enchantmentLevel", json!(2));
        assert_eq!(screen_name(&kind, &root), Some("Moonlighter"));
        assert_eq!(root.pointer("/gameSlot/willInventory/1/enchantmentLevel"), Some(&json!(2)));
        assert_eq!(root.pointer("/gameSlot/willInventory/0/enchantmentLevel"), Some(&json!(3)));
        assert_eq!(root.pointer("/gameSlot/willEquippedItems/0/enchantmentLevel"), Some(&json!(1)));
    }
}

mod nuclear_throne {
    use super::*;

    fn save() -> String {
        let mut chars = String::new();
        for i in 1..=3 {
            chars.push_str(&format!(
                "\"charData_{i}\": {{ \"ctot_runs\": 4.000000, \"ctot_wins\": 0.000000, \"ctot_dead\": 4.000000, \"ctot_kill\": 120.000000, \"cgot\": 1.000000, \"crowns\": [ 1.000000, 0.000000 ] }}, "
            ));
        }
        format!("{{ \"VLAMBEER DRM 2013-NOW\": \"text\", \"options\": {{ \"kbkeyfire\": 90.000000, \"musvol\": 0.400000 }}, \"stats\": {{ {chars}\"tot_time\": 79.000000 }}, \"version\": \"1200\" }}")
    }

    #[test]
    fn mutant_totals_open_edit_and_keep_the_game_s_number_style() {
        let (kind, root) = edit_and_reopen("nuclearthrone.sav", save().as_bytes(), "/stats/charData_2/ctot_kill", json!(999));
        assert_eq!(screen_name(&kind, &root), Some("Nuclear Throne"));
        assert_eq!(root.pointer("/stats/charData_2/ctot_kill").and_then(Value::as_i64), Some(999));
        assert_eq!(root.pointer("/stats/charData_1/ctot_kill").and_then(Value::as_f64), Some(120.0));
        assert_eq!(root.pointer("/options/musvol").map(|v| v.to_string()).as_deref(), Some("0.400000"), "untouched numbers keep their text");
    }

    #[test]
    fn other_json_with_stats_is_not_taken() {
        let root = json!({"stats": {"hp": 3}, "options": {"volume": 1}});
        assert_eq!(screen_name("JSON", &root), None);
    }
}

mod split_fiction {
    use super::*;

    fn save() -> String {
        let body = [
            "\t\"EULA_Accepted\": \"true\"",
            "\t\"FurthestUnlockedChapter\": \"/Game/Maps/Intro##Start\"",
            "\t\"ProfileCounter.TotalJumps\": \"4597\"",
            "\t\"ProfileFlag.GardenCat\": \"True\"",
            "\t\"Bench.0\": \"true\"",
            "\t\"SideContent.Unlock./Game/Maps/Desert/Desert_BP##Intro\": \"true\"",
        ];
        format!("{{\r\n{}\r\n}}\n", body.join(",\r\n"))
    }

    #[test]
    fn counters_and_flags_open_edit_and_write_back_in_the_game_s_layout() {
        let bytes = save().into_bytes();
        let d = decode_with(&bytes, &Options::for_path(Path::new("SaveData.Split")));
        assert_eq!(encode(&d.layers, &d.content).unwrap(), bytes);
        let (kind, root) = edit_and_reopen("SaveData.Split", &bytes, "/ProfileCounter.TotalJumps", json!(5000));
        assert_eq!(screen_name(&kind, &root), Some("Split Fiction"));
        assert_eq!(root.pointer("/ProfileCounter.TotalJumps").and_then(Value::as_i64), Some(5000));
        assert_eq!(root.pointer("/ProfileFlag.GardenCat"), Some(&json!(true)));
        let (_, root) = edit_and_reopen("SaveData.Split", &bytes, "/Bench.0", json!(false));
        assert_eq!(root.pointer("/Bench.0"), Some(&json!(false)));
    }
}

mod icarus {
    use super::*;

    /// Characters.json: an object holding a list of characters, each one as JSON text.
    fn characters() -> String {
        let one = |slot: u32, name: &str, xp: u64| json!({"ChrSlot": slot, "CharacterName": name, "XP": xp, "XP_Debt": 0, "IsDead": false, "IsAbandoned": false, "Talents": [{"RowName": "Solo_Armor", "Rank": 1}]}).to_string();
        serde_json::to_string_pretty(&json!({"Characters.json": [one(0, "Player", 1200), one(1, "Player Two", 80)]})).unwrap()
    }

    #[test]
    fn characters_in_text_open_on_their_screen_and_save_back_as_text() {
        let text = characters();
        let (kind, root) = edit_and_reopen("Characters.json", text.as_bytes(), "/Characters.json/1/XP", json!(500000));
        assert_eq!(screen_name(&kind, &root), Some("ICARUS"));
        assert_eq!(root.pointer("/Characters.json/1/XP").and_then(Value::as_i64), Some(500000));
        assert_eq!(root.pointer("/Characters.json/0/XP").and_then(Value::as_i64), Some(1200));
        assert_eq!(root.pointer("/Characters.json/0/Talents/0/RowName").and_then(Value::as_str), Some("Solo_Armor"));
        // The file still holds each character as text.
        let opts = Options::for_path(Path::new("Characters.json"));
        let d = decode_with(text.as_bytes(), &opts);
        let out = String::from_utf8(encode(&d.layers, &d.content).unwrap()).unwrap();
        let outer: Value = serde_json::from_str(&out).unwrap();
        assert!(outer["Characters.json"][0].is_string());
    }

    #[test]
    fn the_account_profile_lists_its_resources() {
        let profile = json!({"UserID": "76561190000000000", "MetaResources": [{"MetaRow": "Credits", "Count": 5000}, {"MetaRow": "Exotic1", "Count": 12}, {"MetaRow": "Refund", "Count": 1}, {"MetaRow": "Licence", "Count": 3}], "Talents": [{"RowName": "Workshop_Envirosuit", "Rank": 1}], "UnlockedFlags": [], "NextChrSlot": 2, "DataVersion": 4});
        let (kind, root) = edit_and_reopen("Profile.json", serde_json::to_string_pretty(&profile).unwrap().as_bytes(), "/MetaResources/0/Count", json!(99999));
        assert_eq!(screen_name(&kind, &root), Some("ICARUS (account)"));
        assert_eq!(root.pointer("/MetaResources/0/Count").and_then(Value::as_i64), Some(99999));
        assert_eq!(root.pointer("/MetaResources/1/Count").and_then(Value::as_i64), Some(12));
    }
}

/// Research: prints the tree of a save (`QUICK_B_DUMP`) down to a few levels.
#[test]
#[ignore]
fn dump_tree() {
    let Ok(f) = std::env::var("QUICK_B_DUMP") else { return };
    let raw = std::fs::read(&f).unwrap();
    let d = decode_with(&raw, &Options::for_path(Path::new(&f)));
    let (kind, root) = match &d.content {
        Content::Tree(t) => (t.kind_name.clone(), t.view.clone()),
        Content::Json { value, .. } => ("JSON".into(), value.clone()),
        other => panic!("{}", other.kind()),
    };
    let depth: usize = std::env::var("QUICK_B_DEPTH").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
    fn show(v: &Value, p: &str, left: usize, out: &mut Vec<String>) {
        match v {
            Value::Object(m) if left > 0 => m.iter().for_each(|(k, x)| show(x, &format!("{p}/{k}"), left - 1, out)),
            Value::Array(a) if left > 0 => a.iter().take(6).enumerate().for_each(|(i, x)| show(x, &format!("{p}/{i}"), left - 1, out)),
            _ => out.push(format!("{p} = {}", v.to_string().chars().take(100).collect::<String>())),
        }
    }
    let mut out = vec![];
    show(&root, "", depth, &mut out);
    println!("kind {kind} layers {:?}\n{}", d.layers, out.join("\n"));
}

mod midnight_suns {
    use super::*;

    #[test]
    fn the_resources_open_on_their_screen_and_an_edit_reads_back() {
        let raw = crate::fmt::midnight_suns::tests::sample();
        let opts = Options::for_path(Path::new("ManualSave_0__AutoSaveSlot#2.sav"));
        let d = decode_with(&raw, &opts);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw, "an unedited save is written back unchanged");
        let (kind, root) = edit_and_reopen("ManualSave_0__AutoSaveSlot#2.sav", &raw, "/Resources/Gloss", json!(8000));
        assert_eq!(screen_name(&kind, &root), Some("Marvel's Midnight Suns"));
        assert_eq!(root.pointer("/Resources/Gloss"), Some(&json!(8000)));
        assert_eq!(root.pointer("/Resources/Credits"), Some(&json!(75)));
    }
}

mod gears_tactics {
    use super::*;

    #[test]
    fn the_squad_opens_on_its_screen_and_an_edit_changes_only_that_value() {
        let raw = crate::fmt::gears_tactics::tests::sample(3);
        let opts = Options::for_path(Path::new("geargamesavegame_slot_1"));
        let d = decode_with(&raw, &opts);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw, "an unedited save is written back unchanged");
        let (kind, root) = edit_and_reopen("geargamesavegame_slot_1", &raw, "/Soldiers/0/Health", json!(900));
        assert_eq!(screen_name(&kind, &root), Some("Gears Tactics"));
        assert_eq!(root.pointer("/Soldiers/0/Health"), Some(&json!(900)));
        assert_eq!(root.pointer("/Soldiers/1/Health"), Some(&json!(500)));
    }
}

mod timberborn {
    use super::*;
    use std::io::{Cursor, Read, Write};

    fn timber() -> Vec<u8> {
        let world = json!({
            "GameVersion": "1.0.13.1",
            "Singletons": {"ScienceService": {"SciencePoints": 120}, "DroughtWeather": {"MinDroughtDuration": 3, "MaxDroughtDuration": 9}},
            "Entities": [{"Id": "x", "Template": "SmallPile.Folktails", "Components": {}}]
        });
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        w.start_file("version.txt", o).unwrap();
        w.write_all(b"1.0.13.1").unwrap();
        w.start_file("world.json", o).unwrap();
        w.write_all(serde_json::to_string(&world).unwrap().as_bytes()).unwrap();
        w.start_file("map_thumbnail.jpg", o).unwrap();
        w.write_all(&[0xff, 0xd8, 1, 2, 3, 0xff, 0xd9]).unwrap();
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn science_and_weather_open_edit_and_keep_the_other_files() {
        let raw = timber();
        let opts = Options::for_path(Path::new("Beaver Town.timber"));
        let mut d = decode_with(&raw, &opts);
        let Content::Json { value, .. } = &mut d.content else { panic!("opened as {}", d.content.kind()) };
        assert_eq!(screen_name("JSON", value), Some("Timberborn"));
        *value.pointer_mut("/Singletons/ScienceService/SciencePoints").unwrap() = json!(5000);
        *value.pointer_mut("/Singletons/DroughtWeather/MaxDroughtDuration").unwrap() = json!(2);
        let out = encode(&d.layers, &d.content).unwrap();
        let mut z = zip::ZipArchive::new(Cursor::new(out)).unwrap();
        let mut read = |n: &str| {
            let mut b = Vec::new();
            z.by_name(n).unwrap().read_to_end(&mut b).unwrap();
            b
        };
        assert_eq!(read("version.txt"), b"1.0.13.1");
        assert_eq!(read("map_thumbnail.jpg"), vec![0xff, 0xd8, 1, 2, 3, 0xff, 0xd9]);
        let world: Value = serde_json::from_slice(&read("world.json")).unwrap();
        assert_eq!(world.pointer("/Singletons/ScienceService/SciencePoints"), Some(&json!(5000)));
        assert_eq!(world.pointer("/Singletons/DroughtWeather/MaxDroughtDuration"), Some(&json!(2)));
        assert_eq!(world.pointer("/Entities/0/Template"), Some(&json!("SmallPile.Folktails")));
    }

    #[test]
    fn a_map_without_science_is_not_a_settlement() {
        let root = json!({"GameVersion": "1.0", "Singletons": {"MapSize": {"Size": {"X": 128, "Y": 128}}}, "Entities": []});
        assert_eq!(screen_name("JSON", &root), None);
    }
}

/// Edits one value of a chunk file, saves and reopens it; the new file keeps its size and reads back as edited.
fn edit_chunk(name: &str, bytes: &[u8], pointer: &str, value: Value) -> Value {
    let opts = Options::for_path(Path::new(name));
    let mut d = decode_with(bytes, &opts);
    match &mut d.content {
        Content::Json { value: root, .. } => *root.pointer_mut(pointer).expect("value present") = value,
        other => panic!("{name}: opened as {}", other.kind()),
    }
    let out = encode(&d.layers, &d.content).expect("writes");
    assert_eq!(out.len(), bytes.len());
    match decode_with(&out, &opts).content {
        Content::Json { value, .. } => (*value).clone(),
        other => panic!("{name}: reopened as {}", other.kind()),
    }
}

#[test]
fn attack_on_titan_3_chunks_open_on_their_screens() {
    let items: String = (0..300).map(|i| format!("\"{i}\":{}", if i == 4 { 9 } else { 0 })).collect::<Vec<_>>().join(",");
    let moti = format!(
        "[{{\"9A4299A5\":500,\"F9F252DF\":384,\"CD7F1003\":{{{items}}},\"090A4893\":{{\"flag0\":16,\"flag1\":0}}}}]"
    );
    let bytes = crate::fmt::aot3::synthetic(5, &moti, 30_000);
    let root = edit_chunk("00000005.bin", &bytes, "/0/Items/Materials/4", json!(999));
    assert_eq!(root.pointer("/0/Items/Materials/4"), Some(&json!(999)));
    assert_eq!(screen_name("JSON", &root), Some("Attack on Titan 3"));
    let pure = crate::fmt::aot3::synthetic(7, "[{\"64D38067\":{\"0\":15,\"1\":31,\"2\":20,\"3\":0,\"4\":0}}]", 30_000);
    let root = edit_chunk("00000007.bin", &pure, "/0/64D38067/1", json!(50));
    assert_eq!(root.pointer("/0/64D38067/1"), Some(&json!(50)));
    assert_eq!(screen_name("JSON", &root), Some("Attack on Titan 3 (Motivation)"));
}

#[test]
fn slay_the_spire_preference_files_open_edit_and_save_back() {
    let record = r#"{"TOTAL_FLOORS":"412","ENEMY_KILL":"960","WIN_COUNT":"3","LOSE_COUNT":"20","ASCENSION_LEVEL":"4","LAST_ASCENSION_LEVEL":"4","PLAYTIME":"90210"}"#;
    let (kind, root) = edit_and_reopen("STSDataVagabond", record.as_bytes(), "/ASCENSION_LEVEL", json!("20"));
    assert_eq!(screen_name(&kind, &root), Some("Slay the Spire character record"));
    assert_eq!(root.pointer("/ASCENSION_LEVEL"), Some(&json!("20")));
    assert_eq!(root.pointer("/WIN_COUNT"), Some(&json!("3")), "other values stay as text");
    let progress = r#"{"IRONCLADUnlockLevel":"2","IRONCLADProgress":"40","IRONCLADCurrentCost":"200","THE_SILENTProgress":"10"}"#;
    let (kind, root) = edit_and_reopen("STSUnlockProgress", progress.as_bytes(), "/IRONCLADUnlockLevel", json!("5"));
    assert_eq!(screen_name(&kind, &root), Some("Slay the Spire unlock progress"));
    assert_eq!(root.pointer("/IRONCLADUnlockLevel"), Some(&json!("5")));
    // A run save and the unlock lists are not taken for them.
    let run = r#"{"current_health":50,"max_health":80,"relics":[],"cards":[],"gold":99}"#;
    assert_ne!(screen_name("JSON", &serde_json::from_str(run).unwrap()), Some("Slay the Spire character record"));
    assert_eq!(screen_name("JSON", &json!({"Blue Candle": "2", "Strike_R": "1"})), None);
}

#[test]
fn balatro_profile_opens_edits_and_saves_back_as_a_jkr() {
    
    
    let lua = r#"return {["name"]="P1",["career_stats"]={["c_wins"]=3,["c_losses"]=10,["c_rounds"]=77},["high_scores"]={["furthest_ante"]={["amt"]=8},["collection"]={["amt"]=120,["tot"]=340}},["progress"]={["challenges"]={["tally"]=1,["of"]=20},["deck_stakes"]={["tally"]=2,["of"]=120}},["deck_usage"]={["b_red"]={["count"]=9,["wins"]={[1]=2,[2]=1},["losses"]={[1]=4}},["b_blue"]={["count"]=1}},["joker_usage"]={["j_joker"]={["count"]=5}}}"#;
    let jkr = deflate(lua.as_bytes(), 6);
    let (kind, root) = edit_and_reopen("profile.jkr", &jkr, "/career_stats/c_wins", json!(99));
    assert_eq!(screen_name(&kind, &root), Some("Balatro profile"));
    assert_eq!(root.pointer("/career_stats/c_wins"), Some(&json!(99)));
    assert_eq!(root.pointer("/deck_usage/b_red/wins/1"), Some(&json!(2)), "a deck's wins at a stake are read");
    let (_, root) = edit_and_reopen("profile.jkr", &jkr, "/deck_usage/b_red/wins/2", json!(7));
    assert_eq!(root.pointer("/deck_usage/b_red/wins/2"), Some(&json!(7)));
    assert_eq!(root.pointer("/deck_usage/b_blue/count"), Some(&json!(1)));
    // The collection file is a different screen.
    let meta = r#"return {["unlocked"]={["j_joker"]=true,["b_red"]=false},["discovered"]={["j_joker"]=true},["alerted"]={}}"#;
    let (kind, root) = edit_and_reopen("meta.jkr", &{
        deflate(meta.as_bytes(), 6)
    }, "/unlocked/b_red", json!(true));
    assert_eq!(root.pointer("/unlocked/b_red"), Some(&json!(true)));
    assert_eq!(super::super::detect(&kind, &root), Some(super::super::Game::BalatroMeta));
    assert_eq!(screen_name(&kind, &root), None, "not a table-driven screen");
}

/// Every part a reader adds to a save shows on its screen: a part only in the Advanced tab is easy
/// to miss (the San Andreas collectibles were once read but not shown).
#[test]
fn san_andreas_screen_shows_every_part_of_the_save() {
    let d = decode_with(&crate::fmt::gtasa::tests::sample(), &Options::for_path(Path::new("GTASAsf1.b")));
    let Content::Tree(t) = d.content else { panic!("not read") };
    let root = t.view;
    let spec = &super::hardpc_specs::GTASA;
    let shown: Vec<&str> = spec.sections.iter().flat_map(|s| s.rows.iter().map(|(_, p)| *p)).chain(spec.tables.iter().map(|t| t.path)).collect();
    for key in root.as_object().expect("an object").keys() {
        let at = format!("/{key}");
        assert!(shown.iter().any(|p| *p == at || p.starts_with(&format!("{at}/"))), "{key} is not on the screen");
    }
    assert!(spec.tables.iter().any(|t| t.path == "/Garage cars"), "garage cars have their table");
}

/// Barotrauma single-player campaigns keep the money and crew under `SinglePlayerCampaign`
/// (multiplayer ones under `MultiPlayerCampaign`); each has its own screen.
#[test]
fn barotrauma_single_player_and_multiplayer_have_separate_screens() {
    let single = crate::formats::decode(
        br#"<Gamesession submarine="Sub"><SinglePlayerCampaign><Wallet balance="500" /><crew><Character name="Ann" salary="100" /></crew></SinglePlayerCampaign></Gamesession>"#,
    );
    let Content::Tree(t) = single.content else { panic!("not read") };
    assert_eq!(screen_name(&t.kind_name, &t.view), Some("Barotrauma (single player)"));
    let multi = crate::formats::decode(br#"<Gamesession submarine="Sub"><MultiPlayerCampaign><Wallet balance="500" /></MultiPlayerCampaign></Gamesession>"#);
    let Content::Tree(t) = multi.content else { panic!("not read") };
    assert_eq!(screen_name(&t.kind_name, &t.view), Some("Barotrauma"));
}

/// A Game Dev Tycoon slot kept as its own file (UTF-16 or UTF-8 JSON) opens on the company screen.
#[test]
fn game_dev_tycoon_slot_file_has_a_screen() {
    let slot = r#"{"version":8,"company":{"name":"Acme","cash":70000,"fans":12,"researchPoints":40,"maxStaff":4,"currentLevel":2}}"#;
    let utf16: Vec<u8> = slot.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    for bytes in [utf16, slot.as_bytes().to_vec()] {
        let (kind, root) = edit_and_reopen("slot_1", &bytes, "/company/cash", json!(999_999));
        assert_eq!(screen_name(&kind, &root), Some("Game Dev Tycoon (save slot)"));
        assert_eq!(root.pointer("/company/cash"), Some(&json!(999_999)));
        assert_eq!(root.pointer("/company/fans"), Some(&json!(12)));
    }
}

/// Noita: a wand's statistics and its spells' uses are edited in place in player.xml.
#[test]
fn noita_wand_stats_edit_in_place() {
    let wand = |name: &str, spells: &str| {
        format!(
            r#"<Entity name="" tags="teleportable_NOT,wand,item"><AbilityComponent mana="100" mana_charge_speed="30" mana_max="100" ui_name="{name}"><gun_config actions_per_round="1" deck_capacity="4" reload_time="20" shuffle_deck_when_empty="0"></gun_config><gunaction_config fire_rate_wait="5" spread_degrees="2"></gunaction_config></AbilityComponent>{spells}</Entity>"#
        )
    };
    let spell = |id: &str| format!(r#"<Entity tags="card_action"><ItemActionComponent action_id="{id}"></ItemActionComponent><ItemComponent uses_remaining="-1"></ItemComponent></Entity>"#);
    let flask = r#"<Entity name="" tags="item"><AbilityComponent mana_max="100" ui_name="$item_potion"><gun_config deck_capacity="0"></gun_config></AbilityComponent></Entity>"#;
    let xml = format!(
        r#"<Entity name="DEBUG_NAME:player"><Entity name="arm_r"></Entity><Entity name="cape"></Entity><Entity name="inventory_quick">{}{}{}</Entity><Entity name="inventory_full"></Entity><WalletComponent money="10" money_spent="0"></WalletComponent><DamageModelComponent hp="4" max_hp="4" max_hp_cap="4"></DamageModelComponent><InventoryGuiComponent wallet_money_target="10"></InventoryGuiComponent></Entity>"#,
        wand("Bolt wand", &(spell("DAMAGE") + &spell("LIGHT"))),
        wand("Other wand", &spell("HOMING")),
        flask
    );
    let (_, root) = edit_and_reopen("player.xml", xml.as_bytes(), "/Entity/Entity/2/Entity/0/AbilityComponent/gun_config/@deck_capacity", json!(9));
    assert!(crate::game_ui::noita::looks(&root));
    assert_eq!(root.pointer("/Entity/Entity/2/Entity/0/AbilityComponent/gun_config/@deck_capacity"), Some(&json!(9)));
    let (_, root) = edit_and_reopen("player.xml", xml.as_bytes(), "/Entity/Entity/2/Entity/0/Entity/1/ItemComponent/@uses_remaining", json!(7));
    assert_eq!(root.pointer("/Entity/Entity/2/Entity/0/Entity/1/ItemComponent/@uses_remaining"), Some(&json!(7)));
    assert_eq!(root.pointer("/Entity/Entity/2/Entity/1/AbilityComponent/gun_config/@deck_capacity"), Some(&json!(4)), "the other wand is untouched");
}

/// Research: the local public player.xml (`NOITA_SAMPLE`) opens on the screen with four wands and is written back byte for byte.
#[test]
#[ignore]
fn noita_sample_round_trip_and_wands() {
    let Ok(f) = std::env::var("NOITA_SAMPLE") else { return };
    let raw = std::fs::read(&f).unwrap();
    let d = decode_with(&raw, &Options::for_path(Path::new("player.xml")));
    assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
    let Content::Tree(t) = &d.content else { panic!("not a tree") };
    assert!(crate::game_ui::noita::looks(&t.view));
    let wands = t.view.pointer("/Entity/Entity/2/Entity").and_then(|v| v.as_array()).unwrap();
    assert!(wands.iter().filter(|w| w.pointer("/AbilityComponent/gun_config/@deck_capacity").and_then(|v| v.as_i64()).unwrap_or(0) > 0).count() >= 4);
}

/// Noita: a single carried item or a one-spell wand still opens as a list, so the wand and spell tables keep their pointers.
#[test]
fn noita_lone_entities_stay_lists() {
    let xml = r#"<Entity name="DEBUG_NAME:player"><Entity name="arm_r"></Entity><Entity name="cape"></Entity><Entity name="inventory_quick"><Entity name="" tags="wand,item"><AbilityComponent mana="9" mana_max="9" ui_name="Solo wand"><gun_config deck_capacity="3"></gun_config></AbilityComponent><Entity tags="card_action"><ItemActionComponent action_id="DAMAGE"></ItemActionComponent><ItemComponent uses_remaining="-1"></ItemComponent></Entity></Entity></Entity><WalletComponent money="10" money_spent="0"></WalletComponent><DamageModelComponent hp="4" max_hp="4" max_hp_cap="4"></DamageModelComponent><InventoryGuiComponent wallet_money_target="10"></InventoryGuiComponent></Entity>"#;
    let (_, root) = edit_and_reopen("player.xml", xml.as_bytes(), "/Entity/Entity/2/Entity/0/Entity/0/ItemComponent/@uses_remaining", json!(5));
    assert!(crate::game_ui::noita::looks(&root));
    assert_eq!(root.pointer("/Entity/Entity/2/Entity/0/Entity/0/ItemComponent/@uses_remaining"), Some(&json!(5)));
    assert_eq!(root.pointer("/Entity/Entity/2/Entity/0/AbilityComponent/gun_config/@deck_capacity"), Some(&json!(3)));
}

#[test]
fn door_kickers_2_keeps_a_lone_squad_and_a_lone_trooper() {
    let squad = |name: &str, troopers: &[u32]| {
        let inner: String = troopers.iter().map(|xp| format!("<Trooper class=\"Assault\"><Statistics xp=\"{xp}\" totalMissionsWon=\"2\"/></Trooper>")).collect();
        format!("<Squad name=\"{name}\">{inner}</Squad>")
    };
    for (squads, at) in [
        (squad("A", &[100]), "/Roster/Squad/0/Trooper/0/Statistics/@xp"),
        (squad("A", &[100, 200]), "/Roster/Squad/0/Trooper/1/Statistics/@xp"),
        (squad("A", &[100, 200]) + &squad("B", &[300]), "/Roster/Squad/1/Trooper/0/Statistics/@xp"),
    ] {
        let xml = format!("<Roster version=\"21\">{squads}</Roster>");
        let (kind, root) = edit_and_reopen("roster.xml", xml.as_bytes(), at, json!(5000));
        assert_eq!(screen_name(&kind, &root), Some("Door Kickers 2"));
        assert_eq!(root.pointer(at), Some(&json!(5000)));
        let rows = super::table_rows(&root, "/Roster/Squad/*/Trooper");
        assert_eq!(rows, xml.matches("<Trooper ").count(), "{xml}");
    }
}
