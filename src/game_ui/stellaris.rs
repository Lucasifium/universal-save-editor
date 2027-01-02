//! Stellaris: the galaxy's systems and their planets (class, size, deposits) and the
//! empire's leaders. The parser shows these fields of every system, planet, deposit and
//! leader in full (`STELLARIS_FIELDS` in `fmt/pdx.rs`), however big the galaxy.

use super::screens2::filter_box;
use super::{columns, fact, join, panel, words, GameCtx};
use crate::fmt::pdx::bodies::{self, Item};
use crate::i18n::{tr, tr_any, trf};
use crate::widgets::{self, ListBox};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;
use crate::widgets::ScrollLock;

/// The id Stellaris writes for "nobody" (no colony, no owner).
const NONE: i64 = 4_294_967_295;
const LIST_MAX: usize = 300;

/// Planet classes colonised with the standard districts: a colony may be moved between them,
/// as the game's own `change_pc` does.
pub const HABITABLE: &[&str] = &["pc_alpine", "pc_arctic", "pc_arid", "pc_continental", "pc_desert", "pc_gaia", "pc_nuked", "pc_ocean", "pc_savannah", "pc_tropical", "pc_tundra"];
/// Other ordinary bodies: given a habitable class (or one of these) only while nobody lives there.
pub const UNINHABITED: &[&str] = &["pc_asteroid", "pc_barren", "pc_barren_cold", "pc_frozen", "pc_gas_giant", "pc_ice_asteroid", "pc_molten", "pc_toxic"];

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
    // A name the game takes from its own texts for a preset empire's ruler, which the save
    // doesn't hold.
    if key.starts_with("PRESCRIPTED_ruler_name") {
        return tr("Starting ruler").to_string();
    }
    pretty(key)
}

/// The name of a system, body or empire at `base` as it now reads: a new one typed here, or
/// the save's.
pub(super) fn shown(cx: &GameCtx, base: &str) -> String {
    match cx.text(&format!("{base}/new_name")).filter(|n| !n.trim().is_empty()) {
        Some(n) => n.trim().to_string(),
        None => {
            let name = cx.get(&format!("{base}/name"));
            // The player's empire named by a text key the game looks up (EMPIRE_DESIGN_…): the
            // save's own name line holds the name as the game shows it.
            let keyed = name.and_then(|n| n.get("key")).and_then(Value::as_str).is_some_and(|k| !k.contains(' ') && k.contains('_')) && name.and_then(|n| n.get("literal")).is_none();
            let player = cx.int("/player/0/country").map(|c| format!("/country/{c}"));
            match cx.text("/name").filter(|n| keyed && player.as_deref() == Some(base) && !n.trim().is_empty()) {
                Some(n) => n,
                None => name_of(name),
            }
        }
    }
}

/// A name that can be typed over (system, body or empire): the change is made when the field
/// is left, as the game writes a name the player typed.
pub fn name_field(ui: &mut Ui, cx: &mut GameCtx, base: &str, width: f32) {
    let p = format!("{base}/new_name");
    let now = shown(cx, base);
    if !cx.can_edit(&p) {
        ui.label(now); // i18n-ok: a name from the save
        return;
    }
    ui.horizontal(|ui| {
        if cx.modified(&p) {
            super::note_edited(ui);
        }
        let id = egui::Id::new(("st_name", &p));
        let mut buf: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| now.clone());
        let r = ui.add(crate::widgets::line_edit(&mut buf).desired_width(width).char_limit(64)).on_hover_text(tr("Type a new name; it is kept when you leave the field."));
        if r.changed() {
            ui.data_mut(|d| d.insert_temp(id, buf.clone()));
        }
        if r.lost_focus() {
            ui.data_mut(|d| d.remove::<String>(id));
            // Escape leaves the name as it was.
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                return;
            }
            let t = buf.trim();
            if !t.is_empty() && t != now && !t.contains(['"', '\\']) {
                cx.set(&p, Value::from(t));
            }
        }
    });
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

/// The planet of an empire's capital. A country's `capital` names its capital colony, so the
/// planet is the one whose `colony` is that id.
fn capital_planet(planets: Option<&Value>, colony: i64) -> Option<i64> {
    planets?.as_object()?.iter().find(|(_, p)| p.get("colony").and_then(Value::as_i64) == Some(colony)).and_then(|(id, _)| id.parse().ok())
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
    let n = shown(cx, &format!("/country/{id}"));
    if n.is_empty() {
        trf("Empire {0}", &[&id])
    } else {
        n
    }
}

/// The classes a planet may be given here, or `None` when its class stays as it is: stars,
/// habitats, ring worlds, megastructure sites and anything else built or special, and colonies
/// on a class the game builds differently. A planet with a model of its own loses it, as the
/// game's `change_pc` does.
pub fn class_choices(class: &str, colonised: bool, megastructure: bool) -> Option<Vec<&'static str>> {
    if megastructure {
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

/// Why a body's class stays as it is (see `class_choices`).
fn class_kept(class: &str, colonised: bool, megastructure: bool) -> String {
    if megastructure {
        tr("A megastructure stands on this body, so its class stays.").into()
    } else if colonised && UNINHABITED.contains(&class) {
        tr("A colony's class can only move between the habitable classes, and this isn't one of them.").into()
    } else {
        tr("Stars, habitats, ring worlds and other built or special bodies keep their class.").into()
    }
}

/// Why a body can't be taken out, by the reason the save's reader gives.
fn kept_reason(why: &str) -> String {
    match why {
        "colony" => tr("A colonised or occupied body can't be removed."),
        "megastructure" => tr("A body with a megastructure can't be removed."),
        "station" => tr("A body with a station or orbital defences can't be removed."),
        "anomaly" => tr("A body with an anomaly can't be removed."),
        "dig_site" => tr("A body with a dig site can't be removed."),
        "story" => tr("A body that events or the story use can't be removed."),
        "moons" => tr("Remove its moons first."),
        _ => tr("Stars and special bodies can't be removed."),
    }
    .into()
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
        let capital = capital_planet(cx.get("/planets/planet"), cx.int(&format!("/country/{player}/capital"))?)?;
        ids.iter().find(|id| system_planets(cx, &join("/galactic_object", id)).contains(&capital)).cloned()
    });
    // Side by side when there is room: the map and list on the left, the system on the right.
    let w = ui.available_width();
    if w >= 1000.0 {
        let gap = ui.spacing().item_spacing.x;
        let lw = (w * 0.36).floor();
        let rw = w - lw - gap;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(lw, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(lw);
                browse(ui, cx, &ids, player, accent, &mut sel);
            });
            ui.allocate_ui_with_layout(egui::vec2(rw, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(rw);
                chosen(ui, cx, &ids, player, accent, &mut sel);
            });
        });
    } else {
        browse(ui, cx, &ids, player, accent, &mut sel);
        chosen(ui, cx, &ids, player, accent, &mut sel);
    }
    ui.data_mut(|d| match &sel {
        Some(s) => d.insert_temp(sel_id, s.clone()),
        None => d.remove::<String>(sel_id),
    });
}

/// The galaxy map and the list of systems.
fn browse(ui: &mut Ui, cx: &mut GameCtx, ids: &[String], player: i64, accent: Color32, sel: &mut Option<String>) {
    let placing_id = egui::Id::new("st_placing");
    let mut placing: bool = ui.data(|d| d.get_temp(placing_id)).unwrap_or(false);
    panel(ui, "Galaxy map", |ui| {
        let placed = galaxy_map(ui, cx, ids, player, accent, sel, placing && cx.can_edit("/new_systems"));
        if cx.can_edit("/new_systems") {
            new_systems_panel(ui, cx, ids, &mut placing, placed);
        }
    });
    ui.data_mut(|d| d.insert_temp(placing_id, placing));
    panel(ui, "Systems", |ui| {
        let q = filter_box(ui, "st_systems", &tr("system name"));
        let mine_id = egui::Id::new("st_systems_mine");
        let mut mine = ui.data(|d| d.get_temp::<bool>(mine_id)).unwrap_or(false);
        if widgets::checkbox(ui, &mut mine, tr("Only your systems")).changed() {
            ui.data_mut(|d| d.insert_temp(mine_id, mine));
        }
        let held = owners(ui, cx, ids);
        let mut rows: Vec<(String, String, usize)> = ids
            .iter()
            .filter_map(|id| {
                let sys = join("/galactic_object", id);
                let planets = system_planets(cx, &sys);
                if mine && held.get(id.as_str()) != Some(&player) {
                    return None;
                }
                let name = shown(cx, &sys);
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
                    *sel = Some(id.clone());
                }
            }
        });
    });
}

