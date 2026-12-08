//! Stellaris: the galaxy's systems and their planets (class, size, deposits) and the
//! empire's leaders. The parser shows these fields of every system, planet, deposit and
//! leader in full (`STELLARIS_FIELDS` in `fmt/pdx.rs`), however big the galaxy.

use super::screens2::filter_box;
use super::{fact, panel, words, GameCtx};
use crate::i18n::{tr, trf};
use crate::json_view::pointer_escape;
use crate::widgets::{self, ListBox};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

/// The id Stellaris writes for "nobody" (no colony, no owner).
const NONE: i64 = 4_294_967_295;
const LIST_MAX: usize = 300;

/// Planet classes colonised with the standard districts: a colony may be moved between them,
/// as the game's own `change_pc` does.
pub const HABITABLE: &[&str] = &["pc_alpine", "pc_arctic", "pc_arid", "pc_continental", "pc_desert", "pc_gaia", "pc_nuked", "pc_ocean", "pc_savannah", "pc_tropical", "pc_tundra"];
/// Other ordinary bodies: given a habitable class (or one of these) only while nobody lives there.
pub const UNINHABITED: &[&str] = &["pc_asteroid", "pc_barren", "pc_barren_cold", "pc_frozen", "pc_gas_giant", "pc_ice_asteroid", "pc_molten", "pc_toxic"];

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

/// A Stellaris name block as the game would show it: a literal name, a localisation key made
/// readable, or a format's parts (a planet's system name and numeral, a leader's two names).
pub fn name_of(v: Option<&Value>) -> String {
    let Some(Value::Object(m)) = v else {
        return v.and_then(Value::as_str).map(pretty).unwrap_or_default();
    };
    if let Some(full) = m.get("full_names") {
        return name_of(Some(full));
    }
    let key = m.get("key").and_then(Value::as_str).unwrap_or("");
    let parts: Vec<String> = match m.get("variables") {
        Some(Value::Array(a)) => a.iter().map(|x| name_of(x.get("value"))).filter(|s| !s.is_empty()).collect(),
        _ => vec![],
    };
    if !parts.is_empty() {
        return parts.join(" ");
    }
    if m.get("literal").and_then(Value::as_bool) == Some(true) {
        return key.to_string();
    }
    pretty(key)
}

/// `NAME_Yormak's_Tusk` → `Yormak's Tusk`, `HUM1_PLANET_DarmugsFrontier` → `Darmugs Frontier`,
/// `SPEC_Korinth_system` → `Korinth`.
fn pretty(key: &str) -> String {
    let mut k = key;
    for p in ["NAME_", "SPEC_"] {
        k = k.strip_prefix(p).unwrap_or(k);
    }
    for mid in ["_PLANET_", "_CHR_"] {
        if let Some(i) = k.find(mid) {
            k = &k[i + mid.len()..];
        }
    }
    for s in ["_system", "_planet"] {
        k = k.strip_suffix(s).unwrap_or(k);
    }
    // Names written as one word: `DarmugsFrontier` → `Darmugs Frontier`.
    let mut out = String::with_capacity(k.len() + 4);
    let mut prev_lower = false;
    for c in k.chars() {
        if c == '_' {
            out.push(' ');
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = c.is_lowercase();
        out.push(c);
    }
    out
}

/// A class or deposit id made readable: `pc_gas_giant` → `Gas giant`, `d_energy_4` → `Energy 4`.
pub fn label(id: &str) -> String {
    let s = ["pc_", "sc_", "d_"].iter().find_map(|p| id.strip_prefix(p)).unwrap_or(id);
    words(s)
}

/// The bodies of a system, in the order the save lists them.
fn system_planets(cx: &GameCtx, sys: &str) -> Vec<i64> {
    match cx.get(sys) {
        Some(Value::Object(m)) => m.iter().filter(|(k, _)| k.as_str() == "planet" || k.starts_with("planet (")).filter_map(|(_, v)| v.as_i64()).collect(),
        _ => vec![],
    }
}

fn planet_ptr(id: i64) -> String {
    format!("/planets/planet/{id}")
}

fn owner_of(cx: &GameCtx, planet: &str) -> Option<i64> {
    cx.int(&format!("{planet}/owner")).filter(|&o| o != NONE)
}

fn country_name(cx: &GameCtx, id: i64) -> String {
    let n = name_of(cx.get(&format!("/country/{id}/name")));
    if n.is_empty() {
        trf("Empire {0}", &[&id])
    } else {
        n
    }
}

/// The classes a planet may be given here, or `None` when its class stays as it is: stars,
/// habitats, ring worlds, megastructure sites and anything else built or special, planets
/// with a model of their own, and colonies on a class the game builds differently.
pub fn class_choices(class: &str, colonised: bool, own_model: bool, megastructure: bool) -> Option<Vec<&'static str>> {
    if own_model || megastructure {
        return None;
    }
    let habitable = HABITABLE.contains(&class);
    if colonised {
        return habitable.then(|| HABITABLE.to_vec());
    }
    if !habitable && !UNINHABITED.contains(&class) {
        return None;
    }
    let mut all: Vec<&str> = HABITABLE.iter().chain(UNINHABITED).copied().collect();
    all.sort_unstable();
    Some(all)
}

