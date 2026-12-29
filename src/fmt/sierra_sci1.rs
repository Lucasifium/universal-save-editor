//! Sierra's adventures of 1990 to 1993 (`SQ4SG.000`, `KQ6SG.000`): the save is a head with the
//! size of the game's memory, a list, and that memory, each packed on its own, the later games
//! with the PKWARE library. In the memory are the global variables, among them the score, and
//! one object for each thing that can be carried, with whoever has it: the player, the number
//! of a room, or -1 when it is used up.

use super::bytes::{size16_at, u16_at};
use super::dcl;
use super::fields::{Builder, Checksum, Choices, Kind};
use super::sierra_sci0::{pack, unpack};
use crate::tree::TreeDoc;

struct Game {
    kind: &'static str,
    /// The object of the game itself, the second global variable.
    name: &'static str,
    /// Address of the byte after the memory that is saved, in each release.
    tops: &'static [usize],
    /// The word of an item that says who has it, and the most points there are.
    owner: usize,
    points: Option<u16>,
    /// How the people are written who can carry things, where it is not the player's object.
    people: &'static [(&'static str, u16)],
    /// The object's name and the name shown.
    items: &'static [(&'static str, &'static str)],
}

/// The first word of every object, and the words with its name and its state.
const OBJECT: u16 = 0x1234;
const NAME: usize = 8;
const GONE: u64 = 0xFFFF;
/// Global variables: the room, once more the room, and the score.
const ROOM: usize = 11;
const ROOM_AGAIN: usize = 13;
const SCORE: usize = 15;
const HIGHEST: usize = 16;
/// No room has a number this high; the addresses of people do.
const ROOMS: u16 = 1000;

/// Until 1992 an object's address is that of its sixth word.
const EARLY: usize = 51296;
const LATE: usize = 54544;

const GAMES: [Game; 6] = [
    Game { kind: "Space Quest IV save", name: "sq4", tops: &[EARLY], owner: 29, points: Some(315), people: &[], items: &SQ4 },
    Game { kind: "Leisure Suit Larry 5 save", name: "LSL5", tops: &[EARLY], owner: 30, points: Some(1000), people: &[("Larry", 23), ("Patti", 24)], items: &LSL5 },
    Game { kind: "The Dagger of Amon Ra save", name: "LB2", tops: &[LATE], owner: 30, points: None, people: &[], items: &LB2 },
    Game { kind: "King's Quest VI save", name: "Kq6", tops: &[LATE, 47458], owner: 30, points: Some(231), people: &[], items: &KQ6 },
    Game { kind: "Space Quest V save", name: "SQ5", tops: &[LATE], owner: 30, points: Some(5000), people: &[], items: &SQ5 },
    Game { kind: "Leisure Suit Larry 6 save", name: "LSL6", tops: &[LATE], owner: 12, points: Some(1000), people: &[], items: &LSL6 },
];

/// The game's memory, and where its packed bytes are.
struct Memory {
    bytes: Vec<u8>,
    from: usize,
    end: usize,
    /// Packed with the PKWARE library, behind a length of its own.
    library: bool,
}

fn memory(d: &[u8]) -> Option<Memory> {
    let size = size16_at(d, 2)?;
    // A few releases have no version text at all, but the end of its line is there.
    let start = 5 + d.get(4..24)?.iter().position(|c| *c == b'\n')?;
    if !d[4..start - 1].iter().all(|c| c.is_ascii_graphic()) {
        return None;
    }
    let library = |at: usize| {
        let from = at + 2 + size16_at(d, at)?;
        let end = from + 2 + size16_at(d, from)?;
        let bytes = dcl::unpack(d.get(from + 2..end)?, size)?;
        (bytes.len() == size).then_some(Memory { bytes, from, end, library: true })
    };
    // King's Quest VI for Windows has one more word here. The older packing may have the same two
    // bytes in this place, so a failure is not the end.
    for at in [start, start + 2] {
        if let Some(m) = (d.get(at + 2..at + 4) == Some(&[0, 6])).then(|| library(at)).flatten() {
            return Some(m);
        }
    }
    let (_, from) = unpack(d, start, 0x1000)?;
    let (bytes, end) = unpack(d, from, size)?;
    (bytes.len() == size).then_some(Memory { bytes, from, end, library: false })
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(m) = memory(outer).filter(|m| m.bytes != inner) else { return outer.to_vec() };
    let mut packed = if m.library { dcl::pack(inner) } else { pack(inner) };
    if m.library {
        // At most 9 bits for a byte of the memory, which is far below 64 KB.
        let len = packed.len() as u16;
        packed.splice(..0, len.to_le_bytes());
    }
    [&outer[..m.from], &packed, &outer[m.end..]].concat()
}

