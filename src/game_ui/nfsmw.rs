//! Need for Speed: Most Wanted (2005): the best parts for every car.

use super::GameCtx;
use crate::fmt::nfsmw_names::PARTS;
use crate::i18n::tr;
use eframe::egui::Ui;
use serde_json::Value;

pub fn max_upgrades(ui: &Ui, cx: &mut GameCtx, title: &str, t_path: &str, keys: &[String]) {
    let mut low = vec![];
    for key in keys {
        for part in PARTS {
            let level = format!("{t_path}/{key}/Upgrades/{part}");
            if let Some((_, best)) = cx.tree.and_then(|t| t.range(&level)) {
                low.push((level, best));
                low.push((format!("{t_path}/{key}/Junkman parts/{part}"), Value::Bool(true)));
            }
        }
    }
    low.retain(|(ptr, best)| cx.can_edit(ptr) && cx.get(ptr) != Some(best));
    // The button sits at the top of the screen, so the second list's needs its own name.
    let label = if title == "My Cars upgrades" { format!("{} ({})", tr("Max upgrades"), tr("My Cars upgrades")) } else { tr("Max upgrades").to_string() };
    let tip = tr("Raises every part to the best level the car can have and fits the Junkman's version of it.");
    if super::quick_action(ui, &label, tip, !low.is_empty(), tr("Every car already has the best parts.")) {
        for (ptr, best) in low {
            cx.set(&ptr, best);
        }
    }
}
