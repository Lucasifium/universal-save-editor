//! Pokémon Infinite Fusion (and other Pokémon Essentials v19+ fan games): trainer,
//! badges, difficulty, party, PC boxes and bag.

use crate::i18n::{tr, trf};
use super::{cell_grid, columns, fact, hero, meter, panel, quick_button, select, selection, tabs, Cell, GameCtx};
use crate::fmt::essentials::{self, item_name, nice, Fusion, Info, NATURES};
use crate::fmt::pif;
use crate::widgets::{self, choice_editor_named, small_button};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;
use std::sync::{Arc, OnceLock};

pub(super) const ACCENT: Color32 = Color32::from_rgb(120, 90, 200);
pub(super) const GOLD: Color32 = Color32::from_rgb(200, 160, 40);
const P: &str = "/Part 1/player";
const BOXES: &str = "/Part 1/storage_system/@boxes";
const POCKETS: [&str; 8] = ["Items", "Medicine", "Poké Balls", "TMs & HMs", "Berries", "Mail", "Battle Items", "Key Items"];
const BADGES: [&str; 16] = ["Boulder", "Cascade", "Thunder", "Rainbow", "Soul", "Marsh", "Volcano", "Earth", "Zephyr", "Hive", "Plain", "Fog", "Storm", "Mineral", "Glacier", "Rising"];
const STATS: [(&str, &str, &str); 6] = [("HP", crate::i18n::tx("HP"), "@totalhp"), ("ATTACK", crate::i18n::tx("Atk"), "@attack"), ("DEFENSE", crate::i18n::tx("Def"), "@defense"), ("SPECIAL_ATTACK", crate::i18n::tx("Sp. Atk"), "@spatk"), ("SPECIAL_DEFENSE", crate::i18n::tx("Sp. Def"), "@spdef"), ("SPEED", crate::i18n::tx("Speed"), "@speed")];

pub(super) fn len(cx: &GameCtx, p: &str) -> usize {
    cx.get(p).and_then(Value::as_array).map_or(0, Vec::len)
}

/// Species shown the way the game names it: the fusion's name and its head and body.
fn species(cx: &GameCtx, m: &str) -> (String, Option<String>) {
    let sd = format!("{m}/@species_data");
    let name = cx.text(&format!("{sd}/@real_name"));
    let sym = cx.text(&format!("{m}/@species")).unwrap_or_default();
    let fused = pif::fused_ids(&sym);
    let part = |id: u32, key: &str| cx.text(&format!("{sd}/{key}/@real_name")).unwrap_or_else(|| pif::by_id(id).map_or_else(|| format!("#{id}"), |s| s.name.to_string()));
    let parts = fused.map(|(b, h)| (part(h, "@head_pokemon"), part(b, "@body_pokemon")));
    let name = name.unwrap_or_else(|| match &parts {
        Some((h, b)) => format!("{h} / {b}"),
        None => pif::by_sym(&sym).map_or_else(|| nice(&sym), |s| s.name.to_string()),
    });
    (name, parts.map(|(h, b)| trf("{0} head, {1} body", &[&h, &b])))
}

/// What the save's reader knows about this game.
fn info(cx: &GameCtx) -> Option<Arc<Info>> {
    cx.tree?.attachment()?.downcast::<Info>().ok()
}

fn is_mon(cx: &GameCtx, m: &str) -> bool {
    cx.text(&format!("{m}/__class__")).as_deref() == Some("Pokemon")
}

