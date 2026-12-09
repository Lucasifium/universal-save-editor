//! Borderlands 2, The Pre-Sequel and Borderlands 3: the vault hunter, currencies, ammo
//! with its SDU upgrades, and the gear carried (level, removal and gear codes for
//! Borderlands 2 and 3); the Borderlands 3 and Wonderlands profiles (keys, Guardian or
//! Myth Rank, bank, cosmetics).

use crate::i18n::{tr, trf};
use crate::widgets::ListBox;
use super::{bar, blend, fmt_num, panel, tabs, GameCtx};
use crate::fmt::borderlands::{ammo_capacity, MAX_AMMO_SDU};
use crate::json_view::pointer_escape;
use crate::theme;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const YELLOW: Color32 = Color32::from_rgb(250, 196, 22);
const MONEY: Color32 = Color32::from_rgb(110, 190, 70);
const ERIDIUM: Color32 = Color32::from_rgb(170, 90, 230);
const MOONSTONE: Color32 = Color32::from_rgb(110, 190, 235);
const SERAPH: Color32 = Color32::from_rgb(235, 100, 170);
const TORGUE: Color32 = Color32::from_rgb(240, 130, 40);

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

fn keys(cx: &GameCtx, p: &str) -> Vec<String> {
    match cx.get(p) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    }
}

/// The vault hunter banner: dark plate, yellow edge, hazard stripes, name in yellow.
fn banner(ui: &mut Ui, title: &str, subtitle: &str, add: impl FnOnce(&mut Ui)) {
    let dark = ui.visuals().dark_mode;
    let plate = if dark { Color32::from_rgb(28, 27, 24) } else { blend(ui.visuals().faint_bg_color, YELLOW, 0.16) };
    let resp = egui::Frame::none()
        .fill(plate)
        .stroke(egui::Stroke::new(1.5_f32, YELLOW.gamma_multiply(0.8)))
        .rounding(6.0)
        .inner_margin(egui::Margin { left: 22.0, right: 16.0, top: 18.0, bottom: 12.0 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(crate::theme::title(title.to_uppercase()).color(theme::fg(ui, YELLOW)));
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle.to_uppercase()).size(crate::theme::size::CAPTION).color(ui.visuals().strong_text_color()));
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(add);
        });
    let r = resp.response.rect;
    let p = ui.painter().with_clip_rect(r.shrink(1.0));
    // Yellow edge on the left and hazard stripes along the top right.
    p.rect_filled(egui::Rect::from_min_size(r.min, egui::vec2(8.0, r.height())), egui::Rounding { nw: 6.0, sw: 6.0, ne: 0.0, se: 0.0 }, YELLOW);
    let band = egui::Rect::from_min_max(egui::pos2(r.max.x - r.width().min(260.0), r.min.y), egui::pos2(r.max.x, r.min.y + 9.0));
    p.rect_filled(band, 0.0, YELLOW);
    let stripe = Color32::from_rgb(28, 27, 24);
    let mut x = band.min.x - 9.0;
    while x < band.max.x {
        p.add(egui::Shape::convex_polygon(
            vec![egui::pos2(x, band.max.y), egui::pos2(x + 9.0, band.min.y), egui::pos2(x + 16.0, band.min.y), egui::pos2(x + 7.0, band.max.y)],
            stripe,
            egui::Stroke::NONE,
        ));
        x += 18.0;
    }
    ui.add_space(10.0);
}

fn currency_color(name: &str) -> Color32 {
    match name {
        "Money" | "Gold" => MONEY,
        "Eridium" | "Moon orbs" => ERIDIUM,
        "Lost Souls" => MOONSTONE,
        "Moonstone" => MOONSTONE,
        "Seraph crystals" => SERAPH,
        "Torgue tokens" => TORGUE,
        _ => YELLOW,
    }
}

