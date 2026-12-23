//! Screen for Ren'Py.

use super::*;

const RENPY_PERSISTENT: &str = "Ren'Py persistent data";

pub fn is_renpy(kind: &str, root: &Value) -> bool {
    (kind == "Ren'Py save" || kind == RENPY_PERSISTENT) && root.get("Variables").is_some_and(Value::is_object)
}

/// The plain values of a story game's variables, as (label, pointer).
#[derive(Default)]
pub(crate) struct StoryVars {
    pub numbers: Vec<(String, String)>,
    pub flags: Vec<(String, String)>,
    texts: Vec<(String, String)>,
    /// Lists that hold plain values, each with its own rows.
    pub lists: Vec<(String, Vec<(String, String)>)>,
    seen: usize,
}

impl StoryVars {
    /// Values inside objects (`mc.money`) count as variables; lists keep their entries together.
    pub fn collect(&mut self, label: String, ptr: String, v: &Value, depth: usize) {
        if self.seen > 5000 {
            return;
        }
        self.seen += 1;
        match v {
            Value::Object(m) if depth < 3 => {
                for (k, c) in m.iter().filter(|(k, _)| !k.starts_with("__")) {
                    self.collect(format!("{label}.{k}"), join(&ptr, k), c, depth + 1);
                }
            }
            Value::Array(a) if depth < 3 => {
                self.list(label, |inner| {
                    for (i, c) in a.iter().enumerate() {
                        inner.collect(format!("{}", i + 1), format!("{ptr}/{i}"), c, depth + 1);
                    }
                });
            }
            Value::Number(_) => self.numbers.push((label, ptr)),
            Value::Bool(_) => self.flags.push((label, ptr)),
            Value::String(s) if !s.starts_with('<') => self.texts.push((label, ptr)),
            _ => {}
        }
    }

    /// A list called `label`, with the entries `add` puts in, labelled by their place.
    pub fn list(&mut self, label: String, add: impl FnOnce(&mut StoryVars)) {
        let mut inner = StoryVars { seen: self.seen, ..StoryVars::default() };
        add(&mut inner);
        self.seen = inner.seen;
        let mut rows: Vec<(String, String)> = [inner.numbers, inner.flags, inner.texts].concat();
        rows.sort_by(|a, b| crate::game_ui::simple::natural_cmp(&a.0, &b.0));
        if !rows.is_empty() {
            self.lists.push((label.clone(), rows));
        }
        self.lists.extend(inner.lists.into_iter().map(|(l, r)| (format!("{label}[{l}]"), r)));
    }
}

/// Whether a flag's name says it opens something in the game's extras.
fn is_unlock(name: &str) -> bool {
    let n = name.to_lowercase();
    // "gallery_locked" and the like mean the opposite.
    if n.contains("lock") && !n.contains("unlock") {
        return false;
    }
    // Whole words: "pending" and "friend" aren't endings.
    n.contains("unlock") || n.split(['_', '.', ' ']).any(|w| matches!(w, "cg" | "end") || ["gallery", "ending", "achiev", "trophy"].iter().any(|s| w.starts_with(s)))
}

pub fn renpy(ui: &mut Ui, cx: &mut GameCtx) {
    let shared = cx.tree.is_some_and(|t| t.kind_name == RENPY_PERSISTENT);
    let version = cx.text("/Ren'Py internals/_version").unwrap_or_default();
    let mut all = StoryVars::default();
    if let Some(Value::Object(m)) = cx.get("/Variables") {
        for (k, v) in m {
            all.collect(k.clone(), join("/Variables", k), v, 0);
        }
    }
    let mut sub = vec![];
    if shared {
        let seen = |k: &str| cx.get(&format!("/Ren'Py internals/{k}")).map_or(0, |v| v.as_object().map_or_else(|| v.as_array().map_or(0, Vec::len), |m| m.len()));
        let lines = seen("_seen_ever");
        if lines > 0 {
            sub.push(trf("{0} lines and scenes seen", &[&fmt_num(lines as f64)]));
        }
    } else if !version.is_empty() {
        sub.push(trf("saved with game version {0}", &[&version]));
    }
    story_panels(ui, cx, &all, if shared { tr("Unlocks and settings") } else { tr("Story variables") }, sub, shared.then(Vec::new));
}

