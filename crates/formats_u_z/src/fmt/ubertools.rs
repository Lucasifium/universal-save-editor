//! Saves of the Quake III games that share Ritual's game code: Heavy Metal: F.A.K.K.², American
//! McGee's Alice, Star Trek: Elite Force II and Medal of Honor: Allied Assault with
//! Spearhead. The `.sav` file holds every object in the level, one after another: its kind, its
//! length and its class name, then the values in a fixed order. The player's object keeps the
//! health with the most of it, and one small object for each sort of ammo.
//!
//! Medal of Honor puts a kind in front of every value too, and packs the file with LZO behind
//! the letters `CSVG` and the unpacked size. Pacific Assault is the same with other kinds, and
//! its health isn't known.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const FAKK: &str = "Heavy Metal: F.A.K.K. 2 save";
pub const ALICE: &str = "American McGee's Alice save";
pub const ELITE_FORCE: &str = "Star Trek: Elite Force II save";
pub const MEDAL: &str = "Medal of Honor: Allied Assault save";
pub const PACIFIC: &str = "Medal of Honor: Pacific Assault save";

const PACKED: &[u8] = b"CSVG";
/// The first bytes of the unpacked Medal of Honor save, and what every value has in front.
const MEDAL_HEAD: &[u8] = b"\x06\0\0\0MHAA";
const INTEGER: u32 = 5;
const FLOAT: u32 = 11;
const TEXT: u32 = 14;
const PACIFIC_TEXT: u32 = 13;

struct Game {
    head: &'static [u8],
    title: &'static [u8],
    kind: &'static str,
    ammo: &'static [(&'static str, &'static str)],
}

const GAMES: [Game; 3] = [
    Game {
        head: b"FAKK\x04\0\0\0",
        title: b"FAKK Archive Version 4",
        kind: FAKK,
        ammo: &[
            ("Bullet", "Bullets"),
            ("Plasma", "Plasma ammo"),
            ("Rocket", "Rockets"),
            ("Gas", "Flamethrower fuel"),
            ("Flashbangs", "Flashbangs"),
            ("Rock", tx("Sling rocks")),
            ("Asteroid", tx("Asteroids")),
            ("Gas Pod", tx("Gas pods")),
            ("Soul", "Souls"),
        ],
    },
    Game { head: b"ALIC\x01\0\0\0", title: b"Alice Archive Version 1", kind: ALICE, ammo: &[] },
    Game {
        head: b"EF2\0\x02\0\0\0",
        title: b"EF2 Archive Version 2",
        kind: ELITE_FORCE,
        ammo: &[
            ("Fed", tx("Federation ammo")),
            ("Idryll", tx("Idryll ammo")),
            ("Plasma", "Plasma ammo"),
            ("Phaser", tx("Phaser ammo")),
            ("Disruptor", tx("Disruptor ammo")),
        ],
    },
];

const MEDAL_AMMO: [(&str, &str); 11] = [
    ("pistol", "Pistol ammo"),
    ("rifle", "Rifle ammo"),
    ("smg", tx("Submachine gun ammo")),
    ("mg", tx("Machine gun ammo")),
    ("shotgun", "Shotgun shells"),
    ("heavy", "Rockets"),
    ("grenade", "Grenades"),
    ("agrenade", tx("German grenades")),
    ("smokegrenade", "Smoke grenades"),
    ("asmokegrenade", tx("German smoke grenades")),
    ("riflegrenade", tx("Rifle grenades")),
];

const PACIFIC_AMMO: [(&str, &str); 13] = [
    ("pistol", "Pistol ammo"),
    ("rifle", "Rifle ammo"),
    ("smg", "Submachine gun ammo"),
    ("mg", "Machine gun ammo"),
    ("shotgun", "Shotgun shells"),
    ("agrenade", "Grenades"),
    ("trn_grenade", tx("Training grenades")),
    ("satchel", tx("Satchel charges")),
    ("jpn_pistol", tx("Japanese pistol ammo")),
    ("jpn_rifle", tx("Japanese rifle ammo")),
    ("jpn_smg", tx("Japanese submachine gun ammo")),
    ("jpn_mg", tx("Japanese machine gun ammo")),
    ("jpn_grenade", tx("Japanese grenades")),
];

