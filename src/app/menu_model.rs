//! The menus as plain data, for a menu bar the system draws: the one at the top of the screen on
//! a Mac. Made from the same table as the menu row in the window (`menus::MENUS`), so both offer
//! the same commands. `mac_menu` hands it to the system.

use super::menus::{backup_name, reveal_text, zoom_text, Item, MENUS};
use super::palette::Cmd;
use super::{human_size, modal_key, recent_label, App, Content};
use crate::formats::ReadAs;
use crate::i18n::{tr, tr_any, trf};
use crate::platform;
use eframe::egui;
use std::path::PathBuf;

/// What picking an entry does.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Pick {
    Cmd(Cmd),
    Recent(PathBuf),
    OpenAs(ReadAs),
    ArchiveFile(String),
    /// A backup to put back, and how messages name it.
    Restore(PathBuf, String),
    Compare(PathBuf),
    /// A named backup that is to become an automatic one.
    MakeAutomatic(PathBuf),
    ShowFolder(PathBuf),
    Quit,
}

/// An entry the system runs itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum System {
    Services,
    Hide,
    HideOthers,
    ShowAll,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Node {
    Line,
    /// A line of text that can't be picked.
    Text(String),
    Entry {
        pick: Pick,
        label: String,
        shortcut: Option<&'static str>,
        enabled: bool,
        /// For a setting or a choice: whether it is on.
        tick: Option<bool>,
    },
    Sub {
        label: String,
        enabled: bool,
        nodes: Vec<Node>,
    },
    System(System, String),
}

/// The commands that sit in the program's own menu on a Mac instead of their place in the table.
pub(super) const IN_APP_MENU: [Cmd; 2] = [Cmd::About, Cmd::Preferences];

impl Node {
    /// Whether the two differ only in their wording (a backup's "5 minutes ago") and in what is
    /// greyed out or ticked.
    pub(super) fn same_shape(&self, other: &Node) -> bool {
        match (self, other) {
            (Node::Entry { pick: a, shortcut: b, tick: c, .. }, Node::Entry { pick: x, shortcut: y, tick: z, .. }) => a == x && b == y && c.is_some() == z.is_some(),
            (Node::Sub { nodes: a, .. }, Node::Sub { nodes: b, .. }) => same_shape(a, b),
            _ => self == other,
        }
    }
}

pub(super) fn same_shape(a: &[Node], b: &[Node]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.same_shape(b))
}

/// Adds a line, unless it would come first or after another one.
fn line(out: &mut Vec<Node>) {
    if !matches!(out.last(), None | Some(Node::Line)) {
        out.push(Node::Line);
    }
}

fn entry(pick: Pick, label: impl Into<String>) -> Node {
    Node::Entry { pick, label: label.into(), shortcut: None, enabled: true, tick: None }
}

impl App {
    /// Whether the menus can be used now: not over a dialog that waits for an answer, nor while
    /// a file is being read or written, as the menu row in the window.
    fn menus_blocked(&self, ctx: &egui::Context) -> bool {
        let dialog = ctx.data(|d| d.get_temp::<u64>(modal_key())) == Some(ctx.cumulative_pass_nr());
        dialog || self.loading.is_some() || self.saving.is_some() || self.quick_restore.is_some()
    }

    /// Undo and Redo belong to the text box being typed in, as their keys do.
    fn typing(&self, c: Cmd) -> bool {
        matches!(c, Cmd::Undo | Cmd::Redo) && self.text_field_active && self.saving.is_none()
    }

    /// Whether `c` can be picked in the system's menu bar (`None`: not offered). `blocked`: see
    /// `menus_blocked`.
    fn menu_state(&self, c: Cmd, ctx: &egui::Context, blocked: bool) -> Option<bool> {
        // Ctrl+K closes its own box again.
        let own = self.typing(c) || (c == Cmd::SearchAll && self.palette.is_some());
        c.state(self, ctx).map(|on| own || (on && !blocked))
    }