fn shiny(cx: &GameCtx, m: &str) -> bool {
    cx.get(&format!("{m}/@shiny")) == Some(&Value::Bool(true))
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let name = cx.text(&format!("{P}/@name")).unwrap_or_else(|| "Trainer".into());
    let info = info(cx);
    let fusion = info.as_ref().and_then(|i| i.fusion);
    let mut sub = vec![];
    if let Some(id) = cx.int(&format!("{P}/@id")) {
        sub.push(crate::i18n::trf("ID No. {0}", &[&format!("{:05}", id & 0xFFFF)]));
    }
    let badges = (0..len(cx, &format!("{P}/@badges"))).filter(|i| cx.flag(&format!("{P}/@badges/{i}"))).count();
    sub.push(crate::i18n::trf("{0} badges", &[&badges]));
    if let Some(v) = cx.text("/Part 1/game_version") {
        sub.push(crate::i18n::trf("game version {0}", &[&v]));
    }
    hero(ui, ACCENT, &name, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Money", &format!("{P}/@money"), ACCENT);
        cx.tile(ui, "Coins", &format!("{P}/@coins"), ACCENT);
        fact(ui, "Party", &format!("{} / 6", len(cx, &format!("{P}/@party"))), ACCENT);
    });

    let money = format!("{P}/@money");
    if cx.can_edit(&money) && quick_button(ui, tr("Max money"), tr("Sets money to 999,999, the most the game holds")) {
        cx.set(&money, Value::from(essentials::MAX_MONEY));
    }
    let party: Vec<String> = (0..len(cx, &format!("{P}/@party"))).map(|i| format!("{P}/@party/{i}")).filter(|m| is_mon(cx, m)).collect();
    if quick_button(ui, tr("Max IVs (party)"), tr("Sets every IV of the Pokémon in the party to 31; their stats are worked out again")) {
        for m in &party {
            for (k, _, _) in STATS {
                let p = format!("{m}/@iv/{k}");
                if cx.can_edit(&p) {
                    cx.set(&p, Value::from(31));
                }
            }
        }
    }

    panel(ui, "Trainer", |ui| {
        let rows = [("Name", "@name", 160.0), ("Money", "@money", 120.0), ("Coins", "@coins", 120.0), ("Battle Points", "@battle_points", 120.0), ("Soot", "@soot", 120.0)];
        cx.value_grid(ui, "pif_trainer", &rows.map(|(l, k, w)| (l, format!("{P}/{k}"), w)));
        if fusion.is_some() {
            difficulty(ui, cx);
        }
    });

    badges_panel(ui, cx, &format!("{P}/@badges"), if fusion.is_some() { &BADGES } else { &[] });

    panel(ui, "Party", |ui| {
        if party.is_empty() {
            ui.weak(tr("No Pokémon in the party."));
        }
        columns(ui, 340.0, party.len(), |ui, i| mon_card(ui, cx, info.as_deref(), &party[i], &format!("pif_party{i}")));
    });

    let title = |cx: &GameCtx, m: &str| is_mon(cx, m).then(|| (format!("{}\nLv {}", species(cx, m).0, cx.int(&format!("{m}/@level")).unwrap_or(0)), shiny(cx, m)));
    boxes_panel(ui, cx, BOXES, title, |ui, cx, m, id| mon_card(ui, cx, info.as_deref(), m, id));

    bag_panel(ui, cx, "/Part 1/bag/@pockets", |ui, cx, t| pocket(ui, cx, fusion, t));
}

pub(super) fn badges_panel(ui: &mut Ui, cx: &mut GameCtx, p: &str, names: &[&str]) {
    let n = len(cx, p);
    if n == 0 {
        return;
    }
    panel(ui, "Badges", |ui| {
        ui.horizontal_wrapped(|ui| {
            for i in 0..n {
                let label = names.get(i).map_or_else(|| trf("Badge {0}", &[&(i + 1)]), |b| trf("{0} Badge", &[b]));
                cx.chip(ui, &label, &format!("{p}/{i}"), GOLD);
            }
        });
    });
}

