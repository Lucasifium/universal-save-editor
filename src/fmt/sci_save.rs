//! Saves of Sierra's 32-bit SCI games, as the original interpreter writes them (`GKSG.<NNN>`,
//! `GK2SG.<NNN>`). The whole file is one stream of Stacker LZS packing. Unpacked it is a copy of
//! the game's memory: a run of blocks, each with a handle, a size and its bytes. An object is a
//! block whose first word is its own handle; the ninth word is the handle of its name. Items keep
//! who holds them in a word of their own, and the score is one of the game's global variables.

use super::bytes::{u16_at, u32_at};
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const GK1: &str = "Gabriel Knight save";
pub const GK2: &str = "Gabriel Knight 2 save";
/// Names are a few words at most.
const LONGEST: usize = 128;
/// Nothing the interpreter keeps in memory comes near this.
const MOST: usize = 16 << 20;
const NOBODY: u64 = 0;
const GONE: u64 = 0xFFFF;

/// One game's version of the layout.
struct Game {
    kind: &'static str,
    /// How the unpacked file starts, in each release.
    start: &'static [&'static [u8]],
    /// Length of the header in front of every block.
    head: usize,
    /// Words in an item, and the one that says who has it.
    item: (usize, usize),
    /// The people who can carry items: the object's name and the name shown.
    people: &'static [(&'static str, &'static str)],
    items: &'static [(&'static str, &'static str)],
    most_score: u16,
    /// Bytes in the block of global variables, and the words of the score and the part of the story.
    globals: (usize, usize, usize),
    part: &'static str,
}

const GAMES: [Game; 2] = [
    Game {
        kind: GK1,
        start: &[&[0x14, 0, 0, 0, 0, 0], &[0x12, 0, 0, 0, 0, 0]],
        head: 12,
        item: (78, 73),
        people: &[("GKEgo", "Carried")],
        items: &GK1_ITEMS,
        most_score: 342,
        globals: (482, 15, 123),
        part: "Day",
    },
    Game {
        kind: GK2,
        start: &[b"\x15\0\0\x001.1\0"],
        head: 14,
        item: (84, 75),
        people: &[("GabeEgo", "Gabriel"), ("GraceEgo", "Grace")],
        items: &GK2_ITEMS,
        most_score: 679,
        globals: (504, 15, 30),
        part: "Chapter",
    },
];

/// Reads bits from the top of each byte down.
struct Bits<'a> {
    d: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, n: usize) -> Option<usize> {
        (0..n).try_fold(0, |v, _| {
            let bit = self.d.get(self.at >> 3)? >> (7 - (self.at & 7)) & 1;
            self.at += 1;
            Some(v << 1 | usize::from(bit))
        })
    }
}

/// Unpacks up to `most` bytes; also gives where the packed bytes end, if the end was reached.
fn unpack_some(d: &[u8], most: usize) -> Option<(Vec<u8>, Option<usize>)> {
    let mut bits = Bits { d, at: 0 };
    let mut out = vec![];
    while out.len() < most {
        if bits.take(1)? == 0 {
            out.push(bits.take(8)? as u8);
            continue;
        }
        let near = bits.take(1)? == 1;
        let back = bits.take(if near { 7 } else { 11 })?;
        if near && back == 0 {
            return Some((out, Some(bits.at.div_ceil(8))));
        }
        let mut len = 2 + bits.take(2)?;
        if len == 5 {
            len += bits.take(2)?;
        }
        if len == 8 {
            loop {
                let more = bits.take(4)?;
                len += more;
                if more != 15 {
                    break;
                }
                if len > MOST {
                    return None;
                }
            }
        }
        let from = out.len().checked_sub(back).filter(|_| back > 0)?;
        for i in from..from + len {
            out.push(out[i]);
        }
    }
    Some((out, None))
}

/// The unpacked bytes and where the packed ones end.
pub fn unpack(d: &[u8]) -> Option<(Vec<u8>, usize)> {
    let (out, end) = unpack_some(d, MOST)?;
    Some((out, end?))
}

