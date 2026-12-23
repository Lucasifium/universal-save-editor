//! Screen for FF7 Remake / Rebirth.

use super::*;

pub fn ff7_remake(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(70, 150, 120);
    let game = cx.text("/Game").unwrap_or_else(|| "Final Fantasy VII Remake".into());
    let members: Vec<String> = match cx.get("/Party") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    hero(ui, accent, &game, &trf("{0} party members in this slot", &[&members.len()]), |ui| {
        for k in ["Gil", "Moogle Medals", "Gold Saucer Points"] {
            cx.tile(ui, k, &format!("/{k}"), accent);
        }
    });
    panel(ui, "Party", |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("ff7r_scroll").show_locked(ui, |ui| {
        egui::Grid::new("ff7r_party").num_columns(7).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
            for h in ["", "Level", "HP", "Max HP", "MP", "Max MP", "Experience"] {
                ui.strong(crate::i18n::tr_any(h));
            }
            ui.end_row();
            for m in &members {
                let p = join("/Party", m);
                ui.label(m); // i18n-ok: a name or value from the save, or already translated
                cx.compact(ui, &join(&p, "Level"), 40.0);
                for k in ["HP", "Max HP", "MP", "Max MP"] {
                    cx.compact(ui, &join(&p, k), 60.0);
                }
                cx.compact(ui, &join(&p, "Experience"), 90.0);
                ui.end_row();
            }
        });
        });
        if game.contains("Rebirth") {
            ui.weak(tr("Characters are numbered in the order the save keeps them (Cloud is usually first). The game can recalculate max HP and MP from level and equipment, so raise the level and experience together for lasting changes."));
        } else {
            ui.weak(tr("The game can recalculate max HP and MP from level and equipment, so raise the level and experience together for lasting changes."));
        }
    });
    ff7r_weapons(ui, cx);
    ff7r_inventory(ui, cx);
}

/// FF7 Remake: which weapons the party has, and the missing ones to add.
fn ff7r_weapons(ui: &mut Ui, cx: &mut GameCtx) {
    let all: Vec<(String, String, String)> = keys(cx, "/Weapons")
        .into_iter()
        .flat_map(|who| {
            let p = join("/Weapons", &who);
            keys(cx, &p).into_iter().map(|w| (who.clone(), join(&p, &w), w)).collect::<Vec<_>>()
        })
        .collect();
    if all.is_empty() {
        return;
    }
    panel(ui, "Weapons", |ui| {
        egui::Grid::new("ff7r_weapons").num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
            crate::widgets::header_row(ui, "ff7r_weapons", ["Character", "Weapon", ""].map(crate::i18n::tr_any));
            for (who, p, name) in &all {
                ui.label(who); // i18n-ok: a name from the save
                ui.label(name); // i18n-ok: a name from the save
                if cx.text(p).as_deref() == Some("Owned") {
                    ui.label(tr("Owned"));
                } else {
                    cx.compact(ui, p, 100.0);
                }
                ui.end_row();
            }
        });
        ui.weak(tr("An added weapon has no upgrades and empty materia slots, like one you just found."));
    });
}

/// FF7 Remake / Rebirth: owned materia (level, AP, remove) and materia to add.
fn ff7r_materia(ui: &mut Ui, cx: &mut GameCtx) {
    let all = keys(cx, "/Materia");
    if all.is_empty() {
        return;
    }
    panel(ui, &trf("Materia ({0})", &[&all.len()]), |ui| {
        let q = filter_box(ui, "ff7r_materia", tr("e.g. Fire, Magnify"));
        let shown: Vec<&String> = all.iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).collect();
        let area = egui::ScrollArea::vertical().show_list(ui, "ff7r_materia_scroll", 360.0, |ui| {
            egui::Grid::new("ff7r_materia_grid").num_columns(5).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                crate::widgets::header_row(ui, "ff7r_materia", ["", "Level", "AP", "Equipped", ""].map(crate::i18n::tr_any));
                for m in shown {
                    let p = join("/Materia", m);
                    ui.label(m.as_str());
                    cx.compact(ui, &join(&p, "Level"), 40.0);
                    cx.compact(ui, &join(&p, "AP"), 70.0);
                    ui.label(if cx.text(&join(&p, "Equipped")).as_deref() == Some("Yes") { tr("Yes") } else { "" });
                    let rm = join("/Remove materia", m);
                    if cx.get(&rm).is_some() {
                        cx.compact(ui, &rm, 100.0);
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        });
        crate::widgets::sticky_headers(ui, "ff7r_materia", area.inner_rect);
        ui.weak(tr("Each materia is listed with its slot number, since a save often has several of one kind. Materia someone has equipped can't be removed. Level and AP go up to the materia's top level. In Remake, AP counts from the last level, so it stays below what the next level takes."));
    });
    let add = "/Add materia";
    let kinds = keys(cx, add);
    if kinds.is_empty() {
        return;
    }
    panel(ui, "Add materia", |ui| {
        let q = filter_box(ui, "ff7r_add_materia", tr("e.g. Fire, Ifrit"));
        for c in &kinds {
            let p = join(add, c);
            let rows: Vec<(String, String)> = keys(cx, &p).into_iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).map(|k| (k.clone(), join(&p, &k))).collect();
            if rows.is_empty() {
                continue;
            }
            let chosen = rows.iter().filter(|(_, p)| cx.text(p).is_some_and(|v| v != "Don't add")).count();
            let title = if chosen > 0 { trf("{0} materia ({1}, {2} to add)", &[c, &rows.len(), &chosen]) } else { trf("{0} materia ({1})", &[c, &rows.len()]) };
            egui::CollapsingHeader::new(title).id_salt(("ff7r_add_materia", c.as_str())).default_open(!q.is_empty()).show(ui, |ui| {
                value_rows(ui, cx, &format!("ff7r_add_materia_{c}"), &rows);
            });
        }
        ui.weak(tr("New materia start at level 1 with no AP and go into free materia slots when you save. Summons you already own aren't listed."));
    });
}