fn header(ui: &mut Ui, cx: &mut GameCtx, game: &str) {
    let name = cx.text("/Character/Name").filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "Vault Hunter".into());
    let mut sub = vec![];
    if let Some(l) = cx.int("/Character/Level") {
        sub.push(trf("Level {0}", &[&l]));
    }
    if let Some(c) = cx.text("/Character/Class").filter(|c| !c.is_empty()) {
        sub.push(c);
    }
    if let Some(v) = cx.text("/Character/Vault hunter").filter(|c| !c.is_empty() && !c.eq_ignore_ascii_case(&name)) {
        sub.push(v);
    }
    sub.push(game.to_string());
    if let Some(p) = cx.int("/Character/Playthroughs completed").filter(|&p| p > 0) {
        sub.push(if p == 1 { trf("{0} playthrough done", &[&p]) } else { trf("{0} playthroughs done", &[&p]) });
    }
    banner(ui, &name, &sub.join("  \u{00B7}  "), |ui| {
        for (label, p) in [("Level", "/Character/Level"), ("Experience", "/Character/Experience"), ("Skill points", "/Character/Skill points")] {
            cx.tile(ui, label, p, YELLOW);
        }
    });
    panel(ui, "Currency", |ui| {
        ui.horizontal_wrapped(|ui| {
            for k in keys(cx, "/Currency") {
                cx.tile(ui, &k, &join("/Currency", &k), currency_color(&k));
            }
        });
    });
}

/// Ammo per weapon type next to its SDU level; with `capacity`, a bar of how full it is.
fn ammo_panel(ui: &mut Ui, cx: &mut GameCtx, capacity: bool, note: &str) {
    let ammo = keys(cx, "/Ammo");
    let sdus = keys(cx, "/SDU upgrades");
    let mut names: Vec<String> = ammo.clone();
    names.extend(sdus.iter().filter(|s| !ammo.contains(s)).cloned());
    if names.is_empty() {
        return;
    }
    panel(ui, "Ammo and SDUs", |ui| {
        let narrow = ui.available_width() < 560.0;
        egui::Grid::new("bl_ammo").num_columns(if narrow { 3 } else { 4 }).spacing([14.0, 6.0]).striped(true).show(ui, |ui| {
            ui.strong("");
            ui.strong(tr("Ammo"));
            ui.strong(tr("SDU level"));
            if !narrow {
                ui.strong("");
            }
            ui.end_row();
            for n in &names {
                let ap = join("/Ammo", n);
                let sp = join("/SDU upgrades", n);
                ui.label(RichText::new(n).color(ui.visuals().strong_text_color()));
                ui.horizontal(|ui| cx.compact(ui, &ap, 70.0));
                ui.horizontal(|ui| cx.compact(ui, &sp, 44.0));
                if !narrow {
                    let cap = if capacity { cx.int(&sp).and_then(|lv| ammo_capacity(n, lv)) } else { None };
                    match (cap, cx.num(&ap)) {
                        // cap: the ammo limit for the SDU level, from ammo_capacity
                        (Some(cap), Some(a)) => bar(ui, 200.0, (a / cap as f64) as f32, YELLOW.gamma_multiply(0.85), Some(&format!("{} / {}", fmt_num(a), fmt_num(cap as f64)))),
                        _ => {
                            ui.label("");
                        }
                    }
                }
                ui.end_row();
            }
        });
        if capacity {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if super::quick_button(ui, tr("Fill all ammo"), tr("Set each ammo type to what its SDU level holds (without relic or class mod bonuses).")) {
                    for n in &ammo {
                        let ap = join("/Ammo", n);
                        if let Some(cap) = cx.int(&join("/SDU upgrades", n)).and_then(|lv| ammo_capacity(n, lv)) {
                            if cx.can_edit(&ap) && cx.num(&ap) != Some(f64::from(cap)) {
                                cx.set(&ap, cap.into());
                            }
                        }
                    }
                }
                if super::quick_button(ui, trf("Max ammo SDUs ({0})", &[&MAX_AMMO_SDU]), tr("Every ammo SDU to the highest black market level.")) {
                    for n in &sdus {
                        let sp = join("/SDU upgrades", n);
                        if cx.can_edit(&sp) && cx.int(&sp) != Some(MAX_AMMO_SDU) {
                            cx.set(&sp, MAX_AMMO_SDU.into());
                        }
                    }
                }
            });
        }
        ui.weak(note); // i18n-ok: a name or value from the save, or already translated
    });
}

