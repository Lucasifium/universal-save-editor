//! Screen for Final Fantasy IX.

use super::*;

pub fn ff9(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(110, 90, 170);
    let slots: Vec<String> = match cx.root {
        Value::Object(m) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if slots.is_empty() {
        return;
    }
    let t = tabs(ui, "ff9_slot", &slots);
    let base = join("", &slots[t]);
    hero(ui, accent, "Final Fantasy IX", &slots[t], |ui| {
        cx.tile(ui, "Gil", &format!("{base}/Gil"), accent);
    });
    let party = format!("{base}/Party");
    let members: Vec<String> = match cx.get(&party) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    const COLS: [&str; 10] = ["Level", "Experience", "HP", "Max HP", "MP", "Max MP", "Strength", "Magic", "Spirit", "Speed"];
    panel(ui, "Party", |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("ff9_scroll").show_wide(ui, |ui| {
            egui::Grid::new(("ff9_party", t)).num_columns(COLS.len() + 1).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label("");
                for h in COLS {
                    ui.strong(crate::i18n::tr_any(h));
                }
                ui.end_row();
                for m in &members {
                    let p = join(&party, m);
                    ui.label(m); // i18n-ok: a name or value from the save, or already translated
                    for k in COLS {
                        cx.compact(ui, &join(&p, k), if k == "Experience" { 80.0 } else { 48.0 });
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Strength, Magic, Spirit and Speed are the base values before equipment and abilities. Level 99, HP 9999 and MP 999 are the game's limits."));
        ui.weak(tr("The game works max HP, max MP, Strength, Magic, Spirit and Speed out again when a character gains a level, so a number typed for them lasts until then."));
    });
    let learners = keys(cx, &join(&base, "Abilities"));
    if !learners.is_empty() {
        panel(ui, tr("Abilities"), |ui| {
            let who = &learners[crate::game_ui::name_tabs(ui, "ff9_ap_who", &learners).min(learners.len() - 1)];
            ap_rows(ui, cx, "ff9_ap", &join(&join(&base, "Abilities"), who));
        });
    }
    let rows = |path: &str, cx: &GameCtx| -> Vec<(String, String)> {
        match cx.get(path) {
            Some(Value::Object(m)) => m.keys().map(|k| (k.clone(), join(path, k))).collect(),
            _ => vec![],
        }
    };
    let items = rows(&format!("{base}/Items"), cx);
    if !items.is_empty() {
        panel(ui, "Items", |ui| {
            let q = filter_box(ui, "ff9_items_q", tr("e.g. potion"));
            let shown: Vec<(String, String)> = items.into_iter().filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
            egui::ScrollArea::vertical().show_list(ui, ("ff9_items", t), 320.0, |ui| value_rows(ui, cx, "ff9_items_grid", &shown));
            // A file that lists only what is carried has nothing to add from.
            if rows(&format!("{base}/Items"), cx).iter().any(|(_, p)| cx.get(p).and_then(Value::as_i64) == Some(0)) {
                ui.weak(tr("Up to 99 of each, including ones you don't have yet. Key items and cards are left alone."));
            }
        });
    }
    let records: Vec<(String, String)> = [
        ("Frogs caught", tr("Frogs caught")),
        ("Dragons defeated", tr("Dragons defeated")),
        ("Escapes", tr("Escapes")),
        ("Card games won", tr("Card games won")),
        ("Card games lost", tr("Card games lost")),
        ("Card games drawn", tr("Card games drawn")),
    ]
    .iter()
    .map(|(key, shown)| (shown.to_string(), join(&format!("{base}/Records"), key)))
    .filter(|(_, p)| cx.get(p).is_some())
    .collect();
    if !records.is_empty() {
        panel(ui, "Records", |ui| {
            value_rows(ui, cx, "ff9_records", &records);
            ui.weak(tr("Some abilities grow stronger with these totals, such as Frog Drop with frogs caught."));
        });
    }
}
