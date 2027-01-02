//! Saves from discs and DS cards for the same table (see the parent modules).

use super::*;

pub const SOLATOROBO: &str = "Solatorobo save";
pub const MURAMASA: &str = "Muramasa save";
/// The progress and the Chao garden are files of their own; both read as this.
pub const SONIC: &str = "Sonic Adventure 2 save";

pub fn slots(key: &str, d: &[u8]) -> Vec<(String, usize)> {
    let one = |yes: bool, at: usize| if yes { vec![("Value".to_string(), at)] } else { vec![] };
    match key {
        "sol" => one(d.len() >= 0xD00 && d.starts_with(b"CODASAVE_00000b") && le32_or_0(d, 0x14) != 0 && SOLATOROBO_SUMS.iter().all(|&(at, from, to)| d[at] == xor(d, from, to)), 0),
        "mura" => {
            let good = d.len() == 0x91C0 && d.starts_with(b"NPSD") && has(d, 8, &muramasa_sum(d));
            (0..5).filter(|s| good && big(d, s * MURAMASA_SLOT + 0x30) != 0).map(|s| (format!("Slot {}", s + 1), s * MURAMASA_SLOT)).collect()
        }
        "sa2m" => {
            let sum = |from: usize| d[from..].iter().map(|b| u32::from(*b)).sum::<u32>();
            match d.len() {
                0x6040 if gamecube(d, b"SONIC2B__S") => one(big(d, 0x2880) == sum(0x2884), 0),
                // The PC game has the same file without the memory card's 64 bytes, low byte first.
                0x6000 => one(sum(0x2884 - PC) != 0 && le32_or_0(d, 0x2880 - PC) == sum(0x2884 - PC), 0usize.wrapping_sub(PC)),
                _ => vec![],
            }
        }
        "sa2c" => {
            let base = match d.len() {
                0x10040 if gamecube(d, b"SONIC2B__ALF") => 0,
                0x10000 => 0usize.wrapping_sub(PC),
                _ => return vec![],
            };
            one(garden_sum(d, base) == GARDEN_SUM.map(|at| d[base.wrapping_add(at)]) && (0..CHAO).any(|i| d[base.wrapping_add(0x3B64 + i * 0x800)] != 0), base)
        }
        _ => quests::slots(key, d),
    }
}

/// How much earlier everything is in the PC version of Sonic Adventure 2.
const PC: usize = 0x40;
const CHAO: usize = 24;
const MURAMASA_SLOT: usize = 0x1D20;

fn gamecube(d: &[u8], name: &[u8]) -> bool {
    [b"GSNE8P", b"GSNP8P", b"GSBJ8P"].iter().any(|id| d.starts_with(*id)) && has(d, 8, name)
}

/// Does this save keep its numbers low byte first where the table has them high byte first?
pub fn little(key: &str, d: &[u8]) -> bool {
    key.starts_with("sa2") && matches!(d.len(), 0x6000 | 0x10000)
}

/// Where a row of the table is in this file: a few places of the PC version of Sonic
/// Adventure 2 are not where the GameCube one has them.
pub fn offset(key: &str, at: usize, d: &[u8]) -> usize {
    match (key, at) {
        ("rc2" | "rc3", _) => super::library::planet_offset(key, at, d),
        _ if !little(key, d) => at,
        // The three stories and the emblems are a byte later.
        ("sa2m", 0x288A..=0x288D) => at + 1,
        // The open gardens are one word and the race medals another, both low byte first.
        ("sa2c", 0x308F) => 0x308C,
        ("sa2c", 0x3BEC) => 0x3BED,
        ("sa2c", 0x3BED) => 0x3BEC,
        _ => at,
    }
}