/// A table of gear: one row per entry, the given columns. Values the save lets change
/// (level, remove) get an editor; "Code" gets a button that copies the item's gear code.
fn loot_table(ui: &mut Ui, cx: &mut GameCtx, id: &str, base: &str, cols: &[&str]) {
    let n = cx.get(base).and_then(Value::as_array).map_or(0, Vec::len);
    if n == 0 {
        ui.weak(tr("Nothing here."));
        return;
    }
    // Sideways too: on a phone the columns are wider than the panel.
    egui::ScrollArea::both().show_list(ui, id, 360.0, |ui| {
        egui::Grid::new((id, "grid")).num_columns(cols.len() + 1).spacing([16.0, 4.0]).striped(true).show(ui, |ui| {
            ui.strong("#"); // i18n-ok
            for c in cols {
                ui.strong(crate::i18n::tr_any(c));
            }
            ui.end_row();
            for i in 0..n {
                ui.label(format!("{}", i + 1));
                for c in cols {
                    let p = format!("{base}/{i}/{}", pointer_escape(c));
                    // Borderlands 4's item code: Copy, and a box to paste another code in.
                    if *c == "Code" && id == "bl4_gear" && cx.can_edit(&p) {
                        ui.horizontal(|ui| {
                            if let Some(code) = cx.text(&p) {
                                if ui.small_button(tr("Copy")).on_hover_text(&code).clicked() {
                                    ui.ctx().copy_text(code);
                                }
                            }
                            cx.compact(ui, &p, 150.0);
                        });
                        continue;
                    }
                    if cx.can_edit(&p) {
                        ui.horizontal(|ui| cx.cell(ui, &p, if *c == "Level" { 56.0 } else { 24.0 }));
                        continue;
                    }
                    let v = cx.get(&p).cloned();
                    if *c == "Code" {
                        match v.as_ref().and_then(Value::as_str) {
                            Some(code) => {
                                if ui.small_button(tr("Copy")).on_hover_text(code).clicked() { // i18n-ok: a gear code
                                    ui.ctx().copy_text(code.to_string());
                                }
                            }
                            None => {
                                ui.label("");
                            }
                        }
                        continue;
                    }
                    let text = match (c, &v) {
                        (&"Level", Some(v)) if v.as_i64() == Some(0) => "\u{2014}".to_string(),
                        (&"Quick slot", Some(v)) if v.as_i64() == Some(0) => tr("backpack").to_string(),
                        (&"Rarity" | &"Slot" | &"Where", Some(Value::String(s))) => crate::i18n::tr_any(s).to_string(),
                        (&"Remove", _) => String::new(),
                        (_, Some(Value::Bool(b))) => if *b { tr("yes") } else { "" }.to_string(),
                        (_, Some(Value::String(s))) => s.clone(),
                        (_, Some(v)) => v.to_string(),
                        (_, None) => String::new(),
                    };
                    let color = match (c, v.as_ref().and_then(Value::as_str).unwrap_or(&text)) {
                        (&"Serial check", "OK") => theme::fg(ui, theme::OK),
                        (&"Serial check", _) => theme::fg(ui, theme::ERR),
                        (&"Slot", s) if s != "Backpack" => theme::fg(ui, YELLOW),
                        (&"Quick slot", s) if s != tr("backpack") => theme::fg(ui, YELLOW),
                        (&"Equipped", "yes") => theme::fg(ui, YELLOW),
                        (&"Rarity", "Legendary") => theme::fg(ui, TORGUE),
                        (&"Rarity", "Very rare") => theme::fg(ui, ERIDIUM),
                        _ => ui.visuals().text_color(),
                    };
                    ui.label(RichText::new(text).color(color));
                }
                ui.end_row();
            }
        });
    });
}

