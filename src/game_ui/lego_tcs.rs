//! LEGO Star Wars: The Complete Saga: the lists of characters, extras, missions and bonus levels.

use super::tick_groups::list;
use super::GameCtx;
use crate::fmt::lego_tcs_names::{BONUS_LEVELS, BOUNTIES, CHARACTERS, EXTRAS};
use crate::i18n::tr;
use eframe::egui::Ui;

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let mut characters: Vec<&str> = CHARACTERS.iter().map(|c| c.1).collect();
    characters.sort_unstable();
    let mut extras: Vec<&str> = EXTRAS.iter().map(|e| e.1).collect();
    extras.sort_unstable();
    let bonus: Vec<&str> = BONUS_LEVELS.iter().map(|l| l.1).collect();
    list(ui, cx, tr("Characters"), "/Characters", Some((tr("Unlock every character"), tr("Unlocks every character and vehicle for Free Play."))), &characters);
    list(ui, cx, tr("Extras"), "/Extras", Some((tr("Unlock every extra"), tr("Buys every extra without its red brick."))), &extras);
    list(ui, cx, tr("Bounty hunter missions"), "/Bounty hunter missions", None, &BOUNTIES);
    list(ui, cx, tr("Bonus levels"), "/Bonus levels", None, &bonus);
}
