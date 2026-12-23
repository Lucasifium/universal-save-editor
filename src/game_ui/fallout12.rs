//! Fallout and Fallout 2 (SAVE.DAT): the character sheet on a Pip-Boy green screen.

use crate::i18n::{tr, tr_any, trf};
use crate::widgets::ListBox;
use super::{columns, panel, GameCtx};
use crate::json_view::pointer_escape;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const GREEN: Color32 = Color32::from_rgb(80, 235, 100);
const DIM: Color32 = Color32::from_rgb(56, 170, 70);
const SCREEN: Color32 = Color32::from_rgb(6, 20, 8);
const CARD: Color32 = Color32::from_rgb(12, 36, 15);

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

fn keys(cx: &GameCtx, p: &str) -> Vec<String> {
    match cx.get(p) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    }
}

/// Green-on-black colours for everything drawn inside.
fn pipboy_visuals(ui: &mut Ui) {
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(GREEN);
    v.faint_bg_color = CARD;
    v.extreme_bg_color = Color32::from_rgb(3, 12, 4);
    v.panel_fill = SCREEN;
    v.window_fill = CARD;
    v.selection.bg_fill = Color32::from_rgb(30, 100, 40);
    v.selection.stroke.color = GREEN;
    v.hyperlink_color = GREEN;
    let w = &mut v.widgets;
    for (s, fill) in [(&mut w.noninteractive, CARD), (&mut w.inactive, Color32::from_rgb(16, 52, 20)), (&mut w.hovered, Color32::from_rgb(26, 80, 32)), (&mut w.active, Color32::from_rgb(34, 104, 42)), (&mut w.open, Color32::from_rgb(20, 64, 26))] {
        s.bg_fill = fill;
        s.weak_bg_fill = fill;
        s.fg_stroke.color = GREEN;
        s.bg_stroke.color = DIM;
    }
    w.noninteractive.fg_stroke.color = GREEN;
    // Faint text fades towards this: lighter than the card, so it stays readable there.
    w.noninteractive.weak_bg_fill = Color32::from_rgb(20, 64, 26);
    ui.style_mut().visuals = v;
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    egui::Frame::none().fill(SCREEN).stroke(egui::Stroke::new(2.0_f32, DIM)).inner_margin(egui::Margin::same(14.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        pipboy_visuals(ui);
        sheet(ui, cx);
    });
}

