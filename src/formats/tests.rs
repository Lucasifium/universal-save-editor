//! Tests of detection, reading and writing back.

use super::*;

#[test]
fn json_that_stops_being_special_after_an_edit_still_counts_as_the_same() {
    // The only `Infinity`, and the only comma too many, edited away with the value it's in.
    let d = decode(br#"{"buff": {"duration": Infinity, "level": 2}}"#);
    let Content::Json { mut value, layout } = d.content else { panic!() };
    assert_eq!(d.layers, [Layer::NonFinite]);
    value["buff"]["duration"] = 30.into();
    let c = Content::Json { value, layout };
    let back = decode(&encode(&d.layers, &c).unwrap());
    assert!(back.layers.is_empty() && same_layers(&back.layers, &d.layers) && verified(&back.content, &c));

    let mut d = decode(b"{\"name\": 'Ann', \"gold\": 5}");
    let Content::Tree(t) = &mut d.content else { panic!() };
    t.set("/gold", 7.into()).unwrap();
    let plain = decode(br#"{"name": "Ann", "gold": 7}"#);
    assert!(matches!(plain.content, Content::Json { .. }) && verified(&plain.content, &d.content));
    let other = decode(br#"{"name": "Ann", "gold": 5}"#);
    assert!(!verified(&other.content, &d.content));
}

#[test]
fn whole_numbers_may_read_back_as_decimal_ones() {
    let v = |t: &str| serde_json::from_str::<Value>(t).unwrap();
    assert!(same_json(&v(r#"{"a":[1000000000000000000]}"#), &v(r#"{"a":[1e18]}"#)));
    assert!(same_json(&v("-5.0"), &v("-5")));
    assert!(!same_json(&v("5"), &v("5.5")));
    // The same 32-bit decimal, and another one.
    assert!(same_json(&v("47.813495"), &v("47.813496")));
    assert!(!same_json(&v("47.81349"), &v("47.813496")));
    assert!(!same_json(&v("468.325"), &v("468.33")));
    assert!(!same_json(&v("1700000000.5"), &v("1700000030.5")));
    assert!(!same_json(&v("9007199254740993"), &v("9007199254740992.0")));
    assert!(!same_json(&v(r#"{"a":1}"#), &v(r#"{"a":1.0,"b":2}"#)));
}

#[test]
fn witcher3_chunks_follow_the_data_size() {
    // Two 1000-byte chunks and a short one, with room for eight in the header.
    let start = 16 + 12 * 8;
    let mut prefix = b"SNFHFZLC".to_vec();
    prefix.extend([0; 8 + 12 * 8]);
    prefix[8..12].copy_from_slice(&3u32.to_le_bytes());
    prefix[12..16].copy_from_slice(&(start as u32).to_le_bytes());
    let layer = |tagged| Layer::Cdpr { prefix: Arc::new(prefix.clone()), fzlc: 4, sizes: vec![1000, 1000, 10], footer: Arc::new(vec![]), tagged, stored: false };
    let peel = |raw: &[u8]| cdpr_plain(raw).unwrap().1;
    for n in [2010usize, 1500, 3000, 7999] {
        let data: Vec<u8> = (0..n).map(|k| (k * k % 251) as u8).collect();
        let raw = encode(&[layer(false)], &Content::Binary(data.clone())).unwrap();
        assert_eq!(peel(&raw), data, "{n} bytes");
    }
    // More than the header has room for, and Cyberpunk's saves, which can't change size.
    assert!(encode(&[layer(false)], &Content::Binary(vec![1; 8001])).is_err());
    assert!(encode(&[layer(true)], &Content::Binary(vec![1; 2011])).is_err());
}

#[test]
fn mgsv_save_is_not_taken_by_bioshock() {
    // A decrypted Metal Gear Solid V save starts with an MD5 of the rest, like a
    // BioShock Infinite save; the BioShock reader must leave it to the MGSV reader.
    let mut body = b"SVCS".to_vec();
    body.extend((0..300u32).map(|i| (i * 13) as u8));
    let mut plain = vec![0u8; 16];
    plain.extend(body);
    let raw = fmt::mgsv::encrypt("TPP_GAME_DATA", &plain);
    let d = decode(&raw);
    assert!(matches!(d.layers.first(), Some(Layer::Mgsv { key: "TPP_GAME_DATA" })), "{:?}", d.layers);
    assert!(!d.layers.iter().any(|l| matches!(l, Layer::Bioshock { .. })), "{:?}", d.layers);
}

/// Early Hogwarts Legacy saves keep the database uncompressed in `RawDatabaseImage`: it
/// opens on the database screen, writes back unchanged and keeps an edit.
#[test]
fn hogwarts_uncompressed_database_opens_and_saves() {
    let dir = std::env::temp_dir().join(format!("hl_plain_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("db.sqlite");
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute_batch(
            "CREATE TABLE MiscDataDynamic (DataOwner TEXT, DataName TEXT, DataValue TEXT, PRIMARY KEY (DataOwner, DataName));
                 CREATE TABLE InventoryDynamic (CharacterID TEXT, HolderID TEXT, ItemID TEXT, Count INTEGER, PRIMARY KEY (CharacterID, HolderID, ItemID));
                 CREATE TABLE PerkDynamic (PerkID TEXT PRIMARY KEY, Level INTEGER);
                 INSERT INTO MiscDataDynamic VALUES ('Player', 'PlayerFirstName', 'Ada'), ('Player', 'HouseID', 'Hufflepuff');
                 INSERT INTO InventoryDynamic VALUES ('Player0', 'ResourceInventory', 'Knuts', 100);",
        )
        .unwrap();
    }
    let db = std::fs::read(&path).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let mut raw = b"GVAS\x02\x00\x00\x00".to_vec();
    raw.extend(b"\x11\x00\x00\x00RawDatabaseImage\x00\x0e\x00\x00\x00ArrayProperty\x00");
    raw.extend(((db.len() + 4) as u64).to_le_bytes());
    raw.extend(b"\x0d\x00\x00\x00ByteProperty\x00\x00");
    raw.extend((db.len() as u32).to_le_bytes());
    raw.extend(&db);
    raw.extend(b"\x05\x00\x00\x00None\x00\x00\x00\x00\x00");
    let d = decode(&raw);
    assert!(matches!(d.layers.last(), Some(Layer::HogwartsDb { block: 0, .. })), "{:?}", d.layers);
    let Content::Tree(t) = &d.content else { panic!("expected the database, got {}", d.content.kind()) };
    assert_eq!(crate::game_ui::detect(&t.kind_name, &t.view), Some(crate::game_ui::Game::HogwartsDb));
    assert_eq!(encode(&d.layers, &d.content).unwrap(), raw, "unchanged write-back");
    let mut t = t.clone();
    let p = (0..2).map(|i| format!("/InventoryDynamic/{i}/Count")).find(|p| t.view.pointer(p).is_some()).unwrap();
    t.set(&p, serde_json::json!(250)).unwrap();
    let out = encode(&d.layers, &Content::Tree(t)).unwrap();
    assert_eq!(&out[..12], &raw[..12]);
    let again = decode(&out);
    let Content::Tree(t2) = &again.content else { panic!("edited save no longer opens") };
    assert_eq!(t2.view.pointer(&p), Some(&serde_json::json!(250)));
}

fn roundtrip(layers: &[Layer]) {
    let content = Content::Json { value: serde_json::json!({"gold": 1500, "name": "Hero", "items": [1, 2.5, null]}).into(), layout: Layout::Compact };
    let bytes = encode(layers, &content).unwrap();
    let decoded = decode(&bytes);
    assert_eq!(decoded.layers, layers, "layers for {layers:?}");
    assert!(same_data(&decoded.content, &content), "save verification for {layers:?}");
    match decoded.content {
        Content::Json { value, .. } => assert_eq!(value["gold"], 1500),
        other => panic!("expected JSON, got {}", other.kind()),
    }
}

#[test]
fn a_binary_truck_save_is_edited_inside_its_wrapper() {
    let raw = fmt::sii::encrypt(&fmt::bsii::sample(), [7; 16]).unwrap();
    let mut d = decode(&raw);
    assert_eq!(d.layers, vec![Layer::Scsc]);
    let Content::Tree(doc) = &mut d.content else { panic!("not read as values") };
    assert_eq!(doc.kind_name, fmt::sii::KIND);
    doc.set("/economy/experience_points", 100_000.into()).unwrap();
    let bytes = encode(&d.layers, &d.content).unwrap();
    assert!(bytes.starts_with(b"SiiNunit"));
    let again = decode(&bytes);
    assert!(same_layers(&again.layers, &d.layers) && verified(&again.content, &d.content));
    let Content::Tree(doc) = &again.content else { panic!("no longer read as values") };
    assert_eq!(doc.view.pointer("/economy/experience_points"), Some(&100_000.into()));
}

#[test]
fn truck_simulator_scsc() {
    let text = "SiiNunit\n{\nbank : _nameless.1.2 {\n money_account: 1500\n}\n}\n";
    let decoded = decode(&fmt::sii::encrypt(text.as_bytes(), [3; 16]).unwrap());
    assert_eq!(decoded.layers, vec![Layer::Scsc]);
    assert_eq!(encode(&decoded.layers, &decoded.content).unwrap(), text.as_bytes());
    match decoded.content {
        Content::Tree(t) => assert_eq!(t.view.pointer("/bank/money_account"), Some(&1500.into())),
        other => panic!("expected a tree, got {}", other.kind()),
    }
}

/// Saving a file nobody edited writes it back byte for byte, read the way the app reads it
/// (`decode_with` with the options for its path), for each kind of packing.
#[test]
fn untouched_files_save_back_byte_for_byte() {
    let stacks: Vec<(&str, Vec<Layer>)> = vec![
        ("save.json", vec![]),
        ("file1.rpgsave", vec![Layer::LzString]),
        ("file1.rmmzsave", vec![Layer::RpgMzZlib]),
        ("save.dat", vec![Layer::Gzip]),
        ("save.dat", vec![Layer::Zlib]),
        ("save.dat", vec![Layer::Base64, Layer::Gzip]),
        ("save.json", vec![Layer::Utf8Bom]),
        ("save.json", vec![Layer::NulPadded(1)]),
        ("vault1.sav", vec![Layer::FalloutShelter]),
        ("save.sav", vec![Layer::Es2Wrap { version: 2 }]),
    ];
    for pretty in [false, true] {
        let content = Content::Json { value: serde_json::json!({"gold": 1500, "name": "Héro ✓", "items": [1, 2.5, null, {"a": []}]}).into(), layout: if pretty { Layout::Pretty } else { Layout::Compact } };
        for (name, layers) in &stacks {
            let bytes = encode(layers, &content).unwrap();
            let opts = Options::for_path(std::path::Path::new(name));
            let d = decode_with(&bytes, &opts);
            assert_eq!(&d.layers, layers, "{name} {layers:?} pretty={pretty}");
            assert_eq!(encode(&d.layers, &d.content).unwrap(), bytes, "{name} {layers:?} pretty={pretty}");
        }
    }
    // A real game's file kept in the tests, through the same path.
    let raw = std::fs::read("tests/fixtures/ffr_GameSaveData0.sav").unwrap();
    let opts = Options::for_path(std::path::Path::new("tests/fixtures/ffr_GameSaveData0.sav"));
    let d = decode_with(&raw, &opts);
    assert_eq!(encode(&d.layers, &d.content).unwrap(), raw, "{:?}", d.layers);
}

#[test]
fn text_in_an_older_code_page_opens_by_name() {
    let ini = "[Player]\r\nName=NAME\r\nGold=120\r\nLevel=3\r\nMap=2\r\n";
    for (page, name) in [("Shift_JIS", "\u{52C7}\u{8005}\u{30E6}\u{30A6}"), ("GBK", "\u{5C0F}\u{660E}\u{5F20}"), ("EUC-KR", "\u{AE40}\u{CCA0}\u{C218}"), ("windows-1251", "\u{0418}\u{0432}\u{0430}\u{043D}"), ("windows-1252", "Jos\u{E9}")] {
        let enc = encoding_rs::Encoding::for_label(page.as_bytes()).unwrap();
        for text in [ini.replace("NAME", name), format!("{{\"name\": \"{name}\", \"gold\": 120}}")] {
            let raw = enc.encode(&text).0.into_owned();
            let d = decode(&raw);
            assert_eq!(d.layers, vec![Layer::CodePage(enc.name())], "{text}");
            assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
            let (shown, ptr) = match &d.content {
                Content::Json { value, .. } => ((**value).clone(), "/name"),
                Content::Tree(t) => ((*t.view).clone(), "/Player/Name"),
                other => panic!("{}", other.kind()),
            };
            assert_eq!(shown.pointer(ptr).unwrap(), name, "{page}");
        }
    }
    assert!(encode(&[Layer::CodePage("Shift_JIS")], &Content::Text("\u{0E01}".into())).is_err());
    assert!(decode(b"Jos\xE9 says hello.\nNothing here has a name.\n").layers.is_empty());
}

#[test]
fn plain_json() { roundtrip(&[]); }
#[test]
fn rpg_maker_mv() { roundtrip(&[Layer::LzString]); }
#[test]
fn rpg_maker_mz() { roundtrip(&[Layer::RpgMzZlib]); }
#[test]
fn gzip() { roundtrip(&[Layer::Gzip]); }
#[test]
fn bloons() { roundtrip(&[Layer::Bloons]); }
#[test]
fn goat3() { roundtrip(&[Layer::Goat3]); }
#[test]
fn padded_gzip() {
    roundtrip(&[Layer::PaddedGzip(4096)]);
    let big = Content::Json { value: serde_json::json!({ "gold": 5 }).into(), layout: Layout::Compact };
    assert!(encode(&[Layer::PaddedGzip(8)], &big).is_err());
}
#[test]
fn zlib() { roundtrip(&[Layer::Zlib]); }

/// Crystal Dynamics saves (Tomb Raider 2013, Rise and Shadow of the Tomb Raider): the whole
/// file is one zlib stream around a fixed-size binary blob that starts with a FILETIME.
#[test]
fn crystal_dynamics_blob_unpacks_and_packs_again() {
    let mut blob = vec![0u8; 1_310_760];
    blob[..8].copy_from_slice(&0x01D9_2537_B429_1300u64.to_le_bytes());
    blob[8..10].copy_from_slice(&2023u16.to_le_bytes());
    for (i, b) in blob.iter_mut().enumerate().skip(0x40).step_by(97) {
        *b = (i % 251) as u8;
    }
    let file = compress(ZlibEncoder::new(Vec::new(), Compression::new(6)), &blob).unwrap().finish().unwrap();
    let mut d = decode(&file);
    assert_eq!(d.layers, vec![Layer::Zlib]);
    assert!(same_data(&d.content, &Content::Binary(blob.clone())));
    let Content::Binary(b) = &mut d.content else { panic!("expected bytes") };
    b[0x1234] = 0x2A;
    let out = encode(&d.layers, &d.content).unwrap();
    let again = decode(&out);
    assert_eq!(again.layers, vec![Layer::Zlib]);
    let Content::Binary(b) = again.content else { panic!("expected bytes") };
    assert_eq!(b.len(), blob.len(), "the blob keeps its size");
    assert_eq!(b[0x1234], 0x2A);
    assert_eq!(b[..0x1234], blob[..0x1234]);
}
#[test]
fn everspace_2_wrapper() { roundtrip(&[Layer::Es2Wrap { version: 2 }]); }
#[test]
fn base64_gzip() { roundtrip(&[Layer::Base64, Layer::Gzip]); }
#[test]
fn fallout_shelter_layer() { roundtrip(&[Layer::FalloutShelter]); }
#[test]
fn antimatter_layer() { roundtrip(&[Layer::Antimatter { kind: 0, version: "AAB".into() }]); }
#[test]
fn nested_json_layer() {
    let content = Content::Json { value: serde_json::json!({"Version": 2, "State": "{\"Hp\":12,\"Gold\":5}"}).into(), layout: Layout::Compact };
    let bytes = encode(&[], &content).unwrap();
    let d = decode(&bytes);
    assert!(matches!(d.layers.as_slice(), [Layer::NestedJson { .. }]), "{:?}", d.layers);
    match &d.content {
        Content::Json { value, .. } => assert_eq!(value["State"]["Gold"], 5),
        other => panic!("expected JSON, got {}", other.kind()),
    }
    assert_eq!(encode(&d.layers, &d.content).unwrap(), bytes);
}
#[test]
fn bom() { roundtrip(&[Layer::Utf8Bom]); }
#[test]
fn nul_padded_json() { roundtrip(&[Layer::NulPadded(1)]); }

#[test]
fn base64_value_lines_round_trip() {
    let lines: Vec<String> = (0..60).map(|i| STANDARD.encode(if i == 7 { "02:54 07/03/2019".to_string() } else { (i * 3).to_string() })).collect();
    let text = lines.join("\r\n") + "\r\n";
    let d = decode(text.as_bytes());
    assert!(matches!(d.layers.as_slice(), [Layer::Base64Values { crlf: true }]));
    let Content::Json { value, .. } = &d.content else { panic!("expected JSON") };
    assert_eq!(value[3], 9);
    assert_eq!(value[7], "02:54 07/03/2019");
    assert_eq!(encode(&d.layers, &d.content).unwrap(), text.as_bytes());
}

#[test]
fn json_lines_by_path_round_trip() {
    let text = "{\"coins\":5,\"path\":\"/root/Main/Coins\"}\n{\"path\":\"/root/Main/Pop-up\",\"removal_tokens\":3,\"rent_values\":[10,6]}\n{\"a\":false,\"path\":\"/root/X\"}\n";
    let d = decode(text.as_bytes());
    assert!(matches!(d.layers.as_slice(), [Layer::JsonByPath { ends_with_newline: true }]));
    let Content::Json { value, .. } = &d.content else { panic!("expected JSON") };
    assert_eq!(value["/root/Main/Coins"]["coins"], 5);
    assert_eq!(encode(&d.layers, &d.content).unwrap(), text.as_bytes());
    // Plain pretty-printed JSON is left alone.
    assert!(decode(b"{\n  \"path\": \"a\",\n  \"x\": 1\n}\n").layers.is_empty());
}

fn set(content: &mut Content, ptr: &str, v: Value) {
    let Content::Tree(p) = content else { panic!("expected a tree, got {}", content.kind()) };
    let (view, editable) = p.view_and_editable();
    assert!(editable.contains_key(ptr), "{ptr} should be editable");
    *view.pointer_mut(ptr).unwrap_or_else(|| panic!("missing {ptr}")) = v;
}

fn get(content: &Content, ptr: &str) -> Value {
    let Content::Tree(p) = content else { panic!() };
    p.view.pointer(ptr).cloned().unwrap_or(Value::Null)
}

fn renpy_edit(name: &str) {
    let raw = std::fs::read(format!("tests/fixtures/{name}")).unwrap();
    let mut d = decode(&raw);
    assert!(matches!(d.layers[0], Layer::RenpyZip { .. }));
    let Content::Tree(p) = &d.content else { panic!("not pickle") };
    assert_eq!(p.kind_name, "Ren'Py save");
    assert_eq!(get(&d.content, "/Variables/gold"), 1500);
    assert_eq!(get(&d.content, "/Variables/e/name"), "Eileen");
    assert!(get(&d.content, "/Ren'Py internals/_rollback").is_boolean());

    // Unchanged content must re-encode to an identical log.
    let same = encode(&d.layers, &d.content).unwrap();
    assert_eq!(decode(&same).content.to_bytes().unwrap(), d.content.to_bytes().unwrap());

    set(&mut d.content, "/Variables/gold", Value::from(99999));
    set(&mut d.content, "/Variables/player_name", Value::from("Robin Hood ★"));
    set(&mut d.content, "/Variables/speed", serde_json::json!(2.25));
    set(&mut d.content, "/Variables/flags/met_alice", Value::from(false));
    set(&mut d.content, "/Variables/inventory/money", Value::from(9000));
    set(&mut d.content, "/Variables/inventory/items/1", Value::from("elixir"));
    set(&mut d.content, "/Variables/big", Value::from(5));
    set(&mut d.content, "/Variables/neg", Value::from(-70000));

    let out = encode(&d.layers, &d.content).unwrap();
    std::fs::create_dir_all("target/test-out").unwrap();
    std::fs::write(format!("target/test-out/{name}"), &out).unwrap();

    let again = decode(&out);
    // The exact check the app runs before writing a save.
    assert!(same_layers(&again.layers, &d.layers), "layer kinds must match");
    assert!(same_data(&again.content, &d.content), "re-read data must match what was edited");
    assert_eq!(get(&again.content, "/Variables/gold"), 99999);
    assert_eq!(get(&again.content, "/Variables/player_name"), "Robin Hood ★");
    assert_eq!(get(&again.content, "/Variables/inventory/items/1"), "elixir");
    assert_eq!(get(&again.content, "/Variables/neg"), -70000);
}

#[test]
fn renpy_protocol2() { renpy_edit("renpy_p2-1-LT1.save"); }
#[test]
fn renpy_protocol5_signed() { renpy_edit("renpy_p5-1-LT1.save"); }

/// Ren'Py 7 keeps the variables in a dictionary class of its own.
#[test]
fn renpy_own_dictionary_as_roots() {
    let raw = b"\x80\x02crenpy.python\nRevertableDict\nq\x00)\x81q\x01(X\n\x00\x00\x00store.goldq\x02K\x05X\t\x00\x00\x00store.bagq\x03crenpy.python\nRevertableList\nq\x04)\x81q\x05(X\x04\x00\x00\x00ropeq\x06K\x03euN\x86q\x07.";
    let mut doc = crate::pickle::parse(raw).unwrap();
    assert_eq!(doc.kind_name, "Ren'Py save");
    assert_eq!(doc.view.pointer("/Variables/bag/1").unwrap(), 3);
    doc.set("/Variables/gold", Value::from(900)).unwrap();
    doc.set("/Variables/bag/0", Value::from("lamp")).unwrap();
    let again = crate::pickle::parse(&doc.to_bytes().unwrap()).unwrap();
    assert_eq!(again.view, doc.view);
}

#[test]
fn renpy_persistent() {
    let raw = std::fs::read("tests/fixtures/persistent").unwrap();
    let mut d = decode(&raw);
    assert_eq!(d.layers, vec![Layer::Zlib]);
    assert_eq!(get(&d.content, "/Variables/gallery_unlocked"), 3);
    set(&mut d.content, "/Variables/gallery_unlocked", Value::from(10));
    set(&mut d.content, "/Variables/ending_good", Value::from(true));
    let out = encode(&d.layers, &d.content).unwrap();
    std::fs::create_dir_all("target/test-out").unwrap();
    std::fs::write("target/test-out/persistent", &out).unwrap();
    assert_eq!(get(&decode(&out).content, "/Variables/gallery_unlocked"), 10);
}

#[test]
fn renpy_shared_values_stay_in_sync() {
    // One string and one list each referenced by two variables (pickle memo).
    let raw = std::fs::read("tests/fixtures/renpy_shared-1-LT1.save").unwrap();
    let mut d = decode(&raw);
    let Content::Tree(p) = &mut d.content else { panic!("not pickle") };
    assert_eq!(p.view.pointer("/Variables/hero_label").unwrap(), "Robin the Brave");

    let (_, aliases) = p.set("/Variables/player_name", Value::from("Robin")).unwrap().unwrap();
    assert_eq!(aliases, 1, "the shared name should be reported as shared");
    assert_eq!(p.view.pointer("/Variables/hero_label").unwrap(), "Robin");
    p.set("/Variables/inventory/0", Value::from("axe")).unwrap().unwrap();
    assert_eq!(p.view.pointer("/Variables/backpack/0").unwrap(), "axe");
    let (_, none) = p.set("/Variables/gold", Value::from(99)).unwrap().unwrap();
    assert_eq!(none, 0);

    // The save verification must pass — before the fix it aborted here.
    let out = encode(&d.layers, &d.content).unwrap();
    std::fs::create_dir_all("target/test-out").unwrap();
    std::fs::write("target/test-out/shared.save", &out).unwrap();
    let again = decode(&out);
    assert!(same_layers(&again.layers, &d.layers));
    assert!(same_data(&again.content, &d.content), "screen and file must agree");
}

/// Point the signer at a throwaway key (never the real one) for tests.
fn use_test_key() -> std::path::PathBuf {
    std::fs::create_dir_all("target/test-out").unwrap();
    let p = std::path::PathBuf::from("target/test-out/test_security_keys.txt");
    if !p.exists() {
        crate::renpy_sign::write_test_keys(&p);
    }
    std::env::set_var("SAVE_EDITOR_RENPY_KEYS", &p);
    p
}

#[test]
fn edited_signed_save_is_resigned() {
    use_test_key();
    let raw = std::fs::read("tests/fixtures/renpy_p5-1-LT1.save").unwrap();
    let mut d = decode(&raw);
    assert!(matches!(d.layers[0], Layer::RenpyZip { signed: true, .. }));
    set(&mut d.content, "/Variables/gold", Value::from(4242));
    let out = encode(&d.layers, &d.content).unwrap();
    std::fs::write("target/test-out/resigned.save", &out).unwrap();

    // The new signatures entry must be valid for the *edited* log.
    let mut zip = zip::ZipArchive::new(Cursor::new(&out)).unwrap();
    let mut log = Vec::new();
    zip.by_name("log").unwrap().read_to_end(&mut log).unwrap();
    let mut sigs = String::new();
    zip.by_name("signatures").unwrap().read_to_string(&mut sigs).unwrap();
    assert!(crate::renpy_sign::verify(&log, &sigs), "edited log must carry a valid signature");
    let names: Vec<_> = zip.file_names().map(String::from).collect();
    assert!(names.contains(&"screenshot.png".to_string()) && names.contains(&"json".to_string()));
}

#[test]
fn edits_survive_renpy_load_rollback() {
    // Ren'Py rolls back to the last checkpoint on load, restoring old values from
    // the rollback log; those must carry the edit too or it's silently undone.
    let raw = std::fs::read("tests/fixtures/renpy_rollback-1-LT1.save").unwrap();
    let mut d = decode(&raw);
    let Content::Tree(p) = &d.content else { panic!() };
    assert_eq!(p.linked_count("/Variables/nScore"), 3, "three history entries hold nScore");
    assert_eq!(p.linked_count("/Variables/nPatience"), 0);
    set(&mut d.content, "/Variables/nScore", Value::from(25));
    set(&mut d.content, "/Variables/nPatience", Value::from(7));
    let out = encode(&d.layers, &d.content).unwrap();
    std::fs::create_dir_all("target/test-out").unwrap();
    std::fs::write("target/test-out/rollback.save", &out).unwrap();
    let again = decode(&out);
    assert!(same_data(&again.content, &d.content));
}

#[test]
fn renpy_persistent_with_signature() {
    use_test_key();
    // Ren'Py 8.1+ persistent: zlib(pickle) followed by signature lines.
    let pickle_bytes = {
        let plain = std::fs::read("tests/fixtures/persistent").unwrap();
        inflate(&plain).unwrap()
    };
    let mut raw = {
        crate::fmt::zlib::zlib(&pickle_bytes, 3)
    };
    raw.extend_from_slice(crate::renpy_sign::sign(&pickle_bytes).unwrap().as_bytes());

    let mut d = decode(&raw);
    assert_eq!(d.layers, vec![Layer::RenpyPersistent { signed: true }]);
    set(&mut d.content, "/Variables/gallery_unlocked", Value::from(42));
    let out = encode(&d.layers, &d.content).unwrap();

    let (new_pickle, sig) = inflate_with_rest(&out).unwrap();
    assert!(crate::renpy_sign::verify(&new_pickle, std::str::from_utf8(sig).unwrap()));
    assert_eq!(get(&decode(&out).content, "/Variables/gallery_unlocked"), 42);
}

/// Manual check against a sample Ren'Py save and the signing key Ren'Py keeps (read-only):
///   set SAVE_EDITOR_REAL_SAVE=<path>; cargo test --release real_renpy_save -- --ignored
/// Writes the edited copy to target/test-out/real_edit.save; the original is never touched.
#[test]
#[ignore]
fn real_renpy_save() {
    let src = std::env::var("SAVE_EDITOR_REAL_SAVE").expect("set SAVE_EDITOR_REAL_SAVE");
    let raw = std::fs::read(&src).unwrap();
    let mut d = decode(&raw);
    assert!(matches!(d.layers[0], Layer::RenpyZip { signed: true, .. }), "expected a signed Ren'Py save");
    // SAVE_EDITOR_REAL_VARS = "name=value,name=value" (variables of that game to change).
    let vars = std::env::var("SAVE_EDITOR_REAL_VARS").expect("set SAVE_EDITOR_REAL_VARS");
    for (var, v) in vars.split(',').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().parse::<i64>().unwrap())) {
        let ptr = format!("/Variables/{var}");
        if let Content::Tree(p) = &d.content {
            eprintln!("{var}: {} -> {v}  (history entries kept in step: {})", get(&d.content, &ptr), p.linked_count(&ptr));
        }
        set(&mut d.content, &ptr, Value::from(v));
    }
    let out = encode(&d.layers, &d.content).unwrap();
    let again = decode(&out);
    assert!(same_layers(&again.layers, &d.layers) && same_data(&again.content, &d.content));
    std::fs::create_dir_all("target/test-out").unwrap();
    std::fs::write("target/test-out/real_edit.save", &out).unwrap();
}

/// Manual harness for checking formats against external tools:
///   SAVE_EDITOR_TEST_IN=<file> SAVE_EDITOR_TEST_EDITS="<ptr>=<json>;…" SAVE_EDITOR_TEST_OUT=<file>
///   [SAVE_EDITOR_TEST_PASSWORD=…] cargo test --release cli_edit -- --ignored --nocapture
#[test]
#[ignore]
fn cli_edit() {
    let input = std::env::var("SAVE_EDITOR_TEST_IN").expect("SAVE_EDITOR_TEST_IN");
    let raw = std::fs::read(&input).unwrap();
    let mut opts = Options::for_path(std::path::Path::new(&input));
    opts.password = std::env::var("SAVE_EDITOR_TEST_PASSWORD").ok();
    let mut d = decode_with(&raw, &opts);
    eprintln!("detected: {}", describe(&d.layers, &d.content));
    if let Some(h) = &d.hint {
        eprintln!("hint: {h}");
    }
    for edit in std::env::var("SAVE_EDITOR_TEST_EDITS").unwrap_or_default().split(';').filter(|s| !s.is_empty()) {
        let (ptr, json) = edit.split_once('=').expect("ptr=json");
        let v: Value = serde_json::from_str(json).expect("json value");
        match &mut d.content {
            Content::Tree(t) => {
                eprintln!("{ptr}: {:?} -> {v}", t.view.pointer(ptr));
                t.set(ptr, v).expect("valid value").expect("pointer exists");
            }
            Content::Json { value, .. } => {
                eprintln!("{ptr}: {:?} -> {v}", value.pointer(ptr));
                *value.pointer_mut(ptr).expect("pointer exists") = v;
            }
            other => panic!("not editable: {}", other.kind()),
        }
    }
    let out = encode(&d.layers, &d.content).unwrap();
    let check = decode_with(&out, &opts);
    assert!(same_layers(&check.layers, &d.layers) && same_data(&check.content, &d.content), "verification failed");
    if let Ok(p) = std::env::var("SAVE_EDITOR_TEST_OUT") {
        std::fs::write(p, &out).unwrap();
    }
}

/// Read-only survey of sample saves: SAVE_EDITOR_SCAN = file listing one path per line.
/// For each file: detect, re-encode unchanged, and simulate one edit + the save
/// verification — entirely in memory, nothing is written.
#[test]
#[ignore]
fn scan_real_saves() {
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).unwrap();
    let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
    for path in list.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let Ok(raw) = std::fs::read(path) else { continue };
        let opts = Options::for_path(std::path::Path::new(path));
        let mut d = decode_with(&raw, &opts);
        let kind = describe(&d.layers, &d.content);
        let mut result = String::new();
        if let Content::Tree(t) = &mut d.content {
            // Unchanged save must be accepted by the verification.
            let same = encode(&d.layers, &Content::Tree(t.clone())).map(|b| {
                let c = decode_with(&b, &opts);
                same_layers(&c.layers, &d.layers) && same_data(&c.content, &Content::Tree(t.clone()))
            });
            result.push_str(&format!("unchanged-ok={} ", same.unwrap_or(false)));
            // Simulated edit: first editable number +1 (or first text).
            let target = t.editable.keys().filter_map(|p| t.view.pointer(p).map(|v| (p.clone(), v.clone()))).find(|(_, v)| v.is_i64());
            let leaves = t.editable.len();
            let edited = target.map(|(p, v)| t.set(&p, Value::from(v.as_i64().unwrap().saturating_add(1))));
            match edited {
                Some(Ok(_)) => {
                    let reread = encode(&d.layers, &d.content).map(|b| decode_with(&b, &opts));
                    let ok = reread.as_ref().is_ok_and(|c| same_layers(&c.layers, &d.layers) && same_data(&c.content, &d.content));
                    result.push_str(&format!("edit-ok={ok} ({leaves} leaves)"));
                    if let Err(e) = &reread {
                        result.push_str(&format!(" ERROR {e}"));
                    }
                    if let (false, Ok(Decoded { content: Content::Tree(c), .. }), Content::Tree(t)) = (ok, &reread, &d.content) {
                        let first_diff = t.editable.keys().find(|p| t.view.pointer(p) != c.view.pointer(p));
                        if let Some(p) = first_diff {
                            result.push_str(&format!(" DIFF {p}: {:?} vs reread {:?}", t.view.pointer(p), c.view.pointer(p)));
                        }
                    }
                }
                Some(Err(e)) => result.push_str(&format!("edit-refused: {e}")),
                None => {}
            }
        }
        *kinds.entry(kind.clone()).or_default() += 1;
        eprintln!("{kind:<45} {result:<40} {path}");
    }
    eprintln!("\nSUMMARY:");
    for (k, n) in kinds {
        eprintln!("  {n:>4}  {k}");
    }
}

/// A small Godot 3 save has only low bytes and plain letters, which makes it valid text.
#[test]
fn a_binary_save_that_is_valid_text_opens() {
    let raw = [&[18, 0, 0, 0, 1, 0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0][..], b"gold", &[2, 0, 0, 0, 90, 0, 0, 0]].concat();
    let d = decode(&raw);
    let Content::Tree(t) = &d.content else { panic!() };
    assert_eq!(*t.view, serde_json::json!({"gold": 90}));
    assert_eq!(encode(&d.layers, &d.content).unwrap(), raw);
}

#[test]
fn js_escape_matches_javascript() {
    // Expected values from JavaScript's escape().
    assert_eq!(js_escape("A-z_0.9*@+/"), "A-z_0.9*@+/");
    assert_eq!(js_escape("é ü{}\""), "%E9%20%FC%7B%7D%22");
    assert_eq!(js_escape("日本"), "%u65E5%u672C");
    assert_eq!(js_escape("😀"), "%uD83D%uDE00");
    assert_eq!(js_unescape("%u65E5%u672C%20x").unwrap(), "日本 x");
    let json = r#"{"name":"Ren","gold":10}"#;
    let raw = js_escape(json);
    let d = decode(raw.as_bytes());
    assert_eq!(d.layers, vec![Layer::JsEscape]);
    assert_eq!(encode(&d.layers, &d.content).unwrap(), raw.as_bytes());
    // And from encodeURIComponent().
    assert_eq!(uri_escape("A-z_0.9*'()~!/ \u{00E9}\u{65E5}"), "A-z_0.9*'()~!%2F%20%C3%A9%E6%97%A5");
    let raw = uri_escape("{\"name\":\"\u{65E5}\u{672C}\",\"gold\":10}");
    let d = decode(raw.as_bytes());
    assert_eq!((d.layers.as_slice(), get_json(&d.content, "/name")), (&[Layer::UriEscape][..], "\u{65E5}\u{672C}".into()));
    assert_eq!(encode(&d.layers, &d.content).unwrap(), raw.as_bytes());
    assert!(uri_unescape("%E6%97").is_none() && uri_unescape("%u65E5").is_none() && uri_unescape("%4").is_none());
}

#[test]
fn game_specific_wrappers() {
    // Slay the Spire: base64(XOR "key"(JSON)).
    let json = br#"{"gold":99,"name":"IRONCLAD"}"#;
    let sts = STANDARD.encode(super::xor_key(json, b"key"));
    let d = decode(sts.as_bytes());
    assert_eq!(d.layers, vec![Layer::Base64, Layer::XorKey("key".into())]);
    assert_eq!(get_json(&d.content, "/gold"), 99);
    assert_eq!(encode(&d.layers, &d.content).unwrap(), sts.as_bytes());
    // Hollow Knight: .NET string of base64 AES-256-ECB JSON.
    let hk = fmt::crypto::hollow_knight_encrypt(br#"{"playerData":{"geo":1200}}"#);
    let d = decode(&hk);
    assert_eq!(d.layers, vec![Layer::HollowKnight]);
    assert_eq!(get_json(&d.content, "/playerData/geo"), 1200);
    assert_eq!(encode(&d.layers, &d.content).unwrap(), hk);
    // Balatro: raw deflate around a Lua table.
    let lua = b"return {[\"dollars\"]=4,[\"name\"]=\"Red Deck\",}";
    let jkr = compress(flate2::write::DeflateEncoder::new(Vec::new(), Compression::default()), lua).unwrap().finish().unwrap();
    let mut opts = Options::default();
    opts.ext = "jkr".into();
    let d = decode_with(&jkr, &opts);
    assert_eq!(d.layers, vec![Layer::Deflate]);
    assert!(matches!(&d.content, Content::Tree(t) if t.view["dollars"] == 4));
}

#[test]
fn evas_envelope_round_trip() {
    let body = b"GVAS\x03\x00\x00\x00 rest of the save".to_vec();
    let raw = wrap(&Layer::Evas, body.clone()).unwrap();
    assert_eq!(&raw[..8], b"EVAS\x01\x00\x00\x00");
    let opts = Options::default();
    let mut ctx = Ctx { opts: &opts, zip_entries: vec![], hint: None, needs: None };
    let (layer, inner) = peel(&raw, &mut ctx, &JsonOnce::new(&raw)).unwrap();
    assert_eq!(layer, Layer::Evas);
    assert_eq!(inner, body);
    let mut bad = raw.clone();
    bad[12] ^= 1;
    assert!(!matches!(peel(&bad, &mut ctx, &JsonOnce::new(&bad)), Some((Layer::Evas, _))));
}

#[test]
fn binary_that_decrypts_to_a_fake_stream_is_not_easy_save_3() {
    // Bytes that decrypt with the default password to something that only starts like a
    // zlib or gzip stream: an ordinary binary save that happens to fit the cipher.
    for head in [&[0x78u8, 0x9C][..], &[0x1F, 0x8B, 8, 0][..]] {
        let mut plain = head.to_vec();
        plain.extend((0..2000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8));
        assert!(!es3_plain(&plain));
        let file = fmt::crypto::es3_encrypt(&plain, fmt::crypto::ES3_DEFAULT_PASSWORD, &[7; 16]).unwrap();
        assert!(!decode(&file).layers.iter().any(|l| matches!(l, Layer::Es3 { .. })), "{head:?}");
    }
    // A real compressed Easy Save 3 file still opens.
    let gz = encode(&[Layer::Gzip], &Content::Json { value: serde_json::json!({"gold": 5}).into(), layout: Layout::Compact }).unwrap();
    assert!(es3_plain(&gz));
}

#[test]
fn new_wrappers_round_trip() {
    let json = br#"{"gold":1500,"name":"Ash"}"#.to_vec();
    for layers in [
        vec![Layer::Zstd],
        vec![Layer::Lz4],
        vec![Layer::Snappy],
        vec![Layer::Xz],
        vec![Layer::Lzma { dict: 1 << 22 }],
        vec![Layer::Bzip2],
        vec![Layer::Utf16 { big_endian: false, bom: true }],
        vec![Layer::Utf16 { big_endian: true, bom: true }],
        vec![Layer::Utf16 { big_endian: false, bom: false }],
        vec![Layer::Xor(0x5A)],
        vec![Layer::Base64Lines { width: 16, crlf: true }],
        vec![Layer::Es3 { password: "password".into(), iv: vec![3; 16] }],
        vec![Layer::Es3 { password: "password".into(), iv: vec![3; 16] }, Layer::Gzip],
    ] {
        let content = Content::Json { value: serde_json::from_slice::<Value>(&json).unwrap().into(), layout: Layout::Compact };
        let bytes = encode(&layers, &content).unwrap();
        let d = decode(&bytes);
        assert!(same_layers(&d.layers, &layers), "{layers:?} detected as {:?}", d.layers);
        assert!(same_data(&d.content, &content), "{layers:?}");
    }
}

#[test]
fn barotrauma_bundle_and_palworld() {
    // Bundle: a gzipped "submarine" plus an XML game session, inside gzip.
    let files = Arc::new(vec![
        ("Sub.sub".to_string(), gz(b"<Submarine/>")),
        ("gamesession.xml".to_string(), b"<Gamesession money=\"100\"/>".to_vec()),
    ]);
    let layers = vec![Layer::Gzip, Layer::FileBundle { files: files.clone(), name: "gamesession.xml".into() }];
    let raw = encode(&layers, &Content::Text("<Gamesession money=\"100\"/>".into())).unwrap();
    let mut d = decode(&raw);
    assert!(same_layers(&d.layers, &layers), "{:?}", d.layers);
    assert_eq!(d.zip_entries, vec!["Sub.sub".to_string(), "gamesession.xml".to_string()]);
    let Content::Tree(t) = &mut d.content else { panic!("expected XML, got {}", d.content.kind()) };
    t.set("/Gamesession/@money", Value::from(99999)).unwrap();
    let again = decode(&encode(&d.layers, &d.content).unwrap());
    let Content::Tree(t2) = &again.content else { panic!() };
    assert_eq!(t2.view.pointer("/Gamesession/@money").unwrap(), 99999);
    // The other file in the bundle is untouched.
    let Layer::FileBundle { files: f2, .. } = &again.layers[1] else { panic!() };
    assert_eq!(f2[0], files[0]);

    // Palworld PlZ (single and double zlib) around arbitrary data.
    for double in [false, true] {
        let content = Content::Binary(b"GVAS-ish payload bytes \x00\x01\x02".to_vec());
        let raw = encode(&[Layer::Palworld { double }], &content).unwrap();
        let d = decode(&raw);
        assert_eq!(d.layers, vec![Layer::Palworld { double }]);
        assert!(same_data(&d.content, &content));
    }
}

#[test]
fn a_huge_size_in_a_palworld_header_does_not_reserve_gigabytes() {
    // Data that doesn't pack, so the old allowance (1032 times the input) is far over the bound.
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let noise: Vec<u8> = (0..64 << 10).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x as u8 }).collect();
    let content = Content::Binary(noise);
    for double in [false, true] {
        let mut raw = encode(&[Layer::Palworld { double }], &content).unwrap();
        for size in [[0xFE, 0xFF, 0xFF, 0xFF], [0, 0, 0, 0x80]] {
            raw[0..4].copy_from_slice(&size);
            let (d, peak) = crate::alloc_count::peak(|| decode(&raw));
            assert!(peak < 32 << 20, "{peak} bytes held for a {} byte file", raw.len());
            assert!(!matches!(d.layers.first(), Some(Layer::Palworld { .. })), "a wrong size is not accepted");
        }
    }
}

#[test]
fn sized_zlib_round_trip() {
    let content = Content::Binary(b"GVAS some unreal save bytes".repeat(20));
    let raw = encode(&[Layer::SizedZlib], &content).unwrap();
    assert_eq!(&raw[..4], &[12, 0, 0, 0]);
    let d = decode(&raw);
    assert_eq!(d.layers, vec![Layer::SizedZlib]);
    assert!(same_data(&d.content, &content));
}

#[test]
fn godot_encrypted_needs_password() {
    let info = crate::fmt::crypto::GodotEnc { password: "hunter2".into(), iv: Some(vec![1; 16]), mode: 1 };
    let bytes = encode(&[Layer::GodotEnc(info)], &Content::Json { value: serde_json::json!({"hp": 5}).into(), layout: Layout::Compact }).unwrap();
    let locked = decode(&bytes);
    assert!(matches!(locked.content, Content::Binary(_)));
    assert!(locked.hint.unwrap().contains("password"));
    let opts = Options { password: Some("hunter2".into()), ..Default::default() };
    let open = decode_with(&bytes, &opts);
    assert!(matches!(open.layers[0], Layer::GodotEnc(_)));
    assert_eq!(get_json(&open.content, "/hp"), 5);
}

fn get_json(c: &Content, ptr: &str) -> Value {
    match c {
        Content::Json { value, .. } => value.pointer(ptr).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// A Paradox `SAV…` archive: binary metadata after the header line, then a zip whose
/// `gamestate` starts with the same metadata. An edit inside the metadata reaches both.
#[test]
fn pdx_sav_archive_round_trip() {
    use zip::write::SimpleFileOptions;
    let id = |n: u16| n.to_le_bytes().to_vec();
    let text = |t: &str| [id(0x000f), (t.len() as u16).to_le_bytes().to_vec(), t.as_bytes().to_vec()].concat();
    let meta = [id(0x3155), id(1), id(3), id(0x058f), id(1), id(0x000c), 9i32.to_le_bytes().to_vec(), id(0x001c), id(1), text("Ada"), id(4)].concat();
    let state = [meta.clone(), id(0x7000), id(1), id(0x0167), 250_000i64.to_le_bytes().to_vec()].concat();
    let mut file = format!("SAV0103aabbccdd{:08x}\n", meta.len()).into_bytes();
    file.extend(&meta);
    let zip_at = file.len();
    let mut start = Cursor::new(file);
    start.set_position(zip_at as u64);
    let mut w = zip::ZipWriter::new(start);
    w.start_file("gamestate", SimpleFileOptions::default()).unwrap();
    w.write_all(&state).unwrap();
    let raw = w.finish().unwrap().into_inner();

    let d = decode_with(&raw, &Options { ext: "ck3".into(), ..Options::default() });
    assert!(matches!(&d.layers[0], Layer::PdxSav { zip_at: z, .. } if *z == zip_at));
    let Content::Tree(mut doc) = d.content else { panic!("not a tree") };
    assert_eq!(doc.kind_name, "Crusader Kings III save (binary)");
    assert_eq!(doc.view["0x7000"], 2.5);
    assert_eq!(encode(&d.layers, &Content::Tree(doc.clone())).map(|b| decode(&b).content.to_bytes().unwrap()).unwrap(), state);
    doc.set("/0x7000", serde_json::json!(7.25)).unwrap();
    doc.set("/meta_data/0x001c", serde_json::json!("Adelaide")).unwrap();
    let out = encode(&d.layers, &Content::Tree(doc)).unwrap();
    let h = fmt::pdxbin::SavHeader::read(&out).unwrap();
    assert_eq!(h.meta_len, meta.len() + 5);
    let back = decode_with(&out, &Options { ext: "ck3".into(), ..Options::default() });
    let Content::Tree(doc) = back.content else { panic!("not a tree") };
    assert_eq!(doc.view["0x7000"], 7.25);
    assert_eq!(doc.view["meta_data"]["0x001c"], "Adelaide");
    // The copy after the header line is the start of the new game state.
    let state = doc.to_bytes().unwrap();
    assert_eq!(&out[h.len..h.len + h.meta_len], &state[..h.meta_len]);
    assert_eq!(&out[h.len + h.meta_len..h.len + h.meta_len + 4], b"PK\x03\x04");
}

#[test]
fn the_fall_opens_the_area_the_party_is_in() {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, len) in [("info", 9), ("preview.png", 9), ("act_mission", 50), ("old_mission", 90_000)] {
        w.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(&vec![b'x'; len]).unwrap();
    }
    let zip = w.finish().unwrap().into_inner();
    assert_eq!(generic_unzip(&zip, &mut Ctx { opts: &Options::default(), zip_entries: vec![], hint: None, needs: None }).unwrap().1.len(), 50);
}

#[test]
fn generic_zip_picks_editable_entry() {
    use zip::write::SimpleFileOptions;
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    w.start_file("thumb.png", SimpleFileOptions::default()).unwrap();
    w.write_all(&[0x89, b'P', b'N', b'G', 0, 1, 2, 3, 250, 251]).unwrap();
    w.start_file("save.json", SimpleFileOptions::default()).unwrap();
    w.write_all(br#"{"gold":5}"#).unwrap();
    let raw = w.finish().unwrap().into_inner();
    let mut d = decode(&raw);
    assert!(matches!(&d.layers[0], Layer::ZipEntry { name, .. } if name == "save.json"));
    assert_eq!(d.zip_entries.len(), 2);
    if let Content::Json { value, .. } = &mut d.content {
        value["gold"] = Value::from(77);
    }
    let out = encode(&d.layers, &d.content).unwrap();
    let again = decode(&out);
    assert_eq!(get_json(&again.content, "/gold"), 77);
    let mut z = zip::ZipArchive::new(Cursor::new(out)).unwrap();
    let mut png = Vec::new();
    z.by_name("thumb.png").unwrap().read_to_end(&mut png).unwrap();
    assert_eq!(png[..4], [0x89, b'P', b'N', b'G'], "other entries kept");
}

#[test]
fn generic_zip_reads_back_from_the_opened_entry() {
    use zip::write::SimpleFileOptions;
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    w.start_file("a.json", SimpleFileOptions::default()).unwrap();
    w.write_all(br#"{"gold":123456789,"name":"long enough"}"#).unwrap();
    w.start_file("b.json", SimpleFileOptions::default()).unwrap();
    w.write_all(br#"{"gold":5,"name":"short"}"#).unwrap();
    let raw = w.finish().unwrap().into_inner();
    let opts = Options::default();
    let mut d = decode_with(&raw, &opts);
    assert!(matches!(&d.layers[0], Layer::ZipEntry { name, .. } if name == "a.json"), "the bigger entry opens");
    if let Content::Json { value, .. } = &mut d.content {
        value["gold"] = Value::from(1);
        value["name"] = Value::from("");
    }
    let out = encode(&d.layers, &d.content).unwrap();
    // a.json is now the smaller entry: picked again by size, b.json would open.
    assert!(matches!(&decode_with(&out, &opts).layers[0], Layer::ZipEntry { name, .. } if name == "b.json"));
    let again = decode_with(&out, &opts.pinned(&d.layers));
    assert!(matches!(&again.layers[0], Layer::ZipEntry { name, .. } if name == "a.json"));
    assert!(verified(&again.content, &d.content));
}

fn gz(data: &[u8]) -> Vec<u8> {
    crate::fmt::zlib::gzip(data, 6)
}

#[test]
fn gzip_with_trailing_data_is_not_unwrapped() {
    // Unwrapping would silently drop the trailing checksum on re-save.
    let mut raw = gz(br#"{"gold":1}"#);
    raw.extend_from_slice(b"CHECKSUM");
    let d = decode(&raw);
    assert!(d.layers.is_empty(), "got layers {:?}", d.layers);
    assert!(matches!(d.content, Content::Binary(ref b) if *b == raw));
}

#[test]
fn multi_member_gzip_is_not_unwrapped() {
    let mut raw = gz(br#"{"a":1}"#);
    raw.extend(gz(br#"{"b":2}"#));
    let d = decode(&raw);
    assert!(d.layers.is_empty());
    assert!(matches!(d.content, Content::Binary(_)));
}

#[test]
fn zlib_with_trailing_data_is_not_unwrapped() {
    let mut raw = crate::fmt::zlib::zlib(br#"{"gold":1}"#, 6);
    raw.extend_from_slice(&[0, 0, 0, 0]);
    assert!(decode(&raw).layers.is_empty());
}

#[test]
fn verification_accepts_text_that_became_json() {
    // Editing a text file into valid JSON changes how it's detected; the bytes still match.
    let edited = Content::Text("{\"a\":1}".into());
    let reread = decode(&encode(&[], &edited).unwrap());
    assert!(matches!(reread.content, Content::Json { .. }));
    assert!(same_data(&reread.content, &edited));
}

#[test]
fn binary_stays_binary() {
    let d = decode(&[0u8, 1, 2, 255, 0, 7]);
    assert!(d.layers.is_empty());
    assert!(matches!(d.content, Content::Binary(_)));
}

#[test]
fn text_stays_text() {
    let d = decode(b"[Player]\ngold=100\n");
    assert!(matches!(d.content, Content::Text(_)));
}

#[test]
fn empty_and_damaged_files_say_why() {
    crate::i18n::set(Some("en"));
    let opts = |name: &str| Options::for_path(std::path::Path::new(name));
    let empty = decode_with(&[], &opts("slot1.sav"));
    assert!(empty.hint.is_some_and(|h| h.contains("0 bytes")));
    let cut = decode_with(b"{\"gold\": 12,\n \"name\": \"x\"", &opts("save.json"));
    assert!(matches!(cut.content, Content::Text(_)));
    assert!(cut.hint.is_some_and(|h| h.contains("line 2")));
    // Plain text that was never meant to be JSON gets no such note.
    assert!(decode_with(b"[Player]\ngold=100\n", &opts("save.ini")).hint.is_none());
    assert!(decode_with(b"{\"gold\": 12}", &opts("save.json")).hint.is_none());
}

#[test]
fn old_terraria_files_say_how_to_update_them() {
    crate::i18n::set(Some("en"));
    let file = |version: i32, kind: u8| {
        let mut d = version.to_le_bytes().to_vec();
        d.extend(b"relogic");
        d.push(kind);
        d.extend([0x5a; 120]);
        d
    };
    let opts = Options::for_path(std::path::Path::new("Builder.wld"));
    let world = decode_with(&file(184, 2), &opts);
    assert!(matches!(world.content, Content::Binary(_)));
    assert!(world.hint.is_some_and(|h| h.contains("world") && h.contains("184")));
    assert!(fmt::terraria::old_version_hint(&file(184, 3)).is_some_and(|h| h.contains("player") && h.contains("184")));
    assert!(fmt::terraria::old_version_hint(&file(279, 3)).is_none(), "1.4 files open on the screen");
    assert!(fmt::terraria::old_version_hint(&file(230, 2)).is_none());
    assert!(fmt::terraria::old_version_hint(&file(192, 7)).is_none());
}

/// The company's money can be changed; how many of an item it may hold isn't known.
#[test]
fn troubleshooter_item_counts_are_only_shown() {
    let path = std::env::temp_dir().join(format!("company_test_{}.sqlite", std::process::id()));
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute_batch(
            "CREATE TABLE company (companyID INTEGER PRIMARY KEY, Vill INTEGER);
                 CREATE TABLE item (itemID INTEGER PRIMARY KEY, itemType TEXT, itemCount INTEGER);
                 CREATE TABLE masteryMaster (masterIndex INTEGER PRIMARY KEY, masterName TEXT);
                 INSERT INTO company VALUES (1, 500);
                 INSERT INTO item VALUES (1, 'MetalPart', 20);
                 INSERT INTO masteryMaster VALUES (1, 'Any');",
        )
        .unwrap();
    }
    let raw = std::fs::read(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    let d = decode(&raw);
    let Content::Tree(t) = &d.content else { panic!("expected the database, got {}", d.content.kind()) };
    assert_eq!(t.view.pointer("/item/0/itemCount"), Some(&serde_json::json!(20)));
    assert!(!t.editable.contains_key("/item/0/itemCount"));
    let mut t = t.clone();
    t.set("/company/0/Vill", serde_json::json!(900)).unwrap();
    let back = decode(&encode(&d.layers, &Content::Tree(t)).unwrap());
    let Content::Tree(back) = &back.content else { panic!("expected the database") };
    assert_eq!(back.view.pointer("/company/0/Vill"), Some(&serde_json::json!(900)));
}
