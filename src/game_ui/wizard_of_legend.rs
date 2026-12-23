//! Wizard of Legend: every arcana and relic with a tick. The save lists them all, bought or not.

use super::dashboards::{join, keys};
use super::simple::wizard_ids::RELICS;
use super::{panel, quick_button, row_columns, GameCtx};
use crate::i18n::tr;
use crate::widgets::ListBox as _;
use eframe::egui::{self, Ui};
use serde_json::json;

const ARCANA: &str = "/skillDataDictionary";
const ITEMS: &str = "/itemDataDictionary";
const OPEN: &str = "isUnlocked";
const SIGNATURE: &str = "signatureUnlocked";

/// `DamageUp` reads "Damage Up".
fn words(id: &str) -> String {
    let mut out = String::new();
    for c in id.chars() {
        if c.is_ascii_uppercase() && out.ends_with(|b: char| b.is_ascii_lowercase()) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// `UseWindFalcon` reads "Wind Falcon"; a basic arcana and a dash keep their last word.
fn arcana(id: &str) -> String {
    let short = ["Use", "Summon", "Shoot"].iter().find_map(|p| id.strip_prefix(p)).filter(|s| s.starts_with(|c: char| c.is_ascii_uppercase()));
    words(short.unwrap_or(id))
}

fn relic(id: &str) -> String {
    RELICS.binary_search_by_key(&id, |r| r.0).map_or_else(|_| words(id), |i| RELICS[i].1.to_string())
}

fn list(ui: &mut Ui, cx: &mut GameCtx, title: &str, hint: &str, at: &str, cols: &[(&str, &str)], name: fn(&str) -> String) {
    let mut rows: Vec<(String, String)> = keys(cx, at).into_iter().map(|k| (name(&k), join(at, &k))).collect();
    if rows.is_empty() {
        return;
    }
    super::sort_by_name(&mut rows);
    panel(ui, title, |ui| {
        let locked: Vec<String> = rows.iter().flat_map(|r| cols.iter().map(|c| format!("{}/{}", r.1, c.1))).filter(|p| cx.get(p) == Some(&json!(false)) && cx.can_edit(p)).collect();
        if !locked.is_empty() && quick_button(ui, crate::i18n::labelled(tr("Unlock all"), title), tr("Ticks everything in this list.")) {
            for p in &locked {
                cx.set(p, json!(true));
            }
        }
        let q = super::screens2::filter_box(ui, at, hint);
        let shown: Vec<&(String, String)> = rows.iter().filter(|r| q.is_empty() || r.0.to_lowercase().contains(&q)).collect();
        egui::ScrollArea::vertical().show_list(ui, at, 480.0, |ui| {
            row_columns(ui, 230.0 + 80.0 * cols.len() as f32, shown.len(), |ui, range, col| {
                egui::Grid::new((at, col)).num_columns(cols.len() + 1).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    ui.strong(tr("Name"));
                    for c in cols {
                        ui.strong(c.0); // i18n-ok: translated by the caller
                    }
                    ui.end_row();
                    for (name, at) in &shown[range] {
                        cx.label_as_is(ui, name, &format!("{at}/{OPEN}"));
                        for (head, key) in cols {
                            let p = format!("{at}/{key}");
                            let was = cx.flag(&p);
                            let mut on = was;
                            let r = ui.add_enabled(cx.can_edit(&p), egui::Checkbox::without_text(&mut on));
                            r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, format!("{name}, {head}")));
                            if on != was {
                                cx.set(&p, json!(on));
                            }
                        }
                        ui.end_row();
                    }
                });
            });
        });
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    list(ui, cx, tr("Arcana spells"), tr("Find an arcana"), ARCANA, &[(tr("Unlocked"), OPEN), (tr("Signature"), SIGNATURE)], arcana);
    list(ui, cx, tr("Relics"), tr("Find a relic"), ITEMS, &[(tr("Unlocked"), OPEN)], relic);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_read_well() {
        assert!(RELICS.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(arcana("UseWindFalcon"), "Wind Falcon");
        assert_eq!(arcana("ShootFireball"), "Fireball");
        assert_eq!(arcana("WindSlashBasic"), "Wind Slash Basic");
        assert_eq!(relic("CritChanceUp"), "Analytical Monocle");
        assert_eq!(relic("PlatFinderItem"), "Plat Finder Item");
    }
}