/// The PC: a tab per box and a grid of what is in it, with the chosen Pokémon's card below.
/// `title` gives a Pokémon's text in the grid and whether it is shiny, or nothing for a free slot.
pub(super) fn boxes_panel(ui: &mut Ui, cx: &mut GameCtx, boxes: &str, title: impl Fn(&GameCtx, &str) -> Option<(String, bool)>, card: impl FnOnce(&mut Ui, &mut GameCtx, &str, &str)) {
    let nboxes = len(cx, boxes);
    if nboxes == 0 {
        return;
    }
    panel(ui, "PC boxes", |ui| {
        let slots = |cx: &GameCtx, b: usize| -> Vec<String> { (0..len(cx, &format!("{boxes}/{b}/@pokemon"))).map(|s| format!("{boxes}/{b}/@pokemon/{s}")).collect() };
        let labels: Vec<String> = (0..nboxes)
            .map(|b| {
                let name = cx.text(&format!("{boxes}/{b}/@name")).unwrap_or_else(|| format!("Box {}", b + 1));
                let n = slots(cx, b).iter().filter(|m| cx.get(&format!("{m}/@species")).is_some()).count();
                if n > 0 { format!("{name} ({n})") } else { name }
            })
            .collect();
        let t = tabs(ui, "pif_box_tab", &labels);
        let slots = slots(cx, t);
        let cells: Vec<Cell> = slots
            .iter()
            .map(|m| match title(cx, m) {
                Some((title, shiny)) => Cell { title, count: None, empty: false, modified: false, tint: shiny.then(|| Color32::from_rgb(80, 70, 20)) },
                None => Cell { title: String::new(), count: None, empty: true, modified: false, tint: None },
            })
            .collect();
        let id = format!("pif_box_sel_{t}");
        let sel = selection(ui, &id);
        if let Some(i) = cell_grid(ui, &cells, 6, sel, ACCENT) {
            select(ui, &id, if sel == Some(i) { None } else { Some(i) });
        }
        match selection(ui, &id).filter(|&i| cells.get(i).is_some_and(|c| !c.empty)) {
            Some(i) => card(ui, cx, &slots[i], &id),
            None => {
                ui.weak(tr("Click a Pokémon to edit it."));
            }
        }
    });
}

/// The bag, a tab per pocket (the first in the list is never used).
pub(super) fn bag_panel(ui: &mut Ui, cx: &mut GameCtx, pockets: &str, add: impl FnOnce(&mut Ui, &mut GameCtx, usize)) {
    let n = len(cx, pockets);
    if n > 1 {
        panel(ui, "Bag", |ui| {
            let names: Vec<String> = (1..n).map(|i| POCKETS.get(i - 1).map_or_else(|| trf("Pocket {0}", &[&i]), |s| s.to_string())).collect();
            let t = tabs(ui, "pif_bag_tab", &names) + 1;
            add(ui, cx, t);
        });
    }
}

/// What is in one bag pocket. In Infinite Fusion, whose items are known, things can be put in
/// and taken out too.
fn pocket(ui: &mut Ui, cx: &mut GameCtx, fusion: Option<Fusion>, t: usize) {
    let pp = format!("/Part 1/bag/@pockets/{t}");
    let known: Vec<&pif::Item> = fusion.filter(|_| cx.can_edit(&pp)).map(|f| f.items(t).collect()).unwrap_or_default();
    let list = cx.get(&pp).and_then(Value::as_array).cloned().unwrap_or_default();
    if list.is_empty() {
        ui.weak(tr("Nothing in this pocket."));
    }
    let held: Vec<String> = list.iter().map(|e| e[0].as_str().unwrap_or_default().trim_start_matches(':').to_string()).collect();
    egui::Grid::new(("pif_bag", t)).num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
        for (i, sym) in held.iter().enumerate() {
            let name = item_name(sym);
            cx.label(ui, &name, &format!("{pp}/{i}/1"));
            count(ui, cx, &pp, &format!("/{i}/1"), (1, essentials::MAX_PER_SLOT), 60.0, &name);
            if known.iter().any(|k| k.sym == sym) && remove_button(ui, &name) {
                let mut l = list.clone();
                l.remove(i);
                cx.set(&pp, Value::Array(l));
            }
            ui.end_row();
        }
    });
    let mut missing: Vec<String> = known.iter().filter(|k| !held.iter().any(|h| h == k.sym)).map(|k| k.name.to_string()).collect();
    missing.sort_unstable();
    if let Some(name) = add_row(ui, &format!("pif_bag_add{t}"), &missing, &tr("Item to add")) {
        if let Some(k) = known.iter().find(|k| k.name == name) {
            let mut l = list;
            l.push(serde_json::json!([format!(":{}", k.sym), 1]));
            cx.set(&pp, Value::Array(l));
        }
    }
    if known.is_empty() {
        ui.weak(tr("Up to 999 of each item. Items you don't have yet can't be added here."));
    } else {
        ui.weak(tr("Up to 999 of each item."));
    }
}