pub fn columns(key: &str, group: &str, d: &[u8], slots: &[(String, usize)]) -> Option<Vec<(String, usize)>> {
    let base = slots.first()?.1;
    let missions = |step: usize| (0..5).map(|m| (format!("Mission {}", m + 1), base.wrapping_add(m * step))).collect();
    Some(match (key, group) {
        ("mura", "Difficulty") => return None,
        ("mura", _) => {
            let step = if group == "Status" { 0x100 } else { 0x200 };
            // Someone whose story was never started has no time played.
            let played = |at: usize, c: usize| big(d, at + c * 0x100 + 0xB4) != 0;
            let who = |(s, at): &(String, usize)| ["Kisuke", "Momohime"].iter().enumerate().filter(|(c, _)| played(*at, *c)).map(|(c, n)| (format!("{s}: {n}"), at + c * step)).collect::<Vec<_>>();
            slots.iter().flat_map(who).collect()
        }
        ("sa2m", "Ranks") => missions(1),
        ("sa2m", "Best scores" | "Best times" | "Most rings") => missions(0x24),
        ("sa2c", "Places" | "Races" | "Races won") => return None,
        ("sa2c", _) => (0..CHAO)
            .map(|i| (i, base.wrapping_add(i * 0x800)))
            .filter(|(_, at)| d[at.wrapping_add(0x3B64)] != 0)
            .map(|(i, at)| {
                let name = at.wrapping_add(0x3AF6);
                let name: String = d[name..name + 7].iter().take_while(|b| **b != 0).map(|&b| match b {
                    0..=0x5A => (b + 0x20) as char,
                    0x5F => ' ',
                    _ => '?',
                }).collect();
                let name = name.trim();
                (if name.is_empty() { format!("Chao {}", i + 1) } else { format!("Chao {} ({name})", i + 1) }, at)
            })
            .collect(),
        _ => return quests::columns(key, group, d, slots),
    })
}

/// Where a value of these games is shown, when not under its row and column.
pub fn place<'a>(key: &str, group: &'a str, name: &'a str, column: &'a str) -> Option<[&'a str; 3]> {
    Some(match (key, group) {
        ("sol", "Songs" | "Theater") => [group, name, "Unlocked"],
        ("sol", "Songs bought") => ["Songs", name, "Bought"],
        ("sol", "Theater bought") => ["Theater", name, "Bought"],
        // There are more Chao than things to know about each.
        ("sa2c", _) if !["Places", "Races", "Races won"].contains(&group) => [group, column, name],
        ("xml2" | "woc", _) => return brawls::place(key, group, name, column),
        _ => return quests::place(key, group, name, column),
    })
}

/// Shows a value kept in a way of its own; false when the row's kind is a common one.
pub fn value(b: &mut Builder, r: &Row, path: &[&str], at: usize, d: &[u8]) -> bool {
    let Some(&raw) = d.get(at) else { return true };
    let name = |n: u32| r.list.as_ref().and_then(|l| l.name(u64::from(n))).map_or_else(|| Value::from(n), Value::from);
    match r.kind {
        "info8" => b.info(path, raw),
        "shown" => b.info(path, name(big(d, at))),
        // The list of saves shows the level and the rings from copies.
        "copy30" | "copy40" => {
            let (kind, back) = if r.kind == "copy30" { (Kind::U8, 30) } else { (Kind::U32, 40) };
            let now = if kind == Kind::U8 { i64::from(raw) } else { i64::from(le32_or_0(d, at)) };
            b.ranged(path, at, kind, r.lo.min(now), r.hi.max(now));
            b.mirror(path, at - back);
            b.mirror(path, at - back - 0x30);
        }
        "part" => b.count(path, i64::from(raw), r.lo, r.hi.max(i64::from(raw)), format!("part:{at}")),
        "quest0" | "quest4" => {
            let shift = if r.kind == "quest4" { 4 } else { 0 };
            let state = match raw >> shift & 15 {
                n if n & 8 != 0 => 3,
                n if n & 4 != 0 => 2,
                n => usize::from(n & 1),
            };
            let names = tables().lists[r.options].iter().map(|(n, _)| n.clone()).collect();
            b.option_at(path, names, state, format!("quest:{at}:{shift}"));
        }
        // The level comes from the experience alone.
        "mlevel" => {
            let exp = big(d, at);
            b.count(path, MURAMASA_LEVELS.iter().filter(|l| **l <= exp).count() as i64, r.lo, r.hi, format!("mlevel:{at}"));
            b.moves(path);
        }
        "mexp" => b.info(path, big(d, at)),
        "hard" => {
            let list = &tables().lists[r.options];
            match list.iter().position(|o| o.1 == u64::from(raw & 0xEF)) {
                Some(now) => b.option_at(path, list.iter().map(|(n, _)| n.clone()).collect(), now, format!("hard:{at}")),
                None => b.info(path, raw & 0xEF),
            }
        }
        // Minutes, seconds and hundredths, each in a byte.
        "msc" => {
            if let Some(&[m, s, c]) = d.get(at..at + 3) {
                if s < 60 && c < 100 {
                    let n = i64::from(m) * 6000 + i64::from(s) * 100 + i64::from(c);
                    b.count(path, n, r.lo, r.hi.max(n), format!("msc:{at}"));
                }
            }
        }
        // A Chao has a color or is a jewel.
        "color" | "jewel" => {
            let other = if r.kind == "color" { at + 2 } else { at - 2 };
            match &r.list {
                Some(list) if d[other] == 0 && list.has(u64::from(raw)) => {
                    if let Some(now) = list.name(u64::from(raw)) {
                        b.option_from(path, list, now, format!("{}:{at}", r.kind));
                        b.moves(path);
                    }
                }
                _ => b.info(path, name(u32::from(raw))),
            }
        }
        _ => return quests::value(b, r, path, at, d),
    }
    true
}

