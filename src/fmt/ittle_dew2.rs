//! Ittle Dew 2 saves (`file_1.id2` to `file_9.id2`): `id2`, the version and the name you gave the
//! file, then the game's own nested text. The hero is the block `player` at the first level; health
//! is counted in quarters of a heart, and an item you have not found yet is not in the file.

use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Ittle Dew 2 save";

const ITEMS: [(&str, &str); 9] = [
    ("Melee weapon", "melee"),
    ("Force Wand", "forcewand"),
    ("Dynamite", "dynamite"),
    ("Ice Ring", "icering"),
    ("Chain", "chain"),
    ("Tome", "tome"),
    ("Headband", "headband"),
    ("Amulet", "amulet"),
    ("Tracker", "tracker"),
];
const ITEM_BEST: i64 = 3;

/// The lines between `name {` and the brace that closes it, `depth` levels in.
fn block(d: &[u8], within: &Range<usize>, name: &str, depth: usize) -> Option<Range<usize>> {
    let pad = "  ".repeat(depth);
    let open = format!("\n{pad}{name} {{");
    let start = within.start + memchr::memmem::find(&d[within.clone()], open.as_bytes())? + open.len();
    let end = start + memchr::memmem::find(&d[start..within.end], format!("\n{pad}}}").as_bytes())?;
    Some(start..end)
}

fn value(d: &[u8], block: &Range<usize>, name: &str, depth: usize) -> Option<Range<usize>> {
    between(&d[..block.end], block.start, &format!("\n{}{name}: ", "  ".repeat(depth)), b';')
}

fn player(d: &[u8]) -> Option<(Range<usize>, Range<usize>)> {
    let player = block(d, &(0..d.len()), "player", 1)?;
    let vars = block(d, &player, "vars", 2)?;
    Some((player, vars))
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"id2\n") && !d.contains(&b'\r') && player(d).is_some_and(|(p, _)| value(d, &p, "maxHp", 2).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (player, vars) = player(d).filter(|_| looks(d)).ok_or(problem!(OtherFile, "This is not an Ittle Dew 2 save, or the game has not begun yet"))?;
    let number = |at: Option<Range<usize>>| at.and_then(|r| std::str::from_utf8(&d[r]).ok()?.parse::<i64>().ok());
    let mut t = TextValues::new(d);
    let name = d.split(|b| *b == b'\n').nth(2).unwrap_or_default();
    t.show(&["Save", "Name"], String::from_utf8_lossy(name).trim());
    for (shown, key) in [("Shards", "shards"), ("Lockpicks", "keys"), ("Raft pieces", "raft")] {
        t.show(&["Ittle", shown], number(value(d, &vars, key, 3)).unwrap_or_default());
    }
    let most = number(value(d, &player, "maxHp", 2)).unwrap_or_default();
    t.show(&["Ittle", "Maximum health"], most);
    t.whole(&["Ittle", "Health"], value(d, &player, "hp", 2), 1, most.max(1));
    for (shown, key) in ITEMS {
        match value(d, &vars, key, 3) {
            Some(at) => t.whole(&["Items", shown], Some(at), 0, ITEM_BEST),
            None => t.missing(&["Items", shown], vars.end, (format!("\n      {key}: "), ";".into()), 0, ITEM_BEST, 0),
        }
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &str = "id2\n2\nwest \n\n{\n  start {\n    level: FancyRuins;\n  }\n  levels {\n    Forest {\n      player {\n        seenrooms {\n          A: 1;\n        }\n      }\n    }\n  }\n  player {\n    dt_drops: 14;\n    maxHp: 24;\n    hp: 9;\n    vars {\n      shards: 7;\n      dynamite: 1;\n      keys: 1;\n    }\n    droptables {\n      DT_Tier1: 8;\n    }\n  }\n  settings {\n    hp: 3;\n  }\n}\n";

    #[test]
    fn health_and_items_change() {
        assert!(looks(SAVE.as_bytes()));
        let mut doc = parse(SAVE.as_bytes()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAVE.as_bytes());
        assert_eq!(doc.view.pointer("/Ittle/Lockpicks").unwrap(), 1);
        assert!(doc.set("/Ittle/Health", 25.into()).is_err());
        doc.set("/Ittle/Health", 24.into()).unwrap();
        doc.set("/Items/Dynamite", 3.into()).unwrap();
        doc.set("/Items/Chain", 2.into()).unwrap();
        doc.set("/Items/Tome", 1.into()).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        let want = SAVE.replace("hp: 9;", "hp: 24;").replace("dynamite: 1;", "dynamite: 3;").replace("keys: 1;", "keys: 1;\n      chain: 2;\n      tome: 1;");
        assert_eq!(out, want);
        assert_eq!(parse(out.as_bytes()).unwrap().view, doc.view);
        assert!(!looks(b"id2\n2\nIttle\n\n{\n  start {\n    level: FluffyFields;\n    door: ;\n  }\n}\n"));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE", SAVE.as_bytes(), 30);
    }
}
