//! Screens for games whose saves use general-purpose formats (JSON, XML, Lua, NBT…):
//! the values players care about, laid out like the game shows them. Everything is
//! looked up by name and simply left out when a save doesn't have it.

use crate::i18n::{tr, tr_any, trf, tx};
use crate::widgets::ListBox;
use super::{columns, fact, fmt_num, hero, meter, panel, tabs, words, GameCtx};
use crate::json_view::pointer_escape;
use eframe::egui::{self, Color32, RichText, Ui};
use crate::widgets;
use serde_json::Value;

fn keys(cx: &GameCtx, p: &str) -> Vec<String> {
    match cx.get(p) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    }
}

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

/// Rows of (label, pointer) as a two-column grid, split into columns where the panel is wide.
fn grid(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(&str, String)]) {
    let rows: Vec<(&str, &str, f32)> = rows.iter().map(|(l, p)| (*l, p.as_str(), 160.0)).collect();
    cx.value_grid(ui, id, &rows);
}

/// A panel for an object of groups (`/Items/Weapons/Iron Dagger`): a tab per group, a box to
/// filter by name and the group's rows A to Z. Nothing when the object is missing or empty.
pub(super) fn grouped(ui: &mut Ui, cx: &mut GameCtx, title: &str, path: &str, help: &str) {
    // Tabs in a fixed order, the catch-all last; any other name (a school of magic) A to Z before it.
    const ORDER: [&str; 21] = [
        tx("Weapons"),
        tx("Armor and clothing"),
        tx("Apparel"),
        tx("Ammo"),
        tx("Aid"),
        tx("Junk"),
        tx("Materials"),
        tx("Potions"),
        tx("Ingredients"),
        tx("Potions and ingredients"),
        tx("Potions and food"),
        tx("Arrows and bolts"),
        tx("Books and scrolls"),
        tx("Tools"),
        tx("Weapon mods"),
        tx("Misc"),
        tx("Holotapes"),
        tx("Keys"),
        tx("Quest items"),
        tx("Keys and quest items"),
        tx("Other"),
    ];
    let mut groups: Vec<String> = keys(cx, path).into_iter().filter(|g| !keys(cx, &join(path, g)).is_empty()).collect();
    if groups.is_empty() {
        return;
    }
    let last = ORDER.len() - 1;
    groups.sort();
    groups.sort_by_key(|g| ORDER.iter().position(|o| o == g).unwrap_or(last - 1) + usize::from(g == ORDER[last]));
    panel(ui, title, |ui| {
        let shown: Vec<String> = groups.iter().map(|g| crate::i18n::tr_any(g).to_string()).collect();
        let t = tabs(ui, path, &shown);
        let base = join(path, &groups[t]);
        let q = super::screens2::filter_box(ui, path, tr("Type to filter…"));
        let mut rows: Vec<(String, String)> = keys(cx, &base).into_iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).map(|k| (k.clone(), join(&base, &k))).collect();
        super::sort_by_name(&mut rows);
        egui::ScrollArea::vertical().show_list(ui, (path, "list", t), 380.0, |ui| super::fit_rows(ui, cx, (path, "rows", t), &rows, 90.0, 84.0));
        ui.weak(help); // i18n-ok: translated by the caller
    });
}

/// Morrowind and Oblivion: the carried items, the items and spells that can be added, and
/// (Morrowind) the factions.
pub(super) fn elder_scrolls(ui: &mut Ui, cx: &mut GameCtx, morrowind: bool) {
    let help = if morrowind {
        tr("How many of each item the character carries. Items without a name in the base game or its two expansions are shown by their id.")
    } else {
        tr("How many of each item the character carries. Keys, quest items and items from mods or made in the game are shown but can't be changed.")
    };
    grouped(ui, cx, tr("Inventory"), "/Inventory", help);
    grouped(ui, cx, tr("Add items"), "/Add items", tr("Base-game items the character doesn't carry. Set a count and save; the items join the inventory."));
    grouped(ui, cx, tr("Spells"), "/Spells", tr("Tick a spell to learn it, as if the character had bought it. Known spells stay ticked and can't be forgotten here."));
    let factions = keys(cx, "/Factions");
    if factions.is_empty() {
        return;
    }
    panel(ui, "Factions", |ui| {
        super::row_columns(ui, 420.0, factions.len(), |ui, range, col| {
            // The two boxes with their −/+ and the gaps come first; a long name wraps.
            let name_w = (ui.available_width() - 2.0 * 124.0 - 24.0).clamp(80.0, 200.0);
            egui::Grid::new(("mw_factions", col)).num_columns(3).spacing([12.0, 6.0]).max_col_width(name_w).show(ui, |ui| {
                ui.strong(tr("Faction"));
                ui.strong(tr("Rank"));
                ui.strong(tr("Reputation"));
                ui.end_row();
                for f in &factions[range] {
                    let base = join("/Factions", f);
                    ui.label(f); // i18n-ok: a faction's name from the game
                    if cx.get(&format!("{base}/Rank")).is_some() {
                        cx.cell(ui, &format!("{base}/Rank"), 60.0);
                    } else {
                        ui.weak("\u{2013}");
                    }
                    cx.cell(ui, &format!("{base}/Reputation"), 60.0);
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Rank 0 is the lowest and 9 the highest; a dash marks a faction the character hasn't joined."));
    });
}

/// Every scalar value of an object, as a grid spread over columns.
fn object_columns(ui: &mut Ui, cx: &mut GameCtx, id: &str, base: &str, label: impl Fn(&str) -> String) {
    let ks: Vec<String> = keys(cx, base).into_iter().filter(|k| !matches!(cx.get(&join(base, k)), Some(Value::Object(_) | Value::Array(_)))).collect();
    let rows: Vec<(String, String)> = ks.iter().map(|k| (label(k), join(base, k))).collect();
    super::fit_rows(ui, cx, id, &rows, 80.0, 84.0);
}

/// A Bethesda save header's text (name, place) in the code page the player picked, for saves
/// made on a Windows set to a language the automatic choice can't tell. Only how the text is
/// shown: it is never written.
pub(super) struct HeaderTexts {
    texts: Option<std::sync::Arc<crate::fmt::bethesda::HeaderText>>,
    id: egui::Id,
    enc: usize,
}

impl HeaderTexts {
    pub(super) fn of(ui: &Ui, cx: &GameCtx) -> Self {
        let texts = cx.tree.and_then(|t| t.attachment()).and_then(|a| a.downcast::<crate::fmt::bethesda::HeaderText>().ok());
        let id = egui::Id::new(("beth_text_encoding", texts.as_ref().map_or(0, |t| t.id())));
        let enc = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0);
        Self { texts, id, enc }
    }

    /// The field stored under `key`, if the save handed its bytes to the screen.
    pub(super) fn get(&self, key: &str) -> Option<String> {
        self.texts.as_ref().and_then(|t| t.get(key, self.enc))
    }

    /// The "Text encoding" drop-down, shown only when some field could read differently.
    pub(super) fn picker(&self, ui: &mut Ui) {
        if !self.texts.as_ref().is_some_and(|t| t.needs_choice()) {
            return;
        }
        let mut pick = self.enc;
        ui.horizontal(|ui| {
            ui.label(tr("Text encoding"));
            let names = crate::fmt::bethesda::TEXT_ENCODINGS;
            egui::ComboBox::from_id_salt("beth_text_encoding").selected_text(tr_any(names[self.enc.min(names.len() - 1)])).show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(&mut pick, i, tr_any(n));
                }
            })
            .response
            .on_hover_text(tr("If the name or location shows wrong letters, pick the language Windows was set to when the save was made. This only changes how the text is shown; the save isn't changed."));
        });
        if pick != self.enc {
            ui.data_mut(|d| d.insert_temp(self.id, pick));
        }
    }
}

// ------------------------------------------------------------------ Skyrim / Fallout 4

pub fn bethesda(ui: &mut Ui, cx: &mut GameCtx) {
    let fallout = cx.tree.is_some_and(|t| t.kind_name.starts_with("Fallout"));
    let accent = if fallout { Color32::from_rgb(90, 190, 110) } else { Color32::from_rgb(150, 170, 200) };
    let header = HeaderTexts::of(ui, cx);
    let text = |p: &str| header.get(p.trim_start_matches("/Save/")).or_else(|| cx.text(p));
    let name = text("/Save/Player name").filter(|n| !n.is_empty()).unwrap_or_else(|| if fallout { "Sole Survivor".into() } else { "Dragonborn".into() });
    let sub: Vec<String> = ["/Save/Race", "/Save/Sex", "/Save/Location"]
        .iter()
        .filter_map(|p| text(p))
        .map(|s| s.strip_suffix("Race").map(words).unwrap_or(s))
        .filter(|s| !s.is_empty())
        .collect();
    hero(ui, accent, &name, &sub.join("  \u{00B7}  "), |ui| {
        if cx.can_edit("/Save/Level") {
            cx.tile(ui, "Level", "/Save/Level", accent);
        } else if let Some(l) = cx.int("/Save/Level") {
            fact(ui, "Level", &l.to_string(), accent);
        }
        if let (Some(x), Some(n)) = (cx.num("/Save/Experience"), cx.num("/Save/Experience for next level")) {
            fact(ui, "Experience", &format!("{} / {}", fmt_num(x.round()), fmt_num(n.round())), accent);
        }
        // Stored like "0d.2h.13m.0 days.2 hours.13 minutes".
        if let Some(t) = cx.text("/Save/Play time") {
            fact(ui, "Play time", &t.split_whitespace().next().unwrap_or("").split('.').take(3).collect::<Vec<_>>().join(" "), accent);
        }
        if cx.get("/Gold").is_some() {
            cx.tile(ui, "Gold", "/Gold", accent);
        }
        if cx.get("/Caps").is_some() {
            cx.tile(ui, "Caps", "/Caps", accent);
        }
        if cx.get("/Dragon souls").is_some() {
            cx.tile(ui, "Dragon souls", "/Dragon souls", accent);
        }
    });
    ui.weak(tr("The character's name, level and location are shown as the game recorded them; the values below can be edited."));
    header.picker(ui);
    ui.add_space(6.0);
    if cx.get("/S.P.E.C.I.A.L.").is_some() {
        panel(ui, "S.P.E.C.I.A.L.", |ui| {
            object_columns(ui, cx, "beth_special", "/S.P.E.C.I.A.L.", |k| crate::i18n::tr_any(k).to_string());
            ui.weak(tr("The character's own values (books and bobbleheads included), 1 to 100. Derived values such as health and carry weight follow in the game."));
        });
    }
    if cx.get("/Attributes").is_some() {
        panel(ui, "Attributes", |ui| {
            object_columns(ui, cx, "beth_attributes", "/Attributes", |k| crate::i18n::tr_any(k).to_string());
            ui.weak(tr("The character's own values, before gear and perks. Health, magicka and stamina start at 100, and one of them grows by 10 at each level. The game adds 5 to the carry weight for every level put into stamina."));
        });
    }
    if cx.get("/Skills").is_some() {
        panel(ui, "Skills", |ui| {
            object_columns(ui, cx, "beth_skills", "/Skills", |k| crate::i18n::tr_any(k).to_string());
            ui.weak(tr("Each skill's level, 15 to 100. The Skill Increases statistic moves with it; the character's level and perk points don't change."));
        });
    }
    let mut groups = keys(cx, "/Perks");
    if !groups.is_empty() {
        // Fallout 4's groups; Skyrim has one per skill, A to Z.
        const PERKS: [&str; 4] = ["Perks", "Magazines", "Bobbleheads", "Companions"];
        let skyrim = cx.get("/Perks/Smithing").is_some();
        groups.sort_by_key(|g| PERKS.iter().position(|o| o == g).unwrap_or(PERKS.len()));
        panel(ui, "Perks", |ui| {
            let shown: Vec<String> = groups
                .iter()
                .map(|g| match g.as_str() {
                    "Magazines" => tr("Magazines"),
                    "Bobbleheads" => tr("Bobbleheads"),
                    "Companions" => tr("Companions"),
                    "Perks" => tr("Perks"),
                    skill => crate::i18n::tr_any(skill),
                })
                .map(str::to_string)
                .collect();
            let t = tabs(ui, "beth_perks", &shown);
            let base = join("/Perks", &groups[t]);
            let mut rows: Vec<(String, String)> = keys(cx, &base).into_iter().map(|k| (k.clone(), join(&base, &k))).collect();
            super::sort_by_name(&mut rows);
            egui::ScrollArea::vertical().show_list(ui, ("beth_perks_s", t), 300.0, |ui| super::fit_rows(ui, cx, ("beth_pk", t), &rows, 90.0, 84.0));
            if skyrim {
                ui.weak(tr("A perk can be raised to its top rank. This uses no perk points, and ranks can't be taken away. Skill and perk requirements aren't checked. Vampire Lord and werewolf perks aren't listed."));
                return;
            }
            ui.weak(tr("The rank of each base-game perk; for a magazine, the issues read. A perk of the S.P.E.C.I.A.L. chart can be raised to its top rank (it uses no perk points, and ranks can't be taken away), and so can the issues read of a magazine whose issues all raise one perk. Level and S.P.E.C.I.A.L. requirements aren't checked. Perks from add-ons aren't listed."));
        });
    }
    grouped(ui, cx, tr("Spells"), "/Spells", tr("Tick a spell to learn it, as if the character had read its spell tome. Known spells stay ticked and can't be forgotten here."));
    let help = if fallout {
        tr("How many of each item the character carries. Items without a name (armour, clothing, weapon mods, items from mods) are shown by the game's item number. Items with mods, condition or a name of their own, keys and holotapes are shown but can't be changed.")
    } else {
        tr("How many of each item the character carries. Items without a name (weapons, armour, books, items from mods) are shown by the game's item number. Quest items are shown but can't be changed.")
    };
    grouped(ui, cx, tr("Inventory"), "/Items", help);
    grouped(ui, cx, tr("Add items"), "/Add items", tr("Base-game items the character doesn't carry. Set a count and save; the items join the inventory."));
    if cx.get("/Game time").is_some() {
        panel(ui, "Game time", |ui| object_columns(ui, cx, "beth_time", "/Game time", |k| k.to_string()));
    }
    if cx.get("/Misc stats").is_some() {
        // The game names most statistics in words; a few added later ("NumVampirePerks") are spelled out.
        panel(ui, "Statistics", |ui| {
            object_columns(ui, cx, "beth_stats", "/Misc stats", |k| if k.contains(' ') { k.to_string() } else { words(k.strip_prefix("Num").filter(|r| r.starts_with(char::is_uppercase)).unwrap_or(k)) })
        });
    }
}

// ------------------------------------------------------------------ Hades / Hades II

/// Friendly names for Hades and Hades II resources (the rest are spelled out).
fn hades_name(key: &str, two: bool) -> Option<&'static str> {
    Some(match key {
        "GiftPoints" => "Nectar",
        "SuperGiftPoints" => "Ambrosia",
        _ if two => match key {
            "MetaCurrency" => "Bones",
            "MetaCardPointsCommon" => "Ash",
            "MemPointsCommon" => "Psyche",
            "CardUpgradePoints" => "Moon Dust",
            "MetaFabric" => "Silk",
            "Money" => "Gold (this run)",
            _ => return None,
        },
        "MetaPoints" => "Darkness",
        "Gems" => "Gemstones",
        "LockKeys" => "Chthonic Keys",
        "SuperLockKeys" => "Titan Blood",
        "SuperGems" => "Diamonds",
        _ => return None,
    })
}

