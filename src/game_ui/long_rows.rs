//! Long tables and lists (a sports game's 5,000 players): only the rows in view are drawn, the
//! others just take up their room.

use eframe::egui::{self, Ui};
use std::sync::Arc;

/// Tables and lists shorter than this draw every row.
const LONG: usize = 100;
/// The first rows are drawn wherever the table is, so its columns have their widths from the start.
const ALWAYS: usize = 12;

/// What is known of the rows of one grid from the frames before.
#[derive(Clone, Default)]
struct Seen {
    /// Stands for the rows and the room they have; anything else about them is measured afresh.
    of: u64,
    /// The height of each row drawn so far, 0 for the others.
    heights: Vec<f32>,
    /// The widest each column has been.
    cols: Vec<f32>,
    /// The row with the cursor in it stays drawn, or what is being typed would be lost.
    typing: Option<usize>,
    /// The rows drawn in the frame before: with a drop-down open they all stay, its row among them.
    drawn: Vec<bool>,
}

/// The rows of one grid, drawn with [`LongRows::skip`], [`LongRows::cell`] and [`LongRows::end_row`].
pub(super) struct LongRows {
    id: egui::Id,
    seen: Option<Seen>,
    /// The gaps the grid leaves between its columns and rows.
    gap: [f32; 2],
    /// The height of a row not drawn yet.
    usual: f32,
    /// Where the row and the cell being drawn begin.
    top: f32,
    left: f32,
    col: usize,
    held: bool,
    /// In the first frame of a table laid out anew, the grid still has the sizes of the one before.
    settled: bool,
    popup: bool,
    /// What `typing` and `drawn` will be in the next frame.
    next_typing: Option<usize>,
    next_drawn: Vec<bool>,
}

impl LongRows {
    /// For `rows` rows of `cols` columns. `of` stands for the rows and their widths, and `widths`
    /// are what the first columns need.
    pub fn new(ui: &Ui, id: egui::Id, (rows, cols): (usize, usize), gap: [f32; 2], widths: &[f32], of: impl std::hash::Hash) -> LongRows {
        let id = id.with("long_rows");
        let mut settled = false;
        let seen = (rows > LONG && !every_row() && !super::finding(ui.ctx())).then(|| {
            let of = egui::Id::new((of, rows, cols, font_state(ui))).value();
            let was: Seen = ui.data_mut(|d| d.remove_temp(id)).unwrap_or_default();
            if was.of == of {
                settled = true;
                was
            } else {
                let mut widths = widths.to_vec();
                widths.resize(cols, 0.0);
                Seen { of, heights: vec![0.0; rows], cols: widths, typing: was.typing, drawn: vec![false; rows] }
            }
        });
        let usual = seen.as_ref().map_or(0.0, |s| s.heights[..ALWAYS].iter().copied().fold(ui.spacing().interact_size.y, f32::max));
        let next_drawn = vec![false; if seen.is_some() { rows } else { 0 }];
        LongRows { id, seen, gap, usual, top: 0.0, left: 0.0, col: 0, held: false, settled, popup: ui.memory(|m| m.any_popup_open()), next_typing: None, next_drawn }
    }

    /// Whether row `r` is out of view. Its room is then taken and the row is done.
    pub fn skip(&mut self, ui: &mut Ui, r: usize) -> bool {
        let at = ui.cursor().min;
        (self.top, self.left, self.col) = (at.y, at.x, 0);
        let Some(seen) = &self.seen else { return false };
        let height = if seen.heights[r] > 0.0 { seen.heights[r] } else { self.usual };
        let view = ui.clip_rect().expand(self.usual * 4.0);
        // The rows beside the one being typed in are there for the Tab key to go to.
        let typing = seen.typing.is_some_and(|t| t.abs_diff(r) <= 1);
        if r < ALWAYS || typing || (self.popup && seen.drawn[r]) || (at.y <= view.bottom() && at.y + height >= view.top()) {
            return false;
        }
        // The first of them holds the columns as wide as they have been, so they stay put while scrolling.
        if std::mem::replace(&mut self.held, true) {
            ui.allocate_space(egui::vec2(0.0, height));
        } else {
            for w in &seen.cols {
                ui.allocate_space(egui::vec2(*w, height));
            }
        }
        ui.end_row();
        true
    }

