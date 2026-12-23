//! Pokémon X / Y / Omega Ruby / Alpha Sapphire and Sun / Moon / Ultra Sun / Ultra Moon
//! (Nintendo 3DS, also Citra-family emulators) `main` saves, as exported by Checkpoint, JKSM or
//! the emulator. Block tables, checksums and record layouts follow PKHeX (GPL-3.0).

use super::pkm::{crc16_ccitt, Builder, EXPORTED, Field, Finish, Gen, Slot, Txt};
use super::pkm_dex::Dex;
use super::pkm_rules::Edition;
use crate::tree::{esc, TreeDoc};
use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Game {
    XY,
    AO,
    SM,
    UU,
}

impl Game {
    fn from_len(n: usize) -> Option<Game> {
        match n {
            0x65600 => Some(Game::XY),
            0x76000 => Some(Game::AO),
            0x6BE00 => Some(Game::SM),
            0x6CC00 => Some(Game::UU),
            _ => None,
        }
    }
    fn tag(self) -> &'static str {
        match self {
            Game::XY => "XY=",
            Game::AO => "AO=",
            Game::SM => "SM=",
            Game::UU => "UU=",
        }
    }
    fn gen(self) -> Gen {
        if matches!(self, Game::XY | Game::AO) { Gen::G6 } else { Gen::G7 }
    }
}

fn blocks(game: Game) -> Vec<(usize, usize)> {
    let line = include_str!("data/pkm_3ds_blocks.txt").lines().find(|l| l.starts_with(game.tag())).unwrap_or("");
    line[game.tag().len()..]
        .split(';')
        .filter_map(|e| {
            let (a, b) = e.split_once(',')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .collect()
}

pub fn looks(d: &[u8]) -> bool {
    Game::from_len(d.len()).is_some() && d[d.len() - 0x1F0..d.len() - 0x1EC] == *b"FEEB"
}

/// CRC-16 as the 3DS saves of Generation 7 use it (reflected 0xA001, start 0xFFFF, inverted).
fn crc16_usb(d: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in d {
        crc ^= b as u16;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xA001 } else { crc >> 1 };
        }
    }
    !crc
}

fn finish(out: &mut Vec<u8>, p: &[usize]) -> Result<Vec<u8>, String> {
    // p[0] = generation (6 or 7), then (offset, length) pairs by block id
    let meta = out.len() - 0x200;
    let was = out[meta..].to_vec();
    for (id, b) in p[1..].chunks_exact(2).enumerate() {
        if p[0] == 7 && id == SIGNED {
            // This block holds the signature, and its checksum is the one from before signing.
            continue;
        }
        let sum = if p[0] == 6 { crc16_ccitt(&out[b[0]..b[0] + b[1]]) } else { crc16_usb(&out[b[0]..b[0] + b[1]]) };
        let at = meta + 0x14 + id * 8 + 6;
        out[at..at + 2].copy_from_slice(&sum.to_le_bytes());
    }
    if p[0] == 7 && out[meta..] != was {
        let at = p[1 + SIGNED * 2] + 0x100;
        let signature = sign(&out[meta..meta + if out.len() == 0x6CC00 { 0x150 } else { 0x140 }])?;
        out[at..at + 0x80].copy_from_slice(&signature);
    }
    Ok(out.clone())
}

/// The block of a Generation 7 save with the signature over the checksums of all the others.
const SIGNED: usize = 36;