pub fn hades(ui: &mut Ui, cx: &mut GameCtx) {
    let res = "/GameState/Resources";
    let two = cx.get(&join(res, "MemPointsCommon")).is_some() || cx.get(&join(res, "MetaCurrency")).is_some();
    let accent = if two { Color32::from_rgb(160, 110, 220) } else { Color32::from_rgb(220, 80, 60) };
    let mut sub = vec![(if two { "Hades II" } else { "Hades" }).to_string()];
    if let Some(n) = cx.int("/GameState/CompletedRunsCache") {
        sub.push(trf("{0} nights", &[&n]));
    }
    if let Some(n) = cx.int("/GameState/ClearedRunsCache") {
        sub.push(trf("{0} cleared", &[&n]));
    }
    hero(ui, accent, if two { "Melino\u{00EB}" } else { "Zagreus" }, &sub.join("  \u{00B7}  "), |ui| {
        let main: &[&str] = if two { &["MetaCardPointsCommon", "MemPointsCommon", "MetaCurrency", "CardUpgradePoints", "GiftPoints"] } else { &["MetaPoints", "Gems", "LockKeys", "GiftPoints", "SuperLockKeys", "SuperGems", "SuperGiftPoints"] };
        for k in main {
            cx.tile(ui, hades_name(k, two).unwrap_or(k), &join(res, k), accent);
        }
    });
    let facts: Vec<(&str, String)> = [
        ("Play time", cx.num("/GameState/GameplayTime").map(|s| trf("{0} hours", &[&format!("{:.1}", s / 3600.0)]))),
        ("Deepest run", cx.int("/GameState/HighestRunDepthCache").map(|n| trf("{0} rooms", &[&n]))),
        ("Last killed by", cx.text("/GameState/CauseOfDeathDisplay").or_else(|| cx.text("/GameState/CauseOfDeath"))),
        ("Weapon", cx.text("/GameState/PrimaryWeaponName").map(|w| words(w.trim_start_matches("Weapon")))),
        ("Familiar", cx.text("/GameState/EquippedFamiliar").map(|f| words(f.trim_end_matches("Familiar")))),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k, v)))
    .collect();
    if !facts.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for (k, v) in &facts {
                fact(ui, k, v, accent);
            }
        });
        ui.add_space(8.0);
    }
    // Resources, grouped the way the game's inventory groups them.
    let all = keys(cx, res);
    let group = |k: &str| -> usize {
        if k.starts_with("Plant") || k.starts_with("Seed") {
            1
        } else if k.starts_with("Ore") {
            2
        } else if k.starts_with("Fish") {
            3
        } else if k.starts_with("Mixer") {
            4
        } else {
            0
        }
    };
    let names = ["Currencies", "Plants & seeds", "Ores", "Fish", "Reagents"];
    let present: Vec<usize> = (0..names.len()).filter(|g| all.iter().any(|k| group(k) == *g)).collect();
    if !present.is_empty() {
        hades_resources(ui, cx, two, &all, &present, &names, &group);
    }
    hades_more(ui, cx, two);
}

fn hades_resources(ui: &mut Ui, cx: &mut GameCtx, two: bool, all: &[String], present: &[usize], names: &[&str; 5], group: &dyn Fn(&str) -> usize) {
    let res = "/GameState/Resources";
    panel(ui, "Resources", |ui| {
        let labels: Vec<String> = present.iter().map(|&g| names[g].to_string()).collect();
        let t = present[tabs(ui, "hades_res_tab", &labels)];
        let mut ks: Vec<&String> = all.iter().filter(|k| group(k) == t).collect();
        ks.sort_by_key(|k| (hades_name(k, two).is_none(), hades_name(k, two).map(str::to_string).unwrap_or_else(|| words(k))));
        let cols = ((ui.available_width() / 400.0).floor() as usize).clamp(1, 3);
        let per = ks.len().div_ceil(cols).max(1);
        ui.columns(cols, |cs| {
            for (c, chunk) in ks.chunks(per).enumerate() {
                let ui = &mut cs[c];
                let label_w = (ui.available_width() - 250.0).max(80.0);
                for k in chunk {
                    let label = hades_name(k, two).map(str::to_string).unwrap_or_else(|| words(k));
                    cx.row_fixed(ui, &label, &join(res, k), label_w, 80.0);
                }
            }
        });
    });
}

/// Keepsake name from the key: the rack's name in Hades II, the key spelled out otherwise.
fn hades_keepsake(key: &str, two: bool) -> String {
    let list: &[(&str, &str)] = if two { &crate::fmt::hades_data::KEEPSAKES2 } else { &crate::fmt::hades_data::KEEPSAKES1 };
    if let Some(n) = list.iter().find(|k| k.0 == key) {
        return n.1.to_string();
    }
    // The keys end in a word that only says what kind of thing it is.
    let w = words(key);
    w.rsplit_once(' ').map_or(w.clone(), |(a, _)| a.to_string())
}

/// The panels past the resources: ranks, keepsakes and the rest of what the save keeps by name.
/// Only what the save already holds is listed; nothing is added to it.
fn hades_more(ui: &mut Ui, cx: &mut GameCtx, two: bool) {
    use crate::fmt::hades_data as data;
    let st = "/GameState";
    let general: Vec<(&str, String)> = vec![
        ("God Mode level", join(st, "EasyModeLevel")),
        ("Hell Mode", join(&join(st, "Flags"), "HardMode")),
        ("Grasp limit", join(st, "MetaUpgradeLimitLevel")),
    ]
    .into_iter()
    .filter(|(_, p)| cx.get(p).is_some())
    .collect();
    if !general.is_empty() {
        panel(ui, "Progress", |ui| {
            grid(ui, cx, "hades_progress", &general);
            if two {
                ui.weak(tr("The game marks a save as cheated for good when a value goes past its own limit, so these boxes stop at the limits the game checks."));
            }
        });
    }
    let mu = join(st, "MetaUpgradeState");
    let cards: Vec<(&str, String, String)> = data::ARCANA
        .iter()
        .map(|(k, n)| (*n, join(&join(&mu, k), "Level"), join(&join(&mu, k), "Unlocked")))
        .filter(|(_, lv, _)| cx.get(lv).is_some())
        .collect();
    if two && !cards.is_empty() {
        panel(ui, "Arcana", |ui| {
            ui.weak(tr("Card ranks go from 0 to 3 (the game marks a save as cheated above rank III). Only cards the save already holds are listed."));
            ui.set_min_width(ui.available_width());
            // A long (translated) name or heading wraps on a phone instead of pushing the boxes past the edge.
            let names_w = (ui.available_width() - 220.0).max(110.0);
            egui::Grid::new("hades_arcana").num_columns(3).striped(true).spacing([18.0, 4.0]).max_col_width(names_w).show(ui, |ui| {
                ui.strong(tr("Card"));
                ui.strong(tr("Rank"));
                ui.strong(tr("Unlocked"));
                ui.end_row();
                for (name, level, unlocked) in &cards {
                    cx.label(ui, name, level);
                    cx.compact(ui, level, 70.0);
                    if cx.get(unlocked).is_some() {
                        cx.editor_named(ui, unlocked, 40.0, &format!("{}, {}", crate::i18n::tr_any(name), tr("Unlocked")));
                    } else {
                        ui.weak("\u{2013}");
                    }
                    ui.end_row();
                }
            });
        });
    }
    let kc = join(st, "KeepsakeChambers");
    let mut keeps: Vec<String> = keys(cx, &kc);
    keeps.sort_by_key(|k| (!data::KEEPSAKES2.iter().any(|x| x.0 == k.as_str()), hades_keepsake(k, two)));
    if !keeps.is_empty() {
        panel(ui, "Keepsakes", |ui| {
            ui.weak(tr("Chambers cleared with each keepsake equipped; the game works its rank out from this count."));
            ui.set_min_width(ui.available_width());
            // On a narrow screen the "Received" column is left out so the names keep their room.
            let narrow = ui.available_width() < 560.0;
            egui::Grid::new("hades_keepsakes").num_columns(if narrow { 2 } else { 3 }).striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Keepsake"));
                ui.strong(tr("Chambers cleared"));
                if !narrow {
                    ui.strong(tr("Received"));
                }
                ui.end_row();
                for k in &keeps {
                    let count = join(&kc, k);
                    let got = join(&join(st, "GiftPresentation"), k);
                    cx.label(ui, &hades_keepsake(k, two), &count);
                    cx.editor(ui, &count, 80.0);
                    if !narrow {
                        if cx.get(&got).is_some() {
                            cx.editor_named(ui, &got, 40.0, &format!("{}, {}", hades_keepsake(k, two), tr("Received")));
                        } else {
                            ui.weak("\u{2013}");
                        }
                    }
                    ui.end_row();
                }
            });
        });
    }
    let su = join(st, "ShrineUpgrades");
    let vows: Vec<(&str, &str, i64)> = data::VOWS.iter().filter(|v| cx.get(&join(&su, v.0)).is_some()).map(|v| (v.0, v.1, v.2)).collect();
    if two && !vows.is_empty() {
        panel(ui, "Vows", |ui| {
            ui.weak(tr("Vow ranks from 0 up to each vow's highest rank. Only vows the save already holds are listed."));
            ui.set_min_width(ui.available_width());
            // A long (translated) name or heading wraps on a phone instead of pushing the boxes past the edge.
            let names_w = (ui.available_width() - 220.0).max(110.0);
            egui::Grid::new("hades_vows").num_columns(3).striped(true).spacing([18.0, 4.0]).max_col_width(names_w).show(ui, |ui| {
                ui.strong(tr("Vow"));
                ui.strong(tr("Rank"));
                ui.strong(tr("Highest rank"));
                ui.end_row();
                for (k, name, max) in &vows {
                    let p = join(&su, k);
                    cx.label(ui, name, &p);
                    cx.compact(ui, &p, 70.0);
                    ui.weak(max.to_string());
                    ui.end_row();
                }
            });
        });
    }
    if !two {
        let rel: Vec<(&str, String)> = data::GIFTS1.iter().map(|(k, n)| (*n, join(&join(&join(st, "Gift"), k), "Value"))).filter(|(_, p)| cx.get(p).is_some()).collect();
        if !rel.is_empty() {
            panel(ui, "Relationships", |ui| {
                ui.weak(tr("Gift points with each character; the game works the relationship rank out from them."));
                grid(ui, cx, "hades_gifts", &rel);
            });
        }
        let fish: Vec<(&str, String)> = data::FISH1.iter().map(|(k, n)| (*n, join(&join(st, "CaughtFish"), k))).filter(|(_, p)| cx.get(p).is_some()).collect();
        if !fish.is_empty() {
            panel(ui, "Fish caught", |ui| grid(ui, cx, "hades_fish", &fish));
        }
    }
}

