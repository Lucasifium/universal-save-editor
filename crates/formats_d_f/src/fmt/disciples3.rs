//! Disciples III: Renaissance and Resurrection (`Save\Maps\<map>.dat`): the map in play, as
//! readable `name value;` text with a few packed fields in between, each written as `@ `, its
//! length and its bytes.

use super::text_spots::{number, put_text, Screen, What};
use crate::tree::TreeDoc;
use serde_json::{json, Map, Value};
use std::ops::Range;

/// `playside_res_num` counts these from 0. The game's own totals name the kinds of mana.
const RESOURCES: [(&str, &str); 6] = [("0", "Gold"), ("1", "Stone"), ("3", "Empire mana"), ("4", "Legions mana"), ("5", "Elves mana"), ("7", "Undead mana")];
const MOST: i64 = i32::MAX as i64;

/// (name in the file, name on the screen, lowest, highest)
const STATS: [(&str, &str, i64, i64); 8] = [
    ("hp", "HP", 1, MOST),
    ("str", "Strength", 0, 200),
    ("int", "Intelligence", 0, 200),
    ("dex", "Dexterity", 0, 200),
    ("agi", "Agility", 0, 200),
    ("vit", "Vitality", 0, 200),
    ("def", "Defence", 0, 100),
    ("ini", "Initiative", 0, 100),
];

/// The file with the packed fields blanked out, so that only the text is searched.
fn readable(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    let mut p = 0;
    while let Some(i) = memchr::memmem::find(&d[p..], b" @ ").map(|n| p + n + 3) {
        let len = d.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
        p = i;
        if let Some(end) = len.and_then(|n| (i + 4).checked_add(n)).filter(|e| *e <= d.len()) {
            out[i..end].fill(b' ');
            p = end;
        }
    }
    out
}

fn find(d: &[u8], what: &str, r: Range<usize>) -> Option<usize> {
    memchr::memmem::find(d.get(r.clone())?, what.as_bytes()).map(|n| r.start + n)
}

/// The number after `key` in `r`, up to the next `;`.
fn value(d: &[u8], key: &str, r: Range<usize>) -> Option<(Range<usize>, i64)> {
    let start = find(d, key, r.clone())? + key.len();
    let len = d[start..r.end].iter().take(12).position(|b| *b == b';')?;
    Some((start..start + len, number(&d[start..start + len])?))
}

/// The quoted text right after `key` in `r`, and where it ends.
fn quoted(d: &[u8], key: &str, r: Range<usize>) -> Option<(String, usize)> {
    let start = find(d, key, r.clone())? + key.len();
    let len = d[start..r.end].iter().take(100).position(|b| *b == b'"')?;
    Some((std::str::from_utf8(&d[start..start + len]).ok()?.to_owned(), start + len))
}

/// `story_salaar` as "Salaar", `empire_leader-warrior` as "Leader warrior".
fn unit_name(id: &str) -> String {
    sentence(id.split_once('_').map_or(id, |(_, n)| n))
}