/// Every gear level this save lets change, under the given lists.
fn gear_levels(cx: &GameCtx, lists: &[&str]) -> Vec<String> {
    let mut out = vec![];
    for base in lists {
        let n = cx.get(base).and_then(Value::as_array).map_or(0, Vec::len);
        out.extend((0..n).map(|i| format!("{base}/{i}/Level")).filter(|p| cx.can_edit(p)));
    }
    out
}

/// "All gear to level N": every gear level in `lists` set to the character's level.
fn level_button(ui: &mut Ui, cx: &mut GameCtx, lists: &[&str], max: i64) {
    level_button_at(ui, cx, lists, max, "/Character/Level");
}

fn level_button_at(ui: &mut Ui, cx: &mut GameCtx, lists: &[&str], max: i64, character_level: &str) {
    let ps = gear_levels(cx, lists);
    if ps.is_empty() {
        return;
    }
    let lv = cx.int(character_level).unwrap_or(1).clamp(1, max);
    if super::quick_button(ui, trf("All gear to level {0}", &[&lv]), tr("Set the level of every piece of gear listed here to the character's level, as the game would make it drop now.")) {
        for p in ps {
            if cx.int(&p) != Some(lv) {
                cx.set(&p, lv.into());
            }
        }
    }
}

/// Paste gear codes; they are checked, then added to the save's list when it is saved.
/// `check` reads and checks the codes in a text (from the game's file format).
fn add_gear_panel(ui: &mut Ui, cx: &mut GameCtx, title: &str, hint: &str, check: fn(&str) -> Result<Vec<Vec<u8>>, String>, will_add: &'static str) {
    let p = "/Add gear/Codes";
    if !cx.can_edit(p) {
        return;
    }
    panel(ui, title, |ui| {
        let pending = cx.text(p).unwrap_or_default();
        let queued = check(&pending).map_or(0, |v| v.len());
        let sid = egui::Id::new(("bl_add_codes", title));
        let mut text = ui.data(|d| d.get_temp::<String>(sid)).unwrap_or_default();
        ui.add(egui::TextEdit::multiline(&mut text).hint_text(hint).desired_rows(3).desired_width(f32::INFINITY));
        let parsed = check(&text);
        let together = if pending.trim().is_empty() { text.clone() } else { format!("{pending}\n{text}") };
        ui.horizontal_wrapped(|ui| {
            let ready = matches!(&parsed, Ok(v) if !v.is_empty()) && check(&together).is_ok();
            if ui.add_enabled(ready, egui::Button::new(tr("Add"))).clicked() {
                cx.set(p, together.clone().into());
                text.clear();
            }
            if queued > 0 && ui.button(tr("Don't add")).on_hover_text(tr("Forget the codes added so far.")).clicked() {
                cx.set(p, "".into());
            }
        });
        match &parsed {
            Err(e) if !text.trim().is_empty() => {
                ui.colored_label(theme::fg(ui, theme::ERR), crate::i18n::tr_any(e));
            }
            Ok(v) if !v.is_empty() => {
                ui.weak(trf("{0} code(s) ready to add.", &[&v.len()]));
            }
            _ => {}
        }
        if queued > 0 {
            ui.label(RichText::new(trf(will_add, &[&queued])).color(theme::fg(ui, theme::MODIFIED)));
        }
        ui.data_mut(|d| d.insert_temp(sid, text));
        ui.weak(tr("Each code's check and version are tested before it's added. A code can still hold gear the game wouldn't make (another editor's parts), so only add codes you trust."));
    });
}