// ------------------------------------------------------------------ Stardew Valley

/// Stardew Valley: total skill XP for levels 1–10.
const SDV_XP: [i64; 10] = [100, 380, 770, 1300, 2150, 3300, 4800, 6900, 10_000, 15_000];

pub fn stardew(ui: &mut Ui, cx: &mut GameCtx) {
    let p = "/SaveGame/player";
    let g = "/SaveGame";
    let accent = Color32::from_rgb(110, 170, 70);
    let name = cx.text(&join(p, "name")).unwrap_or_else(|| "Farmer".into());
    let mut sub = vec![];
    if let Some(f) = cx.text(&join(p, "farmName")) {
        sub.push(trf("{0} Farm", &[&f]));
    }
    if let (Some(s), Some(d), Some(y)) = (cx.text(&join(g, "currentSeason")), cx.int(&join(g, "dayOfMonth")), cx.int(&join(g, "year"))) {
        let mut season = s.clone();
        if let Some(c) = season.get_mut(0..1) {
            c.make_ascii_uppercase();
        }
        sub.push(trf("{0} {1}, Year {2}", &[&season, &d, &y]));
    }
    hero(ui, accent, &name, &sub.join("  \u{00B7}  "), |ui| {
        for (cap, k) in [("Gold", "money"), ("Qi Gems", "qiGems"), ("Casino coins", "clubCoins")] {
            cx.tile(ui, cap, &join(p, k), accent);
        }
        cx.tile(ui, "Golden Walnuts", &join(g, "goldenWalnuts"), accent);
    });
    let left = |ui: &mut Ui, cx: &mut GameCtx| {
        // A save without these values (a made-up one) gets no empty panel.
        if ["health", "stamina", "maxHealth", "maxStamina", "maxItems", "houseUpgradeLevel", "deepestMineLevel"].iter().all(|k| cx.get(&join(p, k)).is_none()) {
            return;
        }
        panel(ui, "Health & energy", |ui| {
            if let (Some(h), Some(m)) = (cx.num(&join(p, "health")), cx.num(&join(p, "maxHealth"))) {
                meter(ui, "Health", h, m, Color32::from_rgb(200, 60, 60));
            }
            if let (Some(h), Some(m)) = (cx.num(&join(p, "stamina")), cx.num(&join(p, "maxStamina"))) {
                meter(ui, "Energy", h, m, Color32::from_rgb(220, 180, 50));
            }
            grid(ui, cx, "sdv_health", &[("Max health", join(p, "maxHealth")), ("Max energy", join(p, "maxStamina")), (crate::i18n::tx("Backpack slots"), join(p, "maxItems")), (crate::i18n::tx("House upgrades"), join(p, "houseUpgradeLevel")), (crate::i18n::tx("Deepest mine level"), join(p, "deepestMineLevel"))]);
        });
    };
    let right = |ui: &mut Ui, cx: &mut GameCtx| {
        panel(ui, "Skills", |ui| {
            // (name, level key, index in experiencePoints, colour).
            for (label, k, xi, c) in [
                ("Farming", "farmingLevel", 0, Color32::from_rgb(110, 170, 70)),
                ("Mining", "miningLevel", 3, Color32::from_rgb(150, 110, 80)),
                ("Foraging", "foragingLevel", 2, Color32::from_rgb(70, 140, 90)),
                ("Fishing", "fishingLevel", 1, Color32::from_rgb(70, 130, 200)),
                ("Combat", "combatLevel", 4, Color32::from_rgb(200, 70, 70)),
                ("Luck", "luckLevel", 5, Color32::from_rgb(200, 170, 60)),
            ] {
                // cap: Stardew skill levels stop at 10
                cx.capped_attribute(ui, label, &join(p, k), 10.0, c);
                let xp = format!("{p}/experiencePoints/int/{xi}");
                if cx.get(&xp).is_some() {
                    ui.horizontal(|ui| {
                        ui.add_space(118.0);
                        cx.label(ui, "XP", &xp);
                        cx.editor(ui, &xp, 80.0);
                        let have = cx.int(&xp).unwrap_or(0);
                        match SDV_XP.iter().find(|&&t| t > have) {
                            Some(t) => ui.weak(trf("level {0} at {1}", &[&(SDV_XP.iter().position(|x| x == t).unwrap() + 1), &(fmt_num(*t as f64))])),
                            None => ui.weak(tr("max")),
                        };
                    });
                }
            }
            ui.weak(tr("Levels 0\u{2013}10. Raising XP is the natural way: the game levels the skill up overnight and lets you pick professions at 5 and 10. Setting the level directly skips those choices."));
        });
    };
    // Through the shared columns, which draw the panels one under the other when they are tabs
    // (a plain two-column split left each tab half the width, Skills on an empty left half).
    super::columns(ui, 360.0, 2, |ui, k| if k == 0 { left(ui, cx) } else { right(ui, cx) });
    super::stardew::professions(ui, cx);
    let farm = [join(p, "totalMoneyEarned"), join(p, "favoriteThing"), join(g, "isRaining"), join(g, "dailyLuck")];
    if farm.iter().any(|k| cx.get(k).is_some()) {
        panel(ui, "Farm", |ui| {
            grid(ui, cx, "sdv_farm", &[("Total earned", join(p, "totalMoneyEarned")), ("Favorite thing", join(p, "favoriteThing")), ("Raining", join(g, "isRaining")), ("Daily luck", join(g, "dailyLuck"))]);
        });
    }
    let friends: usize = match cx.get(&join(p, "friendshipData/item")) {
        Some(Value::Array(a)) => a.len(),
        Some(Value::Object(_)) => 1,
        _ => 0,
    };
    if friends > 0 {
        panel(ui, "Friendships", |ui| {
            let single = friends == 1 && cx.get(&join(p, "friendshipData/item/0")).is_none();
            let base = move |n: usize| if single { join(p, "friendshipData/item") } else { join(p, &format!("friendshipData/item/{n}")) };
            if super::quick_button(ui, tr("Raise everyone to 8 hearts"), tr("2000 points. Romance candidates stop at 8 hearts until you give them a bouquet; others go to 10.")) {
                for n in 0..friends {
                    let pts = format!("{}/value/Friendship/Points", base(n));
                    if cx.int(&pts).is_some_and(|v| v < 2000) {
                        cx.set(&pts, Value::from(2000));
                    }
                }
            }
            egui::Grid::new("sdv_friends").num_columns(3).striped(true).spacing([14.0, 3.0]).show(ui, |ui| {
                for n in 0..friends {
                    let b = base(n);
                    let pts = format!("{b}/value/Friendship/Points");
                    let Some(who) = cx.text(&format!("{b}/key/string")) else { continue };
                    ui.label(who); // i18n-ok: a name or value from the save, or already translated
                    cx.compact(ui, &pts, 70.0);
                    ui.weak(trf("{0} hearts", &[&format!("{:.1}", cx.num(&pts).unwrap_or(0.0) / 250.0)]));
                    ui.end_row();
                }
            });
            ui.weak(tr("250 points make a heart. 2500 is 10 hearts (3500 for a spouse); a romance candidate above 2000 needs the bouquet event first."));
        });
    }
    if friends == 0 {
        panel(ui, "Friendships", |ui| {
            ui.weak(tr("No villager friendships in this save yet. A new farm lists a villager once you have met them."));
        });
    }
    let slots: usize = match cx.get(&join(p, "items/Item")) {
        Some(Value::Array(a)) => a.len(),
        _ => 0,
    };
    if slots > 0 {
        panel(ui, "Backpack", |ui| {
            egui::Grid::new("sdv_pack").num_columns(4).striped(true).spacing([12.0, 3.0]).show(ui, |ui| {
                for n in 0..slots {
                    let b = join(p, &format!("items/Item/{n}"));
                    let Some(name) = cx.text(&format!("{b}/name")) else { continue };
                    ui.label(name); // i18n-ok: a name or value from the save, or already translated
                    let stack = if cx.get(&format!("{b}/stack")).is_some() { format!("{b}/stack") } else { format!("{b}/Stack") };
                    cx.compact(ui, &stack, 60.0);
                    if cx.get(&format!("{b}/quality")).is_some() {
                        ui.horizontal(|ui| {
                            ui.weak(tr("quality"));
                            cx.compact(ui, &format!("{b}/quality"), 40.0);
                        });
                    } else {
                        ui.label("");
                    }
                    if cx.get(&format!("{b}/upgradeLevel")).is_some() {
                        ui.horizontal(|ui| {
                            ui.weak(tr("tool level"));
                            cx.compact(ui, &format!("{b}/upgradeLevel"), 40.0);
                        });
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
            ui.weak(tr("Quality: 0 normal, 1 silver, 2 gold, 4 iridium. Tool level: 0 basic, 1 copper, 2 steel, 3 gold, 4 iridium. Stacks go up to 999 for most items."));
        });
    }
    if let Ok(list) = super::crafting::stacks(super::Game::Stardew, cx) {
        panel(ui, "Crafting materials in the backpack", |ui| {
            if list.is_empty() {
                ui.weak(tr("No wood, stone, ores, bars or other crafting materials in the backpack."));
            } else {
                egui::Grid::new("sdv_mats").num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for s in &list {
                        ui.label(&s.name);
                        cx.compact(ui, &s.paths[0], 80.0);
                        ui.end_row();
                    }
                });
            }
            ui.add_space(4.0);
            super::crafting::button(super::Game::Stardew, ui, cx);
        });
    }
    super::stardew::recipes(ui, cx);
    super::stardew::collections(ui, cx);
    super::stardew::community_center(ui, cx);
    super::stardew::mail(ui, cx);
}

// ------------------------------------------------------------------ Balatro

pub fn balatro(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(230, 70, 90);
    let g = "/GAME";
    let mut sub = vec![];
    if let Some(a) = cx.int("/GAME/round_resets/ante") {
        sub.push(trf("Ante {0}", &[&a]));
    }
    if let Some(r) = cx.int("/GAME/round") {
        sub.push(trf("Round {0}", &[&r]));
    }
    if let Some(s) = cx.int("/GAME/stake") {
        sub.push(trf("Stake {0}", &[&s]));
    }
    if let Some(b) = cx.text("/GAME/blind_on_deck") {
        sub.push(trf("{0} blind next", &[&b]));
    }
    hero(ui, accent, "Balatro run", &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Money ($)", &join(g, "dollars"), accent);
        cx.tile(ui, "Ante", "/GAME/round_resets/ante", accent);
        cx.tile(ui, "Hands per round", "/GAME/round_resets/hands", accent);
        cx.tile(ui, "Discards per round", "/GAME/round_resets/discards", accent);
    });
    panel(ui, "This round", |ui| {
        grid(ui, cx, "bal_round", &[
            ("Hands left", "/GAME/current_round/hands_left".into()),
            ("Discards left", "/GAME/current_round/discards_left".into()),
            ("Reroll cost", "/GAME/current_round/reroll_cost".into()),
            ("Interest cap", join(g, "interest_cap")),
            ("Joker slots", "/cardAreas/jokers/config/card_limit".into()),
            ("Consumable slots", "/cardAreas/consumeables/config/card_limit".into()),
        ]);
    });
    for (title, area) in [("Jokers", "/cardAreas/jokers/cards"), ("Consumables", "/cardAreas/consumeables/cards")] {
        let cards = keys(cx, area);
        panel(ui, title, |ui| {
            if cards.is_empty() {
                ui.weak(tr("None right now."));
            }
            egui::Grid::new(("bal_cards", title)).num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                for c in &cards {
                    let cp = join(area, c);
                    let card = cx.text(&format!("{cp}/label")).unwrap_or_else(|| c.clone());
                    ui.label(RichText::new(&card).strong());
                    ui.horizontal(|ui| {
                        ui.weak(tr("sells for"));
                        cx.editor_named(ui, &format!("{cp}/sell_cost"), 50.0, &format!("{card}, {}", tr("sells for")));
                    });
                    ui.horizontal(|ui| {
                        if cx.get(&format!("{cp}/edition")).is_some() {
                            ui.weak(tr("edition"));
                            cx.editor_named(ui, &format!("{cp}/edition/type"), 90.0, &format!("{card}, {}", tr("edition")));
                        }
                    });
                    ui.end_row();
                }
            });
        });
    }
    let hands = keys(cx, "/GAME/hands");
    if !hands.is_empty() {
        panel(ui, "Poker hands", |ui| {
            egui::Grid::new("bal_hands").num_columns(4).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                ui.weak(tr("Hand"));
                ui.weak(tr("Level"));
                ui.weak(tr("Chips"));
                ui.weak(tr("Mult"));
                ui.end_row();
                for h in &hands {
                    let hp = join("/GAME/hands", h);
                    ui.label(h.as_str());
                    for f in ["level", "chips", "mult"] {
                        let column = match f {
                            "level" => tr("Level"),
                            "chips" => tr("Chips"),
                            _ => tr("Mult"),
                        };
                        ui.horizontal(|ui| cx.editor_named(ui, &format!("{hp}/{f}"), 60.0, &format!("{h}, {column}")));
                    }
                    ui.end_row();
                }
            });
        });
    }
    let deck = keys(cx, "/cardAreas/deck/cards").len();
    if deck > 0 {
        ui.weak(trf("{0} cards in the deck (edit them in the Tree tab).", &[&deck]));
    }
}