/// The system picked, or a hint to pick one.
fn chosen(ui: &mut Ui, cx: &mut GameCtx, ids: &[String], player: i64, accent: Color32, sel: &mut Option<String>) {
    match sel.clone().filter(|s| ids.contains(s)) {
        Some(id) => system_card(ui, cx, &id, player, accent, sel),
        None => {
            ui.weak(tr("Pick a system to see and edit its planets."));
        }
    }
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
fn galaxy_map(ui: &mut Ui, cx: &GameCtx, ids: &[String], player: i64, accent: Color32, sel: &mut Option<String>, placing: bool) -> Option<(f64, f64)> {
    let pos = |id: &str| -> Option<(f32, f32)> {
        let x = cx.num(&format!("/galactic_object/{id}/coordinate/x"))?;
        let y = cx.num(&format!("/galactic_object/{id}/coordinate/y"))?;
        // The game draws x growing to the left.
        Some((-x as f32, y as f32))
    };
    let pts: Vec<(&String, (f32, f32))> = ids.iter().filter_map(|id| Some((id, pos(id)?))).collect();
    if pts.is_empty() {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (_, (x, y)) in &pts {
        (x0, y0, x1, y1) = (x0.min(*x), y0.min(*y), x1.max(*x), y1.max(*y));
    }
    let mid = egui::vec2((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    // The view: how far in (1 shows the whole galaxy), the galaxy point at its centre, and the
    // system that was open last frame (so one picked from the list is brought into view).
    let view_id = egui::Id::new("st_map_view");
    let (mut zoom, mut centre, mut last): (f32, egui::Vec2, Option<String>) = ui.data(|d| d.get_temp(view_id)).unwrap_or((1.0, mid, None));
    let index: std::collections::HashMap<&str, (f32, f32)> = pts.iter().map(|(k, p)| (k.as_str(), *p)).collect();
    let picked = sel.as_deref().and_then(|s| index.get(s)).map(|&(x, y)| egui::vec2(x, y));
    const MAX_ZOOM: f32 = 24.0;
    let mut step: Option<f32> = None;
    ui.horizontal_wrapped(|ui| {
        let out = ui.add_enabled(zoom > 1.0, egui::Button::new("\u{2212}"));
        if crate::widgets::named(out, egui::WidgetType::Button, tr("Zoom out")).on_hover_text(tr("Zoom out")).clicked() {
            step = Some(1.0 / 1.5);
        }
        let zoom_in = ui.add_enabled(zoom < MAX_ZOOM, egui::Button::new("+"));
        if crate::widgets::named(zoom_in, egui::WidgetType::Button, tr("Zoom in")).on_hover_text(tr("Zoom in")).clicked() {
            step = Some(1.5);
        }
        if ui.add_enabled(zoom > 1.0, egui::Button::new(tr("Fit"))).on_hover_text(tr("Show the whole galaxy")).clicked() {
            (zoom, centre) = (1.0, mid);
        }
        ui.weak(tr("Scroll or pinch to zoom; drag to move around."));
    });
    let w = ui.available_width();
    let h = (w * 0.62).clamp(260.0, 560.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click_and_drag());
    let pad = 12.0;
    let fit = ((rect.width() - 2.0 * pad) / (x1 - x0).max(1.0)).min((rect.height() - 2.0 * pad) / (y1 - y0).max(1.0));
    // The buttons zoom on the open system, so it stays in view; the wheel zooms on the pointer.
    if let Some(f) = step {
        let new = (zoom * f).clamp(1.0, MAX_ZOOM);
        if let Some(p) = picked {
            centre = p + (centre - p) * (zoom / new);
        }
        zoom = new;
    }
    if resp.hovered() {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let factor = 1.0015f32.powf(scroll) * pinch;
        if (factor - 1.0).abs() > 1e-4 {
            if let Some(m) = resp.hover_pos() {
                let before = centre + (m - rect.center()) / (fit * zoom);
                zoom = (zoom * factor).clamp(1.0, MAX_ZOOM);
                centre = before - (m - rect.center()) / (fit * zoom);
            }
            ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        }
    }
    if resp.dragged() {
        centre -= resp.drag_delta() / (fit * zoom);
    }
    let (step, factor) = crate::widgets::map_keys(ui, &resp, tr("Map"));
    zoom = (zoom * factor).clamp(1.0, MAX_ZOOM);
    centre += step / (fit * zoom);
    let scale = fit * zoom;
    // A system opened from the list, or by a hyperlane link, is brought into view.
    if sel.as_deref() != last.as_deref() {
        if let Some(p) = picked {
            let q = rect.center() + (p - centre) * scale;
            if !rect.shrink(pad).contains(q) {
                centre = p;
            }
        }
        last = sel.clone();
    }
    // Keep the galaxy on the map.
    centre.x = centre.x.clamp(x0, x1);
    centre.y = centre.y.clamp(y0, y1);
    if zoom <= 1.0 {
        centre = mid;
    }
    ui.data_mut(|d| d.insert_temp(view_id, (zoom, centre, last)));
    let at = |(x, y): (f32, f32)| rect.center() + (egui::vec2(x, y) - centre) * scale;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);
    let lane = ui.visuals().weak_text_color().gamma_multiply(0.45);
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
    // Systems to be added when the file is saved: rings, with their lanes dashed.
    for n in pending_systems(cx) {
        let q = at((-n.x as f32, n.y as f32));
        for t in &n.lanes {
            if let Some(o) = index.get(t.to_string().as_str()) {
                painter.add(egui::Shape::dashed_line(&[q, at(*o)], egui::Stroke::new(1.0_f32, accent), 4.0, 3.0));
            }
        }
        painter.circle_stroke(q, 4.0, egui::Stroke::new(1.5_f32, accent));
    }
    let empty = ui.visuals().weak_text_color();
    let held = owners(ui, cx, ids);
    let mut hovered: Option<(&String, f32)> = None;
    let mut named: Vec<egui::Rect> = vec![];
    let mouse = resp.hover_pos();
    for (id, p) in &pts {
        let (c, r) = match held.get(id.as_str()).copied() {
            Some(o) if o == player => (accent, 3.6),
            Some(o) => (empire_colour(o), 3.0),
            None => (empty, 2.0),
        };
        let q = at(*p);
        if !rect.expand(10.0).contains(q) {
            continue;
        }
        painter.circle_filled(q, r, c);
        // Close in, the systems are named, as the game's map does.
        if zoom >= 4.0 {
            // A name only where it has room, so none is drawn over another.
            let g = painter.layout_no_wrap(shown(cx, &format!("/galactic_object/{id}")), crate::theme::font(crate::theme::size::CAPTION), ui.visuals().text_color());
            let r = egui::Rect::from_min_size(q + egui::vec2(10.0, -g.size().y / 2.0), g.size());
            if !named.iter().any(|o: &egui::Rect| o.expand(4.0).intersects(r)) {
                named.push(r);
                painter.galley(r.min, g, ui.visuals().text_color());
            }
        }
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
    // Placing a new system: a click marks the spot (the game's x grows to the left).
    let mut placed = None;
    if placing {
        if let Some(m) = resp.hover_pos() {
            painter.circle_stroke(m, 5.0, egui::Stroke::new(1.5_f32, accent));
            if resp.clicked() {
                let w = centre + (m - rect.center()) / scale;
                placed = Some((-w.x as f64, w.y as f64));
            }
        }
        let resp = resp.on_hover_text_at_pointer(tr("Click where the new system goes"));
        let _ = resp;
    } else if let Some((id, _)) = hovered {
        let name = shown(cx, &format!("/galactic_object/{id}"));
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
    placed
}

/// The systems the file will gain when it is saved.
fn pending_systems(cx: &GameCtx) -> Vec<bodies::NewSystem> {
    cx.text("/new_systems").and_then(|t| bodies::NewSystem::parse_all(&t).ok()).unwrap_or_default()
}

/// A new system being set up after its place was picked on the map.
#[derive(Clone)]
struct SystemDraft {
    x: f64,
    y: f64,
    star: usize,
    name: String,
    /// The nearest systems, with whether a hyperlane goes to each.
    near: Vec<(u32, f64, bool)>,
}

/// New systems: pick a place on the map, then the star, name and hyperlanes. They are written
/// when the file is saved, each with its star; planets can be added once it is reopened.
fn new_systems_panel(ui: &mut Ui, cx: &mut GameCtx, ids: &[String], placing: &mut bool, placed: Option<(f64, f64)>) {
    let draft_id = egui::Id::new("st_new_system");
    let mut draft: Option<SystemDraft> = ui.data(|d| d.get_temp(draft_id));
    let pending = pending_systems(cx);
    let spot = |cx: &GameCtx, id: &str| Some((cx.num(&format!("/galactic_object/{id}/coordinate/x"))?, cx.num(&format!("/galactic_object/{id}/coordinate/y"))?));
    if let Some((x, y)) = placed {
        *placing = false;
        // The six nearest systems that have hyperlanes, the nearest one linked.
        let mut near: Vec<(u32, f64, bool)> = ids
            .iter()
            .filter(|id| cx.get(&format!("/galactic_object/{id}/hyperlane_targets")).is_some())
            .filter_map(|id| {
                let (sx, sy) = spot(cx, id)?;
                Some((id.parse().ok()?, (sx - x).hypot(sy - y), false))
            })
            .collect();
        near.sort_by(|a, b| a.1.total_cmp(&b.1));
        near.truncate(6);
        if let Some(n) = near.first_mut() {
            n.2 = true;
        }
        let name = trf("New system {0}", &[&(pending.len() + 1)]);
        draft = Some(SystemDraft { x, y, star: 0, name, near });
    }
    ui.horizontal_wrapped(|ui| {
        if *placing {
            ui.label(RichText::new(tr("Click an empty spot on the map.")).strong());
            if ui.button(tr("Cancel")).clicked() {
                *placing = false;
            }
        } else if draft.is_none() && ui.button(tr("Add a system")).on_hover_text(tr("Pick a place on the map for a new star system")).clicked() {
            *placing = true;
        }
    });
    let mut close = false;
    if let Some(dr) = draft.as_mut() {
        let names = |cx: &GameCtx, id: u32| {
            let n = shown(cx, &format!("/galactic_object/{id}"));
            if n.is_empty() { id.to_string() } else { n }
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Star"));
            let stars: Vec<String> = bodies::STARS.iter().map(|s| label(s)).collect();
            if let Some(Value::String(pick)) = widgets::choice_editor(ui, "st_new_star", &stars[dr.star], &stars, 140.0) {
                if let Some(i) = stars.iter().position(|s| *s == pick) {
                    dr.star = i;
                }
            }
            ui.label(tr("Name:"));
            ui.add(crate::widgets::line_edit(&mut dr.name).desired_width(160.0).char_limit(64));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Hyperlanes to:"));
            for (id, dist, on) in dr.near.iter_mut() {
                widgets::checkbox(ui, on, trf("{0}  ({1} away)", &[&names(cx, *id), &format!("{dist:.0}")]));
            }
        });
        // Clear of every system, as the save check wants, not only those with lanes.
        let clash = ids.iter().filter_map(|id| spot(cx, id)).any(|(sx, sy)| (sx - dr.x).hypot(sy - dr.y) < 5.0) || pending.iter().any(|p| (p.x - dr.x).hypot(p.y - dr.y) < 5.0);
        let name = dr.name.trim().to_string();
        let bad_name = name.is_empty() || name.contains(['"', ';', '\\']) || name.chars().any(char::is_control);
        ui.horizontal_wrapped(|ui| {
            let ok = !clash && !bad_name;
            if ui.add_enabled(ok, egui::Button::new(tr("Add system"))).clicked() {
                let mut all = pending.clone();
                all.push(bodies::NewSystem { x: (dr.x * 100.0).round() / 100.0, y: (dr.y * 100.0).round() / 100.0, star: bodies::STARS[dr.star].to_string(), lanes: dr.near.iter().filter(|n| n.2).map(|n| n.0).collect(), name: name.clone() });
                cx.set("/new_systems", Value::from(bodies::NewSystem::text_all(&all)));
                close = true;
            }
            if ui.button(tr("Cancel")).clicked() {
                close = true;
            }
            if clash {
                ui.weak(tr("Too close to another system; pick a spot further away."));
            } else if bad_name {
                ui.weak(tr("A name can't be empty or hold quotes, semicolons or backslashes."));
            }
        });
    }
    if close {
        draft = None;
    }
    match draft {
        Some(d) => ui.data_mut(|m| m.insert_temp(draft_id, d)),
        None => ui.data_mut(|m| m.remove::<SystemDraft>(draft_id)),
    }
    // Those waiting to be saved, each one that can be taken back.
    if !pending.is_empty() {
        let mut drop = None;
        for (i, n) in pending.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                super::note_edited(ui);
                ui.label(trf("New: {0}", &[&format!("{}  \u{00B7}  {}", n.name, label(&n.star))]));
                if crate::widgets::small_button(ui, tr("Undo")).on_hover_text(tr("Don't add this system")).clicked() {
                    drop = Some(i);
                }
            });
        }
        if let Some(i) = drop {
            let mut all = pending.clone();
            all.remove(i);
            cx.set("/new_systems", Value::from(bodies::NewSystem::text_all(&all)));
        }
        ui.weak(tr("A new system is written with its star when you save; open the save again to add its planets."));
    }
}

fn system_card(ui: &mut Ui, cx: &mut GameCtx, id: &str, player: i64, accent: Color32, sel: &mut Option<String>) {
    let sys = join("/galactic_object", id);
    let name = shown(cx, &sys);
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
        ui.horizontal(|ui| {
            ui.label(tr("Name:"));
            name_field(ui, cx, &sys, 200.0);
            ui.weak(tr("Its planets keep their names."));
        });
        hyperlanes(ui, cx, id, sel);
        ui.add_space(6.0);
        if planets.is_empty() {
            ui.weak(tr("No planets or stars in this system."));
            return;
        }
        // The bodies as edited: the system's own, less any taken out, and new ones.
        let bp = format!("{sys}/bodies");
        let mut items: Vec<Item> = match cx.text(&bp) {
            Some(t) => t.split_whitespace().filter_map(|w| Item::parse(w).ok()).collect(),
            None => planets.iter().map(|&p| Item::Keep(p as u32)).collect(),
        };
        let can_change = cx.can_edit(&bp);
        let mut changed = false;
        egui::ScrollArea::horizontal().id_salt(("st_planets_scroll", id)).auto_shrink([false, true]).show_wide(ui, |ui| {
        // Cells keep to the top of a row, by an opened deposit list's toggle.
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
        egui::Grid::new(("st_planets", id)).num_columns(6).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
            ui.strong(tr("Body"));
            ui.strong(tr("Class"));
            ui.strong(tr("Size"));
            ui.strong(tr("Owner"));
            // Remove before the deposits, so an opened list never pushes it out of sight.
            ui.label("");
            ui.strong(tr("Deposits"));
            ui.end_row();
            let mut drop: Option<usize> = None;
            // A new moon is listed under its planet (and its other moons), not at the end.
            let mut order: Vec<usize> = vec![];
            let moon_of = |it: &Item| if let Item::New { parent: Some(p), .. } = it { Some(*p) } else { None };
            for (i, it) in items.iter().enumerate() {
                if moon_of(it).is_some_and(|p| items.contains(&Item::Keep(p))) {
                    continue;
                }
                order.push(i);
                if let Item::Keep(pid) = it {
                    // The planet's new moons come after its last moon already there.
                    let planet = cx.int(&format!("/planets/planet/{pid}/moon_of")).filter(|&m| m != NONE).map_or(*pid, |m| m as u32);
                    if matches!(items.get(i + 1), Some(Item::Keep(m)) if cx.int(&format!("/planets/planet/{m}/moon_of")) == Some(planet as i64)) {
                        continue;
                    }
                    order.extend(items.iter().enumerate().filter(|(_, x)| moon_of(x) == Some(planet)).map(|(j, _)| j));
                }
            }
            for i in order {
                let it = &items[i];
                match it {
                    Item::Keep(pid) => {
                        let mut action = |ui: &mut Ui, cx: &mut GameCtx| {
                        if can_change {
                            // Why it stays, if it does; a planet goes once its moons are gone.
                            let why = cx.text(&format!("{sys}/kept_bodies/{pid}"));
                            let blocked = match why.as_deref() {
                                None => None,
                                Some("moons") => {
                                    let moons: Vec<u32> = match cx.get(&format!("/planets/planet/{pid}/moons")) {
                                        Some(Value::Array(a)) => a.iter().filter_map(Value::as_u64).map(|m| m as u32).collect(),
                                        _ => vec![],
                                    };
                                    moons.iter().any(|m| items.contains(&Item::Keep(*m))).then(|| kept_reason("moons"))
                                }
                                Some(w) => Some(kept_reason(w)),
                            }
                            .or_else(|| items.iter().any(|it| matches!(it, Item::New { parent: Some(q), .. } if q == pid)).then(|| kept_reason("moons")));
                            let resp = ui.add_enabled(blocked.is_none(), crate::widgets::small(tr("Remove")));
                            match blocked {
                                Some(b) => {
                                    resp.on_disabled_hover_text(b);
                                }
                                None => {
                                    if resp.on_hover_text(tr("Take this body out of the system")).clicked() {
                                        drop = Some(i);
                                    }
                                }
                            }
                        } else {
                            ui.label("");
                        }
                        };
                        if !planet_row(ui, cx, *pid as i64, player, &kinds, &mut action) {
                            continue;
                        }
                        ui.end_row();
                    }
                    Item::New { class, size, parent, .. } => {
                        ui.horizontal(|ui| {
                            super::note_edited(ui);
                            ui.label(match parent {
                                Some(p) => trf("New moon of {0}", &[&shown(cx, &format!("/planets/planet/{p}"))]),
                                None => tr("New planet").to_string(),
                            });
                        });
                        ui.label(label(class)); // i18n-ok: a class id, made readable
                        ui.label(size.to_string());
                        ui.weak("\u{2014}");
                        if crate::widgets::small_button(ui, tr("Undo")).on_hover_text(tr("Don't add this body")).clicked() {
                            drop = Some(i);
                        }
                        ui.weak("\u{2014}");
                        ui.end_row();
                    }
                }
            }
            if let Some(i) = drop {
                items.remove(i);
                changed = true;
            }
        });
        });
        });
        ui.add_space(6.0);
        body_tools(ui, cx, id, &items, &kinds);
        if can_change {
            if let Some(new) = add_body(ui, cx, id, &items) {
                items.push(new);
                changed = true;
            }
        }
        if changed {
            cx.set(&bp, Value::from(items.iter().map(Item::text).collect::<Vec<_>>().join(" ")));
        }
    });
    ui.weak(tr("A colony's class can only move between the habitable classes; stars, habitats, ring worlds and other built or special bodies keep theirs. The game works out habitability, districts and jobs again itself. Changing a deposit swaps it for another kind the galaxy already has. A hyperlane is added or cut at both ends; a new one is as long as the distance between the two systems."));
    ui.weak(tr("Only ordinary bodies can be removed: not stars, colonies, or bodies with a station, megastructure, anomaly, dig site or a part in the story. A new body starts without deposits and is named after its system or planet, as the game names them."));
}

