//! Screen for EU4 / CK2.

use super::*;

const EU4_TILES: [(&str, &str); 10] = [
    ("Treasury", "treasury"),
    ("Manpower", "manpower"),
    ("Sailors", "sailors"),
    ("Prestige", "prestige"),
    ("Stability", "stability"),
    ("Legitimacy", "legitimacy"),
    ("Army tradition", "army_tradition"),
    ("Navy tradition", "navy_tradition"),
    ("Corruption", "corruption"),
    ("Inflation", "inflation"),
];

pub fn eu4(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(150, 110, 60);
    let tag = cx.text("/player").unwrap_or_default();
    let c = join("/countries", &tag);
    let date = cx.text("/date").unwrap_or_default();
    let name = cx.text(&format!("{c}/name")).or_else(|| cx.text("/displayed_country_name")).filter(|n| !n.is_empty()).unwrap_or_else(|| tag.clone());
    let tag = if name == tag { String::new() } else { format!("{tag}  \u{00B7}  ") };
    hero(ui, accent, &name, &format!("{date}  \u{00B7}  {tag}Europa Universalis IV"), |ui| {
        for (label, k) in EU4_TILES {
            cx.tile(ui, label, &join(&c, k), accent);
        }
    });
    // Monarch power: "powers = { adm dip mil }".
    let pw = format!("{c}/powers");
    if cx.get(&pw).and_then(Value::as_array).is_some_and(|a| a.len() >= 3) {
        panel(ui, "Monarch power", |ui| {
            // Side by side where there is room, one under the other on a phone.
            let names = ["Administrative", "Diplomatic", "Military"];
            columns(ui, 260.0, names.len(), |ui, i| {
                cx.row_fixed(ui, names[i], &format!("{pw}/{i}"), 110.0, 80.0);
            });
        });
    }
    crate::game_ui::paradox::eu4_realm(ui, cx, &c);
    panel(ui, "Country", |ui| {
        if cx.get(&c).is_none() {
            ui.weak(tr("The player's country isn't in this save."));
            return;
        }
        let q = filter_box(ui, "eu4", tr("e.g. mercantilism"));
        // Codes without a known name (compressed ironman saves) stay in Advanced.
        let rows = scalar_rows(cx, &c, |k, v| v.is_number() && !k.starts_with("0x") && (q.is_empty() || k.contains(&q)));
        egui::ScrollArea::vertical().show_list(ui, "eu4_c", 360.0, |ui| value_rows(ui, cx, "eu4_rows", &rows));
        ui.weak(tr("Development and the number of cities are totals of the country's provinces (base tax, production and manpower): changing a total here does not change the provinces."));
    });
    ui.weak(tr("Stability runs \u{2212}3 to 3; prestige and legitimacy up to 100. Ironman saves are edited in place and stay ironman; the game may stop awarding achievements for an edited campaign."));
}

pub fn ck2(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(140, 50, 60);
    let id = cx.int("/player/id").unwrap_or(0);
    let ch = format!("/character/{id}");
    let date = cx.text("/date").unwrap_or_default();
    let name = cx.text(&format!("{ch}/bn")).or_else(|| cx.text(&format!("{ch}/birth_name"))).unwrap_or_else(|| trf("Character {0}", &[&id]));
    hero(ui, accent, &name, &format!("{date}  \u{00B7}  Crusader Kings II"), |ui| {
        for (label, ks) in [("Wealth", ["wealth", "wea"]), ("Prestige", ["prestige", "prs"]), ("Piety", ["piety", "piety"])] {
            if let Some(k) = ks.iter().find(|k| cx.get(&join(&ch, k)).is_some()) {
                cx.tile(ui, label, &join(&ch, k), accent);
            }
        }
    });
    panel(ui, "Ruler", |ui| {
        if cx.get(&ch).is_none() {
            ui.weak(tr("The player's character isn't in this save."));
            return;
        }
        let rows = scalar_rows(cx, &ch, |_, v| v.is_number() || v.is_string());
        value_rows(ui, cx, "ck2_rows", &rows);
        if let Some(Value::Array(a)) = cx.get(&format!("{ch}/att")) {
            let n = a.len().min(5);
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Attributes")).strong());
            ui.horizontal_wrapped(|ui| {
                for (i, label) in ["Diplomacy", "Martial", "Stewardship", "Intrigue", "Learning"].iter().take(n).enumerate() {
                    cx.label(ui, label, &format!("{ch}/att/{i}"));
                    cx.editor(ui, &format!("{ch}/att/{i}"), 60.0);
                    ui.add_space(8.0);
                }
            });
        }
    });
}