/// A drop-down and an Add button; gives back the name when it is pressed.
fn add_row(ui: &mut Ui, id: &str, names: &[String], label: &str) -> Option<String> {
    let first = names.first()?;
    let mut out = None;
    ui.horizontal_wrapped(|ui| {
        let key = egui::Id::new(id);
        let mut pick = ui.data(|d| d.get_temp::<String>(key)).filter(|p| names.contains(p)).unwrap_or_else(|| first.clone());
        if let Some(Value::String(v)) = choice_editor_named(ui, id, &pick, names, 200.0, label) {
            pick = v;
        }
        if ui.button(tr("Add")).clicked() {
            out = Some(pick.clone());
        }
        ui.data_mut(|d| d.insert_temp(key, pick));
    });
    out
}

fn remove_button(ui: &mut Ui, name: &str) -> bool {
    let tip = trf("Remove {0}", &[&name]);
    widgets::named(small_button(ui, "\u{00D7}"), egui::WidgetType::Button, &tip).on_hover_text(tip).clicked()
}

/// A number inside a list. One that was in the save has its own place there; for one added since,
/// the whole list is put back with the new number in it.
fn count(ui: &mut Ui, cx: &mut GameCtx, list: &str, at: &str, (lo, hi): (i64, i64), width: f32, name: &str) {
    let p = format!("{list}{at}");
    if cx.can_edit(&p) || !cx.can_edit(list) {
        cx.editor_named(ui, &p, width, name);
        return;
    }
    let Some(v) = cx.get(&p).cloned() else { return };
    let opts = widgets::EditOpts { spoken: Some(name), ..Default::default() };
    let edit = ui.horizontal(|ui| widgets::value_editor_ex(ui, &p, &v, true, width, &opts)).inner.edit;
    if let Some(n) = edit.and_then(|v| v.as_i64()) {
        let Some(mut l) = cx.get(list).cloned() else { return };
        if let Some(x) = l.pointer_mut(at) {
            *x = Value::from(n.clamp(lo, hi));
        }
        cx.set(list, l);
    }
}

/// Easy / Normal / Hard, which the game keeps as two switches.
fn difficulty(ui: &mut Ui, cx: &mut GameCtx) {
    let (e, h) = (essentials::SWITCH_EASY, essentials::SWITCH_HARD);
    if !(cx.can_edit(e) && cx.can_edit(h)) {
        return;
    }
    let cur = match (cx.flag(e), cx.flag(h)) {
        (true, false) => Some(0),
        (false, false) => Some(1),
        (false, true) => Some(2),
        _ => None,
    };
    let modified = cx.modified(e) || cx.modified(h);
    let mut pick = None;
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let c = if modified { crate::theme::fg(ui, crate::theme::MODIFIED) } else { ui.visuals().text_color() };
        ui.label(RichText::new(tr("Difficulty")).color(c));
        for (i, n) in ["Easy", "Normal", "Hard"].iter().enumerate() {
            if ui.selectable_label(cur == Some(i), crate::i18n::tr_any(n)).clicked() && cur != Some(i) {
                pick = Some(i);
            }
        }
    });
    if let Some(i) = pick {
        cx.set(e, Value::Bool(i == 0));
        cx.set(h, Value::Bool(i == 2));
    }
}

