//! Pokémon Red/Blue/Yellow, Gold/Silver/Crystal and Ruby/Sapphire/Emerald/FireRed/
//! LeafGreen: trainer card, badges, party, PC boxes and bag.

use crate::i18n::{tr, trf};
use super::{cell_grid, columns, fact, hero, join, keys, meter, panel, quick_button, select, selection, tabs, Cell, GameCtx};
use crate::widgets::ListBox;
use crate::json_view::pointer_escape;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(220, 70, 70);
const NONE: &str = "(none)";

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    if cx.get("/Trainer").is_none() {
        // Pokémon Box: nothing but boxes.
        let boxes = keys(cx, "/PC boxes");
        let n: usize = boxes.iter().map(|b| keys(cx, &join("/PC boxes", b)).iter().filter(|k| k.starts_with("Slot")).count()).sum();
        let kind = cx.tree.map(|t| t.kind_name.clone()).unwrap_or_default();
        hero(ui, ACCENT, &kind, "", |ui| fact(ui, "Pokémon", &n.to_string(), ACCENT));
        return pc_boxes(ui, cx);
    }
    let name = cx.text("/Trainer/Name").unwrap_or_else(|| "Trainer".into());
    let mut sub = vec![];
    if let Some(id) = cx.int("/Trainer/Trainer ID") {
        sub.push(crate::i18n::trf("ID No. {0}", &[&format!("{id:05}")]));
    }
    if let Some(g) = cx.text("/Trainer/Gender") {
        sub.push(g);
    }
    let time: Vec<i64> = ["hours", "minutes"].iter().filter_map(|u| cx.int(&format!("/Trainer/Play time ({u})"))).collect();
    if let [h, m] = time[..] {
        sub.push(crate::play_time::played((h * 3600 + m * 60) as f64));
    }
    if let Some(k) = cx.tree.map(|t| t.kind_name.clone()) {
        sub.push(k);
    }
    hero(ui, ACCENT, &name, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Money", "/Trainer/Money", ACCENT);
        cx.tile(ui, "Coins", "/Trainer/Coins", ACCENT);
        let n = keys(cx, "/Party").len();
        fact(ui, "Party", &format!("{n} / 6"), ACCENT);
    });

    let mut rest: Vec<String> = keys(cx, "/Trainer").into_iter().filter(|k| !matches!(k.as_str(), "Name" | "Trainer ID" | "Gender" | "Money" | "Coins")).collect();
    rest.insert(0, "Name".into());
    panel(ui, "Trainer", |ui| {
        let names = ["Name", "Gender"];
        let rows: Vec<(String, String, f32)> = names.iter().map(|s| s.to_string()).chain(rest.into_iter().skip(1)).map(|k| { let p = join("/Trainer", &k); (k, p, 160.0) }).collect();
        cx.value_grid(ui, "pk_trainer", &rows);
    });

    let badges = keys(cx, "/Badges");
    if !badges.is_empty() {
        let missing: Vec<String> = badges.iter().map(|b| join("/Badges", b)).filter(|p| !cx.flag(p) && cx.can_edit(p)).collect();
        if !missing.is_empty() && quick_button(ui, tr("All badges"), tr("Gives you every gym badge you don't have yet.")) {
            missing.iter().for_each(|p| cx.set(p, Value::Bool(true)));
        }
        panel(ui, "Badges", |ui| {
            ui.horizontal_wrapped(|ui| {
                for b in &badges {
                    cx.chip(ui, b, &join("/Badges", b), Color32::from_rgb(200, 160, 40));
                }
            });
        });
    }

    let party = keys(cx, "/Party");
    party_actions(ui, cx, &party);
    super::crafting::offer(super::Game::Pokemon, ui, cx);
    panel(ui, "Party", |ui| {
        if party.is_empty() {
            ui.weak(tr("No Pokémon in the party."));
        }
        // A card with PP Ups beside the PP needs more room.
        let ups = party.first().is_some_and(|k| cx.get(&format!("{}/Moves/PP Ups 1", join("/Party", k))).is_some());
        columns(ui, if ups { 530.0 } else { 330.0 }, party.len(), |ui, i| {
            mon_card(ui, cx, &join("/Party", &party[i]), &format!("party{i}")); // i18n-ok: id
        });
    });

    pc_boxes(ui, cx);

    let pockets = keys(cx, "/Bag");
    if !pockets.is_empty() {
        panel(ui, "Bag", |ui| {
            let t = tabs(ui, "pk_bag_tab", &pockets);
            bag_pocket(ui, cx, &join("/Bag", &pockets[t]), t);
        });
    }
    pokedex(ui, cx);
}

