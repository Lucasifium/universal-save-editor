//! Guitar Hero and Guitar Hero II saves of the PlayStation 2 (the file `data`).
//!
//! A version number, a zero byte and the career's band, then the looks of each difficulty: in the
//! first game the venue, the guitar, its finish and the cash, one after the other for each of the
//! four, in the second one the cash of the whole band and then the four looks. Further on every
//! song has a record: its name, 1, and for each difficulty a state, the best score and the stars.
//! Names have their length in front. There is no checksum.

use super::bytes::le32;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Guitar Hero save";
pub const KIND_2: &str = "Guitar Hero II save";

const LEVELS: [&str; 4] = ["Easy", "Medium", "Hard", "Expert"];
const MOST_CASH: i64 = 99_999_999;
const MOST_POINTS: i64 = 999_999;

struct Game {
    kind: &'static str,
    version: u32,
    len: usize,
    /// How many names a look has.
    looks: usize,
    /// How far apart the records of the difficulties are.
    step: usize,
    /// The songs in the order of the save: the name there and the title.
    songs: &'static [(&'static str, &'static str)],
}

const GAMES: [Game; 2] = [
    Game { kind: KIND, version: 6, len: 122_880, looks: 3, step: 6, songs: &SONGS },
    Game { kind: KIND_2, version: 13, len: 138_240, looks: 4, step: 7, songs: &SONGS_2 },
];

const SONGS: [(&str, &str); 47] = [
    ("iloverockandroll", "I Love Rock 'n' Roll"),
    ("iwannabesedated", "I Wanna Be Sedated"),
    ("thunderkiss65", "Thunder Kiss '65"),
    ("smokeonthewater", "Smoke on the Water"),
    ("infected", "Infected"),
    ("ironman", "Iron Man"),
    ("morethanafeeling", "More Than a Feeling"),
    ("yougotanotherthingcomin", "You've Got Another Thing Comin'"),
    ("takemeout", "Take Me Out"),
    ("sharpdressedman", "Sharp Dressed Man"),
    ("killerqueen", "Killer Queen"),
    ("heyyou", "Hey You"),
    ("stellar", "Stellar"),
    ("heartfullofblack", "Heart Full of Black"),
    ("symphofdestruction", "Symphony of Destruction"),
    ("ziggystardust", "Ziggy Stardust"),
    ("fatlip", "Fat Lip"),
    ("cochise", "Cochise"),
    ("takeitoff", "Take It Off"),
    ("unsung", "Unsung"),
    ("spanishcastlemagic", "Spanish Castle Magic"),
    ("higherground", "Higher Ground"),
    ("nooneknows", "No One Knows"),
    ("aceofspades", "Ace of Spades"),
    ("crossroads", "Crossroads"),
    ("godzilla", "Godzilla"),
    ("texasflood", "Texas Flood"),
    ("frankenstein", "Frankenstein"),
    ("cowboysfromhell", "Cowboys from Hell"),
    ("barkatthemoon", "Bark at the Moon"),
    ("fireitup", "Fire It Up"),
    ("cheatonthechurch", "Cheat on the Church"),
    ("cavemanrejoice", "Caveman Rejoice"),
    ("eureka", "Eureka, I've Found Love"),
    ("allofthis", "All of This"),
    ("behindthemask", "Behind the Mask"),
    ("breakingwheel", "The Breaking Wheel"),
    ("callout", "Callout"),
    ("decontrol", "Decontrol"),
    ("evenrats", "Even Rats"),
    ("farewellmyth", "Farewell Myth"),
    ("flyonthewall", "Fly on the Wall"),
    ("getready2rokk", "Get Ready 2 Rokk"),
    ("guitarhero", "Guitar Hero"),
    ("hey", "Hey"),
    ("sailyourshipby", "Sail Your Ship By"),
    ("storyofmylove", "Story of My Love"),
];

const SONGS_2: [(&str, &str); 64] = [
    ("shoutatthedevil", "Shout at the Devil"),
    ("mother", "Mother"),
    ("surrender", "Surrender"),
    ("woman", "Woman"),
    ("tonightimgonna", "Tonight I'm Gonna Rock You Tonight"),
    ("strutter", "Strutter"),
    ("heartshapedbox", "Heart-Shaped Box"),
    ("messageinabottle", "Message in a Bottle"),
    ("youreallygotme", "You Really Got Me"),
    ("carryonwayward", "Carry on Wayward Son"),
    ("monkeywrench", "Monkey Wrench"),
    ("thembones", "Them Bones"),
    ("searchanddestroy", "Search and Destroy"),
    ("tattooedloveboys", "Tattooed Love Boys"),
    ("warpigs", "War Pigs"),
    ("cherrypie", "Cherry Pie"),
    ("whowasinmyroom", "Who Was in My Room Last Night?"),
    ("girlfriend", "Girlfriend"),
    ("cantyouhearme", "Can't You Hear Me Knockin'"),
    ("sweetchild", "Sweet Child o' Mine"),
    ("killinginthenameof", "Killing in the Name"),
    ("johnthefisherman", "John the Fisherman"),
    ("freya", "Freya"),
    ("badreputation", "Bad Reputation"),
    ("lastchild", "Last Child"),
    ("crazyonyou", "Crazy on You"),
    ("trippinonahole", "Trippin' on a Hole in a Paper Heart"),
    ("rockthistown", "Rock This Town"),
    ("jessica", "Jessica"),
    ("stop", "Stop!"),
    ("madhouse", "Madhouse"),
    ("carrymehome", "Carry Me Home"),
    ("laidtorest", "Laid to Rest"),
    ("psychobilly", "Psychobilly Freakout"),
    ("yyz", "YYZ"),
    ("beastandtheharlot", "Beast and the Harlot"),
    ("institutionalized", "Institutionalized"),
    ("misirlou", "Misirlou"),
    ("hangar18", "Hangar 18"),
    ("freebird", "Free Bird"),
    ("rawdog", "Raw Dog"),
    ("arterialblack", "Arterial Black"),
    ("collide", "Collide"),
    ("elephantbones", "Elephant Bones"),
    ("fallofpangea", "Fall of Pangea"),
    ("ftk", "FTK"),
    ("gemini", "Gemini"),
    ("ladylightning", "Push Push (Lady Lightning)"),
    ("laughtrack", "Laughtrack"),
    ("lesstalkmorerokk", "Less Talk More Rokk"),
    ("jordan", "Jordan"),
    ("mrfixit", "Mr. Fix It"),
    ("newblack", "The New Black"),
    ("onefortheroad", "One for the Road"),
    ("parasite", "Parasite"),
    ("radiumeyes", "Radium Eyes"),
    ("redlottery", "Red Lottery"),
    ("six", "Six"),
    ("soybomb", "Soy Bomb"),
    ("thelightthatblinds", "The Light That Blinds"),
    ("thunderhorse", "Thunderhorse"),
    ("trogdor", "Trogdor"),
    ("xstream", "X-Stream"),
    ("yeswecan", "Yes We Can"),
];