/// A body to rename or give a new deposit, picked from the system's bodies.
fn body_tools(ui: &mut Ui, cx: &mut GameCtx, sys: &str, items: &[Item], kinds: &[String]) {
    let ids: Vec<u32> = items.iter().filter_map(|it| if let Item::Keep(p) = it { Some(*p) } else { None }).filter(|p| cx.get(&format!("{}/new_name", planet_ptr(*p as i64))).is_some()).collect();
    if ids.is_empty() {
        return;
    }
    let key = egui::Id::new(("st_body_pick", sys));
    let mut pick: u32 = ui.data(|d| d.get_temp(key)).filter(|p| ids.contains(p)).unwrap_or(ids[0]);
    // Name and class, as a star and a planet can share a name.
    let mut names: Vec<String> = ids.iter().map(|p| format!("{}  \u{00B7}  {}", shown(cx, &planet_ptr(*p as i64)), label(&cx.text(&format!("{}/planet_class", planet_ptr(*p as i64))).unwrap_or_default()))).collect();
    // Two alike are told apart by their ids.
    for i in 0..names.len() {
        if names.iter().filter(|n| **n == names[i]).count() > 1 {
            names[i] = format!("{}  #{}", names[i], ids[i]);
        }
    }
    let mut hint_line = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Body:"));
        let cur = ids.iter().position(|p| *p == pick).unwrap_or(0);
        if let Some(Value::String(n)) = widgets::choice_editor(ui, &format!("st_body_pick_{sys}"), &names[cur], &names, 160.0) {
            if let Some(i) = names.iter().position(|s| *s == n) {
                pick = ids[i];
            }
        }
        let p = planet_ptr(pick as i64);
        ui.label(tr("Name:"));
        name_field(ui, cx, &p, 160.0);
        let np = format!("{p}/new_deposits");
        if cx.can_edit(&np) && !kinds.is_empty() {
            let adding: Vec<String> = cx.text(&np).map(|t| t.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
            if adding.len() < 20 {
                let colony = colonised(cx, &p);
                let choices = deposit_choices(kinds, !colony, true);
                let shown: Vec<String> = choices.iter().map(|k| if is_resource(k) { label(k) } else { trf("{0} (feature)", &[&label(k)]) }).collect();
                let hint = if colony { tr("A colony is offered planet features only: resource deposits are mined from orbit, which a colonised world isn't.") } else { tr("Resource deposits are mined from orbit; planet features work once the body is colonised.") };
                if let Some(Value::String(k)) = widgets::choice_editor(ui, &format!("st_dep_add_{sys}"), &tr("Add a deposit"), &shown, 150.0) {
                    if let Some(i) = shown.iter().position(|s| *s == k) {
                        let mut all = adding;
                        all.push(choices[i].clone());
                        cx.set(&np, Value::from(all.join(" ")));
                    }
                }
                hint_line = Some(hint);
            }
        }
    });
    if let Some(h) = hint_line {
        ui.weak(h); // i18n-ok: text made with tr() above
    }
    ui.data_mut(|d| d.insert_temp(key, pick));
}