fn pc_boxes(ui: &mut Ui, cx: &mut GameCtx) {
    let boxes = keys(cx, "/PC boxes");
    if !boxes.is_empty() {
        panel(ui, "PC boxes", |ui| {
            let labels: Vec<String> = boxes
                .iter()
                .map(|b| {
                    let n = keys(cx, &join("/PC boxes", b)).iter().filter(|k| k.starts_with("Slot") && !mon_empty(cx, &join(&join("/PC boxes", b), k))).count();
                    let cur = cx.flag(&format!("{}/Current box", join("/PC boxes", b)));
                    format!("{b}{}{}", if n > 0 { format!(" ({n})") } else { String::new() }, if cur { " \u{2022}" } else { "" })
                })
                .collect();
            let t = tabs(ui, "pk_box_tab", &labels);
            let bp = join("/PC boxes", &boxes[t]);
            let slots: Vec<String> = keys(cx, &bp).into_iter().filter(|k| k.starts_with("Slot")).collect();
            if slots.is_empty() {
                ui.weak(tr("This box is empty."));
                return;
            }
            let cells: Vec<Cell> = slots
                .iter()
                .map(|s| {
                    let p = join(&bp, s);
                    let empty = mon_empty(cx, &p);
                    let title = if empty { String::new() } else { format!("{}\n{}", cx.text(&format!("{p}/Species")).unwrap_or_default(), crate::i18n::trf("Lv {0}", &[&cx.int(&format!("{p}/Level")).unwrap_or(0)])) };
                    Cell { title, count: None, empty, modified: false, tint: cx.flag(&format!("{p}/Shiny")).then(|| Color32::from_rgb(80, 70, 20)) }
                })
                .collect();
            let id = format!("pk_box_sel_{t}");
            let sel = selection(ui, &id);
            if let Some(i) = cell_grid(ui, &cells, if slots.len() > 30 { 12 } else { 6 }, sel, ACCENT) {
                select(ui, &id, if sel == Some(i) { None } else { Some(i) });
            }
            match selection(ui, &id).filter(|&i| i < slots.len()) {
                Some(i) => mon_card(ui, cx, &join(&bp, &slots[i]), &id),
                None => {
                    ui.weak(tr("Click a Pokémon to edit it."));
                }
            }
        });
    }
}

/// Buttons that change the whole party at once.
fn party_actions(ui: &mut Ui, cx: &mut GameCtx, party: &[String]) {
    let mut heal = vec![];
    let mut ivs = vec![];
    for p in party.iter().map(|m| join("/Party", m)) {
        let hp = format!("{p}/Stats/Current HP");
        if let (true, Some(now), Some(most)) = (cx.can_edit(&hp), cx.int(&hp), cx.int(&format!("{p}/Stats/Max HP"))) {
            if now < most {
                heal.push((hp, most));
            }
        }
        for k in keys(cx, &format!("{p}/IVs")) {
            let iv = join(&format!("{p}/IVs"), &k);
            let most = cx.tree.and_then(|t| t.range(&iv)).and_then(|r| r.1.as_i64());
            if let (Some(now), Some(most)) = (cx.int(&iv), most) {
                if now < most {
                    ivs.push((iv, most));
                }
            }
        }
    }
    if !heal.is_empty() && quick_button(ui, tr("Heal the party"), tr("Restores the HP of every Pokémon in the party.")) {
        heal.into_iter().for_each(|(p, v)| cx.set(&p, v.into()));
    } else if !ivs.is_empty() && quick_button(ui, tr("Max IVs (party)"), tr("Raises every IV of the Pokémon in the party to its limit.")) {
        ivs.into_iter().for_each(|(p, v)| cx.set(&p, v.into()));
    }
}

