//! Pokémon Brilliant Diamond and Shining Pearl (Nintendo Switch) `SaveData.bin` saves: one plain
//! struct sealed with an MD5. Offsets follow PKHeX (GPL-3.0).

use super::pkm::{decode_text, Builder, EXPORTED, Finish, Gen, Slot, Txt};
use super::pkm_dex::Dex;
use super::pkm_rules::Edition;
use crate::i18n::tx;
use crate::tree::{esc, TreeDoc};
use md5::{Digest, Md5};
use serde_json::{Map, Value};

/// File sizes of versions 1.0 to 1.3, and the version number each starts with.
const SIZES: [usize; 4] = [0xE9828, 0xEDC20, 0xEED8C, 0xEF0A4];

const RIVAL: usize = 0x55F4;
const ITEMS: usize = 0x563C;
const PARTY: usize = 0x14098;
const BOX_NAMES: usize = 0x148AA;
const BOXES: usize = 0x14EF4;
const STATUS: usize = 0x79BB4;
const LANGUAGE: usize = 0x79B78;
const PLAYED: usize = 0x79C04;
const DEX: usize = 0x7A328;
const SEAL: usize = 0xE9818;

const BOX_COUNT: usize = 40;
const NAME: usize = 0x1A;
const BOX_NAME: usize = 0x22;

fn seal(d: &[u8]) -> [u8; 16] {
    let mut h = Md5::new();
    h.update(&d[..SEAL]);
    h.update([0; 16]);
    h.update(&d[SEAL + 16..]);
    h.finalize().into()
}

pub fn looks(d: &[u8]) -> bool {
    // The seal is right only in a save the game wrote, so there's no need to look further.
    SIZES.contains(&d.len()) && seal(d) == d[SEAL..SEAL + 16]
}