/// One Pokémon: name, level, nature and shininess, then IVs, EVs and the stats they give.
fn mon_card(ui: &mut Ui, cx: &mut GameCtx, info: Option<&Info>, m: &str, id: &str) {
    let fusion = info.and_then(|i| i.fusion);
    let f = |k: &str| format!("{m}/{k}");
    egui::Frame::none().fill(super::inset_fill(ui, ACCENT)).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let (sp, parts) = species(cx, m);
        let nick = cx.text(&f("@name")).filter(|s| !s.is_empty());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(nick.clone().unwrap_or_else(|| sp.clone())).size(crate::theme::size::PANEL).strong());
            if nick.is_some() {
                ui.label(RichText::new(&sp).color(crate::theme::dim(ui))); // i18n-ok: a name or value from the save, or already translated
            }
            if shiny(cx, m) {
                ui.label(RichText::new(tr("\u{2605} Shiny")).color(GOLD));
            }
        });
        if let Some(p) = parts {
            ui.label(RichText::new(p).color(crate::theme::dim(ui))); // i18n-ok: a name or value from the save, or already translated
        }
        let known = fusion.and_then(|_| pif::mon(&cx.text(&f("@species"))?));
        let mut types: Vec<String> = match &known {
            Some(k) => k.types.iter().map(|t| nice(t)).collect(),
            None => ["@type1", "@type2"].iter().filter_map(|t| cx.text(&f(&format!("@species_data/{t}")))).map(|t| nice(&t)).collect(),
        };
        types.dedup();
        let mut facts = vec![];
        if !types.is_empty() {
            facts.push(types.join(" / "));
        }
        if let Some(a) = cx.text(&f("@ability")).filter(|_| known.is_none()) {
            facts.push(crate::i18n::trf("Ability: {0}", &[&nice(&a)]));
        }
        if !facts.is_empty() {
            ui.label(RichText::new(facts.join("  \u{00B7}  ")).size(crate::theme::size::CAPTION).color(crate::theme::dim(ui)));
        }
        if let (Some(c), Some(t)) = (cx.num(&f("@hp")), cx.num(&f("@totalhp")).filter(|&t| t > 0.0)) {
            meter(ui, "HP", c, t, Color32::from_rgb(80, 180, 90));
        }
        egui::Grid::new((id, "main")).num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            if let Some(fusion) = fusion.filter(|_| known.is_some()) {
                species_rows(ui, cx, fusion, m);
            }
            nickname_row(ui, cx, m, if fusion.is_some() { essentials::MAX_NICKNAME.0 } else { essentials::MAX_NICKNAME.1 }, true);
            cx.grid_row(ui, "Level", &f("@level"), 60.0);
            cx.grid_row(ui, "Exp. Points", &f("@exp"), 110.0);
            nature_row(ui, cx, m, id);
            cx.grid_row(ui, "Happiness", &f("@happiness"), 60.0);
            if cx.can_edit(&f("@shiny")) {
                let on = shiny(cx, m);
                let c = if cx.modified(&f("@shiny")) { crate::theme::fg(ui, crate::theme::MODIFIED) } else { ui.visuals().text_color() };
                ui.label(RichText::new(tr("Shiny")).color(c));
                let mut v = on;
                if crate::widgets::named(crate::widgets::checkbox(ui, &mut v, ""), egui::WidgetType::Checkbox, &tr("Shiny")).changed() {
                    cx.set(&f("@shiny"), Value::Bool(v));
                }
                ui.end_row();
            }
            if let Some(k) = &known {
                let mut abilities: Vec<(String, String)> = k.abilities.iter().map(|(_, a)| (format!(":{a}"), pif::ability_name(a).map_or_else(|| nice(a), str::to_string))).collect();
                abilities.sort_unstable();
                abilities.dedup();
                let (ids, names): (Vec<_>, Vec<_>) = abilities.into_iter().unzip();
                pick_row(ui, cx, &tr("Ability"), &f("@ability"), &ids, &names, false);
            }
            if let Some(i) = info {
                pick_row(ui, cx, &tr("Held item"), &f("@item"), i.holdable().0, i.holdable().1, true);
                pick_row(ui, cx, &tr("Poké Ball"), &f("@poke_ball"), i.balls().0, i.balls().1, false);
            }
        });
        if known.is_none() && cx.get(&f("@species_data/@base_stats")).is_none() {
            ui.label(RichText::new(tr("This save doesn't carry the species' data (older game versions): a level is refused when the growth rates this Pokémon could have disagree on its Exp., and the stats shown here change when the game next works them out (on a level-up).")).color(crate::theme::dim(ui)));
        }
        ui.add_space(4.0);
        stats_table(ui, cx, m, id, STATS.map(|(k, label, stat)| (k.to_string(), label, stat)));
        moves(ui, cx, fusion.is_some(), &f("@moves"), id);
    });
    ui.add_space(6.0);
}