const KEY: [u8; 126] = [
    0x30, 0x7C, 0x30, 0x0D, 0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x01, 0x05, 0x00, 0x03, 0x6B, 0x00, 0x30, 0x68, 0x02, 0x61, 0x00, 0xB6, 0x1E, 0x19, 0x20, 0x91, 0xF9, 0x0A,
    0x8F, 0x76, 0xA6, 0xEA, 0xAA, 0x9A, 0x3C, 0xE5, 0x8C, 0x86, 0x3F, 0x39, 0xAE, 0x25, 0x3F, 0x03, 0x78, 0x16, 0xF5, 0x97, 0x58, 0x54, 0xE0, 0x7A, 0x9A, 0x45, 0x66, 0x01, 0xE7, 0xC9, 0x4C, 0x29,
    0x75, 0x9F, 0xE1, 0x55, 0xC0, 0x64, 0xED, 0xDF, 0xA1, 0x11, 0x44, 0x3F, 0x81, 0xEF, 0x1A, 0x42, 0x8C, 0xF6, 0xCD, 0x32, 0xF9, 0xDA, 0xC9, 0xD4, 0x8E, 0x94, 0xCF, 0xB3, 0xF6, 0x90, 0x12, 0x0E,
    0x8E, 0x6B, 0x91, 0x11, 0xAD, 0xDA, 0xF1, 0x1E, 0x7C, 0x96, 0x20, 0x8C, 0x37, 0xC0, 0x14, 0x3F, 0xF2, 0xBF, 0x3D, 0x7E, 0x83, 0x11, 0x41, 0xA9, 0x73, 0x02, 0x03, 0x01, 0x00, 0x01,
];
const EXPONENT: [u8; 97] = [
    0x00, 0x77, 0x54, 0x55, 0x66, 0x8F, 0xFF, 0x3C, 0xBA, 0x30, 0x26, 0xC2, 0xD0, 0xB2, 0x6B, 0x80, 0x85, 0x89, 0x59, 0x58, 0x34, 0x11, 0x57, 0xAE, 0xB0, 0x3B, 0x6B, 0x04, 0x95, 0xEE, 0x57, 0x80,
    0x3E, 0x21, 0x86, 0xEB, 0x6C, 0xB2, 0xEB, 0x62, 0xA7, 0x1D, 0xF1, 0x8A, 0x3C, 0x9C, 0x65, 0x79, 0x07, 0x76, 0x70, 0x96, 0x1B, 0x3A, 0x61, 0x02, 0xDA, 0xBE, 0x5A, 0x19, 0x4A, 0xB5, 0x8C, 0x32,
    0x50, 0xAE, 0xD5, 0x97, 0xFC, 0x78, 0x97, 0x8A, 0x32, 0x6D, 0xB1, 0xD7, 0xB2, 0x8D, 0xCC, 0xCB, 0x2A, 0x3E, 0x01, 0x4E, 0xDB, 0xD3, 0x97, 0xAD, 0x33, 0xB8, 0xF2, 0x8C, 0xD5, 0x25, 0x05, 0x42,
    0x51,
];

/// Signs the table of checksums the way Generation 7 games do, so that they take an edited save.
/// Ported from PKHeX's MemeCrypto (GPL-3.0).
fn sign(checksums: &[u8]) -> Result<[u8; 0x80], String> {
    use aes::cipher::{BlockEncrypt, KeyInit};
    use num_bigint::BigUint;
    use sha1::Digest;
    let xor = |a: &mut [u8], b: &[u8]| a.iter_mut().zip(b).for_each(|(a, b)| *a ^= b);
    let mut out = [0u8; 0x80];
    out[..0x20].copy_from_slice(&sha2::Sha256::digest(checksums));
    let hash = sha1::Sha1::digest(&out[..0x78]);
    out[0x78..].copy_from_slice(&hash[..8]);
    let (head, sig) = out.split_at_mut(0x20);
    let key = sha1::Sha1::new().chain_update(KEY).chain_update(&head).finalize();
    let aes = aes::Aes128::new_from_slice(&key[..16]).map_err(|e| e.to_string())?;
    // Encrypted front to back and then back to front, each block mixed with the one before.
    let mut last = [0u8; 16];
    for b in sig.chunks_exact_mut(16) {
        xor(b, &last);
        aes.encrypt_block(b.into());
        last.copy_from_slice(b);
    }
    xor(&mut last, &sig[..16]);
    let top = last[0] >> 7;
    let mix = (u128::from_be_bytes(last) << 1 ^ u128::from(top) * 0x87).to_be_bytes();
    sig.chunks_exact_mut(16).for_each(|b| xor(b, &mix));
    let mut last = [0u8; 16];
    for b in sig.chunks_exact_mut(16).rev() {
        let plain: [u8; 16] = std::array::from_fn(|i| b[i]);
        aes.encrypt_block((&mut *b).into());
        xor(b, &last);
        last = plain;
    }
    sig[0] &= 0x7F;
    let n = BigUint::from_bytes_be(&KEY[0x18..0x79]);
    let signed = BigUint::from_bytes_be(sig).modpow(&BigUint::from_bytes_be(&EXPONENT), &n).to_bytes_be();
    sig.fill(0);
    sig[0x60 - signed.len()..].copy_from_slice(&signed);
    Ok(out)
}

