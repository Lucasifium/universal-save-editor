//! macOS: the menus in the menu bar at the top of the screen. What is in them comes from
//! `menu_model`; this hands it to the system, keeps it up to date and runs what is picked.

use super::menu_model::{same_shape, Node, Pick, System};
use super::App;
use eframe::egui;
use muda::accelerator::Accelerator;
use muda::{CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use std::sync::{mpsc, Arc};

/// How long the menus may go without another look at the disk (recent files, backups) while the
/// window is being used, in seconds.
const FRESH: f64 = 1.0;

/// An entry that can be greyed out, in menu order.
enum Handle {
    Entry(MenuItem),
    Tick(CheckMenuItem),
    Sub(Submenu),
}

pub(super) struct MacMenu {
    /// The ids of the entries picked since the last frame.
    picked: mpsc::Receiver<String>,
    /// The menu bar showing. Dropping it would empty the bar.
    menu: Option<Menu>,
    nodes: Vec<Node>,
    handles: Vec<Handle>,
    /// What each entry does; its id is `<build>:<index here>`.
    picks: Vec<Pick>,
    build: u32,
    key: String,
    at: f64,
}

impl MacMenu {
    pub(super) fn new(ctx: &egui::Context) -> Self {
        // Saves have tabs of their own. The system's would add "Show Tab Bar" to View and, when
        // picked, an empty strip at the top of the window.
        if let Some(main) = objc2::MainThreadMarker::new() {
            objc2_app_kit::NSWindow::setAllowsAutomaticWindowTabbing(false, main);
        }
        let (tx, picked) = mpsc::channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            let _ = tx.send(e.id.0);
            ctx.request_repaint();
        })));
        Self { picked, menu: None, nodes: vec![], handles: vec![], picks: vec![], build: 0, key: String::new(), at: 0.0 }
    }

    /// What the entry with this id does, if it is on the menu bar showing now.
    fn pick(&self, id: &str) -> Option<Pick> {
        let (build, i) = id.split_once(':')?;
        if build.parse() != Ok(self.build) {
            return None;
        }
        self.picks.get(i.parse::<usize>().ok()?).cloned()
    }

    fn show(&mut self, nodes: Vec<Node>) {
        if self.menu.is_none() || !same_shape(&self.nodes, &nodes) {
            self.rebuild(&nodes);
        } else {
            refresh(&nodes, &mut self.handles.iter());
        }
        self.nodes = nodes;
    }

    fn rebuild(&mut self, nodes: &[Node]) {
        self.build = self.build.wrapping_add(1);
        self.handles.clear();
        self.picks.clear();
        let menu = Menu::new();
        let mut last = None;
        for n in nodes {
            if let Node::Sub { label, enabled, nodes } = n {
                let sub = self.submenu(label, *enabled, nodes);
                let _ = menu.append(&sub);
                last = Some(sub);
            }
        }
        menu.init_for_nsapp();
        // Help is the last one; the system adds its search box to it.
        if let Some(help) = last {
            help.set_as_help_menu_for_nsapp();
        }
        self.menu = Some(menu);
    }

    fn submenu(&mut self, label: &str, enabled: bool, nodes: &[Node]) -> Submenu {
        let sub = Submenu::new(plain(label), enabled);
        self.handles.push(Handle::Sub(sub.clone()));
        for n in nodes {
            let item: Box<dyn IsMenuItem> = match n {
                Node::Line => Box::new(PredefinedMenuItem::separator()),
                Node::Text(t) => Box::new(MenuItem::new(plain(t), false, None)),
                Node::System(s, t) => {
                    let t = plain(t);
                    Box::new(match s {
                        System::Services => PredefinedMenuItem::services(Some(&t)),
                        System::Hide => PredefinedMenuItem::hide(Some(&t)),
                        System::HideOthers => PredefinedMenuItem::hide_others(Some(&t)),
                        System::ShowAll => PredefinedMenuItem::show_all(Some(&t)),
                    })
                }
                Node::Sub { label, enabled, nodes } => Box::new(self.submenu(label, *enabled, nodes)),
                Node::Entry { pick, label, shortcut, enabled, tick } => {
                    let id = format!("{}:{}", self.build, self.picks.len());
                    self.picks.push(pick.clone());
                    let keys: Option<Accelerator> = shortcut.and_then(|k| k.replace("Ctrl", "Cmd").parse().ok());
                    match tick {
                        Some(on) => {
                            let item = CheckMenuItem::with_id(id, plain(label), *enabled, *on, keys);
                            self.handles.push(Handle::Tick(item.clone()));
                            Box::new(item)
                        }
                        None => {
                            let item = MenuItem::with_id(id, plain(label), *enabled, keys);
                            self.handles.push(Handle::Entry(item.clone()));
                            Box::new(item)
                        }
                    }
                }
            };
            let _ = sub.append(&*item);
        }
        sub
    }
}

/// Words, greys out and ticks the entries of a menu bar that otherwise stays as it is, so a menu
/// that is open stays open. Every tick is set
/// again, because the system turns one over when its entry is picked.
fn refresh<'a>(nodes: &[Node], handles: &mut impl Iterator<Item = &'a Handle>) {
    for n in nodes {
        match n {
            Node::Entry { label, enabled, tick, .. } => match handles.next() {
                Some(Handle::Entry(i)) => {
                    i.set_text(plain(label));
                    i.set_enabled(*enabled);
                }
                Some(Handle::Tick(i)) => {
                    i.set_text(plain(label));
                    i.set_enabled(*enabled);
                    i.set_checked(tick.unwrap_or_default());
                }
                _ => {}
            },
            Node::Sub { label, enabled, nodes } => {
                if let Some(Handle::Sub(s)) = handles.next() {
                    s.set_text(plain(label));
                    s.set_enabled(*enabled);
                }
                refresh(nodes, handles);
            }
            Node::Line | Node::Text(_) | Node::System(..) => {}
        }
    }
}

/// An `&` in a label marks a key on other systems; two of them show one.
fn plain(label: &str) -> String {
    label.replace('&', "&&")
}

impl App {
    /// Start of a frame: runs what was picked in the menu bar.
    pub(super) fn mac_menu_picks(&mut self, ctx: &egui::Context) {
        let Some(m) = &mut self.mac_menu else { return };
        let ids: Vec<String> = m.picked.try_iter().collect();
        if ids.is_empty() {
            return;
        }
        // The system may have turned a tick over: set them all again at the end of this frame.
        m.key.clear();
        let picks: Vec<Pick> = ids.iter().filter_map(|id| m.pick(id)).collect();
        for p in picks {
            self.run_pick(p, ctx);
        }
    }

    /// End of a frame: brings the menu bar up to date.
    pub(super) fn mac_menu_update(&mut self, ctx: &egui::Context) {
        let Some(m) = &mut self.mac_menu else { return };
        // Keys pressed in an Open or Save panel reach the menus too, while the frame that opened
        // it waits: those were not meant for the save behind it.
        if m.picked.try_iter().count() > 0 {
            m.key.clear();
        }
        let Some(m) = &self.mac_menu else { return };
        let key = self.menu_key(ctx);
        let now = ctx.input(|i| i.time);
        let age = now - m.at;
        if key == m.key && age < FRESH {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((FRESH - age).clamp(0.05, FRESH)));
            return;
        }
        let nodes = self.menu_model(ctx);
        if let Some(m) = &mut self.mac_menu {
            m.show(nodes);
            m.key = key;
            m.at = now;
        }
    }
}