/// A story game's variables: money and the like up front, then a list for each kind of value.
/// `unlocks` are the flags that open extras, for the file every save shares; those named after
/// an ending or the gallery count too.
pub(crate) fn story_panels(ui: &mut Ui, cx: &mut GameCtx, all: &StoryVars, title: &str, more: Vec<String>, unlocks: Option<Vec<String>>) {
    let accent = Color32::from_rgb(200, 90, 140);
    let sub = [vec![trf("{0} numbers", &[&all.numbers.len()]), trf("{0} flags", &[&all.flags.len()])], more].concat();
    hero(ui, accent, title, &sub.join("  \u{00B7}  "), |ui| {
        // Money and the like, if the game calls them something common.
        for (k, p) in &all.numbers {
            let l = k.to_lowercase();
            if ["money", "gold", "cash", "coins", "credits", "affection", "love", "points"].iter().any(|w| l == *w || l.ends_with(&format!("_{w}")) || l.ends_with(&format!(".{w}"))) {
                cx.tile(ui, &words(k), p, accent);
            }
        }
    });
    let shared = unlocks.is_some();
    if let Some(known) = unlocks {
        let opens = |k: &str, p: &String| is_unlock(k) || known.contains(p);
        let off: Vec<&String> = all.flags.iter().filter(|(k, p)| opens(k, p) && !cx.flag(p) && cx.can_edit(p)).map(|(_, p)| p).collect();
        let tip = tr("Turns on every flag here that is named after an ending, a gallery picture or an achievement.");
        if all.flags.iter().any(|(k, p)| opens(k, p)) && quick_action(ui, tr("Unlock gallery and endings"), tip, !off.is_empty(), tr("They are all on already.")) {
            for p in off {
                cx.set(p, Value::Bool(true));
            }
        }
    }
    let mut body = |ui: &mut Ui| {
        let q = filter_box(ui, "renpy", tr("e.g. money, love, day"));
        let keep = |k: &str| q.is_empty() || k.to_lowercase().contains(&q);
        panel(ui, "Numbers", |ui| {
            let rows: Vec<(String, String)> = all.numbers.iter().filter(|r| keep(&r.0)).cloned().collect();
            if rows.is_empty() {
                ui.weak(tr("None match."));
            }
            egui::ScrollArea::vertical().show_list(ui, "story_num", 360.0, |ui| value_rows(ui, cx, "renpy_n", &rows));
        });
        panel(ui, "Flags", |ui| {
            let shown: Vec<&(String, String)> = all.flags.iter().filter(|r| keep(&r.0)).collect();
            if shown.is_empty() {
                ui.weak(tr("None match."));
            }
            egui::ScrollArea::vertical().show_list(ui, "story_flags", 260.0, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (k, p) in shown {
                        cx.chip(ui, k, p, accent);
                    }
                });
            });
        });
        panel(ui, "Text", |ui| {
            let rows: Vec<(String, String)> = all.texts.iter().filter(|r| keep(&r.0)).cloned().collect();
            if rows.is_empty() {
                ui.weak(tr("None match."));
            }
            egui::ScrollArea::vertical().show_list(ui, "story_txt", 220.0, |ui| value_rows(ui, cx, "renpy_t", &rows));
        });
        if all.lists.is_empty() {
            return;
        }
        panel(ui, "Lists", |ui| {
            let shown: Vec<_> = all.lists.iter().filter(|l| keep(&l.0)).collect();
            if shown.is_empty() {
                ui.weak(tr("None match."));
            }
            egui::ScrollArea::vertical().show_list(ui, "story_lists", 420.0, |ui| {
                for (name, rows) in shown {
                    egui::CollapsingHeader::new(format!("{name} ({})", rows.len())).id_salt(("renpy_list", name)).show(ui, |ui| { // i18n-ok: the game's own name
                        value_rows(ui, cx, name, rows);
                    });
                }
            });
        });
    };
    if shared {
        body(ui);
        ui.weak(tr("This file is shared by every save of the game."));
    } else {
        story_guard(ui, body);
        ui.weak(tr("These are the game's own variable names; values inside characters or other objects are shown as name.value. Each save keeps its own copy."));
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    /// Lists keep their own rows, values inside objects are named after them, and only whole
    /// words mark a flag as an unlock.
    #[test]
    fn renpy_variables_are_sorted_by_kind() {
        let mut all = super::StoryVars::default();
        all.collect("mc".into(), "/Variables/mc".into(), &json!({"money": 5, "__class__": "Hero", "bag": ["rope", 3, [true]], "met": false, "none": null, "empty": []}), 0);
        let row = |a: &str, b: &str| (a.to_string(), format!("/Variables/mc/{b}"));
        assert_eq!(all.numbers, [row("mc.money", "money")]);
        assert_eq!(all.flags, [row("mc.met", "met")]);
        assert!(all.texts.is_empty());
        assert_eq!(all.lists, [("mc.bag".to_string(), vec![row("1", "bag/0"), row("2", "bag/1")]), ("mc.bag[3]".to_string(), vec![row("1", "bag/2/0")])]);
        for (name, yes) in [("ending_good", true), ("cg_01", true), ("unlocked_beach", true), ("Gallery.beach", true), ("friend", false), ("spending", false), ("gallery_locked", false)] {
            assert_eq!(super::is_unlock(name), yes, "{name}");
        }
    }
}
