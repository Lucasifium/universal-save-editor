//! Rain World: each campaign's numbers, passages, echoes and reputation, and what is unlocked for good.

use super::{panel, quick_action, tabs, GameCtx};
use crate::i18n::{tr, trf, tx};
use crate::json_view::pointer_escape;
use crate::widgets::ListBox as _;
use eframe::egui::{self, Ui};
use serde_json::Value;

static NUMBERS: [&str; 12] = [
    tx("Cycle"),
    tx("Food"),
    tx("Karma (0 to 9)"),
    tx("Karma cap (0 to 9)"),
    tx("Karma flower (0 or 1)"),
    tx("Mark of communication"),
    tx("Neuron glow"),
    tx("Citizen ID drone"),
    tx("Deaths"),
    tx("Cycles survived"),
    tx("Food eaten"),
    tx("Seconds alive"),
];

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

/// The keys of an object, in the save's order.
fn keys(cx: &GameCtx, at: &str) -> Vec<String> {
    match cx.get(at) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    }
}

pub(super) fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let names: Vec<String> = match cx.get("/Campaigns") {
        Some(Value::Array(a)) => a.iter().enumerate().map(|(i, c)| c.get("Slugcat").and_then(Value::as_str).filter(|s| !s.is_empty()).map_or_else(|| format!("#{}", i + 1), str::to_string)).collect(),
        _ => vec![],
    };
    panel(ui, "Campaigns", |ui| {
        let at = join("/Campaigns", &tabs(ui, "rain_world_campaign", &names).to_string());
        if let Some(shelter) = cx.text(&join(&at, "Shelter")) {
            ui.weak(trf("Last shelter: {0}", &[&shelter]));
        }
        rows(ui, cx, &at, &NUMBERS.map(String::from), 170.0);
        ui.weak(tr("Hunter only has about 20 cycles to finish the story, so a lower cycle gives more time."));
        for (part, title, note) in [
            ("Passages", tr("Passages"), tr("A completed passage lets you travel to a shelter once. Set a used one back to Complete to travel again.")),
            ("Echoes", tr("Echoes"), tr("Meeting an echo raises the karma cap. Set that above; this only decides whether the echo is still there.")),
        ] {
            let at = join(&at, part);
            let names = keys(cx, &at);
            if !names.is_empty() {
                ui.add_space(8.0);
                ui.strong(title); // i18n-ok: translated in the list above
                rows(ui, cx, &at, &names, 150.0);
                ui.weak(note); // i18n-ok: translated in the list above
            }
        }
    });
    panel(ui, "Reputation", |ui| {
        ui.push_id("reputation", |ui| {
            let at = join("/Campaigns", &tabs(ui, "rain_world_campaign", &names).to_string());
            let at = join(&at, "Reputation");
            let kinds = keys(cx, &at);
            if kinds.is_empty() {
                return;
            }
            let at = join(&at, &kinds[tabs(ui, "rain_world_creature", &kinds)]);
            let places = keys(cx, &at);
            let low: Vec<String> = places.iter().map(|p| join(&at, p)).filter(|p| cx.num(p).is_some_and(|v| v < 1.0)).collect();
            if quick_action(ui, tr("Make them friendly everywhere"), tr("Sets the reputation with this kind of creature to 1 in every region."), !low.is_empty(), tr("They already like you as much as they can.")) {
                low.iter().for_each(|p| cx.set(p, 1.into()));
            }
            rows(ui, cx, &at, &places, 170.0);
            ui.weak(tr("From -1 (they attack on sight) to 1 (friends)."));
        });
    });
    unlocks(ui, cx);
}

/// The values under `at` in columns; the ones the save doesn't have are left out.
fn rows(ui: &mut Ui, cx: &mut GameCtx, at: &str, names: &[String], label: f32) {
    let names: Vec<&String> = names.iter().filter(|n| cx.get(&join(at, n)).is_some()).collect();
    super::columns(ui, 360.0, names.len(), |ui, i| cx.row_fixed(ui, names[i], &join(at, names[i]), label, 90.0));
}

fn unlocks(ui: &mut Ui, cx: &mut GameCtx) {
    let kinds = keys(cx, "/Unlocks");
    if kinds.is_empty() {
        return;
    }
    panel(ui, "Unlocks", |ui| {
        let base = join("/Unlocks", &kinds[tabs(ui, "rain_world_unlocks", &kinds)]);
        let mut names = keys(cx, &base);
        names.sort_by(|a, b| super::simple::natural_cmp(a, b));
        if names.iter().any(|n| cx.text(&join(&base, n)).is_some()) {
            rows(ui, cx, &base, &names, 150.0);
            ui.weak(tr("Finishing a campaign opens the next ones in the menu."));
            return;
        }
        let ticks: Vec<(String, bool, bool)> = names
            .iter()
            .map(|n| (n.clone(), cx.get(&join(&base, n)) == Some(&Value::Bool(true)), cx.modified(&join(&base, n))))
            .collect();
        if quick_action(ui, tr("Unlock everything in this list"), tr("As if you had found the token of each."), ticks.iter().any(|t| !t.1), tr("Everything is unlocked already.")) {
            for t in ticks.iter().filter(|t| !t.1) {
                cx.set(&join(&base, &t.0), true.into());
            }
        }
        ui.label(trf("{0} of {1}", &[&ticks.iter().filter(|t| t.1).count(), &ticks.len()]));
        egui::ScrollArea::vertical().show_list(ui, ("rain_world_list", &base), 420.0, |ui| {
            if let Some(i) = super::worldbox::ticks(ui, &base, &ticks) {
                cx.set(&join(&base, &ticks[i].0), (!ticks[i].1).into());
            }
        });
    });
}