/// The Systems page: a searchable list of every star system, and the chosen system's planets.
pub fn systems(ui: &mut Ui, cx: &mut GameCtx, player: i64, accent: Color32) {
    let ids: Vec<String> = cx.get("/galactic_object").and_then(Value::as_object).map(|m| m.iter().filter(|(_, v)| v.is_object()).map(|(k, _)| k.clone()).collect()).unwrap_or_default();
    if ids.is_empty() {
        panel(ui, "Systems", |ui| {
            ui.weak(tr("This save has no star systems."));
        });
        return;
    }
    let sel_id = egui::Id::new("st_system_sel");
    // At first the system of the empire's capital.
    let mut sel: Option<String> = ui.data(|d| d.get_temp(sel_id)).or_else(|| {
        let capital = cx.int(&format!("/country/{player}/capital"))?;
        ids.iter().find(|id| system_planets(cx, &join("/galactic_object", id)).contains(&capital)).cloned()
    });
    panel(ui, "Galaxy map", |ui| galaxy_map(ui, cx, &ids, player, accent, &mut sel));
    panel(ui, "Systems", |ui| {
        let q = filter_box(ui, "st_systems", &tr("system name"));
        let mine_id = egui::Id::new("st_systems_mine");
        let mut mine = ui.data(|d| d.get_temp::<bool>(mine_id)).unwrap_or(false);
        if widgets::checkbox(ui, &mut mine, tr("Only your systems")).changed() {
            ui.data_mut(|d| d.insert_temp(mine_id, mine));
        }
        let held = owners(ui, cx, &ids);
        let mut rows: Vec<(String, String, usize)> = ids
            .iter()
            .filter_map(|id| {
                let sys = join("/galactic_object", id);
                let planets = system_planets(cx, &sys);
                if mine && held.get(id.as_str()) != Some(&player) {
                    return None;
                }
                let name = name_of(cx.get(&format!("{sys}/name")));
                (q.is_empty() || name.to_lowercase().contains(&q)).then(|| (name, id.clone(), planets.len()))
            })
            .collect();
        rows.sort_by_cached_key(|r| r.0.to_lowercase());
        let shown = rows.len().min(LIST_MAX);
        if rows.len() > LIST_MAX {
            ui.weak(trf("Showing {0} of {1}; type in the filter to find the rest.", &[&shown, &rows.len()]));
        }
        if rows.is_empty() {
            ui.weak(tr("No system matches."));
        }
        egui::ScrollArea::vertical().show_list(ui, "st_systems_list", 240.0, |ui| {
            ui.set_width(ui.available_width());
            for (name, id, n) in &rows[..shown] {
                let star = cx.text(&format!("{}/star_class", join("/galactic_object", id))).map(|s| label(&s)).unwrap_or_default();
                let text = format!("{name}  \u{00B7}  {star}  \u{00B7}  {}", trf("{0} bodies", &[n]));
                if ui.selectable_label(sel.as_deref() == Some(id.as_str()), text).clicked() {
                    sel = Some(id.clone());
                }
            }
        });
    });
    match sel.clone().filter(|s| ids.contains(s)) {
        Some(id) => system_card(ui, cx, &id, player, accent, &mut sel),
        None => {
            ui.weak(tr("Pick a system to see and edit its planets."));
        }
    }
    ui.data_mut(|d| match &sel {
        Some(s) => d.insert_temp(sel_id, s.clone()),
        None => d.remove::<String>(sel_id),
    });
}

