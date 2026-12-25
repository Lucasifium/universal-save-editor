//! Screen for XCOM 2 / War of the Chosen.

use super::*;

const XCOM2_RANKS: [&str; 9] = [crate::i18n::tx("Rookie"), crate::i18n::tx("Squaddie"), crate::i18n::tx("Corporal"), crate::i18n::tx("Sergeant"), crate::i18n::tx("Lieutenant"), crate::i18n::tx("Captain"), crate::i18n::tx("Major"), crate::i18n::tx("Colonel"), crate::i18n::tx("Brigadier")];

pub fn xcom2(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(70, 150, 210);
    let soldiers: Vec<String> = match cx.get("/Soldiers") {
        Some(Value::Object(m)) => m.keys().map(|k| join("/Soldiers", k)).collect(),
        _ => vec![],
    };
    let n = soldiers.len();
    let chimera = cx.get("/Edition").is_some();
    let (title, count) = if chimera {
        ("XCOM: Chimera Squad", if n == 1 { tr("1 agent").to_string() } else { trf("{0} agents", &[&n]) })
    } else {
        ("XCOM 2", if n == 1 { tr("1 soldier").to_string() } else { trf("{0} soldiers", &[&n]) })
    };
    hero(ui, accent, title, &count, |ui| {
        if chimera {
            return;
        }
        for (_, label) in crate::fmt::xcom2::RESOURCES {
            cx.tile(ui, label, &join("/Resources", label), accent);
        }
    });
    if !soldiers.is_empty() {
        let stats = ["HP", "Aim", "Mobility", "Will", "Hacking", "Defense", "Dodge", "Psi", "Armor", "Shield", "Sight"];
        let shown: Vec<&str> = stats.iter().copied().filter(|s| soldiers.iter().any(|b| cx.get(&format!("{b}/Stats/{s}")).is_some())).collect();
        panel(ui, if chimera { "Agents" } else { "Soldiers" }, |ui| {
            let q = filter_box(ui, "xcom2_sold", tr("name or class"));
            let area = egui::ScrollArea::both().show_list(ui, "xcom2_s", 460.0, |ui| {
                egui::Grid::new("xcom2_grid").num_columns(6 + shown.len()).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    crate::widgets::header_row(ui, "xcom2_s", [if chimera { "Agent" } else { "Soldier" }, "Class", "Rank", "Kills toward promotion", "Missions", "Ability points"].into_iter().chain(shown.iter().map(|s| if *s == "Will" { "Willpower" } else { s })).map(crate::i18n::tr_any));
                    for b in &soldiers {
                        let first = cx.text(&format!("{b}/First name")).unwrap_or_default();
                        let last = cx.text(&format!("{b}/Last name")).unwrap_or_default();
                        let nick = cx.text(&format!("{b}/Nickname")).filter(|n| !n.is_empty()).map(|n| format!(" \u{201C}{n}\u{201D}")).unwrap_or_default();
                        let class = cx.text(&format!("{b}/Class")).unwrap_or_default();
                        let name = format!("{first}{nick} {last}");
                        if !q.is_empty() && !name.to_lowercase().contains(&q) && !class.to_lowercase().contains(&q) {
                            continue;
                        }
                        ui.label(name); // i18n-ok: a name or value from the save, or already translated
                        ui.label(words(&class));
                        let rank = format!("{b}/Rank");
                        ui.horizontal(|ui| {
                            cx.compact(ui, &rank, 36.0);
                            if let Some(r) = cx.int(&rank).filter(|_| !chimera).and_then(|r| XCOM2_RANKS.get(r as usize)) {
                                ui.weak(crate::i18n::tr_any(r));
                            }
                        });
                        for f in ["Kills toward promotion", "Missions", "Ability points"] {
                            let p = format!("{b}/{f}");
                            if cx.get(&p).is_some() {
                                cx.compact(ui, &p, 44.0);
                            } else {
                                ui.label("");
                            }
                        }
                        for s in &shown {
                            let p = format!("{b}/Stats/{s}");
                            if cx.get(&p).is_some() {
                                cx.compact(ui, &p, 44.0);
                            } else {
                                ui.label("");
                            }
                        }
                        ui.end_row();
                    }
                });
            });
            crate::widgets::sticky_headers(ui, "xcom2_s", area.inner_rect);
            ui.weak(tr("Rank 0 is Rookie \u{2026} 7 is Colonel (8 Brigadier with some classes). A stat sets the soldier's current and maximum value, so a wounded soldier is healed to it; a bonus from gear or training stays counted inside it. A blank cell is a value the game left at its default."));
        });
        xcom2_details(ui, cx, &soldiers, chimera);
    }
    let doom: Vec<(String, String)> = match cx.get("/Avatar Project") {
        Some(Value::Object(m)) => m.keys().map(|k| (if k == "Fortress" { tr("Fortress").to_string() } else { trf("Facility: {0}", &[&template_words(k.trim_start_matches("Facility "))]) }, join("/Avatar Project", k))).collect(),
        _ => vec![],
    };
    if !doom.is_empty() {
        panel(ui, "Avatar Project", |ui| {
            value_rows(ui, cx, "xcom2_doom", &doom);
            ui.weak(tr("The progress bar is the sum of these. Set them to 0 to push the project back."));
        });
    }
    let rows: Vec<(String, String)> = match cx.get("/Storage") {
        Some(Value::Object(m)) => m.iter().filter(|(_, v)| v.as_i64().is_some_and(|n| n > 0)).map(|(k, _)| (template_words(k).replace("Advent", "ADVENT"), join("/Storage", k))).collect(),
        _ => vec![],
    };
    if !rows.is_empty() {
        panel(ui, "Storage", |ui| {
            value_rows(ui, cx, "xcom2_store", &rows);
            ui.weak(tr("What the Avenger has in storage."));
        });
    }
}

