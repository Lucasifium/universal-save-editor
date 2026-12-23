//! Screen for God of War (2018).

use super::*;

/// "Add equipment": a drop-down per piece the save doesn't have, grouped by type.
pub(super) fn gow_add_panel(ui: &mut Ui, cx: &mut GameCtx, base: &str, id: &str, note: &str) {
    let add = join(base, "Add equipment");
    let cats = keys(cx, &add);
    if cats.is_empty() {
        return;
    }
    panel(ui, "Add equipment", |ui| {
        for c in &cats {
            let p = join(&add, c);
            let rows: Vec<(String, String)> = keys(cx, &p).into_iter().map(|k| (k.clone(), join(&p, &k))).collect();
            let chosen = rows.iter().filter(|(_, p)| cx.text(p).is_some_and(|v| v != "Don't add")).count();
            let title = if chosen > 0 { trf("{0} ({1}, {2} to add)", &[c, &rows.len(), &chosen]) } else { format!("{c} ({})", rows.len()) };
            egui::CollapsingHeader::new(title).id_salt((id, c.as_str())).show(ui, |ui| {
                value_rows(ui, cx, &format!("{id}_{c}"), &rows);
            });
        }
        ui.weak(note); // i18n-ok: a name or value from the save, or already translated
    });
}

/// Asked of the app: open the "Back up this save" dialog (set by [`story_guard`]).
pub const STORY_BACKUP_REQUEST: &str = "story_backup_request";

/// The warning shown above every story and choice editor, and its lock: the controls inside
/// stay disabled until the person keeps a named backup or says they accept the risk (once per
/// run of the editor).
pub(crate) fn story_guard(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    let ack = egui::Id::new("story_edits_acknowledged");
    let ok = ui.ctx().data(|d| d.get_temp::<bool>(ack)).unwrap_or(false);
    let warn = crate::theme::fg(ui, crate::theme::WARN);
    egui::Frame::group(ui.style()).stroke(egui::Stroke::new(1.0_f32, warn)).show(ui, |ui| {
        ui.label(RichText::new(tr("Experimental: editing story decisions")).strong().color(warn));
        ui.label(tr("Changing story flags and choices can break quests, soft-lock the game or stop it from being completed. Treat it as experimental, with no guarantee the save can still be finished, and use it only if you know what you're doing. Keep a backup first so you can go back (Backups \u{203A} Open save manager restores it). The file as it was is also backed up automatically when you save."));
        if !ok {
            ui.horizontal_wrapped(|ui| {
                if !cfg!(target_arch = "wasm32") && ui.button(tr("Back up this save first\u{2026}")).clicked() {
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(egui::Id::new(STORY_BACKUP_REQUEST), true);
                        d.insert_temp(ack, true);
                    });
                }
                if ui.button(tr("I understand, let me edit")).clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(ack, true));
                }
            });
        }
    });
    ui.add_enabled_ui(ok, body);
}

/// The keys of the object at `p`, in order.
/// A filterable list of an Infinity Engine save's global variables.
pub(crate) fn panel_globals(ui: &mut Ui, cx: &mut GameCtx, names: &[String]) {
    panel(ui, &trf("Global variables ({0})", &[&names.len()]), |ui| story_guard(ui, |ui| {
        let q = filter_box(ui, "ie_globals", tr("e.g. CHAPTER, JOINED, QUEST"));
        let rows: Vec<(String, String)> = names.iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).take(400).map(|k| (k.clone(), join("/Global variables", k))).collect();
        egui::ScrollArea::vertical().show_list(ui, "ie_globals_scroll", 320.0, |ui| value_rows(ui, cx, "ie_g", &rows));
        ui.weak(tr("The game's own story counters: quest stages, who has joined or died, what was said. Most are 0 or 1, some count up. Changing one can skip or repeat a scene, so change few and keep the backup. Shows 400 at a time: use the filter."));
    }));
}

pub fn gow2018(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(170, 40, 30);
    let slots = keys(cx, "");
    if slots.is_empty() {
        return;
    }
    let labels: Vec<String> = slots.iter().map(|s| format!("{s}: {}", cx.text(&join(&join("", s), "Saved")).unwrap_or_default())).collect();
    let t = tabs(ui, "gow_slot", &labels);
    let base = join("", &slots[t]);
    let title = cx.text(&join(&base, "Title")).unwrap_or_default();
    hero(ui, accent, "God of War", &title, |ui| {
        cx.tile(ui, "Hacksilver", &join(&base, "Hacksilver"), accent);
        cx.tile(ui, "Experience", &join(&base, "Experience"), accent);
    });
    let res = join(&base, "Resources");
    let rows: Vec<(String, String)> = keys(cx, &res).into_iter().map(|k| (k.clone(), join(&res, &k))).collect();
    if !rows.is_empty() {
        panel(ui, "Resources", |ui| {
            value_rows(ui, cx, "gow_res", &rows);
            ui.weak(tr("Includes Yggdrasil's dew (the stat boosts). Resources this save hasn't found yet aren't listed."));
        });
    }
    let eq = join(&base, "Equipment owned");
    let cats = keys(cx, &eq);
    if !cats.is_empty() {
        panel(ui, "Equipment owned", |ui| {
            for c in &cats {
                let list: Vec<String> = cx
                    .get(&join(&eq, c))
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                egui::CollapsingHeader::new(format!("{c} ({})", list.len())).id_salt(("gow_eq", c)).show(ui, |ui| {
                    for n in list {
                        ui.label(n); // i18n-ok: a name or value from the save, or already translated
                    }
                });
            }
            ui.weak(tr("Each upgrade level is its own entry."));
        });
    }
    gow_add_panel(
        ui,
        cx,
        &base,
        &format!("gow_add_{t}"),
        tr("Pieces this save doesn't have at any level. They're added at their base level when you save; upgrade them at a shop in the game. Up to 32 at a time. Keep a copy of game.sav until you've loaded the save in the game."),
    );
}
