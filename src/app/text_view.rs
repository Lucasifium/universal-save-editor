//! A save shown as plain text: the text itself, with a find box above it.

use super::*;

/// The find box over a plain-text save.
#[derive(Default)]
pub(super) struct TextFind {
    text: String,
    /// The match shown, counting from 0.
    at: usize,
    /// Select the match and scroll to it.
    go: bool,
}

/// Where `needle` is in `text` (byte offsets), ignoring the case of plain letters. A number only
/// counts whole: 250 isn't found inside 1250.
fn matches_in(text: &str, needle: &str) -> Vec<usize> {
    let (t, n) = (text.as_bytes(), needle.as_bytes());
    if n.is_empty() || n.len() > t.len() {
        return vec![];
    }
    let digit = |i: Option<usize>| i.and_then(|i| t.get(i)).is_some_and(u8::is_ascii_digit);
    let number = n.iter().all(u8::is_ascii_digit);
    let mut out = vec![];
    let mut i = 0;
    while i + n.len() <= t.len() {
        let hit = t[i..i + n.len()].eq_ignore_ascii_case(n) && !(number && (digit(i.checked_sub(1)) || digit(Some(i + n.len()))));
        if hit {
            out.push(i);
        }
        i += if hit { n.len() } else { 1 };
    }
    out
}

impl App {
    pub(super) fn text_panel(&mut self, ui: &mut egui::Ui) {
        let live = self.saving.is_none();
        let Some(Doc { content: Content::Text(text), .. }) = &mut self.doc else { return };
        let f = &mut self.text_find;
        let mut found = vec![];
        ui.horizontal_wrapped(|ui| {
            let hint = tr("Find\u{2026}");
            let r = ui.add(TextEdit::singleline(&mut f.text).id(egui::Id::new("text_find_box")).hint_text(hint).desired_width(220.0));
            let r = widgets::named(r, egui::WidgetType::TextEdit, hint);
            if std::mem::take(&mut self.focus_search) {
                r.request_focus();
            }
            if r.changed() {
                f.at = 0;
                f.go = true;
            }
            let needle = f.text.trim();
            if needle.is_empty() {
                ui.weak(tr("This save is plain text. Find a number or a name you know, change it here and save; leave the lines and punctuation around it as they are."));
                return;
            }
            found = matches_in(text, needle);
            if found.is_empty() {
                ui.weak(trf("Nothing matches \u{201C}{0}\u{201D}.", &[&needle]));
                return;
            }
            f.at %= found.len();
            ui.weak(trf("{0} of {1}", &[&(f.at + 1), &found.len()]));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let back = ui.input(|i| i.modifiers.shift);
            if crate::widgets::small_button(ui, tr("Next")).clicked() || (enter && !back) {
                f.at = (f.at + 1) % found.len();
                f.go = true;
            }
            if crate::widgets::small_button(ui, tr("Prev")).clicked() || (enter && back) {
                f.at = (f.at + found.len() - 1) % found.len();
                f.go = true;
            }
            if enter {
                r.request_focus();
            }
        });
        ui.add_space(4.0);
        let target = found.get(f.at).copied().filter(|_| std::mem::take(&mut f.go));
        let len = f.text.trim().chars().count();
        let changed = ScrollArea::both()
            .auto_shrink([false, false])
            .show_locked(ui, |ui| {
                let mut out = TextEdit::multiline(text).code_editor().interactive(live).desired_width(f32::INFINITY).show(ui);
                if let Some(at) = target {
                    use egui::text::{CCursor, CCursorRange};
                    let from = text.get(..at).map_or(0, |t| t.chars().count());
                    let range = CCursorRange::two(CCursor::new(from), CCursor::new(from + len));
                    let place = out.galley.pos_from_ccursor(range.primary).translate(out.galley_pos.to_vec2());
                    out.state.cursor.set_char_range(Some(range));
                    out.state.store(ui.ctx(), out.response.id);
                    ui.scroll_to_rect(place.expand(24.0), Some(egui::Align::Center));
                }
                out.response.changed()
            })
            .inner;
        if changed {
            self.edit_gen += 1;
            self.recompute_dirty();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::matches_in;

    #[test]
    fn numbers_are_found_whole_and_words_anywhere() {
        let t = "Gold 1250\ngold=250;goldmine 2500 250";
        assert_eq!(matches_in(t, "gold"), [0, 10, 19]);
        assert_eq!(matches_in(t, "250"), [15, 33]);
        assert_eq!(matches_in(t, "=2"), [14]);
        assert!(matches_in("", "x").is_empty() && matches_in("x", "").is_empty());
    }
}