// ------------------------------------------------------------------ Hollow Knight

const HK_CHARMS: [&str; 40] = [
    "Gathering Swarm", "Wayward Compass", "Grubsong", "Stalwart Shell", "Baldur Shell", "Fury of the Fallen", "Quick Focus", "Lifeblood Heart",
    "Lifeblood Core", "Defender's Crest", "Flukenest", "Thorns of Agony", "Mark of Pride", "Steady Body", "Heavy Blow", "Sharp Shadow",
    "Spore Shroom", "Longnail", "Shaman Stone", "Soul Catcher", "Soul Eater", "Glowing Womb", "Fragile Heart", "Fragile Greed",
    "Fragile Strength", "Nailmaster's Glory", "Joni's Blessing", "Shape of Unn", "Hiveblood", "Dream Wielder", "Dashmaster", "Quick Slash",
    "Spell Twister", "Deep Focus", "Grubberfly's Elegy", "Kingsoul", "Sprintmaster", "Dreamshield", "Weaversong", "Grimmchild",
];

pub fn hollow_knight(ui: &mut Ui, cx: &mut GameCtx) {
    let p = "/playerData";
    let accent = Color32::from_rgb(150, 170, 200);
    let mut sub = vec![];
    if let Some(c) = cx.num(&join(p, "completionPercentage")) {
        sub.push(trf("{0}% complete", &[&c]));
    }
    if let Some(t) = cx.num(&join(p, "playTime")) {
        sub.push(trf("{0} hours", &[&format!("{:.1}", t / 3600.0)]));
    }
    if cx.int(&join(p, "permadeathMode")).is_some_and(|m| m > 0) {
        sub.push(tr("Steel Soul").into());
    }
    hero(ui, accent, "The Knight", &sub.join("  \u{00B7}  "), |ui| {
        for (cap, k) in [("Geo", "geo"), ("Masks", "maxHealthBase"), ("Charm notches", "charmSlots"), ("Pale Ore", "ore"), ("Simple Keys", "simpleKeys"), ("Rancid Eggs", "rancidEggs"), ("Essence", "dreamOrbs")] {
            cx.tile(ui, cap, &join(p, k), accent);
        }
    });
    if cx.get(&join(p, "ore")).is_some() && super::materials_button(ui, "6 Pale Ore", "The game has 6 Pale Ore for nail upgrades; this gives all 6. More than you have already is left alone.") {
        if cx.int(&join(p, "ore")).unwrap_or(0) < 6 {
            cx.set(&join(p, "ore"), serde_json::Value::from(6));
        }
    }
    panel(ui, "Nail & soul", |ui| {
        grid(ui, cx, "hk_nail", &[("Nail upgrades", join(p, "nailSmithUpgrades")), ("Nail damage", join(p, "nailDamage")), ("Max soul", join(p, "maxMP")), ("Soul vessels", join(p, "MPReserveMax")), ("Health", join(p, "health")), ("Max health", join(p, "maxHealth"))]);
    });
    panel(ui, "Abilities", |ui| {
        ui.horizontal_wrapped(|ui| {
            for (label, k) in [
                ("Mothwing Cloak", "hasDash"),
                ("Mantis Claw", "hasWalljump"),
                ("Crystal Heart", "hasSuperDash"),
                ("Monarch Wings", "hasDoubleJump"),
                ("Shade Cloak", "hasShadowDash"),
                ("Isma's Tear", "hasAcidArmour"),
                ("Dream Nail", "hasDreamNail"),
                ("Lumafly Lantern", "hasLantern"),
                ("King's Brand", "hasKingsBrand"),
                ("City Crest", "hasCityKey"),
                ("Tram Pass", "hasTramPass"),
                ("Love Key", "hasLoveKey"),
            ] {
                cx.chip(ui, label, &join(p, k), accent);
            }
        });
    });
    panel(ui, "Charms", |ui| {
        ui.weak(tr("Charms you own."));
        ui.horizontal_wrapped(|ui| {
            for (i, name) in HK_CHARMS.iter().enumerate() {
                cx.chip(ui, name, &join(p, &format!("gotCharm_{}", i + 1)), Color32::from_rgb(110, 130, 200));
            }
        });
    });
    let rows: Vec<(&str, String)> = [
        ("Vengeful Spirit / Shade Soul (0 to 2)", "fireballLevel"),
        ("Desolate Dive / Descending Dark (0 to 2)", "quakeLevel"),
        ("Howling Wraiths / Abyss Shriek (0 to 2)", "screamLevel"),
        ("Mode (0 normal, 1 Steel Soul, 2 Steel Soul dead)", "permadeathMode"),
        ("Kingsoul / Void Heart state (0 to 4)", "royalCharmState"),
        ("Grimmchild level", "grimmChildLevel"),
        ("Grubs rescued", "grubsCollected"),
    ]
    .into_iter()
    .map(|(l, k)| (l, join(p, k)))
    .filter(|(_, pp)| cx.get(pp).is_some())
    .collect();
    if !rows.is_empty() {
        panel(ui, "Spells, mode and charm state", |ui| {
            grid(ui, cx, "hk_spells", &rows);
            ui.weak(tr("Spell levels: 0 not learned, 1 the first form, 2 the upgraded one. Set Mode back to 0 to open a dead Steel Soul save as a normal one."));
        });
    }
    panel(ui, "Moves, dream nail and travel", |ui| {
        ui.horizontal_wrapped(|ui| {
            for (label, k) in [
                ("Spells", "hasSpell"),
                ("Nail arts", "hasNailArt"),
                ("Cyclone Slash", "hasCyclone"),
                ("Dash Slash", "hasDashSlash"),
                ("Great Slash", "hasUpwardSlash"),
                ("All nail arts", "hasAllNailArts"),
                ("Awoken Dream Nail", "dreamNailUpgraded"),
                ("Dream Gate", "hasDreamGate"),
                ("Map", "hasMap"),
                ("Quill", "hasQuill"),
                ("Stag: Crossroads", "openedCrossroads"),
                ("Stag: Greenpath", "openedGreenpath"),
                ("Stag: Queen's Station", "openedFungalWastes"),
                ("Stag: City of Tears", "openedRuins1"),
                ("Stag: Kingdom's Edge", "openedRuins2"),
                ("Stag: Royal Gardens", "openedRoyalGardens"),
                ("Stag: Resting Grounds", "openedRestingGrounds"),
                ("Stag: Deepnest", "openedDeepnest"),
                ("Stag: Stag Nest", "openedStagNest"),
                ("Stag: Hidden Station", "openedHiddenStation"),
            ] {
                cx.chip(ui, label, &join(p, k), accent);
            }
        });
        ui.weak(tr("Only the entries this save has are shown. Opening a stag station only unlocks the ride; the station itself still has to be found."));
    });
    panel(ui, "Relics", |ui| {
        grid(ui, cx, "hk_relics", &[("Wanderer's Journals", join(p, "trinket1")), ("Hallownest Seals", join(p, "trinket2")), ("King's Idols", join(p, "trinket3")), ("Arcane Eggs", join(p, "trinket4"))]);
    });
}

/// Balatro's `meta.jkr`: which jokers, vouchers, decks, tags and the rest are unlocked, discovered
/// and have had their "new" badge seen. Only the entries the file already holds are listed.
pub fn balatro_meta(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(230, 70, 90);
    let kinds = [("Unlocked", "/unlocked"), ("Discovered", "/discovered"), ("Badge seen", "/alerted")];
    let count = |cx: &GameCtx, p: &str| -> (usize, usize) {
        cx.get(p).and_then(Value::as_object).map_or((0, 0), |m| (m.values().filter(|v| v.as_bool() == Some(true)).count(), m.len()))
    };
    hero(ui, accent, "Balatro collection", "", |ui| {
        for (name, p) in &kinds[..2] {
            let (on, all) = count(cx, p);
            fact(ui, tr_any(name), &trf("{0} of {1}", &[&on, &all]), accent);
        }
    });
    panel(ui, "Collection", |ui| {
        let names: Vec<String> = kinds.iter().map(|(n, _)| n.to_string()).collect();
        let t = tabs(ui, "bal_meta_tab", &names);
        let base = kinds[t].1;
        let Some(Value::Object(m)) = cx.get(base).cloned() else { return };
        let (on, all) = count(cx, base);
        ui.horizontal_wrapped(|ui| {
            ui.label(trf("{0} of {1}", &[&on, &all]));
            if super::quick_button(ui, tr("Unlock and discover everything"), tr("Ticks every entry the file lists as unlocked, discovered and seen. The game's Steam achievements are earned in play and are not awarded by this.")) {
                for (_, p) in &kinds {
                    if let Some(Value::Object(all)) = cx.get(p).cloned() {
                        for k in all.keys() {
                            cx.set(&format!("{p}/{}", pointer_escape(k)), Value::Bool(true));
                        }
                    }
                }
            }
        });
        egui::ScrollArea::vertical().show_list(ui, ("bal_meta", t), 320.0, |ui| {
            for (k, v) in &m {
                let p = format!("{base}/{}", pointer_escape(k));
                let mut b = v.as_bool().unwrap_or(false);
                let name = balatro_name(k);
                let text = if cx.modified(&p) { RichText::new(&name).color(crate::theme::fg(ui, crate::theme::MODIFIED)) } else { RichText::new(&name) };
                ui.horizontal(|ui| {
                    if widgets::checkbox(ui, &mut b, text).changed() {
                        cx.set(&p, Value::Bool(b));
                    }
                    // The id stays beside it: the note below explains the prefixes.
                    ui.weak(k); // i18n-ok: the game's own id
                });
            }
        });
        ui.weak(match t {
            0 => tr("A ticked entry is unlocked, so it can show up in runs and in the shop."),
            1 => tr("A ticked entry is discovered, so it shows in the collection instead of as a question mark."),
            _ => tr("A ticked entry has had its \"new\" badge seen, so the badge is gone."),
        });
        ui.weak(tr("Entries are the game's own ids (j_ jokers, v_ vouchers, b_ decks, c_ consumables, tag_ tags). Only entries already in the file are listed; the game adds the rest when it saves."));
    });
}

