//! Screen for Persona 4 Golden.

use super::*;

/// The item categories of the Persona 4 Golden save, listed so their names are translated.
#[allow(dead_code)] // read by the translation test
const P4G_CATEGORIES: [&str; 5] = [crate::i18n::tx("Skill cards"), crate::i18n::tx("Books"), crate::i18n::tx("Bugs"), crate::i18n::tx("Costumes"), crate::i18n::tx("Shelf items")];

pub fn p4g(ui: &mut Ui, cx: &mut GameCtx) {
    // The PlayStation 2 original has no skill cards.
    let title = if cx.get("/Items/Skill cards").is_some() { "Persona 4 Golden" } else { "Persona 4" };
    let accent = Color32::from_rgb(230, 190, 30);
    hero(ui, accent, title, "Protagonist", |ui| {
        cx.tile(ui, "Yen", "/Protagonist/Yen", accent);
        cx.tile(ui, "Level", "/Protagonist/Level", accent);
        cx.tile(ui, "Experience", "/Protagonist/Experience", accent);
        cx.tile(ui, "HP", "/Protagonist/HP", accent);
        cx.tile(ui, "SP", "/Protagonist/SP", accent);
    });
    let pages = ["Party".to_string(), "Personas".into(), "Compendium".into(), "Social Links and stats".into(), "Items".into()];
    match crate::game_ui::pages(ui, "p4g_tab", &pages) {
        0 => p4g_party(ui, cx),
        1 => persona_stock(ui, cx, "p4g", tr("Pick a Persona for any slot, empty ones included, and it arrives as it starts out, with its own level, stats and skills.")),
        2 => persona_compendium(ui, cx, "", accent),
        3 => p4g_bonds(ui, cx),
        _ => {
            const ORDER: [&str; 11] = ["Consumables", "Materials", "Skill cards", "Books", "Vegetables", "Fish", "Bugs", "Minerals", "Armor", "Accessories", "Costumes"];
            persona_items(ui, cx, "", "p4g_items", &ORDER, tr("The count of each item you can carry, from 0 to 99. Key items are left out."));
        }
    }
}

fn p4g_party(ui: &mut Ui, cx: &mut GameCtx) {
    let party: Vec<(String, String)> = keys(cx, "/Party").into_iter().map(|k| (k.clone(), join("/Party", &k))).collect();
    if party.is_empty() {
        return;
    }
    panel(ui, "Party", |ui| {
        persona_numbers(ui, cx, "p4g_party", &party, true);
        ui.weak(tr("Setting a level also sets the experience it starts at. Stats stay as they are."));
        ui.weak(tr("Friends who haven't joined yet are listed too. The game may set them again when they join."));
    });
    panel(ui, "Skills", |ui| persona_names(ui, cx, "p4g_party_skills", &party, false));
}

fn p4g_bonds(ui: &mut Ui, cx: &mut GameCtx) {
    panel(ui, "Social stats", |ui| {
        let rows: Vec<(String, String)> = ["Knowledge", "Courage", "Diligence", "Understanding", "Expression"].iter().map(|s| (s.to_string(), join("/Social stats", s))).collect();
        value_rows(ui, cx, "p4g_soc", &rows);
        ui.weak(tr("Points in each social stat; the game works out the rank from them (0 to 999)."));
    });
    social_links(ui, cx, "p4g_links", tr("Only the links you have started are listed. The ranks the story raises are shown, not changed. Raising a rank skips its scenes."));
}