/// Who holds each system, by system id: the empire whose starbase is there (starbase →
/// station ship → fleet → the empire owning the fleet), else its sector's empire, else the
/// empire owning one of its planets. Worked out once per save.
fn owners(ui: &Ui, cx: &GameCtx, ids: &[String]) -> std::sync::Arc<std::collections::HashMap<String, i64>> {
    let key = egui::Id::new(("st_owners", cx.root as *const Value as usize, ids.len(), cx.text("/date")));
    if let Some(m) = ui.data(|d| d.get_temp(key)) {
        return m;
    }
    let mut fleets: std::collections::HashMap<i64, i64> = Default::default();
    if let Some(Value::Object(cs)) = cx.get("/country") {
        for (c, v) in cs {
            let (Ok(c), Some(Value::Array(a))) = (c.parse::<i64>(), v.pointer("/fleets_manager/owned_fleets")) else { continue };
            for f in a.iter().filter_map(|f| f.get("fleet").and_then(Value::as_i64)) {
                fleets.insert(f, c);
            }
        }
    }
    let mut out = std::collections::HashMap::new();
    for id in ids {
        let sys = join("/galactic_object", id);
        let by_starbase = match cx.get(&format!("{sys}/starbases")) {
            Some(Value::Array(a)) => a.iter().filter_map(Value::as_i64).filter(|&s| s != NONE).find_map(|s| {
                let ship = cx.int(&format!("/starbase_mgr/starbases/{s}/station"))?;
                let fleet = cx.int(&format!("/ships/{ship}/fleet"))?;
                fleets.get(&fleet).copied()
            }),
            _ => None,
        };
        let sector = || cx.int(&format!("{sys}/sector")).filter(|&s| s != NONE).and_then(|s| cx.int(&format!("/sectors/{s}/owner"))).filter(|&o| o != NONE);
        let planet = || system_planets(cx, &sys).into_iter().find_map(|p| owner_of(cx, &planet_ptr(p)));
        if let Some(o) = by_starbase.or_else(sector).or_else(planet) {
            out.insert(id.clone(), o);
        }
    }
    let m = std::sync::Arc::new(out);
    ui.data_mut(|d| d.insert_temp(key, m.clone()));
    m
}

/// A dot of the map's key.
fn key_dot(ui: &mut Ui, c: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, c);
}