/// A readable name for one of Balatro's ids: "j_greedy_joker" reads "Greedy Joker".
fn balatro_name(id: &str) -> String {
    let rest = ["tag_", "stake_", "j_", "v_", "b_", "c_", "e_", "m_", "p_", "bl_"].iter().find_map(|p| id.strip_prefix(p)).unwrap_or(id);
    rest.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// ------------------------------------------------------------------ Slay the Spire

pub fn slay_the_spire(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 90, 60);
    let who = cx.text("/name").map(|n| words(&n.to_lowercase())).unwrap_or_else(|| "Run".into());
    let mut sub = vec![];
    if let Some(a) = cx.int("/act_num") {
        sub.push(trf("Act {0}", &[&a]));
    }
    if let Some(f) = cx.int("/floor_num") {
        sub.push(trf("Floor {0}", &[&f]));
    }
    if let Some(a) = cx.int("/ascension_level").filter(|&a| a > 0) {
        sub.push(trf("Ascension {0}", &[&a]));
    }
    hero(ui, accent, &who, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Gold", "/gold", accent);
        cx.tile(ui, "HP", "/current_health", accent);
        cx.tile(ui, "Max HP", "/max_health", accent);
        cx.tile(ui, "Potion slots", "/potion_slots", accent);
    });
    if let (Some(h), Some(m)) = (cx.num("/current_health"), cx.num("/max_health")) {
        meter(ui, "HP", h, m, Color32::from_rgb(200, 60, 60));
        ui.add_space(8.0);
    }
    let lists: [(&str, &str); 3] = [("Deck", "/cards"), ("Relics", "/relics"), ("Potions", "/potions")];
    let mut change: Option<(String, Value)> = None;
    columns(ui, 280.0, lists.len(), |ui, i| {
        let (title, p) = lists[i];
        let Some(Value::Array(items)) = cx.get(p).cloned() else { return };
        panel(ui, &trf("{0} ({1})", &[&crate::i18n::tr_any(title), &items.len()]), |ui| {
            // The name column keeps its width: a grid otherwise sizes it from the narrowest first frame.
            egui::Grid::new(("sts", title)).num_columns(3).striped(true).spacing([8.0, 3.0]).min_col_width(150.0).show(ui, |ui| {
                if items.first().is_some_and(Value::is_object) {
                    ui.weak(tr("Card"));
                    ui.weak(tr("Upgrades")).on_hover_text(tr("How many times the card was upgraded (0 = not upgraded; most cards take 1)"));
                    ui.label("");
                    ui.end_row();
                }
                for (n, it) in items.iter().enumerate() {
                    let ip = format!("{p}/{n}");
                    if it.is_object() {
                        cx.editor_named(ui, &format!("{ip}/id"), 150.0, &tr("Card"));
                        ui.horizontal(|ui| {
                            ui.weak("+").on_hover_text(tr("Upgrade count"));
                            cx.editor_named(ui, &format!("{ip}/upgrades"), 34.0, &tr("Upgrades"));
                        });
                    } else {
                        cx.editor_named(ui, &ip, 150.0, &tr("Card"));
                        ui.label("");
                    }
                    if crate::widgets::small_button(ui, "\u{00D7}").on_hover_text(tr("Remove")).clicked() {
                        let mut left = items.clone();
                        left.remove(n);
                        change = Some((p.to_string(), Value::Array(left)));
                        if p == "/relics" {
                            if let Some(Value::Array(mut counters)) = cx.get("/relic_counters").cloned() {
                                if n < counters.len() {
                                    counters.remove(n);
                                    cx.set("/relic_counters", Value::Array(counters));
                                }
                            }
                        }
                    }
                    ui.end_row();
                }
            });
            let id = egui::Id::new(("sts_add", title));
            let mut name = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
            // Ids already in this save, so a card, relic or potion that is there can be picked
            // instead of typed (the game's own spelling matters).
            let mut known: Vec<String> = items.iter().filter_map(|it| it.as_str().or_else(|| it.get("id").and_then(|v| v.as_str()))).map(str::to_string).collect();
            known.sort();
            known.dedup();
            ui.horizontal(|ui| {
                widgets::id_picker(ui, title, &mut name, &known, "internal id, e.g. Strike_R", 150.0);
                if ui.button(tr("Add")).clicked() && !name.trim().is_empty() {
                    let mut more = items.clone();
                    more.push(match i {
                        0 => serde_json::json!({"id": name.trim(), "upgrades": 0, "misc": 0}),
                        _ => Value::String(name.trim().to_string()),
                    });
                    change = Some((p.to_string(), Value::Array(more)));
                    if p == "/relics" {
                        if let Some(Value::Array(mut counters)) = cx.get("/relic_counters").cloned() {
                            counters.push(Value::from(-1));
                            cx.set("/relic_counters", Value::Array(counters));
                        }
                    }
                    name.clear();
                }
            });
            ui.data_mut(|d| d.insert_temp(id, name));
        });
    });
    if let Some((p, v)) = change {
        cx.set(&p, v);
    }
    let flags: Vec<&str> = ["has_emerald_key", "has_ruby_key", "has_sapphire_key", "is_ascension_mode", "is_final_act_on"].into_iter().filter(|k| cx.get(&format!("/{k}")).is_some()).collect();
    if !flags.is_empty() || cx.get("/ascension_level").is_some() {
        panel(ui, "Run settings", |ui| {
            super::row_grid(ui, "sts_run", [14.0, 4.0], 80.0).show(ui, |ui| {
                for (label, k) in [("Ascension level", "ascension_level"), ("Floor", "floor_num"), ("Act", "act_num"), ("Shop card removal cost", "purgeCost")] {
                    if cx.get(&format!("/{k}")).is_some() {
                        cx.grid_row(ui, label, &format!("/{k}"), 80.0);
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for k in &flags {
                    cx.chip(ui, &words(k.trim_start_matches("has_")), &format!("/{k}"), accent);
                }
            });
            ui.weak(tr("The three keys unlock the Heart; Final act lets the run go on to Act 4. Ids must be the game's own (a wrong one can stop the run loading); removing a relic also drops its counter."));
        });
    }
}

// ------------------------------------------------------------------ RPG Maker MV / MZ

/// Names of the eight parameters `_paramPlus` adds to (the engine's order).
const RM_PARAMS: [&str; 8] = ["Max HP", "Max MP", "Attack", "Defense", "M. Attack", "M. Defense", "Agility", "Luck"];

/// RPG Maker MV / MZ: the party members' level, EXP, HP/MP, stat bonuses and skills.
/// Item, class and skill names live in the game's own data files, not the save.
pub fn rpg_maker(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(120, 140, 220);
    let party: Vec<i64> = match cx.get("/party/_actors/@a") {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_i64).collect(),
        _ => vec![],
    };
    let mut sub = vec![trf("{0} in the party", &[&party.len()])];
    if let Some(s) = cx.int("/party/_steps") {
        sub.push(trf("{0} steps", &[&fmt_num(s as f64)]));
    }
    if let Some(f) = cx.num("/system/_framesOnSave") {
        sub.push(trf("{0} hours played", &[&format!("{:.1}", f / 60.0 / 3600.0)]));
    }
    let leader = party.first().and_then(|id| cx.text(&format!("/actors/_data/@a/{id}/_name"))).unwrap_or_else(|| "The party".into());
    hero(ui, accent, &leader, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Gold", "/party/_gold", accent);
        for &id in &party {
            let a = format!("/actors/_data/@a/{id}");
            let name = cx.text(&format!("{a}/_name")).unwrap_or_else(|| trf("Actor {0}", &[&id]));
            cx.tile(ui, &trf("{0}: level", &[&name]), &format!("{a}/_level"), accent);
        }
    });
    // Everyone the game has made, party members first.
    let mut ids = party.clone();
    if let Some(Value::Array(all)) = cx.get("/actors/_data/@a") {
        ids.extend((0..all.len() as i64).filter(|i| all[*i as usize].is_object() && !party.contains(i)));
    }
    let names: Vec<String> = ids
        .iter()
        .map(|id| {
            let n = cx.text(&format!("/actors/_data/@a/{id}/_name")).filter(|n| !n.is_empty()).unwrap_or_else(|| trf("Actor {0}", &[&id]));
            if party.contains(id) {
                n
            } else {
                trf("{0} (not in party)", &[&n])
            }
        })
        .collect();
    if names.is_empty() {
        return;
    }
    panel(ui, "Characters", |ui| {
        let t = tabs(ui, "rm_actor", &names);
        let a = format!("/actors/_data/@a/{}", ids[t]);
        let class = cx.int(&format!("{a}/_classId")).unwrap_or(0);
        let exp = format!("{a}/_exp/{class}");
        columns(ui, 320.0, 2, |ui, col| {
            if col == 0 {
                ui.label(RichText::new(tr("Level and experience")).strong());
                grid(ui, cx, "rm_lv", &[("Name", format!("{a}/_name")), ("Nickname", format!("{a}/_nickname")), ("Level", format!("{a}/_level")), ("EXP", exp.clone())]);
                ui.weak(trf("Class {0}. The game works the level out from EXP the next time EXP changes, so raise both: the EXP a level needs depends on the class's curve in the game's data.", &[&class]));
                ui.add_space(6.0);
                grid(ui, cx, "rm_hp", &[("HP", format!("{a}/_hp")), ("MP", format!("{a}/_mp")), ("TP", format!("{a}/_tp"))]);
            } else {
                ui.label(RichText::new(tr("Stat bonuses")).strong());
                ui.weak(tr("Added on top of the class's stats (what seeds and level-ups give)."));
                let rows: Vec<(&str, String)> = RM_PARAMS.iter().enumerate().map(|(i, n)| (*n, format!("{a}/_paramPlus/@a/{i}"))).collect();
                grid(ui, cx, "rm_params", &rows);
                if let Some(Value::Array(s)) = cx.get(&format!("{a}/_skills/@a")) {
                    let s: Vec<String> = s.iter().filter_map(Value::as_i64).map(|i| format!("#{i}")).collect();
                    ui.add_space(6.0);
                    ui.label(RichText::new(trf("Skills learned: {0}", &[&s.len()])).strong());
                    ui.weak(if s.is_empty() { tr("None.").to_string() } else { s.join(", ") });
                    ui.weak(tr("Skill names are in the game's data files; the numbers are their ids."));
                }
            }
        });
    });
    // What the party carries: id -> count, one list for items, weapons and armor. Names are in the game's data files.
    let mut change: Option<(String, Value)> = None;
    for (title, key) in [("Items", "_items"), ("Weapons", "_weapons"), ("Armor", "_armors")] {
        let base = format!("/party/{key}");
        let Some(Value::Object(held)) = cx.get(&base).cloned() else { continue };
        panel(ui, &trf("{0} carried ({1})", &[&crate::i18n::tr_any(title), &held.len()]), |ui| {
            let mut ids: Vec<&String> = held.keys().collect();
            ids.sort_by_key(|k| k.parse::<i64>().unwrap_or(i64::MAX));
            egui::Grid::new(("rm_inv", key)).num_columns(3).striped(true).spacing([10.0, 3.0]).show(ui, |ui| {
                for id in ids {
                    ui.label(format!("#{id}"));
                    cx.editor_named(ui, &format!("{base}/{id}"), 70.0, &format!("#{id}"));
                    if crate::widgets::small_button(ui, "\u{00D7}").on_hover_text(tr("Remove from the party")).clicked() {
                        let mut left = held.clone();
                        left.remove(id);
                        change = Some((base.clone(), Value::Object(left)));
                    }
                    ui.end_row();
                }
            });
            let sid = egui::Id::new(("rm_add", key));
            let (mut id, mut n) = ui.data(|d| d.get_temp::<(String, String)>(sid)).unwrap_or_else(|| (String::new(), "1".into()));
            ui.horizontal(|ui| {
                ui.label(tr("Add id"));
                ui.add(egui::TextEdit::singleline(&mut id).desired_width(60.0));
                ui.label(tr("count"));
                ui.add(egui::TextEdit::singleline(&mut n).desired_width(40.0));
                if ui.button(tr("Add")).clicked() {
                    if let (Ok(i), Ok(c)) = (id.trim().parse::<u32>(), n.trim().parse::<u32>()) {
                        if i > 0 && (1..=9999).contains(&c) {
                            let mut more = held.clone();
                            more.insert(i.to_string(), Value::from(c));
                            change = Some((base.clone(), Value::Object(more)));
                            id.clear();
                        }
                    }
                }
            });
            ui.data_mut(|d| d.insert_temp(sid, (id, n)));
            ui.weak(tr("The number is the entry's id in the game's database (the order of the list in the editor, starting at 1). Most games cap a stack at 99."));
        });
    }
    if let Some((p, v)) = change {
        cx.set(&p, v);
    }
}

