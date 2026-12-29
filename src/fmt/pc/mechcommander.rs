//! MechCommander saves (`*.sav`): a table of texts, each packed with LZW or left plain. The first
//! is the company, the others are its pilots, 'Mechs and vehicles. The file starts with the sum of
//! all bytes after the first four, or with a mark that says there is no sum.

use super::super::bytes::{le32, size_at};
use super::super::mechcommander2::section;
use super::super::text_values::{between, TextValues};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use memchr::memmem;
use std::collections::HashMap;
use std::ops::Range;

const KIND: &str = "MechCommander save";
/// Stands in place of the sum in a save that has none.
const NO_SUM: u32 = 0xFEED_FACE;
/// The top three bits of a place say how the text is kept.
const PACKING: u32 = 29;
const PLACE: u32 = (1 << PACKING) - 1;
const PLAIN: u32 = 0;
const LZW: u32 = 2;
/// Codes 256 and 257 start the table again and end the text.
const RESET: usize = 256;
const END: usize = 257;
const FIRST_BITS: u32 = 9;
const LAST_BITS: u32 = 12;
/// What the game's own cheat hands out in one go.
const MOST_POINTS: i64 = 1_000_000;
const MOST_SKILL: i64 = 80;
const SKILLS: [&str; 4] = ["Piloting", "Gunnery", "Sensors", "Jumping"];
const MECH_PARTS: [(&str, &str); 11] = [
    ("Head", "Head"), ("Center torso", "CenterTorso"), ("Left torso", "LeftTorso"), ("Right torso", "RightTorso"), ("Left arm", "LeftArm"), ("Right arm", "RightArm"), ("Left leg", "LeftLeg"),
    ("Right leg", "RightLeg"), ("Rear center torso", "RearCenterTorso"), ("Rear left torso", "RearLeftTorso"), ("Rear right torso", "RearRightTorso"),
];
const VEHICLE_PARTS: [&str; 5] = ["Front", "Left", "Right", "Rear", "Turret"];

fn unlzw(d: &[u8], len: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(len.min(d.len() * 64));
    // Where the text of each code from 258 on stands in `out`.
    let mut table: Vec<Range<usize>> = vec![];
    let mut last: Option<Range<usize>> = None;
    let (mut held, mut have, mut bits) = (0u32, 0, FIRST_BITS);
    let mut bytes = d.iter();
    while out.len() < len {
        while have < bits {
            held |= u32::from(*bytes.next()?) << have;
            have += 8;
        }
        let code = held as usize & ((1 << bits) - 1);
        held >>= bits;
        have -= bits;
        if code == END {
            break;
        }
        if code == RESET {
            (table, last, bits) = (vec![], None, FIRST_BITS);
            continue;
        }
        let from = out.len();
        // The text before and one more letter is what the code read now adds to the table.
        if let Some(l) = last.filter(|_| table.len() + 258 < 1 << LAST_BITS) {
            table.push(l.start..l.end + 1);
        }
        if code < 256 {
            out.push(code as u8);
        } else {
            let text = table.get(code - 258)?.clone();
            for i in text {
                out.push(*out.get(i)?);
            }
        }
        last = Some(from..out.len());
        if table.len() + 258 == 1 << bits && bits < LAST_BITS {
            bits += 1;
        }
    }
    (out.len() == len).then_some(out)
}