    /// The menus as they are now: the program's own menu, then the table's.
    pub(super) fn menu_model(&self, ctx: &egui::Context) -> Vec<Node> {
        let blocked = self.menus_blocked(ctx);
        let mut out = vec![Node::Sub { label: platform::DISPLAY_NAME.into(), enabled: true, nodes: self.app_menu(ctx, blocked) }];
        for (title, items) in MENUS {
            out.push(Node::Sub { label: tr_any(title).into(), enabled: true, nodes: self.menu_nodes(items, ctx, blocked) });
        }
        out
    }

    fn app_menu(&self, ctx: &egui::Context, blocked: bool) -> Vec<Node> {
        let mut out = vec![];
        for c in IN_APP_MENU {
            out.extend(self.command_node(c, ctx, blocked));
            out.push(Node::Line);
        }
        let name = &platform::DISPLAY_NAME;
        out.extend([
            Node::System(System::Services, tr("Services").into()),
            Node::Line,
            Node::System(System::Hide, trf("Hide {0}", &[name])),
            Node::System(System::HideOthers, tr("Hide others").into()),
            Node::System(System::ShowAll, tr("Show all").into()),
            Node::Line,
            Node::Entry { pick: Pick::Quit, label: trf("Quit {0}", &[name]), shortcut: Some("Ctrl+Q"), enabled: true, tick: None },
        ]);
        out
    }

    fn command_node(&self, c: Cmd, ctx: &egui::Context, blocked: bool) -> Option<Node> {
        let enabled = self.menu_state(c, ctx, blocked)?;
        // The keys every Mac program opens its settings with.
        let shortcut = if c == Cmd::Preferences { Some("Ctrl+,") } else { c.shortcut() };
        Some(Node::Entry { pick: Pick::Cmd(c), label: c.label(), shortcut, enabled, tick: c.ticked(self) })
    }

    fn menu_nodes(&self, items: &[Item], ctx: &egui::Context, blocked: bool) -> Vec<Node> {
        let mut out = vec![];
        for item in items {
            match item {
                Item::Cmd(c) if IN_APP_MENU.contains(c) => {}
                Item::Cmd(c) => out.extend(self.command_node(*c, ctx, blocked)),
                Item::Line => line(&mut out),
                Item::Sub(title, items) => out.push(Node::Sub { label: tr_any(title).into(), enabled: !blocked, nodes: self.menu_nodes(items, ctx, blocked) }),
                Item::Recent => {
                    let recent = &self.settings.recent;
                    let nodes = if recent.is_empty() {
                        vec![Node::Text(tr("Nothing yet").into())]
                    } else {
                        recent.iter().map(|p| Node::Entry { pick: Pick::Recent(p.clone()), label: recent_label(p), shortcut: None, enabled: crate::vfs::exists(p), tick: None }).collect()
                    };
                    out.push(Node::Sub { label: tr("Open recent").into(), enabled: !blocked, nodes });
                }
                Item::OpenAs => {
                    let nodes = self.open_as_ways().into_iter().map(|w| Node::Entry { pick: Pick::OpenAs(w.way), label: w.label.into(), shortcut: None, enabled: w.enabled, tick: Some(w.on) }).collect();
                    out.push(Node::Sub { label: tr("Open as").into(), enabled: self.doc.is_some() && !blocked, nodes });
                }
                // Only in a browser.
                Item::Originals => {}
                Item::QuickRestore => out.push(self.quick_restore_node(blocked)),
                Item::Themes => {
                    out.push(Node::Text(tr("Theme:").into()));
                    for c in [Cmd::ThemeDark, Cmd::ThemeLight, Cmd::ThemeContrast, Cmd::ThemeSystem] {
                        out.push(Node::Entry { pick: Pick::Cmd(c), label: tr_any(c.english()).into(), shortcut: None, enabled: !blocked, tick: c.ticked(self) });
                    }
                }
                Item::Zoom => out.push(Node::Text(zoom_text())),
                Item::Archive => {
                    if let Some(files) = self.archive_files() {
                        let current = self.archive_current();
                        let nodes = files
                            .into_iter()
                            .map(|f| {
                                let on = current.as_ref() == Some(&f);
                                Node::Entry { label: f.clone(), pick: Pick::ArchiveFile(f), shortcut: None, enabled: true, tick: Some(on) }
                            })
                            .collect();
                        out.push(Node::Sub { label: tr("Open another file in this archive").into(), enabled: !blocked, nodes });
                    }
                }
            }
        }
        if let Some(Node::Line) = out.last() {
            out.pop();
        }
        out
    }