/// IVs, EVs and the stats they give: a row of (key in the IV and EV lists, label, stat).
pub(super) fn stats_table(ui: &mut Ui, cx: &mut GameCtx, m: &str, id: &str, rows: [(String, &str, &str); 6]) {
    let f = |k: &str| format!("{m}/{k}");
    super::fit_grid(ui, (id, "stats"), 4, [10.0, 3.0]).show(ui, |ui| {
        ui.weak("");
        super::grid_head(ui, &tr("IV (0–31)"));
        super::grid_head(ui, &tr("EV (0–252)"));
        super::grid_head(ui, &tr("Stat"));
        ui.end_row();
        for (k, label, stat) in &rows {
            ui.label(crate::i18n::tr_any(label));
            cx.editor_named(ui, &f(&format!("@iv/{k}")), 44.0, &format!("{}, {}", crate::i18n::tr_any(label), tr("IV (0–31)")));
            cx.editor_named(ui, &f(&format!("@ev/{k}")), 52.0, &format!("{}, {}", crate::i18n::tr_any(label), tr("EV (0–252)")));
            let c = if cx.modified(&f(stat)) { crate::theme::fg(ui, crate::theme::MODIFIED) } else { ui.visuals().strong_text_color() };
            ui.label(RichText::new(cx.int(&f(stat)).map_or_else(String::new, |v| v.to_string())).color(c));
            ui.end_row();
        }
    });
    let total: i64 = rows.iter().filter_map(|(k, _, _)| cx.int(&f(&format!("@ev/{k}")))).sum();
    let msg = trf("EVs in all: {0} of 510", &[&total]);
    if total > 510 {
        ui.colored_label(Color32::from_rgb(220, 120, 60), format!("{msg}. {}", tr("The game never gives more than 510 in all.")));
    } else {
        ui.weak(msg); // i18n-ok: a name or value from the save, or already translated
    }
}

/// Names of the Pokémon a version of the game has, A to Z.
fn species_names(last: u32) -> &'static [String] {
    static T: OnceLock<Vec<(u32, Vec<String>)>> = OnceLock::new();
    let all = T.get_or_init(|| {
        let of = |last| {
            let mut l: Vec<String> = pif::species().iter().filter(|s| s.id <= last).map(|s| s.name.to_string()).collect();
            l.sort_unstable();
            (last, l)
        };
        pif::LAST_SPECIES.into_iter().map(of).collect()
    });
    all.iter().find(|(l, _)| *l == last).map_or(&[], |(_, l)| l)
}

fn move_names() -> &'static [String] {
    static T: OnceLock<Vec<String>> = OnceLock::new();
    T.get_or_init(|| {
        let mut l: Vec<String> = pif::moves().iter().filter(|m| m.pick).map(|m| m.name.to_string()).collect();
        l.sort_unstable();
        l
    })
}

fn row_label(ui: &mut Ui, cx: &GameCtx, text: &str, p: &str) {
    let c = if cx.modified(p) { crate::theme::fg(ui, crate::theme::MODIFIED) } else { ui.visuals().text_color() };
    ui.label(RichText::new(text).color(c));
}

/// How wide a box in the second column can be with `beside` points left free after it.
fn row_width(ui: &Ui, beside: f32) -> f32 {
    (ui.available_width() - beside).clamp(80.0, 150.0)
}

/// Which Pokémon it is: one species, or the head and body of a fusion.
fn species_rows(ui: &mut Ui, cx: &mut GameCtx, fusion: Fusion, m: &str) {
    let p = format!("{m}/@species");
    let sym = cx.text(&p).unwrap_or_default();
    if !cx.can_edit(&p) || !fusion.has_species(&sym) {
        return;
    }
    let names = species_names(fusion.last_species);
    let id_of = |n: &str| pif::species().iter().find(|s| s.name == n && s.id <= fusion.last_species);
    let name_of = |id: u32| pif::by_id(id).map_or("", |s| s.name);
    let mut new = None;
    let fused = pif::fused_ids(&sym);
    row_label(ui, cx, &tr("Fusion"), &p);
    let mut on = fused.is_some();
    if widgets::named(widgets::checkbox(ui, &mut on, ""), egui::WidgetType::Checkbox, &tr("Fusion")).on_hover_text(tr("Turning this off leaves the Pokémon that is the head.")).changed() {
        new = match fused {
            Some((_, h)) => pif::by_id(h).map(|s| format!(":{}", s.sym)),
            None => pif::by_sym(&sym).map(|s| format!(":B{0}H{0}", s.id)),
        };
    }
    ui.end_row();
    let pick = |ui: &mut Ui, label: &str, cur: &str| {
        row_label(ui, cx, label, &p);
        let v = choice_editor_named(ui, &format!("{p}{label}"), cur, names, row_width(ui, 0.0), label);
        ui.end_row();
        id_of(v?.as_str()?)
    };
    if let Some((b, h)) = fused {
        if let Some(s) = pick(ui, &tr("Head"), name_of(h)) {
            new = Some(format!(":B{b}H{}", s.id));
        }
        if let Some(s) = pick(ui, &tr("Body"), name_of(b)) {
            new = Some(format!(":B{}H{h}", s.id));
        }
    } else if let Some(s) = pick(ui, &tr("Species"), pif::by_sym(&sym).map_or("", |s| s.name)) {
        new = Some(format!(":{}", s.sym));
    }
    if let Some(s) = new {
        cx.set(&p, Value::String(s));
    }
}

