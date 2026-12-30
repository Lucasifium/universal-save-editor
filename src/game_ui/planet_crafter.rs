//! The Planet Crafter: Terra tokens, terraformation levels, your gauges, the game's
//! settings, the blueprints and what is in the backpack.

use crate::i18n::tr;
use super::{fact, hero, panel, GameCtx};
use super::catalog::{self, Catalog, Row};
use crate::fmt::planet_crafter::{free_slots, items, GROUPS, MATERIALS};
use eframe::egui::{Color32, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(224, 120, 60);

pub const ABOUT: &str = "Adds your free backpack slots to the raw materials (iron, cobalt, silicon, titanium, magnesium, aluminium, \
iridium, super alloy, zeolite, sulfur, osmium, uranium, obsidian, selenium, phosphorus, dolomite, bauxite, uraninite, ice), \
shared equally. The game has no stack size: every item takes one backpack slot, so the free slots are the real limit. \
Seeds, food, fuses, tokens, key cards and chips are left alone.";

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let sub = cx.text("/Player/On planet").map(|p| crate::i18n::trf("{0} on {1}", &[&cx.text("/Player/Name").unwrap_or_default(), &p])).unwrap_or_default();
    hero(ui, ACCENT, "The Planet Crafter", &sub, |ui| {
        cx.tile(ui, "Terra tokens", "/Progress/Terra tokens", ACCENT);
        cx.tile(ui, "Earned in all", "/Progress/Terra tokens earned in all", ACCENT);
        cx.tile(ui, "Objects crafted", "/Stats/Objects crafted", ACCENT);
        if let Some(n) = cx.int("/Progress/Blueprints unlocked") {
            fact(ui, "Blueprints unlocked", &n.to_string(), ACCENT);
        }
    });
    let planets: Vec<String> = match cx.get("") {
        Some(Value::Object(m)) => m.keys().filter(|k| k.starts_with("Planet ")).cloned().collect(),
        _ => vec![],
    };
    for pl in planets {
        panel(ui, &crate::i18n::trf("Terraformation: {0}", &[&pl.trim_start_matches("Planet ")]), |ui| {
            let units = ["Oxygen", "Heat", "Pressure", "Plants", "Insects", "Animals"];
            super::row_columns(ui, 340.0, units.len(), |ui, range, _| {
                for k in &units[range] {
                    cx.row_fixed(ui, k, &format!("/{pl}/{k}"), 120.0, 190.0);
                }
            });
            ui.weak(tr("Terraformation units; the planet's stage follows them when the save loads."));
        });
    }
    panel(ui, "You", |ui| {
        // Side by side where there is room, one under the other on a phone.
        let stats = ["Oxygen", "Thirst", "Health"];
        super::columns(ui, 300.0, stats.len(), |ui, i| {
            cx.row_fixed(ui, stats[i], &format!("/Player/{}", stats[i]), 80.0, 90.0);
        });
    });
    panel(ui, "Game settings", |ui| {
        let flags: Vec<&str> = [
            "Free crafting", "Everything unlocked", "Space trading unlocked", "Ore extractors unlocked", "Teleporters unlocked",
            "Drones unlocked", "Autocrafter unlocked",
        ]
        .into_iter()
        .filter(|k| cx.get(&format!("/Settings/{k}")).is_some())
        .collect();
        // In columns where the window is wide, so the list doesn't leave most of the panel empty.
        super::row_columns(ui, 340.0, flags.len(), |ui, range, _| {
            for k in &flags[range] {
                cx.row_fixed(ui, k, &format!("/Settings/{k}"), 200.0, 60.0);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for k in ["Mode", "When you die", "Start location"] {
                if let Some(v) = cx.text(&format!("/Settings/{k}")) {
                    fact(ui, k, &super::words(&v), ACCENT);
                }
            }
        });
    });
    panel(ui, tr("Backpack"), |ui| {
        let free = cx.get("").map_or(0, free_slots);
        ui.weak(crate::i18n::trf(
            "{0} slots, {1} carried, {2} free. Raising a count adds items to the backpack; lowering it removes some.",
            &[&cx.int("/Backpack/Slots").unwrap_or(0), &cx.int("/Backpack/Items carried").unwrap_or(0), &free],
        ));
        let known: Vec<_> = items().iter().filter_map(|i| Some((i.name, i.group?))).collect();
        let rows: Vec<Row> = known
            .iter()
            .map(|(name, group)| {
                let p = format!("/Backpack/{name}");
                let count = cx.int(&p).unwrap_or(0);
                let was = cx.baseline.pointer(&p).and_then(Value::as_i64).unwrap_or(0);
                Row { name: (*name).into(), group: *group, count, was, free: true, most: count + free.max(0) }
            })
            .collect();
        if let Some((i, n)) = catalog::show(ui, &Catalog { id: "pc_pack", groups: &GROUPS, rows: &rows, note: "" }) {
            cx.set(&format!("/Backpack/{}", known[i].0), n.into());
        }
        let enabled = free >= MATERIALS.len() as i64 && MATERIALS.iter().all(|(_, n)| cx.can_edit(&format!("/Backpack/{n}")));
        if ui.add_enabled(enabled, eframe::egui::Button::new(tr("Max crafting materials"))).on_hover_text(ABOUT).clicked() {
            let share = free / MATERIALS.len() as i64;
            for (_, name) in MATERIALS {
                let p = format!("/Backpack/{name}");
                let have = cx.int(&p).unwrap_or(0);
                cx.set(&p, Value::from(have + share));
            }
        }
        if !enabled {
            ui.weak(tr("Free at least one backpack slot per material to use the button."));
        }
    });
    let plans: Vec<&str> = items().iter().filter(|i| i.blueprint).map(|i| i.name).filter(|n| cx.get(&format!("/Blueprints/{n}")).is_some()).collect();
    if !plans.is_empty() {
        panel(ui, tr("Blueprints"), |ui| {
            let missing: Vec<&str> = plans.iter().copied().filter(|n| !cx.flag(&format!("/Blueprints/{n}"))).collect();
            ui.label(crate::i18n::trf("{0} of {1}", &[&(plans.len() - missing.len()), &plans.len()]));
            let q = super::simple::filter(ui, "pc_plans", plans.len());
            let mut shown: Vec<&str> = plans.iter().copied().filter(|n| q.is_empty() || n.to_lowercase().contains(&q)).collect();
            shown.sort_by(|a, b| super::simple::natural_cmp(a, b));
            super::row_columns(ui, 300.0, shown.len(), |ui, range, _| {
                for n in &shown[range] {
                    let p = format!("/Blueprints/{n}");
                    let mut on = cx.flag(&p);
                    let text = eframe::egui::RichText::new(*n); // i18n-ok: the game's own name
                    let text = if cx.modified(&p) { text.color(crate::theme::fg(ui, crate::theme::MODIFIED)) } else { text };
                    if ui.checkbox(&mut on, text).changed() {
                        cx.set(&p, on.into());
                    }
                }
            });
            if super::quick_action(ui, tr("Unlock every blueprint"), tr("Unlocks the blueprints on this list, as if you had found a microchip for each."), !missing.is_empty(), tr("There is nothing left to change.")) {
                for n in missing {
                    cx.set(&format!("/Blueprints/{n}"), true.into());
                }
            }
        });
    }
}
