//! Telltale's episodic games of 2013 to 2017 (`_saveslot1_autosave.bundle`): a head with the size
//! of three parts, then the parts, each kept plain or in deflated blocks of 64 KB. The third part
//! holds a bundle of property sets, which list their values by type, in the order of their keys.
//! A key is the CRC-64 of the value's name, so only values whose names are known are shown.

use super::bytes::{size_at, u32_at, u64_at};
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;
use std::io::{Read, Write};

/// CRC-64 (ECMA-182) of a name in small letters.
const fn key(name: &str) -> u64 {
    let name = name.as_bytes();
    let (mut crc, mut i) = (0u64, 0);
    while i < name.len() {
        crc ^= (name[i].to_ascii_lowercase() as u64) << 56;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc >> 63 == 1 { crc << 1 ^ 0x42F0_E1EB_A9EA_3693 } else { crc << 1 };
            bit += 1;
        }
        i += 1;
    }
    crc
}

const BOOL: u64 = key("bool");
const INT: u64 = key("int32");
const BLOCK: usize = 0x10000;
/// The largest save seen unpacks to 5 MB.
const MOST: usize = 64 << 20;
const PACKED: u32 = 0x8000_0000;

struct Game {
    kind: &'static str,
    /// Yes or no values: the group and label shown, and the name in the game.
    flags: &'static [(&'static str, &'static str, &'static str)],
    money: Option<&'static str>,
}

const GAMES: [Game; 6] = [
    Game { kind: "The Wolf Among Us save", flags: &WOLF, money: None },
    Game { kind: "Tales from the Borderlands save", flags: &BORDERLANDS, money: Some("Current Money - Fiona") },
    Game { kind: "Batman: The Telltale Series save", flags: &BATMAN, money: None },
    Game { kind: "Minecraft: Story Mode Season Two save", flags: &MINECRAFT_2, money: None },
    Game { kind: "Minecraft: Story Mode save", flags: &MINECRAFT, money: None },
    Game { kind: "The Walking Dead: Season Two save", flags: &WALKING_DEAD_2, money: None },
];

/// Where the third part starts, how many blocks it has and where each starts behind that place.
struct Blocks {
    start: usize,
    offsets: Vec<usize>,
}

fn blocks(d: &[u8], start: usize) -> Option<Blocks> {
    let count = size_at(d, start + 8).filter(|n| (1..=MOST / BLOCK).contains(n))?;
    if d.get(start..start + 4) != Some(b"ZCTT") || size_at(d, start + 4) != Some(BLOCK) {
        return None;
    }
    let offsets: Vec<usize> = (0..=count).map(|i| u64_at(d, start + 12 + 8 * i).and_then(|n| usize::try_from(n).ok())).collect::<Option<_>>()?;
    let sound = offsets[0] == 12 + 8 * offsets.len() && offsets.windows(2).all(|w| w[0] < w[1]) && offsets[count] <= d.len() - start;
    sound.then_some(Blocks { start, offsets })
}

/// The packed third part.
fn part(d: &[u8]) -> Option<Blocks> {
    if !matches!(d.get(..4)?, b"5VSM" | b"6VSM") {
        return None;
    }
    let sizes = [u32_at(d, 4)?, u32_at(d, 8)?, u32_at(d, 12)?];
    let types = size_at(d, 16).filter(|n| *n < 100)?;
    let len = |s: u32| (s & !PACKED) as usize;
    let start = (20 + 12 * types).checked_add(len(sizes[0]))?.checked_add(len(sizes[1])).filter(|s| *s < d.len())?;
    let b = blocks(d, start).filter(|_| sizes[2] & PACKED != 0)?;
    (*b.offsets.last()? == len(sizes[2]) && start + len(sizes[2]) == d.len()).then_some(b)
}

fn unpack(d: &[u8], b: &Blocks) -> Option<Vec<u8>> {
    let mut out = vec![];
    for w in b.offsets.windows(2) {
        let mut plain = vec![];
        flate2::read::DeflateDecoder::new(&d[b.start + w[0]..b.start + w[1]]).take(BLOCK as u64 + 1).read_to_end(&mut plain).ok()?;
        if plain.len() != BLOCK {
            return None;
        }
        out.append(&mut plain);
    }
    Some(out)
}