fn lzw(d: &[u8]) -> Vec<u8> {
    let (mut out, mut held, mut have) = (vec![], 0u32, 0);
    let mut put = |code: usize, bits: u32| {
        held |= (code as u32) << have;
        have += bits;
        while have >= 8 {
            out.push(held as u8);
            held >>= 8;
            have -= 8;
        }
        have > 0
    };
    let mut table: HashMap<(usize, u8), usize> = HashMap::new();
    // The game expects every text to start this way.
    put(RESET, FIRST_BITS);
    // The reader knows a code one step after it is made here.
    let (mut bits, mut known, mut now) = (FIRST_BITS, 257, None);
    for &b in d {
        let Some(code) = now else {
            now = Some(usize::from(b));
            continue;
        };
        if let Some(&longer) = table.get(&(code, b)) {
            now = Some(longer);
            continue;
        }
        put(code, bits);
        known += 1;
        if known == 1 << bits && bits < LAST_BITS {
            bits += 1;
        }
        table.insert((code, b), known);
        now = Some(usize::from(b));
        if known + 1 == 1 << LAST_BITS {
            put(usize::from(b), bits);
            put(RESET, bits);
            (table, bits, known, now) = (HashMap::new(), FIRST_BITS, 257, None);
        }
    }
    if let Some(code) = now {
        put(code, bits);
        known += 1;
        if known == 1 << bits && bits < LAST_BITS {
            bits += 1;
        }
    }
    // The game reads four bytes at a time.
    if put(END, bits) {
        put(0, 8);
    }
    out.extend([0; 3]);
    out
}

/// Every text starts with this.
const START: &[u8] = b"FITini";

/// Where each text is and how it is kept.
fn packets(d: &[u8]) -> Option<Vec<(Range<usize>, u32)>> {
    let first = size_at(d, 4)?;
    let n = (first % 4 == 0 && (16..4096).contains(&first) && first < d.len()).then_some(first / 4 - 2)?;
    let place = |i: usize| if i == n { (d.len(), 0) } else { ((le32(d, 8 + 4 * i) & PLACE) as usize, le32(d, 8 + 4 * i) >> PACKING) };
    (0..n)
        .map(|i| {
            let ((from, how), (to, _)) = (place(i), place(i + 1));
            (first <= from && from <= to && to <= d.len()).then_some((from..to, how))
        })
        .collect()
}

fn sum(d: &[u8]) -> u32 {
    d[4..].iter().fold(0, |s: u32, b| s.wrapping_add(u32::from(*b)))
}

/// More text than any save holds.
const MOST: usize = 16 << 20;

/// All the texts, with a zero after each.
fn texts(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![];
    for (at, how) in packets(d)? {
        let text = match how {
            PLAIN => d[at].to_vec(),
            LZW => unlzw(d.get(at.start + 4..at.end)?, size_at(d, at.start).filter(|n| *n < 0x10_0000)?)?,
            _ => return None,
        };
        // The first text turns other files away before the rest is unpacked.
        let fits = out.len() + text.len() < MOST && (!out.is_empty() || text.starts_with(START));
        (fits && !text.contains(&0)).then(|| out.extend([&text[..], &[0]].concat()))?;
    }
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 0x100 && packets(d).is_some() && (le32(d, 0) == NO_SUM || le32(d, 0) == sum(d)) && texts(d).is_some_and(|t| memmem::find(&t, b"\n[ResourcePoints]").is_some())
}

fn put(file: &[u8], all: &[u8]) -> Vec<u8> {
    let (Some(old), Some(before)) = (packets(file), texts(file)) else { return vec![] };
    let mut head = file[..8 + 4 * old.len()].to_vec();
    let mut body = vec![];
    let split = |t: &[u8]| t.split(|b| *b == 0).map(<[u8]>::to_vec).collect::<Vec<_>>();
    let (new, before) = (split(all), split(&before));
    if new.len() != before.len() {
        return vec![];
    }
    for (i, (at, how)) in old.into_iter().enumerate() {
        let place = (head.len() + body.len()) as u32 | how << PACKING;
        head[8 + 4 * i..12 + 4 * i].copy_from_slice(&place.to_le_bytes());
        if new[i] == before[i] {
            body.extend(&file[at]);
        } else if how == LZW {
            body.extend((new[i].len() as u32).to_le_bytes());
            body.extend(lzw(&new[i]));
        } else {
            body.extend(&new[i]);
        }
    }
    head.extend(body);
    if le32(file, 0) != NO_SUM {
        let s = sum(&head);
        head[..4].copy_from_slice(&s.to_le_bytes());
    }
    head
}