/// Borderlands 4: the gear under the character screen (backpack, equipped copies, lost loot,
/// and the bank in the profile), with each item's level and code.
pub fn gear4(ui: &mut Ui, cx: &mut GameCtx) {
    let n = cx.get("/Gear").and_then(Value::as_array).map_or(0, Vec::len);
    if n == 0 {
        return;
    }
    let max = crate::fmt::bl4_serial::MAX_LEVEL;
    panel(ui, &trf("Loot ({0})", &[&n]), |ui| {
        loot_table(ui, cx, "bl4_gear", "/Gear", &["Kind", "Level", "Where", "Equipped", "Code"]);
        ui.horizontal_wrapped(|ui| level_button_at(ui, cx, &["/Gear"], max, "/state/experience/0/level"));
        ui.weak(trf("Level goes from 1 to {0} (the cap since game version 1.10); the item's parts and rolls are kept as they are, and an equipped item changes in both places the save keeps it. Copy puts the item's code (@Ug…) on the clipboard; paste another code into the box to put that item in the slot instead. A code can hold gear the game wouldn't make, so only paste codes you trust.", &[&max]));
    });
}

/// Borderlands 2 and The Pre-Sequel.
pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let game = cx.text("/Character/Game").unwrap_or_else(|| "Borderlands 2".into());
    header(ui, cx, &game);
    ammo_panel(
        ui,
        cx,
        true,
        tr("Bars show the ammo each SDU level holds before relic and class mod bonuses (the game allows more with those)."),
    );
    if cx.get("/SDU upgrades/Backpack").is_some() || cx.get("/Character/Weapon slots").is_some() {
        panel(ui, "Storage and playthroughs", |ui| {
            // A long (translated) label wraps on a phone instead of pushing the slot count past the edge.
            let label_w = (ui.available_width() - 56.0 - 84.0 - 90.0 - 2.0 * 14.0).max(100.0);
            egui::Grid::new("bl2_storage").num_columns(3).spacing([14.0, 4.0]).max_col_width(label_w).show(ui, |ui| {
                for (label, p, room, _per) in [("Backpack SDU", "/SDU upgrades/Backpack", "/Character/Backpack room", "slots"), ("Bank SDU", "/SDU upgrades/Bank", "/Character/Bank room", "slots")] {
                    if cx.get(p).is_some() {
                        cx.label(ui, label, p);
                        ui.horizontal(|ui| cx.editor(ui, p, 56.0));
                        let lv = cx.int(p).unwrap_or(0);
                        let now = if label.starts_with("Backpack") { crate::fmt::borderlands::backpack_slots(lv) } else { crate::fmt::borderlands::bank_slots(lv) };
                        let saved = cx.int(room);
                        ui.weak(if cx.modified(p) || saved.is_none() { trf("{0} slots when saved", &[&now]) } else { trf("{0} slots", &[&saved.unwrap()]) });
                        ui.end_row();
                    }
                }
                cx.grid_row(ui, "Weapon slots", "/Character/Weapon slots", 56.0);
                cx.grid_row(ui, "Playthroughs completed", "/Character/Playthroughs completed", 56.0);
            });
            ui.weak(trf("Backpack and bank SDUs go from 0 to {0}: the backpack holds 12 items plus 3 a level, the bank 6 plus 2 a level. Weapon slots go from 2 to 4. Playthroughs completed 1 opens True Vault Hunter Mode and 2 opens Ultimate Vault Hunter Mode.",
                &[&crate::fmt::borderlands::MAX_STORAGE_SDU],
            ));
        });
    }
    let tps = game.contains("Pre-Sequel");
    let nw = cx.get("/Weapons").and_then(Value::as_array).map_or(0, Vec::len);
    let ni = cx.get("/Items").and_then(Value::as_array).map_or(0, Vec::len);
    let nb = cx.get("/Bank items").and_then(Value::as_array).map_or(0, Vec::len);
    panel(ui, "Loot", |ui| {
        let t = tabs(ui, "bl2_loot", &[trf("Weapons ({0})", &[&nw]), trf("Items ({0})", &[&ni]), trf("Bank ({0})", &[&nb])]);
        let code = if tps { None } else { Some("Code") };
        let cols = |base: &[&'static str]| -> Vec<&'static str> { base.iter().copied().chain(code).chain((!tps).then_some("Remove")).collect() };
        match t {
            0 => loot_table(ui, cx, "bl2_w", "/Weapons", &cols(&["Level", "Quick slot", "Serial check"])),
            1 => loot_table(ui, cx, "bl2_i", "/Items", &cols(&["Level", "Equipped", "Quantity", "Serial check"])),
            _ => loot_table(ui, cx, "bl2_b", "/Bank items", &cols(&["Level", "Weapon", "Serial check"])),
        }
        if tps {
            ui.weak(tr("Gear is read from each item's serial (level and its check); names need the game's part tables, so they aren't shown, and Pre-Sequel gear isn't edited."));
        } else {
            ui.horizontal_wrapped(|ui| level_button(ui, cx, &["/Weapons", "/Items", "/Bank items"], crate::fmt::borderlands::MAX_GEAR_LEVEL));
            ui.weak(trf(
                "Gear is read from each item's serial; names and parts need the game's own tables, so they aren't shown or changed. Level goes from 1 to {0} and changes the item's stats with it. Equipped gear can't be removed; Copy puts the item's BL2(…) code on the clipboard.",
                &[&crate::fmt::borderlands::MAX_GEAR_LEVEL],
            ));
        }
    });
    add_gear_panel(ui, cx, crate::i18n::tx("Add gear from codes"), tr("Paste one or more codes, such as BL2(BwAAAAD…)"), crate::fmt::borderlands::import_codes, crate::i18n::tx("{0} item(s) will be put in the backpack when you save."));
}

