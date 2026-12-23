//! Screen for Hogwarts Legacy (database).

use super::*;

/// Hogwarts Legacy's game database (unpacked from the save).
pub fn is_hogwarts_db(root: &Value) -> bool {
    root.get("MiscDataDynamic").is_some() && root.get("InventoryDynamic").is_some() && root.get("PerkDynamic").is_some()
}

/// The four houses, as the database stores them.
const HL_HOUSES: [&str; 4] = ["Gryffindor", "Hufflepuff", "Ravenclaw", "Slytherin"];

/// Index of the first row of `table` whose columns equal the given values.
fn row_where(root: &Value, table: &str, cols: &[(&str, &str)]) -> Option<usize> {
    root.get(table)?.as_array()?.iter().position(|r| cols.iter().all(|(k, v)| r.get(*k).and_then(Value::as_str) == Some(*v)))
}

pub fn hogwarts_db(ui: &mut Ui, cx: &mut GameCtx) {
    let misc = |cx: &GameCtx, owner: &str, name: &str| row_where(cx.root, "MiscDataDynamic", &[("DataOwner", owner), ("DataName", name)]).map(|i| format!("/MiscDataDynamic/{i}/DataValue"));
    let text = |cx: &GameCtx, owner: &str, name: &str| misc(cx, owner, name).and_then(|p| cx.text(&p)).unwrap_or_default();
    let house = text(cx, "Player", "HouseID");
    let accent = match house.as_str() {
        "Gryffindor" => Color32::from_rgb(170, 40, 40),
        "Slytherin" => Color32::from_rgb(40, 120, 70),
        "Ravenclaw" => Color32::from_rgb(50, 80, 170),
        "Hufflepuff" => Color32::from_rgb(210, 170, 40),
        _ => Color32::from_rgb(120, 90, 160),
    };
    let name = format!("{} {}", text(cx, "Player", "PlayerFirstName"), text(cx, "Player", "PlayerLastName")).trim().to_string();
    let year = text(cx, "Player", "Year");
    let sub = [house.clone(), if year.is_empty() { String::new() } else { trf("Year {0}", &[&year]) }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  \u{00B7}  ");
    let gold = row_where(cx.root, "InventoryDynamic", &[("CharacterID", "Player0"), ("HolderID", "ResourceInventory"), ("ItemID", "Knuts")]).map(|i| format!("/InventoryDynamic/{i}/Count"));
    hero(ui, accent, if name.is_empty() { "Hogwarts Legacy" } else { &name }, &sub, |ui| {
        if let Some(g) = &gold {
            cx.tile(ui, "Gold", g, accent);
        }
        if let Some(x) = misc(cx, "ExperienceManager", "ExperiencePoints") {
            cx.tile(ui, "Experience", &x, accent);
        }
        if let Some(t) = misc(cx, "Player0", "PerkPoints") {
            cx.tile(ui, "Talent points", &t, accent);
        }
    });
    let first = misc(cx, "Player", "PlayerFirstName");
    let last = misc(cx, "Player", "PlayerLastName");
    let house_p = misc(cx, "Player", "HouseID");
    if first.is_some() || last.is_some() || house_p.is_some() {
        panel(ui, "Character", |ui| {
            let rows: Vec<(String, String)> = [(tr("First name"), first), (tr("Last name"), last)].into_iter().filter_map(|(l, p)| Some((l.to_string(), p?))).collect();
            value_rows(ui, cx, "hl_db_name", &rows);
            if let Some(h) = &house_p {
                let levels: Vec<(&str, Value)> = HL_HOUSES.iter().map(|n| (*n, Value::from(*n))).collect();
                cx.difficulty(ui, "House", h, &levels);
            }
            ui.weak(tr("The name and house the game uses. The game's save list shows a separate copy of them."));
        });
    }
    // Everything the player holds in their resource bag (ingredients, Moonstone…), and gear storage.
    let rows: Vec<(String, String)> = cx
        .get("/InventoryDynamic")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .enumerate()
                .filter(|(_, r)| r.get("CharacterID").and_then(Value::as_str) == Some("Player0") && r.get("HolderID").and_then(Value::as_str) == Some("ResourceInventory") && r.get("ItemID").and_then(Value::as_str) != Some("Knuts"))
                .map(|(i, r)| (words(r.get("ItemID").and_then(Value::as_str).unwrap_or("").trim_end_matches("_Byproduct")), format!("/InventoryDynamic/{i}/Count")))
                .collect()
        })
        .unwrap_or_default();
    panel(ui, "Resources", |ui| {
        if rows.is_empty() {
            ui.weak(tr("No resources in the bag."));
        }
        value_rows(ui, cx, "hl_res", &rows);
        ui.weak(tr("How many of each ingredient and material you carry. The game caps most stacks at its own limits."));
    });
    let perks: Vec<(String, String)> = cx
        .get("/PerkDynamic")
        .and_then(Value::as_array)
        .map(|a| a.iter().enumerate().map(|(i, r)| (words(r.get("PerkID").and_then(Value::as_str).unwrap_or("").trim_start_matches("Talent_")), format!("/PerkDynamic/{i}/Level"))).collect())
        .unwrap_or_default();
    if !perks.is_empty() {
        panel(ui, "Talents", |ui| {
            value_rows(ui, cx, "hl_perks", &perks);
            ui.weak(tr("Talents you've unlocked and their level. Give yourself talent points above to unlock more in the game."));
        });
    }
    ui.weak(tr("Experience decides your level when the game loads. The whole database (quests, collections, gear) is in the Values tab."));
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    /// A made-up Hogwarts Legacy database with the tables and rows the screen reads (no public
    /// save's database can be unpacked without the game's own Oodle library). The name and house
    /// the Character panel edits are written to the database and read back.
    #[test]
    fn hogwarts_database_name_and_house_are_saved() {
        let dir = std::env::temp_dir().join(format!("hl_db_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        {
            let c = rusqlite::Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE MiscDataDynamic (DataOwner TEXT, DataName TEXT, DataValue TEXT, PRIMARY KEY (DataOwner, DataName));
                 CREATE TABLE InventoryDynamic (CharacterID TEXT, HolderID TEXT, ItemID TEXT, Count INTEGER, PRIMARY KEY (CharacterID, HolderID, ItemID));
                 CREATE TABLE PerkDynamic (PerkID TEXT PRIMARY KEY, Level INTEGER);
                 INSERT INTO MiscDataDynamic VALUES ('Player', 'PlayerFirstName', 'Ada'), ('Player', 'PlayerLastName', 'Moss'), ('Player', 'HouseID', 'Hufflepuff'), ('Player', 'Year', '5');
                 INSERT INTO InventoryDynamic VALUES ('Player0', 'ResourceInventory', 'Knuts', 100);
                 INSERT INTO PerkDynamic VALUES ('Talent_Example', 1);",
            )
            .unwrap();
        }
        let raw = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let mut doc = crate::fmt::sqlite::parse(&raw).unwrap();
        assert!(super::is_hogwarts_db(&doc.view));
        let row = |doc: &crate::tree::TreeDoc, name: &str| super::row_where(&doc.view, "MiscDataDynamic", &[("DataOwner", "Player"), ("DataName", name)]).map(|i| format!("/MiscDataDynamic/{i}/DataValue")).unwrap();
        for (name, v) in [("PlayerFirstName", "Player"), ("PlayerLastName", "One"), ("HouseID", "Ravenclaw")] {
            let p = row(&doc, name);
            doc.set(&p, json!(v)).unwrap().expect("editable");
        }
        let back = crate::fmt::sqlite::parse(&doc.to_bytes().unwrap()).unwrap();
        for (name, v) in [("PlayerFirstName", "Player"), ("PlayerLastName", "One"), ("HouseID", "Ravenclaw"), ("Year", "5")] {
            assert_eq!(back.view.pointer(&row(&back, name)), Some(&json!(v)), "{name}");
        }
    }
}