fn float(d: &[u8], at: usize) -> Option<f32> {
    u32_at(d, at).map(f32::from_bits).filter(|v| (0.0..=9999.0).contains(v))
}

fn text(s: &str) -> Vec<u8> {
    [&(s.len() as u32).to_le_bytes()[..], s.as_bytes()].concat()
}

fn places(d: &[u8], within: Range<usize>, want: &[u8]) -> std::vec::IntoIter<usize> {
    let from = within.start;
    memchr::memmem::find_iter(&d[within], want).map(|at| from + at).collect::<Vec<_>>().into_iter()
}

/// Every object of this class, as the bytes after its class name. `before` is what stands
/// between its length and that name.
fn objects(d: &[u8], within: Range<usize>, class: &str, before: &[u8]) -> Vec<Range<usize>> {
    let name = [before, &text(class)].concat();
    let end = within.end;
    places(d, within.clone(), &name)
        .filter_map(|at| {
            let from = at + name.len();
            let to = from.checked_add(u32_at(d, at.checked_sub(4)?)? as usize)?;
            (at >= within.start + 8 && to <= end).then_some(from..to)
        })
        .collect()
}

/// The one place where `now` and `most` follow `mark`, `apart` bytes from each other.
fn bar(d: &[u8], her: &Range<usize>, mark: &[u8], apart: usize) -> Option<usize> {
    let mut found = places(d, her.clone(), mark).map(|at| at + mark.len()).filter(|&at| {
        let clean = |at| float(d, at).filter(|v| *v == 0.0 || *v > 0.001);
        matches!((clean(at), clean(at + apart)), (Some(now), Some(most)) if now <= most && most >= 1.0)
            && (apart == 4 || u32_at(d, at + 4) == Some(FLOAT))
    });
    let at = found.next()?;
    found.next().is_none().then_some(at)
}

fn ranged(b: &mut Builder, d: &[u8], path: &[&str], at: usize, apart: usize, least: i64) {
    b.ranged(path, at, Kind::F32, least, float(d, at + apart).unwrap_or(1.0) as i64);
}

/// Her will: after a decimal that is always minus one and the time she needs to get some back.
fn will(d: &[u8], her: &Range<usize>) -> Option<usize> {
    let mut found = places(d, her.clone(), &(-1f32).to_le_bytes()).map(|at| at + 8).filter(|&at| {
        float(d, at - 4).is_some_and(|v| v > 0.001) && float(d, at).is_some_and(|v| v <= 100.0) && float(d, at + 4) == Some(100.0)
    });
    let at = found.next()?;
    found.next().is_none().then_some(at)
}

fn put(outer: &[u8], open: &[u8]) -> Vec<u8> {
    let Ok(packed) = lzokay_native::compress(open) else { return Vec::new() };
    // Never written unless it unpacks to the same bytes again.
    if super::lzo1x::decompress(&packed, open.len()).as_deref() != Some(open) {
        return Vec::new();
    }
    [&outer[..4], &(open.len() as u32).to_le_bytes(), &packed].concat()
}

fn game(d: &[u8]) -> Option<&'static Game> {
    GAMES.iter().find(|g| d.starts_with(g.head) && d.get(12..12 + g.title.len()) == Some(g.title))
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(PACKED) || game(d).is_some()
}

const NO_PLAYER: &str = "This save has no player in it. Open the .sav file named after the level.";

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if d.starts_with(PACKED) {
        return medal(d);
    }
    let game = game(d).ok_or(problem!(OtherFile, "This is not a save of a game this editor knows"))?;
    // Elite Force II also has an empty object of that class.
    let mut players = objects(d, 0..d.len(), "Player", &[]).into_iter().filter_map(|me| Some((bar(d, &me, b"\x06\0\0\0player\0\0\0\0", 4)?, me)));
    let (Some((at, me)), None) = (players.next(), players.next()) else { return Err(NO_PLAYER.into()) };
    let me = &me;
    let mut b = Builder::new(d);
    ranged(&mut b, d, &["Player", "Health"], at, 4, 1);
    if let Some(at) = will(d, me).filter(|_| game.kind == ALICE) {
        ranged(&mut b, d, &["Player", "Willpower"], at, 4, 0);
    }
    // The length leaves out the object's number, which stands in front of the values.
    let kept: Vec<_> = objects(d, me.clone(), "Ammo", &[]).into_iter().map(|r| r.start..(r.end + 4).min(d.len())).collect();
    // Its number, how much there is, the most of it, and its name.
    ammo(&mut b, d, game.ammo, &kept, 4, 8, 12);
    Ok(b.finish(game.kind, Checksum::None))
}