/// Borderlands 3: a character, or the profile shared by all characters.
pub fn show3(ui: &mut Ui, cx: &mut GameCtx) {
    if cx.get("/Keys").is_some() {
        show_profile(ui, cx);
        return;
    }
    header(ui, cx, "Borderlands 3");
    ammo_panel(ui, cx, false, tr("SDU levels go up to 10 (13 for the backpack, sniper rifles and heavy weapons). Ammo above what the SDUs hold is cut back by the game."));
    let n = cx.get("/Inventory").and_then(Value::as_array).map_or(0, Vec::len);
    panel(ui, &trf("Loot ({0})", &[&n]), |ui| {
        loot_table(ui, cx, "bl3_inv", "/Inventory", &["Name", "Rarity", "Manufacturer", "Level", "Slot", "Favorite", "Junk", "Code", "Remove"]);
        ui.horizontal_wrapped(|ui| level_button(ui, cx, &["/Inventory"], crate::fmt::bl3_gear::MAX_LEVEL));
        ui.weak(trf(
            "Level goes from 1 to {0}; parts, anointments and Mayhem level are kept as they are. Rarity shows when the item's own data names it. Equipped gear can't be removed; Copy puts the item's BL3(…) code on the clipboard. The character's level follows experience: changing one sets the other.",
            &[&crate::fmt::bl3_gear::MAX_LEVEL],
        ));
    });
    add_gear_panel(ui, cx, crate::i18n::tx("Add gear from codes"), tr("Paste one or more codes, such as BL3(AwAAAAB…)"), crate::fmt::bl3_gear::import_codes, crate::i18n::tx("{0} item(s) will be put in the backpack when you save."));
}

