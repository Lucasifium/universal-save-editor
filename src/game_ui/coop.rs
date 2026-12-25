//! Co-op horror games that keep their saves in Easy Save 3 files: Phasmophobia
//! (`SaveFile.txt`), Lethal Company (`LCSaveFile1…`, `LCGeneralSaveData`) and R.E.P.O.
//! (`<save>.es3`). Every value sits in an ES3 `{"__type", "value"}` pair.

use crate::i18n::{tr, trf};
use super::screens2::{filter_box, value_rows};
use super::{fact, hero, panel, tabs, words, GameCtx};
use crate::json_view::pointer_escape;
use eframe::egui::{Color32, Ui};
use serde_json::Value;

/// The pointer of an ES3 entry's value.
fn val(key: &str) -> String {
    format!("/{}/value", pointer_escape(key))
}

/// (label, pointer) rows for the top-level ES3 entries `pick` gives a label to.
fn entries(cx: &GameCtx, pick: impl Fn(&str, &Value) -> Option<String>) -> Vec<(String, String)> {
    let Some(Value::Object(m)) = cx.get("") else { return vec![] };
    m.iter().filter_map(|(k, e)| pick(k, e.get("value")?).map(|label| (label, val(k)))).collect()
}

fn filtered(rows: Vec<(String, String)>, q: &str) -> Vec<(String, String)> {
    rows.into_iter().filter(|(l, _)| q.is_empty() || l.to_lowercase().contains(q)).collect()
}

// ------------------------------------------------------------------ Phasmophobia

pub fn is_phasmophobia(root: &Value) -> bool {
    root.pointer("/PlayersMoney/value").is_some() && (root.pointer("/NewLevel/value").is_some() || root.pointer("/Experience/value").is_some() || root.pointer("/myTotalExp/value").is_some())
}

/// An item's key in words, its abbreviations in capitals: `EMFReader` is "EMF reader".
fn gear_name(key: &str) -> String {
    let short = ["DSLR", "EMF", "EVP", "IR", "UV"].iter().find(|a| key.get(..a.len()).is_some_and(|k| k.eq_ignore_ascii_case(a)) && key[a.len()..].starts_with(|c: char| c.is_ascii_uppercase()));
    match short {
        Some(a) => format!("{a} {}", words(&key[a.len()..]).to_lowercase()),
        None => words(key),
    }
}

pub fn phasmophobia(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(120, 190, 150);
    let mut sub = vec!["Phasmophobia".to_string()];
    if let Some(n) = cx.int(&val("ghostsIdentifiedAmount")) {
        sub.push(crate::i18n::trf("{0} ghosts identified", &[&n]));
    }
    hero(ui, accent, "Ghost hunter", &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Money ($)", &val("PlayersMoney"), accent);
        cx.tile(ui, "Level", &val("NewLevel"), accent);
        cx.tile(ui, "Prestige", &val("Prestige"), accent);
        cx.tile(ui, "Experience", &val("Experience"), accent);
    });
    // The lobby badge follows the prestige number.
    if let (Some(p), Some(i)) = (cx.int(&val("Prestige")), cx.int(&val("PrestigeIndex"))) {
        if p != i && cx.modified(&val("Prestige")) {
            cx.set(&val("PrestigeIndex"), Value::from(p));
        }
    }
    let names = ["Equipment", "Tiers", "Unlocks", "Statistics"];
    let t = super::pages(ui, "phasmo_tabs", &names.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    panel(ui, names[t], |ui| {
        let rows = entries(cx, |k, v| match t {
            0 => (v.is_number() && !k.starts_with("committed")).then(|| k.strip_suffix("Inventory").map(gear_name)).flatten(),
            1 => v.is_number().then(|| k.strip_suffix("Tier").map(gear_name)).flatten(),
            2 => v.is_boolean().then(|| k.strip_suffix("UnlockOwned").map(gear_name)).flatten(),
            _ => {
                let above = ["PlayersMoney", "NewLevel", "Prestige", "PrestigeIndex", "Experience"].contains(&k);
                let other = k.ends_with("Inventory") || k.ends_with("Tier") || k.ends_with("Seed") || k.starts_with("daily") || k.starts_with("weekly");
                (v.is_number() && !other && !above).then(|| words(k))
            }
        });
        // A handful of rows needs no filter.
        let q = if rows.len() > 8 { filter_box(ui, "phasmo_filter", tr("Type to filter…")) } else { String::new() };
        let rows = filtered(rows, &q);
        ui.add_space(4.0);
        match t {
            0 => {
                value_rows(ui, cx, "phasmo_eq", &rows);
                ui.weak(tr("How many of each item you own. The shop sells them one at a time; the save itself takes any number."));
            }
            1 => {
                value_rows(ui, cx, "phasmo_tier", &rows);
                ui.weak(tr("The tier of each item in your loadout: 0, 1 or 2 for tiers I, II and III. A tier also has to be unlocked (next tab)."));
            }
            2 if rows.is_empty() && q.is_empty() => {
                ui.weak(tr("No unlock flags in this save."));
            }
            2 => {
                ui.horizontal_wrapped(|ui| {
                    for (label, p) in &rows {
                        cx.chip(ui, label, p, accent);
                    }
                });
            }
            _ => {
                value_rows(ui, cx, "phasmo_stats", &rows);
                ui.weak(tr("Counters from the journal's statistics pages and the other numbers the save keeps."));
            }
        }
    });
    ui.weak(tr("Close the game before saving here, and turn Steam Cloud off for one start, or the game may bring the old save back."));
}