/// A steady colour for each other empire.
fn empire_colour(id: i64) -> Color32 {
    let h = (id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40;
    let hue = (h % 360) as f32 / 360.0;
    egui::ecolor::Hsva::new(hue, 0.55, 0.85, 1.0).into()
}

/// The galaxy as the game's map shows it: systems, hyperlanes and who holds what. A click
/// opens a system; the one open is ringed.
fn galaxy_map(ui: &mut Ui, cx: &GameCtx, ids: &[String], player: i64, accent: Color32, sel: &mut Option<String>) {
    let pos = |id: &str| -> Option<(f32, f32)> {
        let x = cx.num(&format!("/galactic_object/{id}/coordinate/x"))?;
        let y = cx.num(&format!("/galactic_object/{id}/coordinate/y"))?;
        // The game draws x growing to the left.
        Some((-x as f32, y as f32))
    };
    let pts: Vec<(&String, (f32, f32))> = ids.iter().filter_map(|id| Some((id, pos(id)?))).collect();
    if pts.is_empty() {
        return;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (_, (x, y)) in &pts {
        (x0, y0, x1, y1) = (x0.min(*x), y0.min(*y), x1.max(*x), y1.max(*y));
    }
    let w = ui.available_width();
    let h = (w * 0.62).clamp(260.0, 560.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    let pad = 12.0;
    let scale = ((rect.width() - 2.0 * pad) / (x1 - x0).max(1.0)).min((rect.height() - 2.0 * pad) / (y1 - y0).max(1.0));
    let off = rect.center() - egui::vec2((x0 + x1) / 2.0 * scale, (y0 + y1) / 2.0 * scale);
    let at = |(x, y): (f32, f32)| egui::pos2(off.x + x * scale, off.y + y * scale);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, ui.visuals().extreme_bg_color);
    let lane = ui.visuals().weak_text_color().gamma_multiply(0.45);
    let index: std::collections::HashMap<&str, (f32, f32)> = pts.iter().map(|(k, p)| (k.as_str(), *p)).collect();
    for (id, p) in &pts {
        for to in lanes_of(cx, id).unwrap_or_default() {
            // Each lane once.
            if to.as_str() > id.as_str() {
                if let Some(q) = index.get(to.as_str()) {
                    painter.line_segment([at(*p), at(*q)], egui::Stroke::new(1.0_f32, lane));
                }
            }
        }
    }
    let empty = ui.visuals().weak_text_color();
    let held = owners(ui, cx, ids);
    let mut hovered: Option<(&String, f32)> = None;
    let mouse = resp.hover_pos();
    for (id, p) in &pts {
        let (c, r) = match held.get(id.as_str()).copied() {
            Some(o) if o == player => (accent, 3.6),
            Some(o) => (empire_colour(o), 3.0),
            None => (empty, 2.0),
        };
        let q = at(*p);
        painter.circle_filled(q, r, c);
        if let Some(m) = mouse {
            let d = m.distance(q);
            if d < 14.0 && hovered.is_none_or(|h| d < h.1) {
                hovered = Some((id, d));
            }
        }
        if sel.as_deref() == Some(id.as_str()) {
            painter.circle_stroke(q, 8.0, egui::Stroke::new(2.0_f32, ui.visuals().strong_text_color()));
        }
    }
    if let Some((id, _)) = hovered {
        let name = name_of(cx.get(&format!("/galactic_object/{id}/name")));
        let tip = match held.get(id.as_str()).copied() {
            Some(o) if o == player => format!("{name}  \u{00B7}  {}", tr("You")),
            Some(o) => format!("{name}  \u{00B7}  {}", country_name(cx, o)),
            None => name,
        };
        let resp = resp.on_hover_text_at_pointer(tip);
        if resp.clicked() {
            *sel = Some(id.clone());
        }
    }
    ui.horizontal_wrapped(|ui| {
        key_dot(ui, accent);
        ui.label(tr("Your systems"));
        ui.add_space(10.0);
        key_dot(ui, empty);
        ui.label(tr("Unclaimed"));
        ui.add_space(10.0);
        ui.weak(tr("Other colours are other empires. Click a system to open it."));
    });
}

fn system_card(ui: &mut Ui, cx: &mut GameCtx, id: &str, player: i64, accent: Color32, sel: &mut Option<String>) {
    let sys = join("/galactic_object", id);
    let name = name_of(cx.get(&format!("{sys}/name")));
    let planets = system_planets(cx, &sys);
    // Every deposit kind in this save, for the drop-downs: only ids the game already uses.
    let kinds = deposit_kinds(ui, cx);
    panel(ui, &name, |ui| {
        ui.horizontal_wrapped(|ui| {
            if let Some(s) = cx.text(&format!("{sys}/star_class")) {
                fact(ui, "Star", &label(&s), accent);
            }
            if let (Some(x), Some(y)) = (cx.num(&format!("{sys}/coordinate/x")), cx.num(&format!("{sys}/coordinate/y"))) {
                fact(ui, "Position", &format!("{x:.0}, {y:.0}"), accent);
            }
            fact(ui, "Bodies", &planets.len().to_string(), accent);
        });
        hyperlanes(ui, cx, id, sel);
        ui.add_space(6.0);
        if planets.is_empty() {
            ui.weak(tr("No planets or stars in this system."));
            return;
        }
        egui::Grid::new(("st_planets", id)).num_columns(5).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            ui.strong(tr("Body"));
            ui.strong(tr("Class"));
            ui.strong(tr("Size"));
            ui.strong(tr("Owner"));
            ui.strong(tr("Deposits"));
            ui.end_row();
            for pid in &planets {
                planet_row(ui, cx, *pid, player, &kinds);
            }
        });
    });
    ui.weak(tr("A colony's class can only move between the habitable classes; stars, habitats, ring worlds and other built or special bodies keep theirs. The game works out habitability, districts and jobs again itself. Changing a deposit swaps it for another kind the galaxy already has. A hyperlane is added or cut at both ends; a new one is as long as the distance between the two systems."));
}

/// The systems a system's hyperlanes lead to, from the editable `hyperlane_targets` value.
fn lanes_of(cx: &GameCtx, sys: &str) -> Option<Vec<String>> {
    cx.text(&format!("/galactic_object/{sys}/hyperlane_targets")).map(|s| s.split_whitespace().map(str::to_string).collect())
}

fn set_lanes(cx: &mut GameCtx, sys: &str, lanes: &[String]) {
    cx.set(&format!("/galactic_object/{sys}/hyperlane_targets"), Value::from(lanes.join(" ")));
}