/// How far each species is in the Pokédex. Nothing typed shows the ones still to catch.
fn pokedex(ui: &mut Ui, cx: &mut GameCtx) {
    let base = "/Pokédex";
    let Some(Value::Object(all)) = cx.get(base) else { return };
    let state = |v: &Value, s: &str| v == s;
    let caught = all.values().filter(|v| state(v, "Caught")).count();
    let seen = caught + all.values().filter(|v| state(v, "Seen")).count();
    let total = all.len();
    let all: Vec<(String, String, bool, bool)> = all.iter().map(|(k, v)| (k.clone(), join(base, k), state(v, "Caught"), state(v, "Not seen"))).collect();
    if seen < total && quick_button(ui, tr("Pokédex: see all"), tr("Marks every Pokémon in the Pokédex you haven't met as seen.")) {
        all.iter().filter(|e| e.3).for_each(|e| cx.set(&e.1, "Seen".into()));
    } else if caught < total && quick_button(ui, tr("Pokédex: catch all"), tr("Marks every Pokémon in the Pokédex as caught.")) {
        all.iter().filter(|e| !e.2).for_each(|e| cx.set(&e.1, "Caught".into()));
    }
    panel(ui, "Pokédex", |ui| {
        ui.label(trf("{0} of {2} seen, {1} caught", &[&seen, &caught, &total]));
        let q = super::screens2::filter_box(ui, "pk_dex", &tr("Type to filter…"));
        let rows: Vec<(String, String)> = all.into_iter().filter(|(name, p, caught, _)| if q.is_empty() { !caught || cx.modified(p) } else { name.to_lowercase().contains(&q) }).map(|e| (e.0, e.1)).collect();
        if rows.is_empty() {
            let text = if q.is_empty() { tr("You have caught them all.").to_string() } else { trf("Nothing matches “{0}”.", &[&q]) };
            ui.weak(text); // i18n-ok: translated above
        }
        egui::ScrollArea::vertical().show_list(ui, "pk_dex_list", 380.0, |ui| super::fit_rows(ui, cx, "pk_dex_rows", &rows, 110.0, 20.0));
    });
}

fn mon_empty(cx: &GameCtx, p: &str) -> bool {
    cx.text(&format!("{p}/Species")).is_none_or(|s| s.is_empty() || s == NONE)
}

/// Can this Pokémon take another form?
fn has_forms(cx: &GameCtx, p: &str) -> bool {
    cx.tree.and_then(|t| t.choices(p)).is_some_and(|c| c.len() > 1) || cx.text(p).is_some_and(|f| f != "Normal")
}

