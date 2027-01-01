//! Screen for Death Stranding 2.

use super::*;

pub fn death_stranding2(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 150, 60);
    let mut sub = vec![];
    if let Some(d) = cx.int("/Save/Day") {
        sub.push(format!("{}{}", trf("Day {0}", &[&d]), cx.text("/Save/Time of day").map(|t| format!(", {}", crate::i18n::tr_any(&t))).unwrap_or_default()));
    }
    if let Some(t) = cx.text("/Save/Play time") {
        sub.push(trf("{0} played", &[&crate::play_time::rewrite(&t)]));
    }
    hero(ui, accent, "Death Stranding 2", &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Likes from NPCs", "/Likes/From NPCs", accent);
        cx.tile(ui, "Likes from other porters", "/Likes/From other porters", accent);
        cx.tile(ui, "Likes given", "/Likes/Given", accent);
    });
    let names: Vec<String> = match cx.get("/Facilities") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if names.is_empty() {
        return;
    }
    let stocks: Vec<String> = names.iter().flat_map(|n| crate::fmt::ds2::MATERIALS.map(|m| join(&join("/Facilities", n), m))).collect();
    let width = cx.box_width(ui, stocks.iter().map(String::as_str)).max(72.0);
    panel(ui, "Facility material stocks", |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("ds2_s").show_wide(ui, |ui| {
            egui::Grid::new("ds2_g").striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Facility"));
                ui.strong(tr("Connection"));
                for m in crate::fmt::ds2::MATERIALS {
                    ui.strong(crate::i18n::tr_any(m));
                }
                ui.end_row();
                for n in &names {
                    let p = join("/Facilities", n);
                    ui.label(n); // i18n-ok: a name or value from the save, or already translated
                    cx.compact(ui, &join(&p, "Connection level"), 40.0);
                    for m in crate::fmt::ds2::MATERIALS {
                        cx.compact(ui, &join(&p, m), width);
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Facilities you have found or connected, with the materials stored at each. Connection level runs 0\u{2013}5."));
        crate::game_ui::crafting::offer(crate::game_ui::Game::DeathStranding2, ui, cx);
    });
}
