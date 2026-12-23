//! Enclave (`gamestate.xrg`) and Knights of the Temple: Infernal Crusade (`LEVEL NN.xrg`).
//!
//! Every byte is XORed with 0x2A, and the last four bytes hold a CRC-16 (reflected 0xA001,
//! start 0) of the plain text before them. Enclave keeps an indented text of `*NAME value` lines,
//! Knights of the Temple a tree of records: a tag, the name, the value as text (both with their
//! length in front and spaces up to the next multiple of four) and the number of records inside.

use super::text_spots::{number, put_text, Screen, What};
use crate::tree::TreeDoc;
use serde_json::{json, Value};
use std::ops::Range;

const MASK: u8 = 0x2A;
const ENCLAVE: &[u8] = b"*GAMESTATE";
const TEMPLE: &[u8] = b"\x80\0\x01\0\x09\0\0\0MAIN_GAME";
/// Both games' files are a few KB.
const LIMIT: usize = 1 << 20;

type Named = &'static [(&'static str, &'static str)];

const SWORDS: Named = &[
    ("item_templar_guardsword", "Guard's sword"),
    ("item_templar_sword", "Sword"),
    ("item_templar_sword_5", "Sword 5"),
    ("item_templar_scimitar2h", "Two-handed scimitar"),
    ("item_templar_swordblackknight_2h", "Black Knight's two-handed sword"),
    ("item_templar_holysword_2h", "Two-handed holy sword"),
    ("item_templar_swordfire", "Fire sword"),
    ("item_templar_sword_11", "Sword 11"),
    ("item_templar_sword_12", "Sword 12"),
    ("item_templar_sword_13", "Sword 13"),
];
const AXES: Named = &[
    ("item_templar_axe", "Axe"),
    ("item_templar_axepaul", "Paul's axe"),
    ("item_templar_axe_4", "Axe 4"),
    ("item_templar_axe_6", "Axe 6"),
    ("item_templar_axe_7", "Axe 7"),
];
const MACES: Named = &[
    ("item_templar_mace_saracen", "Saracen mace"),
    ("item_templar_mace_03", "Mace 3"),
    ("item_templar_mace_04", "Mace 4"),
];
const BOWS: Named = &[
    ("item_templar_bow", "Bow"),
    ("item_templar_saracen_bow", "Saracen bow"),
    ("item_templar_bow3", "Bow 3"),
];
/// The game carries one weapon of each kind.
const SLOTS: [(&str, Named); 4] = [("Sword", SWORDS), ("Axe", AXES), ("Mace", MACES), ("Bow", BOWS)];
/// What `WEAPONTYPE_EQUIPPED` counts from 1.
const IN_HAND: [&str; 3] = ["Sword", "Axe", "Mace"];

/// (record, section on the screen, name, lowest, highest); 0 to 1 shows as a switch.
const NUMBERS: [(&str, &str, &str, i64, i64); 18] = [
    ("Health", "", "Health", 1, 960),
    ("Mana", "", "Mana", 0, 100),
    ("item_arrow_4", "", "Arrows", 0, 40),
    ("SKILL_ARMOR", "", "Armour", 1, 5),
    ("SKILL_DIVINEPOWER_HEALING", "Divine powers", "Healing", 0, 3),
    ("SKILL_DIVINEPOWER_AURA", "Divine powers", "Aura", 0, 3),
    ("SKILL_DIVINEPOWER_SHOCKWAVE", "Divine powers", "Shockwave", 0, 3),
    ("SKILL_DIVINEPOWER_BOLTS", "Divine powers", "Bolts", 0, 3),
    ("SKILL_COMBO1", "Attacks", "Combo 1", 0, 1),
    ("SKILL_COMBO2", "Attacks", "Combo 2", 0, 1),
    ("SKILL_COMBO3", "Attacks", "Combo 3", 0, 1),
    ("SKILL_COMBO4", "Attacks", "Combo 4", 0, 1),
    ("SKILL_COMBO5", "Attacks", "Combo 5", 0, 1),
    ("SKILL_COMBO6", "Attacks", "Combo 6", 0, 1),
    ("SKILL_SPECIALATTACK1", "Attacks", "Special attack 1", 0, 1),
    ("SKILL_SPECIALATTACK2", "Attacks", "Special attack 2", 0, 1),
    ("SKILL_SPECIALATTACK3", "Attacks", "Special attack 3", 0, 1),
    ("SKILL_SPECIALATTACK4", "Attacks", "Special attack 4", 0, 1),
];