pub fn pack(d: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let (mut hold, mut held) = (0u32, 0);
    let mut put = |v: usize, n: u32| {
        hold = hold << n | v as u32;
        held += n;
        while held >= 8 {
            held -= 8;
            out.push((hold >> held) as u8);
        }
    };
    // For every pair of bytes, the last place it stood; `before` leads to the one before that.
    let mut last = vec![usize::MAX; 1 << 16];
    let mut before = vec![usize::MAX; d.len()];
    let mut at = 0;
    while at < d.len() {
        let mut best = (0, 0);
        if at + 1 < d.len() {
            let mut from = last[usize::from(d[at]) << 8 | usize::from(d[at + 1])];
            for _ in 0..64 {
                if from == usize::MAX || at - from > 2047 {
                    break;
                }
                let len = d[at..].iter().zip(&d[from..]).take_while(|(a, b)| a == b).count();
                if len > best.0 {
                    best = (len, at - from);
                }
                from = before[from];
            }
        }
        let (len, back) = best;
        if len < 2 {
            put(usize::from(d[at]), 9);
        } else {
            if back < 128 {
                put(0b11 << 7 | back, 9);
            } else {
                put(0b10 << 11 | back, 13);
            }
            match len {
                2..=4 => put(len - 2, 2),
                5..=7 => put(0b1100 | (len - 5), 4),
                _ => {
                    put(0b1111, 4);
                    let mut rest = len - 8;
                    while rest >= 15 {
                        put(15, 4);
                        rest -= 15;
                    }
                    put(rest, 4);
                }
            }
        }
        let next = at + len.max(1);
        for i in at..next.min(d.len() - 1) {
            let pair = usize::from(d[i]) << 8 | usize::from(d[i + 1]);
            before[i] = last[pair];
            last[pair] = i;
        }
        at = next;
    }
    // The mark of the end, and zeros up to a whole byte.
    put(0b11 << 7, 9);
    put(0, 7);
    out
}

/// The edited memory, packed again; a save without changes keeps the bytes it came with.
fn put_back(old: &[u8], new: &[u8]) -> Vec<u8> {
    match unpack(old) {
        Some((was, _)) if was == new => old.to_vec(),
        Some((_, end)) => [pack(new), old[end..].to_vec()].concat(),
        None => old.to_vec(),
    }
}

/// The blocks of an unpacked save by handle: where the bytes of each start and end.
pub struct Heap<'a> {
    d: &'a [u8],
    pub order: Vec<(u16, usize, usize)>,
    by_handle: HashMap<u16, usize>,
}

impl<'a> Heap<'a> {
    /// The blocks start behind a few lists of varying length, so the start is searched for.
    pub fn read(d: &'a [u8], head: usize) -> Option<Self> {
        (4..4096.min(d.len())).find_map(|start| {
            let order = blocks(d, start, head);
            // By chance a few blocks can follow each other; the real run holds hundreds.
            if order.len() <= 200 {
                return None;
            }
            let by_handle = order.iter().enumerate().map(|(i, b)| (b.0, i)).collect();
            Some(Self { d, order, by_handle })
        })
    }

    /// The name of the object in this block, if it is one.
    pub fn name(&self, block: (u16, usize, usize)) -> Option<&'a str> {
        let (handle, at, end) = block;
        if end - at < 18 || u16_at(self.d, at) != Some(handle) || usize::from(u16_at(self.d, at + 2)?) * 2 != end - at {
            return None;
        }
        let &(_, from, to) = self.order.get(*self.by_handle.get(&u16_at(self.d, at + 16)?)?)?;
        let text = self.d.get(from..to.min(from + LONGEST))?;
        std::str::from_utf8(&text[..text.iter().position(|c| *c == 0)?]).ok()
    }
}

fn blocks(d: &[u8], start: usize, head: usize) -> Vec<(u16, usize, usize)> {
    let mut out = vec![];
    let mut seen = [0u64; 1024];
    let mut at = start;
    while let (Some(handle), Some(size)) = (u16_at(d, at), u32_at(d, at + 6)) {
        let from = at + head;
        let size = size as usize;
        if handle == 0 || size > d.len() || from + size > d.len() {
            break;
        }
        let bit = 1 << (handle % 64);
        let word = &mut seen[usize::from(handle / 64)];
        // Every handle is there once, so this is not the start of the run.
        if *word & bit != 0 {
            return vec![];
        }
        *word |= bit;
        at = from + size;
        out.push((handle, from, at));
    }
    out
}

fn game(d: &[u8]) -> Option<&'static Game> {
    let (first, _) = unpack_some(d.get(..64)?, 24)?;
    GAMES.iter().find(|g| g.start.iter().any(|s| first.starts_with(s)))
}