fn finish(out: &mut Vec<u8>, _: &[usize]) -> Result<Vec<u8>, String> {
    let sum = seal(out);
    out[SEAL..SEAL + 16].copy_from_slice(&sum);
    Ok(out.clone())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Brilliant Diamond / Shining Pearl save").into());
    }
    let g = Gen::G8b;
    let kind = if d[STATUS + 0x2B] == 0 { "Pokémon Brilliant Diamond" } else { "Pokémon Shining Pearl" };
    let mut b = Builder::new(Edition::DiamondPearlRemakes);
    let mut root = Map::new();
    let mut tr = Map::new();
    let id = |o: usize| u16::from_le_bytes([d[STATUS + o], d[STATUS + o + 1]]);
    b.text(&mut tr, "/Trainer", "Name", d, STATUS, NAME, 12, Txt::U16Z);
    tr.insert("Gender".into(), Value::from(if d[STATUS + 0x24] == 1 { "Boy" } else { "Girl" }));
    tr.insert("Trainer ID".into(), Value::from(id(0x1C)));
    tr.insert("Secret ID".into(), Value::from(id(0x1E)));
    b.int(&mut tr, "/Trainer", "Money", d, STATUS + 0x20, 4, 999_999);
    b.text(&mut tr, "/Trainer", tx("Rival's name"), d, RIVAL, NAME, 12, Txt::U16Z);
    b.int(&mut tr, "/Trainer", "Gym badges", d, STATUS + 0x29, 1, 8);
    b.int(&mut tr, "/Trainer", "Play time (hours)", d, PLAYED, 2, 999);
    b.int(&mut tr, "/Trainer", "Play time (minutes)", d, PLAYED + 2, 1, 59);
    b.int(&mut tr, "/Trainer", "Play time (seconds)", d, PLAYED + 3, 1, 59);
    root.insert("Trainer".into(), Value::Object(tr));

    let mut party = Map::new();
    for i in 0..(d[PARTY + 6 * g.party()] as usize).min(6) {
        let key = format!("Pokémon {}", i + 1);
        if let Some(v) = b.mon(g, d, PARTY + i * g.party(), true, &format!("/Party/{}", esc(&key))) {
            party.insert(key, v);
        }
    }
    root.insert("Party".into(), Value::Object(party));

    let mut bag = Map::new();
    for kind in 0..8 {
        b.flat_pocket(&mut bag, kind, d, ITEMS, Slot::Bdsp);
    }
    root.insert("Bag".into(), Value::Object(bag));

    let mut boxes = Map::new();
    for bx in 0..BOX_COUNT {
        let key = format!("Box {}", bx + 1);
        let bp = format!("/PC boxes/{key}");
        let mut m = Map::new();
        let name = BOX_NAMES + bx * BOX_NAME;
        if decode_text(Txt::U16Z, &d[name..name + BOX_NAME]).is_some_and(|s| !s.is_empty()) {
            b.text(&mut m, &bp, "Box name", d, name, BOX_NAME, 16, Txt::U16Z);
        }
        for s in 0..30 {
            let k = format!("Slot {}", s + 1);
            if let Some(v) = b.mon(g, d, BOXES + (bx * 30 + s) * g.party(), true, &format!("{bp}/{k}")) {
                m.insert(k, v);
            }
        }
        boxes.insert(key, Value::Object(m));
    }
    root.insert("PC boxes".into(), Value::Object(boxes));
    b.pokedex(&mut root, d, Dex { off: DEX, edition: Edition::DiamondPearlRemakes, language: d[LANGUAGE], later: [None; 2] });

    Ok(b.finish(g, d.to_vec(), root, kind, Finish(finish, vec![]), EXPORTED))
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    use super::super::pkm::{exp_for, verify_party_stats, Pk};
    use super::*;

    /// A save made up for the tests: a trainer, two Pokémon and a few items.
    pub fn sample() -> Vec<u8> {
        let mut d = vec![0u8; SIZES[3]];
        let text = |d: &mut [u8], at: usize, s: &str| {
            for (i, c) in s.encode_utf16().enumerate() {
                d[at + i * 2..at + i * 2 + 2].copy_from_slice(&c.to_le_bytes());
            }
        };
        d[0] = 0x34;
        text(&mut d, STATUS, "Player");
        text(&mut d, RIVAL, "Rival");
        d[STATUS + 0x1C..STATUS + 0x20].copy_from_slice(&[0x39, 0x30, 0x31, 0xD4]);
        d[STATUS + 0x20..STATUS + 0x24].copy_from_slice(&3000u32.to_le_bytes());
        d[STATUS + 0x24] = 1;
        d[STATUS + 0x29] = 2;
        d[STATUS + 0x2B] = 1;
        for (id, n, order) in [(17, 5u32, 1u16), (4, 12, 1), (429, 0, 0)] {
            let at = ITEMS + id * 16;
            d[at..at + 4].copy_from_slice(&n.to_le_bytes());
            d[at + 12..at + 14].copy_from_slice(&order.to_le_bytes());
        }
        for (i, (species, level, ability, name)) in [(387, 18u32, 65, "Turtwig"), (403, 16, 79, "Shinx")].into_iter().enumerate() {
            let mut pk = Pk { g: Gen::G8b, d: vec![0; Gen::G8b.party()] };
            pk.put(0, 4, 0x1234_5670 + i as u32);
            pk.set_species(species);
            pk.put(0xC, 4, 0xD431_3039);
            pk.put(0x10, 4, exp_for(3, level));
            pk.put(0x14, 2, ability);
            pk.put(0x16, 1, 1);
            pk.put(0x1C, 4, 0x0BAD_CAFE);
            pk.put(0x112, 1, 70);
            pk.put(0x124, 1, 4);
            pk.put(0x72, 2, 33);
            pk.put(0x7A, 1, 35);
            text(&mut pk.d, 0x58, name);
            pk.put(0x148, 1, level);
            let stats = super::super::pkm::calc_stats(Gen::G8b, species, 0, [0; 6], [0; 6], level, 0).unwrap();
            pk.put(0x8A, 2, stats[0]);
            for (k, s) in stats.into_iter().enumerate() {
                pk.put(0x14A + k * 2, 2, s);
            }
            let at = PARTY + i * Gen::G8b.party();
            let enc = pk.encrypted();
            d[at..at + enc.len()].copy_from_slice(&enc);
        }
        d[PARTY + 6 * Gen::G8b.party()] = 2;
        finish(&mut d, &[]).unwrap()
    }

    fn get<'a>(doc: &'a TreeDoc, p: &str) -> &'a Value {
        doc.view.pointer(p).unwrap_or_else(|| panic!("{p}"))
    }

    #[test]
    fn a_sample_opens_and_edits() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, "Pokémon Shining Pearl");
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(get(&doc, "/Trainer/Rival's name"), "Rival");
        let mon = "/Party/Pokémon 1";
        // Another species: it's called that now, and has an ability and stats of its own.
        doc.set(&format!("{mon}/Species"), "Infernape".into()).unwrap();
        assert_eq!(get(&doc, &format!("{mon}/Nickname")), "Infernape");
        assert_eq!(get(&doc, &format!("{mon}/Ability")), "Blaze");
        doc.set(&format!("{mon}/Level"), 50.into()).unwrap();
        doc.set(&format!("{mon}/Moves/Move 2"), "Flamethrower".into()).unwrap();
        assert_eq!(get(&doc, &format!("{mon}/Moves/PP 2")), 15);
        doc.set(&format!("{mon}/EVs/Attack"), 252.into()).unwrap();
        doc.set(&format!("{mon}/EVs/Speed"), 252.into()).unwrap();
        for (what, v) in [("EVs/HP", Value::from(7)), ("Species", "Sobble".into()), ("Moves/Move 1", "Flamethrower".into()), ("Moves/Move 4", "Tackle".into()), ("Ability", "Levitate".into()), ("Poké Ball", "Sport Ball".into()), ("Hyper Training/HP", true.into()), ("Stats/Current HP", 900.into())] {
            assert!(doc.set(&format!("{mon}/{what}"), v).is_err(), "{what}");
        }
        // An item that was never in the bag gets a place in its pocket.
        doc.set("/Bag/Medicine/Potion", 99.into()).unwrap();
        doc.set("/Bag/Medicine/Antidote", 3.into()).unwrap();
        assert!(doc.set("/Bag/Key items/Explorer Kit", 2.into()).is_err());
        doc.set("/Pokédex/Unown", "Seen".into()).unwrap();
        doc.set("/Pokédex/Chansey", "Caught".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        let at = ITEMS + 18 * 16;
        assert_eq!((out[at], out[at + 12]), (3, 2));
        let back = parse(&out).unwrap();
        assert_eq!(*back.view, *doc.view);
        verify_party_stats(&back.view, Gen::G8b);
    }

    /// `PKM_SAMPLES=<dir> cargo test pkm_bdsp::tests::real_saves -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_saves() {
        super::super::pkm::check_real_saves(looks, parse, |_| Gen::G8b);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