/// Of a Chao's color and jewel, the one set last stays (see `change`).
#[derive(Debug)]
pub struct Coats;

impl crate::tree::Rules for Coats {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let other = match ptr.rsplit_once('/') {
            Some((chao, "Color")) => format!("{chao}/Jewel"),
            Some((chao, "Jewel")) => format!("{chao}/Color"),
            _ => return vec![],
        };
        let plain = |p: &str| view.pointer(p).is_none_or(|v| v == "Normal");
        if plain(ptr) || plain(&other) { vec![] } else { vec![(other, "Normal".into())] }
    }

    fn check(&self, _ptr: &str, _v: &Value, _view: &Value) -> Result<(), String> {
        Ok(())
    }
}

/// Writes what isn't a plain number (see `value`).
pub fn change(d: &mut [u8], kind: &str, at: usize, id: Option<usize>, value: &str) -> Option<Result<(), String>> {
    let number = || value.parse::<usize>().map_err(|_| problem!(Whole).to_string());
    let code = |list: &str| tables().lists[list].iter().find(|(n, _)| n == value).map_or(0, |o| o.1 as u8);
    Some(match kind {
        "part" => number().map(|n| {
            // How many parts there are in all is kept in front of them.
            let all = (le16_or_0(d, 0x80).saturating_add(n as u16)).saturating_sub(u16::from(d[at]));
            put(d, 0x80, &all.to_le_bytes());
            d[at] = n as u8;
        }),
        "quest" => {
            let shift = id.unwrap_or(0) & 4;
            d[at] = d[at] & !(15 << shift) | code("sol.quests") << shift;
            Ok(())
        }
        "mlevel" => number().map(|n| put(d, at, &MURAMASA_LEVELS[n.clamp(1, MURAMASA_LEVELS.len()) - 1].to_be_bytes())),
        "hard" => {
            // A bit beside it says that the hardest level can be chosen.
            let n = code("mura.difficulty");
            d[at] = d[at] & 0x10 | n | if n == 0x25 { 0x10 } else { 0 };
            Ok(())
        }
        "color" | "jewel" => {
            // Of the two, the one set last stays.
            d[at] = code(if kind == "color" { "sa2.chaoColors" } else { "sa2.chaoTextures" });
            let (color, jewel) = if kind == "color" { (at, at + 2) } else { (at - 2, at) };
            if d[at] != 0 {
                d[color + jewel - at] = 0;
            }
            // A Chao with a color is of a single tone, which the byte after the color says.
            d[color + 1] = u8::from(d[color] != 0);
            Ok(())
        }
        "msc" => number().map(|n| put(d, at, &[(n / 6000) as u8, (n / 100 % 60) as u8, (n % 100) as u8])),
        _ => return quests::change(d, kind, at, id, value),
    })
}

/// The step that makes a game's own checks again after an edit.
pub fn seal_of(key: &str) -> Option<Checksum> {
    Some(Checksum::Touched(match key {
        "sol" => |d, _| {
            for (at, from, to) in SOLATOROBO_SUMS {
                d[at] = xor(d, from, to);
            }
        },
        "mura" => |d, _| {
            let sum = muramasa_sum(d);
            put(d, 8, &sum);
        },
        "sa2m" => |d, touched| {
            let pc = d.len() == 0x6000;
            let base = if pc { 0usize.wrapping_sub(PC) } else { 0 };
            let at = |o: usize| base.wrapping_add(o);
            let story = offset("sa2m", 0x288A, d);
            for (i, last) in [0x2D, 0x2B, 7].into_iter().enumerate().filter(|(i, _)| touched.contains(&at(story + i))) {
                // Each finished story has an ending of its own.
                d[at(0x5D13 + i)] = u8::from(d[at(story + i)] == last);
            }
            for i in (0..3).filter(|i| touched.contains(&at(0x5858 + i * 0xC4))) {
                d[at(0x5D16 + i)] = d[at(0x5858 + i * 0xC4)];
            }
            emblems(d, base);
            let sum: u32 = d[at(0x2884)..].iter().map(|b| u32::from(*b)).sum();
            put(d, at(0x2880), &if pc { sum.to_le_bytes() } else { sum.to_be_bytes() });
        },
        "sa2c" => |d, _| {
            let base = if d.len() == 0x10000 { 0usize.wrapping_sub(PC) } else { 0 };
            let sum = garden_sum(d, base);
            for (at, b) in GARDEN_SUM.into_iter().zip(sum) {
                d[base.wrapping_add(at)] = b;
            }
        },
        _ => return quests::seal_of(key),
    }))
}

