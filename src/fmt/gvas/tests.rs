//! Tests of the Unreal save reader.

use super::*;
use crate::fmt::gvas_items::{LIES_OF_P, LIES_OF_P_ADD};

#[test]
fn easy_multi_save_player() {
    let ints = |list: &[(&str, i32)]| {
        let mut v: Vec<u8> = list.iter().flat_map(|(n, x)| prop(n, "IntProperty", &[], &x.to_le_bytes(), false)).collect();
        v.extend(prop("Title", "StrProperty", &[], &fs("Ada"), false));
        v.extend(fs("None"));
        v
    };
    let sized = |v: Vec<u8>| [&(v.len() as u32).to_le_bytes()[..], &v].concat();
    let me = sized([ints(&[("CrimeRate", 7)]), vec![0; 4]].concat());
    let part = |name: &str, v: Vec<u8>| [sized(name.as_bytes().to_vec()), vec![9; 40], sized(v)].concat();
    let body = [
        vec![5; 44], me, 2u32.to_le_bytes().to_vec(),
        part("Kdudk", ints(&[("Current Level", 3)])), part("Rs`sr", ints(&[("Rank", 1)])),
        vec![0; 8], fs("/Game/Maps/World"),
    ]
    .concat();
    let d = sized(body);
    let mut t = parse_multi_save(&d).unwrap();
    assert_eq!((&t.view["CrimeRate"], &t.view["Level"]["Current Level"], &t.view["Stats"]["Rank"]), (&json!(7), &json!(3), &json!(1)));
    assert_eq!(t.to_bytes().unwrap(), d);
    t.set("/Level/Current Level", json!(50)).unwrap();
    t.set("/Level/Title", json!("Ada Lovelace")).unwrap();
    let out = t.to_bytes().unwrap();
    let back = parse_multi_save(&out).unwrap();
    assert_eq!((out.len(), &back.view["Level"]["Current Level"], &back.view["Level"]["Title"]), (d.len() + 9, &json!(50), &json!("Ada Lovelace")));
    assert_eq!(back.view["Stats"], t.view["Stats"]);
    for i in 0..d.len() {
        assert!(parse_multi_save(&d[..i]).is_err());
        let mut bad = d.clone();
        bad[i] ^= 0x41;
        let _ = parse_multi_save(&bad);
    }
}

/// Unreal 5: places in doubles, and a second set for the body the player moves.
#[test]
fn easy_multi_save_player_and_body() {
    let ints = |list: &[(&str, i32)]| {
        let mut v: Vec<u8> = list.iter().flat_map(|(n, x)| prop(n, "IntProperty", &[], &x.to_le_bytes(), false)).collect();
        v.extend(fs("None"));
        v
    };
    let sized = |v: Vec<u8>| [&(v.len() as u32).to_le_bytes()[..], &v].concat();
    let part = |name: &str, v: Vec<u8>| [sized(name.as_bytes().to_vec()), vec![9; 80], sized(v)].concat();
    let one = 1u32.to_le_bytes().to_vec();
    let body = [
        vec![5; 24], sized([ints(&[("Money", 7)]), vec![0; 8]].concat()), one.clone(), part("Kdudk", ints(&[("Current", 3)])),
        vec![6; 48], sized(ints(&[("Look", 1)])), one, part("Gd`ksg", ints(&[("Now", 80)])),
        vec![0; 8], fs("/Game/Levels/World"),
    ]
    .concat();
    let d = sized(body);
    let mut t = parse_multi_save(&d).unwrap();
    assert_eq!((&t.view["Level"]["Current"], &t.view["Body"]["Look"], &t.view["Body"]["Health"]["Now"]), (&json!(3), &json!(1), &json!(80)));
    assert_eq!(t.to_bytes().unwrap(), d);
    t.set("/Body/Health/Now", json!(100)).unwrap();
    let back = parse_multi_save(&t.to_bytes().unwrap()).unwrap();
    assert_eq!((&back.view["Body"]["Health"]["Now"], &back.view["Money"]), (&json!(100), &json!(7)));
    // The other files are one list behind its own size.
    let list = sized(sized(ints(&[("Slots", 4), ("Days", 12), ("Hours", 5), ("Minutes", 30)])));
    let t = parse_multi_save(&list).unwrap();
    assert_eq!((t.to_bytes().unwrap(), &t.view["Days"]), (list, &json!(12)));
}

/// Doubling this length wraps to nothing where a size has 32 bits, as it does in a browser.
#[test]
fn a_text_length_too_big_to_double_is_refused() {
    let mut d = i32::MIN.to_le_bytes().to_vec();
    d.extend([0; 16]);
    for n in [i32::MIN, i32::MIN + 1, -(1 << 30), i32::MAX] {
        d[..4].copy_from_slice(&n.to_le_bytes());
        let stopped = std::cell::Cell::new(None);
        let mut p = P::new(&d, 0, &stopped);
        assert!(p.fstring().is_err(), "{n}");
    }
}

fn fs(s: &str) -> Vec<u8> {
    fstring_bytes(s)
}