struct Found {
    game: &'static Game,
    globals: usize,
    /// Where each object starts, and its name.
    objects: Vec<(usize, String)>,
}

fn find(m: &[u8]) -> Option<Found> {
    GAMES.iter().flat_map(|g| g.tops.iter().map(move |t| (g, *t))).find_map(|(game, top)| {
        let base = top.checked_sub(m.len())?;
        let name = |at: usize| {
            let from = size16_at(m, at + 2 * NAME)?.checked_sub(base)?;
            let text = m.get(from..)?;
            // Two items of Larry 5 have the German name or a stray byte behind their own.
            let text = &text[..text.iter().take(40).position(|c| *c == b'#' || !(b' '..=b'~').contains(c)).unwrap_or(40).min(text.len())];
            (!text.is_empty()).then(|| String::from_utf8_lossy(text).into_owned())
        };
        let objects: Vec<_> = memchr::memmem::find_iter(m, &OBJECT.to_le_bytes()).filter_map(|at| Some((at, name(at)?))).collect();
        let own = objects.iter().find(|o| o.1 == game.name)?.0 + base + if top == EARLY { 10 } else { 0 };
        let word = |at: usize, i: usize| u16_at(m, at + 2 * i);
        let globals = memchr::memmem::find_iter(m, &(own as u16).to_le_bytes()).find_map(|i| {
            let at = i.checked_sub(2)?;
            let room = word(at, ROOM)?;
            let sound = word(at, 0)? > 9999 && room < ROOMS && word(at, ROOM_AGAIN) == Some(room) && word(at, HIGHEST)? <= 5000;
            sound.then_some(at)
        })?;
        Some(Found { game, globals, objects })
    })
}