/// A game template name spaced out with its capitals kept: "SniperRifle_BM" is "Sniper Rifle BM",
/// "EpicPCSConditioning" is "Epic PCS Conditioning".
fn template_words(name: &str) -> String {
    let c: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &ch) in c.iter().enumerate() {
        if ch == '_' {
            out.push(' ');
            continue;
        }
        if i > 0 && ch.is_uppercase() {
            let prev = c[i - 1];
            let next_lower = c.get(i + 1).is_some_and(|n| n.is_lowercase());
            if prev.is_lowercase() || prev.is_ascii_digit() || (prev.is_uppercase() && next_lower) {
                out.push(' ');
            }
        }
        out.push(ch);
    }
    out
}

/// An inventory slot (`eInvSlot_` name) as the armory calls it.
fn xcom2_slot(slot: &str) -> String {
    let label = match slot {
        "PrimaryWeapon" => crate::i18n::tx("Primary weapon"),
        "SecondaryWeapon" => crate::i18n::tx("Secondary weapon"),
        "HeavyWeapon" => crate::i18n::tx("Heavy weapon"),
        "Armor" => crate::i18n::tx("Armor"),
        "Utility" => crate::i18n::tx("Utility"),
        "GrenadePocket" => crate::i18n::tx("Grenade pocket"),
        "AmmoPocket" => crate::i18n::tx("Ammo pocket"),
        "CombatSim" => crate::i18n::tx("Combat sim"),
        "Backpack" => crate::i18n::tx("Backpack"),
        other => return template_words(other),
    };
    crate::i18n::tr_any(label).to_string()
}

