//! Screen for Diablo II: Resurrected shared stash.

use super::*;

pub fn diablo2_stash(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(170, 40, 30);
    let n = cx.int("/Stash/Tabs").unwrap_or(0);
    hero(ui, accent, &tr("Shared stash"), &trf("{0} tabs", &[&n]), |ui| {
        cx.tile(ui, "Gold", "/Tabs/0/Gold", accent);
    });
    let tabs_v: Vec<Value> = match cx.get("/Tabs") {
        Some(Value::Array(t)) => t.clone(),
        _ => vec![],
    };
    if tabs_v.is_empty() {
        return;
    }
    let names: Vec<String> = tabs_v
        .iter()
        .enumerate()
        .map(|(i, t)| match t.get("Kind").and_then(Value::as_str) {
            Some("Materials") => tr("Materials").to_string(),
            Some("Chronicle") => tr("Chronicle").to_string(),
            _ => trf("Tab {0}", &[&(i + 1)]),
        })
        .collect();
    panel(ui, "Items", |ui| {
        let t = tabs(ui, "d2_stash_tab", &names);
        let items: Vec<Value> = tabs_v[t].get("Items").and_then(Value::as_array).cloned().unwrap_or_default();
        if items.is_empty() {
            ui.weak(tr("This tab is empty."));
            return;
        }
        d2_items(ui, cx, &format!("d2_stash_items{t}"), &format!("/Tabs/{t}/Items"), &items, false);
    });
    ui.weak(tr("The shared gold is kept on the first tab; the game allows at most 2,500,000."));
}