// ------------------------------------------------------------------ Lethal Company

pub fn is_lethal_company(root: &Value) -> bool {
    let has = |k: &str| root.pointer(&val(k)).is_some();
    (has("GroupCredits") && has("ProfitQuota")) || (has("PlayerXPNum") && has("PlayerLevel"))
}

pub fn lethal_company(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(230, 110, 40);
    if cx.get(&val("GroupCredits")).is_none() {
        // LCGeneralSaveData: the player's own rank, shared by every save file.
        hero(ui, accent, "Employee record", "Lethal Company  \u{00B7}  LCGeneralSaveData", |ui| {
            cx.tile(ui, "Experience", &val("PlayerXPNum"), accent);
            cx.tile(ui, "Rank", &val("PlayerLevel"), accent);
            cx.tile(ui, "Times landed", &val("TimesLanded"), accent);
        });
        ui.weak(tr("Rank goes from 0 (Intern) up; the game works it out again from experience after a round. Credits, the quota and the ship are in LCSaveFile1 to LCSaveFile3."));
        return;
    }
    let mut sub = vec!["Lethal Company".to_string()];
    if let Some(d) = cx.int(&val("Stats_DaysSpent")) {
        sub.push(crate::i18n::trf("day {0}", &[&d]));
    }
    if let Some(v) = cx.int(&val("FileGameVers")) {
        sub.push(crate::i18n::trf("version {0}", &[&v]));
    }
    hero(ui, accent, "The crew", &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Credits", &val("GroupCredits"), accent);
        cx.tile(ui, "Profit quota", &val("ProfitQuota"), accent);
        cx.tile(ui, "Quota fulfilled", &val("QuotaFulfilled"), accent);
        cx.tile(ui, "Quotas passed", &val("QuotasPassed"), accent);
        cx.tile(ui, "Deadline (minutes)", &val("DeadlineTime"), accent);
        if let Some(t) = cx.num(&val("DeadlineTime")) {
            fact(ui, "Days left", &format!("{:.0}", (t / 1080.0).floor()), accent);
        }
    });
    panel(ui, "Ship and moon", |ui| {
        let rows: Vec<(String, String)> = [("Current moon (number)", "CurrentPlanetID"), ("Random seed", "RandomSeed"), ("Time of day", "GlobalTime")].iter().map(|(l, k)| (l.to_string(), val(k))).collect();
        value_rows(ui, cx, "lc_ship", &rows);
        ui.weak(tr("The deadline counts in-game minutes: a day is 1,080, so 3,240 is the full three days."));
    });
    const LC_MOONS: [&str; 9] = ["Experimentation", "Assurance", "Vow", "Company Building", "March", "Rend", "Dine", "Offense", "Titan"];
    const LC_UNLOCKS: [(i64, &str); 20] = [
        (0, "Orange suit"), (1, "Green suit"), (2, "Hazard suit"), (3, "Pajama suit"), (4, "Cozy lights"), (5, "Teleporter"), (6, "Television"), (7, "Cupboard"),
        (8, "File cabinet"), (9, "Toilet"), (10, "Shower"), (11, "Light switch"), (12, "Record player"), (13, "Table"), (14, "Romantic table"), (15, "Bunk beds"),
        (16, "Terminal"), (17, "Signal translator"), (18, "Loud horn"), (19, "Inverse teleporter"),
    ];
    if let Some(m) = cx.int(&val("CurrentPlanetID")).and_then(|n| LC_MOONS.get(n as usize)) {
        ui.weak(trf("Current moon: {0} (0 Experimentation, 1 Assurance, 2 Vow, 3 Company Building, 4 March, 5 Rend, 6 Dine, 7 Offense, 8 Titan).", &[&m]));
    }
    if let Some(Value::Array(owned)) = cx.get(&val("UnlockedShipObjects")).cloned() {
        panel(ui, "Ship items owned", |ui| {
            let have: Vec<i64> = owned.iter().filter_map(Value::as_i64).collect();
            ui.horizontal_wrapped(|ui| {
                for (id, name) in LC_UNLOCKS.iter().chain([(20, "Jack-o'-lantern"), (21, "Welcome mat"), (22, "Goldfish"), (23, "Plushie pajama man"), (24, "Purple suit")].iter()) {
                    let on = have.contains(id);
                    if ui.selectable_label(on, *name).on_hover_text(if on { crate::i18n::tr("Owned: click to take it away") } else { crate::i18n::tr("Click to add it to the ship") }).clicked() {
                        let mut next: Vec<Value> = owned.iter().filter(|v| v.as_i64() != Some(*id)).cloned().collect();
                        if !on {
                            next.push(Value::from(*id));
                        }
                        cx.set(&val("UnlockedShipObjects"), Value::Array(next));
                    }
                }
            });
            ui.weak(tr("Suits and furniture the crew has bought. Adding one makes it available to the crew."));
        });
    }
    if let Some(Value::Array(vals)) = cx.get(&val("shipScrapValues")).cloned() {
        if !vals.is_empty() {
            panel(ui, "Scrap on the ship (sell value)", |ui| {
                if super::quick_button(ui, tr("Raise every scrap item to 200"), tr("Sets each piece of scrap to a sell value of 200 if it is worth less.")) {
                    for (n, v) in vals.iter().enumerate() {
                        if v.as_i64().is_some_and(|x| x < 200) {
                            cx.set(&format!("{}/{n}", val("shipScrapValues")), Value::from(200));
                        }
                    }
                }
                let rows: Vec<(String, String)> = (0..vals.len()).map(|n| (format!("Scrap {}", n + 1), format!("{}/{n}", val("shipScrapValues")))).collect();
                value_rows(ui, cx, "lc_scrap", &rows);
                ui.weak(tr("What each piece of scrap on the ship sells for. The quota counts what you sell."));
            });
        }
    }
    let stored = entries(cx, |k, v| v.is_boolean().then(|| k.strip_prefix("ShipUnlockStored_").map(str::to_string)).flatten());
    if !stored.is_empty() {
        panel(ui, "Ship upgrades put in storage", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (label, p) in &stored {
                    cx.chip(ui, label, p, accent);
                }
            });
            ui.weak(tr("On means the item sits in the ship's storage instead of standing in the ship."));
        });
    }
    let stats = entries(cx, |k, v| v.is_number().then(|| k.strip_prefix("Stats_").map(words)).flatten());
    if !stats.is_empty() {
        panel(ui, "Statistics", |ui| value_rows(ui, cx, "lc_stats", &stats));
    }
}