    /// Each backup is a menu of what can be done with it: a row here can't hold buttons.
    fn quick_restore_node(&self, blocked: bool) -> Node {
        let r = self.restorable();
        let mut nodes: Vec<Node> = r
            .versions
            .iter()
            .map(|v| {
                let mut nodes = vec![entry(Pick::Restore(v.path.clone(), backup_name(v)), tr("Restore this backup")), entry(Pick::Compare(v.path.clone()), tr("Compare"))];
                if v.name.is_some() {
                    nodes.push(entry(Pick::MakeAutomatic(v.path.clone()), tr("Make automatic")));
                }
                Node::Sub { label: crate::backups::row_label(v, &human_size(v.size as usize)), enabled: true, nodes }
            })
            .collect();
        if let Some(bak) = r.bak {
            line(&mut nodes);
            nodes.push(entry(Pick::Restore(bak, tr("the original save").into()), tr("Original save (.bak)")));
        }
        if let (Some(dir), Some(label)) = (r.folder, reveal_text(true)) {
            line(&mut nodes);
            nodes.push(entry(Pick::ShowFolder(dir), label));
        }
        if nodes.is_empty() {
            nodes.push(Node::Text(tr("Nothing yet").into()));
        }
        Node::Sub { label: tr("Quick restore").into(), enabled: r.offered && !blocked, nodes }
    }