/// Saves unpack to about 6 MB. Anything far beyond that is damage.
const LARGEST: u32 = 64 << 20;

fn medal(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "This Medal of Honor save could not be unpacked.";
    let size = u32_at(d, 4).filter(|n| *n <= LARGEST).ok_or(bad)? as usize;
    let open = super::lzo1x::decompress(&d[8..], size).filter(|o| o.starts_with(MEDAL_HEAD)).ok_or(bad)?;
    let named = TEXT.to_le_bytes();
    let pacific = PACIFIC_TEXT.to_le_bytes();
    if let [me] = &objects(&open, 0..open.len(), "Player", &pacific)[..] {
        let mut b = Builder::new(&open);
        b.inside(d, put);
        medal_ammo(&mut b, &open, &PACIFIC_AMMO, me, &pacific);
        return Ok(b.finish(PACIFIC, Checksum::None));
    }
    let [me] = &objects(&open, 0..open.len(), "Player", &named)[..] else { return Err(NO_PLAYER.into()) };
    // An empty text, then two decimals.
    let mark = [TEXT, 0, FLOAT].map(u32::to_le_bytes).concat();
    let at = bar(&open, me, &mark, 8).ok_or(NO_PLAYER)?;
    let mut b = Builder::new(&open);
    b.inside(d, put);
    ranged(&mut b, &open, &["Player", "Health"], at, 8, 1);
    medal_ammo(&mut b, &open, &MEDAL_AMMO, me, &named);
    Ok(b.finish(MEDAL, Checksum::None))
}

fn medal_ammo(b: &mut Builder, open: &[u8], names: &[(&str, &str)], me: &Range<usize>, named: &[u8]) {
    let mut kept = objects(open, me.clone(), "Ammo", named);
    kept.retain(|r| [0, 8, 16].iter().all(|n| u32_at(open, r.start + n) == Some(INTEGER)));
    ammo(b, open, names, &kept, 12, 20, 28);
}