// ------------------------------------------------------------------ R.E.P.O.

const REPO: &str = "/dictionaryOfDictionaries/value";

pub fn is_repo(root: &Value) -> bool {
    root.pointer("/dictionaryOfDictionaries/value/runStats").is_some()
}

fn dict_rows(cx: &GameCtx, name: &str, label: impl Fn(&str) -> String) -> Vec<(String, String)> {
    let base = format!("{REPO}/{name}");
    match cx.get(&base) {
        Some(Value::Object(m)) => m.keys().map(|k| (label(k), format!("{base}/{}", pointer_escape(k)))).collect(),
        _ => vec![],
    }
}

pub fn repo(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(240, 200, 60);
    let team = cx.text("/teamName/value").filter(|t| !t.is_empty()).unwrap_or_else(|| "R.E.P.O.".into());
    let mut sub = vec!["R.E.P.O.".to_string()];
    if let Some(d) = cx.text("/dateAndTime/value") {
        sub.push(d);
    }
    if let Some(t) = cx.num("/timePlayed/value") {
        sub.push(crate::i18n::trf("{0} hours", &[&format!("{:.1}", t / 3600.0)]));
    }
    hero(ui, accent, &team, &sub.join("  \u{00B7}  "), |ui| {
        // The game shows one more: the level the team is on.
        cx.tile(ui, "Levels completed", &format!("{REPO}/runStats/level"), accent);
        cx.tile(ui, "Money ($K)", &format!("{REPO}/runStats/currency"), accent);
        cx.tile(ui, "Lives", &format!("{REPO}/runStats/lives"), accent);
        cx.tile(ui, "Charging station", &format!("{REPO}/runStats/chargingStationCharge"), accent);
        cx.tile(ui, "Total haul ($K)", &format!("{REPO}/runStats/totalHaul"), accent);
    });
    // One card per player: health and every upgrade bought.
    let players: Vec<String> = match cx.get(&format!("{REPO}/playerHealth")) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    let upgrades: Vec<String> = match cx.get(REPO) {
        Some(Value::Object(m)) => m.keys().filter(|k| k.starts_with("playerUpgrade")).cloned().collect(),
        _ => vec![],
    };
    for id in &players {
        let name = cx.text(&format!("/playerNames/value/{}", pointer_escape(id))).unwrap_or_else(|| "Player".into());
        panel(ui, &name, |ui| {
            let mut rows = vec![("Health".to_string(), format!("{REPO}/playerHealth/{}", pointer_escape(id)))];
            for u in &upgrades {
                rows.push((words(u.trim_start_matches("playerUpgrade")), format!("{REPO}/{u}/{}", pointer_escape(id))));
            }
            rows.push(("Has the crown (0 or 1)".to_string(), format!("{REPO}/playerHasCrown/{}", pointer_escape(id))));
            value_rows(ui, cx, &format!("repo_{id}"), &rows);
        });
    }
    let lists = [("In the truck", "itemsPurchased"), ("Bought in total", "itemsPurchasedTotal"), ("Item upgrades", "itemsUpgradesPurchased")];
    let t = tabs(ui, "repo_items", &lists.iter().map(|l| l.0.to_string()).collect::<Vec<_>>());
    panel(ui, lists[t].0, |ui| {
        let q = filter_box(ui, "repo_filter", tr("Type to filter…"));
        ui.add_space(4.0);
        let rows = filtered(dict_rows(cx, lists[t].1, |k| k.trim_start_matches("Item ").to_string()), &q);
        value_rows(ui, cx, &format!("repo_items_{t}"), &rows);
        if t == 0 {
            ui.weak(tr("The items the team owns for the next level. Each health upgrade is worth 20 health on top of 100."));
        }
    });
    ui.weak(tr("Only the host's save counts in a multiplayer game."));
}

#[cfg(test)]
mod tests {
    use super::gear_name;

    #[test]
    fn gear_abbreviations_stay_capitals() {
        assert_eq!(gear_name("EMFReader"), "EMF reader");
        assert_eq!(gear_name("IRLightSensor"), "IR light sensor");
        assert_eq!(gear_name("GhostWritingBook"), "Ghost writing book");
    }
}
