//! Screen for RE Engine game slots.

use super::*;

/// An RE Engine save with a player inventory or character health (Resident Evil
/// Requiem and other recent RE Engine games).
pub fn is_re_slot(root: &Value) -> bool {
    !objects_with(root, "_InventoryData", 1).is_empty() || !objects_with(root, "_CurrentMaxHP", 1).is_empty()
}

pub fn re_slot(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(160, 40, 40);
    let info = objects_with(cx.root, "_SaveCount", 1).pop();
    let mut sub = vec![];
    if let Some(i) = &info {
        if let Some(n) = cx.int(&format!("{i}/_SaveCount")) {
            sub.push(trf("saved {0} times", &[&n]));
        }
        if cx.flag(&format!("{i}/_IsNewGamePlus")) {
            sub.push(tr("New Game+").into());
        }
    }
    hero(ui, accent, "Game slot", &sub.join("  \u{00B7}  "), |ui| {
        if let Some(i) = &info {
            cx.tile(ui, "Save count", &format!("{i}/_SaveCount"), accent);
        }
    });
    // Characters with health. The playable ones have a table of health levels with more than
    // one step; they come first, then the enemies kept in the save.
    let all: Vec<String> = objects_with(cx.root, "_CurrentMaxHP", 4096);
    let levels = |cx: &GameCtx, p: &str| cx.get(&format!("{p}/_MaximumHPTable")).and_then(Value::as_array).map_or(0, Vec::len);
    let (players, others): (Vec<String>, Vec<String>) = all.into_iter().partition(|p| levels(cx, p) > 1);
    let hp: Vec<String> = players.iter().chain(&others).take(12.max(players.len())).cloned().collect();
    if !hp.is_empty() {
        panel(ui, "Health", |ui| {
            let room = ui.available_width();
            // In columns where the window is wide, each with its own heading.
            crate::game_ui::row_columns(ui, 420.0, hp.len(), |ui, range, col| {
                egui::Grid::new(("re_hp", col)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    ui.strong(tr("Character"));
                    ui.strong(tr("Health"));
                    ui.strong(tr("Most health"));
                    ui.end_row();
                    for n in range {
                        let p = &hp[n];
                        ui.label(if players.len() > 1 && n < players.len() {
                            trf("Player {0}", &[&(n + 1)])
                        } else if n == 0 {
                            tr("Player").to_string()
                        } else {
                            trf("Character {0}", &[&(n + 1)])
                        });
                        cx.cell(ui, &format!("{p}/_CurrentHP"), 100.0);
                        let queued = cx.edits.len();
                        cx.cell(ui, &format!("{p}/_CurrentMaxHP"), 100.0);
                        // The most health is the table's entry for the current health level:
                        // the two are kept equal.
                        if let Some((_, v)) = cx.edits[queued..].last().cloned() {
                            if let Some(level) = cx.int(&format!("{p}/_CurrentHPLevel")) {
                                let entry = format!("{p}/_MaximumHPTable/{level}");
                                if cx.can_edit(&entry) {
                                    cx.set(&entry, v);
                                }
                            }
                        }
                        ui.end_row();
                    }
                });
            });
            ui.scope(|ui| {
                // The rows above may be wider than the panel and slide sideways: the note stays in sight.
                ui.set_max_width(room);
                ui.weak(if players.is_empty() {
                    tr("Enemies kept in the save show here too; the player is usually first.")
                } else {
                    tr("Playable characters, the ones with several health levels, come first; enemies kept in the save follow.")
                });
            });
        });
    }
    for inv_base in objects_with(cx.root, "_InventoryData", 4) {
        let p = format!("{inv_base}/_InventoryData");
        let boards = cx.get(&p).and_then(Value::as_array).map_or(0, Vec::len);
        if boards == 0 {
            continue;
        }
        let names: Vec<String> = (0..boards)
            .map(|i| cx.text(&format!("{p}/{i}/_BoardTypeName")).or_else(|| cx.text(&format!("{p}/{i}/_UserName"))).map(|s| words(&s)).unwrap_or_else(|| trf("Board {0}", &[&(i + 1)])))
            .collect();
        panel(ui, "Inventory", |ui| {
            let t = tabs(ui, &format!("re_inv{inv_base}"), &names);
            let b = format!("{p}/{t}");
            ui.horizontal(|ui| {
                if cx.get(&format!("{b}/_Moneys")).is_some_and(|m| m.as_i64() != Some(-1)) {
                    cx.label(ui, "Money", &format!("{b}/_Moneys"));
                    cx.editor(ui, &format!("{b}/_Moneys"), 110.0);
                }
            });
            for list in ["_PanelItems", "_Items", "_ArchiveItems"] {
                let lp = format!("{b}/{list}");
                let n = cx.get(&lp).and_then(Value::as_array).map_or(0, Vec::len);
                if n == 0 {
                    continue;
                }
                ui.label(RichText::new(match list {
                    "_ArchiveItems" => tr("Files and key items"),
                    _ => tr("Items"),
                }).strong());
                egui::Grid::new(("re_items", &lp)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    ui.strong(tr("Item"));
                    ui.strong(tr("Count"));
                    ui.strong(tr("Held inside"));
                    ui.end_row();
                    for i in 0..n {
                        let ip = format!("{lp}/{i}");
                        let id = cx.int(&format!("{ip}/_ItemIDHash")).unwrap_or(0);
                        if id == 0 {
                            continue;
                        }
                        ui.label(crate::fmt::re_requiem::name(id as u32).map_or_else(|| format!("#{id:08x}"), str::to_string));
                        cx.cell(ui, &format!("{ip}/_Stock"), 80.0);
                        // Ammunition in a weapon, or a pouch's contents.
                        let inner = format!("{ip}/_StorageItems/0/_AmountSaveData/_Stock");
                        if cx.get(&inner).is_some() {
                            cx.cell(ui, &inner, 80.0);
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
            }
        });
    }
    ui.weak(tr("Everything else is in the Values tab."));
}
