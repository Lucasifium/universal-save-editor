//! Screen for Diablo II.

use super::*;

pub fn diablo2(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(170, 40, 30);
    let name = cx.text("/Character/Name").filter(|n| !n.is_empty()).unwrap_or_else(|| "Hero".into());
    let class = cx.text("/Character/Class").unwrap_or_default();
    let mut sub = vec![class];
    if cx.flag("/Character/Hardcore") {
        sub.push(tr("Hardcore").into());
    }
    sub.push(if cx.flag("/Character/Expansion") { tr("Lord of Destruction").into() } else { tr("Classic").into() });
    hero(ui, accent, &name, &sub.join("  \u{00B7}  "), |ui| {
        for (label, p) in [("Level", "/Progress/Level"), ("Experience", "/Progress/Experience"), ("Gold", "/Progress/Gold"), ("Stash gold", "/Progress/Stash gold")] {
            cx.tile(ui, label, p, accent);
        }
    });
    columns(ui, 360.0, 2, |ui, i| {
        if i == 0 {
            panel(ui, "Attributes", |ui| {
                // One row style for all six: name on the left, the value with −/+ on the right.
                let names = ["Strength", "Dexterity", "Vitality", "Energy", "Stat points", "Skill points"];
                let rows: Vec<(&str, String)> = names.into_iter().map(|k| (k, join("/Attributes", k))).collect();
                cx.open_attributes(ui, &rows);
            });
        } else {
            panel(ui, "Life and mana", |ui| {
                // One line each, "Life  [current] / [base max]", side by side where there is room.
                let rows = [(crate::i18n::tx("Life"), crate::i18n::tx("Max life")), (crate::i18n::tx("Mana"), crate::i18n::tx("Max mana")), (crate::i18n::tx("Stamina"), crate::i18n::tx("Max stamina"))];
                columns(ui, 300.0, rows.len(), |ui, i| {
                    let (a, b) = rows[i];
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(egui::vec2(70.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_width(70.0);
                            ui.label(crate::i18n::tr_any(a));
                        });
                        cx.compact(ui, &join("/Life and mana", a), 84.0);
                        ui.label("/").on_hover_text(tr("The maximum before items and bonuses; the game adds those on top"));
                        cx.compact(ui, &join("/Life and mana", b), 84.0);
                    });
                });
                ui.weak(tr("Max life and mana here are the base values, before items."));
            });
        }
    });
    let skills: Vec<String> = match cx.get("/Skills") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !skills.is_empty() {
        panel(ui, "Skills", |ui| {
            columns(ui, 300.0, skills.len(), |ui, i| {
                cx.attribute_open(ui, &skills[i], &join("/Skills", &skills[i]));
            });
            ui.weak(tr("Hard points put into each skill (20 is the most the game allows from points; items add more on top)."));
        });
    }
    let ways: Vec<String> = ["Normal", "Nightmare", "Hell"].iter().map(|d| format!("/Waypoints: {d}")).filter(|p| cx.get(p).is_some()).collect();
    if !ways.is_empty() {
        panel(ui, "Waypoints", |ui| {
            for base in &ways {
                let keys = keys(cx, base);
                let on = keys.iter().filter(|k| cx.flag(&join(base, k))).count();
                egui::CollapsingHeader::new(trf("{0}  ({1} of {2})", &[&crate::i18n::tr_any(base.trim_start_matches("/Waypoints: ")), &on, &keys.len()])).id_salt(("d2_wp", base)).show(ui, |ui| {
                    if crate::game_ui::quick_button(ui, tr("Open every waypoint"), "") {
                        for k in &keys {
                            cx.set(&join(base, k), Value::from(1));
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        for k in &keys {
                            cx.chip(ui, k, &join(base, k), accent);
                        }
                    });
                });
            }
            ui.weak(tr("A waypoint you can use in that difficulty. The character still has to be able to reach the act."));
        });
    }
    if cx.get("/Progress/Difficulty unlocked").is_some() || cx.get("/Quests: Normal").is_some() {
        panel(ui, "Quests", |ui| {
            cx.difficulty(ui, crate::i18n::tx("Difficulty unlocked"), "/Progress/Difficulty unlocked", &[("Normal", Value::from(0)), ("Nightmare", Value::from(1)), ("Hell", Value::from(2))]);
            ui.weak(tr("Opens Nightmare or Hell on the character select screen, as if the acts before were done. It can only be raised here."));
            for diff in ["Normal", "Nightmare", "Hell"] {
                let base = format!("/Quests: {diff}");
                let keys = keys(cx, &base);
                if keys.is_empty() {
                    continue;
                }
                let on = keys.iter().filter(|k| cx.flag(&join(&base, k))).count();
                egui::CollapsingHeader::new(trf("{0}  ({1} of {2})", &[&d2_label(diff), &on, &keys.len()])).id_salt(("d2_q", diff)).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for k in &keys {
                            cx.chip(ui, k, &join(&base, k), accent);
                        }
                    });
                });
            }
            ui.weak(tr("A quest marked done here doesn't give its reward (skill points, stat points, resistances); clearing one lets you do it again."));
        });
    }
    if let Some(Value::Array(items)) = cx.get("/Items").cloned() {
        panel(ui, &trf("Items ({0})", &[&items.len()]), |ui| {
            d2_items(ui, cx, "d2_items", "/Items", &items, true);
        });
    } else if let Some(n) = cx.text("/Items note") {
        ui.weak(crate::i18n::tr_any(&n));
    }
    ui.weak(tr("Changing the level doesn't change experience: set both. Gold on the character can be at most 10,000 per level."));
}