/// Counts the emblems again: one for every mission with a rank, one for all A ranks of a
/// character, and one for each ending, Chao race, karate class, kart race and boss run.
fn emblems(d: &mut [u8], base: usize) {
    let at = |o: usize| base.wrapping_add(o);
    let ranks = |d: &[u8], stage: usize| (0..5).map(|m| d[at(0x28B8 + stage * 0xC4 + m)]).collect::<Vec<_>>();
    let mut n = 0;
    for (i, stages) in STAGES.iter().enumerate() {
        let all: Vec<u8> = stages.iter().flat_map(|s| ranks(d, *s)).collect();
        n += all.iter().filter(|r| **r > 0).count();
        // The last story's flag comes after those of the endings and the boss runs.
        d[at(if i == 6 { 0x5D19 } else { 0x5D0D + i })] = u8::from(all.iter().all(|r| *r == 5));
    }
    let flags = (0x5D0D..0x5D1A).chain(0x5AA4..0x5AA9).chain(0x5AB1..0x5AB5).chain([0x583C, 0x5849, 0x5856]);
    n += flags.filter(|o| d[at(*o)] != 0).count();
    d[at(offset("sa2m", 0x288D, d))] = n as u8;
}

/// The stages of Sonic, Tails, Shadow, Eggman, Knuckles, Rouge and the last story.
const STAGES: [&[usize]; 7] = [
    &[0xD, 0xA, 3, 0x1C, 0x16, 0x1E],
    &[9, 0x11, 0x3C, 0x17, 0x18],
    &[0xE, 4, 6, 0x28],
    &[0xB, 0x15, 0x1B, 0xC, 0x2B],
    &[0x10, 5, 7, 0x19, 0x20],
    &[0x12, 0x1A, 8, 0x3D, 0x2C],
    &[0x22],
];

/// Where the sum of the Chao garden is, from its lowest byte on.
const GARDEN_SUM: [usize; 4] = [0xFAE9, 0xFAE4, 0xFAEB, 0xFAE6];

/// A sum with a table and a start of the game's own; its bytes count as zeros.
fn garden_sum(d: &[u8], base: usize) -> [u8; 4] {
    let sum = (0x3080..0xFAEC).fold(0x6368_616F, |v: u32, at| {
        let own = at == 0xFAE7 || GARDEN_SUM.contains(&at);
        let b = if own { 0 } else { d[base.wrapping_add(at)] };
        v >> 8 ^ GARDEN_TABLE[usize::from(b ^ v as u8)]
    });
    (sum ^ 0x686F_6765).to_le_bytes()
}