fn flip(d: &[u8]) -> Vec<u8> {
    d.iter().map(|b| b ^ MASK).collect()
}

fn crc16(d: &[u8]) -> u16 {
    d.iter().fold(0, |crc, &b| (0..8).fold(crc ^ u16::from(b), |c: u16, _| if c & 1 != 0 { (c >> 1) ^ 0xA001 } else { c >> 1 }))
}

/// One record of Knights of the Temple: where its name and its value are.
struct Record {
    name: Range<usize>,
    value: Range<usize>,
    inside: Vec<Record>,
}

impl Record {
    fn name<'a>(&self, d: &'a [u8]) -> &'a [u8] {
        &d[self.name.clone()]
    }
    fn find(&self, d: &[u8], name: &str) -> Option<&Record> {
        self.inside.iter().find(|r| r.name(d).eq_ignore_ascii_case(name.as_bytes()))
    }
}

/// The text at `p` with its length in front, and where the next field starts.
fn text_at(d: &[u8], p: usize) -> Option<(Range<usize>, usize)> {
    let len = u32::from_le_bytes(d.get(p..p + 4)?.try_into().ok()?) as usize;
    let end = (p + 4).checked_add(len)?;
    let next = p + 4 + len.checked_next_multiple_of(4)?;
    (next <= d.len()).then_some((p + 4..end, next))
}

fn record(d: &[u8], p: usize, depth: u8) -> Option<(Record, usize)> {
    if depth > 8 || d.get(p..p + 4)? != &TEMPLE[..4] {
        return None;
    }
    let (name, p) = text_at(d, p + 4)?;
    let (value, p) = text_at(d, p)?;
    let count = u16::from_le_bytes(d.get(p..p + 2)?.try_into().ok()?);
    let mut p = p + 2;
    let mut inside = vec![];
    for _ in 0..count {
        let (r, next) = record(d, p, depth + 1)?;
        inside.push(r);
        p = next;
    }
    Some((Record { name, value, inside }, p))
}

fn seal(plain: Vec<u8>) -> Vec<u8> {
    let mut out = flip(&plain);
    out.extend(u32::from(crc16(&plain)).to_le_bytes());
    out
}

/// A record's text: its length in front, and spaces up to the next multiple of four.
fn put_record(at: &Range<usize>, text: &str) -> (Range<usize>, Vec<u8>) {
    let mut out = (text.len() as u32).to_le_bytes().to_vec();
    out.extend(text.as_bytes());
    out.resize(4 + text.len().next_multiple_of(4), b' ');
    (at.start - 4..at.start + at.len().next_multiple_of(4), out)
}

fn body(d: &[u8]) -> Option<&[u8]> {
    (d.len() < LIMIT && d.ends_with(&[0, 0])).then(|| d.len().checked_sub(4).map(|n| &d[..n]))?
}

pub fn looks(d: &[u8]) -> bool {
    body(d).is_some_and(|b| [ENCLAVE, TEMPLE].iter().any(|start| b.get(..start.len()).is_some_and(|b| flip(b) == *start)))
}