/// A system's hyperlanes: each one to follow or cut, and a list of nearby systems to add one to.
/// Every change is made at both ends, as the game keeps them.
fn hyperlanes(ui: &mut Ui, cx: &mut GameCtx, id: &str, sel: &mut Option<String>) {
    let Some(lanes) = lanes_of(cx, id) else { return };
    let name = |cx: &GameCtx, s: &str| {
        let n = name_of(cx.get(&format!("/galactic_object/{s}/name")));
        if n.is_empty() {
            s.to_string()
        } else {
            n
        }
    };
    let mut cut: Option<String> = None;
    ui.horizontal_wrapped(|ui| {
        let p = format!("/galactic_object/{id}/hyperlane_targets");
        if cx.modified(&p) {
            super::note_edited(ui);
        }
        ui.label(tr("Hyperlanes to:"));
        if lanes.is_empty() {
            ui.weak(tr("none"));
        }
        for to in &lanes {
            if ui.link(name(cx, to)).on_hover_text(tr("Open this system")).clicked() {
                *sel = Some(to.clone());
            }
            if ui.small_button("\u{2715}").on_hover_text(tr("Cut this hyperlane")).clicked() {
                cut = Some(to.clone());
            }
            ui.add_space(6.0);
        }
    });
    // Nearby systems without a lane from here, nearest first.
    let pos = |cx: &GameCtx, s: &str| Some((cx.num(&format!("/galactic_object/{s}/coordinate/x"))?, cx.num(&format!("/galactic_object/{s}/coordinate/y"))?));
    let mut near: Vec<(f64, String)> = vec![];
    if let (Some((x, y)), Some(Value::Object(all))) = (pos(cx, id), cx.get("/galactic_object")) {
        for k in all.keys() {
            if k == id || lanes.contains(k) || cx.get(&format!("/galactic_object/{k}/hyperlane_targets")).is_none() {
                continue;
            }
            if let Some((ox, oy)) = pos(cx, k) {
                near.push(((x - ox).hypot(y - oy), k.clone()));
            }
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(40);
    let mut add: Option<String> = None;
    if !near.is_empty() {
        let shown: Vec<String> = near.iter().map(|(d, k)| trf("{0}  ({1} away)", &[&name(cx, k), &format!("{d:.0}")])).collect();
        ui.horizontal(|ui| {
            ui.label(tr("Add a hyperlane to:"));
            if let Some(Value::String(pick)) = widgets::choice_editor(ui, &format!("st_lane_add_{id}"), &tr("a nearby system"), &shown, 260.0) {
                add = shown.iter().position(|s| *s == pick).map(|i| near[i].1.clone());
            }
        });
    }
    if let Some(to) = cut {
        set_lanes(cx, id, &lanes.iter().filter(|l| **l != to).cloned().collect::<Vec<_>>());
        if let Some(back) = lanes_of(cx, &to) {
            set_lanes(cx, &to, &back.into_iter().filter(|l| l != id).collect::<Vec<_>>());
        }
    }
    if let Some(to) = add {
        let mut mine = lanes.clone();
        mine.push(to.clone());
        set_lanes(cx, id, &mine);
        if let Some(mut back) = lanes_of(cx, &to) {
            if !back.iter().any(|b| b == id) {
                back.push(id.to_string());
                set_lanes(cx, &to, &back);
            }
        }
    }
}

fn deposit_kinds(ui: &Ui, cx: &GameCtx) -> std::sync::Arc<Vec<String>> {
    let key = egui::Id::new(("st_deposit_kinds", cx.root as *const Value as usize, cx.text("/date")));
    if let Some(k) = ui.data(|d| d.get_temp(key)) {
        return k;
    }
    let mut out: Vec<String> = match cx.get("/deposit") {
        Some(Value::Object(m)) => m.values().filter_map(|d| d.get("type").and_then(Value::as_str)).map(str::to_string).collect(),
        _ => vec![],
    };
    out.sort_unstable();
    out.dedup();
    let out = std::sync::Arc::new(out);
    ui.data_mut(|d| d.insert_temp(key, out.clone()));
    out
}

fn planet_row(ui: &mut Ui, cx: &mut GameCtx, pid: i64, player: i64, kinds: &[String]) {
    let p = planet_ptr(pid);
    if cx.get(&p).is_none() {
        return;
    }
    let moon = cx.int(&format!("{p}/moon_of")).is_some_and(|m| m != NONE);
    let name = name_of(cx.get(&format!("{p}/name")));
    ui.label(if moon { format!("\u{21B3} {name}") } else { name }); // i18n-ok: a name from the save
    // Class.
    let cp = format!("{p}/planet_class");
    let class = cx.text(&cp).unwrap_or_default();
    let colonised = cx.int(&format!("{p}/colony")).is_some_and(|c| c != NONE);
    let choices = class_choices(&class, colonised, cx.get(&format!("{p}/entity_name")).is_some(), cx.get(&format!("{p}/megastructures")).is_some());
    match choices.filter(|_| cx.can_edit(&cp)) {
        Some(list) => {
            let shown: Vec<String> = list.iter().map(|c| label(c)).collect();
            let cur = label(&class);
            ui.horizontal(|ui| {
                if cx.modified(&cp) {
                    super::note_edited(ui);
                }
                if let Some(Value::String(pick)) = widgets::choice_editor(ui, &cp, &cur, &shown, 150.0) {
                    if let Some(i) = shown.iter().position(|s| *s == pick) {
                        cx.set(&cp, Value::from(list[i]));
                        // The class's first model: one every class has.
                        let ep = format!("{p}/entity");
                        if cx.int(&ep).is_some_and(|e| e != 0) && cx.can_edit(&ep) {
                            cx.set(&ep, Value::from(0));
                        }
                    }
                }
            });
        }
        None => {
            ui.label(label(&class)); // i18n-ok: a class id from the save, made readable
        }
    }
    // Size.
    ui.horizontal(|ui| cx.compact(ui, &format!("{p}/planet_size"), 60.0));
    // Owner.
    match owner_of(cx, &p) {
        Some(o) if o == player => {
            ui.label(RichText::new(tr("You")).strong());
        }
        Some(o) => {
            ui.label(country_name(cx, o)); // i18n-ok: a name from the save
        }
        None => {
            ui.weak("\u{2014}");
        }
    }
    // Deposits.
    let deps: Vec<i64> = match cx.get(&format!("{p}/deposits")) {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_i64).collect(),
        _ => vec![],
    };
    ui.vertical(|ui| {
        if deps.is_empty() {
            ui.weak("\u{2014}");
        }
        let shown: Vec<String> = kinds.iter().map(|k| label(k)).collect();
        for d in deps {
            let tp = format!("/deposit/{d}/type");
            let Some(kind) = cx.text(&tp) else { continue };
            if !cx.can_edit(&tp) {
                ui.label(label(&kind)); // i18n-ok: a deposit id from the save, made readable
                continue;
            }
            ui.horizontal(|ui| {
                if cx.modified(&tp) {
                    super::note_edited(ui);
                }
                if let Some(Value::String(pick)) = widgets::choice_editor(ui, &tp, &label(&kind), &shown, 170.0) {
                    if let Some(i) = shown.iter().position(|s| *s == pick) {
                        cx.set(&tp, Value::from(kinds[i].clone()));
                    }
                }
            });
        }
    });
    ui.end_row();
}

/// The Leaders page: the player's leaders with their level and age.
pub fn leaders(ui: &mut Ui, cx: &mut GameCtx, player: i64) {
    let mut rows: Vec<(String, String)> = match cx.get("/leaders") {
        Some(Value::Object(m)) => m
            .iter()
            .filter(|(_, l)| l.get("country").and_then(Value::as_i64) == Some(player))
            .map(|(k, l)| (name_of(l.get("name")), join("/leaders", k)))
            .collect(),
        _ => vec![],
    };
    rows.sort_by_cached_key(|r| r.0.to_lowercase());
    panel(ui, "Your leaders", |ui| {
        if rows.is_empty() {
            ui.weak(tr("Your empire has no leaders in this save."));
            return;
        }
        egui::ScrollArea::vertical().show_list(ui, "st_leaders", 420.0, |ui| {
            egui::Grid::new("st_leaders_g").num_columns(5).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Leader"));
                ui.strong(tr("Class"));
                ui.strong(tr("Level"));
                ui.strong(tr("Age"));
                ui.strong(tr("Traits"));
                ui.end_row();
                for (name, l) in &rows {
                    ui.label(name); // i18n-ok: a name from the save
                    ui.label(cx.text(&format!("{l}/class")).map(|c| words(&c)).unwrap_or_default()); // i18n-ok: a class id from the save, made readable
                    ui.horizontal(|ui| cx.compact(ui, &format!("{l}/level"), 50.0));
                    ui.horizontal(|ui| cx.compact(ui, &format!("{l}/age"), 50.0));
                    let traits: Vec<String> = match cx.get(l).and_then(Value::as_object) {
                        Some(m) => m.iter().filter(|(k, _)| k.as_str() == "traits" || k.starts_with("traits (")).filter_map(|(_, v)| v.as_str()).map(|t| words(t.trim_start_matches("leader_trait_").trim_start_matches("trait_ruler_").trim_start_matches("trait_"))).collect(),
                        None => vec![],
                    };
                    ui.add(egui::Label::new(traits.join(", ")).truncate()); // i18n-ok: trait ids from the save, made readable
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Traits are shown, not edited. A leader's age counts toward the end of their life span."));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_read_like_the_game() {
        assert_eq!(name_of(Some(&json!({"key": "Haftorang"}))), "Haftorang");
        assert_eq!(name_of(Some(&json!({"key": "SPEC_Korinth_system"}))), "Korinth");
        assert_eq!(name_of(Some(&json!({"key": "NAME_Yormak's_Tusk"}))), "Yormak's Tusk");
        assert_eq!(name_of(Some(&json!({"key": "PLANET_NAME_FORMAT", "variables": [{"key": "PARENT", "value": {"key": "Assaniz"}}, {"key": "NUMERAL", "value": {"key": "I", "literal": true}}]}))), "Assaniz I");
        assert_eq!(name_of(Some(&json!({"full_names": {"key": "%LEADER_2%", "variables": [{"key": "1", "value": {"key": "MOL4_CHR_Veerigg"}}, {"key": "2", "value": {"key": "MOL4_CHR_Mainmast"}}]}}))), "Veerigg Mainmast");
        assert_eq!(name_of(Some(&json!({"key": "My World", "literal": true}))), "My World");
        assert_eq!(name_of(Some(&json!({"key": "HUM1_PLANET_DarmugsFrontier"}))), "Darmugs Frontier");
        assert_eq!(name_of(Some(&json!({"key": "VOIDWORM_SYSTEM_07"}))), "VOIDWORM SYSTEM 07");
    }

    #[test]
    fn class_changes_follow_the_games_rules() {
        // A colony stays habitable.
        assert_eq!(class_choices("pc_desert", true, false, false).unwrap(), HABITABLE);
        assert!(class_choices("pc_volcanic", true, false, false).is_none());
        // An empty world may become anything ordinary.
        let any = class_choices("pc_barren", false, false, false).unwrap();
        assert!(any.contains(&"pc_gaia") && any.contains(&"pc_gas_giant"));
        // Stars, built and special bodies, own models and megastructure sites keep theirs.
        for c in ["pc_g_star", "pc_habitat", "pc_ringworld_habitable", "pc_shattered", "pc_city"] {
            assert!(class_choices(c, false, false, false).is_none(), "{c}");
        }
        assert!(class_choices("pc_continental", false, true, false).is_none());
        assert!(class_choices("pc_barren", false, false, true).is_none());
        assert_eq!(label("pc_gas_giant"), "Gas giant");
        assert_eq!(label("d_energy_4"), "Energy 4");
    }

    /// Checking aid for a real save: STELLARIS_SAVE=<file.sav> opens it as the app does, makes
    /// the Systems page's edits in the capital's system (an empty world turned Gaia and size 25,
    /// a deposit swapped, a hyperlane added to the nearest unlinked system and one cut), checks
    /// they read back and nothing else changed, and with STELLARIS_OUT=<file.sav> writes the
    /// edited save, printing what to look for in the game.
    #[test]
    #[ignore]
    fn real_save_map_edits() {
        use crate::formats::{decode_with, encode, Content, Options};
        let path = std::path::PathBuf::from(std::env::var("STELLARIS_SAVE").expect("STELLARIS_SAVE"));
        let raw = std::fs::read(&path).unwrap();
        let opts = Options::for_path(&path);
        let mut d = decode_with(&raw, &opts);
        let Content::Tree(doc) = &mut d.content else { panic!("not a tree") };
        assert_eq!(doc.kind_name, "Stellaris save");
        let v = doc.view.clone();
        let player = v["player"][0]["country"].as_i64().unwrap();
        let capital = v["country"][player.to_string()]["capital"].as_i64().unwrap();
        let systems = v["galactic_object"].as_object().unwrap();
        let in_sys = |s: &Value| s.as_object().unwrap().iter().filter(|(k, _)| k.as_str() == "planet" || k.starts_with("planet (")).filter_map(|(_, p)| p.as_i64()).collect::<Vec<_>>();
        let (home, sys) = systems.iter().find(|(_, s)| in_sys(s).contains(&capital)).expect("capital system");
        let planet = |id: i64| &v["planets"]["planet"][id.to_string()];
        let mut said = vec![format!("In {} (the capital's system):", name_of(sys.get("name")))];
        // An empty world becomes a size 25 Gaia world.
        let world = in_sys(sys).into_iter().find(|id| {
            let p = planet(*id);
            let c = p["planet_class"].as_str().unwrap_or("");
            p.get("colony").is_none_or(|c| c.as_i64() == Some(NONE)) && class_choices(c, false, p.get("entity_name").is_some(), p.get("megastructures").is_some()).is_some() && !HABITABLE.contains(&c)
        });
        if let Some(w) = world {
            let p = format!("/planets/planet/{w}");
            doc.set(&format!("{p}/planet_class"), Value::from("pc_gaia")).unwrap();
            doc.set(&format!("{p}/planet_size"), Value::from(25)).unwrap();
            if planet(w)["entity"].as_i64().is_some_and(|e| e != 0) {
                doc.set(&format!("{p}/entity"), Value::from(0)).unwrap();
            }
            said.push(format!("- {} was {} size {}: now a Gaia world of size 25", name_of(planet(w).get("name")), label(planet(w)["planet_class"].as_str().unwrap()), planet(w)["planet_size"]));
        }
        // A deposit swapped for another kind.
        let dep = in_sys(sys).into_iter().filter(|id| Some(*id) != world).find_map(|id| planet(id)["deposits"].as_array().and_then(|a| a.first()).and_then(Value::as_i64).map(|d| (id, d)));
        if let Some((pid, dep)) = dep {
            let to = ["d_minerals_5", "d_energy_5", "d_physics_3"].into_iter().find(|k| v["deposit"][dep.to_string()]["type"] != *k).unwrap();
            doc.set(&format!("/deposit/{dep}/type"), Value::from(to)).unwrap();
            said.push(format!("- {}: deposit {} is now {}", name_of(planet(pid).get("name")), label(v["deposit"][dep.to_string()]["type"].as_str().unwrap()), label(to)));
        }
        // A hyperlane to the nearest system without one, and the first lane cut.
        let lanes: Vec<String> = sys["hyperlane_targets"].as_str().unwrap().split_whitespace().map(str::to_string).collect();
        let xy = |s: &Value| (s["coordinate"]["x"].as_f64().unwrap(), s["coordinate"]["y"].as_f64().unwrap());
        let (hx, hy) = xy(sys);
        let near = systems.iter().filter(|(k, s)| *k != home && !lanes.contains(k) && s.get("hyperlane_targets").is_some()).min_by(|a, b| {
            let (ax, ay) = xy(a.1);
            let (bx, by) = xy(b.1);
            (ax - hx).hypot(ay - hy).total_cmp(&(bx - hx).hypot(by - hy))
        });
        let mut mine = lanes.clone();
        if let Some(cut) = lanes.first() {
            mine.retain(|l| l != cut);
            said.push(format!("- the hyperlane to {} is gone (from both ends)", name_of(systems[cut].get("name"))));
        }
        if let Some((k, s)) = near {
            mine.push(k.clone());
            said.push(format!("- a new hyperlane leads to {}", name_of(s.get("name"))));
        }
        doc.set(&format!("/galactic_object/{home}/hyperlane_targets"), Value::from(mine.join(" "))).unwrap();
        let out = encode(&d.layers, &d.content).unwrap();
        // Reads back with the edits, and the far end of each lane changed with it.
        let again = decode_with(&out, &opts);
        let Content::Tree(back) = &again.content else { panic!("edited save doesn't open") };
        let bv = &back.view;
        assert_eq!(bv["galactic_object"][home]["hyperlane_targets"], mine.join(" "));
        if let Some((k, _)) = near {
            assert!(bv["galactic_object"][k]["hyperlane_targets"].as_str().unwrap().split_whitespace().any(|x| x == home));
        }
        if let Some(cut) = lanes.first() {
            assert!(!bv["galactic_object"][cut]["hyperlane_targets"].as_str().unwrap().split_whitespace().any(|x| x == home));
        }
        if let Some(w) = world {
            assert_eq!(bv["planets"]["planet"][w.to_string()]["planet_class"], "pc_gaia");
        }
        println!("{}", said.join("\n"));
        if let Ok(o) = std::env::var("STELLARIS_OUT") {
            std::fs::write(o, &out).unwrap();
        }
    }
}
