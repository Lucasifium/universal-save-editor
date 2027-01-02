//! Hyper Light Drifter: guns, outfits, upgrades and modules by name.
//! A list is a text such as `1+21+`; a table is a text such as `6=-1084059&>7=-255100&>`.

use super::simple::hyper_light_ids::{GEARBITS, GUNS, KEYS, MODULES, PLACES, SKILLS};
use super::{columns, panel, row_columns, GameCtx};
use crate::i18n::{tx, tr, trf};
use crate::widgets::choice_editor_named;
use eframe::egui::{self, RichText, Ui};
use serde_json::{json, Value};
use crate::widgets::ScrollLock;

const OUTFITS: i64 = 12;

/// The English name; the drop-downs translate it themselves.
fn outfit(id: i64) -> String {
    match id {
        0 => tx("Red").to_string(),
        1 => tx("Blue").to_string(),
        2 => tx("Fuchsia").to_string(),
        3 => tx("White").to_string(),
        4 => tx("Yellow").to_string(),
        5 => tx("Orange").to_string(),
        6 => tx("Blue-green").to_string(),
        7 => tx("Pink").to_string(),
        8 => tx("Black").to_string(),
        9 => tx("Ochre").to_string(),
        10 => tx("Purple").to_string(),
        11 => tx("New Game Plus").to_string(),
        n => n.to_string(),
    }
}

fn gun(id: i64) -> String {
    match GUNS.iter().find(|g| g.0 == id) {
        Some(g) => g.1.to_string(),
        None if id == 0 => tr("None").to_string(),
        None => id.to_string(),
    }
}

fn text<'a>(cx: &'a GameCtx, key: &str) -> Option<&'a str> {
    cx.get(key).and_then(Value::as_str)
}

fn holds(list: &str, id: &str) -> bool {
    list.split('+').any(|x| x == id)
}

/// `list` with `id` put at its end or taken out.
fn with(list: &str, id: &str, on: bool) -> String {
    let mut all: Vec<&str> = list.split('+').filter(|x| !x.is_empty() && *x != id).collect();
    if on {
        all.push(id);
    }
    all.iter().map(|x| format!("{x}+")).collect()
}

fn module_has(table: &str, key: &str, id: &str) -> bool {
    table.split('>').filter_map(|e| e.split_once('=')).any(|(k, v)| k == key && v.split('&').any(|x| x == id))
}

/// `table` with the module `id` of the area `key` added or taken out; the rest stays as it is.
fn module_set(table: &str, key: &str, id: &str, on: bool) -> String {
    let mut out = String::new();
    let mut found = false;
    for e in table.split('>').filter(|e| !e.is_empty()) {
        let Some((k, v)) = e.split_once('=').filter(|(k, _)| *k == key) else {
            out += &format!("{e}>");
            continue;
        };
        found = true;
        let mut ids: Vec<&str> = v.split('&').filter(|x| !x.is_empty() && *x != id).collect();
        if on {
            ids.push(id);
        }
        if !ids.is_empty() {
            out += &format!("{k}={}>", ids.iter().map(|x| format!("{x}&")).collect::<String>());
        }
    }
    if on && !found {
        out += &format!("{key}={id}&>");
    }
    out
}

/// A tick for whether `id` is in the list at `key`. Taking out what `worn` names sets it to 0.
fn tick(ui: &mut Ui, cx: &mut GameCtx, key: &str, id: i64, name: &str, worn: &[&str]) {
    let Some(list) = text(cx, key).map(str::to_string) else {
        ui.label("");
        return;
    };
    let was = holds(&list, &id.to_string());
    let mut on = was;
    let r = ui.add_enabled(cx.can_edit(key), egui::Checkbox::without_text(&mut on));
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, name));
    if on != was {
        cx.set(key, json!(with(&list, &id.to_string(), on)));
        for w in worn {
            if !on && cx.int(w) == Some(id) {
                cx.set(w, json!(0.0));
            }
        }
    }
}