fn temple(raw: &[u8], plain: Vec<u8>) -> Option<TreeDoc> {
    let (game, end) = record(&plain, 0, 0)?;
    if end != plain.len() {
        return None;
    }
    let start = game.find(&plain, "LEVEL_START");
    let mut s = Screen::default();
    if let Some(level) = game.find(&plain, "Level") {
        s.root.insert("Level".into(), String::from_utf8_lossy(&plain[level.value.clone()]).replace('_', " ").into());
    }
    let find = |from: &Record, name: &str| -> Option<(Range<usize>, Range<usize>)> {
        ["CHAR", "ITEMS", "SKILLS"].iter().find_map(|g| from.find(&plain, g)?.find(&plain, name)).map(|r| (r.name.clone(), r.value.clone()))
    };
    // The start of the level is kept too, for playing it again: it gets the same changes.
    let both = |name: &str| -> Option<Vec<Range<usize>>> {
        Some([Some(find(&game, name)?.1), start.and_then(|st| find(st, name)).map(|r| r.1)].into_iter().flatten().collect())
    };
    both("Health")?;
    let mut hand = vec![];
    for (slot, known) in SLOTS {
        let held = |from: &Record| known.iter().find_map(|(id, shown)| find(from, id).map(|r| (r.0, *shown)));
        let Some((at, shown)) = held(&game) else { continue };
        let places = [Some(at), start.and_then(held).map(|r| r.0)].into_iter().flatten().collect();
        s.root.insert(slot.into(), shown.into());
        s.spot(format!("/{slot}"), places, What::Choice(known.iter().map(|(id, shown)| ((*id).to_owned(), *shown)).collect()));
        if let Some(i) = IN_HAND.iter().position(|n| *n == slot) {
            hand.push(((i + 1).to_string(), IN_HAND[i]));
        }
    }
    if let Some(at) = both("WEAPONTYPE_EQUIPPED") {
        if let Some((_, shown)) = hand.iter().find(|(id, _)| id.as_bytes() == &plain[at[0].clone()]) {
            s.root.insert("In hand".into(), (*shown).into());
            // The start of the level may have fewer kinds of weapon.
            s.spot("/In hand".into(), at[..1].to_vec(), What::Choice(hand));
        }
    }
    for (id, section, shown, lo, hi) in NUMBERS {
        let Some(at) = both(id) else { continue };
        let Some(n) = number(&plain[at[0].clone()]) else { continue };
        let switch = (lo, hi) == (0, 1) && (lo..=hi).contains(&n);
        let v = if switch { json!(n == 1) } else { json!(n) };
        let what = if switch { What::Switch } else { What::Number(lo.min(n), hi.max(n)) };
        if section.is_empty() {
            s.root.insert(shown.into(), v);
            s.spot(format!("/{shown}"), at, what);
        } else {
            s.root.entry(section).or_insert_with(|| json!({}))[shown] = v;
            s.spot(format!("/{section}/{shown}"), at, what);
        }
    }
    Some(s.finish("Knights of the Temple save", raw, plain, put_record, seal))
}

/// `WEAPON_SWORD_BASTARD` as "Bastard sword", `ITEM_BOLT_NORMAL_240` as "Normal bolt (240)".
fn item_name(id: &str) -> String {
    let id = id.to_ascii_lowercase();
    let mut parts: Vec<&str> = id.split('_').collect();
    if parts.len() > 2 && matches!(parts[0], "weapon" | "item") {
        parts.remove(0);
    }
    let amount = parts.last().filter(|p| parts.len() > 1 && p.bytes().all(|b| b.is_ascii_digit())).copied();
    if amount.is_some() {
        parts.pop();
    }
    parts.rotate_left(1);
    let mut s = parts.join(" ");
    if let Some(first) = s.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    amount.map_or(s.clone(), |n| format!("{s} ({n})"))
}

fn title(id: &str) -> String {
    let id = id.to_ascii_lowercase();
    let mut c = id.chars();
    c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
}