    /// Notes the cell just drawn.
    pub fn cell(&mut self, ui: &Ui) {
        let Some(seen) = &mut self.seen else { return };
        let left = ui.cursor().left();
        if let Some(w) = seen.cols.get_mut(self.col).filter(|_| self.settled) {
            *w = w.max(left - self.left - self.gap[0]);
        }
        (self.left, self.col) = (left, self.col + 1);
    }

    /// Ends row `r`, which was drawn.
    pub fn end_row(&mut self, ui: &mut Ui, r: usize) {
        ui.end_row();
        let Some(seen) = &mut self.seen else { return };
        let bottom = ui.cursor().top();
        if self.settled {
            seen.heights[r] = (bottom - self.top - self.gap[1]).max(1.0);
        }
        let typing = ui.memory(|m| m.focused()).and_then(|id| ui.ctx().read_response(id)).is_some_and(|f| (self.top..bottom).contains(&f.rect.center().y));
        self.next_drawn[r] = true;
        // Until its row is drawn the box is still where it was in the frame before, which another
        // row may have scrolled to: the last row that fits is the right one.
        if typing {
            self.next_typing = Some(r);
        }
    }

    pub fn finish(self, ui: &Ui) {
        if let Some(mut seen) = self.seen {
            (seen.typing, seen.drawn) = (self.next_typing, self.next_drawn);
            ui.data_mut(|d| d.insert_temp(self.id, seen));
        }
    }
}

/// The checks of every value on a screen want every row drawn.
pub(super) fn every_row() -> bool {
    #[cfg(test)]
    return crate::layout_check::every_row();
    #[cfg(not(test))]
    false
}

/// Changes when the fonts do: those for Chinese, Japanese and Korean come with the first save
/// that needs them.
fn font_state(ui: &Ui) -> u32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.fonts(|f| f.layout_no_wrap("a漢あ가汉".into(), font, egui::Color32::WHITE).size().x).to_bits()
}