/// The form for a new planet or moon: class, size, orbit and what it circles. Returns the
/// body to add when the button is pressed.
fn add_body(ui: &mut Ui, cx: &GameCtx, sys: &str, items: &[Item]) -> Option<Item> {
    #[derive(Clone)]
    struct Form {
        class: usize,
        size: u32,
        orbit: f64,
        parent: Option<u32>,
    }
    // What a moon may circle: the system's planets (not its stars, asteroids or moons).
    let star_name = shown(cx, &format!("/galactic_object/{sys}"));
    let mut around: Vec<(Option<u32>, String)> = vec![(None, trf("{0} (the star)", &[&star_name]))];
    for it in items {
        let Item::Keep(p) = it else { continue };
        let pp = planet_ptr(*p as i64);
        let class = cx.text(&format!("{pp}/planet_class")).unwrap_or_default();
        let moon = cx.int(&format!("{pp}/moon_of")).is_some_and(|m| m != NONE);
        if !moon && bodies::CLASSES.contains(&class.as_str()) && !class.contains("asteroid") {
            around.push((Some(*p), shown(cx, &pp)));
        }
    }
    // The next free orbit about the star, or the next moon ring about a planet.
    let orbit_for = |parent: Option<u32>| -> f64 {
        match parent {
            None => {
                let far = items
                    .iter()
                    .filter_map(|it| match it {
                        Item::Keep(p) => {
                            let pp = planet_ptr(*p as i64);
                            (!cx.int(&format!("{pp}/moon_of")).is_some_and(|m| m != NONE)).then(|| cx.num(&format!("{pp}/orbit"))).flatten()
                        }
                        Item::New { orbit, parent: None, .. } => Some(*orbit),
                        _ => None,
                    })
                    .fold(0.0_f64, f64::max);
                ((far + 20.0) / 5.0).round() * 5.0
            }
            Some(p) => {
                let moons = cx.get(&format!("/planets/planet/{p}/moons")).and_then(Value::as_array).map_or(0, Vec::len) + items.iter().filter(|it| matches!(it, Item::New { parent: Some(q), .. } if *q == p)).count();
                15.0 + 5.0 * moons as f64
            }
        }
    };
    let key = egui::Id::new(("st_add_body", sys));
    let mut f: Form = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| Form { class: bodies::CLASSES.iter().position(|c| *c == "pc_barren").unwrap_or(0), size: 10, orbit: orbit_for(None), parent: None });
    if f.parent.is_some_and(|p| !around.iter().any(|a| a.0 == Some(p))) {
        f.parent = None;
        f.orbit = orbit_for(None);
    }
    let classes: Vec<&str> = bodies::CLASSES.iter().copied().filter(|c| f.parent.is_none() || *c != "pc_gas_giant").collect();
    f.class = f.class.min(classes.len() - 1);
    let mut out = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Add a body:"));
        let shown: Vec<String> = classes.iter().map(|c| label(c)).collect();
        if let Some(Value::String(pick)) = widgets::choice_editor(ui, &format!("st_add_class_{sys}"), &shown[f.class], &shown, 140.0) {
            if let Some(i) = shown.iter().position(|s| *s == pick) {
                f.class = i;
            }
        }
        ui.label(tr("Size"));
        crate::number_input::drag(ui, crate::number_input::drag_value(&mut f.size).range(1..=50));
        ui.label(tr("Orbit"));
        crate::number_input::drag(ui, crate::number_input::drag_value(&mut f.orbit).range(1.0..=1000.0).speed(1.0)).on_hover_text(tr("How far from the star, or from the planet for a moon"));
        ui.label(tr("Around"));
        let names: Vec<String> = around.iter().map(|a| a.1.clone()).collect();
        let cur = around.iter().position(|a| a.0 == f.parent).unwrap_or(0);
        if let Some(Value::String(pick)) = widgets::choice_editor(ui, &format!("st_add_around_{sys}"), &names[cur], &names, 180.0) {
            if let Some(i) = names.iter().position(|s| *s == pick) {
                if around[i].0 != f.parent {
                    f.parent = around[i].0;
                    f.orbit = orbit_for(f.parent);
                }
            }
        }
        if ui.button(tr("Add")).on_hover_text(tr("Add this body to the system")).clicked() {
            // Spread new bodies round their orbits.
            // Moons go above or beside their planet, clear of the name and icons the game
            // draws under it; planets spread round the star.
            let angle = match f.parent {
                Some(p) => {
                    let n = items.iter().filter(|it| matches!(it, Item::New { parent: Some(q), .. } if *q == p)).count() + cx.get(&format!("/planets/planet/{p}/moons")).and_then(Value::as_array).map_or(0, Vec::len);
                    [270.0, 315.0, 225.0, 0.0, 180.0, 300.0, 240.0][n % 7]
                }
                None => ((items.len() * 137) % 360) as f64,
            };
            out = Some(Item::New { class: classes[f.class].to_string(), size: f.size, orbit: f.orbit, angle, parent: f.parent });
            f.orbit = orbit_for(f.parent) + if f.parent.is_some() { 5.0 } else { 20.0 };
        }
    });
    ui.data_mut(|d| d.insert_temp(key, f));
    out
}