/// Packs the blocks again that changed; the rest stay as they are.
fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some((b, old)) = part(outer).and_then(|b| unpack(outer, &b).map(|o| (b, o))) else { return outer.to_vec() };
    let mut offsets = vec![b.offsets[0]];
    let mut body = vec![];
    for (i, w) in b.offsets.windows(2).enumerate() {
        let at = i * BLOCK..(i + 1) * BLOCK;
        if inner[at.clone()] == old[at.clone()] {
            body.extend(&outer[b.start + w[0]..b.start + w[1]]);
        } else {
            let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::best());
            z.write_all(&inner[at]).expect("written to memory");
            body.extend(z.finish().expect("written to memory"));
        }
        offsets.push(b.offsets[0] + body.len());
    }
    let mut out = outer[..b.start + 12].to_vec();
    let size = offsets[offsets.len() - 1] as u32 | PACKED;
    out[12..16].copy_from_slice(&size.to_le_bytes());
    out.extend(offsets.iter().flat_map(|o| (*o as u64).to_le_bytes()));
    out.extend(body);
    out
}

/// The keys of a list of values of one type and where their values are.
fn list(m: &[u8], at: usize, of: u64, size: usize) -> Option<Vec<(u64, usize)>> {
    let count = size_at(m, at + 8).filter(|n| u64_at(m, at) == Some(of) && *n < 10_000)?;
    let mut all: Vec<(u64, usize)> = vec![];
    for p in (0..count).map(|i| at + 12 + (8 + size) * i) {
        let key = u64_at(m, p).filter(|k| all.last().is_none_or(|l| l.0 < *k))?;
        all.push((key, p + 8));
    }
    (m.len() >= at + 12 + (8 + size) * count).then_some(all)
}

struct Found {
    game: &'static Game,
    flags: Vec<(u64, usize)>,
    ints: Vec<(u64, usize)>,
}

/// The list with the story of a game: the one with the most of its names.
fn find(m: &[u8]) -> Option<Found> {
    let names: Vec<Vec<u64>> = GAMES.iter().map(|g| g.flags.iter().map(|f| key(f.2)).collect()).collect();
    let mut best = (1, None);
    for at in memchr::memmem::find_iter(m, &BOOL.to_le_bytes()) {
        let Some(flags) = list(m, at, BOOL, 1).filter(|l| l.iter().all(|f| matches!(m[f.1], b'0' | b'1'))) else { continue };
        let known = |names: &[u64]| flags.iter().filter(|f| names.contains(&f.0)).count();
        // A season can carry over what happened in the one before, so later seasons stand first.
        let Some((game, known)) = GAMES.iter().zip(&names).map(|(g, n)| (g, known(n))).find(|g| g.1 > 1) else { continue };
        if known > best.0 {
            let ints = list(m, at + 12 + 9 * flags.len(), INT, 4).unwrap_or_default();
            best = (known, Some(Found { game, flags, ints }));
        }
    }
    best.1
}

fn open(d: &[u8]) -> Option<(Vec<u8>, Found)> {
    let m = unpack(d, &part(d)?)?;
    let found = find(&m)?;
    Some((m, found))
}

