//! Necesse: the character, everything they carry by name, and items to add.

use super::{panel, tabs, GameCtx};
use crate::fmt::necesse_items::name;
use crate::i18n::{tr, trf, tx};
use crate::widgets::ListBox as _;
use eframe::egui::{self, Ui};
use serde_json::Value;

/// The game's containers, and what they are called on the screen.
static BAGS: [&str; 8] = ["MAIN", "ARMOR", "COSMETIC", "EQUIPMENT", "TRINKETS", "CLOUD", "PARTY", "DRAG"];
static TITLES: [&str; 8] = [tx("Inventory"), tx("Armor"), tx("Clothing"), tx("Equipment"), tx("Trinkets"), tx("Void bag"), tx("Party supplies"), tx("Held on the cursor")];

pub(super) fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let base = if cx.get("/CHARACTER").is_some() { "/CHARACTER/PLAYER" } else { "/PLAYER/MOB" };
    panel(ui, "Player", |ui| {
        super::columns(ui, 300.0, 2, |ui, i| {
            let (label, key, most) = [("Health", "health", ["maxhealth", "maxHealth"]), ("Mana", "mana", ["maxmana", "maxMana"])][i];
            cx.row_fixed(ui, label, &format!("{base}/{key}"), 90.0, 90.0);
            if let Some(n) = most.iter().find_map(|m| cx.int(&format!("{base}/{m}"))) {
                ui.weak(trf("The base is {0}, before what upgrades and gear add.", &[&n]));
            }
        });
    });
    // Containers with something in them: (title, the stacks' paths and names).
    let bags: Vec<(&str, Vec<(String, String)>)> = BAGS
        .iter()
        .zip(TITLES)
        .filter_map(|(id, title)| {
            let at = format!("{base}/INVENTORY/{id}/ITEM");
            let list = cx.get(&at)?.as_array()?;
            let mut rows: Vec<(String, String)> = list.iter().enumerate().map(|(i, v)| (label(v), format!("{at}/{i}/amount"))).collect();
            super::sort_by_name(&mut rows);
            (!rows.is_empty()).then_some((title, rows))
        })
        .collect();
    if !bags.is_empty() {
        panel(ui, "Items", |ui| {
            let names: Vec<String> = bags.iter().map(|b| b.0.to_string()).collect();
            let (title, rows) = &bags[tabs(ui, "necesse_bags", &names)];
            let q = super::simple::filter(ui, title, rows.len());
            let rows: Vec<&(String, String)> = rows.iter().filter(|r| q.is_empty() || r.0.to_lowercase().contains(&q)).collect();
            egui::ScrollArea::vertical().show_list(ui, ("necesse_items", title), 420.0, |ui| {
                super::columns(ui, 340.0, rows.len(), |ui, i| cx.row_fixed_as_is(ui, &rows[i].0, &rows[i].1, 170.0, 80.0));
            });
            ui.weak(tr("Each item has its own stack size in the game, so stay near the amounts you normally see."));
        });
    }
    super::dashboards::grouped(ui, cx, tr("Add items"), "/Add items", tr("Set how many you want. New items go into free slots of the inventory."));
}

/// "Copper pickaxe (sturdy)": the item and its enchantment.
fn label(item: &Value) -> String {
    let id = item.get("stringID").and_then(Value::as_str).unwrap_or("?");
    match item.pointer("/GNDData/enchantment/value").and_then(Value::as_str) {
        Some(e) if e != "noenchant" => format!("{} ({e})", name(id)),
        _ => name(id).to_string(),
    }
}