/// Where the value `key` of the section `name` stands, in the text at `part`.
fn value(d: &[u8], part: &Range<usize>, name: &str, key: &str) -> Option<Range<usize>> {
    let from = part.start + memmem::find(&d[part.clone()], format!("\n[{name}]").as_bytes())?;
    let s = section(&d[..part.end], from);
    between(&d[..s.end], s.start, &format!(" {key}="), b'\r')
}

fn text(d: &[u8], at: Option<Range<usize>>) -> String {
    at.map_or_else(String::new, |at| String::from_utf8_lossy(&d[at]).trim().trim_matches('"').to_string())
}

fn number(d: &[u8], at: Option<Range<usize>>) -> i64 {
    text(d, at).parse().unwrap_or(0)
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    looks(file).then_some(()).ok_or(ODD)?;
    let all = texts(file).ok_or(ODD)?;
    let d = &all[..];
    let mut parts = vec![];
    let mut from = 0;
    for end in memchr::memchr_iter(0, d) {
        parts.push(from..end);
        from = end + 1;
    }
    let company = parts.first().cloned().ok_or(ODD)?;
    let at = |part: &Range<usize>, name: &str, key: &str| value(d, part, name, key);
    let mut t = TextValues::new(d);
    t.show(&["Company", tx("Mission")], number(d, at(&company, "General", "MissionNumber")));
    let points = at(&company, "ResourcePoints", "numPoints");
    t.whole(&["Company", "Resource points"], points.clone(), 0, MOST_POINTS.max(number(d, points)));
    for start in memmem::find_iter(&d[company.clone()], b"\n[Componant") {
        let s = section(&d[..company.end], start);
        let name = between(&d[..s.end], s.start, "\n// ", b'\r').map(|at| text(d, Some(at)).replace("(CLAN)", "(Clan)").replace('/', " "));
        if let Some(name) = name {
            t.show(&["Components", &name, tx("Owned")], number(d, between(&d[..s.end], s.start, " NumAvailable=", b'\r')));
        }
    }
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut only = |name: String| {
        let n = seen.entry(name.clone()).or_default();
        *n += 1;
        if *n == 1 { name } else { format!("{name} ({n})") }
    };
    for part in &parts[1..] {
        let name = text(d, at(part, "General", "Name"));
        if name.is_empty() {
            continue;
        }
        if at(part, "Skills", "Piloting").is_some() {
            let who = only(name);
            for skill in SKILLS {
                let path = ["Pilots", &who, skill];
                let place = at(part, "Skills", skill);
                t.whole(&path, place.clone(), 0, MOST_SKILL.max(number(d, place)));
                // The save keeps the skill twice.
                if let Some(copy) = at(part, "LatestSkills", skill) {
                    t.also(&path, copy);
                }
            }
            let wounds = at(part, "Status", "Wounds");
            t.whole(&["Pilots", &who, tx("Wounds")], wounds.clone(), 0, number(d, wounds));
        } else if at(part, "Header", "FileType").is_some_and(|at| text(d, Some(at)) == "MechProfile") {
            let who = only(text(d, at(part, "General", "MechType")));
            for (label, key) in MECH_PARTS {
                t.whole(&["Mechs", &who, label], at(part, "CurArmorPoints", key), 0, number(d, at(part, "MaxArmorPoints", key)));
            }
        } else {
            let who = only(name);
            for side in VEHICLE_PARTS {
                t.whole(&["Vehicles", &who, side], at(part, side, "CurArmorPoints"), 0, number(d, at(part, side, "MaxArmorPoints")));
            }
        }
    }
    t.inside(file, put);
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMPANY: &str = "FITini \r\n\r\n[General]\r\nl MissionNumber=4\r\n\r\n[ResourcePoints]\r\nul numPoints=5000\r\n\r\n[Componant0]\r\n// Long-Range Missile/5 (IS) \r\nuc ComponantId=140\r\nl NumAvailable=9\r\nFITend \r\n";
    const PILOT: &str = "FITini \r\n\r\n[General]\r\nst Name=\"Lynx\"\r\n\r\n[Skills]\r\nc Piloting=65\r\nc Gunnery=80\r\n\r\n[LatestSkills]\r\nc Piloting=65\r\nc Gunnery=80\r\n\r\n[Status]\r\nc Wounds=2\r\nFITend \r\n";
    const MECH: &str = "FITini \r\n\r\n[Header]\r\nst FileType=\"MechProfile\"\r\n\r\n[General]\r\nst MechType=\"Atlas J\"\r\nst Name=\"AS7-J\"\r\n\r\n[MaxArmorPoints]\r\nuc Head=9\r\n\r\n[CurArmorPoints]\r\nuc Head=3\r\nFITend \r\n";
    const TRUCK: &str = "FITini \r\n\r\n[Header]\r\nst FileType=\"GroundVehicleProfile\"\r\n\r\n[General]\r\nst Name=\"Refit Truck\"\r\n\r\n[Front]\r\nuc MaxArmorPoints=20\r\nuc CurArmorPoints=7\r\nFITend \r\n";

    fn sample(how: u32) -> Vec<u8> {
        let all = [COMPANY, PILOT, MECH, MECH, TRUCK];
        let first = 8 + 4 * all.len();
        let mut d = [&NO_SUM.to_le_bytes()[..], &(first as u32).to_le_bytes()].concat();
        d.resize(first, 0);
        for (i, t) in all.iter().enumerate() {
            let place = d.len() as u32 | how << PACKING;
            d[8 + 4 * i..12 + 4 * i].copy_from_slice(&place.to_le_bytes());
            if how == LZW {
                d.extend((t.len() as u32).to_le_bytes());
                d.extend(lzw(t.as_bytes()));
            } else {
                d.extend(t.as_bytes());
            }
        }
        if how == LZW {
            let s = sum(&d);
            d[..4].copy_from_slice(&s.to_le_bytes());
        }
        d
    }

    #[test]
    fn packed_text_reads_back() {
        let mut x = 7u32;
        let long: Vec<u8> = (0..60_000)
            .map(|i| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                if i % 500 < 200 { (x >> 20) as u8 } else { b'a' + (i % 7) as u8 }
            })
            .collect();
        for n in (0..2000).chain([3000, 5000, 20_000, 60_000]) {
            assert!(unlzw(&lzw(&long[..n]), n).as_deref() == Some(&long[..n]), "{n}");
        }
    }

    #[test]
    fn pilots_points_and_armour() {
        for how in [PLAIN, LZW] {
            let d = sample(how);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Components"]["Long-Range Missile 5 (IS)"]["Owned"], 9);
            assert!(doc.set("/Pilots/Lynx/Piloting", 81.into()).is_err());
            doc.set("/Company/Resource points", MOST_POINTS.into()).unwrap();
            doc.set("/Pilots/Lynx/Piloting", 80.into()).unwrap();
            doc.set("/Pilots/Lynx/Wounds", 0.into()).unwrap();
            doc.set("/Mechs/Atlas J (2)/Head", 9.into()).unwrap();
            doc.set("/Vehicles/Refit Truck/Front", 20.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(looks(&out));
            let texts = String::from_utf8(texts(&out).unwrap()).unwrap();
            let want = [
                COMPANY.replace("numPoints=5000", "numPoints=1000000"),
                PILOT.replace("Piloting=65", "Piloting=80").replace("Wounds=2", "Wounds=0"),
                MECH.into(),
                MECH.replace("Head=3", "Head=9"),
                TRUCK.replace("CurArmorPoints=7", "CurArmorPoints=20"),
            ];
            assert_eq!(texts, want.map(|t| t + "\0").concat());
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save.sav", &sample(LZW), 30);
    }
}