/// The words the item reader writes (places, slots, qualities), translated.
fn d2_label(s: &str) -> &str {
    match s {
        "All" => tr("All"),
        "Equipped" => tr("Equipped"),
        "Belt" => tr("Belt"),
        "Inventory" => tr("Inventory"),
        "Stash" => tr("Stash"),
        "Horadric Cube" => tr("Horadric Cube"),
        "Mercenary" => tr("Mercenary"),
        "Corpse" => tr("Corpse"),
        "Iron Golem" => tr("Iron Golem"),
        "Other" => tr("Other"),
        "Low quality" => tr("Low quality"),
        "Normal" => tr("Normal"),
        "Superior" => tr("Superior"),
        "Magic" => tr("Magic"),
        "Set" => tr("Set"),
        "Rare" => tr("Rare"),
        "Unique" => tr("Unique"),
        "Crafted" => tr("Crafted"),
        "Tempered" => tr("Tempered"),
        "Runeword" => tr("Runeword"),
        "Head" => tr("Head"),
        "Amulet" => tr("Amulet"),
        "Body armor" => tr("Body armor"),
        "Right hand" => tr("Right hand"),
        "Left hand" => tr("Left hand"),
        "Right ring" => tr("Right ring"),
        "Left ring" => tr("Left ring"),
        "Boots" => tr("Boots"),
        "Gloves" => tr("Gloves"),
        "Right hand (switch)" => tr("Right hand (switch)"),
        "Left hand (switch)" => tr("Left hand (switch)"),
        "Nightmare" => tr("Nightmare"),
        "Hell" => tr("Hell"),
        other => other,
    }
}

/// Item colours by quality, as the game draws names.
fn d2_quality_color(ui: &Ui, q: &str) -> Color32 {
    let dark = ui.visuals().dark_mode;
    let c = match q {
        "Unique" | "Runeword" => if dark { Color32::from_rgb(199, 179, 119) } else { Color32::from_rgb(130, 105, 40) },
        "Set" => if dark { Color32::from_rgb(80, 200, 80) } else { Color32::from_rgb(20, 120, 20) },
        "Rare" => if dark { Color32::from_rgb(230, 220, 90) } else { Color32::from_rgb(140, 120, 0) },
        "Magic" => if dark { Color32::from_rgb(120, 130, 255) } else { Color32::from_rgb(40, 50, 200) },
        "Crafted" | "Tempered" => if dark { Color32::from_rgb(230, 150, 60) } else { Color32::from_rgb(170, 90, 0) },
        _ => ui.visuals().text_color(),
    };
    c
}