pub fn looks(d: &[u8]) -> bool {
    game(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let game = game(d).ok_or(problem!(OtherFile, "not a Gabriel Knight save"))?;
    let (inner, _) = unpack(d).ok_or(problem!(CutOff))?;
    let heap = Heap::read(&inner, game.head).ok_or(problem!(Missing, "the game's memory was not found in this save"))?;
    let named: Vec<(&str, u16, usize, usize)> = heap.order.iter().filter_map(|b| Some((heap.name(*b)?, b.0, b.1, b.2))).collect();
    let mut holders = vec![("Not found yet".to_string(), NOBODY), ("Used up".to_string(), GONE)];
    for (object, shown) in game.people {
        let person = named.iter().find(|n| n.0 == *object).ok_or(problem!(NoPlayer, "the player is missing from this save"))?;
        holders.push((shown.to_string(), u64::from(person.1)));
    }
    let mut b = Builder::new(&inner);
    let (size, score, part) = game.globals;
    let word = |at: usize, i: usize| u16_at(&inner, at + i * 2).unwrap_or(0);
    // The first global is the player's own object, and the highest score follows the score.
    let globals = heap.order.iter().find(|&&(_, at, end)| {
        end - at == size && word(at, score) <= game.most_score && (1..=10).contains(&word(at, part)) && {
            let me = word(at, 0);
            named.iter().any(|n| n.1 == me)
        }
    });
    if let Some(&(_, at, _)) = globals {
        b.ranged(&["Score"], at + score * 2, Kind::U16, 0, i64::from(game.most_score));
        b.info(&[game.part], word(at, part));
    }
    let holders = Choices::new(&holders);
    for (id, label) in game.items {
        if let Some(n) = named.iter().find(|n| n.0.trim_end() == *id && n.3 - n.2 == game.item.0 * 2) {
            b.pick_from(&["Inventory", label, "Where"], n.2 + game.item.1 * 2, Kind::U16, &holders);
        }
    }
    b.inside(d, put_back);
    Ok(b.finish(game.kind, Checksum::None))
}

const GK1_ITEMS: [(&str, &str); 82] = [
    ("tweezers", "Tweezers"),
    ("magGlass", "Magnifying glass"),
    ("giftCert", "Gift certificate"),
    ("hundred", "Hundred-dollar bill"),
    ("phonePage", "Phone book page"),
    ("wolfPhone", "Wolfgang's phone number"),
    ("news1810", "1810 newspaper"),
    ("guntJournal", "Gunter's journal"),
    ("ritLetter", "Ritter's letter"),
    ("mosLetter", "Mosely's letter"),
    ("mosKey", "Mosely's key"),
    ("drumBook", "Drum book"),
    ("murderPhoto", "Murder photo"),
    ("gradPhoto", "Graduation photo"),
    ("policeVeve", "Police veve"),
    ("veveCopy", "Copy of the veve"),
    ("badge", "Police badge"),
    ("tracker", "Tracker"),
    ("crocMask", "Crocodile mask"),
    ("oil", "Oil"),
    ("musScale", "Museum scale"),
    ("lakeScale", "Lake scale"),
    ("twoScales", "Two scales"),
    ("tatooTrace", "Tattoo tracing"),
    ("keyEnvelope", "Envelope with key"),
    ("clay", "Clay"),
    ("sketchBook", "Sketchbook"),
    ("phoEnvelope", "Photo envelope"),
    ("sLakePatter", "Lake pattern"),
    ("veil", "Veil"),
    ("fortScale", "Fortune teller's scale"),
    ("signalDev", "Signal device"),
    ("signalDev2", "Second signal device"),
    ("brick", "Brick"),
    ("hartNotes", "Hartridge's notes"),
    ("wolfLetter", "Wolfgang's letter"),
    ("hair gel", "Hair gel"),
    ("shirt", "Shirt"),
    ("disguise", "Disguise"),
    ("tile1", "Tile 1"),
    ("tile2", "Tile 2"),
    ("tile3", "Tile 3"),
    ("tile4", "Tile 4"),
    ("tile5", "Tile 5"),
    ("tile6", "Tile 6"),
    ("tile8", "Tile 8"),
    ("tile9", "Tile 9"),
    ("tile10", "Tile 10"),
    ("tile11", "Tile 11"),
    ("records", "Records"),
    ("rod", "Rod"),
    ("chamPot", "Chamber pot"),
    ("lotsCash", "Stack of cash"),
    ("scroll", "Scroll"),
    ("knife", "Knife"),
    ("salt", "Salt"),
    ("scissors", "Scissors"),
    ("bookSnkMnd", "Snake mound book"),
    ("bookTribe", "Tribe book"),
    ("wolfKey", "Wolfgang's key"),
    ("talisman", "Talisman"),
    ("bones", "Bones"),
    ("master card", "Credit card"),
    ("wallet", "Wallet"),
    ("lit flash", "Flashlight"),
    ("BoarMask", "Boar mask"),
    ("BoarRobe", "Boar robe"),
    ("WolfMask", "Wolf mask"),
    ("WolfRobe", "Wolf robe"),
    ("BoarGuise", "Boar costume"),
    ("WolfGuise", "Wolf costume"),
    ("hounfourKey", "Hounfour key"),
    ("collar", "Collar"),
    ("braceMold", "Bracelet mold"),
    ("braceRep", "Bracelet replica"),
    ("VoodooCode1", "Voodoo code"),
    ("sVoodooCode", "Second voodoo code"),
    ("ritPhoto", "Ritter photo"),
    ("lostDrawing", "Lost drawing"),
    ("luckyDog", "Lucky Dog"),
    ("snakeSkin", "Snake skin"),
    ("reconVeve", "Reconstructed veve"),
];

const GK2_ITEMS: [(&str, &str); 87] = [
    ("invGabeCards", "Gabriel's cards"),
    ("invGraceLetter1", "Grace's letter 1"),
    ("invUbergrauLetter", "Ubergrau's letter"),
    ("invRitterDagger", "Ritter dagger"),
    ("invGabeWallet", "Gabriel's wallet"),
    ("invTalisman", "Talisman"),
    ("invTapeRecorder", "Tape recorder"),
    ("invBlankTapes", "Blank tapes"),
    ("invHuberKeys", "Hubers' keys"),
    ("invGabeEnvelope1", "Gabriel's envelope 1"),
    ("invFarmHair", "Farm hair"),
    ("invPawPrintCast", "Paw print cast"),
    ("invZooHair", "Zoo hair"),
    ("invKlingmannReceipt", "Klingmann receipt"),
    ("invRitterPapers", "Ritter papers"),
    ("invSpliceTape", "Splice tape"),
    ("invEvidenceReport", "Evidence report"),
    ("invBarclayCard", "Barclay's card"),
    ("invNotebookPen", "Notebook and pen"),
    ("invGraceWallet", "Grace's wallet"),
    ("invGabeLetter1", "Gabriel's letter 1"),
    ("invScrewdriver", "Screwdriver"),
    ("invLibraryKey", "Library key"),
    ("invWerewolfBook", "Werewolf book"),
    ("invVictorJournal", "Victor's journal"),
    ("invChristianJournal", "Christian's journal"),
    ("invLudwigLetter", "Ludwig's letter"),
    ("invGracePackage1", "Grace's package 1"),
    ("invMayorNote", "Mayor's note"),
    ("invChurchFile", "Church file"),
    ("invVonGlowerCard", "Von Glower's card"),
    ("invGabeEnvelope2", "Gabriel's envelope 2"),
    ("invCuckooClock", "Cuckoo clock"),
    ("invXaverKeys", "Xaver's keys"),
    ("invGrosPhoneNumber", "Gros phone number"),
    ("invMagazine", "Magazine"),
    ("invGraceLetter2", "Grace's letter 2"),
    ("invGabeLetter2", "Gabriel's letter 2"),
    ("invFourRoses", "Four Roses"),
    ("invTourTapeDeck", "Tour tape player"),
    ("invLudwigBio", "Ludwig's bio"),
    ("invDallmeierNote", "Dallmeier's note"),
    ("invChaphillNote", "Chaphill's note"),
    ("invGraceEnvelope3", "Grace's envelope 3"),
    ("invDiaryTranslation", "Diary translation"),
    ("invLily", "Lily"),
    ("invDornMoney", "Dorn's money"),
    ("invGraceLetter3", "Grace's letter 3"),
    ("invLedgerPage", "Ledger page"),
    ("invWurst", "Wurst"),
    ("invLantern", "Lantern"),
    ("invMatches", "Matches"),
    ("invGrossbergLetter", "Grossberg's letter"),
    ("invShears", "Shears"),
    ("invRope", "Rope"),
    ("invWolfTags", "Wolf tags"),
    ("invChandelierDiagram", "Chandelier diagram"),
    ("invVonGlowerLetter", "Von Glower's letter"),
    ("invOperaAct1", "Opera act 1"),
    ("invOperaAct2", "Opera act 2"),
    ("invOperaAct3", "Opera act 3"),
    ("invPillowcase", "Pillowcase"),
    ("invBottleOfWater", "Bottle of water"),
    ("invSilverHeart", "Silver heart"),
    ("invPriestCard", "Priest card"),
    ("invOperaProgram", "Opera program"),
    ("invSeatingChart", "Seating chart"),
    ("invTheaterKeys", "Theater keys"),
    ("invBanner", "Banner"),
    ("invTheaterRope", "Theater rope"),
    ("invOperaGlasses", "Opera glasses"),
    ("invToDoList", "To-do list"),
    ("invCarKeys", "Car keys"),
    ("invPitcher", "Pitcher"),
    ("invCastleTicket", "Castle ticket"),
    ("invRoll", "Roll"),
    ("invMagWithRecorder", "Magazine with recorder"),
    ("invDove", "Dove"),
    ("invLitLantern", "Lit lantern"),
    ("invGabeNotebook", "Gabriel's notebook"),
    ("invAddressedPackage", "Addressed package"),
    ("invGun", "Gun"),
    ("invVonZellTape", "Von Zell's tape"),
    ("invRollOfTape", "Roll of tape"),
    ("invPowder", "Powder"),
    ("invCostume", "Costume"),
    ("invManuscript", "Manuscript"),
];

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::Value;

    /// A small Gabriel Knight 2 save: enough blocks for a run, two people and two items.
    pub fn sample() -> Vec<u8> {
        let game = &GAMES[1];
        let mut d = game.start[0].to_vec();
        d.resize(58, 0xFF);
        let mut block = |handle: u16, data: &[u8]| {
            d.extend(handle.to_le_bytes());
            d.extend([0; 4]);
            d.extend((data.len() as u32).to_le_bytes());
            d.extend([0; 4]);
            d.extend(data);
        };
        let object = |handle: u16, words: usize, name: u16| {
            let mut data = vec![0u16; words];
            (data[0], data[1], data[8]) = (handle, words as u16, name);
            data
        };
        let bytes = |words: &[u16]| words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
        for i in 0..200u16 {
            block(500 + i, &[i as u8; 9]);
        }
        block(1, b"GabeEgo\0");
        block(2, b"GraceEgo\0");
        block(3, b"invTalisman\0");
        block(4, b"invGun\0");
        block(11, &bytes(&object(11, 60, 1)));
        block(12, &bytes(&object(12, 60, 2)));
        let mut talisman = object(13, 84, 3);
        talisman[75] = 11;
        block(13, &bytes(&talisman));
        block(14, &bytes(&object(14, 84, 4)));
        let mut globals = vec![0u16; 252];
        (globals[0], globals[15], globals[30]) = (11, 80, 1);
        block(52, &bytes(&globals));
        d.extend([0; 30]);
        pack(&d)
    }

    #[test]
    fn packing_and_unpacking_agree() {
        let mut d: Vec<u8> = (0..6000u32).map(|i| (i * i >> 7) as u8).collect();
        d.extend([7; 1000]);
        d.extend(b"abcabcabcabcabcabcabcabd");
        for d in [&d[..], &d[..1], &[]] {
            let packed = pack(d);
            assert_eq!(unpack(&packed), Some((d.to_vec(), packed.len())));
        }
        assert_eq!(unpack(&pack(&d)[..100]), None);
    }

    #[test]
    fn items_and_score_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Inventory/Talisman/Where"), Some(&"Gabriel".into()));
        doc.set("/Score", 679.into()).unwrap();
        doc.set("/Inventory/Gun/Where", "Grace".into()).unwrap();
        let out = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out.view.pointer("/Score"), Some(&679.into()));
        assert_eq!(out.view.pointer("/Inventory/Gun/Where").and_then(Value::as_str), Some("Grace"));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
