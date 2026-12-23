//! Screen for Persona 3 Reload.

use super::*;

pub fn p3r(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(40, 150, 230);
    // Episode Aigis is hers from the start; The Journey is the protagonist's.
    let leader = if cx.get("/Aigis/Yen").is_some() { "Aigis" } else { "Protagonist" };
    let own = join("/Party", leader);
    hero(ui, accent, "Persona 3 Reload", leader, |ui| {
        cx.tile(ui, "Yen", &format!("/{leader}/Yen"), accent);
        cx.tile(ui, "Level", &join(&own, "Level"), accent);
        cx.tile(ui, "Experience", &join(&own, "Experience"), accent);
        cx.tile(ui, "HP", &join(&own, "HP"), accent);
        cx.tile(ui, "SP", &join(&own, "SP"), accent);
    });
    let bonds = cx.get("/Social stats").is_some();
    let mut pages = vec!["Party".to_string(), "Personas".into(), "Compendium".into()];
    if bonds {
        pages.push("Social Links and stats".into());
    }
    pages.push("Items".into());
    match crate::game_ui::pages(ui, "p3r_tab", &pages) {
        0 => p3r_party(ui, cx, leader),
        1 => persona_stock(ui, cx, "p3r", tr("Pick a Persona for any slot, empty ones included, and it arrives as it starts out, with its own level, stats and skills. DLC Personas are listed once the save has them.")),
        2 => persona_compendium(ui, cx, "", accent),
        3 if bonds => p3r_bonds(ui, cx),
        _ => p3r_items(ui, cx),
    }
}

fn p3r_party(ui: &mut Ui, cx: &mut GameCtx, leader: &str) {
    if cx.get("/Difficulty").is_some() {
        panel(ui, "Difficulty", |ui| {
            let levels = ["Peaceful", "Easy", "Normal", "Hard", "Merciless"].map(|n| (n, Value::from(n)));
            cx.difficulty(ui, "Difficulty", "/Difficulty", &levels);
        });
    }
    let party: Vec<(String, String)> = keys(cx, "/Party").into_iter().filter(|k| k != leader).map(|k| (k.clone(), join("/Party", &k))).collect();
    if party.is_empty() {
        return;
    }
    panel(ui, "Party", |ui| {
        persona_numbers(ui, cx, "p3r_party", &party, true);
        ui.weak(tr("Setting a level also sets the experience it starts at. Stats stay as they are."));
    });
    panel(ui, "Skills", |ui| persona_names(ui, cx, "p3r_party_skills", &party, false));
}

/// The carried Personas under `/Personas`: level and stats, then who they are and their skills.
pub(super) fn persona_stock(ui: &mut Ui, cx: &mut GameCtx, id: &str, note: &str) {
    let (slots, filled) = persona_slots(cx, "/Personas");
    if !filled.is_empty() {
        panel(ui, "Level and stats", |ui| {
            persona_numbers(ui, cx, &format!("{id}_personas"), &filled, false);
            ui.weak(tr("Setting a level also sets the experience it starts at. Stats stay as they are."));
        });
    }
    panel(ui, "Personas and skills", |ui| {
        persona_names(ui, cx, &format!("{id}_names"), &slots, false);
        ui.weak(note); // i18n-ok: translated by the caller
    });
}

pub(super) fn social_links(ui: &mut Ui, cx: &mut GameCtx, id: &str, note: &str) {
    let rows: Vec<(String, String)> = keys(cx, "/Social links").into_iter().map(|k| (k.clone(), join("/Social links", &k))).collect();
    if !rows.is_empty() {
        panel(ui, "Social Links", |ui| {
            value_rows(ui, cx, id, &rows);
            ui.weak(note); // i18n-ok: translated by the caller
        });
    }
}

fn p3r_bonds(ui: &mut Ui, cx: &mut GameCtx) {
    panel(ui, "Social stats", |ui| {
        let rows: Vec<(String, String)> = ["Academics", "Charm", "Courage"].iter().map(|s| (s.to_string(), join("/Social stats", s))).collect();
        value_rows(ui, cx, "p3r_soc", &rows);
        ui.weak(tr("Points in each stat. The top rank needs 230 in Academics, 100 in Charm and 80 in Courage."));
    });
    social_links(ui, cx, "p3r_links", tr("Only the links you have started are listed. Raising a rank skips its scenes."));
}

fn p3r_items(ui: &mut Ui, cx: &mut GameCtx) {
    const ORDER: [&str; 9] = ["Consumables", "Materials", "Skill cards", "Weapons", "Armour", "Footwear", "Accessories", "Costumes", "Event items"];
    persona_items(ui, cx, "", "p3r_items", &ORDER, tr("How many of each item you carry, up to 99. Costumes are 0 or 1. Event items are shown, not changed."));
}