    /// Does what the picked entry says. The menu can be a moment behind the window, so an entry
    /// that can't be used any more does nothing.
    pub(super) fn run_pick(&mut self, pick: Pick, ctx: &egui::Context) {
        let blocked = self.menus_blocked(ctx) || super::modal_shown(ctx);
        match pick {
            // Asks about unsaved changes first, as closing the window does.
            Pick::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Pick::Cmd(c) if self.typing(c) => {
                let key = if c == Cmd::Undo { egui::Key::Z } else { egui::Key::Y };
                ctx.input_mut(|i| i.events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }));
            }
            Pick::Cmd(Cmd::SearchAll) if self.palette.is_some() => self.palette = None,
            _ if blocked => {}
            Pick::Cmd(c) => {
                if c.state(self, ctx) == Some(true) {
                    self.run_cmd(c, ctx);
                }
            }
            Pick::Recent(p) => {
                if crate::vfs::exists(&p) {
                    self.request_open(p);
                }
            }
            Pick::OpenAs(way) => {
                if self.open_as_ways().iter().any(|w| w.way == way && w.enabled && !w.on) {
                    self.open_as(way);
                }
            }
            Pick::ArchiveFile(f) => {
                if self.archive_files().is_some_and(|all| all.contains(&f)) {
                    self.open_archive_file(f);
                }
            }
            Pick::Restore(p, what) => {
                let r = self.restorable();
                if r.bak.as_ref() == Some(&p) || r.versions.iter().any(|v| v.path == p) {
                    self.ask_restore(p, what);
                }
            }
            Pick::Compare(p) => self.compare_with(p),
            Pick::MakeAutomatic(p) => {
                if let Some(v) = self.restorable().versions.iter().find(|v| v.path == p) {
                    self.make_automatic(v);
                }
            }
            Pick::ShowFolder(p) => platform::reveal(&p),
        }
    }

    /// Everything the menus show that is known without looking at the disk. While it stays the
    /// same, the menus are only worked out again once in a while.
    pub(super) fn menu_key(&self, ctx: &egui::Context) -> String {
        let doc = self.doc.as_ref().map(|d| (&d.path, matches!(d.content, Content::Binary(_)), d.opts.read_as));
        let s = &self.settings;
        format!(
            "{:?}",
            (
                (doc, self.loads, self.tabs.active, self.dirty, self.undo.is_empty(), self.redo.is_empty()),
                (self.menus_blocked(ctx), self.text_field_active, self.palette.is_some(), self.update_rx.is_some(), self.show_changes),
                (s.show_advanced, s.show_raw_keys, s.confirm_save, s.theme(), &s.recent, self.note_hidden()),
                crate::i18n::current().code,
            )
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::palette::COMMANDS;
    use super::super::{Settings, WEB};
    use super::*;
    use crate::app::review::tests::Fixture;
    use std::collections::HashSet;

    fn window() -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::apply(&ctx, true);
        ctx
    }

    fn app(ctx: &egui::Context) -> App {
        let mut app = App::with(ctx, Settings::default());
        app.saves_found = Some(std::sync::Arc::new(std::sync::Mutex::new(vec![Some(vec![]); crate::games::GAMES.len()])));
        app
    }

    /// Runs one frame and returns the menus at its end.
    fn model(app: &mut App, ctx: &egui::Context) -> Vec<Node> {
        let mut out = vec![];
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))), ..Default::default() };
        let _ = ctx.run(raw, |ctx| {
            app.frame(ctx);
            out = app.menu_model(ctx);
        });
        out
    }

    fn entries(nodes: &[Node]) -> Vec<&Node> {
        nodes
            .iter()
            .flat_map(|n| match n {
                Node::Entry { .. } => vec![n],
                Node::Sub { nodes, .. } => entries(nodes),
                _ => vec![],
            })
            .collect()
    }

    fn enabled(nodes: &[Node], c: Cmd) -> Option<bool> {
        entries(nodes).into_iter().find_map(|n| match n {
            Node::Entry { pick: Pick::Cmd(x), enabled, .. } if *x == c => Some(*enabled),
            _ => None,
        })
    }

    fn table(items: &[Item]) -> Vec<Cmd> {
        items
            .iter()
            .flat_map(|i| match i {
                Item::Cmd(c) => vec![*c],
                Item::Sub(_, items) => table(items),
                Item::Themes => vec![Cmd::ThemeDark, Cmd::ThemeLight, Cmd::ThemeContrast, Cmd::ThemeSystem],
                _ => vec![],
            })
            .collect()
    }

    #[test]
    fn every_command_has_one_place_in_the_menus() {
        let all: Vec<Cmd> = MENUS.iter().flat_map(|(_, items)| table(items)).collect();
        let listed: Vec<Cmd> = all.iter().copied().filter(|c| *c != Cmd::SearchAll).collect();
        assert_eq!(listed, COMMANDS, "the menus and Search everything hold the same commands in the same order");
        assert!(all.contains(&Cmd::SearchAll));
    }

    /// Whatever state the editor is in, the system's menu bar and the menu row in the window
    /// offer the same things.
    #[test]
    fn both_menus_offer_the_same() {
        crate::i18n::set(Some("en"));
        let f = Fixture::new("menu-model", br#"{"gold": 100}"#);
        let mut edited = f.app();
        edited.apply_edit("/gold".into(), serde_json::json!(5), 0.0);
        let ctx = window();
        for (who, mut a) in [("nothing open", app(&ctx)), ("a save open", f.app()), ("a changed save", edited)] {
            let menus = model(&mut a, &ctx);
            let mut want = vec![];
            for (_, items) in MENUS {
                want.extend(table(items).into_iter().filter_map(|c| c.state(&a, &ctx).map(|on| (c, on, c.ticked(&a)))));
            }
            let mut got: Vec<(Cmd, bool, Option<bool>)> = entries(&menus)
                .into_iter()
                .filter_map(|n| match n {
                    Node::Entry { pick: Pick::Cmd(c), enabled, tick, .. } => Some((*c, *enabled, *tick)),
                    _ => None,
                })
                .collect();
            // About and Preferences moved to the program's own menu.
            let place = |c: &Cmd| want.iter().position(|w| w.0 == *c);
            got.sort_by_key(|g| place(&g.0));
            assert_eq!(got, want, "{who}");

            // And the row in the window draws an entry for each of them.
            for ((title, items), n) in MENUS.iter().zip(&menus[1..]) {
                let Node::Sub { nodes, .. } = n else { panic!("{title} is not a menu") };
                let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 1600.0))), ..Default::default() };
                let out = ctx.run(raw, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| a.menu_items(ui, items));
                });
                let mut drawn = HashSet::new();
                let mut stack: Vec<&egui::Shape> = out.shapes.iter().map(|s| &s.shape).collect();
                while let Some(s) = stack.pop() {
                    match s {
                        egui::Shape::Vec(v) => stack.extend(v),
                        egui::Shape::Text(t) => {
                            drawn.insert(t.galley.text().to_string());
                        }
                        _ => {}
                    }
                }
                for n in nodes {
                    if let Node::Entry { label, .. } | Node::Sub { label, .. } | Node::Text(label) = n {
                        assert!(drawn.contains(label), "{who}: {title} in the window has no {label:?}: {drawn:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn entries_are_greyed_out_as_in_the_window() {
        let ctx = window();
        let mut a = app(&ctx);
        let m = model(&mut a, &ctx);
        assert_eq!(enabled(&m, Cmd::Save), Some(false), "no save is open");
        assert_eq!(enabled(&m, Cmd::Open), Some(true));
        assert!(matches!(entries(&m).iter().find(|n| matches!(n, Node::Entry { pick: Pick::Quit, .. })), Some(Node::Entry { enabled: true, .. })));
        let f = Fixture::new("menu-grey", br#"{"gold": 100}"#);
        let mut a = f.app();
        let m = model(&mut a, &ctx);
        assert_eq!((enabled(&m, Cmd::Save), enabled(&m, Cmd::Undo)), (Some(true), Some(false)));
        a.apply_edit("/gold".into(), serde_json::json!(5), 0.0);
        assert_eq!(enabled(&model(&mut a, &ctx), Cmd::Undo), Some(true));
        // A dialog that waits for an answer: nothing behind it can be picked, as in the window.
        a.pending_close = true;
        let m = model(&mut a, &ctx);
        assert_eq!((enabled(&m, Cmd::Open), enabled(&m, Cmd::Undo)), (Some(false), Some(false)));
        a.run_pick(Pick::Cmd(Cmd::RevertAll), &ctx);
        assert!(a.dirty, "the change is still there");
        a.pending_close = false;
        model(&mut a, &ctx);
        assert_eq!(enabled(&model(&mut a, &ctx), Cmd::Open), Some(true));
    }

    #[test]
    fn a_picked_entry_runs_its_command() {
        let ctx = window();
        let f = Fixture::new("menu-pick", br#"{"gold": 100}"#);
        let mut a = f.app();
        a.apply_edit("/gold".into(), serde_json::json!(5), 0.0);
        model(&mut a, &ctx);
        a.run_pick(Pick::Cmd(Cmd::About), &ctx);
        assert!(a.help == Some(super::super::help::Window::About));
        a.help = None;
        a.run_pick(Pick::Cmd(Cmd::Undo), &ctx);
        assert!(!a.dirty, "the edit is undone");
        // An entry of a menu that is behind the window does nothing.
        a.run_pick(Pick::Cmd(Cmd::Undo), &ctx);
        a.run_pick(Pick::Recent("C:/Users/user/no-such-file.sav".into()), &ctx);
        a.run_pick(Pick::Restore("C:/Users/user/no-such-file.bak".into(), String::new()), &ctx);
        assert!(a.loading.is_none() && a.quick_restore.is_none() && a.doc.is_some());
        // Cmd+K closes the box it opened.
        a.run_pick(Pick::Cmd(Cmd::SearchAll), &ctx);
        assert!(a.palette.is_some());
        model(&mut a, &ctx);
        assert_eq!(enabled(&model(&mut a, &ctx), Cmd::SearchAll), Some(true));
        a.run_pick(Pick::Cmd(Cmd::SearchAll), &ctx);
        assert!(a.palette.is_none());
    }

    #[test]
    fn undo_goes_to_the_text_box_being_typed_in() {
        let ctx = window();
        let f = Fixture::new("menu-typing", br#"{"gold": 100}"#);
        let mut a = f.app();
        a.apply_edit("/gold".into(), serde_json::json!(5), 0.0);
        model(&mut a, &ctx);
        a.text_field_active = true;
        a.run_pick(Pick::Cmd(Cmd::Undo), &ctx);
        assert!(a.dirty, "the edit in the save stays");
        let sent = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Z, pressed: true, modifiers, .. } if modifiers.command)));
        assert!(sent, "the text box gets the key");
    }

    #[test]
    fn quitting_asks_about_unsaved_changes_first() {
        let ctx = window();
        let f = Fixture::new("menu-quit", br#"{"gold": 100}"#);
        let mut a = f.app();
        let out = ctx.run(egui::RawInput::default(), |ctx| a.run_pick(Pick::Quit, ctx));
        let sent: Vec<_> = out.viewport_output.values().flat_map(|v| &v.commands).collect();
        assert!(sent.contains(&&egui::ViewportCommand::Close), "{sent:?}");
    }

    #[test]
    fn the_menus_follow_the_language_and_have_no_stray_lines() {
        fn check(lang: &str, nodes: &[Node]) {
            assert!(!matches!(nodes.first(), Some(Node::Line)) && !matches!(nodes.last(), Some(Node::Line)), "{lang}: a line at an end: {nodes:?}");
            assert!(!nodes.windows(2).any(|w| matches!(w, [Node::Line, Node::Line])), "{lang}: two lines: {nodes:?}");
            for n in nodes {
                match n {
                    Node::Entry { label, .. } | Node::Text(label) | Node::System(_, label) => assert!(!label.trim().is_empty() && !label.contains("{0}"), "{lang}: {n:?}"),
                    Node::Sub { label, nodes, .. } => {
                        assert!(!label.trim().is_empty() && (!nodes.is_empty() || label == tr("Open as")), "{lang}: {n:?}");
                        check(lang, nodes);
                    }
                    Node::Line => {}
                }
            }
        }
        let ctx = window();
        let mut a = app(&ctx);
        let english = model(&mut a, &ctx);
        let again = model(&mut a, &ctx);
        assert!(same_shape(&english, &again), "the same menus are only refreshed");
        let key = a.menu_key(&ctx);
        for l in crate::i18n::LANGS {
            crate::i18n::set(Some(l.code));
            let m = model(&mut a, &ctx);
            check(l.code, &m);
            if l.code != "en" {
                assert!(!same_shape(&english, &m), "{}: still in English", l.code);
                assert_ne!(a.menu_key(&ctx), key, "{}: the change of language is not noticed", l.code);
            }
        }
        crate::i18n::set(Some("en"));
    }

    /// The age of a backup changes by the minute: that must not close a menu being looked at.
    #[test]
    fn a_new_wording_keeps_the_menu() {
        let backup = |label: &str| vec![Node::Sub { label: label.into(), enabled: true, nodes: vec![entry(Pick::Compare("a.bak".into()), "Compare")] }];
        assert!(same_shape(&backup("just now"), &backup("1 minute ago")));
        let other = vec![Node::Sub { label: "just now".into(), enabled: true, nodes: vec![entry(Pick::Compare("b.bak".into()), "Compare")] }];
        assert!(!same_shape(&backup("just now"), &other), "another backup");
    }

    #[test]
    fn no_two_entries_share_a_shortcut() {
        let ctx = window();
        let m = model(&mut app(&ctx), &ctx);
        let keys: Vec<&str> = entries(&m).into_iter().filter_map(|n| if let Node::Entry { shortcut, .. } = n { *shortcut } else { None }).collect();
        assert_eq!(keys.iter().collect::<HashSet<_>>().len(), keys.len(), "{keys:?}");
        assert!(!WEB && keys.contains(&"Ctrl+S") && keys.contains(&"Ctrl+Q") && keys.contains(&"Ctrl+,"));
    }
}