fn sheet(ui: &mut Ui, cx: &mut GameCtx) {
    let game = cx.text("/Save/Game").unwrap_or_else(|| "Fallout".into());
    let name = cx.text("/Save/Character name").filter(|n| !n.is_empty()).unwrap_or_else(|| "Vault Dweller".into());
    let mut sub = vec![game.clone()];
    for p in ["/Character/Gender", "/Save/Map", "/Save/Game date"] {
        if let Some(t) = cx.text(p).filter(|t| !t.is_empty()) {
            sub.push(t);
        }
    }
    if let Some(a) = cx.int("/Character/Age") {
        sub.insert(2, trf("age {0}", &[&a]));
    }
    ui.label(RichText::new(trf("{0} \u{2014} PERSONNEL RECORD", &[&game])).monospace().size(crate::theme::size::CAPTION).color(DIM));
    ui.label(RichText::new(name.to_uppercase()).monospace().size(crate::theme::size::TITLE).strong());
    ui.label(RichText::new(sub.join("  \u{00B7}  ")).monospace().size(crate::theme::size::CAPTION));
    if let Some(d) = cx.text("/Save/Description").filter(|d| !d.is_empty()) {
        ui.label(RichText::new(format!("\u{201C}{d}\u{201D}")).monospace().size(crate::theme::size::CAPTION).color(DIM));
    }
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        for (label, p) in [("Level", "/Character/Level"), ("Experience", "/Character/Experience"), ("Skill points", "/Character/Skill points"), ("Hit points", "/Character/Hit points"), ("Bottle caps", "/Money/Bottle caps")] {
            cx.tile(ui, label, p, GREEN);
        }
    });
    if cx.get("/Money/Bottle caps").is_none() {
        ui.label(RichText::new(tr("No bottle caps in the inventory: there's no stack to change (the game adds one when you pick some up).")).size(crate::theme::size::CAPTION).color(DIM));
    }
    ui.add_space(8.0);

    columns(ui, 380.0, 2, |ui, i| {
        if i == 0 {
            panel(ui, "S.P.E.C.I.A.L.", |ui| {
                for k in keys(cx, "/S.P.E.C.I.A.L.") {
                    let p = join("/S.P.E.C.I.A.L.", &k);
                    let bonus = cx.int(&join("/S.P.E.C.I.A.L. bonus", &k)).unwrap_or(0);
                    let label = if bonus != 0 { format!("{k} ({bonus:+})") } else { k.clone() };
                    // cap: SPECIAL runs 1 to 10
                    cx.capped_attribute(ui, &label, &p, 10.0, GREEN);
                }
                ui.add_space(4.0);
                ui.label(RichText::new(tr("Base values, 1\u{2013}10. The bonus in brackets comes from traits, perks, drugs and armour and is kept separately.")).size(crate::theme::size::CAPTION).color(DIM));
            });
            panel(ui, "Status", |ui| {
                super::row_grid(ui, "fo_status", [14.0, 4.0], 70.0).show(ui, |ui| {
                    cx.grid_row(ui, "Max hit points (base)", "/Character/Max hit points (base)", 70.0);
                    for (label, p) in [("Max hit points", "/Character/Max hit points"), ("Radiation", "/Character/Radiation"), ("Poison", "/Character/Poison")] {
                        if let Some(v) = cx.text(p) {
                            ui.label(tr_any(label));
                            ui.label(v); // i18n-ok: a name or value from the save, or already translated
                            ui.end_row();
                        }
                    }
                });
                ui.label(
                    RichText::new(tr("Derived values (max hit points, action points, carry weight\u{2026}) are stored as their own numbers: changing S.P.E.C.I.A.L. doesn't change them."))
                        .size(crate::theme::size::CAPTION)
                        .color(DIM),
                );
            });
        } else {
            let tagged: Vec<String> = keys(cx, "/Tagged skill slots").iter().filter_map(|k| cx.text(&join("/Tagged skill slots", k))).collect();
            panel(ui, "Skills", |ui| {
                for k in keys(cx, "/Skills") {
                    let tag = tagged.iter().any(|t| *t == k);
                    let label = if tag { format!("\u{2605} {k}") } else { k.clone() };
                    cx.row_fixed(ui, &label, &join("/Skills", &k), 150.0, 70.0);
                }
                ui.add_space(4.0);
                ui.label(RichText::new(tr("Points put into each skill (the sheet adds the starting value from S.P.E.C.I.A.L. on top; tagged skills \u{2605} count them twice).")).size(crate::theme::size::CAPTION).color(DIM));
            });
        }
    });

    columns(ui, 380.0, 2, |ui, i| {
        if i == 0 {
            panel(ui, "Traits and tagged skills", |ui| {
                for k in keys(cx, "/Trait slots") {
                    cx.row_fixed(ui, &k, &join("/Trait slots", &k), 90.0, 180.0);
                }
                ui.add_space(4.0);
                for k in keys(cx, "/Tagged skill slots") {
                    cx.row_fixed(ui, &k, &join("/Tagged skill slots", &k), 90.0, 180.0);
                }
                ui.label(RichText::new(tr("The fourth tag is the one the Tag! perk gives. Don't pick the same trait or skill twice.")).size(crate::theme::size::CAPTION).color(DIM));
            });
        } else {
            panel(ui, "Perks", |ui| {
                let perks: Vec<String> = keys(cx, "/Perk ranks")
                    .into_iter()
                    .filter_map(|k| match cx.int(&join("/Perk ranks", &k)) {
                        Some(r) if r > 1 => Some(format!("{k} ({r})")),
                        Some(1) => Some(k),
                        _ => None,
                    })
                    .collect();
                chips(ui, &perks, tr("No perks yet"));
                egui::CollapsingHeader::new(tr("Change perk ranks")).id_salt("fo12_perks").show(ui, |ui| {
                    let q = super::screens2::filter_box(ui, "fo12_perks", tr("perk name\u{2026}"));
                    egui::ScrollArea::vertical().show_list(ui, "fo12_perk_list", 260.0, |ui| {
                        for k in keys(cx, "/Perk ranks") {
                            if q.is_empty() || k.to_lowercase().contains(&q) {
                                cx.row_fixed(ui, &k, &join("/Perk ranks", &k), 200.0, 60.0);
                            }
                        }
                    });
                });
            });
        }
    });
    ui.label(
        RichText::new(tr("Rank 0 means not taken; most perks have one rank, a few two or three. A perk that gives a one-off gain when picked (Gain Strength, Lifegiver, the skill-point perks) doesn't give it when set here, so raise that number yourself."))
        .size(crate::theme::size::CAPTION)
        .color(DIM),
    );
    ui.add_space(8.0);

    let items = keys(cx, "/Inventory");
    panel(ui, &trf("Inventory ({0} stacks)", &[&items.len()]), |ui| {
        if items.is_empty() {
            ui.label(tr("Nothing carried."));
            return;
        }
        let q = filter(ui);
        egui::ScrollArea::vertical().show_list(ui, "fo_inv", 420.0, |ui| {
            egui::Grid::new("fo_inv_g").num_columns(3).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                ui.label(RichText::new(tr("Item")).strong());
                ui.label(RichText::new(tr("Count")).strong());
                ui.label(RichText::new(tr("Loaded")).strong());
                ui.end_row();
                for k in items.iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)) {
                    let base = join("/Inventory", k);
                    let mut label = k.clone();
                    if let Some(w) = cx.text(&join(&base, "Loaded with")) {
                        label = format!("{label}  [{w}]");
                    }
                    ui.label(label); // i18n-ok: a name or value from the save, or already translated
                    cx.compact(ui, &join(&base, "Count"), 90.0);
                    if cx.get(&join(&base, "Loaded rounds")).is_some() {
                        cx.compact(ui, &join(&base, "Loaded rounds"), 60.0);
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        });
        ui.label(
            RichText::new(tr("Item names come from a short list the game's own code refers to; other items show their prototype number (the names are in the game's data files). \u{203A} marks items inside a container above."))
            .size(crate::theme::size::CAPTION)
            .color(DIM),
        );
    });

    let kills = keys(cx, "/Kills");
    if !kills.is_empty() {
        egui::CollapsingHeader::new(RichText::new(tr("Kills")).strong()).id_salt("fo_kills").show(ui, |ui| {
            columns(ui, 260.0, kills.len(), |ui, i| {
                cx.row_fixed(ui, &kills[i], &join("/Kills", &kills[i]), 120.0, 70.0);
            });
        });
    }
}

fn chips(ui: &mut Ui, list: &[String], empty: &str) {
    if list.is_empty() {
        ui.label(RichText::new(empty).color(DIM));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for t in list {
            egui::Frame::none().fill(Color32::from_rgb(20, 64, 26)).inner_margin(egui::Margin::symmetric(8.0, 3.0)).show(ui, |ui| {
                ui.label(RichText::new(t).size(crate::theme::size::CAPTION));
            });
        }
    });
}

fn filter(ui: &mut Ui) -> String {
    let id = egui::Id::new("fo_inv_filter");
    let mut q = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label(tr("Filter:"));
        ui.add(egui::TextEdit::singleline(&mut q).hint_text(tr("Type to filter…")).desired_width(200.0));
    });
    ui.data_mut(|d| d.insert_temp(id, q.clone()));
    q.to_lowercase()
}
