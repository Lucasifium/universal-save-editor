//! No controller support in the Android and browser versions.

use super::*;

pub(super) struct Pad;

impl Pad {
    pub(super) fn new() -> Self {
        Pad
    }
    pub(super) fn listen(_: &egui::Context) -> Self {
        Pad
    }
    pub(super) fn in_use(&self) -> bool {
        false
    }
    pub(super) fn legend_height(&self) -> f32 {
        0.0
    }
    pub(super) fn take_menu_escape(&mut self) -> bool {
        false
    }
    pub(super) fn take_view_step(&mut self) -> isize {
        0
    }
}

impl App {
    pub(super) fn pad_input(&mut self, _: &egui::Context, _: &mut egui::RawInput) {}
    pub(super) fn pad_step(&mut self, _: &egui::Context) {}
    pub(super) fn pad_legend(&self, _: &egui::Context) {}
}