/// One Pokémon: species, level and nickname up top, then moves and stats.
fn mon_card(ui: &mut Ui, cx: &mut GameCtx, p: &str, id: &str) {
    let sub = |k: &str| format!("{p}/{}", pointer_escape(k));
    let sub2 = |a: &str, b: &str| format!("{p}/{}/{}", pointer_escape(a), pointer_escape(b));
    egui::Frame::none().fill(super::inset_fill(ui, ACCENT)).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if mon_empty(cx, p) {
            ui.weak(tr("(empty slot)"));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().override_font_id = Some(crate::theme::font(crate::theme::size::PANEL));
            cx.editor_named(ui, &sub("Species"), 170.0, &tr("Species"));
            ui.label(crate::i18n::tr("Lv"));
            cx.editor_named(ui, &sub("Level"), 44.0, &tr("Level"));
        });
        ui.horizontal_wrapped(|ui| {
            for (k, c) in [("Shiny", Color32::from_rgb(200, 160, 40)), ("Egg", Color32::from_rgb(120, 160, 120)), ("Alpha", ACCENT)] {
                if cx.get(&sub(k)).is_some() {
                    cx.chip(ui, k, &sub(k), c);
                }
            }
            for k in ["Gender", "Type", "Nature", "Ability"] {
                if let Some(v) = cx.text(&sub(k)) {
                    if !cx.can_edit(&sub(k)) {
                        ui.label(RichText::new(v).size(crate::theme::size::CAPTION).color(ui.visuals().weak_text_color()));
                    }
                }
            }
        });
        if let (Some(c), Some(m)) = (cx.num(&sub2("Stats", "Current HP")), cx.num(&sub2("Stats", "Max HP")).filter(|&m| m > 0.0)) {
            meter(ui, "HP", c, m, Color32::from_rgb(80, 180, 90));
        }
        super::row_grid(ui, (id, "main"), [10.0, 4.0], 150.0).show(ui, |ui| {
            cx.grid_row(ui, "Nickname", &sub("Nickname"), 150.0);
            cx.grid_row(ui, "Held item", &sub("Held item"), 150.0);
            if has_forms(cx, &sub("Form")) {
                cx.grid_row(ui, "Form", &sub("Form"), 150.0);
            }
            for k in ["Gender", "Nature", "Ability"] {
                if cx.can_edit(&sub(k)) {
                    cx.grid_row(ui, k, &sub(k), 150.0);
                }
            }
        });
        // Moves: name, PP and PP Ups side by side.
        if cx.get(&sub("Moves")).is_some() {
            ui.add_space(4.0);
            ui.label(RichText::new(tr("Moves")).strong());
            // PP Ups beside the PP leave no room for −/+ in a small window.
            let ups = cx.get(&sub2("Moves", "PP Ups 1")).is_some();
            let tight = ups && !crate::touch::on() && ui.available_width() < 490.0;
            let small = |ui: &mut Ui, cx: &mut GameCtx, p: &str, w: f32, name: &str| if tight { crate::widgets::compact(|| cx.editor_named(ui, p, w, name)) } else { cx.editor_named(ui, p, w, name) };
            egui::Grid::new((id, "moves")).num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
                for i in 1..=4 {
                    let mv = sub2("Moves", &format!("Move {i}"));
                    if cx.get(&mv).is_none() {
                        continue;
                    }
                    cx.editor_named(ui, &mv, 140.0, &trf("Move {0}", &[&i]));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr("PP")).color(super::caption_color(ui)));
                        small(ui, cx, &sub2("Moves", &format!("PP {i}")), 36.0, &format!("{}, {}", trf("Move {0}", &[&i]), tr("PP")));
                    });
                    ui.horizontal(|ui| {
                        if cx.get(&sub2("Moves", &format!("PP Ups {i}"))).is_some() {
                            ui.label(RichText::new(tr("Ups")).color(super::caption_color(ui)));
                            small(ui, cx, &sub2("Moves", &format!("PP Ups {i}")), 30.0, &format!("{}, {}", trf("Move {0}", &[&i]), tr("Ups")));
                        }
                    });
                    ui.end_row();
                }
            });
        }
        egui::CollapsingHeader::new(crate::i18n::tr("Stats, IVs and more")).id_salt((id, "more")).show(ui, |ui| {
            let groups: Vec<String> = keys(cx, p).into_iter().filter(|k| matches!(cx.get(&sub(k)), Some(Value::Object(_))) && k != "Moves").collect();
            for g in groups {
                ui.label(RichText::new(crate::i18n::tr_any(&g)).strong());
                super::row_grid(ui, (id, g.as_str()), [10.0, 3.0], 90.0).show(ui, |ui| {
                    for k in keys(cx, &sub(&g)) {
                        cx.grid_row(ui, &k, &format!("{}/{}", sub(&g), pointer_escape(&k)), 90.0);
                    }
                });
            }
            let skip = ["Species", "Form", "Level", "Nickname", "Held item", "Shiny", "Egg", "Alpha", "Gender", "Type", "Nature", "Ability"];
            let other: Vec<String> = keys(cx, p).into_iter().filter(|k| !skip.contains(&k.as_str()) && !matches!(cx.get(&sub(k)), Some(Value::Object(_)))).collect();
            if !other.is_empty() {
                ui.label(RichText::new(tr("Other")).strong());
                super::row_grid(ui, (id, "other"), [10.0, 3.0], 120.0).show(ui, |ui| {
                    for k in other {
                        cx.grid_row(ui, &k, &sub(&k), 120.0);
                    }
                });
            }
        });
    });
    ui.add_space(6.0);
}

