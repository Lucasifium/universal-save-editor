//! X4: Foundations: one button for the whole crew's skills.

use super::GameCtx;
use crate::fmt::x4::{MAX_SKILL, SKILLS};
use crate::i18n::tr;
use eframe::egui::Ui;
use serde_json::Value;

pub fn max_skills(ui: &Ui, cx: &mut GameCtx, t_path: &str, keys: &[String]) {
    let max = Value::from(MAX_SKILL as i64);
    let low: Vec<String> = keys
        .iter()
        .flat_map(|key| SKILLS.iter().map(move |(_, skill)| format!("{t_path}/{key}/{skill}")))
        .filter(|p| cx.can_edit(p) && cx.get(p) != Some(&max))
        .collect();
    let tip = tr("Sets all five skills of everyone who works for you to 15, which is five stars in the game.");
    if super::quick_action(ui, tr("Max crew skills"), tip, !low.is_empty(), tr("Everyone already has five stars in every skill.")) {
        for p in low {
            cx.set(&p, max.clone());
        }
    }
}