/// Follows mattadatta/sa2-gardening-tools and dfrood/SA2SaveUtility (GPL-3.0; see THIRD_PARTY_NOTICES.md).
const GARDEN_TABLE: [u32; 256] = [
    0x00000000, 0xC9073096, 0x920E612C, 0xA50951BA, 0xFF6DC419, 0xCA6AF48F, 0x9163A535, 0xA66495A3,
    0xFEDB8832, 0xCFDCB8A4, 0x94D5E91E, 0xA3D2D988, 0xF9B64C2B, 0xCCB17CBD, 0x97B82D07, 0xA0BF1D91,
    0xFDB71064, 0xC4B020F2, 0x9FB97148, 0xA8BE41DE, 0xF2DAD47D, 0xC7DDE4EB, 0x9CD4B551, 0xABD385C7,
    0xF36C9856, 0xC26BA8C0, 0x9962F97A, 0xAE65C9EC, 0xF4015C4F, 0xC1066CD9, 0x9A0F3D63, 0xAD080DF5,
    0xFB6E20C8, 0xD269105E, 0x896041E4, 0xBE677172, 0xE403E4D1, 0xD104D447, 0x8A0D85FD, 0xBD0AB56B,
    0xE5B5A8FA, 0xD4B2986C, 0x8FBBC9D6, 0xB8BCF940, 0xE2D86CE3, 0xD7DF5C75, 0x8CD60DCF, 0xBBD13D59,
    0xE6D930AC, 0xDFDE003A, 0x84D75180, 0xB3D06116, 0xE9B4F4B5, 0xDCB3C423, 0x87BA9599, 0xB0BDA50F,
    0xE802B89E, 0xD9058808, 0x820CD9B2, 0xB50BE924, 0xEF6F7C87, 0xDA684C11, 0x81611DAB, 0xB6662D3D,
    0xF6DC4190, 0xFFDB7106, 0xA4D220BC, 0x93D5102A, 0xC9B18589, 0xFCB6B51F, 0xA7BFE4A5, 0x90B8D433,
    0xC807C9A2, 0xF900F934, 0xA209A88E, 0x950E9818, 0xCF6A0DBB, 0xFA6D3D2D, 0xA1646C97, 0x96635C01,
    0xCB6B51F4, 0xF26C6162, 0xA96530D8, 0x9E62004E, 0xC40695ED, 0xF101A57B, 0xAA08F4C1, 0x9D0FC457,
    0xC5B0D9C6, 0xF4B7E950, 0xAFBEB8EA, 0x98B9887C, 0xC2DD1DDF, 0xF7DA2D49, 0xACD37CF3, 0x9BD44C65,
    0xCDB26158, 0xE4B551CE, 0xBFBC0074, 0x88BB30E2, 0xD2DFA541, 0xE7D895D7, 0xBCD1C46D, 0x8BD6F4FB,
    0xD369E96A, 0xE26ED9FC, 0xB9678846, 0x8E60B8D0, 0xD4042D73, 0xE1031DE5, 0xBA0A4C5F, 0x8D0D7CC9,
    0xD005713C, 0xE90241AA, 0xB20B1010, 0x850C2086, 0xDF68B525, 0xEA6F85B3, 0xB166D409, 0x8661E49F,
    0xDEDEF90E, 0xEFD9C998, 0xB4D09822, 0x83D7A8B4, 0xD9B33D17, 0xECB40D81, 0xB7BD5C3B, 0x80BA6CAD,
    0xEDB88320, 0xA4BFB3B6, 0xFFB6E20C, 0xC8B1D29A, 0x92D54739, 0xA7D277AF, 0xFCDB2615, 0xCBDC1683,
    0x93630B12, 0xA2643B84, 0xF96D6A3E, 0xCE6A5AA8, 0x940ECF0B, 0xA109FF9D, 0xFA00AE27, 0xCD079EB1,
    0x900F9344, 0xA908A3D2, 0xF201F268, 0xC506C2FE, 0x9F62575D, 0xAA6567CB, 0xF16C3671, 0xC66B06E7,
    0x9ED41B76, 0xAFD32BE0, 0xF4DA7A5A, 0xC3DD4ACC, 0x99B9DF6F, 0xACBEEFF9, 0xF7B7BE43, 0xC0B08ED5,
    0x96D6A3E8, 0xBFD1937E, 0xE4D8C2C4, 0xD3DFF252, 0x89BB67F1, 0xBCBC5767, 0xE7B506DD, 0xD0B2364B,
    0x880D2BDA, 0xB90A1B4C, 0xE2034AF6, 0xD5047A60, 0x8F60EFC3, 0xBA67DF55, 0xE16E8EEF, 0xD669BE79,
    0x8B61B38C, 0xB266831A, 0xE96FD2A0, 0xDE68E236, 0x840C7795, 0xB10B4703, 0xEA0216B9, 0xDD05262F,
    0x85BA3BBE, 0xB4BD0B28, 0xEFB45A92, 0xD8B36A04, 0x82D7FFA7, 0xB7D0CF31, 0xECD99E8B, 0xDBDEAE1D,
    0x9B64C2B0, 0x9263F226, 0xC96AA39C, 0xFE6D930A, 0xA40906A9, 0x910E363F, 0xCA076785, 0xFD005713,
    0xA5BF4A82, 0x94B87A14, 0xCFB12BAE, 0xF8B61B38, 0xA2D28E9B, 0x97D5BE0D, 0xCCDCEFB7, 0xFBDBDF21,
    0xA6D3D2D4, 0x9FD4E242, 0xC4DDB3F8, 0xF3DA836E, 0xA9BE16CD, 0x9CB9265B, 0xC7B077E1, 0xF0B74777,
    0xA8085AE6, 0x990F6A70, 0xC2063BCA, 0xF5010B5C, 0xAF659EFF, 0x9A62AE69, 0xC16BFFD3, 0xF66CCF45,
    0xA00AE278, 0x890DD2EE, 0xD2048354, 0xE503B3C2, 0xBF672661, 0x8A6016F7, 0xD169474D, 0xE66E77DB,
    0xBED16A4A, 0x8FD65ADC, 0xD4DF0B66, 0xE3D83BF0, 0xB9BCAE53, 0x8CBB9EC5, 0xD7B2CF7F, 0xE0B5FFE9,
    0xBDBDF21C, 0x84BAC28A, 0xDFB39330, 0xE8B4A3A6, 0xB2D03605, 0x87D70693, 0xDCDE5729, 0xEBD967BF,
    0xB3667A2E, 0x82614AB8, 0xD9681B02, 0xEE6F2B94, 0xB40BBE37, 0x810C8EA1, 0xDA05DF1B, 0xED02EF8D,
];