/// `make`'s answer, kept until the save's data changes (see [`super::set_data_version`]): what is
/// worked out from every row of a table takes too long to do again on every frame.
pub(super) fn kept<T: Send + Sync + 'static>(ui: &Ui, id: egui::Id, make: impl FnOnce() -> T) -> Arc<T> {
    let Some(version) = ui.data(|d| d.get_temp::<u64>(egui::Id::new(super::DATA_VERSION))) else { return Arc::new(make()) };
    let key = (version, crate::i18n::current().code, font_state(ui));
    if let Some((k, kept)) = ui.data(|d| d.get_temp::<((u64, &'static str, u32), Arc<T>)>(id)) {
        if k == key {
            return kept;
        }
    }
    let made = Arc::new(make());
    ui.data_mut(|d| d.insert_temp(id, (key, made.clone())));
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAP: [f32; 2] = [8.0, 4.0];

    /// Draws a table of `rows` rows scrolled down by `scroll` twice; returns the rows drawn last, the
    /// size of the whole table and where its second column begins.
    fn table(ctx: &egui::Context, rows: usize, scroll: f32, focus: Option<usize>) -> (Vec<usize>, egui::Vec2, f32) {
        sized_table(ctx, rows, scroll, focus, 60.0)
    }

    fn sized_table(ctx: &egui::Context, rows: usize, scroll: f32, focus: Option<usize>, width: f32) -> (Vec<usize>, egui::Vec2, f32) {
        let (mut drawn, mut size, mut second) = (vec![], egui::Vec2::ZERO, 0.0);
        for _ in 0..2 {
            drawn.clear();
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0))), ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let out = egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(300.0).vertical_scroll_offset(scroll).show(ui, |ui| {
                        egui::Grid::new("grid").num_columns(2).spacing(GAP).show(ui, |ui| {
                            let mut long = LongRows::new(ui, egui::Id::new("grid"), (rows, 2), GAP, &[200.0], width as i32);
                            for r in 0..rows {
                                if long.skip(ui, r) {
                                    continue;
                                }
                                drawn.push(r);
                                ui.label(format!("Row {r}"));
                                long.cell(ui);
                                second = ui.cursor().left();
                                let mut text = String::from("12");
                                let edit = ui.add(egui::TextEdit::singleline(&mut text).id(egui::Id::new(("edit", r))).desired_width(width));
                                if focus == Some(r) {
                                    edit.request_focus();
                                }
                                long.cell(ui);
                                long.end_row(ui, r);
                            }
                            long.finish(ui);
                        });
                    });
                    size = out.content_size;
                });
            });
        }
        (drawn, size, second)
    }

    #[test]
    fn a_long_table_draws_only_the_rows_in_view() {
        let ctx = egui::Context::default();
        let (top, size, second) = table(&ctx, 1000, 0.0, None);
        assert!(top.len() < 40 && top[0] == 0, "{top:?}");
        let (far, far_size, far_second) = table(&ctx, 1000, size.y / 2.0, None);
        assert!(far.len() < 50 && far.contains(&500), "{far:?}");
        assert!((size - far_size).length() < 1.0, "the table keeps its size while it scrolls: {size} then {far_size}");
        assert!((second - far_second).abs() < 0.1, "and its columns their places");
        assert_eq!(table(&egui::Context::default(), 60, 0.0, None).0.len(), 60, "a short one draws every row");
    }

    #[test]
    fn columns_get_narrower_with_their_boxes() {
        let ctx = egui::Context::default();
        let (_, wide, _) = sized_table(&ctx, 1000, 0.0, None, 160.0);
        sized_table(&ctx, 1000, 0.0, None, 60.0);
        let (_, narrow, _) = sized_table(&ctx, 1000, 0.0, None, 60.0);
        assert!((wide.x - narrow.x - 100.0).abs() < 1.0, "{wide} then {narrow}");
    }

    #[test]
    fn the_row_being_typed_in_stays() {
        let ctx = egui::Context::default();
        let (_, size, _) = table(&ctx, 1000, 0.0, Some(14));
        let (far, ..) = table(&ctx, 1000, size.y / 2.0, None);
        assert!(far.contains(&14) && !far.contains(&17), "{far:?}");
        assert_eq!(ctx.memory(|m| m.focused()), Some(egui::Id::new(("edit", 14))));
        // Also when the row scrolls out at the bottom, bit by bit.
        let ctx = egui::Context::default();
        table(&ctx, 1000, size.y / 2.0, Some(500));
        for back in 1..60 {
            let (up, ..) = table(&ctx, 1000, size.y / 2.0 - back as f32 * 17.0, None);
            assert!(up.contains(&500), "{back}: {up:?}");
        }
        assert_eq!(ctx.memory(|m| m.focused()), Some(egui::Id::new(("edit", 500))));
    }

    #[test]
    fn a_row_with_its_list_open_stays() {
        let ctx = egui::Context::default();
        let (_, size, _) = table(&ctx, 1000, 0.0, None);
        ctx.memory_mut(|m| m.open_popup(egui::Id::new("list")));
        assert!(table(&ctx, 1000, size.y / 2.0, None).0.contains(&14));
        ctx.memory_mut(|m| m.close_popup());
        table(&ctx, 1000, size.y / 2.0, None);
        assert!(!table(&ctx, 1000, size.y / 2.0, None).0.contains(&14));
    }
}