/// The name at `at`, and where what follows it starts.
fn name(d: &[u8], at: usize) -> Option<(&[u8], usize)> {
    let len = le32(d.get(at..at + 4)?, 0) as usize;
    let end = at + 4 + len;
    (len < 64).then(|| d.get(at + 4..end)).flatten().map(|n| (n, end))
}

struct Places {
    band: String,
    cash: Vec<usize>,
    /// Where the four difficulties of each song start.
    songs: Vec<usize>,
}

fn read(d: &[u8]) -> Option<(&'static Game, Places)> {
    let g = GAMES.iter().find(|g| d.len() == g.len && le32(d, 0) == g.version && d[4] == 0)?;
    let (band, mut at) = name(d, 5)?;
    let band = band.iter().map(|c| char::from(*c)).collect();
    at += 8;
    let mut cash = vec![];
    if g.version == 13 {
        cash.push(at);
        at += 4;
    }
    for _ in LEVELS {
        for _ in 0..g.looks {
            at = name(d, at)?.1;
        }
        if g.version == 6 {
            cash.push(at);
            at += 4;
        }
    }
    let mut songs = vec![];
    for (song, _) in g.songs {
        let mut key = (song.len() as u32).to_le_bytes().to_vec();
        key.extend(song.bytes());
        key.extend(1u32.to_le_bytes());
        at += memchr::memmem::find(d.get(at..)?, &key)? + key.len();
        songs.push(at);
        at += 4 * g.step;
    }
    let good = cash.iter().all(|c| i64::from(le32(d, *c)) <= MOST_CASH) && at <= d.len();
    good.then_some((g, Places { band, cash, songs }))
}

pub fn looks(d: &[u8]) -> bool {
    read(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (g, places) = read(d).ok_or(problem!(OtherFile, "not a Guitar Hero save"))?;
    let mut b = Builder::new(d);
    b.info(&["General", "Band"], places.band);
    if let [one] = places.cash[..] {
        b.ranged(&["General", "Cash"], one, Kind::U32, 0, MOST_CASH);
    } else {
        for (level, at) in LEVELS.iter().zip(&places.cash) {
            b.ranged(&["Cash", level], *at, Kind::U32, 0, MOST_CASH);
        }
    }
    for ((_, title), at) in g.songs.iter().zip(&places.songs) {
        for (i, level) in LEVELS.iter().enumerate() {
            let at = at + i * g.step;
            b.ranged(&["Best scores", title, level], at + 1, Kind::U32, 0, MOST_POINTS);
            if g.version == 6 {
                b.ranged(&["Stars", title, level], at + 5, Kind::U8, 0, 5);
            }
        }
    }
    Ok(b.finish(g.kind, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up save of a band that hasn't played yet.
#[cfg(test)]
pub(crate) fn sample(second: bool) -> Vec<u8> {
    let g = &GAMES[usize::from(second)];
    let mut d = g.version.to_le_bytes().to_vec();
    d.push(0);
    let mut put = |n: &str| {
        d.extend((n.len() as u32).to_le_bytes());
        d.extend(n.bytes());
    };
    put("PLAYER");
    d.extend([0; 8]);
    if second {
        d.extend([0; 4]);
    }
    for _ in LEVELS {
        d.extend(vec![0; 4 * g.looks + if second { 0 } else { 4 }]);
    }
    for (song, _) in g.songs {
        d.extend((song.len() as u32).to_le_bytes());
        d.extend(song.bytes());
        d.extend(1u32.to_le_bytes());
        d.extend(vec![0; 4 * g.step + 180]);
    }
    d.resize(g.len, 0);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_and_cash_land_in_their_places() {
        let d = sample(false);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Cash/Expert", 99_999_999.into()).unwrap();
        doc.set("/Best scores/Hey/Easy", 999_999.into()).unwrap();
        doc.set("/Stars/Hey/Easy", 5.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        // The band's name ends at 15, and the last cash is after four empty looks.
        assert_eq!(le32(&new, 15 + 8 + 3 * 16 + 12), 99_999_999);
        let song = memchr::memmem::find(&new, b"\x03\0\0\0hey\x01\0\0\0").unwrap() + 11;
        assert_eq!(new[song..song + 6], [0, 0x3F, 0x42, 0x0F, 0, 5]);
        assert_eq!(parse(&sample(true)).unwrap().view["General"]["Cash"], 0);
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Guitar Hero", &sample(false), 40);
        crate::edit_fuzz::edits_hold("Guitar Hero II", &sample(true), 40);
    }
}