/// `rune_summon_verdant` as "Rune summon verdant".
fn sentence(id: &str) -> String {
    let s = id.replace(['_', '-'], " ");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().to_string() + c.as_str()).unwrap_or_default()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() < 64 << 20
        && [&b"hotseatmode "[..], b"scene_name ", b"playsideinmission ", b"unit_data {"].iter().all(|w| memchr::memmem::find(d, w).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Disciples III save").into());
    }
    let text = readable(d);
    let all: Vec<usize> = memchr::memmem::find_iter(&text, b"playsideinmission ").chain([text.len()]).collect();
    let sides = all.windows(2).map(|w| w[0]..w[1]);
    // The side a person plays.
    let mine = sides.into_iter().find(|r| value(&text, "playside_player_type ", r.clone()).is_some_and(|v| v.1 == 1)).ok_or(problem!(Missing, "no side is played by a person"))?;
    let from = mine.start + "playsideinmission ".len();
    let side: String = text[from..mine.end].iter().take_while(|b| b.is_ascii_alphanumeric()).take(30).map(|b| char::from(*b)).collect();

    let mut s = Screen::default();
    s.root.insert("Side".into(), side.clone().into());
    if let Some((_, turn)) = value(&text, "\nturn ", 0..text.len()) {
        s.root.insert("Turn".into(), turn.into());
    }
    let mut resources = Map::new();
    for (id, name) in RESOURCES {
        if let Some((at, n)) = value(&text, &format!("playside_res_num {id} "), mine.clone()) {
            resources.insert(name.into(), n.into());
            s.spot(format!("/Resources/{name}"), vec![at], What::Number(0, MOST.max(n)));
        }
    }
    s.root.insert("Resources".into(), Value::Object(resources));

    let (mut units, mut items) = (vec![], vec![]);
    let starts: Vec<usize> = memchr::memmem::find_iter(&text, b"profile \"").chain([text.len()]).collect();
    for w in starts.windows(2) {
        let r = w[0]..w[1].min(w[0] + 20_000);
        let Some((id, end)) = quoted(&text, "profile \"", r.clone()) else { continue };
        let Some((owner, _)) = quoted(&text, "\",\"", end..r.end) else { continue };
        let Some(end) = find(&text, "unit_hexmap_flag ", r.clone()).filter(|_| owner.eq_ignore_ascii_case(&side)) else { continue };
        let r = r.start..end;
        let name = unit_name(&id);
        let mut row = Map::from_iter([("Unit".to_owned(), Value::from(name.clone()))]);
        if let Some((_, level)) = value(&text, " level ", r.clone()) {
            row.insert("Level".into(), level.into());
        }
        for (key, shown, lo, hi) in STATS {
            if let Some((at, n)) = value(&text, &format!(" {key} "), r.clone()) {
                row.insert(shown.into(), n.into());
                s.spot(format!("/Units/{}/{shown}", units.len()), vec![at], What::Number(lo.min(n), hi.max(n)));
            }
        }
        // Only a leader has a skill grid to spend these on.
        if find(&text, " leader;", r.clone()).is_some() {
            if let Some((at, n)) = value(&text, "skillgrid_freepoint ", r.clone()) {
                row.insert("Skill points".into(), n.into());
                s.spot(format!("/Units/{}/Skill points", units.len()), vec![at], What::Number(0, MOST.max(n)));
            }
        }
        units.push(Value::Object(row));
        for at in memchr::memmem::find_iter(&text[r.clone()], b"item \"").map(|n| r.start + n) {
            let Some((item, end)) = quoted(&text, "item \"", at..r.end) else { continue };
            // The count, then 1 for an item that is worn.
            let from = end + 2;
            let Some(tail) = text.get(from..r.end.min(from + 20)) else { continue };
            let Some(comma) = tail.iter().position(|b| *b == b',') else { continue };
            let Some(n) = number(&tail[..comma]).filter(|_| tail[comma..].starts_with(b",0;")) else { continue };
            s.spot(format!("/Items/{}/Count", items.len()), vec![from..from + comma], What::Number(1.min(n), MOST.max(n)));
            items.push(json!({"Item": sentence(&item), "Unit": name, "Count": n}));
        }
    }
    s.root.insert("Units".into(), units.into());
    s.root.insert("Items".into(), items.into());
    Ok(s.finish("Disciples III save", d, d.to_vec(), put_text, |d| d))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Vec<u8> {
        let mut d = b"hexmappaintset 8 @ \x08\0\0\0turn 9;\nscene_name \"Resources\\a.scene\";\r\nhotseatmode 0;\r\nturn 4;\r\n".to_vec();
        for (id, side, more) in [
            ("story_salaar", "Undead", "item \"story_salaar_set1_weapon\",1,1;item \"rune_summon_verdant\",24,0;item \"gems_topaz\",2,0;"),
            ("undead_fighter", "undead", ""),
            ("empire_archer", "Empire", "item \"ring_ice_1\",3,0;"),
        ] {
            d.extend(format!("unit_data {{\r\nprofile \"{id}\",\"{side}\",61,5.235988,12,0;unit_id \"u\";name \"").bytes());
            d.extend(b"\xD1\xE0\xEB\";");
            d.extend(more.bytes());
            let leader = if more.is_empty() { "" } else { " leader;" };
            d.extend(format!(" hp 320;  str 11;  int 10;  dex 5;  agi 5;  vit 2;  freeskillpoints 3;  ap 3;  level 7;  ini 20;  def 11; resist_long 7 5{leader}stackpos 0,4;skillgrid_freepoint 3;levelonstart 1; unit_hexmap_flag 0; }}\r\n").bytes());
        }
        for (side, person) in [("Empire", 0), ("Undead", 1)] {
            d.extend(format!("playsideinmission {side}\r\ngame_turns 0\r\n playside_res_num 0 100; \r\n playside_res_num 1 50; \r\n playside_res_num 7 150; \r\n playside_player_type {person}; \r\n").bytes());
        }
        d
    }

    #[test]
    fn the_players_side_is_read_and_written() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Side"], "Undead");
        assert_eq!(doc.view["Turn"], 4);
        assert_eq!(doc.view["Units"].as_array().unwrap().len(), 2);
        assert_eq!(doc.view["Units"][1].get("Skill points"), None);
        assert_eq!(doc.view["Items"][0], json!({"Item": "Rune summon verdant", "Unit": "Salaar", "Count": 24}));
        doc.set("/Resources/Gold", json!(12_345)).unwrap();
        doc.set("/Units/0/Strength", json!(99)).unwrap();
        doc.set("/Items/1/Count", json!(50)).unwrap();
        assert!(doc.set("/Items/1/Count", json!(5_000_000_000i64)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len() + 3);
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let text = String::from_utf8_lossy(&out).into_owned();
        assert!(text.contains("Undead\r\ngame_turns 0\r\n playside_res_num 0 12345;"));
        assert!(text.contains("Empire\r\ngame_turns 0\r\n playside_res_num 0 100;"));
        assert_eq!(text.matches(" str 11;").count(), 2);
    }

    #[test]
    fn cut_files_never_panic() {
        let d = save();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
        let mut long = d.clone();
        long[19..23].fill(0xFF);
        assert!(parse(&long).is_ok());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