pub fn looks(d: &[u8]) -> bool {
    (200..=0xFFFF).contains(&d.len()) && memory(d).is_some_and(|m| find(&m.bytes).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let m = memory(d).ok_or("The game's memory in this save could not be unpacked.")?.bytes;
    let Found { game, globals, objects } = find(&m).ok_or("The game's objects were not found in this save.")?;
    let var = |i: usize| u16_at(&m, globals + 2 * i).unwrap_or(0);
    let mut b = Builder::new(&m);
    b.inside(d, put);
    if let Some(most) = game.points.filter(|p| var(SCORE) <= *p) {
        b.ranged(&["Game", "Score"], globals + 2 * SCORE, Kind::U16, 0, most.into());
        b.info(&["Game", "Highest score"], most);
    }
    b.info(&["Game", "Room"], var(ROOM));
    let player = [("Yes", var(0))];
    let people = if game.people.is_empty() { &player[..] } else { game.people };
    for (object, label) in game.items {
        let Some(at) = objects.iter().find(|o| o.1 == *object).map(|o| o.0 + 2 * game.owner) else { continue };
        let Some(owner) = u16_at(&m, at) else { continue };
        let held = people.iter().any(|p| p.1 == owner);
        // Anything else is not an item, or a thing inside another.
        if !held && owner >= ROOMS && u64::from(owner) != GONE {
            continue;
        }
        let away = if held { GONE } else { owner.into() };
        let mut choices: Vec<(String, u64)> = people.iter().map(|p| (p.0.to_string(), p.1.into())).collect();
        choices.push((if game.people.is_empty() { "No" } else { "Nobody" }.to_string(), away));
        b.pick_from(&["Items", label, "Carried"], at, Kind::U16, &Choices::new(&choices));
    }
    Ok(b.finish(game.kind, Checksum::None))
}

const SQ4: [(&str, &str); 16] = [
    ("buckazoid", "Buckazoids"),
    ("jar", "Jar"),
    ("hintbook", "Hint book"),
    ("pen", "Pen"),
    ("atmCard", "ATM card"),
    ("plug", "Plug"),
    ("cigar", "Cigar"),
    ("matches", "Matches"),
    ("diskette", "Diskette"),
    ("rabbit", "Rabbit"),
    ("battery", "Battery"),
    ("oxygen tank", "Oxygen tank"),
    ("rope", "Rope"),
    ("laptop computer", "Laptop computer"),
    ("paper with gum", "Paper with gum"),
    ("bomb", "Bomb"),
];

/// The three videotapes stay out: they change their names with what is on them.
const LSL5: [(&str, &str); 34] = [
    ("Camcorder", "Camcorder"),
    ("Battery Charger", "Battery charger"),
    ("Michelle Milken's Resume", "Michelle Milken's Resume"),
    ("Hard Disk Cafe Napkin", "Hard Disk Cafe Napkin"),
    ("AeroDork Gold Card", "AeroDork Gold Card"),
    ("Boarding Pass", "Boarding pass"),
    ("AeroDork's In-Flight Magazine", "AeroDork's In-Flight Magazine"),
    ("Some Change", "Some change"),
    ("DayTrotter", "DayTrotter"),
    ("Money", "Money"),
    ("Credit Cards", "Credit cards"),
    ("Membership Tape", "Membership tape"),
    ("DataMan", "DataMan"),
    ("Reverse Biaz DataPak", "Reverse Biaz DataPak"),
    ("P. C. Hammer DataPak", "P. C. Hammer DataPak"),
    ("Lana Luscious' Resume", "Lana Luscious' Resume"),
    ("Tramp Casino Matchbook", "Tramp Casino Matchbook"),
    ("Silver Dollar", "Silver dollar"),
    ("Roller-skates", "Roller-skates"),
    ("Champagne", "Champagne"),
    ("Gold Record", "Gold record"),
    ("Cassette Tape", "Cassette tape"),
    ("Chi Chi Lambada's Resume", "Chi Chi Lambada's Resume"),
    ("Doc Pulliam's Card", "Doc Pulliam's Card"),
    ("Green Card", "Green card"),
    ("Doily", "Doily"),
    ("P. C. Hammer Fax", "P. C. Hammer Fax"),
    ("Letter Opener", "Letter opener"),
    ("Desk Key", "Desk key"),
    ("Folder Of Evidence", "Folder of evidence"),
    ("Photocopied Evidence", "Photocopied evidence"),
    ("Reel To Reel Tape", "Reel to reel tape"),
    ("Hooter Shooter", "Hooter shooter"),
    ("Reverse Biaz Fax", "Reverse Biaz fax"),
];

const LB2: [(&str, &str); 36] = [
    ("Coupon", "Coupon"),
    ("Claim Ticket", "Claim ticket"),
    ("Notebook", "Notebook"),
    ("Sandwich", "Sandwich"),
    ("Baseball", "Baseball"),
    ("Desk Key", "Desk key"),
    ("Press Pass", "Press pass"),
    ("Pocket Watch", "Pocket watch"),
    ("Skeleton Key", "Skeleton key"),
    ("Meat", "Meat"),
    ("Wire Cutters", "Wire cutters"),
    ("Dagger of Ra", "Dagger of Ra"),
    ("Work Boot", "Work boot"),
    ("Smelling Salts", "Smelling salts"),
    ("Snake Oil", "Snake oil"),
    ("Lantern", "Lantern"),
    ("Cheese", "Cheese"),
    ("Garter", "Garter"),
    ("Dinosaur Bone", "Dinosaur bone"),
    ("Snake Lasso", "Snake lasso"),
    ("Ankh Medallion", "Ankh Medallion"),
    ("Pippin's Notepad", "Pippin's Notepad"),
    ("Magnifying Glass", "Magnifying glass"),
    ("Light Bulb", "Light bulb"),
    ("Watney's File", "Watney's File"),
    ("Animal Hairs", "Animal hairs"),
    ("Bifocals", "Bifocals"),
    ("Red Hair", "Red hair"),
    ("Water Glass", "Water glass"),
    ("Carbon Paper", "Carbon paper"),
    ("Yvette's Shoe", "Yvette's Shoe"),
    ("Grapes", "Grapes"),
    ("Evening Gown", "Evening gown"),
    ("Charcoal", "Charcoal"),
    ("Wire", "Wire"),
    ("Mummy", "Mummy"),
];

const SQ5: [(&str, &str); 23] = [
    ("Buckazoids", "Buckazoids"),
    ("Floor Scrubber", "Floor scrubber"),
    ("Safety Cones", "Safety cones"),
    ("Distributor Cap", "Distributor cap"),
    ("Transporter Fuse", "Transporter fuse"),
    ("Antacid", "Antacid"),
    ("Ship Opener", "Ship opener"),
    ("Cutting Torch", "Cutting torch"),
    ("Spike", "Spike"),
    ("Oxygen Tank", "Oxygen tank"),
    ("Communicator", "Communicator"),
    ("Hole Punch", "Hole punch"),
    ("Cloaking Device", "Cloaking device"),
    ("Space Monkeys Package", "Space monkeys package"),
    ("Business Card", "Business card"),
    ("Genetix Canister", "Genetix canister"),
    ("Liquid Nitro Tank", "Liquid nitro tank"),
    ("Kiz Branch", "Kiz branch"),
    ("Kiz Fruit", "Kiz fruit"),
    ("frock", "Frock"),
    ("WD40 Head", "WD40 Head"),
    ("Oxygen Mask", "Oxygen mask"),
    ("Paper", "Paper"),
];

const KQ6: [(&str, &str); 52] = [
    ("boringBook", "Boring book"),
    ("brick", "Brick"),
    ("brush", "Paintbrush"),
    ("hair", "Beauty's hair"),
    ("clothes", "Beauty's clothes"),
    ("coal", "Coal"),
    ("deadMansCoin", "Dead man's coin"),
    ("dagger", "Dagger"),
    ("coin", "Copper coin"),
    ("egg", "Sulfur egg"),
    ("skull", "Skull"),
    ("feather", "Feather"),
    ("flower", "Flower of stench"),
    ("flute", "Flute"),
    ("gauntlet", "Gauntlet"),
    ("cassimaHair", "Cassima's hair"),
    ("handkerchief", "Handkerchief"),
    ("holeInTheWall", "Hole-in-the-Wall"),
    ("huntersLamp", "Hunter's lamp"),
    ("letter", "Letter"),
    ("lettuce", "Iceberg lettuce"),
    ("map", "Magic map"),
    ("milk", "Milk"),
    ("mint", "Mint"),
    ("mirror", "Mirror"),
    ("newLamp", "New lamp"),
    ("nail", "Nail"),
    ("nightingale", "Nightingale"),
    ("ticket", "Ticket"),
    ("participle", "Dangling participle"),
    ("pearl", "Pearl"),
    ("peppermint", "Peppermint"),
    ("note", "Note"),
    ("potion", "Potion"),
    ("rabbitFoot", "Rabbit's foot"),
    ("ribbon", "Ribbon"),
    ("riddleBook", "Riddle book"),
    ("ring", "Ring"),
    ("rose", "Rose"),
    ("royalRing", "Royal ring"),
    ("sacredWater", "Sacred water"),
    ("scarf", "Scarf"),
    ("scythe", "Scythe"),
    ("shield", "Shield"),
    ("skeletonKey", "Skeleton key"),
    ("spellBook", "Spell book"),
    ("teaCup", "Teacup"),
    ("poem", "Love poem"),
    ("tinderBox", "Tinderbox"),
    ("tomato", "Rotten tomato"),
    ("sentence", "Sentence"),
    ("ink", "Ink"),
];

const LSL6: [(&str, &str); 42] = [
    ("badge", "Badge"),
    ("batteries", "Batteries"),
    ("beaver", "Beaver"),
    ("beer", "Beer"),
    ("belt", "Belt"),
    ("brochure", "Brochure"),
    ("collar", "Collar"),
    ("condom", "Condom"),
    ("cord", "Cord"),
    ("champagne", "Champagne"),
    ("diamond", "Diamond"),
    ("bastardfile", "File"),
    ("filter", "Filter"),
    ("flashlight", "Flashlight"),
    ("floss", "Dental floss"),
    ("flowers", "Flowers"),
    ("glasscase", "Glasses case"),
    ("gown", "Gown"),
    ("handcuffs", "Handcuffs"),
    ("handcreme", "Hand cream"),
    ("lamp", "Lamp"),
    ("lard", "Lard"),
    ("match", "Match"),
    ("minwater", "Mineral water"),
    ("orange", "Orange"),
    ("pearl", "Pearl"),
    ("polishcloth", "Polishing cloth"),
    ("randomKey", "Other key"),
    ("bracelet", "Bracelet"),
    ("roomkey", "Room key"),
    ("orchid", "Orchid"),
    ("sculpture", "Sculpture"),
    ("soap", "Soap"),
    ("sunglasses", "Sunglasses"),
    ("swimsuit", "Swimsuit"),
    ("toiletcover", "Toilet seat cover"),
    ("toiletpaper", "Toilet paper"),
    ("towel", "Towel"),
    ("towerkey", "Tower key"),
    ("wrench", "Wrench"),
    ("washcloth", "Washcloth"),
    ("wordsOWisdom", "Words of wisdom"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// A save of `game` in which the first item is carried and the second lies in room 210.
    fn sample(game: &Game, top: usize) -> Vec<u8> {
        let size = 0x4000;
        let base = top - size;
        let mut m = vec![0u8; size];
        let mut word = |at: usize, v: usize| m[at..at + 2].copy_from_slice(&(v as u16).to_le_bytes());
        let bias = if top == EARLY { 10 } else { 0 };
        let names = ["ego", game.name, game.items[0].0, game.items[1].0];
        let address = |i: usize| base + 0x100 + 0x80 * i + bias;
        let holder = game.people.first().map_or(address(0), |p| p.1.into());
        for i in 0..names.len() {
            let at = 0x100 + 0x80 * i;
            word(at, OBJECT.into());
            word(at + 2 * NAME, base + 0x1000 + 0x40 * i);
            word(at + 2 * game.owner, [0, 0, holder, 210][i]);
        }
        for (i, v) in [(0, address(0)), (1, address(1)), (ROOM, 505), (ROOM_AGAIN, 505), (SCORE, 140), (HIGHEST, 230)] {
            word(0x800 + 2 * i, v);
        }
        for (i, b) in m[0x2000..0x2400].iter_mut().enumerate() {
            *b = (i % 251) as u8;
        }
        for (i, name) in names.iter().enumerate() {
            m[0x1000 + 0x40 * i..][..name.len()].copy_from_slice(name.as_bytes());
        }
        let mut d = [&[0x4E, 0][..], &(size as u16).to_le_bytes(), b"1.000\n"].concat();
        if top == EARLY || game.name == "LB2" {
            d.extend(pack(&[7; 0x4E]));
            d.extend(pack(&m));
            return d;
        }
        if top != LATE {
            d.extend(b"^,");
        }
        for piece in [&[7; 0x4E][..], &m, &[100, 0, 100, 0]] {
            let packed = dcl::pack(piece);
            d.extend((packed.len() as u16).to_le_bytes());
            d.extend(packed);
        }
        d
    }

    #[test]
    fn every_game_opens_and_changes() {
        for game in &GAMES {
            for top in game.tops {
                let d = sample(game, *top);
                assert!(looks(&d), "{}", game.kind);
                let mut doc = parse(&d).unwrap();
                assert_eq!((&*doc.kind_name, &doc.to_bytes().unwrap()), (game.kind, &d));
                let [mine, other] = [0, 1].map(|i| format!("/Items/{}/Carried", game.items[i].1));
                let (yes, no) = game.people.first().map_or(("Yes", "No"), |p| (p.0, "Nobody"));
                assert_eq!((doc.view.pointer(&mine).unwrap(), doc.view.pointer(&other).unwrap()), (&yes.into(), &no.into()));
                doc.set(&other, yes.into()).unwrap();
                doc.set(&mine, no.into()).unwrap();
                if let Some(most) = game.points {
                    assert_eq!(doc.view["Game"]["Score"], 140);
                    doc.set("/Game/Score", most.into()).unwrap();
                    assert!(doc.set("/Game/Score", (most + 1).into()).is_err());
                }
                let out = doc.to_bytes().unwrap();
                let again = parse(&out).unwrap();
                assert_eq!(again.view, doc.view);
                assert_eq!(memory(&out).unwrap().end < out.len(), memory(&d).unwrap().end < d.len());
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("KQ6SG.000", &sample(&GAMES[3], LATE), 20);
        crate::edit_fuzz::edits_hold("SQ4SG.000", &sample(&GAMES[0], EARLY), 20);
    }

    #[test]
    fn cut_saves_are_refused() {
        let d = sample(&GAMES[4], LATE);
        assert!((0..d.len() - 20).step_by(37).all(|n| parse(&d[..n]).is_err()));
    }
}
