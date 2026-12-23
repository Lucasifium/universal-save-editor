//! Screens of one game each, in their own files, and what they share. As elsewhere, values are found by name and
//! simply left out when a save doesn't have them.

mod andromeda;
mod civ5;
mod civ6;
mod cyberpunk;
mod death_stranding;
mod death_stranding2;
mod diablo2;
mod diablo2_stash;
mod dying_light;
mod dying_light2;
mod eu4_ck2;
mod ff7;
mod ff7_remake;
mod ff9;
mod ffx;
mod ffx2;
mod ffxv;
mod gow2018;
mod gow_ragnarok;
mod green_hell;
mod hogwarts;
mod hogwarts_db;
mod inquisition;
mod kiwami;
mod mass_effect;
mod metro;
mod palworld_player;
mod persona3;
mod persona4;
mod persona5r;
mod persona5s;
mod re_slot;
mod renpy;
mod witcher3;
mod xcom;
mod xcom2;
mod yakuza0;
mod yakuza_de;

pub use andromeda::*;
pub use civ5::*;
pub use civ6::*;
pub use cyberpunk::*;
pub use death_stranding::*;
pub use death_stranding2::*;
pub use diablo2::*;
pub use diablo2_stash::*;
pub use dying_light::*;
pub use dying_light2::*;
pub use eu4_ck2::*;
pub use ff7::*;
pub use ff7_remake::*;
pub use ff9::*;
pub use ffx::*;
pub use ffx2::*;
pub use ffxv::*;
pub use gow2018::*;
pub use gow_ragnarok::*;
pub use green_hell::*;
pub use hogwarts::*;
pub use hogwarts_db::*;
pub use inquisition::*;
pub use kiwami::*;
pub use mass_effect::*;
pub use metro::*;
pub use palworld_player::*;
pub use persona3::*;
pub use persona4::*;
pub use persona5r::*;
pub use persona5s::*;
pub use re_slot::*;
pub use renpy::*;
pub use witcher3::*;
pub use xcom::*;
pub use xcom2::*;
pub use yakuza0::*;
pub use yakuza_de::*;
use crate::i18n::{tr, tr_any, trf};
use crate::widgets::{ListBox, ScrollLock};
use super::{columns, crafting, fact, fmt_num, hero, join, keys, panel, quick_action, tabs, words, Game, GameCtx};
use crate::json_view::pointer_escape;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

/// Pointers (at most `limit`, depth-first, in file order) of objects that have `key`.
pub fn objects_with(root: &Value, key: &str, limit: usize) -> Vec<String> {
    fn walk(v: &Value, p: &mut String, key: &str, out: &mut Vec<String>, limit: usize, depth: usize) {
        if out.len() >= limit || depth > 24 {
            return;
        }
        match v {
            Value::Object(m) => {
                if m.contains_key(key) {
                    out.push(p.clone());
                }
                for (k, x) in m {
                    if matches!(x, Value::Object(_) | Value::Array(_)) {
                        let n = p.len();
                        p.push('/');
                        p.push_str(&pointer_escape(k));
                        walk(x, p, key, out, limit, depth + 1);
                        p.truncate(n);
                    }
                }
            }
            Value::Array(a) => {
                for (i, x) in a.iter().enumerate() {
                    if matches!(x, Value::Object(_) | Value::Array(_)) {
                        let n = p.len();
                        p.push('/');
                        p.push_str(&i.to_string());
                        walk(x, p, key, out, limit, depth + 1);
                        p.truncate(n);
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    walk(root, &mut String::new(), key, &mut out, limit, 0);
    out
}

/// A filter box remembered under `id`; returns the lowercase query.
pub(super) fn filter_box(ui: &mut Ui, id: &str, hint: &str) -> String {
    let sid = egui::Id::new(("screen_filter", id));
    let mut q = ui.data(|d| d.get_temp::<String>(sid)).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label(tr("Filter:"));
        ui.add(egui::TextEdit::singleline(&mut q).hint_text(hint).desired_width(220.0));
    });
    ui.data_mut(|d| d.insert_temp(sid, q.clone()));
    q.to_lowercase()
}

/// Label + editor rows for the given (label, pointer) pairs, spread over columns.
pub(super) fn value_rows(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(String, String)]) {
    super::fit_rows(ui, cx, id, rows, 90.0, 84.0);
}

/// Every scalar (non-object) value of an object as (label, pointer) rows.
fn scalar_rows(cx: &GameCtx, base: &str, keep: impl Fn(&str, &Value) -> bool) -> Vec<(String, String)> {
    match cx.get(base) {
        Some(Value::Object(m)) => m
            .iter()
            .filter(|(k, v)| !matches!(v, Value::Object(_) | Value::Array(_)) && keep(k, v))
            .map(|(k, _)| (words(k), join(base, k)))
            .collect(),
        _ => vec![],
    }
}
