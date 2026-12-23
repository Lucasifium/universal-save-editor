//! LEGO Batman: Legacy of the Dark Knight (decrypted by `fmt::ttgames`): studs and WayneTech Chips.
//! The load menu shows its own copy of the studs, which is kept equal to the wallet.

use super::{hero, GameCtx};
use crate::fmt::ttgames::{metadata, CHIPS, STUDS};
use crate::i18n::trf;
use eframe::egui::{Color32, Ui};
use serde_json::json;

const ACCENT: Color32 = Color32::from_rgb(230, 190, 40);
const MAX_STUDS: i64 = 9_999_999;

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let secs = metadata(cx.root, "TotalPlaytime").and_then(|p| cx.int(&p)).map(|t| t / 10_000_000);
    let sub = secs.map_or_else(String::new, |s| trf("{0}:{1} played", &[&(s / 3600), &format!("{:02}", s / 60 % 60)]));
    hero(ui, ACCENT, "LEGO Batman: Legacy of the Dark Knight", &sub, |ui| {
        cx.tile(ui, "Studs", STUDS, ACCENT);
        cx.tile(ui, "WayneTech Chips", CHIPS, ACCENT);
    });
    if cx.can_edit(STUDS) {
        if super::quick_button(ui, trf("Set studs to {0}", &[&MAX_STUDS]), "") {
            cx.set(STUDS, json!(MAX_STUDS));
        }
    }
    if let Some((_, n)) = cx.edits.iter().rev().find(|(p, _)| p == STUDS).cloned() {
        if let Some(copy) = metadata(cx.root, "StudsCollected") {
            cx.set(&copy, n);
        }
    }
}
