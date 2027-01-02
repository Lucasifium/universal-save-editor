//! macOS: the Quit entry of the menu bar, and with it Cmd+Q, ends the program on the spot. Here it
//! closes the window instead, which asks about unsaved changes first.

use eframe::egui;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{declare_class, msg_send_id, mutability, sel, ClassType, DeclaredClass};
use objc2_app_kit::NSApplication;
use objc2_foundation::{MainThreadMarker, NSObject};

declare_class!(
    struct Quit;

    // SAFETY: NSObject can be subclassed freely, and Quit has no Drop of its own.
    unsafe impl ClassType for Quit {
        type Super = NSObject;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "SaveEditorQuit";
    }

    impl DeclaredClass for Quit {
        type Ivars = egui::Context;
    }

    unsafe impl Quit {
        #[method(quit:)]
        fn quit(&self, _sender: Option<&AnyObject>) {
            self.ivars().send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
        }
    }
);

/// Call once the window exists: the menu bar is there by then.
pub(super) fn ask_first(ctx: &egui::Context) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    // SAFETY: plain reads of the menu bar, on the main thread.
    let Some(app_menu) = (unsafe {
        NSApplication::sharedApplication(mtm).mainMenu().and_then(|bar| bar.itemAtIndex(0)).and_then(|i| i.submenu())
    }) else {
        return;
    };
    for i in 0..unsafe { app_menu.numberOfItems() } {
        let Some(item) = (unsafe { app_menu.itemAtIndex(i) }) else { continue };
        if unsafe { item.action() } != Some(sel!(terminate:)) {
            continue;
        }
        let quit = mtm.alloc::<Quit>().set_ivars(ctx.clone());
        let quit: Retained<Quit> = unsafe { msg_send_id![super(quit), init] };
        // SAFETY: Quit answers quit:, and is kept for as long as the program runs, because a menu
        // entry does not keep its target.
        unsafe {
            item.setTarget(Some(&quit));
            item.setAction(Some(sel!(quit:)));
        }
        std::mem::forget(quit);
    }
}
