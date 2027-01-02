//! Bombshell saves (`<name>_Profile.profile`): Unreal Engine 3 properties behind eight bytes.
//! Shelly herself is one text property, `PlayerData`, with JSON in it. Two more like it are the
//! starts of the level and of New Game+, which stay as they are.

use super::text_values::{between, TextValues};
use super::uprops::u32_at;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Bombshell save";
const START: &[u8] = b"\x01\0\0\0\xFF\xFF\xFF\xFF\x0C\0\0\0DukeEpisode\0";
const TAG: &[u8] = b"\x0B\0\0\0PlayerData\0\x0C\0\0\0StrProperty\0";
const MOST_DOLLARS: i64 = i32::MAX as i64;
const MOST_POINTS: i64 = i32::MAX as i64;
const MOST_ITEMS: i64 = i32::MAX as i64;
const MOST_SLOTS: usize = 40;

const ITEMS: [(&str, &str); 4] = [
    ("HealthPack", tx("Health packs")),
    ("AccelerationBoots", tx("Acceleration boots")),
    ("HoloBombshell", tx("Holo Bombshells")),
    ("PowerEnhancer", tx("Power enhancers")),
];

/// Where the text of `PlayerData` stands. In front of it are the size of the value, a zero and the
/// length of the text with the zero that ends it.
fn player(d: &[u8]) -> Option<Range<usize>> {
    if !d.starts_with(START) {
        return None;
    }
    let sizes = super::find_bytes(d, TAG)? + TAG.len();
    let length = u32_at(d, sizes + 8)?;
    let at = sizes + 12;
    let end = at.checked_add(length)?.checked_sub(1)?;
    let whole = u32_at(d, sizes) == Some(length + 4) && u32_at(d, sizes + 4) == Some(0) && d.get(end) == Some(&0);
    (whole && end > at && d[at] == b'{' && d[end - 1] == b'}').then_some(at..end)
}

fn put(file: &[u8], text: &[u8]) -> Vec<u8> {
    let Some(at) = player(file) else { return vec![] };
    let length = text.len() as u32 + 1;
    [&file[..at.start - 12], &(length + 4).to_le_bytes(), &[0; 4], &length.to_le_bytes(), text, &file[at.end..]].concat()
}

pub fn looks(d: &[u8]) -> bool {
    player(d).is_some()
}

fn number(d: &[u8], within: &Range<usize>, name: &str) -> Option<Range<usize>> {
    let start = within.start + super::find_bytes(&d[within.clone()], format!("\"{name}\":").as_bytes())? + name.len() + 3;
    let len = d[start..within.end].iter().take_while(|b| b.is_ascii_digit()).count();
    (len > 0).then_some(start..start + len)
}

fn shown(t: &mut TextValues, d: &[u8], label: &str, at: Option<Range<usize>>) {
    if let Some(n) = at.and_then(|at| std::str::from_utf8(&d[at]).ok()?.parse::<i64>().ok()) {
        t.show(&["Shelly", label], n);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let text = &d[player(d).ok_or(problem!(OtherFile, "This is not a Bombshell save"))?];
    let all = 0..text.len();
    let mut t = TextValues::new(text);
    t.inside(d, put);
    for (label, name) in [("Level", "PlayerLevel"), ("Experience", "Experience"), ("Health", "Health")] {
        shown(&mut t, text, label, number(text, &all, name));
    }
    t.whole(&["Shelly", "Money"], number(text, &all, "Dollars"), 0, MOST_DOLLARS);
    t.whole(&["Shelly", "Upgrade points"], number(text, &all, "UpgradePoints"), 0, MOST_POINTS);
    t.whole(&["Items", tx("Pipe bombs")], number(text, &all, "NumPipeBombs"), 0, MOST_ITEMS);
    for slot in 0..MOST_SLOTS {
        let Some(item) = between(text, 0, &format!("\"Item_{slot}\":{{"), b'}') else { break };
        let Some(id) = between(text, item.start, "\"ObjectArchetype\":\"", b'"').filter(|at| at.end <= item.end) else { continue };
        let id = String::from_utf8_lossy(&text[id]);
        // An item that isn't in the list may be part of a quest.
        if let Some((_, label)) = ITEMS.iter().find(|i| id.contains(i.0)) {
            t.whole(&["Items", label], number(text, &item, "NumItems"), 1, MOST_ITEMS);
        }
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Vec<u8> {
        let json = "{\"PlayerTemplate\":\"PawnArchetypes.Duke.Bombshell\",\"Health\":325,\"NumPipeBombs\":1,\"PlayerLevel\":14,\"Dollars\":2820,\"UpgradePoints\":0,\"Item_0\":{\"Name\":\"A\",\"ObjectArchetype\":\"DukeGame.Default__InvItem_HealthPack_L\",\"NumItems\":71},\"Item_1\":{\"ObjectArchetype\":\"Quest.Key\",\"NumItems\":1}}";
        let text = |tag: &[u8]| {
            let n = json.len() as u32 + 1;
            [tag, &(n + 4).to_le_bytes(), &[0; 4], &n.to_le_bytes(), json.as_bytes(), b"\0"].concat()
        };
        [START.to_vec(), vec![1, 2, 3], text(TAG), text(b"\x0F\0\0\0LevelStartData\0\x0C\0\0\0StrProperty\0"), b"\x05\0\0\0None\0".to_vec()].concat()
    }

    #[test]
    fn money_grows_and_the_lengths_follow() {
        let d = save();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Items"].as_object().unwrap().len(), 2);
        t.set("/Shelly/Money", 46_704.into()).unwrap();
        t.set("/Items/Health packs", 9.into()).unwrap();
        assert!(t.set("/Items/Health packs", 5_000_000_000i64.into()).is_err());
        let out = t.to_bytes().unwrap();
        assert!(looks(&out));
        let t = parse(&out).unwrap();
        assert_eq!((&t.view["Shelly"]["Money"], &t.view["Items"]["Health packs"]), (&46_704.into(), &9.into()));
        assert!(out.ends_with(&d[d.len() - 200..]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