/// Property header + tag data + value. `tag` goes between size/index and the guid byte.
fn prop(name: &str, ty: &str, tag: &[u8], value: &[u8], value_in_tag: bool) -> Vec<u8> {
    let mut v = fs(name);
    v.extend(fs(ty));
    v.extend((if value_in_tag { 0 } else { value.len() as i32 }).to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(tag);
    if value_in_tag {
        v.extend(value);
    }
    v.push(0); // no property guid
    if !value_in_tag {
        v.extend(value);
    }
    v
}

/// A Palworld world with one Pal: level 5, one passive, and no rank, talents or souls
/// (left out, as the game does for defaults). `early`: the pre-0.2 `IntProperty` layout.
fn pal_world(early: bool) -> Vec<u8> {
    let mut v = b"GVAS".to_vec();
    v.extend(3i32.to_le_bytes());
    v.extend(522i32.to_le_bytes());
    v.extend(1009i32.to_le_bytes());
    v.extend([5, 0, 1, 0, 1, 0, 1, 2, 3, 4]);
    v.extend(fs("++UE5+Release-5.1"));
    v.extend(3i32.to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(fs("/Script/Pal.PalWorldSaveGame"));
    let guid = |name: &str, b: u8| {
        let mut tag = fs("Guid");
        tag.extend([0u8; 16]);
        prop(name, "StructProperty", &tag, &[b; 16], false)
    };
    let mut sp = prop("CharacterID", "NameProperty", &[], &fs("SheepBall"), false);
    sp.extend(prop("IsPlayer", "BoolProperty", &[], &[0], true));
    if early {
        sp.extend(prop("Level", "IntProperty", &[], &5i32.to_le_bytes(), false));
    } else {
        sp.extend(prop("Level", "ByteProperty", &fs("None"), &[5], false));
    }
    let mut list = 1i32.to_le_bytes().to_vec();
    list.extend(fs("Legend"));
    sp.extend(prop("PassiveSkillList", "ArrayProperty", &fs("NameProperty"), &list, false));
    sp.extend(fs("None"));
    let mut tag = fs("PalIndividualCharacterSaveParameter");
    tag.extend([0u8; 16]);
    let mut raw = prop("SaveParameter", "StructProperty", &tag, &sp, false);
    raw.extend(fs("None"));
    raw.extend([0u8; 4]);
    raw.extend([7u8; 16]);
    let mut bytes = (raw.len() as i32).to_le_bytes().to_vec();
    bytes.extend(&raw);
    let mut entry = guid("PlayerUId", 0);
    entry.extend(guid("InstanceId", 9));
    entry.extend(fs("None"));
    entry.extend(prop("RawData", "ArrayProperty", &fs("ByteProperty"), &bytes, false));
    entry.extend(fs("None"));
    let mut map = 0i32.to_le_bytes().to_vec();
    map.extend(1i32.to_le_bytes());
    map.extend(entry);
    let mut mtag = fs("StructProperty");
    mtag.extend(fs("StructProperty"));
    let mut world = prop("CharacterSaveParameterMap", "MapProperty", &mtag, &map, false);
    world.extend(fs("None"));
    let mut wtag = fs("PalWorldSaveData");
    wtag.extend([0u8; 16]);
    v.extend(prop("worldSaveData", "StructProperty", &wtag, &world, false));
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    v
}

/// A struct array property (UE 4 layout) of `n` property-list elements of type `st`.
fn struct_array(name: &str, st: &str, elems: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = elems.concat();
    let mut v = (elems.len() as i32).to_le_bytes().to_vec();
    v.extend(fs(name));
    v.extend(fs("StructProperty"));
    v.extend((body.len() as i32).to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(fs(st));
    v.extend([0u8; 16]);
    v.push(0);
    v.extend(body);
    prop(name, "ArrayProperty", &fs("StructProperty"), &v, false)
}

/// A Lies of P character that carries one item and keeps another in the storage box.
fn puppet_save() -> Vec<u8> {
    let mut v = b"GVAS".to_vec();
    v.extend([3i32, 522, 1009].iter().flat_map(|n| n.to_le_bytes()));
    v.extend([5, 0, 1, 0, 1, 0, 1, 2, 3, 4]);
    v.extend(fs("++UE4+Release-4.27"));
    v.extend([3i32, 0].iter().flat_map(|n| n.to_le_bytes()));
    v.extend(fs("/Script/LiesofP.LCharacterSaveGame"));
    let int = |name: &str, n: i32| prop(name, "IntProperty", &[], &n.to_le_bytes(), false);
    let name = |name: &str, s: &str| prop(name, "NameProperty", &[], &fs(s), false);
    let entry = |unique: i32, id: &str, count: i32| {
        let slot = prop("EquipItemSlotType", "EnumProperty", &fs("ELEquipSlotType"), &fs("ELEquipSlotType::E_AMULET_1"), false);
        let parts = [
            int("UniqueId", unique), int("UniqueId_ComplexUnit", -1), name("FirstCodeName", id), name("SecondCodeName", "None"),
            prop("bIsWeapon", "BoolProperty", &[], &[0], true), slot, int("UseItemSlotIndexFirst", 2), int("UseItemSlotIndexSecond", -1),
            int("Count", count), int("CurrentInfoNoticeCount", 0), int("ReinforceLevel", 3), int("SecondReinforceLevel", 0),
            prop("bRechargedPulse", "BoolProperty", &[], &[0], true), int("PulseRechargedCount", 0), fs("None"),
        ];
        parts.concat()
    };
    let object = |name: &str, ty: &str, inside: Vec<u8>| {
        let mut tag = fs(ty);
        tag.extend([0u8; 16]);
        prop(name, "StructProperty", &tag, &[inside, fs("None")].concat(), false)
    };
    let lists = [
        struct_array("PlayerItems", "LItemSaveData", &[entry(5, "Consume_Grinder_1", 2)]),
        struct_array("LockerItems", "LItemSaveData", &[entry(41, LIES_OF_P_ADD[0].2[0], 1)]),
    ];
    let items = object("CharacterItem", "LCharacterItemSaveData", lists.concat());
    v.extend(object("CharacterSaveData", "LCharacterSaveData", items));
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    v
}

#[test]
fn items_join_the_inventory() {
    use crate::formats::{verified, Content};
    let save = puppet_save();
    let mut t = parse(&save).unwrap();
    let shown = |id: &str| LIES_OF_P[LIES_OF_P.binary_search_by(|n| n.0.as_bytes().cmp(id.as_bytes())).unwrap()].1;
    let ((_, _, amulets), (_, most, supplies)) = (LIES_OF_P_ADD[0], LIES_OF_P_ADD[3]);
    // What is in the storage box is owned too.
    assert!(t.view.pointer(&child("/Add items/Amulets", shown(amulets[0]))).is_none());
    let (a, b) = (child("/Add items/Amulets", shown(amulets[1])), child("/Add items/Consumables", shown(supplies[0])));
    assert!(t.set(&b, Value::from(most + 1)).is_err());
    assert!(t.set(&a, Value::from(1)).is_err());
    t.set(&a, Value::Bool(true)).unwrap();
    t.set(&b, Value::from(4)).unwrap();
    let out = t.to_bytes().unwrap();
    let back = parse(&out).unwrap();
    let list = back.view.pointer("/CharacterSaveData/CharacterItem/PlayerItems").and_then(Value::as_array).unwrap();
    assert_eq!(list.len(), 3);
    let mut got: Vec<_> = list[1..].iter().map(|e| (e["FirstCodeName"].as_str().unwrap(), e["Count"].as_i64().unwrap(), e["UniqueId"].as_i64().unwrap())).collect();
    got.sort_by_key(|g| g.1);
    assert_eq!((got[0].0, got[0].1, got[1].0, got[1].1), (amulets[1], 1, supplies[0], 4));
    let mut numbers = [got[0].2, got[1].2];
    numbers.sort();
    assert_eq!(numbers, [42, 43], "each new entry has a number of its own");
    for e in &list[1..] {
        assert_eq!((e["EquipItemSlotType"].as_str(), e["ReinforceLevel"].as_i64(), e["UseItemSlotIndexFirst"].as_i64()), (Some("ELEquipSlotType::E_NONE"), Some(0), Some(-1)));
    }
    let tree = |t: &TreeDoc| Content::Tree(Box::new(t.clone()));
    assert!(verified(&tree(&back), &tree(&t)));
    // The unchanged file isn't what was asked for, nor is one with another item in it.
    assert!(!verified(&tree(&parse(&save).unwrap()), &tree(&t)));
    let mut other = parse(&save).unwrap();
    other.set(&child("/Add items/Amulets", shown(amulets[2])), Value::Bool(true)).unwrap();
    other.set(&b, Value::from(4)).unwrap();
    assert!(!verified(&tree(&parse(&other.to_bytes().unwrap()).unwrap()), &tree(&t)));
}

/// The start of an Unreal 4.26 save of this class.
fn header(class: &str) -> Vec<u8> {
    let mut save = b"GVAS".to_vec();
    save.extend([3i32, 522, 1009].iter().flat_map(|n| n.to_le_bytes()));
    save.extend([4, 0, 26, 0, 0, 0, 1, 2, 3, 4]);
    save.extend(fs("++UE4+Release-4.26"));
    save.extend([3i32, 0].iter().flat_map(|n| n.to_le_bytes()));
    save.extend(fs(class));
    save
}

#[test]
fn numbers_join_their_lists() {
    let object = |name: &str, inside: Vec<u8>| {
        let mut tag = fs("Data");
        tag.extend([0u8; 16]);
        prop(name, "StructProperty", &tag, &[inside, fs("None")].concat(), false)
    };
    let mut save = header("/Script/Ghostrunner.GhostrunnerSaveGameBase");
    let swords: Vec<u8> = [2i32, 0, 15].iter().flat_map(|n| n.to_le_bytes()).collect();
    save.extend(object("Swords", prop("UnlockedList", "ArrayProperty", &fs("IntProperty"), &swords, false)));
    save.extend(object("Collectibles", prop("CollectedStoryItems", "ArrayProperty", &fs("EnumProperty"), &0i32.to_le_bytes(), false)));
    save.extend(fs("None"));
    save.extend(0i32.to_le_bytes());

    let mut t = parse(&save).unwrap();
    assert!(t.view.pointer("/Add items/Swords/Seisouken").is_none());
    for p in ["Swords/Yama", "Artifacts/Coffee"] {
        t.set(&format!("/Add items/{p}"), Value::Bool(true)).unwrap();
    }
    let back = parse(&t.to_bytes().unwrap()).unwrap();
    assert_eq!(back.view.pointer("/Swords/UnlockedList"), Some(&serde_json::json!([0, 15, 4])));
    assert_eq!(back.view.pointer("/Collectibles/CollectedStoryItems"), Some(&serde_json::json!(["ECollectibleStoryItem::Coffee"])));
    let tree = |t: &TreeDoc| crate::formats::Content::Tree(Box::new(t.clone()));
    assert!(crate::formats::verified(&tree(&back), &tree(&t)));
}

#[test]
fn names_join_their_lists() {
    use crate::formats::{verified, Content};
    let mut save = header("/Script/Zenith.SaveData");
    let names = |name: &str, ids: &[&str]| {
        let mut v = (ids.len() as i32).to_le_bytes().to_vec();
        v.extend(ids.iter().flat_map(|i| fs(i)));
        prop(name, "ArrayProperty", &fs("NameProperty"), &v, false)
    };
    let object = |name: &str, inside: Vec<u8>| {
        let mut tag = fs("Data");
        tag.extend([0u8; 16]);
        prop(name, "StructProperty", &tag, &[inside, fs("None")].concat(), false)
    };
    // The save has no list of abilities, so none are offered.
    let lists = [names("ItemSpirits", &["s5000"]), names("ItemPassives", &[])].concat();
    save.extend(object("Player", object("Inventory", lists)));
    save.extend(fs("None"));
    save.extend(0i32.to_le_bytes());

    let mut t = parse(&save).unwrap();
    assert!(t.view.pointer("/Add items/Spirits/Umbral Knight").is_none());
    assert!(t.view.pointer("/Add items/Abilities").is_none());
    let (ulv, ring) = ("/Add items/Spirits/Ulv, the Mad Knight", "/Add items/Relics/Fretia's Ring");
    assert!(t.set(ulv, Value::from(1)).is_err());
    t.set(ulv, Value::Bool(true)).unwrap();
    t.set(ring, Value::Bool(true)).unwrap();
    let back = parse(&t.to_bytes().unwrap()).unwrap();
    assert_eq!(back.view.pointer("/Player/Inventory/ItemSpirits"), Some(&serde_json::json!(["s5000", "s5070"])));
    assert_eq!(back.view.pointer("/Player/Inventory/ItemPassives"), Some(&serde_json::json!(["i_passive_parry"])));
    let tree = |t: &TreeDoc| Content::Tree(Box::new(t.clone()));
    assert!(verified(&tree(&back), &tree(&t)));
    assert!(!verified(&tree(&parse(&save).unwrap()), &tree(&t)));
    // Left alone, the file is written as it was; another game's lists aren't offered.
    assert_eq!(parse(&save).unwrap().to_bytes().unwrap(), save);
    let at = crate::fmt::find_bytes(&save, b"s5000").unwrap();
    let mut other = save.clone();
    other[at] = b'x';
    assert!(parse(&other).unwrap().view.get("Add items").is_none());
}

/// A Goat Simulator 3 save that owns this gear.
pub(crate) fn goat(gear: &[&str]) -> Vec<u8> {
    let mut save = header("/Script/Goat2.GGSaveGame");
    let mut v = (gear.len() as i32).to_le_bytes().to_vec();
    v.extend(gear.iter().flat_map(|g| fs(g)));
    save.extend(prop("UnlockedGoatGear", "ArrayProperty", &fs("StrProperty"), &v, false));
    save.extend(fs("None"));
    save.extend(0i32.to_le_bytes());
    save
}

#[test]
fn goat_gear_joins_its_list() {
    let save = goat(&["gear_back_batwings"]);
    let mut t = parse(&save).unwrap();
    assert!(t.view.pointer("/Add items/Gear/Back: bat wings").is_none());
    t.set("/Add items/Gear/Back: bindle", Value::Bool(true)).unwrap();
    let back = parse(&t.to_bytes().unwrap()).unwrap();
    assert_eq!(back.view.pointer("/UnlockedGoatGear"), Some(&serde_json::json!(["gear_back_batwings", "gear_back_bindle"])));
}

/// One world character's map entry: `player` or a Pal, with the parts a real one carries that
/// the world screen never shows (moves, health, a block of other data `blob` bytes long).
fn world_character(i: usize, player: bool, blob: usize) -> Vec<u8> {
    let guid = |name: &str, b: [u8; 16]| {
        let mut tag = fs("Guid");
        tag.extend([0u8; 16]);
        prop(name, "StructProperty", &tag, &b, false)
    };
    let mut id = [0u8; 16];
    id[..8].copy_from_slice(&(i as u64).to_le_bytes());
    let mut sp = Vec::new();
    if player {
        sp.extend(prop("IsPlayer", "BoolProperty", &[], &[1], true));
        sp.extend(prop("NickName", "StrProperty", &[], &fs("Player"), false));
    } else {
        sp.extend(prop("CharacterID", "NameProperty", &[], &fs("SheepBall"), false));
    }
    sp.extend(prop("Level", "ByteProperty", &fs("None"), &[(i % 50 + 1) as u8], false));
    sp.extend(prop("Exp", "Int64Property", &[], &(i as i64 * 10).to_le_bytes(), false));
    sp.extend(prop("Gender", "EnumProperty", &fs("EPalGenderType"), &fs("EPalGenderType::Female"), false));
    let mut hp = fs("FixedPoint64");
    hp.extend([0u8; 16]);
    sp.extend(prop("Hp", "StructProperty", &hp, &(-3i64).to_le_bytes(), false));
    let mut moves = 5i32.to_le_bytes().to_vec();
    (0..5).for_each(|m| moves.extend(fs(&format!("EPalWazaID::Move{m}"))));
    sp.extend(prop("MasteredWaza", "ArrayProperty", &fs("EnumProperty"), &moves, false));
    let mut other = (blob as i32).to_le_bytes().to_vec();
    other.extend(vec![3u8; blob]);
    sp.extend(prop("OtherData", "ArrayProperty", &fs("ByteProperty"), &other, false));
    let stat = |n: &str| {
        let mut e = prop("StatusName", "NameProperty", &[], &fs(n), false);
        e.extend(prop("StatusPoint", "IntProperty", &[], &2i32.to_le_bytes(), false));
        e.extend(fs("None"));
        e
    };
    sp.extend(struct_array("GotStatusPointList", "PalGotStatusPoint", &[stat("最大HP"), stat("最大SP"), stat("攻撃力")]));
    let mut list = 1i32.to_le_bytes().to_vec();
    list.extend(fs("Legend"));
    sp.extend(prop("PassiveSkillList", "ArrayProperty", &fs("NameProperty"), &list, false));
    sp.extend(fs("None"));
    let mut tag = fs("PalIndividualCharacterSaveParameter");
    tag.extend([0u8; 16]);
    let mut raw = prop("SaveParameter", "StructProperty", &tag, &sp, false);
    raw.extend(fs("None"));
    raw.extend([0u8; 4]);
    raw.extend([7u8; 16]);
    let mut bytes = (raw.len() as i32).to_le_bytes().to_vec();
    bytes.extend(&raw);
    let mut entry = guid("PlayerUId", [0; 16]);
    entry.extend(guid("InstanceId", id));
    entry.extend(fs("None"));
    entry.extend(prop("RawData", "ArrayProperty", &fs("ByteProperty"), &bytes, false));
    entry.extend(fs("None"));
    entry
}

/// A world of `players` players and `pals` Pals, whose other world data (buildings, items)
/// is `rest` bytes.
pub(crate) fn big_world(players: usize, pals: usize, blob: usize, rest: usize) -> Vec<u8> {
    let mut v = b"GVAS".to_vec();
    v.extend(3i32.to_le_bytes());
    v.extend(522i32.to_le_bytes());
    v.extend(1009i32.to_le_bytes());
    v.extend([5, 0, 1, 0, 1, 0, 1, 2, 3, 4]);
    v.extend(fs("++UE5+Release-5.1"));
    v.extend(3i32.to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(fs("/Script/Pal.PalWorldSaveGame"));
    let mut map = 0i32.to_le_bytes().to_vec();
    map.extend(((players + pals) as i32).to_le_bytes());
    (0..players + pals).for_each(|i| map.extend(world_character(i, i < players, blob)));
    let mut mtag = fs("StructProperty");
    mtag.extend(fs("StructProperty"));
    let mut world = prop("CharacterSaveParameterMap", "MapProperty", &mtag, &map, false);
    let mut items = (rest as i32).to_le_bytes().to_vec();
    items.extend((0..rest).map(|i| (i * 7 % 251) as u8));
    world.extend(prop("MapObjectSaveData", "ArrayProperty", &fs("ByteProperty"), &items, false));
    world.extend(fs("None"));
    let mut wtag = fs("PalWorldSaveData");
    wtag.extend([0u8; 16]);
    v.extend(prop("worldSaveData", "StructProperty", &wtag, &world, false));
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    v
}

#[test]
fn a_reference_to_an_asset_reads_as_its_path() {
    let mut v = b"GVAS".to_vec();
    v.extend(2i32.to_le_bytes());
    v.extend(522i32.to_le_bytes());
    v.extend([4, 0, 27, 0, 2, 0, 1, 2, 3, 4]);
    v.extend(fs("++UE4+Release-4.27"));
    v.extend(3i32.to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(fs("/Script/Game.SaveGame"));
    let mut tag = fs("SoftObjectPath");
    tag.extend([0u8; 16]);
    for (name, parts) in [("Old", &["/Game/Coin.Coin", ""][..]), ("New", &["/Game/Coin", "Coin", "Side"])] {
        let path: Vec<u8> = parts.iter().flat_map(|p| if p.is_empty() { 0i32.to_le_bytes().to_vec() } else { fs(p) }).collect();
        v.extend(prop(name, "StructProperty", &tag, &path, false));
    }
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    let t = parse(&v).unwrap();
    assert_eq!(t.view["Old"], "/Game/Coin.Coin");
    assert_eq!(t.view["New"], "/Game/Coin.Coin:Side");
    assert!(!t.editable.contains_key("/Old"));
}

/// A long byte array (here 2 MB, as a damaged packed save would leave) is kept as bytes, not
/// listed one value per byte: the file opens holding a few times its size.
#[test]
fn a_long_byte_array_is_not_listed_byte_by_byte() {
    let mut v = b"GVAS".to_vec();
    v.extend(3i32.to_le_bytes());
    v.extend(522i32.to_le_bytes());
    v.extend(1009i32.to_le_bytes());
    v.extend([5, 0, 1, 0, 1, 0, 1, 2, 3, 4]);
    v.extend(fs("++UE5+Release-5.1"));
    v.extend(3i32.to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(fs("/Script/Game.SaveGame"));
    let blob: Vec<u8> = (0..2 << 20).map(|i: u32| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
    let mut value = (blob.len() as i32).to_le_bytes().to_vec();
    value.extend(&blob);
    v.extend(prop("Blob", "ArrayProperty", &fs("ByteProperty"), &value, false));
    v.extend(prop("Small", "ArrayProperty", &fs("ByteProperty"), &[3, 0, 0, 0, 1, 2, 3], false));
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    let copy = v.clone();
    let (t, peak) = crate::alloc_count::peak(|| parse_owned(copy).ok().expect("opens"));
    assert!(peak < 8 * v.len(), "held {} MB for a {} MB file", peak >> 20, v.len() >> 20);
    assert_eq!(t.view.pointer("/Blob").and_then(Value::as_str), Some("<2097152 bytes>"));
    assert_eq!(t.view.pointer("/Small").and_then(Value::as_array).map(Vec::len), Some(3));
    assert_eq!(t.to_bytes().unwrap(), v, "unchanged writes back the same");
}

/// A list of two million numbers (or a damaged count that claims one) is kept as it is, not
/// listed as editable values that take a hundred times the file's size.
#[test]
fn a_very_long_number_list_is_not_listed_one_by_one() {
    let mut v = b"GVAS".to_vec();
    v.extend(3i32.to_le_bytes());
    v.extend(522i32.to_le_bytes());
    v.extend(1009i32.to_le_bytes());
    v.extend([5, 0, 1, 0, 1, 0, 1, 2, 3, 4]);
    v.extend(fs("++UE5+Release-5.1"));
    v.extend(3i32.to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(fs("/Script/Game.SaveGame"));
    let n = 2_000_000usize;
    let mut value = (n as i32).to_le_bytes().to_vec();
    value.extend((0..n as u32).flat_map(|i| i.to_le_bytes()));
    v.extend(prop("Big", "ArrayProperty", &fs("IntProperty"), &value, false));
    v.extend(prop("Few", "ArrayProperty", &fs("IntProperty"), &[2, 0, 0, 0, 7, 0, 0, 0, 8, 0, 0, 0], false));
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    let copy = v.clone();
    let (t, peak) = crate::alloc_count::peak(|| parse_owned(copy).ok().expect("opens"));
    assert!(peak < 4 * v.len(), "held {} MB for a {} MB file", peak >> 20, v.len() >> 20);
    assert_eq!(t.view.pointer("/Big").and_then(Value::as_str), Some("<2000000 values>"));
    assert_eq!(t.view.pointer("/Few/1"), Some(&Value::from(8)));
    assert_eq!(t.to_bytes().unwrap(), v, "unchanged writes back the same");
}

/// A world of thousands of Pals opens holding no more than twice its size besides the save
/// itself (which the reader keeps without a copy): under three times in all. Its make-up is a
/// public 270 MB world's, scaled down: about 2.9 KB per character and nearly three times as
/// much other world data as characters.
#[test]
fn a_big_palworld_world_opens_within_its_memory_bound() {
    let raw = big_world(3, 5_000, 2_000, 40 << 20);
    let len = raw.len();
    let copy = raw.clone();
    let (t, peak) = crate::alloc_count::peak(|| parse_owned(copy).ok().expect("opens"));
    assert!(peak < 2 * len, "held {} MB for a {} MB world", peak >> 20, len >> 20);
    let map = t.view.pointer("/worldSaveData/CharacterSaveParameterMap").and_then(Value::as_object).unwrap();
    assert_eq!(map.len(), 5_003);
    let players: Vec<&Value> = map.values().filter(|c| c.pointer("/RawData/SaveParameter/IsPlayer") == Some(&Value::Bool(true))).collect();
    assert_eq!(players.len(), 3);
    assert!(players[0].pointer("/RawData/SaveParameter/GotStatusPointList/2/StatusPoint").is_some(), "a player's stat points are read");
    let pal = map.values().next_back().unwrap().pointer("/RawData/SaveParameter").unwrap();
    for (k, read) in [("Level", true), ("Gender", true), ("PassiveSkillList", true), ("Rank", true), ("GotStatusPointList", false), ("MasteredWaza", false), ("OtherData", false), ("Hp", false)] {
        assert_eq!(pal.get(k).is_some(), read, "{k}");
    }
    // An edit changes only its own bytes and the sizes around it.
    let key = map.keys().next_back().unwrap().clone();
    let p = format!("/worldSaveData/CharacterSaveParameterMap/{}/RawData/SaveParameter", crate::tree::esc(&key));
    let mut t = t;
    assert_eq!(t.to_bytes().unwrap(), raw, "unchanged writes back the same");
    t.set(&format!("{p}/Level"), Value::from(44)).unwrap();
    t.set(&format!("{p}/Rank"), Value::from(3)).unwrap();
    let out = t.to_bytes().unwrap();
    let back = parse(&out).unwrap();
    assert_eq!(back.view.pointer(&format!("{p}/Level")), Some(&Value::from(44)));
    assert_eq!(back.view.pointer(&format!("{p}/Rank")), Some(&Value::from(3)));
    assert_eq!(out[out.len() - (40 << 20)..], raw[raw.len() - (40 << 20)..], "the rest of the world is untouched");
}

/// A world too big for the memory budget keeps its characters as bytes, the world screen
/// still opens (to say so), and the file writes back unchanged.
#[test]
fn a_world_too_big_for_memory_keeps_its_characters_as_bytes() {
    let raw = big_world(1, 3_000, 16, 1 << 20);
    let t = crate::memory::with_most_values(2_000, || parse(&raw));
    let t = t.expect("opens with the characters as bytes");
    assert!(t.view.pointer("/worldSaveData/CharacterSaveParameterMap").is_some_and(Value::is_string));
    assert!(matches!(crate::game_ui::detect(&t.kind_name, &t.view), Some(crate::game_ui::Game::PalworldWorld)), "the world screen says why");
    assert_eq!(t.to_bytes().unwrap(), raw);
}

/// A value that isn't what its type says (an 8-byte struct read as properties) fails at
/// its own end: its first bytes taken as a text length must not read the rest of the file.
#[test]
fn a_misread_value_stops_at_its_own_end() {
    let tail: Vec<u8> = (0..4_000_000u32).map(|i| (i % 251) as u8).collect();
    let mut body = Vec::new();
    let mut tag = fs("FixedPoint64");
    tag.extend([0u8; 16]);
    // Read as a name, these bytes are a UTF-16 length reaching far into the text after.
    body.extend(prop("Hp", "StructProperty", &tag, &[0x00, 0x00, 0xF0, 0xFF, 0, 0, 0, 0], false));
    // A type this reader doesn't know: kept as bytes, so the tree itself costs next to nothing.
    body.extend(prop("Blob", "MysteryProperty", &[], &tail, false));
    let mut v = b"GVAS".to_vec();
    v.extend(2i32.to_le_bytes());
    v.extend(522i32.to_le_bytes());
    v.extend([4, 0, 27, 0, 2, 0, 1, 2, 3, 4]);
    v.extend(fs("++UE4+Release-4.27"));
    v.extend(3i32.to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(fs("/Script/MyGame.MySaveGame"));
    v.extend(body);
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    let (t, peak) = crate::alloc_count::peak(|| parse(&v).expect("opens"));
    assert_eq!(t.view.pointer("/Hp"), Some(&Value::String("<8 bytes>".into())));
    // The save's own copy, and little more (decoding the rest as text took twice as much).
    assert!(peak < v.len() * 3 / 2, "held {peak} bytes for a {} byte save", v.len());
}

fn pal_ptr(t: &TreeDoc) -> String {
    let m = t.view.pointer("/worldSaveData/CharacterSaveParameterMap").and_then(|m| m.as_object()).expect("map read");
    let key = m.keys().next().unwrap().clone();
    format!("/worldSaveData/CharacterSaveParameterMap/{}/RawData/SaveParameter", crate::tree::esc(&key))
}

#[test]
fn palworld_characters_read_and_left_out_fields_are_added() {
    for early in [false, true] {
        let raw = pal_world(early);
        let mut t = parse(&raw).unwrap();
        assert_eq!(t.to_bytes().unwrap(), raw, "unchanged writes back the same");
        let p = pal_ptr(&t);
        assert_eq!(t.view.pointer(&format!("{p}/Level")), Some(&Value::from(5)));
        assert_eq!(t.view.pointer(&format!("{p}/Rank")), Some(&Value::from(1)), "left out: shown at its default");
        assert_eq!(t.view.pointer(&format!("{p}/Talent_HP")), Some(&Value::from(0)));
        assert!(t.view.pointer(&format!("{p}/UnusedStatusPoint")).is_none(), "players only");
        assert_eq!(t.view.pointer(&format!("{p}/IsPlayer")), Some(&Value::Bool(false)));
        assert!(!t.editable.contains_key(&format!("{p}/IsPlayer")), "who the record is stays read-only");
        t.set(&format!("{p}/Rank"), Value::from(4)).unwrap();
        t.set(&format!("{p}/Talent_Shot"), Value::from(87)).unwrap();
        t.set(&format!("{p}/Exp"), Value::from(1234)).unwrap();
        t.set(&format!("{p}/Level"), Value::from(30)).unwrap();
        let out = t.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view, t.view, "reads back as edited (early: {early})");
        let p2 = pal_ptr(&back);
        // The added fields are real properties now, of the save's own width.
        let shown = String::from_utf8_lossy(&out).into_owned();
        assert!(shown.contains("Rank") && shown.contains("Talent_Shot"));
        assert_eq!(shown.contains("Int64Property"), !early);
        assert_eq!(back.view.pointer(&format!("{p2}/Rank")), Some(&Value::from(4)));
        // And edit again from the saved file.
        let mut again = back;
        again.set(&format!("{p2}/Rank"), Value::from(5)).unwrap();
        let back2 = parse(&again.to_bytes().unwrap()).unwrap();
        assert_eq!(back2.view.pointer(&format!("{p2}/Rank")), Some(&Value::from(5)));
    }
}

/// A world with two storages, one per slot layout, and nothing else.
fn pal_storage_world() -> Vec<u8> {
    let guid = |name: &str, b: u8| {
        let mut tag = fs("Guid");
        tag.extend([0u8; 16]);
        prop(name, "StructProperty", &tag, &[b; 16], false)
    };
    let bytes = |b: &[u8]| {
        let mut v = (b.len() as i32).to_le_bytes().to_vec();
        v.extend(b);
        prop("RawData", "ArrayProperty", &fs("ByteProperty"), &v, false)
    };
    let early = |slot: i32, id: &str, n: i32| {
        let mut item = prop("StaticId", "NameProperty", &[], &fs(id), false);
        item.extend(fs("None"));
        let mut tag = fs("PalItemId");
        tag.extend([0u8; 16]);
        let mut v = prop("SlotIndex", "IntProperty", &[], &slot.to_le_bytes(), false);
        v.extend(prop("ItemId", "StructProperty", &tag, &item, false));
        v.extend(prop("StackCount", "IntProperty", &[], &n.to_le_bytes(), false));
        v.extend(bytes(&[0; 16]));
        v.extend(fs("None"));
        v
    };
    let late = |slot: i32, id: &str, n: i32| {
        let mut raw = slot.to_le_bytes().to_vec();
        raw.extend(n.to_le_bytes());
        raw.extend(fs(id));
        raw.extend([0u8; 32 + 20]);
        let mut v = bytes(&raw);
        v.extend(fs("None"));
        v
    };
    let mut map = 0i32.to_le_bytes().to_vec();
    map.extend(2i32.to_le_bytes());
    for (id, slots) in [(1, vec![early(0, "Wood", 400), early(3, "PalEgg_Dark_03", 1)]), (2, vec![late(0, "Money", 2110), late(1, "None", 0), late(2, "wood", 5)])] {
        map.extend(guid("ID", id));
        map.extend(fs("None"));
        map.extend(struct_array("Slots", "PalItemSlotSaveData", &slots));
        map.extend(fs("None"));
    }
    let mut mtag = fs("StructProperty");
    mtag.extend(fs("StructProperty"));
    let items = prop("ItemContainerSaveData", "MapProperty", &mtag, &map, false);
    // Put before the characters of the plain test world, whose size grows to match.
    let mut v = pal_world(false);
    let name = fs("CharacterSaveParameterMap");
    let at = crate::fmt::find_bytes(&v, &name).unwrap();
    let ty = fs("worldSaveData");
    let size_at = crate::fmt::find_bytes(&v, &ty).unwrap() + ty.len() + fs("StructProperty").len();
    let size = i32::from_le_bytes(v[size_at..size_at + 4].try_into().unwrap()) + items.len() as i32;
    v[size_at..size_at + 4].copy_from_slice(&size.to_le_bytes());
    v.splice(at..at, items);
    v
}

#[test]
fn palworld_stacks_are_changed_in_place_up_to_the_games_limit() {
    let raw = pal_storage_world();
    let mut t = parse(&raw).unwrap();
    assert_eq!(t.to_bytes().unwrap(), raw);
    let (one, two) = ("01".repeat(16), "02".repeat(16));
    let base = "/worldSaveData/ItemContainerSaveData";
    assert_eq!(t.view.pointer(&format!("{base}/{one}")), Some(&serde_json::json!({"0": {"Item": "Wood", "Count": 400}})), "an egg isn't a stack");
    assert_eq!(t.view.pointer(&format!("{base}/{two}")), Some(&serde_json::json!({"0": {"Item": "Money", "Count": 2110}, "2": {"Item": "wood", "Count": 5}})));
    for (p, bad) in [(&one, 10_000), (&one, 0), (&two, -1)] {
        assert!(t.set(&format!("{base}/{p}/0/Count"), Value::from(bad)).is_err(), "{bad}");
    }
    t.set(&format!("{base}/{one}/0/Count"), Value::from(9999)).unwrap();
    t.set(&format!("{base}/{two}/0/Count"), Value::from(1_000_000)).unwrap();
    let out = t.to_bytes().unwrap();
    assert_eq!(out.len(), raw.len());
    assert_eq!(out.iter().zip(&raw).filter(|(a, b)| a != b).count(), 2 + 3);
    assert_eq!(parse(&out).unwrap().view, t.view);
}

#[test]
fn a_damaged_palworld_storage_is_left_unread() {
    let raw = pal_storage_world();
    let at = crate::fmt::find_bytes(&raw, b"Slots\0").unwrap();
    for cut in 0..200 {
        let mut d = raw.clone();
        d[at + cut] ^= 0x7F;
        if let Ok(t) = parse(&d) {
            assert_eq!(t.to_bytes().unwrap(), d);
        }
    }
}

#[test]
fn palworld_passives_are_added_changed_and_removed() {
    let raw = pal_world(false);
    let mut t = parse(&raw).unwrap();
    let list = format!("{}/PassiveSkillList", pal_ptr(&t));
    assert_eq!(t.view.pointer(&list), Some(&serde_json::json!(["Legend", "", "", ""])));
    assert!(t.set(&format!("{list}/1"), Value::from("NotAPassive")).is_err());
    // A name put in the last slot moves up to the first empty one.
    t.set(&format!("{list}/3"), Value::from("Noukin")).unwrap();
    assert_eq!(t.view.pointer(&list), Some(&serde_json::json!(["Legend", "Noukin", "", ""])));
    t.set(&format!("{list}/2"), Value::from("CraftSpeed_up2")).unwrap();
    let back = parse(&t.to_bytes().unwrap()).unwrap();
    assert_eq!(back.view.pointer(&list), Some(&serde_json::json!(["Legend", "Noukin", "CraftSpeed_up2", ""])));
    // Taking out the first moves the others up; the list is one shorter.
    let mut t = back;
    t.set(&format!("{list}/0"), Value::from("")).unwrap();
    assert_eq!(t.view.pointer(&list), Some(&serde_json::json!(["Noukin", "CraftSpeed_up2", "", ""])));
    let back = parse(&t.to_bytes().unwrap()).unwrap();
    assert_eq!(back.view, t.view);
    // Emptied altogether: an empty list, still there to fill again.
    let mut t = back;
    t.set(&format!("{list}/0"), Value::from("")).unwrap();
    t.set(&format!("{list}/0"), Value::from("")).unwrap();
    let back = parse(&t.to_bytes().unwrap()).unwrap();
    assert_eq!(back.view.pointer(&list), Some(&serde_json::json!(["", "", "", ""])));
}

fn sample() -> Vec<u8> {
    let mut v = b"GVAS".to_vec();
    v.extend(2i32.to_le_bytes());
    v.extend(522i32.to_le_bytes());
    v.extend([4, 0, 27, 0, 2, 0, 1, 2, 3, 4]);
    v.extend(fs("++UE4+Release-4.27"));
    v.extend(3i32.to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(fs("/Script/MyGame.MySaveGame"));
    v.extend(prop("Gold", "IntProperty", &[], &1500i32.to_le_bytes(), false));
    v.extend(prop("PlayerName", "StrProperty", &[], &fs("Ash"), false));
    v.extend(prop("Hardcore", "BoolProperty", &[], &[1], true));
    v.extend(prop("Health", "FloatProperty", &[], &97.5f32.to_le_bytes(), false));
    // Struct with nested properties.
    let mut stats = prop("Level", "IntProperty", &[], &7i32.to_le_bytes(), false);
    stats.extend(prop("Title", "StrProperty", &[], &fs("Novice"), false));
    stats.extend(fs("None"));
    let mut tag = fs("PlayerStats");
    tag.extend([0u8; 16]);
    v.extend(prop("Stats", "StructProperty", &tag, &stats, false));
    // Array of ints.
    let mut arr = 3i32.to_le_bytes().to_vec();
    for x in [10, 20, 30] {
        arr.extend((x as i32).to_le_bytes());
    }
    v.extend(prop("Scores", "ArrayProperty", &fs("IntProperty"), &arr, false));
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    v
}

/// A save with `n` ints in one array (and a struct array, like a world's records).
fn big(n: usize) -> Vec<u8> {
    let mut v = sample();
    v.truncate(v.len() - 13); // the closing "None" and the zero after it
    let mut arr = (n as i32).to_le_bytes().to_vec();
    for x in 0..n {
        arr.extend((x as i32).to_le_bytes());
    }
    v.extend(prop("Many", "ArrayProperty", &fs("IntProperty"), &arr, false));
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    v
}

/// A struct array of `SaveGameData` in another game (not Titan Quest II's data array) is read
/// as ordinary property lists, as before the Titan Quest II blocks were added.
#[test]
fn other_save_game_data_arrays_stay_property_lists() {
    let mut v = sample();
    v.truncate(v.len() - 13);
    let mut elems = vec![];
    for x in [5i32, 9] {
        elems.extend(prop("Level", "IntProperty", &[], &x.to_le_bytes(), false));
        elems.extend(fs("None"));
    }
    let mut inner = 2i32.to_le_bytes().to_vec();
    inner.extend(fs("Slots"));
    inner.extend(fs("StructProperty"));
    inner.extend((elems.len() as i32).to_le_bytes());
    inner.extend(0i32.to_le_bytes());
    inner.extend(fs("SaveGameData"));
    inner.extend([0u8; 16]);
    inner.push(0);
    inner.extend(elems);
    v.extend(prop("Slots", "ArrayProperty", &fs("StructProperty"), &inner, false));
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    let t = parse(&v).unwrap();
    assert_eq!(t.view.pointer("/Slots/0/Level"), Some(&serde_json::json!(5)));
    assert_eq!(t.view.pointer("/Slots/1/Level"), Some(&serde_json::json!(9)));
    assert!(t.view.pointer("/Slots/0/key").is_none());
}

#[test]
fn a_tree_over_the_memory_budget_is_refused_with_its_reason() {
    let raw = big(20_000);
    assert!(parse(&raw).is_ok());
    crate::progress::take_too_big();
    let r = crate::memory::with_most_values(5_000, || parse(&raw));
    assert_eq!(r.err().as_deref(), Some(TOO_BIG));
    assert_eq!(crate::progress::take_too_big(), Some(raw.len()));
    // Under the limit it opens, and the result is unchanged by the check.
    let ok = crate::memory::with_most_values(50_000, || parse(&raw));
    assert!(ok.is_ok());
}

#[test]
fn too_big_goes_to_the_hex_view_with_a_note() {
    let raw = big(20_000);
    let d = crate::memory::with_most_values(5_000, || crate::formats::decode(&raw));
    assert!(matches!(d.content, crate::formats::Content::Binary(_)));
    assert!(d.hint.unwrap().contains("too big"));
    assert_eq!(crate::formats::encode(&d.layers, &d.content).unwrap(), raw);
}

#[test]
fn cancelling_stops_the_parse() {
    let raw = big(20_000);
    let job = crate::progress::Job::new();
    job.cancel();
    let _g = crate::progress::install(job);
    assert_eq!(parse(&raw).err().as_deref(), Some("cancelled"));
}

#[test]
fn progress_is_reported_while_parsing() {
    let raw = big(20_000);
    let job = crate::progress::Job::new();
    let _g = crate::progress::install(job.clone());
    assert!(parse(&raw).is_ok());
    assert!(job.fraction().is_some_and(|f| f > 0.5));
}

/// Calibrates `BYTES_PER_LEAF`: `cargo test --release --lib gvas_memory_cost -- --ignored --nocapture`.
#[test]
#[ignore]
fn gvas_memory_cost() {
    fn rss() -> u64 {
        let s = std::fs::read_to_string("/proc/self/statm").unwrap();
        s.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() * 4096
    }
    let raw = big(2_000_000);
    let before = rss();
    let t = parse(&raw).unwrap();
    let after_tree = rss();
    let baseline = t.clone();
    let model = crate::values_view::build(&t.view, &Default::default(), Some(&t.editable));
    let after = rss();
    println!("leaves {} tree {} B/leaf; with copy and list {} B/leaf", 2_000_000, (after_tree - before) / 2_000_000, (after - before) / 2_000_000);
    drop((baseline, model));
}

/// Edits every value given, writes the save and reads it again.
fn edited(read: fn(&[u8]) -> Result<TreeDoc, String>, raw: &[u8], edits: &[(&str, Value)]) -> TreeDoc {
    let mut doc = read(raw).unwrap();
    assert_eq!(doc.to_bytes().unwrap(), raw);
    for (p, v) in edits {
        doc.set(p, v.clone()).unwrap();
    }
    let again = read(&doc.to_bytes().unwrap()).unwrap();
    for (p, v) in edits {
        assert_eq!(again.view.pointer(p), Some(v), "{p}");
    }
    again
}

#[test]
fn milestone_saves_hold_whole_objects() {
    let object = |props: Vec<u8>| [&[9u8; 8][..], &[0; 5], &fs("/Script/Ride.PlayerProfile"), &props, &fs("None"), &[0; 4]].concat();
    let credits = prop("Credits", "UInt32Property", &[], &500u32.to_le_bytes(), false);
    let rider = [prop("Name", "StrProperty", &[], &fs("Player"), false), prop("Bike", "ObjectProperty", &[], &fs("/Game/Bike"), false)].concat();
    // A picture after the properties of an object is kept.
    let rider = [object(rider), vec![0xAB; 7]].concat();
    let profile = object([credits, prop("Rider", "ObjectProperty", &[], &rider, false)].concat());
    let head = |class: &str| {
        let mut v = MILESTONE.to_vec();
        v.extend(0i32.to_le_bytes());
        v.extend(522i32.to_le_bytes());
        v.extend([4, 0, 18, 0, 0, 0, 1, 2, 3, 4]);
        v.extend(fs("++UE4+Release-4.18"));
        v.extend([3i32.to_le_bytes(), 1i32.to_le_bytes()].concat());
        v.extend([7; 20]);
        v.extend(fs(class));
        v
    };
    let raw = [head("SavePlayerProfile_BP_C"), prop("PlayerProfile", "ObjectProperty", &[], &profile, false), fs("None"), vec![0; 4]].concat();
    let edits = [("/PlayerProfile/Credits", Value::from(999)), ("/PlayerProfile/Rider/Name", Value::from("Somebody else"))];
    let again = edited(parse_milestone, &raw, &edits);
    assert_eq!(again.view.pointer("/PlayerProfile/Rider/Bike").unwrap(), "/Game/Bike");
    assert_eq!(again.to_bytes().unwrap().windows(7).filter(|w| **w == [0xAB; 7]).count(), 1);

    // A career has no properties of its own, only the object after them.
    let raw = [head("SaveCareer_BP_C"), fs("None"), vec![0; 4], object(prop("Season", "IntProperty", &[], &3i32.to_le_bytes(), false))].concat();
    edited(parse_milestone, &raw, &[("/PlayerProfile/Season", Value::from(4))]);
}

/// An Unreal Engine 3 property: no byte for a GUID.
fn old_prop(name: &str, ty: &str, value: &[u8]) -> Vec<u8> {
    [&fs(name)[..], &fs(ty), &(value.len() as i32).to_le_bytes(), &[0; 4], value].concat()
}

#[test]
fn unreal_3_saves_and_their_lists() {
    let n = |n: i32| n.to_le_bytes().to_vec();
    let act = |id: &str, score: i32| [old_prop("Id", "StrProperty", &fs(id)), old_prop("HighScore", "IntProperty", &n(score)), fs("None")].concat();
    let world = "{\"Name\":\"a \\\"b\\\"\",\"Day\":42,\"Time\":10.2499,\"Rain\":true,\"Items\":[{\"count\":-3}],\"None\":[]}";
    let raw = [
        vec![1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF],
        old_prop("Pons", "IntProperty", &n(120)),
        old_prop("Acts", "ArrayProperty", &[n(2), act("tutorial", 5), act("boss", 6)].concat()),
        old_prop("World", "ArrayProperty", &[n(2), fs(world), fs("{not json")].concat()),
        old_prop("Raw", "ArrayProperty", &[n(3), vec![1, 2, 3]].concat()),
        fs("None"),
    ]
    .concat();
    let edits = [
        ("/Pons", Value::from(5000)),
        ("/Acts/1/HighScore", Value::from(77)),
        ("/Acts/0/Id", Value::from("a longer name")),
        ("/World/0/Day", Value::from(1000)),
        ("/World/0/Time", Value::from(7.2515)),
        ("/World/0/Rain", Value::Bool(false)),
        ("/World/0/Items/0/count", Value::from(12345)),
    ];
    let again = edited(parse_bare, &raw, &edits);
    assert_eq!(again.view.pointer("/World/0/Name").unwrap(), "a \"b\"");
    assert_eq!(again.view.pointer("/World/1").unwrap(), "{not json");
    let text = String::from_utf8_lossy(&again.to_bytes().unwrap()).into_owned();
    assert!(text.contains("\"Day\":1000,\"Time\":7.2515,\"Rain\":false"));
    let mut doc = again;
    // Shown as it is written, so the new file reads back the same.
    doc.set("/World/0/Time", Value::from(255)).unwrap();
    assert_eq!(doc.view["World"][0]["Time"].to_string(), "255.0000");
    assert_eq!(parse_bare(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    // Undo brings back a number written another way.
    let at = crate::fmt::find_bytes(&raw, b"10.2499").unwrap();
    let mut raw = raw;
    raw[at..at + 7].copy_from_slice(b"1.23456");
    let mut doc = parse_bare(&raw).unwrap();
    let was = doc.view["World"][0]["Time"].clone();
    for v in [Value::from(3), was] {
        doc.set("/World/0/Time", v).unwrap();
    }
    assert_eq!(doc.to_bytes().unwrap(), raw);
    assert!(doc.set("/World/0/Day", Value::from(1.5)).is_err());
    assert!(doc.set("/World/0/Rain", Value::from(1)).is_err());
}

/// Texts that stop in the middle of a value, and lists nested without end, are kept as they are.
#[test]
fn broken_unreal_3_lists_are_no_danger() {
    let start = vec![1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF];
    for text in ["{\"a\":[1,", "{\"a\":", "{\"a\":x", "{\"a", "{"] {
        let list = [&1i32.to_le_bytes()[..], &(text.len() as i32).to_le_bytes(), text.as_bytes()].concat();
        for after in [&b"[\""[..], &fs("None")] {
            let raw = [&start[..], &old_prop("A", "ArrayProperty", &list), after].concat();
            if let Ok(doc) = parse_bare(&raw) {
                assert_eq!(doc.to_bytes().unwrap(), raw);
            }
        }
    }
    let level = [&0i32.to_le_bytes()[..], &fs("ArrayProperty"), &4_000_000i32.to_le_bytes(), &[0; 4], &1i32.to_le_bytes()].concat();
    let raw = [start, level.repeat(120_000)].concat();
    assert!(parse_bare(&raw).is_err());
}

#[test]
fn a_property_list_with_no_header() {
    let raw = [&1i32.to_le_bytes()[..], &prop("Money", "IntProperty", &[], &50i32.to_le_bytes(), false), &fs("None")].concat();
    edited(parse_bare, &raw, &[("/Money", Value::from(51))]);
    assert!(parse_bare(&[&raw[..], b"more"].concat()).is_err());
    assert!(parse_bare(&[1, 0, 0, 0]).is_err());
    assert!(parse_bare(&raw[..30]).is_err());
}

#[test]
fn edit_numbers_and_strings_with_size_fixups() {
    let raw = sample();
    let mut doc = parse(&raw).unwrap();
    assert_eq!(doc.to_bytes().unwrap(), raw);
    assert_eq!(doc.view.pointer("/Gold").unwrap(), 1500);
    assert_eq!(doc.view.pointer("/Stats/Title").unwrap(), "Novice");
    doc.set("/Gold", Value::from(999999)).unwrap();
    doc.set("/Hardcore", Value::Bool(false)).unwrap();
    doc.set("/Scores/1", Value::from(-5)).unwrap();
    doc.set("/PlayerName", Value::from("Misty Waterflower")).unwrap();
    doc.set("/Stats/Title", Value::from("Grand Champion Ünïcode")).unwrap();
    doc.set("/Stats/Level", Value::from(99)).unwrap();
    let again = parse(&doc.to_bytes().unwrap()).unwrap();
    for (p, v) in [
        ("/Gold", Value::from(999999)),
        ("/Hardcore", Value::Bool(false)),
        ("/Scores/1", Value::from(-5)),
        ("/PlayerName", Value::from("Misty Waterflower")),
        ("/Stats/Title", Value::from("Grand Champion Ünïcode")),
        ("/Stats/Level", Value::from(99)),
    ] {
        assert_eq!(again.view.pointer(p).unwrap(), &v, "{p}");
    }
    assert!(doc.set("/Gold", Value::from(1_i64 << 40)).is_err());
}

/// UE 4 maps with GUID keys, sets, and arrays of structs whose elements differ in size
/// (Deep Rock Galactic's layout), with zero padding after the properties.
#[test]
fn legacy_maps_and_struct_arrays() {
    let mut v = b"GVAS".to_vec();
    v.extend(2i32.to_le_bytes());
    v.extend(522i32.to_le_bytes());
    v.extend([4, 0, 27, 0, 2, 0, 1, 2, 3, 4]);
    v.extend(fs("++UE4+Release-4.27"));
    v.extend(3i32.to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(fs("/Script/FSD.FSDSaveGame"));
    // Map<Guid, float>
    let mut map = 0i32.to_le_bytes().to_vec();
    map.extend(2i32.to_le_bytes());
    for (g, f) in [(1u8, 37.0f32), (2, 10.5)] {
        map.extend([g; 16]);
        map.extend(f.to_le_bytes());
    }
    let mut tag = fs("StructProperty");
    tag.extend(fs("FloatProperty"));
    v.extend(prop("Owned", "MapProperty", &tag, &map, false));
    // Set<Name>
    let mut set = 0i32.to_le_bytes().to_vec();
    set.extend(1i32.to_le_bytes());
    set.extend(fs("Seen"));
    v.extend(prop("Events", "SetProperty", &fs("NameProperty"), &set, false));
    // Array<Struct{XP: int, Tag: str}> with elements of different sizes.
    let mut elems = vec![];
    for (xp, t) in [(5i32, "a"), (6, "a longer tag")] {
        elems.extend(prop("XP", "IntProperty", &[], &xp.to_le_bytes(), false));
        elems.extend(prop("Tag", "StrProperty", &[], &fs(t), false));
        elems.extend(fs("None"));
    }
    let mut arr = 2i32.to_le_bytes().to_vec();
    arr.extend(fs("Chars"));
    arr.extend(fs("StructProperty"));
    arr.extend((elems.len() as i32).to_le_bytes());
    arr.extend(0i32.to_le_bytes());
    arr.extend(fs("CharSave"));
    arr.extend([0u8; 16]);
    arr.push(0);
    arr.extend(&elems);
    v.extend(prop("Chars", "ArrayProperty", &fs("StructProperty"), &arr, false));
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    v.extend([0u8; 40]);
    let raw = v;
    let mut doc = parse(&raw).unwrap();
    assert_eq!(doc.view.pointer("/Owned/01010101010101010101010101010101").unwrap(), 37.0);
    assert_eq!(doc.view.pointer("/Events/0").unwrap(), "Seen");
    assert_eq!(doc.view.pointer("/Chars/1/Tag").unwrap(), "a longer tag");
    assert_eq!(doc.to_bytes().unwrap(), raw);
    doc.set("/Owned/02020202020202020202020202020202", Value::from(9999)).unwrap();
    doc.set("/Chars/0/XP", Value::from(318093)).unwrap();
    let again = parse(&doc.to_bytes().unwrap()).unwrap();
    assert_eq!(again.view.pointer("/Owned/02020202020202020202020202020202").unwrap(), 9999.0);
    assert_eq!(again.view.pointer("/Chars/0/XP").unwrap(), 318093);
}

/// The tag of an older map or set doesn't say which struct it holds.
#[test]
fn older_maps_and_sets_of_structs_open_whichever_way_they_are_written() {
    let slot = |id: &str, n: i32| [prop("Id", "NameProperty", &[], &fs(id), false), prop("Count", "IntProperty", &[], &n.to_le_bytes(), false), fs("None")].concat();
    let place = |x: i32, y: i32| [x.to_le_bytes(), y.to_le_bytes()].concat();
    let map = |k: &str, v: &str| [fs(k), fs(v)].concat();
    let list = |items: &[Vec<u8>]| [&0i32.to_le_bytes()[..], &(items.len() as i32).to_le_bytes(), &items.concat()].concat();
    let text = |t: &[u8]| [&0i32.to_le_bytes()[..], t].concat();
    let mut raw = sample();
    raw.truncate(raw.len() - 13);
    for p in [
        // Places on a grid, each with a property list.
        prop("Grid", "MapProperty", &map("StructProperty", "StructProperty"), &list(&[[place(3, -2), slot("Oven", 1)].concat(), [place(4, 0), slot("Sink", 2)].concat()]), false),
        // Property lists on both sides.
        prop("Both", "MapProperty", &map("StructProperty", "StructProperty"), &list(&[[slot("Key", 1), slot("Bag", 5)].concat()]), false),
        prop("Ids", "MapProperty", &map("NameProperty", "StructProperty"), &list(&[[fs("Hero"), vec![0xAB; 16]].concat()]), false),
        prop("Tags", "SetProperty", &fs("StructProperty"), &list(&[slot("fire", 2), slot("ice", 3)]), false),
        prop("Ranks", "MapProperty", &map("NameProperty", "EnumProperty"), &list(&[[fs("A"), fs("ERank::Gold")].concat(), [fs("B"), fs("ERank::Iron")].concat()]), false),
        prop("Bits", "MapProperty", &map("IntProperty", "ByteProperty"), &list(&[[&7i32.to_le_bytes()[..], &[9]].concat()]), false),
        prop("Typed", "TextProperty", &[], &text(&[&[0xFF][..], &1i32.to_le_bytes(), &fs("My farm")].concat()), false),
        prop("Told", "TextProperty", &[], &text(&[&[0][..], &fs(""), &fs("K1"), &fs("Chapter one")].concat()), false),
        prop("Broken", "MapProperty", &map("StructProperty", "IntProperty"), &list(&[vec![1; 3]]), false),
    ] {
        raw.extend(p);
    }
    raw.extend(fs("None"));
    raw.extend(0i32.to_le_bytes());
    let mut doc = parse(&raw).unwrap();
    assert_eq!(doc.to_bytes().unwrap(), raw);
    for (p, v) in [
        ("/Grid/3, -2/Id", Value::from("Oven")),
        ("/Both/Key|1/Count", 5.into()),
        ("/Ids/Hero", "ab".repeat(16).into()),
        ("/Tags/1/Count", 3.into()),
        ("/Ranks/B", "ERank::Iron".into()),
        ("/Bits/7", 9.into()),
        ("/Typed", "My farm".into()),
        ("/Told", "Chapter one".into()),
        ("/Broken", "<MapProperty: 11 bytes>".into()),
    ] {
        assert_eq!(doc.view.pointer(p), Some(&v), "{p}");
    }
    assert!(!doc.editable.contains_key("/Told") && !doc.editable.contains_key("/Ids/Hero"));
    doc.set("/Grid/4, 0/Id", "A longer name".into()).unwrap();
    doc.set("/Tags/0/Count", 200.into()).unwrap();
    doc.set("/Ranks/B", "ERank::Gold".into()).unwrap();
    doc.set("/Typed", "Fazenda São".into()).unwrap();
    doc.set("/Both/Key|1/Count", 6.into()).unwrap();
    for bad in ["ERank::Platinum", "Gold", ""] {
        assert!(doc.set("/Ranks/A", bad.into()).is_err(), "{bad}");
    }
    assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
}

/// A UE 5.4 type name: name, parameter count, parameters.
fn tn(name: &str, inner: &[Vec<u8>]) -> Vec<u8> {
    let mut v = fs(name);
    v.extend((inner.len() as i32).to_le_bytes());
    for i in inner {
        v.extend(i);
    }
    v
}

fn prop5(name: &str, ty: Vec<u8>, flags: u8, value: &[u8]) -> Vec<u8> {
    let mut v = fs(name);
    v.extend(ty);
    v.extend((value.len() as i32).to_le_bytes());
    v.push(flags);
    v.extend(value);
    v
}

use serde_json::json;

fn sample5() -> Vec<u8> {
    let int = || tn("IntProperty", &[]);
    let name = || tn("NameProperty", &[]);
    let mut v = b"GVAS".to_vec();
    v.extend(3i32.to_le_bytes());
    v.extend(522i32.to_le_bytes());
    v.extend(1012i32.to_le_bytes());
    v.extend([5, 0, 4, 0, 4, 0, 1, 2, 3, 4]);
    v.extend(fs("++UE5+Release-5.4"));
    v.extend(3i32.to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(fs("/Game/Save/BP_Save.BP_Save_C"));
    v.push(0);
    v.extend(prop5("Gold", int(), 0, &1500i32.to_le_bytes()));
    v.extend(prop5("Hardcore", tn("BoolProperty", &[]), TAG_BOOL_TRUE, &[]));
    // Map<Name, Int>
    let mut inv = 0i32.to_le_bytes().to_vec();
    inv.extend(2i32.to_le_bytes());
    for (k, n) in [("Potion", 3i32), ("Elixir", 1)] {
        inv.extend(fs(k));
        inv.extend(n.to_le_bytes());
    }
    v.extend(prop5("Inventory", tn("MapProperty", &[name(), int()]), 0, &inv));
    // Map<Name, Struct{Level: Int, Title: Str, Spot: Vector}>
    let mut hero = prop5("Level", int(), 0, &7i32.to_le_bytes());
    hero.extend(prop5("Title", tn("StrProperty", &[]), 0, &fs("Novice")));
    let st = |s: &str, pkg: &str| tn("StructProperty", &[tn(s, &[tn(pkg, &[])])]);
    let spot: Vec<u8> = [1.0f64, 2.0, 3.0].iter().flat_map(|f| f.to_le_bytes()).collect();
    hero.extend(prop5("Spot", st("Vector", "/Script/CoreUObject"), TAG_NATIVE, &spot));
    hero.extend(fs("None"));
    let mut chars = 0i32.to_le_bytes().to_vec();
    chars.extend(1i32.to_le_bytes());
    chars.extend(fs("Hero"));
    chars.extend(hero);
    v.extend(prop5("Chars", tn("MapProperty", &[name(), st("S_Char", "/Game/S_Char")]), 0, &chars));
    let mut arr = 3i32.to_le_bytes().to_vec();
    for x in [10i32, 20, 30] {
        arr.extend(x.to_le_bytes());
    }
    v.extend(prop5("Scores", tn("ArrayProperty", &[int()]), 0, &arr));
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    v
}

/// Several property lists one after another (how Ace Combat 8 packs its save).
pub(crate) fn sections5() -> Vec<u8> {
    let mut v = sample5();
    let header = v.len() - v.windows(8).rev().position(|w| w == b"\x05\x00\x00\x00Gold").map(|i| i + 8).unwrap();
    v.truncate(header);
    v.extend(prop5("Gold", tn("IntProperty", &[]), 0, &1500i32.to_le_bytes()));
    v.extend(fs("None"));
    v.extend(prop5("Rank", tn("IntProperty", &[]), 0, &3i32.to_le_bytes()));
    v.extend(fs("None"));
    v
}

/// UE 5.6: a counted list of save objects (class, GUID, own properties) follows the
/// properties, then one more empty list.
#[test]
fn save_objects_follow_the_properties() {
    let int = || tn("IntProperty", &[]);
    let mut v = b"GVAS".to_vec();
    v.extend(3i32.to_le_bytes());
    v.extend(522i32.to_le_bytes());
    v.extend(1012i32.to_le_bytes());
    v.extend([5, 0, 6, 0, 1, 0, 0, 0, 0, 0x80]);
    v.extend(fs("++Game+Release"));
    v.extend(3i32.to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(fs("/Script/Game.SaveGame"));
    v.push(0);
    v.extend(prop5("Slot", int(), 0, &2i32.to_le_bytes()));
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    v.extend(2i32.to_le_bytes());
    for (class, gold) in [("/Game/Save/BP_Player.BP_Player_C", 580i32), ("/Game/Save/BP_Player.BP_Player_C", 9)] {
        v.extend(fs(class));
        v.extend([7u8; 16]);
        v.extend(0i32.to_le_bytes());
        v.push(0);
        v.extend(prop5("Gold", int(), 0, &gold.to_le_bytes()));
        v.extend(fs("None"));
        v.extend(0i32.to_le_bytes());
    }
    v.extend(0i32.to_le_bytes());
    v.push(0);
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    let mut doc = parse(&v).unwrap();
    assert_eq!(doc.view_and_editable().0.pointer("/SaveObjects/BP_Player_C/Gold"), Some(&json!(580)));
    assert_eq!(doc.view_and_editable().0.pointer("/SaveObjects/BP_Player_C (2)/Gold"), Some(&json!(9)));
    doc.set("/SaveObjects/BP_Player_C/Gold", json!(99999)).unwrap();
    let mut again = parse(&doc.to_bytes().unwrap()).unwrap();
    assert_eq!(again.view_and_editable().0.pointer("/SaveObjects/BP_Player_C/Gold"), Some(&json!(99999)));
    assert_eq!(again.view_and_editable().0.pointer("/SaveObjects/BP_Player_C (2)/Gold"), Some(&json!(9)));
}

/// A TT Games save: `SaveData` names the objects, whose property lists follow in that order.
pub(crate) fn tt_save(studs: i64, chips: i64) -> Vec<u8> {
    let mut v = b"GVAS".to_vec();
    v.extend(3i32.to_le_bytes());
    v.extend(522i32.to_le_bytes());
    v.extend(1017i32.to_le_bytes());
    v.extend([5, 0, 6, 0, 1, 0, 0, 0, 0, 0x80]);
    v.extend(fs("++Game+mainline"));
    v.extend(3i32.to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(fs("/Script/TtSaveSystem.TtSaveGame"));
    v.push(0);
    let core = |n: &str| tn(n, &[tn("/Script/CoreUObject", &[])]);
    let names = ["TtSaveSingleSlotMetadata", "DinnerCurrency_Studs", "DinnerCurrency_WayneTechChips"];
    let mut list = (names.len() as i32).to_le_bytes().to_vec();
    for n in names {
        let mut path = prop5("AssetName", tn("NameProperty", &[]), 0, &fs(n));
        path.extend(fs("None"));
        list.extend(prop5("ClassName", tn("StructProperty", &[core("TopLevelAssetPath")]), 0, &path));
        list.extend(fs("None"));
    }
    let object = tn("StructProperty", &[tn("TtSaveObject", &[tn("/Script/TtSaveSystem", &[])])]);
    v.extend(prop5("SaveData", tn("ArrayProperty", &[object]), 0, &list));
    v.extend(fs("None"));
    let int = |field: &str, n: i64| [prop5(field, tn("Int64Property", &[]), 0, &n.to_le_bytes()), fs("None")].concat();
    let copy = int("StudsCollected", studs);
    let slot = [fs("/Script/Game.LoadSlotData"), (copy.len() as i32).to_le_bytes().to_vec(), copy].concat();
    let metadata = [prop5("SlotMetaData", tn("StructProperty", &[core("InstancedStruct")]), 8, &slot), fs("None")].concat();
    for object in [metadata, int("Saved_Total", studs), int("Saved_Total", chips)] {
        v.extend(0i32.to_le_bytes());
        v.push(0);
        v.extend(object);
    }
    v.extend(0i32.to_le_bytes());
    v
}

#[test]
fn save_objects_named_by_a_list_follow_the_properties() {
    let raw = tt_save(76, 4);
    let mut doc = parse(&raw).unwrap();
    assert_eq!(doc.view_and_editable().0.pointer("/SaveObjects/DinnerCurrency_Studs/Saved_Total"), Some(&json!(76)));
    let copy = crate::fmt::ttgames::metadata(&doc.view, "StudsCollected").unwrap();
    assert_eq!(copy, "/SaveObjects/TtSaveSingleSlotMetadata/SlotMetaData/StudsCollected");
    assert_eq!(doc.to_bytes().unwrap(), raw);
    doc.set("/SaveObjects/DinnerCurrency_WayneTechChips/Saved_Total", json!(12)).unwrap();
    assert_eq!(doc.to_bytes().unwrap(), tt_save(76, 12));
    doc.set(&copy, json!(500)).unwrap();
    doc.set("/SaveObjects/DinnerCurrency_Studs/Saved_Total", json!(500)).unwrap();
    assert_eq!(doc.to_bytes().unwrap(), tt_save(500, 12));
}

/// UE 4.25 with save version 3 (no UE 5 package version) and an 8-byte timestamp after
/// the class name (Mortal Shell).
#[test]
fn ue4_save_version_3_with_a_timestamp() {
    let mut v = b"GVAS".to_vec();
    v.extend(3i32.to_le_bytes());
    v.extend(518i32.to_le_bytes());
    v.extend([4, 0, 25, 0, 0, 0, 0, 0, 0, 0]);
    v.extend(fs("++UE4+Release-4.25Plus"));
    v.extend(3i32.to_le_bytes());
    v.extend(0i32.to_le_bytes());
    v.extend(fs("/Game/Blueprints/Save.Save_C"));
    v.extend([1, 2, 3, 4, 5, 6, 7, 8]);
    v.extend(prop("Tar", "IntProperty", &[], &680i32.to_le_bytes(), false));
    v.extend(fs("None"));
    v.extend(0i32.to_le_bytes());
    let mut doc = parse(&v).unwrap();
    assert_eq!(doc.view_and_editable().0.pointer("/Tar"), Some(&json!(680)));
    doc.set("/Tar", json!(5000)).unwrap();
    assert_eq!(doc.to_bytes().unwrap().len(), v.len());
}

#[test]
fn several_property_lists() {
    let raw = sections5();
    let mut doc = parse(&raw).unwrap();
    assert_eq!(doc.view.pointer("/Section 1/Gold").unwrap(), &json!(1500));
    assert_eq!(doc.view.pointer("/Section 2/Rank").unwrap(), &json!(3));
    doc.set("/Section 2/Rank", json!(9)).unwrap();
    let again = parse(&doc.to_bytes().unwrap()).unwrap();
    assert_eq!(again.view.pointer("/Section 2/Rank").unwrap(), &json!(9));
}

#[test]
fn ue54_full_type_tags_with_maps() {
    let raw = sample5();
    let mut doc = parse(&raw).unwrap();
    assert_eq!(doc.to_bytes().unwrap(), raw);
    for (p, v) in [
        ("/Gold", json!(1500)),
        ("/Hardcore", json!(true)),
        ("/Inventory/Potion", json!(3)),
        ("/Inventory/Elixir", json!(1)),
        ("/Chars/Hero/Level", json!(7)),
        ("/Chars/Hero/Title", json!("Novice")),
        ("/Chars/Hero/Spot/2", json!(3.0)),
        ("/Scores/2", json!(30)),
    ] {
        assert_eq!(doc.view.pointer(p).unwrap(), &v, "{p}");
    }
    doc.set("/Inventory/Potion", json!(99)).unwrap();
    doc.set("/Hardcore", json!(false)).unwrap();
    doc.set("/Chars/Hero/Title", json!("Grand Champion")).unwrap();
    doc.set("/Chars/Hero/Level", json!(80)).unwrap();
    let again = parse(&doc.to_bytes().unwrap()).unwrap();
    for (p, v) in [
        ("/Gold", json!(1500)),
        ("/Hardcore", json!(false)),
        ("/Inventory/Potion", json!(99)),
        ("/Inventory/Elixir", json!(1)),
        ("/Chars/Hero/Level", json!(80)),
        ("/Chars/Hero/Title", json!("Grand Champion")),
        ("/Scores/1", json!(20)),
    ] {
        assert_eq!(again.view.pointer(p).unwrap(), &v, "{p}");
    }
}

/// Runs of edits, those that add or remove something included, save and read back.
#[test]
fn runs_of_edits_hold() {
    crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    crate::edit_fuzz::edits_hold("sample5", &sample5(), 30);
    crate::edit_fuzz::edits_hold("tt_save", &tt_save(76, 4), 30);
    crate::edit_fuzz::edits_hold("nested", &nested(), 30);
    crate::edit_fuzz::edits_hold("banishers", &banishers(), 30);
    crate::edit_fuzz::edits_hold("tempest", &tempest(), 30);
}

/// Alaskan Road Truckers: whole objects kept as byte arrays, and plain bytes beside them.
fn nested() -> Vec<u8> {
    let mut d = b"GVAS".to_vec();
    d.extend(2i32.to_le_bytes());
    d.extend(522i32.to_le_bytes());
    d.extend([4, 0, 27, 0, 2, 0, 1, 2, 3, 4]);
    d.extend(fs("++UE4+Release-4.27"));
    d.extend(3i32.to_le_bytes());
    d.extend(0i32.to_le_bytes());
    d.extend(fs("/Script/ATS.ATSSaveGame"));
    let object = [prop("Money", "IntProperty", &[], &250i32.to_le_bytes(), false), prop("Name", "StrProperty", &[], &fs("Ada"), false), fs("None"), vec![0; 4]].concat();
    // It starts like a list and breaks off, so it stays bytes.
    let broken = [prop("Money", "IntProperty", &[], &250i32.to_le_bytes(), false), vec![9; 12]].concat();
    for (name, body) in [("Player", object), ("Other", broken), ("Raw", vec![1, 2, 3])] {
        let list = [&(body.len() as u32).to_le_bytes()[..], &body].concat();
        d.extend(prop(name, "ArrayProperty", &fs("ByteProperty"), &list, false));
    }
    d.extend(fs("None"));
    d.extend(0i32.to_le_bytes());
    d
}

#[test]
fn objects_in_byte_arrays_are_read() {
    let d = nested();
    let mut t = parse(&d).unwrap();
    assert_eq!(t.view["Player"], json!({"Money": 250, "Name": "Ada"}));
    assert!(!t.view["Other"].is_object());
    assert_eq!(t.to_bytes().unwrap(), d);
    t.set("/Player/Money", json!(9000)).unwrap();
    t.set("/Player/Name", json!("Ada Lovelace")).unwrap();
    let out = t.to_bytes().unwrap();
    let back = parse(&out).unwrap();
    assert_eq!(out.len(), d.len() + 9);
    assert_eq!(back.view, t.view);
}

fn banishers() -> Vec<u8> {
    let props = [prop("Money", "IntProperty", &[], &70i32.to_le_bytes(), false), prop("Name", "StrProperty", &[], &fs("Red"), false), fs("None")].concat();
    [b"@DNESAV@\x04\0\0\0\0\0\0\0".to_vec(), fs("Slot"), vec![1, 0, 0, 0], fs("5.0.3-0+++UE5"), props, vec![0; 4]].concat()
}

fn tempest() -> Vec<u8> {
    let mut d = b"GDVS\x01\0\0\0".to_vec();
    d.extend([0; 8]);
    d.extend([5, 0, 4, 0, 4, 0, 1, 2, 3, 4]);
    d.extend(fs("UE5"));
    d.extend(3i32.to_le_bytes());
    d.extend(1i32.to_le_bytes());
    d.extend([7; 20]);
    d.extend(fs("/Script/Tempest.TempestProfile"));
    let props = [vec![0], prop5("Credits", tn("IntProperty", &[]), 0, &70i32.to_le_bytes()), prop5("Name", tn("StrProperty", &[]), 0, &fs("Red")), prop5("Map", tn("ObjectProperty", &[]), 0, &[fs("/Game/One.One"), vec![0]].concat()), fs("None"), vec![0; 4]].concat();
    d.extend((props.len() as u32).to_le_bytes());
    d.extend(props);
    d.extend([0; 4]);
    d
}

#[test]
fn saves_with_a_head_of_their_own() {
    for (d, kind, number) in [(banishers(), "Unreal Engine save (Slot)", "/Money"), (tempest(), "Unreal Engine save (TempestProfile)", "/Credits")] {
        let mut t = parse_headed(&d).unwrap();
        assert_eq!((t.kind_name.as_str(), t.view.pointer(number)), (kind, Some(&json!(70))));
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view.get("Map").and_then(Value::as_str), (number == "/Credits").then_some("/Game/One.One"));
        t.set(number, json!(12_345)).unwrap();
        t.set("/Name", json!("Red mac Raith")).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len() + 10);
        assert_eq!(parse_headed(&out).unwrap().view, t.view);
        for i in 0..d.len() {
            assert!(parse_headed(&d[..i]).is_err());
            let mut bad = d.clone();
            bad[i] ^= 0x41;
            let _ = parse_headed(&bad);
        }
    }
}

#[test]
fn a_size_ahead_of_the_properties_follows_edits() {
    for named in [false, true] {
        let mut head = b"GVAS".to_vec();
        head.extend(2i32.to_le_bytes());
        head.extend(522i32.to_le_bytes());
        head.extend([4, 0, 27, 0, 2, 0, 0, 0, 0, 0]);
        head.extend(fs("++UE4+Release-4.27"));
        head.extend(3i32.to_le_bytes());
        head.extend(0i32.to_le_bytes());
        head.extend(fs("/Game/Blueprints/Saves/Abiotic_WorldSave.Abiotic_WorldSave_C"));
        if named {
            head.extend(fs("ABF_SAVE_VERSION"));
            head.extend(3i32.to_le_bytes());
        }
        let body = [prop("Day", "IntProperty", &[], &4i32.to_le_bytes(), false), prop("Name", "StrProperty", &[], &fs("Red"), false), fs("None"), vec![0; 4]].concat();
        let d = [head.clone(), 1i32.to_le_bytes().to_vec(), (body.len() as i32).to_le_bytes().to_vec(), body.clone()].concat();
        let mut t = super::parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Name", json!("Redder")).unwrap();
        let out = t.to_bytes().unwrap();
        let size = i32::from_le_bytes(out[head.len() + 4..head.len() + 8].try_into().unwrap());
        assert_eq!(size as usize, body.len() + 3);
        assert_eq!(out.len() - head.len() - 8, body.len() + 3);
        assert_eq!(*super::parse(&out).unwrap().view, *t.view);
    }
}

/// Ready or Not's commander file: one with the game's checksum is only shown.
#[test]
fn a_commander_file_with_a_checksum_is_only_shown() {
    let file = |sum: Option<i32>| {
        let mut d = header("/Script/ReadyOrNot.CommanderProfile");
        d.extend(prop("Campaign", "ObjectProperty", &[], &fs("/Game/CD_ReadyOrNot"), false));
        d.extend(prop("Missions", "IntProperty", &[], &3i32.to_le_bytes(), false));
        if let Some(n) = sum {
            d.extend(prop("GameChecksum", "IntProperty", &[], &n.to_le_bytes(), false));
        }
        d.extend(fs("None"));
        d.extend(0i32.to_le_bytes());
        d
    };
    let mut open = parse(&file(None)).unwrap();
    assert!(open.note.is_none());
    open.set("/Missions", json!(4)).unwrap();
    let d = file(Some(-1));
    let mut locked = parse(&d).unwrap();
    assert!(locked.editable.is_empty() && locked.note.is_some());
    assert!(locked.read_only_reason("/Missions").contains("checksum"));
    let _ = locked.set("/Missions", json!(4));
    assert_eq!(locked.to_bytes().unwrap(), d);
}
