//! Screen for The Witcher 3.

use super::*;

pub fn witcher3(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(170, 30, 30);
    let level = cx.int("/Geralt/Level").map(|l| trf("Level {0}", &[&l])).unwrap_or_default();
    hero(ui, accent, "Geralt of Rivia", &level, |ui| {
        cx.tile(ui, "Crowns", "/Geralt/Crowns", accent);
        cx.tile(ui, "Level", "/Geralt/Level", accent);
        cx.tile(ui, "Unspent skill points", "/Geralt/Skill points/Unspent", accent);
    });
    panel(ui, "Progress", |ui| {
        value_rows(ui, cx, "w3_prog", &[
            ("Skill points spent".into(), "/Geralt/Skill points/Spent".into()),
            ("Experience toward next level".into(), "/Geralt/Experience/Toward next level".into()),
            ("Experience of earlier levels".into(), "/Geralt/Experience/Earlier levels".into()),
        ]);
        if cx.get("/Geralt/Skill points/Unspent").is_none() {
            ui.weak(tr("This save has no unspent skill points: the game doesn't store a 0, so there's nothing here to raise; earn one in the game first."));
        }
        ui.weak(tr("The experience of earlier levels is what the level Geralt has now took in all, so change it together with the level."));
    });
    witcher3_gear(ui, cx);
    witcher3_items(ui, cx);
    witcher3_gwent(ui, cx);
    story(ui, cx, accent);
}

/// A tab per group under `base`, a filter, and the group's values in a scrolling list.
pub(super) fn grouped_rows(ui: &mut Ui, cx: &mut GameCtx, id: &str, base: &str, hint: &str) {
    let groups = keys(cx, base);
    let t = tabs(ui, id, &groups);
    let Some(group) = groups.get(t) else { return };
    let q = filter_box(ui, id, hint);
    let group = join(base, group);
    let rows: Vec<(String, String)> = keys(cx, &group).into_iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).map(|k| (k.clone(), join(&group, &k))).collect();
    egui::ScrollArea::vertical().show_list(ui, (id, t), 380.0, |ui| value_rows(ui, cx, &format!("{id}_{t}"), &rows));
}

/// Every value two levels under `base` that can be changed.
fn witcher3_leaves(cx: &GameCtx, base: &str) -> Vec<String> {
    let groups = keys(cx, base).into_iter().map(|g| join(base, &g));
    groups.flat_map(|g| keys(cx, &g).into_iter().map(|k| join(&g, &k)).collect::<Vec<_>>()).filter(|p| cx.can_edit(p)).collect()
}

fn witcher3_gear(ui: &mut Ui, cx: &mut GameCtx) {
    if keys(cx, "/Gear").is_empty() {
        return;
    }
    panel(ui, "Gear", |ui| {
        grouped_rows(ui, cx, "w3_gear", "/Gear", tr("Type to filter…"));
        ui.weak(tr("Each piece's condition, up to 100. A * marks what Geralt has equipped."));
    });
    let worn: Vec<String> = witcher3_leaves(cx, "/Gear").into_iter().filter(|p| cx.num(p).is_some_and(|v| v < 100.0)).collect();
    if crate::game_ui::quick_action(ui, tr("Repair all items"), tr("Sets every weapon and armour piece Geralt carries to full condition."), !worn.is_empty(), tr("Nothing is damaged.")) {
        worn.iter().for_each(|p| cx.set(p, Value::from(100.0)));
    }
}

fn witcher3_items(ui: &mut Ui, cx: &mut GameCtx) {
    if !keys(cx, "/Inventory").is_empty() {
        panel(ui, "Inventory", |ui| {
            grouped_rows(ui, cx, "w3_items", "/Inventory", tr("Type to filter…"));
            crafting::offer(Game::Witcher3, ui, cx);
            ui.weak(tr("Counts stop at the most one stack holds. Quest items and things that don't stack are shown only."));
        });
    }
    if !keys(cx, "/Add items").is_empty() {
        panel(ui, "Add items", |ui| {
            grouped_rows(ui, cx, "w3_add", "/Add items", tr("Type to filter…"));
            ui.weak(tr("Things Geralt isn't carrying. Set how many to put in his bag when you save."));
        });
    }
}

fn witcher3_gwent(ui: &mut Ui, cx: &mut GameCtx) {
    if keys(cx, "/Gwent").is_empty() {
        return;
    }
    panel(ui, "Gwent cards", |ui| {
        grouped_rows(ui, cx, "w3_gwent", "/Gwent", tr("Type to filter…"));
        ui.weak(tr("A number is how many copies you own. Cards you don't have yet can be added, one copy each."));
    });
    let missing: Vec<String> = witcher3_leaves(cx, "/Gwent").into_iter().filter(|p| cx.text(p).as_deref() == Some("Don't add")).collect();
    if crate::game_ui::quick_action(ui, tr("Add missing Gwent cards"), tr("Adds one copy of every card and leader you don't own yet."), !missing.is_empty(), tr("No card is missing.")) {
        missing.iter().for_each(|p| cx.set(p, Value::from("Add")));
    }
}