pub fn looks(d: &[u8]) -> bool {
    part(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (m, found) = open(d).ok_or("This save has no story values with a known name.")?;
    let mut b = Builder::new(&m);
    b.inside(d, put);
    let place = |l: &[(u64, usize)], name: &str| l.iter().find(|f| f.0 == key(name)).map(|f| f.1);
    if let Some(at) = found.game.money.and_then(|name| place(&found.ints, name)) {
        // The highest in public saves.
        b.ranged(&["Fiona", "Money"], at, Kind::I32, 0, 1260);
    }
    let mut listed = 0;
    let answers = Choices::new(&[("Yes".to_string(), b'1'.into()), ("No".to_string(), b'0'.into())]);
    for (group, label, name) in found.game.flags {
        let Some(at) = place(&found.flags, name) else { continue };
        let column = if *group == "Items" { "Carried" } else { "Happened" };
        b.pick_from(&[group, label, column], at, Kind::U8, &answers);
        listed += 1;
    }
    b.info(&["Story", "Values listed"], listed);
    Ok(b.finish(found.game.kind, Checksum::None))
}

const WOLF: [(&str, &str, &str); 9] = [
    ("Episode 1", "Chose Lawrence first", "Fables101 - Chose Lawrence first"),
    ("Episode 1", "Gave Colin a drink", "Fables101 - Gave Colin a drink"),
    ("Episode 1", "Gave Faith money", "Fables101 - Gave Faith money"),
    ("Episode 1", "Lawrence alive", "Fables101 - Lawrence alive"),
    ("Episode 2", "Beauty mentioned Crooked Man", "Fables102 - Beauty mentioned Crooked Man"),
    ("Episode 2", "Found Lily's note", "Fables102 - Found Lily's note"),
    ("Episode 3", "Met Flycatcher", "Fables103 - Met Flycatcher"),
    ("Episode 3", "Helped Flycatcher", "Fables103 - Helped Flycatcher"),
    ("Episode 3", "Stole money", "Fables103 - Stole money"),
];

const BORDERLANDS: [(&str, &str, &str); 27] = [
    ("Episode 1", "Shot August", "Episode 101 - Shot August"),
    ("Episode 1", "Sold Vaughn out", "Episode 101 - Sold Vaughn out"),
    ("Episode 1", "Rhys has shield", "Episode 101 - Rhys has shield"),
    ("Episode 1", "Have bullet left over", "Episode 101 - Have bullet left over"),
    ("Episode 2", "Went to Hollowpoint", "Episode 102 - Went to Hollowpoint"),
    ("Episode 2", "Went to Old Haven", "Episode 102 - Went to Old Haven"),
    ("Episode 2", "Met Springs", "Episode 102 - Met Springs"),
    ("Episode 2", "Told Vaughn about Jack", "Episode 102 - Told Vaughn about Jack"),
    ("Episode 2", "Fiona opened Sasha's box", "Episode 102 - Fiona opened Sasha's box"),
    ("Episode 2", "Fiona found three grenades", "Episode 102 - Fiona found three grenades"),
    ("Episode 2", "Scooter cash", "Episode 102 - Scooter cash"),
    ("Episode 2", "Upgrade Scooter", "Episode 102 - Upgrade Scooter"),
    ("Episode 2", "Upgrade any", "Episode 102 - Upgrade any"),
    ("Episode 3", "Blamed August", "Episode 103 - Blamed August"),
    ("Episode 3", "Blamed Vasquez", "Episode 103 - Blamed Vasquez"),
    ("Episode 3", "Gave Sasha flower", "Episode 103 - Gave Sasha flower"),
    ("Episode 3", "Rhys shot August", "Episode 103 - Rhys shot August"),
    ("Episode 3", "Rhys shot Vasquez", "Episode 103 - Rhys shot Vasquez"),
    ("Episode 3", "Told Athena to kill Cassius", "Episode 103 - Told Athena to kill Cassius"),
    ("Items", "Bullets", "bHasBullets"),
    ("Items", "Upgraded derringer", "bHasDerringerUpgraded"),
    ("Items", "Eyeball", "bHasEyeball"),
    ("Items", "Felix's gift box", "bHasFelixGiftBox"),
    ("Items", "Flashbang", "bHasFlashbangOne"),
    ("Items", "Gortys beacon", "bHasGortysBeacon"),
    ("Items", "Stun baton", "bHasStunBaton"),
    ("Items", "Vasquez's face", "bHasVasquezFace"),
];

const BATMAN: [(&str, &str, &str); 8] = [
    ("Episode 2", "Forgave Alfred", "Episode 102 - Forgave Alfred"),
    ("Episode 2", "Supported Harvey", "Episode 102 - Supported Harvey"),
    ("Episode 2", "Funding Harvey", "Episode 102 - Funding Harvey"),
    ("Episode 2", "Tried to kiss Selina", "Episode 102 - Tried to kiss Selina"),
    ("Episode 2", "Visited Hill as Bruce", "Episode 102 - Visited Hill as Bruce"),
    ("Episode 4", "Went after Harvey", "Episode 104 - Went after Harvey"),
    ("Episode 4", "Visit Harvey as Bruce", "Episode 104 - Visit Harvey as Bruce"),
    ("Episode 4", "Harvey in Arkham", "Episode 104 - Harvey in Arkham"),
];

const MINECRAFT: [(&str, &str, &str); 18] = [
    ("Episode 1", "Won building competition", "Episode 101 - Won building competition"),
    ("Episode 1", "Told Reuben run", "Episode 101 - Told Reuben run"),
    ("Episode 1", "Lukas left", "Episode 101 - Lukas left"),
    ("Episode 1", "Punched Ivor", "Episode 101 - Punched Ivor"),
    ("Episode 1", "Jesse stole potion", "Episode 101 - Jesse stole potion"),
    ("Episode 1", "Crafted bow", "Episode 101 - Crafted bow"),
    ("Episode 1", "Crafted lever", "Episode 101 - Crafted lever"),
    ("Episode 1", "Wanted to jump", "Episode 101 - Wanted to jump"),
    ("Episode 1", "Chose Ellie", "Episode 101 - Chose Ellie"),
    ("Episode 1", "Saved Petra", "Episode 101 - Saved Petra"),
    ("Episode 1", "Entered portal first", "Episode 101 - Entered portal first"),
    ("Episode 3", "Chose Magnus", "Episode 103 - Chose Magnus"),
    ("Episode 3", "Let Lukas lead", "Episode 103 - Let Lukas lead"),
    ("Episode 3", "Said don't touch pig", "Episode 103 - Said dont touch pig"),
    ("Episode 4", "Lukas left", "Episode 104 - Lukas left"),
    ("Episode 4", "Took cake", "Episode 104 - Took cake"),
    ("Episode 5", "Destroyed lava house", "Episode 105 - Destroyed lava house"),
    ("Episode 7", "Saved Petra", "Episode 107 - Saved Petra"),
];

const MINECRAFT_2: [(&str, &str, &str); 12] = [
    ("Season One", "Chose Magnus", "Episode 103 - Chose Magnus"),
    ("Episode 1", "Chose Jack", "Episode 201 - Chose Jack"),
    ("Episode 1", "Chose wall", "Episode 201 - Chose wall"),
    ("Episode 1", "Left Radar in charge", "Episode 201 - Left Radar in charge"),
    ("Episode 2", "Hugged Radar", "Episode 202 - Hugged Radar"),
    ("Episode 2", "Left Stella", "Episode 202 - Left Stella"),
    ("Episode 2", "Sent Jack after clock", "Episode 202 - Sent Jack after clock"),
    ("Episode 3", "Left Nurm", "Episode 203 - Left Nurm"),
    ("Episode 3", "Stella joined team", "Episode 203 - Stella joined team"),
    ("Episode 4", "Gave Xara bed", "Episode 204 - Gave Xara bed"),
    ("Episode 4", "Left Radar", "Episode 204 - Left Radar"),
    ("Episode 4", "Let Jack fall", "Episode 204 - Let Jack fall"),
];

const WALKING_DEAD_2: [(&str, &str, &str); 27] = [
    ("Season One", "Lied to Hershel", "Episode 101 - Lied to Hershel"),
    ("Season One", "Chopped leg", "Episode 102 - Chopped leg"),
    ("Season One", "Stole food from car", "Episode 102 - Stole food from car"),
    ("Season One", "Killed zombie boy", "Episode 104 - Killed zombie boy"),
    ("Season One", "Saved Ben", "Episode 104 - Saved Ben"),
    ("Season One", "With Ben", "Episode 104 - With Ben"),
    ("Season One", "With Kenny", "Episode 104 - With Kenny"),
    ("Season One", "With Christa and Omid", "Episode 104 - With Christa and Omid"),
    ("Season One", "Clementine shot Lee", "Episode 105 - Clementine shot Lee"),
    ("400 Days", "Left Eddie", "Episode 106 - Left Eddie"),
    ("400 Days", "Left Nate", "Episode 106 - Left Nate"),
    ("Episode 1", "Helped Christa", "Episode 201 - Helped Christa"),
    ("Episode 1", "Stole watch", "Episode 201 - Stole watch"),
    ("Episode 1", "Asked about baby", "Episode 201 - Asked about baby"),
    ("Episode 2", "Drank with Nick", "Episode 202 - Drank with Nick"),
    ("Episode 2", "Surrendered", "Episode 202 - Surrendered"),
    ("Episode 3", "Helped Sarah", "Episode 203 - Helped Sarah"),
    ("Episode 3", "Spoke up for Sarah", "Episode 203 - Spoke up for Sarah"),
    ("Episode 3", "Watched Kenny kill Carver", "Episode 203 - Watched Kenny kill Carver"),
    ("Episode 3", "Chopped Sarita's arm", "Episode 203 - Chopped Sarita's arm"),
    ("Episode 4", "Saved Sarah", "Episode 204 - Saved Sarah"),
    ("Episode 4", "Gave Rebecca pills", "Episode 204 - Gave Rebecca pills"),
    ("Episode 4", "Saw Kenny's eye", "Episode 204 - Saw Kenny's eye"),
    ("Episode 4", "Took file", "Episode 204 - Took file"),
    ("Episode 4", "Shot Rebecca", "Episode 204 - Shot Rebecca"),
    ("Items", "Hammer", "bHasHammer"),
    ("Items", "Watch", "bHasWatch"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// A save with the first four values of `game`, the first of them true, and money if it has any.
    fn sample(game: &Game) -> Vec<u8> {
        let mut flags: Vec<_> = game.flags.iter().take(4).enumerate().map(|(i, f)| (key(f.2), b'0' + u8::from(i == 0))).collect();
        flags.push((7, b'1'));
        flags.sort_unstable();
        let mut m: Vec<u8> = (0..70_000u32).map(|i| (i % 251) as u8).collect();
        m.extend(BOOL.to_le_bytes());
        m.extend((flags.len() as u32).to_le_bytes());
        for (key, v) in flags {
            m.extend(key.to_le_bytes());
            m.push(v);
        }
        if let Some(name) = game.money {
            m.extend(INT.to_le_bytes());
            m.extend(1u32.to_le_bytes());
            m.extend(key(name).to_le_bytes());
            m.extend(1260u32.to_le_bytes());
        }
        m.resize(2 * BLOCK, 0);
        let mut d = [b"5VSM", &3u32.to_le_bytes()[..], &0u32.to_le_bytes(), &PACKED.to_le_bytes(), &1u32.to_le_bytes(), &[9; 12], &[1, 2, 3], b"ZCTT"].concat();
        d.extend((BLOCK as u32).to_le_bytes());
        d.extend(2u32.to_le_bytes());
        let packed: Vec<Vec<u8>> = m
            .chunks(BLOCK)
            .map(|c| {
                let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::fast());
                z.write_all(c).unwrap();
                z.finish().unwrap()
            })
            .collect();
        let sizes = [36, packed[0].len(), packed[1].len()];
        for n in 1..=3 {
            d.extend((sizes[..n].iter().sum::<usize>() as u64).to_le_bytes());
        }
        let size = sizes.iter().sum::<usize>() as u32 | PACKED;
        d[12..16].copy_from_slice(&size.to_le_bytes());
        d.extend(packed.concat());
        d
    }

    #[test]
    fn names_have_the_keys_of_the_games() {
        assert_eq!(key("PropertySet"), 0xCD75_DC4F_6B9F_15D2);
        assert_eq!(key("Current Money - Fiona"), 0xDFBF_CC49_250C_309C);
        assert_eq!(key("Episode 101 - Shot August"), 0xD923_AD21_1F77_D13A);
    }

    #[test]
    fn every_game_opens_and_changes() {
        for game in &GAMES {
            let d = sample(game);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!((&*doc.kind_name, &doc.to_bytes().unwrap()), (game.kind, &d));
            let at = |i: usize| format!("/{}/{}/Happened", game.flags[i].0, game.flags[i].1);
            assert_eq!([0, 1].map(|i| doc.view.pointer(&at(i)).unwrap().clone()), ["Yes", "No"]);
            doc.set(&at(0), "No".into()).unwrap();
            doc.set(&at(1), "Yes".into()).unwrap();
            if game.money.is_some() {
                assert_eq!(doc.view["Fiona"]["Money"], 1260);
                doc.set("/Fiona/Money", 1_000.into()).unwrap();
            }
            let again = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(again.view, doc.view);
            assert_eq!([0, 1].map(|i| again.view.pointer(&at(i)).unwrap().clone()), ["No", "Yes"]);
        }
    }

    #[test]
    fn edits_and_cut_saves() {
        let d = sample(&GAMES[1]);
        crate::edit_fuzz::edits_hold("_saveslot1_autosave.bundle", &d, 15);
        assert!((0..d.len()).step_by(41).all(|n| parse(&d[..n]).is_err()));
        let huge = [b"5VSM", &0x7FFF_FFFFu32.to_le_bytes()[..], &0x7FFF_FFFFu32.to_le_bytes(), &[0; 8]].concat();
        assert!(!looks(&huge));
    }
}
