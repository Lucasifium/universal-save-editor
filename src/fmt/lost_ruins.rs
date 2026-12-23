//! Lost Ruins, `0.sav`: the picture for the list of saves and the game as XML, each with its
//! size in front. What the player carries is in `PlayerInventory`, one `Item` for each kind.

use super::spans::u32_at;
use super::text_values::{between, quoted, TextValues};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Lost Ruins save";

const MOST: i64 = i32::MAX as i64;

/// Where the text is.
fn text(d: &[u8]) -> Option<Range<usize>> {
    let from = (u32_at(d, 0)? as usize).checked_add(8)?;
    let size = u32_at(d, from - 4)? as usize;
    (from.checked_add(size)? == d.len()).then_some(from..d.len())
}

pub fn looks(d: &[u8]) -> bool {
    d.get(4..7) == Some(b"\xFF\xD8\xFF") && text(d).is_some_and(|t| d[t].starts_with(b"<SaveData gameId=\""))
}

fn put(file: &[u8], new: &[u8]) -> Vec<u8> {
    let from = text(file).map_or(4, |t| t.start);
    [&file[..from - 4], &(new.len() as u32).to_le_bytes(), new].concat()
}

/// Letters, keys and quest items: the story hands them out.
fn story(id: &str) -> bool {
    let id = id.trim_end_matches(|c: char| c.is_ascii_digit());
    ["Log", "Key", "Quest"].iter().any(|end| id.ends_with(end))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "The player was not found in this save";
    let x = &d[text(d).ok_or(bad)?];
    let tag = |from: usize, name: &str| {
        let t = between(x, from, &format!("<{name} "), b'>')?;
        Some(t.start - 1..t.end)
    };
    let player = tag(0, "Player").ok_or(bad)?;
    let bag = tag(player.end, "PlayerInventory").ok_or(bad)?;
    let mut t = TextValues::new(x);
    t.whole(&["Player", "Gold"], quoted(x, &bag, "goldAmount"), 0, MOST);
    if let Some(health) = tag(player.end, "PlayerHealth") {
        t.whole(&["Player", "Health"], quoted(x, &health, "currentHp"), 1, MOST);
        t.whole(&["Player", "Mana"], quoted(x, &health, "currentMp"), 0, MOST);
    }
    let items = memchr::memmem::find(&x[bag.end..], b"</Items>").map_or(bag.end, |p| p + bag.end);
    let mut at = bag.end;
    while let Some(item) = tag(at, "Item").filter(|i| i.end < items) {
        at = item.end;
        let Some(id) = quoted(x, &item, "itemId").and_then(|w| std::str::from_utf8(&x[w]).ok()) else { continue };
        if !story(id) {
            t.whole(&["Items", &spoken(id)], quoted(x, &item, "quantity"), 1, MOST);
        }
    }
    t.inside(d, put);
    Ok(t.finish(KIND).with_note(crate::i18n::tx("Close the game first.")))
}

/// `WandOfFire` is "Wand of fire", `MpPotion` is "MP potion".
fn spoken(id: &str) -> String {
    let mut out = String::new();
    for c in id.chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    for (from, to) in [("Mp ", "MP "), ("Hp ", "HP ")] {
        if let Some(rest) = out.strip_prefix(from) {
            return format!("{to}{rest}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let x = r#"<SaveData gameId="1" difficulty="Hard">
  <SaveLoad stage="Start"><SceneEventStage index="0" /></SaveLoad>
  <Player playTime="63.05" position="1,2,0">
    <PlayerHealth index="0" currentHp="30" currentMp="20">
      <StatusEffects />
    </PlayerHealth>
    <PlayerInventory index="0" goldAmount="114">
      <Items>
        <Item itemId="MpPotion" quantity="16" slotOrder="2" equippedSlot="None" />
        <Item itemId="IntroRollLog2" quantity="1" slotOrder="3" equippedSlot="None" />
        <Item itemId="WandOfFire" quantity="9" slotOrder="4" equippedSlot="None" />
      </Items>
      <KnownItems><Item itemId="Bow" quantity="1" /></KnownItems>
    </PlayerInventory>
  </Player>
</SaveData>"#;
        let picture = b"\xFF\xD8\xFF\xE0picture";
        [&(picture.len() as u32).to_le_bytes()[..], picture, &(x.len() as u32).to_le_bytes(), x.as_bytes()].concat()
    }

    #[test]
    fn gold_and_items_change_with_the_size() {
        let d = save();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(*t.view, json!({"Player": {"Gold": 114, "Health": 30, "Mana": 20}, "Items": {"MP potion": 16, "Wand of fire": 9}}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Player/Gold", json!(99_999)).unwrap();
        t.set("/Items/Wand of fire", json!(10)).unwrap();
        assert!(t.set("/Items/MP potion", json!(0)).is_err());
        let new = t.to_bytes().unwrap();
        assert_eq!(new.len(), d.len() + 3);
        assert!(looks(&new));
        assert_eq!(*parse(&new).unwrap().view, *t.view);
        assert!(!looks(&d[..d.len() - 1]));
    }
}