/// Where an RE Engine save keeps its save slots: the first array of objects with `_Data`
/// directly under a top-level object (Onimusha: Way of the Sword).
pub fn ree_slots(root: &Value) -> Option<String> {
    root.as_object()?.iter().find_map(|(top, v)| {
        v.as_object()?.iter().find_map(|(k, a)| {
            let a = a.as_array()?;
            a.iter().any(|s| s.pointer("/_Data/_ResourceData").is_some()).then(|| format!("/{}/{}", pointer_escape(top), pointer_escape(k)))
        })
    })
}

/// Reads an "id<TAB>name" table (lines starting with '#' are comments).
fn id_names(src: &'static str) -> std::collections::HashMap<i64, &'static str> {
    src.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let (id, name) = l.split_once('\t')?;
            Some((id.parse().ok()?, name))
        })
        .collect()
}

/// English item name for an Onimusha ItemID (from the game's own item text).
fn onimusha_item(id: i64) -> Option<&'static str> {
    static T: std::sync::OnceLock<std::collections::HashMap<i64, &'static str>> = std::sync::OnceLock::new();
    T.get_or_init(|| id_names(include_str!("../fmt/data/onimusha_items.tsv"))).get(&id).copied()
}

/// The game's own charms (the ones from paid editions and pre-orders are not in the text).
const ONIMUSHA_CHARM_IDS: [i64; 16] = [8878, 10733, 11331, 13748, 22226, 367406080, 618666944, 691663040, 1280708096, 2021962368, 2239449216, 2508626048, 3208190080, 3308013888, 4193530424, 4212833584];

/// English charm name for an Onimusha charm ID; the game's text uses the unsigned form.
fn onimusha_charm(id: i64) -> Option<&'static str> {
    static T: std::sync::OnceLock<std::collections::HashMap<i64, &'static str>> = std::sync::OnceLock::new();
    T.get_or_init(|| id_names(include_str!("../fmt/data/onimusha_charms.tsv"))).get(&i64::from(id as u32)).copied()
}

/// "Add material": gives this slot an upgrade material it doesn't have yet, in the next
/// unused item entry, the way the game adds a newly found item.
fn onimusha_add_material(ui: &mut Ui, cx: &mut GameCtx, items: &str, slot: usize) {
    use super::crafting::{onimusha_free, onimusha_new_entry, ONIMUSHA, ONIMUSHA_CAP};
    let owned: std::collections::HashSet<i64> =
        cx.get(items).and_then(Value::as_array).map(|a| a.iter().filter_map(|e| e.get("ItemID")?.as_i64()).collect()).unwrap_or_default();
    let missing: Vec<(i64, &str)> = ONIMUSHA.iter().copied().filter(|(id, _)| !owned.contains(id)).collect();
    if missing.is_empty() {
        return;
    }
    let (free, next) = onimusha_free(cx, items);
    let id = ui.make_persistent_id(("oni_add", slot));
    let (mut pick, mut count) = ui.data(|d| d.get_temp::<(i64, i64)>(id)).unwrap_or((missing[0].0, ONIMUSHA_CAP));
    if !missing.iter().any(|(m, _)| *m == pick) {
        pick = missing[0].0;
    }
    let mut add = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Add material:"));
        let current = missing.iter().find(|(m, _)| *m == pick).map_or("", |(_, n)| n);
        egui::ComboBox::from_id_salt(("oni_add_pick", slot)).selected_text(current).show_ui(ui, |ui| {
            for (m, n) in &missing {
                ui.selectable_value(&mut pick, *m, *n);
            }
        });
        ui.add(egui::DragValue::new(&mut count).range(1..=ONIMUSHA_CAP));
        add = ui
            .add_enabled(!free.is_empty(), egui::Button::new(tr("Add")))
            .on_hover_text(tr("Adds it on hand, in the next unused entry of the item list, as if just picked up."))
            .on_disabled_hover_text(tr("The item list has no unused entries left."))
            .clicked();
    });
    ui.data_mut(|d| d.insert_temp(id, (pick, count)));
    if let (true, Some(&k)) = (add, free.first()) {
        for (p, v) in onimusha_new_entry(items, k, pick, next, count.clamp(1, ONIMUSHA_CAP)) {
            cx.set(&p, v);
        }
    }
}

/// Base-game looks Change Appearance can offer, by menu section (the game's own item ids; the
/// editions' bonus looks are left out).
const ONIMUSHA_LOOKS: [(&str, &[i64]); 3] = [
    ("Sword appearances", &[32699, 8874, 27768, 17135, 22003, 16965, 16820]),
    ("Outfits", &[413, 5932, 14381, 18152, 14134, 24143, 28924, 32509]),
    ("Haori coats", &[28716, 8133, 30419, 28160, 31281, 30505, 16477, 9549, 18329, 13169, 13810, 26655, 24318]),
];

/// A value kept as 0 to 1, shown and typed as a percentage.
fn percent_box(ui: &mut Ui, cx: &mut GameCtx, p: &str, name: &str) {
    let Some(v) = cx.num(p) else { return };
    let editable = cx.can_edit(p);
    let mut pct = v * 100.0;
    let modified = cx.modified(p);
    if modified {
        super::note_edited(ui);
    }
    let color = if modified { crate::theme::fg(ui, crate::theme::MODIFIED) } else { ui.visuals().text_color() };
    ui.horizontal(|ui| {
        ui.scope(|ui| {
            ui.visuals_mut().override_text_color = Some(color);
            let drag = egui::DragValue::new(&mut pct).range(0.0..=100.0).clamp_existing_to_range(false).max_decimals(1).suffix("%");
            let r = ui.add_enabled(editable, drag);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, editable, name));
            if r.changed() && percent_changed(v, pct) {
                cx.set(p, Value::from(pct.clamp(0.0, 100.0) / 100.0));
            }
        });
        let opts = crate::widgets::EditOpts { tree: cx.tree, baseline: Some(cx.baseline), name: None, spoken: Some(name), kind: None, show_in_tree: false, reset_button: true };
        if let Some(orig) = cx.get(p).cloned().and_then(|cur| crate::widgets::reset_button(ui, p, &cur, editable, &opts)) {
            cx.set(p, orig);
        }
    });
}

/// Whether `pct` differs from what a percent box shows for `v`. Leaving a focused box hands
/// the shown, rounded number back, which must not count as an edit.
fn percent_changed(v: f64, pct: f64) -> bool {
    (pct * 10.0 - (v * 1000.0).round()).abs() > 1e-6
}

/// The "Appearances" panel: which looks the game offers, and buttons to unlock the rest.
fn onimusha_appearances(ui: &mut Ui, cx: &mut GameCtx) {
    use super::crafting::{onimusha_appearance_list, onimusha_unlock};
    let Some(list) = onimusha_appearance_list(cx) else { return };
    let owned: std::collections::HashSet<i64> = cx.get(&list).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
    let all: Vec<i64> = ONIMUSHA_LOOKS.iter().flat_map(|(_, ids)| ids.iter().copied()).collect();
    let mut want: Vec<i64> = vec![];
    panel(ui, "Appearances", |ui| {
        for (title, ids) in ONIMUSHA_LOOKS {
            ui.strong(tr(title));
            egui::Grid::new(("oni_look", title)).num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                for &id in ids {
                    let name = onimusha_item(id).map_or_else(|| trf("Item {0}", &[&id]), str::to_string);
                    ui.label(name); // i18n-ok: a name or value from the save, or already translated
                    if owned.contains(&id) {
                        ui.label(tr("Unlocked"));
                    } else {
                        ui.weak(tr("Locked"));
                        if ui.button(tr("Unlock")).clicked() {
                            want.push(id);
                        }
                    }
                    ui.end_row();
                }
            });
            ui.add_space(4.0);
        }
        let missing = all.iter().filter(|id| !owned.contains(id)).count();
        if ui.add_enabled(missing > 0, egui::Button::new(tr("Unlock all appearances"))).clicked() {
            want = all.clone();
        }
        ui.weak(tr("These looks are shared by every save slot. Looks that come with a paid edition or a pre-order are not listed and are left as they are."));
    });
    for (p, v) in onimusha_unlock(cx, &list, &want) {
        cx.set(&p, v);
    }
}