/// One soldier's ability tree (learned ones ticked) and what they carry. Both are read-only.
fn xcom2_details(ui: &mut Ui, cx: &mut GameCtx, soldiers: &[String], chimera: bool) {
    let names: Vec<String> = soldiers
        .iter()
        .map(|b| {
            let first = cx.text(&format!("{b}/First name")).unwrap_or_default();
            let last = cx.text(&format!("{b}/Last name")).unwrap_or_default();
            let class = cx.text(&format!("{b}/Class")).map(|c| words(&c)).unwrap_or_default();
            format!("{first} {last} \u{00B7} {class}")
        })
        .collect();
    // Two soldiers with the same name and class get their number, so each can be picked.
    let names: Vec<String> = names
        .iter()
        .zip(soldiers)
        .map(|(n, b)| if names.iter().filter(|m| *m == n).count() > 1 { format!("{n}  #{}", b.rsplit('/').next().unwrap_or_default().split(' ').next().unwrap_or_default()) } else { n.clone() })
        .collect();
    let sid = egui::Id::new("xcom2_detail_pick");
    // Start on the first soldier with an ability tree (rookies have none yet).
    let first = soldiers.iter().position(|b| cx.get(&format!("{b}/Abilities")).is_some()).unwrap_or(0);
    let mut pick = ui.data(|d| d.get_temp::<usize>(sid)).unwrap_or(first).min(soldiers.len() - 1);
    panel(ui, if chimera { "Agent details" } else { "Soldier details" }, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(if chimera { tr("Agent:") } else { tr("Soldier:") });
            if let Some(Value::String(n)) = crate::widgets::choice_editor_named(ui, "xcom2_detail", &names[pick], &names, 260.0, if chimera { tr("Agent") } else { tr("Soldier") }) {
                if let Some(i) = names.iter().position(|s| *s == n) {
                    pick = i;
                }
            }
        });
        let b = &soldiers[pick];
        if let Some(Value::Array(tree)) = cx.get(&format!("{b}/Abilities")).cloned() {
            ui.add_space(4.0);
            ui.strong(tr("Abilities"));
            egui::ScrollArea::horizontal().id_salt("xcom2_tree_s").show_wide(ui, |ui| egui::Grid::new("xcom2_tree").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for (r, rank) in tree.iter().enumerate() {
                    // Tree row 0 is what a Squaddie learns.
                    // Row names as other screens' grids have them; the boxes greyed out are what says read-only.
                    ui.label(XCOM2_RANKS.get(r + 1).map(|n| crate::i18n::tr_any(n)).unwrap_or_default());
                    for a in rank.as_array().map(Vec::as_slice).unwrap_or_default() {
                        let mut learned = a["Learned"] == true;
                        let words = template_words(a["Ability"].as_str().unwrap_or_default());
                        match a["option"].as_str() {
                            // Abilities of the ranks the soldier has reached: tick to learn, untick to forget.
                            Some(label) => {
                                let key = crate::tree::esc(label);
                                let (group, on, off) = if learned { ("Forget ability", "Keep", "Forget") } else { ("Learn ability", "Learn", "Don't learn") };
                                let path = format!("{b}/{group}/{key}");
                                let now = cx.text(&path).unwrap_or_default();
                                let mut ticked = if learned { now != off } else { now == on };
                                if ui.checkbox(&mut ticked, words).changed() {
                                    let v = if ticked { on } else { off };
                                    cx.set(&path, Value::from(v));
                                }
                            }
                            // Ranks the soldier hasn't reached yet: shown, not changed.
                            None => {
                                ui.add_enabled(false, egui::Checkbox::new(&mut learned, words));
                            }
                        }
                    }
                    ui.end_row();
                }
            }));
            ui.weak(tr("Ticked abilities are learned. Tick one to teach it, untick to forget it (ranks the soldier has reached). Ranks above are shown only."));
        }
        if let Some(Value::Array(gear)) = cx.get(&format!("{b}/Equipment")).cloned() {
            ui.add_space(4.0);
            ui.strong(tr("Equipment"));
            egui::ScrollArea::horizontal().id_salt("xcom2_gear_s").show_wide(ui, |ui| egui::Grid::new("xcom2_gear").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for g in &gear {
                    ui.label(xcom2_slot(g["Slot"].as_str().unwrap_or_default()));
                    ui.label(template_words(g["Item"].as_str().unwrap_or_default())); // i18n-ok: a name from the save
                    match g["tier"].as_str() {
                        Some(label) => cx.cell(ui, &format!("{b}/Item tier/{}", crate::tree::esc(label)), 130.0),
                        None => {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            }));
        }
        if !chimera {
            ui.weak(tr("Weapons and armour with a drop-down can move to another tier. Change them in a save made at base, not during a mission. The soldier's class is shown only."));
        }
    });
    ui.data_mut(|d| d.insert_temp(sid, pick));
}

#[test]
fn template_words_keep_capitals() {
    assert_eq!(template_words("SniperRifle_BM"), "Sniper Rifle BM");
    assert_eq!(template_words("EpicPCSConditioning"), "Epic PCS Conditioning");
    assert_eq!(template_words("XPad"), "X Pad");
    assert_eq!(template_words("DeadEye"), "Dead Eye");
}