/// The nickname. Where it can be `empty`, leaving it so gives the species' own name back.
pub(super) fn nickname_row(ui: &mut Ui, cx: &mut GameCtx, m: &str, max: usize, empty: bool) {
    let p = format!("{m}/@name");
    let Some(v) = cx.get(&p) else { return };
    let cur = v.as_str().unwrap_or_default().to_string();
    row_label(ui, cx, &tr("Nickname"), &p);
    // What is being typed can differ from what is set: a space at the end, or nothing yet.
    let key = egui::Id::new(("pif_nick", m));
    let mut text = ui.data(|d| d.get_temp::<String>(key)).unwrap_or(cur);
    let edit = crate::widgets::line_edit(&mut text).char_limit(max).hint_text(tr("(none)")).desired_width(row_width(ui, 8.0)).margin(egui::Margin::symmetric(4.0, if crate::touch::on() { 2.0 } else { 4.0 }));
    let r = widgets::named(ui.add_enabled(cx.can_edit(&p), edit), egui::WidgetType::TextEdit, &tr("Nickname"));
    if r.changed() {
        let new = text.trim();
        if !new.is_empty() {
            cx.set(&p, Value::from(new));
        } else if empty {
            cx.set(&p, Value::Null);
        }
    }
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, text));
    } else {
        ui.data_mut(|d| d.remove_temp::<String>(key));
    }
    ui.end_row();
}

/// A drop-down of names for a value the save keeps as a symbol.
fn pick_row(ui: &mut Ui, cx: &mut GameCtx, label: &str, p: &str, ids: &[String], names: &[String], none: bool) {
    let Some(v) = cx.get(p) else { return };
    let cur = v.as_str().map(str::to_string);
    let shown = match &cur {
        Some(s) => ids.iter().position(|i| i == s).map_or_else(|| item_name(s), |i| names[i].clone()),
        None => tr("None").to_string(),
    };
    row_label(ui, cx, label, p);
    if !cx.can_edit(p) || ids.is_empty() {
        ui.label(shown); // i18n-ok: a name or value from the save, or already translated
        ui.end_row();
        return;
    }
    let removable = none && cur.is_some();
    // Beside a long label on a phone, the list makes room for the remove button.
    let width = row_width(ui, if removable { 44.0 } else { 0.0 });
    ui.horizontal(|ui| {
        if let Some(Value::String(n)) = choice_editor_named(ui, p, &shown, names, width, label) {
            if let Some(i) = names.iter().position(|x| *x == n) {
                cx.set(p, Value::from(ids[i].as_str()));
            }
        }
        if removable && remove_button(ui, &shown) {
            cx.set(p, Value::Null);
        }
    });
    ui.end_row();
}