/// Where Solatorobo keeps its three sums, and what each is of.
const SOLATOROBO_SUMS: [(usize, usize, usize); 3] = [(0x14, 0x15, 0x28), (0x41, 0x58, 0x6A0), (0x44, 0x45, 0x58)];

fn xor(d: &[u8], from: usize, to: usize) -> u8 {
    d[from..to].iter().fold(0, |x, b| x ^ b)
}

fn big(d: &[u8], at: usize) -> u32 {
    le32_or_0(d, at).swap_bytes()
}

fn muramasa_sum(d: &[u8]) -> [u8; 4] {
    let mut zeroed = d.to_vec();
    put(&mut zeroed, 8, &[0; 4]);
    crate::fmt::crc32(&zeroed).to_be_bytes()
}

/// The experience each level of Muramasa starts at.
const MURAMASA_LEVELS: [u32; 99] = [
    0, 300, 615, 946, 1293, 1658, 2041, 2443, 2865, 3308, 3773, 4262, 4775, 5314, 5880, 6474, 7097, 7752, 8440, 9162, 9920, 10716, 11552, 12429, 13351,
    14318, 15334, 16401, 17521, 18697, 19932, 21228, 22590, 24019, 25520, 27096, 28751, 30488, 32313, 34229, 36240, 38352, 40570, 42898, 45343, 47910,
    50606, 53436, 56408, 59528, 62804, 66245, 69857, 73650, 77632, 81814, 86204, 90815, 95655, 100787, 106226, 111991, 118102, 124580, 131447, 138726,
    146441, 154619, 163288, 172478, 182218, 192543, 203487, 215089, 227386, 240421, 254238, 268884, 284409, 301021, 318795, 337814, 358164, 379938, 403237,
    428166, 454841, 483383, 513923, 546906, 582527, 620999, 662548, 707421, 755884, 808223, 864751, 925800, 991733,
];

/// A small save of a game with one slot in use, for the tests of the parent module.
#[cfg(any(test, feature = "testing"))]
pub fn sample(key: &str) -> Vec<u8> {
    if quests::seal_of(key).is_some() {
        return quests::sample(key);
    }
    let mut d = vec![0; 0xD00];
    match key {
        "sol" => {
            put(&mut d, 0, b"CODASAVE_00000b");
            put(&mut d, 0x15, &[1, 0x14]);
        }
        "mura" => {
            d.resize(0x91C0, 0);
            put(&mut d, 0, b"NPSD");
            for at in [0x33, 0xB7, 0x1B7] {
                d[MURAMASA_SLOT + at] = 5;
            }
            d[MURAMASA_SLOT + 0x15A0] = 1;
        }
        "sa2m" => {
            d.resize(0x6040, 0);
            put(&mut d, 0, b"GSNE8P\xFF\x06SONIC2B__S01");
        }
        _ => {
            d.resize(0x10000, 0);
            d[0x3B24] = 2;
            d[0x3B25] = 1;
        }
    }
    if let Some(Checksum::Touched(f)) = seal_of(key) {
        f(&mut d, &[]);
    }
    d
}
