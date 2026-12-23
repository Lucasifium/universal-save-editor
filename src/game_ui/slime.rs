//! Slime Rancher: the blueprints the gadget shop builds from.

use super::unlocks::{ticks, Thing, Ticks};
use super::GameCtx;
use crate::fmt::slime::GADGETS;
use crate::i18n::tr;
use eframe::egui::Ui;

/// Slime Science's own tabs, and which one a gadget is under.
const TABS: [&str; 5] = [
    crate::i18n::tx("Extractors"),
    crate::i18n::tx("Utilities"),
    crate::i18n::tx("Warp tech"),
    crate::i18n::tx("Decorations"),
    crate::i18n::tx("Curios"),
];

fn tab(id: i32) -> usize {
    match id {
        100..=199 => 0,
        200..=399 | 462 => 2,
        500..=599 | 11000..=17999 => 3,
        463..=465 | 600..=699 => 4,
        _ => 1,
    }
}

pub fn blueprints(ui: &mut Ui, cx: &mut GameCtx) {
    let offered = cx.tree.and_then(|t| t.choices("/Blueprints")).unwrap_or_default();
    let things: Vec<Thing> = GADGETS.iter().filter(|(_, name)| offered.iter().any(|o| o == name)).map(|(id, name)| ((*name).into(), name.to_string(), tab(*id))).collect();
    let t = Ticks {
        title: "Blueprints",
        key: "Blueprints",
        also: None,
        things: &things,
        sets: &TABS,
        fixed: "",
        note: tr("A ticked gadget can be built in the Lab. It still costs its newbucks and resources."),
    };
    ticks(ui, cx, &t, &[true; TABS.len()], Some((tr("Learn every blueprint"), tr("Ticks every gadget. The ones you know already stay as they are."))));
}