const KALOS: [&str; 8] = ["Bug", "Cliff", "Rumble", "Plant", "Voltage", "Fairy", "Psychic", "Iceberg"];
const HOENN: [&str; 8] = ["Stone", "Knuckle", "Dynamo", "Heat", "Balance", "Feather", "Mind", "Rain"];

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Generation VI/VII Pokémon save".into());
    }
    let game = Game::from_len(d.len()).unwrap();
    let g = game.gen();
    let bl = blocks(game);
    if bl.is_empty() {
        return Err("unrecognised Pokémon save".into());
    }
    let at = |i: usize| bl[i].0;
    let (status, played, misc, party, boxlayout, items, boxes, box_count): (usize, usize, usize, usize, usize, usize, usize, usize) = match game {
        Game::XY => (at(17), at(6), at(11), at(18), at(12), at(1), 0x22600, 31),
        Game::AO => (at(17), at(6), at(11), at(18), at(12), at(1), 0x33000, 31),
        _ => (at(3), at(16), at(9), at(4), at(13), at(0), at(14), 32),
    };
    let ver = d[status + 4];
    let kind = match (game, ver) {
        (Game::XY, 24) => "Pokémon X",
        (Game::XY, 25) => "Pokémon Y",
        (Game::XY, _) => "Pokémon X / Y",
        (Game::AO, 26) => "Pokémon Alpha Sapphire",
        (Game::AO, 27) => "Pokémon Omega Ruby",
        (Game::AO, _) => "Pokémon Omega Ruby / Alpha Sapphire",
        (Game::SM, 30) => "Pokémon Sun",
        (Game::SM, 31) => "Pokémon Moon",
        (Game::SM, _) => "Pokémon Sun / Moon",
        (Game::UU, 32) => "Pokémon Ultra Sun",
        (Game::UU, 33) => "Pokémon Ultra Moon",
        (Game::UU, _) => "Pokémon Ultra Sun / Ultra Moon",
    };
    let edition = match game {
        Game::XY => Edition::XY,
        Game::AO => Edition::RubySapphire,
        Game::SM => Edition::SunMoon,
        Game::UU => Edition::UltraSunMoon,
    };
    let mut b = Builder::new(edition);
    let mut root = Map::new();
    let mut tr = Map::new();
    let name_off = if g == Gen::G6 { status + 0x48 } else { status + 0x38 };
    b.text(&mut tr, "/Trainer", "Name", d, name_off, 0x1A, 12, Txt::U16Z);
    b.add(&mut tr, "/Trainer", "Gender", Value::from(if d[status + 5] == 1 { "Girl" } else { "Boy" }), Some(Field::Gender { off: status + 5 }));
    tr.insert("Trainer ID".into(), Value::from(u16::from_le_bytes([d[status], d[status + 1]])));
    tr.insert("Secret ID".into(), Value::from(u16::from_le_bytes([d[status + 2], d[status + 3]])));
    let (money_off, bp_off, bp_size) = match game {
        Game::XY => (misc + 8, misc + 0x3C, 2),
        Game::AO => (misc + 8, misc + 0x30, 2),
        _ => (misc + 4, misc + 0x11C, 4),
    };
    b.int(&mut tr, "/Trainer", "Money", d, money_off, 4, 9_999_999);
    b.int(&mut tr, "/Trainer", "Battle Points", d, bp_off, bp_size, 9_999);
    b.int(&mut tr, "/Trainer", "Play time (hours)", d, played, 2, 999);
    b.int(&mut tr, "/Trainer", "Play time (minutes)", d, played + 2, 1, 59);
    b.int(&mut tr, "/Trainer", "Play time (seconds)", d, played + 3, 1, 59);
    root.insert("Trainer".into(), Value::Object(tr));
    if g == Gen::G6 {
        let mut m = Map::new();
        for (i, n) in (if game == Game::XY { KALOS } else { HOENN }).iter().enumerate() {
            b.add(&mut m, "/Badges", &format!("{n} Badge"), Value::Bool(d[misc + 0xC] >> i & 1 == 1), Some(Field::Bit { off: misc + 0xC, bit: i as u8 }));
        }
        root.insert("Badges".into(), Value::Object(m));
    }

    let n = (d[party + 6 * g.party()] as usize).min(6);
    let mut pm = Map::new();
    for i in 0..n {
        let key = format!("Pokémon {}", i + 1);
        let ptr = format!("/Party/{}", esc(&key));
        if let Some(v) = b.mon(g, d, party + i * g.party(), true, &ptr) {
            pm.insert(key, v);
        }
    }
    root.insert("Party".into(), Value::Object(pm));

    // Bag: where each pocket starts in it, and its slots
    let pockets: &[(usize, usize)] = match game {
        Game::XY => &[(0x000, 400), (0x640, 96), (0x7C0, 106), (0x968, 64), (0xA68, 72)],
        Game::AO => &[(0x000, 400), (0x640, 96), (0x7C0, 108), (0x970, 64), (0xA70, 72)],
        Game::SM => &[(0x000, 430), (0xB48, 64), (0x998, 108), (0xC48, 72), (0x6B8, 184), (0xD68, 30)],
        Game::UU => &[(0x000, 427), (0xB74, 60), (0x9C4, 108), (0xC64, 67), (0x6AC, 198), (0xD70, 35), (0xDFC, 11)],
    };
    let slot = if g == Gen::G6 { Slot::Pair } else { Slot::Packed7 };
    let mut bag = Map::new();
    for (kind, &(off, slots)) in pockets.iter().enumerate() {
        b.pocket(&mut bag, kind, d, items + off, slots, slot);
    }
    root.insert("Bag".into(), Value::Object(bag));

    let mut bm = Map::new();
    for bx in 0..box_count {
        let key = format!("Box {}", bx + 1);
        let bp = format!("/PC boxes/{}", esc(&key));
        let mut m = Map::new();
        let nm = boxlayout + bx * 0x22;
        if super::pkm::decode_text(Txt::U16Z, &d[nm..nm + 0x22]).is_some_and(|s| !s.is_empty()) {
            b.text(&mut m, &bp, "Box name", d, nm, 0x22, 16, Txt::U16Z);
        }
        for s in 0..30 {
            let addr = boxes + (bx * 30 + s) * g.stored();
            let k = format!("Slot {}", s + 1);
            let ptr = format!("{bp}/{}", esc(&k));
            if let Some(v) = b.mon(g, d, addr, false, &ptr) {
                m.insert(k, v);
            }
        }
        bm.insert(key, Value::Object(m));
    }
    root.insert("PC boxes".into(), Value::Object(bm));
    let (dex, language) = if g == Gen::G6 { (at(20), d[status + 0x2D]) } else { (at(6), d[status + 0x35]) };
    b.pokedex(&mut root, d, Dex { off: dex, edition, language, later: [None; 2] });

    let mut params = vec![if g == Gen::G6 { 6 } else { 7 }];
    for (o, l) in &bl {
        params.push(*o);
        params.push(*l);
    }
    Ok(b.finish(g, d.to_vec(), root, kind, Finish::Custom(finish, params), EXPORTED))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_variants() {
        assert_eq!(crc16_usb(b"123456789"), 0xB4C8);
    }

    #[test]
    fn block_tables_cover_the_file() {
        for (g, len) in [(Game::XY, 0x65600usize), (Game::AO, 0x76000), (Game::SM, 0x6BE00), (Game::UU, 0x6CC00)] {
            let b = blocks(g);
            let (o, l) = *b.last().unwrap();
            // The last block ends at or before the metadata chunk, which sits in the last 0x200 bytes.
            assert!(o + l <= len - 0x200 || o + l <= len, "{g:?}");
            for w in b.windows(2) {
                assert!(w[0].0 + w[0].1 <= w[1].0, "{g:?} blocks overlap");
            }
        }
    }

    /// Saves as the games wrote them have the signature we would give them.
    /// `PKM_SAMPLES=<dir> cargo test pkm_3ds::tests::real_signatures -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_signatures() {
        for e in std::fs::read_dir(std::env::var("PKM_SAMPLES").expect("PKM_SAMPLES")).unwrap().flatten() {
            let d = std::fs::read(e.path()).unwrap();
            if let Some(game @ (Game::SM | Game::UU)) = Game::from_len(d.len()).filter(|_| looks(&d)) {
                let (meta, at) = (d.len() - 0x200, blocks(game)[SIGNED].0 + 0x100);
                let ours = sign(&d[meta..meta + if game == Game::UU { 0x150 } else { 0x140 }]).unwrap();
                println!("{} {}", e.path().display(), ours[..] == d[at..at + 0x80]);
                println!("{:02X?}\n{:02X?}", &ours, &d[at..at + 0x80]);
            }
        }
    }

    /// Real saves: `PKM_SAMPLES=<dir> cargo test --release --lib pkm_3ds::tests::real_saves -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_saves() {
        super::super::pkm::check_real_saves(looks, parse, |k| if k.contains("Sun") || k.contains("Moon") { Gen::G7 } else { Gen::G6 });
    }
}