/// The one to four moves with their PP. Only Infinite Fusion's moves are known, so elsewhere
/// they can't be swapped.
fn moves(ui: &mut Ui, cx: &mut GameCtx, known: bool, list: &str, id: &str) {
    let all = cx.get(list).and_then(Value::as_array).cloned().unwrap_or_default();
    if all.is_empty() {
        return;
    }
    let known = known && cx.can_edit(list);
    let name = |v: &Value| {
        let s = v["@id"].as_str().unwrap_or_default();
        pif::move_of(s).map_or_else(|| nice(s), |m| m.name.to_string())
    };
    let taken: Vec<String> = all.iter().map(name).collect();
    let mut new: Option<Vec<Value>> = None;
    let learn = |n: &str| pif::moves().iter().find(|m| m.pick && m.name == n).map(essentials::new_move);
    ui.add_space(4.0);
    // On a phone the names give up some width to the numbers beside them.
    let name_w = (ui.available_width() - 190.0).clamp(100.0, 150.0);
    super::fit_grid(ui, (id, "moves"), 4, [10.0, 3.0]).show(ui, |ui| {
        super::grid_head(ui, &tr("Move"));
        super::grid_head(ui, &tr("PP"));
        super::grid_head(ui, &tr("PP Ups"));
        ui.weak("");
        ui.end_row();
        for (i, n) in taken.iter().enumerate() {
            if known {
                if let Some(Value::String(v)) = choice_editor_named(ui, &format!("{list}{i}"), n, move_names(), name_w, &trf("Move {0}", &[&(i + 1)])) {
                    if let Some(m) = learn(&v).filter(|_| !taken.contains(&v)) {
                        let mut l = all.clone();
                        l[i] = m;
                        new = Some(l);
                    }
                }
            } else {
                ui.label(n); // i18n-ok: a name or value from the save, or already translated
            }
            let full = pif::move_of(all[i]["@id"].as_str().unwrap_or_default()).map_or(99, |m| essentials::full_pp(m.pp, all[i]["@ppup"].as_i64().unwrap_or(0)));
            widgets::compact(|| count(ui, cx, list, &format!("/{i}/@pp"), (0, full), 40.0, &format!("{n}, {}", tr("PP"))));
            widgets::compact(|| count(ui, cx, list, &format!("/{i}/@ppup"), (0, 3), 32.0, &format!("{n}, {}", tr("PP Ups"))));
            if known && all.len() > 1 && remove_button(ui, n) {
                let mut l = all.clone();
                l.remove(i);
                new = Some(l);
            }
            ui.end_row();
        }
    });
    if known && all.len() < 4 && ui.button(tr("Add a move")).clicked() {
        // The drop-down then picks another.
        if let Some(m) = pif::FIRST_MOVES.into_iter().filter_map(pif::move_of).find(|m| !taken.iter().any(|t| t == m.name)).map(essentials::new_move) {
            let mut l = all.clone();
            l.push(m);
            new = Some(l);
        }
    }
    if let Some(l) = new {
        cx.set(list, Value::Array(l));
    }
}

fn nature_row(ui: &mut Ui, cx: &mut GameCtx, m: &str, id: &str) {
    let p = format!("{m}/@nature");
    let Some(cur) = cx.text(&p) else { return };
    let c = if cx.modified(&p) { crate::theme::fg(ui, crate::theme::MODIFIED) } else { ui.visuals().text_color() };
    ui.label(RichText::new(tr("Nature")).color(c));
    let mut pick = None;
    ui.add_enabled_ui(cx.can_edit(&p), |ui| {
        let combo = egui::ComboBox::from_id_salt((id, "nature")).selected_text(nice(&cur)).width(row_width(ui, 0.0)).icon(crate::widgets::down_arrow).show_ui(ui, |ui| {
            for n in NATURES {
                let v = format!(":{n}");
                if ui.selectable_label(v == cur, nature_label(n)).clicked() && v != cur {
                    pick = Some(v);
                }
            }
        });
        crate::widgets::named(combo.response, egui::WidgetType::ComboBox, &tr("Nature"));
    });
    ui.end_row();
    if let Some(v) = pick {
        cx.set(&p, Value::String(v));
    }
    if let Some(s) = cx.text(&format!("{m}/@nature_for_stats")) {
        ui.weak(tr("Stats use"));
        ui.weak(trf("{0} (mint)", &[&(nice(&s))]));
        ui.end_row();
    }
}

/// "Adamant (+Atk, −Sp. Atk)".
pub(super) fn nature_label(n: &str) -> String {
    const SHORT: [&str; 5] = ["Atk", "Def", "Speed", "Sp. Atk", "Sp. Def"];
    let i = NATURES.iter().position(|x| *x == n).unwrap_or(0);
    let (up, down) = (i / 5, i % 5);
    if up == down {
        crate::i18n::trf("{0} (neutral)", &[&nice(n)])
    } else {
        format!("{} (+{}, \u{2212}{})", nice(n), SHORT[up], SHORT[down])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_read_nicely() {
        // The label is translated, so the language other tests switch must not change under it.
        assert_eq!(nice(":THUNDER_STONE"), "Thunder Stone");
        assert_eq!(nice(":DNASPLICERS"), "DNA Splicers");
        assert_eq!(nature_label("ADAMANT"), "Adamant (+Atk, \u{2212}Sp. Atk)");
        assert_eq!(nature_label("SERIOUS"), "Serious (neutral)");
    }
}