/// What is worn or held at `at`, picked from the owned things in the list at `key`.
fn worn(ui: &mut Ui, cx: &mut GameCtx, label: &str, at: &str, key: &str, all: &[i64], name: fn(i64) -> String) {
    let Some(now) = cx.int(at) else { return };
    cx.label(ui, label, at); // i18n-ok: translated by the caller
    let list = text(cx, key).unwrap_or_default();
    let mut ids: Vec<i64> = all.iter().copied().filter(|i| *i == now || *i == 0 || holds(list, &i.to_string())).collect();
    if !ids.contains(&now) {
        ids.push(now);
    }
    let names: Vec<String> = ids.iter().map(|i| name(*i)).collect();
    if let Some(to) = choice_editor_named(ui, at, &name(now), &names, 200.0, label) {
        if let Some(id) = names.iter().position(|n| Some(n.as_str()) == to.as_str()).map(|i| ids[i]).filter(|i| *i != now) {
            cx.set(at, json!(id as f64));
            // A gun is held once: picking the other one swaps the two.
            let other = match at {
                "/eq00" => "/eq01",
                "/eq01" => "/eq00",
                _ => "",
            };
            if id != 0 && !other.is_empty() && cx.int(other) == Some(id) {
                cx.set(other, json!(now as f64));
            }
        }
    }
    ui.end_row();
}

fn number(ui: &mut Ui, cx: &mut GameCtx, label: &str, at: &str, most: i64) {
    let Some(have) = cx.int(at) else { return };
    cx.label(ui, label, at); // i18n-ok: translated by the caller
    let mut v = have;
    let r = ui.add_enabled_ui(cx.can_edit(at), |ui| crate::number_input::drag_sized(ui, [70.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut v).range(0..=most).clamp_existing_to_range(false).speed(0.1))).inner;
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, label));
    ui.weak(format!("/ {most}")); // i18n-ok: a number
    if v != have && !super::only_left(&r, have as f64, v as f64, most as f64, 0) {
        cx.set(at, json!(v as f64));
    }
    ui.end_row();
}

/// A grid of `names` with a tick per column.
fn ticks(ui: &mut Ui, id: &str, heads: &[&str], names: &[(i64, String)], mut row: impl FnMut(&mut Ui, i64, &str)) {
    super::fit_grid(ui, id, heads.len(), [18.0, 4.0]).striped(true).show(ui, |ui| {
        for h in heads {
            ui.strong(*h); // i18n-ok: translated by the caller
        }
        ui.end_row();
        for (n, name) in names {
            ui.label(name.as_str()); // i18n-ok: a name
            row(ui, *n, name);
            ui.end_row();
        }
    });
}

fn areas() -> [&'static str; 4] {
    [tr("North"), tr("East"), tr("South"), tr("West")]
}