fn enclave(raw: &[u8], plain: Vec<u8>) -> Option<TreeDoc> {
    let text = std::str::from_utf8(&plain).ok()?.to_owned();
    let mut s = Screen::default();
    let (mut missions, mut characters) = (vec![], vec![]);
    let mut path: Vec<String> = vec![];
    let mut last = String::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let t = line.trim();
        match t {
            // Real files go four deep.
            "{" if path.len() < 16 => path.push(std::mem::take(&mut last)),
            "{" => return None,
            "}" => {
                path.pop()?;
            }
            _ => {
                let Some(t) = t.strip_prefix('*') else { continue };
                let (name, value) = t.split_once(' ').unwrap_or((t, ""));
                last = name.to_ascii_uppercase();
                let value_at = start + line.find('*')? + 1 + name.len() + 1;
                let here: Vec<&str> = path.iter().map(String::as_str).collect();
                match here[..] {
                    ["GAMESTATE"] if last == "GOLD" => {
                        let n = number(value.as_bytes())?;
                        s.root.insert("Gold".into(), n.into());
                        s.spot("/Gold".into(), vec![value_at..value_at + value.len()], What::Number(0, 99_999.max(n)));
                    }
                    ["GAMESTATE"] if last == "CAMPAIGN" => {
                        s.root.insert("Campaign".into(), value.into());
                    }
                    // The state, the gold found and the gold there is to find.
                    ["GAMESTATE", "CAMPAIGN"] => {
                        let parts: Vec<&str> = value.split(',').collect();
                        let [state, found, all] = parts[..] else { continue };
                        let (Some(n), Some(most)) = (number(found.as_bytes()), number(all.as_bytes())) else { continue };
                        let from = value_at + state.len() + 1;
                        let code = last.split_once('_').map_or(last.as_str(), |(_, c)| c);
                        let name = code.strip_prefix('M').filter(|c| c.parse::<u8>().is_ok()).map_or_else(|| code.to_owned(), |c| format!("Mission {c}"));
                        s.spot(format!("/Missions/{}/Found", missions.len()), vec![from..from + found.len()], What::Number(0, most.max(n)));
                        missions.push(json!({"Mission": name, "Found": n, "Most": most}));
                    }
                    ["GAMESTATE", "CHARACTERS"] => characters.push((title(name), vec![])),
                    // Everyone has this one, and the shop doesn't sell it.
                    ["GAMESTATE", "CHARACTERS", _, "ITEMS"] if last != "ITEM_STAFF_SHIELD" => characters.last_mut()?.1.push(item_name(name)),
                    _ => {}
                }
            }
        }
    }
    if !path.is_empty() || !s.root.contains_key("Gold") {
        return None;
    }
    s.root.insert("Missions".into(), missions.into());
    // A number for a name is a character the game had no name for.
    let rows: Vec<Value> = characters.into_iter().filter(|(_, items)| !items.is_empty()).map(|(name, items)| json!({"Character": name, "Items": items.join(", ")})).collect();
    s.root.insert("Characters".into(), rows.into());
    Some(s.finish("Enclave save", raw, plain, put_text, seal))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let plain = body(d).filter(|_| looks(d)).map(flip).ok_or("not an Enclave or Knights of the Temple save")?;
    if plain.starts_with(ENCLAVE) { enclave(d, plain) } else { temple(d, plain) }.ok_or_else(|| "This save doesn't follow the usual layout".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(name: &str, value: &str, inside: &[Vec<u8>]) -> Vec<u8> {
        let mut out = TEMPLE[..4].to_vec();
        for t in [name, value] {
            out.extend((t.len() as u32).to_le_bytes());
            out.extend(t.as_bytes());
            out.resize(out.len() + t.len().next_multiple_of(4) - t.len(), b' ');
        }
        out.extend((inside.len() as u16).to_le_bytes());
        out.extend(inside.concat());
        out
    }

    fn part(health: &str) -> Vec<Vec<u8>> {
        vec![
            rec("ITEMS", "", &[rec("item_templar_sword_5", "1", &[]), rec("item_templar_axe", "1", &[]), rec("item_arrow_4", "9", &[]), rec("WEAPONTYPE_EQUIPPED", "1", &[])]),
            rec("SKILLS", "0", &[rec("SKILL_COMBO1", "0", &[]), rec("SKILL_DIVINEPOWER_AURA", "2", &[])]),
            rec("CHAR", "", &[rec("Health", health, &[]), rec("Mana", "40", &[])]),
        ]
    }

    fn temple_save() -> Vec<u8> {
        let mut all = part("96");
        all.push(rec("LEVEL_START", "", &part("120")));
        all.push(rec("Level", "12_Petra_A", &[]));
        seal(rec("MAIN_GAME", "", &all))
    }

    #[test]
    fn a_temple_save_is_read_and_written() {
        let d = temple_save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Level"], "12 Petra A");
        assert_eq!(doc.view["Sword"], "Sword 5");
        assert_eq!(doc.view["In hand"], "Sword");
        doc.set("/Health", json!(960)).unwrap();
        doc.set("/Arrows", json!(40)).unwrap();
        doc.set("/Sword", json!("Fire sword")).unwrap();
        doc.set("/In hand", json!("Axe")).unwrap();
        doc.set("/Attacks/Combo 1", json!(true)).unwrap();
        assert!(doc.set("/Health", json!(961)).is_err());
        assert!(doc.set("/Sword", json!("Axe")).is_err());
        assert!(doc.set("/In hand", json!("Mace")).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let plain = flip(&out[..out.len() - 4]);
        assert_eq!(out, seal(plain.clone()));
        assert_eq!(plain.windows(22).filter(|w| w == b"item_templar_swordfire").count(), 2);
    }

    const TEXT: &str = "*GAMESTATE \r\n{\r\n\t*CAMPAIGN Light\r\n\t{\r\n\t\t*L_SB1 3\r\n\t\t*L_M1 3,25,50\r\n\t\t*l_c2 3,1000,1000\r\n\t\t*l_m4 \r\n\t}\r\n\t*CHARACTERS \r\n\t{\r\n\t\t*PALADIN \r\n\t\t{\r\n\t\t\t*AVAILABLE 1\r\n\t\t\t*ITEMS \r\n\t\t\t{\r\n\t\t\t\t*ITEM_STAFF_SHIELD \r\n\t\t\t\t*WEAPON_SWORD_BASTARD \r\n\t\t\t\t*ITEM_BOLT_NORMAL_240 \r\n\t\t\t}\r\n\t\t\t*AVAILABLEITEMS \r\n\t\t\t{\r\n\t\t\t\t*WEAPON_AXE_WAR l_m1\r\n\t\t\t}\r\n\t\t}\r\n\t}\r\n\t*GOLD 455\r\n}\r\n";

    #[test]
    fn an_enclave_save_is_read_and_written() {
        let d = seal(TEXT.into());
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Missions"][0], json!({"Mission": "Mission 1", "Found": 25, "Most": 50}));
        assert_eq!(doc.view["Missions"][1]["Mission"], "C2");
        assert_eq!(doc.view["Characters"], json!([{"Character": "Paladin", "Items": "Bastard sword, Normal bolt (240)"}]));
        doc.set("/Gold", json!(12_000)).unwrap();
        doc.set("/Missions/0/Found", json!(50)).unwrap();
        assert!(doc.set("/Missions/0/Found", json!(51)).is_err());
        let want = TEXT.replace("GOLD 455", "GOLD 12000").replace("3,25,50", "3,50,50");
        assert_eq!(doc.to_bytes().unwrap(), seal(want.into_bytes()));
    }

    #[test]
    fn broken_files_are_refused() {
        for d in [temple_save(), seal(TEXT.into())] {
            for n in 0..d.len() {
                let mut cut = d[..n].to_vec();
                let _ = parse(&cut);
                cut.extend([0; 4]);
                let _ = parse(&cut);
            }
        }
        assert!(parse(&seal(b"*GAMESTATE \r\n}\r\n".to_vec())).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("temple_save", &temple_save(), 30);
    }
}