/// The item table (one row per item, filtered by place and name) and the chosen item's details.
pub(super) fn d2_items(ui: &mut Ui, cx: &mut GameCtx, id: &str, base: &str, items: &[Value], by_place: bool) {
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut places: Vec<String> = vec![];
    if by_place {
        for it in items {
            let p = text(it, "Where");
            if !places.contains(&p) {
                places.push(p);
            }
        }
        places.insert(0, "All".to_string());
    }
    let shown_places: Vec<String> = places.iter().map(|p| d2_label(p).to_string()).collect();
    let place = if places.len() > 2 { places[tabs(ui, &format!("{id}_place"), &shown_places)].clone() } else { "All".to_string() };
    let q = filter_box(ui, id, &tr("Type to filter…"));
    let shown: Vec<usize> = (0..items.len())
        .filter(|&i| place == "All" || text(&items[i], "Where") == place)
        .filter(|&i| q.is_empty() || text(&items[i], "Name").to_lowercase().contains(&q) || text(&items[i], "Base").to_lowercase().contains(&q))
        .collect();
    let mut chosen = crate::game_ui::selection(ui, id).filter(|i| shown.contains(i));
    egui::ScrollArea::vertical().show_list(ui, &format!("{id}_list"), 320.0, |ui| {
        egui::Grid::new(format!("{id}_grid")).num_columns(6).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            // Plain grid (columns follow their content), so headings take their full width
            // rather than truncating to the narrow number fields below them.
            for h in [tr("Item"), tr("Quality"), tr("Where"), tr("Item level"), tr("Quantity"), tr("Sockets")] {
                ui.add(egui::Label::new(RichText::new(h).strong()).extend());
            }
            ui.end_row();
            for &i in &shown {
                let it = &items[i];
                let p = format!("{base}/{i}");
                let quality = text(it, "Quality");
                let name = text(it, "Name");
                let label = RichText::new(&name).color(d2_quality_color(ui, &quality));
                if ui.selectable_label(chosen == Some(i), label).clicked() {
                    chosen = if chosen == Some(i) { None } else { Some(i) };
                }
                ui.label(d2_label(&quality)); // i18n-ok: translated by d2_label
                let mut wh = d2_label(&text(it, "Where")).to_string();
                if let Some(slot) = it.get("Slot").and_then(Value::as_str) {
                    wh = format!("{wh} \u{00B7} {}", d2_label(slot));
                }
                ui.label(wh); // i18n-ok: a name or value from the save, or already translated
                for k in ["Item level", "Quantity", "Sockets"] {
                    if it.get(k).is_some() {
                        cx.compact(ui, &join(&p, k), 56.0);
                    } else {
                        ui.label("");
                    }
                }
                ui.end_row();
            }
        });
    });
    crate::game_ui::select(ui, id, chosen);
    match chosen.and_then(|i| items.get(i)) {
        Some(it) => {
            ui.add_space(6.0);
            ui.label(RichText::new(text(it, "Name")).strong().color(d2_quality_color(ui, &text(it, "Quality"))));
            let mut facts = vec![text(it, "Base")];
            if let Some(d) = it.get("Defense").and_then(Value::as_i64) {
                facts.push(trf("Defense {0}", &[&d]));
            }
            if let Some(d) = it.get("Durability").and_then(Value::as_str) {
                facts.push(trf("Durability {0}", &[&d]));
            }
            if let Some(n) = it.get("Stack").and_then(Value::as_i64) {
                facts.push(trf("Stack of {0}", &[&n]));
            }
            if it.get("Ethereal").and_then(Value::as_bool) == Some(true) {
                facts.push(tr("Ethereal").into());
            }
            ui.weak(facts.join("  \u{00B7}  "));
            if let Some(Value::Array(s)) = it.get("Socketed") {
                let names: Vec<&str> = s.iter().filter_map(Value::as_str).collect();
                ui.label(trf("Socketed: {0}", &[&names.join(", ")]));
            }
            for line in it.get("Properties").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                ui.label(line); // i18n-ok: a name or value from the save, or already translated
            }
        }
        None => {
            ui.weak(tr("Click an item to see its properties."));
        }
    }
    ui.weak(tr("Item level, stack size and empty sockets can be changed; names and properties are as the game shows them, in English. Sockets can't go below what's socketed, or past what the base item allows."));
}