fn ammo(b: &mut Builder, d: &[u8], names: &[(&str, &str)], kept: &[Range<usize>], now: usize, most: usize, name_at: usize) {
    for (name, label) in names {
        let name = text(name);
        let mut same = kept.iter().filter(|r| d[r.start..r.end].get(name_at..) == Some(&name[..]));
        let (Some(one), None) = (same.next(), same.next()) else { continue };
        let (Some(amount), Some(limit)) = (u32_at(d, one.start + now), u32_at(d, one.start + most)) else { continue };
        if amount <= limit && (1..=9999).contains(&limit) {
            b.ranged(&["Ammo", label], one.start + now, Kind::U32, 0, limit.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OBJECT: u32 = 13;

    fn numbers(all: &[u32]) -> Vec<u8> {
        all.iter().flat_map(|n| n.to_le_bytes()).collect()
    }

    fn object(kind: u32, class: &str, rest: &[u8]) -> Vec<u8> {
        [&numbers(&[kind, rest.len() as u32])[..], &text(class), rest].concat()
    }

    fn sample(game: usize) -> Vec<u8> {
        // The object's number is not counted in the length.
        let ammo = |name: &str, now: u32, most: u32| {
            let values = [numbers(&[now, most]), text(name)].concat();
            [numbers(&[15, values.len() as u32]), text("Ammo"), numbers(&[587]), values].concat()
        };
        let mut me = [vec![0; 40], text("player"), vec![0; 4]].concat();
        me.extend([74.5f32, 100.0].into_iter().flat_map(f32::to_le_bytes));
        me.extend([0; 21]);
        if game == 1 {
            me.extend([-1.0f32, 1.05, 68.0, 100.0].into_iter().flat_map(f32::to_le_bytes));
        } else {
            me.extend([ammo("Plasma", 115, 200), ammo("Phaser", 60, 200), ammo("Gas Pod", 6, 20), ammo("None", 0, 100)].concat());
        }
        let title = String::from_utf8(GAMES[game].title.to_vec()).unwrap();
        [GAMES[game].head.to_vec(), text(&title), vec![0; 32], object(21, "Player", &me), object(21, "AmmoEntity", &[0; 64])].concat()
    }

    fn medal_sample() -> Vec<u8> {
        let named = |s: &str| [numbers(&[TEXT]), text(s)].concat();
        let object = |class: &str, rest: &[u8]| [numbers(&[OBJECT, 0, rest.len() as u32]), named(class), rest.to_vec()].concat();
        let ammo = |name: &str, now, most| object("Ammo", &[numbers(&[INTEGER, 9, INTEGER, now, INTEGER, most]), named(name)].concat());
        let me = [
            vec![0; 40],
            named("player"),
            named(""),
            numbers(&[FLOAT, 359.5f32.to_bits(), FLOAT, 750f32.to_bits(), INTEGER, 0]),
            ammo("smg", 120, 300),
            ammo("agrenade", 3, 5),
        ]
        .concat();
        let open = [MEDAL_HEAD.to_vec(), numbers(&[6]), named("mohta Archive Version 1"), object("Player", &me), vec![0; 200]].concat();
        put(b"CSVG", &open)
    }

    fn opens(d: &[u8], kind: &str) -> TreeDoc {
        let doc = reader::fmt::parse_binary(d).unwrap();
        assert_eq!(doc.kind_name, kind);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc
    }

    #[test]
    fn health_and_ammo_round_trip() {
        let mut doc = opens(&sample(0), FAKK);
        assert_eq!(doc.view["Player"]["Health"].as_f64(), Some(74.5));
        assert_eq!(doc.view["Ammo"], serde_json::json!({ "Plasma ammo": 115, "Gas pods": 6 }));
        doc.set("/Ammo/Plasma ammo", 200.into()).unwrap();
        doc.set("/Player/Health", 100.0.into()).unwrap();
        let again = opens(&doc.to_bytes().unwrap(), FAKK);
        assert_eq!((&again.view["Ammo"]["Plasma ammo"], again.view["Player"]["Health"].as_f64()), (&200.into(), Some(100.0)));
        assert_eq!(opens(&sample(2), ELITE_FORCE).view["Ammo"], serde_json::json!({ "Plasma ammo": 115, "Phaser ammo": 60 }));
    }

    #[test]
    fn alice_has_willpower() {
        let mut doc = opens(&sample(1), ALICE);
        assert_eq!(doc.view["Player"]["Willpower"].as_f64(), Some(68.0));
        doc.set("/Player/Willpower", 100.0.into()).unwrap();
        assert_eq!(opens(&doc.to_bytes().unwrap(), ALICE).view["Player"]["Willpower"].as_f64(), Some(100.0));
    }

    #[test]
    fn medal_of_honor_is_unpacked_and_packed_again() {
        let mut doc = opens(&medal_sample(), MEDAL);
        assert_eq!(doc.view["Player"]["Health"].as_f64(), Some(359.5));
        assert_eq!(doc.view["Ammo"], serde_json::json!({ "Submachine gun ammo": 120, "German grenades": 3 }));
        doc.set("/Ammo/German grenades", 5.into()).unwrap();
        doc.set("/Player/Health", 750.0.into()).unwrap();
        let again = opens(&doc.to_bytes().unwrap(), MEDAL);
        assert_eq!((&again.view["Ammo"]["German grenades"], again.view["Player"]["Health"].as_f64()), (&5.into(), Some(750.0)));
    }

    #[test]
    fn a_save_without_the_player_is_refused() {
        assert!(parse(&sample(0)[..90]).is_err());
        assert!(!looks(b"FAKK"));
        assert!(parse(&medal_sample()[..60]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("hom.sav", &sample(0), 20);
        crate::edit_fuzz::edits_hold("wonder.sav", &sample(1), 20);
        crate::edit_fuzz::edits_hold("m1l1.sav", &medal_sample(), 20);
    }
}