pub fn onimusha(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(190, 50, 60);
    let Some(base) = ree_slots(cx.root) else { return };
    let count = cx.get(&base).and_then(Value::as_array).map_or(0, Vec::len);
    // Slots in use have played time; the game writes "chapter\tplace" and
    // "date\tplay time\tdifficulty\tobjective" for its load screen.
    let used: Vec<usize> = (0..count).filter(|i| cx.int(&format!("{base}/{i}/_Data/_ResourceData/PlayTime")).unwrap_or(0) > 0).collect();
    if used.is_empty() {
        hero(ui, accent, "Onimusha: Way of the Sword", "No saved games in this file yet", |_| {});
        return;
    }
    let label = |cx: &GameCtx, i: usize| {
        let sub = cx.text(&format!("{base}/{i}/Subtitle")).unwrap_or_default();
        let place = sub.split('\t').nth(1).filter(|s| !s.is_empty());
        match place {
            Some(p) => trf("Slot {0} \u{2014} {1}", &[&(i + 1), &p]),
            None if i + 1 == count => tr("Autosave").to_string(),
            None => trf("Slot {0}", &[&(i + 1)]),
        }
    };
    let names: Vec<String> = used.iter().map(|&i| label(cx, i)).collect();
    let t = tabs(ui, "oni_slot", &names);
    let i = used[t];
    let s = format!("{base}/{i}");
    let d = format!("{s}/_Data");
    let detail = cx.text(&format!("{s}/Detail")).unwrap_or_default();
    let parts: Vec<&str> = detail.split('\t').collect();
    let mut sub = vec![];
    if let Some(p) = cx.text(&format!("{s}/Subtitle")).and_then(|t| t.split('\t').nth(1).map(str::to_string)).filter(|p| !p.is_empty()) {
        sub.push(p);
    }
    if let Some(time) = parts.get(1) {
        sub.push(trf("{0} played", &[&time.trim_start_matches('0').trim_start_matches(':')]));
    }
    if let Some(diff) = parts.get(2).filter(|x| !x.is_empty()) {
        sub.push(trf("{0} difficulty", &[&diff]));
    }
    if let Some(when) = parts.first().filter(|x| !x.is_empty()) {
        sub.push(trf("saved {0}", &[&when]));
    }
    hero(ui, accent, "Onimusha: Way of the Sword", &sub.join("  \u{00B7}  "), |ui| {
        // Red souls are kept multiplied by a key; the parser shows them as a plain number.
        let souls = format!("{d}/_ResourceData/SoulAmount");
        if cx.get(&souls).is_some_and(Value::is_number) {
            cx.tile(ui, "Red souls", &souls, accent);
        }
        cx.tile(ui, "Health", &format!("{d}/_PlayerStatus/Health"), accent);
        cx.tile(ui, "Oni energy", &format!("{d}/_PlayerStatus/OniEnergy"), accent);
    });
    if let Some(goal) = parts.get(3).filter(|x| !x.is_empty()) {
        ui.label(RichText::new(trf("Objective: {0}", &[&goal])).weak());
    }
    // Items: 500 entries, unused ones hold item 46. EquipNum is what's on hand, BoxNum what's
    // in storage (matched against the game's item screen).
    let items = format!("{d}/_Items");
    let used: Vec<(usize, i64)> = cx
        .get(&items)
        .and_then(Value::as_array)
        .map(|a| a.iter().enumerate().filter_map(|(k, e)| e.get("ItemID")?.as_i64().filter(|&id| id != 46).map(|id| (k, id))).collect())
        .unwrap_or_default();
    if !used.is_empty() {
        panel(ui, "Items", |ui| {
            egui::Grid::new("oni_items").num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Item"));
                ui.strong(tr("On hand"));
                ui.strong(tr("In storage"));
                ui.end_row();
                for (k, id) in &used {
                    let p = format!("{items}/{k}");
                    let name = onimusha_item(*id).map_or_else(|| trf("Item {0}", &[&id]), str::to_string);
                    ui.label(name); // i18n-ok: a name or value from the save, or already translated
                    cx.cell(ui, &format!("{p}/EquipNum"), 70.0);
                    cx.cell(ui, &format!("{p}/BoxNum"), 70.0);
                    ui.end_row();
                }
            });
            ui.weak(tr("The game shows these counts as On Hand and In Storage. Key items (weapons, the bow) have no count."));
            ui.add_space(4.0);
            onimusha_add_material(ui, cx, &items, i);
            super::crafting::onimusha_button(ui, cx, i);
        });
    }
    // Charms: unused entries hold the "no charm" ID 325704896. Level 0 is the
    // first level, and EquipSlot is -1 when the charm isn't worn. Every charm of the game is
    // listed; the ones this slot doesn't have yet can be added.
    let charms = format!("{d}/#de498466");
    let owned: Vec<(usize, i64)> = cx
        .get(&charms)
        .and_then(Value::as_array)
        .map(|a| a.iter().enumerate().filter_map(|(k, e)| e.get("#37ba528f")?.as_i64().filter(|&id| id != 325704896 && id != 0).map(|id| (k, id))).collect())
        .unwrap_or_default();
    if cx.get(&charms).is_some_and(Value::is_array) {
        let mut missing: Vec<i64> = ONIMUSHA_CHARM_IDS.iter().copied().filter(|c| !owned.iter().any(|(_, id)| i64::from(*id as u32) == *c)).collect();
        missing.sort_by_key(|c| onimusha_charm(*c).unwrap_or(""));
        let (free, next) = super::crafting::onimusha_charm_free(cx, &charms);
        let mut add: Vec<i64> = vec![];
        panel(ui, "Charms", |ui| {
            egui::Grid::new("oni_charms").num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Charm"));
                ui.strong(tr("Level"));
                ui.strong(tr("Worn"));
                ui.end_row();
                for (k, id) in &owned {
                    let p = format!("{charms}/{k}");
                    ui.label(onimusha_charm(*id).map_or_else(|| trf("Charm {0}", &[&id]), str::to_string));
                    cx.cell(ui, &format!("{p}/Level"), 50.0);
                    ui.label(if cx.int(&format!("{p}/EquipSlot")).is_some_and(|n| n >= 0) { "Yes" } else { "No" });
                    ui.end_row();
                }
                for c in &missing {
                    ui.weak(onimusha_charm(*c).unwrap_or("")); // i18n-ok: a name or value from the save, or already translated
                    ui.weak(tr("Not owned"));
                    if ui.add_enabled(free.len() > add.len(), egui::Button::new(tr("Add"))).on_hover_text(tr("Adds the charm at its top level, as if just found.")).clicked() {
                        add.push(*c);
                    }
                    ui.end_row();
                }
            });
            if !missing.is_empty() && ui.add_enabled(free.len() >= missing.len(), egui::Button::new(tr("Add all missing charms"))).clicked() {
                add = missing.clone();
            }
            ui.weak(tr("Level 0 is the charm's first level; each charm has three."));
            ui.weak(tr("Charms that come with a paid edition or a pre-order are not offered here."));
        });
        for (n, c) in add.iter().enumerate() {
            if let Some(&k) = free.get(n) {
                for (p, v) in super::crafting::onimusha_new_charm(&charms, k, *c, next + n as i64) {
                    cx.set(&p, v);
                }
            }
        }
    }
    // Equipment that has gained experience (the rest of the 32 entries are unused).
    let eq = format!("{d}/_Equipments");
    let rows: Vec<usize> = cx
        .get(&eq)
        .and_then(Value::as_array)
        .map(|a| a.iter().enumerate().filter(|(_, e)| e.as_object().is_some_and(|o| o.values().any(|v| v.as_i64().is_some_and(|n| n != 0)))).map(|(k, _)| k).collect())
        .unwrap_or_default();
    panel(ui, "Equipment", |ui| {
        if rows.is_empty() {
            ui.weak(tr("No equipment with experience yet."));
            return;
        }
        egui::Grid::new("oni_eq").num_columns(4).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
            ui.strong(tr("Equipment"));
            ui.strong(tr("Experience"));
            ui.strong(tr("Total experience"));
            ui.end_row();
            for k in &rows {
                let p = format!("{eq}/{k}");
                ui.label(format!("#{}", cx.int(&format!("{p}/EquipmentID")).unwrap_or(0)));
                cx.cell(ui, &format!("{p}/Exp"), 90.0);
                cx.cell(ui, &format!("{p}/TotalExp"), 90.0);
                ui.end_row();
            }
        });
    });
    onimusha_appearances(ui, cx);
    ui.add_space(4.0);
    ui.weak(tr("Each save slot is edited separately; the game keeps the slot you load. Item and equipment names aren't known yet \u{2014} the Values tab lists everything."));
}

/// Stellaris, Hearts of Iron IV and other Paradox text saves.
pub fn paradox(ui: &mut Ui, cx: &mut GameCtx, kind: &str) {
    let accent = Color32::from_rgb(70, 140, 200);
    let date = cx.text("/date").unwrap_or_default();
    if kind.starts_with("Stellaris") {
        let id = cx.get("/player/0/country").and_then(Value::as_i64).unwrap_or(0);
        let c = format!("/country/{id}");
        let res = format!("{c}/modules/standard_economy_module/resources");
        // The empire's name as the game shows it (a text key like EMPIRE_DESIGN_… is looked up),
        // then the save's own name line.
        let name = Some(super::stellaris::shown(cx, &c)).filter(|n| !n.trim().is_empty()).or_else(|| cx.text("/name").filter(|n| !n.trim().is_empty())).unwrap_or_else(|| "Stellaris empire".into());
        let ruler = cx.text("/player/0/name").unwrap_or_default();
        let sub = if ruler.trim().is_empty() { trf("{0}  \u{00B7}  Stellaris", &[&date]) } else { trf("{0}  \u{00B7}  played by {1}  \u{00B7}  Stellaris", &[&date, &ruler]) };
        hero(ui, accent, &name, &sub, |ui| {
            for (label, k) in [("Energy", "energy"), ("Minerals", "minerals"), ("Food", "food"), ("Alloys", "alloys"), ("Consumer goods", "consumer_goods"), ("Influence", "influence"), ("Unity", "unity")] {
                if cx.get(&join(&res, k)).is_some() {
                    cx.tile(ui, label, &join(&res, k), accent);
                }
            }
        });
        let names: Vec<String> = ["Empire", "Systems", "Leaders"].iter().map(|s| s.to_string()).collect();
        match super::pages(ui, "st_tab", &names) {
            1 => return super::stellaris::systems(ui, cx, id, accent),
            2 => return super::stellaris::leaders(ui, cx, id),
            _ => {}
        }
        if cx.get(&format!("{c}/new_name")).is_some() {
            panel(ui, "Empire name", |ui| {
                super::stellaris::name_field(ui, cx, &c, 260.0);
                // The save's own name (shown in the game's load menu) follows the empire's.
                if let Some(n) = cx.text(&format!("{c}/new_name")).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) {
                    if cx.text("/name").is_some_and(|old| old != n) && cx.can_edit("/name") {
                        cx.set("/name", Value::from(n));
                    }
                }
            });
        }
        panel(ui, "All resources", |ui| {
            if cx.get(&res).is_none() {
                ui.weak(tr("This empire has no stockpiles in the save."));
                return;
            }
            object_columns(ui, cx, "st_res", &res, words);
        });
        ui.weak(tr("Research totals are progress toward the current projects. The empire is the one you play (player 1)."));
        return;
    }
    if kind.starts_with("Hearts of Iron") {
        let tag = cx.text("/player").unwrap_or_default();
        let c = format!("/countries/{tag}");
        let mut sub = vec![date.clone()];
        if let Some(i) = cx.text("/ideology") {
            sub.push(words(&i));
        }
        if let Some(d) = cx.text("/difficulty") {
            sub.push(trf("{0} difficulty", &[&d]));
        }
        if cx.text("/ironman").is_some_and(|s| !s.is_empty()) {
            sub.push(tr("ironman").into());
        }
        hero(ui, accent, &tag, &sub.join("  \u{00B7}  "), |ui| {
            cx.tile(ui, "Political power", &format!("{c}/politics/political_power"), accent);
            cx.tile(ui, "Stability", &format!("{c}/stability"), accent);
            cx.tile(ui, "War support", &format!("{c}/war_support"), accent);
            cx.tile(ui, "Command power", &format!("{c}/command_power"), accent);
        });
        panel(ui, "Country", |ui| {
            grid(ui, cx, "hoi_c", &[
                ("Army experience", format!("{c}/army_experience")),
                ("Navy experience", format!("{c}/navy_experience")),
                ("Air experience", format!("{c}/air_experience")),
                ("Research slots", format!("{c}/research_slot")),
                ("Capital state", format!("{c}/capital")),
            ]);
            ui.weak(tr("Stability and war support run from 0 to 1 (0.5 is 50%)."));
        });
        return;
    }
    if kind.starts_with("Europa Universalis IV") {
        return super::screens2::eu4(ui, cx);
    }
    if kind.starts_with("Europa Universalis III") {
        let tag = cx.text("/player").unwrap_or_default();
        let c = format!("/{tag}");
        hero(ui, accent, &tag, &format!("{date}  \u{00B7}  Europa Universalis III"), |ui| {
            for (label, k) in [("Treasury", "treasury"), ("Prestige", "prestige"), ("Stability", "stability"), ("Manpower", "manpower")] {
                if cx.get(&join(&c, k)).is_some() {
                    cx.tile(ui, label, &join(&c, k), accent);
                }
            }
        });
        panel(ui, "Country", |ui| {
            grid(ui, cx, "eu3_c", &[
                ("Treasury", join(&c, "treasury")),
                ("Prestige", join(&c, "prestige")),
                ("Stability", join(&c, "stability")),
                ("Stability investment", join(&c, "stability_investment")),
                ("Manpower", join(&c, "manpower")),
                ("Inflation", join(&c, "inflation")),
                ("War exhaustion", join(&c, "war_exhaustion")),
                ("Army tradition", join(&c, "army_tradition")),
                ("Navy tradition", join(&c, "navy_tradition")),
            ]);
            ui.weak(tr("Stability runs from -3 to +3. The country is the one you play; the Tree tab has every other country by tag."));
        });
        return;
    }
    if kind.starts_with("Crusader Kings II ") {
        return super::screens2::ck2(ui, cx);
    }
    hero(ui, accent, kind, &date, |_| {});
    panel(ui, "Save", |ui| {
        object_columns(ui, cx, "pdx_top", "", words);
    });
}