/// A bag pocket: item slots (item + quantity), or TMs (name → count).
fn bag_pocket(ui: &mut Ui, cx: &mut GameCtx, p: &str, t: usize) {
    let entries = keys(cx, p);
    let slots: Vec<&String> = entries.iter().filter(|k| matches!(cx.get(&join(p, k)), Some(Value::Object(_)))).collect();
    if slots.is_empty() && entries.len() > 30 {
        // Every item that goes in the pocket has a count, most of them 0.
        let q = super::screens2::filter_box(ui, &format!("pk_bag{t}"), &tr("Type to filter…")); // i18n-ok: id
        let rows: Vec<(String, String)> = entries.iter().map(|k| (k.clone(), join(p, k))).filter(|(k, p)| if q.is_empty() { cx.int(p) != Some(0) || cx.modified(p) } else { k.to_lowercase().contains(&q) }).collect();
        egui::ScrollArea::vertical().show_list(ui, ("pk_bag_all", t), 380.0, |ui| super::fit_rows(ui, cx, ("pk_bag_rows", t), &rows, 60.0, 20.0));
        ui.weak(tr("To add an item you don't have, type its name in the filter and set how many you want."));
        return;
    }
    if slots.is_empty() {
        // TMs & HMs and similar: a count per name.
        egui::Grid::new(("pk_bag_counts", t)).num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
            for (i, k) in entries.iter().enumerate() {
                cx.label(ui, k, &join(p, k));
                cx.editor(ui, &join(p, k), 44.0);
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
        return;
    }
    // Show the filled slots and the first free one. Most games keep pockets without gaps.
    let has_item = |k: &str| cx.text(&format!("{}/Item", join(p, k))).is_some_and(|i| i != NONE);
    let filled = slots.iter().filter(|k| has_item(k)).count();
    let free = slots.iter().position(|k| !has_item(k));
    let shown: Vec<&&String> = slots.iter().enumerate().filter(|(i, k)| Some(*i) == free || has_item(k)).map(|s| s.1).collect();
    // In two columns where the window is wide; on a phone the item box gives up some width.
    super::row_columns(ui, 520.0, shown.len(), |ui, range, col| {
        let item_w = (ui.available_width() - 170.0).clamp(120.0, 200.0);
        let narrow = crate::widgets::narrow(ui) && !crate::touch::on();
        egui::Grid::new(("pk_bag", t, col)).num_columns(3).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
            for k in &shown[range] {
                let sp = join(p, k);
                ui.weak(k.as_str());
                cx.editor_named(ui, &format!("{sp}/Item"), item_w, k);
                ui.horizontal(|ui| {
                    if cx.get(&format!("{sp}/Quantity")).is_some() {
                        ui.weak("\u{00D7}");
                        let mut count = || cx.editor_named(ui, &format!("{sp}/Quantity"), 50.0, k);
                        // Like the cells of other tables, without a limit under the box.
                        if narrow { crate::widgets::compact(count) } else { count() }
                    }
                });
                ui.end_row();
            }
        });
    });
    ui.weak(trf("{1} of {0} slots used. Pick an item in the free slot to add one.", &[&(slots.len()), &filled]));
}