/// The Borderlands 3 profile: keys, Guardian Rank, bank room and bank gear.
fn show_profile(ui: &mut Ui, cx: &mut GameCtx) {
    banner(ui, tr("Profile"), "Borderlands 3", |ui| {
        cx.tile(ui, "Golden keys", "/Keys/Golden keys", YELLOW);
        cx.tile(ui, "Diamond keys", "/Keys/Diamond keys", MOONSTONE);
        if cx.get("/Guardian Rank/Rank").is_some() {
            cx.tile(ui, "Guardian Rank", "/Guardian Rank/Rank", ERIDIUM);
        }
    });
    panel(ui, "Keys", |ui| {
        egui::Grid::new("bl3p_keys").num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
            for k in keys(cx, "/Keys") {
                cx.grid_row(ui, &k, &join("/Keys", &k), 90.0);
            }
        });
        ui.weak(tr("Keys are shared by every character on this profile. Golden keys open the golden chest in Sanctuary; Vault Card keys open that season's chests."));
    });
    if cx.get("/Guardian Rank").is_some() {
        panel(ui, "Guardian Rank", |ui| {
            egui::Grid::new("bl3p_gr").num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
                for k in ["Rank", "Tokens", "Spent on rewards"] {
                    cx.grid_row(ui, k, &join("/Guardian Rank", k), 90.0);
                }
            });
            ui.weak(tr("Tokens are spent in the game on Guardian Rank rewards. The rank is the tokens spent plus those left, so adding tokens raises it; it is never lowered here. Characters keep a copy of their own, which the game may bring back when one with a higher rank is loaded."));
        });
    }
    panel(ui, "Bank and lost loot", |ui| {
        sdu_row(ui, cx);
        ui.weak(tr("Bank SDUs go up to 28 and lost loot SDUs up to 10."));
    });
    cosmetics_panel(ui, cx, tr("Unlocking adds every character skin, head, ECHO theme, emote, room decoration, weapon skin and trinket the game had in its last update to this profile, marked as new. Cosmetics from DLC you don't own stay locked in the game until you buy it."));
    let n = cx.get("/Bank").and_then(Value::as_array).map_or(0, Vec::len);
    panel(ui, &trf("Bank ({0})", &[&n]), |ui| {
        loot_table(ui, cx, "bl3p_bank", "/Bank", &["Name", "Rarity", "Manufacturer", "Level", "Serial check", "Code", "Remove"]);
        let lost = cx.int("/Lost loot").unwrap_or(0);
        ui.weak(trf("Level goes from 1 to {0}; parts, anointments and Mayhem level are kept as they are. {1} item(s) wait in the lost loot machine (shown in the game, not here).", &[&crate::fmt::bl3_gear::MAX_LEVEL, &lost]));
    });
    add_gear_panel(ui, cx, crate::i18n::tx("Add gear to the bank"), tr("Paste one or more codes, such as BL3(AwAAAAB…)"), crate::fmt::bl3_gear::import_codes, crate::i18n::tx("{0} item(s) will be put in the bank when you save."));
}

/// The profile's bank and lost loot SDU levels: side by side, or one per row in a narrow
/// window (a translated label can be long enough to push the pair past the edge).
fn sdu_row(ui: &mut Ui, cx: &mut GameCtx) {
    let keys = keys(cx, "/SDU upgrades");
    if ui.available_width() < 480.0 {
        egui::Grid::new("bl_sdus").num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
            for k in &keys {
                cx.grid_row(ui, k, &join("/SDU upgrades", k), 56.0);
            }
        });
        return;
    }
    ui.horizontal(|ui| {
        for (i, k) in keys.iter().enumerate() {
            if i > 0 {
                ui.add_space(14.0);
            }
            let p = join("/SDU upgrades", k);
            cx.label(ui, k, &p);
            cx.editor(ui, &p, 56.0);
        }
    });
}

/// Cosmetics: how many of each kind the profile has, and a button to unlock the rest.
fn cosmetics_panel(ui: &mut Ui, cx: &mut GameCtx, note: &str) {
    let kinds = keys(cx, "/Cosmetics");
    if kinds.is_empty() {
        return;
    }
    panel(ui, "Cosmetics", |ui| {
        // A long (translated) kind name wraps on a phone instead of pushing the button past the edge.
        let label_w = (ui.available_width() - 80.0 - 130.0 - 2.0 * 14.0).max(90.0);
        egui::Grid::new("bl_cosmetics").num_columns(3).spacing([14.0, 4.0]).max_col_width(label_w).show(ui, |ui| {
            for k in &kinds {
                let base = join("/Cosmetics", k);
                let (have, total) = (cx.int(&format!("{base}/Unlocked")).unwrap_or(0), cx.int(&format!("{base}/Total")).unwrap_or(0));
                let p = format!("{base}/Unlock all");
                cx.label(ui, k, &p);
                let text = trf("{0} of {1}", &[&have, &total]);
                if cx.modified(&p) {
                    ui.label(RichText::new(text).color(theme::fg(ui, theme::MODIFIED))); // i18n-ok: translated above
                } else {
                    ui.weak(text); // i18n-ok: translated above
                }
                if ui.add_enabled(have < total, egui::Button::new(tr("Unlock all"))).clicked() {
                    cx.set(&p, true.into());
                }
                ui.end_row();
            }
        });
        ui.weak(note); // i18n-ok: translated by the caller
    });
}