/// The name of an inventory category in the language in use.
fn ff7r_group(name: &str) -> &str {
    match name {
        "Items" => tr("Items"),
        "Key items" => tr("Key items"),
        "Armor" => tr("Armor"),
        "Accessories" => tr("Accessories"),
        "Music" => tr("Music"),
        "Materials" => tr("Materials"),
        "Currencies" => tr("Currencies"),
        "Outfits" => tr("Outfits"),
        "Transmuter chips" => tr("Transmuter chips"),
        "Folios and manuscripts" => tr("Folios and manuscripts"),
        "Chocobo gear" => tr("Chocobo gear"),
        "Queen's Blood cards" => tr("Queen's Blood cards"),
        "Treasure Trove" => tr("Treasure Trove"),
        "Other" => tr("Other"),
        _ => name,
    }
}

/// FF7 Remake / Rebirth: the inventory by category (amounts, remove) and items to add.
fn ff7r_inventory(ui: &mut Ui, cx: &mut GameCtx) {
    let groups = keys(cx, "/Inventory");
    if groups.is_empty() {
        return;
    }
    panel(ui, "Inventory", |ui| {
        let labels: Vec<String> = groups.iter().map(|g| format!("{} ({})", ff7r_group(g), keys(cx, &join("/Inventory", g)).len())).collect();
        let t = tabs(ui, "ff7r_inv_tab", &labels);
        let g = &groups[t.min(groups.len() - 1)];
        let q = filter_box(ui, "ff7r_inv", tr("e.g. Potion, Bangle"));
        let base = join("/Inventory", g);
        let names: Vec<String> = keys(cx, &base).into_iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).collect();
        egui::ScrollArea::vertical().show_list(ui, "ff7r_inv_scroll", 360.0, |ui| {
            egui::Grid::new(("ff7r_inv_grid", g.as_str())).num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                for n in &names {
                    ui.label(n); // i18n-ok: a name or value from the save, or already translated
                    cx.compact(ui, &join(&base, n), 70.0);
                    let rm = join(&join("/Remove items", g), n);
                    if cx.get(&rm).is_some() {
                        cx.compact(ui, &rm, 100.0);
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        });
        crafting::offer(Game::Ff7Remake, ui, cx);
        ui.weak(tr("Items and materials go up to 99. Removing frees the slot when you save. Key items, currencies, outfits, folios and trophies are shown but can't be removed. Armor and accessories someone is wearing can't be removed (in Rebirth they can't be removed at all, only changed in number)."));
    });
    ff7r_materia(ui, cx);
    let add = "/Add items";
    let cats = keys(cx, add);
    if cats.is_empty() {
        return;
    }
    panel(ui, "Add items", |ui| {
        let q = filter_box(ui, "ff7r_add", tr("e.g. Elixir, Ring"));
        for c in &cats {
            let p = join(add, c);
            let rows: Vec<(String, String)> = keys(cx, &p).into_iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).map(|k| (k.clone(), join(&p, &k))).collect();
            if rows.is_empty() {
                continue;
            }
            let chosen = rows.iter().filter(|(_, p)| cx.text(p).is_some_and(|v| v != "Don't add")).count();
            let name = ff7r_group(c);
            let title = if chosen > 0 { trf("{0} ({1}, {2} to add)", &[&name, &rows.len(), &chosen]) } else { format!("{name} ({})", rows.len()) };
            egui::CollapsingHeader::new(title).id_salt(("ff7r_add", c.as_str())).default_open(!q.is_empty()).show(ui, |ui| {
                value_rows(ui, cx, &format!("ff7r_add_{c}"), &rows);
            });
        }
        ui.weak(tr("Only items this save doesn't have yet are listed. Each goes into a free inventory slot when you save; reopen the file to change its amount afterwards."));
    });
}