fn area_grid(ui: &mut Ui, id: &str, count: usize, mut cell: impl FnMut(&mut Ui, usize, usize, &str)) {
    egui::ScrollArea::horizontal().id_salt((id, "scroll")).show_wide(ui, |ui| {
        egui::Grid::new(id).num_columns(count + 1).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            ui.label("");
            for n in 1..=count {
                ui.strong(n.to_string());
            }
            ui.end_row();
            for (a, area) in areas().into_iter().enumerate() {
                ui.label(area); // i18n-ok: translated above
                for n in 0..count {
                    cell(ui, a, n, &trf("{0}, number {1}", &[&area, &(n + 1)]));
                }
                ui.end_row();
            }
        });
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    panel(ui, tr("Pack"), |ui| {
        super::row_grid(ui, "hld_pack", [14.0, 5.0], 70.0).num_columns(3).striped(true).show(ui, |ui| {
            number(ui, cx, tr("Gearbits to spend"), "/gear", GEARBITS);
            number(ui, cx, tr("Keys"), "/drifterkey", KEYS);
            number(ui, cx, tr("Medkit places bought"), "/healthUp", PLACES);
            number(ui, cx, tr("Grenade places bought"), "/specialUp", PLACES);
        });
        ui.add_space(8.0);
        ui.label(RichText::new(tr("Skills")).strong());
        row_columns(ui, 220.0, SKILLS.len(), |ui, range, col| {
            egui::Grid::new(("hld_skills", col)).num_columns(2).min_col_width(0.0).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for (id, name) in &SKILLS[range] {
                    tick(ui, cx, "/skill", *id, name, &[]);
                    ui.label(*name); // i18n-ok: a name of the game
                    ui.end_row();
                }
            });
        });
    });
    panel(ui, tr("Guns"), |ui| {
        let ids: Vec<i64> = std::iter::once(0).chain(GUNS.iter().map(|g| g.0)).collect();
        let names: Vec<(i64, String)> = GUNS.iter().map(|g| (g.0, g.1.to_string())).collect();
        columns(ui, 420.0, 2, |ui, i| {
            if i == 0 {
                super::row_grid(ui, "hld_held", [14.0, 5.0], 200.0).striped(true).show(ui, |ui| {
                    worn(ui, cx, tr("First gun"), "/eq00", "/sc", &ids, gun);
                    worn(ui, cx, tr("Second gun"), "/eq01", "/sc", &ids, gun);
                });
            } else {
                ticks(ui, "hld_guns", &[tr("Gun"), tr("Owned"), tr("Upgraded")], &names, |ui, id, name| {
                    tick(ui, cx, "/sc", id, &format!("{name}, {}", tr("Owned")), &["/eq00", "/eq01"]);
                    tick(ui, cx, "/scUp", id, &format!("{name}, {}", tr("Upgraded")), &[]);
                });
            }
        });
    });
    panel(ui, tr("Outfits"), |ui| {
        let ids: Vec<i64> = (0..OUTFITS).collect();
        // The red outfit is the one every drifter starts with.
        let names: Vec<(i64, String)> = (1..OUTFITS).map(|i| (i, crate::i18n::tr_any(&outfit(i)).to_string())).collect();
        columns(ui, 420.0, 2, |ui, i| {
            if i == 0 {
                super::row_grid(ui, "hld_worn", [14.0, 5.0], 200.0).striped(true).show(ui, |ui| {
                    worn(ui, cx, tr("Cloak"), "/cape", "/cCapes", &ids, outfit);
                    worn(ui, cx, tr("Sword"), "/sword", "/cSwords", &ids, outfit);
                    worn(ui, cx, tr("Companion"), "/compShell", "/cShells", &ids, outfit);
                });
            } else {
                ticks(ui, "hld_outfits", &[tr("Outfit"), tr("Cloak"), tr("Sword"), tr("Companion")], &names, |ui, id, name| {
                    for (list, at, what) in [("/cCapes", "/cape", tr("Cloak")), ("/cSwords", "/sword", tr("Sword")), ("/cShells", "/compShell", tr("Companion"))] {
                        tick(ui, cx, list, id, &format!("{name}, {what}"), &[at]);
                    }
                });
            }
        });
    });
    panel(ui, tr("World"), |ui| {
        columns(ui, 420.0, 2, |ui, i| {
            if i == 0 {
                ui.label(RichText::new(tr("Modules")).strong());
                ui.weak(tr("The modules you have found in each area. They light up its pillar and open its module doors."));
                area_grid(ui, "hld_modules", 8, |ui, a, n, name| {
                    let Some(table) = text(cx, "/cl").map(str::to_string) else { return };
                    let (key, ids) = MODULES[a];
                    let was = module_has(&table, key, ids[n]);
                    let mut on = was;
                    let r = ui.add_enabled(cx.can_edit("/cl"), egui::Checkbox::without_text(&mut on));
                    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, name));
                    if on != was {
                        cx.set("/cl", json!(module_set(&table, key, ids[n], on)));
                    }
                });
            } else {
                ui.label(RichText::new(tr("Monoliths read")).strong());
                area_grid(ui, "hld_tablets", 4, |ui, a, n, name| {
                    // Numbered 1 to 16: north, south, east, west.
                    let first = [1, 9, 5, 13][a];
                    tick(ui, cx, "/tablet", first + n as i64, name, &[]);
                });
                ui.add_space(8.0);
                ui.label(RichText::new(tr("Warp points")).strong());
                ui.horizontal_wrapped(|ui| {
                    for (id, name) in [(4, tr("Town")), (1, tr("North")), (0, tr("East")), (3, tr("South")), (2, tr("West"))] {
                        tick(ui, cx, "/warp", id, name, &[]);
                        ui.label(name); // i18n-ok: translated above
                        ui.add_space(12.0);
                    }
                });
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_and_tables_keep_the_rest_of_their_text() {
        assert_eq!(with("21+1+", "43", true), "21+1+43+");
        assert_eq!(with("21+1+43+", "1", false), "21+43+");
        assert!(holds("21+1+", "1") && !holds("21+", "1"));
        let t = "2=294991&-514983&>9=206139&>13=294991.10&>";
        assert!(module_has(t, "9", "206139") && !module_has(t, "2", "206139"));
        assert_eq!(module_set(t, "9", "101387", true), "2=294991&-514983&>9=206139&101387&>13=294991.10&>");
        assert_eq!(module_set(t, "9", "206139", false), "2=294991&-514983&>13=294991.10&>");
        assert_eq!(module_set(t, "6", "-1084059", true), format!("{t}6=-1084059&>"));
        assert_eq!(module_set("", "6", "-1084059", true), "6=-1084059&>");
    }
}