/// Tiny Tina's Wonderlands: a character, or the profile shared by all characters.
pub fn show_wl(ui: &mut Ui, cx: &mut GameCtx) {
    if cx.get("/Keys").is_some() {
        show_wl_profile(ui, cx);
        return;
    }
    header(ui, cx, "Tiny Tina's Wonderlands");
    if cx.get("/Hero stats").is_some() {
        panel(ui, "Hero stats", |ui| {
            egui::Grid::new("wl_hero").num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
                for k in keys(cx, "/Hero stats") {
                    cx.grid_row(ui, &k, &join("/Hero stats", &k), 56.0);
                }
            });
            ui.weak(tr("Each stat goes from 1 to 30 (a new character has 10); the backstory and Myth Rank add theirs on top in the game."));
        });
    }
    if cx.get("/Chaos").is_some() {
        panel(ui, "Chaos", |ui| {
            egui::Grid::new("wl_chaos").num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
                cx.grid_row(ui, "Level", "/Chaos/Level", 56.0);
                cx.grid_row(ui, "Highest unlocked", "/Chaos/Highest unlocked", 56.0);
            });
            ui.weak(tr("The chaos level can be set up to the highest level this character has unlocked; higher levels are unlocked by playing."));
        });
    }
    ammo_panel(ui, cx, false, tr("Ammo above what the character can hold is cut back by the game. Level goes up to 40."));
    let n = cx.get("/Inventory").and_then(Value::as_array).map_or(0, Vec::len);
    panel(ui, &trf("Loot ({0})", &[&n]), |ui| {
        loot_table(ui, cx, "wl_inv", "/Inventory", &["Slot", "Favorite", "Junk", "Serial version", "Serial check"]);
        ui.weak(tr("Gear is shown with its slot, marks and serial check; its parts need the game's item database, so it isn't edited here. Level follows experience: changing one sets the other."));
    });
}

/// The Wonderlands profile: Skeleton Keys, Myth Rank, bank and lost loot room, cosmetics.
fn show_wl_profile(ui: &mut Ui, cx: &mut GameCtx) {
    banner(ui, tr("Profile"), "Tiny Tina's Wonderlands", |ui| {
        cx.tile(ui, "Skeleton keys", "/Keys/Skeleton keys", YELLOW);
        cx.tile(ui, "Myth Rank", "/Myth Rank/Rank", ERIDIUM);
    });
    panel(ui, "Myth Rank", |ui| {
        egui::Grid::new("wlp_myth").num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
            cx.grid_row(ui, "Skeleton keys", "/Keys/Skeleton keys", 90.0);
            for k in ["Rank", "Experience", "Points spent"] {
                cx.grid_row(ui, k, &join("/Myth Rank", k), 90.0);
            }
        });
        ui.weak(tr("Skeleton keys open the chest in Brighthoof. Each Myth Rank gives a point to spend in the game; the rank can't go below the points already spent, and the experience follows it."));
    });
    panel(ui, "Bank and lost loot", |ui| {
        sdu_row(ui, cx);
        let (bank, lost) = (cx.int("/Bank items").unwrap_or(0), cx.int("/Lost loot").unwrap_or(0));
        ui.weak(trf("Bank SDUs go up to 23 and lost loot SDUs up to 8. The bank holds {0} item(s) and the lost loot machine {1} (shown in the game, not here).", &[&bank, &lost]));
    });
    cosmetics_panel(ui, cx, tr("Unlocking adds every customization the game had in its last update to this profile, marked as new. Cosmetics from DLC you don't own stay locked in the game until you buy it."));
}