/// The systems a system's hyperlanes lead to, from the editable `hyperlane_targets` value.
fn lanes_of(cx: &GameCtx, sys: &str) -> Option<Vec<String>> {
    cx.text(&format!("/galactic_object/{sys}/hyperlane_targets")).map(|s| s.split_whitespace().map(str::to_string).collect())
}

/// A system's hyperlanes as they were when the save was opened or last saved.
fn base_lanes(cx: &GameCtx, sys: &str) -> Vec<String> {
    cx.baseline.pointer(&format!("/galactic_object/{sys}/hyperlane_targets")).and_then(Value::as_str).map(|s| s.split_whitespace().map(str::to_string).collect()).unwrap_or_default()
}

/// Lanes put back in their saved order; new ones keep their own order after them.
fn in_saved_order(base: &[String], mut lanes: Vec<String>) -> Vec<String> {
    lanes.sort_by_key(|l| base.iter().position(|b| b == l).unwrap_or(usize::MAX));
    lanes
}

fn set_lanes(cx: &mut GameCtx, sys: &str, lanes: &[String]) {
    cx.set(&format!("/galactic_object/{sys}/hyperlane_targets"), Value::from(lanes.join(" ")));
}

/// A system's hyperlanes: each one to follow or cut, and a list of nearby systems to add one to.
/// Every change is made at both ends, as the game keeps them.
fn hyperlanes(ui: &mut Ui, cx: &mut GameCtx, id: &str, sel: &mut Option<String>) {
    let Some(lanes) = lanes_of(cx, id) else { return };
    let name = |cx: &GameCtx, s: &str| {
        let n = shown(cx, &format!("/galactic_object/{s}"));
        if n.is_empty() {
            s.to_string()
        } else {
            n
        }
    };
    let mut cut: Option<String> = None;
    let mut keep: Option<String> = None;
    // The lanes as saved, in their order, then any new ones: a cut lane keeps its place, struck
    // through with Undo, so the other rows never move under the pointer.
    let base = base_lanes(cx, id);
    let rows: Vec<(&String, bool)> = base.iter().map(|l| (l, lanes.contains(l))).chain(lanes.iter().filter(|l| !base.contains(l)).map(|l| (l, true))).collect();
    // One width for Cut and Undo, so swapping one for the other moves nothing either.
    let bw = [tr("Cut"), tr("Undo")].into_iter().map(|t| egui::WidgetText::from(t).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button).size().x).fold(0.0, f32::max) + 8.0;
    ui.horizontal_wrapped(|ui| {
        let p = format!("/galactic_object/{id}/hyperlane_targets");
        if cx.modified(&p) {
            super::note_edited(ui);
        }
        ui.label(tr("Hyperlanes to:"));
        if rows.is_empty() {
            ui.weak(tr("none"));
        }
        for (to, live) in &rows {
            if *live {
                if crate::touch::link(ui, name(cx, to)).on_hover_text(tr("Open this system")).clicked() {
                    *sel = Some((*to).clone());
                }
                if ui.add(egui::Button::new(tr("Cut")).small().min_size(egui::vec2(bw, if crate::touch::on() { crate::touch::target() } else { 0.0 }))).on_hover_text(tr("Cut this hyperlane")).clicked() {
                    cut = Some((*to).clone());
                }
            } else {
                ui.label(egui::RichText::new(name(cx, to)).strikethrough().weak()).on_hover_text(tr("Cut when you save"));
                if ui.add(egui::Button::new(tr("Undo")).small().min_size(egui::vec2(bw, if crate::touch::on() { crate::touch::target() } else { 0.0 }))).on_hover_text(tr("Keep this hyperlane")).clicked() {
                    keep = Some((*to).clone());
                }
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
    if let Some(to) = keep {
        // Back in its old place at both ends, so an undone cut leaves nothing changed.
        let mut mine = lanes.clone();
        mine.push(to.clone());
        set_lanes(cx, id, &in_saved_order(&base, mine));
        if let Some(mut back) = lanes_of(cx, &to) {
            if !back.iter().any(|l| l == id) {
                back.push(id.to_string());
            }
            set_lanes(cx, &to, &in_saved_order(&base_lanes(cx, &to), back));
        }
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

/// How the list of changes before saving names a Stellaris change: by the system, body or
/// empire it is in, with names for ids. `None` leaves the usual line.
pub fn change_line(now: &Value, was: &Value, p: &str) -> Option<(String, String, String)> {
    let parts: Vec<&str> = p.trim_start_matches('/').split('/').collect();
    let sys_name = |id: &str| {
        let n = name_of(now.pointer(&format!("/galactic_object/{id}/new_name")).filter(|v| v.as_str().is_some_and(|s| !s.trim().is_empty())).or_else(|| now.pointer(&format!("/galactic_object/{id}/name"))));
        if n.is_empty() { trf("System {0}", &[&id]) } else { n }
    };
    let body_name = |id: &str| {
        let n = name_of(now.pointer(&format!("/planets/planet/{id}/new_name")).filter(|v| v.as_str().is_some_and(|s| !s.trim().is_empty())).or_else(|| now.pointer(&format!("/planets/planet/{id}/name"))));
        if n.is_empty() { trf("Body {0}", &[&id]) } else { n }
    };
    let text = |v: &Value, p: &str| v.pointer(p).and_then(Value::as_str).unwrap_or("").to_string();
    let none = || tr("(none)").to_string();
    let or_none = |s: String| if s.trim().is_empty() { none() } else { s };
    let words_of = |s: &str| s.split_whitespace().map(|k| label(k)).collect::<Vec<_>>().join(", ");
    Some(match parts.as_slice() {
        ["galactic_object", id, "hyperlane_targets"] => {
            let lanes = |v: &Value| or_none(text(v, p).split_whitespace().map(|s| sys_name(s)).collect::<Vec<_>>().join(", "));
            (format!("{} \u{203A} {}", sys_name(id), tr("Hyperlanes")), lanes(was), lanes(now))
        }
        ["galactic_object", id, "bodies"] => {
            let (a, b) = (text(was, p), text(now, p));
            let old: Vec<&str> = a.split_whitespace().collect();
            let new: Vec<&str> = b.split_whitespace().collect();
            let added = new.iter().filter(|x| x.starts_with('+')).count();
            let removed = old.iter().filter(|x| !new.contains(x)).count();
            let mut said = trf("{0} bodies", &[&new.len()]);
            if added > 0 {
                said += &format!(" ({})", trf("{0} added", &[&added]));
            }
            if removed > 0 {
                said += &format!(" ({})", trf("{0} removed", &[&removed]));
            }
            (format!("{} \u{203A} {}", sys_name(id), tr("Bodies")), trf("{0} bodies", &[&old.len()]), said)
        }
        ["galactic_object", id, "new_name"] => (format!("{} \u{203A} {}", name_of(was.pointer(&format!("/galactic_object/{id}/name"))), tr("Name")), name_of(was.pointer(&format!("/galactic_object/{id}/name"))), text(now, p)),
        ["planets", "planet", id, "new_name"] => (format!("{} \u{203A} {}", name_of(was.pointer(&format!("/planets/planet/{id}/name"))), tr("Name")), name_of(was.pointer(&format!("/planets/planet/{id}/name"))), text(now, p)),
        ["planets", "planet", id, "new_deposits"] => (format!("{} \u{203A} {}", body_name(id), tr("New deposits")), none(), words_of(&text(now, p))),
        ["planets", "planet", id, "planet_class"] => (format!("{} \u{203A} {}", body_name(id), tr("Class")), label(&text(was, p)), label(&text(now, p))),
        ["planets", "planet", id, "planet_size"] => (format!("{} \u{203A} {}", body_name(id), tr("Size")), was.pointer(p)?.to_string(), now.pointer(p)?.to_string()),
        ["deposit", id, "type"] => {
            let holder = now.pointer(&format!("/deposit/{id}/deposit_holder/id")).and_then(Value::as_i64).map(|h| body_name(&h.to_string())).unwrap_or_default();
            (format!("{holder} \u{203A} {}", tr("Deposit")), label(&text(was, p)), label(&text(now, p)))
        }
        ["country", id, "new_name"] => {
            // The name it had: typed, from the save's texts, or the save's own name line for a
            // preset empire.
            let n = name_of(was.pointer(&format!("/country/{id}/name")));
            let keyed = was.pointer(&format!("/country/{id}/name/key")).and_then(Value::as_str).is_some_and(|k| !k.contains(' ') && k.contains('_')) && was.pointer(&format!("/country/{id}/name/literal")).is_none();
            let mine = was.pointer("/player/0/country").and_then(Value::as_i64).is_some_and(|c| c.to_string() == *id);
            let old = if keyed && mine { text(was, "/name") } else { n };
            (tr("Empire name").to_string(), or_none(old), text(now, p))
        }
        ["leaders", id, field] if matches!(*field, "level" | "age") => {
            let n = name_of(now.pointer(&format!("/leaders/{id}/name")));
            let who = if n.is_empty() { trf("Leader {0}", &[&id]) } else { n };
            (format!("{who} \u{203A} {}", if *field == "level" { tr("Level") } else { tr("Age") }), was.pointer(p)?.to_string(), now.pointer(p)?.to_string())
        }
        ["name"] => (tr("Save name").to_string(), text(was, p), text(now, p)),
        ["new_systems"] => {
            let list = bodies::NewSystem::parse_all(&text(now, p)).unwrap_or_default();
            (tr("New systems").to_string(), none(), or_none(list.iter().map(|n| format!("{} ({})", n.name, label(&n.star))).collect::<Vec<_>>().join(", ")))
        }
        _ => return None,
    })
}

/// A resource deposit, mined from orbit (minerals, energy, research, strategic resources), as
/// against a planet feature (a volcano, ruins, farmland) that works through a colony.
pub fn is_resource(kind: &str) -> bool {
    let Some(rest) = kind.strip_prefix("d_") else { return false };
    let (head, tail) = rest.rsplit_once('_').unwrap_or((rest, ""));
    let numbered = !tail.is_empty() && tail.bytes().all(|c| c.is_ascii_digit());
    let plain = ["minerals", "energy", "physics", "society", "engineering", "alloys", "food", "exotic_gases", "rare_crystals", "volatile_motes", "trade_value"];
    let named = ["dark_matter_deposit", "zro_deposit", "astral_threads_deposit", "living_metal_deposit", "nanites_deposit"];
    (numbered && (plain.contains(&head) || named.contains(&head))) || named.contains(&rest)
}

/// A colony's body, whose orbit isn't mined.
fn colonised(cx: &GameCtx, planet: &str) -> bool {
    cx.int(&format!("{planet}/colony")).is_some_and(|c| c != NONE)
}

/// The kinds a deposit can become or a body can be given: resource deposits only where they
/// are mined (not round a colony), then planet features; each list as the save names them.
fn deposit_choices(kinds: &[String], resources: bool, features: bool) -> Vec<String> {
    let mut out: Vec<String> = kinds.iter().filter(|k| resources && is_resource(k)).cloned().collect();
    out.extend(kinds.iter().filter(|k| features && !is_resource(k)).cloned());
    out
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

/// A body's cells (name, class, size, owner, deposits); false when the save has no such body.
fn planet_row(ui: &mut Ui, cx: &mut GameCtx, pid: i64, player: i64, kinds: &[String], action: &mut dyn FnMut(&mut Ui, &mut GameCtx)) -> bool {
    let p = planet_ptr(pid);
    if !cx.get(&p).is_some_and(Value::is_object) {
        return false;
    }
    let moon = cx.int(&format!("{p}/moon_of")).is_some_and(|m| m != NONE);
    let name = shown(cx, &p);
    ui.horizontal(|ui| {
        if cx.modified(&format!("{p}/new_name")) {
            super::note_edited(ui);
        }
        // A moon is set in under its planet.
        if moon {
            ui.add_space(14.0);
        }
        ui.label(name); // i18n-ok: a name from the save
    });
    // Class.
    let cp = format!("{p}/planet_class");
    let class = cx.text(&cp).unwrap_or_default();
    let colonised = colonised(cx, &p);
    let built = cx.get(&format!("{p}/megastructures")).is_some();
    let choices = class_choices(&class, colonised, built);
    match choices.filter(|_| cx.can_edit(&cp)) {
        Some(list) => {
            let shown: Vec<String> = list.iter().map(|c| label(c)).collect();
            let cur = label(&class);
            ui.horizontal(|ui| {
                if cx.modified(&cp) {
                    super::note_edited(ui);
                }
                if let Some(Value::String(pick)) = widgets::choice_editor(ui, &cp, &cur, &shown, 120.0) {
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
            ui.label(label(&class)).on_hover_text(class_kept(&class, colonised, built)); // i18n-ok: a class id from the save, made readable
        }
    }
    // Size.
    ui.horizontal(|ui| cx.compact(ui, &format!("{p}/planet_size"), 44.0));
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
    action(ui, cx);
    // Deposits.
    let deps: Vec<i64> = match cx.get(&format!("{p}/deposits")) {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_i64).collect(),
        _ => vec![],
    };
    // A resource swaps for another resource and a feature for another feature.
    let resources = deposit_choices(kinds, true, false);
    let features = deposit_choices(kinds, false, true);
    let shown_r: Vec<String> = resources.iter().map(|k| label(k)).collect();
    let shown_f: Vec<String> = features.iter().map(|k| label(k)).collect();
    let list = |ui: &mut Ui, cx: &mut GameCtx| {
        for d in &deps {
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
                let (pool, shown) = if is_resource(&kind) { (&resources, &shown_r) } else { (&features, &shown_f) };
                if let Some(Value::String(pick)) = widgets::choice_editor(ui, &tp, &label(&kind), shown, 140.0) {
                    if let Some(i) = shown.iter().position(|s| *s == pick) {
                        cx.set(&tp, Value::from(pool[i].clone()));
                    }
                }
            });
        }
    };
    let np = format!("{p}/new_deposits");
    let adding: Vec<String> = cx.text(&np).map(|t| t.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
    ui.vertical(|ui| {
        match deps.len() {
            0 if adding.is_empty() => {
                ui.weak("\u{2014}");
            }
            0 => {}
            // A long list (a homeworld's features) stays folded so the row stays short.
            n if n > 2 => {
                egui::CollapsingHeader::new(trf("{0} deposits", &[&n])).id_salt(("st_deps", pid)).default_open(false).show(ui, |ui| list(ui, cx));
            }
            _ => list(ui, cx),
        }
        // Deposits to add: any kind the galaxy already has.
        if cx.can_edit(&np) && !kinds.is_empty() {
            if !adding.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    super::note_edited(ui);
                    ui.label(trf("New: {0}", &[&adding.iter().map(|k| label(k)).collect::<Vec<_>>().join(", ")]));
                    if crate::widgets::small_button(ui, tr("Undo")).on_hover_text(tr("Don't add these deposits")).clicked() {
                        cx.set(&np, Value::from(""));
                    }
                });
            }
        }
    });
    true
}

/// The Leaders page: the player's leaders with their level and age.
/// The three fields of research: what is being researched, how far it is and the stored points,
/// then the names of the known technologies.
pub fn research(ui: &mut Ui, cx: &mut GameCtx, player: i64) {
    let base = format!("/country/{player}/tech_status");
    panel(ui, "Research", |ui| {
        if cx.get(&base).is_none() {
            ui.weak(tr("This empire has no research in the save."));
            return;
        }
        let fields = [("Physics", "physics_queue"), ("Society", "society_queue"), ("Engineering", "engineering_queue")];
        columns(ui, 300.0, fields.len(), |ui, i| {
            let (label, queue) = fields[i];
            ui.strong(tr_any(label));
            let now = format!("{base}/{queue}/0");
            match cx.text(&format!("{now}/technology")) {
                Some(t) => ui.label(words(t.trim_start_matches("tech_"))), // i18n-ok: a technology id from the save, made readable
                None => ui.weak(tr("Nothing being researched")),
            };
            for (label, p) in [("Progress", format!("{now}/progress")), ("Stored points", format!("{base}/stored_techpoints/{i}"))] {
                if cx.get(&p).is_some() {
                    cx.row_fixed(ui, label, &p, 150.0, 110.0);
                }
            }
            ui.add_space(6.0);
        });
        ui.weak(tr("A technology is finished when its progress reaches its cost. Stored points speed up research until they run out."));
        ui.add_space(6.0);
        let known: Vec<String> = match cx.get(&base) {
            Some(Value::Object(m)) => m.iter().filter(|(k, _)| k.split(" (").next() == Some("technology")).filter_map(|(_, v)| Some(words(v.as_str()?.trim_start_matches("tech_")))).collect(),
            _ => vec![],
        };
        super::paradox::known_list(ui, "st_known", known);
    });
}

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
    fn resources_are_told_from_features() {
        for k in ["d_minerals_5", "d_energy_10", "d_trade_value_2", "d_exotic_gases_1", "d_zro_deposit_5", "d_dark_matter_deposit_10", "d_living_metal_deposit", "d_nanites_deposit", "d_astral_threads_deposit_1"] {
            assert!(is_resource(k), "{k}");
        }
        for k in ["d_active_volcano", "d_city_ruins", "d_hab_alloy_4", "d_segment_rubble_1", "d_decrepit_tunnels_2", "d_mineral_fields", "minerals_5"] {
            assert!(!is_resource(k), "{k}");
        }
        let kinds: Vec<String> = ["d_active_volcano", "d_minerals_5", "d_city_ruins", "d_energy_2"].iter().map(|s| s.to_string()).collect();
        assert_eq!(deposit_choices(&kinds, true, true), ["d_minerals_5", "d_energy_2", "d_active_volcano", "d_city_ruins"]);
        assert_eq!(deposit_choices(&kinds, false, true), ["d_active_volcano", "d_city_ruins"]);
    }

    #[test]
    fn changes_are_listed_by_name() {
        crate::i18n::set(Some("en"));
        let was = json!({"galactic_object": {"1": {"name": {"key": "Sol"}, "hyperlane_targets": "2", "bodies": "5 6"}, "2": {"name": {"key": "Vega"}}, "3": {"name": {"key": "Deneb"}}},
            "planets": {"planet": {"5": {"name": {"key": "Earth"}, "planet_class": "pc_continental"}}}, "name": "United Nations"});
        let mut now = was.clone();
        now["galactic_object"]["1"]["hyperlane_targets"] = json!("2 3");
        now["galactic_object"]["1"]["bodies"] = json!("5 +pc_toxic:10:90:0 +pc_barren:5:15:0:5");
        now["planets"]["planet"]["5"]["planet_class"] = json!("pc_gaia");
        let line = |p: &str| change_line(&now, &was, p).unwrap();
        assert_eq!(line("/galactic_object/1/hyperlane_targets"), ("Sol \u{203A} Hyperlanes".into(), "Vega".into(), "Vega, Deneb".into()));
        assert_eq!(line("/galactic_object/1/bodies"), ("Sol \u{203A} Bodies".into(), "2 bodies".into(), "3 bodies (2 added) (1 removed)".into()));
        assert_eq!(line("/planets/planet/5/planet_class"), ("Earth \u{203A} Class".into(), "Continental".into(), "Gaia".into()));
        assert!(change_line(&now, &was, "/date").is_none());
    }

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
        assert_eq!(class_choices("pc_desert", true, false).unwrap(), HABITABLE);
        assert!(class_choices("pc_volcanic", true, false).is_none());
        // An empty world may become anything ordinary.
        let any = class_choices("pc_barren", false, false).unwrap();
        assert!(any.contains(&"pc_gaia") && any.contains(&"pc_gas_giant"));
        // Stars, built and special bodies and megastructure sites keep theirs.
        for c in ["pc_g_star", "pc_habitat", "pc_ringworld_habitable", "pc_shattered", "pc_city"] {
            assert!(class_choices(c, false, false).is_none(), "{c}");
        }
        assert!(class_choices("pc_barren", false, true).is_none());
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
        let capital = capital_planet(v.get("planets").and_then(|p| p.get("planet")), v["country"][player.to_string()]["capital"].as_i64().unwrap()).expect("capital planet");
        let systems = v["galactic_object"].as_object().unwrap();
        let in_sys = |s: &Value| s.as_object().unwrap().iter().filter(|(k, _)| k.as_str() == "planet" || k.starts_with("planet (")).filter_map(|(_, p)| p.as_i64()).collect::<Vec<_>>();
        let (home, sys) = systems.iter().find(|(_, s)| in_sys(s).contains(&capital)).expect("capital system");
        let planet = |id: i64| &v["planets"]["planet"][id.to_string()];
        let mut said = vec![format!("In {} (the capital's system):", name_of(sys.get("name")))];
        // An empty world becomes a size 25 Gaia world.
        let world = in_sys(sys).into_iter().find(|id| {
            let p = planet(*id);
            let c = p["planet_class"].as_str().unwrap_or("");
            p.get("colony").is_none_or(|c| c.as_i64() == Some(NONE)) && class_choices(c, false, p.get("megastructures").is_some()).is_some() && !HABITABLE.contains(&c)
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
        // A resource deposit swapped for another resource, as the page allows.
        let dep = in_sys(sys).into_iter().filter(|id| Some(*id) != world).find_map(|id| {
            planet(id)["deposits"].as_array()?.iter().filter_map(Value::as_i64).find(|d| v["deposit"][d.to_string()]["type"].as_str().is_some_and(is_resource)).map(|d| (id, d))
        });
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
        // An ordinary body taken out, a new planet past the others and a moon for a planet.
        let mut items: Vec<Item> = sys["bodies"].as_str().unwrap().split_whitespace().map(|w| Item::parse(w).unwrap()).collect();
        let kept = sys["kept_bodies"].as_object().unwrap();
        let gone = in_sys(sys).into_iter().filter(|id| Some(*id) != world).find(|id| !kept.contains_key(&id.to_string()));
        if let Some(g) = gone {
            items.retain(|i| *i != Item::Keep(g as u32));
            said.push(format!("- {} ({}) is gone", name_of(planet(g).get("name")), label(planet(g)["planet_class"].as_str().unwrap())));
        }
        // The moon goes round the outermost planet that can hold one, clear of the star.
        let orbit_of = |id: i64| planet(id)["orbit"].as_f64().unwrap_or(0.0);
        let host = in_sys(sys).into_iter().filter(|id| {
            let p = planet(*id);
            let c = p["planet_class"].as_str().unwrap_or("");
            Some(*id) != gone && p["moon_of"].as_i64().is_none_or(|m| m == NONE) && bodies::CLASSES.contains(&c) && !c.contains("asteroid")
        }).max_by(|a, b| orbit_of(*a).total_cmp(&orbit_of(*b)));
        // The new planet past the outermost orbit, as the Systems page offers.
        let far = in_sys(sys).into_iter().filter(|id| planet(*id)["moon_of"].as_i64().is_none_or(|m| m == NONE)).map(orbit_of).fold(0.0, f64::max);
        items.push(Item::New { class: "pc_toxic".into(), size: 12, orbit: ((far + 20.0) / 5.0).round() * 5.0, angle: 30.0, parent: None });
        said.push("- a new toxic planet of size 12 circles the star further out".into());
        if let Some(h) = host {
            items.push(Item::New { class: "pc_frozen".into(), size: 5, orbit: 15.0, angle: 90.0, parent: Some(h as u32) });
            said.push(format!("- {} has a new frozen moon of size 5", name_of(planet(h).get("name"))));
        }
        doc.set(&format!("/galactic_object/{home}/bodies"), Value::from(items.iter().map(Item::text).collect::<Vec<_>>().join(" "))).unwrap();
        // New names for the system, the capital and the empire, and a deposit for the capital.
        doc.set(&format!("/galactic_object/{home}/new_name"), Value::from("Test Haven")).unwrap();
        doc.set(&format!("/planets/planet/{capital}/new_name"), Value::from("Test Capital")).unwrap();
        doc.set(&format!("/country/{player}/new_name"), Value::from("Test Empire")).unwrap();
        doc.set("/name", Value::from("Test Empire")).unwrap();
        // A colony gets a planet feature (one the galaxy has); an uncolonised planet a resource.
        let mut kinds: Vec<&str> = v["deposit"].as_object().unwrap().values().filter_map(|d| d["type"].as_str()).filter(|k| !is_resource(k)).collect();
        kinds.sort_unstable();
        let feature = if kinds.contains(&"d_mineral_fields") { "d_mineral_fields" } else { kinds[0] };
        doc.set(&format!("/planets/planet/{capital}/new_deposits"), Value::from(feature)).unwrap();
        said.push(format!("- the system is now Test Haven, the capital Test Capital and the empire Test Empire; the capital has a new {} feature", label(feature)));
        // A new system near home, linked to it: the first clear spot on a ring round it.
        let (hx, hy) = (sys["coordinate"]["x"].as_f64().unwrap(), sys["coordinate"]["y"].as_f64().unwrap());
        let spot = (0..72)
            .map(|i| {
                let a = (i as f64 * 37.0).to_radians();
                let r = 20.0 + (i / 12) as f64 * 5.0;
                (((hx + r * a.cos()) * 100.0).round() / 100.0, ((hy + r * a.sin()) * 100.0).round() / 100.0)
            })
            .find(|(x, y)| systems.values().all(|o| (o["coordinate"]["x"].as_f64().unwrap_or(1e9) - x).hypot(o["coordinate"]["y"].as_f64().unwrap_or(1e9) - y) >= 12.0))
            .expect("a clear spot");
        doc.set("/new_systems", Value::from(format!("{}:{}:sc_pulsar:{home}:Test Pulsar", spot.0, spot.1))).unwrap();
        said.push("- a new system, Test Pulsar (a pulsar), sits near home with a hyperlane to it".into());
        let rich = host.filter(|h| planet(*h)["colony"].is_null());
        if let Some(h) = rich {
            doc.set(&format!("/planets/planet/{h}/new_deposits"), Value::from("d_minerals_5")).unwrap();
            said.push(format!("- {} has a new Minerals 5 deposit", name_of(planet(h).get("name"))));
        }
        let out = encode(&d.layers, &d.content).unwrap();
        // Reads back with the edits, and the far end of each lane changed with it.
        let again = decode_with(&out, &opts);
        let Content::Tree(back) = &again.content else { panic!("edited save doesn't open") };
        assert!(crate::formats::verified(&again.content, &d.content), "the check before writing refuses it");
        let bv = &back.view;
        // Home's lanes as edited, then the new system's.
        assert_eq!(bv["galactic_object"][home]["hyperlane_targets"], format!("{} {}", mine.join(" "), bv["last_created_system"]));
        if let Some((k, _)) = near {
            assert!(bv["galactic_object"][k]["hyperlane_targets"].as_str().unwrap().split_whitespace().any(|x| x == home));
        }
        if let Some(cut) = lanes.first() {
            assert!(!bv["galactic_object"][cut]["hyperlane_targets"].as_str().unwrap().split_whitespace().any(|x| x == home));
        }
        if let Some(w) = world {
            assert_eq!(bv["planets"]["planet"][w.to_string()]["planet_class"], "pc_gaia");
            assert!(bv["planets"]["planet"][w.to_string()].get("entity_name").is_none());
        }
        assert_eq!(name_of(bv["galactic_object"][home].get("name")), "Test Haven");
        assert_eq!(name_of(bv["planets"]["planet"][capital.to_string()].get("name")), "Test Capital");
        assert_eq!(name_of(bv["country"][player.to_string()].get("name")), "Test Empire");
        // The load menu's name, in the archive's meta entry, follows.
        let mut meta = String::new();
        std::io::Read::read_to_string(&mut zip::ZipArchive::new(std::io::Cursor::new(&out)).unwrap().by_name("meta").unwrap(), &mut meta).unwrap();
        assert!(meta.contains("name=\"Test Empire\""));
        let deps = bv["planets"]["planet"][capital.to_string()]["deposits"].as_array().unwrap();
        assert_eq!(bv["deposit"][deps.last().unwrap().to_string()]["type"], feature);
        let pulsar = bv["galactic_object"].as_object().unwrap().iter().find(|(_, o)| name_of(o.get("name")) == "Test Pulsar").map(|(k, _)| k.clone()).expect("the new system");
        assert_eq!(bv["galactic_object"][&pulsar]["hyperlane_targets"], home.as_str());
        assert_eq!(bv["last_created_system"].as_i64().unwrap().to_string(), pulsar);
        if let Some(h) = rich {
            let deps = bv["planets"]["planet"][h.to_string()]["deposits"].as_array().unwrap();
            assert_eq!(bv["deposit"][deps.last().unwrap().to_string()]["type"], "d_minerals_5");
            // The empires that surveyed the system know the new planet too.
            let new_id: i64 = bv["galactic_object"][home]["bodies"].as_str().unwrap().split_whitespace().map(|w| w.parse::<i64>().unwrap()).find(|w| !in_sys(sys).contains(w)).unwrap();
            let knows = |c: &Value| c["surveyed_deposit_holders"].as_array().is_some_and(|a| a.iter().any(|x| x["id"].as_i64() == Some(new_id)));
            assert!(knows(&bv["country"][player.to_string()]), "the player knows the new planet");
            assert!(bv["planets"]["planet"][new_id.to_string()]["surveyed_by"].is_i64());
        }
        let now: Vec<i64> = bv["galactic_object"][home]["bodies"].as_str().unwrap().split_whitespace().map(|w| w.parse().unwrap()).collect();
        assert_eq!(now.len(), in_sys(sys).len() + 1 + usize::from(host.is_some()) - usize::from(gone.is_some()));
        if let Some(g) = gone {
            assert!(!now.contains(&g) && bv["planets"]["planet"][g.to_string()] == "none");
        }
        let added: Vec<i64> = now.iter().copied().filter(|id| !in_sys(sys).contains(id)).collect();
        assert_eq!(bv["planets"]["planet"][added[0].to_string()]["planet_class"], "pc_toxic");
        if let Some(h) = host {
            assert_eq!(bv["planets"]["planet"][added[1].to_string()]["moon_of"], h);
            assert!(bv["planets"]["planet"][h.to_string()]["moons"].as_array().unwrap().contains(&Value::from(added[1])));
        }
        println!("{}", said.join("\n"));
        if let Ok(o) = std::env::var("STELLARIS_OUT") {
            std::fs::write(o, &out).unwrap();
        }
    }
}
