//! What the Android activity sends the app and the rewritten UI answers: the back button and the
//! notification's stop for the downloads. The notification's media buttons go to the player
//! (`server/player/media_keys.rs`), which is where the macOS media keys go too.

use slint::ComponentHandle;

use crate::back;
use crate::next::ui::{AppWindow, Chrome};

/// Has Android's back go through what has the keys, and then step back through the app: the
/// same as Escape, which never closes the app.
pub fn wire_back(ui: &AppWindow) {
    let weak = ui.as_weak();
    back::listen(move |offered| {
        let _ = weak.upgrade_in_event_loop(move |ui| {
            back::pressed_in(ui.window(), offered, || {
                ui.global::<Chrome>().invoke_escape()
            });
        });
    });
}