pub fn rimworld(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 150, 60);
    // A colony whose faction has no name (older saves keep it empty) is headed by the game's name.
    let colony = cx.text("/Colony/Faction").filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "RimWorld".into());
    let n = cx.int("/Colony/Colonists").unwrap_or(0);
    let version = cx.text("/Colony/Game version").unwrap_or_default();
    hero(ui, accent, &colony, &trf("{0}  \u{00B7}  RimWorld {1}", &[&if n == 1 { trf("{0} colonist", &[&n]) } else { trf("{0} colonists", &[&n]) }, &version]), |ui| {
        fact(ui, "Silver (all stacks)", &fmt_num(cx.num("/Colony/Silver (all stacks)").unwrap_or(0.0)), accent);
    });
    let names = keys(cx, "/Colonists");
    panel(ui, "Colonists", |ui| {
        if names.is_empty() {
            ui.weak(tr("No colonists found in this save."));
            return;
        }
        let t = tabs(ui, "rw_pawn", &names);
        let base = join("/Colonists", &names[t]);
        if let Some(full) = cx.text(&format!("{base}/Name")) {
            ui.weak(full); // i18n-ok: a name or value from the save, or already translated
        }
        let skills = keys(cx, &format!("{base}/Skills"));
        egui::Grid::new(("rw_skills", t)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            ui.strong(tr("Skill"));
            ui.strong(tr("Level"));
            ui.strong(tr("Passion"));
            ui.end_row();
            for s in &skills {
                let p = join(&format!("{base}/Skills"), s);
                ui.label(words(s));
                cx.cell(ui, &format!("{p}/Level"), 80.0);
                cx.cell(ui, &format!("{p}/Passion"), 170.0);
                ui.end_row();
            }
        });
        ui.weak(tr("Levels run 0\u{2013}20 in the base game. A passion makes the colonist learn that skill faster."));
        let traits = keys(cx, &format!("{base}/Traits"));
        ui.add_space(6.0);
        egui::CollapsingHeader::new(tr("Traits")).id_salt(("rw_traits", t)).default_open(true).show(ui, |ui| {
            if traits.is_empty() {
                ui.weak(tr("No traits."));
                return;
            }
            for k in &traits {
                cx.cell(ui, &join(&format!("{base}/Traits"), k), 260.0);
            }
            ui.weak(tr("Swap a trait for another one this save already uses, or remove it. Adding a new trait isn't possible yet."));
        });
        let needs = keys(cx, &format!("{base}/Needs"));
        egui::CollapsingHeader::new(tr("Needs")).id_salt(("rw_needs", t)).default_open(true).show(ui, |ui| {
            if needs.is_empty() {
                ui.weak(tr("No needs found."));
                return;
            }
            egui::Grid::new(("rw_needs_g", t)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Need"));
                ui.strong(tr("Level"));
                ui.end_row();
                for k in &needs {
                    ui.label(words(k));
                    percent_box(ui, cx, &join(&format!("{base}/Needs"), k), &words(k));
                    ui.end_row();
                }
            });
            ui.weak(tr("From 0% (empty) to 100% (full)."));
        });
        let health = keys(cx, &format!("{base}/Health"));
        egui::CollapsingHeader::new(tr("Health conditions")).id_salt(("rw_health", t)).show(ui, |ui| {
            if health.is_empty() {
                ui.weak(tr("No health conditions."));
                return;
            }
            egui::Grid::new(("rw_health_g", t)).num_columns(4).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Condition"));
                ui.strong(tr("Type"));
                ui.strong(tr("Severity"));
                ui.strong("");
                ui.end_row();
                for k in &health {
                    let hp = join(&format!("{base}/Health"), k);
                    ui.label(words(k));
                    ui.label(cx.text(&format!("{hp}/Type")).unwrap_or_default()); // i18n-ok: a name or value from the save, or already translated
                    if cx.get(&format!("{hp}/Severity")).is_some() {
                        cx.cell(ui, &format!("{hp}/Severity"), 100.0);
                    } else {
                        ui.label("");
                    }
                    cx.cell(ui, &format!("{hp}/Remove"), 110.0);
                    ui.end_row();
                }
            });
            ui.weak(tr("Choose Remove to heal a condition completely (an injury, a disease, an addiction or a missing part). A lower severity is a partial recovery."));
        });
    });
    let kinds = keys(cx, "/Resources");
    if !kinds.is_empty() {
        panel(ui, "Other resources", |ui| {
            for kind in &kinds {
                let base = join("/Resources", kind);
                let stacks = keys(cx, &base);
                let total: i64 = stacks.iter().filter_map(|k| cx.int(&join(&base, k))).sum();
                egui::CollapsingHeader::new(trf("{0}  ({1} on the map)", &[&words(kind), &fmt_num(total as f64)])).id_salt(("rw_res", kind)).show(ui, |ui| {
                    egui::Grid::new(("rw_res_g", kind)).num_columns(2).striped(true).spacing([14.0, 3.0]).show(ui, |ui| {
                        for k in &stacks {
                            ui.label(k); // i18n-ok: a name or value from the save, or already translated
                            cx.compact(ui, &join(&base, k), 70.0);
                            ui.end_row();
                        }
                    });
                });
            }
            ui.weak(tr("Each stack of these the colony has on the map, with its position. A stack can't hold more than the game's stack limit for that item, so for more, raise several stacks."));
        });
    }
    let stacks = keys(cx, "/Silver");
    panel(ui, "Silver stacks", |ui| {
        if stacks.is_empty() {
            ui.weak(tr("No silver on the map."));
            return;
        }
        egui::ScrollArea::vertical().show_list(ui, "rw_silver", 220.0, |ui| {
            egui::Grid::new("rw_silver_g").num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for s in &stacks {
                    ui.label(s); // i18n-ok: a name or value from the save, or already translated
                    cx.editor_named(ui, &join("/Silver", s), 100.0, s);
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("A stack holds up to 500 in the base game."));
    });
}

/// Subnautica and Below Zero: a slot's `gameinfo.json`.
pub fn subnautica(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(40, 160, 190);
    const MODES: [&str; 4] = ["Survival", "Freedom", "Hardcore", "Creative"];
    let mode = cx.int("/gameMode").unwrap_or(0);
    let secs = cx.num("/gameTime").unwrap_or(0.0);
    let title = if cx.get("/userName").is_some() { "Subnautica: Below Zero" } else { "Subnautica" };
    let name = MODES.get(mode as usize).copied().unwrap_or("Custom");
    hero(ui, accent, title, &format!("{}  \u{00B7}  {}", trf("{0} mode", &[&crate::i18n::tr_any(name)]), trf("{0} hours in game", &[&format!("{:.1}", secs / 3600.0)])), |ui| {
        fact(ui, "Game mode", name, accent);
    });
    panel(ui, "Game mode", |ui| {
        ui.horizontal_wrapped(|ui| {
            for (i, m) in MODES.iter().enumerate() {
                if ui.selectable_label(mode == i as i64, crate::i18n::tr_any(m)).clicked() && mode != i as i64 {
                    cx.set("/gameMode", Value::from(i as i64));
                }
            }
        });
        ui.weak(tr("Takes effect the next time you load this slot. Freedom turns off food and water; Creative also turns off oxygen and building costs. Changing mode may turn achievements off."));
    });
    panel(ui, "In this slot", |ui| {
        ui.horizontal_wrapped(|ui| {
            // Below Zero's file still carries Subnautica's vehicle fields (always off there):
            // only its own are listed.
            let below_zero = cx.get("/userName").is_some();
            for (k, label) in [("seamothPresent", "Seamoth"), ("exosuitPresent", "Prawn Suit"), ("cyclopsPresent", "Cyclops"), ("rocketPresent", "Neptune rocket"), ("basePresent", "Base")] {
                if below_zero && !matches!(k, "exosuitPresent" | "basePresent") {
                    continue;
                }
                if cx.get(&format!("/{k}")).is_some() {
                    // Read-only: the game sets these itself.
                    let mut have = cx.flag(&format!("/{k}"));
                    ui.add_enabled_ui(false, |ui| crate::widgets::checkbox(ui, &mut have, crate::i18n::tr_any(label)));
                }
            }
        });
        ui.weak(tr("Inventory, health and blueprints are in global-objects.bin next to this file, which isn't editable yet."));
    });
}

pub fn oxygen_not_included(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(110, 180, 90);
    let colony = cx.text("/Colony/Colony").unwrap_or_else(|| "Colony".into());
    let cycles = cx.int("/Colony/Cycles").unwrap_or(0);
    let n = cx.int("/Colony/Duplicants").unwrap_or(0);
    hero(ui, accent, &colony, &trf("Cycle {0}  \u{00B7}  {1} duplicants  \u{00B7}  Oxygen Not Included", &[&cycles, &n]), |_| {});
    if cx.get("/Worlds").is_some() {
        let pages: Vec<String> = ["Duplicants", "Map", "Worlds & rockets"].iter().map(|s| s.to_string()).collect();
        match super::pages(ui, "oni_tab", &pages) {
            1 => return super::oni_map::map_tab(ui, cx),
            2 => return super::oni_map::worlds_tab(ui, cx, accent),
            _ => {}
        }
    }
    let names = keys(cx, "/Duplicants");
    panel(ui, "Duplicants", |ui| {
        if names.is_empty() {
            ui.weak(tr("No duplicants found in this save."));
            return;
        }
        let t = tabs(ui, "oni_dupe", &names);
        let base = join("/Duplicants", &names[t]);
        let levels = format!("{base}/Klei.AI.AttributeLevels/saveLoadLevels");
        let count = cx.get(&levels).and_then(Value::as_array).map_or(0, Vec::len);
        ui.label(RichText::new(tr("Attributes")).strong());
        egui::Grid::new(("oni_attr", t)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            ui.strong(tr("Attribute"));
            ui.strong(tr("Level"));
            ui.strong(tr("Experience"));
            ui.end_row();
            for i in 0..count {
                let p = format!("{levels}/{i}");
                ui.label(words(&cx.text(&format!("{p}/attributeId")).unwrap_or_default()));
                cx.cell(ui, &format!("{p}/level"), 70.0);
                cx.cell(ui, &format!("{p}/experience"), 110.0);
                ui.end_row();
            }
        });
        let resume = format!("{base}/MinionResume");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(tr("Total experience (skill points come from this):"));
            cx.editor(ui, &format!("{resume}/totalExperienceGained"), 130.0);
        });
        let skills = keys(cx, &format!("{resume}/MasteryBySkillID"));
        if !skills.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Skills learned")).strong());
            ui.horizontal_wrapped(|ui| {
                for s in &skills {
                    let p = join(&format!("{resume}/MasteryBySkillID"), s);
                    let mut on = cx.flag(&p);
                    if crate::widgets::checkbox(ui, &mut on, words(s)).changed() {
                        cx.set(&p, Value::Bool(on));
                    }
                }
            });
        }
        ui.weak(tr("Attribute levels top out at 20 without mods. Everything else about a duplicant is in the Values tab."));
    });
}

#[cfg(test)]
mod hades_name_tests {
    #[test]
    fn keepsakes_show_their_in_game_names() {
        assert_eq!(super::hades_keepsake("ForceAresBoonKeepsake", false), "Blood-Filled Vial");
        assert_eq!(super::hades_keepsake("ReincarnationKeepsake", false), "Lucky Tooth");
        assert_eq!(super::hades_keepsake("ReincarnationKeepsake", true), "Luckier Tooth");
    }
}

#[cfg(test)]
mod percent_tests {
    #[test]
    fn leaving_a_percent_box_is_not_an_edit() {
        assert!(!super::percent_changed(0.734562, 73.5));
        assert!(!super::percent_changed(1.0, 100.0));
        assert!(super::percent_changed(0.734562, 73.0));
        assert!(super::percent_changed(0.5, 75.0));
    }
}
